//! Collaborative Workspace pane: Focus Region (Tier 1) + the pinned Phase 1 UI objects.
//! Not a chat log — every object is replaced in place by typed daemon messages.

use crate::aid::{assistant_written, diagram_lines, is_practice, Aids, PinNotice, PracticeButton, ASSISTANT_NOTE, PIN_NOTICE_TTL, PRACTICE_NOTE, PRACTICE_WAIT};
use crate::client::Client;
use crate::diagram::{self, Layout};
use crate::terminal::TerminalView;
use futures::channel::mpsc::UnboundedReceiver;
use futures::StreamExt;
use std::time::Instant;
use gpui::{canvas, div, point, prelude::*, px, rgb, PathBuilder, AnyElement, ScrollHandle, ClipboardItem, Context, Div, FocusHandle, FontWeight, KeyDownEvent, SharedString, Stateful, WeakEntity, Window};
use symbiote_core::model::*;

const PANEL: u32 = 0x1b1e25;
const CARD: u32 = 0x232731;
const BORDER: u32 = 0x2f3440;
const TEXT: u32 = 0xd8dce4;
const DIM: u32 = 0x8a93a6;
const ACCENT: u32 = 0x7aa2f7;
const RED: u32 = 0xf7768e;
const GREEN: u32 = 0x9ece6a;
const AMBER: u32 = 0xe0af68;
const MONO: &str = "Menlo";

struct QuizState {
    quiz: QuizView,
    /// Render-time permutation of authored option indexes (kills LLM slot-A bias).
    order: Vec<usize>,
    chosen: Option<usize>,
    result: Option<(bool, usize, Option<String>)>,
}

pub struct WorkspaceView {
    client: Client,
    terminal: WeakEntity<TerminalView>,
    offline: bool,
    mode_label: String,
    focus_text: String,
    focus_busy: bool,
    input: String,
    input_focus: FocusHandle,
    tasks: Option<TasksView>,
    picker: Option<(Vec<TrackInfo>, bool, Option<String>)>,
    glossary: GlossaryView,
    quiz: Option<QuizState>,
    connected: bool,
    conn_error: Option<String>,
    /// Ephemeral, flag-gated; empty (and unrendered) while `generative_aids` is off.
    aids: Aids,
    practice_btn: PracticeButton,
    /// "Pinned: <title> ↓" on the Task card: new cards can land below the fold.
    pin_notice: PinNotice,
    /// Pane scroll; on a new pin, scrolled so the newest card is visible.
    scroll: ScrollHandle,
    scroll_to_aid: bool,
    /// From the last `ConfigChanged`; gates the Task-card trigger buttons.
    flags: Flags,
    /// Last `ConfigChanged` in full, for the Settings card.
    config: Config,
    /// Settings card visibility (gear button). Hidden by default.
    settings_open: bool,
    /// Last "Create config file" / "Use" failure, shown on the card.
    settings_error: Option<String>,
    /// `Mode.reason`: why Tier 1 is unavailable, for the LLMs list.
    mode_reason: Option<String>,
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

fn card_title(title: &str) -> Div {
    div().text_xs().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(title.to_uppercase())
}

fn card_shell() -> Div {
    div().flex().flex_col().gap_2().p_3().bg(rgb(CARD)).border_1().border_color(rgb(BORDER)).rounded_md()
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
    div().px_2().py(px(1.0)).rounded_md().border_1().border_color(rgb(color)).text_color(rgb(color)).text_xs().font_weight(FontWeight::BOLD).child(text.into())
}

fn mono_block(text: &str) -> Div {
    div().flex().flex_col().p_2().bg(rgb(0x171a20)).rounded_md().font_family(MONO).text_xs().children(text.lines().map(|l| div().child(if l.is_empty() { " ".to_string() } else { l.to_string() })))
}

/// Edge color by kind: `calls` blue, `imports` amber, anything else dim.
fn edge_color(kind: &str) -> u32 {
    match kind {
        "calls" => ACCENT,
        "imports" => AMBER,
        _ => DIM,
    }
}

/// Static node-link view: edges painted as polylines with arrowheads on a canvas behind
/// absolutely positioned label boxes. Card height follows the layout; the pane scrolls.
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
        div().absolute().left(px(n.x)).top(px(n.y)).w(px(n.w)).h(px(n.h)).flex().flex_col().items_center().justify_center().border_1().border_color(rgb(BORDER)).rounded_md().bg(rgb(CARD)).font_family(MONO).text_xs().line_height(px(diagram::LINE_H)).children(n.lines.iter().map(|l| div().child(l.clone())))
    });
    let legend = div().flex().gap_3().text_xs().children(diagram::legend_kinds(l).into_iter().map(|k| div().text_color(rgb(edge_color(k))).child(format!("── {k}"))));
    div().flex().flex_col().gap_2().p_2().bg(rgb(0x171a20)).rounded_md().child(div().relative().w(px(l.width)).h(px(l.height)).child(lines).children(boxes)).child(legend)
}

/// The one action style: every card action is one of these, with a verb label.
fn button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, color: u32) -> Stateful<Div> {
    div().id(id.into()).flex_shrink_0().px_2().py_1().rounded_md().bg(rgb(0x2b3140)).text_color(rgb(color)).text_xs().cursor_pointer().hover(|s| s.bg(rgb(0x343b4d))).child(label.into())
}

fn copy_button(id: impl Into<gpui::ElementId>, text: String, cx: &mut Context<WorkspaceView>) -> Stateful<Div> {
    button(id, "Copy", ACCENT).on_click(cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))))
}

/// Task-card trigger buttons, one per flag that is on (Map is on by default; all off → none).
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

/// Dock order under the header and Focus. Pinned aids (newest first) sit right under the task
/// they help with, then the quiz, then the glossary, which grows at every green. Settings opens
/// below the Task card so it never pushes the task off-screen. `Tasks` covers the track picker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    Tasks,
    Settings,
    Aids,
    Quiz,
    Glossary,
}
pub const DOCK: [Section; 5] = [Section::Tasks, Section::Settings, Section::Aids, Section::Quiz, Section::Glossary];

/// Task-card pointer to the quiz once the slice is green (it may be below the fold).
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
/// stays on the row's Copy button.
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

impl WorkspaceView {
    pub fn new(client: Client, mut rx: UnboundedReceiver<UiMsg>, terminal: WeakEntity<TerminalView>, cx: &mut Context<Self>) -> Self {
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
            offline: true,
            mode_label: "connecting…".into(),
            focus_text: String::new(),
            focus_busy: false,
            input: String::new(),
            input_focus: cx.focus_handle(),
            tasks: None,
            picker: None,
            glossary: GlossaryView::default(),
            quiz: None,
            connected: false,
            conn_error: None,
            aids: Aids::default(),
            practice_btn: PracticeButton::default(),
            pin_notice: PinNotice::default(),
            scroll: ScrollHandle::new(),
            scroll_to_aid: false,
            flags: Flags::default(),
            config: Config::default(),
            settings_open: crate::settings::open_by_default(),
            settings_error: None,
            mode_reason: None,
            presets: None,
            detecting: false,
        }
    }

    fn apply(&mut self, m: UiMsg, cx: &mut Context<Self>) {
        match m {
            UiMsg::Mode { offline, label, reason, .. } => {
                self.offline = offline;
                self.mode_label = label;
                self.mode_reason = reason;
            }
            UiMsg::SetFocus { text, busy } => {
                self.focus_text = text;
                self.focus_busy = busy;
            }
            UiMsg::SetTasks(t) => {
                self.aids.on_slice(&t.slice_id, &t.probe_status);
                self.tasks = Some(t);
                self.picker = None;
            }
            UiMsg::TrackPicker { tracks, allow_custom, message } => {
                self.picker = Some((tracks, allow_custom, message));
                self.tasks = None;
            }
            UiMsg::UpsertGlossary(g) => self.glossary = g,
            UiMsg::ConnectionStatus { connected, error } => {
                self.connected = connected;
                self.conn_error = error;
            }
            UiMsg::PushQuiz { quiz } => {
                self.quiz = match (quiz, self.quiz.take()) {
                    // Same quiz re-sent (e.g. reconnect): keep its order and answer state.
                    (Some(q), Some(prev)) if prev.quiz.id == q.id => Some(prev),
                    (Some(q), _) => Some(QuizState { order: shuffled(q.options.len(), seed()), quiz: q, chosen: None, result: None }),
                    (None, _) => None,
                };
            }
            UiMsg::QuizResult { quiz_id, correct, correct_index, explanation } => {
                if let Some(q) = self.quiz.as_mut().filter(|q| q.quiz.id == quiz_id) {
                    q.result = Some((correct, correct_index, explanation));
                }
            }
            UiMsg::ConfigChanged { config } => {
                self.aids.apply_config(&config);
                let font = config.ui.font.clone();
                let _ = self.terminal.update(cx, |t, cx| t.set_config_font(font.as_deref(), cx));
                self.flags = config.flags.clone();
                self.config = config;
            }
            UiMsg::PushAid { aid } => {
                self.practice_btn.on_aid(&aid);
                let title = aid.title.clone();
                if self.aids.push(aid) {
                    self.pin_notice.pinned(&title, Instant::now());
                    self.scroll_to_aid = true;
                    // Repaint when the notice expires so it goes away on its own.
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(PIN_NOTICE_TTL).await;
                        let _ = this.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                }
            }
            UiMsg::ControlResult { .. } => {}
        }
        cx.notify();
    }

    fn send(&self, m: ClientMsg) {
        self.client.send(m);
    }

    fn on_input_key(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        if self.offline {
            return;
        }
        self.pin_notice.clear();
        let k = &ev.keystroke;
        match k.key.as_str() {
            "enter" => {
                let text = std::mem::take(&mut self.input);
                if !text.trim().is_empty() {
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

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let color = if self.offline { AMBER } else { GREEN };
        let gear = button("settings-toggle", "⚙", if self.settings_open { ACCENT } else { DIM }).on_click(cx.listener(|this, _, _, cx| {
            this.settings_open = !this.settings_open;
            cx.notify();
        }));
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_color(rgb(TEXT)).font_weight(FontWeight::BOLD).child("Symbiote"))
            // Offline, the Focus region shows the daemon's own label; the pill stays short.
            .child(div().flex().items_center().gap_2().child(pill(if self.offline { "Tier 0".to_string() } else { self.mode_label.clone() }, color)).child(gear))
    }

    /// Live config view. Values change only via the file, or the operator's own "Use" click.
    fn settings_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.settings_open {
            return None;
        }
        let path = symbiote_core::config::path();
        let exists = path.exists();
        let mut c = card("Settings").child(row(div().text_color(rgb(DIM)).child("config file"), div().font_family(MONO).text_xs().child(path.display().to_string())));
        for (label, value) in crate::settings::summary(&self.config) {
            c = c.child(row(div().text_color(rgb(DIM)).child(label), value));
        }
        c = c.child(div().text_xs().text_color(rgb(DIM)).child("Features are read-only here: edit the file to change them; saves apply within a few seconds."));
        let action = if exists {
            button("config-open", "Open config file", ACCENT).on_click(cx.listener(|_, _, _, _| crate::settings::open_in_editor(&symbiote_core::config::path())))
        } else {
            button("config-create", "Create config file", ACCENT).on_click(cx.listener(|this, _, _, cx| {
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
        let live = crate::settings::LiveStatus { offline: self.offline, label: &self.mode_label, reason: self.mode_reason.as_deref() };
        let mut s = div().flex().flex_col().gap_2().pt_2().border_t_1().border_color(rgb(BORDER)).child(card_title("LLMs"));
        let default_url = symbiote_core::llm::config().url;
        for (i, r) in crate::settings::endpoint_rows(&self.config, &live, &default_url, |name| std::env::var_os(name).is_some()).into_iter().enumerate() {
            let status_color = match (r.selected, self.offline) {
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
                line = line.child(button(SharedString::from(format!("llm-use-ep-{i}")), "Use", ACCENT).on_click(cx.listener(move |this, _, _, cx| {
                    let res = symbiote_core::config::use_endpoint(&symbiote_core::config::path(), &ep);
                    symbiote_core::util::log(if res.is_ok() { "info" } else { "warn" }, "config_endpoint_selected", serde_json::json!({"endpoint": ep.id, "ok": res.is_ok()}));
                    this.settings_error = res.err().map(|e| format!("Could not select {}: {e}", ep.id));
                    cx.notify();
                })));
            }
            s = s.child(line);
        }
        let detect = button("llm-detect", if self.detecting { "Detecting…" } else { "Detect local servers" }, ACCENT).on_click(cx.listener(|this, _, _, cx| {
            if this.detecting {
                return;
            }
            this.detecting = true;
            let task = cx.background_executor().spawn(async { crate::settings::detect() });
            cx.spawn(async move |this, cx| {
                let results = task.await;
                let _ = this.update(cx, |this, cx| {
                    let configured: Vec<String> = this.config.llm.endpoints.iter().map(|e| e.id.clone()).collect();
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
                line = line.child(button(SharedString::from(format!("llm-use-{id}")), "Use", ACCENT).on_click(cx.listener(move |this, _, _, cx| {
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

    fn focus_region(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.offline {
            return div()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER))
                .text_color(rgb(DIM))
                .text_xs()
                // The daemon's offline `Mode.label` says what still works and where to connect.
                .child(self.mode_label.clone())
                .into_any_element();
        }
        let focused = self.input_focus.is_focused(window);
        let mut body = crate::markdown::render(&self.focus_text, TEXT, DIM, mono_block, cx);
        if self.focus_busy {
            body = body.child(div().text_color(rgb(DIM)).child("…"));
        }
        let placeholder = "Ask, or /hint /wait-what /mock /next /retro /drill /diagram";
        let input = div()
            .id("focus-input")
            .track_focus(&self.input_focus)
            .on_key_down(cx.listener(Self::on_input_key))
            .on_click(cx.listener(|this, _, window, _| this.input_focus.focus(window)))
            .p_2()
            .rounded_md()
            .bg(rgb(0x171a20))
            .border_1()
            .border_color(rgb(if focused { ACCENT } else { BORDER }))
            .font_family(MONO)
            .text_xs()
            .cursor_text()
            .child(if self.input.is_empty() && !focused {
                div().text_color(rgb(DIM)).child(placeholder)
            } else {
                div().text_color(rgb(TEXT)).child(format!("{}{}", self.input, if focused { "▏" } else { "" }))
            });
        card("Focus").child(body).child(input).into_any_element()
    }

    fn picker_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (tracks, allow_custom, message) = self.picker.as_ref()?;
        let mut c = card("Pick a track").child(div().text_color(rgb(DIM)).child("One project, real toolchain, verified red→green slices."));
        if let Some(m) = message {
            c = c.child(div().text_color(rgb(AMBER)).child(m.clone()));
        }
        for (i, t) in tracks.iter().enumerate() {
            let id = t.id.clone();
            c = c.child(
                div()
                    .id(("track", i))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(if t.recommended { ACCENT } else { BORDER }))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x2b3140)))
                    .on_click(cx.listener(move |this, _, _, _| this.send(ClientMsg::StartTrack { track: id.clone() })))
                    .child(div().flex().items_center().gap_2().child(div().font_weight(FontWeight::BOLD).child(t.title.clone())).children(t.recommended.then(|| pill("Recommended", ACCENT))))
                    .child(div().text_xs().text_color(rgb(DIM)).child(t.capstone_goal.clone())),
            );
        }
        if *allow_custom {
            c = c.child(div().text_xs().text_color(rgb(DIM)).child("Or describe what you want to build in the Focus input — Symbiote compiles a course for it."));
        }
        Some(c.into_any_element())
    }

    fn task_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.tasks.as_ref()?;
        let (label, color) = match t.probe_status.as_str() {
            "green" => ("GREEN", GREEN),
            "red" => ("RED", RED),
            "running" => ("RUNNING", ACCENT),
            "verifying" => ("VERIFYING", ACCENT),
            _ => ("—", DIM),
        };
        let mut c = card("Task List");
        if let Some(n) = self.pin_notice.line(Instant::now()) {
            c = c.child(div().text_xs().text_color(rgb(ACCENT)).font_weight(FontWeight::BOLD).child(n.to_string()));
        }
        if let Some(a) = &t.anchor {
            c = c.child(div().flex().flex_col().p_2().rounded_md().border_1().border_color(rgb(ACCENT)).text_xs().children(a.lines().map(|l| div().child(l.to_string()))));
        }
        if !t.capstone.is_empty() {
            c = c.child(div().text_xs().text_color(rgb(DIM)).child(format!("Ring {} · {} — {}", t.ring, t.ring_name, t.capstone)));
        }
        if !t.slice_id.is_empty() {
            c = c.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().min_w_0().font_weight(FontWeight::BOLD).child(format!("{} · {}", t.slice_id, t.goal)))
                    .child(pill(label, color).flex_shrink_0()),
            );
            if !t.target_files.is_empty() {
                c = c.child(div().text_xs().text_color(rgb(DIM)).font_family(MONO).child(format!("files: {}", t.target_files.join(", "))));
            }
            let probe = t.probe_cmd.clone();
            let term = self.terminal.clone();
            c = c.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().font_family(MONO).text_xs().text_color(rgb(TEXT)).child(probe.clone()))
                    .child(button("run-term", "Run in terminal", ACCENT).on_click(cx.listener(move |_, _, window, cx| {
                        let _ = term.update(cx, |t, cx| t.type_command(&probe, window, cx));
                    })))
                    .child(copy_button("copy", t.probe_cmd.clone(), cx)),
            );
            let next = t.steps.iter().position(|s| !s.done);
            for (i, s) in t.steps.iter().enumerate() {
                let (mark, col) = if s.done { ("✓", GREEN) } else if Some(i) == next { ("▸", ACCENT) } else { ("○", DIM) };
                c = c.child(row(div().text_color(rgb(col)).child(mark), crate::markdown::styled(&s.text, if s.done { DIM } else { TEXT }, cx)));
            }
            if !t.static_checks.is_empty() {
                let mut checks = div().flex().flex_col().gap_1();
                for (i, ch) in t.static_checks.iter().enumerate() {
                    let col = match ch.status.as_str() {
                        "pass" => GREEN,
                        "fail" => RED,
                        "running" => ACCENT,
                        _ => DIM,
                    };
                    checks = checks.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(div().font_family(MONO).text_color(rgb(col)).child(ch.status.clone()))
                            .child(div().flex_1().min_w_0().text_color(rgb(DIM)).child(check_label(&ch.cmd).to_string()))
                            .child(copy_button(("copy-check", i), ch.cmd.clone(), cx)),
                    );
                    if !ch.output_head.is_empty() {
                        checks = checks.child(mono_block(&ch.output_head.lines().take(6).collect::<Vec<_>>().join("\n")));
                    }
                }
                c = c.child(checks);
            }
        }
        if let Some(h) = &t.hint {
            c = c.child(div().flex().flex_col().gap_1().p_2().rounded_md().bg(rgb(0x2a2416)).child(div().text_xs().text_color(rgb(AMBER)).font_weight(FontWeight::BOLD).child("HINT")).child(h.clone()));
        }
        if let Some(p) = &t.stderr_pointer {
            c = c.child(mono_block(p));
        }
        for e in &t.lsp_errors {
            c = c.child(div().text_xs().font_family(MONO).text_color(rgb(AMBER)).child(format!("nvim lsp · {e}")));
        }
        if let Some(l) = &t.lesson {
            c = c.child(div().text_xs().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child("SHAPE")).child(mono_block(l));
        }
        if let Some(n) = &t.notice {
            c = c.child(div().text_color(rgb(AMBER)).child(n.clone()));
        }
        if let Some(p) = quiz_pointer(&t.probe_status, self.quiz.as_ref().map(|q| q.result.is_some())) {
            c = c.child(div().p_1().rounded_md().border_1().border_color(rgb(ACCENT)).text_color(rgb(ACCENT)).font_weight(FontWeight::BOLD).child(p));
        }
        if let Some(r) = review_line(t.due_items, t.open_misconceptions) {
            c = c.child(div().text_xs().text_color(rgb(DIM)).child(r));
        }
        c = c.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(button("run-probe", "Run probe", ACCENT).on_click(cx.listener(|this, _, _, _| this.send(ClientMsg::RunProbe))))
                // Not tied to the input bar, so these work in Tier 0. Empty while both flags are off.
                .children(task_buttons(&self.flags, !t.slice_id.is_empty()).into_iter().map(|(label, msg)| {
                    let is_practice = matches!(msg, ClientMsg::Practice { .. });
                    if is_practice && self.practice_btn.waiting(Instant::now()) {
                        // No click handler: disabled until the practice aid lands or the wait times out.
                        return button(label, "Working…", DIM).cursor_default();
                    }
                    button(label, label, ACCENT).on_click(cx.listener(move |this, _, _, cx| {
                        if is_practice {
                            if !this.practice_btn.click(Instant::now()) {
                                return;
                            }
                            // Repaint when the wait expires so the button comes back on its own.
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(PRACTICE_WAIT).await;
                                let _ = this.update(cx, |_, cx| cx.notify());
                            })
                            .detach();
                            cx.notify();
                        }
                        this.send(msg.clone());
                    }))
                })),
        );
        Some(c.into_any_element())
    }

    fn glossary_card(&self) -> AnyElement {
        let g = &self.glossary;
        let mut c = card("Glossary & Speech");
        let section = |t: &str| div().text_xs().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(t.to_uppercase());
        // "This slice": vocabulary shown from slice start. "Earned": terms + story, added at green.
        c = c.child(section("This slice"));
        if g.trigger_words.is_empty() && g.say_this_not_that.is_empty() {
            c = c.child(div().text_color(rgb(DIM)).child("Words to use appear here when a slice starts."));
        }
        if !g.trigger_words.is_empty() {
            c = c.child(div().flex().flex_wrap().gap_1().children(g.trigger_words.iter().map(|w| pill(w.clone(), ACCENT))));
        }
        for s in &g.say_this_not_that {
            c = c.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(row(div().text_color(rgb(RED)).child("Not:"), div().text_color(rgb(DIM)).child(format!("“{}”", s.avoid))))
                    .child(row(div().text_color(rgb(GREEN)).child("Say:"), format!("“{}”", s.say))),
            );
        }
        c = c.child(section("Earned"));
        if g.terms.is_empty() && g.story.is_none() {
            c = c.child(div().text_color(rgb(DIM)).child("Terms are earned: they appear here when a slice goes green."));
        }
        if let Some(story) = &g.story {
            c = c.child(div().flex().flex_col().gap_1().child(div().text_xs().text_color(rgb(DIM)).child("Latest story")).child(div().italic().child(story.clone())));
        }
        for e in &g.terms {
            let mut row = div().flex().flex_col().child(div().child(div().font_weight(FontWeight::BOLD).child(format!("{}: ", e.term))).child(div().text_color(rgb(TEXT)).child(e.definition.clone())));
            if !e.avoid.is_empty() {
                row = row.child(div().text_xs().text_color(rgb(DIM)).child(format!("avoid: {}", e.avoid.join(", "))));
            }
            c = c.child(row);
        }
        c.into_any_element()
    }

    fn quiz_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let q = self.quiz.as_ref()?;
        let title = match q.quiz.kind.as_str() {
            "review" => "Review",
            "warmup" => "Warmup",
            _ => "Drill",
        };
        let mut c = card(title);
        if !q.quiz.concept.is_empty() {
            c = c.child(div().text_xs().text_color(rgb(DIM)).child(format!("concept · {}", q.quiz.concept)));
        }
        if let Some(p) = &q.quiz.prompt {
            c = c.child(row(div().text_color(rgb(ACCENT)).child("Do:"), p.clone()));
        }
        c = c.child(div().font_weight(FontWeight::BOLD).child(q.quiz.question.clone()));
        for (pos, &orig) in q.order.iter().enumerate() {
            let text = q.quiz.options[orig].clone();
            let mut opt = div().id(("opt", pos)).p_2().rounded_md().border_1().child(text);
            opt = match &q.result {
                Some((_, right, _)) if orig == *right => opt.border_color(rgb(GREEN)).text_color(rgb(GREEN)),
                Some(_) if q.chosen == Some(orig) => opt.border_color(rgb(RED)).text_color(rgb(RED)),
                Some(_) => opt.border_color(rgb(BORDER)).text_color(rgb(DIM)),
                None => {
                    let id = q.quiz.id.clone();
                    opt.border_color(rgb(BORDER)).cursor_pointer().hover(|s| s.bg(rgb(0x2b3140))).on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(q) = this.quiz.as_mut().filter(|q| q.result.is_none() && q.chosen.is_none()) {
                            q.chosen = Some(orig);
                            this.send(ClientMsg::QuizAnswer { quiz_id: id.clone(), choice: orig });
                            cx.notify();
                        }
                    }))
                }
            };
            c = c.child(opt);
        }
        if let Some((correct, _, expl)) = &q.result {
            c = c.child(div().text_color(rgb(if *correct { GREEN } else { AMBER })).child(if *correct { "Correct." } else { "Not quite — the green one holds." }));
            if let Some(e) = expl {
                c = c.child(div().text_color(rgb(DIM)).child(e.clone()));
            }
            c = c.child(button("advance", "Continue →", ACCENT).on_click(cx.listener(|this, _, _, _| this.send(ClientMsg::Advance))));
        }
        Some(c.into_any_element())
    }

    /// Pinned ephemeral aids. Drill answers stay local (`Aids::answer`); nothing is sent to the daemon.
    fn aid_cards(&self, diagram_w: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        // Newest first: the aid just asked for is the one under the Task card.
        for (i, p) in self.aids.pinned().iter().rev().enumerate() {
            let id = p.aid.id.clone();
            let mut right = div().flex().items_center().gap_2();
            if is_practice(&p.aid.body) {
                right = right.child(pill("practice", AMBER));
            }
            right = right.child(button("dismiss", "×", DIM).on_click(cx.listener({
                let id = id.clone();
                move |this, _, _, cx| {
                    this.aids.dismiss(&id);
                    cx.notify();
                }
            })));
            let header = div().flex().items_center().justify_between().gap_2().child(card_title(&p.aid.title).flex_1().min_w_0()).child(right.flex_shrink_0());
            let mut c = card_shell().id(("aid", i)).child(header);
            match &p.aid.body {
                AidBody::Steps(steps) => {
                    for (n, s) in steps.iter().enumerate() {
                        c = c.child(row(div().text_color(rgb(ACCENT)).child(format!("{}.", n + 1)), crate::markdown::styled(s, TEXT, cx)));
                    }
                }
                AidBody::Diagram(g) => {
                    let l = diagram::layout(g, diagram_w);
                    // Over the node cap (or nothing to draw) the text lines stay the fallback.
                    c = c.child(if l.too_big || l.nodes.is_empty() { mono_block(&diagram_lines(g).join("\n")) } else { diagram_view(&l) });
                }
                AidBody::Drill(q) => {
                    c = c.child(div().font_weight(FontWeight::BOLD).child(q.question.clone()));
                    if is_practice(&p.aid.body) {
                        c = c.child(div().text_xs().text_color(rgb(DIM)).child(PRACTICE_NOTE));
                    }
                    if assistant_written(&p.aid) {
                        c = c.child(div().text_xs().text_color(rgb(AMBER)).child(ASSISTANT_NOTE));
                    }
                    for (pos, &orig) in p.order.iter().enumerate() {
                        let mut opt = div().id(("opt", pos)).p_2().rounded_md().border_1().child(q.options[orig].clone());
                        opt = match p.practice {
                            Some(_) if orig == q.answer_index => opt.border_color(rgb(GREEN)).text_color(rgb(GREEN)),
                            Some(r) if r.chosen == orig => opt.border_color(rgb(RED)).text_color(rgb(RED)),
                            Some(_) => opt.border_color(rgb(BORDER)).text_color(rgb(DIM)),
                            None => {
                                let id = id.clone();
                                opt.border_color(rgb(BORDER)).cursor_pointer().hover(|s| s.bg(rgb(0x2b3140))).on_click(cx.listener(move |this, _, _, cx| {
                                    if this.aids.answer(&id, orig).is_some() {
                                        cx.notify();
                                    }
                                }))
                            }
                        };
                        c = c.child(opt);
                    }
                    if let Some(r) = p.practice {
                        c = c.child(div().text_color(rgb(if r.correct { GREEN } else { AMBER })).child(if r.correct { "Correct." } else { "Not quite — the green one holds." }));
                        if let Some(e) = &q.explanation {
                            c = c.child(div().text_color(rgb(DIM)).child(e.clone()));
                        }
                    }
                }
            }
            out.push(c.into_any_element());
        }
        out
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus_region(window, cx);
        // The workspace is 40% of the window (main.rs); minus root, card and diagram padding.
        let diagram_w = (f32::from(window.viewport_size().width) * 0.4 - 80.0).max(160.0);
        let mut dock: Vec<AnyElement> = vec![];
        let mut first_aid = None;
        for s in DOCK {
            match s {
                Section::Tasks => dock.extend(self.picker_card(cx).into_iter().chain(self.task_card(cx))),
                Section::Settings => dock.extend(self.settings_card(cx).map(IntoElement::into_any_element)),
                // Empty while `generative_aids` is off.
                Section::Aids => {
                    first_aid = (!self.aids.pinned().is_empty()).then_some(dock.len());
                    dock.extend(self.aid_cards(diagram_w, cx));
                }
                Section::Quiz => dock.extend(self.quiz_card(cx)),
                Section::Glossary => dock.push(self.glossary_card()),
            }
        }
        let mut root = div()
            .id("workspace")
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .p_3()
            .bg(rgb(PANEL))
            .text_color(rgb(TEXT))
            .text_sm()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            // Any click in the pane is the "next user action" that retires the pin notice.
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                if this.pin_notice.clear() {
                    cx.notify();
                }
            }))
            .child(self.header(cx))
            .child(focus);
        // Root children before the dock: header, Focus, and the connection line when shown.
        let mut before_dock = 2;
        if !self.connected {
            let message = self.conn_error.clone().unwrap_or_else(|| "Starting the symbiote daemon…".into());
            root = root.child(div().text_color(rgb(AMBER)).child(message));
            before_dock += 1;
        }
        if let Some(i) = first_aid.filter(|_| std::mem::take(&mut self.scroll_to_aid)) {
            // Newest card is first in the Aids section; scroll the minimum to show it.
            self.scroll.scroll_to_item(before_dock + i);
        }
        root.children(dock)
    }
}

#[cfg(test)]
mod tests {
    use super::{check_label, quiz_pointer, review_line, shuffled, task_buttons, Section, DOCK};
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
    fn dock_keeps_task_first_then_aids_quiz_glossary() {
        assert_eq!(DOCK, [Section::Tasks, Section::Settings, Section::Aids, Section::Quiz, Section::Glossary]);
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
