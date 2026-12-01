//! Effective `Config` → runtime settings (ARCHITECTURE-NEXT §1): endpoint selection, key
//! presence-only reporting, compile-deadline override, log-level filter.
//! Env-mutating tests each use their own variable name so parallel tests cannot race.

use std::time::Duration;
use symbiote_core::llm::{compile_budget, compile_budget_with, config, config_from};
use symbiote_core::model::{Endpoint, LlmSettings};
use symbiote_core::util::level_enabled;

fn settings(key_env: Option<&str>) -> LlmSettings {
    LlmSettings {
        endpoints: vec![
            Endpoint { id: "spark".into(), url: "http://127.0.0.1:8102/v1/".into(), model: None, key_env: None },
            Endpoint {
                id: "remote".into(),
                url: "https://example.com/api/v1".into(),
                model: Some("m-1".into()),
                key_env: key_env.map(str::to_string),
            },
        ],
        selected: Some("remote".into()),
        compile_timeout_s: None,
    }
}

#[test]
fn selected_endpoint_is_used() {
    let mut s = settings(None);
    let cfg = config_from(&s);
    assert_eq!(cfg.url, "https://example.com/api/v1");
    assert_eq!(cfg.model.as_deref(), Some("m-1"));
    assert_eq!(cfg.describe()["endpoint"], "remote");
    assert_eq!(cfg.describe()["api_key"], "unset");

    s.selected = Some("spark".into());
    let cfg = config_from(&s);
    assert_eq!(cfg.url, "http://127.0.0.1:8102/v1", "trailing '/' trimmed");
    assert_eq!(cfg.model, None);
}

#[test]
fn no_selection_falls_back_to_legacy_env() {
    let mut s = settings(None);
    s.selected = None;
    let cfg = config_from(&s);
    let legacy = config();
    assert_eq!(cfg.url, legacy.url);
    assert_eq!(cfg.model, legacy.model);
    assert_eq!(cfg.describe()["endpoint"], "legacy-env");
    assert_eq!(config_from(&LlmSettings::default()).describe()["endpoint"], "legacy-env");
}

#[test]
fn key_read_from_key_env_and_reported_as_presence_only() {
    const VAR: &str = "SYMBIOTE_TEST_RTCFG_KEY_PRESENT";
    const SECRET: &str = "sk-rtcfg-very-secret-1234";
    std::env::set_var(VAR, SECRET);
    let cfg = config_from(&settings(Some(VAR)));
    let d = cfg.describe();
    assert_eq!(d["api_key"], "set");
    assert!(!d.to_string().contains(SECRET), "describe leaked the key: {d}");
    std::env::remove_var(VAR);
}

#[test]
fn empty_or_missing_key_env_is_unset() {
    const VAR: &str = "SYMBIOTE_TEST_RTCFG_KEY_EMPTY";
    std::env::set_var(VAR, "");
    assert_eq!(config_from(&settings(Some(VAR))).describe()["api_key"], "unset");
    std::env::remove_var(VAR);
    assert_eq!(config_from(&settings(Some(VAR))).describe()["api_key"], "unset");
}

#[test]
fn debug_redacts_key() {
    const VAR: &str = "SYMBIOTE_TEST_RTCFG_KEY_DEBUG";
    const SECRET: &str = "sk-rtcfg-debug-secret-5678";
    std::env::set_var(VAR, SECRET);
    let cfg = config_from(&settings(Some(VAR)));
    std::env::remove_var(VAR);
    let dbg = format!("{cfg:?}");
    assert!(!dbg.contains(SECRET), "Debug leaked the key: {dbg}");
    assert!(dbg.contains("example.com"), "Debug should still show the url: {dbg}");
}

#[test]
fn compile_override_takes_precedence_and_below_15_is_ignored() {
    assert_eq!(compile_budget_with(Some(42)).timeout, Duration::from_secs(42));
    assert_eq!(compile_budget_with(Some(15)).timeout, Duration::from_secs(15));
    assert_eq!(compile_budget_with(Some(14)).timeout, compile_budget().timeout);
    assert_eq!(compile_budget_with(Some(0)).timeout, compile_budget().timeout);
    assert_eq!(compile_budget_with(None).timeout, compile_budget().timeout);
    assert_eq!(compile_budget_with(Some(42)).max_tokens, compile_budget().max_tokens);

    // Config override beats the env override; the env still beats the derived default.
    // Only this test touches SYMBIOTE_COMPILE_TIMEOUT_S in this binary.
    std::env::set_var("SYMBIOTE_COMPILE_TIMEOUT_S", "30");
    assert_eq!(compile_budget_with(Some(42)).timeout, Duration::from_secs(42));
    assert_eq!(compile_budget_with(Some(14)).timeout, Duration::from_secs(30));
    assert_eq!(compile_budget().timeout, Duration::from_secs(30));
    std::env::remove_var("SYMBIOTE_COMPILE_TIMEOUT_S");
}

#[test]
fn log_level_ordering() {
    assert!(level_enabled("debug", "debug"));
    assert!(level_enabled("info", "warn"));
    assert!(!level_enabled("info", "debug"));
    assert!(!level_enabled("warn", "info"));
    assert!(level_enabled("warn", "warn"));
    assert!(!level_enabled("error", "warn"));
    // error/critical always pass, whatever the floor.
    assert!(level_enabled("error", "error"));
    assert!(level_enabled("error", "critical"));
    // Unknown event levels are kept rather than silently lost.
    assert!(level_enabled("error", "weird"));
}
