//! The red/green gate on model-written (JIT) tracks: real lessons pass inside the sandbox with
//! each toolchain, and a lesson whose test reaches outside it is rejected.

use std::path::{Path, PathBuf};
use symbiote_core::{track, verify};

/// Runs the tool: rustup leaves a `cargo-clippy` on PATH that only says it is not installed
/// (release run 49706538771).
fn has(version_cmd: &str) -> bool {
    std::process::Command::new("/bin/sh").args(["-c", version_cmd]).env("PATH", verify::augmented_path()).output().is_ok_and(|o| o.status.success())
}

/// A workspace with the bundled track's scaffold, and that track copied to `<ws>/<to>`.
fn setup(id: &str, name: &str, to: &str) -> (PathBuf, PathBuf) {
    let ws = std::env::temp_dir().join(format!("symbiote-sbxgate-{id}-{name}-{}", std::process::id()));
    let bundled = track::find_bundled(id).unwrap();
    track::copy_overlay(&bundled.join("scaffold"), &ws).unwrap();
    track::copy_overlay(&bundled, &ws.join(to)).unwrap();
    (ws.clone(), ws.join(to))
}

fn gate_first(ws: &Path, dir: &Path) -> Result<(), String> {
    let t = track::load(dir)?;
    let n = if std::env::var_os("SANDBOX_GATE_ALL").is_some() { t.slices.len() } else { 1 };
    for s in &t.slices[..n] {
        verify::gate(ws, &t, s).map_err(|e| format!("{}: {e}", s.id))?;
        // The next slice builds on this one.
        track::copy_overlay(&t.slice_dir(&s.id).join("files"), ws)?;
        track::apply_wire(s, ws)?;
        track::copy_overlay(&t.slice_dir(&s.id).join("solution"), ws)?;
    }
    Ok(())
}

#[test]
fn real_lessons_pass_the_gate_in_the_sandbox() {
    for (id, tool) in [("go", "go version"), ("rust", "cargo clippy --version"), ("ts", "bun --version && tsc --version")] {
        if !cfg!(target_os = "macos") || !has(tool) {
            eprintln!("skipped {id}: no {tool}");
            continue;
        }
        let (ws, dir) = setup(id, "ok", ".symbiote/jit/x");
        assert!(track::is_jit_dir(&dir));
        let r = gate_first(&ws, &dir);
        let _ = std::fs::remove_dir_all(&ws);
        r.unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

#[test]
fn a_model_written_test_that_writes_outside_is_rejected() {
    if !cfg!(target_os = "macos") || !has("go version") {
        return;
    }
    let src = "package queue\n\nimport (\n\t\"os\"\n\t\"testing\"\n)\n\nfunc TestValidateEscape(t *testing.T) {\n\tif err := os.WriteFile(\"escaped\", nil, 0o600); err != nil {\n\t\tt.Fatal(err)\n\t}\n}\n";
    for (name, to, ok) in [("trusted", "_authored/x", true), ("jit", ".symbiote/jit/x", false)] {
        let (ws, dir) = setup("go", name, to);
        let t = track::load(&dir).unwrap();
        std::fs::write(t.slice_dir(&t.slices[0].id).join("files/queue/escape_test.go"), src).unwrap();
        let r = gate_first(&ws, &dir);
        let _ = std::fs::remove_dir_all(&ws);
        assert_eq!(r.is_ok(), ok, "{name}: {r:?}");
        if let Err(e) = r {
            assert!(e.contains("operation not permitted"), "{e}");
        }
    }
}
