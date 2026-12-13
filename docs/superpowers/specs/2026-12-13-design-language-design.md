# Symbiote design language: the café window

Status: draft for operator approval, 2026-12-13
Reference mockup: `docs/design/experiments/2026-12-13-cafe-window.html` (open it in a browser and press "Hide the app" to see the scene alone).
Earlier studies, kept for later: `docs/design/experiments/2026-12-12-glass-studies.html` (rain, the tunable panel, stained glass, bottle wall).

## Intent

Symbiote should feel like sitting at a café window on a dark evening. Out-of-focus street lights glow behind slow smoke, and now and then late sun slants down an alley. The app sits on that window as panes of flat glass.

The design does two jobs, in this order:

1. **Meaning and ease.** Shape, layers, colour and texture separate the sections, give direction and show order. A learner on first open sees a few clearly bounded sections and a few buttons, and understands them. The app never reminds them in bulk of what they don't understand yet.
2. **Pleasure.** Ambient motion, textures and small touches that make the app nice to sit in. These can be purely decorative, but they never cost legibility and never compete with the learner's work.

The operator wants something no one has seen before, built and owned from the ground up. Being trendy (Pantone and the like) is not a goal.

## Goals

- One look, "Café Window", made of: the scene behind, flat glass slabs on it, and neon status words behind the glass.
- The scene is generated live on the GPU, reacts to two pieces of session state, and costs little power.
- Every rule below is stated precisely enough to be painted in the GPUI fork and checked against the mockup.

## Non-goals (this document)

- Predictive UI, generative UI and movable UI elements. They were part of the original ask and get their own brainstorm next. Nothing here should block them.
- Rain, the tunable glass panel, sunlit textured glass, stained glass and the bottle wall. All are tabled; see "Tabled".
- A theme system with many palettes.

## Anti-goals (failure even if it works)

- Text that is hard to read over a bright patch of the scene.
- A busy scene: many colours, rhythmic or orderly motion, or anything that pulls the eye from the terminal.
- Rounded, glossy, bubbly glass, or bevels on small elements ("fake 3D").
- Noticeable battery drain or fan noise from an app that is mostly idle while the learner reads.
- Anything that changes the learner's active view or steals focus (a standing project rule).

## Constraints

- **No new dependencies.** Everything is drawn in the vendored GPUI fork (`vendor/gpui-0.2.2`) and its Metal shaders. External libraries only as a last resort, after failed attempts, and with the operator's approval.
- **macOS only**, Metal, as today.
- **Logging rule** (vibes CLAUDE.md): emit JSONL lifecycle events for the scene: started, stopped, paused, resumed, quality changed, Reduce Motion changed. No user content.
- **Tests:** the default `cargo test` stays fast. Pixel and render tests are opt-in and run only when the operator asks.

## Approaches considered

- **A. The scene is a new layer the fork paints first** (chosen). A full-window Metal pass draws the street, smoke and light behind everything. The existing glass already samples a backdrop texture of whatever was painted behind it, so slabs frost the scene for free. The scene renders at reduced resolution, because it is all out of focus anyway.
- **B. Each glass slab evaluates the scene inside its own shader**, as the mockup does. Rejected: it repeats the expensive scene once per slab, hides any other content painted behind glass, and works against the fork's backdrop design.
- **C. A pre-rendered video loop.** Rejected: it can't react to state and isn't generated or owned, which is against the brief.

The operator picked A on 2026-12-13.

## What changes in the app today

- `main.rs` opens the window with `WindowBackgroundAppearance::Blurred`, so the desktop shows through. Panes are translucent fills (`effects::PANE_ALPHA` 0.70, `TERMINAL_ALPHA` 0.82). With Café Window on, the scene replaces the desktop as what shows through.
- `effects.rs` has `glass()`, `modal_glass()` and `scrim_glass()` over the fork's `Window::paint_glass` and `GlassStyle`. Today `GlassStyle` has a rounded refracting rim (`bevel`, `refraction`, `dispersion`, `rim`); the modal already sets these to zero.
- `effects.rs` `neon_text` and the fork's `paint_glyph_glow` / `neon_flicker` (shaders.metal ~1401) draw the status word on top of the glass.

## Decisions

### 1. Looks and settings

- **Café Window is the new default.** (operator)
- **The current see-through-the-desktop look stays selectable in Settings**, until the operator retires it. (operator)
  - Note: main has no theme system. The "Arcade Dusk / Midnight Ferry" themes exist only on the rejected `ui-modernize-glass` branch, which must not be used.
  - My call: the setting is a single choice between "Café window" and "See-through" (today's look). It is not a palette system.
- My call: **See-through stays exactly as it is today**, and none of the new slab work applies to it. It is the fallback until it is retired, so it gets no new paint path.

### 2. The scene

Everything in the scene is out of focus: there are no sharp objects, only light. It is drawn back to front:

1. **Base.** Near-black blue (≈ `#05060A`), with a faint warm street haze in a horizontal band below the middle.
2. **Street lights.**
   - **Static lights.** About 16 bokeh discs at random positions. Hues are sodium orange, cool white-blue, warm white, plus **one red sign**. Each dims and returns on its own slow, arrhythmic whim, over tens of seconds.
   - **Movers.** About 5 lights travelling through 3D space toward or away from the viewer, with perspective. They are small and slow far away, then grow and speed up as they near, which gives non-linear acceleration. Each crossing takes 50–140 s, with a random direction, side and height per cycle. Long quiet gaps are intended.
3. **Lens model for every disc** (photographer standard):
   - a nine-blade aperture, rounded (35% polygon);
   - a soft rim (soap-bubble);
   - faint onion rings;
   - faint dust texture;
   - slight chromatic fringe;
   - cat's-eye clipping toward the frame edges;
   - energy conservation: bigger discs are dimmer;
   - a soft glow around each.
4. **Smoke.**
   - Two layers of domain-warped noise in one colour family: teal (≈ `rgb(.05,.2,.24)`) into deep blue (≈ `rgb(.04,.09,.16)`). **No red or magenta smoke.** (operator)
   - The main layer drifts slowly. A nearer, thinner layer drifts faster, for depth.
   - Smoke sits in front of the lights: it dims them, and lights tint the smoke near them softly (in-scattering, about a quarter of the sun's strength).
5. **The sunbeam** (operator: "sunlight peeking through a shady urban alley").
   - A warm (≈ `rgb(1,.6,.28)`) diagonal shaft from the upper left, broken into parallel rays by unseen obstructions.
   - It is brightest where it enters and fades downward.
   - It is visible only where something scatters it: about 5% in clear air, strong in smoke.
   - It drifts slowly sideways and stays within the middle of the window.
6. **Sparkles.**
   - Rare, sharp, in-focus points with a tiny four-point glint, about half a second long. Each possible spot waits 6–14 s between sparkles, and most spots are empty.
   - They are warm and bright in the sunbeam, faint and cool elsewhere.
   - **No soft dust motes.** (operator)
7. **Film roll-off.** The output is `1 - exp(-c * 1.15)`, so overlapping lights bloom toward white instead of clipping.

The mockup's GLSL (`street()`, `disc()`, `beam()`, `back()`) is the reference implementation to port to Metal.

### 3. The scene reacts to the session (operator)

- **Sun after a pass.**
  - The beam is off by default.
  - When a slice's tests pass, it fades in over about 2.5 s.
  - It fades out when the state becomes failing or verifying.
  - My call: the sun follows the probe status the app currently shows, and nothing else is remembered.
    - It is on only while that status is passing.
    - "Running" leaves it as it was, until the result arrives.
    - Not run yet (moving to a new slice resets the status) means off.
    - After a restart it does whatever the restored status says.
- **Red sign buzzes while failing.**
  - Normally the sign glows steadily.
  - While the probe status is failing, it buzzes in random held steps (~13 changes/s) and now and then cuts out, in the same style of flicker as the FAILING neon.
  - It returns to steady over about 0.6 s.

Nothing else in the scene reacts to state. The scene must never demand attention.

### 4. Motion and power (operator)

- **Reduce Motion** (macOS `NSWorkspace.accessibilityDisplayShouldReduceMotion`, which can change while the app runs):
  - the scene freezes on one still frame;
  - the neon stops flickering;
  - the glass stays unchanged;
  - state still shows: the sun and the sign switch without animation.
- **Hidden or minimised window:** no scene frames at all.
- My call, for power:
  - The scene renders at about 30 fps into its own texture at **quarter resolution** (half width, half height) and is scaled up with linear filtering.
  - While the window is visible but not focused, it drops to about 10 fps.
  - Fades and ramps keep their own frame requests, as `effects::ramp` does today.

### 5. Glass slabs

All glass is flat, with **hard edges**. Corners may be slightly rounded (≤ 4 px on controls, per the standing visual rule). There are no refracting round rims, so `bevel`, `refraction` and `dispersion` stay at 0 for Café Window. Elements come in three roles:

- **Section.** The main layout regions: header, task pane, terminal, drawer, modal card.
  - Frosted scene behind them.
  - A crisp 1 px edge with a narrow cut-face highlight on the lit edges (light from the top left) and shade on the far ones.
  - A soft neutral drop shadow.
- **Flat element.** Buttons, chips, tabs.
  - No bevel and no cut face.
  - Just a little lift: a short neutral shadow and a faint top hairline.
- **Inset element.** A text field set into a section: the "What are you working on?" field, the command input.
  - It looks cut into the section: darker (≈ 0.72×), with an inner shadow under its top edge and a faint lit lower lip.
  - No drop shadow.
- My call: **flat and inset elements are not glass.** They are fills and shadows painted over their section's glass, and they never sample the backdrop.
  - This keeps glass to one batch per section, since each glass batch costs a full-frame backdrop copy and a mip build (`snapshot_backdrop`).
  - It also avoids glass-on-glass nesting.

Rules that apply to every slab:

- **Legibility ceiling (hard rule).** The scene's luminance behind any slab is soft-capped at 0.12 with `L' = cap·(1 − e^(−L/cap))`, before tint and content. This is what keeps text readable over bright smoke or sun. No scene effect may bypass it.
  - My call, as in the mockup: the cap applies to the scene only.
  - The neon word and the sunlit edges are part of the slab, and they are added after the cap.
  - So section glass samples the scene texture directly. In Café Window, nothing but the scene lies behind a section, so this matches the backdrop.
- **Sunlit edges.** Where the sunbeam crosses a section, its edge and cut face pick up a warm line. Flat elements pick up only about 40% of this. Use the same beam function as the scene, so the light lines up.
- **Glass kinds**, as tint and density presets:
  - clear: the default;
  - frost: modal cards;
  - smoky: the terminal, densest, because it holds the learner's work;
  - veil: the scrim under a modal, which frosts and dims the whole app.

### 5b. Floating sections (operator, 2026-12-13: "do it right, do the work. float.")

In Café Window, the layout changes from edge-to-edge panes to **floating section slabs with the scene showing between them**, as in the mockup.

- Every section is its own slab, with gutters of about 12–14 px between slabs and around the window edge. The sections are:
  - the header band;
  - the probe status band;
  - the task card;
  - the glossary chips;
  - the assistant reply;
  - the command input;
  - the terminal;
  - the tab bar.
- The gutters are where the street, smoke, sun and sparkles are seen at full strength. They sit outside the legibility ceiling, because no text is there.
- The arrangement keeps the app's current structure; the mockup's sides were illustrative (corrected while planning, 2026-12-13):
  - the terminal on the left, with the drawer slab under it;
  - the fixed-width pane on the right, as stacked slabs: header, status band, task, glossary chips, focus region.
- See-through keeps today's edge-to-edge layout.
- This is a layout pass across `workspace.rs`, `view.rs` and `terminal.rs`. Existing behaviour (focus, resizing, the drawer, modals) must not change. Only the geometry and the paint change.

### 6. Neon status words

FAILING, VERIFYING and PASSING look like **neon tubes behind the band's glass**: drawn first, then seen through the slab's frost and tint.

- **Tube look:**
  - a white-hot filament core;
  - a coloured body around it;
  - a soft spill of the colour onto the glass around the word.
- **Colours:**
  - failing red `rgb(1,.33,.30)`;
  - verifying amber `rgb(1,.70,.28)`;
  - passing green `rgb(.45,1,.62)`.
- **The band's glass tint follows the state:** reddish, amber or green-grey. See the mockup's `STATES`.
- **Failing keeps the dirty-power flicker:**
  - `neon_flicker` with amount 0.8 and intensity 1.15, as in the app today;
  - the other states are steady at intensity 0.9;
  - the current ~12 redraws/s cap on the sizzle stays.

My call (revised while planning): the neon is not painted first and sampled from the backdrop, because the legibility cap would crush it.
- The word's glow is painted additively over the band's glass, as the app does today, with a new tube mode: a white-hot core, a coloured body and a spill.
- The letters' plain text is drawn faint, so the light carries the word. The mockup adds its tube the same way, after the glass, so this matches it.

### 7. Palette

Dark first. Bright colour is used sparingly: the neon word, the sun, the street lights, and small accents such as the teal "Next:" label. Text colours and the terminal palette are unchanged.

## Tabled (keep, don't build)

- **Rain on the window.** Saved for later.
- **The tunable glass panel and its smoke.** The operator loved it ("in the bag").
- **Sunlit textured glass** (light that "charges" coloured glass). It didn't come across; tabled 2026-12-12.
- **Stained glass and the bottle wall.** Rejected as looks. What the operator liked about them was composed arrangements of clarity and texture, with colour that isn't uniform. That idea may come back elsewhere.

## Left to the builder

- How the scene pass and the quarter-resolution texture fit into the fork's renderer, including ordering it before everything and its relationship to the backdrop copy.
- Exact `GlassStyle` additions (role, kind, edge-catch) and the API in `effects.rs`.
- How the app passes `sun` and `fail` to the scene (they come from the probe status the app already tracks).
- Occlusion and minimise detection, and the frame pacing mechanism.
- Fine-tuning numbers against the mockup. The mockup wins any disagreement with numbers in this document.
- The opt-in render check for the new pass, if any.
