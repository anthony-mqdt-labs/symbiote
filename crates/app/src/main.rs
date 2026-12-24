//! Symbiote desktop app: terminal with its drawer (left) + Collaborative Workspace pane (right, fixed width),
//! under a transparent titlebar, in a translucent (desktop-blurred) window; modals float over all of it.
//! Usage: symbiote-app [PROJECT_DIR]   (default: $SYMBIOTE_ROOT, then cwd; a Finder launch → ~/Symbiote)

mod aid;
mod ambient;
mod app_menu;
mod board;
mod challenge_view;
mod challenges;
mod effects;
mod client;
mod diagram;
mod map_card;
mod markdown;
mod reference;
mod reference_view;
mod settings;
#[cfg(test)]
mod surface;
mod terminal;
mod view;
mod workspace;

use app_menu::*;
use gpui::{div, point, prelude::*, px, rgb, size, App, Application, Bounds, Context, Entity, MouseButton, MouseDownEvent, Pixels, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions};
use std::cell::Cell;
use std::time::{Duration, Instant};
use symbiote_core::model::Look;
use std::rc::Rc;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use symbiote_core::daemon::{finder_fallback, resolve_root, sock_path};
use symbiote_core::util::{init_log, log};
use terminal::TerminalView;
use workspace::WorkspaceView;

/// One track's terminal and pane, alive for the whole run: switching tracks only changes which
/// session is shown, so a shell is never typed into, moved or closed by a switch.
struct Session {
    terminal: Entity<TerminalView>,
    workspace: Entity<WorkspaceView>,
}

struct Root {
    /// The folder holding one folder per track (home.rs); `None` = switching is off.
    home: Option<PathBuf>,
    /// The café scene (only drawn in the café look) and the look last applied to the window.
    ambient: ambient::Ambient,
    look: Option<Look>,
    /// Redraws the scene on its clock. It stops itself when a tick finds no frame was drawn since
    /// the last one (the window is hidden or minimised, so GPUI draws nothing); the next render
    /// starts it again.
    ticker: Option<gpui::Task<()>>,
    period: Option<Duration>,
    ticking: Rc<Cell<bool>>,
    rendered: Rc<Cell<bool>>,
    /// Reduce Motion as last read; `None` until the scene first draws.
    reduce: Option<bool>,
    /// When the GPU frame times were last logged (`log_gpu`).
    gpu_logged: Instant,
    /// The folder of the session on screen.
    active: PathBuf,
    sessions: HashMap<PathBuf, Session>,
}

/// Height of the drawn titlebar strip (the system one is transparent; the traffic lights sit on it).
const TITLEBAR_H: f32 = 32.0;

/// Help ▸ Symbiote Guide: the bundled copy, else the repo's (dev builds).
fn guide_path() -> PathBuf {
    let bundled = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("Resources/USER-GUIDE.md")));
    bundled.filter(|p| p.exists()).unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/USER-GUIDE.md")))
}

impl Root {
    fn new(home: Option<PathBuf>, root: PathBuf, shell_dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = Self::session(home.clone(), root.clone(), shell_dir, window, cx);
        Self {
            home,
            ambient: ambient::Ambient::new(Instant::now()),
            look: None,
            ticker: None,
            period: None,
            ticking: Rc::new(Cell::new(false)),
            rendered: Rc::new(Cell::new(false)),
            reduce: None,
            gpu_logged: Instant::now(),
            active: root.clone(),
            sessions: HashMap::from([(root, session)]),
        }
    }

    fn shown(&self) -> &Session {
        &self.sessions[&self.active]
    }

    /// Apply a changed look to the window: its background (the café scene is opaque).
    fn apply_look(&mut self, look: Look, window: &mut Window) {
        if let Some(background) = ambient::look_switch(self.look, look) {
            self.log_gpu(); // the frames so far belong to the old look
            window.set_background_appearance(background);
            log("info", "look_changed", json!({"look": look}));
            self.look = Some(look);
        }
    }

    /// GPU time per frame since the last call, under the look that drew it: what the café scene
    /// and the glass backdrop copies cost. Logged every 10 s and at a look switch.
    fn log_gpu(&mut self) {
        let ((frames, total_ms, max_ms), glass) = gpui::take_gpu_frames();
        let secs = self.gpu_logged.elapsed().as_secs_f64();
        self.gpu_logged = Instant::now();
        if frames > 0 {
            let r = |x: f64| (x * 100.0).round() / 100.0;
            log("debug", "frame_gpu", json!({"look": self.look, "frames": frames, "fps": r(f64::from(frames) / secs), "mean_ms": r(total_ms / f64::from(frames)), "max_ms": r(max_ms), "glass_per_frame": r(f64::from(glass) / f64::from(frames))}));
        }
    }

    /// This frame's café light (also set as the global glass reads), and the ticker that redraws
    /// the scene kept at the right rate.
    fn ambient_frame(&mut self, status: &str, window: &mut Window, cx: &mut Context<Self>) -> ambient::Light {
        let reduce = gpui::reduce_motion();
        match self.reduce {
            None => log("info", "ambient_started", json!({"reduce_motion": reduce})),
            Some(was) if was != reduce => log("info", "reduce_motion_changed", json!({"on": reduce})),
            _ => {}
        }
        self.reduce = Some(reduce);
        let light = self.ambient.step(status, Instant::now(), reduce);
        cx.set_global(light);
        self.rendered.set(true);
        let period = ambient::tick_period(reduce, window.is_window_active());
        if period != self.period || !self.ticking.get() {
            if period != self.period {
                log("info", "ambient_rate_changed", json!({"hz": period.map_or(0, |p| 1000 / p.as_millis() as u64)}));
            }
            self.period = period;
            self.ticking.set(true);
            let (rendered, ticking) = (self.rendered.clone(), self.ticking.clone());
            self.ticker = Some(match period {
                Some(every) => cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(every).await;
                    // Nothing drawn since the last tick: hidden or minimised. Stop entirely.
                    if !rendered.replace(false) || this.update(cx, |_, cx| cx.notify()).is_err() {
                        ticking.set(false);
                        break;
                    }
                }),
                // Reduce Motion: the scene holds still. Only look at the setting, so turning it
                // off restarts the clock within a second, not on the next unrelated redraw.
                None => cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(workspace::REDUCE_POLL).await;
                    if !gpui::reduce_motion() {
                        ticking.set(false);
                        let _ = this.update(cx, |_, cx| cx.notify());
                        break;
                    }
                }),
            });
        }
        light
    }

    /// A terminal, a daemon connection and a pane for the project in `root`.
    fn session(home: Option<PathBuf>, root: PathBuf, shell_dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Session {
        let bin = client::daemon_bin();
        let user_zdotdir = std::env::var("ZDOTDIR").ok().filter(|z| !z.contains(".symbiote")).unwrap_or_else(|| std::env::var("HOME").unwrap_or_default());
        let env: HashMap<String, String> = [
            ("ZDOTDIR", shell_dir.to_string_lossy().to_string()),
            ("SYMBIOTE_SHELL_DIR", shell_dir.to_string_lossy().to_string()),
            ("SYMBIOTE_USER_ZDOTDIR", user_zdotdir),
            ("SYMBIOTE_ACTIVE", "1".into()),
            ("SYMBIOTE_ROOT", root.to_string_lossy().to_string()),
            ("SYMBIOTE_BIN", bin.to_string_lossy().to_string()),
            ("SYMBIOTE_SOCK", sock_path(&root).to_string_lossy().to_string()),
            ("TERM", "xterm-256color".into()),
            ("COLORTERM", "truecolor".into()),
            ("PATH", symbiote_core::verify::augmented_path()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();

        let terminal = cx.new(|cx| TerminalView::new(root.clone(), env.clone(), true, None, window, cx));
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let client = client::Client::start(root.clone(), tx);
        let weak = terminal.downgrade();
        // The Probe session (a second shell, same env and hooks, cwd = root) is spawned by the
        // workspace on the first Run probe, and dropped with it when the window closes.
        let workspace = cx.new(|cx| WorkspaceView::new(client, rx, weak, (root, env), home, cx));
        // The drawer is painted here, from the workspace's state: re-render when it changes.
        cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&workspace, window, |this, _, ev: &workspace::SwitchTrack, window, cx| this.switch(ev, window, cx)).detach();
        Session { terminal, workspace }
    }

    /// Show the track in `<home>/<folder>`: its session if it has one, else a new one (a fresh
    /// shell there and its own daemon). Creates the folder if missing; never writes into it.
    fn switch(&mut self, ev: &workspace::SwitchTrack, window: &mut Window, cx: &mut Context<Self>) {
        let Some(home) = self.home.clone() else { return };
        let started = std::time::Instant::now();
        let dir = home.join(symbiote_core::home::folder_name(&ev.folder));
        let opened = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| {
            let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
            if self.sessions.contains_key(&dir) {
                return Ok((dir, false));
            }
            let shell_dir = prepare(&dir)?;
            let s = Self::session(Some(home.clone()), dir.clone(), shell_dir, window, cx);
            self.sessions.insert(dir.clone(), s);
            Ok((dir, true))
        });
        let (dir, fresh) = match opened {
            Ok(v) => v,
            Err(e) => return log("error", "track_switch_failed", json!({"error_type": "io", "message": e, "to": ev.folder})),
        };
        if let Some(m) = ev.start.clone() {
            // A track already running there ignores StartTrack; a new folder starts it.
            self.sessions[&dir].workspace.update(cx, |w, _| w.send_to_daemon(m));
        }
        let from = std::mem::replace(&mut self.active, dir.clone());
        if let Err(e) = symbiote_core::home::set_active(&home, dir.file_name().and_then(|n| n.to_str())) {
            log("warn", "home_marker_write_failed", json!({"error_type": "io", "message": e.to_string()}));
        }
        let s = self.shown();
        s.terminal.update(cx, |t, _| t.shown_in(window));
        for (k, other) in &self.sessions {
            other.terminal.update(cx, |t, _| t.set_shown(*k == dir));
            if *k != dir {
                other.workspace.update(cx, |w, _| w.hidden());
            }
        }
        window.set_window_title(&terminal::title_for_root(&dir));
        log("info", "track_switched", json!({"from": from, "to": dir, "new_session": fresh, "sessions": self.sessions.len(), "ms": started.elapsed().as_millis() as u64}));
        cx.notify();
    }

    /// The strip under the transparent system titlebar: drag moves the window, a double click
    /// zooms or minimizes (the user's System Settings choice), like any Mac titlebar.
    /// In the café look the strip is see-through: the street runs up under the traffic lights.
    fn titlebar(&self, cafe: bool, window: &Window) -> impl IntoElement {
        div()
            .id("titlebar")
            .flex_shrink_0()
            .h(px(TITLEBAR_H))
            .flex()
            .items_center()
            .justify_center()
            .when(!cafe, |d| d.bg(effects::rgba_of(terminal::BG, effects::TERMINAL_ALPHA)).border_b_1().border_color(rgb(0x2a2c31)))
            .text_size(px(12.0))
            .text_color(rgb(0x9a9890))
            .on_mouse_down(MouseButton::Left, |e: &MouseDownEvent, window, _| {
                if e.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            })
            .child(window.window_title())
    }
}

impl Render for Root {
    /// Left column: the terminal over the drawer. The terminal takes whatever height the drawer
    /// leaves (flex_1 + min_h_0); its canvas re-measures every frame and resizes the PTY, so
    /// opening or closing the drawer changes the shell's rows. Right: the fixed-width pane.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Session { terminal, workspace } = self.shown();
        let (terminal, workspace) = (terminal.clone(), workspace.clone());
        // The look first: the drawer, modal and map card below branch on it as they are built.
        let (look, status) = workspace.read_with(cx, |w, _| (w.look(), w.probe_status()));
        self.apply_look(look, window);
        if self.gpu_logged.elapsed() >= Duration::from_secs(10) {
            self.log_gpu();
        }
        cx.set_global(ambient::CurrentLook(look));
        let drawer = workspace.update(cx, |w, cx| w.drawer(window, cx));
        let modal = workspace.update(cx, |w, cx| w.modal(window, cx));
        let map = workspace.update(cx, |w, cx| w.map_card(window, cx));
        let (w1, w2, w3, w4, w5, w6, w7, w8) = (workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone());
        let cafe = look.has_scene();
        if !cafe && self.ticker.is_some() {
            // No scene, no clock: stop the ticker (it restarts when café comes back).
            self.ticker = None;
            self.ticking.set(false);
        }
        let scene = cafe.then(|| {
            let light = self.ambient_frame(&status, window, cx);
            let scene = if look == Look::Holiday { gpui::AmbientScene::Holiday } else { gpui::AmbientScene::Cafe };
            let params = gpui::AmbientParams { scene, time: light.time, sun: light.sun, fail: light.fail };
            div().absolute().top_0().left_0().size_full().child(gpui::canvas(|_, _, _| {}, move |_, _, window, _| window.paint_ambient(params)).size_full())
        });
        use workspace::{Modal, Section};
        // No background of its own: the window is transparent; each region paints its translucent fill.
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .on_action(move |_: &OpenSettings, window, cx| w1.update(cx, |w, cx| w.open_modal(Modal::Settings(Section::General), window, cx)))
            .on_action(move |_: &ChooseTrack, window, cx| w2.update(cx, |w, cx| w.open_modal(Modal::Tracks, window, cx)))
            .on_action(move |_: &About, window, cx| w3.update(cx, |w, cx| w.open_modal(Modal::About, window, cx)))
            .on_action(move |_: &OpenCourses, window, cx| w5.update(cx, |w, cx| w.open_modal(Modal::Courses, window, cx)))
            .on_action(move |_: &OpenCapstone, window, cx| w6.update(cx, |w, cx| w.open_modal(Modal::Capstone, window, cx)))
            .on_action(move |_: &OpenChallenges, window, cx| w7.update(cx, |w, cx| w.open_modal(Modal::Challenges, window, cx)))
            .on_action(move |_: &SearchReference, window, cx| w8.update(cx, |w, cx| w.search_reference(window, cx)))
            .on_action(move |_: &ToggleDrawer, _, cx| w4.update(cx, |w, cx| w.toggle_drawer(cx)))
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| window.zoom_window())
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &OpenGuide, _, _| settings::open_in_editor(&guide_path()))
            .children(scene)
            .child(self.titlebar(cafe, window))
            .child(if cafe {
                // Café: every region floats as its own glass slab, the street showing between.
                let gap = px(effects::GUTTER);
                let terminal = div().relative().flex_1().min_h_0().child(effects::section(effects::GlassKind::Smoky, px(4.0))).child(terminal);
                let drawer = div().relative().flex_shrink_0().child(effects::section(effects::GlassKind::Clear, px(4.0))).child(drawer);
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(gap)
                    .p(gap)
                    .child(div().relative().flex().flex_col().flex_1().min_w_0().h_full().gap(gap).child(terminal).child(drawer).children(map))
                    .child(div().w(px(workspace::PANE_W)).flex_shrink_0().h_full().child(workspace))
            } else {
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    // The map card floats over the terminal, placed relative to this column.
                    .child(div().relative().flex().flex_col().flex_1().min_w_0().h_full().child(div().flex_1().min_h_0().child(terminal)).child(drawer).children(map))
                    .child(div().w(px(workspace::PANE_W)).flex_shrink_0().h_full().border_l_1().border_color(rgb(0x2a2c31)).child(workspace))
            })
            .children(modal)
    }
}

/// Fail with a readable message instead of panicking inside the window builder.
fn prepare(root: &Path) -> Result<PathBuf, String> {
    let store = symbiote_core::store::Store::open(root).map_err(|e| format!("cannot create .symbiote/: {e}"))?;
    symbiote_core::shell::install(&store.dir).map_err(|e| format!("cannot write shell integration: {e}"))
}

fn main() {
    init_log("symbiote-app");
    let started = std::time::Instant::now();
    let arg = std::env::args().nth(1).map(PathBuf::from).or_else(|| {
        let cwd = std::env::current_dir().ok()?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        std::env::var_os("SYMBIOTE_ROOT").is_none().then(|| finder_fallback(&cwd, home.as_deref())).flatten()
    });
    let launch = resolve_root(arg);
    if let Err(e) = std::fs::create_dir_all(&launch) {
        eprintln!("symbiote-app: cannot create {}: {e}", launch.display());
        std::process::exit(1);
    }
    let launch = std::fs::canonicalize(&launch).unwrap_or(launch);
    // One folder per track under the home; a single-track folder from before moves once.
    let layout = symbiote_core::home::open(&launch, |dir| std::os::unix::net::UnixStream::connect(sock_path(dir)).is_ok());
    let (home, root) = (layout.home, layout.root);
    let shell_dir = match prepare(&root) {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("symbiote-app: {e}");
            log("critical", "startup_failed", json!({"message": e}));
            std::process::exit(1);
        }
    };
    log("info", "process_start", json!({"exe": std::env::args().next(), "ppid": unsafe { libc_getppid() }, "cwd": std::env::current_dir().ok(), "root": root, "home": home}));
    let title = terminal::title_for_root(&root);

    Application::new().run(move |cx: &mut App| {
        app_menu::install(cx);
        let bounds = load_frame().unwrap_or_else(|| Bounds::centered(None, size(px(1440.0), px(900.0)), cx));
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some(title.into()), appears_transparent: true, traffic_light_position: Some(point(px(12.0), px(10.0))) }),
            window_background: WindowBackgroundAppearance::Blurred,
            window_min_size: Some(app_menu::min_size()),
            ..Default::default()
        };
        // The frame to remember, kept current while the window moves and resizes; saved on quit
        // (closing the window quits too).
        let frame: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let watched = frame.clone();
        let opened = cx.open_window(opts, move |window, cx| {
            cx.new(|cx| {
                cx.observe_window_bounds(window, move |_, window, _| watched.set(Some(window.window_bounds().get_bounds()))).detach();
                Root::new(home.clone(), root.clone(), shell_dir.clone(), window, cx)
            })
        });
        if let Err(e) = opened {
            log("critical", "window_open_failed", json!({"message": e.to_string()}));
            cx.quit();
        }
        let _ = cx.on_app_quit(move |_| {
            if let Some(b) = frame.get() {
                save_frame(b);
            }
            async {}
        });
        cx.on_window_closed(move |cx| {
            log("info", "process_exit", json!({"exit_code": 0, "wall_ms": started.elapsed().as_millis() as u64, "peak_rss_bytes": symbiote_core::util::peak_rss_bytes()}));
            cx.quit();
        })
        .detach();
        cx.activate(true);
    });
}

extern "C" {
    #[link_name = "getppid"]
    fn libc_getppid() -> i32;
}

#[cfg(test)]
mod tests {
    #[test]
    fn prepare_reports_a_bad_root_without_panicking() {
        let f = std::env::temp_dir().join(format!("sym-app-bad-root-{}", std::process::id()));
        std::fs::write(&f, b"not a directory").unwrap();
        let err = super::prepare(&f).unwrap_err();
        assert!(err.contains("cannot create .symbiote/"), "{err}");
        std::fs::remove_file(&f).unwrap();
    }
}
