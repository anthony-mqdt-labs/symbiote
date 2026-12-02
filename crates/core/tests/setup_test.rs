//! LLM setup flow: `llm::probe` lists a server's models; a dead port fails fast.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use symbiote_core::llm;

/// Minimal OpenAI-compatible server: `GET /v1/models` only (trimmed from daemon_e2e's fake_llm).
fn fake_models_server() -> String {
    fake_server(r#"{"object":"list","data":[{"id":"qwen3:8b"},{"id":"llama3.2"}]}"#.to_string())
}

fn fake_server(models: String) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let (status, body) = if req.starts_with("GET /v1/models ") {
                ("200 OK", models.as_str())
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
fn presets_are_the_local_servers() {
    let ids: Vec<&str> = llm::PRESETS.iter().map(|p| p.0).collect();
    assert_eq!(ids, ["spark", "spark-chatgpt", "ollama", "lmstudio"]);
    let url = |id: &str| llm::PRESETS.iter().find(|p| p.0 == id).unwrap().2;
    assert_eq!(url("spark"), "http://127.0.0.1:8095/v1");
    // spark's hosted-provider proxy (`spark run openai`); Detect missed it in user test #1.
    assert_eq!(url("spark-chatgpt"), "http://127.0.0.1:8102/v1");
    assert_eq!(url("ollama"), "http://127.0.0.1:11434/v1");
    assert_eq!(url("lmstudio"), "http://127.0.0.1:1234/v1");
}

#[test]
fn probe_caps_model_id_length() {
    let long = "é".repeat(500);
    let url = fake_server(format!(r#"{{"data":[{{"id":"{long}"}}]}}"#));
    let ids = llm::probe(&url).unwrap();
    assert_eq!(ids[0].chars().count(), 64);
}

#[test]
fn pick_model_error_caps_ids() {
    let body = serde_json::json!({"data":[{"id": "m".repeat(500)}]});
    let e = llm::pick_model(Some(&"c".repeat(500)), &body).unwrap_err();
    assert!(!e.contains(&"m".repeat(65)) && !e.contains(&"c".repeat(65)), "{e}");
    assert!(e.contains(&"m".repeat(64)), "{e}");
}
