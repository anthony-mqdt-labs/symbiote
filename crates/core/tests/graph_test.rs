//! Go architecture graph: edges from files alone, deterministic, skips non-learner dirs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use symbiote_core::graph::build;
use symbiote_core::model::{Graph, GraphEdge, GraphNode};

static SEQ: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "symbiote-graph-{tag}-{}-{nanos}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn write(&self, rel: &str, body: &str) {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn edge(from: &str, to: &str, kind: &str) -> GraphEdge {
    GraphEdge { from: from.into(), to: to.into(), kind: kind.into() }
}

fn edge_lines(g: &Graph) -> Vec<String> {
    g.edges.iter().map(|e| format!("{} -{}-> {}", e.from, e.kind, e.to)).collect()
}

const MAIN_GO: &str = r#"package main

import (
	"fmt"

	"example.com/demo/store"
)

func main() {
	s := store.New()
	fmt.Println(greet(s.Name()), Limit)
}
"#;

const UTIL_GO: &str = r#"package main

const (
	Limit = 3
	other = 4
)

func greet(n string) string { return "hi " + n }
"#;

const STORE_GO: &str = r#"package store

type Store struct{ name string }

func New() *Store { return &Store{name: "x"} }

func (s *Store) Name() string { return s.name }
"#;

fn demo_module(order: &[&str]) -> TempDir {
    let t = TempDir::new("demo");
    for f in order {
        match *f {
            "go.mod" => t.write("go.mod", "module example.com/demo\n\ngo 1.22\n"),
            "main.go" => t.write("main.go", MAIN_GO),
            "util.go" => t.write("util.go", UTIL_GO),
            "store/store.go" => t.write("store/store.go", STORE_GO),
            _ => unreachable!(),
        }
    }
    t
}

#[test]
fn go_module_calls_and_imports_edges() {
    let t = demo_module(&["go.mod", "main.go", "util.go", "store/store.go"]);
    let g = build(&t.0);
    assert_eq!(
        g.nodes,
        vec![
            GraphNode { id: "main.go".into(), label: "main.go".into() },
            GraphNode { id: "store/store.go".into(), label: "store.go".into() },
            GraphNode { id: "util.go".into(), label: "util.go".into() },
        ]
    );
    assert_eq!(
        g.edges,
        vec![edge("main.go", "store/store.go", "imports"), edge("main.go", "util.go", "calls")],
        "{:?}",
        edge_lines(&g)
    );
}

#[test]
fn decl_forms_methods_groups_and_tests() {
    let t = TempDir::new("forms");
    t.write("go.mod", "module example.com/forms\n");
    t.write(
        "decl.go",
        "package p\n\nvar (\n\tA, B = 1, 2\n\tm = map[string]int{\n\t\t\"k\": 1,\n\t}\n)\n\ntype T struct{}\n\nfunc (t T) Run() {}\n",
    );
    // Plain `Run()` must not match a method; `.Run(` must.
    t.write("plain.go", "package p\n\nfunc Run2() { Run() }\n");
    t.write("dot.go", "package p\n\ntype runner interface{ Run() }\n\nfunc use(v runner) { v.Run() }\n");
    t.write("grp.go", "package p\n\nfunc g() int { return B + len(m) }\n");
    t.write("decl_test.go", "package p\n\nfunc TestX() { _ = A; Run2() }\n");
    let g = build(&t.0);
    assert_eq!(
        g.edges,
        vec![
            edge("decl_test.go", "decl.go", "calls"),
            edge("decl_test.go", "plain.go", "calls"),
            edge("dot.go", "decl.go", "calls"),
            edge("grp.go", "decl.go", "calls"),
        ],
        "{:?}",
        edge_lines(&g)
    );
    assert_eq!(g.nodes.len(), 5);
}

#[test]
fn identifiers_in_comments_and_strings_do_not_link() {
    let t = TempDir::new("lex");
    t.write("go.mod", "module example.com/lex\n");
    t.write("a.go", "package p\n\nfunc Unused() {}\n\ntype Hidden int\n\nconst Quiet = 'q'\n");
    t.write(
        "b.go",
        "package p\n\n// Unused is mentioned here\n/* Hidden\n Quiet */\nvar s = \"Unused Hidden \\\" Quiet\"\nvar r = `Hidden\nUnused`\nvar c = '\\''\n// import \"example.com/lex/sub\"\n",
    );
    t.write("sub/s.go", "package sub\n");
    let g = build(&t.0);
    assert!(g.edges.is_empty(), "{:?}", edge_lines(&g));
    assert_eq!(g.nodes.len(), 3);
}

#[test]
fn deterministic_regardless_of_creation_order() {
    let a = demo_module(&["go.mod", "main.go", "util.go", "store/store.go"]);
    let b = demo_module(&["store/store.go", "util.go", "main.go", "go.mod"]);
    let ga = serde_json::to_string(&build(&a.0)).unwrap();
    let ga2 = serde_json::to_string(&build(&a.0)).unwrap();
    let gb = serde_json::to_string(&build(&b.0)).unwrap();
    assert_eq!(ga, ga2);
    assert_eq!(ga, gb);
    assert!(!build(&a.0).edges.is_empty());
}

#[test]
fn skipped_dirs_and_symlinks_ignored() {
    let t = demo_module(&["go.mod", "main.go", "util.go", "store/store.go"]);
    t.write("_verify/v.go", "package main\nfunc x() { greet(\"\") }\n");
    t.write(".symbiote/s.go", "package main\nfunc y() { greet(\"\") }\n");
    t.write("vendor/x/x.go", "package x\n");
    t.write("node_modules/n.go", "package n\n");
    t.write("target/t.go", "package t\n");
    t.write(".hidden/h.go", "package h\n");
    t.write("big.go", &format!("package main\n// {}\nfunc z() {{ greet(\"\") }}\n", "x".repeat(300 * 1024)));
    fs::write(t.0.join("bad.go"), b"package main\nfunc w() { greet(\"\xff\") }\n").unwrap();
    #[cfg(unix)]
    {
        let outside = TempDir::new("outside");
        outside.write("o.go", "package main\nfunc o() { greet(\"\") }\n");
        std::os::unix::fs::symlink(&outside.0, t.0.join("linkdir")).unwrap();
        std::os::unix::fs::symlink(t.0.join("util.go"), t.0.join("link.go")).unwrap();
        let g = build(&t.0);
        let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, vec!["main.go", "store/store.go", "util.go"]);
    }
    let g = build(&t.0);
    assert_eq!(g.nodes.len(), 3);
    assert_eq!(g.edges.len(), 2);
}

#[test]
fn empty_dir_gives_empty_graph() {
    let t = TempDir::new("empty");
    assert_eq!(build(&t.0), Graph::default());
    assert_eq!(build(&t.0.join("does-not-exist")), Graph::default());
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dst = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&dst).unwrap();
            copy_tree(&entry.path(), &dst);
        } else {
            fs::copy(entry.path(), dst).unwrap();
        }
    }
}

#[test]
fn go_track_scaffold_plus_slice_is_nonempty_and_deterministic() {
    let go = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/go");
    let t = TempDir::new("track");
    copy_tree(&go.join("scaffold"), &t.0);
    copy_tree(&go.join("slices/00-anchor/files"), &t.0);
    let g = build(&t.0);
    for line in edge_lines(&g) {
        println!("{line}");
    }
    assert!(g.nodes.iter().any(|n| n.id == "queue/job.go"));
    assert!(g.edges.contains(&edge("queue/validate.go", "queue/job.go", "calls")));
    assert!(g.edges.contains(&edge("queue/validate_test.go", "queue/validate.go", "calls")));
    assert_eq!(serde_json::to_string(&g).unwrap(), serde_json::to_string(&build(&t.0)).unwrap());
}

#[test]
fn malformed_go_never_panics() {
    let t = TempDir::new("weird");
    let bodies = ["/*", "\"", "`", "'", "func (", "var (", "type (\n\tA", "import (", "func", "import", "x.", "0x"];
    for (i, body) in bodies.iter().enumerate() {
        t.write(&format!("w{i:02}.go"), body);
    }
    assert_eq!(build(&t.0).nodes.len(), bodies.len());
}

// ---- Rust -----------------------------------------------------------------------------------

fn rust_crate(t: &TempDir) {
    t.write("Cargo.toml", "[package]\nname = \"kvlog\"\nversion = \"0.1.0\"\n");
    t.write("src/lib.rs", "//! Docs mention codec::encode and Index.\npub mod codec;\npub mod index;\nmod noise;\nmod view;\n");
    t.write(
        "src/codec.rs",
        "pub const HEADER: usize = 4;\n\npub struct Frame;\n\npub fn encode(f: &Frame) -> Vec<u8> { let _ = f; vec![0; HEADER] }\n",
    );
    t.write(
        "src/index.rs",
        "use crate::codec::encode;\n\nmod shard;\n\npub struct Index;\n\npub fn lookup(f: &crate::codec::Frame) -> usize {\n    encode(f).len()\n}\n",
    );
    t.write("src/index/shard.rs", "pub fn split() {}\n");
    // A lifetime lexed as a char literal would swallow `Index`.
    t.write("src/view/mod.rs", "pub fn view<'a>(x: &'a Index) -> &'a Index { x }\n");
    // Every decl name here sits in a comment, string, raw string, byte string or char.
    t.write(
        "src/noise.rs",
        "// Frame lookup\n/* outer /* Frame */ lookup encode */\npub fn quiet<'a>(s: &'a str) -> &'a str {\n    let _c = '\"';\n    let _e = '\\'';\n    let _u = '\\u{1F600}';\n    let _r = r#\"Frame \"lookup\" \"#;\n    let _b = b\"Frame\";\n    let _br = br##\"lookup\"#\"##;\n    let _l: &'static str = \"Frame \\\" lookup\";\n    s\n}\n",
    );
    t.write(
        "tests/it.rs",
        "use kvlog::index::lookup;\n\n#[test]\nfn finds() {\n    assert_eq!(lookup(&kvlog::codec::Frame), 4);\n}\n",
    );
}

#[test]
fn rust_crate_mod_use_and_calls_edges() {
    let t = TempDir::new("rust");
    rust_crate(&t);
    let g = build(&t.0);
    let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "src/codec.rs",
            "src/index/shard.rs",
            "src/index.rs",
            "src/lib.rs",
            "src/noise.rs",
            "src/view/mod.rs",
            "tests/it.rs"
        ]
    );
    assert_eq!(
        g.edges,
        vec![
            edge("src/index.rs", "src/codec.rs", "calls"),
            edge("src/index.rs", "src/codec.rs", "imports"),
            edge("src/index.rs", "src/index/shard.rs", "imports"),
            edge("src/lib.rs", "src/codec.rs", "imports"),
            edge("src/lib.rs", "src/index.rs", "imports"),
            edge("src/lib.rs", "src/noise.rs", "imports"),
            edge("src/lib.rs", "src/view/mod.rs", "imports"),
            edge("src/view/mod.rs", "src/index.rs", "calls"),
            edge("tests/it.rs", "src/codec.rs", "calls"),
            edge("tests/it.rs", "src/codec.rs", "imports"),
            edge("tests/it.rs", "src/index.rs", "calls"),
            edge("tests/it.rs", "src/index.rs", "imports"),
        ],
        "{:#?}",
        edge_lines(&g)
    );
}

// ---- TypeScript -----------------------------------------------------------------------------

fn ts_project(t: &TempDir) {
    t.write("package.json", "{\"type\":\"module\"}\n");
    t.write(
        "src/a.ts",
        "import { f, type T } from \"./b\";\nimport * as fs from \"node:fs\";\n// import { msg } from \"./c\";\nconst p = \"./c\";\nexport function run(x: T): number {\n  return f(x) + fs.constants.F_OK + p.length;\n}\n",
    );
    t.write(
        "src/b.ts",
        "export function f(x: T): number { return x.n; }\nexport type T = { n: number };\nfunction helper() {}\nexport { helper as h };\n",
    );
    // The template literal holds an export-looking string, with a nested template inside `${}`.
    t.write(
        "src/c.ts",
        "// f T run\nexport const msg = `export function f() { ${`inner ${\"T\"}`} }`;\nconst s = 'f';\n",
    );
    // `.js` specifier resolves to c.ts; d only names `f`, which c does not export.
    t.write("src/d.ts", "import \"./c.js\";\nconst y = f;\n");
    t.write("src/barrel.ts", "export { f } from \"./b\";\n");
    t.write("src/lazy/index.ts", "export const lazyThing = 1;\n");
    t.write(
        "src/view.tsx",
        "import { run } from \"./a\";\nexport const V = () => <div>{run(1)}</div>;\nconst m = import(\"./lazy\");\n",
    );
    t.write("src/types.d.ts", "export declare function f(): void;\n");
    t.write("node_modules/pkg/index.ts", "export const x = 1;\n");
}

#[test]
fn ts_project_import_and_calls_edges() {
    let t = TempDir::new("ts");
    ts_project(&t);
    let g = build(&t.0);
    let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "src/a.ts",
            "src/b.ts",
            "src/barrel.ts",
            "src/c.ts",
            "src/d.ts",
            "src/lazy/index.ts",
            "src/view.tsx"
        ]
    );
    assert_eq!(
        g.edges,
        vec![
            edge("src/a.ts", "src/b.ts", "calls"),
            edge("src/a.ts", "src/b.ts", "imports"),
            edge("src/barrel.ts", "src/b.ts", "calls"),
            edge("src/barrel.ts", "src/b.ts", "imports"),
            edge("src/d.ts", "src/c.ts", "imports"),
            edge("src/view.tsx", "src/a.ts", "calls"),
            edge("src/view.tsx", "src/a.ts", "imports"),
            edge("src/view.tsx", "src/lazy/index.ts", "imports"),
        ],
        "{:#?}",
        edge_lines(&g)
    );
}

// ---- Mixed + determinism --------------------------------------------------------------------

fn mixed(reverse: bool) -> TempDir {
    let t = TempDir::new("mixed");
    let mut writes: Vec<(&str, &str)> = vec![
        ("go.mod", "module example.com/demo\n"),
        ("main.go", MAIN_GO),
        ("util.go", UTIL_GO),
        ("store/store.go", STORE_GO),
        ("rs/Cargo.toml", "[package]\nname = \"rs-demo\"\n"),
        ("rs/src/lib.rs", "pub mod a;\npub fn greet() {}\n"),
        ("rs/src/a.rs", "use crate::greet;\npub fn Limit() { greet() }\n"),
        ("rs/tests/t.rs", "use rs_demo::a::Limit;\n"),
        ("web/x.ts", "import { y } from \"./y\";\nexport const greet = y;\n"),
        ("web/y.ts", "export const y = 1;\nexport const Limit = 2;\n"),
    ];
    if reverse {
        writes.reverse();
    }
    for (p, b) in writes {
        t.write(p, b);
    }
    t
}

#[test]
fn mixed_languages_never_cross_link_and_are_deterministic() {
    let a = mixed(false);
    let g = build(&a.0);
    assert_eq!(
        g.edges,
        vec![
            edge("main.go", "store/store.go", "imports"),
            edge("main.go", "util.go", "calls"),
            edge("rs/src/a.rs", "rs/src/lib.rs", "calls"),
            edge("rs/src/lib.rs", "rs/src/a.rs", "imports"),
            edge("rs/tests/t.rs", "rs/src/a.rs", "calls"),
            edge("rs/tests/t.rs", "rs/src/a.rs", "imports"),
            edge("web/x.ts", "web/y.ts", "calls"),
            edge("web/x.ts", "web/y.ts", "imports"),
        ],
        "{:#?}",
        edge_lines(&g)
    );
    assert_eq!(g.nodes.len(), 8);
    let b = mixed(true);
    let ja = serde_json::to_string(&g).unwrap();
    assert_eq!(ja, serde_json::to_string(&build(&a.0)).unwrap());
    assert_eq!(ja, serde_json::to_string(&build(&b.0)).unwrap());
}

#[test]
fn malformed_rust_and_ts_never_panic() {
    let t = TempDir::new("weird-rs-ts");
    let rs = [
        "r#\"", "r##", "br#\"x", "'", "'\\", "b'", "/* /*", "mod", "mod x", "crate::", "use crate::{", "'a", "r#",
        "fn", "const", "static mut",
    ];
    let ts = ["`${", "`${`${", "`", "import", "import(", "export {", "export", "from", "'", "/*", "export { a as"];
    for (i, b) in rs.iter().enumerate() {
        t.write(&format!("w{i:02}.rs"), b);
    }
    for (i, b) in ts.iter().enumerate() {
        t.write(&format!("w{i:02}.ts"), b);
    }
    t.write("deep.ts", &"`${".repeat(20_000));
    assert_eq!(build(&t.0).nodes.len(), rs.len() + ts.len() + 1);
}

// ---- Real tracks ----------------------------------------------------------------------------

/// Scaffold + every slice's starting files, each slice's `[[wire]]` line appended to its file.
fn track_sample(track: &str) -> TempDir {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks").join(track);
    let t = TempDir::new(track);
    copy_tree(&dir.join("scaffold"), &t.0);
    let mut slices: Vec<_> = fs::read_dir(dir.join("slices")).unwrap().map(|e| e.unwrap().path()).collect();
    slices.sort();
    for s in slices {
        copy_tree(&s.join("files"), &t.0);
        let toml: toml::Value = toml::from_str(&fs::read_to_string(s.join("slice.toml")).unwrap()).unwrap();
        for w in toml.get("wire").and_then(|w| w.as_array()).into_iter().flatten() {
            let p = t.0.join(w["file"].as_str().unwrap());
            let mut body = fs::read_to_string(&p).unwrap_or_default();
            body.push_str(w["line"].as_str().unwrap());
            body.push('\n');
            fs::write(p, body).unwrap();
        }
    }
    t
}

#[test]
fn rust_track_sample_is_nonempty_and_deterministic() {
    let t = track_sample("rust");
    let g = build(&t.0);
    for line in edge_lines(&g) {
        println!("{line}");
    }
    assert!(g.edges.contains(&edge("src/lib.rs", "src/key.rs", "imports")));
    assert!(g.edges.contains(&edge("tests/key.rs", "src/key.rs", "imports")));
    assert!(g.edges.contains(&edge("tests/key.rs", "src/key.rs", "calls")));
    assert!(g.edges.contains(&edge("src/log.rs", "src/record.rs", "calls")));
    assert!(g.edges.contains(&edge("src/snapshot.rs", "src/compact.rs", "imports")));
    // Integration tests are their own crates: nothing links into them.
    assert!(!g.edges.iter().any(|e| e.to.starts_with("tests/")), "{:#?}", edge_lines(&g));
    assert_eq!(serde_json::to_string(&g).unwrap(), serde_json::to_string(&build(&t.0)).unwrap());
}

#[test]
fn ts_track_sample_is_nonempty_and_deterministic() {
    let t = track_sample("ts");
    let g = build(&t.0);
    for line in edge_lines(&g) {
        println!("{line}");
    }
    assert!(g.edges.contains(&edge("src/replay.ts", "src/events.ts", "imports")));
    assert!(g.edges.contains(&edge("src/replay.ts", "src/events.ts", "calls")));
    assert!(g.edges.contains(&edge("src/money.test.ts", "src/money.ts", "calls")));
    assert!(g.edges.contains(&edge("src/store.ts", "src/limits.ts", "calls")));
    assert_eq!(serde_json::to_string(&g).unwrap(), serde_json::to_string(&build(&t.0)).unwrap());
}

// ---- Walk limits ----------------------------------------------------------------------------

#[test]
fn refuses_home_root_and_top_level_user_folders() {
    use symbiote_core::graph::refuse_root;
    let home = Path::new("/Users/fake");
    for p in ["/", "/Users/fake", "/Users/fake/Documents", "/Users/fake/Desktop", "/Users/fake/Downloads", "/Users/fake/Library"] {
        assert!(refuse_root(Path::new(p), Some(home)).is_some(), "{p} must be refused");
    }
    for p in ["/Users/fake/code/app", "/Users/fake/Documents/app", "/tmp/x", "/Users"] {
        assert_eq!(refuse_root(Path::new(p), Some(home)), None, "{p} is not refused");
    }
    assert!(refuse_root(Path::new("/"), None).is_some());
    assert_eq!(refuse_root(Path::new("/Users/fake"), None), None, "no HOME: only / is refused");
}

#[test]
fn build_report_counts_files_and_reports_no_truncation_on_a_small_tree() {
    let t = TempDir::new("report");
    t.write("a.go", "package main\n");
    t.write("pkg/b.go", "package pkg\n");
    let (g, note) = symbiote_core::graph::build_report(&t.0);
    assert_eq!(g.nodes.len(), 2);
    assert_eq!((note.files_seen, note.truncated, note.reason), (2, false, None));
}

#[test]
fn file_cap_is_reported_as_truncation() {
    let t = TempDir::new("filecap");
    for i in 0..501 {
        t.write(&format!("f{i:03}.go"), "package main\n");
    }
    let (g, note) = symbiote_core::graph::build_report(&t.0);
    assert_eq!(g.nodes.len(), 500);
    assert!(note.truncated && note.reason.is_some(), "{note:?}");
}
