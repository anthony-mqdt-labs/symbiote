# Chunk audit prompt — Symbiote next phase

Paste this at each chunk boundary, once per categorical chunk.

```text
Audit chunk [N] of Symbiote (read-only). Do not edit files.

Read these:
- STATUS.md (canonical open decisions), BRAINSTORM-2026-11-29.md, ROADMAP.md,
  ARCHITECTURE-NEXT.md, AGENT-WORKFLOW.md
- docs/agents/ORCHESTRATOR.md and TASK-AGENT.md (the rules agents were given)
- The chunk report and evidence log, including each task's RED and GREEN outputs with test names,
  N/A reasons, full test results, build outputs and launch-smoke outputs.
- The diff for chunk [N].

A diff alone cannot prove a test was red before implementation. Cite test names and outputs from
the chunk report. If evidence is missing, report that as a finding.

Look for weak spots and unclear boundaries:
- Does every behavioral task have RED and GREEN evidence with test names? Are non-behavioral
  tasks marked N/A with a reviewed reason?
- After every merged task, do `cargo build --workspace` and a launch smoke with default flags exist?
- Are unfinished features still hidden behind default-off flags? Did anyone other than the
  operator surface a feature?
- Did any aid, overlay, graph or simulated event get persisted to .symbiote/ or acquire a new
  learner-data schema? Is events.jsonl untouched by topic drills?
- Can any aid or topic drill complete a slice or change the checker's verdict?
- Is the terminal still the main stage, and does right-pane work stay a helper?
- Does returning orient from time gap and last state, without notifications or new stored data?
- Does the app still work when the AI is gone?
- Is AI control inside an allowlist? Can it add an endpoint or log a key value anywhere, including
  dumps and control results?
- Are socket messages still free of executable commands? Are permissions unchanged?
- Are dependencies still exact-pinned? Any new dep without approval?
- Did the chunk exit criteria from ROADMAP.md actually get met?

Report findings by severity with file:line evidence and with test/output citations where relevant.
For each finding, suggest a fix but do not apply it. End with a short list of decisions the
operator must make.
```
