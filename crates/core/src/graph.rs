//! Deterministic architecture graph from Go source files: one node per file, `calls` edges
//! between files of the same package directory, `imports` edges to module-local packages.
//! A transient view of the current files; never stored, never learner state.
//!
//! The lexer is deliberately small: it drops comments and string/rune literals so names
//! inside them don't link, then matches whole identifiers. It is a heuristic, not a type
//! checker: a struct field named like a top-level decl will still produce a `calls` edge.

use crate::model::{Graph, GraphEdge, GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const MAX_FILES: usize = 500;
const MAX_FILE_BYTES: u64 = 256 * 1024;
const SKIP_DIRS: &[&str] = &["_verify", "vendor", "node_modules", "target"];

/// Build the file graph for the Go sources under `root`. Same files ⇒ same graph.
pub fn build(root: &Path) -> Graph {
    let mut paths = Vec::new();
    walk(root, "", &mut paths);

    let mut files: Vec<(String, Parsed)> = Vec::new();
    for rel in paths {
        let path = root.join(&rel);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.len() <= MAX_FILE_BYTES => {}
            _ => continue,
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(text) = String::from_utf8(bytes) else { continue };
        files.push((rel, parse(&lex(&text))));
    }

    let module = fs::read_to_string(root.join("go.mod"))
        .ok()
        .and_then(|m| {
            m.lines()
                .find_map(|l| l.trim().strip_prefix("module ").map(|s| s.trim().trim_matches('"').to_string()))
        })
        .filter(|m| !m.is_empty());

    // (dir, name) -> declaring files, split by plain decls vs method names.
    let mut plain: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    let mut methods: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for (rel, p) in &files {
        let d = dir_of(rel);
        for n in &p.decls {
            plain.entry((d, n)).or_default().push(rel);
        }
        for n in &p.methods {
            methods.entry((d, n)).or_default().push(rel);
        }
    }

    let mut edges = BTreeSet::new();
    for (rel, p) in &files {
        let d = dir_of(rel);
        let targets = p
            .refs
            .iter()
            .filter_map(|n| plain.get(&(d, n.as_str())))
            .chain(p.dot_calls.iter().filter_map(|n| methods.get(&(d, n.as_str()))));
        for to in targets.flatten() {
            if *to != rel {
                edges.insert(GraphEdge { from: rel.clone(), to: to.to_string(), kind: "calls".into() });
            }
        }
        let Some(module) = &module else { continue };
        for imp in &p.imports {
            let target_dir = if imp == module {
                ""
            } else if let Some(sub) = imp.strip_prefix(module.as_str()).and_then(|s| s.strip_prefix('/')) {
                sub
            } else {
                continue;
            };
            // Importing a package never pulls in its _test.go files.
            for (to, _) in files.iter().filter(|(f, _)| dir_of(f) == target_dir && !f.ends_with("_test.go")) {
                if to != rel {
                    edges.insert(GraphEdge { from: rel.clone(), to: to.clone(), kind: "imports".into() });
                }
            }
        }
    }

    let nodes = files
        .iter()
        .map(|(rel, _)| GraphNode {
            id: rel.clone(),
            label: rel.rsplit('/').next().unwrap_or(rel).to_string(),
        })
        .collect();
    Graph { nodes, edges: edges.into_iter().collect() }
}

/// Sorted, symlink-free walk collecting root-relative `*.go` paths (with `/`), capped.
fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= MAX_FILES {
            return;
        }
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        let Ok(ft) = e.file_type() else { continue }; // does not follow symlinks
        let rel = format!("{prefix}{name}");
        if ft.is_dir() {
            if !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
                walk(&e.path(), &format!("{rel}/"), out);
            }
        } else if ft.is_file() && name.ends_with(".go") {
            out.push(rel);
        }
    }
}

fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(d, _)| d)
}

#[derive(Debug, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Punct(char),
    /// Newline or `;`: separates specs inside grouped declarations.
    Sep,
}

/// Tokenize Go source, dropping comments. Malformed input degrades, never panics.
fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            let mut newline = false;
            while i < cs.len() && !(cs[i] == '*' && cs.get(i + 1) == Some(&'/')) {
                newline |= cs[i] == '\n';
                i += 1;
            }
            i += 2;
            if newline {
                toks.push(Tok::Sep);
            }
        } else if c == '"' || c == '\'' || c == '`' {
            let mut s = String::new();
            i += 1;
            while i < cs.len() && cs[i] != c {
                if c != '`' && cs[i] == '\n' {
                    break; // unterminated interpreted literal
                }
                if c != '`' && cs[i] == '\\' {
                    i += 1;
                }
                if let Some(&ch) = cs.get(i) {
                    s.push(ch);
                }
                i += 1;
            }
            i += 1;
            toks.push(Tok::Str(s));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            toks.push(Tok::Ident(cs[start..i].iter().collect()));
        } else if c.is_ascii_digit() {
            // Swallow the whole number so `0x1F` doesn't yield identifier `x1F`.
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '.') {
                i += 1;
            }
        } else {
            match c {
                '\n' | ';' => toks.push(Tok::Sep),
                c if c.is_whitespace() => {}
                c => toks.push(Tok::Punct(c)),
            }
            i += 1;
        }
    }
    toks
}

#[derive(Default)]
struct Parsed {
    /// Top-level funcs, types, vars, consts.
    decls: Vec<String>,
    /// Method names (matched only via `.Name(`).
    methods: Vec<String>,
    /// Identifiers not preceded by `.`.
    refs: BTreeSet<String>,
    /// `Name` in `.Name(`.
    dot_calls: BTreeSet<String>,
    imports: Vec<String>,
}

fn ident(t: Option<&Tok>) -> Option<&str> {
    match t {
        Some(Tok::Ident(s)) => Some(s),
        _ => None,
    }
}

fn is(t: Option<&Tok>, c: char) -> bool {
    t == Some(&Tok::Punct(c))
}

/// Index just past the bracket closing the one at `open` (any of `([{` nesting).
fn skip_group(toks: &[Tok], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < toks.len() {
        match toks[i] {
            Tok::Punct('(' | '[' | '{') => depth += 1,
            Tok::Punct(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    i
}

fn push(v: &mut Vec<String>, n: &str) {
    if n != "_" && n != "init" {
        v.push(n.to_string());
    }
}

fn parse(toks: &[Tok]) -> Parsed {
    let mut p = Parsed::default();
    for (i, t) in toks.iter().enumerate() {
        if let Tok::Ident(name) = t {
            let prev = i.checked_sub(1).and_then(|k| toks.get(k));
            if ident(prev) == Some("package") {
                continue; // `package main` is not a reference to `func main`
            }
            if !is(prev, '.') {
                p.refs.insert(name.clone());
            } else if is(toks.get(i + 1), '(') {
                p.dot_calls.insert(name.clone());
            }
        }
    }

    let mut depth = 0usize;
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::Punct('{') => depth += 1,
            Tok::Punct('}') => depth = depth.saturating_sub(1),
            Tok::Ident(kw) if depth == 0 => match kw.as_str() {
                "import" => {
                    if is(toks.get(i + 1), '(') {
                        let end = skip_group(toks, i + 1);
                        for t in &toks[i + 1..end] {
                            if let Tok::Str(s) = t {
                                p.imports.push(s.clone());
                            }
                        }
                        i = end;
                        continue;
                    }
                    if let Some(Tok::Str(s)) = toks[i + 1..].iter().take(2).find(|t| matches!(t, Tok::Str(_))) {
                        p.imports.push(s.clone());
                    }
                }
                "func" => {
                    if is(toks.get(i + 1), '(') {
                        let after = skip_group(toks, i + 1);
                        if let Some(n) = ident(toks.get(after)) {
                            push(&mut p.methods, n);
                        }
                        // Resume after the receiver so a func literal's `{` still counts.
                        i = after;
                        continue;
                    } else if let Some(n) = ident(toks.get(i + 1)) {
                        push(&mut p.decls, n);
                    }
                }
                "type" | "var" | "const" => {
                    let multi = kw != "type";
                    if is(toks.get(i + 1), '(') {
                        let end = skip_group(toks, i + 1);
                        let mut j = i + 2;
                        let mut spec_start = true;
                        while j < end.saturating_sub(1) {
                            match &toks[j] {
                                Tok::Sep => spec_start = true,
                                Tok::Punct('(' | '[' | '{') => {
                                    j = skip_group(toks, j);
                                    spec_start = false;
                                    continue;
                                }
                                Tok::Ident(n) if spec_start => {
                                    push(&mut p.decls, n);
                                    spec_start = false;
                                    while multi && is(toks.get(j + 1), ',') {
                                        if let Some(n) = ident(toks.get(j + 2)) {
                                            push(&mut p.decls, n);
                                        }
                                        j += 2;
                                    }
                                }
                                _ => spec_start = false,
                            }
                            j += 1;
                        }
                        i = end;
                        continue;
                    }
                    let mut j = i + 1;
                    if let Some(n) = ident(toks.get(j)) {
                        push(&mut p.decls, n);
                        while multi && is(toks.get(j + 1), ',') {
                            if let Some(n) = ident(toks.get(j + 2)) {
                                push(&mut p.decls, n);
                            }
                            j += 2;
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
        i += 1;
    }
    p
}
