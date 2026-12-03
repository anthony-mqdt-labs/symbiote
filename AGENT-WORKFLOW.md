# Symbiote — Agent Development Workflow (2026-11-30)

How work is split, verified and audited during the next phase. This is a workflow for agents, not
a promise that features exist yet. Roadmap: [ROADMAP.md](ROADMAP.md). Proposal:
[ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md). Canonical open decisions:
[STATUS.md](STATUS.md#open-decisions).

## Non-negotiable rules

- **Working build every turn.** "Turn" means each merged task. Hide unfinished work behind a config
  flag. The app must compile, launch and be usable after every merge. Save `cargo build --workspace`
  output and a launch smoke with default flags as evidence.
- **Red then green.** For behavioral tasks (code that changes runtime behavior): write a failing
  test, run it and save the red output with its test name. Implement. Run it again and save green.
  Non-behavioral tasks (docs, CI YAML, pure wiring) record `N/A + reason`, reviewed at the chunk
  audit. No merge without evidence.
- **Audits once per chunk.** Not every turn, not every feature. One focused audit at each chunk
  boundary. A chunk boundary is: all chunk tasks merged and exit criteria verified.
- **Exclusive file ownership.** Two agents never edit the same file in the same round.
- **No learner-data structures.** Aids, overlays, graphs and simulated telemetry are ephemeral and
  in-memory. No `.symbiote/` writes for them, no `events.jsonl` writes, no new schema.
- **Practice is not proof.** Aids and topic drills never complete a slice. A `topic` answer bypasses
  the slice-evidence and SRS writer.
- **No new destination.** The AI selects from an operator allowlist; it cannot add an endpoint.
  Key values are never logged anywhere; logs and dumps record presence only (set/unset).
- **Pinned dependencies.** No new dependency without explicit operator approval.
- **Only the operator flips feature flags**, after the chunk audit passes.

## Shared contract task (serial, before the parallel round)

The orchestrator owns it. It adds the ephemeral aid message envelope and the control message types
to `crates/core/src/model.rs`, the socket dispatch in `crates/core/src/daemon.rs`, and the client in
`crates/app/src/client.rs`. It lands with its own red/green evidence. No parallel agent edits those
three files in the first round. `crates/app/src/workspace.rs` belongs to Agent C, which renders the
messages once the contract has landed.

## Round structure

1. Orchestrator reads `CONTINUE.md` (where the last session stopped), `STATUS.md`,
   `BRAINSTORM-2026-11-29.md`, `ROADMAP.md`,
   `ARCHITECTURE-NEXT.md` and this file. It may adjust tasks, but not user decisions — those need
   a question to the operator.
2. Orchestrator creates one worktree per agent and assigns exclusive files plus a test file.
3. Each agent returns: diff summary, red output (or N/A), green output (or N/A),
   `cargo test --workspace` result, `cargo build --workspace` output, launch-smoke output, and
   anything unclear.
4. Orchestrator merges serially. After each merge: `cargo test --workspace`, `cargo build
   --workspace`, and a launch smoke with default flags. On failure, stop.
5. At the chunk boundary: `symbiote verify-track all --git`, then one audit using
   `docs/agents/AUDIT.md` with the chunk report.
6. Report chunk outcome to the operator: what landed, evidence, what was deferred, decisions needed.

## Where the prompts live

- `docs/agents/ORCHESTRATOR.md` — orchestrator role, invariants and round procedure.
- `docs/agents/TASK-AGENT.md` — per-agent template with red/green steps.
- `docs/agents/AUDIT.md` — chunk-boundary audit prompt.

## Suggested ownership for the first parallel round

After the shared contract task lands:

| Agent | Owns | Task |
|---|---|---|
| A | `crates/core/src/config.rs`, `crates/core/tests/config_test.rs` | layered config + watcher + validation |
| B | `crates/core/src/control.rs`, `crates/core/tests/control_test.rs` | typed control channel + validator |
| C | `crates/app/src/aid.rs`, `crates/app/src/workspace.rs`, `crates/app/tests/aid_test.rs` | aid cards and diagram view (starts after shared contract lands; no separate handoff needed) |
| D | `crates/core/src/graph.rs`, `crates/core/tests/graph_test.rs` | deterministic graph |
| E | `.github/workflows/*.yml`, `crates/app/src/main.rs`, `docs/PACKAGING.md` | CI/CD on demand, CLI control wiring |

Only the orchestrator edits shared model/socket files. If ownership must change, the orchestrator
says so before the round starts.

## Evidence to keep

For each task: test name, red output (or N/A reason), green output, full test result, build output,
launch-smoke output. For each chunk: full test suite output, track verification output, chunk audit
findings. Keep everything in the chunk report the orchestrator sends to the operator.
