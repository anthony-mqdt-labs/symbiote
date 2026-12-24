//! Settings card (ROADMAP Chunk 4): a read-only view of the live config plus "create" and
//! "open" actions for the config file, the "LLMs" list (every configured endpoint, which one is
//! selected, and its live tier) and "Detect" for local presets. The only value the app writes is
//! the operator's click on "Use" (`config::use_endpoint`: an endpoint + `llm.selected`),
//! in-process, never via the daemon socket — `llm.selected` is file-only over control. Flags are
//! flipped only by the operator editing the file. The daemon hot-reloads either change.

use std::path::Path;
use symbiote_core::llm::PRESETS;
use symbiote_core::model::{Config, Endpoint};
use symbiote_core::util::log;

/// Debug aid: `SYMBIOTE_SETTINGS_OPEN=1` starts with the card open (used for headless screenshots).
pub fn open_by_default() -> bool {
    std::env::var_os("SYMBIOTE_SETTINGS_OPEN").is_some_and(|v| v == "1")
}

/// Label/value rows for the card (LLM endpoints are listed by `endpoint_rows`).
pub fn summary(cfg: &Config) -> Vec<(String, String)> {
    let on = |b: bool| if b { "on" } else { "off" }.to_string();
    vec![
        ("terminal font".into(), cfg.ui.font.clone().unwrap_or_else(|| "default".into())),
        ("log level".into(), cfg.log_level.clone()),
        ("Generative aids".into(), on(cfg.flags.generative_aids)),
        ("Architecture map".into(), on(cfg.flags.architecture_map)),
        ("Education".into(), on(cfg.flags.education)),
        ("Run probe on save".into(), on(cfg.flags.probe_on_save)),
        ("Pair mode".into(), on(cfg.flags.pair_mode)),
    ]
}

/// Config key of a `summary` row that is a feature flag (a toggle in Settings), else `None`.
pub fn flag_key(label: &str) -> Option<&'static str> {
    match label {
        "Generative aids" => Some("generative_aids"),
        "Architecture map" => Some("architecture_map"),
        "Education" => Some("education"),
        "Run probe on save" => Some("probe_on_save"),
        "Pair mode" => Some("pair_mode"),
        _ => None,
    }
}

/// One line under a feature toggle: what turning it on gives the learner.
pub fn flag_detail(key: &str) -> &'static str {
    match key {
        "generative_aids" => "Assistant cards in the drawer's Help tab (needs an assistant).",
        "architecture_map" => "The Map tab and Show map: a diagram of the project.",
        "education" => "Practice drills, /drill and /diagram.",
        "probe_on_save" => "Saving a lesson file runs the probe in the background.",
        "pair_mode" => "Short comments on your steps when they are worth it. A connected assistant is sent your code changes and the last probe error now and then, nothing else from the terminal.",
        _ => "",
    }
}

/// Live tier from the last `Mode` message.
pub struct LiveStatus<'a> {
    pub offline: bool,
    pub label: &'a str,
    pub reason: Option<&'a str>,
}

/// One line in the "LLMs" section.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointRow {
    pub id: String,
    pub url: String,
    /// Pinned model, or "auto" (first served model).
    pub model: String,
    /// "NAME (set|unset)" or "none": the env var name and its presence, never its value.
    pub key: String,
    /// Live status for the selected row; "configured" for the rest.
    pub status: String,
    pub selected: bool,
    /// What "Use" writes (`config::use_endpoint`); `None` for the selected/legacy row.
    pub use_ep: Option<Endpoint>,
}

pub const DEFAULT_ROW: &str = "Default (from environment)";

/// Every endpoint in the effective config, the selected one marked with the live status.
/// With no `selected`, a leading "Default (from environment)" row at `default_url` (the
/// `SYMBIOTE_LLM_URL` fallback, `llm::config().url`) is the one in use. Gets a key *presence*
/// predicate, never a value, so no key can reach the UI.
pub fn endpoint_rows(cfg: &Config, live: &LiveStatus, default_url: &str, key_present: impl Fn(&str) -> bool) -> Vec<EndpointRow> {
    let tier = llm_status(live.offline, live.label, live.reason);
    let in_use = format!("{} · {tier}", if live.offline { "selected" } else { "in use" });
    let sel = cfg.llm.selected.as_deref();
    let mut rows = vec![];
    if sel.is_none() {
        rows.push(EndpointRow { id: DEFAULT_ROW.into(), url: default_url.into(), model: String::new(), key: String::new(), status: in_use.clone(), selected: true, use_ep: None });
    }
    for e in &cfg.llm.endpoints {
        let selected = sel == Some(e.id.as_str());
        let key = match &e.key_env {
            Some(name) => format!("{name} ({})", if key_present(name) { "set" } else { "unset" }),
            None => "none".into(),
        };
        rows.push(EndpointRow {
            id: e.id.clone(),
            url: e.url.clone(),
            model: e.model.clone().unwrap_or_else(|| "auto".into()),
            key,
            status: if selected { in_use.clone() } else { "configured".into() },
            selected,
            use_ep: (!selected).then(|| e.clone()),
        });
    }
    rows
}

/// Opens the file in the default text editor. Fixed argv, no shell; reaped off-thread.
pub fn open_in_editor(path: &Path) {
    match std::process::Command::new("open").arg("-t").arg(path).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => log("warn", "config_open_failed", serde_json::json!({"error": e.to_string()})),
    }
}

/// One preset line in the "Detect" list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub label: &'static str,
    pub url: &'static str,
    pub status: String,
    /// Reachable with at least one model: offer "Use".
    pub usable: bool,
}

/// One row per `llm::PRESETS` entry, zipped with its `llm::probe` result (same order).
/// Presets already in the config keep their status but lose "Use": it would overwrite that
/// entry's url. Switching between configured LLMs happens in the LLMs list.
pub fn preset_rows_for(results: &[Result<Vec<String>, String>], configured: &[String]) -> Vec<Row> {
    let mut rows = preset_rows(results);
    for r in rows.iter_mut().filter(|r| configured.iter().any(|c| c == r.id)) {
        r.usable = false;
        r.status.push_str(" · configured (switch in the list above)");
    }
    rows
}

pub fn preset_rows(results: &[Result<Vec<String>, String>]) -> Vec<Row> {
    PRESETS
        .iter()
        .zip(results)
        .map(|(&(id, label, url), r)| {
            let status = match r {
                Err(_) => "not running".to_string(),
                Ok(m) if m.is_empty() => "reachable · no models loaded".to_string(),
                Ok(m) => format!("reachable · {} model{} ({})", m.len(), if m.len() == 1 { "" } else { "s" }, symbiote_core::llm::cap_id(&m[0])),
            };
            Row { id, label, url, status, usable: r.as_ref().is_ok_and(|m| !m.is_empty()) }
        })
        .collect()
}

/// Probes every preset; blocking (≤ 500 ms each), so call it off the UI thread.
pub fn detect() -> Vec<Result<Vec<String>, String>> {
    let results: Vec<_> = PRESETS.iter().map(|p| symbiote_core::llm::probe(p.2)).collect();
    let summary: Vec<_> = PRESETS.iter().zip(&results).map(|(p, r)| serde_json::json!({"preset": p.0, "reachable": r.is_ok(), "models": r.as_ref().map_or(0, Vec::len)})).collect();
    log("info", "llm_presets_probed", serde_json::json!({"results": summary}));
    results
}

/// Tier text from the last `Mode` message.
pub fn llm_status(offline: bool, label: &str, reason: Option<&str>) -> String {
    if !offline {
        // The daemon's label is "tier1 · <model>".
        return format!("Tier 1 · {}", label.split_once(" · ").map_or(label, |(_, m)| m));
    }
    match reason {
        Some(r) => format!("Tier 0 — {r}"),
        None => "Tier 0 (offline drills)".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{endpoint_rows, flag_detail, flag_key, llm_status, preset_rows, summary, EndpointRow, LiveStatus};
    use symbiote_core::model::{Config, Endpoint};

    #[test]
    fn configured_preset_has_no_use_button() {
        // Use on a configured id would overwrite its url: switch via the LLMs list instead.
        let rows = super::preset_rows_for(&[Ok(vec!["m".into()]), Ok(vec!["m".into()])], &["spark".to_string()]);
        assert!(!rows[0].usable && rows[0].status.contains("configured"), "{:?}", rows[0].status);
        assert!(rows[1].usable, "unconfigured reachable preset keeps its Use button");
    }

    #[test]
    fn preset_rows_reachable_and_not_running() {
        let rows = preset_rows(&[Ok(vec!["qwen3:8b".into(), "llama3".into()]), Err("connection refused".into()), Ok(vec![])]);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), ["spark", "spark-chatgpt", "ollama"]);
        assert_eq!(rows[0].status, "reachable · 2 models (qwen3:8b)");
        assert!(rows[0].usable);
        assert_eq!(rows[1].status, "not running");
        assert!(!rows[1].usable);
        assert_eq!(rows[2].status, "reachable · no models loaded");
        assert!(!rows[2].usable, "nothing to auto-pick");
        assert_eq!(rows[1].url, "http://127.0.0.1:8102/v1");
        let one = preset_rows(&[Ok(vec!["m".into()])]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].status, "reachable · 1 model (m)");
        let long = preset_rows(&[Ok(vec!["é".repeat(500)])]);
        assert_eq!(long[0].status, format!("reachable · 1 model ({})", "é".repeat(64)));
    }

    #[test]
    fn every_flag_row_is_a_writable_toggle() {
        let keys: Vec<_> = summary(&Config::default()).iter().filter_map(|(l, _)| flag_key(l)).collect();
        assert_eq!(keys.len(), 5);
        for k in keys {
            assert!(symbiote_core::config::flag_edit("", k, false).is_ok(), "{k}");
            assert!(!flag_detail(k).is_empty(), "{k}");
        }
    }

    #[test]
    fn llm_status_from_mode() {
        assert_eq!(llm_status(false, "tier1 · qwen3:8b", None), "Tier 1 · qwen3:8b");
        assert_eq!(llm_status(true, "offline", None), "Tier 0 (offline drills)");
        assert_eq!(llm_status(true, "offline", Some("model \"x\" is not served")), "Tier 0 — model \"x\" is not served");
    }

    fn get(rows: &[(String, String)], k: &str) -> String {
        rows.iter().find(|(l, _)| l == k).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no row {k:?} in {rows:?}"))
    }

    #[test]
    fn defaults_show_flags_off() {
        let rows = summary(&Config::default());
        assert_eq!(get(&rows, "terminal font"), "default");
        assert_eq!(get(&rows, "log level"), "debug");
        // All three surfaced by the operator (map 2026-12-01; education and aids 2026-12-02).
        for f in ["Architecture map", "Education", "Generative aids"] {
            assert_eq!(get(&rows, f), "on", "{f}");
        }
        assert_eq!(get(&rows, "Run probe on save"), "off");
    }

    #[test]
    fn flags_and_font_reflect_config() {
        let mut c = Config::default();
        c.flags.education = true;
        c.flags.generative_aids = false;
        c.ui.font = Some("JetBrains Mono".into());
        c.log_level = "info".into();
        let rows = summary(&c);
        assert_eq!(get(&rows, "Education"), "on");
        assert_eq!(get(&rows, "Generative aids"), "off");
        assert_eq!(get(&rows, "terminal font"), "JetBrains Mono");
        assert_eq!(get(&rows, "log level"), "info");
    }

    const DURL: &str = "http://127.0.0.1:8095/v1";
    const ONLINE: LiveStatus = LiveStatus { offline: false, label: "tier1 · qwen3:8b", reason: None };

    fn two_endpoints(selected: Option<&str>) -> Config {
        let mut c = Config::default();
        c.llm.endpoints.push(Endpoint { id: "spark".into(), url: "http://127.0.0.1:8102/v1".into(), model: Some("qwen3:8b".into()), key_env: None });
        c.llm.endpoints.push(Endpoint { id: "cloud".into(), url: "https://api.example.com/v1".into(), model: None, key_env: Some("SYM_SETTINGS_TEST_KEY".into()) });
        c.llm.selected = selected.map(Into::into);
        c
    }

    fn row<'a>(rows: &'a [EndpointRow], id: &str) -> &'a EndpointRow {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id:?} in {rows:?}"))
    }

    #[test]
    fn selected_online_is_in_use_with_model() {
        let rows = endpoint_rows(&two_endpoints(Some("spark")), &ONLINE, DURL, |_| false);
        assert_eq!(rows.len(), 2, "one row per endpoint, no legacy row: {rows:?}");
        let s = row(&rows, "spark");
        assert!(s.selected && s.use_ep.is_none());
        assert_eq!(s.status, "in use · Tier 1 · qwen3:8b");
        assert_eq!((s.url.as_str(), s.model.as_str(), s.key.as_str()), ("http://127.0.0.1:8102/v1", "qwen3:8b", "none"));
        let c = row(&rows, "cloud");
        assert!(!c.selected);
        assert_eq!(c.status, "configured");
        assert_eq!(c.model, "auto");
        // "Use" writes the endpoint as configured: its pinned model (None = keep) and key_env.
        assert_eq!(c.use_ep.as_ref(), Some(&two_endpoints(None).llm.endpoints[1]));
    }

    #[test]
    fn selected_offline_shows_reason() {
        let live = LiveStatus { offline: true, label: "offline", reason: Some("spark: connection refused") };
        let rows = endpoint_rows(&two_endpoints(Some("spark")), &live, DURL, |_| false);
        assert_eq!(row(&rows, "spark").status, "selected · Tier 0 — spark: connection refused");
        assert_eq!(row(&rows, "cloud").status, "configured");
    }

    #[test]
    fn legacy_in_use_when_nothing_selected() {
        let rows = endpoint_rows(&two_endpoints(None), &ONLINE, DURL, |_| false);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].id.as_str(), rows[0].url.as_str()), ("Default (from environment)", DURL));
        assert!(rows[0].selected && rows[0].use_ep.is_none());
        assert_eq!(rows[0].status, "in use · Tier 1 · qwen3:8b");
        assert!(rows[1..].iter().all(|r| !r.selected && r.use_ep.is_some() && r.status == "configured"));
        let none = endpoint_rows(&Config::default(), &ONLINE, DURL, |_| panic!("no key_env to look up"));
        assert_eq!(none.len(), 1);
    }

    #[test]
    fn key_shows_name_and_presence_only() {
        let c = two_endpoints(Some("cloud"));
        assert_eq!(row(&endpoint_rows(&c, &ONLINE, DURL, |n| n == "SYM_SETTINGS_TEST_KEY"), "cloud").key, "SYM_SETTINGS_TEST_KEY (set)");
        assert_eq!(row(&endpoint_rows(&c, &ONLINE, DURL, |_| false), "cloud").key, "SYM_SETTINGS_TEST_KEY (unset)");
        // A real env var holding a secret-looking value: only name + presence reach the rows.
        std::env::set_var("SYM_SETTINGS_TEST_KEY", "sk-live-SECRET-123");
        let rows = endpoint_rows(&c, &ONLINE, DURL, |n| std::env::var_os(n).is_some());
        std::env::remove_var("SYM_SETTINGS_TEST_KEY");
        assert_eq!(row(&rows, "cloud").key, "SYM_SETTINGS_TEST_KEY (set)");
        assert!(!format!("{rows:?}").contains("SECRET"), "{rows:?}");
    }
}
