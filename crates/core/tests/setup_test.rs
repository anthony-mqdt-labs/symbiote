//! LLM setup flow: `llm::probe` lists a server's models; a dead port fails fast.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use symbiote_core::llm;

/// Minimal OpenAI-compatible server: `GET /v1/models` only (trimmed from daemon_e2e's fake_llm).
fn fake_models_server() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let (status, body) = if req.starts_with("GET /v1/models ") {
                ("200 OK", r#"{"object":"list","data":[{"id":"qwen3:8b"},{"id":"llama3.2"}]}"#)
            } else {
                ("404 Not Found", "{}")
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    url
}

#[test]
fn probe_lists_served_models() {
    let url = fake_models_server();
    assert_eq!(llm::probe(&url).unwrap(), vec!["qwen3:8b".to_string(), "llama3.2".to_string()]);
    // A trailing slash (as an operator might paste) is tolerated.
    assert_eq!(llm::probe(&format!("{url}/")).unwrap().len(), 2);
}

#[test]
fn probe_closed_port_errs_quickly() {
    // Bind then drop: the port is free and nothing listens.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let start = Instant::now();
    let err = llm::probe(&format!("http://127.0.0.1:{port}/v1")).unwrap_err();
    assert!(!err.is_empty());
    assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
}

#[test]
fn presets_are_the_three_local_servers() {
    let ids: Vec<&str> = llm::PRESETS.iter().map(|p| p.0).collect();
    assert_eq!(ids, ["spark", "ollama", "lmstudio"]);
    let url = |id: &str| llm::PRESETS.iter().find(|p| p.0 == id).unwrap().2;
    assert_eq!(url("spark"), "http://127.0.0.1:8095/v1");
    assert_eq!(url("ollama"), "http://127.0.0.1:11434/v1");
    assert_eq!(url("lmstudio"), "http://127.0.0.1:1234/v1");
}
