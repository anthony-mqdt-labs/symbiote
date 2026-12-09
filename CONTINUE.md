# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md), [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md) and
[docs/UX-ROADMAP-MODES.md](docs/UX-ROADMAP-MODES.md).

**Last updated:** 2026-12-09

## Where things stand

- Latest release is still **v0.10.0**. `ux-modes-and-macos` was merged into `main` locally on
  2026-12-09 and is **not pushed**; `origin/main` is still at 8e6067e.
- Since 0.10.0, `main` adds the probe drawer, Show hint and the app icon (below the merge), and
  the UX modes work ([docs/UX-ROADMAP-MODES.md](docs/UX-ROADMAP-MODES.md), Phases 1–3 done):
  - macOS menu bar and shortcuts, a remembered window frame, and a translucent window with a
    WindowServer blur (macOS 27 fix in the vendored GPUI fork, `vendor/gpui-0.2.2`).
  - Modals that frost the app: Settings (⌘,), Choose Track, Glossary, Checkpoint quiz.
  - The map as a floating card (drag, resize, zoom, pan, focus, fit; place and size kept in
    `~/Library/Application Support/Symbiote/map-card.json`; ⌘0, ⌘= / ⌘-, Esc once clicked).
  - Long Focus replies page (Back / Next) instead of scrolling.
  - `pane_overflow` is logged when the pane has to scroll; `scripts/replay-gallery.py` fails on it.
  - The status band is a solid fill and the daemon-down notice is a flat amber box. The neon
    glow (shader included) moved to branch `neon-banners` at the operator's request.
  - `scripts/bundle-macos.sh` refuses binaries older than their sources
    (bugs: symbiote-shell-stale-bundle-binary-001).
- Gate on `main` after the merge: 239 tests, clippy clean outside vendor/, replay smoke OK
  (3 journeys).

## Checked by eye (2026-12-09, merged build on `main`)

All four passed:
- Plain banners: Failing is a solid red band, Passing a solid green one; the daemon-down
  notice is a flat amber box with a thin border. No glow or flicker.
- Map keys, pressed as keys: ⌘− 150→120%, ⌘= twice →188%, ⌘0 fits back to 150%.
- ⌘-scroll zooms around the pointer (150→242% and back). The computer-use tool's own ⌘-scroll
  doesn't set the ⌘ flag on the event, so it pans instead. Send a CGEvent scroll with
  `.maskCommand` set to check it.
- The map card's place: a drag saves it (`map_card_frame_saved`), and a quit and relaunch
  reopens it there.

Side note: socket files for test roots with long paths pile up in `$TMPDIR/symbiote-<uid>/`
(about 550 by 2026-12-09) because nothing removes them when a run ends. It's clutter, nothing
worse; the operator cleared them.

## Next, in order

1. **Push `main`** and decide on **cutting 0.11**. Both need the operator's go-ahead. Before a
   release: "hands off" → `scripts/smoke.sh`, and check the icon in Finder and the Dock.
2. **Track switching:** an agent was handed the prompt on 2026-12-09 (branch `track-switching`).
   Today the daemon handles one track per root, and View › Choose Track… only says "A track is
   already running" once one has started.
3. **Phase 5 user testing** ([docs/USER-TESTING.md](docs/USER-TESTING.md), `user-testing` skill).
   Findings from 2026-12-07 still wait for a product decision: the stall fires on the 2nd identical
   red run and reveals the hint unasked; hint state survives restarts (it lives in `.symbiote/`).
4. **Small windows:** at the minimum size (1120×640) the pane's middle still scrolls, and a paged
   reply's fixed 220 px height adds to it. Fix: size the reply to the space that is left.
5. **Phase 4 visual pass** waits on reference images the operator agrees to first.
6. Known gap: the practice topic is reachable only through `/drill <topic>`.
7. CI render probe: `heavy-render-probe` is local only and needs
   `gh auth refresh -h github.com -s workflow` before it can be pushed.

## Branches

| Branch | State |
| :--- | :--- |
| `ux-modes-and-macos` | Merged into `main` (local) on 2026-12-09; delete once `main` is pushed |
| `neon-banners` | Local. The neon glow on the band and notice, with the GPUI glow shader; ~6% CPU while failing |
| `ui-modernize-glass` | Local. Rejected on 2026-12-08; don't take ideas from it |
| `heavy-render-probe` | Local, blocked on the token scope (item 7) |
| `ux-direction-a` | GitHub only (`b28b751`), kept until Phase 5 confirms direction C |

## Rules to remember

- Heavy tests (gallery, render smoke, window checks) run only when the operator says "hands off":
  they take focus, and GPUI stops drawing covered windows.
- Never change the user's active view (no typing into their terminal, no focus stealing), and no
  confirm prompts.
- Releases and pushes need the operator's go-ahead.
- Run `cargo build` before `scripts/bundle-macos.sh`; the script never builds and now refuses
  stale binaries.
- Background computer use can't send ⌘ keys or drag while the operator is in a full-screen Space.
- Worktree builds need `CARGO_TARGET_DIR` pointed at the main checkout's `target/` (no Metal
  Toolchain here).
- Tier 1 for testing: `cd ~/Repos/vibes/spark && spark run openai` (`:8102`). Prove it with one
  tiny chat completion: `/health` answers even after the sign-in has expired.
- Pushing over SSH fails if the agent has no keys loaded: the operator runs
  `ssh-add --apple-use-keychain <key>`.
