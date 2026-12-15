# Continue here

Session handoff: where the last session stopped and what to do next. It is overwritten at the
end of every session, so it holds only what is current. Lasting facts (what is built, how it is
verified, open product decisions) belong in [STATUS.md](STATUS.md); plans in
[ROADMAP.md](ROADMAP.md), [docs/UX-EPIC-PREP.md](docs/UX-EPIC-PREP.md) and
[docs/UX-ROADMAP-MODES.md](docs/UX-ROADMAP-MODES.md).

**Last updated:** 2026-12-14

## Where things stand

- **v0.12.0 released** (2026-12-14, tag at `a1376bf`, GitHub Release "Symbiote 0.12.0"): the
  Café Window (spec `docs/superpowers/specs/2026-12-13-design-language-design.md`). A street at dusk
  behind flat glass slabs is the default look (`ui.look = "cafe"`); See-through (the 0.11 look)
  stays in Settings ▸ Appearance. The operator checked the red sign, live look switching and the
  1120×640 window by eye. Gate: 262 tests, clippy clean outside vendor/, 30/30 slices. The first CI
  run never got a macOS runner (GitHub capacity); it was re-run.
- **After the tag, on local `main` (not pushed):** `3fb1d6d` the cold-return practice e2e test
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
    Metal's command-buffer timestamps (`gpui::take_gpu_frames`). **The profile itself is still to
    read:** compare café vs See-through in the app log on the next hands-off session.
- Item 3's findings from 2026-12-07 were already fixed on 2026-12-12 (`7e86020`): a repeat red
  counts toward a stall only after an edit, and an earned hint survives a restart (in `State`).

## Next, in order

0. **Push** `3fb1d6d` and `b0d956c` when the operator says (HTTPS as the repo's account; the active
   `gh` account is a different one: `gh auth token --user anthony-mqdt-labs`).

1. **Deferred checks** on "hands off": `scripts/smoke.sh`, `scripts/replay-gallery.py` (does the
   neon band or the moved tier pill make the pane overflow?), and by eye: switching (title, focus,
   shell restored), the Courses window, the neon word (radius, intensity, tint, flicker are one
   constant each in `effects::neon_text` / `BAND_TINT`).
2. **Custom course end to end** with Tier 1 (`spark run openai`): New course → its folder →
   generation. Built, never run against a real model.
3. **Phase 5 user testing** ([docs/USER-TESTING.md](docs/USER-TESTING.md), `user-testing` skill)
   on 0.12.0.
4. **Small windows** (to measure in the same hands-off session as item 1; suspect: GPUI's text
   measure cache, `vendor/gpui-0.2.2/src/elements/text.rs:375`, returns a size cached at one wrap
   width to any width-less measure): at 1120×640 the middle overflows by 22–63 px in the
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
