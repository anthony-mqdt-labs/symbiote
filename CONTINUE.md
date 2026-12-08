# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md) and [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md).

**Last updated:** 2026-12-07

## Where things stand

- Latest release is still **v0.10.0** (@3b1a5a8). `main` @1fafa72 is pushed and has two unreleased
  changes:
  - **Probe drawer + Show hint** (merged from `probe-terminal-and-hint`). Run probe runs in a
    separate Probe shell (a drawer tab; it never types into the user's terminal) and cds back to
    the project root before each run. Show hint works at every tier with no confirm: Tier 0 shows
    the slice hint at once; Tier 1 gives the model's nudge first and the slice hint on the 2nd click.
    Hand-checked by the operator on 2026-12-07 (Tier 1, spark): two runs, Probe tab first
    command intact, `cd /tmp` then Run probe returns to the root, Show hint nudge → hint → hidden.
  - **App icon** (833db10). `scripts/bundle-macos.sh` builds `Symbiote.icns` from
    `crates/app/assets/symbiote-app-icon.png` (1254 px) with `sips` and `iconutil` and sets
    `CFBundleIconFile`. The icon steps were tested on their own; nobody has seen the icon in
    Finder or the Dock yet.
- Gate at 1fafa72: 225 tests, clippy (3 known warnings), verify-track 30 ✓. **`smoke.sh` was not
  run**: it opens a window, so it waits for the operator to say "hands off".
- UX epic ([docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md)): Phases 0–4 done, direction C merged.

## Next, in order

1. **Cut 0.11.** The operator skipped it on 2026-12-07; it needs their go-ahead. Before it:
   "hands off" → `scripts/smoke.sh`. After bundling, check the icon in Finder and the Dock.
2. **Phase 5 user testing** ([docs/USER-TESTING.md](docs/USER-TESTING.md), `user-testing` skill),
   on 0.11 if it is cut. Findings from the 2026-12-07 hand-check, waiting for a product decision:
   - A stall fires on the **2nd** identical red probe run (`consecutive_same_err` = 2). It reveals
     the slice hint (often close to the fix) without the learner asking, and hides Show hint.
     Someone who clicks Run probe twice to be sure gets the hint in their first 20 seconds.
   - Hint state survives an app restart (it lives in `.symbiote/`); only deleting that folder
     resets it.
3. Known gap: the practice topic is reachable only through `/drill <topic>` (see UX-STATES).
4. CI render probe: branch `heavy-render-probe` is local only. The operator must run
   `gh auth refresh -h github.com -s workflow` before it can be pushed.

## Branches

| Branch | State |
| :--- | :--- |
| `heavy-render-probe` | Local, blocked on the token scope (item 4) |
| `ux-direction-a` | GitHub only (`b28b751`), kept until Phase 5 confirms direction C; then delete it there |

Deleted locally on 2026-12-07: `probe-terminal-and-hint` (merged, with its `symbiote-probe`
worktree), `ux-direction-c` (merged), `ux-direction-a` (the GitHub copy is identical).

## Rules to remember

- Heavy tests (gallery, render smoke) run only when the operator says "hands off": they take
  focus, and GPUI stops drawing covered windows.
- Never change the user's active view (no typing into their terminal, no focus stealing), and no
  confirm prompts.
- Releases need the operator's go-ahead.
- Worktree builds need `CARGO_TARGET_DIR` pointed at the main checkout's `target/` (no Metal
  Toolchain here).
- Tier 1 for testing: `cd ~/Repos/vibes/spark && spark run openai` (`:8102`, model
  `gpt-6.2-sol`; the operator's config already selects it). Prove it with one tiny chat
  completion: `/health` and `/v1/models` answer even after the ChatGPT sign-in has expired.
- Pushing over SSH fails if the agent has no keys loaded (after a restart): the operator runs
  `ssh-add --apple-use-keychain <key>`.
