//! Deterministic architecture graph from source files: one node per file (Go, Rust,
//! TypeScript), `imports` and `calls` edges. Languages never link to each other.
//! A transient view of the current files; never stored, never learner state.
//!
//! - Go: `calls` between files of one package dir; `imports` to module-local packages.
//! - Rust: `imports` from `mod x;` and `crate::x` / `<crate_name>::x` paths (to the module file
//!   of `x`); `calls` when a file names a top-level item declared in another file of the same
//!   crate (nearest `Cargo.toml` above the file).
//! - TypeScript: `imports` from relative `import`/`export … from`/`import("…")` specifiers;
//!   `calls` when a file names something the imported file exports. Bare (package) specifiers
//!   are ignored. Template literals are dropped whole, `${…}` included.
//!
//! The lexer is deliberately small: it drops comments and string/char literals so names inside
//! them don't link, then matches whole identifiers. It is a heuristic, not a type checker: a
//! field or local named like a top-level decl will still produce a `calls` edge.

use crate::model::{Graph, GraphEdge, GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 500;
const MAX_FILE_BYTES: u64 = 256 * 1024;
const SKIP_DIRS: &[&str] = &["_verify", "vendor", "node_modules", "target"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Lang {
    Go,
    Rust,
    Ts,
}

fn lang_of(name: &str) -> Option<Lang> {
    if name.ends_with(".go") {
        Some(Lang::Go)
    } else if name.ends_with(".rs") {
        Some(Lang::Rust)
    } else if name.ends_with(".tsx") || (name.ends_with(".ts") && !name.ends_with(".d.ts")) {
        Some(Lang::Ts)
    } else {
        None
    }
}

/// Every directory entry the walk reads counts, so huge trees with few sources stop early.
const MAX_ENTRIES: usize = 20_000;
const HOME_REASON: &str = "project folder is your home directory — open a project folder instead";

/// How a build went: the graph type is a fixed contract, so truncation is reported beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildNote {
    pub files_seen: usize,
    pub truncated: bool,
    pub reason: Option<&'static str>,
}

/// Build the file graph for the sources under `root`. Same files ⇒ same graph.
pub fn build(root: &Path) -> Graph {
    build_report(root).0
}

/// `build`, plus whether the walk was refused or cut short.
pub fn build_report(root: &Path) -> (Graph, BuildNote) {
    let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| canon(Path::new(&h)));
    if let Some(reason) = refuse_root(&canon(root), home.as_deref()) {
        return (Graph::default(), BuildNote { files_seen: 0, truncated: false, reason: Some(reason) });
    }
    // Walk from the canonical root so the private-folder paths compare exactly.
    let private: Vec<PathBuf> = home
        .map(|h| ["Documents", "Desktop", "Downloads", "Library", "Pictures", "Movies", "Music"].iter().map(|d| h.join(d)).collect())
        .unwrap_or_default();
    report_with(&canon(root), MAX_ENTRIES, &private)
}

/// Roots never worth walking: `/`, the home folder, and its top-level macOS user folders
/// (walking those is slow and, from the GUI, triggers privacy prompts). Pure: paths in, no IO.
pub fn refuse_root(root: &Path, home: Option<&Path>) -> Option<&'static str> {
    if root == Path::new("/") {
        return Some(HOME_REASON);
    }
    let home = home?;
    let user_dir = ["Documents", "Desktop", "Downloads", "Library"].iter().any(|d| root == home.join(d));
    (root == home || user_dir).then_some(HOME_REASON)
}

struct Walk {
    out: Vec<(String, Lang)>,
    budget: usize,
    truncated: Option<&'static str>,
    /// macOS user folders never entered, wherever the walk starts (privacy prompts, slowness).
    private: Vec<PathBuf>,
}

#[cfg(test)]
fn report(root: &Path, budget: usize) -> (Graph, BuildNote) {
    report_with(root, budget, &[])
}

fn report_with(root: &Path, budget: usize, private: &[PathBuf]) -> (Graph, BuildNote) {
    let mut w = Walk { out: Vec::new(), budget, truncated: None, private: private.to_vec() };
    walk(root, "", &mut w);
    let note = BuildNote { files_seen: w.out.len(), truncated: w.truncated.is_some(), reason: w.truncated };
    let paths = w.out;

    let mut srcs: BTreeMap<Lang, Vec<(String, String)>> = BTreeMap::new();
    let mut nodes = Vec::new();
    for (rel, lang) in paths {
        let path = root.join(&rel);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.len() <= MAX_FILE_BYTES => {}
            _ => continue,
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(text) = String::from_utf8(bytes) else { continue };
        nodes.push(GraphNode { id: rel.clone(), label: rel.rsplit('/').next().unwrap_or(&rel).to_string() });
        srcs.entry(lang).or_default().push((rel, text));
    }

    let mut edges = BTreeSet::new();
    let none = Vec::new();
    go_edges(root, srcs.get(&Lang::Go).unwrap_or(&none), &mut edges);
    rust_edges(root, srcs.get(&Lang::Rust).unwrap_or(&none), &mut edges);
    ts_edges(srcs.get(&Lang::Ts).unwrap_or(&none), &mut edges);
    (Graph { nodes, edges: edges.into_iter().collect() }, note)
}

fn add(edges: &mut BTreeSet<GraphEdge>, from: &str, to: &str, kind: &str) {
    if from != to {
        edges.insert(GraphEdge { from: from.into(), to: to.into(), kind: kind.into() });
    }
}

/// Sorted, symlink-free walk collecting root-relative source paths (with `/`), capped by
/// source files and by entries visited. Stops at the same entry for the same tree.
fn walk(dir: &Path, prefix: &str, w: &mut Walk) {
    if w.truncated.is_some() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    // Never read more of one listing than the budget can pay for (a giant dir stays bounded).
    let mut entries: Vec<_> = rd.take(w.budget.saturating_add(1)).filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if w.truncated.is_some() {
            return;
        }
        if w.budget == 0 {
            w.truncated = Some("stopped after 20000 folder entries");
            return;
        }
        w.budget -= 1;
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        let Ok(ft) = e.file_type() else { continue }; // does not follow symlinks
        let rel = format!("{prefix}{name}");
        if ft.is_dir() {
            if !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) && !w.private.contains(&e.path()) {
                walk(&e.path(), &format!("{rel}/"), w);
            }
        } else if ft.is_file() {
            if let Some(lang) = lang_of(&name) {
                if w.out.len() >= MAX_FILES {
                    w.truncated = Some("stopped at the 500-file limit");
                    return;
                }
                w.out.push((rel, lang));
            }
        }
    }
}

fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(d, _)| d)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

// ---- Lexer ----------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Punct(char),
    /// Go only: newline or `;`, separates specs inside grouped declarations.
    Sep,
}

/// Read a quoted literal starting just past its opening `q`. Returns (index past close, body).
fn quoted(cs: &[char], mut i: usize, q: char, escapes: bool, multiline: bool) -> (usize, String) {
    let mut s = String::new();
    while i < cs.len() && cs[i] != q {
        if !multiline && cs[i] == '\n' {
            return (i, s); // unterminated
        }
        if escapes && cs[i] == '\\' {
            i += 1;
        }
        if let Some(&ch) = cs.get(i) {
            s.push(ch);
        }
        i += 1;
    }
    (i + 1, s)
}

/// Skip a TS template literal starting just past its opening backtick, `${…}` included.
fn skip_template(cs: &[char], mut i: usize, level: usize) -> usize {
    if level > 32 {
        return cs.len(); // pathological nesting: give up on the rest of the file
    }
    while i < cs.len() {
        match cs[i] {
            '\\' => i += 2,
            '`' => return i + 1,
            '$' if cs.get(i + 1) == Some(&'{') => {
                i += 2;
                let mut depth = 1;
                while i < cs.len() && depth > 0 {
                    match cs[i] {
                        '`' => {
                            i = skip_template(cs, i + 1, level + 1);
                            continue;
                        }
                        q @ ('"' | '\'') => {
                            i = quoted(cs, i + 1, q, true, false).0;
                            continue;
                        }
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    i
}

/// Tokenize source, dropping comments and char literals. Malformed input degrades, never panics.
fn lex(src: &str, lang: Lang) -> Vec<Tok> {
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
            let mut depth = 1; // Rust block comments nest
            let mut newline = false;
            while i < cs.len() && depth > 0 {
                if cs[i] == '*' && cs.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else if lang == Lang::Rust && cs[i] == '/' && cs.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else {
                    newline |= cs[i] == '\n';
                    i += 1;
                }
            }
            if newline && lang == Lang::Go {
                toks.push(Tok::Sep);
            }
        } else if let Some(j) = (lang == Lang::Rust && (c == 'r' || c == 'b')).then(|| rust_prefixed(&cs, i, &mut toks)).flatten() {
            i = j;
        } else if c == '"' || (c == '\'' && lang != Lang::Rust) || (c == '`' && lang == Lang::Go) {
            let raw = c == '`';
            let (j, s) = quoted(&cs, i + 1, c, !raw, raw || lang == Lang::Rust);
            i = j;
            if c != '\'' {
                toks.push(Tok::Str(s));
            }
        } else if c == '`' && lang == Lang::Ts {
            i = skip_template(&cs, i + 1, 0);
        } else if c == '\'' {
            // Rust: char literal or lifetime/label.
            if next == Some('\\') {
                i = quoted(&cs, i + 3, '\'', false, false).0;
            } else if cs.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
                while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                    i += 1;
                }
            }
        } else if c.is_alphabetic() || c == '_' || (c == '$' && lang == Lang::Ts) {
            let start = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || (cs[i] == '$' && lang == Lang::Ts)) {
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
                '\n' | ';' if lang == Lang::Go => toks.push(Tok::Sep),
                c if c.is_whitespace() => {}
                c => toks.push(Tok::Punct(c)),
            }
            i += 1;
        }
    }
    toks
}

/// Rust `r"…"`, `r#"…"#`, `br#"…"#`, `b"…"`, `b'…'`, raw ident `r#name` at `i`. Returns the
/// index to resume at, or None when `i` starts a plain identifier.
fn rust_prefixed(cs: &[char], i: usize, toks: &mut Vec<Tok>) -> Option<usize> {
    let mut j = i + 1;
    if cs[i] == 'b' && cs.get(j) == Some(&'r') {
        j += 1;
    }
    if cs[j - 1] == 'r' {
        let hashes = cs[j..].iter().take_while(|&&c| c == '#').count();
        match cs.get(j + hashes) {
            Some('"') => {
                let mut k = j + hashes + 1;
                let start = k;
                while k < cs.len() {
                    if cs[k] == '"' && cs[k + 1..].iter().take(hashes).filter(|&&c| c == '#').count() == hashes {
                        toks.push(Tok::Str(cs[start..k].iter().collect()));
                        return Some(k + 1 + hashes);
                    }
                    k += 1;
                }
                Some(cs.len())
            }
            Some(c) if hashes == 1 && cs[i] == 'r' && (c.is_alphabetic() || *c == '_') => Some(j + 1), // r#ident
            _ => None,
        }
    } else if matches!(cs.get(j), Some('"' | '\'')) {
        Some(j) // b"…" / b'…': the quote is lexed next
    } else {
        None
    }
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

/// Identifiers directly inside the `{…}` group at `open` that follow `{` or `,` (list heads).
fn group_heads(toks: &[Tok], open: usize) -> Vec<(usize, &str)> {
    let end = skip_group(toks, open);
    let mut out = Vec::new();
    let mut depth = 0usize;
    for k in open..end {
        match &toks[k] {
            Tok::Punct('(' | '[' | '{') => depth += 1,
            Tok::Punct(')' | ']' | '}') => depth = depth.saturating_sub(1),
            Tok::Ident(n) if depth == 1 && (is(toks.get(k - 1), '{') || is(toks.get(k - 1), ',')) => {
                out.push((k, n.as_str()))
            }
            _ => {}
        }
    }
    out
}

// ---- Go -------------------------------------------------------------------------------------

fn go_edges(root: &Path, srcs: &[(String, String)], edges: &mut BTreeSet<GraphEdge>) {
    let files: Vec<(&str, GoParsed)> = srcs.iter().map(|(r, t)| (r.as_str(), parse_go(&lex(t, Lang::Go)))).collect();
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

    for (rel, p) in &files {
        let d = dir_of(rel);
        let targets = p
            .refs
            .iter()
            .filter_map(|n| plain.get(&(d, n.as_str())))
            .chain(p.dot_calls.iter().filter_map(|n| methods.get(&(d, n.as_str()))));
        for to in targets.flatten() {
            add(edges, rel, to, "calls");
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
                add(edges, rel, to, "imports");
            }
        }
    }
}

#[derive(Default)]
struct GoParsed {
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

fn push(v: &mut Vec<String>, n: &str) {
    if n != "_" && n != "init" {
        v.push(n.to_string());
    }
}

fn parse_go(toks: &[Tok]) -> GoParsed {
    let mut p = GoParsed::default();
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

// ---- Rust -----------------------------------------------------------------------------------

const RS_ITEMS: &[&str] = &["fn", "struct", "enum", "trait", "type", "const", "static", "union"];
/// Keywords whose next identifier is a name being declared, not a reference.
const RS_BINDERS: &[&str] = &["fn", "struct", "enum", "trait", "type", "const", "static", "union", "mod", "let", "mut"];

#[derive(Default)]
struct RsParsed {
    decls: Vec<String>,
    refs: BTreeSet<String>,
    /// `mod x;`
    mods: Vec<String>,
    /// First segment after `crate::` / `<crate_name>::`.
    uses: BTreeSet<String>,
}

fn parse_rust(toks: &[Tok], crate_name: Option<&str>) -> RsParsed {
    let mut p = RsParsed::default();
    let mut not_ref = BTreeSet::new();
    let mut depth = 0usize;
    for i in 0..toks.len() {
        let Tok::Ident(kw) = &toks[i] else {
            match toks[i] {
                Tok::Punct('{') => depth += 1,
                Tok::Punct('}') => depth = depth.saturating_sub(1),
                _ => {}
            }
            continue;
        };
        if depth == 0 && RS_ITEMS.contains(&kw.as_str()) {
            let j = if ident(toks.get(i + 1)) == Some("mut") { i + 2 } else { i + 1 };
            if let Some(n) = ident(toks.get(j)).filter(|n| *n != "_" && !RS_ITEMS.contains(n)) {
                p.decls.push(n.to_string());
            }
        }
        if depth == 0 && kw == "mod" && is(toks.get(i + 2), ';') {
            if let Some(n) = ident(toks.get(i + 1)) {
                p.mods.push(n.to_string());
            }
        }
        if (kw == "crate" || Some(kw.as_str()) == crate_name) && is(toks.get(i + 1), ':') && is(toks.get(i + 2), ':') {
            not_ref.insert(i);
            if let Some(n) = ident(toks.get(i + 3)) {
                p.uses.insert(n.to_string());
                not_ref.insert(i + 3);
            } else if is(toks.get(i + 3), '{') {
                for (k, n) in group_heads(toks, i + 3) {
                    p.uses.insert(n.to_string());
                    not_ref.insert(k);
                }
            }
        }
        let prev = i.checked_sub(1).and_then(|k| toks.get(k));
        if !not_ref.contains(&i) && !is(prev, '.') && !ident(prev).is_some_and(|w| RS_BINDERS.contains(&w)) {
            p.refs.insert(kw.clone());
        }
    }
    p
}

/// Nearest ancestor dir of `rel` (or root) holding a Cargo.toml, with its package name
/// (`-` → `_`, as code spells it).
fn crate_of(root: &Path, rel: &str, cache: &mut BTreeMap<String, Option<String>>) -> (String, Option<String>) {
    let mut d = dir_of(rel);
    loop {
        let name = cache
            .entry(d.to_string())
            .or_insert_with(|| {
                let toml = fs::read_to_string(root.join(d).join("Cargo.toml")).ok()?;
                let pkg = toml.split("[package]").nth(1)?;
                let line = pkg.lines().find(|l| l.trim_start().starts_with("name"))?;
                let v = line.split_once('=')?.1.trim().trim_matches('"');
                Some(v.replace('-', "_"))
            })
            .clone();
        if name.is_some() || d.is_empty() {
            return (d.to_string(), name);
        }
        d = dir_of(d);
    }
}

fn rust_edges(root: &Path, srcs: &[(String, String)], edges: &mut BTreeSet<GraphEdge>) {
    let mut cache = BTreeMap::new();
    let files: Vec<(&str, String, RsParsed)> = srcs
        .iter()
        .map(|(rel, text)| {
            let (cdir, name) = crate_of(root, rel, &mut cache);
            (rel.as_str(), cdir, parse_rust(&lex(text, Lang::Rust), name.as_deref()))
        })
        .collect();
    let exists: BTreeSet<&str> = files.iter().map(|(r, _, _)| *r).collect();
    let first = |cands: &[String]| cands.iter().find(|c| exists.contains(c.as_str())).cloned();

    // tests/, examples/, benches/, src/bin/ files are separate crates: nobody else sees their items.
    let own_crate = |rel: &str| matches!(dir_of(rel).rsplit('/').next(), Some("tests" | "examples" | "benches" | "bin"));
    let mut decls: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for (rel, cdir, p) in files.iter().filter(|(rel, _, _)| !own_crate(rel)) {
        for n in &p.decls {
            decls.entry((cdir.as_str(), n.as_str())).or_default().push(rel);
        }
    }

    for (rel, cdir, p) in &files {
        // Rust 2018: crate roots and mod.rs declare siblings; `a.rs` declares `a/x.rs`.
        let d = dir_of(rel);
        let file = rel.rsplit('/').next().unwrap_or(rel);
        let base = if matches!(file, "lib.rs" | "main.rs" | "mod.rs") || own_crate(rel) {
            d.to_string()
        } else {
            join(d, file.trim_end_matches(".rs"))
        };
        for m in &p.mods {
            if let Some(to) = first(&[join(&base, &format!("{m}.rs")), join(&base, &format!("{m}/mod.rs"))]) {
                add(edges, rel, &to, "imports");
            }
        }
        let src = join(cdir, "src");
        for u in &p.uses {
            let cands = [&src, cdir].map(|b| [join(b, &format!("{u}.rs")), join(b, &format!("{u}/mod.rs"))]).concat();
            if let Some(to) = first(&cands) {
                add(edges, rel, &to, "imports");
            }
        }
        for to in p.refs.iter().filter_map(|n| decls.get(&(cdir.as_str(), n.as_str()))).flatten() {
            add(edges, rel, to, "calls");
        }
    }
}

// ---- TypeScript -----------------------------------------------------------------------------

/// Words that may sit between `export` and the exported name.
const TS_EXPORT_KW: &[&str] = &[
    "default", "declare", "async", "abstract", "function", "class", "const", "let", "var", "type", "interface", "enum",
    "namespace",
];

#[derive(Default)]
struct TsParsed {
    exports: BTreeSet<String>,
    refs: BTreeSet<String>,
    specs: Vec<String>,
}

fn parse_ts(toks: &[Tok]) -> TsParsed {
    let mut p = TsParsed::default();
    let mut skip_to: Option<usize> = None; // names in an `import … from "x"` clause are not uses
    for i in 0..toks.len() {
        let Tok::Ident(w) = &toks[i] else { continue };
        let prev = i.checked_sub(1).and_then(|k| toks.get(k));
        let next = toks.get(i + 1);
        if is(prev, '.') {
            continue;
        }
        match w.as_str() {
            "from" => {
                if let Some(Tok::Str(s)) = next {
                    p.specs.push(s.clone());
                }
            }
            "import" if is(next, '(') => {
                if let Some(Tok::Str(s)) = toks.get(i + 2) {
                    p.specs.push(s.clone());
                }
            }
            "import" => {
                if let Some(Tok::Str(s)) = next {
                    p.specs.push(s.clone());
                }
                skip_to = Some(toks[i..].iter().position(|t| matches!(t, Tok::Str(_))).map_or(toks.len(), |k| i + k));
            }
            "export" => {
                let mut j = i + 1;
                let mut kw = false;
                while let Some(t) = toks.get(j) {
                    match t {
                        Tok::Ident(m) if TS_EXPORT_KW.contains(&m.as_str()) => kw = true,
                        Tok::Punct('*') => {}
                        _ => break,
                    }
                    j += 1;
                }
                match toks.get(j) {
                    Some(Tok::Ident(n)) if kw && n != "from" => {
                        p.exports.insert(n.clone());
                    }
                    Some(Tok::Punct('{')) => {
                        for (k, n) in group_heads(toks, j) {
                            let (k, n) = match (n, ident(toks.get(k + 1))) {
                                ("type", Some(m)) if m != "as" => (k + 1, m),
                                _ => (k, n),
                            };
                            let alias = (ident(toks.get(k + 1)) == Some("as")).then(|| ident(toks.get(k + 2))).flatten();
                            p.exports.insert(alias.unwrap_or(n).to_string());
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if skip_to.is_none_or(|s| i > s) {
            p.refs.insert(w.clone());
        }
    }
    p
}

/// Resolve a relative specifier from `from` to a known TS file.
fn resolve_ts(from: &str, spec: &str, exists: &BTreeSet<&str>) -> Option<String> {
    if !spec.starts_with("./") && !spec.starts_with("../") {
        return None; // bare specifier: a package
    }
    let mut parts: Vec<&str> = dir_of(from).split('/').filter(|s| !s.is_empty()).collect();
    for seg in spec.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?; // escapes root
            }
            s => parts.push(s),
        }
    }
    let p = parts.join("/");
    let stem = p.strip_suffix(".js").or_else(|| p.strip_suffix(".jsx")).unwrap_or(&p);
    [p.clone(), format!("{stem}.ts"), format!("{stem}.tsx"), format!("{p}/index.ts"), format!("{p}/index.tsx")]
        .into_iter()
        .find(|c| exists.contains(c.as_str()))
}

fn ts_edges(srcs: &[(String, String)], edges: &mut BTreeSet<GraphEdge>) {
    let files: BTreeMap<&str, TsParsed> = srcs.iter().map(|(r, t)| (r.as_str(), parse_ts(&lex(t, Lang::Ts)))).collect();
    let exists: BTreeSet<&str> = files.keys().copied().collect();
    for (rel, p) in &files {
        for spec in &p.specs {
            let Some(to) = resolve_ts(rel, spec, &exists) else { continue };
            add(edges, rel, &to, "imports");
            if files[to.as_str()].exports.iter().any(|e| p.refs.contains(e)) {
                add(edges, rel, &to, "calls");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_budget_stops_the_walk_deterministically() {
        let root = std::env::temp_dir().join(format!("symbiote-graph-budget-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for i in 0..50 {
            fs::create_dir_all(root.join(format!("d{i:02}"))).unwrap();
        }
        fs::write(root.join("z.go"), "package main\n").unwrap();
        let (g, note) = report(&root, 10);
        assert!(g.nodes.is_empty(), "z.go sorts after the budget runs out");
        assert!(note.truncated && note.reason.is_some(), "{note:?}");
        let (g, note) = report(&root, 1000);
        assert_eq!((g.nodes.len(), note.truncated, note.reason), (1, false, None));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn private_user_folders_are_never_entered() {
        // A walk from a parent of $HOME (e.g. /Users) must not descend into Documents & co.
        let root = std::env::temp_dir().join(format!("symbiote-graph-private-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("me/Documents/proj")).unwrap();
        fs::create_dir_all(root.join("me/code")).unwrap();
        fs::write(root.join("me/Documents/proj/secret.go"), "package p\n").unwrap();
        fs::write(root.join("me/code/ok.go"), "package p\n").unwrap();
        let private = vec![root.join("me/Documents")];
        let (g, _) = report_with(&root, 1000, &private);
        let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["me/code/ok.go"], "Documents must not be walked");
        let _ = fs::remove_dir_all(&root);
    }
}
