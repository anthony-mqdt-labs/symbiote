# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md), [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md) and
[docs/UX-ROADMAP-MODES.md](docs/UX-ROADMAP-MODES.md).

**Last updated:** 2026-12-23

## Where things stand

- **Reference and pair mode** (2026-12-23, on `main`, not released):
  see `docs/USER-GUIDE.md` "Reference" and "Pair mode"; writing pages: `docs/COURSE-AUTHORING.md`.
  - **Not seen on screen**, and no real model has written a pair note or used the pages.
  - Search is by keyword, on purpose: 141 pages don't need embeddings. Revisit if real searches miss.
- **Challenges** (2026-12-21, on `main` as 0.14.0, not released): an offline library of
  interview problems (4 topics, 12 problems, four languages, timed test), and with an assistant new
  problems that must prove themselves first, and "Defend it". Design:
  `docs/superpowers/specs/2026-12-21-challenges-design.md`; guide: `docs/USER-GUIDE.md` "Challenges".
  - **Nobody has seen the window or the pane on screen**, and no real model has written a problem.
  - On the operator's Mac 18 core tests can't run: LuLu holds TCP connections from fresh test
    binaries, loopback included (bug wiki: `symbiote-infra-lulu-loopback-timeout-001`). 14 failed the
    same way before this branch; the 4 in `journeys` and `setup_test` were first run on it. Don't work around it; the operator can allow them in LuLu.
  - Fixed on the way: a Markdown link in assistant text could open a `file:` or app URL. Only http(s) opens now.
- **Capstone board and the Go MCP course** (2026-12-15, **released in v0.13.0**):
  - `CAPSTONE.md` in the project is the board: steps, checks, messages between the learner, the
    assistant and any agent. Core `capstone.rs`, app `board.rs`, CLI `symbiote capstone`. All four
    tracks have one; a custom course gets a general one.
  - New track `tracks/go-mcp` (13 lessons, Go for TypeScript developers, MCP SDK v1.9.1), cut down
    from `inbox/development-workflow.md`. How it was made and what it taught:
    [docs/COURSE-AUTHORING.md](docs/COURSE-AUTHORING.md).
  - Lesson text now shows in the Help tab with an assistant connected too (was offline only).
  - Fixed: the daemon dropped a UI client that paused, without a log line (8 KB socket buffer).
  - Seen on screen 2026-12-15 at 1440×900 and the minimum size (offline; the assistant's answer
    only in tests). The operator accepted the look for now ("we can improve it later"); no learner has done the course.

- **v0.12.0 released** (2026-12-14, tag at `a1376bf`, GitHub Release "Symbiote 0.12.0"): the
  Café Window (spec `docs/superpowers/specs/2026-12-13-design-language-design.md`). A street at dusk
  behind flat glass slabs is the default look (`ui.look = "cafe"`); See-through (the 0.11 look)
  stays in Settings ▸ Appearance. The operator checked the red sign, live look switching and the
  1120×640 window by eye. Gate: 262 tests, clippy clean outside vendor/, 30/30 slices. The first CI
  run never got a macOS runner (GitHub capacity); it was re-run.
- **After the tag:** `3fb1d6d` the cold-return practice e2e test
  waits on each probe result (was fixed sleeps; 5/5, ~3 s); `b0d956c` the six café minors:
  - the look is set before the drawer, modal and map card are built; at launch the pane reads the
    config file's look until the daemon sends the effective config (no café flash for See-through);
  - the scene texture is freed on the first frame without the scene;
  - under Reduce Motion neither the status sizzle nor the scene redraws; each checks the setting
    once a second, so turning it off restarts motion within ~1 s (`workspace::REDUCE_POLL`);
  - smoke grain: the real cause was the hash, not the clock (a large cell index times the hash
    constants has no fractional bits left in f32). `cafe_hc` wraps each lattice corner's index to
    -128..127, continuous and with no second smoke pass. Unchanged for the first minutes;
  - `frame_gpu` (debug) every 10 s and at a look switch: frames, fps, mean/max GPU ms, look, from
    Metal's command-buffer timestamps (`gpui::take_gpu_frames`), and `glass_per_frame`
    (`9eeb576`): the glass batches, each one a full-frame copy and mip rebuild.
- **Small windows fixed** (`f787089`): below 760 px tall (`SHORT_H`) the task card drops Next:, the
  files and the Part line and tightens its spacing. No overflow in the 3 journeys at 1120×640 (was
  up to 102 px) or at 1440×900. The old one-letter-per-line collapse did not reproduce.
- **One glass copy per frame** (`b5b90fc`, was 5): `Scene::finish` merges glass batches whose panes
  cover nothing drawn since the earlier copy; shadows have their own pass. Idle café at 1440×900
  retina: 17.2 → 14.7 ms GPU per frame at ~30 fps, so the GPU is still busy ~44% of the time.
  The scene is ~7 ms of it; the rest is not broken down. See-through draws nothing when idle. The
  operator keeps the scene at 30 Hz and passed glass over glass by eye (2026-12-15). The galleries
  have not been re-run since this change.
- **Model-written lessons run in a sandbox** (2026-12-15, `crates/core/src/sandbox.rs`): the gate,
  probes and static checks of JIT tracks. Run probe on such a lesson runs in the daemon, so its
  output is not in the Probe tab. All 30 bundled slices pass the gate inside it
  (`SANDBOX_GATE_ALL=1 cargo test -p symbiote-core --test sandbox_gate`). Not covered: a command the
  learner types in their own shell. Toolchains under mise/asdf/nvm are not readable in it yet. No
  model-generated course has been run through it.
- **Run probe on save** (`flags.probe_on_save`, off by default) and **Topic buttons** in the Practice
  tab. Tested headless only; nobody has looked at either on screen.
- Hands-off checks done 2026-12-14: smoke OK, galleries clean, and the operator passed the by-eye
  list (switching, Courses window, neon word, the café fixes).
- Item 3's findings from 2026-12-07 were already fixed on 2026-12-12 (`7e86020`): a repeat red
  counts toward a stall only after an edit, and an earned hint survives a restart (in `State`).

## Next, in order

00. **Look at Challenges** on screen (window, pane, a timed test), then write one problem with a model
    connected: [docs/CHALLENGES-REVIEW.md](docs/CHALLENGES-REVIEW.md). Then release 0.14.0.
0. **Try the board with a model connected** (Ask assistant has only run in tests), and take the Go
   MCP course. Pushing: HTTPS as the repo's account; the active `gh` account is a different one
   (`gh auth token --user anthony-mqdt-labs`).
1. **Look at** the Topic buttons (after finishing a slice) and Settings ▸ Features ▸ Run probe on
   save.
2. **Custom course end to end** with Tier 1 (`spark run openai`): New course → its folder →
   generation. Built, never run against a real model.
3. **Phase 5 user testing** ([docs/USER-TESTING.md](docs/USER-TESTING.md), `user-testing` skill)
   on 0.14.0.
4. Done: small windows (above).
5. **Phase 4 visual pass** waits on reference images the operator agrees to first.
6. Known gap: the session opened in the home before any track existed stays alive with no row to return to (operator: fine).
7. CI render probe: `heavy-render-probe` is local only and needs
   `gh auth refresh -h github.com -s workflow` before it can be pushed.

## Branches

| Branch | State |
| :--- | :--- |
| `ui-modernize-glass` | Local. Rejected on 2026-12-08; don't take ideas from it |
| `heavy-render-probe` | Local, blocked on the token scope (item 7) |
| `ux-direction-a` | GitHub only (`b28b751`), kept until Phase 5 confirms direction C |

## Rules to remember

- Heavy tests (gallery, render smoke, window checks) run only when the operator says "hands off":
  they take focus, and GPUI stops drawing covered windows.
- Never change the user's active view (no typing into their terminal, no focus stealing), and no
  confirm prompts.
- Releases and pushes need the operator's go-ahead.
- Run `cargo build` before `scripts/bundle-macos.sh`; the script never builds and refuses stale
  binaries.
- Pushing over SSH fails if the agent has no keys loaded: the operator runs
  `ssh-add --apple-use-keychain <key>`. HTTPS works without it (`gh` is git's credential helper):
  `git push https://github.com/anthony-mqdt-labs/symbiote.git <ref>`.
- Background computer use can't send ⌘ keys or drag while the operator is in a full-screen Space.
- Worktree builds are quicker with `CARGO_TARGET_DIR` pointed at the main checkout's `target/`.
- Tier 1 for testing: `cd ~/Repos/vibes/spark && spark run openai` (`:8102`). Prove it with one
  tiny chat completion: `/health` answers even after the sign-in has expired.
