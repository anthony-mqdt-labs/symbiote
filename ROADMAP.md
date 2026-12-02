# Symbiote — Roadmap (proposed, 2026-11-30)

Working roadmap for the next development phase. It is **a proposal in the repo**, not a committed
schedule. The agreed directions are in [BRAINSTORM-2026-11-29.md](BRAINSTORM-2026-11-29.md);
the current verified state is in [STATUS.md](STATUS.md).

**Status change:** the three generative-UI features (aids, architecture map, education diagrams)
were explicitly added on 2026-11-30 after the brainstorm. This supersedes the earlier "Phase 2
diagrams deferred" note for those specific features. They still stay behind default-off flags, are
built in the chunks below, and may be dropped if a chunk audit or real use shows no value.

## Invariants for every turn and every agent

1. **Working build every turn.** "Turn" means each merged task. A feature may be hidden behind a
   config flag, but the app must still compile, launch and be usable after every merge. Each agent
   must save `cargo build --workspace` output and a launch smoke with default flags as evidence.
2. **Red/green verification.** For every behavioral change (code that changes runtime behavior):
   write the test first, run it to prove it is **red**, implement, run it to prove it is **green**,
   and keep both outputs with the test name. Non-behavioral tasks (docs, CI YAML, pure wiring) get
   an explicit `N/A + reason` entry, reviewed at the chunk audit. No merge without evidence.
3. **Audits are per chunk, not per turn.** One audit at the end of each categorical chunk. Do not
   stop daily implementation for review of every small task.
4. **Aids are ephemeral.** Generated helpers and overlays are transient messages and in-memory UI
   objects. Nothing is written to `.symbiote/`. No new learner-data schema.
5. **Practice is not proof.** A drill or generated aid never completes a slice or changes the
   checker's verdict.
6. **The terminal stays the main stage.** The right pane helps while you work; it is not a place to
   visit instead of working.
7. **Return means orientation.** When you come back, Symbiote orients from the time gap and the
   last state. No notifications or pestering.
8. **AI control stays inside an allowlist.** The AI may select from operator-configured endpoints
   and safe knobs; it may not add a new destination, run commands, or write dotfiles. Key values
   are never logged anywhere — logs record presence only (set/unset).
9. **The app works without the AI.** Tier 0 keeps terminal, probes, drills and review. No new
   feature may become half-finished when the assistant disappears.
10. **Config file, deliberate builds.** Configuration moves to a file. CI/CD exists from the start
    and can build an installable app, but builds are triggered deliberately, not on every change.
11. **Only the operator flips feature flags.** The orchestrator keeps every new feature hidden
    until the chunk audit passes and the operator explicitly surfaces it.

## Chunks

### Chunk 0 — Foundation: config + control + build pipeline

**Goal:** make the app tunable and controllable without breaking the usable build.

- Config file with layered precedence: built-in defaults → config file → env override (legacy) →
  in-memory runtime overlay. Invalid changes are rejected and the previous config stays live.
- Typed control channel over `symbiote.sock`: validate, apply overlay, broadcast to the UI. A thin
  CLI (`symbiote control …`) gives external agents the same validated path.
- Feature flags in config, default off: `generative_aids`, `architecture_map`, `education`.
  (The operator surfaced all three after their reviews — `architecture_map` on 2026-12-01,
  `education` and `generative_aids` on 2026-12-02 — so they now default on.)
- CI/CD pipeline that builds an installable app on demand / on release, not per commit.
- Red/green harness and evidence log set up for all later chunks.

**Exit criteria:** config hot-reload works; bad config does not crash; AI/agent cannot add an
endpoint; app still launches; `cargo test --workspace` green.

**Audit:** yes. A chunk boundary means all chunk tasks are merged and exit criteria are verified.

### Chunk 1 — Generative aids

**Goal:** the assistant can produce pinned helpers.

- Ephemeral aid message envelope (kind, title, payload: text steps / drill / diagram reference).
- Pinned aid cards in the workspace, reusing existing UI objects.
- AI emitter: assistant emits structured aid JSON; daemon validates and sends; never persists.
- Flag `generative_aids` off until the chunk is green.

**Exit criteria:** aids render and vanish on restart; no `.symbiote/` writes; tests prove the red
and green states.

**Audit:** yes.

### Chunk 2 — Live architecture map

**Goal:** see the bigger picture while focused on one file.

- Deterministic graph builder from current files: imports/calls, on demand, no storage, no new
  dependency. Start with one language, then add the others.
- Diagram view in the workspace; static first, step highlighting later.
- AI annotation layer explaining seams and contracts. The diagram is a view, never a verdict.
- Flag `architecture_map` off until green.

**Exit criteria:** graph reproducible from files alone; works without AI; tests prove the red and
green states.

**Audit:** yes.

### Chunk 3 — Education: diagrams and topic drills

**Goal:** help when understanding is weak, without touching project proof.

- Topic drills via the existing Quiz view, marked as practice only.
- Education diagrams generated surgically for the weak spot; static first, animation as a
  separately justified pass.
- Triggered by your question or the assistant noticing struggle; offered, never forced.
- Flag `education` off until green.

**Exit criteria:** a topic drill cannot complete a slice or write slice evidence; no new topic
data structure; tests prove the red and green states.

**Audit:** yes.

### Chunk 4 — Productize

**Goal:** make it installable and understandable.

- Ready-to-run app bundle; settings surface backed by the config file; short install/user guide.
- Feature flags surfaced only by the operator, after the relevant chunk audit passes.

**Exit criteria:** a person can install, configure and run the app without building it.

**Audit:** yes.

## Verification commands

```bash
cargo test --workspace                 # after every merge
cargo build --workspace                # after every merge; save output
# launch smoke with default flags; save output
./target/debug/symbiote verify-track all --git   # after every chunk
git diff --check
```

## Open decisions

The canonical list is in [STATUS.md](STATUS.md#open-decisions). Do not decide any of these
silently. Resolved here: topic drills never write SRS or slice evidence (hard guardrail); animation
is static-first, animation only as a separately justified pass.

See [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md) and the prompts in `docs/agents/`.
