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
pub fn neon_text(text: &'static str, color: u32, alarm: bool) -> Div {
    let lit = layer(move |b, w| {
        let style = w.text_style();
        let size = style.font_size.to_pixels(w.rem_size());
        let run = TextRun { len: text.len(), font: style.font(), color: style.color, background_color: None, underline: None, strikethrough: None };
        let line = w.text_system().shape_line(text.into(), size, &[run], None);
        let baseline = (style.line_height_in_pixels(w.rem_size()) - line.ascent - line.descent) / 2.0 + line.ascent;
        let glow = TextGlow { color: gpui::rgb(color).into(), radius: px(5.0), intensity: if alarm { 1.15 } else { 0.9 }, flicker: if alarm { 0.8 } else { 0.0 }, time: now(), seed: 3.0, tube: 0.0 };
        for r in &line.runs {
            for g in &r.glyphs {
                let _ = w.paint_glyph_glow(point(b.origin.x + g.position.x, b.origin.y + baseline), r.font_id, g.id, size, glow);
            }
        }
    });
    div().relative().text_color(rgba_of(color, 0.86)).child(text).child(lit)
}

#[cfg(test)]
mod tests {
    #[test]
    fn glass_style_new_fields_default_off() {
        let g = gpui::GlassStyle::default();
        assert_eq!((g.edge, g.cap, g.sun, g.time), (0.0, 0.0, 0.0, 0.0));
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
