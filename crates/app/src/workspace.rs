//! Collaborative Workspace, UX direction C ("split instrument"). The right pane (`Render`):
//! header, a full-width status band filled by the probe result, the task, the graded quiz, a
//! glossary chip strip, and the Focus reply and input at the bottom. The drawer (`drawer`), which
//! main.rs puts under the terminal: an always-visible tab bar (Map · Help · Practice · Probe) and
//! a collapsible body. The Probe tab holds the Probe session: a second shell, spawned on the first
//! Run probe, that the band's Run probe types into instead of the learner's terminal. Not a chat log — every object is replaced in place by typed daemon messages.

use crate::aid::PRACTICE_WAIT;
use crate::client::Client;
use crate::diagram::{self, Layout};
use crate::terminal::TerminalView;
use crate::view::{AidBodyView, AidCardView, Button, DrawerCard, FocusView, OptionState, OptionView, ResultView, Tone, UiState, PROBE_WAIT};
use futures::channel::mpsc::UnboundedReceiver;
use futures::StreamExt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use gpui::{canvas, div, point, prelude::*, px, rgb, rgba, PathBuilder, AnyElement, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, SharedString, Stateful, WeakEntity, Window};
use symbiote_core::model::*;

// Neutral graphite; colour only for state (docs/UX-BRIEF.md "Visual system").
const PANEL: u32 = 0x1c1d21;
const RULE: u32 = 0x2a2c31;
const CODE: u32 = 0x161719;
const HOVER: u32 = 0x34363c;
const TEXT: u32 = 0xe6e4df;
const DIM: u32 = 0x9a9890;
const RED: u32 = 0xe5484d;
const BAND_RED: u32 = 0xb4232a;
/// Darker than GREEN so white mono text on the band passes 4.5:1.
const BAND_GREEN: u32 = 0x1f7a4d;
const GREEN: u32 = 0x30a46c;
const AMBER: u32 = 0xf0b429;
const ASSISTANT: u32 = 0x7c8cff;
const WHITE: u32 = 0xffffff;
const MONO: &str = "Menlo";
/// The three UI text sizes.
const SM: f32 = 13.0;
const MD: f32 = 15.0;
const LG: f32 = 20.0;
/// Right pane width; the terminal and its drawer take the rest of the window.
pub const PANE_W: f32 = 520.0;
/// Drawer tab bar height (plus its 1 px top rule): always shown, so always taken from the terminal.
pub const DRAWER_BAR_H: f32 = 32.0;
/// Drawer body height when expanded; the tab bar above it is always shown.
pub const DRAWER_BODY_H: f32 = 340.0;
/// Map notes column beside the diagram.
const NOTES_W: f32 = 260.0;

fn hex(t: Tone) -> u32 {
    match t {
        Tone::Text => TEXT,
        Tone::Dim => DIM,
        Tone::Assistant => ASSISTANT,
        Tone::Red => RED,
        Tone::Green => GREEN,
        Tone::Amber => AMBER,
    }
}

/// Status band (fill, text) by probe tone. White on red/green; dark text on amber for contrast.
fn band_colors(t: Tone) -> (u32, u32) {
    match t {
        Tone::Red => (BAND_RED, WHITE),
        Tone::Green => (BAND_GREEN, WHITE),
        Tone::Amber => (AMBER, PANEL),
        _ => (RULE, TEXT),
    }
}

/// Restyle an action for the status band: a translucent dark chip that works on any band colour.
/// Background only: `button()` already set the hover style, and GPUI panics if a div gets a second
/// one ("hover style already set").
fn on_band(b: Stateful<Div>) -> Stateful<Div> {
    b.bg(rgba(0x0000_0033))
}

pub struct WorkspaceView {
    client: Client,
    terminal: WeakEntity<TerminalView>,
    /// The Probe session's root and env (the learner's shell's, so the same zsh hooks report it).
    probe_env: (PathBuf, HashMap<String, String>),
    /// The Probe session: `None` until the first Run probe; dropped with the window.
    probe: Option<Entity<TerminalView>>,
    /// What the daemon has sent; the `view_*` fns turn it into what the painters below draw.
    s: UiState,
    input: String,
    input_focus: FocusHandle,
    /// Settings card visibility (gear button). Hidden by default.
    settings_open: bool,
    /// Last "Create config file" / "Use" failure, shown on the card.
    settings_error: Option<String>,
    /// Last "Detect" result; `None` until the operator clicks Detect.
    presets: Option<Vec<crate::settings::Row>>,
    detecting: bool,
}

/// Fisher–Yates with a time-seeded xorshift. Not security-relevant; just unbiased placement.
pub fn shuffled(n: usize, seed: u64) -> Vec<usize> {
    let mut s = seed | 1;
    let mut v: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        v.swap(i, (s % (i as u64 + 1)) as usize);
    }
    v
}

pub(crate) fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
}

/// Sentence case, no eyebrows: regions are told apart by position and rules.
fn card_title(title: &str) -> Div {
    div().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(title.to_string())
}

fn card_shell() -> Div {
    div().flex().flex_col().gap_2().p_3().border_1().border_color(rgb(RULE)).rounded_md()
}

fn card(title: &str) -> Div {
    card_shell().child(card_title(title))
}

/// A label + wrapping text row. Flex children default to min-width:auto, which stops
/// text from wrapping; min_w_0 lets the text column shrink and wrap.
fn row(lead: impl IntoElement, text: impl IntoElement) -> Div {
    div().flex().gap_2().child(div().flex_shrink_0().child(lead)).child(div().flex_1().min_w_0().child(text))
}

fn pill(text: impl Into<SharedString>, color: u32) -> Div {
    div().px_2().py(px(1.0)).rounded_md().border_1().border_color(rgb(color)).text_color(rgb(color)).font_weight(FontWeight::BOLD).child(text.into())
}

fn mono_block(text: &str) -> Div {
    div().flex().flex_col().p_2().bg(rgb(CODE)).rounded_md().font_family(MONO).text_xs().children(text.lines().map(|l| div().child(if l.is_empty() { " ".to_string() } else { l.to_string() })))
}

/// Edge colour by kind: `calls` bright, `imports` dim, anything else fainter. Not state, so grey.
fn edge_color(kind: &str) -> u32 {
    match kind {
        "calls" => TEXT,
        "imports" => DIM,
        _ => 0x5c5e64,
    }
}

/// Static node-link view: edges painted as polylines with arrowheads on a canvas behind
/// absolutely positioned label boxes. Card height follows the layout; the drawer body scrolls.
fn diagram_view(l: &Layout) -> Div {
    let edges = l.edges.clone();
    let lines = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            let at = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
            for e in &edges {
                // Polyline through any bend points; the arrowhead follows the last segment.
                let (x0, y0) = e.waypoints.last().copied().unwrap_or(e.from);
                let (x1, y1) = e.to;
                let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(0.001);
                let (dx, dy) = ((x1 - x0) / len, (y1 - y0) / len);
                let mut b = PathBuilder::stroke(px(1.25));
                b.move_to(at(e.from.0, e.from.1));
                for &(x, y) in &e.waypoints {
                    b.line_to(at(x, y));
                }
                b.line_to(at(x1, y1));
                for side in [-1.0, 1.0] {
                    b.move_to(at(x1, y1));
                    b.line_to(at(x1 - dx * 6.0 - dy * 3.5 * side, y1 - dy * 6.0 + dx * 3.5 * side));
                }
                if let Ok(path) = b.build() {
                    window.paint_path(path, rgb(edge_color(&e.kind)));
                }
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();
    let boxes = l.nodes.iter().map(|n| {
        div().absolute().left(px(n.x)).top(px(n.y)).w(px(n.w)).h(px(n.h)).flex().flex_col().items_center().justify_center().border_1().border_color(rgb(RULE)).rounded_md().bg(rgb(PANEL)).font_family(MONO).text_xs().line_height(px(diagram::LINE_H)).children(n.lines.iter().map(|l| div().child(l.clone())))
    });
    let legend = div().flex().gap_3().text_xs().children(diagram::legend_kinds(l).into_iter().map(|k| div().text_color(rgb(edge_color(k))).child(format!("── {k}"))));
    div().flex().flex_col().gap_2().p_2().bg(rgb(CODE)).rounded_md().child(div().relative().w(px(l.width)).h(px(l.height)).child(lines).children(boxes)).child(legend)
}

/// The one action style: every action is one of these, with a verb label.
fn button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, color: u32) -> Stateful<Div> {
    div().id(id.into()).flex_shrink_0().px_2().py_1().rounded_md().bg(rgb(RULE)).text_color(rgb(color)).cursor_pointer().hover(|s| s.bg(rgb(HOVER))).child(label.into())
}

fn copy_button(id: impl Into<gpui::ElementId>, text: String, cx: &mut Context<WorkspaceView>) -> Stateful<Div> {
    button(id, "Copy", TEXT).on_click(cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))))
}

/// Drawer trigger buttons, one per flag that is on (Map is on by default; all off → none).
/// Practice needs an active slice: with no track there is nothing to practice.
pub fn task_buttons(flags: &Flags, has_slice: bool) -> Vec<(&'static str, ClientMsg)> {
    let mut v = vec![];
    if flags.architecture_map {
        v.push(("Show map", ClientMsg::ShowMap));
    }
    if flags.education && has_slice {
        v.push(("Practice", ClientMsg::Practice { topic: None }));
    }
    v
}

/// Task pointer to the quiz card under it once the slice is green.
/// `quiz`: `None` = no quiz, `Some(answered)`.
pub fn quiz_pointer(probe_status: &str, quiz: Option<bool>) -> Option<&'static str> {
    match (probe_status, quiz) {
        ("green", Some(false)) => Some("Quiz ready ↓"),
        ("green", Some(true)) => Some("Quiz answered · Continue ↓"),
        _ => None,
    }
}

/// "2 reviews due · 1 misconception to revisit"; each part hidden at zero, `None` when both are.
pub fn review_line(due: usize, open: usize) -> Option<String> {
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let parts: Vec<String> = [(due > 0).then(|| format!("{due} review{} due", s(due))), (open > 0).then(|| format!("{open} misconception{} to revisit", s(open)))].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Friendly name for a static-check command; unknown commands show as-is. The raw command
/// stays on the check's Copy button.
pub fn check_label(cmd: &str) -> &str {
    let c = cmd.trim_start();
    if c.contains("gofmt") {
        "gofmt clean"
    } else if c.starts_with("go vet") {
        "go vet"
    } else if c.starts_with("cargo clippy") {
        "clippy"
    } else if c.starts_with("cargo fmt") {
        "rustfmt"
    } else if c.starts_with("tsc") {
        "type check"
    } else {
        cmd
    }
}

/// Quiz and drill options: green right, red wrong pick, dim others; open ones clickable.
fn option_box(pos: usize, o: &OptionView) -> Stateful<Div> {
    let opt = div().id(("opt", pos)).p_2().rounded_md().border_1().child(o.text.clone());
    match o.state {
        OptionState::Right => opt.border_color(rgb(GREEN)).text_color(rgb(GREEN)),
        OptionState::WrongPick => opt.border_color(rgb(RED)).text_color(rgb(RED)),
        OptionState::Other => opt.border_color(rgb(RULE)).text_color(rgb(DIM)),
        OptionState::Open(_) => opt.border_color(rgb(RULE)).cursor_pointer().hover(|s| s.bg(rgb(RULE))),
    }
}

fn result_lines(r: ResultView) -> Div {
    let mut d = div().flex().flex_col().gap_1().child(div().text_color(rgb(hex(r.tone))).child(r.line));
    if let Some(e) = r.explanation {
        d = d.child(div().text_color(rgb(DIM)).child(e));
    }
    d
}

impl WorkspaceView {
    pub fn new(client: Client, mut rx: UnboundedReceiver<UiMsg>, terminal: WeakEntity<TerminalView>, probe_env: (PathBuf, HashMap<String, String>), cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            while let Some(m) = rx.next().await {
                if this.update(cx, |this, cx| this.apply(m, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            client,
            terminal,
            probe_env,
            probe: None,
            s: UiState::default(),
            input: String::new(),
            input_focus: cx.focus_handle(),
            settings_open: crate::settings::open_by_default(),
            settings_error: None,
            presets: None,
            detecting: false,
        }
    }

    fn apply(&mut self, m: UiMsg, cx: &mut Context<Self>) {
        if let UiMsg::ConfigChanged { config } = &m {
            let font = config.ui.font.clone();
            let _ = self.terminal.update(cx, |t, cx| t.set_config_font(font.as_deref(), cx));
            if let Some(p) = &self.probe {
                p.update(cx, |t, cx| t.set_config_font(font.as_deref(), cx));
            }
        }
        self.s.apply(m);
        cx.notify();
    }

    fn send(&self, m: ClientMsg) {
        self.client.send(m);
    }

    fn on_input_key(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        if self.s.offline {
            return;
        }
        let k = &ev.keystroke;
        match k.key.as_str() {
            "enter" => {
                let text = std::mem::take(&mut self.input);
                if !text.trim().is_empty() {
                    self.s.submitted(&text);
                    self.send(ClientMsg::Input { text });
                }
            }
            "backspace" => {
                if k.modifiers.alt || k.modifiers.platform {
                    self.input.clear();
                } else {
                    self.input.pop();
                }
            }
            "escape" => self.input.clear(),
            "v" if k.modifiers.platform => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.input.push_str(&t.replace('\n', " "));
                }
            }
            _ if k.modifiers.platform || k.modifiers.control => return,
            _ => match &k.key_char {
                Some(c) => self.input.push_str(c),
                None => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A daemon button: its local effect (`UiState::clicked`), then the message. Disabled ones
    /// get no click handler. Run probe runs in the Probe session instead (`run_probe`).
    fn action(&self, b: Button, color: u32, cx: &mut Context<Self>) -> Stateful<Div> {
        let el = button(b.id, b.label, color);
        if !b.enabled {
            // Disabled until the practice aid lands / the probe run is picked up, or the wait times out.
            return el.text_color(rgb(DIM)).cursor_default();
        }
        let msg = b.msg;
        el.on_click(cx.listener(move |this, _, window, cx| {
            if !this.s.clicked(&msg, Instant::now()) {
                return;
            }
            let wait = match msg {
                ClientMsg::Practice { .. } => Some(PRACTICE_WAIT),
                ClientMsg::RunProbe => Some(PROBE_WAIT),
                _ => None,
            };
            if let Some(wait) = wait {
                // Repaint when the wait expires so the button comes back on its own.
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
            cx.notify();
            match msg {
                ClientMsg::RunProbe => this.run_probe(window, cx),
                _ => this.send(msg.clone()),
            }
        }))
    }

    /// Run probe: types the probe into the Probe session, spawning it on first use (same env and
    /// hooks as the learner's shell, cwd = project root), so the daemon sees the run through the
    /// zsh hook. Never focuses that shell, opens the drawer or touches the learner's terminal. If
    /// the session has no PTY, the daemon runs the probe itself (`ClientMsg::RunProbe`).
    fn run_probe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cmd) = self.s.tasks.as_ref().map(|t| t.probe_cmd.clone()).filter(|c| !c.is_empty()) else { return };
        let probe = match &self.probe {
            Some(p) => p.clone(),
            None => {
                let (root, env) = self.probe_env.clone();
                let font = self.s.config.ui.font.clone();
                let p = cx.new(|cx| TerminalView::new(root, env, false, font.as_deref(), window, cx));
                self.s.probe.started = true;
                self.probe = Some(p.clone());
                p
            }
        };
        if !probe.update(cx, |t, cx| t.run_in_background(&cmd, cx)) {
            self.send(ClientMsg::RunProbe);
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let v = self.s.view_header();
        let gear = button("settings-toggle", "⚙", if self.settings_open { TEXT } else { DIM }).on_click(cx.listener(|this, _, _, cx| {
            this.settings_open = !this.settings_open;
            cx.notify();
        }));
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .child(div().text_color(rgb(TEXT)).font_weight(FontWeight::BOLD).child("Symbiote"))
            .child(div().flex().items_center().gap_2().child(pill(v.pill, hex(v.pill_tone))).child(gear))
    }

    /// Live config view. Values change only via the file, or the operator's own "Use" click.
    fn settings_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.settings_open {
            return None;
        }
        let path = symbiote_core::config::path();
        let exists = path.exists();
        let mut c = card("Settings").child(row(div().text_color(rgb(DIM)).child("config file"), div().font_family(MONO).text_xs().child(path.display().to_string())));
        for (label, value) in crate::settings::summary(&self.s.config) {
            c = c.child(row(div().text_color(rgb(DIM)).child(label), value));
        }
        c = c.child(div().text_xs().text_color(rgb(DIM)).child("Features are read-only here: edit the file to change them; saves apply within a few seconds."));
        let action = if exists {
            button("config-open", "Open config file", TEXT).on_click(cx.listener(|_, _, _, _| crate::settings::open_in_editor(&symbiote_core::config::path())))
        } else {
            button("config-create", "Create config file", TEXT).on_click(cx.listener(|this, _, _, cx| {
                let path = symbiote_core::config::path();
                this.settings_error = symbiote_core::config::write_template(&path).err().map(|e| format!("Could not create {}: {e}", path.display()));
                symbiote_core::util::log(if this.settings_error.is_some() { "warn" } else { "info" }, "config_template_written", serde_json::json!({"ok": this.settings_error.is_none()}));
                cx.notify();
            }))
        };
        c = c.child(div().flex().child(action));
        c = c.child(self.connect_llm(cx));
        if let Some(e) = &self.settings_error {
            c = c.child(div().text_xs().text_color(rgb(RED)).child(e.clone()));
        }
        Some(c)
    }

    /// "LLMs": every configured endpoint with the live status on the selected one, then Detect
    /// (probes the fixed presets off-thread). "Use" writes the operator's own config file
    /// in-process (`llm.selected` is file-only; nothing goes over the daemon socket); the card
    /// then updates itself from the daemon's `ConfigChanged`/`Mode` after the hot reload.
    fn connect_llm(&self, cx: &mut Context<Self>) -> Div {
        let live = crate::settings::LiveStatus { offline: self.s.offline, label: &self.s.mode_label, reason: self.s.mode_reason.as_deref() };
        let mut s = div().flex().flex_col().gap_2().pt_2().border_t_1().border_color(rgb(RULE)).child(card_title("LLMs"));
        let default_url = symbiote_core::llm::config().url;
        for (i, r) in crate::settings::endpoint_rows(&self.s.config, &live, &default_url, |name| std::env::var_os(name).is_some()).into_iter().enumerate() {
            let status_color = match (r.selected, self.s.offline) {
                (false, _) => DIM,
                (true, true) => AMBER,
                (true, false) => GREEN,
            };
            let detail = [r.url, r.model, r.key].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            // The ● sits inline with the name on the first line; details and status below.
            let name = div().flex().items_center().gap_1().child(div().text_color(rgb(status_color)).child(if r.selected { "●" } else { "○" })).child(div().text_color(rgb(TEXT)).child(r.id.clone()));
            let mut line = div().flex().items_center().gap_2().text_xs().child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(div().font_family(MONO).text_color(rgb(DIM)).child(detail))
                    .child(div().text_color(rgb(status_color)).child(r.status)),
            );
            if let Some(ep) = r.use_ep {
                line = line.child(button(SharedString::from(format!("llm-use-ep-{i}")), "Use", TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    let res = symbiote_core::config::use_endpoint(&symbiote_core::config::path(), &ep);
                    symbiote_core::util::log(if res.is_ok() { "info" } else { "warn" }, "config_endpoint_selected", serde_json::json!({"endpoint": ep.id, "ok": res.is_ok()}));
                    this.settings_error = res.err().map(|e| format!("Could not select {}: {e}", ep.id));
                    cx.notify();
                })));
            }
            s = s.child(line);
        }
        let detect = button("llm-detect", if self.detecting { "Detecting…" } else { "Detect local servers" }, TEXT).on_click(cx.listener(|this, _, _, cx| {
            if this.detecting {
                return;
            }
            this.detecting = true;
            let task = cx.background_executor().spawn(async { crate::settings::detect() });
            cx.spawn(async move |this, cx| {
                let results = task.await;
                let _ = this.update(cx, |this, cx| {
                    let configured: Vec<String> = this.s.config.llm.endpoints.iter().map(|e| e.id.clone()).collect();
                    this.presets = Some(crate::settings::preset_rows_for(&results, &configured));
                    this.detecting = false;
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
        }));
        s = s.child(div().flex().child(detect));
        for r in self.presets.iter().flatten() {
            let mut line = div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .child(div().w(px(72.0)).flex_shrink_0().text_color(rgb(TEXT)).child(r.label))
                .child(div().flex_1().min_w_0().text_color(rgb(if r.usable { GREEN } else { DIM })).child(r.status.clone()));
            if r.usable {
                let (id, url) = (r.id, r.url);
                line = line.child(button(SharedString::from(format!("llm-use-{id}")), "Use", TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    let ep = Endpoint { id: id.into(), url: url.into(), model: None, key_env: None };
                    let res = symbiote_core::config::use_endpoint(&symbiote_core::config::path(), &ep);
                    symbiote_core::util::log(if res.is_ok() { "info" } else { "warn" }, "config_endpoint_selected", serde_json::json!({"endpoint": id, "ok": res.is_ok()}));
                    this.settings_error = res.err().map(|e| format!("Could not select {id}: {e}"));
                    cx.notify();
                })));
            }
            s = s.child(line);
        }
        s
    }

    /// Bottom of the pane: the reply (assistant colour rule), the command list while the input
    /// starts with "/", then the input. Offline: the daemon's label instead.
    fn focus_region(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let shell = div().flex().flex_col().gap_2().px_3().py_2().border_t_1().border_color(rgb(RULE));
        let (markdown, busy, input) = match self.s.view_focus(&self.input, self.input_focus.is_focused(window)) {
            FocusView::Offline { label } => return shell.child(div().p_2().rounded_md().border_1().border_color(rgb(RULE)).text_color(rgb(DIM)).child(label)),
            FocusView::Online { markdown, busy, input } => (markdown, busy, input),
        };
        let mut shell = shell;
        if !markdown.is_empty() || busy {
            let mut body = crate::markdown::render(&markdown, TEXT, DIM, mono_block, cx);
            if busy {
                body = body.child(div().text_color(rgb(DIM)).child("…"));
            }
            shell = shell.child(div().id("focus-reply").max_h(px(220.0)).overflow_y_scroll().pl_2().border_l_2().border_color(rgb(ASSISTANT)).child(body));
        }
        if !input.commands.is_empty() {
            shell = shell.child(div().flex().flex_col().gap_1().children(input.commands.iter().map(|(c, what)| row(div().font_family(MONO).text_color(rgb(TEXT)).child(*c), div().text_color(rgb(DIM)).child(*what)))));
        }
        let focused = input.focused;
        shell.child(
            div()
                .id("focus-input")
                .track_focus(&self.input_focus)
                .on_key_down(cx.listener(Self::on_input_key))
                .on_click(cx.listener(|this, _, window, _| this.input_focus.focus(window)))
                .p_2()
                .rounded_md()
                .bg(rgb(CODE))
                .border_1()
                .border_color(rgb(if focused { DIM } else { RULE }))
                .cursor_text()
                .child(div().text_color(rgb(hex(input.tone))).child(input.text)),
        )
    }

    fn picker_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let v = self.s.view_picker()?;
        let mut c = card_shell().child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child("Pick a track")).child(div().text_color(rgb(DIM)).child("One project, real toolchain, verified red→green slices."));
        if let Some(m) = &v.message {
            c = c.child(div().text_color(rgb(AMBER)).child(m.clone()));
        }
        for (i, t) in v.tracks.iter().enumerate() {
            let msg = t.start.clone();
            c = c.child(
                div()
                    .id(("track", i))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(if t.recommended { DIM } else { RULE }))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(RULE)))
                    .on_click(cx.listener(move |this, _, _, _| this.send(msg.clone())))
                    .child(div().flex().items_center().gap_2().child(div().font_weight(FontWeight::BOLD).child(t.title.clone())).children(t.recommended.then(|| pill("Recommended", TEXT))))
                    .child(div().text_color(rgb(DIM)).child(t.goal.clone())),
            );
        }
        if let Some(h) = v.custom_hint {
            c = c.child(div().text_color(rgb(DIM)).child(h));
        }
        Some(c.into_any_element())
    }

    /// The status band: full pane width, edge to edge, its fill is the probe result. Status word
    /// and Run probe on the first line; the probe command with Copy; the error pointer in mono at
    /// the bottom.
    fn band(&self, cx: &mut Context<Self>) -> Option<Div> {
        let band = self.s.view_task(Instant::now())?.band;
        let (fill, fg) = band_colors(band.tone);
        let mut b = div()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_3()
            .bg(rgb(fill))
            .text_color(rgb(fg))
            .child(div().flex().items_center().justify_between().gap_2().child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(band.status)).child(on_band(self.action(band.run, fg, cx))));
        if let Some(probe) = band.probe_cmd {
            let copy = probe.clone();
            // At 520 px the command takes what the button leaves, and wraps.
            b = b.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().font_family(MONO).text_xs().child(probe))
                    .child(on_band(button("copy", "Copy", fg)).on_click(cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))),
            );
        }
        if let Some(p) = &band.stderr_pointer {
            b = b.child(div().flex().flex_col().p_2().rounded_md().bg(rgba(0x0000_0040)).font_family(MONO).text_xs().children(p.lines().map(|l| div().child(if l.is_empty() { " ".to_string() } else { l.to_string() }))));
        }
        Some(b)
    }

    /// Under the status band: anchor, the goal, "Next:", the progress row (steps, then checks as
    /// steps), check output, then the quiet lines (files, part, reviews, notices).
    fn task_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.s.view_task(Instant::now())?;
        let mut c = div().flex().flex_col().gap_2();
        if let Some(a) = t.anchor {
            c = c.child(div().flex().flex_col().p_2().rounded_md().border_1().border_color(rgb(RULE)).children(a.into_iter().map(|l| div().child(l))));
        }
        if let Some(s) = &t.slice {
            c = c.child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child(s.title.clone()));
            if let Some(n) = &s.next {
                c = c.child(crate::markdown::styled(n, TEXT, cx));
            }
            if let Some(h) = s.show_hint.clone() {
                c = c.child(div().flex().child(self.action(h, TEXT, cx)));
            }
            let mut progress = div().flex().flex_wrap().gap_x_3().gap_y_1().text_color(rgb(DIM));
            for st in &s.steps {
                // max_w_full + min_w_0: a long step wraps inside the pane instead of running off its edge.
                progress = progress.child(div().flex().gap_1().max_w_full().min_w_0().child(div().flex_none().text_color(rgb(hex(st.mark_tone))).child(st.mark)).child(div().flex_1().min_w_0().child(crate::markdown::styled(&st.text, hex(st.text_tone), cx))));
            }
            for (i, ch) in s.checks.iter().enumerate() {
                progress = progress.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_color(rgb(hex(ch.tone))).child(ch.mark))
                        .child(div().text_color(rgb(TEXT)).child(ch.label.clone()))
                        .child(copy_button(("copy-check", i), ch.copy.clone(), cx).text_xs()),
                );
            }
            c = c.child(progress);
            for ch in &s.checks {
                if let Some(o) = &ch.output {
                    c = c.child(mono_block(o));
                }
            }
            if let Some(f) = &s.files {
                c = c.child(div().text_color(rgb(DIM)).font_family(MONO).text_xs().child(f.clone()));
            }
        }
        for e in t.lsp_errors {
            c = c.child(div().text_xs().font_family(MONO).text_color(rgb(AMBER)).child(e));
        }
        if let Some(n) = t.notice {
            c = c.child(div().text_color(rgb(AMBER)).child(n));
        }
        if let Some(p) = t.quiz_pointer {
            c = c.child(div().font_weight(FontWeight::BOLD).child(p));
        }
        let quiet: Vec<String> = t.part.into_iter().chain(t.reviews).collect();
        if !quiet.is_empty() {
            c = c.child(div().text_color(rgb(DIM)).child(quiet.join(" · ")));
        }
        Some(c.into_any_element())
    }

    fn quiz_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let q = self.s.view_quiz()?;
        let mut c = card(q.title);
        if let Some(concept) = q.concept {
            c = c.child(div().text_color(rgb(DIM)).child(concept));
        }
        if let Some(p) = q.prompt {
            c = c.child(row(div().font_weight(FontWeight::BOLD).child("Do:"), p));
        }
        c = c.child(div().font_weight(FontWeight::BOLD).child(q.question));
        for (pos, o) in q.options.iter().enumerate() {
            let mut opt = option_box(pos, o);
            if let OptionState::Open(msg) = &o.state {
                let (choice, msg) = (o.choice, msg.clone());
                opt = opt.on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(q) = this.s.quiz.as_mut().filter(|q| q.result.is_none() && q.chosen.is_none()) {
                        q.chosen = Some(choice);
                        if let Some(m) = &msg {
                            this.send(m.clone());
                        }
                        cx.notify();
                    }
                }));
            }
            c = c.child(opt);
        }
        if let Some(r) = q.result {
            c = c.child(result_lines(r));
        }
        if let Some(b) = q.advance {
            c = c.child(div().flex().child(button(b.id, b.label, TEXT).on_click(cx.listener(move |this, _, _, _| this.send(b.msg.clone())))));
        }
        Some(c.into_any_element())
    }

    /// One aid card. Drill answers stay local (`Aids::answer`); nothing is sent to the daemon.
    fn aid_card(&self, p: AidCardView, diagram_w: f32, cx: &mut Context<Self>) -> Div {
        let id = p.id.clone();
        let mut right = div().flex().items_center().gap_2();
        if p.practice_pill {
            right = right.child(pill("practice", DIM));
        }
        right = right.child(button("dismiss", "×", DIM).on_click(cx.listener({
            let id = id.clone();
            move |this, _, _, cx| {
                this.s.aids.dismiss(&id);
                cx.notify();
            }
        })));
        let title = card_title(&p.title).text_color(rgb(if p.assistant { ASSISTANT } else { DIM }));
        let header = div().flex().items_center().justify_between().gap_2().child(title.flex_1().min_w_0()).child(right.flex_shrink_0());
        let mut c = div().flex().flex_col().gap_2().child(header);
        match p.body {
            AidBodyView::Steps(steps) => {
                for (n, s) in steps.iter().enumerate() {
                    c = c.child(row(div().text_color(rgb(DIM)).child(format!("{}.", n + 1)), crate::markdown::styled(s, TEXT, cx)));
                }
            }
            AidBodyView::Diagram { lines, graph } => {
                let l = diagram::layout(&graph, diagram_w);
                // Over the node cap (or nothing to draw) the text lines stay the fallback.
                c = c.child(if l.too_big || l.nodes.is_empty() { mono_block(&lines.join("\n")) } else { diagram_view(&l) });
            }
            AidBodyView::Drill { question, practice_note, assistant_note, options, result } => {
                c = c.child(div().font_weight(FontWeight::BOLD).child(question));
                if let Some(n) = practice_note {
                    c = c.child(div().text_color(rgb(DIM)).child(n));
                }
                if let Some(n) = assistant_note {
                    c = c.child(div().text_color(rgb(ASSISTANT)).child(n));
                }
                for (pos, o) in options.iter().enumerate() {
                    let mut opt = option_box(pos, o);
                    // Local practice: never sends anything (the view's `Open(None)`).
                    if let OptionState::Open(_) = o.state {
                        let (id, choice) = (id.clone(), o.choice);
                        opt = opt.on_click(cx.listener(move |this, _, _, cx| {
                            if this.s.aids.answer(&id, choice).is_some() {
                                cx.notify();
                            }
                        }));
                    }
                    c = c.child(opt);
                }
                if let Some(r) = result {
                    c = c.child(result_lines(r));
                }
            }
        }
        c
    }

    fn drawer_card(&self, card: DrawerCard, diagram_w: f32, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_col().gap_2();
        match card {
            DrawerCard::Hint(h) => body.child(card_title("Hint")).child(h),
            DrawerCard::Lesson(l) => body.child(card_title("Shape of the fix")).child(mono_block(&l)),
            DrawerCard::Aid(a) => body.child(self.aid_card(a, diagram_w, cx)),
        }
    }

    /// The drawer under the terminal (main.rs places it). Tab bar, always one row: tabs with count
    /// and unread dot; when expanded, ‹ n of m › paging and the tab's trigger button on the right.
    /// Body (expanded only, fixed height, scrolls): one card at full width; on Map, the newest
    /// notes beside the diagram. A tab click toggles; the open tab's click collapses.
    pub fn drawer(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let d = self.s.view_drawer(Instant::now());
        let active = self.s.drawer.active;
        let mut tabs = div().flex().items_center().gap_4().px_3().h(px(DRAWER_BAR_H)).flex_shrink_0();
        for t in &d.tabs {
            let tab = t.tab;
            let mut label = div().flex().items_center().gap_1().child(t.label);
            if t.count > 1 {
                label = label.child(div().text_xs().text_color(rgb(DIM)).child(t.count.to_string()));
            }
            if t.unread {
                label = label.child(div().text_color(rgb(TEXT)).child("●"));
            }
            let el = div()
                .id(SharedString::from(format!("drawer-tab-{}", t.label)))
                .py_1()
                .cursor_pointer()
                .text_color(rgb(if t.open { TEXT } else { DIM }))
                .font_weight(if t.open { FontWeight::BOLD } else { FontWeight::NORMAL })
                .when(t.open, |e| e.border_b_2().border_color(rgb(TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.s.drawer.toggle(tab);
                    cx.notify();
                }))
                .child(label);
            tabs = tabs.child(el);
        }
        let shell = div().flex().flex_col().flex_shrink_0().bg(rgb(PANEL)).text_color(rgb(TEXT)).text_size(px(SM)).border_t_1().border_color(rgb(RULE));
        let Some(b) = d.body else {
            return shell.child(tabs);
        };
        // The Probe session fills the body edge to edge (terminal.rs `probe_grid` sizes its PTY
        // for exactly this box).
        if let (true, Some(p)) = (b.probe_terminal, &self.probe) {
            return shell.child(tabs).child(div().h(px(DRAWER_BODY_H)).child(p.clone()));
        }
        tabs = tabs.child(div().flex_1());
        if let Some(p) = b.page {
            let arrow = |id: &'static str, glyph: &'static str, key: Option<String>, cx: &mut Context<Self>| match key {
                Some(k) => button(id, glyph, TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    this.s.drawer.show(active, &k);
                    cx.notify();
                })),
                None => button(id, glyph, RULE).cursor_default(),
            };
            let prev = arrow("drawer-prev", "‹", p.prev, cx);
            let next = arrow("drawer-next", "›", p.next, cx);
            tabs = tabs.child(div().flex().items_center().gap_1().child(prev).child(div().text_color(rgb(DIM)).child(p.at)).child(next));
        }
        if let Some(a) = b.action {
            tabs = tabs.child(self.action(a, TEXT, cx));
        }
        // Drawer width minus body padding (p_3) and the diagram card's own padding (p_2).
        let mut diagram_w = f32::from(window.viewport_size().width) - PANE_W - 40.0;
        if b.side.is_some() {
            diagram_w -= NOTES_W + 16.0;
        }
        let diagram_w = diagram_w.max(160.0);
        let mut body = div().id("drawer-body").flex().gap_4().h(px(DRAWER_BODY_H)).p_3().overflow_y_scroll();
        if let Some(c) = b.card {
            body = body.child(self.drawer_card(c, diagram_w, cx).flex_1().min_w_0());
        }
        if let Some(e) = b.empty {
            body = body.child(div().text_color(rgb(DIM)).child(e));
        }
        if let Some(s) = b.side {
            body = body.child(self.drawer_card(s, diagram_w, cx).w(px(NOTES_W)).flex_shrink_0());
        }
        shell.child(tabs).child(body)
    }

    /// "Say" chips above the input; a click on the strip expands the full glossary above it.
    fn glossary_strip(&self, cx: &mut Context<Self>) -> Div {
        let g = self.s.view_glossary();
        let mut out = div().flex().flex_col().gap_2().px_3().py_2().border_t_1().border_color(rgb(RULE));
        if let Some(d) = g.detail {
            let section = |t: &str| div().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(t.to_string());
            let mut c = div().id("glossary-detail").flex().flex_col().gap_2().max_h(px(260.0)).overflow_y_scroll().child(section("This slice"));
            if let Some(empty) = d.slice_empty {
                c = c.child(div().text_color(rgb(DIM)).child(empty));
            }
            for (avoid, say) in d.swaps {
                c = c.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(row(div().text_color(rgb(RED)).child("Not:"), div().text_color(rgb(DIM)).child(avoid)))
                        .child(row(div().text_color(rgb(GREEN)).child("Say:"), say)),
                );
            }
            c = c.child(section("Earned"));
            if let Some(empty) = d.earned_empty {
                c = c.child(div().text_color(rgb(DIM)).child(empty));
            }
            if let Some(story) = d.story {
                c = c.child(div().flex().flex_col().gap_1().child(div().text_color(rgb(DIM)).child("Latest story")).child(div().italic().child(story)));
            }
            for e in d.terms {
                let mut row = div().flex().flex_col().child(div().child(div().font_weight(FontWeight::BOLD).child(e.term)).child(div().text_color(rgb(TEXT)).child(e.definition)));
                if let Some(avoid) = e.avoid {
                    row = row.child(div().text_color(rgb(DIM)).child(avoid));
                }
                c = c.child(row);
            }
            out = out.child(c);
        }
        let mut strip = div()
            .id("glossary-strip")
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.s.glossary_open = !this.s.glossary_open;
                cx.notify();
            }));
        if !g.chips.is_empty() {
            strip = strip.child(div().text_color(rgb(DIM)).mr_1().child("Say")).children(g.chips.iter().map(|w| div().px_2().rounded_md().bg(rgb(RULE)).child(w.clone())));
        }
        out.child(strip.child(div().flex_1()).child(div().text_color(rgb(DIM)).child(g.toggle)))
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().id("workspace").flex().flex_col().size_full().bg(rgb(PANEL)).text_color(rgb(TEXT)).text_size(px(SM)).child(self.header(cx));
        if let Some(message) = self.s.view_connection() {
            root = root.child(div().px_3().pb_2().text_color(rgb(AMBER)).child(message));
        }
        root = root.children(self.band(cx));
        // The middle scrolls; the band on top and Focus at the bottom stay put.
        let middle = div()
            .id("workspace-middle")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .p_3()
            .overflow_y_scroll()
            .children(self.picker_card(cx))
            .children(self.task_section(cx))
            .children(self.quiz_card(cx))
            .children(self.settings_card(cx));
        root.child(middle).child(self.glossary_strip(cx)).child(self.focus_region(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{check_label, quiz_pointer, review_line, shuffled, task_buttons};
    use symbiote_core::model::{ClientMsg, Flags};

    #[test]
    fn task_buttons_follow_flags() {
        let none = Flags { generative_aids: false, architecture_map: false, education: false };
        assert!(task_buttons(&none, true).is_empty());
        assert_eq!(task_buttons(&Flags::default(), true), vec![("Show map", ClientMsg::ShowMap), ("Practice", ClientMsg::Practice { topic: None })], "default: map + practice");
        let only_aids = Flags { generative_aids: true, ..none.clone() };
        assert!(task_buttons(&only_aids, true).is_empty());
        let map = Flags { architecture_map: true, ..none.clone() };
        assert_eq!(task_buttons(&map, true), vec![("Show map", ClientMsg::ShowMap)]);
        let edu = Flags { education: true, ..none.clone() };
        assert_eq!(task_buttons(&edu, true), vec![("Practice", ClientMsg::Practice { topic: None })]);
        let both = Flags { architecture_map: true, education: true, ..none.clone() };
        assert_eq!(task_buttons(&both, true), vec![("Show map", ClientMsg::ShowMap), ("Practice", ClientMsg::Practice { topic: None })]);
        // No active slice: nothing to practice.
        assert_eq!(task_buttons(&both, false), vec![("Show map", ClientMsg::ShowMap)]);
    }

    #[test]
    fn quiz_pointer_only_at_green_with_a_quiz() {
        assert_eq!(quiz_pointer("green", Some(false)), Some("Quiz ready ↓"));
        assert_eq!(quiz_pointer("green", Some(true)), Some("Quiz answered · Continue ↓"));
        assert_eq!(quiz_pointer("green", None), None);
        assert_eq!(quiz_pointer("red", Some(false)), None);
    }

    #[test]
    fn review_line_hides_zeros_and_pluralises() {
        assert_eq!(review_line(0, 0), None);
        assert_eq!(review_line(0, 1).as_deref(), Some("1 misconception to revisit"));
        assert_eq!(review_line(2, 0).as_deref(), Some("2 reviews due"));
        assert_eq!(review_line(1, 3).as_deref(), Some("1 review due · 3 misconceptions to revisit"));
    }

    #[test]
    fn check_labels_are_friendly_and_fall_back_to_the_command() {
        assert_eq!(check_label(r#"test -z "$(gofmt -l . | tee /dev/stderr)""#), "gofmt clean");
        assert_eq!(check_label("go vet ./..."), "go vet");
        assert_eq!(check_label("cargo clippy --quiet --all-targets -- -D warnings"), "clippy");
        assert_eq!(check_label("cargo fmt --check"), "rustfmt");
        assert_eq!(check_label("tsc -p ."), "type check");
        let raw = r#"! grep -nE '\bas any\b' src/parse.ts"#;
        assert_eq!(check_label(raw), raw);
    }

    #[test]
    fn shuffle_is_a_permutation_and_moves_slot_a() {
        let mut first_slot = [0usize; 4];
        for s in 1..2000u64 {
            let p = shuffled(4, s.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let mut sorted = p.clone();
            sorted.sort();
            assert_eq!(sorted, vec![0, 1, 2, 3]);
            first_slot[p[0]] += 1;
        }
        // Authored answer (index 0) must not dominate the first rendered slot.
        assert!(first_slot.iter().all(|&n| n > 300), "{first_slot:?}");
    }
}
