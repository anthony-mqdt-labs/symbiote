# Symbiote — Status (2026-12-22, v0.14.0, not released)

Phase 1 is **feature-complete against the spec** and heavily tested. It is a working developer
preview, **not yet a consumer product**: see the gaps below.

Releases: GitHub, `v0.1.0` to `v0.13.0`.

## Verification evidence

| Check | Result |
| :--- | :--- |
| `cargo test --workspace` | 287 passed, 0 failed, 2 ignored (opt-in) |
| `symbiote verify-track all --git` | 43/43 slices red→green verified (Go, Go MCP, Rust, TypeScript) |
| `git diff --check` | clean |
| Stray daemon processes after tests | 0 |

## What is implemented

- **Desktop app** (`crates/app`): GPUI split pane (terminal ~60% / Workspace ~40%), real `zsh`
  PTY via `alacritty_terminal`, xterm mouse (SGR 1006 + X10), IME preedit/candidate handling,
  OSC title handling, clickable markdown links.
- **Workspace UI objects**: Task/Todo List, Glossary & Speech Card, Quiz/Drill widget with
  render-time option shuffling. All are pinned objects, never a chat scroll. Phase 2 diagrams
  and diff cards are deliberately absent.
- **Daemon** (`crates/core`): socket IPC with typed UI mutations, `.symbiote/` control plane,
  zsh hooks via `ZDOTDIR`, trailing-debounced `fsnotify` watcher, `err_hash` stall detection,
  isolated `git worktree` `_verify/` gate, SRS with exit criteria, cold-return protocol.
- **Two tiers**: Tier 1 (`spark` / OpenAI-compatible) with JIT compilation, persona state machine,
  two-axis review, `/wait-what` `/hint` `/mock` `/next` `/retro`; Tier 0 deterministic drills,
  quizzes, lessons and static checks, with automatic fallback and recovery.
- **Tracks and courses** (2026-12-09): one project folder per track under `~/Symbiote/`
  (`crates/core/src/home.rs`), a one-time move of a single-track `~/Symbiote`, one live session
  (shell, pane, daemon) per track, Choose Track with progress, and a Courses window for custom
  courses. See docs/UX-ROADMAP-MODES.md "Track switching".
- **Content**: 4 bundled tracks (Go, Rust, TS: 10 slices each incl. Ring 4; Go MCP: 13) in TOML, each with a capstone board; every slice has a practice-only quiz for offline Practice.
- **Challenges** (2026-12-21, in 0.14.0, not released): 4 topics and 12 stdin/stdout problems
  in Go, Rust, TypeScript or Python, with a timed test, offline; with an assistant, new problems that
  must pass the same proof before they show, and "Defend it". `crates/core/src/challenge.rs`,
  `daemon/challenges.rs`; design: `docs/superpowers/specs/2026-12-21-challenges-design.md`.
- **Reference and pair mode** (2026-12-23, on `main`, not released): 141 pages in
  `reference/`, reached from the lesson, the error message, ⌘/ search or `symbiote ref`, and handed to
  the assistant with a question. Pair mode (off by default) adds built-in tips and rate-limited assistant
  notes. `crates/core/src/reference.rs`, `daemon/pair.rs`; app `reference.rs`, `reference_view.rs`.
- **Recent hardening**: outbound message queueing on socket loss, quiz-answer replay dedupe,
  static-check convergence on greens/saves, real JIT cancel flag, raw-path socket keys,
  graceful startup/PTY failures, 90-second cold-return warmup bound.

## Productization gaps

1. **Distribution**: `Symbiote.app` is built and released by CI, but only ad-hoc signed: not
   notarized, no installer.
2. **Tier 1 dependency**: the app defaults to `spark` at `http://127.0.0.1:8095/v1`, which is not
   bundled. Without it the app silently degrades to Tier 0 and the headline chat/persona
   features are unavailable.
3. **Onboarding**: Settings exist; the only guided flow is the track picker.
4. **Content depth**: 4 tracks, 43 lessons; no learner has finished one. Phase 2 diff review cards and the broader interactive diagram family remain deferred; the three
   generative-UI features accepted on 2026-11-30 are the exception.
5. **Support surface**: no update mechanism, accessibility pass, or crash reporting/privacy consent.

## Open decisions

This is the single list. `ROADMAP.md` and `BRAINSTORM-2026-11-29.md` point here. Do not decide
these silently in an agent round.

The brainstorm behind these points, including Symbiote's directions and the guardrail against
premature data structures, is recorded in [BRAINSTORM-2026-11-29.md](BRAINSTORM-2026-11-29.md).

- **Distribution detail — Resolved 2026-11-30 (operator): local ad-hoc bundle for now; notarize when others run it.**: local `.app` bundle vs signed/notarized release. *Research
  2026-11-30:* notarization needs a Developer ID certificate, i.e. a paid Apple Developer Program
  membership; since macOS 15 Sequoia, Control-click → Open no longer bypasses Gatekeeper for
  unnotarized apps (users must use System Settings → Open Anyway or `xattr`). Ad-hoc signing is
  fine for the operator's own machines; anything handed to other people wants notarization. The direction is
  already set: CI/CD exists from the start and builds deliberately (release / on demand), not per
  change. Detail affects Chunk 0 CI and Chunk 4.
- **Tier 1 story — Resolved 2026-11-30 (operator): any OpenAI-compatible endpoint with presets; built (Settings → Connect an LLM).**: require users to run `spark`, ship a bundled provider config, or make
  any OpenAI-compatible endpoint a first-class setup step? *Experiment 2026-11-30:* stock Ollama
  (`http://127.0.0.1:11434/v1`, no key) works through the config file alone — a real `/hint` reply
  in ~9 s with `qwen3.5:0.8b-mlx`, model auto-picked when `model:` is omitted. LM Studio serves the
  same API on `:1234`. A wrong `model:` name used to fake Tier 1 and 404 every request; health now
  checks the model is served and logs why. Recommendation: first-class "any OpenAI-compatible
  endpoint" with Ollama / LM Studio / spark presets.
- **Config file format and location — Resolved 2026-11-30: TOML (operator)**: `serde_yaml` is
  archived/deprecated and its parser `unsafe-libyaml` carries RUSTSEC-2024-0449 (unmaintained).
  The config file is now TOML at `~/.config/symbiote/config.toml` (`$XDG_CONFIG_HOME`,
  `$SYMBIOTE_CONFIG` override), parsed with the maintained `toml` crate (`=1.2.3`, no default
  features; new crates toml, toml_parser, toml_datetime, serde_spanned, winnow, none with a build
  script). A legacy `config.yaml` is not read; when only that file exists, the daemon logs
  `config_legacy_yaml_ignored`. Tracks stay on YAML for now (separate task). See
  [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md#build-out-orchestrator-2026-11-30).
- **Content depth — Resolved 2026-12-01 (operator): deepen existing tracks, Go first (slices 06–09 added).**: deepen existing tracks (Ring 4 slices, more rings) vs. add
  tracks/languages.
- **Which diagram views to surface, and when (open)**: diff review cards are **out of scope**, and
  the three accepted generative-UI features are built behind default-off flags. Operator-only
  surfacing after chunk audit is settled; which view earns surfacing first, and on what evidence,
  is not.
- **Tier 0 practice — Resolved 2026-12-01 (operator): authored practice-only items per slice (done
  for all 30 slices, checked by verify-track).**
- **Agent-writable `llm.selected` (open, from audit)**: agents may switch between endpoints *you*
  listed. If any listed endpoint is remote, that routes learner context there. Keep, or make it
  file-only like flags and `log_level`?
- **Fence stripping with flags off (open, minor)**: a `symbiote-aid` block in a Tier 1 reply is
  always stripped from Focus, even with the flag off. Accept, or strip only while the flag is on?
- **Runtime-control validation schema (open)**: built-app and dev-app tiers are set in
  [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md); what remains is the exact config schema and which
  keys are writable at runtime.

## Next-phase progress (2026-11-30)

Everything below is merged on `main`. All three next-phase features are **on by default**, each
surfaced by the operator after its review: the architecture map (2026-12-01), education and
generative aids (2026-12-02). New features still start behind a default-off flag. Evidence (RED/GREEN per task, merge
gates, track verification, chunk audit + fixes): [docs/evidence/chunk-0.md](docs/evidence/chunk-0.md).

| Chunk | State | Landed | Not yet |
| :--- | :--- | :--- | :--- |
| 0 Foundation | exit criteria met | TOML config + hot reload (bad edit keeps previous), typed control + `symbiote control`, runtime endpoint/timeout/font, release CI (deliberate-only) + `scripts/bundle-macos.sh`, `scripts/smoke.sh` | CI has never run (no remote) |
| 1 Generative aids | core landed | aid cards (steps/drill/diagram), assistant `symbiote-aid` emission, flag-gated | — (restart e2e: `aids_vanish_on_daemon_restart`) |
| 2 Architecture map | core landed | deterministic file graph for Go, Rust and TypeScript, Map button (works in Tier 0), node-link diagram view, Tier 1 seams note | — |
| 3 Education | core landed | Practice (authored items, all tiers, local-only answers), `/drill`, `/diagram`, stall offer once per slice | — (surfaced by the operator 2026-12-02: on by default) |
| 4 Productize | exit criteria met | settings card (live config, create template, open file, **guided Tier 1 setup**: detect Ollama/LM Studio/spark, one-click comment-preserving select, status with reason), node-link diagram view, Finder launch → `~/Symbiote`, user guide, bundle script + local release recipe | notarization (deferred by operator: local ad-hoc for now); release workflow green (run 46712875412; zip downloaded and run end-to-end) |

Verification at fc7c36f: `cargo test --workspace` 111 passed / 0 failed; `verify-track all --git`
18/18; clippy clean; launch smoke OK with default flags.

## Next-phase planning documents

- [ROADMAP.md](ROADMAP.md) — proposed chunks, exit criteria and audit gates.
- [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md) — proposed config/control/aid/graph architecture.
- [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md) — red/green rounds, ownership, chunk audits.
- `docs/agents/ORCHESTRATOR.md`, `docs/agents/TASK-AGENT.md`, `docs/agents/AUDIT.md` — prompts.

## Café Window (2026-12-13)

Lasting decisions from the design-language work (details in the spec and plan named in
CONTINUE.md):

- **Looks:** `ui.look` in config is `cafe` (default), `holiday` or `see_through`; `ambient::CurrentLook` is a
  gpui global set by `Root` each render and read with `effects::is_cafe(cx)`. Every café change is
  guarded so See-through renders as 0.11 did; every new fork field defaults to off.
- **The scene** is an ambient pass in the GPUI fork (`Scene.ambient`, `Window::paint_ambient`),
  drawn at half width and height into an RGBA16Float texture, cached by (size, params), and
  composited before every other batch with sparkles at full resolution and the film roll-off.
- **Holiday scene** (2026-12-23): `AmbientScene::Holiday` picks its own two pipelines
  (`holiday_fragment`, `holiday_composite_fragment`), so it costs the café nothing. The scene
  texture's alpha is the pane: above 0 ice, below 0 meltwater. `sun` thaws it, `fail` flickers a bulb.
- **Glass:** café slabs use `effects::GlassKind` presets. The legibility cap (0.12) keeps text
  readable; tints stay light (≤0.2 on slabs, ≤0.35 on modal cards) so the street shows through, as
  in the mockup. Slab shadows are drawn by the glass, outside the slab only.
- **Clock:** a self-stopping ticker (33 ms focused, 100 ms unfocused, none under Reduce Motion)
  stops when a tick finds no frame drawn (GPUI draws nothing while occluded); the next render
  restarts it.
- **Fork tests can't run:** `gpui` is not a workspace member and its dev-dependencies would be new
  supply-chain surface. The fork's logic is kept trivial and tested through the app crate; the
  build compiles the Metal shaders, so a shader error fails `cargo build`.
- **Inset fields** have no lit lower lip (a gpui border takes one colour for all sides), and the
  focus ring overrides the inset top shade.

## Constraints to preserve

- Zero dotfile mutation (ZDOTDIR redirect + Neovim shim).
- Zero user bookkeeping inside `.symbiote/`.
- Grading and `_verify/` never run through the interactive PTY; isolated worktree only.
- Non-blocking Tier 0 degradation; socket messages never carry commands to execute.
- Pinned `=` dependencies, no build-script downloads; `.symbiote/` 0700, socket 0600.

## Local verification

```bash
cargo test --workspace
./target/debug/symbiote verify-track all --git
git diff --check
```

See [README.md](README.md) for build/run and environment variables,
[ARCHITECTURE.md](ARCHITECTURE.md) for topology and schemas,
[WORKFLOW.md](WORKFLOW.md) for the pedagogical engine, and
[PROMPT.md](PROMPT.md) for the Tier 1 agent instruction set.
