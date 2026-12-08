# UX roadmap: modes, macOS conventions, no scrolling

Status: **starting roadmap** (2026-12-08), branch `ux-modes-and-macos`. It is meant to change as
we learn. The contract still holds: every wired item in `docs/UX-STATES.md` survives or moves on
purpose (`surface.rs` fails `cargo test` otherwise).

## The principle

Each window state answers one goal. The **sidebar is for working with the agent on the current
task** (status, next step, help, ask). Anything that is a different frame of mind (configuring,
choosing a track, studying a diagram, a checkpoint quiz) becomes its own **mode**: a main view
you enter on purpose and leave with Esc or Done. Nothing scrolls in the common case: if it doesn't
fit, it is either split into pages or sections, or it belongs in another mode.

These keep the earlier rules: the user enters every mode themselves (nothing switches the view on
them), no confirm prompts, and the terminal's shell keeps running while a mode is open.

## What is there today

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

- **Track picker → a mode.** Choosing a track is a start-of-journey goal, not task work. Full main
  view, one row per track with room for the capstone goal.
- **Map → a mode** ("Open map" from the drawer): the diagram gets the whole main area instead of
  a 340 px scrolling drawer body.
- **Long Focus replies** page or move to the drawer's Help tab instead of a 220 px scroll box.
- **Glossary expanded** → a drawer tab or a small mode, instead of a 260 px scroll box.
- **Checkpoint quiz** at green: stays in the sidebar if it fits; a mode if not.

After this, the sidebar's middle should never need to scroll for a normal slice. Add a gallery
check for that (heavy test, run on "hands off").

### Phase 4: visual pass (blocked)

Per the 2026-12-08 review of `ui-modernize-glass`: agree references (real apps or screens) first,
then a mockup, then code. The mode frame from Phases 2–3 is the layout those visuals sit on.

## Decisions for the operator

1. **Settings coverage:** the whole window (sidebar hidden too), or the main area only with the
   sidebar still visible? Recommended: the whole window. Settings is a different frame of mind,
   and the sidebar's status would compete with it.
2. **Editable flags:** Settings shows flags read-only today ("edit the file"). Make them toggles
   that write the config in-process, like "Use" already does? Recommended: yes, it removes a trip
   to the editor for a three-switch section.
3. **Window frame storage:** per project (`.symbiote/`) or per app (one frame everywhere)?
   Recommended: per app.
4. Which Phase 3 candidates to take first. Recommended: track picker, then Map.
