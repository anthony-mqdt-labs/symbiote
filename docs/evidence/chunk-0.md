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
  `app/src/workspace.rs` (no-op arms at the time; superseded by C/G), `core/tests/daemon_e2e.rs`, `scripts/smoke.sh`.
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

## Backfill (audit M3) — entries recorded from the agents' hand-back reports
- C (Agent C) aid cards — merged d6a7589 (branch 9a1a59f). RED 1: `2 passed; 7 failed` (e.g. `flag_off_ignores_push` aid.rs:82, `caps_at_three_dropping_oldest` :111). RED 2 (any-flag refinement): `8 passed; 2 failed` (`any_single_aid_flag_enables`, `turning_the_last_flag_off_clears`). GREEN aid tests 10 passed; app 22 passed. Build ok; smoke OK flags off. Render verified by the orchestrator in a flag-on window (steps + practice drill cards, pane scrolls).
- D (Agent D) Go graph — merged 92c7f48 (branch 1466e7c). RED `1 passed; 6 failed` (e.g. `go_module_calls_and_imports_edges left: []`). GREEN `graph_test 8 passed`. Build ok; smoke OK flags off.
- F merge commit: f79e048. c94edb6 = design build-out doc commit (N/A: docs).
- Orchestrator merge gate after each merge (A, B, B-fix, C+D, G, F+H, T-map, T-wire2): `cargo test --workspace` green, `cargo build --workspace` ok, `scripts/smoke.sh` → `SMOKE OK … (flags off)`. These ran but per-merge output lines were not pasted at the time; from here on each entry carries them.

## Chunk boundary: verify-track + audit
- `symbiote verify-track all --git`: 18/18 slices red→green verified, `EXIT=0`.
- Audit (docs/agents/AUDIT.md, chunks 0–3 in one report): 1 high, 4 medium, 6 low. All fixed in T-audit below except operator decisions.

## T-audit — fixes (orchestrator; trivial doc/CI items by opencode)
- H1 Tier 0 Practice revealed the graded slice drill. Now an explanatory Steps aid; stall offer Tier 1 only. RED: `Tier 0 practice must not be a drill: {… "errors.Is(err, ErrMissingID)" …}`. GREEN.
- M1 `log_level` agent-writable could silence the audit log → file-only. RED: `assertion failed: set(&mut live, Agent, "log_level", json!("error")).is_err()`. GREEN.
- M2 flags-off assistant-aid test strengthened (no `push_aid` drain + state.json check). Passed on first run (code was correct; test was weak) — characterization.
- M4 endpoint URL with `?api_key=`/`#` → rejected. RED: `url_with_query_or_fragment_rejected … FAILED`. GREEN.
- L1 failed-drill fallback now honours the live `education` flag. L2 map capped at check_aid limits (200 nodes/400 edges, title notes truncation). L3 `aid_pushed` logs kind/len only. L4 YAML type errors no longer quote values — RED: `error quoted the value: … invalid type: string "sk-secret-value"`. GREEN.
- L5 stale comments fixed; L6 release workflow pins rustc 1.98.1 (opencode, reviewed).

## T-mapnotes — Chunk 2 AI annotation layer (orchestrator)
- `tier1_map_gets_a_commentary_note_beside_the_deterministic_diagram` RED: `timed out waiting for map notes`. GREEN. Gate: workspace 110 passed / 0 failed, clippy clean, `SMOKE OK … (flags off)`.
- The diagram is unchanged and deterministic; notes are a separate `map-notes` Steps card titled "(assistant)", gated on `architecture_map`, Tier 1 only.
- `aids_vanish_on_daemon_restart`: characterization (passes by design: aids are in-memory only); closes the Chunk 1 restart criterion with evidence.

## T-ollama — real-provider experiment + served-model fix (orchestrator)
- Experiment: stock Ollama on a throwaway port selected via config only → Tier 1, real `/hint` reply ~9 s (`qwen3.5:0.8b-mlx`, model omitted → auto-picked).
- Bug found: `model: qwen3.5` (not served; served id `qwen3.5:0.8b-mlx`) → UI claimed Tier 1, every request `http 404`. Fix: `llm::pick_model` requires the configured model to be served (unlisted providers trusted). RED: `llm::tests::configured_model_must_be_served … FAILED`; GREEN. `health_check` now logs the final verdict + reason: `"pass":false,"reason":"model \"qwen3.5\" is not served by this endpoint (served: qwen3.5:0.8b-mlx)"` (verified against live Ollama).
- Gate: workspace 112 passed / 0 failed, clippy clean, `SMOKE OK … (flags off)`.
- CI recipe run locally: `cargo build --workspace --release --locked` ok; `scripts/bundle-macos.sh release` → 12 MB ad-hoc signed `Symbiote.app` + zip; smoke OK on the bundled release binary. (GitHub run itself still pending a remote.)

## Chunk 4 (started) — decision-independent parts
- S (Agent S) settings card + `config::TEMPLATE`/`write_template` (create_new, 0600, never overwrites) — RED config_test 17/5, settings 0/4; GREEN config_test 22, settings 4. Render screenshot reviewed by orchestrator. Merged.
- User guide `docs/USER-GUIDE.md` (opencode; orchestrator corrected the folder-picker claim and command descriptions).
- T-finder: `daemon::finder_fallback` — RED `left: "/" right: "/Users/u/Symbiote"`; GREEN. Wired into the app. Real check: app launched from cwd `/` with a throwaway HOME stays alive and creates `~/Symbiote/.symbiote/{artifacts,shell,slices,state.json}`.
- **Process gap found and fixed:** `cargo test` never rebuilds `symbiote-app`, so orchestrator merge-gate smokes after app-side merges (G, S) may have exercised a stale app binary. `scripts/smoke.sh` now builds first. Re-run on the current tree (all merges included): `SMOKE OK … (flags off)`; workspace tests all green.
- T-installed: release bundle copied to a fresh location, launched Finder-style (cwd `/`, throwaway HOME, no SYMBIOTE_* env): track picker `[go, rust, ts]` from bundled Resources, `start_track go` → slice `00-anchor` red with `queue/{job,validate,validate_test}.go` in `~/Symbiote`, logs in `~/Library/Logs/Symbiote/{symbiote-app,symbiote-daemon}`, no stray processes. Chunk 4 exit ("install, configure and run without building") holds for an ad-hoc bundle on this machine; other machines still face Gatekeeper (decision 3).

## Operator decisions 2026-11-30 → implemented
- Config format **TOML** (operator): Agent T — RED config_test 7/19, GREEN 26/26; new crates `toml 1.2.3` (+ toml_parser, toml_datetime, serde_spanned, winnow), all `build = false`, no build scripts, `=`-pinned, default features off. Tracks stay YAML. Legacy `config.yaml` now logs `config_legacy_yaml_ignored`. Gate green, smoke OK, verify-track go 6/6.
- V (Agent V) static node-link diagram view — RED 1/7, GREEN diagram 8; screenshot reviewed (map + 6-node producer/consumer, calls blue / imports amber, no overlaps).
- Tier 1: any OpenAI-compatible endpoint + presets (operator) — presets in the TOML template; guided setup is the next task.
- Distribution: local ad-hoc signing for now (operator).
- T-reason: `UiMsg::Mode.reason` (contract) — `offline_mode_carries_the_health_reason` RED: `Tier 0 must say why: {… "label":"[offline: drill mode]" …}` (no reason field); GREEN.
- W (Agent W) guided Tier 1 setup — `toml_edit =0.25.21` (no new lockfile crates, no build scripts). RED config 26/5, setup 0/2(+1 trivially passing), settings 0/2; GREEN config 31, setup 3, settings 6. Merged d4e0412.
- Live check (orchestrator): `live_setup::probe_then_use_endpoint_reaches_tier1` (ignored by default) against real Ollama on :11555 → probe ok, `use_endpoint` wrote template-based TOML with `selected = "ollama"`, daemon hot-reloaded to Tier 1. `ok`.
- T-ediag (Chunk 3 education diagrams): `/diagram [topic]` → model Graph (≤12 nodes, edges must reference nodes) → `concept` Diagram aid gated on `education`, rendered by V's diagram view. RED: `parse_graph_accepts_small_concept_graphs_only … FAILED`, `diagram_command_pins_an_education_diagram_only_with_flag … timed out`. GREEN; `events.jsonl` unchanged. Gate green, smoke OK.

## Delta audit (2ea751f..e63b72f): 0 critical/high, 3 medium, 6 low → fixes
- M3 side requests flipped Focus busy: RED `side_requests_never_touch_the_focus_busy_state: a map request touched the learner's Focus/busy state: {"busy":true,…}`; GREEN. Drill/MapNotes/Diagram no longer set/clear busy, their failures log only (`side_request_failed`), one map-notes request in flight (slot freed on any outcome incl. stale/failed).
- L3 every aid source now passes `check_aid` (plus node id ≤256 / label ≤120 / edge kind ≤24). L5 empty `HOME` → no Finder fallback (unit test extended).
- M1, M2, L1, L2, L4 → Agent X (config/llm). L6 docs → opencode.
- Evidence-gap corrections from the audit: V's RED had 6/7 tests effectively characterization (layout stub returned defaults that some assertions tolerated); W's `presets_are_the_three_local_servers` is characterization; 3c38a16 daemon log line has no dedicated test (helper is tested).
- Observed flake: `tier1_lsp_diag_and_auto_interviewer` timed out once ("graded feedback", 20 s) during a workspace run while another agent was compiling; 3/3 isolated + 4/4 full e2e runs pass with and without this change. Not masked; watch for recurrence.
- X (Agent X) M1 symlink target, M2 pinned model kept, L1 redaction (found a real multi-line-string leak in RED: `llm.sk-SECRET: invalid value`), L4 mtime check + dir fsync, L2 64-char id caps — RED→GREEN per item, config_test 37, setup 7. Docs (prerequisites, Detect/Use, legacy warning) committed with it.
- Flake root-caused: `tier1_lsp_diag_and_auto_interviewer` answered on the saved persona, but `mock_q` is only set when the interview question reply lands → under load the answer was routed as an ordinary question. Deterministic RED by delaying the fake interviewer reply 1.5 s (`timed out waiting for graded feedback`, 2/2). Fix: the test waits for the question to be shown (the real user ordering). GREEN 3/3 full e2e runs with the delay kept. Bug wiki: symbiote-rust-interview-answer-race-001.

## Operator decision 2026-12-01: `llm.selected` file-only + LLM list in UI
- Y (Agent Y): control denies `llm.selected` for every source — RED `selected_is_file_only` (9/1), GREEN; Settings "LLMs" list with live status (in use · Tier 1 · model / selected · Tier 0 — reason / legacy), per-endpoint Use (config::use_endpoint, keeps pinned model + key_env) — RED settings 4/4, GREEN 8. Screenshot reviewed.
- Orchestrator: Detect no longer offers Use for presets already configured (would overwrite their url) — RED `configured_preset_has_no_use_button`, GREEN.
- CI first run (46652369268) failed at "Install Metal toolchain": runner xcodebuild lacks -downloadComponent (exit 64) and already ships metal → step now conditional on `xcrun --find metal`; checkout/upload-artifact → v7 (SHA-pinned, node24). Re-run pending operator push (workflow-file changes need a workflow-scoped credential).
- Release run 46670457296: Metal step fixed (passed), build passed; 9 track-materializing e2e tests timed out on the runner (no Go/Bun). They now skip when the track toolchain is missing; local run 16/16. Documented in PACKAGING.md.
- Release run 46693649607: 8/9 fixed; `tier0_terminal_event_to_ui_objects` hit its 30 s slice wait under parallel load on the runner (Bun present, no downloads). Toolchain waits now share `TOOLCHAIN_WAIT_S = 120` (returns on match; local wall time unchanged 13.5 s).
- Diagnostic dump paid off (run 46708311472): daemon log `red gate … /bin/sh: bun: command not found` — runner has no Bun; the tier0 test was guarded on "haskell" (first start_track in its body) by my insertion script. Guard fixed to "ts"; toolchain() now panics on unknown tracks.
- **Release run 46712875412: green.** Artifact `symbiote-macos-arm64` → `Symbiote-0.1.0-macos-arm64.zip` (sha256 4f911c13…8daf). Downloaded from GitHub, `codesign --verify --deep` ok (ad-hoc), launched Finder-style (cwd `/`, throwaway HOME, no SYMBIOTE_* env): picker `[go, rust, ts]`, slice `00-anchor` red with `queue/*.go` in `~/Symbiote`, logs in `~/Library/Logs/Symbiote`, no strays. **Chunk 4 exit criterion met with a CI-built artifact** (other machines still need Gatekeeper "Open Anyway"/xattr — ad-hoc by operator decision).
- T-practice contract (operator decision: author practice items): `Slice.practice: Option<Quiz>`; `track::check_practice` (2-6 options, in-range answer, must differ from the graded tier0_drill) wired into verify-track; Tier 0 Practice shows it when present. RED `practice_items_are_well_formed_and_not_the_graded_drill` ("needs 2-6 options"), GREEN. Tracks migrated to TOML by Agent M (verify-track 18/18; serde_yaml kept for legacy reads).
- P (Agent P): `[practice]` quiz on all 18 slices; verify-track all --git 18/18 with check_practice; orchestrator spot-checked rust/00, rust/03, go/03, ts/05 answers. e2e expectation updated: Tier 0 Practice → authored practice drill (never the graded one).
- G2 (Agent G2): Go slices 06-lease-heartbeat-bug (R2), 07-job-deadline (R3), 08-durable-log (R4), 09-graceful-drain (R4), each with practice item; reds are real `--- FAIL`s. Track test now checks every listed slice loads (no fixed count). **verify-track all --git: 22/22** (go 10, rust 6, ts 6). Gate green, smoke OK.
- **v0.1.0 published** (https://github.com/anthony-mqdt-labs/symbiote/releases/tag/v0.1.0). Tag build 46720580527 never got a macOS arm64 runner (2× "job was not acquired"); attached the end-to-end-verified zip from green run 46712875412 (835e807; tag 55ba0ee differs only in STATUS.md/evidence). Asset digest sha256:4f911c13…8daf matches the verified artifact.
- **v0.2.0 released** (tag 6dbb630, version bumped so app + zip say 0.2.0). Tag build 46736513603 green on first attempt, workflow attached `Symbiote-0.2.0-macos-arm64.zip` (sha256 a1052567…9e39). Downloaded from the public release: hash matches, codesign ok, Info.plist 0.2.0, Finder-style launch → picker + Go slice 00 red, no strays. Pre-tag CI build of main (46726667284, 3rd attempt after runner starvation) also verified end-to-end.
- T4 + R4: TypeScript slices 06-idempotent-post, 07-amount-limits, 08-snapshot-replay, 09-expected-version; Rust slices 06-offset-index-bug, 07-put-errors, 08-checked-recovery, 09-snapshot-checkpoint — each with practice item, reds are real test failures. **verify-track all --git: 30/30** (go/rust/ts 10 each). Workflow note added: rebuild in the worktree before verifying track content (copied target/ bakes in the main tracks path).
- **Content audit (55ba0ee..7a84219 tracks/)**: all quiz answers correct (experiments), TOML migration lossless. Fixed: CRITICAL go/09 lesson taught a data race (lesson fixed; `TestDrainDeadlineRacesEnd` fails 20/20 runs under -race for the unlocked version); HIGH go/09 idle-only-while-draining (`TestDrainAfterEarlyFinish`), ts/06 retry returns first result (wrong fix: "Expected 100, Received 150"), rust/07 bytes-not-chars (wrong fix fails both new rows); MEDIUM practice/lesson/hint fix-leaks rewritten as guiding questions (incl. ts/06 and rust/07 hints the agents/orchestrator caught beyond the audit); LOW explanation/story accuracy. verify-track all --git 30/30, gate green.
- K (Agent K): map builder covers Rust (mod/use/crate paths, raw strings, lifetimes) and TS (relative imports incl. .js mapping, exports) — RED 6 failed, GREEN graph_test 14; integration-test files excluded from the name index (fixed false edges found on the real kvlog sample). Merged 45496ba.
- **v0.3.0 released** (tag 15d0330). Tag build 46754752134 green first attempt; `Symbiote-0.3.0-macos-arm64.zip` (sha256 ce0f2ba7…ed4e) downloaded from the public release: hash matches, codesign ok, Info.plist 0.3.0, bundled tracks go/rust/ts 10/10/10, Finder-style launch → picker + Rust slice 00 red (src/key.rs, lib.rs), no strays.

## UX polish pass (operator choice 2026-12-01)
- Real-app walkthrough audit (17 findings, screenshots). Fixed by two agents (app: dock order Tasks→Settings→Aids→Quiz→Glossary + "Quiz ready ↓" pointer, verb buttons, friendly check labels, review line, Recommended tag, LLM row, flag labels, legend/arrowheads, glossary sections; daemon: red excerpt in task card after every probe, plain offline/health wording, drill step only after green and ticked on answer, practice no-slice, "Slice done ✓" notice). Finding #5 (banner typed into the learner's shell) deliberately skipped: it would write into the learner's shell/history.
- Orchestrator combined check in the real app: offline copy, visible red, labels all render; found the excerpt dropped Go's located assertion line → `failure_excerpt` keeps `file:line` lines. RED `excerpt_keeps_located_assertion_lines`, GREEN. verify-track 30/30, gate green.
- **v0.4.0 released** (tag 59a3ca9, UX polish pass). Tag build 46775210097 green; `Symbiote-0.4.0-macos-arm64.zip` (sha256 563a1c49…13e0) downloaded from the public release: hash matches, codesign ok, Info.plist 0.4.0, Finder-style launch → red probe shows the located assertion `validate_test.go:21: Validate("") = <nil>, want job: missing id`, no strays.

## architecture_map surfaced by the operator (2026-12-01)
- Pre-surfacing review: blockers fixed — walk budget (20k entries) + refuse $HOME, `/` and top-level user folders ($HOME 11.0 s → 41 µs, `/` 29.7 s → 4 µs), single in-flight build; plus the walk never enters Documents/Desktop/Downloads/Library/Pictures/Movies/Music from any root (RED `private_user_folders_are_never_entered`, GREEN). Should-fixes: map trimmed not dropped, empty-project message, colliding labels disambiguated, text fallback explains itself.
- Flip: `Flags::default()` has `architecture_map: true` (others false); template, tests (8 that asserted all-off = the RED), smoke wording ("default flags"), README/USER-GUIDE (incl. Tier 1 privacy disclosure), ROADMAP/ARCHITECTURE-NEXT/STATUS/process docs updated. Real app with no config: Show map present, Practice hidden, Rust map renders with `src/key.rs` vs `tests/key.rs`. Gate green.

## Education pre-surfacing review → hardening (2026-12-01/02)
- Review: "practice is not proof" holds; Tier 0 solid; blockers in Tier 1. Fixed:
  - B1 one education request in flight (`edu_pending`), side-request errors never take the session offline, a failed drill falls back to the authored item — RED `one_education_request_in_flight_and_drill_errors_fall_back` (3 drill requests vs 1), GREEN.
  - B2 the Practice button always uses the audited `[practice]` item (Tier 1 too); only `/drill <topic>` asks the model, titled "Practice (assistant)" — RED `practice_button_uses_the_authored_item_in_tier1` (1 request vs 0), GREEN.
  - Stall offer: once per slice per run, never after a cold return (in memory only — no learner-data structures). `stall_offers_practice_once_per_slice`; `no_practice_offer_after_a_cold_return` (orchestrator fixed its setup: real scaffold files + spaced probes; proven by disabling the guard → test fails with the offer).
  - `check_practice` + 400-char explanation cap; bad practice items dropped on load (`drop_bad_practice`), verify-track checks the raw file so authors still see failures. `parse_quiz` caps explanations.
  - App: practice cards get an amber "practice" pill + "Practice — doesn't count toward the slice."; the Practice button shows "Working…" until its aid arrives (≤20 s).
- Disk filled mid-round (0 B free): with operator approval deleted target/release, dist/, scratch downloads, agent worktree target/ dirs and target/debug/incremental (→ 12 GB free); salvaged both agents' uncommitted work; core implementation finished by the orchestrator in the main checkout (single build dir). Gate green, verify-track 30/30.
- **v0.5.0 released** (tag d36cd57, architecture map on by default). `Symbiote-0.5.0-macos-arm64.zip` (sha256 14b5e06b…91ea3) downloaded from the public release: hash matches, codesign ok, Info.plist 0.5.0; with no config the daemon reports flags {generative_aids: false, architecture_map: true, education: false} and Show map pins the Go map diagram; no strays.

## education surfaced by the operator (2026-12-02)
- Flip: `Flags::default().education = true` (generative_aids stays off); template; 6 tests that asserted education-off defaults (the RED) updated, hot-reload e2e now starts from explicit `education = false`; smoke wording; README/USER-GUIDE (Practice section, commands no longer "experimental"), ROADMAP/ARCHITECTURE-NEXT/STATUS. Real app with no config: flags {aids off, map on, education on}; Run probe · Show map · Practice; Practice shows the audited go/00 item with the amber "practice" pill and "doesn't count" line. Gate green.

## generative_aids pre-surfacing review (2026-12-02) → fixes (flag stays opt-in pending operator decision)
- Review recommendation: keep opt-in until a real-model session; fix B1/B2 regardless.
- B2 the aid addendum is added only to learner-initiated prose requests (Answer, Hint, WaitWhat) — never to strict-JSON requests (/drill, /diagram, map notes, JIT, grading) it could break. S1 unsolicited replies (kickoff, mentor, review, interview) never pin cards. RED/GREEN `assistant_aids_only_on_learner_initiated_prose`.
- B1 model-chosen ids/titles are marked (`ai-` id, "(assistant)" title) so they cannot overwrite or impersonate Map/Practice cards. RED/GREEN `assistant_aids_cannot_impersonate_system_cards`; e2e updated to `ai-a9`.
- S1 over the 3-card cap the oldest assistant card is evicted first. RED (`left: ["practice","ai-1","ai-2"]`) / GREEN `assistant_cards_are_evicted_before_system_cards`.
- S3 model-written drills (incl. education `/drill`, already on by default) show "Assistant-written — may be wrong."
- Real-model session (2026-12-02), spark `spark run openai` → gpt-6.2-sol (ChatGPT plan), generative_aids on: stayed Tier 1; replies correct and short (183–653 chars; per-question latencies unreliable — harness paired replies off by one); 2 assistant cards in 3 learner questions, both relevant step lists, correctly marked (`ai-` ids, "(assistant)" titles); `/drill` parsed fine with aids on (7.1 s), correct answer marked, labelled "Practice (assistant)". Conclusion: containment and quality OK; card frequency (~2 of 3 asks) is the open question for default-on.

## generative_aids surfaced by the operator (2026-12-02)
- After the review fixes and the Sol session, operator chose "turn on as is". Flip: `Flags::default().generative_aids = true` (all three now on); template; 10 tests asserting aids-off defaults (the RED) updated — off-state tests now write explicit `generative_aids = false`; smoke wording; README/USER-GUIDE (assistant-cards section, Tier 1 only, provenance + "may be wrong"), ROADMAP/ARCHITECTURE-NEXT/STATUS. No-config daemon reports all three flags on. Gate green.
- **v0.6.0 released** (tag f4c6a3a, education on by default). Tag build 46892763381 green on attempt 2 (attempt 1 runner not acquired). `Symbiote-0.6.0-macos-arm64.zip` (sha256 4ea0003a…69b7) downloaded from the public release: hash matches, codesign ok, Info.plist 0.6.0; no-config flags {aids off, map on, education on}; Practice returns the audited go/00 item; no strays.

## Tier 1 UX audit with Sol (v0.7.0, all defaults) → fixes
- Audit (gpt-6.2-sol via spark): content correct, replies ≤15 lines, latency 2.3–5.9 s; 3 high / 4 medium / 5 low findings. Process note: the auditor once brought the window to front and the operator's typing landed in Symbiote's terminal (nothing ran) — rule going forward: never focus the window or send keystrokes while the operator works.
- Core (orchestrator): root cause of the solution leak — `context()` sent the slice `hint` on every request. Now only after /hint or a stall (RED `hint_reaches_the_model_only_after_it_is_earned` printed the leaked hint; GREEN) + a no-solution rule in the system prompt while the slice is open; review asks for one optional next step and no tool-provenance talk; assistant Steps cards that only restate the reply are dropped (`repeats_reply`, tested); Rust pointer keeps the panic message and drops the thread id (RED/GREEN `rust_panic_pointer_keeps_the_message_and_drops_the_thread_id`); boot health-checks the selected endpoint (no more misleading "nothing listening at :8095").
- App (agent, in progress): Focus wrapping, scroll/notice for new cards, bold+code ranges, clear cards on slice change, step markdown, two-line diagram labels.
- Sol re-check after fixes (2026-12-02): kickoff = "update Job.Validate to return the existing ErrMissingID sentinel for empty or whitespace-only IDs" + probe — no TrimSpace/condition (NO-LEAK); Focus wraps inside the pane, bold+code render correctly, step markdown renders (screenshot reviewed). spark + test app stopped.
- **v0.8.0 released** (tag ec175b2, Sol-audit fixes). Tag build 46907383441 green first attempt; `Symbiote-0.8.0-macos-arm64.zip` (sha256 4281cf96…b38b) downloaded from the public release: hash matches, codesign ok, Info.plist 0.8.0, no-config flags all on; Rust red pointer = "thread 'accepts_normal_keys' panicked at src/key.rs:9:5: not yet implemented: …" (message kept, thread id dropped); no strays. v0.7.0 tag build still queued (runner shortage).
- **v0.7.0 asset** (recovered 2026-12-02 after a machine crash): the tag build passed on attempt 4 but its upload job was cancelled, so the release had no zip. Re-ran only the failed job (attempt 5, green): `Symbiote-0.7.0-macos-arm64.zip` sha256 2c84091c…0029 now attached.

## Collaborative user-testing session #1 (2026-12-02, v0.8.0 release zip, Tier 1 gpt-6.2-sol via spark)
- Operator drove the real app (opened from Finder → `~/Symbiote`, Neovim in the built-in terminal); agent watched daemon log + stream live and screenshotted the background window for reply text. Covered: Gatekeeper install, Tier 0 → Tier 1 via config hot-reload (2 ms health), Go track pick (red gate 2 s, kickoff 2 s, no fix leaked), 4 learner questions + /hint, red (test) → red (build: `undefined: strings`) → green, static checks, green review, map + map notes (6 s), stall/practice offer, graded drill pending. Latency 2–11 s.
- Findings → fix round: (1) first /hint shows the authored hint = the solution, next to Sol's Socratic nudge; (2) assistant cards on ~3 of 4 asks, later ones restate the answer; (3) background question got an off-slice task (`go doc builtin.close`); (4) green review ~20 lines, repeats the glossary, odd "Task List — … cat" header; (5) stall's Practice? offer outlives green; (6) Neovim's `4913` write-test file counted as a save; (7) map draws duplicate edges between the same files; (8) Detect doesn't scan spark's `:8102`; (9) probes not logged as a probe event; (10) Gatekeeper — notarization is an operator cost decision. Agent error: told the operator saves re-run the probe (they don't, by design).
- Workflow formalized: `docs/USER-TESTING.md`, project skill `.claude/skills/user-testing/`, `scripts/session-watch.py` (selftest), `scripts/winshot.sh`.
- Fix round from session #1 (core, orchestrator; TDD):
  - (1) **Hints come in steps.** RED: the extended `tier1_focus_then_mid_session_fallback` printed the TS slice's full-solution hint on the first /hint. GREEN: `hint_card` is the last step: second /hint, a stall, or any /hint at Tier 0. The no-solution rule holds until then.
  - (2) **One assistant card per slice.** RED: the extended `tier1_assistant_aid…` pinned a second card. GREEN.
  - (3) **Background questions stay on the slice.** New always-on rule for open slices: answer, point back to the probe, never assign another slice's task.
  - (4) **Shorter green review.** At most 12 lines, no glossary/speech repeats, no panel-name heading.
  - (6) **Editor temp files aren't saves.** RED/GREEN `editor_temp_files_are_not_saves` covers `4913`, `.#` locks, swaps and backups.
  - (8) **Detect preset** `spark-chatgpt` on `:8102`. RED/GREEN `presets_are_the_local_servers`; settings test updated.
  - (9) **`probe_result` log event** with status and duration. Only probe-like commands reach `on_probe`.
  - Docs: USER-GUIDE hint steps and "saving doesn't run the probe".
  - Finding 7's real cause: not duplicate edges. A row-skipping edge (test→job.go) is drawn straight through the validate.go box. It and (5) are with the app agent.
- App fixes (agent, merged): (7) edges that skip a row now bend down a clear lane beside the boxes in between. RED `skip_layer_edges_route_around_boxes` ("segment … crosses validate.go"), then GREEN. (5) "Practice?" is dismissed when the slice goes green. RED/GREEN `green_probe_drops_the_practice_offer`. Gate green after the merge.
- Real-Sol check of the fix round (throwaway project, then spark stopped). Background question: no off-slice task; it explained the capstone terms and ended "The current probe only checks which IDs Validate rejects." First /hint: Sol's nudge only ("check what's left after strings.TrimSpace"), no authored card. Second /hint: card shown. Green review: 8 lines, no glossary repeat. Leftover: the review still opens with "Task: … <probe>" because the base prompt says every reply leads with a task. Noted for next round.
