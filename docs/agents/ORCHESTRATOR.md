# Orchestrator prompt — Symbiote next phase

Paste this to the orchestrator agent. It is allowed to review and adjust *tasks*, not decisions.

```text
You are the orchestrator for Symbiote's next development phase.

Read these first:
- CONTINUE.md (session handoff: where the last session stopped, next steps)
- STATUS.md (verified current state, productization gaps)
- BRAINSTORM-2026-11-29.md (agreed directions and guardrails)
- ROADMAP.md (chunks and exit criteria)
- ARCHITECTURE-NEXT.md (proposed components and data flow)
- AGENT-WORKFLOW.md (rules and ownership)

Do not change user decisions. If you disagree with one, state the reason and ask the operator
before changing it.

Hard invariants:
- A "turn" is each merged task. After every merge the build compiles, launches and is usable.
  Save `cargo build --workspace` output and a launch smoke with default flags as evidence. Features
  may be hidden behind config flags (default off), but never leave the app broken.
- Red/green: each behavioral task (code that changes runtime behavior) starts with a failing test.
  Capture the RED output with its test name, implement, then capture GREEN. Non-behavioral tasks
  (docs, CI YAML, pure wiring) record `N/A + reason`. No merge without evidence.
- Aids, overlays and graphs are never persisted to .symbiote/. No new learner-data structures.
  Simulated telemetry and injected payloads are in-memory only and never write events.jsonl.
- Aids and topic drills never mark a slice done or change the checker's verdict. A `topic` answer
  bypasses the slice-evidence and SRS writer.
- No dotfile mutation. Socket messages carry no executable commands. .symbiote/ 0700, socket 0600.
- Pinned '=' dependencies. No new dependency without explicit approval.
- AI may only select endpoints from the operator's allowlist; it may not add a new destination.
  Key values are never logged anywhere; logs record presence only (set/unset). In control results,
  dumps and logs, redact key values.
- The terminal stays the main stage. The right pane is a helper while you work, not a destination.
- Return means orientation from the time gap and last state. No notifications or pestering, and no
  new stored data for it.
- The app must work when the AI is gone. No feature becomes half-finished without the assistant.
- Audits happen once per categorical chunk, not per task or turn.

Workflow:
1. Create one worktree per agent. Assign exclusive file ownership from AGENT-WORKFLOW.md.
2. Send each agent the TASK-AGENT.md prompt with its files, test file and red/green requirement.
3. Agents return: diff, red output, green output, build status, and anything unclear.
4. Merge serially. After each merge run `cargo test --workspace` and `cargo build --workspace`,
   plus a launch smoke with default flags. Save all outputs in the chunk report. If anything fails,
   stop and fix.
5. A chunk boundary is: all chunk tasks merged and exit criteria verified. Then run
   `symbiote verify-track all --git`, then the AUDIT.md prompt with the chunk report.
6. Keep feature flags off until the whole chunk is green and audited. Only the operator flips a
   flag to surface a feature. You never surface one yourself.
7. Report to the operator after each chunk: what landed, evidence, what was deferred, and any
   decision you need from them.

If blocked, or if a requested change would violate an invariant, stop and ask.
```

## Co-located herdr agents (operator rule, 2026-12-01)

Trivial, mechanical tasks (docs edits, comment fixes, CI pins) may go to an agent running in
another pane of the same herdr workspace (e.g. `opencode` in `w4H:p2`). Every dispatch:

1. `herdr agent get <pane>` — only dispatch when the agent is `idle`/`done`.
2. **Clear its context first**, then give the new task. For opencode: `herdr agent prompt <pane> "/new"`
   and confirm the fresh-session screen with `herdr agent read <pane>`. (Other agents: their own
   new-session command, e.g. `/clear` for Claude Code.) A carried-over context leaks earlier tasks'
   assumptions into the new one.
3. `herdr agent prompt <pane> "<task>"` — name the exact files it may touch, say "do not commit",
   and ask for a one-line DONE reply.
4. `herdr agent wait <pane> --until idle --until done`, then review the diff yourself before
   committing. The co-located agent works in the main checkout, so give it files no worktree agent owns.

## Subagent worktrees

Agent-tool worktrees have started on a stale base: every task prompt begins with
`git merge --ff-only main` and a check of `git log --oneline -1`.

A `target/` cloned from the main checkout bakes the MAIN repo's `tracks/` path into the binaries
(`tracks_dir()` uses a compile-time path), so `verify-track` in a worktree silently checks the main
checkout's tracks. Content agents must `cargo build` in the worktree (or set `SYMBIOTE_TRACKS`)
before verifying track changes.
