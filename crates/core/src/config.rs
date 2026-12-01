//! Operator config file (ARCHITECTURE-NEXT §1): built-in defaults → TOML file → runtime overlay.
//! A bad file is rejected and the caller keeps the previous good config.

use crate::model::Config;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `$SYMBIOTE_CONFIG`, else `$XDG_CONFIG_HOME/symbiote/config.toml`, else
/// `~/.config/symbiote/config.toml`.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("SYMBIOTE_CONFIG") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("symbiote").join("config.toml")
}

/// Larger files are rejected rather than read: an operator config is a few hundred bytes.
const MAX_BYTES: u64 = 64 * 1024;

/// Missing file → `Ok(Config::default())`. Unparseable or invalid → `Err(reason)`.
pub fn load(path: &Path) -> Result<Config, String> {
    match read_text(path)? {
        Some(text) => parse(path, &text),
        None => Ok(Config::default()),
    }
}

/// The file's text, size-capped; `None` when it does not exist.
fn read_text(path: &Path) -> Result<Option<String>, String> {
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(at(&e)),
    };
    let mut buf = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| at(&e))?;
    if buf.len() as u64 > MAX_BYTES {
        return Err(at(&format!("larger than {} KiB", MAX_BYTES / 1024)));
    }
    String::from_utf8(buf).map(Some).map_err(|_| at(&"not valid UTF-8"))
}

fn parse(path: &Path, text: &str) -> Result<Config, String> {
    // Every struct is `serde(default)`, so an empty or comment-only file is `Config::default()`.
    let c: Config = toml::from_str(text).map_err(|e| format!("{}: {}", path.display(), toml_reason(&e, text)))?;
    validate(&c)?;
    Ok(c)
}

/// toml's `Display` prints the offending source line, and its messages can quote the value
/// ("invalid type: string \"sk-…\""); any socket client can read load errors via `Reload`.
/// Keep field + position, drop the value. Unknown-field errors name keys only, so they pass
/// through (they are the useful typo hint).
fn toml_reason(e: &toml::de::Error, text: &str) -> String {
    if e.message().contains("unknown field") {
        return e.message().to_string();
    }
    let Some(start) = e.span().map(|s| s.start.min(text.len())).filter(|&s| text.is_char_boundary(s)) else {
        return "config: invalid TOML".into();
    };
    let before = &text[..start];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let column = before[line_start..].chars().count() + 1;
    format!("{}: invalid value at line {line} column {column}", field_at(text, line_start))
}

/// `table.key` for the bare `key = …` on the line at `line_start`, else `config`. Only bare
/// keys are echoed: anything else might be the operator's value.
fn field_at(text: &str, line_start: usize) -> String {
    let bare = |k: &str| {
        !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    };
    let line = text[line_start..].lines().next().unwrap_or("");
    let Some(key) = line.split_once('=').map(|(k, _)| k.trim()).filter(|k| bare(k)) else {
        return "config".into();
    };
    let table = text[..line_start].lines().rev().map(str::trim).find(|l| l.starts_with('['));
    match table.map(|t| t.trim_matches(['[', ']'])).filter(|t| bare(t)) {
        Some(t) => format!("{t}.{key}"),
        None => key.to_string(),
    }
}

/// The pre-TOML default was `config.yaml` beside `path`. It is never parsed; when it exists
/// and `path` does not, the daemon can tell the operator to port it rather than silently
/// running on defaults.
pub fn legacy_yaml_hint(path: &Path) -> Option<PathBuf> {
    let yaml = path.with_extension("yaml");
    (yaml != path && !path.exists() && yaml.exists()).then_some(yaml)
}

/// Schema/value checks shared by file load and control overlay.
pub fn validate(c: &Config) -> Result<(), String> {
    if c.version != 1 {
        return Err(format!("version: unsupported {} (expected 1)", c.version));
    }
    if !matches!(c.log_level.as_str(), "debug" | "info" | "warn" | "error") {
        return Err(format!("log_level: {:?} is not one of debug|info|warn|error", c.log_level));
    }
    let mut seen = std::collections::HashSet::new();
    for (i, ep) in c.llm.endpoints.iter().enumerate() {
        let at = format!("llm.endpoints[{i}]");
        let id_ok = (1..=32).contains(&ep.id.len())
            && ep.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        if !id_ok {
            return Err(format!("{at}.id: {:?} must be 1-32 chars of [a-z0-9_-]", ep.id));
        }
        if !seen.insert(ep.id.as_str()) {
            return Err(format!("{at}.id: duplicate id {:?}", ep.id));
        }
        check_url(&ep.url).map_err(|why| format!("{at}.url: {why}"))?;
        if ep.key_env.as_deref().is_some_and(|k| !valid_env_name(k)) {
            // Don't echo the value: a key pasted here by mistake must not reach a log.
            return Err(format!("{at}.key_env: must be an env var name matching [A-Z_][A-Z0-9_]{{0,63}}"));
        }
    }
    if let Some(sel) = &c.llm.selected {
        if !seen.contains(sel.as_str()) {
            return Err(format!("llm.selected: {sel:?} is not an id in llm.endpoints"));
        }
    }
    if let Some(t) = c.llm.compile_timeout_s {
        if !(15..=3600).contains(&t) {
            return Err(format!("llm.compile_timeout_s: {t} must be between 15 and 3600"));
        }
    }
    if let Some(font) = &c.ui.font {
        let n = font.chars().count();
        if n == 0 || n > 128 || font.chars().any(char::is_control) {
            return Err("ui.font: must be 1-128 chars with no control characters".into());
        }
    }
    Ok(())
}

/// http(s) only, a non-empty host, no userinfo, ≤ 512 bytes. Error text never echoes the URL,
/// since a rejected one may carry a credential.
fn check_url(url: &str) -> Result<(), &'static str> {
    if url.len() > 512 {
        return Err("longer than 512 bytes");
    }
    if url.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err("contains whitespace or control characters");
    }
    let lower = url.to_ascii_lowercase();
    let rest = if lower.starts_with("http://") {
        &url[7..]
    } else if lower.starts_with("https://") {
        &url[8..]
    } else {
        return Err("must start with http:// or https://");
    };
    // Credentials hide in query strings too (`?api_key=`); a URL is broadcast and logged.
    if rest.contains(['?', '#']) {
        return Err("must not contain a query string or fragment (put the key in an env var named by key_env)");
    }
    let authority = rest.split(['/', '\\']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("must not contain user:pass@ (put the key in an env var named by key_env)");
    }
    // Strip a port; keep bracketed IPv6 hosts whole.
    let host = match authority.rfind(':') {
        Some(i) if !authority[i..].contains(']') => &authority[..i],
        _ => authority,
    };
    if host.is_empty() || host == "[]" {
        return Err("missing host");
    }
    Ok(())
}

fn valid_env_name(k: &str) -> bool {
    let b = k.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_uppercase() || b[0] == b'_')
        && b.iter().all(|&x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == b'_')
}

/// Change detector for the daemon tick; `None` when the file is absent.
pub fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Starter file written by the Settings card's "Create config file". Loads as
/// `Config::default()`: every preset is commented out, so creating it changes nothing.
pub const TEMPLATE: &str = r#"# Symbiote operator config.
# The daemon re-reads this file within a few seconds of a save. A bad edit is
# logged (config_rejected) and the previous good config stays live.
version = 1

# debug | info | warn | error
log_level = "debug"

# Experimental features. All off by default. Only you, the operator, turn them
# on, here, by editing this file: no app button, agent or socket client can.
[flags]
generative_aids = false
architecture_map = false
education = false

# Terminal font (falls back to the built-in font if not installed).
# [ui]
# font = "JetBrains Mono"

[llm]
# Allowlist of OpenAI-compatible endpoints. To use a preset, uncomment its
# [[llm.endpoints]] block below, and uncomment `selected` set to its id.
# A block may add `model = "..."`; if omitted, the first model the server
# serves is used.
# If an endpoint needs an API key, put the key in an environment variable and
# name that variable with `key_env = "MY_API_KEY"`. Never put the key in this file.
# selected = "ollama"

# [[llm.endpoints]]
# id = "spark"
# url = "http://127.0.0.1:8095/v1"

# [[llm.endpoints]]
# id = "ollama"
# url = "http://127.0.0.1:11434/v1"

# [[llm.endpoints]]
# id = "lmstudio"
# url = "http://127.0.0.1:1234/v1"
"#;

/// Writes `TEMPLATE` to `path` (creating parent dirs), mode 0600. Never overwrites: an
/// existing file is the operator's, comments and all, so this fails with `AlreadyExists`.
pub fn write_template(path: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    f.write_all(TEMPLATE.as_bytes())?;
    f.sync_all()
}

/// Selects `ep` in the operator's file: the Settings card's "Use" button, i.e. the operator's
/// own click (never reachable from the socket or the assistant). Missing file → `TEMPLATE`.
/// An entry with the same id gets its url/model updated (model `None` = auto-pick, so a
/// pinned model is removed; its `key_env` is left alone), else a new one is appended; then
/// `llm.selected = id`. Comments and unrelated formatting are kept. The result must pass
/// `load` before it replaces the file (atomic rename, 0600), so a bad endpoint changes nothing.
/// Writes only ids, urls, model names and env var names: `Endpoint` cannot hold a key.
pub fn use_endpoint(path: &Path, ep: &crate::model::Endpoint) -> Result<(), String> {
    use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let text = read_text(path)?.unwrap_or_else(|| TEMPLATE.to_string());
    // toml_edit's error text quotes the offending line; don't surface it (see toml_reason).
    let mut doc: DocumentMut = text.parse().map_err(|_| at(&"not valid TOML; fix it by hand first"))?;

    // Replace a value but keep its decor (e.g. a trailing `# comment`).
    fn set(t: &mut dyn TableLike, k: &str, v: &str) {
        match t.get_mut(k).and_then(Item::as_value_mut) {
            Some(old) => {
                let decor = old.decor().clone();
                *old = v.into();
                *old.decor_mut() = decor;
            }
            None => {
                t.insert(k, toml_edit::value(v));
            }
        }
    }
    fn fill(t: &mut dyn TableLike, ep: &crate::model::Endpoint) {
        set(t, "id", &ep.id);
        set(t, "url", &ep.url);
        match &ep.model {
            Some(m) => set(t, "model", m),
            None => drop(t.remove("model")),
        }
        if let Some(k) = &ep.key_env {
            set(t, "key_env", k);
        }
    }
    fn same_id(t: &dyn TableLike, id: &str) -> bool {
        t.get("id").and_then(Item::as_str) == Some(id)
    }

    // Comments after the last table (e.g. the template's commented-out presets) are document
    // trailing text, and a new `[[llm.endpoints]]` would render above them. Moving them into
    // its prefix keeps their order and puts the new block at the end of the file.
    let tail = doc.trailing().as_str().unwrap_or("").to_string();
    let mut used_tail = false;
    let mut new_table = || {
        let mut t = Table::new();
        fill(&mut t, ep);
        if !tail.trim().is_empty() {
            t.decor_mut().set_prefix(format!("{tail}\n"));
            used_tail = true;
        }
        t
    };

    let llm = doc.as_table_mut().entry("llm").or_insert_with(toml_edit::table).as_table_like_mut().ok_or_else(|| at(&"llm is not a table"))?;
    match llm.get_mut("endpoints") {
        None => {
            let mut aot = ArrayOfTables::new();
            aot.push(new_table());
            llm.insert("endpoints", Item::ArrayOfTables(aot));
        }
        // `let` first: the boxed iterator temporary would otherwise live through the match arms.
        Some(Item::ArrayOfTables(aot)) => {
            let found = aot.iter_mut().find(|t| same_id(&**t, &ep.id));
            match found {
                Some(t) => fill(t, ep),
                None => aot.push(new_table()),
            }
        }
        Some(Item::Value(Value::Array(arr))) => {
            let found = arr.iter_mut().filter_map(Value::as_inline_table_mut).find(|t| same_id(&**t, &ep.id));
            match found {
                Some(t) => fill(t, ep),
                None => {
                    let mut t = InlineTable::new();
                    fill(&mut t, ep);
                    // Same indentation/newline as the first entry, so a multi-line list stays one per line.
                    let prefix = arr.get(0).and_then(|v| v.decor().prefix()).and_then(|p| p.as_str()).unwrap_or(" ").to_string();
                    arr.push_formatted(Value::InlineTable(t).decorated(prefix, ""));
                }
            }
        }
        Some(_) => return Err(at(&"llm.endpoints is not an array")),
    }
    set(llm, "selected", &ep.id);
    if used_tail {
        doc.set_trailing("");
    }

    let out = doc.to_string();
    parse(path, &out)?;
    write_atomic(path, &out).map_err(|e| at(&e))
}

/// Temp file beside `path` (same filesystem), 0600, fsync, rename. The daemon's mtime poll
/// therefore never sees a half-written file.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let res = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}
