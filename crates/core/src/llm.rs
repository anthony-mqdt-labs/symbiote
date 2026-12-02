//! Tier 1 client: any OpenAI-compatible endpoint (default: local spark on :8095).
//! Contract: 500ms health on boot, 15s per interactive request. Classifies failures so the
//! daemon can flip to Tier 0 (timeout, or ≥2 consecutive 5xx/429/transport errors).

use crate::util::log;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Shared abort flag. Setting it makes an in-flight compile drop its response promptly.
pub type Cancel = Arc<AtomicBool>;
pub fn new_cancel() -> Cancel {
    Arc::new(AtomicBool::new(false))
}

pub const HEALTH_TIMEOUT: Duration = Duration::from_millis(500);

/// Output cap and deadline for one request.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub max_tokens: u32,
    pub timeout: Duration,
}

/// Focus-region replies: ≤15 lines, so 700 tokens and the spec's 15s are plenty.
pub const CHAT: Budget = Budget { max_tokens: 700, timeout: Duration::from_secs(15) };
/// JIT track/slice compilation returns JSON with stub, test and solution files; 700 tokens
/// truncated it. Deviation from ARCHITECTURE.md's flat 15s: no model writes that much in 15s.
const COMPILE_MAX_TOKENS: u32 = 8000;

/// Conservative throughput assumption for the plan provider (40 tok/s was an optimistic
/// measurement on this host). The deadline tracks the output cap instead of a fixed 180s,
/// so a slower model cannot trip a deadline that the request itself makes impossible.
const COMPILE_EXPECTED_TOKENS_PER_S: f64 = 15.0;
const COMPILE_EXTRA_S: u64 = 60; // prompt processing + SSE tail

/// Deadline for one compile request. `SYMBIOTE_COMPILE_TIMEOUT_S` overrides the derived
/// default (e.g. after measuring a different provider on this machine). Values below the
/// interactive 15s budget are ignored.
pub fn compile_budget() -> Budget {
    compile_budget_with(None)
}

/// `compile_budget()` with a config override (`llm.compile_timeout_s`), which beats the env
/// override and the derived default. Values below 15s are ignored at every layer.
pub fn compile_budget_with(override_s: Option<u64>) -> Budget {
    let env = || std::env::var("SYMBIOTE_COMPILE_TIMEOUT_S").ok().and_then(|s| s.trim().parse::<u64>().ok());
    let timeout = override_s
        .filter(|&s| s >= 15)
        .or_else(|| env().filter(|&s| s >= 15))
        .unwrap_or_else(|| {
            (COMPILE_MAX_TOKENS as f64 / COMPILE_EXPECTED_TOKENS_PER_S).ceil() as u64
                + COMPILE_EXTRA_S
        });
    Budget { max_tokens: COMPILE_MAX_TOKENS, timeout: Duration::from_secs(timeout) }
}

#[derive(Clone)]
pub struct LlmConfig {
    pub url: String,
    pub model: Option<String>,
    key: Option<String>,
    /// Selected `Endpoint::id`, or `None` for the legacy env/default endpoint.
    endpoint: Option<String>,
}

/// Hand-written so `{:?}` can never print the key (a derive would).
impl std::fmt::Debug for LlmConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmConfig")
            .field("url", &self.url)
            .field("model", &self.model)
            .field("key", &if self.key.is_some() { "set" } else { "unset" })
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

pub fn config() -> LlmConfig {
    let url = std::env::var("SYMBIOTE_LLM_URL").unwrap_or_else(|_| "http://127.0.0.1:8095/v1".into());
    LlmConfig {
        url: url.trim_end_matches('/').to_string(),
        model: std::env::var("SYMBIOTE_LLM_MODEL").ok().filter(|s| !s.is_empty()),
        key: std::env::var("SYMBIOTE_LLM_KEY").ok().filter(|s| !s.is_empty()),
        endpoint: None,
    }
}

/// Runtime client settings from the effective config. A selected allowlist endpoint wins; its key
/// comes from the env var it names (read now, never stored in `Config`). No selection, or an id not
/// in the list, keeps the legacy env behaviour of `config()`.
pub fn config_from(settings: &crate::model::LlmSettings) -> LlmConfig {
    let Some(ep) = settings.selected.as_ref().and_then(|id| settings.endpoints.iter().find(|e| &e.id == id)) else {
        return config();
    };
    LlmConfig {
        url: ep.url.trim_end_matches('/').to_string(),
        model: ep.model.clone(),
        key: ep.key_env.as_deref().and_then(|v| std::env::var(v).ok()).filter(|s| !s.is_empty()),
        endpoint: Some(ep.id.clone()),
    }
}

impl LlmConfig {
    /// Loggable view: presence of the key, never its value.
    pub fn describe(&self) -> Value {
        json!({
            "endpoint": self.endpoint.as_deref().unwrap_or("legacy-env"),
            "url": self.url, "model": self.model,
            "api_key": if self.key.is_some() { "set" } else { "unset" },
        })
    }
}

#[derive(Debug)]
pub struct LlmError {
    pub timeout: bool,
    /// 5xx, 429 (e.g. a ChatGPT-plan usage window ran out) or transport — counts toward the
    /// 2-strike flip to Tier 0. Other 4xx do not.
    pub transient: bool,
    pub message: String,
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into()
}

fn cancelled() -> LlmError {
    LlmError { timeout: true, transient: false, message: "cancelled: switched to Tier 0".into() }
}

fn classify(e: ureq::Error) -> LlmError {
    match e {
        ureq::Error::Timeout(_) => LlmError { timeout: true, transient: true, message: "timeout".into() },
        ureq::Error::StatusCode(c) => LlmError { timeout: false, transient: c >= 500 || c == 429, message: format!("http {c}") },
        other => LlmError { timeout: false, transient: true, message: other.to_string() },
    }
}

/// Local OpenAI-compatible servers the Settings card can detect and select: (id, label, url).
pub const PRESETS: &[(&str, &str, &str)] = &[
    ("spark", "spark", "http://127.0.0.1:8095/v1"),
    ("spark-chatgpt", "spark (ChatGPT plan)", "http://127.0.0.1:8102/v1"),
    ("ollama", "Ollama", "http://127.0.0.1:11434/v1"),
    ("lmstudio", "LM Studio", "http://127.0.0.1:1234/v1"),
];

/// `GET {url}/models` within the health timeout, no key.
fn get_models(url: &str, key: Option<&str>) -> Result<Value, LlmError> {
    let mut req = agent(HEALTH_TIMEOUT).get(format!("{}/models", url.trim_end_matches('/')));
    if let Some(k) = key {
        req = req.header("Authorization", format!("Bearer {k}"));
    }
    req.call().map_err(classify).and_then(|mut r| r.body_mut().read_json::<Value>().map_err(classify))
}

/// Settings-card "Detect": the model ids a server serves. No key is sent, so call it only with
/// a preset URL or one already in the operator's config. Logs nothing (the caller logs counts).
pub fn probe(url: &str) -> Result<Vec<String>, String> {
    let body = get_models(url, None).map_err(|e| e.message)?;
    Ok(body["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(cap_id)).collect())
}

/// A model id is server-controlled text headed for logs and the UI: first 64 chars only.
pub fn cap_id(id: &str) -> String {
    id.chars().take(64).collect()
}

/// `GET /models`. Returns the model to use (configured, else the first served).
pub fn health(cfg: &LlmConfig) -> Result<String, LlmError> {
    let start = Instant::now();
    let res = get_models(&cfg.url, cfg.key.as_deref());
    let out = res.and_then(|body| pick_model(cfg.model.as_deref(), &body).map_err(|message| LlmError { timeout: false, transient: false, message }));
    // Log the final verdict and why: a reachable endpoint serving the wrong model is a failure the
    // operator must be able to see (recovery probes otherwise fail silently while offline).
    // `detail` keeps the precise transport error; the learner sees `reason` in plain words.
    let detail = out.as_ref().err().map(|e| e.message.clone());
    let out = out.map_err(|e| LlmError { message: plain_reason(&cfg.url, &e.message), ..e });
    log("info", "health_check", json!({"component_checked": "llm", "pass": out.is_ok(), "reason": out.as_ref().err().map(|e| e.message.clone()), "detail": detail, "latency_ms": start.elapsed().as_millis() as u64}));
    out
}

/// A health failure as a sentence naming `host:port`. Unrecognized errors pass through unchanged
/// (including pick_model's "model X is not served" message).
pub fn plain_reason(url: &str, technical: &str) -> String {
    let at = url.split("://").last().unwrap_or(url).split('/').next().unwrap_or(url);
    let t = technical.to_lowercase();
    if t.contains("refused") || t == "connection failed" {
        format!("Nothing is listening at {at}")
    } else if t.contains("host not found") || t.contains("dns") || t.contains("resolve") {
        format!("Can't find the server {at} (check the address)")
    } else if t.contains("timeout") || t.contains("timed out") {
        format!("The server at {at} didn't answer in time")
    } else if t == "http 401" || t == "http 403" {
        format!("The server at {at} rejected the API key")
    } else if t == "http 404" {
        format!("The server at {at} has no OpenAI-compatible /v1/models")
    } else {
        technical.to_string()
    }
}

/// The configured model must actually be served, or every chat request 404s while the UI claims
/// Tier 1 (seen with Ollama: config `qwen3.5`, served id `qwen3.5:0.8b-mlx`). No model configured
/// → the first served id. An empty list proves nothing (some providers don't list): trust config.
pub fn pick_model(configured: Option<&str>, models_body: &Value) -> Result<String, String> {
    let served: Vec<&str> = models_body["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).collect();
    match configured {
        Some(m) if served.is_empty() || served.contains(&m) => Ok(m.to_string()),
        Some(m) => Err(format!("model {:?} is not served by this endpoint (served: {})", cap_id(m), served.iter().take(8).map(|s| cap_id(s)).collect::<Vec<_>>().join(", "))),
        None => served.first().map(|s| s.to_string()).ok_or_else(|| "no models served".into()),
    }
}

#[derive(Debug)]
pub struct ChatOut {
    pub text: String,
    pub completion_tokens: u64,
    pub total_ms: u64,
}

pub fn chat(cfg: &LlmConfig, model: &str, request_id: &str, budget: Budget, messages: &[(&str, String)], cancel: &Cancel) -> Result<ChatOut, LlmError> {
    let msgs: Vec<Value> = messages.iter().map(|(r, c)| json!({"role": r, "content": c})).collect();
    let prompt_chars: usize = messages.iter().map(|(_, c)| c.len()).sum();
    log("info", "inference_dispatched", json!({"request_id": request_id, "model": model, "prompt_tokens_est": prompt_chars / 4, "max_tokens": budget.max_tokens, "timeout_ms": budget.timeout.as_millis() as u64}));
    let start = Instant::now();
    let mut req = agent(budget.timeout).post(format!("{}/chat/completions", cfg.url));
    if let Some(k) = &cfg.key {
        req = req.header("Authorization", format!("Bearer {k}"));
    }
    // Read in chunks so a Tier 0 flip can abort a long compile between reads instead of
    // leaving the HTTP request running until its (minutes-long) budget expires.
    let res = req
        .send_json(json!({"model": model, "messages": msgs, "temperature": 0.3, "max_tokens": budget.max_tokens}))
        .map_err(classify)
        .and_then(|mut r| {
            let mut reader = r.body_mut().as_reader();
            let mut body = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return Err(cancelled());
                }
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                    Err(e) => return Err(LlmError { timeout: false, transient: true, message: e.to_string() }),
                }
                if body.len() > 8 * 1024 * 1024 {
                    return Err(LlmError { timeout: false, transient: false, message: "response too large".into() });
                }
            }
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            serde_json::from_slice::<Value>(&body).map_err(|e| LlmError { timeout: false, transient: false, message: e.to_string() })
        });
    let total_ms = start.elapsed().as_millis() as u64;
    match res {
        Ok(body) => {
            let text = body["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().to_string();
            let completion_tokens = body["usage"]["completion_tokens"].as_u64().unwrap_or(0);
            log("info", "inference_received", json!({"request_id": request_id, "completion_tokens": completion_tokens, "total_ms": total_ms}));
            Ok(ChatOut { text, completion_tokens, total_ms })
        }
        Err(e) => {
            log("error", "backend_error", json!({"request_id": request_id, "error_class": if e.timeout { "timeout" } else if e.transient { "transient" } else { "client" }, "message": e.message}));
            Err(e)
        }
    }
}

/// The SYMBIOTE_PROMPT block from PROMPT.md, compiled in so the binary is self-contained.
pub fn system_prompt() -> &'static str {
    const DOC: &str = include_str!("../../../PROMPT.md");
    let start = DOC.find("```markdown\n").map(|i| i + 12).unwrap_or(0);
    let end = DOC.rfind("```").filter(|&e| e > start).unwrap_or(DOC.len());
    &DOC[start..end]
}

/// Hard Interaction Rule 1, enforced rather than trusted: ≤15 prose lines (code fences exempt).
pub fn clamp_focus(text: &str) -> String {
    let (mut out, mut prose, mut in_code, mut cut) = (vec![], 0, false, false);
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            out.push(line);
            continue;
        }
        if !in_code && !line.trim().is_empty() {
            prose += 1;
            if prose > 15 {
                cut = true;
                continue;
            }
        }
        out.push(line);
    }
    if in_code {
        out.push("```");
    }
    let mut s = out.join("\n");
    if cut {
        s.push_str("\n…");
    }
    s
}

/// First balanced `{...}` object in a model reply.
pub fn extract_json(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let mut depth = 0;
    let (mut in_str, mut esc) = (false, false);
    for (i, ch) in text[start..].char_indices() {
        match ch {
            _ if esc => esc = false,
            '\\' if in_str => esc = true,
            '"' => in_str = !in_str,
            '{' if !in_str => depth += 1,
            '}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&text[start..start + i + 1]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_reason_names_the_endpoint() {
        let u = "http://127.0.0.1:8095/v1";
        assert_eq!(super::plain_reason(u, "io: Connection refused (os error 61)"), "Nothing is listening at 127.0.0.1:8095");
        assert_eq!(super::plain_reason(u, "timeout"), "The server at 127.0.0.1:8095 didn't answer in time");
        assert_eq!(super::plain_reason(u, "http 401"), "The server at 127.0.0.1:8095 rejected the API key");
        assert_eq!(super::plain_reason(u, "http 404"), "The server at 127.0.0.1:8095 has no OpenAI-compatible /v1/models");
        assert_eq!(super::plain_reason("https://api.example.com/v1", "host not found"), "Can't find the server api.example.com (check the address)");
        let served = "model \"x\" is not served by this endpoint (served: y)";
        assert_eq!(super::plain_reason(u, served), served);
    }

    #[test]
    fn configured_model_must_be_served() {
        let body = serde_json::json!({"data":[{"id":"qwen3.5:0.8b-mlx"},{"id":"llama3"}]});
        assert_eq!(pick_model(None, &body).unwrap(), "qwen3.5:0.8b-mlx");
        assert_eq!(pick_model(Some("llama3"), &body).unwrap(), "llama3");
        let e = pick_model(Some("qwen3.5"), &body).unwrap_err();
        assert!(e.contains("qwen3.5") && e.contains("qwen3.5:0.8b-mlx"), "{e}");
        assert!(pick_model(None, &serde_json::json!({"data":[]})).is_err());
        assert_eq!(pick_model(Some("x"), &serde_json::json!({"data":[]})).unwrap(), "x", "unlisted providers: trust config");
    }

    use super::*;

    #[test]
    fn usage_limit_429_counts_toward_offline_flip() {
        assert!(classify(ureq::Error::StatusCode(429)).transient, "plan usage exhausted → Tier 0, not an error loop");
        assert!(classify(ureq::Error::StatusCode(503)).transient);
        assert!(!classify(ureq::Error::StatusCode(400)).transient);
        let compile = compile_budget();
        assert!(compile.max_tokens > CHAT.max_tokens && compile.timeout > CHAT.timeout);
        // 8000 tokens at 15 tok/s + 60s headroom ≈ 10 minutes, not the old 180s.
        assert!(compile.timeout.as_secs() >= 594);
    }

    #[test]
    fn cancel_aborts_an_in_flight_response() {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut req = [0u8; 8192];
            let _ = s.read(&mut req);
            let full = br#"{"choices":[{"message":{"content":"late"}}],"usage":{"completion_tokens":1}}"#;
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n", full.len()).as_bytes());
            let _ = s.write_all(&full[..full.len() / 2]); // first half streams immediately
            let _ = s.flush();
            std::thread::sleep(Duration::from_millis(500)); // tail arrives after the caller cancels
            let _ = s.write_all(&full[full.len() / 2..]);
        });
        let cfg = LlmConfig { url, model: Some("m".into()), key: None, endpoint: None };
        let cancel = new_cancel();
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            flag.store(true, Ordering::SeqCst);
        });
        let start = Instant::now();
        let err = chat(&cfg, "m", "cancel-test", Budget { max_tokens: 100, timeout: Duration::from_secs(10) }, &[], &cancel).unwrap_err();
        assert!(err.message.contains("cancelled"), "{}", err.message);
        // Aborts at the first body boundary, not after the 594s compile budget.
        assert!(start.elapsed() < Duration::from_secs(2), "abort took {:?}", start.elapsed());
    }

    #[test]
    fn prompt_block_extracted() {
        let p = system_prompt();
        assert!(p.starts_with("# SYMBIOTE"));
        assert!(!p.contains("```markdown"));
    }

    #[test]
    fn clamp_counts_prose_only() {
        let long: String = (0..20).map(|i| format!("line {i}\n")).collect();
        let c = clamp_focus(&long);
        assert!(c.contains("line 14") && !c.contains("line 15") && c.ends_with('…'));
        let code = format!("```go\n{}```\nok", (0..30).map(|i| format!("x{i}\n")).collect::<String>());
        assert_eq!(clamp_focus(&code), code);
    }

    #[test]
    fn json_extraction() {
        let v = extract_json("Sure! {\"grade\":\"solid\",\"note\":\"a } in {str}\"} trailing").unwrap();
        assert_eq!(v["grade"], "solid");
        assert!(extract_json("no json").is_none());
    }
}
