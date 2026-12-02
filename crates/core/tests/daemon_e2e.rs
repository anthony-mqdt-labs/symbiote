//! Tracer bullet: zsh hook event → daemon → typed UI object updates, against the real binary.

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
const TOOLCHAIN_WAIT_S: u64 = 120;

const BIN: &str = env!("CARGO_BIN_EXE_symbiote");

struct Daemon {
    child: Child,
    root: PathBuf,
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

fn workspace(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("sym-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn spawn(root: &Path, llm_url: &str) -> Daemon {
    spawn_with(root, llm_url, &[])
}

fn spawn_with(root: &Path, llm_url: &str, extra: &[(&str, String)]) -> Daemon {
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

struct Ui {
    w: UnixStream,
    r: BufReader<UnixStream>,
}

impl Ui {
    fn connect(root: &Path) -> Self {
        let w = UnixStream::connect(sock_path(root)).unwrap();
        w.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let mut ui = Ui { r: BufReader::new(w.try_clone().unwrap()), w };
        ui.send(r#"{"type":"hello","role":"ui"}"#);
        ui
    }

    fn send(&mut self, line: &str) {
        self.w.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    /// Read messages until one satisfies `pred`, or panic after `secs`.
    fn until(&mut self, secs: u64, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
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

fn emit(root: &Path, cmd: &str, exit: i32) {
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
fn toolchain(track: &str) -> bool {
    // Every tool the track's probe AND static checks run: the gate also runs the static checks
    // (the TS track needs `tsc`, not just `bun` — release run 46698092218).
    let tools: &[(&str, &str)] = match track {
        "go" => &[("go", "version")],
        "ts" => &[("bun", "--version"), ("tsc", "--version")],
        "rust" => &[("cargo", "--version")],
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

const OFFLINE_LABEL: &str = "No assistant connected — drills and probes still work. Connect one in Settings ⚙";

fn tasks(v: &Value) -> bool {
    v["type"] == "set_tasks"
}

#[test]
fn tier0_terminal_event_to_ui_objects() {
    if !toolchain("ts") {
        return;
    }
    let root = workspace("t0");
    let _d = spawn(&root, "http://127.0.0.1:9/v1"); // nothing listens: Tier 0
    let mut ui = Ui::connect(&root);

    let mode = ui.until(5, "mode", |v| v["type"] == "mode");
    assert_eq!(mode["offline"], true);
    assert_eq!(mode["label"], OFFLINE_LABEL);
    let picker = ui.until(5, "track picker", |v| v["type"] == "track_picker");
    let ids: Vec<&str> = picker["tracks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["go", "rust", "ts"], "recommended track first");
    assert_eq!(picker["allow_custom"], false, "no free-form brief while offline");

    // An unknown track while offline fails fast with the spec's exact message.
    ui.send(r#"{"type":"start_track","track":"haskell"}"#);
    let p = ui.until(5, "fail-fast", |v| v["type"] == "track_picker" && !v["message"].is_null());
    assert_eq!(p["message"], "No pre-built track for 'haskell' and LLM is offline. Start spark or set SYMBIOTE_LLM_URL.");

    ui.send(r#"{"type":"start_track","track":"ts"}"#);
    let t = ui.until(TOOLCHAIN_WAIT_S, "slice 00 red", |v| tasks(v) && v["slice_id"] == "00-anchor" && v["probe_status"] == "red");
    assert!(t["lesson"].as_str().unwrap().contains("integer cents"), "Tier 0 shows the structured lesson");
    assert!(root.join("src/money.ts").exists() && root.join("src/money.test.ts").exists());
    assert!(root.join(".symbiote/slices/00-anchor.toml").exists());

    // Same failure twice → stall → mentor hint + stderr pointer pinned to the Task List.
    emit(&root, "bun test src/money.test.ts", 1);
    ui.until(TOOLCHAIN_WAIT_S, "first red run", |v| tasks(v) && v["steps"][0]["done"] == true && v["probe_status"] == "red");
    emit(&root, "bun test src/money.test.ts", 1);
    let stalled = ui.until(30, "stall hint", |v| tasks(v) && !v["hint"].is_null());
    assert!(stalled["hint"].as_str().unwrap().contains("Number.isInteger"));
    let state: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap()).unwrap();
    assert_eq!(state["consecutive_same_err"], 2);
    assert_eq!(state["persona"], "mentor");
    let stream = std::fs::read_to_string(root.join(".symbiote/stream.jsonl")).unwrap();
    assert!(stream.contains(r#""event":"stall_detected""#));

    // The learner fixes the code; the hook reports a run; the daemon re-probes and goes green.
    let sol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/ts/slices/00-anchor/solution/src/money.ts");
    std::fs::copy(sol, root.join("src/money.ts")).unwrap();
    // A stray broken file fails static checks while the probe is green; removing it and
    // re-running the (already green) probe must re-check and complete the slice.
    std::fs::write(root.join("src/stray.ts"), "export const x: number = 'nope';\n").unwrap();
    emit(&root, "bun test src/money.test.ts", 0);
    ui.until(60, "checks fail on stray file", |v| tasks(v) && v["probe_status"] == "green" && v["static_checks"].as_array().unwrap().iter().any(|c| c["status"] == "fail"));
    std::fs::remove_file(root.join("src/stray.ts")).unwrap();
    emit(&root, "bun test src/money.test.ts", 0);
    // complete_slice pushes the card, then the unlocked drill.
    let card = ui.until(30, "glossary card", |v| v["type"] == "upsert_glossary" && !v["story"].is_null());
    let quiz = ui.until(5, "drill unlocked", |v| v["type"] == "push_quiz" && !v["quiz"].is_null());
    assert_eq!(quiz["quiz"]["kind"], "drill");
    assert!(card["terms"].as_array().unwrap().iter().any(|t| t["term"] == "Integer cents"));
    assert!(std::fs::read_to_string(root.join(".symbiote/glossary.md")).unwrap().contains("**Integer cents**"));
    let events = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap();
    assert!(events.contains(r#""event":"slice_pass""#) && events.contains(r#""interval_days":1"#));

    // Answer with the authored index (the widget shuffles; the wire carries the original).
    let id = quiz["quiz"]["id"].as_str().unwrap().to_string();
    ui.send(&format!(r#"{{"type":"quiz_answer","quiz_id":"{id}","choice":1}}"#));
    let res = ui.until(5, "quiz result", |v| v["type"] == "quiz_result");
    assert_eq!(res["correct"], true);

    // App restart: a fresh UI replays both the quiz and its answer, and a stale resend
    // from the old UI cannot grade the same concept twice.
    let before = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap();
    let mut ui2 = Ui::connect(&root);
    ui2.until(5, "replayed quiz", |v| v["type"] == "push_quiz" && v["quiz"]["id"].as_str() == Some(id.as_str()));
    let replay = ui2.until(5, "replayed answer", |v| v["type"] == "quiz_result" && v["quiz_id"].as_str() == Some(id.as_str()));
    assert_eq!(replay["correct"], true);
    ui2.send(&format!(r#"{{"type":"quiz_answer","quiz_id":"{id}","choice":1}}"#));
    ui2.until(5, "duplicate answer ignored", |v| v["type"] == "quiz_result" && v["quiz_id"].as_str() == Some(id.as_str()));
    std::thread::sleep(Duration::from_millis(300));
    let after = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap();
    assert_eq!(before.matches(r#""event":"drill_pass""#).count(), after.matches(r#""event":"drill_pass""#).count());

    ui.send(r#"{"type":"advance"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice 01 materialized", |v| tasks(v) && v["slice_id"] == "01-discriminated-union" && v["probe_status"] == "red");
    assert!(std::fs::read_to_string(root.join(".symbiote/blueprint.json")).unwrap().contains(r#""status": "fog""#));

    // Logging contract: structured JSONL with the required fields.
    let day = std::fs::read_dir(root.join("logs/symbiote-daemon")).unwrap().next().unwrap().unwrap().path();
    let first: Value = serde_json::from_str(std::fs::read_to_string(day).unwrap().lines().next().unwrap()).unwrap();
    for k in ["ts", "level", "component", "event", "session_id", "pid"] {
        assert!(!first[k].is_null(), "log line missing {k}");
    }
}

/// A check failing on an unrelated file must recover from the next save alone — no third probe.
#[test]
fn static_checks_converge_after_save_without_reprobe() {
    if !toolchain("ts") {
        return;
    }
    let root = workspace("recheck");
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.send(r#"{"type":"start_track","track":"ts"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice 00 red", |v| tasks(v) && v["slice_id"] == "00-anchor" && v["probe_status"] == "red");
    solve(&root, "00-anchor", "src/money.ts");
    std::fs::write(root.join("src/stray.ts"), "export const x: number = 'nope';\n").unwrap();
    emit(&root, "bun test src/money.test.ts", 0);
    ui.until(30, "checks fail on stray file", |v| tasks(v) && v["probe_status"] == "green" && v["static_checks"].as_array().unwrap().iter().any(|c| c["status"] == "fail"));

    // Only a file save: the debounced watcher marks a re-check pending, the tick runs it.
    std::fs::remove_file(root.join("src/stray.ts")).unwrap();
    ui.until(30, "checks pass after save", |v| v["type"] == "upsert_glossary" && !v["story"].is_null());
    let state: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap()).unwrap();
    assert_eq!(state["slice_complete"], true);
    assert!(state["static_status"].as_array().unwrap().iter().all(|c| c["status"] == "pass"));
}

/// Cold return offers one warmup drill, then drops it when the (overridden) 90s budget expires.
#[test]
fn cold_return_warmup_expires_after_budget() {
    let root = workspace("warmup");
    let track_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/ts");
    let stale = symbiote_core::util::iso(symbiote_core::util::now_ms() - 8 * 86_400_000);
    let state = serde_json::json!({
        "track": "ts",
        "track_dir": track_dir.to_string_lossy(),
        "capstone": "event-ledger",
        "slice_id": "00-anchor",
        "ring": 0,
        "llm_mode": "tier0_offline",
        "probe_status": "green",
        "last_probe_ts": stale,
        "probe_cmd": "bun test src/money.test.ts",
        "last_green_probe_cmd": "bun test src/money.test.ts",
        "passed_slices": ["00-anchor"],
        "slice_complete": true,
    });
    std::fs::create_dir_all(root.join(".symbiote")).unwrap();
    std::fs::write(root.join(".symbiote/state.json"), serde_json::to_string_pretty(&state).unwrap()).unwrap();
    let _d = spawn_with(&root, "http://127.0.0.1:9/v1", &[("SYMBIOTE_WARMUP_TIMEOUT_S", "1".into())]);
    let mut ui = Ui::connect(&root);
    let warm = ui.until(30, "warmup drill", |v| v["type"] == "push_quiz" && v["quiz"]["kind"].as_str() == Some("warmup"));
    assert_eq!(warm["quiz"]["id"], "00-anchor:warmup");
    ui.until(30, "stale warmup cleared", |v| v["type"] == "push_quiz" && v["quiz"].is_null());
    let stream = std::fs::read_to_string(root.join(".symbiote/stream.jsonl")).unwrap();
    assert!(stream.contains(r#""event":"warmup_started""#) && stream.contains(r#""event":"warmup_expired""#));
}

/// Minimal OpenAI-compatible server. Flip `up` to false to simulate spark dying mid-session.
fn fake_llm(up: Arc<AtomicBool>) -> String {
    fake_llm_counting(up, Arc::new(AtomicUsize::new(0)))
}

/// Same server; `drills` counts every practice-question (Drill) request it receives. The
/// `slowtopic` drill replies after 1.5s; the `boomtopic` drill answers 500.
fn fake_llm_counting(up: Arc<AtomicBool>, drills: Arc<AtomicUsize>) -> String {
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

#[test]
fn tier1_focus_then_mid_session_fallback() {
    if !toolchain("ts") {
        return;
    }
    let root = workspace("t1");
    let up = Arc::new(AtomicBool::new(true));
    let _d = spawn(&root, &fake_llm(up.clone()));
    let mut ui = Ui::connect(&root);
    let mode = ui.until(5, "mode", |v| v["type"] == "mode");
    assert_eq!(mode["offline"], false);
    assert_eq!(mode["label"], "tier1 · fake-model");

    ui.send(r#"{"type":"start_track","track":"ts"}"#);
    let red = ui.until(TOOLCHAIN_WAIT_S, "slice red", |v| tasks(v) && v["probe_status"] == "red");
    assert!(red["lesson"].is_null(), "Tier 1 teaches in the Focus Region, not the Tier 0 lesson");

    // Hint ladder (user test #1): in Tier 1 the first /hint is the assistant's nudge only; the
    // authored hint (often the whole fix) appears on the second /hint.
    ui.send(r#"{"type":"input","text":"/hint"}"#);
    let t1 = ui.until(5, "tasks after first /hint", tasks);
    assert!(t1["hint"].is_null(), "first /hint must not reveal the authored hint: {}", t1["hint"]);
    let f = ui.until(20, "focus answer", |v| v["type"] == "set_focus" && v["busy"] == false && v["text"].as_str().unwrap_or("").contains("Number.isInteger"));
    assert!(f["text"].as_str().unwrap().lines().count() <= 15);
    ui.send(r#"{"type":"input","text":"/hint"}"#);
    ui.until(5, "authored hint on second /hint", |v| tasks(v) && !v["hint"].is_null());

    // spark goes away: two consecutive 5xx → Tier 0, chat disabled.
    up.store(false, Ordering::SeqCst);
    ui.send(r#"{"type":"input","text":"why is it red?"}"#);
    ui.until(20, "first failure surfaced", |v| v["type"] == "set_focus" && v["text"].as_str().unwrap_or("").contains("failed"));
    ui.send(r#"{"type":"input","text":"still red?"}"#);
    let off = ui.until(20, "fallback", |v| v["type"] == "mode" && v["offline"] == true);
    assert_eq!(off["label"], OFFLINE_LABEL);
    let state: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap()).unwrap();
    assert_eq!(state["llm_mode"], "tier0_offline");
}

fn solve(root: &Path, slice: &str, file: &str) {
    let sol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/ts/slices").join(slice).join("solution").join(file);
    std::fs::copy(sol, root.join(file)).unwrap();
}

/// Layer 2 LSP counts reach the Task List; a fluent ring-1 green earns one interview question
/// (WORKFLOW.md persona 4) while the anchor slice and stalled slices never do.
#[test]
fn tier1_lsp_diag_and_auto_interviewer() {
    if !toolchain("ts") {
        return;
    }
    let root = workspace("t1i");
    let _d = spawn(&root, &fake_llm(Arc::new(AtomicBool::new(true))));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"ts"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice 00 red", |v| tasks(v) && v["slice_id"] == "00-anchor" && v["probe_status"] == "red");

    // What the Neovim shim sends (one line per connection).
    let mut nv = UnixStream::connect(sock_path(&root)).unwrap();
    writeln!(nv, r#"{{"type":"lsp_diag","path":"src/money.ts","errors":2}}"#).unwrap();
    drop(nv);
    let t = ui.until(10, "lsp errors on card", |v| tasks(v) && !v["lsp_errors"].as_array().unwrap().is_empty());
    assert_eq!(t["lsp_errors"][0], "src/money.ts: 2 errors");
    assert!(std::fs::read_to_string(root.join(".symbiote/stream.jsonl")).unwrap().contains(r#""event":"lsp_diag""#));
    let mut nv = UnixStream::connect(sock_path(&root)).unwrap();
    writeln!(nv, r#"{{"type":"lsp_diag","path":"src/money.ts","errors":0}}"#).unwrap();
    drop(nv);
    ui.until(10, "lsp errors cleared", |v| tasks(v) && v["lsp_errors"].as_array().unwrap().is_empty());

    // Ring 0 anchor: green → supervisor review, not an interview.
    solve(&root, "00-anchor", "src/money.ts");
    emit(&root, "bun test src/money.test.ts", 0);
    ui.until(TOOLCHAIN_WAIT_S, "drill 00", |v| v["type"] == "push_quiz" && !v["quiz"].is_null());
    let state: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap()).unwrap();
    assert_ne!(state["persona"], "interviewer", "never interview on the anchor slice");
    ui.send(r#"{"type":"advance"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice 01 red", |v| tasks(v) && v["slice_id"] == "01-discriminated-union" && v["probe_status"] == "red");

    // Ring 1, green on the first run → interviewer.
    solve(&root, "01-discriminated-union", "src/events.ts");
    emit(&root, "bun test src/events.test.ts", 0);
    ui.until(TOOLCHAIN_WAIT_S, "drill 01", |v| v["type"] == "push_quiz" && !v["quiz"].is_null());
    let t = Instant::now();
    loop {
        let state: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap()).unwrap();
        if state["persona"] == "interviewer" {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(10), "fluent green should switch to the interviewer, got {}", state["persona"]);
        std::thread::sleep(Duration::from_millis(100));
    }
    // Answer only once the question is on screen: the persona is saved before the question
    // reply lands, and input before that is an ordinary question, not an answer.
    ui.until(20, "interview question shown", |v| v["type"] == "set_focus" && v["busy"] == false && v["text"].as_str().unwrap_or("").contains("INTERVIEW-Q"));
    // The next free-form input is graded as the answer.
    ui.send(r#"{"type":"input","text":"Exhaustive switch with assertNever catches new variants at compile time."}"#);
    ui.until(20, "graded feedback", |v| v["type"] == "set_focus" && v["text"].as_str().unwrap_or("").contains("never-typed"));
    let events = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap();
    assert!(events.contains(r#""event":"mock_grade""#) && events.contains(r#""grade":"solid""#));
}

#[test]
fn control_reply_goes_to_requester_and_aid_needs_flag() {
    let root = workspace("ctl");
    // Aids default on now: the operator turns them off explicitly for this test.
    std::fs::write(root.join("config.toml"), "[flags]\ngenerative_aids = false\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    let cfg = ui.until(5, "config_changed on hello", |v| v["type"] == "config_changed");
    assert_eq!(cfg["config"]["flags"]["generative_aids"], false);

    // A control client that never says hello still gets its own reply.
    let s = UnixStream::connect(sock_path(&root)).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let mut agent = Ui { r: BufReader::new(s.try_clone().unwrap()), w: s };
    agent.send(r#"{"type":"control","req_id":"r1","source":"agent","op":{"op":"get"}}"#);
    let res = agent.until(5, "control_result", |v| v["type"] == "control_result");
    assert_eq!(res["req_id"], "r1");
    assert_eq!(res["ok"], true);
    assert_eq!(res["config"]["version"], 1);

    // A socket client cannot claim the operator role to flip a flag (spoofable-role regression).
    agent.send(r#"{"type":"control","req_id":"r3","source":"operator","op":{"op":"set","key":"flags.education","value":true}}"#);
    let res = agent.until(5, "control_result r3", |v| v["type"] == "control_result" && v["req_id"] == "r3");
    assert_eq!(res["ok"], false, "socket request claimed operator and was believed: {res}");

    // generative_aids is off in this test's config: an injected aid is refused and never reaches the UI.
    agent.send(r#"{"type":"control","req_id":"r2","source":"agent","op":{"op":"inject_aid","aid":{"id":"a1","title":"t","kind":"steps","payload":["x"]}}}"#);
    let res = agent.until(5, "control_result r2", |v| v["type"] == "control_result" && v["req_id"] == "r2");
    assert_eq!(res["ok"], false);
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(600) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(v["type"], "push_aid", "aid leaked with flag off");
            assert_ne!(v["type"], "control_result", "control reply was broadcast to the UI");
        }
    }
    assert!(!root.join(".symbiote").read_dir().unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("aid")));
}

#[test]
fn config_hot_reload_and_bad_edit_keeps_previous() {
    let root = workspace("cfg");
    let cfg = root.join("config.toml");
    // Start from an explicit off (education defaults on now) so the edit is a real change.
    std::fs::write(&cfg, "[flags]\neducation = false\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    let first = ui.until(5, "config on hello", |v| v["type"] == "config_changed");
    assert_eq!(first["config"]["flags"]["education"], false);

    // Operator edits the file: the daemon picks it up on its tick and broadcasts.
    std::fs::write(&cfg, "# operator\n[flags]\neducation = true\n").unwrap();
    let changed = ui.until(12, "config_changed after edit", |v| v["type"] == "config_changed" && v["config"]["flags"]["education"] == true);
    assert_eq!(changed["config"]["version"], 1);

    // A broken edit is rejected: no broadcast, daemon alive, previous config still effective.
    std::thread::sleep(Duration::from_millis(1100)); // distinct mtime
    std::fs::write(&cfg, "[flags\neducation = true\n").unwrap();
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_secs(7) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(v["type"], "config_changed", "bad config was applied: {v}");
        }
    }
    ui.send(r#"{"type":"control","req_id":"g","op":{"op":"get"}}"#);
    // The UI connection is also a valid requester; the reply comes to it.
    let res = ui.until(5, "control_result after bad edit", |v| v["type"] == "control_result");
    assert_eq!(res["config"]["flags"]["education"], true, "previous good config must stay live");
}

#[test]
fn map_and_practice_are_flag_gated_ephemeral_aids() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("map");
    std::fs::write(root.join("config.toml"), "flags = { architecture_map = true, education = true }\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1"); // Tier 0: both must work without AI
    let mut ui = Ui::connect(&root);
    ui.until(5, "track picker", |v| v["type"] == "track_picker");
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice 00", |v| tasks(v) && v["slice_id"] == "00-anchor");
    let events = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default();

    ui.send(r#"{"type":"show_map"}"#);
    let map = ui.until(10, "map aid", |v| v["type"] == "push_aid" && v["aid"]["id"] == "map");
    assert_eq!(map["aid"]["kind"], "diagram");
    let nodes: Vec<&str> = map["aid"]["payload"]["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert!(nodes.contains(&"queue/validate.go"), "graph built from the learner's files: {nodes:?}");

    // Tier 0 Practice must never show the slice's evidence-bearing drill (audit H1): it shows the
    // authored practice-only item instead.
    ui.send(r#"{"type":"practice","topic":null}"#);
    let p = ui.until(10, "practice aid", |v| v["type"] == "push_aid" && v["aid"]["id"] == "practice");
    // Offline Practice shows the slice's authored practice-only item (never the graded drill).
    assert_eq!(p["aid"]["kind"], "drill", "Tier 0 practice uses the authored practice item: {p}");
    assert!(!p.to_string().contains("errors.Is(err, ErrMissingID)"), "graded drill leaked into practice: {p}");

    // Ephemeral: nothing about aids lands in the control plane or the evidence log.
    assert_eq!(std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default(), events);
    assert!(!std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap().contains("validate.go\",\"label"));
}

#[test]
fn map_is_ignored_with_flag_off() {
    let root = workspace("mapoff");
    // The map defaults on now: the operator turns it off explicitly.
    std::fs::write(root.join("config.toml"), "[flags]\narchitecture_map = false\neducation = false\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.until(5, "track picker", |v| v["type"] == "track_picker");
    ui.send(r#"{"type":"show_map"}"#);
    ui.send(r#"{"type":"practice","topic":null}"#);
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(1500) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(v["type"], "push_aid", "aid pushed with flags off");
        }
    }
}

#[test]
fn tier1_assistant_aid_is_stripped_and_flag_gated_and_drill_is_practice() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("aid1");
    let cfg = root.join("config.toml");
    // Start with aids explicitly off (they default on now); the test turns them on mid-run.
    std::fs::write(&cfg, "[flags]\ngenerative_aids = false\n").unwrap();
    let up = Arc::new(AtomicBool::new(true));
    let _d = spawn(&root, &fake_llm(up));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice", |v| tasks(v) && v["slice_id"] == "00-anchor");

    // Flag off: the block is still stripped from the Focus text and nothing is pinned.
    ui.send(r#"{"type":"input","text":"aid-demo"}"#);
    let f = ui.until(20, "focus", |v| v["type"] == "set_focus" && v["busy"] == false && v["text"].as_str().unwrap_or("").contains("Pinned the shape"));
    assert!(!f["text"].as_str().unwrap().contains("symbiote-aid"), "fence leaked into Focus: {f}");
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(800) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(v["type"], "push_aid", "model reply pushed an aid with generative_aids off: {v}");
        }
    }
    assert!(!std::fs::read_to_string(root.join(".symbiote/state.json")).unwrap().contains("guard first"), "aid payload persisted");

    std::fs::write(&cfg, "flags = { generative_aids = true, education = true }\n").unwrap();
    ui.until(12, "flags on", |v| v["type"] == "config_changed" && v["config"]["flags"]["generative_aids"] == true);
    ui.send(r#"{"type":"input","text":"aid-demo"}"#);
    // Provenance: model-chosen ids/titles are marked so they can't pose as system cards.
    let a = ui.until(20, "assistant aid", |v| v["type"] == "push_aid" && v["aid"]["id"] == "ai-a9");
    assert!(a["aid"]["title"].as_str().unwrap().ends_with("(assistant)"), "{a}");
    assert_eq!(a["aid"]["kind"], "steps");
    // One assistant card per slice (user test #1: cards on ~3 of 4 asks crowded the dock).
    ui.send(r#"{"type":"input","text":"aid-demo"}"#);
    ui.until(20, "second reply", |v| v["type"] == "set_focus" && v["busy"] == false);
    assert!(aids_for(&mut ui, "ai-a9", 1_500).is_empty(), "second assistant card on the same slice");

    let events = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default();
    ui.send(r#"{"type":"input","text":"/drill channels"}"#);
    let d = ui.until(20, "practice drill", |v| v["type"] == "push_aid" && v["aid"]["kind"] == "drill");
    assert_eq!(d["aid"]["payload"]["question"], "What does a send on a full buffered channel do?");
    assert_eq!(std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default(), events, "practice wrote evidence");
}

#[test]
fn selecting_an_allowlisted_endpoint_switches_tier_live() {
    let root = workspace("sel");
    let _d = spawn(&root, "http://127.0.0.1:9/v1"); // legacy env points nowhere: Tier 0
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier0", |v| v["type"] == "mode" && v["offline"] == true);
    let url = fake_llm(Arc::new(AtomicBool::new(true)));
    std::fs::write(root.join("config.toml"), format!("[llm]\nselected = \"fake\"\nendpoints = [{{ id = \"fake\", url = \"{url}\" }}]\n")).unwrap();
    let m = ui.until(15, "tier1 after selecting the endpoint", |v| v["type"] == "mode" && v["offline"] == false);
    assert_eq!(m["label"], "tier1 · fake-model");
}

#[test]
fn tier1_map_gets_a_commentary_note_beside_the_deterministic_diagram() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("mapnote");
    std::fs::write(root.join("config.toml"), "flags = { architecture_map = true }\n").unwrap();
    let _d = spawn(&root, &fake_llm(Arc::new(AtomicBool::new(true))));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice", |v| tasks(v) && v["slice_id"] == "00-anchor");
    ui.send(r#"{"type":"show_map"}"#);
    ui.until(10, "map diagram", |v| v["type"] == "push_aid" && v["aid"]["id"] == "map");
    let n = ui.until(20, "map notes", |v| v["type"] == "push_aid" && v["aid"]["id"] == "map-notes");
    assert_eq!(n["aid"]["kind"], "steps");
    assert!(n["aid"]["payload"][0].as_str().unwrap().contains("validate.go"));
}

#[test]
fn aids_vanish_on_daemon_restart() {
    let root = workspace("restart");
    std::fs::write(root.join("config.toml"), "flags = { generative_aids = true }\n").unwrap();
    let mut d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.until(5, "hello", |v| v["type"] == "config_changed");
    ui.send(r#"{"type":"control","req_id":"i","op":{"op":"inject_aid","aid":{"id":"keep-me","title":"t","kind":"steps","payload":["x"]}}}"#);
    ui.until(5, "aid pushed", |v| v["type"] == "push_aid" && v["aid"]["id"] == "keep-me");
    let _ = d.child.kill();
    let _ = d.child.wait();
    std::mem::forget(d); // keep the workspace; the second daemon's guard cleans it up
    let _d2 = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui2 = Ui::connect(&root);
    ui2.until(5, "hello after restart", |v| v["type"] == "config_changed");
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(1500) {
        line.clear();
        if ui2.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            assert!(!line.contains("keep-me"), "aid survived a restart: {line}");
        }
    }
    let dir = std::fs::read_dir(root.join(".symbiote")).unwrap();
    for e in dir.flatten().filter(|e| e.path().is_file()) {
        assert!(!std::fs::read_to_string(e.path()).unwrap_or_default().contains("keep-me"), "aid persisted in {:?}", e.path());
    }
}

#[test]
fn offline_mode_carries_the_health_reason() {
    let root = workspace("reason");
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    let m = ui.until(5, "mode", |v| v["type"] == "mode");
    assert_eq!(m["offline"], true);
    assert_eq!(m["label"], OFFLINE_LABEL);
    assert_eq!(m["reason"], "Nothing is listening at 127.0.0.1:9", "Tier 0 must say why, in plain words: {m}");
    // The precise transport error stays in the log for diagnosis.
    assert!(daemon_logs(&root).contains(r#""detail":"io: "#), "technical reason logged");
}

/// Collect every `push_aid` with this id for `ms` milliseconds.
fn aids_for(ui: &mut Ui, id: &str, ms: u64) -> Vec<Value> {
    let t = Instant::now();
    let mut out = Vec::new();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(ms) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["type"] == "push_aid" && v["aid"]["id"] == id {
                out.push(v);
            }
        }
    }
    out
}

#[test]
fn double_map_click_walks_once_and_an_empty_project_still_answers() {
    let root = workspace("mapdouble");
    std::fs::write(root.join("config.toml"), "flags = { architecture_map = true }\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.until(5, "track picker", |v| v["type"] == "track_picker");
    // One write, two requests: the second arrives while the first walk is in flight.
    ui.send("{\"type\":\"show_map\"}\n{\"type\":\"show_map\"}");
    let maps = aids_for(&mut ui, "map", 2000);
    assert_eq!(maps.len(), 1, "exactly one map aid: {maps:?}");
    assert_eq!(maps[0]["aid"]["kind"], "steps", "no source files: a plain message, not silence: {}", maps[0]);
    assert!(maps[0].to_string().contains("No Go, Rust or TypeScript files found in this project."), "{}", maps[0]);
    let logs = daemon_logs(&root);
    assert_eq!(logs.matches(r#""event":"map_build_started""#).count(), 1, "one walk");
    assert!(logs.contains(r#""reason":"in_flight""#), "second click logged as ignored");
    // Cleared when the map arrived: a later click walks again.
    ui.send(r#"{"type":"show_map"}"#);
    assert_eq!(aids_for(&mut ui, "map", 1500).len(), 1);
}

#[test]
fn over_long_file_names_are_dropped_not_the_whole_map() {
    let root = workspace("maplong");
    std::fs::write(root.join("config.toml"), "flags = { architecture_map = true }\n").unwrap();
    std::fs::write(root.join("main.go"), "package main\n").unwrap();
    std::fs::write(root.join(format!("{}.go", "a".repeat(125))), "package main\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.until(5, "track picker", |v| v["type"] == "track_picker");
    ui.send(r#"{"type":"show_map"}"#);
    let map = ui.until(10, "map aid", |v| v["type"] == "push_aid" && v["aid"]["id"] == "map");
    assert_eq!(map["aid"]["kind"], "diagram");
    let ids: Vec<&str> = map["aid"]["payload"]["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["main.go"], "the over-long label is dropped, the rest stays");
}

fn daemon_logs(root: &Path) -> String {
    std::fs::read_dir(root.join("logs/symbiote-daemon")).unwrap().flatten().map(|f| std::fs::read_to_string(f.path()).unwrap_or_default()).collect()
}

fn drill_step(t: &Value) -> Option<bool> {
    t["steps"].as_array().unwrap().iter().find(|s| s["text"].as_str().unwrap().starts_with("Drill:")).map(|s| s["done"] == true)
}

/// A red probe started from the UI button shows the failure on the card (Tier 0 has no other
/// view of it); the drill step appears only once green and ticks when the quiz is answered; the
/// next slice's card says the previous one is done.
#[test]
fn ui_probe_red_shows_failure_and_drill_step_follows_green() {
    if !toolchain("ts") {
        return;
    }
    let root = workspace("redcard");
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.send(r#"{"type":"start_track","track":"ts"}"#);
    let t = ui.until(TOOLCHAIN_WAIT_S, "slice 00 red", |v| tasks(v) && v["slice_id"] == "00-anchor" && v["probe_status"] == "red");
    assert_eq!(drill_step(&t), None, "no drill step while red: {t}");

    ui.send(r#"{"type":"run_probe"}"#);
    let red = ui.until(TOOLCHAIN_WAIT_S, "red probe on card", |v| tasks(v) && v["steps"][0]["done"] == true && v["probe_status"] == "red");
    assert!(red["stderr_pointer"].as_str().is_some_and(|p| !p.trim().is_empty()), "the red is visible on the card: {red}");
    assert!(red["hint"].is_null(), "one red run is not a stall");
    assert_eq!(drill_step(&red), None, "no drill step while red: {red}");

    solve(&root, "00-anchor", "src/money.ts");
    ui.send(r#"{"type":"run_probe"}"#);
    let green = ui.until(TOOLCHAIN_WAIT_S, "green", |v| tasks(v) && v["probe_status"] == "green");
    assert!(green["stderr_pointer"].is_null(), "cleared on green: {green}");
    let quiz = ui.until(TOOLCHAIN_WAIT_S, "drill unlocked", |v| v["type"] == "push_quiz" && v["quiz"]["kind"] == "drill");
    let id = quiz["quiz"]["id"].as_str().unwrap().to_string();
    ui.send(&format!(r#"{{"type":"quiz_answer","quiz_id":"{id}","choice":1}}"#));
    ui.until(10, "drill step ticked", |v| tasks(v) && drill_step(v) == Some(true));

    ui.send(r#"{"type":"advance"}"#);
    let next = ui.until(TOOLCHAIN_WAIT_S, "slice 01", |v| tasks(v) && v["slice_id"] == "01-discriminated-union" && v["probe_status"] == "red" && v["notice"].is_string());
    let n = next["notice"].as_str().unwrap();
    assert!(n.starts_with("Slice 00-anchor done ✓ — next: ") && n.contains(next["goal"].as_str().unwrap()), "advance is announced: {n}");
    ui.send(r#"{"type":"run_probe"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "notice cleared on next probe", |v| tasks(v) && v["slice_id"] == "01-discriminated-union" && v["steps"][0]["done"] == true && v["notice"].is_null());
}

/// Practice with no slice pushes nothing (no numbered apology) and logs why.
#[test]
fn practice_without_a_track_pushes_no_aid() {
    let root = workspace("pracnone");
    std::fs::write(root.join("config.toml"), "flags = { education = true }\n").unwrap();
    let _d = spawn(&root, "http://127.0.0.1:9/v1");
    let mut ui = Ui::connect(&root);
    ui.until(5, "track picker", |v| v["type"] == "track_picker");
    ui.send(r#"{"type":"practice","topic":null}"#);
    let t = Instant::now();
    let mut line = String::new();
    while t.elapsed() < Duration::from_millis(1500) {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            assert!(!line.contains(r#""type":"push_aid""#), "no aid without a slice: {line}");
        }
    }
    assert!(daemon_logs(&root).contains("no_slice"), "practice_ignored logged with its reason");
}

#[test]
fn diagram_command_pins_an_education_diagram_only_with_flag() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("ediag");
    std::fs::write(root.join("config.toml"), "[flags]\neducation = true\n").unwrap();
    let _d = spawn(&root, &fake_llm(Arc::new(AtomicBool::new(true))));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice", |v| tasks(v) && v["slice_id"] == "00-anchor");
    let events = std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default();
    ui.send(r#"{"type":"input","text":"/diagram queues"}"#);
    let d = ui.until(20, "education diagram", |v| v["type"] == "push_aid" && v["aid"]["kind"] == "diagram");
    assert_eq!(d["aid"]["id"], "concept");
    assert_eq!(d["aid"]["payload"]["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(std::fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default(), events);
}

#[test]
fn side_requests_never_touch_the_focus_busy_state() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("side");
    std::fs::write(root.join("config.toml"), "[flags]\narchitecture_map = true\n").unwrap();
    let _d = spawn(&root, &fake_llm(Arc::new(AtomicBool::new(true))));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice", |v| tasks(v) && v["slice_id"] == "00-anchor");
    std::thread::sleep(Duration::from_millis(1500)); // let kickoff traffic settle
    let mut line = String::new();
    while ui.r.read_line(&mut line).is_ok_and(|n| n > 0) { line.clear(); }
    ui.send(r#"{"type":"show_map"}"#);
    let t = Instant::now();
    let mut notes = false;
    while t.elapsed() < Duration::from_secs(20) && !notes {
        line.clear();
        if ui.r.read_line(&mut line).is_ok_and(|n| n > 0) {
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_ne!(v["type"], "set_focus", "a map request touched the learner's Focus/busy state: {v}");
            notes = v["type"] == "push_aid" && v["aid"]["id"] == "map-notes";
        }
    }
    assert!(notes, "map notes never arrived");
}

/// Starts the go track against a counting fake LLM with education on; returns once 00 is live.
fn go_tier1_edu(tag: &str) -> (Daemon, Ui, Arc<AtomicUsize>, PathBuf) {
    let root = workspace(tag);
    std::fs::write(root.join("config.toml"), "[flags]\neducation = true\n").unwrap();
    let drills = Arc::new(AtomicUsize::new(0));
    let d = spawn(&root, &fake_llm_counting(Arc::new(AtomicBool::new(true)), drills.clone()));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    ui.send(r#"{"type":"start_track","track":"go"}"#);
    ui.until(TOOLCHAIN_WAIT_S, "slice", |v| tasks(v) && v["slice_id"] == "00-anchor");
    (d, ui, drills, root)
}

/// B1: one education request in flight; further Practice / drill requests while a drill is
/// outstanding are ignored. A backend error on a drill falls back to the authored item and never
/// drops the session to Tier 0 by itself.
#[test]
fn one_education_request_in_flight_and_drill_errors_fall_back() {
    if !toolchain("go") {
        return;
    }
    let (_d, mut ui, drills, root) = go_tier1_edu("edu1");
    ui.send("{\"type\":\"input\",\"text\":\"/drill slowtopic\"}\n{\"type\":\"input\",\"text\":\"/drill slowtopic\"}\n{\"type\":\"practice\",\"topic\":null}");
    let aids = aids_for(&mut ui, "practice", 4000);
    assert_eq!(drills.load(Ordering::SeqCst), 1, "exactly one drill request reached the model");
    assert_eq!(aids.len(), 1, "exactly one practice aid: {aids:?}");
    assert_eq!(aids[0]["aid"]["payload"]["question"], "Slow quiz?");
    assert!(daemon_logs(&root).contains(r#""event":"edu_ignored""#), "ignored requests are logged");

    // Error → authored fallback, twice; still Tier 1 afterwards and the slot is free again.
    for _ in 0..2 {
        ui.send(r#"{"type":"input","text":"/drill boomtopic"}"#);
        let p = ui.until(20, "fallback practice", |v| v["type"] == "push_aid" && v["aid"]["id"] == "practice");
        assert_eq!(p["aid"]["title"], "Practice: sentinel-errors", "authored fallback: {p}");
    }
    ui.send(r#"{"type":"input","text":"/drill channels"}"#);
    let q = ui.until(20, "model drill after errors", |v| v["type"] == "push_aid" && v["aid"]["id"] == "practice");
    assert_eq!(q["aid"]["title"], "Practice (assistant)", "drill errors must not drop to Tier 0: {q}");
}

/// B2: the Practice button uses the slice's authored item even in Tier 1; `/drill <topic>` asks the model.
#[test]
fn practice_button_uses_the_authored_item_in_tier1() {
    if !toolchain("go") {
        return;
    }
    let (_d, mut ui, drills, _root) = go_tier1_edu("edu2");
    ui.send(r#"{"type":"practice","topic":null}"#);
    let p = ui.until(10, "authored practice", |v| v["type"] == "push_aid" && v["aid"]["id"] == "practice");
    assert!(p["aid"]["payload"]["question"].as_str().unwrap().starts_with("Validate returns fmt.Errorf(\"validate: %v\", ErrMissingID)"), "go/00 [practice].question: {p}");
    assert_eq!(p["aid"]["title"], "Practice: sentinel-errors");
    assert_eq!(drills.load(Ordering::SeqCst), 0, "no model drill for the Practice button");
    ui.send(r#"{"type":"input","text":"/drill channels"}"#);
    let q = ui.until(20, "model drill", |v| v["type"] == "push_aid" && v["aid"]["id"] == "practice");
    assert_eq!(q["aid"]["title"], "Practice (assistant)");
    assert_eq!(q["aid"]["payload"]["question"], "What does a send on a full buffered channel do?");
}

/// Stall → one practice offer per slice per daemon run; a third identical red does not re-offer.
#[test]
fn stall_offers_practice_once_per_slice() {
    if !toolchain("go") {
        return;
    }
    let (_d, mut ui, _drills, root) = go_tier1_edu("edu3");
    let probe = "go test -run TestValidate ./queue/";
    emit(&root, probe, 1);
    ui.until(TOOLCHAIN_WAIT_S, "first red", |v| tasks(v) && v["steps"][0]["done"] == true && v["probe_status"] == "red");
    emit(&root, probe, 1);
    let mut offers = aids_for(&mut ui, "practice-offer", 15_000);
    emit(&root, probe, 1);
    offers.extend(aids_for(&mut ui, "practice-offer", 8_000));
    assert_eq!(offers.len(), 1, "exactly one offer: {offers:?}");
    assert_eq!(daemon_logs(&root).matches(r#""event":"stall_detected""#).count(), 2, "both later reds stalled");
}

/// No practice offer for the slice a cold return landed on.
#[test]
fn no_practice_offer_after_a_cold_return() {
    if !toolchain("go") {
        return;
    }
    let root = workspace("edu4");
    std::fs::write(root.join("config.toml"), "[flags]\neducation = true\n").unwrap();
    let track_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/go");
    let probe = "go test -run TestValidate ./queue/";
    let stale = symbiote_core::util::iso(symbiote_core::util::now_ms() - 8 * 86_400_000);
    let state = serde_json::json!({
        "track": "go", "track_dir": track_dir.to_string_lossy(), "capstone": "x", "slice_id": "00-anchor",
        "ring": 0, "llm_mode": "tier0_offline", "probe_status": "red", "last_probe_ts": stale, "probe_cmd": probe,
    });
    std::fs::create_dir_all(root.join(".symbiote")).unwrap();
    std::fs::write(root.join(".symbiote/state.json"), serde_json::to_string_pretty(&state).unwrap()).unwrap();
    // A real learner project: the scaffold plus slice 00's red stub, so the probes fail on a test.
    copy_tree(&track_dir.join("scaffold"), &root);
    copy_tree(&track_dir.join("slices/00-anchor/files"), &root);
    let _d = spawn(&root, &fake_llm(Arc::new(AtomicBool::new(true))));
    let mut ui = Ui::connect(&root);
    ui.until(5, "tier1", |v| v["type"] == "mode" && v["offline"] == false);
    // Let the cold-return warmup probe finish, then fail the same way repeatedly (spaced like a
    // learner re-running the probe; overlapping runs are dropped as in-flight duplicates).
    std::thread::sleep(Duration::from_secs(4));
    for _ in 0..3 {
        emit(&root, probe, 1);
        std::thread::sleep(Duration::from_secs(3));
    }
    let offers = aids_for(&mut ui, "practice-offer", 5_000);
    let logs = daemon_logs(&root);
    assert!(logs.contains(r#""event":"cold_return""#) && logs.contains(r#""event":"stall_detected""#), "the test must cold-return and stall");
    assert!(offers.is_empty(), "no offer after a cold return: {offers:?}");
}

fn copy_tree(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&dst).unwrap();
            copy_tree(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}
