# Symbiote

**Agentic human enhancement in a split-pane desktop app—pairing a full embedded terminal with a structured Collaborative Workspace UI, with deterministic drill-based graceful degradation when offline.**

Symbiote pairs a complete embedded terminal (running `zsh`, Neovim/any editor, and your real toolchain, modeled on `atlas`) with a **Collaborative Workspace** pane—not a scrolling chat log. Important context (glossaries, task/todo lists, quizzes/drills, trigger words) renders as persistent, interactive UI objects alongside a focused 1-turn response while Symbiote silently handles curriculum, observation, role-shifting, and spaced repetition.

---

> **Status:** Phase 1 is feature-complete and tested, but this is a developer preview, not a packaged consumer app. See [STATUS.md](STATUS.md) for verification evidence, productization gaps, and the open decisions for the next development discussion. Next-phase work (config, control, flagged aids/map/drills) is in progress; see ROADMAP.md.

---

## Core Objectives

1. **Speed to Real Skill**: Acquire applicable engineering capability via red→green vertical slices in your actual toolchain.
2. **Competence & Speech Translation**: Convey senior-level employability regardless of starting polish—via **Trigger Words**, **"Say This / Not That"** phrasing swaps, and auto-captured **2-Sentence Engineering Stories** pinned in the workspace.
3. **Engineering Wisdom**: Internalize invariants, module depth, failure modes, and architectural tradeoffs that compound across roles.
4. **Zero Friction / Zero Bookkeeping**:
   - **Tier 1**: No homework (only optional primary-source links), no passive lessons, no rote multiple-choice exercises.
   - Zero user-facing trackers (`STATE.md`/`TRACKER.md`/`LOG.md` are eliminated).
   - Zero choice paralysis (every session opens with **one** concrete command and **one** next step).

---

## Two-Tier Execution Model

| Tier | Role | Capabilities |
| :--- | :--- | :--- |
| **Tier 1: Agentic Enhancement** *(Primary)* | Connected to an LLM via `~/Repos/vibes/spark/` (or any OpenAI-compatible / CLI agent). | Live Collaborative Workspace (focused Q&A + pinned UI objects), JIT Course & Slice Compilation, adaptive 4-persona role-shifting, live speech/phrasing translation, dynamic `/mock` grilling grounded in your diff, environment `/retro`. |
| **Tier 0: Graceful Degradation** *(Offline / Fallback)* | Pure deterministic local runtime (**no chat interface**). | Full embedded terminal, `zsh` + `fsnotify` observation, deterministic probe execution, stall detection, static smell checks, implicit SRS, and **pre-compiled learn-by-doing drills, shuffled quizzes, and structured offline lessons** rendered in the Workspace UI. |

---

## Phased UI Object Rollout

Workspace UI objects are implemented sequentially—each brought to production quality before starting the next:
- **Phase 1 (Current Target)**: **Glossaries** (earned terms + Trigger Words + Say This/Not That), **Task/Todo Lists** (active slice steps, probe status, `due_items`), and **Quizzes / Drills** (render-time shuffled retrieval checks + Tier 0 learn-by-doing drills).
- **Phase 2+ (Mostly deferred)**: Interactive **Architectural**, **Flow**, and **Execution** Diagrams; inline diff review cards. Exception: the live architecture map and education diagrams accepted on 2026-11-30 are planned behind flags; diff review cards and the broader diagram family remain out of scope. See [ROADMAP.md](ROADMAP.md).

---

## Lineage (Consolidated Experiments)

| Source | Retained | Eliminated |
| :--- | :--- | :--- |
| `~/Repos/skills` | Frontier `grilling`, earned `GLOSSARY.md`, tracer-bullet TDD, tight red→green debugging, deep modules, two-axis review, `/retro`, `/wait-what`, primary-source grounding. | User-facing multi-file ceremony; `/teach` gaps (no baseline calibration `#725`, disconnected glossary `#559`, quiz slot-A bias `#335`, missing exit criteria). |
| `teach--*` | ZPD pacing, storage vs. fluency strength, `_verify/` compile-checked snippets. | Passive HTML decks and unverified prose. |
| `cellar`, `goforge`, `workbench` | Terminal-first single-project focus, red acceptance gates, read-and-defend drills, `FEEDBACK.md` guardrails (see [WORKFLOW.md](WORKFLOW.md)). | 7+ redundant tracking files; cold-interviewer ambush (`workbench` Session 1). |
| `sonny`, `bastion`, `artificer`, `keystone`, `bedrock` | Real-world domain rigor, Senior rubrics, structured JSONL observability. | Static lab progression without live observation. |
| `meta-engine`, `atlas` | Sandboxed deterministic verification, embedded PTY (`Bun.Terminal` + `ghostty-web`), non-blocking concept graph, misconception-shape logging. | Heavy graph ceremony ahead of verifier coverage (2.5% gradeability cliff). |

---

## Document Map (For Implementors)

- [ARCHITECTURE.md](ARCHITECTURE.md) — Desktop split-pane topology, embedded PTY + `zsh`/`fsnotify` observer, Collaborative Workspace UI objects & mutations, `.symbiote/` schemas, Tier 1 (`spark`) vs. Tier 0 fallback, JIT Slice Compiler + `_verify/` contract.
- [WORKFLOW.md](WORKFLOW.md) — Adaptive 4-persona state machine, Speech & Engineering Story Coach, 5 Capability Rings, Cold Return Protocol, and user escape hatches.
- [PROMPT.md](PROMPT.md) — Drop-in `SYMBIOTE_PROMPT` for agentic collaborators (`AGENTS.md` / `CLAUDE.md`).
- [STATUS.md](STATUS.md) — Lasting record: what is implemented, verification evidence, productization gaps, and the canonical open decisions. Update it when one of those facts changes, not every session.
- [CONTINUE.md](CONTINUE.md) — Session handoff: where the last session stopped, open branches, and the next steps. Read it first when resuming; overwrite it at the end of each session. Do not put lasting facts here.
- [BRAINSTORM-2026-11-29.md](BRAINSTORM-2026-11-29.md) — Working directions, potential features and guiding vision for Symbiote; no schema commitments until real use proves the need.
- [ROADMAP.md](ROADMAP.md), [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md), [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md) — proposed next phase: chunks, architecture and agent workflow.
- `docs/agents/` — orchestrator, task-agent and chunk-audit prompts.
- [IMPLEMENT.md](IMPLEMENT.md) — Historical kickoff prompt for the Phase 1 implementor agent (Phase 1 is now implemented).

---

## Build & Run (Phase 1 implementation)

Stack: Rust workspace. `crates/core` = daemon + `.symbiote/` control plane + CLI (`symbiote`); `crates/app` = GPUI desktop app (`symbiote-app`) with an `alacritty_terminal` PTY pane.

```bash
xcodebuild -downloadComponent MetalToolchain   # once: GPUI compiles Metal shaders at build time
cargo build --workspace
./target/debug/symbiote-app ~/code/my-go-queue  # opens the split pane; spawns the daemon
```

| Command | Purpose |
| :--- | :--- |
| `symbiote daemon [--root DIR]` | Control plane (the app spawns it; exits 30s after the last UI disconnects) |
| `symbiote verify-track <go\|rust\|ts\|all> [--git]` | Runs every bundled slice through the red/green `_verify/` gate, then replays it as a learner |
| `symbiote run -- <cmd>` | Runs a command through a pipe and reports its output (stderr_head/err_hash) to the daemon |
| `symbiote verify-challenges [id] [--fill]` | Proves every challenge's answers: solution, brute force and deliberate mistakes (`--fill` writes the expected outputs) |
| `symbiote ref [words\|page]` | Prints the reference page that matches, or lists them all |
| `symbiote tracks` | Lists bundled tracks |

Environment: `SYMBIOTE_LLM_URL` (default `http://127.0.0.1:8095/v1`, spark), `SYMBIOTE_LLM_MODEL` (default: first `/v1/models` entry), `SYMBIOTE_LLM_KEY` (optional; logged as set/unset only), `SYMBIOTE_FONT`, `SYMBIOTE_TRACKS`, `SYMBIOTE_CHALLENGES`, `SYMBIOTE_REFERENCE`, `SYMBIOTE_LOG_DIR` (default `logs/<component>/<date>.jsonl`, 7-day retention).

## Configuration

The daemon reads TOML from `$SYMBIOTE_CONFIG`, else `$XDG_CONFIG_HOME/symbiote/config.toml`, else
`~/.config/symbiote/config.toml`. A missing file means built-in defaults. The daemon re-reads the
file within ~5s of a save; an invalid edit is rejected (`config_rejected` in the log) and the
previous config stays live. A `config.yaml` from an earlier build is no longer read: port it to
`config.toml`.

Operator-edited example (the default `log_level` is `debug`; top-level keys go before the first
`[table]`):

```toml
version = 1
log_level = "debug"

[flags]
generative_aids = true
architecture_map = true
education = true

[llm]
selected = "spark"

[[llm.endpoints]]
id = "spark"
url = "http://127.0.0.1:8102/v1"

[[llm.endpoints]]
id = "openrouter"
url = "https://openrouter.ai/api/v1"
model = "…"
key_env = "OPENROUTER_API_KEY"

[ui]
font = "JetBrains Mono"
```

Secrets never go in the file: `key_env` names an environment variable holding the key, and logs
only report a key as set/unset. The flags `generative_aids`, `architecture_map`, and `education`
are operator-controlled in this file. The architecture map (Show map) and education (Practice,
`/drill`, `/diagram`) are on by default, and so are assistant cards (`generative_aids`, Tier 1 only).

`symbiote control` is a thin CLI over the daemon socket (`[--root DIR]` is accepted by each form):

| Command | Purpose |
| :--- | :--- |
| `symbiote control get` | Show the live config |
| `symbiote control set <key> <json>` | Set one value, e.g. `symbiote control set ui.font '"Menlo"'` |
| `symbiote control reload` | Re-read the config file |

Runtime-writable keys: `llm.compile_timeout_s`, `ui.font`. Flags, endpoints, `llm.selected` and
`log_level` are **not** settable over control — agents can never add a destination, switch which
endpoint gets your prompts, or flip a flag. `llm.selected` is file-only (operator decision
2026-12-01): change it in the file or with **Use** in the Settings card's LLMs list. Changes are
in-memory until restart or reload. Legacy env vars (`SYMBIOTE_LLM_*`) still work when
`llm.selected` is unset.

Tests: `cargo test --workspace` (unit + `crates/core/tests/daemon_e2e.rs`, which drives the real binary: hook event → daemon → UI objects, plus Tier 1 → Tier 0 fallback against a fake OpenAI server). Content check: `symbiote verify-track all --git`.

Invariants as implemented: the zsh hooks load through a `ZDOTDIR` redirect (`.symbiote/shell/`) that sources your dotfiles without writing to them. Slice gates run in a detached `git worktree`, or in a temp copy when the repo has no commits. `.symbiote/` is mode 0700 and the socket is 0600. Messages on the socket never carry a command to execute; only `probe_cmd`/`static_checks` from the slice YAML run. Dependencies are pinned with `=` and no build script in the tree downloads anything.

Resilience: outbound socket messages are queued while the daemon is unavailable and replayed on reconnect (typed `hello` first), and daemon failures appear in the Workspace pane instead of a permanent "starting…" banner. A fresh UI replays the last quiz together with its answer, so restarting the app cannot double-grade it. Static checks re-run on every green and after a debounced file save while a slice is incomplete, so a stray file can be removed without forcing a third probe. Cold-return warmups expire after 90 seconds. Focus-region `[text](url)` links open in the browser; terminal OSC titles update the window title and reset restores the project title. A failed PTY open shows a banner instead of crashing.

Layer 2 (Neovim, optional): inside the Symbiote terminal, `nvim` is a shell function that adds `--cmd` to load `.symbiote/shell/symbiote.lua`. Your `init.lua` is never touched, and the function is skipped if you already define `nvim()`. The shim sends `{"type":"lsp_diag","path","errors"}` to `symbiote.sock` whenever a project buffer's LSP error count changes. The task section of the side pane shows the counts before you save or test. This is a push from inside Neovim rather than a client on the `$NVIM` RPC socket, which avoids writing a msgpack-RPC client.

Terminal: xterm mouse reporting (SGR 1006, plus legacy X10 up to column/row 223) for apps that request it. Hold Shift for local selection. IME composition (preedit drawn at the cursor; candidate window placed on the cursor cell).

Persona: after a fluent green (ring ≥ 1, ≤ 3 probe runs, no stall or cold return in the slice), Tier 1 asks one optional interview question instead of the Two-Axis Review. Your next free-form input is graded as `mock_grade`.
