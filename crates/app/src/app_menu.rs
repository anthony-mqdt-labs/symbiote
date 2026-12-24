//! macOS conventions: the menu bar, its shortcuts, and the remembered window frame.
//!
//! Key bindings match before any element's key handler, so a binding steals its key from the
//! terminal. Copy/Paste/Clear are therefore bound only in the "Terminal" key context (the
//! terminal handles them as actions), and Esc only in "Modal" (vim keeps Esc everywhere else).

use gpui::{actions, point, px, size, App, Bounds, KeyBinding, Menu, MenuItem, OsAction, Pixels};
use serde_json::json;
use std::path::PathBuf;
use symbiote_core::util::log;

actions!(
    symbiote,
    [
        About,
        OpenSettings,
        ChooseTrack,
        OpenCourses,
        OpenCapstone,
        OpenChallenges,
        SearchReference,
        Hide,
        HideOthers,
        ShowAll,
        Quit,
        Copy,
        Paste,
        ClearTerminal,
        ToggleDrawer,
        ToggleFullScreen,
        Minimize,
        Zoom,
        CloseWindow,
        CloseModal,
        OpenGuide,
        MapFit,
        MapZoomIn,
        MapZoomOut,
        MapUnfocus,
    ]
);

pub fn install(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-j", ToggleDrawer, None),
        KeyBinding::new("cmd-/", SearchReference, None),
        KeyBinding::new("cmd-c", Copy, Some("Terminal")),
        KeyBinding::new("cmd-v", Paste, Some("Terminal")),
        KeyBinding::new("cmd-k", ClearTerminal, Some("Terminal")),
        KeyBinding::new("escape", CloseModal, Some("Modal")),
        // Only while the map card has keyboard focus (after a click on it).
        KeyBinding::new("cmd-0", MapFit, Some("MapCard")),
        KeyBinding::new("cmd-=", MapZoomIn, Some("MapCard")),
        KeyBinding::new("cmd--", MapZoomOut, Some("MapCard")),
        KeyBinding::new("escape", MapUnfocus, Some("MapCard")),
    ]);
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus(vec![
        Menu {
            name: "Symbiote".into(),
            items: vec![
                MenuItem::action("About Symbiote", About),
                MenuItem::separator(),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Hide Symbiote", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::action("Show All", ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit Symbiote", Quit),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::separator(),
                MenuItem::action("Clear Terminal", ClearTerminal),
            ],
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Choose Track…", ChooseTrack),
                MenuItem::action("Courses…", OpenCourses),
                MenuItem::action("Capstone…", OpenCapstone),
                MenuItem::action("Challenges…", OpenChallenges),
                MenuItem::action("Search Reference", SearchReference),
                MenuItem::action("Toggle Drawer", ToggleDrawer),
                MenuItem::separator(),
                // Enabled while the map card has the keyboard (after a click on it).
                MenuItem::action("Fit Map", MapFit),
                MenuItem::action("Zoom Map In", MapZoomIn),
                MenuItem::action("Zoom Map Out", MapZoomOut),
                MenuItem::separator(),
                MenuItem::action("Enter Full Screen", ToggleFullScreen),
            ],
        },
        Menu {
            name: "Window".into(),
            items: vec![MenuItem::action("Minimize", Minimize), MenuItem::action("Zoom", Zoom), MenuItem::separator(), MenuItem::action("Close", CloseWindow)],
        },
        Menu { name: "Help".into(), items: vec![MenuItem::action("Symbiote Guide", OpenGuide)] },
    ]);
}

/// Smallest window: the pane plus a usable terminal (~70 columns), and room for the drawer.
pub fn min_size() -> gpui::Size<Pixels> {
    size(px(1120.0), px(640.0))
}

/// One frame for the whole app (not per project): `~/Library/Application Support/Symbiote/window.json`.
/// A file in the app's support folder (per app, not per project).
pub fn support_path(name: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/Symbiote").join(name))
}

fn frame_path() -> Option<PathBuf> {
    support_path("window.json")
}

/// The saved frame, if it is readable and at least the minimum size.
pub fn load_frame() -> Option<Bounds<Pixels>> {
    let text = std::fs::read_to_string(frame_path()?).ok()?;
    parse_frame(&text)
}

pub fn parse_frame(text: &str) -> Option<Bounds<Pixels>> {
    let b = parse_bounds(text)?;
    let min = min_size();
    (b.size.width >= min.width && b.size.height >= min.height).then_some(b)
}

/// `{"x","y","w","h"}` as written by `frame_json`, all finite; no size check.
pub fn parse_bounds(text: &str) -> Option<Bounds<Pixels>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite());
    let (x, y, w, h) = (f("x")?, f("y")?, f("w")?, f("h")?);
    Some(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))
}

pub fn frame_json(b: Bounds<Pixels>) -> String {
    json!({"x": f32::from(b.origin.x), "y": f32::from(b.origin.y), "w": f32::from(b.size.width), "h": f32::from(b.size.height)}).to_string()
}

pub fn save_frame(b: Bounds<Pixels>) {
    let Some(path) = frame_path() else { return };
    let res = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, frame_json(b)));
    log(if res.is_ok() { "info" } else { "warn" }, "window_frame_saved", json!({"ok": res.is_ok(), "w": f32::from(b.size.width), "h": f32::from(b.size.height)}));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trips_and_rejects_bad_or_tiny_frames() {
        let b = Bounds::new(point(px(40.0), px(60.0)), size(px(1300.0), px(800.0)));
        assert_eq!(parse_frame(&frame_json(b)), Some(b));
        assert_eq!(parse_frame("not json"), None);
        assert_eq!(parse_frame(r#"{"x":0,"y":0,"w":300,"h":200}"#), None, "below the minimum size");
        assert_eq!(parse_frame(r#"{"x":0,"y":0,"w":1300}"#), None, "missing height");
    }
}
