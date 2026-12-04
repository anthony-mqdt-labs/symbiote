# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md) and [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md).

**Last updated:** 2026-12-03

## Where things stand

- `main` @3b1a5a8 = **v0.10.0**, released and verified (zip sha256 `9cbe4f49…`, codesign OK).
  Pushed; the tree is clean.
- Gate at release: 223 tests, clippy (3 known warnings), smoke, verify-track 30 ✓.
- UX epic ([docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md)), Phases 0–4 done:
  - Phase 0: surface audit (`crates/app/src/surface.rs`). Every wire field and slash command is
    catalogued and checked as wired; it generates `docs/UX-STATES.md`.
  - Phase 1: replay gallery (`scripts/replay-gallery.py`, `--smoke` render check). Baseline in
    `docs/ux-baseline/` shows the direction C UI.
  - Phase 2: journey goldens (`crates/core/tests/journeys.rs`, `fixtures/journeys/`).
  - Phase 3: view/paint split (`crates/app/src/view.rs`, semantic snapshots).
  - Phase 4: brief in `docs/UX-BRIEF.md`; **direction C (split instrument) merged**.

## Next, in order

1. **Branch `probe-terminal-and-hint` (46a041f), not merged.**
   - One Run probe button that runs in a separate Probe shell (a drawer tab; it never types into
     the user's terminal), plus Show hint at every tier with no confirm (Tier 0 `/hint` now shows
     the slice hint).
   - Tests are green, but nobody has clicked it. Check by hand:
     `git checkout probe-terminal-and-hint && cargo run -p symbiote-app -- /tmp/try-probe`; pick
     Go, click Run probe twice, open the Probe tab, click Show hint.
   - Risks: the first command is typed ahead into a shell that may still be starting. The
     `cd` risk is fixed in 46a041f (each run cds back to the project root on its own line first).
   - Then merge, run the gate, push, and cut 0.11.
2. **Phase 5 user testing** on v0.10.0 ([docs/USER-TESTING.md](docs/USER-TESTING.md),
   `user-testing` skill).
3. Known gap: the practice topic is reachable only through `/drill <topic>` (see UX-STATES).
4. CI render probe: branch `heavy-render-probe` is local only. The operator must run
   `gh auth refresh -h github.com -s workflow` before it can be pushed.

## Branches

| Branch | State |
| :--- | :--- |
| `probe-terminal-and-hint` | Local, waiting for the hands-on check (item 1) |
| `heavy-render-probe` | Local, blocked on the token scope (item 4) |
| `ux-direction-a` | Pushed, kept for reference |
| `ux-direction-c` | Merged |

## Rules to remember

- Heavy tests (gallery, render smoke) run only when the operator says "hands off": they take
  focus, and GPUI stops drawing covered windows.
- Never change the user's active view (no typing into their terminal, no focus stealing), and no
  confirm prompts.
- Releases need the operator's go-ahead.
- Worktree builds need `CARGO_TARGET_DIR` pointed at the main checkout's `target/` (no Metal
  Toolchain here).
