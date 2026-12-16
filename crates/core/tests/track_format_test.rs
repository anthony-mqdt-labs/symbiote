//! Track files are TOML (track.toml, slices/NN-slug/slice.toml); legacy YAML is still read.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use symbiote_core::model::Slice;
use symbiote_core::store::Store;
use symbiote_core::track;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sym-trackfmt-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn bundled() -> Vec<PathBuf> {
    ["go", "go-mcp", "rust", "ts"].iter().map(|id| track::find_bundled(id).expect("bundled track")).collect()
}

/// Slice/TrackDef have no PartialEq; compare their serde form.
fn snapshot(t: &track::Track) -> Value {
    json!({"def": t.def, "slices": t.slices})
}

fn files_with_ext(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_with_ext(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

#[test]
fn bundled_tracks_are_toml_only() {
    for dir in bundled() {
        assert!(dir.join("track.toml").is_file(), "{}: track.toml", dir.display());
        let t = track::load(&dir).unwrap();
        // Every slice the rings list must load (content grows; a fixed count would not).
        let listed: usize = t.def.rings.iter().map(|r| r.slices.len()).sum();
        assert!(listed >= 6 && t.slices.len() == listed, "{}: {} loaded of {listed} listed", dir.display(), t.slices.len());
        for s in &t.slices {
            assert!(t.slice_dir(&s.id).join("slice.toml").is_file(), "{}: slice.toml", s.id);
        }
    }
    let mut yaml = vec![];
    files_with_ext(&track::tracks_dir(), "yaml", &mut yaml);
    files_with_ext(&track::tracks_dir(), "yml", &mut yaml);
    assert!(yaml.is_empty(), "YAML left under tracks/: {yaml:?}");
}

#[test]
fn multiline_lesson_survives_as_toml_multiline_string() {
    let dir = track::find_bundled("rust").unwrap();
    let raw = fs::read_to_string(dir.join("slices/01-record-codec/slice.toml")).unwrap();
    assert!(raw.contains("lesson = '''") || raw.contains("lesson = \"\"\""), "lesson is a multi-line string:\n{raw}");
    let s = track::load(&dir).unwrap().slice("01-record-codec").unwrap().clone();
    let lesson = s.lesson.unwrap();
    assert!(lesson.starts_with("Slicing panics on bad bounds; .get() returns Option:\n  let hdr"), "{lesson:?}");
    assert!(lesson.ends_with("early return.\n"), "trailing newline kept: {lesson:?}");
}

/// Every bundled track, re-emitted as a legacy YAML dir, loads to the identical structs.
#[test]
fn legacy_yaml_dir_loads_identically() {
    for dir in bundled() {
        let t = track::load(&dir).unwrap();
        let legacy = tmp(&format!("legacy-{}", t.def.track));
        fs::write(legacy.join("track.yaml"), serde_yaml::to_string(&t.def).unwrap()).unwrap();
        for s in &t.slices {
            let sd = legacy.join("slices").join(&s.id);
            fs::create_dir_all(&sd).unwrap();
            fs::write(sd.join("slice.yaml"), serde_yaml::to_string(s).unwrap()).unwrap();
        }
        assert_eq!(snapshot(&track::load(&legacy).unwrap()), snapshot(&t), "{}", t.def.track);
    }
}

const LEGACY_TRACK: &str = r#"track: legacy
title: "Legacy"
capstone: old
capstone_goal: "Still loads"
rings:
  - ring: 0
    slug: anchor
    goal: "One edit"
    slices: [00-anchor]
"#;

const LEGACY_SLICE: &str = r#"id: 00-anchor
ring: 0
goal: "Make it pass"
target_files: [src/a.rs]
probe_cmd: "cargo test"
hint: "Read the test."
lesson: |
  line one
    indented two
trigger_words: [x]
say_this_not_that:
  - avoid: "a"
    say: "b"
story_template: "Story."
concepts: [c]
tier0_drill:
  prompt: "Run it."
  quiz:
    question: "Q?"
    options: ["yes", "no"]
    answer_index: 0
"#;

fn legacy_dir(tag: &str) -> PathBuf {
    let d = tmp(tag);
    fs::write(d.join("track.yaml"), LEGACY_TRACK).unwrap();
    fs::create_dir_all(d.join("slices/00-anchor")).unwrap();
    fs::write(d.join("slices/00-anchor/slice.yaml"), LEGACY_SLICE).unwrap();
    d
}

#[test]
fn handwritten_legacy_yaml_still_loads_and_toml_wins() {
    let d = legacy_dir("hand");
    let t = track::load(&d).unwrap();
    assert_eq!(t.def.track, "legacy");
    assert_eq!(t.slices[0].lesson.as_deref(), Some("line one\n  indented two\n"));
    // A .toml beside a stale .yaml is preferred.
    fs::write(d.join("track.toml"), LEGACY_TRACK_TOML).unwrap();
    assert_eq!(track::load(&d).unwrap().def.title, "From TOML");
}

const LEGACY_TRACK_TOML: &str = r#"track = "legacy"
title = "From TOML"
capstone = "old"
capstone_goal = "Still loads"

[[rings]]
ring = 0
slug = "anchor"
goal = "One edit"
slices = ["00-anchor"]
"#;

/// The store records the presented slice as `.symbiote/slices/NN-slug.toml`, even when it
/// came from a legacy YAML track; both formats read back through the same loader.
#[test]
fn store_writes_materialized_slice_as_toml() {
    let root = tmp("store");
    let store = Store::open(&root).unwrap();
    let legacy = track::load(&legacy_dir("store-src")).unwrap();
    let s = &legacy.slices[0];
    store.save_slice(s).unwrap();
    let slices = root.join(".symbiote/slices");
    assert!(slices.join("00-anchor.toml").is_file());
    assert!(!slices.join("00-anchor.yaml").exists(), "never writes YAML");
    let back: Slice = track::read_def(&slices, "00-anchor").unwrap();
    assert_eq!(json!(back), json!(s));

    // An old project's .symbiote/slices/NN.yaml still reads.
    fs::write(slices.join("01-old.yaml"), LEGACY_SLICE.replace("00-anchor", "01-old")).unwrap();
    let old: Slice = track::read_def(&slices, "01-old").unwrap();
    assert_eq!(old.id, "01-old");
}
