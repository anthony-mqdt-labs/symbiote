# Symbiote — Architecture Proposal for the Next Phase (2026-11-30)

Proposal only. This describes the **next** architecture, not code that exists today. Current
verified architecture is in [ARCHITECTURE.md](ARCHITECTURE.md).

## What stays the same

- The daemon is the single control plane and owns `.symbiote/`.
- The app is a GPUI split pane: your terminal on the left, pinned workspace objects on the right.
- Grading and `_verify/` run in an isolated worktree, never through the interactive terminal.
- Socket messages carry no commands to execute. `.symbiote/` is 0700, socket 0600.
- Dependencies stay exact-pinned; nothing is downloaded at build time.

## What is added

### 1. Layered configuration (`core/src/config.rs`)

```
built-in defaults  →  config file  →  env override (legacy, migration only)  →  runtime overlay
```

- A versioned schema; validation before apply.
- Bad config is rejected and the previous good config keeps running — no crash.
- A watcher reloads the config file; the daemon broadcasts a typed change to the app.
- Feature flags live here (`generative_aids`, `architecture_map`, `education`). New features start
  off; the operator surfaced `architecture_map` (2026-12-01), `education` and `generative_aids`
  (2026-12-02) after their reviews, so all three now default on.
  They are app configuration, not learner data.
- Operator-owned allowlist of LLM endpoints and models. The AI may choose from the list; it may
  not add a destination. Key **values** are never logged anywhere; logs record presence only
  (set/unset).

### 2. Typed control (`core/src/control.rs`)

- New message kinds: `Control` / `ControlResult` / `ConfigChanged`.
- The daemon validates every control message against the schema and allowlist, then applies it to
  the in-memory overlay. No shell commands, no arbitrary paths, no dotfile writes.
- Two paths use the **same validator**:
  1. the in-app assistant emits a structured *proposal*; the daemon validates and applies it;
     writing it to the config file requires explicit **operator** approval;
  2. an external development agent calls `symbiote control …`, a thin CLI over the same socket.
- Capability tiers:
  - **built app (release):** narrow knobs — endpoint/model selection, key presence, font, log
    level, feature flags, safe timeouts.
  - **dev app (debug build):** adds simulated telemetry, injected aid/drill payloads, force
    Tier 0/1, UI reset, log/UI dump, config reload.
- Simulated telemetry and injected payloads are **in-memory only**. They never call the slice-evidence
  or SRS writer and never touch `events.jsonl`. They cannot make a slice pass.
- All control results, dumps and logs redact key values: presence only (set/unset), never the value.
- Audit log records who changed a control state. No secrets in the log.

### 3. Generative aids (`app/src/aid.rs`)

- Ephemeral envelope: `kind`, `title`, `payload`.
- Payloads: text steps, quiz-style drill, static diagram reference.
- Rendered as pinned cards in the workspace, reusing the existing UI object patterns.
- Never persisted; lost on restart by design. Never marks a slice done.

### 4. Deterministic architecture map (`core/src/graph.rs`)

- Built on demand from current **source files**: imports, calls, module relations. No storage, no
  new deps. This is a transient view of code, never a projection of learner state (`events.jsonl`).
  It must not grow into the forbidden node/edge or concept schema.
- Produces a transient graph payload for the aid renderer.
- AI adds explanation of seams and contracts on top. The graph alone works in Tier 0.
- Start with one language; add languages only when the graph proves useful.

### 5. Education layer

- Topic drills reuse the existing Quiz view with a `topic` kind: practice, not proof. A `topic`
  answer bypasses the slice-evidence and SRS writer entirely — no `events.jsonl` write, no grade on
  a concept, no effect on the checker. This is a hard guardrail, not a default.
- Education diagrams are aid payloads generated for the weak spot; static first, animation later.
- No new "mental model" store. Start from the topic of the current slice.

## Build-out (orchestrator, 2026-11-30)

Concrete mechanics for the parts the proposal left open. Task-level detail only; none of these
change an operator decision. Wire types landed in the Chunk 0 shared contract (`model.rs`).

### Config file (decided 2026-11-30: TOML)

TOML at `$SYMBIOTE_CONFIG` → `$XDG_CONFIG_HOME/symbiote/config.toml` → `~/.config/symbiote/config.toml`.
Reason (operator decision): the file is operator-edited, so it needs comments, and `serde_yaml` is
archived with its parser `unsafe-libyaml` flagged unmaintained (RUSTSEC-2024-0449). Parsed with
the maintained `toml` crate (`=1.2.3`, features `std,serde,parse` only; no build scripts). A
legacy `config.yaml` is never parsed; `config::legacy_yaml_hint` reports one so the daemon can
warn. Tracks still use YAML (separate task). The daemon polls the file's mtime on its 5 s tick; a bad edit is logged
(`config_rejected`) and the previous good config stays live. **Secrets never enter `Config`**:
an endpoint names the env var holding its key (`key_env`), so config can be broadcast, dumped and
logged safely.

```toml
version = 1
log_level = "info"
flags = { generative_aids = true, architecture_map = true, education = true }
ui = { font = "JetBrains Mono" }

[llm]
selected = "spark"
endpoints = [
  { id = "spark", url = "http://127.0.0.1:8102/v1" },
  { id = "openrouter", url = "https://openrouter.ai/api/v1", model = "…", key_env = "OPENROUTER_API_KEY" },
]
```

### Control trust model

All sources hit one validator (`control::apply`). Writable keys: `flags.*` (**operator source
only**), `llm.compile_timeout_s`, `ui.font`. `llm.endpoints`, `version`, `llm.selected`
(file-only, operator decision 2026-12-01: no client can reroute prompts to another configured
endpoint; the Settings card's "Use" edits the file in-process) and `log_level` (so no client can
silence the audit log) are never writable at runtime — that is the
"no new destination" guarantee. **The role is never taken from the request**: the wire message has
no `source` field, and the daemon treats every socket request as `agent` (any same-user process can
reach the 0600 socket, so a self-declared role would be spoofable — flagged by security review
2026-11-30). The assistant path is constructed inside the daemon as `assistant`. Nothing reachable
over the socket is `operator`; the operator flips flags by editing the config file (and later via
the settings surface, which writes that file). Dev-tier ops (`inject_aid`) require a debug build. Overlay changes are
in-memory; persisting them to the file is deferred until an operator-approval UX exists.

### Aid emission (Chunk 1)

- A Tier 1 reply may contain at most one fenced block tagged `symbiote-aid` holding one `Aid`
  JSON object. The daemon strips the block from the Focus text **always**, parses it, runs the
  same size validator as `inject_aid`, and pushes it with `source = assistant` only while
  `generative_aids` is on. Malformed or oversize → dropped, `aid_rejected` logged (no payload).
- The prompt addendum describing the block is appended **only while the flag is on**, so Tier 1
  behaviour with flags off is byte-identical to today.
- Tier 0 has no assistant, so it emits no generative aids; nothing becomes half-finished.

### Practice drills use the aid path, not the slice Quiz widget (refinement)

The proposal said "Quiz view with a `topic` kind". The existing Quiz widget answers with
`ClientMsg::QuizAnswer`, which flows into the SRS/evidence writer — a bypass there would be a guard
that can regress. Instead, practice drills are `AidBody::Drill` cards answered **locally in the
app**; the aid card has no client handle, so practice structurally cannot reach the evidence
writer. Same visuals (shared shuffle helpers), stronger guarantee. Flag: `education` for topic
drills, `generative_aids` for assistant-emitted ones.

### Map trigger (Chunk 2)

- A "Map" button on the Task card (visible only while `architecture_map` is on) sends
  `ClientMsg::ShowMap` (added by the orchestrator as a serial contract change). It must not depend
  on the input bar, which is disabled in Tier 0 — the map must work without AI.
- The daemon runs `graph::build(root)` off the actor thread and pushes a `Diagram` aid with id
  `map`, gated on `architecture_map` (not `generative_aids`). The map's title names the current
  slice's `target_files` (nodes stay sorted by path, which keeps the layout deterministic).
- Tier 1 annotation (later task): a ≤6-line seams/contracts note for the target files, attached as
  a separate `Steps` aid. The diagram stays deterministic; the note is commentary, never a verdict.

### Education triggers (Chunk 3)

- Asked: the Practice button shows the slice's authored, audited `[practice]` quiz (never the graded
  `tier0_drill`, which would reveal a graded answer) in every tier. `/drill <topic>` (Tier 1) asks
  the model for one `Quiz` JSON on that topic → a practice `Drill` aid titled "Practice (assistant)".
- Noticed: when the existing stall detector fires and `education` is on, the daemon pushes one
  small offer card ("Practice drill on <concept>? `/drill`") — offered, never forced, at most once
  per slice, and never during a cold return (the `unprimed` rule).
- Education diagrams: a model-authored `Graph` (concept flow such as producer → queue → worker)
  as a `Diagram` aid. Static only.

## Data flow

```
operator config file ──watch──▶ daemon config + validator ──ConfigChanged──▶ app UI
assistant proposal ───────────▶ daemon control validator ──aid/overlay────▶ app UI
external agent CLI ───────────▶ same validator
current project files ────────▶ deterministic graph ───────aid payload────▶ diagram view
```

Nothing in the aid/graph/overlay path writes to `.symbiote/`. `state.json`, `events.jsonl` and SRS
metrics remain as they are.

## Honest limits

- A compiled Rust app cannot hot-patch its own code. Config, flags, aids, injected drills and
  simulated events can change live. Real code fixes still need a rebuild; keep it fast and preserve
  state across relaunch.
- Animation is a style, not the problem. Static explanation first.
- No MCP dependency now: a CLI over the existing socket is enough for an external agent.

## Non-goals

- No persistent concept graph, no node/edge schema, no new learner data structures.
- No away-from-app notifications.
- No arbitrary endpoint or new destination chosen by the AI.
- No feature surfaced unless its chunk is green behind a flag.

## Verification hooks

- Config: bad value rejected, previous config kept, no crash.
- Control: allowlisted key applied; denied key rejected; both recorded.
- Aids: no `.symbiote/` write; aid disappears on restart; cannot complete a slice.
- Graph: identical files produce identical graph; works with AI off.
- Drills: answering a topic drill does not create slice evidence.
- Every hook follows red → green before merge.

See [ROADMAP.md](ROADMAP.md) and [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md).
