//! Glass and neon text, painted by the vendored GPUI fork (`Window::paint_glass`,
//! `Window::paint_glyph_glow`). `glass` is an absolutely positioned `canvas` that fills its
//! parent: put it as the parent's FIRST child (it must paint before the content on it).

use gpui::{canvas, div, point, prelude::*, px, Corners, Div, GlassStyle, Hsla, Pixels, TextGlow, TextRun, Window};
use std::time::Instant;

/// Window transparency: how much of the desktop's blur shows through each surface (alpha of
/// the fill). The terminal stays denser than the pane: its text is the learner's work.
pub const TERMINAL_ALPHA: f32 = 0.82;
pub const PANE_ALPHA: f32 = 0.70;

/// `rgb` with `alpha`: the existing palette, made translucent.
pub fn rgba_of(rgb: u32, alpha: f32) -> Hsla {
    Hsla::from(gpui::rgb(rgb)).opacity(alpha)
}

/// A layer that fills its parent.
fn layer(paint: impl FnOnce(gpui::Bounds<Pixels>, &mut Window) + 'static) -> Div {
    div().absolute().top_0().left_0().size_full().child(canvas(|_, _, _| {}, move |bounds, _, window, _| paint(bounds, window)).size_full())
}

pub fn glass(radius: Pixels, style: GlassStyle) -> Div {
    layer(move |b, w| w.paint_glass(b, Corners::all(radius), style))
}

/// Modal card glass: deep frost, hard-edged: no bevel, refraction or rim light (operator 2026-12-08: no fake 3D).
pub fn modal_glass(tint: u32, fade: f32) -> GlassStyle {
    GlassStyle { blur: px(22.0), tint: rgba_of(tint, 0.62), bevel: px(0.0), refraction: px(0.0), dispersion: 0.0, rim: 0.0, opacity: fade, ..GlassStyle::default() }
}

/// The scrim under a modal: the whole window frosted and dimmed, ramping in with `fade` (0..1).
pub fn scrim_glass(fade: f32) -> GlassStyle {
    GlassStyle { blur: px(14.0 * fade), tint: Hsla::black().opacity(0.38 * fade), bevel: px(0.0), refraction: px(0.0), dispersion: 0.0, rim: 0.0, opacity: 1.0, ..GlassStyle::default() }
}

/// Gap between floating sections, and around the window edge, in the café look.
pub const GUTTER: f32 = 12.0;

/// The café look's glass: tint and density presets for flat, hard-edged slabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlassKind {
    /// Most sections.
    Clear,
    /// Modal cards.
    Frost,
    /// The terminal: densest, it holds the learner's work.
    Smoky,
    /// The scrim under a modal: frosts and dims the whole app; no edge.
    Veil,
}

/// A café slab: no bevel or refraction, the backdrop's brightness capped at 0.12 so text reads,
/// a hard lit edge that catches the sunbeam (`light`) where it crosses.
pub fn kind_style(kind: GlassKind, light: crate::ambient::Light) -> GlassStyle {
    let (blur, tint, edge) = match kind {
        // A hint of cool colour over the capped street, as the mockup's glass (street x ~0.85 +
        // 0.012): the cap keeps text legible, the tint must not cover what shows through.
        GlassKind::Clear => (12.0, rgba_of(0x181c20, 0.12), 1.0),
        GlassKind::Frost => (22.0, rgba_of(0x1c1d21, 0.30), 1.0),
        GlassKind::Smoky => (16.0, rgba_of(crate::terminal::BG, 0.15), 1.0),
        GlassKind::Veil => (14.0, Hsla::black().opacity(0.38), 0.0),
    };
    GlassStyle { blur: px(blur), tint, bevel: px(0.0), refraction: px(0.0), dispersion: 0.0, rim: 0.0, opacity: 1.0, edge, cap: 0.12, sun: light.sun, time: light.time, shadow: 0.0 }
}

/// Is a look with a scene on screen (café or holiday), so the app floats as glass slabs over it?
/// (`Root` sets the look each render.)
pub fn is_cafe(cx: &gpui::App) -> bool {
    cx.try_global::<crate::ambient::CurrentLook>().is_none_or(|l| l.0.has_scene())
}

/// Café glass of `kind` filling its parent (put it FIRST, as `glass`), faded in by `fade`
/// (0..1): the veil's frost and dimming grow with it, the others fade as a whole. Reads the café
/// light when it paints, so the sunlit edge follows the beam.
pub fn kind_glass(kind: GlassKind, radius: Pixels, fade: f32) -> Div {
    glass_layer(kind, radius, fade, kind_style)
}

/// A section slab's glass: its kind, plus a drop shadow cast outside the slab only.
pub fn section_style(kind: GlassKind, light: crate::ambient::Light) -> GlassStyle {
    GlassStyle { shadow: 0.45, ..kind_style(kind, light) }
}

fn glass_layer(kind: GlassKind, radius: Pixels, fade: f32, style_of: fn(GlassKind, crate::ambient::Light) -> GlassStyle) -> Div {
    let paint = move |b, _: (), w: &mut Window, cx: &mut gpui::App| {
        let mut light = cx.try_global::<crate::ambient::Light>().copied().unwrap_or_default();
        if cx.try_global::<crate::ambient::CurrentLook>().is_some_and(|l| l.0 == symbiote_core::model::Look::Holiday) {
            light.sun = 0.0; // the sunbeam is the café's; here a pass thaws the frost instead
        }
        let mut style = style_of(kind, light);
        if kind == GlassKind::Veil {
            style.blur *= fade;
            style.tint = style.tint.opacity(fade);
        } else {
            style.opacity = fade;
        }
        w.paint_glass(b, Corners::all(radius), style);
    };
    div().absolute().top_0().left_0().size_full().child(canvas(|_, _, _| {}, paint).size_full())
}

/// A café section's glass and its drop shadow (drawn by the glass, outside the slab only, so
/// the slab itself isn't darkened): put it as the section's FIRST child.
pub fn section(kind: GlassKind, radius: Pixels) -> Div {
    glass_layer(kind, radius, 1.0, section_style)
}

/// A small element on a section (button, chip, tab): no bevel, just a little lift.
pub fn lift<E: Styled>(d: E) -> E {
    d.shadow(vec![gpui::BoxShadow { color: Hsla::black().opacity(0.4), offset: point(px(0.0), px(1.0)), blur_radius: px(3.0), spread_radius: px(0.0) }])
        .border_t_1()
        .border_color(Hsla::white().opacity(0.06))
}

/// A field set into its section: darker, shaded under its top edge. (The spec's faint lit lower
/// lip is left out: a div's border has one colour for every side.)
pub fn inset<E: Styled>(d: E) -> E {
    d.bg(Hsla::black().opacity(0.28)).border_t_1().border_color(Hsla::black().opacity(0.40))
}

/// (0..1 over `secs` since `from`, eased out; still running?). Stop requesting frames when not.
pub fn ramp(from: Instant, secs: f32) -> (f32, bool) {
    let t = (from.elapsed().as_secs_f32() / secs).min(1.0);
    (1.0 - (1.0 - t).powi(3), t < 1.0)
}

/// Seconds since the first call: the clock the neon flicker runs on.
fn now() -> f32 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// A word lit like a neon sign: the letters in `color`, a little see-through, with a grainy glow
/// of their own shape around them. `alarm` makes it flicker (the caller redraws ~12/s then).
/// The glyphs are ordinary text (so it sizes and reads like any label); a canvas over them shapes
/// the same text with the inherited style and adds the light glyph by glyph.
pub fn neon_text(text: &'static str, color: u32, alarm: bool, tube: bool) -> Div {
    let lit = layer(move |b, w| {
        let style = w.text_style();
        let size = style.font_size.to_pixels(w.rem_size());
        let run = TextRun { len: text.len(), font: style.font(), color: style.color, background_color: None, underline: None, strikethrough: None };
        let line = w.text_system().shape_line(text.into(), size, &[run], None);
        let baseline = (style.line_height_in_pixels(w.rem_size()) - line.ascent - line.descent) / 2.0 + line.ascent;
        let flicker = if alarm && !gpui::reduce_motion() { 0.8 } else { 0.0 };
        let glow = TextGlow { color: gpui::rgb(color).into(), radius: px(5.0), intensity: if alarm { 1.15 } else { 0.9 }, flicker, time: now(), seed: 3.0, tube: if tube { 1.0 } else { 0.0 } };
        for r in &line.runs {
            for g in &r.glyphs {
                let _ = w.paint_glyph_glow(point(b.origin.x + g.position.x, b.origin.y + baseline), r.font_id, g.id, size, glow);
            }
        }
    });
    // As a tube, the light carries the word; the plain letters only keep its shape and size.
    div().relative().text_color(rgba_of(color, if tube { 0.30 } else { 0.86 })).child(text).child(lit)
}

#[cfg(test)]
mod tests {
    #[test]
    fn kinds_cap_and_edge() {
        use super::{kind_style, GlassKind};
        use gpui::px;
        let l = crate::ambient::Light { time: 3.0, sun: 0.5, fail: 0.0 };
        for k in [GlassKind::Clear, GlassKind::Frost, GlassKind::Smoky] {
            let g = kind_style(k, l);
            assert_eq!((g.cap, g.edge, g.sun, g.time), (0.12, 1.0, 0.5, 3.0));
            assert_eq!((g.bevel, g.refraction, g.dispersion, g.rim), (px(0.0), px(0.0), 0.0, 0.0));
        }
        assert_eq!(kind_style(GlassKind::Veil, l).edge, 0.0);
    }

    /// The mockup's glass lets the street through (capped, then scaled by ~0.85): a tint is a
    /// hint of colour, never a cover. Slabs stay under 0.2; a modal card may frost more.
    #[test]
    fn cafe_glass_tints_lightly_so_the_street_shows() {
        use super::{kind_style, GlassKind};
        let l = crate::ambient::Light::default();
        for k in [GlassKind::Clear, GlassKind::Smoky] {
            assert!(kind_style(k, l).tint.a <= 0.2, "{k:?} covers the street");
        }
        assert!(kind_style(GlassKind::Frost, l).tint.a <= 0.35);
    }

    #[test]
    fn sections_cast_their_shadow_outside_only_through_the_glass() {
        use super::{kind_style, section_style, GlassKind};
        let l = crate::ambient::Light::default();
        assert_eq!(kind_style(GlassKind::Frost, l).shadow, 0.0, "modal cards and the veil cast none");
        assert_eq!(section_style(GlassKind::Clear, l).shadow, 0.45);
        assert_eq!(gpui::GlassStyle::default().shadow, 0.0);
    }

    #[test]
    fn glass_style_new_fields_default_off() {
        let g = gpui::GlassStyle::default();
        assert_eq!((g.edge, g.cap, g.sun, g.time, g.shadow), (0.0, 0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn ramp_eases_from_zero_to_one_and_stops() {
        let start = std::time::Instant::now();
        let (v, running) = super::ramp(start, 10.0);
        assert!(v < 0.01 && running);
        let (v, running) = super::ramp(start - std::time::Duration::from_secs(20), 10.0);
        assert!((v - 1.0).abs() < 1e-6 && !running);
    }
}
