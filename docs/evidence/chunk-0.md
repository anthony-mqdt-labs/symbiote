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

## T-bundle — bundle-relative tracks/logs (orchestrator)
- Test `util::tests::bundle_resources_only_inside_an_app_bundle`. RED: `left: None right: Some("/Applications/Symbiote.app/Contents/Resources")`. GREEN: core lib 20 passed.
- Proof in a real bundle: a copy of `dist/Symbiote.app` with only `tracks/go` lists only `go` (bundle path wins over the compile-time repo path).

## E — release pipeline + bundle script (opencode, reviewed by orchestrator)
- N/A red/green: CI YAML, shell, docs. Verified: action SHAs match tags (`git ls-remote`), `sh -n` ok, `scripts/bundle-macos.sh debug` builds an ad-hoc signed `Symbiote.app` (`Signature=adhoc`, `Identifier=com.example.symbiote`), smoke OK on the bundled binary. actionlint not installed (not added).

## A — config loader (Agent A) — merged fc41f60
- RED 2 passed / 13 failed against stub; GREEN `config_test 15 passed`. Workspace green, smoke OK.

## B — typed control + `symbiote control` CLI (Agent B) — merged 592f071
- RED 2 passed / 8 failed against stub; GREEN `control_test 10 passed` (incl. CLI e2e). Workspace green, smoke OK.

## B-fix — spoofable operator role (orchestrator, from automated security review)
- Finding: `--operator` / wire `source` let any same-user process claim operator and flip flags.
- Fix: `ClientMsg::Control` has no `source`; the daemon treats every socket request as `agent`; `--operator` removed. Operator flips flags via the config file only. `config::validate` reasons now pass through (value-safe by contract).
- RED (pre-fix code): `socket request claimed operator and was believed: {... "education":true ... "ok":true}`. GREEN: `control_reply_goes_to_requester_and_aid_needs_flag ... ok`.

## T-hotreload — config hot-reload e2e (orchestrator; Chunk 0 exit criterion)
- `config_hot_reload_and_bad_edit_keeps_previous`: characterization test, passed on first run — the behaviour landed in T0 (tick poll) + A (loader). RED N/A for that reason. Proves: file edit → `config_changed` within one tick; broken YAML → no broadcast, daemon alive, previous config still effective.

## T-map/practice — daemon wiring for Chunks 2–3 (orchestrator)
- `map_and_practice_are_flag_gated_ephemeral_aids` RED: `timed out waiting for map aid`. GREEN with `map_is_ignored_with_flag_off`. Tier 0 (no AI): map from `graph::build`, practice from the slice's authored `tier0_drill`; `events.jsonl` byte-identical before/after.

## Round 2 merges
- G (Agent G) live config font + Map/Practice buttons — RED 23/2 failed (`font_precedence…`, `task_buttons_follow_flags`), GREEN app 25 passed. Merged 510e96e.
- F (Agent F) `llm::config_from`, `compile_budget_with`, log-level filter, redacted `Debug` for `LlmConfig` — RED 1/6, GREEN `runtime_config_test 7 passed`.
- H (Agent H) `aid_emit::{extract, AID_PROMPT_ADDENDUM, parse_quiz, drill_prompt}` — RED 1/10, GREEN `aid_emit_test 11 passed`. Merged 92b5bb7.

## T-wire2 — daemon wiring of F + H (orchestrator)
- `tier1_assistant_aid_is_stripped_and_flag_gated_and_drill_is_practice` RED: `fence leaked into Focus: {… "```symbiote-aid …"}`. GREEN.
- `selecting_an_allowlisted_endpoint_switches_tier_live` RED (apply disabled): `timed out waiting for tier1 after selecting the endpoint`. GREEN.
- Stall → one practice offer per slice while `education` is on (aid `practice-offer`, Steps).
- Default `log_level` is `debug` (not `info`) so the vibes runtime-logging rule's IPC events keep flowing.
