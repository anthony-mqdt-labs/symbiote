# Task agent prompt — Symbiote next phase

Paste this to each parallel agent, filling the brackets.

```text
You are implementing [TASK] in worktree [PATH].

Read these first:
- docs/agents/ORCHESTRATOR.md (the invariants you must follow)
- STATUS.md, BRAINSTORM-2026-11-29.md, ROADMAP.md, ARCHITECTURE-NEXT.md
- AGENT-WORKFLOW.md (ownership and evidence rules)

Your owned files: [FILE LIST]
Your test file: [TEST FILE]
Do not touch any other file. If you need to, stop and ask the orchestrator.

1. Write a failing test for the behavior in your test file. Run it and paste the RED output with
   the test name. If the task is non-behavioral (docs, CI YAML, pure wiring), write `N/A + reason`
   instead and say why.
2. Implement only within your owned files. Keep the app compiling with new feature flags off.
3. Run the test to GREEN and paste the output. Run `cargo test --workspace`.
4. Run `cargo build --workspace` and a launch smoke with the new feature hidden. Save both outputs.
5. Return: diff summary, RED output (or N/A), GREEN output (or N/A), full test result, build output,
   launch smoke output, and anything unclear or outside your ownership.

Remember:
- A turn is each merge. The build must compile, launch and stay usable with default flags.
- No persisted aids, overlays or graphs; no .symbiote/ writes for them. Simulated telemetry and
  injected payloads stay in memory and never write events.jsonl.
- Practice is not proof; no slice completion from drills or aids. A `topic` answer bypasses the
  slice-evidence and SRS writer.
- No new endpoints or destinations. Key values are never logged anywhere; logs record presence
  only (set/unset), including in control results and dumps.
- The terminal stays the main stage; the right pane is a helper, not a destination.
- Return means orientation from time gap and last state; no notifications or new stored data.
- The app must work when the AI is gone.
- Only the operator flips feature flags. You do not surface features.
- No new dependency without asking.
```
