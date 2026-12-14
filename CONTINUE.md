# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md), [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md) and
[docs/UX-ROADMAP-MODES.md](docs/UX-ROADMAP-MODES.md).

**Last updated:** 2026-12-13

## Where things stand

- **v0.11.0 released** (tag at 639e899, GitHub Release "Symbiote 0.11.0"; CI builds and attaches
  the zip). `main` is pushed.
- New in 0.11 since 0.10.0: the UX modes work (menu bar, modals, translucent window, map card,
  paged replies, Probe shell, Show hint, icon) and `track-switching`, merged 2026-12-09:
  - One folder per track under `~/Symbiote/<track>/` (`crates/core/src/home.rs`); a single-track
    `~/Symbiote` moves into its track's folder once, by renames. The operator's own `~/Symbiote`
    (Go) moved on 2026-12-09.
  - One daemon per folder, one live session (shell, pane, daemon connection) per track; switching
    hides the current session, never types into a shell. The home's own daemon runs without a
    file watcher.
  - Choose Track lists every track with Current and "Slice n of m"; View ▸ Courses… creates and
    manages custom courses (archive = a flag in `.symbiote/course.json`, folders never move).
  - Status band: 18% tint, word lit as neon via the GPUI fork's `paint_glyph_glow`; Failing
    flickers (~12/s redraws, only while on screen). Tier pill under the Focus input.
- Gate before the tag: 246 tests, clippy clean outside vendor/, `verify-track all --git` 30/30.
  **Not run** (operator deferred): `scripts/smoke.sh`, the replay gallery, icon in Finder/Dock.

- **Café Window merged into local `main` (2026-12-13, `fd868b9`), not pushed, not released.**
  Spec `docs/superpowers/specs/2026-12-13-design-language-design.md`, plan
  `docs/superpowers/plans/2026-12-13-cafe-window.md`. A street at dusk behind flat glass slabs is
  the default look (`ui.look = "cafe"`); See-through (the 0.11 look) stays in Settings ▸ Appearance.
  The sun comes out after a pass, the red sign buzzes while failing, Reduce Motion freezes it, and
  nothing draws while the window is hidden. Operator approved the look by eye (after the glass tint
  was lightened to match the mockup). A release build of it is installed in `/Applications`.
  The fetch from `origin` failed (no SSH key loaded), so `main` may be behind GitHub: pull before
  pushing.

## Next, in order

0. **Café Window follow-ups:**
   - Unchecked by eye: the red sign buzzing on a failing probe, switching looks live in Settings ▸
     Appearance, the smallest window (1120×640) in café.
   - Release as **0.12.0** when the operator says. Release notes must say: older builds refuse a
     config containing `ui.look` (`deny_unknown_fields`).
   - Deferred minors (operator's call): drawer/modal/map card are built before `CurrentLook` is set,
     so a look switch draws them one frame in the old look (and widens the café flash a
     see_through user sees at launch); the status sizzle still redraws 12/s under Reduce Motion
     though its flicker is 0; the ambient texture (a few MB) is kept after switching to
     See-through; turning Reduce Motion off is noticed on the next render, not on a tick; the
     smoke's finest grain coarsens after many hours open (fix: a crossfaded clock wrap); the 30 Hz
     glass backdrop copies were never profiled.
   - Flaky: `daemon_e2e::no_practice_offer_after_a_cold_return` failed once under load (app open,
     release build running) and passed alone 3/3. It relies on fixed sleeps around real `go test`
     runs; make it wait on events instead.

1. **Deferred checks** on "hands off": `scripts/smoke.sh`, `scripts/replay-gallery.py` (does the
   neon band or the moved tier pill make the pane overflow?), and by eye: switching (title, focus,
   shell restored), the Courses window, the neon word (radius, intensity, tint, flicker are one
   constant each in `effects::neon_text` / `BAND_TINT`).
2. **Custom course end to end** with Tier 1 (`spark run openai`): New course → its folder →
   generation. Built, never run against a real model.
3. **Phase 5 user testing** ([docs/USER-TESTING.md](docs/USER-TESTING.md), `user-testing` skill).
   Findings from 2026-12-07 still wait for a product decision: the stall fires on the 2nd identical
   red run and reveals the hint unasked; hint state survives restarts (it lives in `.symbiote/`).
4. **Small windows (parked 2026-12-12):** at 1120×640 the middle overflows by 22–63 px in the
   recorded journeys (go_tier0 red step 2, go_tier1 steps 8–10). It is all the task card: no
   journey has a multi-page reply, and shrinking the reply to 30% of the height changed nothing
   (measured, then dropped). Hiding the grey "Part …" footer at short heights broke the layout:
   "Next:" wrapped one letter per line and a ~150 px blank band opened above the input (79 px
   overflow); `w_full()` on the task card did not fix it. Find that collapse before trimming the
   card. To measure: `HOME=<tmp>` with `<tmp>/Library/Application Support/Symbiote/window.json`
   = `{"x":100,"y":100,"w":1120,"h":640}`, then the replay gallery (hands off).
5. **Phase 4 visual pass** waits on reference images the operator agrees to first.
6. Known gaps: the practice topic is reachable only through `/drill <topic>`; the session opened
   in the home before any track existed stays alive with no row to return to (operator: fine).
7. CI render probe: `heavy-render-probe` is local only and needs
   `gh auth refresh -h github.com -s workflow` before it can be pushed.

## Branches

| Branch | State |
| :--- | :--- |
| `track-switching` | Merged into `main` and released in 0.11.0; delete when convenient |
| `neon-banners` | Local. The older tube glow around the band and notice; superseded by the neon word |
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
- Worktree builds need `CARGO_TARGET_DIR` pointed at the main checkout's `target/` (no Metal
  Toolchain here).
- Tier 1 for testing: `cd ~/Repos/vibes/spark && spark run openai` (`:8102`). Prove it with one
  tiny chat completion: `/health` answers even after the sign-in has expired.
