# App icon: redesign proposal (2026-12-16)

Status: **decided 2026-12-16: D, Liquid Glass.** The operator chose D over the recommended A.
`crates/app/assets/symbiote-app-icon.png` / `.svg` are now `d-liquid-glass.png` / `.svg` (1024,
824 rounded body with a clear margin); the bundle script is unchanged. Sections 4–6 below are the
original proposal, kept for the reasoning.

![shipped icon against the three candidates](icons/comparison.png)

*Top to bottom: 256, 128, 64 and 32 px on a dark Dock, then 64 and 32 px on a light one.*

Files in `docs/design/icons/`:

| File | What it is |
| :--- | :--- |
| `a-pane.svg` / `a-pane.png` | **A, Pane** (recommended): 1024×1024, opaque full-bleed |
| `a-pane-macos.png` | A in Apple's pre-macOS-26 template (824 rounded body, soft shadow, clear margin) — the file the bundle would ship |
| `b-neon-s.svg` / `b-neon-s.png` | B, Neon S |
| `c-window.svg` / `c-window.png` | C, Window |
| `d-liquid-glass.svg` / `d-liquid-glass.png` | **D, Liquid Glass** (operator follow-up, 2026-12-16): A with a teal→orange tile gradient and Apple Liquid Glass material; 1024 with the 824 rounded body and a clear margin |
| `comparison.png` | the sheet above, built from the PNGs |

## 1. Why the icon is out of date

The shipped icon is `crates/app/assets/symbiote-app-icon.png`, added 2026-12-07 (`833db10`), a week
before Café Window shipped in 0.12.0 (2026-12-14). Measured from the file:

- ground `#17171D`, mark `#F8F3EC`, prompt `#ACF842` — a flat, unlit mark with no scene, no glass,
  no edge and no neon;
- the prompt's yellow-green `#ACF842` appears nowhere in the app. The palette's greens are the
  passing neon `rgb(.45, 1, .62)` (≈ `#73FF9E`) and the accent `#30A46C`;
- 1254×1254, opaque, full-bleed.

Since 0.12.0 the app is Café Window: a near-black street (`#05060A`) with out-of-focus sodium,
cool-white and one red light, teal smoke, a warm sunbeam that fades in after a pass, flat
hard-edged slabs floating on it with the scene at full strength in the gutters, and neon status
words. The icon is the last surface in the app still in the old look. The See-through look is the
user's explicit choice; the default — and the icon — is Café Window.

Two platform facts, worth settling while we redraw:

- **macOS 26/27.** The shipped file is an opaque full-bleed square, so the system crops it to the
  squircle and does *not* put it on the grey plate (the plate is the fallback for non-square or
  translucent icons). It is mechanically fine; nothing in the artwork is drawn with the mask in
  mind.
- **macOS 13–15.** `LSMinimumSystemVersion` is 13.0, and older systems do not round a square
  `.icns`: there the icon is a hard-cornered black tile with no shadow. Apple's template for
  those systems is an 824×824 rounded body on a 1024 canvas with a soft shadow and a clear
  margin. The 1254 px source is also off the 1024 grid.

## 2. What the icon has to carry

At 16 px a Dock icon carries one silhouette and one colour event. So:

- **The mark stays.** The S — two interlocking slabs with a diagonal gutter — is good, ownable and
  already known. It is also already the redesign in miniature: two flat pieces with a gap between
  them. Its geometry here is traced from the shipped artwork (two paths, 23 and 18 points), not
  redrawn.
- **The material changes.** Flat slabs with hard edges; a narrow warm cut face where the sun
  catches the top-left edges (`#FFF3DE`); a tight shade on the far edges (`#5E6462`); dense frosted
  glass, so the lights behind show through faintly at large sizes.
- **The street goes behind it.** `#05060A`→`#0A0E13`, sodium `#FFB060`, the red sign `#FF544D`,
  cool white `#CFE4FF`, smoke `#0D333D` — all scene values, all from the spec and the mockup.
- **The gutter is the scene at full strength.** This is rule 5b in a single detail: the street
  glows between the two slabs, warm on the left, teal on the right.
- **The prompt becomes a neon tube.** `>_` in the passing green `#73FF9E` with a white-hot core
  `#EEFFF3` and a spill, the same tube recipe as the status words. Not lime.
- **Colour stays sparing.** Near-black tile, one pale mark, and only the lights and the prompt
  carry colour.

Tried and dropped: **the sunbeam as a drawn shaft** across the tile. At 1024 it reads, but at
32–64 px it becomes a diagonal scratch, and alpha-blended warm over near-black is brown, not
light. The sun is carried instead by the warm cut face and the sodium glow in the gutter.

## 3. The three candidates

### A. Pane (recommended)

The mark as two dense glass slabs on the café scene. The gutter glows sodium→teal; the cut faces
are warm; the prompt is a green neon tube in the opening; three out-of-focus lights sit in the
corners (sodium lower-left, the red sign upper-right, one cool white at right).
*`a-pane.svg`, `a-pane.png`.*

- Keeps the brand silhouette exactly; at 16 px it is the same S as today, with the green mark in
  its opening and a faint warm line through the middle.
- The two pieces of the mark are already "floating slabs with a gutter" — the redesign's core
  layout idea is in the letter itself.
- Colour is in palette throughout; nothing shouts.
- Weakness: at a glance the silhouette is the old one. The change is in the material, and in the
  large sizes.

### B. Neon S

The whole mark as two neon tubes: saturated green body, white-hot core, wide spill, on the same
dark street. The closest to the status words and the brightest in a Dock.
*`b-neon-s.svg`, `b-neon-s.png`.*

- Unmistakably Café Window, and visible from across the room.
- Rejected as the default: at 16–32 px the outline fills in and it becomes a green blob (see the
  sheet), and it drops the glass-slab idea. A neon-green tile at full saturation also takes over
  the Dock in a way the app never does.

### C. Window

Drop the S: draw the café window itself — a flat frame, one hard mullion (the split layout), the
street lights behind the panes, the prompt in the left one. *`c-window.svg`, `c-window.png`.*

- The most literal reading of the name and the most clearly a *scene*.
- Holds up at 32 px.
- Rejected as the default: it throws away the letter, and "a window" is a generic glyph in a Dock
  — dozens of utilities use one. It is the strongest alternative if we ever want a second,
  scene-first mark (About panel, site, docs).

### D. Liquid Glass (operator follow-up)

A's mark and composition, but the tile is a lit teal→orange gradient (`#0FA3B0` → `#0C6C7A` →
`#14303C` → `#8A4520` → `#FF9A3D`, with a teal glow top-left and an orange glow bottom-right)
and the slabs are Liquid Glass rather than opaque frost. *`d-liquid-glass.svg`,
`d-liquid-glass.png`.*

- **Tile:** the 824 rounded body with a specular rim light (`bodyRim`: white 85 % top-left, fading
  through the diagonal to 25 % black bottom-right) and a broad diagonal sheen. This is the
  macOS 26 shape, so the rim sits at the mask edge.
- **Slabs:** translucent white glass (88 % → 56 % opacity, top-left to bottom-right) so the
  gradient shows through — teal through the upper slab, orange through the lower one. A bright
  specular rim, a lit inner edge, a thin inner shade for thickness, a soft lift shadow, and a
  diagonal specular sheen band across both slabs.
- **Prompt and glint:** the same `>_` neon tube, plus one four-point glint at the top-left.
- **Reads:** teal and orange are the scene's own pair (smoke and sun). It is the most "current
  macOS" of the four and the most striking in a Dock.
- **Costs:** it departs from the Café Window anti-goal "no rounded, glossy, bubbly glass, or
  bevels (fake 3D)" — deliberately, on the operator's ask. And at 16 px the lighter, translucent
  slabs sit closer to the teal background than A's opaque slabs do (see the 32/16 px rows in the
  sheet): the silhouette survives, the contrast is lower. The green prompt also picks up a green
  halo on the inner edge of the left slab.

## 4. Recommendation: A

| Token | Value | Use |
| :--- | :--- | :--- |
| street | `#04050A` → `#0A0E13` | tile |
| slab | `#F3F1EA` → `#DCDCD6`, 93 % | the two slabs (dense glass: lights show 7 %) |
| cut face | `#FFF3DE` | lit edges, offset (−5, −6) |
| shade | `#5E6462` at 40 % | far edges, offset (+4, +5) |
| sodium | `#FFB060` / rim `#FFC489` | lower-left light, gutter glow |
| red sign | `#FF544D` / rim `#FF7C76` | upper-right light |
| cool white | `#CFE4FF` / rim `#DCEBFF` | right light, faint third |
| smoke | `#0D333D` | cool end of the gutter glow |
| neon | body `#A8F5C2`, core `#EEFFF3`, spill `#73FF9E` | the prompt |

Rules, if A is approved:

- **Grid.** 1024×1024. Subject (the mark) inside the middle 70 %; nothing essential within 10 % of
  an edge, so the macOS mask never bites.
- **Colour.** Only the tokens above. No `#ACF842` anywhere.
- **Mark geometry.** Unchanged from the shipped artwork.
- **Legibility.** Silhouette first: the lights live in corners and the gutter, never behind the
  prompt; the tile stays near-black so the mark carries at 16 px.
- **One source, two OS eras.** Ship `a-pane-macos.png` (824 rounded body, soft shadow, clear
  margin, every body pixel opaque). macOS 26/27 crops the margin and shadow and masks the body to
  fill the squircle, so it looks the same as a full-bleed square there; macOS 13–15 gets the
  rounded body and shadow it expects. One file, both.

## 5. Shipping, if approved

1. Replace `crates/app/assets/symbiote-app-icon.png` with the approved source
   (`a-pane-macos.png`), and keep `crates/app/assets/symbiote-app-icon.svg` as the editable
   original next to it — the repo has no vector source today.
2. `scripts/bundle-macos.sh` needs no change: it builds all ten icon sizes from the one PNG with
   `sips` and `iconutil`.
3. Re-bundle, then check in the Dock (`killall Dock` clears a cached icon). On 13–15 check the
   corners and shadow.
4. **Later, optional:** a layered `.icon` (Icon Composer, Xcode 26) for the Dark / Clear / Tinted
   styles, and a monochrome variant. Out of scope now: the bundle script builds without Xcode.

## 6. Decisions needed from the operator

1. **Direction:** A (recommended), B, C or D (Liquid Glass with the teal→orange gradient)?
2. **Prompt:** keep `>_` as the green neon tube (A's default), or drop it for a quieter S?
3. **Legacy shape:** ship the pre-26 template source `a-pane-macos.png` (recommended), or stay
   full-bleed opaque 1024?
4. **Layered `.icon`:** later, or worth a spike now?
