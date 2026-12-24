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
fn missing_file_gives_defaults_all_on() {
    let c = config::load(&tmp_file(None)).unwrap();
    assert_eq!(c, Config::default());
    assert!(c.flags.generative_aids && c.flags.architecture_map && c.flags.education, "all features on by default");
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
    assert!(c.flags.education && c.flags.generative_aids, "set key read; unset key takes its default");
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
    assert!(c.flags.generative_aids && c.flags.architecture_map && c.flags.education, "all features on by default");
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

// ── use_endpoint (settings card "Use" button) ──────────────────────────────

fn ep(id: &str, url: &str) -> symbiote_core::model::Endpoint {
    symbiote_core::model::Endpoint { id: id.into(), url: url.into(), model: None, key_env: None }
}

const OPERATOR_FILE: &str = r#"# my own header comment
version = 1
log_level = "info"   # trailing comment on log_level

[flags]
# education is on for this machine
education = true

[llm]
# pick the cloud one when travelling
selected = "cloud"

# the cloud endpoint; key lives in my shell profile
[[llm.endpoints]]
id = "cloud"
url = "https://api.example.com/v1"
model = "big"
key_env = "CLOUD_API_KEY"

# local ollama, pinned model
[[llm.endpoints]]
id = "ollama"
url = "http://127.0.0.1:11434/v1"
model = "qwen3.5"
"#;

#[test]
fn use_endpoint_preserves_comments_and_appends() {
    let p = tmp_file(Some(OPERATOR_FILE));
    config::use_endpoint(&p, &ep("lmstudio", "http://127.0.0.1:1234/v1")).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    for line in [
        "# my own header comment",
        "log_level = \"info\"   # trailing comment on log_level",
        "# education is on for this machine",
        "# pick the cloud one when travelling",
        "# the cloud endpoint; key lives in my shell profile",
        "# local ollama, pinned model",
        "key_env = \"CLOUD_API_KEY\"",
    ] {
        assert!(out.lines().any(|l| l == line), "lost {line:?} in:\n{out}");
    }
    // Everything before `selected` is byte-identical.
    let head = &OPERATOR_FILE[..OPERATOR_FILE.find("selected =").unwrap()];
    assert!(out.starts_with(head), "head changed:\n{out}");
    let c = config::load(&p).unwrap();
    assert_eq!(c.llm.selected.as_deref(), Some("lmstudio"));
    assert_eq!(c.llm.endpoints.len(), 3);
    assert_eq!(c.llm.endpoints[2], ep("lmstudio", "http://127.0.0.1:1234/v1"));
    assert!(c.flags.education && c.log_level == "info", "unrelated values kept");
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn use_endpoint_updates_existing_id_not_duplicate() {
    let p = tmp_file(Some(OPERATOR_FILE));
    config::use_endpoint(&p, &ep("ollama", "http://localhost:11434/v1")).unwrap();
    let c = config::load(&p).unwrap();
    assert_eq!(c.llm.endpoints.len(), 2);
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
    // model = None leaves an existing entry's pinned model alone; the url is updated.
    assert_eq!(c.llm.endpoints[1].url, "http://localhost:11434/v1");
    assert_eq!(c.llm.endpoints[1].model.as_deref(), Some("qwen3.5"));
    assert_eq!(c.llm.endpoints[0].key_env.as_deref(), Some("CLOUD_API_KEY"));
    let out = std::fs::read_to_string(&p).unwrap();
    assert_eq!(out.matches("id = \"ollama\"").count(), 1, "{out}");
    assert!(out.contains("# local ollama, pinned model"), "{out}");
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn use_endpoint_handles_inline_endpoint_array() {
    let p = tmp_file(Some("# inline style\n[llm]\nendpoints = [\n  { id = \"spark\", url = \"http://127.0.0.1:8102/v1\" }, # mine\n]\n"));
    config::use_endpoint(&p, &ep("ollama", "http://127.0.0.1:11434/v1")).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.contains("# inline style") && out.contains("# mine"), "{out}");
    let c = config::load(&p).unwrap();
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
    assert_eq!(c.llm.endpoints.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["spark", "ollama"]);
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn use_endpoint_missing_file_starts_from_template() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp_file(None).parent().unwrap().to_path_buf();
    let p = dir.join("nested").join("config.toml");
    config::use_endpoint(&p, &ep("ollama", "http://127.0.0.1:11434/v1")).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.starts_with("# Symbiote operator config."), "{out}");
    assert!(out.contains("# If an endpoint needs an API key"), "template comments kept:\n{out}");
    let c = config::load(&p).unwrap();
    assert_eq!(c.llm.selected.as_deref(), Some("ollama"));
    assert_eq!(c.llm.endpoints, vec![ep("ollama", "http://127.0.0.1:11434/v1")]);
    assert!(c.flags.generative_aids && c.flags.architecture_map && c.flags.education, "all features on by default");
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1, "no temp file left");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn use_endpoint_invalid_is_err_and_file_unchanged() {
    let p = tmp_file(Some(OPERATOR_FILE));
    let e = config::use_endpoint(&p, &ep("bad", "ftp://127.0.0.1/v1")).unwrap_err();
    assert!(e.contains("http"), "{e}");
    assert!(config::use_endpoint(&p, &ep("Bad Id", "http://127.0.0.1:1/v1")).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), OPERATOR_FILE);
    assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1, "no temp file left");
    // Missing file + invalid endpoint → still nothing written.
    let q = tmp_file(None);
    assert!(config::use_endpoint(&q, &ep("bad", "ftp://x/v1")).is_err());
    assert!(!q.exists());
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
    let _ = std::fs::remove_dir_all(q.parent().unwrap());
}

#[test]
fn unknown_field_passthrough_needs_prefix() {
    match load_str("version = \"unknown field sk-SECRET\"\n") {
        Ok(c) => panic!("expected reject, got {c:?}"),
        Err(e) => assert!(!e.contains("sk-SECRET"), "{e}"),
    }
    rejects("bogus_key = 1\n", "unknown field");
}

#[test]
fn errors_never_echo_multiline_string_contents() {
    for toml in [
        // Syntax error inside a multi-line string: the error line looks like `key = ...`.
        "[llm]\nselected = \"\"\"\nsk-SECRET = \\q\n\"\"\"\n",
        // Type error whose line starts inside a multi-line string.
        "[ui]\nfont = [\"\"\"\nsk-SECRET = 1\"\"\", 5]\n",
        // A `[header]` inside a multi-line string must not be taken as the table name.
        "[ui]\nfont = \"\"\"\n[sk-SECRET]\n\"\"\"\n[llm]\ncompile_timeout_s = \"x\"\n",
        "x = '''\n[sk-SECRET]\n'''\nversion = \"y\"\n",
    ] {
        match load_str(toml) {
            Ok(c) => panic!("expected reject, got {c:?}"),
            Err(e) => assert!(!e.contains("sk-SECRET") && e.contains("line"), "{toml:?} -> {e}"),
        }
    }
}

#[test]
fn use_endpoint_none_keeps_pinned_model_and_some_replaces_it() {
    let p = tmp_file(Some("version = 1\n[llm]\n[[llm.endpoints]]\nid = \"ollama\"\nurl = \"http://127.0.0.1:11434/v1\"\nmodel = \"qwen3:8b\"  # pinned\n"));
    config::use_endpoint(&p, &ep("ollama", "http://127.0.0.1:11434/v1")).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.contains("model = \"qwen3:8b\"  # pinned"), "{out}");
    let mut e = ep("ollama", "http://127.0.0.1:11434/v1");
    e.model = Some("x".into());
    config::use_endpoint(&p, &e).unwrap();
    let out = std::fs::read_to_string(&p).unwrap();
    assert!(out.contains("model = \"x\"  # pinned"), "{out}");
    // A new entry with None gets no model line.
    config::use_endpoint(&p, &ep("spark", "http://127.0.0.1:8095/v1")).unwrap();
    assert_eq!(config::load(&p).unwrap().llm.endpoints[1].model, None);
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn use_endpoint_writes_through_symlink() {
    let real = tmp_file(Some(OPERATOR_FILE));
    let link = tmp_file(None);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    config::use_endpoint(&link, &ep("lmstudio", "http://127.0.0.1:1234/v1")).unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "symlink replaced by a file");
    assert_eq!(config::load(&real).unwrap().llm.selected.as_deref(), Some("lmstudio"));
    for dir in [real.parent().unwrap(), link.parent().unwrap()] {
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1, "stray file in {dir:?}");
    }
    let _ = std::fs::remove_dir_all(real.parent().unwrap());
    let _ = std::fs::remove_dir_all(link.parent().unwrap());
}

#[test]
fn write_aborts_when_file_changed_since_read() {
    let p = tmp_file(Some(OPERATOR_FILE));
    let stamp = config::stamp(&p);
    std::fs::write(&p, "# edited by hand meanwhile\nversion = 1\n").unwrap();
    let e = config::write_if_unchanged(&p, "version = 1\n", stamp).unwrap_err();
    assert!(e.contains("config changed on disk; try again"), "{e}");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "# edited by hand meanwhile\nversion = 1\n");
    assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1, "temp file removed");
    // Unchanged -> written.
    config::write_if_unchanged(&p, "version = 1\n", config::stamp(&p)).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "version = 1\n");
    // Missing at read, created meanwhile -> abort too.
    let q = tmp_file(None);
    let none = config::stamp(&q);
    std::fs::write(&q, "version = 1\n").unwrap();
    assert!(config::write_if_unchanged(&q, "x", none).is_err());
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
    let _ = std::fs::remove_dir_all(q.parent().unwrap());
}

#[test]
fn apply_edit_is_pure() {
    let out = config::apply_edit(OPERATOR_FILE, &ep("lmstudio", "http://127.0.0.1:1234/v1")).unwrap();
    assert!(out.contains("selected = \"lmstudio\""), "{out}");
}

#[test]
fn flag_edit_flips_one_flag_and_keeps_comments() {
    let text = "# mine\n[flags]\ngenerative_aids = true # keep me\neducation = true\n";
    let out = config::flag_edit(text, "generative_aids", false).unwrap();
    assert_eq!(out, "# mine\n[flags]\ngenerative_aids = false # keep me\neducation = true\n");
    let added = config::flag_edit("", "architecture_map", false).unwrap();
    assert!(added.contains("[flags]") && added.contains("architecture_map = false"), "{added}");
    assert!(config::flag_edit(text, "log_level", true).is_err());
}

#[test]
fn set_flag_writes_a_loadable_file() {
    let dir = std::env::temp_dir().join(format!("sym-set-flag-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let _ = std::fs::remove_file(&path);
    config::set_flag(&path, "education", false).unwrap();
    assert!(!config::load(&path).unwrap().flags.education);
    config::set_flag(&path, "education", true).unwrap();
    assert!(config::load(&path).unwrap().flags.education);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn look_defaults_to_cafe_and_parses_both_values() {
    use symbiote_core::model::{Config, Look, UiSettings};
    assert_eq!(UiSettings::default().look, Look::Cafe);
    let c: Config = toml::from_str("version = 1\n[ui]\nlook = \"see_through\"\n").unwrap();
    assert_eq!(c.ui.look, Look::SeeThrough);
    assert!(toml::from_str::<Config>("version = 1\n[ui]\nlook = \"neon\"\n").is_err());
}

#[test]
fn look_edit_keeps_comments_and_sets_the_value() {
    use symbiote_core::model::Look;
    let out = config::look_edit("# mine\n[ui]\nfont = \"Mono\" # keep\n", Look::SeeThrough).unwrap();
    assert!(out.contains("# mine") && out.contains("font = \"Mono\" # keep") && out.contains("look = \"see_through\""), "{out}");
    assert!(config::look_edit(&out, Look::Cafe).unwrap().contains("look = \"cafe\""));
    assert!(config::look_edit("", Look::Holiday).unwrap().contains("look = \"holiday\""));
    assert_eq!(toml::from_str::<Config>("version = 1\n[ui]\nlook = \"holiday\"\n").unwrap().ui.look, Look::Holiday);
    assert!(config::look_edit("", Look::SeeThrough).unwrap().contains("look = \"see_through\""));
}

#[test]
fn set_look_writes_the_file() {
    use symbiote_core::model::Look;
    let dir = std::env::temp_dir().join(format!("symbiote-look-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(&path, "version = 1\n").unwrap();
    config::set_look(&path, Look::SeeThrough).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("look = \"see_through\""));
    std::fs::remove_dir_all(&dir).unwrap();
}
