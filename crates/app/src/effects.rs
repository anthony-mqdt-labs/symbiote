//! Glass, painted by the vendored GPUI fork (`Window::paint_glass`). `glass` is an absolutely
//! positioned `canvas` that fills its parent: put it as the parent's FIRST child (it must paint
//! before the content on it).

use gpui::{canvas, div, prelude::*, px, Corners, Div, GlassStyle, Hsla, Pixels, Window};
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
    GlassStyle { blur: px(22.0), tint: rgba_of(tint, 0.62), bevel: px(0.0), refraction: px(0.0), dispersion: 0.0, rim: 0.0, opacity: fade }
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
