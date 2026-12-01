# Symbiote — Status (2026-11-29)

Phase 1 is **feature-complete against the spec** and heavily tested. It is a working developer
preview, **not yet a consumer product**: the hard technical core exists, but distribution,
onboarding, settings, content depth, and support surface are still missing.

All work listed here is committed on local main (aaac335, 2026-11-29).

## Verification evidence

| Check | Result |
| :--- | :--- |
| `cargo test --workspace` | 12 app unit + 19 core unit + 5 end-to-end tests passed, 0 failed |
| `symbiote verify-track all --git` | 18/18 slices red→green verified (Go, Rust, TypeScript) |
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
- **Content**: 3 bundled tracks × 6 slices; Ring 4 is `/mock`-only by design (no slices).
- **Recent hardening**: outbound message queueing on socket loss, quiz-answer replay dedupe,
  static-check convergence on greens/saves, real JIT cancel flag, raw-path socket keys,
  graceful startup/PTY failures, 90-second cold-return warmup bound.

## Productization gaps

1. **Distribution**: no `.app` bundle, signing/notarization, installer, or CI/release pipeline.
   Running requires `xcodebuild -downloadComponent MetalToolchain`, `cargo build`, and launching
   `symbiote-app <project-dir>` from a terminal.
2. **Tier 1 dependency**: the app defaults to `spark` at `http://127.0.0.1:8095/v1`, which is not
   bundled. Without it the app silently degrades to Tier 0 and the headline chat/persona
   features are unavailable.
3. **No settings or onboarding UI**: LLM URL/model/key, font, and log dir are environment
   variables only; the only guided flow is the track picker.
4. **Content depth**: 6 slices per track and 3 tracks; Ring 4 has no materialized slices.
   Phase 2 diff review cards and the broader interactive diagram family remain deferred; the three
   generative-UI features accepted on 2026-11-30 are the exception.
5. **Support surface**: no update mechanism, persisted preferences, accessibility pass,
   crash reporting/privacy consent, troubleshooting guide, or user-facing install docs.

## Open decisions

This is the single list. `ROADMAP.md` and `BRAINSTORM-2026-11-29.md` point here. Do not decide
these silently in an agent round.

The brainstorm behind these points, including Symbiote's directions and the guardrail against
premature data structures, is recorded in [BRAINSTORM-2026-11-29.md](BRAINSTORM-2026-11-29.md).

- **Distribution detail (open)**: local `.app` bundle vs signed/notarized release. The direction is
  already set: CI/CD exists from the start and builds deliberately (release / on demand), not per
  change. Detail affects Chunk 0 CI and Chunk 4.
- **Tier 1 story (open)**: require users to run `spark`, ship a bundled provider config, or make
  any OpenAI-compatible endpoint a first-class setup step?
- **Config file format and location (provisional, operator to confirm)**: YAML at
  `~/.config/symbiote/config.yaml` (`$XDG_CONFIG_HOME`, `$SYMBIOTE_CONFIG` override) — zero new
  deps, allows comments. Reversible: only `config::path()`/`config::load()` know the format. See
  [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md#build-out-orchestrator-2026-11-30).
- **Content depth (open)**: deepen existing tracks (Ring 4 slices, more rings) vs. add
  tracks/languages.
- **Which diagram views to surface, and when (open)**: diff review cards are **out of scope**, and
  the three accepted generative-UI features are built behind default-off flags. Operator-only
  surfacing after chunk audit is settled; which view earns surfacing first, and on what evidence,
  is not.
- **Runtime-control validation schema (open)**: built-app and dev-app tiers are set in
  [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md); what remains is the exact config schema and which
  keys are writable at runtime.

## Next-phase planning documents

- [ROADMAP.md](ROADMAP.md) — proposed chunks, exit criteria and audit gates.
- [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md) — proposed config/control/aid/graph architecture.
- [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md) — red/green rounds, ownership, chunk audits.
- `docs/agents/ORCHESTRATOR.md`, `docs/agents/TASK-AGENT.md`, `docs/agents/AUDIT.md` — prompts.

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
