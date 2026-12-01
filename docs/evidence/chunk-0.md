# Chunk 0 evidence — foundation: config + control + build pipeline

One entry per merged task (AGENT-WORKFLOW.md "Evidence to keep"). Merge gate after each:
`cargo test --workspace`, `cargo build --workspace`, `scripts/smoke.sh`.

## Provisional decision (operator to confirm)

**Config file format/location** (STATUS open decision): YAML at `$SYMBIOTE_CONFIG`, else
`$XDG_CONFIG_HOME/symbiote/config.yaml`, else `~/.config/symbiote/config.yaml`. Chosen because
`serde_yaml` is already a pinned dependency (tracks use it) — zero new deps — and YAML allows
comments in an operator-edited file. JSON would also be zero-dep but has no comments; TOML needs a
new crate. Reversible: only `config::path()` and `config::load()` know the format.

## T0 — shared contract (orchestrator)

- Files: `core/src/model.rs` (Config, Flags, LlmSettings, Endpoint, UiSettings, ControlSource,
  ControlOp, Aid, AidBody, Graph; `ClientMsg::Control`; `UiMsg::{ConfigChanged, ControlResult,
  PushAid}`), `core/src/daemon.rs` (load at boot, tick-poll reload, `on_control`, `send_to`,
  flag-gated `push_aid`), stubs `core/src/config.rs` + `core/src/control.rs` (fixed signatures),
  `app/src/workspace.rs` (no-op arms only), `core/tests/daemon_e2e.rs`, `scripts/smoke.sh`.
- Security shape: `Config` holds no secret values by construction (`Endpoint.key_env` names an env
  var), so broadcasting/dumping it cannot leak a key. Control replies go to the requester only.
- e2e tests now pin `SYMBIOTE_CONFIG` inside the temp root (never read the operator's real file).
- Test: `control_reply_goes_to_requester_and_aid_needs_flag`
- RED (reply dropped): `panicked at crates/core/tests/daemon_e2e.rs:94:9: timed out waiting for control_result` — `test result: FAILED. 0 passed; 1 failed`
- GREEN: workspace `12 + 19 + 6 passed, 0 failed`; clippy clean.
- Build: `cargo build --workspace` ok. Smoke: `SMOKE OK: app pid … alive 4s after daemon socket came up (flags off)`; no stray processes.
