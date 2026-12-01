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
- Feature flags live here (`generative_aids`, `architecture_map`, `education`, default off).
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
