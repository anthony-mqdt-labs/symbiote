//! The café and holiday scenes' state and clock: the sun after a pass, the sign buzzing while failing, how
//! often the scene redraws, and Reduce Motion. The scene itself is drawn by the GPUI fork
//! (`Window::paint_ambient`); glass reads `Light` so its sunlit edges line up with the beam.

use gpui::WindowBackgroundAppearance;
use std::time::{Duration, Instant};
use symbiote_core::model::Look;

/// What the scene and the glass on it need this frame. A gpui global, set by `Root` each render.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    pub time: f32,
    pub sun: f32,
    pub fail: f32,
}

impl gpui::Global for Light {}

/// The look on screen, a gpui global set by `Root` each render so any view can branch on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurrentLook(pub Look);

impl gpui::Global for CurrentLook {}

/// The sun fades in over this many seconds after a pass, and out as fast.
const SUN_FADE: f32 = 2.5;
/// The sign settles back to steady this fast once tests stop failing (and starts buzzing as fast).
const FAIL_FADE: f32 = 0.6;
/// Scene clock under Reduce Motion: one fixed, pleasant frame.
const FROZEN_TIME: f32 = 42.0;
/// Scene redraws per second while the window is focused.
const SCENE_HZ: f32 = 30.0;

/// Is the sun out? It follows the probe status the app shows: out while passing, unchanged
/// while a run is in flight, otherwise in.
pub fn sun_target(status: &str, was_on: bool) -> bool {
    match status {
        "green" => true,
        "running" => was_on,
        _ => false,
    }
}

/// Move `current` toward `target` at a full 0..1 sweep per `secs`, clamped to 0..1.
pub fn approach(current: f32, target: f32, dt: f32, secs: f32) -> f32 {
    let step = dt / secs;
    let next = if target > current { (current + step).min(target) } else { (current - step).max(target) };
    next.clamp(0.0, 1.0)
}

/// How often the scene redraws: never under Reduce Motion (it holds one frame), 30/s while the
/// window is focused, 10/s while it isn't.
pub fn tick_period(reduce: bool, active: bool) -> Option<Duration> {
    match (reduce, active) {
        (true, _) => None,
        (false, true) => Some(Duration::from_millis(33)),
        (false, false) => Some(Duration::from_millis(100)),
    }
}

/// `t` rounded down to a whole step at `hz`, so redraws within one step reuse the scene.
pub fn quantize(t: f32, hz: f32) -> f32 {
    (t * hz).floor() / hz
}

/// The window background for a look, when the look changed: the scenes are opaque; the
/// see-through look shows the blurred desktop.
pub fn look_switch(prev: Option<Look>, now: Look) -> Option<WindowBackgroundAppearance> {
    (prev != Some(now)).then_some(match now {
        Look::Cafe | Look::Holiday => WindowBackgroundAppearance::Opaque,
        Look::SeeThrough => WindowBackgroundAppearance::Blurred,
    })
}

pub struct Ambient {
    start: Instant,
    last: Instant,
    sun_on: bool,
    sun: f32,
    fail: f32,
}

impl Ambient {
    pub fn new(now: Instant) -> Self {
        Self { start: now, last: now, sun_on: false, sun: 0.0, fail: 0.0 }
    }

    /// This frame's light for the shown probe `status`. Under `reduce` the clock stops and the
    /// sun and sign switch at once.
    pub fn step(&mut self, status: &str, now: Instant, reduce: bool) -> Light {
        let dt = now.saturating_duration_since(self.last).as_secs_f32();
        self.last = now;
        self.sun_on = sun_target(status, self.sun_on);
        let (sun, fail) = (if self.sun_on { 1.0 } else { 0.0 }, if status == "red" { 1.0 } else { 0.0 });
        if reduce {
            (self.sun, self.fail) = (sun, fail);
            return Light { time: FROZEN_TIME, sun, fail };
        }
        self.sun = approach(self.sun, sun, dt, SUN_FADE);
        self.fail = approach(self.fail, fail, dt, FAIL_FADE);
        let time = quantize(now.saturating_duration_since(self.start).as_secs_f32(), SCENE_HZ);
        Light { time, sun: self.sun, fail: self.fail }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_follows_status() {
        assert!(sun_target("green", false));
        assert!(sun_target("running", true) && !sun_target("running", false));
        for s in ["red", "verifying", ""] {
            assert!(!sun_target(s, true), "{s}");
        }
    }

    #[test]
    fn ramps_and_pacing() {
        assert_eq!(approach(0.0, 1.0, 1.25, 2.5), 0.5);
        assert_eq!(approach(0.9, 1.0, 9.0, 2.5), 1.0);
        assert_eq!(approach(1.0, 0.0, 0.3, 0.6), 0.5);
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
    fn sun_fades_in_over_its_time_and_running_keeps_it() {
        let t0 = Instant::now();
        let mut a = Ambient::new(t0);
        a.step("green", t0, false);
        let half = a.step("green", t0 + Duration::from_millis(1250), false);
        assert!((half.sun - 0.5).abs() < 0.02, "{}", half.sun);
        a.step("green", t0 + Duration::from_secs(4), false);
        let kept = a.step("running", t0 + Duration::from_secs(5), false);
        assert_eq!(kept.sun, 1.0);
        assert_eq!(kept.time, quantize(5.0, 30.0));
    }

    #[test]
    fn look_switch_only_on_change() {
        assert_eq!(look_switch(Some(Look::Cafe), Look::Cafe), None);
        assert_eq!(look_switch(None, Look::Cafe), Some(WindowBackgroundAppearance::Opaque));
        assert_eq!(look_switch(Some(Look::SeeThrough), Look::Holiday), Some(WindowBackgroundAppearance::Opaque));
        assert_eq!(look_switch(Some(Look::Cafe), Look::SeeThrough), Some(WindowBackgroundAppearance::Blurred));
    }
}
