# Café Window Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the Café Window look as the default:
- a live GPU street scene behind floating flat glass sections;
- neon tube status words;
- a sun after a pass and a buzzing sign while failing;
- Reduce Motion respected, and no frames while the window is hidden.

**Architecture:**
- The GPUI fork gets one new per-window pass, the *ambient*. It is drawn first, into a quarter-resolution texture cached per time step, then scaled up.
- `GlassStyle` gains a hard cut-face edge, a luminance cap and a sunlit edge. These use the same `cafe_beam` Metal function as the scene.
- The app adds a `ui.look` setting, an `ambient` module (state, pacing) and a floating-slab layout, which is used only when the look is Café.

**Tech Stack:** Rust, the vendored GPUI 0.2.2 fork (`vendor/gpui-0.2.2`, patched in the root `Cargo.toml`), Metal Shading Language, `toml_edit`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-13-design-language-design.md`
**Reference implementation:** `docs/design/experiments/2026-12-13-cafe-window.html`
- GLSL lines 161–165 (hashes, noise, fbm), 178–196 `disc`, 198–242 `street`, 244–253 `beam`, 255–290 `back`.
- Slab shading: lines 379–412.

The mockup wins any disagreement on numbers.

## Global Constraints

- No new crates or dependencies in either the app or the fork.
- **Default look:** `Look::Cafe`. **See-through:** `Look::SeeThrough` must render exactly as today, with the same layout, `WindowBackgroundAppearance::Blurred`, `PANE_ALPHA` 0.70 and `TERMINAL_ALPHA` 0.82. Every new `GlassStyle` field defaults to its off value.
- **Café values:**
  - legibility cap 0.12;
  - gutter 12 px;
  - scene at quarter resolution, 30 fps while focused, 10 fps while unfocused, none while hidden;
  - sun fade 2.5 s; sign fade 0.6 s.
- **Status mapping**, from `view.rs:672`: `"green"` passing, `"red"` failing, `"running"`, `"verifying"`, anything else not run yet.
  - Sun on: `"green"`.
  - Sun unchanged: `"running"`.
  - Sun off: everything else.
  - Sign buzzing: `"red"` only.
- **Reduce Motion:**
  - scene time frozen at 42.0;
  - neon flicker 0;
  - ramps jump to their target.
- **Logging:**
  - JSONL through `symbiote_core::util::log(level, event, json)`.
  - Events: `ambient_started`, `ambient_rate_changed` {hz}, `reduce_motion_changed` {on}, `look_changed` {look}.
  - No user content.
- Corners ≤ 4 px on controls; sections have hard edges with radius 0–4 px. No bevel, refraction or dispersion anywhere in Café.
- **Tests:**
  - Default `cargo test` stays fast. Unit tests cover only the pure logic.
  - Pixel and render checks are opt-in, and run only when the operator asks.
  - Shader correctness is gated by the fork's build, which compiles `shaders.metal` (`cargo build -p symbiote-app`).
- **Commits:**
  - No `Co-Authored-By` or AI-attribution lines (vibes hard rule).
  - Never push.

## Review Focus

1. **Live look switch.** Editing `ui.look` in the config file while the app runs switches the layout, window background and ambient within a few seconds, with no restart. The terminal's rows and columns re-measure correctly. *Owned by Task 5 (the pure `look_switch` decision) and Task 7.*
2. **Bad config value.** `ui.look = "neon"` is rejected by validation with a readable error. The app keeps the previous effective config and never panics. *Owned by Task 1.*
3. **Smallest window.** At `app_menu::min_size()` with gutters, every slab still lays out without overlap, and the terminal still gets at least its minimum rows. *Owned by Task 7.*
4. **Reduce Motion toggled while running.** The change is picked up on the next tick: the scene freezes and the flicker stops. Turning it back off resumes everything. *Owned by Task 5.*
5. **Display change.** Moving to a display with a different scale factor or resizing the window recreates the quarter-resolution texture. It is never sampled at the old size. *Owned by Task 2 (cache key includes size).*

---

### Task 1: `ui.look` setting

**Files:**
- Modify: `crates/core/src/model.rs:322-326` (`UiSettings`)
- Modify: `crates/core/src/config.rs`: the validator around line 188, plus a new `set_look` and `look_edit` next to `set_flag` and `flag_edit` (line 325).
- Modify: `crates/core/src/control.rs:10` (`WRITABLE`)
- Test: `crates/core/src/config.rs` `#[cfg(test)]`, `crates/core/tests/control_test.rs`

**Interfaces:**
- Produces:
  - `symbiote_core::model::Look`: `#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)] #[serde(rename_all = "snake_case")] pub enum Look { #[default] Cafe, SeeThrough }`.
  - `UiSettings.look: Look`.
  - `config::set_look(path: &Path, look: Look) -> Result<(), String>`.
  - `config::look_edit(text: &str, look: Look) -> Result<String, String>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn look_defaults_to_cafe_and_parses_both_values() {
    assert_eq!(UiSettings::default().look, Look::Cafe);
    let c: Config = toml::from_str("version = 1\n[ui]\nlook = \"see_through\"\n").unwrap();
    assert_eq!(c.ui.look, Look::SeeThrough);
    assert!(toml::from_str::<Config>("version = 1\n[ui]\nlook = \"neon\"\n").is_err());
}

#[test]
fn look_edit_keeps_comments_and_sets_the_value() {
    let out = look_edit("# mine\n[ui]\nfont = \"Mono\" # keep\n", Look::SeeThrough).unwrap();
    assert!(out.contains("# mine") && out.contains("font = \"Mono\" # keep") && out.contains("look = \"see_through\""));
    assert!(look_edit(&out, Look::Cafe).unwrap().contains("look = \"cafe\""));
}
```

In `control_test.rs`, setting `"ui.look"` to `json!("see_through")` succeeds and `live.effective.ui.look == Look::SeeThrough`. Setting it to `json!("neon")` is an `Err`.

- [ ] **Step 2: Run `cargo test -p symbiote-core look`.** Expected: FAIL (`Look` is not defined).
- [ ] **Step 3: Implement.**
  - Add `Look` and the field.
  - Add `"ui.look"` to `WRITABLE`.
  - `look_edit` mirrors `flag_edit`: edit the `[ui]` table with `toml_edit`, keeping the decor.
  - `set_look` mirrors `set_flag`: follow symlinks, stamp, `parse`, `write_if_unchanged`.
  - Check how the config is deserialised (it may be `toml` or `toml_edit::de`) and use the same in the test.
- [ ] **Step 4: Run `cargo test -p symbiote-core`.** Expected: PASS.
- [ ] **Step 5: Commit:** `git commit -m "Config: ui.look (cafe | see_through), cafe by default"`

---

### Task 2: Fork: the ambient pass and `reduce_motion()`

**Files:**
- Create: `vendor/gpui-0.2.2/src/platform/mac/accessibility.rs`
- Modify:
  - `vendor/gpui-0.2.2/src/platform/mac.rs` (module list) and `vendor/gpui-0.2.2/src/gpui.rs` (re-export);
  - `vendor/gpui-0.2.2/src/scene.rs`: the `Scene` struct and `clear()` at line 40;
  - `vendor/gpui-0.2.2/src/window.rs`: `paint_ambient` next to `paint_glass` (line 2835), and `AmbientParams` next to `GlassStyle` (line 5199);
  - `vendor/gpui-0.2.2/src/platform/mac/metal_renderer.rs`: pipelines next to `glass_pipeline_state` (lines 113, 260, 296), and the draw at the start of `draw_primitives` (line 448);
  - `vendor/gpui-0.2.2/src/platform/mac/shaders.metal`: append.
- Test: the `#[cfg(test)]` module in `metal_renderer.rs` (the cache-key function only)

**Interfaces:**
- Produces:
  - `gpui::reduce_motion() -> bool`: reads `[[NSWorkspace sharedWorkspace] accessibilityDisplayShouldReduceMotion]`. It is cheap, so call it per tick.
  - `gpui::AmbientParams { pub time: f32, pub sun: f32, pub fail: f32 }`: `#[derive(Clone, Copy, Debug, PartialEq, Default)]`. `time` is in seconds; `sun` and `fail` are 0..1.
  - `Window::paint_ambient(&mut self, params: AmbientParams)`: sets `next_frame.scene.ambient = Some(..)`. Only the last call in a frame counts.
  - Metal: `float cafe_beam(float2 uv, float t, float sun)`, shared with Task 3. The uv convention is `uv = (p - 0.5*res) / res.y` with **y flipped** (`uv.y = -uv.y`), because Metal's `position` is y-down and the mockup's `gl_FragCoord` is y-up.

- [ ] **Step 1: Write the failing test** for the cache rule: `fn ambient_key(size: Size<DevicePixels>, p: &AmbientParams) -> (i32, i32, [u32; 3])`. It is equal for equal inputs and different when the size or any parameter differs.

```rust
#[test]
fn ambient_key_changes_with_size_and_params() {
    let p = AmbientParams { time: 1.0, sun: 0.0, fail: 1.0 };
    let s = size(DevicePixels(800), DevicePixels(600));
    assert_eq!(ambient_key(s, &p), ambient_key(s, &p));
    assert_ne!(ambient_key(s, &p), ambient_key(size(DevicePixels(801), DevicePixels(600)), &p));
    assert_ne!(ambient_key(s, &p), ambient_key(s, &AmbientParams { time: 1.0 + 1.0 / 30.0, ..p }));
}
```

- [ ] **Step 2: Run `cargo test -p gpui ambient_key`.** Expected: FAIL (not defined).
- [ ] **Step 3: Implement the Rust side.**
  - `Scene.ambient: Option<AmbientParams>`, cleared in `clear()`.
  - The renderer holds `ambient_pipeline_state` (fragment `ambient_fragment`, which writes the low-resolution texture; no blending) and `ambient_composite_pipeline_state` (fragment `ambient_composite_fragment`, which samples it linearly into the drawable).
  - It also holds `ambient_texture: Option<metal::Texture>`, sized `ceil(w/2) × ceil(h/2)`, `BGRA8Unorm`, `RenderTarget | ShaderRead`, and `ambient_key: Option<(i32, i32, [u32; 3])>`.
  - At the start of `draw_primitives`, when `scene.ambient` is `Some`:
    - if the key changed, run a render pass into the texture;
    - then draw one full-viewport composite quad into the drawable, before any batch.
  - `ambient_key` uses `f32::to_bits` on the parameters and includes the drawable size.
- [ ] **Step 4: Port the scene to Metal.**
  - Port `h21`, `h22`, `noise`, `fbm`, `disc`, `street`, `beam` (as `cafe_beam`, scaled by `sun`), `back` and the sparkles from the reference lines. Name them with a `cafe_` prefix so they don't clash with `neon_*`.
  - The red sign is static light `i == 0`, as in the mockup.
  - Pass `sun` and `fail` through the uniform. `blur` is 0 for the scene itself.
  - The output ends with `1 - exp(-c * 1.15)`.
  - `accessibility.rs` uses the `objc` and `cocoa` crates the fork already depends on.
- [ ] **Step 5: Run `cargo test -p gpui ambient_key && cargo build -p symbiote-app`.** Expected: the test passes, and the build compiles `shaders.metal` with no errors.
- [ ] **Step 6: Commit:** `git commit -m "Fork: ambient pass (café scene at quarter resolution, cached per time step) and reduce_motion()"`

---

### Task 3: Fork: glass edge, cap and sunlit edge

**Files:**
- Modify:
  - `vendor/gpui-0.2.2/src/window.rs`: `GlassStyle` (line 5199), its `Default`, and `paint_glass` (line 2835);
  - `vendor/gpui-0.2.2/src/scene.rs`: the `Glass` struct (line 556);
  - `vendor/gpui-0.2.2/src/platform/mac/shaders.metal`: the `Glass` struct mirror and `glass_fragment` (line 1291).

**Interfaces:**
- Consumes: `cafe_beam` (Task 2).
- Produces: new `GlassStyle` fields, each off by default:
  - `edge: f32`, 0..1: the hard cut face and hairline;
  - `cap: f32`: the luminance soft cap, 0 = off;
  - `sun: f32`, 0..1;
  - `time: f32`.

  These are mirrored in `scene::Glass` and the Metal `Glass` struct, in the same order, as `repr(C)`. Append them after `opacity`.

- [ ] **Step 1: Write the failing test** in `window.rs` tests:

```rust
#[test]
fn glass_style_new_fields_default_off() {
    let g = GlassStyle::default();
    assert_eq!((g.edge, g.cap, g.sun), (0.0, 0.0, 0.0));
}
```

- [ ] **Step 2: Run `cargo test -p gpui glass_style_new_fields`.** Expected: FAIL (no field).
- [ ] **Step 3: Implement the shader**, using the reference lines 379–412. All three effects are skipped when their parameter is 0.
  - **Cap.** After `frosted(...)` and before the tint, when `cap > 0`:
    ```
    L = dot(rgb, (.2126, .7152, .0722))
    rgb *= cap * (1 - exp(-L / cap)) / max(L, 1e-4)
    ```
  - **Edge**, when `edge > 0`:
    - a cut face 2 device px wide;
    - lit toward `normalize(-.55, -.85)` in y-down space: +0.07 on the face;
    - shade on the far side: ×(1 − 0.2);
    - a 1 px hairline: +0.12 × (0.35 + 0.65·lit).
  - **Sunlit edge**, when `sun > 0`:
    ```
    rgb += float3(1, .62, .3) * cafe_beam(uv, time, sun) * (face*.35 + hairline*.5) * edge
    ```
- [ ] **Step 4: Run `cargo test -p gpui && cargo build -p symbiote-app`.** Expected: PASS, and the build succeeds. Because every default is off, See-through pixels are unchanged.
- [ ] **Step 5: Commit:** `git commit -m "Fork: glass cut-face edge, luminance cap and sunlit edge (all off by default)"`

---

### Task 4: Fork: neon tube mode

**Files:**
- Modify:
  - `vendor/gpui-0.2.2/src/window.rs`: `TextGlow` (line 5182) and `paint_glyph_glow` (line 3037);
  - `vendor/gpui-0.2.2/src/scene.rs`: `GlyphGlow` (line 528);
  - `shaders.metal`: `glyph_glow_fragment` (line 1412).

**Interfaces:**
- Produces: `TextGlow.tube: f32`, where 0 is today's look, and the matching `GlyphGlow.tube`, appended last.

- [ ] **Step 1: Implement.** When `tube > 0`, blend toward the reference line 385:
  ```
  core = smoothstep(.62, .95, small_blur)
  body = sharp*.55 + smoothstep(.12, .55, small_blur)*.5
  light = color*body + mix(color, 1, .82)*core*1.25 + color*halo*.5
  ```
  - `small_blur` is a single ring at 0.3·sigma, from the existing tap loop.
  - The flicker multiplies the result exactly as it does today.
- [ ] **Step 2: Run `cargo build -p symbiote-app`.** Expected: success. `TextGlow` literals in the app need `tube: 0.0` until Task 6, so add it at `effects.rs:66` now.
- [ ] **Step 3: Commit:** `git commit -m "Fork: neon tube mode for glyph glow (white-hot core, body, spill)"`

---

### Task 5: App: the ambient state and its clock

**Files:**
- Create: `crates/app/src/ambient.rs`
- Modify: `crates/app/src/main.rs`: module list, `Root` (line 38) and `Root::render` (line 169)
- Test: `crates/app/src/ambient.rs` `#[cfg(test)]`

**Interfaces:**
- Consumes:
  - `gpui::{AmbientParams, reduce_motion}` (Task 2);
  - `Look` (Task 1);
  - the shown workspace's probe status. Add `WorkspaceView::probe_status(&self) -> &str`, returning `self.s.tasks` `probe_status` or `""`.
  - `WorkspaceView::look(&self) -> Look`, from `self.s.config.ui.look`.
- Produces:
  - `pub struct Light { pub time: f32, pub sun: f32, pub fail: f32 }`, a gpui `Global`, set by `Root` every render. Task 6 reads it at paint time.
  - `pub fn sun_target(status: &str, was_on: bool) -> bool`.
  - `pub fn approach(current: f32, target: f32, dt: f32, secs: f32) -> f32`: linear, clamped to 0..1.
  - `pub fn tick_period(reduce: bool, active: bool) -> Option<Duration>`:
    - `None` when `reduce` (no ticking);
    - 33 ms when active;
    - 100 ms when inactive.
  - `pub fn quantize(t: f32, hz: f32) -> f32`: `floor(t*hz)/hz`.
  - `pub fn look_switch(prev: Option<Look>, now: Look) -> Option<WindowBackgroundAppearance>`: `None` when unchanged; `Opaque` for Café and `Blurred` for See-through.
  - `pub struct Ambient { /* sun, fail, sun_on, last, reduce, rate */ }` with:
    - `pub fn new(now: Instant) -> Self`;
    - `pub fn step(&mut self, status: &str, now: Instant, reduce: bool) -> Light`.

    Under `reduce`, the time is 42.0 and the ramps jump. Otherwise the time is quantized to 30 Hz.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn sun_follows_status() {
    assert!(sun_target("green", false));
    assert!(sun_target("running", true) && !sun_target("running", false));
    for s in ["red", "verifying", ""] { assert!(!sun_target(s, true), "{s}"); }
}
#[test]
fn ramps_and_pacing() {
    assert_eq!(approach(0.0, 1.0, 1.25, 2.5), 0.5);
    assert_eq!(approach(0.9, 1.0, 9.0, 2.5), 1.0);
    assert_eq!(tick_period(true, true), None);
    assert_eq!(tick_period(false, true), Some(Duration::from_millis(33)));
    assert_eq!(tick_period(false, false), Some(Duration::from_millis(100)));
    assert_eq!(quantize(1.05, 30.0), 31.0 / 30.0);
}
#[test]
fn reduce_motion_freezes_and_jumps() {
    let t0 = Instant::now();
    let mut a = Ambient::new(t0);
    let l = a.step("green", t0 + Duration::from_millis(10), true);
    assert_eq!((l.time, l.sun, l.fail), (42.0, 1.0, 0.0));
    let l = a.step("red", t0 + Duration::from_millis(20), true);
    assert_eq!((l.sun, l.fail), (0.0, 1.0));
}
#[test]
fn look_switch_only_on_change() {
    assert_eq!(look_switch(Some(Look::Cafe), Look::Cafe), None);
    assert_eq!(look_switch(None, Look::Cafe), Some(WindowBackgroundAppearance::Opaque));
    assert_eq!(look_switch(Some(Look::Cafe), Look::SeeThrough), Some(WindowBackgroundAppearance::Blurred));
}
```

- [ ] **Step 2: Run `cargo test -p symbiote-app ambient`.** Expected: FAIL (module missing).
- [ ] **Step 3: Implement `ambient.rs`.**
- [ ] **Step 4: Wire it into `Root`.** `Root` gains `ambient: Ambient`, `look: Option<Look>` and `ticker: Option<(Duration, Task<()>)>`. In `render`:
  1. Read `look = workspace.look()`. If `look_switch` returns an appearance, call `window.set_background_appearance(..)` and log `look_changed`.
  2. If the look is Café:
     - `let light = ambient.step(status, now, gpui::reduce_motion())`;
     - `cx.set_global(light)`;
     - make the root div's first child a full-size `canvas` that calls `window.paint_ambient(AmbientParams { time, sun, fail })`.
  3. Compute `tick_period(reduce, window.is_window_active())`.
     - When it differs from the running ticker's period, replace the ticker with a `cx.spawn` timer loop that `notify`s, following the `SIZZLE_TICK` pattern at `workspace.rs:1527`.
     - Log `ambient_rate_changed` {hz}. Log `reduce_motion_changed` when `reduce` flips, and `ambient_started` once.
  4. No frames while hidden: GPUI stops the display link when the window is occluded or minimised (`platform/mac/window.rs:1878`), so notifies draw nothing then.
     - `// ponytail: the 10 Hz timer still wakes while minimised; gate it on occlusion if it ever shows in Activity Monitor.`
- [ ] **Step 5: Run `cargo test -p symbiote-app && cargo build -p symbiote-app`.** Expected: PASS.
- [ ] **Step 6: Commit:** `git commit -m "Ambient: café scene behind the app, sun after a pass, sign buzzing while failing, Reduce Motion"`

---

### Task 6: App: section glass, lift, inset and the neon tube

**Files:**
- Modify: `crates/app/src/effects.rs`
- Test: `crates/app/src/effects.rs` `#[cfg(test)]`

**Interfaces:**
- Consumes: `ambient::Light` (Task 5), the new `GlassStyle` fields (Task 3), `TextGlow.tube` (Task 4).
- Produces:
  - `pub enum GlassKind { Clear, Frost, Smoky, Veil }`.
  - `pub fn kind_style(kind: GlassKind, light: Light) -> GlassStyle`:
    - always `edge` 1.0 (0 for Veil), `cap` 0.12, and `sun` and `time` from `light`;
    - blur and tint per kind: Clear 12 px with `PANEL` at 0.35; Frost 22 px at 0.62; Smoky 16 px with `terminal::BG` at 0.80; Veil 14 px with black at 0.38.
  - `pub fn section(kind: GlassKind, radius: Pixels) -> Div`: like `glass()`, but reads `cx.global::<Light>()` at paint time, falling back to `Light::default()` if it is unset, plus a neutral drop shadow (`0 6px 18px rgba(0,0,0,.45)`).
  - `pub fn lift(d: Div) -> Div`: a short shadow (`0 1px 3px rgba(0,0,0,.4)`) and a top hairline of white at 6%.
  - `pub fn inset(d: Div) -> Div`: a black fill at 28%, a black top border at 40% (1 px) and a white bottom border at 5% (1 px). No shadow.
  - `pub const GUTTER: f32 = 12.0;`
  - `neon_text(text, color, alarm, tube: bool)`:
    - when `tube`, the plain letters are drawn at `rgba_of(color, 0.30)` and the glow gets `tube: 1.0`;
    - when `alarm` and Reduce Motion is on, the flicker is 0.

- [ ] **Step 1: Write the failing test:**

```rust
#[test]
fn kinds_cap_and_edge() {
    let l = crate::ambient::Light { time: 3.0, sun: 0.5, fail: 0.0 };
    for k in [GlassKind::Clear, GlassKind::Frost, GlassKind::Smoky] {
        let g = kind_style(k, l);
        assert_eq!((g.cap, g.edge, g.sun, g.time), (0.12, 1.0, 0.5, 3.0));
        assert_eq!((g.bevel, g.refraction, g.dispersion), (px(0.0), px(0.0), 0.0));
    }
    assert_eq!(kind_style(GlassKind::Veil, l).edge, 0.0);
}
```

- [ ] **Step 2: Run `cargo test -p symbiote-app kinds_cap`.** Expected: FAIL.
- [ ] **Step 3: Implement.** Update the one existing `neon_text` caller (`workspace.rs:1140`) to pass `tube = look == Look::Cafe`.
- [ ] **Step 4: Run `cargo test -p symbiote-app`.** Expected: PASS.
- [ ] **Step 5: Commit:** `git commit -m "Effects: section glass kinds, lift, inset, neon tube"`

---

### Task 7: App: floating layout (Café only)

**Files:**
- Modify:
  - `crates/app/src/main.rs`: `Root::render` (lines 169–206);
  - `crates/app/src/workspace.rs`: `render` (line 1518), `band` (line 1128), `focus_region` (line 891), `glossary_strip` (line 1441), `drawer` (line 1337), `header` (line 606), `action` (line 552);
  - `crates/app/src/terminal.rs`: the background at line 557.
- Test: the opt-in visual check below. Default tests must still pass.

**Interfaces:**
- Consumes: `section`, `lift`, `inset`, `GUTTER`, `GlassKind` (Task 6), and `WorkspaceView::look()` (Task 5).
- Produces: nothing new. In See-through, every function returns exactly today's tree (branch on `look`).

- [ ] **Step 1: Build the Café layout in `Root::render`.**
  - Padding of `GUTTER` around the window, below the titlebar, and `GUTTER` gaps between slabs.
  - **Left column:** the terminal slab (`section(Smoky, 4px)`, terminal background transparent), then a gap, then the drawer slab (`section(Clear, 4px)`). The map card still floats over the terminal.
  - **Right:** the pane at `PANE_W`, with no `border_l` and no background. It is a vertical stack of slabs with `GUTTER` gaps:
    1. header: `section(Clear)`;
    2. connection notice, if any: inside the header slab;
    3. band: `section(Clear)` with today's `band_colors` tint at `BAND_TINT`, drawn over the glass;
    4. middle (scroll): `section(Clear)`, `flex_1`;
    5. glossary strip: `section(Clear)`;
    6. focus region: `section(Clear)`, whose text field uses `inset`.
  - **Buttons and chips:** `action()` and the glossary chips use `lift`.
  - **Modals** (`workspace.rs:774`, `805`; `map_card.rs:479`): the card uses `kind_style(Frost, light)` and the scrim uses `kind_style(Veil, light)` instead of `modal_glass` and `scrim_glass`. Keep each one's `fade`, which goes into `opacity` for the card and scales blur and tint for the scrim, as today.
- [ ] **Step 2: Run `cargo test -p symbiote-app && cargo build -p symbiote-app`.** Expected: PASS. The text snapshots under `crates/app/tests/snapshots` are unchanged, because they snapshot view models, not layout.
- [ ] **Step 3: Check the smallest window** (Review Focus 3). Launch with the `run` skill in its own window, never typing into the operator's terminal.
  - Resize to `app_menu::min_size()` and confirm:
    - no slab overlaps;
    - the terminal still shows its prompt;
    - `overflow_probe` reports no overflow in the log.
  - If anything overlaps, raise `min_size` by `3 * GUTTER` in width and height.
- [ ] **Step 4: Check the live look switch** (Review Focus 1). With the app running, change `ui.look` in the config file to `"see_through"` and back.
  - Confirm the layout and background swap within a few seconds.
  - Confirm `look_changed` is logged.
  - Confirm the terminal's columns follow, by running `tput cols` before and after.
- [ ] **Step 5: Visual check with the operator.** Screenshot Café and See-through side by side against the mockup, and show the operator. Their verdict gates the commit.
- [ ] **Step 6: Commit:** `git commit -m "Café layout: floating section slabs with the scene in the gutters"`

---

### Task 8: Settings: choose the look

**Files:**
- Modify: `crates/app/src/workspace.rs`: `Section` (line 210), `SECTIONS` (line 217) and `settings_section` (line 621)
- Modify: `docs/USER-GUIDE.md`: one paragraph under the settings section

**Interfaces:**
- Consumes: `config::set_look` (Task 1).

- [ ] **Step 1: Implement.**
  - Add `Section::Appearance`, labelled "Appearance", between General and Assistant.
  - Its body has two clickable rows, styled like the feature rows at lines 644–660 but with a radio dot instead of `switch`:
    - "Café window": "A street at dusk behind glass. The default."
    - "See-through": "Your desktop, blurred, behind the panes."
  - Clicking a row calls `set_look`. It logs `config_look_set` {look, ok} and sets `settings_error` on failure, the same pattern as the feature flags.
  - Add the footnote "Saved to the config file; applies within a few seconds."
  - The modal is fixed-size, so check that this section fits without scrolling.
- [ ] **Step 2: Run `cargo test -p symbiote-app && cargo build -p symbiote-app`.** Expected: PASS.
- [ ] **Step 3: Check in the running app.** Open Settings → Appearance, click See-through and then Café window. Confirm both apply within a few seconds.
- [ ] **Step 4: Commit:** `git commit -m "Settings: Appearance (Café window | See-through)"`
