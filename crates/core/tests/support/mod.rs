//! Helpers shared by the daemon integration tests (`daemon_e2e.rs`, `journeys.rs`).
#![allow(dead_code)] // each test binary uses a different subset

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use symbiote_core::daemon::sock_path;

/// Waits that include a real toolchain run (git worktree gate + go/bun/tsc). Generous because a
/// small CI runner runs all e2e tests in parallel; a passing wait returns as soon as it matches.
pub const TOOLCHAIN_WAIT_S: u64 = 120;

pub const BIN: &str = env!("CARGO_BIN_EXE_symbiote");

pub struct Daemon {
    pub child: Child,
    pub root: PathBuf,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // CI keeps no workspace: on a failing test, dump the daemon's last log lines so the
        // cause is visible in the job log (first needed for release run 46698092218).
        if std::thread::panicking() {
            for e in std::fs::read_dir(self.root.join("logs")).into_iter().flatten().flatten() {
                for f in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                    let text = std::fs::read_to_string(f.path()).unwrap_or_default();
                    let lines: Vec<&str> = text.lines().collect();
                    eprintln!("---- {} (last 40 lines) ----", f.path().display());
                    for l in &lines[lines.len().saturating_sub(40)..] {
                        eprintln!("{}", l.chars().take(400).collect::<String>());
                    }
                }
            }
        }
        // SYMBIOTE_E2E_KEEP=1 preserves the workspace for post-mortem inspection.
        if std::env::var_os("SYMBIOTE_E2E_KEEP").is_none() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

pub fn workspace(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("sym-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

pub fn spawn(root: &Path, llm_url: &str) -> Daemon {
    spawn_with(root, llm_url, &[])
}

pub fn spawn_with(root: &Path, llm_url: &str, extra: &[(&str, String)]) -> Daemon {
    let mut cmd = Command::new(BIN);
    // Never read the operator's real ~/.config/symbiote/config.toml from a test.
    cmd.args(["daemon", "--root"]).arg(root).env("SYMBIOTE_LLM_URL", llm_url).env("SYMBIOTE_LOG_DIR", root.join("logs")).env("SYMBIOTE_CONFIG", root.join("config.toml"));
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let child = cmd.spawn().unwrap();
    let d = Daemon { child, root: root.to_path_buf() };
    let t = Instant::now();
    while UnixStream::connect(sock_path(root)).is_err() {
        assert!(t.elapsed() < Duration::from_secs(5), "daemon socket never came up");
        std::thread::sleep(Duration::from_millis(50));
    }
    d
}

pub struct Ui {
    pub w: UnixStream,
    pub r: BufReader<UnixStream>,
}

impl Ui {
    pub fn connect(root: &Path) -> Self {
        let w = UnixStream::connect(sock_path(root)).unwrap();
        w.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let mut ui = Ui { r: BufReader::new(w.try_clone().unwrap()), w };
        ui.send(r#"{"type":"hello","role":"ui"}"#);
        ui
    }

    pub fn send(&mut self, line: &str) {
        self.w.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    /// Read messages until one satisfies `pred`, or panic after `secs`.
    pub fn until(&mut self, secs: u64, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let t = Instant::now();
        let mut line = String::new();
        while t.elapsed() < Duration::from_secs(secs) {
            line.clear();
            match self.r.read_line(&mut line) {
                Ok(n) if n > 0 => {
                    let v: Value = serde_json::from_str(&line).unwrap();
                    if pred(&v) {
                        return v;
                    }
                }
                _ => {}
            }
        }
        panic!("timed out waiting for {what}");
    }
}

pub fn emit(root: &Path, cmd: &str, exit: i32) {
    let st = Command::new(BIN)
        .args(["emit", "cmd_end", "--exit", &exit.to_string(), "--duration", "12", "--"])
        .arg(cmd)
        .env("SYMBIOTE_ROOT", root)
        .env("SYMBIOTE_LOG_DIR", root.join("logs"))
        .status()
        .unwrap();
    assert!(st.success());
}

/// Tests that materialize a track run the learner's toolchain (the gate verifies the red test).
/// CI release runners need not have Go/Bun: skip loudly there instead of timing out; every
/// developer machine with the toolchain still runs them (2026-12-01 release run 46670457296).
pub fn toolchain(track: &str) -> bool {
    // Every tool the track's probe AND static checks run: the gate also runs the static checks
    // (the TS track needs `tsc`, not just `bun` — release run 46698092218).
    let tools: &[(&str, &str)] = match track {
        "go" | "go-mcp" => &[("go", "version")],
        "ts" => &[("bun", "--version"), ("tsc", "--version")],
        "rust" => &[("cargo", "--version"), ("cargo-clippy", "--version")],
        // Unknown names must not silently pass: a guard on the wrong track ran a TS test on a
        // Bun-less runner (release run 46708311472).
        other => panic!("toolchain(): unknown track {other:?}"),
    };
    for (bin, arg) in tools {
        let ok = Command::new(bin).arg(arg).env("PATH", symbiote_core::verify::augmented_path()).output().is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("SKIPPED: `{bin}` not on PATH — this test needs the {track} track toolchain");
            return false;
        }
    }
    true
}

pub fn tasks(v: &Value) -> bool {
    v["type"] == "set_tasks"
}

/// Minimal OpenAI-compatible server. Flip `up` to false to simulate spark dying mid-session.
pub fn fake_llm(up: Arc<AtomicBool>) -> String {
    fake_llm_counting(up, Arc::new(AtomicUsize::new(0)))
}

/// Same server; `drills` counts every practice-question (Drill) request it receives. The
/// `slowtopic` drill replies after 1.5s; the `boomtopic` drill answers 500.
pub fn fake_llm_counting(up: Arc<AtomicBool>, drills: Arc<AtomicUsize>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 65536];
            let mut req = Vec::new();
            // Read headers + body (Content-Length) — enough for ureq's requests.
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req);
                if let Some(h) = text.find("\r\n\r\n") {
                    let len = text[..h].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if req.len() >= h + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&req);
            if text.contains("practice question on this topic") {
                drills.fetch_add(1, Ordering::SeqCst);
            }
            let (status, body) = if !up.load(Ordering::SeqCst) {
                ("503 Service Unavailable", "{}".to_string())
            } else if text.starts_with("GET /v1/models") {
                ("200 OK", r#"{"data":[{"id":"fake-model"}]}"#.to_string())
            } else if text.contains("Annotate this code map") {
                let notes = "- validate.go guards the Job contract before enqueue\n- job.go owns the ID invariant";
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":notes}}],"usage":{"completion_tokens":20}}).to_string())
            } else if text.contains("You are a senior engineer pairing") {
                // Says what it was sent, so a test can check it from the note.
                let private = ["hunter22", "env-file-value", "sekrit-arg", "mistypedpass"].iter().any(|w| text.contains(w));
                let note = format!("Saw the change: {}. Saw private text: {private}.\npage: go/select", text.contains("func Halve"));
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":note}}],"usage":{"completion_tokens":20}}).to_string())
            } else if text.contains("aid-demo") {
                let reply = "Pinned the shape for you.\n\n```symbiote-aid\n{\"id\":\"a9\",\"title\":\"Shape\",\"kind\":\"steps\",\"payload\":[\"guard first\"]}\n```\n";
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":reply}}],"usage":{"completion_tokens":20}}).to_string())
            } else if text.contains("practice question on this topic: boomtopic") {
                ("500 Internal Server Error", "{}".to_string())
            } else if text.contains("practice question on this topic: slowtopic") {
                std::thread::sleep(Duration::from_millis(1500));
                let quiz = r#"{"question":"Slow quiz?","options":["A","B"],"answer_index":0,"explanation":"A."}"#;
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":quiz}}],"usage":{"completion_tokens":30}}).to_string())
            } else if text.contains("practice question on this topic: channels") {
                let quiz = r#"{"question":"What does a send on a full buffered channel do?","options":["Blocks","Panics"],"answer_index":0,"explanation":"It waits for a receiver."}"#;
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":quiz}}],"usage":{"completion_tokens":30}}).to_string())
            } else if text.contains("concept diagram on this topic: queues") {
                let g = r#"{"nodes":[{"id":"p","label":"producer"},{"id":"q","label":"bounded queue"},{"id":"w","label":"worker"}],"edges":[{"from":"p","to":"q","kind":"sends"},{"from":"q","to":"w","kind":"feeds"}]}"#;
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":g}}],"usage":{"completion_tokens":30}}).to_string())
            } else if text.contains("You are now the Hiring Interviewer") {
                // Slow on purpose: the persona is saved before this reply lands, and a test that
                // answers on the persona alone races it (the 2026-12-01 flake).
                std::thread::sleep(Duration::from_millis(1500));
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":"INTERVIEW-Q: what fails when a new variant is added?"}}],"usage":{"completion_tokens":12}}).to_string())
            } else if text.contains("Candidate answer") {
                let grade = r#"{"grade":"solid","misconception_shape":"","feedback":"Correct: the never-typed default fails to compile.","trigger_words":["exhaustiveness check"],"avoid":"it catches stuff","say":"the compiler proves every variant is handled","story":"Events grew a variant. assertNever made the missing branch a compile error."}"#;
                ("200 OK", serde_json::json!({"choices":[{"message":{"content":grade}}],"usage":{"completion_tokens":40}}).to_string())
            } else {
                ("200 OK", r#"{"choices":[{"message":{"content":"Check `Number.isInteger(cents)` first."}}],"usage":{"completion_tokens":7}}"#.to_string())
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    url
}
