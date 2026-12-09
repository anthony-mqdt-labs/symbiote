//! One project folder per track under a home folder (`~/Symbiote/<track>/`), so tracks never
//! share files and each keeps its own `.symbiote/` (progress, daemon socket, shell hooks).
//! The home's own `.symbiote/home.json` marks it and remembers the track last open.
//!
//! A home from before track switching holds one track's files directly. `open` moves them into
//! `<home>/<track>/` once, by renames only: nothing is deleted or overwritten, and a crash
//! midway resumes on the next launch (the legacy `.symbiote/` moves last).

use crate::model::State;
use crate::store::write_atomic;
use crate::util::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const MARKER: &str = "home.json";

#[derive(Serialize, Deserialize, Default)]
struct Marker {
    active: Option<String>,
}

/// What the app opens: `home` is `None` when switching is unavailable (a legacy root that could
/// not be moved yet); `root` is the folder the first session runs in (the home itself = no track).
#[derive(Debug, PartialEq)]
pub struct Layout {
    pub home: Option<PathBuf>,
    pub root: PathBuf,
}

pub fn is_home(dir: &Path) -> bool {
    dir.join(".symbiote").join(MARKER).is_file()
}

fn read_marker(home: &Path) -> Marker {
    fs::read_to_string(home.join(".symbiote").join(MARKER)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Remember `folder` (a child of `home`) as the track to reopen on the next launch.
pub fn set_active(home: &Path, folder: Option<&str>) -> std::io::Result<()> {
    fs::create_dir_all(home.join(".symbiote"))?;
    let m = Marker { active: folder.map(str::to_string) };
    write_atomic(&home.join(".symbiote").join(MARKER), serde_json::to_string(&m).unwrap_or_default().as_bytes())
}

/// Folder name for a track id or custom brief: plain `[a-z0-9-_]`, never a path.
pub fn folder_name(id: &str) -> String {
    let s: String = id.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let s: String = s.trim_matches('-').chars().take(40).collect();
    if s.is_empty() { "track".into() } else { s }
}

fn load_state(dir: &Path) -> Option<State> {
    serde_json::from_str(&fs::read_to_string(dir.join(".symbiote/state.json")).ok()?).ok()
}

/// Decide the layout for a launch folder. `daemon_alive` says whether a daemon still serves a
/// folder: a legacy root is never moved from under a running daemon.
pub fn open(launch: &Path, daemon_alive: impl Fn(&Path) -> bool) -> Layout {
    // Launched inside a track folder (e.g. from its terminal): the home is its parent.
    if let Some(parent) = launch.parent().filter(|p| is_home(p)) {
        let name = launch.file_name().map(|n| n.to_string_lossy().to_string());
        let _ = set_active(parent, name.as_deref());
        return Layout { home: Some(parent.to_path_buf()), root: launch.to_path_buf() };
    }
    if !is_home(launch) {
        if let Some(track) = load_state(launch).and_then(|s| s.track) {
            if daemon_alive(launch) {
                log("warn", "root_migration_deferred", json!({"root": launch, "reason": "a daemon still serves this folder"}));
                return Layout { home: None, root: launch.to_path_buf() };
            }
            match migrate(launch, &track) {
                Ok(dest) => {
                    let name = folder_name(&track);
                    if let Err(e) = set_active(launch, Some(&name)) {
                        log("error", "home_marker_write_failed", json!({"error_type": "io", "message": e.to_string()}));
                    }
                    return Layout { home: Some(launch.to_path_buf()), root: dest };
                }
                Err(e) => {
                    log("error", "root_migration_failed", json!({"error_type": "migration", "message": e, "root": launch}));
                    return Layout { home: None, root: launch.to_path_buf() };
                }
            }
        }
        if let Err(e) = set_active(launch, None) {
            log("error", "home_marker_write_failed", json!({"error_type": "io", "message": e.to_string()}));
        }
    }
    let active = read_marker(launch).active.map(|a| launch.join(folder_name(&a))).filter(|d| d.is_dir());
    Layout { home: Some(launch.to_path_buf()), root: active.unwrap_or_else(|| launch.to_path_buf()) }
}

/// Move a legacy single-track home's files into `<home>/<track>/` by renames, never replacing
/// anything. Staged in a hidden sibling so a learner folder named like the track is not touched.
pub fn migrate(home: &Path, track: &str) -> Result<PathBuf, String> {
    let name = folder_name(track);
    let dest = home.join(&name);
    if dest.exists() {
        return Err(format!("{} already exists; leaving the project where it is", dest.display()));
    }
    let staging = home.join(format!(".{name}.migrating"));
    fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let entries: Vec<_> = fs::read_dir(home).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name()).collect();
    let mut moved = 0;
    for n in entries.iter().filter(|n| n.as_os_str() != ".symbiote" && **n != *staging.file_name().unwrap_or_default()) {
        let to = staging.join(n);
        if to.exists() {
            return Err(format!("{} already exists in the staging folder", to.display()));
        }
        fs::rename(home.join(n), &to).map_err(|e| format!("moving {}: {e}", n.to_string_lossy()))?;
        moved += 1;
    }
    let st_dir = staging.join(".symbiote");
    if st_dir.exists() {
        return Err(format!("{} already exists in the staging folder", st_dir.display()));
    }
    fs::rename(home.join(".symbiote"), &st_dir).map_err(|e| format!("moving .symbiote: {e}"))?;
    // A custom (JIT) track lives under .symbiote/jit/: its absolute path moves with it.
    let state_path = st_dir.join("state.json");
    if let Some(mut st) = load_state(&staging) {
        let old = home.join(".symbiote");
        if let Some(rest) = st.track_dir.as_deref().and_then(|d| Path::new(d).strip_prefix(&old).ok()) {
            st.track_dir = Some(dest.join(".symbiote").join(rest).to_string_lossy().to_string());
            let text = serde_json::to_string_pretty(&st).map_err(|e| e.to_string())?;
            write_atomic(&state_path, text.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    fs::rename(&staging, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    log("info", "root_migrated", json!({"from": home, "to": dest, "track": track, "entries_moved": moved}));
    Ok(dest)
}

/// How far a track folder has got: the current slice's place in track order, or done.
#[derive(Debug, PartialEq)]
pub struct Progress {
    pub track: String,
    pub title: String,
    pub goal: String,
    pub at: usize,
    pub of: usize,
    pub done: bool,
}

pub fn progress(folder: &Path) -> Option<Progress> {
    let st = load_state(folder)?;
    let track = st.track.clone()?;
    let t = crate::track::load(Path::new(st.track_dir.as_deref()?)).ok()?;
    let of = t.slices.len();
    let pos = st.slice_id.as_deref().and_then(|id| t.slices.iter().position(|s| s.id == id));
    let done = pos.is_none() && of > 0 && st.passed_slices.len() >= of;
    let at = pos.map(|i| i + 1).unwrap_or(if done { of } else { 1 });
    Some(Progress { track, title: t.def.title, goal: t.def.capstone_goal, at, of, done })
}

/// Every track folder under `home` with a started track, by folder name.
pub fn started(home: &Path) -> Vec<(String, Progress)> {
    let mut out: Vec<_> = fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| Some((e.file_name().to_string_lossy().to_string(), progress(&e.path())?)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("sym-home-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        fs::canonicalize(&p).unwrap()
    }

    fn legacy(home: &Path, track: &str, track_dir: &str) {
        fs::create_dir_all(home.join(".symbiote/jit/x")).unwrap();
        let st = State { track: Some(track.into()), track_dir: Some(track_dir.into()), slice_id: Some("01-a".into()), ..Default::default() };
        fs::write(home.join(".symbiote/state.json"), serde_json::to_string(&st).unwrap()).unwrap();
        fs::create_dir_all(home.join("src")).unwrap();
        fs::write(home.join("src/main.go"), "package main // learner work\n").unwrap();
        fs::write(home.join("go.mod"), "module x\n").unwrap();
    }

    #[test]
    fn legacy_home_moves_into_its_track_folder_without_losing_anything() {
        let home = tmp("legacy");
        let jit = home.join(".symbiote/jit/x").to_string_lossy().to_string();
        legacy(&home, "Go", &jit);
        let l = open(&home, |_| false);
        assert_eq!(l, Layout { home: Some(home.clone()), root: home.join("go") });
        assert_eq!(fs::read_to_string(home.join("go/src/main.go")).unwrap(), "package main // learner work\n");
        assert!(home.join("go/go.mod").is_file() && !home.join("src").exists() && !home.join("go.mod").exists());
        let st = load_state(&home.join("go")).unwrap();
        assert_eq!(st.slice_id.as_deref(), Some("01-a"), "progress moved with the files");
        assert_eq!(st.track_dir.unwrap(), home.join("go/.symbiote/jit/x").to_string_lossy(), "custom track path follows");
        assert!(is_home(&home) && !home.join(".go.migrating").exists());
        // Relaunch: the same layout, nothing moves twice.
        assert_eq!(open(&home, |_| false), l);
        // Launched from inside the track folder: same home.
        assert_eq!(open(&home.join("go"), |_| false), l);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn migration_never_overwrites_and_waits_for_a_live_daemon() {
        let home = tmp("clash");
        legacy(&home, "go", "/bundled/tracks/go");
        assert_eq!(open(&home, |_| true), Layout { home: None, root: home.clone() }, "a running daemon keeps its folder");
        assert!(home.join("src/main.go").is_file());
        // A learner folder already named like the track: refuse, keep everything in place.
        fs::create_dir_all(home.join("go")).unwrap();
        fs::write(home.join("go/notes.txt"), "mine").unwrap();
        assert_eq!(open(&home, |_| false), Layout { home: None, root: home.clone() });
        assert_eq!(fs::read_to_string(home.join("go/notes.txt")).unwrap(), "mine");
        assert!(home.join("src/main.go").is_file() && home.join(".symbiote/state.json").is_file());
        assert_eq!(load_state(&home).unwrap().track_dir.as_deref(), Some("/bundled/tracks/go"), "bundled path untouched");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn interrupted_migration_resumes() {
        let home = tmp("resume");
        legacy(&home, "go", "/bundled/tracks/go");
        // A crash after the first rename: one entry already staged, .symbiote still at home.
        fs::create_dir_all(home.join(".go.migrating")).unwrap();
        fs::rename(home.join("go.mod"), home.join(".go.migrating/go.mod")).unwrap();
        assert_eq!(open(&home, |_| false).root, home.join("go"));
        assert!(home.join("go/go.mod").is_file() && home.join("go/src/main.go").is_file() && home.join("go/.symbiote/state.json").is_file());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn fresh_home_reopens_the_last_track() {
        let home = tmp("fresh");
        assert_eq!(open(&home, |_| false), Layout { home: Some(home.clone()), root: home.clone() }, "no track yet: the home itself");
        fs::create_dir_all(home.join("rust")).unwrap();
        set_active(&home, Some("rust")).unwrap();
        assert_eq!(open(&home, |_| false).root, home.join("rust"));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn folder_names_are_plain() {
        assert_eq!(folder_name("go"), "go");
        assert_eq!(folder_name("A key/value store!"), "a-key-value-store");
        assert_eq!(folder_name("../.."), "track");
        assert_eq!(folder_name(""), "track");
    }
}
