//! Operator config file (ARCHITECTURE-NEXT §1): built-in defaults → YAML file → runtime overlay.
//! A bad file is rejected and the caller keeps the previous good config.
//!
//! CONTRACT STUB — Agent A implements the bodies; signatures are fixed by the shared contract.

use crate::model::Config;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `$SYMBIOTE_CONFIG`, else `$XDG_CONFIG_HOME/symbiote/config.yaml`, else
/// `~/.config/symbiote/config.yaml`.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("SYMBIOTE_CONFIG") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("symbiote").join("config.yaml")
}

/// Missing file → `Ok(Config::default())`. Unparseable or invalid → `Err(reason)`.
pub fn load(_path: &Path) -> Result<Config, String> {
    Ok(Config::default())
}

/// Schema/value checks shared by file load and control overlay.
pub fn validate(_c: &Config) -> Result<(), String> {
    Ok(())
}

/// Change detector for the daemon tick; `None` when the file is absent.
pub fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
