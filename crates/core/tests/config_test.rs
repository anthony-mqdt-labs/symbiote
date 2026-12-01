//! Config loader (ARCHITECTURE-NEXT §1): defaults → TOML file, validated; a bad file is an Err.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use symbiote_core::config;
use symbiote_core::model::Config;

fn tmp_file(contents: Option<&str>) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir()
        .join(format!("sym-config-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("config.toml");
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
fn rejects(toml: &str, needle: &str) {
    match load_str(toml) {
        Ok(c) => panic!("expected reject ({needle}), got {c:?}"),
        Err(e) => assert!(e.contains(needle), "reason {e:?} should mention {needle:?}"),
    }
}

#[test]
fn missing_file_gives_defaults_with_flags_off() {
    let c = config::load(&tmp_file(None)).unwrap();
    assert_eq!(c, Config::default());
    assert!(!c.flags.generative_aids && !c.flags.architecture_map && !c.flags.education);
}

#[test]
fn default_path_is_toml() {
    // Only meaningful when the harness hasn't overridden the path.
    if std::env::var_os("SYMBIOTE_CONFIG").is_none() {
        assert!(config::path().ends_with("symbiote/config.toml"), "{:?}", config::path());
    }
}

#[test]
fn empty_file_gives_defaults() {
    assert_eq!(load_str("").unwrap(), Config::default());
    assert_eq!(load_str("# only a comment\n").unwrap(), Config::default());
}

#[test]
fn valid_file_with_comments_loads() {
    let c = load_str(
        "# operator config\nversion = 1\nlog_level = \"debug\"\n[flags]\neducation = true  # on\n[llm]\nselected = \"cloud-1\"\ncompile_timeout_s = 60\n[[llm.endpoints]]\nid = \"local\"\nurl = \"http://127.0.0.1:8102/v1\"\nmodel = \"qwen\"\n[[llm.endpoints]]\nid = \"cloud-1\"\nurl = \"https://api.example.com/v1\"\nkey_env = \"EXAMPLE_API_KEY\"\n[ui]\nfont = \"Menlo\"\n",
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
    rejects("[flags]\neducaton = true\n", "educaton");
}

#[test]
fn bad_version_rejected() {
    rejects("version = 2\n", "version");
}

#[test]
fn bad_log_level_rejected() {
    rejects("log_level = \"verbose\"\n", "log_level");
}

#[test]
fn url_with_query_or_fragment_rejected() {
    // A key in ?api_key= would otherwise reach logs, ConfigChanged and ControlResult (audit M4).
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"https://example.com/v1?api_key=sk-secret\"\n", "url");
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"https://example.com/v1#sk-secret\"\n", "url");
}

#[test]
fn type_errors_do_not_quote_the_value() {
    for (toml, secret, field) in [
        ("[ui]\nfont = [\"sk-secret-value\"]\n", "sk-secret-value", "ui.font"),
        ("version = \"sk-secret-value\"\n", "sk-secret-value", "version"),
        ("[llm]\ncompile_timeout_s = \"sk-987654321\"\n", "sk-987654321", "llm.compile_timeout_s"),
        ("[[llm.endpoints]]\nid = \"a\"\nurl = 12345678987\n", "12345678987", "llm.endpoints.url"),
    ] {
        match load_str(toml) {
            Ok(c) => panic!("expected reject, got {c:?}"),
            Err(e) => {
                assert!(!e.contains(secret), "error quoted the value: {e}");
                assert!(e.contains(field) && e.contains("line"), "error should name {field} and a line: {e}");
            }
        }
    }
}

#[test]
fn syntax_errors_do_not_quote_the_line() {
    match load_str("[llm]\nselected = sk-unquoted-secret\n") {
        Ok(c) => panic!("expected reject, got {c:?}"),
        Err(e) => assert!(!e.contains("sk-unquoted-secret") && e.contains("line 2"), "{e}"),
    }
}

#[test]
fn url_with_userinfo_rejected() {
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"https://user:pass@example.com/v1\"\n", "url");
}

#[test]
fn ftp_url_rejected() {
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"ftp://example.com/\"\n", "url");
}

#[test]
fn duplicate_ids_rejected() {
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"http://x/\"\n[[llm.endpoints]]\nid = \"a\"\nurl = \"http://y/\"\n", "duplicate");
}

#[test]
fn bad_id_rejected() {
    rejects("[[llm.endpoints]]\nid = \"Bad Id\"\nurl = \"http://x/\"\n", "id");
}

#[test]
fn selected_not_in_list_rejected() {
    rejects("[llm]\nselected = \"nope\"\n[[llm.endpoints]]\nid = \"local\"\nurl = \"http://127.0.0.1:8102/v1\"\n", "selected");
}

#[test]
fn short_timeout_rejected() {
    rejects("[llm]\ncompile_timeout_s = 5\n", "compile_timeout_s");
}

#[test]
fn bad_key_env_rejected() {
    rejects("[[llm.endpoints]]\nid = \"a\"\nurl = \"http://x/\"\nkey_env = \"sk-live-123\"\n", "key_env");
}

#[test]
fn oversized_file_rejected() {
    let big = format!("# {}\n", "x".repeat(70 * 1024));
    rejects(&big, "KiB");
}

#[test]
fn rejects_never_panic() {
    for junk in ["{{{{", "version = [1", "- a\n- b\n", "flags = 7\n", "\u{0}\u{1}", "[ui]\nfont = \"a\\u0007b\"\n", "version: 1\n"] {
        let r = std::panic::catch_unwind(|| load_str(junk));
        assert!(matches!(r, Ok(Err(_))), "{junk:?} should be a clean Err");
    }
}

// ── legacy config.yaml ─────────────────────────────────────────────────────

#[test]
fn legacy_yaml_hint_only_when_toml_absent() {
    let toml = tmp_file(None);
    let dir = toml.parent().unwrap().to_path_buf();
    assert_eq!(config::legacy_yaml_hint(&toml), None, "neither file exists");
    std::fs::write(dir.join("config.yaml"), "flags:\n  education: true\n").unwrap();
    assert_eq!(config::legacy_yaml_hint(&toml), Some(dir.join("config.yaml")));
    // The YAML is never parsed: load still gives defaults.
    assert_eq!(config::load(&toml).unwrap(), Config::default());
    std::fs::write(&toml, "").unwrap();
    assert_eq!(config::legacy_yaml_hint(&toml), None, "config.toml exists");
    let _ = std::fs::remove_dir_all(dir);
}

// ── TEMPLATE + write_template (settings surface) ───────────────────────────

#[test]
fn template_loads_as_defaults() {
    // Every preset is commented out, so a fresh file changes nothing.
    assert_eq!(load_str(config::TEMPLATE).unwrap(), Config::default());
}

#[test]
fn template_mentions_presets_and_key_env() {
    for needle in [
        "http://127.0.0.1:8095/v1",
        "http://127.0.0.1:11434/v1",
        "http://127.0.0.1:1234/v1",
        "key_env",
        "model =",
        "[[llm.endpoints]]",
        "# [ui]",
        "log_level = \"debug\"",
    ] {
        assert!(config::TEMPLATE.contains(needle), "template should mention {needle}");
    }
}

#[test]
fn template_with_ollama_uncommented_is_valid() {
    let text = config::TEMPLATE
        .replace(
            "# [[llm.endpoints]]\n# id = \"ollama\"\n# url = \"http://127.0.0.1:11434/v1\"\n",
            "[[llm.endpoints]]\nid = \"ollama\"\nurl = \"http://127.0.0.1:11434/v1\"\n",
        )
        .replace("# selected = \"ollama\"", "selected = \"ollama\"")
        .replace("# [ui]\n# font = ", "[ui]\nfont = ");
    let c = load_str(&text).unwrap();
    assert_eq!(c.llm.endpoints.len(), 1);
    assert_eq!(c.llm.endpoints[0].url, "http://127.0.0.1:11434/v1");
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
    assert_eq!(c.ui.font.as_deref(), Some("JetBrains Mono"));
    assert!(!c.flags.generative_aids && !c.flags.architecture_map && !c.flags.education);
}

#[test]
fn template_with_every_preset_uncommented_is_valid() {
    let mut text = String::new();
    for line in config::TEMPLATE.lines() {
        let preset = line.strip_prefix("# ").filter(|l| {
            *l == "[[llm.endpoints]]" || ["id = ", "url = ", "selected = "].iter().any(|p| l.starts_with(p))
        });
        text.push_str(preset.unwrap_or(line));
        text.push('\n');
    }
    let c = load_str(&text).unwrap();
    let ids: Vec<&str> = c.llm.endpoints.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["spark", "ollama", "lmstudio"]);
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
}

#[test]
fn write_template_creates_0600_with_parents() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp_file(None).parent().unwrap().to_path_buf();
    let p = dir.join("nested").join("config.toml");
    config::write_template(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), config::TEMPLATE);
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn write_template_never_overwrites() {
    let p = tmp_file(Some("# mine\n[flags]\neducation = true\n"));
    let before = std::fs::read(&p).unwrap();
    let err = config::write_template(&p).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&p).unwrap(), before);
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}
