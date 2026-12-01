//! Live check of the guided Tier 1 setup against a real local server. Ignored by default:
//!   SYMBIOTE_LIVE_URL=http://127.0.0.1:11555/v1 cargo test -p symbiote-core --test live_setup -- --ignored
//! probe → use_endpoint (TOML write) → a real daemon hot-loads it into Tier 1.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};
use symbiote_core::daemon::sock_path;
use symbiote_core::model::Endpoint;
use symbiote_core::{config, llm};

#[test]
#[ignore]
fn probe_then_use_endpoint_reaches_tier1() {
    let url = std::env::var("SYMBIOTE_LIVE_URL").expect("set SYMBIOTE_LIVE_URL");
    let models = llm::probe(&url).expect("server reachable");
    assert!(!models.is_empty(), "server has no models");

    let root = std::env::temp_dir().join(format!("sym-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let cfg = root.join("config.toml");
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_symbiote"))
        .args(["daemon", "--root"]).arg(&root)
        .env("SYMBIOTE_CONFIG", &cfg).env("SYMBIOTE_LOG_DIR", root.join("logs")).env("SYMBIOTE_LLM_URL", "http://127.0.0.1:9/v1")
        .spawn().unwrap();
    let t = Instant::now();
    let s = loop {
        if let Ok(s) = UnixStream::connect(sock_path(&root)) { break s; }
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    };
    s.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    let mut w = s.try_clone().unwrap();
    w.write_all(b"{\"type\":\"hello\",\"role\":\"ui\"}\n").unwrap();

    // The operator's click: no config file yet → template-based file with the endpoint selected.
    config::use_endpoint(&cfg, &Endpoint { id: "ollama".into(), url: url.clone(), model: None, key_env: None }).unwrap();
    let text = std::fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("# ") && text.contains("selected = \"ollama\""), "template comments kept and endpoint selected");

    let mut r = BufReader::new(s);
    let mut line = String::new();
    let t = Instant::now();
    let mut ok = false;
    while t.elapsed() < Duration::from_secs(15) {
        line.clear();
        if r.read_line(&mut line).is_ok_and(|n| n > 0) && line.contains("\"type\":\"mode\"") && line.contains("\"offline\":false") {
            ok = true;
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&root);
    assert!(ok, "daemon never reached Tier 1 after use_endpoint");
}
