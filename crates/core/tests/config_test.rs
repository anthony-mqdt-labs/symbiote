//! Config loader (ARCHITECTURE-NEXT §1): defaults → YAML file, validated; a bad file is an Err.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use symbiote_core::config;
use symbiote_core::model::Config;

fn tmp_file(contents: Option<&str>) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir()
        .join(format!("sym-config-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("config.yaml");
    if let Some(c) = contents {
        std::fs::write(&p, c).unwrap();
    }
    p
}

fn load_str(s: &str) -> Result<Config, String> {
    let p = tmp_file(Some(s));
    let r = config::load(&p);
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
    r
}

/// Asserts the reject happened and its reason names `needle`.
fn rejects(yaml: &str, needle: &str) {
    match load_str(yaml) {
        Ok(c) => panic!("expected reject ({needle}), got {c:?}"),
        Err(e) => assert!(e.contains(needle), "reason {e:?} should mention {needle:?}"),
    }
}

const EP: &str = "llm:\n  endpoints:\n    - id: local\n      url: http://127.0.0.1:8102/v1\n";

#[test]
fn missing_file_gives_defaults_with_flags_off() {
    let c = config::load(&tmp_file(None)).unwrap();
    assert_eq!(c, Config::default());
    assert!(!c.flags.generative_aids && !c.flags.architecture_map && !c.flags.education);
}

#[test]
fn empty_file_gives_defaults() {
    assert_eq!(load_str("").unwrap(), Config::default());
    assert_eq!(load_str("# only a comment\n").unwrap(), Config::default());
}

#[test]
fn valid_file_with_comments_loads() {
    let c = load_str(
        "# operator config\nversion: 1\nflags:\n  education: true  # on\nllm:\n  endpoints:\n    - id: local\n      url: http://127.0.0.1:8102/v1\n      model: qwen\n    - id: cloud-1\n      url: https://api.example.com/v1\n      key_env: EXAMPLE_API_KEY\n  selected: cloud-1\n  compile_timeout_s: 60\nui:\n  font: Menlo\nlog_level: debug\n",
    )
    .unwrap();
    assert!(c.flags.education && !c.flags.generative_aids);
    assert_eq!(c.llm.endpoints.len(), 2);
    assert_eq!(c.llm.endpoints[1].key_env.as_deref(), Some("EXAMPLE_API_KEY"));
    assert_eq!(c.llm.selected.as_deref(), Some("cloud-1"));
    assert_eq!(c.llm.compile_timeout_s, Some(60));
    assert_eq!(c.ui.font.as_deref(), Some("Menlo"));
    assert_eq!(c.log_level, "debug");
}

#[test]
fn unknown_key_rejected() {
    rejects("flags:\n  educaton: true\n", "educaton");
}

#[test]
fn bad_version_rejected() {
    rejects("version: 2\n", "version");
}

#[test]
fn bad_log_level_rejected() {
    rejects("log_level: verbose\n", "log_level");
}

#[test]
fn url_with_query_or_fragment_rejected() {
    // A key in ?api_key= would otherwise reach logs, ConfigChanged and ControlResult (audit M4).
    rejects("llm:\n  endpoints:\n    - id: a\n      url: https://example.com/v1?api_key=sk-secret\n", "url");
    rejects("llm:\n  endpoints:\n    - id: a\n      url: https://example.com/v1#sk-secret\n", "url");
}

#[test]
fn type_errors_do_not_quote_the_value() {
    for (yaml, secret) in [("ui:\n  font: [sk-secret-value]\n", "sk-secret-value"), ("version: sk-secret-value\n", "sk-secret-value"), ("llm:\n  compile_timeout_s: sk-987654321\n", "sk-987654321")] {
        match load_str(yaml) {
            Ok(c) => panic!("expected reject, got {c:?}"),
            Err(e) => assert!(!e.contains(secret), "error quoted the value: {e}"),
        }
    }
}

#[test]
fn url_with_userinfo_rejected() {
    rejects("llm:\n  endpoints:\n    - id: a\n      url: https://user:pass@example.com/v1\n", "url");
}

#[test]
fn ftp_url_rejected() {
    rejects("llm:\n  endpoints:\n    - id: a\n      url: ftp://example.com/\n", "url");
}

#[test]
fn duplicate_ids_rejected() {
    rejects(
        "llm:\n  endpoints:\n    - id: a\n      url: http://x/\n    - id: a\n      url: http://y/\n",
        "duplicate",
    );
}

#[test]
fn bad_id_rejected() {
    rejects("llm:\n  endpoints:\n    - id: Bad Id\n      url: http://x/\n", "id");
}

#[test]
fn selected_not_in_list_rejected() {
    rejects(&format!("{EP}  selected: nope\n"), "selected");
}

#[test]
fn short_timeout_rejected() {
    rejects("llm:\n  compile_timeout_s: 5\n", "compile_timeout_s");
}

#[test]
fn bad_key_env_rejected() {
    rejects("llm:\n  endpoints:\n    - id: a\n      url: http://x/\n      key_env: sk-live-123\n", "key_env");
}

#[test]
fn oversized_file_rejected() {
    let big = format!("# {}\n", "x".repeat(70 * 1024));
    rejects(&big, "KiB");
}

#[test]
fn rejects_never_panic() {
    for junk in ["{{{{", "version: [1", "- a\n- b\n", "flags: 7\n", "\u{0}\u{1}", "ui:\n  font: \"a\\u0007b\"\n"] {
        let r = std::panic::catch_unwind(|| load_str(junk));
        assert!(matches!(r, Ok(Err(_))), "{junk:?} should be a clean Err");
    }
}

// ── TEMPLATE + write_template (settings surface) ───────────────────────────

#[test]
fn template_loads_as_defaults() {
    // Every preset is commented out, so a fresh file changes nothing.
    assert_eq!(load_str(config::TEMPLATE).unwrap(), Config::default());
}

#[test]
fn template_mentions_presets_and_key_env() {
    for needle in ["http://127.0.0.1:8095/v1", "http://127.0.0.1:11434/v1", "http://127.0.0.1:1234/v1", "key_env", "model:"] {
        assert!(config::TEMPLATE.contains(needle), "template should mention {needle}");
    }
}

#[test]
fn template_with_ollama_uncommented_is_valid() {
    let text = config::TEMPLATE
        .replace("  endpoints: []", "  endpoints:")
        .replace("  #  - id: ollama\n  #    url: http://127.0.0.1:11434/v1\n", "    - id: ollama\n      url: http://127.0.0.1:11434/v1\n")
        .replace("  # selected: ollama", "  selected: ollama");
    let c = load_str(&text).unwrap();
    assert_eq!(c.llm.endpoints.len(), 1);
    assert_eq!(c.llm.endpoints[0].url, "http://127.0.0.1:11434/v1");
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
    assert!(!c.flags.generative_aids && !c.flags.architecture_map && !c.flags.education);
}

#[test]
fn write_template_creates_0600_with_parents() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp_file(None).parent().unwrap().to_path_buf();
    let p = dir.join("nested").join("config.yaml");
    config::write_template(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), config::TEMPLATE);
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn write_template_never_overwrites() {
    let p = tmp_file(Some("# mine\nflags:\n  education: true\n"));
    let before = std::fs::read(&p).unwrap();
    let err = config::write_template(&p).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&p).unwrap(), before);
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}
