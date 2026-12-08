//! Symbiote desktop app: terminal with its drawer (left) + Collaborative Workspace pane (right, fixed width).
//! Usage: symbiote-app [PROJECT_DIR]   (default: $SYMBIOTE_ROOT, then cwd; a Finder launch → ~/Symbiote)

mod aid;
mod client;
mod diagram;
mod markdown;
mod settings;
#[cfg(test)]
mod surface;
mod terminal;
mod view;
mod workspace;

use gpui::{div, prelude::*, px, rgb, size, App, Application, Bounds, Context, Entity, TitlebarOptions, Window, WindowBounds, WindowOptions};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use symbiote_core::daemon::{finder_fallback, resolve_root, sock_path};
use symbiote_core::util::{init_log, log};
use terminal::TerminalView;
use workspace::WorkspaceView;

struct Root {
    terminal: Entity<TerminalView>,
    workspace: Entity<WorkspaceView>,
}

impl Root {
    fn new(root: PathBuf, shell_dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        let workspace = cx.new(|cx| WorkspaceView::new(client, rx, weak, (root, env), cx));
        // The drawer is painted here, from the workspace's state: re-render when it changes.
        cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        Self { terminal, workspace }
    }
}

impl Render for Root {
    /// Left column: the terminal over the drawer. The terminal takes whatever height the drawer
    /// leaves (flex_1 + min_h_0); its canvas re-measures every frame and resizes the PTY, so
    /// opening or closing the drawer changes the shell's rows. Right: the fixed-width pane.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawer = self.workspace.update(cx, |w, cx| w.drawer(window, cx));
        div()
            .flex()
            .size_full()
            .bg(rgb(terminal::BG))
            .child(div().flex().flex_col().flex_1().min_w_0().h_full().child(div().flex_1().min_h_0().child(self.terminal.clone())).child(drawer))
            .child(div().w(px(workspace::PANE_W)).flex_shrink_0().h_full().border_l_1().border_color(rgb(0x2a2c31)).child(self.workspace.clone()))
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
    let root = resolve_root(arg);
    if let Err(e) = std::fs::create_dir_all(&root) {
        eprintln!("symbiote-app: cannot create {}: {e}", root.display());
        std::process::exit(1);
    }
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    let shell_dir = match prepare(&root) {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("symbiote-app: {e}");
            log("critical", "startup_failed", json!({"message": e}));
            std::process::exit(1);
        }
    };
    log("info", "process_start", json!({"exe": std::env::args().next(), "ppid": unsafe { libc_getppid() }, "cwd": std::env::current_dir().ok(), "root": root}));
    let title = terminal::title_for_root(&root);

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
        let opts = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }), ..Default::default() };
        if let Err(e) = cx.open_window(opts, |window, cx| cx.new(|cx| Root::new(root.clone(), shell_dir.clone(), window, cx))) {
            log("critical", "window_open_failed", json!({"message": e.to_string()}));
            cx.quit();
        }
        cx.on_window_closed(move |cx| {
            log("info", "process_exit", json!({"exit_code": 0, "wall_ms": started.elapsed().as_millis() as u64, "peak_rss_bytes": symbiote_core::util::peak_rss_bytes()}));
            cx.quit();
        })
        .detach();
        cx.activate(true);
    });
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

extern "C" {
    #[link_name = "getppid"]
    fn libc_getppid() -> i32;
}
