//! Glass and neon light, painted by the vendored GPUI fork (`Window::paint_glass`,
//! `Window::paint_glow`). Each helper is an absolutely positioned `canvas` that fills its parent:
//! put a glass layer as the parent's FIRST child (it must paint before the content on it) and a
//! glow as the LAST (light goes over the surface it sits on).

use gpui::{canvas, div, prelude::*, px, Corners, Div, GlassStyle, GlowStyle, Hsla, Pixels, Window};
use std::sync::OnceLock;
use std::time::Instant;

/// Window transparency: how much of the desktop's blur shows through each surface (alpha of
/// the fill). The terminal stays denser than the pane: its text is the learner's work.
pub const TERMINAL_ALPHA: f32 = 0.82;
pub const PANE_ALPHA: f32 = 0.70;

/// `rgb` with `alpha`: the existing palette, made translucent.
pub fn rgba_of(rgb: u32, alpha: f32) -> Hsla {
    Hsla::from(gpui::rgb(rgb)).opacity(alpha)
}

/// Seconds since the first call: the one clock every animated effect shares.
pub fn now() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// A layer that fills its parent (which must not be `overflow_hidden` if a glow's halo should
/// reach outside it).
fn layer(paint: impl FnOnce(gpui::Bounds<Pixels>, &mut Window) + 'static) -> Div {
    div().absolute().top_0().left_0().size_full().child(canvas(|_, _, _| {}, move |bounds, _, window, _| paint(bounds, window)).size_full())
}

pub fn glass(radius: Pixels, style: GlassStyle) -> Div {
    layer(move |b, w| w.paint_glass(b, Corners::all(radius), style))
}

pub fn glow(radius: Pixels, style: GlowStyle) -> Div {
    layer(move |b, w| w.paint_glow(b, Corners::all(radius), style))
}

/// Alert neon: a thin tube along the banner's edge. `alarm` sizzles (failing probe, daemon down);
/// otherwise a steady, softer light (passing).
pub fn neon(color: u32, alarm: bool, seed: f32) -> GlowStyle {
    GlowStyle {
        color: gpui::rgb(color).into(),
        thickness: px(1.5),
        radius: px(if alarm { 7.0 } else { 5.0 }),
        intensity: if alarm { 1.1 } else { 0.55 },
        flicker: if alarm { 0.85 } else { 0.0 },
        time: now(),
        seed,
    }
}

/// Banner glass, tinted: a flat pane with a thin refracting rim and a crisp top-left hairline.
pub fn tinted_glass(tint: Hsla) -> GlassStyle {
    GlassStyle { blur: px(6.0), tint, bevel: px(6.0), refraction: px(4.0), dispersion: 0.4, rim: 0.5, opacity: 1.0 }
}

/// Modal card glass: deep frost, a wide lens rim that visibly bends the app behind it.
pub fn modal_glass(tint: u32, fade: f32) -> GlassStyle {
    GlassStyle { blur: px(22.0), tint: rgba_of(tint, 0.62), bevel: px(18.0), refraction: px(16.0), dispersion: 0.5, rim: 0.75, opacity: fade }
}

/// The scrim under a modal: the whole window frosted and dimmed, ramping in with `fade` (0..1).
pub fn scrim_glass(fade: f32) -> GlassStyle {
    GlassStyle { blur: px(14.0 * fade), tint: Hsla::black().opacity(0.38 * fade), bevel: px(0.0), refraction: px(0.0), dispersion: 0.0, rim: 0.0, opacity: 1.0 }
}

/// (0..1 over `secs` since `from`, eased out; still running?). Stop requesting frames when not.
pub fn ramp(from: Instant, secs: f32) -> (f32, bool) {
    let t = (from.elapsed().as_secs_f32() / secs).min(1.0);
    (1.0 - (1.0 - t).powi(3), t < 1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ramp_eases_from_zero_to_one_and_stops() {
        let start = std::time::Instant::now();
        let (v, running) = super::ramp(start, 10.0);
        assert!(v < 0.01 && running);
        let (v, running) = super::ramp(start - std::time::Duration::from_secs(20), 10.0);
        assert!((v - 1.0).abs() < 1e-6 && !running);
    }
}
