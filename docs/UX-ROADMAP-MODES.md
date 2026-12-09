# UX roadmap: modes, macOS conventions, no scrolling

Status: **Phases 1–3 done** (2026-12-09), branch `ux-modes-and-macos`; Phase 4 waits on
references. It is meant to change as we learn. The contract still holds: every wired item in `docs/UX-STATES.md` survives or moves on
purpose (`surface.rs` fails `cargo test` otherwise).

## The principle

Each window state answers one goal. The **sidebar is for working with the agent on the current
task** (status, next step, help, ask). Anything that is a different frame of mind (configuring,
choosing a track, studying a diagram, a checkpoint quiz) becomes its own **mode**: a main view
you enter on purpose and leave with Esc or Done. Nothing scrolls in the common case: if it doesn't
fit, it is either split into pages or sections, or it belongs in another mode.

These keep the earlier rules: the user enters every mode themselves (nothing switches the view on
them), no confirm prompts, and the terminal's shell keeps running while a mode is open.

## Where it stands (2026-12-08)

- Done: menu bar and shortcuts, remembered window frame, Settings and the track picker as modals
  that frost the app, the map as a floating card (drag, resize, zoom, pan, focus, fit; place and
  size remembered; ⌘0, ⌘= / ⌘-, Esc once clicked, also in the View menu), long Focus replies paged
  (Back / Next), the glossary and the checkpoint quiz as modals.
- Glass: translucent window with a WindowServer blur (the macOS 27 fix is in the GPUI fork),
  hard-edged glass on modals. The daemon-down notice is a flat amber box.
- Status band (2026-12-09, operator's request): an 18% tint of its colour, with the status word
  lit as neon: the letters at ~86% opacity plus a grainy glow of their own shape
  (`Window::paint_glyph_glow` in the GPUI fork, Metal only). Failing flickers and redraws ~12/s,
  only while its pane is on screen; Passing, Running and Verifying glow steady. Not yet judged by
  eye; glow radius, intensity, tint and flicker are one constant each.
- The assistant tier pill sits under the Focus input (it used to be in the header).
- Phase 3 check: the app logs `pane_overflow` when the pane's middle or a reply page has to scroll;
  `scripts/replay-gallery.py` (smoke or full) fails on it. All three recorded journeys pass at the
  default 1440×900.
- The tube-glow banners stay on the `neon-banners` branch; the neon word above is a separate,
  glyph-shaped glow.
- Not checked by eye yet: ⌘-scroll zoom on the map, and each menu shortcut pressed as a key
  (background control can't send ⌘ keys; the View menu's map items were checked via the menu).

## Track switching (2026-12-09, branch `track-switching`)

- **Layout:** one folder per track under the home (`~/Symbiote/<track>/`, `crates/core/src/home.rs`).
  The home's `.symbiote/home.json` marks it and names the track last open. A pre-switching
  `~/Symbiote` holding one track moves into `<home>/<track>/` once, by renames, resumable, never
  over an existing folder and never while a daemon serves it (then switching is off for that run).
- **Daemon:** one per folder, unchanged. Re-rooting one daemon would mean resetting its per-root
  state, its watcher and its socket (which lives in the root), and the shell's hooks would still
  point at the old socket. A daemon refuses to scaffold into a home.
- **Terminal:** one session per track (shell, pane, daemon connection), kept alive while hidden.
  A shell can only change folder by having `cd` typed into it, which the rules forbid; the operator
  chose this over closing the old shell (2026-12-09).
- **Courses** (View ▸ Courses…): create a custom course any time (its own fresh folder; needs an
  assistant), and Open, Rename, Show in Finder, Start over, Archive / Restore. A course keeps
  `.symbiote/course.json` (brief, title, archived). Archive only hides it: an open session's
  folder never moves and nothing is deleted.
- **Entry points:** View ▸ Choose Track…, the header's quiet `<track> ▾` link,
  and the "No track yet" call to action. The modal lists every track (Current pill, "Slice n of m").
- **Logs:** `track_switch_requested`, `track_switched` (app), `root_migrated`,
  `root_migration_deferred`, `root_migration_failed`, `track_start_in_home`.
- The home's own session (the shell opened before any track existed) stays alive with no row to
  return to (operator: fine for now); its daemon runs without a file watcher, so saves in the
  track folders don't reach it.

## What was there before (2026-12-08, start)

- **No menu bar, actions or key bindings.** `main.rs` opens one window and no `set_menus`,
  `actions!` or `KeyBinding`. The terminal passes ⌘-keys it doesn't use "to app shortcuts", but
  nothing catches them, so ⌘Q, ⌘W, ⌘M, ⌘H and ⌘, probably do nothing (to check by hand).
- **Window:** fixed 1440×900 centred on every launch, no minimum size, frame not remembered. The
  pane is a fixed 520 px and the drawer body a fixed 340 px, so a small window squeezes the terminal.
- **Settings** is a card at the bottom of the sidebar's scrolling middle, opened by ⚙. It mixes a
  read-only summary, "edit the file" text, the LLM list and Detect results, and it pushes the task
  out of view.
- **Scrolling regions:** sidebar middle (picker, task, quiz, settings), Focus reply (220 px cap),
  expanded glossary (260 px cap), drawer body (340 px, holds the Map diagram).

## Phases

### Phase 1: macOS conventions (no visual decisions needed)

Small, testable, and they don't depend on the look.

1. **Menu bar** with gpui `actions!` + `cx.set_menus` + `cx.bind_keys`:
   - Symbiote: About Symbiote, Settings… ⌘, · Hide ⌘H, Hide Others ⌥⌘H, Show All · Quit ⌘Q
   - Edit: Copy ⌘C, Paste ⌘V, Select All ⌘A, Clear ⌘K (routed to the focused terminal)
   - View: Toggle Drawer, Help / Map / Practice / Probe tabs, Enter Full Screen ⌃⌘F
   - Window: Minimize ⌘M, Zoom, Close ⌘W
   - Help: Symbiote Guide (opens `docs/USER-GUIDE.md`)
2. **Window frame:** a minimum size (pane + an 80-column terminal), remember size and position
   across launches (in `.symbiote/` or the app's support dir), full-screen allowed.
3. **Esc** leaves any mode (Phase 2); ⌘, enters Settings from anywhere, including the terminal.
4. Close = quit stays (single-window app, like System Settings), but now through ⌘W too.

Check: one unit test per action's routing where it is pure, plus a hand-check list (each shortcut
once), since key handling needs the real window.

### Phase 2: the mode frame and Settings as the first mode

1. A `Mode` enum on `Root` (`Work`, `Settings`, later more). `Work` is today's layout. Other
   modes replace the main area; the terminal entity stays alive (hidden, PTY running) so the shell
   loses nothing.
2. **Settings as a full main view** in the classic macOS preferences shape: a short section list
   (General, Assistant, Features, Terminal) and one section shown at a time, each fitting without
   scrolling. Done / Esc / ⌘, returns to Work.
   - General: config file path, Open / Create.
   - Assistant: the LLM list, Detect, Use (today's `connect_llm`, unchanged behaviour).
   - Features: the three flags.
   - Terminal: font, log level.
3. The ⚙ in the header becomes the entry point to the mode (same as ⌘,), and the card goes away.

### Phase 3: take the remaining scroll out of the sidebar

Candidates, one at a time, each its own decision:

- **Done: track picker → a mode.** Choosing a track is a start-of-journey goal, not task work. Full main
  view, one row per track with room for the capstone goal.
- **Done, as a floating card instead:** the map floats over the terminal, sized and placed by
  the user, rather than taking the whole main area.
- **Done: long Focus replies** split into pages that fit (`reply_pages`), Back / Next and
  "n of m"; a new reply starts at page 1, streaming keeps the page you are on.
- **Done: glossary → a modal.** The strip opens it: This slice (swaps, latest story) beside Earned
  (terms newest first, six to a page, Newer / Older).
- **Done: checkpoint quiz → a modal.** Seen 2026-12-09: at 900 px the quiz card fell below the
  fold under the task and a paged reply. The task card now has a "Quiz ready" line with **Take the
  quiz…**; the quiz opens over the app, and Continue → closes it.

After this, the sidebar's middle should never need to scroll for a normal slice. Checked by
`pane_overflow` in the replay gallery (heavy test, run on "hands off").

### Phase 4: visual pass (blocked)

Per the 2026-12-08 review of `ui-modernize-glass`: agree references (real apps or screens) first,
then a mockup, then code. The mode frame from Phases 2–3 is the layout those visuals sit on.

## Decisions (operator, 2026-12-08)

1. **Settings coverage:** a centred hovering modal that frosts the whole app underneath.
2. **Editable flags:** toggles that save to the config directly.
3. **Window frame storage:** per app (`~/Library/Application Support/Symbiote/`).
4. **Phase 3 order:** track picker becomes its own view; the map is a floating card you drag,
   with zoom, pan, focus and center (and more where it helps); everything else is judged after
   it has been seen.
5. **Glass:** our own shaders in the vendored GPUI, not the `ui-modernize-glass` branch. Hard
   edges for now (no bevel or rim).
