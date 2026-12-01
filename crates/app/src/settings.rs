//! Settings card (ROADMAP Chunk 4): a read-only view of the live config plus "create" and
//! "open" actions for the config file. The app never writes config values: flags are flipped
//! only by the operator editing the file, which the daemon hot-reloads.

use std::path::Path;
use symbiote_core::model::Config;
use symbiote_core::util::log;

/// Debug aid: `SYMBIOTE_SETTINGS_OPEN=1` starts with the card open (used for headless screenshots).
pub fn open_by_default() -> bool {
    std::env::var_os("SYMBIOTE_SETTINGS_OPEN").is_some_and(|v| v == "1")
}

/// Label/value rows for the card. Gets env var *names* and a presence predicate, never a
/// value, so no key can reach the UI.
pub fn summary(cfg: &Config, key_present: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let ep = cfg.llm.selected.as_deref().and_then(|id| cfg.llm.endpoints.iter().find(|e| e.id == id));
    let on = |b: bool| if b { "on" } else { "off" }.to_string();
    let mut rows = vec![];
    match ep {
        Some(e) => {
            rows.push(("endpoint".into(), format!("{} — {}", e.id, e.url)));
            rows.push(("model".into(), e.model.clone().unwrap_or_else(|| "first served model".into())));
            let key = match &e.key_env {
                Some(name) => format!("{name} ({})", if key_present(name) { "set" } else { "unset" }),
                None => "none".into(),
            };
            rows.push(("api key".into(), key));
        }
        None => {
            rows.push(("endpoint".into(), "legacy env / default".into()));
            rows.push(("api key".into(), "none".into()));
        }
    }
    rows.push(("terminal font".into(), cfg.ui.font.clone().unwrap_or_else(|| "default".into())));
    rows.push(("log level".into(), cfg.log_level.clone()));
    rows.push(("generative_aids".into(), on(cfg.flags.generative_aids)));
    rows.push(("architecture_map".into(), on(cfg.flags.architecture_map)));
    rows.push(("education".into(), on(cfg.flags.education)));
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

#[cfg(test)]
mod tests {
    use super::summary;
    use symbiote_core::model::{Config, Endpoint};

    fn get(rows: &[(String, String)], k: &str) -> String {
        rows.iter().find(|(l, _)| l == k).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no row {k:?} in {rows:?}"))
    }

    fn with_endpoint(key_env: Option<&str>, model: Option<&str>) -> Config {
        let mut c = Config::default();
        c.llm.endpoints.push(Endpoint { id: "cloud".into(), url: "https://api.example.com/v1".into(), model: model.map(Into::into), key_env: key_env.map(Into::into) });
        c.llm.selected = Some("cloud".into());
        c
    }

    #[test]
    fn defaults_show_legacy_endpoint_and_flags_off() {
        let rows = summary(&Config::default(), |_| panic!("no key_env to look up"));
        assert_eq!(get(&rows, "endpoint"), "legacy env / default");
        assert_eq!(get(&rows, "api key"), "none");
        assert_eq!(get(&rows, "terminal font"), "default");
        assert_eq!(get(&rows, "log level"), "debug");
        for f in ["generative_aids", "architecture_map", "education"] {
            assert_eq!(get(&rows, f), "off");
        }
    }

    #[test]
    fn selected_endpoint_shows_id_url_model() {
        let rows = summary(&with_endpoint(None, Some("qwen")), |_| false);
        assert_eq!(get(&rows, "endpoint"), "cloud — https://api.example.com/v1");
        assert_eq!(get(&rows, "model"), "qwen");
        let rows = summary(&with_endpoint(None, None), |_| false);
        assert_eq!(get(&rows, "model"), "first served model");
    }

    #[test]
    fn flags_and_font_reflect_config() {
        let mut c = Config::default();
        c.flags.education = true;
        c.ui.font = Some("JetBrains Mono".into());
        c.log_level = "info".into();
        let rows = summary(&c, |_| false);
        assert_eq!(get(&rows, "education"), "on");
        assert_eq!(get(&rows, "generative_aids"), "off");
        assert_eq!(get(&rows, "terminal font"), "JetBrains Mono");
        assert_eq!(get(&rows, "log level"), "info");
    }

    #[test]
    fn key_shows_name_and_presence_only() {
        let c = with_endpoint(Some("SYM_SETTINGS_TEST_KEY"), None);
        assert_eq!(get(&summary(&c, |n| n == "SYM_SETTINGS_TEST_KEY"), "api key"), "SYM_SETTINGS_TEST_KEY (set)");
        assert_eq!(get(&summary(&c, |_| false), "api key"), "SYM_SETTINGS_TEST_KEY (unset)");
        // Even with the real env var holding a value, only name + presence can reach the rows:
        // summary never receives a value, only a presence predicate.
        std::env::set_var("SYM_SETTINGS_TEST_KEY", "sk-live-SECRET-123");
        let rows = summary(&c, |n| std::env::var_os(n).is_some());
        std::env::remove_var("SYM_SETTINGS_TEST_KEY");
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|(l, v)| !l.contains("SECRET") && !v.contains("SECRET")), "{rows:?}");
        assert_eq!(get(&rows, "api key"), "SYM_SETTINGS_TEST_KEY (set)");
    }
}
