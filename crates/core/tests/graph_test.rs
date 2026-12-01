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
