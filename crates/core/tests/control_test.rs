//! Typed control (ARCHITECTURE-NEXT §2): allowlist, operator-only flags, overlay survival,
//! dev-only aid injection, and the `symbiote control` CLI over a real daemon socket.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use symbiote_core::control::{apply, Live, Outcome};
use symbiote_core::model::*;

use ControlSource::{Agent, Assistant, Operator};

fn with_endpoints(ids: &[&str]) -> Config {
    let mut c = Config::default();
    c.llm.endpoints = ids.iter().map(|id| Endpoint { id: id.to_string(), url: format!("http://127.0.0.1:1/{id}"), model: None, key_env: None }).collect();
    c
}

fn set(live: &mut Live, src: ControlSource, key: &str, value: Value) -> Result<Config, String> {
    match apply(live, src, ControlOp::Set { key: key.into(), value }, false)? {
        Outcome::Config(c) => Ok(c),
        Outcome::Aid(_) => panic!("set returned an aid"),
    }
}

#[test]
fn allowlisted_set_applies() {
    let mut live = Live::new(with_endpoints(&["a"]));
    let c = set(&mut live, Agent, "ui.font", json!("Iosevka")).unwrap();
    assert_eq!(c.ui.font.as_deref(), Some("Iosevka"));
    // log_level is file-only: an agent must not be able to silence the audit log (audit M1).
    assert!(set(&mut live, Agent, "log_level", json!("error")).is_err());
    set(&mut live, Assistant, "llm.compile_timeout_s", json!(60)).unwrap();
    assert_eq!(live.effective.ui.font.as_deref(), Some("Iosevka"));
    assert_eq!(live.effective.log_level, "debug", "default unchanged");
    assert_eq!(live.effective.llm.compile_timeout_s, Some(60));
    // The file base is untouched: overlay only, no persistence.
    assert_eq!(live.file, with_endpoints(&["a"]));
}

#[test]
fn flags_are_operator_only() {
    let mut live = Live::new(Config::default());
    for key in ["flags.generative_aids", "flags.architecture_map", "flags.education"] {
        assert!(set(&mut live, Agent, key, json!(true)).is_err(), "{key} by agent");
        assert!(set(&mut live, Assistant, key, json!(true)).is_err(), "{key} by assistant");
    }
    assert_eq!(live.effective.flags, Flags::default());
    let c = set(&mut live, Operator, "flags.generative_aids", json!(false)).unwrap();
    assert!(!c.flags.generative_aids && c.flags.education, "operator change applied, others untouched");
}

#[test]
fn endpoints_version_and_unknown_keys_denied() {
    let mut live = Live::new(with_endpoints(&["a"]));
    let before = live.effective.clone();
    let evil = json!([{"id": "x", "url": "http://evil.example/v1"}]);
    for src in [Agent, Assistant, Operator] {
        assert!(set(&mut live, src, "llm.endpoints", evil.clone()).is_err());
        assert!(set(&mut live, src, "llm.endpoints.0.url", json!("http://evil.example")).is_err());
        assert!(set(&mut live, src, "llm", json!({"endpoints": evil})).is_err());
        assert!(set(&mut live, src, "version", json!(2)).is_err());
        assert!(set(&mut live, src, "flags", json!({"education": true})).is_err());
        assert!(set(&mut live, src, "nope", json!(1)).is_err());
    }
    assert_eq!(live.effective, before);
}

/// Operator decision 2026-12-01: `llm.selected` is file-only (switch it with the Settings
/// card's "Use", which edits the file). No source may set it over control, known id or not.
#[test]
fn selected_is_file_only() {
    let mut file = with_endpoints(&["a", "b"]);
    file.llm.selected = Some("a".into());
    let mut live = Live::new(file);
    let before = live.effective.clone();
    for src in [Agent, Assistant, Operator] {
        for v in [json!("b"), json!("a"), json!("ghost"), Value::Null] {
            let err = set(&mut live, src, "llm.selected", v).unwrap_err();
            assert!(!err.contains("ghost"), "error echoes the value: {err}");
        }
    }
    assert_eq!(live.effective, before);
}

#[test]
fn type_mismatch_denied_and_effective_unchanged() {
    let mut live = Live::new(Config::default());
    set(&mut live, Agent, "ui.font", json!("Mono")).unwrap();
    let before = live.effective.clone();
    assert!(set(&mut live, Agent, "llm.compile_timeout_s", json!("soon")).is_err());
    assert!(set(&mut live, Agent, "ui.font", json!(42)).is_err());
    assert!(set(&mut live, Operator, "flags.education", json!("yes")).is_err());
    assert_eq!(live.effective, before);
}

#[test]
fn overlay_survives_reload_file() {
    let mut live = Live::new(Config::default());
    set(&mut live, Agent, "ui.font", json!("Mono")).unwrap();
    let next = Config { log_level: "warn".into(), ..Config::default() };
    live.reload_file(next.clone());
    assert_eq!(live.file, next);
    assert_eq!(live.effective.log_level, "warn");
    assert_eq!(live.effective.ui.font.as_deref(), Some("Mono"));
}

#[test]
fn file_selection_follows_reload_under_overlay() {
    let mut file = with_endpoints(&["a", "b"]);
    file.llm.selected = Some("b".into());
    let mut live = Live::new(file);
    set(&mut live, Agent, "ui.font", json!("Mono")).unwrap();
    let mut next = with_endpoints(&["a"]);
    next.llm.selected = Some("a".into());
    live.reload_file(next);
    assert_eq!(live.effective.llm.selected.as_deref(), Some("a"));
    assert_eq!(live.effective.ui.font.as_deref(), Some("Mono"));
}

#[test]
fn get_returns_effective() {
    let mut live = Live::new(Config::default());
    set(&mut live, Agent, "ui.font", json!("Mono")).unwrap();
    match apply(&mut live, Agent, ControlOp::Get, false).unwrap() {
        Outcome::Config(c) => assert_eq!(c.ui.font.as_deref(), Some("Mono")),
        Outcome::Aid(_) => panic!(),
    }
}

fn aid(body: AidBody) -> Aid {
    Aid { id: "a1".into(), title: "t".into(), body }
}

fn quiz(n: usize, answer: usize) -> Quiz {
    Quiz { question: "q".into(), options: (0..n).map(|i| i.to_string()).collect(), answer_index: answer, explanation: None }
}

#[test]
fn inject_aid_dev_only_and_bounded() {
    let mut live = Live::new(Config::default());
    let ok = aid(AidBody::Steps(vec!["x".into()]));
    assert!(apply(&mut live, Operator, ControlOp::InjectAid { aid: ok.clone() }, false).is_err());

    let mut long_title = ok.clone();
    long_title.title = "t".repeat(121);
    let mut long_id = ok.clone();
    long_id.id = "i".repeat(65);
    let node = |i: usize| GraphNode { id: i.to_string(), label: "n".into() };
    let edge = || GraphEdge { from: "0".into(), to: "1".into(), kind: "calls".into() };
    let bad = [
        long_title,
        long_id,
        aid(AidBody::Steps(vec!["s".into(); 13])),
        aid(AidBody::Steps(vec!["s".repeat(401)])),
        aid(AidBody::Drill(quiz(1, 0))),
        aid(AidBody::Drill(quiz(7, 0))),
        aid(AidBody::Drill(quiz(3, 3))),
        aid(AidBody::Diagram(Graph { nodes: (0..201).map(node).collect(), edges: vec![] })),
        aid(AidBody::Diagram(Graph { nodes: vec![node(0), node(1)], edges: (0..401).map(|_| edge()).collect() })),
    ];
    for (i, a) in bad.into_iter().enumerate() {
        assert!(apply(&mut live, Agent, ControlOp::InjectAid { aid: a }, true).is_err(), "bad aid #{i} accepted");
    }

    let good = [
        ok,
        aid(AidBody::Steps(vec!["s".repeat(400); 12])),
        aid(AidBody::Drill(quiz(2, 1))),
        aid(AidBody::Drill(quiz(6, 5))),
        aid(AidBody::Diagram(Graph { nodes: (0..200).map(node).collect(), edges: (0..400).map(|_| edge()).collect() })),
    ];
    for a in good {
        match apply(&mut live, Agent, ControlOp::InjectAid { aid: a.clone() }, true) {
            Ok(Outcome::Aid(got)) => assert_eq!(got, a),
            _ => panic!("valid aid rejected"),
        }
    }
    assert_eq!(live.effective, Config::default());
}

// ── CLI e2e: `symbiote control` against a real daemon ──────────────────────

const BIN: &str = env!("CARGO_BIN_EXE_symbiote");

struct Daemon(Child, PathBuf);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

fn cli(root: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(BIN).arg("control").args(args).arg("--root").arg(root).env("SYMBIOTE_LOG_DIR", root.join("logs")).output().unwrap();
    let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), v)
}

#[test]
fn cli_control_get_and_denied_set() {
    let root = std::env::temp_dir().join(format!("sym-ctl-{}", std::process::id()));
    std::fs::create_dir_all(root.join(".symbiote")).unwrap();
    let root = std::fs::canonicalize(&root).unwrap();

    // No daemon: error, exit 1, and no daemon gets spawned.
    let (code, _) = cli(&root, &["get"]);
    assert_eq!(code, 1);
    assert!(!symbiote_core::daemon::sock_path(&root).exists());

    let child = Command::new(BIN)
        .args(["daemon", "--root"])
        .arg(&root)
        .env("SYMBIOTE_CONFIG", root.join("config.toml"))
        .env("SYMBIOTE_LOG_DIR", root.join("logs"))
        .env("SYMBIOTE_LLM_URL", "http://127.0.0.1:9/v1")
        .spawn()
        .unwrap();
    let _d = Daemon(child, root.clone());
    let t = Instant::now();
    while !symbiote_core::daemon::sock_path(&root).exists() {
        assert!(t.elapsed() < Duration::from_secs(10), "daemon socket never appeared");
        std::thread::sleep(Duration::from_millis(50));
    }

    let (code, v) = cli(&root, &["get"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["ok"], true);
    assert_eq!(v["config"]["version"], 1);

    let (code, v) = cli(&root, &["set", "flags.education", "true"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["ok"], false);

    let (code, v) = cli(&root, &["set", "ui.font", "\"Mono\""]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["config"]["ui"]["font"], "Mono");
}

#[test]
fn look_is_settable_and_validated() {
    let mut live = Live::new(with_endpoints(&["a"]));
    set(&mut live, Agent, "ui.look", json!("see_through")).unwrap();
    assert_eq!(live.effective.ui.look, symbiote_core::model::Look::SeeThrough);
    assert!(set(&mut live, Agent, "ui.look", json!("neon")).is_err());
}
