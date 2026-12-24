//! Collaborative Workspace, UX direction C ("split instrument"). The right pane (`Render`):
//! header, a full-width status band filled by the probe result, the task, the graded quiz, a
//! glossary chip strip, and the Focus reply and input at the bottom. The drawer (`drawer`), which
//! main.rs puts under the terminal: an always-visible tab bar (Map · Help · Practice · Probe) and
//! a collapsible body. The Probe tab holds the Probe session: a second shell, spawned on the first
//! Run probe, that the band's Run probe types into instead of the learner's terminal. Not a chat log — every object is replaced in place by typed daemon messages.

use crate::aid::PRACTICE_WAIT;
use crate::client::Client;
use crate::terminal::TerminalView;
use crate::aid::DrawerTab;
use crate::view::{AidBodyView, AidCardView, Button, DrawerCard, FocusView, OptionState, OptionView, ResultView, Tone, UiState, PROBE_WAIT};
use futures::channel::mpsc::UnboundedReceiver;
use futures::StreamExt;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use crate::app_menu::CloseModal;
use crate::effects::{self, rgba_of};
use gpui::{div, prelude::*, px, rgb, rgba, AnyElement, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton, SharedString, Stateful, WeakEntity, Window};
use symbiote_core::model::*;

// Neutral graphite; colour only for state (docs/UX-BRIEF.md "Visual system").
const PANEL: u32 = 0x1c1d21;
pub(crate) const RULE: u32 = 0x2a2c31;
pub(crate) const CODE: u32 = 0x161719;
pub(crate) const HOVER: u32 = 0x34363c;
pub(crate) const TEXT: u32 = 0xe6e4df;
pub(crate) const DIM: u32 = 0x9a9890;
pub(crate) const RED: u32 = 0xe5484d;
const BAND_RED: u32 = 0xb4232a;
/// Darker than GREEN so white mono text on the band passes 4.5:1.
const BAND_GREEN: u32 = 0x1f7a4d;
pub(crate) const GREEN: u32 = 0x30a46c;
pub(crate) const AMBER: u32 = 0xf0b429;
pub(crate) const ASSISTANT: u32 = 0x7c8cff;
const WHITE: u32 = 0xffffff;
pub(crate) const MONO: &str = "Menlo";
/// The three UI text sizes.
const SM: f32 = 13.0;
pub(crate) const MD: f32 = 15.0;
pub(crate) const LG: f32 = 20.0;
/// Right pane width; the terminal and its drawer take the rest of the window.
pub const PANE_W: f32 = 520.0;
/// Drawer tab bar height (plus its 1 px top rule): always shown, so always taken from the terminal.
pub const DRAWER_BAR_H: f32 = 32.0;
/// Drawer body height when expanded; the tab bar above it is always shown.
pub const DRAWER_BODY_H: f32 = 340.0;

pub(crate) fn hex(t: Tone) -> u32 {
    match t {
        Tone::Text => TEXT,
        Tone::Dim => DIM,
        Tone::Assistant => ASSISTANT,
        Tone::Red => RED,
        Tone::Green => GREEN,
        Tone::Amber => AMBER,
    }
}

/// Status band (tint, text) by probe tone. The band is mostly see-through (`BAND_TINT` of its
/// colour), so its text is light on every tone.
fn band_colors(t: Tone) -> (u32, u32) {
    match t {
        Tone::Red => (BAND_RED, WHITE),
        Tone::Green => (BAND_GREEN, WHITE),
        Tone::Amber => (AMBER, WHITE),
        _ => (RULE, TEXT),
    }
}

/// How much of the band's colour shows: a little, so the neon word carries the state.
const BAND_TINT: f32 = 0.18;

/// The status word's neon: (colour, flickering). A failing probe is the alarm; passing and
/// working glow steady; "Not run yet" is plain text.
fn band_neon(t: Tone) -> Option<(u32, bool)> {
    match t {
        Tone::Red => Some((RED, true)),
        Tone::Green => Some((GREEN, false)),
        Tone::Amber => Some((AMBER, false)),
        _ => None,
    }
}

/// Redraw interval while the failing word flickers: the flicker is computed from the clock in
/// the shader, so ~12 redraws a second are enough (every frame cost 20-30% CPU on neon-banners).
const SIZZLE_TICK: std::time::Duration = std::time::Duration::from_millis(80);
/// Below this window height the task card drops what repeats or can wait (Next:, files, Part)
/// and tightens, so a slice still fits at the 1120×640 minimum (replay gallery, 2026-12-14).
const SHORT_H: f32 = 760.0;
/// How often a still flicker or scene checks whether Reduce Motion was turned off.
pub const REDUCE_POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// Switch for a Settings toggle: flat track, square-ish knob (small radii, per the visual style).
fn switch(on: bool) -> Div {
    let track = div().flex().items_center().w(px(30.0)).h(px(16.0)).p(px(2.0)).rounded(px(3.0)).bg(rgb(if on { GREEN } else { RULE }));
    track.when(on, |t| t.justify_end()).child(div().w(px(12.0)).h(px(12.0)).rounded(px(2.0)).bg(rgb(TEXT)))
}

/// Restyle an action for the status band: a translucent dark chip that works on any band colour.
/// Background only: `button()` already set the hover style, and GPUI panics if a div gets a second
/// one ("hover style already set").
fn on_band(b: Stateful<Div>) -> Stateful<Div> {
    b.bg(rgba(0x0000_0033))
}

pub struct WorkspaceView {
    /// The pane's middle and the Focus reply: sized never to scroll; `overflow_probe` logs when they do.
    middle_scroll: gpui::ScrollHandle,
    reply_scroll: gpui::ScrollHandle,
    overflowing: [Rc<Cell<bool>>; 2],
    client: Client,
    terminal: WeakEntity<TerminalView>,
    /// The Probe session's root and env (the learner's shell's, so the same zsh hooks report it).
    pub(crate) probe_env: (PathBuf, HashMap<String, String>),
    /// The Probe session: `None` until the first Run probe; dropped with the window.
    probe: Option<Entity<TerminalView>>,
    /// What the daemon has sent; the `view_*` fns turn it into what the painters below draw.
    pub(crate) s: UiState,
    input: String,
    input_focus: FocusHandle,
    /// The open modal and when it opened (for the fade-in); `None` = the working view.
    modal: Option<(Modal, Instant)>,
    modal_focus: FocusHandle,
    /// Where focus was before the modal took it; it goes back there on close.
    modal_return: Option<FocusHandle>,
    /// Last "Create config file" / "Use" / toggle failure, shown in Settings.
    pub(crate) settings_error: Option<String>,
    /// Last "Detect" result; `None` until the operator clicks Detect.
    presets: Option<Vec<crate::settings::Row>>,
    detecting: bool,
    /// The floating map card's place, size and view (map_card.rs).
    pub(crate) map: crate::map_card::MapCard,
    /// Keyboard focus for the map card's shortcuts; taken when the card is clicked.
    pub(crate) map_keys: FocusHandle,
    /// Where focus was before a click on the map card took it; it goes back when the card hides.
    pub(crate) map_return: Option<FocusHandle>,
    /// The folder holding one folder per track (home.rs); `None` = switching is off here.
    pub(crate) home: Option<PathBuf>,
    /// Choose Track's started folders and bundled tracks, read from disk when it opens.
    shelf: (Vec<TrackInfo>, Vec<(String, symbiote_core::home::Progress)>),
    /// The running track's short name for the header link; `None` until a track runs here.
    track_label: Option<String>,
    /// The Courses window's custom courses (home.rs), read from disk when it opens or changes.
    courses: Vec<(String, symbiote_core::home::Course, Option<symbiote_core::home::Progress>)>,
    /// Redraw ticks while the band's word flickers (see `render`); `None` when it doesn't.
    sizzle: Option<gpui::Task<()>>,
    /// The Courses window's one text field: the new course's brief, or a course being renamed.
    course_edit: Option<(CourseEdit, String)>,
    /// The message being typed on the capstone board; kept when its window closes.
    pub(crate) board_input: String,
    /// What the last button on the board did, when the board itself can't show it.
    pub(crate) board_note: Option<String>,
    /// The challenges window (challenges.rs).
    pub(crate) challenges: crate::challenges::ChallengesWindow,
    /// The reference's search field and scrolling (reference.rs).
    pub(crate) reference: crate::reference::ReferencePane,
    /// The last click on the Pair switch that could not be saved.
    pub(crate) pair_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum CourseEdit {
    New,
    Rename(String),
}

pub(crate) enum LineKey {
    Enter,
    Edited,
    Pass,
}

/// One-line text editing shared by the Focus input and the Courses fields.
pub(crate) fn line_key(buf: &mut String, k: &gpui::Keystroke, cx: &mut Context<WorkspaceView>) -> LineKey {
    match k.key.as_str() {
        "enter" => return LineKey::Enter,
        "backspace" if k.modifiers.alt || k.modifiers.platform => buf.clear(),
        "backspace" => {
            buf.pop();
        }
        "escape" => buf.clear(),
        "v" if k.modifiers.platform => {
            if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                buf.push_str(&t.replace('\n', " "));
            }
        }
        _ if k.modifiers.platform || k.modifiers.control => return LineKey::Pass,
        _ => match &k.key_char {
            Some(c) => buf.push_str(c),
            None => return LineKey::Pass,
        },
    }
    LineKey::Edited
}

/// Asks main.rs to show the track in `folder` (under the home), opening its session first if
/// needed, then to send `start` to that track's daemon. Never handled by this pane itself.
pub struct SwitchTrack {
    pub folder: String,
    pub start: Option<ClientMsg>,
}

impl gpui::EventEmitter<SwitchTrack> for WorkspaceView {}

/// A goal-framed view over the working layout: the app fades and frosts under a centred card.
/// The learner opens every modal themselves (gear, ⌘, , Choose a track); nothing opens one on them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modal {
    Settings(Section),
    Tracks,
    /// Custom courses: create, open, rename, show in Finder, start over, archive / restore.
    Courses,
    /// The capstone board, `CAPSTONE.md` (board.rs).
    Capstone,
    /// Interview problems by topic (challenges.rs).
    Challenges,
    /// The reference, larger than the drawer's tab (reference.rs).
    Reference,
    About,
    /// The glossary, on this page of earned terms.
    Glossary(usize),
    /// The checkpoint quiz (drill, warmup or review).
    Quiz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    General,
    Appearance,
    Assistant,
    Features,
    Terminal,
}

const SECTIONS: [(Section, &str); 5] = [(Section::General, "General"), (Section::Appearance, "Appearance"), (Section::Assistant, "Assistant"), (Section::Features, "Features"), (Section::Terminal, "Terminal")];
/// Settings ▸ Appearance: each look, its name, and one line on what it is.
fn look_rows() -> [(symbiote_core::model::Look, &'static str, &'static str); 3] {
    use symbiote_core::model::Look;
    [
        (Look::Cafe, "Café window", "A street at dusk behind glass. The default."),
        (Look::Holiday, "Holiday window", "Christmas lights and snow behind a frosting window."),
        (Look::SeeThrough, "See-through", "Your desktop, blurred, behind the panes."),
    ]
}

/// The modal card: fixed, so every section is laid out to fit without scrolling.
const MODAL_W: f32 = 760.0;
const MODAL_H: f32 = 500.0;
/// Modal fade-in, seconds.
const MODAL_FADE: f32 = 0.18;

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
pub(crate) fn card_title(title: &str) -> Div {
    div().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(title.to_string())
}

fn card_shell() -> Div {
    div().flex().flex_col().gap_2().p_3().border_1().border_color(rgb(RULE)).rounded_md()
}

/// A label + wrapping text row. Flex children default to min-width:auto, which stops
/// text from wrapping; min_w_0 lets the text column shrink and wrap.
pub(crate) fn row(lead: impl IntoElement, text: impl IntoElement) -> Div {
    div().flex().gap_2().child(div().flex_shrink_0().child(lead)).child(div().flex_1().min_w_0().child(text))
}

pub(crate) fn pill(text: impl Into<SharedString>, color: u32) -> Div {
    div().px_2().py(px(1.0)).rounded_md().border_1().border_color(rgb(color)).text_color(rgb(color)).font_weight(FontWeight::BOLD).child(text.into())
}

pub(crate) fn mono_block(text: &str) -> Div {
    div().flex().flex_col().p_2().bg(rgb(CODE)).rounded_md().font_family(MONO).text_xs().children(text.lines().map(|l| div().child(if l.is_empty() { " ".to_string() } else { l.to_string() })))
}

/// A zero-size child of a scroll region that logs `pane_overflow` when the region starts or
/// stops needing to scroll. Phase 3 sized the pane so it never should; the replay gallery fails
/// on any `"overflow":true` (scripts/replay-gallery.py). Runs at prepaint, after the parent's
/// layout set `max_offset` for this frame.
fn overflow_probe(region: &'static str, handle: gpui::ScrollHandle, was: Rc<Cell<bool>>) -> impl IntoElement {
    gpui::canvas(
        move |_, _, _| {
            let by = f32::from(handle.max_offset().height);
            let now = by > 1.0;
            if now != was.replace(now) {
                symbiote_core::util::log(if now { "warn" } else { "info" }, "pane_overflow", serde_json::json!({"region": region, "overflow": now, "by_px": by.round()}));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// Edge colour by kind: `calls` bright, `imports` dim, anything else fainter. Not state, so grey.
pub(crate) fn edge_color(kind: &str) -> u32 {
    match kind {
        "calls" => TEXT,
        "imports" => DIM,
        _ => 0x5c5e64,
    }
}

/// The one action style: every action is one of these, with a verb label.
pub(crate) fn button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, color: u32) -> Stateful<Div> {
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

/// The task card's quiz line once the slice is green (beside the button that opens the quiz).
/// `quiz`: `None` = no quiz, `Some(answered)`.
pub fn quiz_pointer(probe_status: &str, quiz: Option<bool>) -> Option<&'static str> {
    match (probe_status, quiz) {
        ("green", Some(false)) => Some("Quiz ready"),
        ("green", Some(true)) => Some("Quiz answered"),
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
    pub fn new(client: Client, mut rx: UnboundedReceiver<UiMsg>, terminal: WeakEntity<TerminalView>, probe_env: (PathBuf, HashMap<String, String>), home: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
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
            // The look from the config file until the daemon sends the effective config, so a
            // See-through user doesn't get a café frame at launch.
            s: UiState { config: symbiote_core::config::load(&symbiote_core::config::path()).unwrap_or_default(), ..Default::default() },
            input: String::new(),
            input_focus: cx.focus_handle(),
            modal: crate::settings::open_by_default().then(|| (Modal::Settings(Section::General), Instant::now())),
            modal_focus: cx.focus_handle(),
            modal_return: None,
            settings_error: None,
            presets: None,
            detecting: false,
            map: crate::map_card::MapCard::restored(),
            map_keys: cx.focus_handle(),
            map_return: None,
            middle_scroll: gpui::ScrollHandle::new(),
            reply_scroll: gpui::ScrollHandle::new(),
            overflowing: Default::default(),
            home,
            shelf: Default::default(),
            track_label: None,
            courses: vec![],
            course_edit: None,
            board_input: String::new(),
            board_note: None,
            challenges: Default::default(),
            reference: crate::reference::ReferencePane::new(cx),
            pair_error: None,
            sizzle: None,
        }
    }

    /// A new custom course from `brief`: its own fresh folder (home.rs), then main.rs opens it and
    /// sends the brief to its daemon, which generates the course.
    fn create_course(&mut self, brief: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(home) = self.home.clone() else { return };
        match symbiote_core::home::new_course(&home, &brief) {
            Ok(folder) => {
                self.course_edit = None;
                self.close_modal(window, cx);
                symbiote_core::util::log("info", "track_switch_requested", serde_json::json!({"from": self.current_folder(), "to": folder, "custom": true}));
                cx.emit(SwitchTrack { folder, start: Some(ClientMsg::Input { text: brief }) });
            }
            Err(e) => {
                symbiote_core::util::log("error", "course_create_failed", serde_json::json!({"error_type": "io", "message": e.to_string()}));
                self.settings_error = Some(format!("Could not create the course folder: {e}"));
            }
        }
    }

    /// Change one course's record (rename, archive, restore) and re-read the list.
    fn update_course(&mut self, folder: &str, event: &str, f: impl FnOnce(&mut symbiote_core::home::Course)) {
        let Some(home) = &self.home else { return };
        let Some(mut c) = self.courses.iter().find(|(f, _, _)| f == folder).map(|(_, c, _)| c.clone()) else { return };
        f(&mut c);
        match symbiote_core::home::save_course(&home.join(folder), &c) {
            Ok(()) => symbiote_core::util::log("info", event, serde_json::json!({"folder": folder})),
            Err(e) => {
                symbiote_core::util::log("error", "course_update_failed", serde_json::json!({"error_type": "io", "message": e.to_string(), "folder": folder}));
                self.settings_error = Some(format!("Could not save the course: {e}"));
            }
        }
        self.courses = symbiote_core::home::courses(home);
    }

    fn on_course_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.modal, Some((Modal::Capstone, _))) {
            return self.on_board_key(ev, cx);
        }
        if self.modal_is(Modal::Reference) {
            return self.on_reference_key(ev, window, cx);
        }
        let Some((edit, mut buf)) = self.course_edit.take() else { return };
        let key = line_key(&mut buf, &ev.keystroke, cx);
        match key {
            LineKey::Enter => match edit {
                CourseEdit::New if !buf.trim().is_empty() && !self.s.offline => return self.create_course(buf.trim().to_string(), window, cx),
                CourseEdit::Rename(folder) => {
                    let title = Some(buf.trim().to_string()).filter(|t| !t.is_empty());
                    self.update_course(&folder, "course_renamed", |c| c.title = title);
                }
                CourseEdit::New => self.course_edit = Some((edit, buf)),
            },
            LineKey::Edited => self.course_edit = Some((edit, buf)),
            LineKey::Pass => {
                self.course_edit = Some((edit, buf));
                return;
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// This window's track folder name under the home, if it shows one.
    pub(crate) fn current_folder(&self) -> Option<String> {
        let root = &self.probe_env.0;
        match &self.home {
            Some(h) if h != root => root.file_name().map(|n| n.to_string_lossy().to_string()),
            Some(_) => None,
            // Switching off: the single-track root itself, named by its track.
            None => self.shelf.1.first().map(|(f, _)| f.clone()),
        }
    }

    /// Re-read the tracks and every started folder's progress (small files; on open only).
    fn refresh_shelf(&mut self) {
        let root = self.probe_env.0.clone();
        let started = match &self.home {
            Some(h) => symbiote_core::home::started(h),
            None => symbiote_core::home::progress(&root).map(|p| vec![(p.track.clone(), p)]).unwrap_or_default(),
        };
        self.track_label = symbiote_core::home::progress(&root).map(|p| p.title.split(" · ").next().unwrap_or(&p.title).to_string());
        self.shelf = (symbiote_core::track::list_tracks(), started);
    }

    /// A track row was picked: the current one just closes the window; another one is shown by
    /// main.rs (SwitchTrack). Rows are not clickable while switching is off.
    fn pick_track(&mut self, folder: String, start: Option<ClientMsg>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_modal(window, cx);
        if self.current_folder().as_deref() == Some(folder.as_str()) {
            return;
        }
        symbiote_core::util::log("info", "track_switch_requested", serde_json::json!({"from": self.current_folder(), "to": folder}));
        cx.emit(SwitchTrack { folder, start });
    }

    fn apply(&mut self, m: UiMsg, cx: &mut Context<Self>) {
        if let UiMsg::ConfigChanged { config } = &m {
            let font = config.ui.font.clone();
            let _ = self.terminal.update(cx, |t, cx| t.set_config_font(font.as_deref(), cx));
            if let Some(p) = &self.probe {
                p.update(cx, |t, cx| t.set_config_font(font.as_deref(), cx));
            }
        }
        let first_task = matches!(m, UiMsg::SetTasks(_)) && self.track_label.is_none();
        self.s.apply(m);
        if matches!(self.modal, Some((Modal::Challenges, _))) {
            self.refresh_challenges();
        }
        if first_task {
            self.refresh_shelf();
        }
        cx.notify();
    }

    pub(crate) fn send(&self, m: ClientMsg) {
        self.client.send(m);
    }

    /// The probe status this pane shows ("green", "red", "running", "verifying", or "" before a run).
    pub fn probe_status(&self) -> String {
        self.s.tasks.as_ref().map_or_else(|| self.s.challenge_status().to_string(), |t| t.probe_status.clone())
    }

    /// The look from the effective config.
    pub fn look(&self) -> symbiote_core::model::Look {
        self.s.config.ui.look
    }

    /// main.rs: this pane went out of sight. Its flicker stops ticking (`render` restarts it).
    pub fn hidden(&mut self) {
        self.sizzle = None;
    }

    /// main.rs, after a switch: e.g. StartTrack for the track just opened.
    pub fn send_to_daemon(&self, m: ClientMsg) {
        self.client.send(m);
    }

    fn on_input_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.s.offline {
            return;
        }
        let mut input = std::mem::take(&mut self.input);
        let key = line_key(&mut input, &ev.keystroke, cx);
        match key {
            LineKey::Enter if input.trim().is_empty() => {}
            // No track here: the text is a course brief; that course gets its own folder.
            LineKey::Enter if self.s.picker.is_some() && self.home.is_some() && !input.starts_with('/') => self.create_course(input, window, cx),
            LineKey::Enter => {
                self.s.submitted(&input);
                self.send(ClientMsg::Input { text: input });
            }
            LineKey::Edited => self.input = input,
            LineKey::Pass => {
                self.input = input;
                return;
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A daemon button: its local effect (`UiState::clicked`), then the message. Disabled ones
    /// get no click handler. Run probe runs in the Probe session instead (`run_probe`).
    pub(crate) fn action(&self, b: Button, color: u32, cx: &mut Context<Self>) -> Stateful<Div> {
        let el = button(b.id, b.label, color);
        let el = if effects::is_cafe(cx) { effects::lift(el) } else { el };
        if !b.enabled {
            // Disabled until the practice aid lands / the probe run is picked up, or the wait times out.
            return el.text_color(rgb(DIM)).cursor_default();
        }
        let msg = b.msg;
        el.on_click(cx.listener(move |this, _, window, cx| this.press(&msg, window, cx)))
    }

    /// A click on an enabled daemon button.
    fn press(&mut self, msg: &ClientMsg, window: &mut Window, cx: &mut Context<Self>) {
        if !self.s.clicked(msg, Instant::now()) {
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
            ClientMsg::RunProbe => self.run_probe(window, cx),
            _ => self.send(msg.clone()),
        }
    }

    /// The Practice tab's topic buttons. A click while a drill is on its way does nothing.
    fn topic_row(&self, topics: &[String], enabled: bool, cx: &mut Context<Self>) -> Div {
        let mut row = div().flex().flex_wrap().items_center().gap_1().child(div().text_color(rgb(DIM)).mr_1().child("Topic"));
        for (i, t) in topics.iter().enumerate() {
            let el = button(("practice-topic", i), t.clone(), if enabled { TEXT } else { DIM });
            let el = if effects::is_cafe(cx) { effects::lift(el) } else { el };
            let msg = ClientMsg::Practice { topic: Some(t.clone()) };
            row = row.child(el.on_click(cx.listener(move |this, _, window, cx| this.press(&msg, window, cx))));
        }
        row
    }

    /// Run probe: types the probe into the Probe session, spawning it on first use (same env and
    /// hooks as the learner's shell, cwd = project root), so the daemon sees the run through the
    /// zsh hook. Never focuses that shell, opens the drawer or touches the learner's terminal. If
    /// the session has no PTY, or the lesson is model-written (it must run in the daemon's
    /// sandbox), the daemon runs the probe itself (`ClientMsg::RunProbe`).
    fn run_probe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.s.tasks.as_ref().is_some_and(|t| t.sandboxed) {
            return self.send(ClientMsg::RunProbe);
        }
        let Some(cmd) = self.s.tasks.as_ref().map(|t| t.probe_cmd.clone()).filter(|c| !c.is_empty()) else { return };
        if !self.run_in_probe(&cmd, window, cx) {
            self.send(ClientMsg::RunProbe);
        }
    }

    /// Types `cmd` into the Probe session, spawning it on first use. `false`: it has no PTY.
    pub(crate) fn run_in_probe(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
        probe.update(cx, |t, cx| t.run_in_background(cmd, cx))
    }

    /// The project this pane shows.
    pub(crate) fn root(&self) -> &std::path::Path {
        &self.probe_env.0
    }

    fn header(&self, short: bool, cx: &mut Context<Self>) -> Div {
        let settings_on = matches!(self.modal, Some((Modal::Settings(_), _)));
        let gear = button("settings-toggle", "⚙", if settings_on { TEXT } else { DIM }).on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Settings(Section::General), window, cx)));
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .when(short, |d| d.py_1())
            .when(!short, |d| d.py_2())
            // Five links in 520 px: the track name and the capstone count give way first.
            .child(div().flex().flex_1().min_w_0().items_center().gap_2().child(div().flex_none().text_color(rgb(TEXT)).font_weight(FontWeight::BOLD).child("Symbiote")).children(self.track_link(cx)).children(self.board_link(cx)).children(self.challenges_link(cx)).child(self.reference_link(cx)))
            .child(gear)
    }

    /// Settings, one section at a time. Values change via the file, or the operator's own
    /// clicks here: "Use" (an endpoint) and the feature toggles, both written to the file.
    fn settings_section(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let path = symbiote_core::config::path();
        let summary = crate::settings::summary(&self.s.config);
        let value = |label: &str| summary.iter().find(|(l, _)| l == label).map(|(_, v)| v.clone()).unwrap_or_default();
        let mut c = div().flex().flex_col().gap_3();
        match section {
            Section::General => {
                let exists = path.exists();
                c = c.child(card_title("Config file")).child(div().font_family(MONO).text_xs().child(path.display().to_string()));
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
                c = c.child(div().flex().child(action)).child(row(div().text_color(rgb(DIM)).child("log level"), value("log level")));
                c = c.child(div().text_xs().text_color(rgb(DIM)).child("Saves to the file apply within a few seconds."));
            }
            Section::Appearance => {
                let current = self.look();
                for (look, label, detail) in look_rows() {
                    let on = look == current;
                    c = c.child(
                        div()
                            .id(SharedString::from(format!("look-{label}")))
                            .flex()
                            .items_center()
                            .gap_3()
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(RULE)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let res = symbiote_core::config::set_look(&symbiote_core::config::path(), look);
                                symbiote_core::util::log(if res.is_ok() { "info" } else { "warn" }, "config_look_set", serde_json::json!({"look": look, "ok": res.is_ok()}));
                                this.settings_error = res.err().map(|e| format!("Could not change the look: {e}"));
                                cx.notify();
                            }))
                            .child(div().text_color(rgb(if on { TEXT } else { DIM })).child(if on { "●" } else { "○" }))
                            .child(div().flex().flex_col().flex_1().min_w_0().child(div().font_weight(FontWeight::BOLD).child(label)).child(div().text_xs().text_color(rgb(DIM)).child(detail))),
                    );
                }
                c = c.child(div().text_xs().text_color(rgb(DIM)).child("Saved to the config file; applies within a few seconds."));
            }
            Section::Assistant => c = c.child(self.connect_llm(cx)),
            Section::Features => {
                for (label, on) in &summary {
                    let Some(key) = crate::settings::flag_key(label) else { continue };
                    let on = on == "on";
                    c = c.child(
                        div()
                            .id(SharedString::from(format!("flag-{key}")))
                            .flex()
                            .items_center()
                            .gap_3()
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(RULE)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_error = this.write_flag(key, !on).err();
                                cx.notify();
                            }))
                            .child(switch(on))
                            .child(div().flex().flex_col().flex_1().min_w_0().child(div().font_weight(FontWeight::BOLD).child(label.clone())).child(div().text_xs().text_color(rgb(DIM)).child(crate::settings::flag_detail(key)))),
                    );
                }
                c = c.child(div().text_xs().text_color(rgb(DIM)).child("Saved to the config file; the daemon picks the change up within a few seconds."));
            }
            Section::Terminal => {
                c = c.child(row(div().text_color(rgb(DIM)).child("font"), value("terminal font")));
                c = c.child(div().text_xs().text_color(rgb(DIM)).child("Set `ui.font` in the config file (General) to change it."));
            }
        }
        if let Some(e) = &self.settings_error {
            c = c.child(div().text_xs().text_color(rgb(RED)).child(e.clone()));
        }
        c
    }

    /// Settings modal body: the section list on the left, the chosen section on the right.
    fn settings_body(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap_1().w(px(150.0)).flex_shrink_0().pr_3().border_r_1().border_color(rgb(RULE));
        for (sec, label) in SECTIONS {
            let active = sec == section;
            list = list.child(
                div()
                    .id(SharedString::from(format!("section-{label}")))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(rgb(if active { TEXT } else { DIM }))
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::NORMAL })
                    .when(active, |e| e.bg(rgb(RULE)))
                    .when(!active, |e| e.hover(|s| s.bg(rgb(RULE))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.modal = this.modal.map(|(_, at)| (Modal::Settings(sec), at));
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        div().flex().flex_1().min_h_0().gap_4().child(list).child(div().flex_1().min_w_0().child(self.settings_section(section, cx)))
    }

    /// Open `m` over the working view and give it the keyboard (Esc closes it). Switching from
    /// one modal to another keeps the fade and the focus to return to.
    pub fn open_modal(&mut self, m: Modal, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.modal {
            Some((open, _)) => *open = m,
            None => {
                self.modal_return = window.focused(cx);
                self.modal = Some((m, Instant::now()));
            }
        }
        self.settings_error = None;
        if m == Modal::Tracks {
            self.refresh_shelf();
        }
        // The Courses field takes typing only while its window is open.
        self.course_edit = (m == Modal::Courses).then(|| (CourseEdit::New, String::new()));
        if m == Modal::Capstone {
            self.board_note = None;
            self.s.board_step = self.s.board_next();
        }
        if m == Modal::Challenges {
            self.refresh_challenges();
        }
        if m == Modal::Courses {
            self.courses = self.home.as_deref().map(symbiote_core::home::courses).unwrap_or_default();
        }
        window.focus(&self.modal_focus);
        symbiote_core::util::log("info", "modal_opened", serde_json::json!({"modal": format!("{m:?}")}));
        cx.notify();
    }

    pub fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.course_edit = None;
        if self.modal.take().is_some() {
            if let Some(f) = self.modal_return.take() {
                window.focus(&f);
            }
            cx.notify();
        }
    }

    pub(crate) fn modal_is(&self, m: Modal) -> bool {
        self.modal.is_some_and(|(open, _)| open == m)
    }

    /// The operator's own click, written to their config file; the daemon picks it up.
    pub(crate) fn write_flag(&self, key: &str, on: bool) -> Result<(), String> {
        let res = symbiote_core::config::set_flag(&symbiote_core::config::path(), key, on);
        symbiote_core::util::log(if res.is_ok() { "info" } else { "warn" }, "config_flag_set", serde_json::json!({"flag": key, "on": on, "ok": res.is_ok()}));
        res.map_err(|e| format!("Could not change {key}: {e}"))
    }

    pub fn toggle_drawer(&mut self, cx: &mut Context<Self>) {
        let active = self.s.drawer.active;
        self.s.drawer.toggle(active);
        cx.notify();
    }

    /// The modal layer (main.rs puts it over everything): the whole window frosted and dimmed,
    /// and a glass card in the middle. A click outside the card, Esc, or Done closes it.
    pub fn modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (m, opened) = self.modal?;
        let (fade, running) = effects::ramp(opened, MODAL_FADE);
        if running {
            window.request_animation_frame();
        }
        let (title, body) = match m {
            Modal::Settings(section) => ("Settings", self.settings_body(section, cx).into_any_element()),
            Modal::Tracks => ("Choose a track", self.picker_card(cx)),
            Modal::Courses => ("Courses", self.courses_body(cx).into_any_element()),
            Modal::Capstone => ("Capstone", self.board_body(cx).into_any_element()),
            Modal::Challenges => ("Challenges", self.challenges_body(cx).into_any_element()),
            Modal::Reference => ("Reference", self.reference_body(true, window, cx).into_any_element()),
            Modal::Glossary(page) => ("Glossary", self.glossary_body(page, cx).into_any_element()),
            Modal::Quiz => (self.s.view_quiz().map_or("Quiz", |q| q.title), self.quiz_body(cx).into_any_element()),
            Modal::About => (
                "Symbiote",
                div().flex().flex_col().gap_2().child(div().child(concat!("Version ", env!("CARGO_PKG_VERSION")))).child(div().text_color(rgb(DIM)).child("A terminal-first coding tutor: one real project per track, each slice a failing probe you turn green.")).into_any_element(),
            ),
        };
        let wide = matches!(m, Modal::Capstone | Modal::Challenges | Modal::Reference);
        let controls = (m == Modal::Reference).then(|| self.reference_controls(cx));
        let done = button("modal-done", if wide { "Close" } else { "Done" }, TEXT).on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx)));
        let (w, h) = if wide {
            let v = window.viewport_size();
            (crate::board::BOARD_W.min(f32::from(v.width) - 48.0), crate::board::BOARD_H.min(f32::from(v.height) - 84.0))
        } else {
            (MODAL_W, MODAL_H)
        };
        let card = div()
            .id("modal-card")
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded(px(4.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(if effects::is_cafe(cx) { effects::kind_glass(effects::GlassKind::Frost, px(4.0), fade) } else { effects::glass(px(4.0), effects::modal_glass(PANEL, fade)) })
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_5()
                    .opacity(fade)
                    .text_color(rgb(TEXT))
                    .text_size(px(SM))
                    .child(div().flex().items_center().justify_between().child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(title)).child(div().flex().items_center().gap_2().children(controls).child(done)))
                    .child(body),
            );
        Some(
            div()
                .id("modal-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&self.modal_focus)
                .key_context("Modal")
                .on_action(cx.listener(|this, _: &CloseModal, window, cx| this.close_modal(window, cx)))
                .on_key_down(cx.listener(Self::on_course_key))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_modal(window, cx)))
                .flex()
                .items_center()
                .justify_center()
                .child(if effects::is_cafe(cx) { effects::kind_glass(effects::GlassKind::Veil, px(0.0), fade) } else { effects::glass(px(0.0), effects::scrim_glass(fade)) })
                .child(card),
        )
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
        let cafe = effects::is_cafe(cx);
        let shell = div().flex().flex_col().gap_2().px_3().py_2().when(!cafe, |d| d.border_t_1().border_color(rgb(RULE)));
        let (markdown, page, busy, input) = match self.s.view_focus(&self.input, self.input_focus.is_focused(window)) {
            FocusView::Offline { label } => return shell.child(div().p_2().rounded_md().border_1().border_color(rgb(RULE)).text_color(rgb(DIM)).child(label)).child(self.pair_switch(cx)),
            FocusView::Online { markdown, page, busy, input } => (markdown, page, busy, input),
        };
        let mut shell = shell;
        if !markdown.is_empty() || busy {
            let (at, count) = page;
            let mut body = crate::markdown::render(&markdown, TEXT, DIM, mono_block, cx);
            if busy && at + 1 == count {
                body = body.child(div().text_color(rgb(DIM)).child("…"));
            }
            // Pages are sized to fit; the scroll only catches an underestimate.
            // Paged: a fixed height, so Back/Next stay under the pointer from page to page.
            let reply = div().id("focus-reply").max_h(px(220.0));
            let reply = if count > 1 { reply.h(px(220.0)) } else { reply };
            shell = shell.child(reply.overflow_y_scroll().track_scroll(&self.reply_scroll).child(overflow_probe("focus_reply", self.reply_scroll.clone(), self.overflowing[1].clone())).pl_2().border_l_2().border_color(rgb(ASSISTANT)).child(body));
            if count > 1 {
                let turn = |id: &'static str, label: &'static str, to: Option<usize>, cx: &mut Context<Self>| {
                    let b = button(id, label, if to.is_some() { TEXT } else { DIM });
                    match to {
                        Some(to) => b.on_click(cx.listener(move |this, _, _, cx| {
                            this.s.focus_page = to;
                            cx.notify();
                        })),
                        None => b,
                    }
                };
                shell = shell.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(turn("focus-prev", "‹ Back", at.checked_sub(1), cx))
                        .child(div().text_color(rgb(DIM)).child(format!("{} of {}", at + 1, count)))
                        .child(turn("focus-next", "Next ›", (at + 1 < count).then_some(at + 1), cx)),
                );
            }
        }
        if !input.commands.is_empty() {
            shell = shell.child(div().flex().flex_col().gap_1().children(input.commands.iter().map(|(c, what)| row(div().font_family(MONO).text_color(rgb(TEXT)).child(*c), div().text_color(rgb(DIM)).child(*what)))));
        }
        let focused = input.focused;
        // The assistant tier sits under the input it answers (offline, the box above says so).
        let v = self.s.view_header();
        let tier = div().flex().items_center().justify_between().child(pill(v.pill, hex(v.pill_tone))).child(self.pair_switch(cx));
        shell
            .child(
            div()
                .id("focus-input")
                .track_focus(&self.input_focus)
                .on_key_down(cx.listener(Self::on_input_key))
                .on_click(cx.listener(|this, _, window, _| this.input_focus.focus(window)))
                .p_2()
                .rounded_md()
                .bg(rgb(CODE))
                // Café: set into its section (the focus ring below still wins the border).
                .when(cafe, effects::inset)
                .border_1()
                .border_color(rgb(if focused { DIM } else { RULE }))
                .cursor_text()
                .child(div().text_color(rgb(hex(input.tone))).child(input.text)),
            )
            .child(tier)
    }

    /// The header's quiet way to Choose Track: the running track's short name, dim until hovered.
    fn track_link(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        // The challenges folder has no track of its own: the link is the way back to one.
        let label = if self.s.ch.is_some() { "Tracks".into() } else { self.track_label.clone().filter(|_| self.s.tasks.is_some())? };
        let link = div().id("switch-track").min_w_0().truncate().text_color(rgb(DIM)).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child(format!("{label} ▾"));
        Some(link.on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Tracks, window, cx))))
    }

    fn picker_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.current_folder();
        let switching = self.home.is_some();
        let v = self.s.view_tracks(&self.shelf.0, &self.shelf.1, current.as_deref(), switching);
        let mut c = div().flex().flex_col().gap_2().child(div().text_color(rgb(DIM)).child("One project, real toolchain, verified red→green slices."));
        if let Some(m) = &v.message {
            c = c.child(div().text_color(rgb(AMBER)).child(m.clone()));
        }
        for (i, t) in v.tracks.iter().enumerate() {
            let (folder, msg) = (t.folder.clone(), t.start.clone());
            let row = div()
                .id(("track", i))
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(if t.current { TEXT } else if t.recommended { DIM } else { RULE }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().font_weight(FontWeight::BOLD).child(t.title.clone()))
                        .children(t.current.then(|| pill("Current", GREEN)))
                        .children(t.recommended.then(|| pill("Recommended", TEXT)))
                        .child(div().flex_1())
                        .children(t.progress.clone().map(|p| div().text_color(rgb(DIM)).child(p))),
                )
                .child(div().text_color(rgb(DIM)).child(t.goal.clone()));
            // The current row, or any row while switching is off, only shows where things stand.
            c = c.child(if t.current || !switching {
                row
            } else {
                row.cursor_pointer().hover(|s| s.bg(rgb(RULE))).on_click(cx.listener(move |this, _, window, cx| this.pick_track(folder.clone(), msg.clone(), window, cx)))
            });
        }
        if let Some(h) = v.custom_hint {
            c = c.child(div().text_color(rgb(DIM)).child(h));
        }
        let manage = div().id("manage-courses").text_color(rgb(DIM)).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child("New or custom course: Courses…");
        c.child(manage.on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Courses, window, cx)))).into_any_element()
    }

    /// The Courses window: a field for a new course's brief, then each custom course with its
    /// controls, then the archived ones. Archive only hides a course (home.rs `Course`).
    fn courses_body(&self, cx: &mut Context<Self>) -> Div {
        let current = self.current_folder();
        let v = crate::view::courses_view(&self.courses, current.as_deref(), self.s.offline, self.home.is_some());
        let mut c = div().flex().flex_col().gap_3();
        if let Some(e) = &self.settings_error {
            c = c.child(div().text_color(rgb(RED)).child(e.clone()));
        }
        if let Some(m) = v.message {
            c = c.child(div().text_color(rgb(AMBER)).child(m));
        }
        c = c.child(card_title("New course"));
        c = match v.new_off {
            Some(why) => c.child(div().text_color(rgb(DIM)).child(why)),
            None => {
                let text = match &self.course_edit {
                    Some((CourseEdit::New, t)) if !t.is_empty() => (format!("{t}▏"), TEXT),
                    _ => ("Describe what you want to build, then press Enter".to_string(), DIM),
                };
                let field = div().id("course-brief").flex_1().p_2().rounded_md().bg(rgb(CODE)).border_1().border_color(rgb(if matches!(self.course_edit, Some((CourseEdit::New, _))) { DIM } else { RULE })).cursor_text().text_color(rgb(text.1)).child(text.0);
                let field = field.on_click(cx.listener(|this, _, _, cx| {
                    if !matches!(this.course_edit, Some((CourseEdit::New, _))) {
                        this.course_edit = Some((CourseEdit::New, String::new()));
                    }
                    cx.notify();
                }));
                let create = button("course-create", "Create", TEXT).on_click(cx.listener(|this, _, window, cx| {
                    if let Some((CourseEdit::New, t)) = this.course_edit.clone() {
                        if !t.trim().is_empty() {
                            this.create_course(t.trim().to_string(), window, cx);
                        }
                    }
                }));
                c.child(div().flex().items_center().gap_2().child(field).child(create))
            }
        };
        let switching = self.home.is_some();
        let offline = self.s.offline;
        let row = |i: usize, r: &crate::view::CourseRowView, archived: bool, cx: &mut Context<Self>| -> Div {
            let renaming = matches!(&self.course_edit, Some((CourseEdit::Rename(f), _)) if *f == r.folder);
            let title: AnyElement = match &self.course_edit {
                Some((CourseEdit::Rename(f), t)) if *f == r.folder => div().px_1().rounded_md().bg(rgb(CODE)).border_1().border_color(rgb(DIM)).child(format!("{t}▏")).into_any_element(),
                _ => div().font_weight(FontWeight::BOLD).text_color(rgb(if archived { DIM } else { TEXT })).child(r.title.clone()).into_any_element(),
            };
            let mut actions = div().flex().items_center().gap_1();
            let f = r.folder.clone();
            if !archived && !r.current && switching {
                let f = f.clone();
                actions = actions.child(button(("course-open", i), "Open", TEXT).on_click(cx.listener(move |this, _, window, cx| this.pick_track(f.clone(), None, window, cx))));
            }
            if !archived && !renaming {
                let (f, t) = (f.clone(), r.title.clone());
                actions = actions.child(button(("course-rename", i), "Rename", TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    this.course_edit = Some((CourseEdit::Rename(f.clone()), t.clone()));
                    cx.notify();
                })));
            }
            if let Some(home) = self.home.clone() {
                let dir = home.join(&f);
                actions = actions.child(button(("course-reveal", i), "Show in Finder", TEXT).on_click(cx.listener(move |_, _, _, _| {
                    let ok = std::process::Command::new("open").arg(&dir).spawn().map(|mut ch| std::thread::spawn(move || ch.wait())).is_ok();
                    symbiote_core::util::log(if ok { "info" } else { "warn" }, "course_revealed", serde_json::json!({"ok": ok}));
                })));
            }
            if !archived && !offline && switching {
                let f = f.clone();
                actions = actions.child(button(("course-again", i), "Start over", TEXT).on_click(cx.listener(move |this, _, window, cx| {
                    let Some(brief) = this.courses.iter().find(|(x, _, _)| *x == f).map(|(_, c, _)| c.brief.clone()) else { return };
                    this.update_course(&f, "course_archived", |c| c.archived = true);
                    symbiote_core::util::log("info", "course_started_over", serde_json::json!({"folder": f}));
                    this.create_course(brief, window, cx);
                })));
            }
            if archived {
                let f = f.clone();
                actions = actions.child(button(("course-restore", i), "Restore", TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    this.update_course(&f, "course_restored", |c| c.archived = false);
                    cx.notify();
                })));
            } else if !r.current {
                let f = f.clone();
                actions = actions.child(button(("course-archive", i), "Archive", DIM).on_click(cx.listener(move |this, _, _, cx| {
                    this.update_course(&f, "course_archived", |c| c.archived = true);
                    cx.notify();
                })));
            }
            let head = div().flex().items_center().gap_2().child(title).children(r.current.then(|| pill("Current", GREEN))).child(div().flex_1()).child(div().text_color(rgb(DIM)).child(r.progress.clone()));
            div().flex().flex_col().gap_1().p_2().rounded_md().border_1().border_color(rgb(if r.current { TEXT } else { RULE })).child(head).child(actions)
        };
        if v.active.is_empty() {
            c = c.child(div().text_color(rgb(DIM)).child("No custom courses yet."));
        }
        for (i, r) in v.active.iter().enumerate() {
            c = c.child(row(i, r, false, cx));
        }
        if !v.archived.is_empty() {
            c = c.child(card_title(&format!("Archived ({})", v.archived.len())));
            for (i, r) in v.archived.iter().enumerate() {
                c = c.child(row(1000 + i, r, true, cx));
            }
        }
        c
    }

    /// No track yet: the sidebar points at the picker; the picker itself is a modal.
    fn picker_cta(&self, cx: &mut Context<Self>) -> Option<Div> {
        let v = self.s.view_picker()?;
        let mut c = card_shell().child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child("No track yet"));
        if let Some(m) = &v.message {
            c = c.child(div().text_color(rgb(AMBER)).child(m.clone()));
        }
        let open = button("choose-track", "Choose a track…", TEXT).on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Tracks, window, cx)));
        Some(c.child(div().flex().child(open)))
    }

    /// The lesson's band, or the open challenge's with its Submit button.
    fn current_band(&self) -> Option<(crate::view::BandView, Option<Button>)> {
        self.s.view_task(Instant::now()).map(|t| (t.band, None)).or_else(|| self.s.view_challenge().map(|c| (c.band, Some(c.submit))))
    }

    /// The status band: full pane width, edge to edge, its fill is the probe result. Status word
    /// and Run probe on the first line; the probe command with Copy; the error pointer in mono at
    /// the bottom.
    fn band(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (band, submit) = self.current_band()?;
        let (fill, fg) = band_colors(band.tone);
        let mut b = div()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_3()
            .bg(rgba_of(fill, BAND_TINT))
            .text_color(rgb(fg));
        let word = match band_neon(band.tone) {
            Some((color, alarm)) => effects::neon_text(band.status, color, alarm, self.look().has_scene()),
            None => div().child(band.status),
        };
        b = b.child(div().flex().items_center().justify_between().gap_2().child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(word)).child(div().flex().gap_2().child(on_band(self.action(band.run, fg, cx))).children(submit.map(|s| on_band(self.action(s, fg, cx))))));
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
        if let Some(e) = &band.explain {
            let note = e.note.clone().unwrap_or_default();
            b = b.child(div().flex().items_center().gap_2().child(div().flex_1().min_w_0().child(crate::markdown::styled(&note, fg, cx))).child(on_band(self.page_link("explain", &RefLink { title: "Explain".into(), ..e.clone() }, cx))));
        }
        Some(b)
    }

    /// Under the status band: anchor, the goal, "Next:", the progress row (steps, then checks as
    /// steps), check output, then the quiet lines (files, part, reviews, notices).
    fn task_section(&self, short: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.s.view_task(Instant::now())?;
        // Short windows: tighter, and "Next:" goes (the progress row marks the same step ●).
        let mut c = div().flex().flex_col().when(short, |d| d.gap_1()).when(!short, |d| d.gap_2());
        if let Some(a) = t.anchor {
            c = c.child(div().flex().flex_col().p_2().rounded_md().border_1().border_color(rgb(RULE)).children(a.into_iter().map(|l| div().child(l))));
        }
        if let Some(s) = &t.slice {
            c = c.child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child(s.title.clone()));
            if let Some(n) = s.next.as_ref().filter(|_| !short) {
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
            if let Some(f) = s.files.as_ref().filter(|_| !short) {
                c = c.child(div().text_color(rgb(DIM)).font_family(MONO).text_xs().child(f.clone()));
            }
        }
        if !t.needs.is_empty() {
            let links = t.needs.iter().enumerate().map(|(i, l)| self.page_link(("lesson-page", i), l, cx)).collect::<Vec<_>>();
            c = c.child(div().flex().flex_wrap().items_center().gap_1().child(div().text_color(rgb(DIM)).mr_1().child("You'll need")).children(links));
        }
        for e in t.lsp_errors {
            c = c.child(div().text_xs().font_family(MONO).text_color(rgb(AMBER)).child(e));
        }
        if let Some(n) = t.notice {
            c = c.child(div().text_color(rgb(AMBER)).child(n));
        }
        if let Some(q) = self.quiz_entry(t.quiz_pointer, cx) {
            c = c.child(q);
        }
        if let Some(l) = self.related_link(cx) {
            c = c.child(l);
        }
        let quiet: Vec<String> = t.part.into_iter().chain(t.reviews).collect();
        if !quiet.is_empty() && !short {
            c = c.child(div().text_color(rgb(DIM)).child(quiet.join(" · ")));
        }
        Some(c.into_any_element())
    }

    /// The quiz's place in the pane: one line in the task card (the green-state pointer, or the
    /// quiz kind) with a button that opens the Quiz modal, where the quiz has room.
    fn quiz_entry(&self, pointer: Option<&'static str>, cx: &mut Context<Self>) -> Option<Div> {
        let q = self.s.view_quiz()?;
        let label = if q.result.is_some() { "Review and continue…" } else { "Take the quiz…" };
        let open = button("quiz-open", label, TEXT).on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Quiz, window, cx)));
        Some(div().flex().items_center().gap_2().child(div().font_weight(FontWeight::BOLD).child(pointer.unwrap_or(q.title))).child(open))
    }

    /// The Quiz modal's body: prompt, question, options; then the result and Continue, which
    /// also closes the modal.
    fn quiz_body(&self, cx: &mut Context<Self>) -> Div {
        let Some(q) = self.s.view_quiz() else { return div().text_color(rgb(DIM)).child("No quiz right now.") };
        let mut c = div().flex().flex_col().gap_3();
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
            c = c.child(div().flex().child(button(b.id, b.label, TEXT).on_click(cx.listener(move |this, _, window, cx| {
                this.send(b.msg.clone());
                this.close_modal(window, cx);
            }))));
        }
        c
    }

    /// One aid card. Drill answers stay local (`Aids::answer`); nothing is sent to the daemon.
    fn aid_card(&self, p: AidCardView, cx: &mut Context<Self>) -> Div {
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
            // Drawable diagrams are drawn by the map card (map_card.rs); this is the text fallback
            // for one over the node cap or with nothing to draw.
            AidBodyView::Diagram { lines, .. } => c = c.child(mono_block(&lines.join("\n"))),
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

    fn drawer_card(&self, card: DrawerCard, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_col().gap_2();
        match card {
            DrawerCard::Hint(h) => body.child(card_title("Hint")).child(h),
            DrawerCard::Lesson(l) => body.child(card_title("Shape of the fix")).child(mono_block(&l)),
            DrawerCard::Aid(a) => body.child(self.aid_card(a, cx)),
        }
    }

    /// The drawer under the terminal (main.rs places it). Tab bar, always one row: tabs with count
    /// and unread dot; when expanded, ‹ n of m › paging and the tab's trigger button on the right.
    /// Body (expanded only, fixed height, scrolls): one card at full width. Map has no body here:
    /// it floats over the terminal (`map_card`). A tab click toggles; the open tab's click collapses.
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
        let shell = div().flex().flex_col().flex_shrink_0().text_color(rgb(TEXT)).text_size(px(SM));
        // Café: the drawer is its own slab (main.rs puts the glass under it).
        let shell = if effects::is_cafe(cx) { shell } else { shell.bg(rgba_of(PANEL, effects::PANE_ALPHA)).border_t_1().border_color(rgb(RULE)) };
        let Some(b) = d.body else {
            return shell.child(tabs);
        };
        // The Probe session fills the body edge to edge (terminal.rs `probe_grid` sizes its PTY
        // for exactly this box).
        if let (true, Some(p)) = (b.probe_terminal, &self.probe) {
            return shell.child(tabs).child(div().h(px(DRAWER_BODY_H)).child(p.clone()));
        }
        // Map floats over the terminal instead (map_card): the drawer keeps just its tab bar.
        if active == DrawerTab::Map {
            return shell.child(tabs);
        }
        if active == DrawerTab::Reference {
            tabs = tabs.child(div().flex_1()).child(self.reference_controls(cx));
            return shell.child(tabs).child(div().flex().h(px(DRAWER_BODY_H)).p_3().child(self.reference_body(false, window, cx)));
        }
        let topics = (!b.topics.is_empty()).then(|| self.topic_row(&b.topics, b.action.as_ref().is_some_and(|a| a.enabled), cx));
        tabs = tabs.child(div().flex_1()).child(self.tab_controls(active, b.page, b.action, cx));
        let mut body = div().id("drawer-body").flex().when(topics.is_some(), |d| d.flex_col().gap_2()).when(topics.is_none(), |d| d.gap_4()).h(px(DRAWER_BODY_H)).p_3().overflow_y_scroll();
        body = body.children(topics);
        if let Some(c) = b.card {
            body = body.child(self.drawer_card(c, cx).flex_1().min_w_0());
        }
        if let Some(e) = b.empty {
            body = body.child(div().text_color(rgb(DIM)).child(e));
        }
        shell.child(tabs).child(body)
    }

    /// The open tab's ‹ n of m › paging and its trigger button (Show map, Practice).
    fn tab_controls(&self, active: DrawerTab, page: Option<crate::view::PageView>, action: Option<Button>, cx: &mut Context<Self>) -> Div {
        let mut out = div().flex().items_center().gap_2();
        if let Some(p) = page {
            let arrow = |id: &'static str, glyph: &'static str, key: Option<String>, cx: &mut Context<Self>| match key {
                Some(k) => button(id, glyph, TEXT).on_click(cx.listener(move |this, _, _, cx| {
                    this.s.drawer.show(active, &k);
                    cx.notify();
                })),
                None => button(id, glyph, RULE).cursor_default(),
            };
            let prev = arrow("drawer-prev", "‹", p.prev, cx);
            let next = arrow("drawer-next", "›", p.next, cx);
            out = out.child(div().flex().items_center().gap_1().child(prev).child(div().text_color(rgb(DIM)).child(p.at)).child(next));
        }
        if let Some(a) = action {
            out = out.child(self.action(a, TEXT, cx));
        }
        out
    }

    /// The Map tab, open: a floating card over the terminal (map_card.rs). A drawable diagram is
    /// zoomable; anything else (text fallback, a lone notes card, the empty line) shows as is.
    pub fn map_card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let shown = self.s.drawer.expanded && self.s.drawer.active == DrawerTab::Map;
        let b = if shown { self.s.view_drawer(Instant::now()).body } else { None };
        let Some(b) = b else {
            // The card is gone; don't leave the keyboard on it.
            if let Some(f) = self.map_return.take() {
                if self.map_keys.is_focused(window) {
                    window.focus(&f);
                }
            }
            return None;
        };
        let controls = self.tab_controls(DrawerTab::Map, b.page, b.action, cx);
        let side = b.side.map(|s| self.drawer_card(s, cx));
        let (mut title, mut layout, mut fallback) = ("Map".to_string(), None, None);
        match b.card {
            Some(DrawerCard::Aid(AidCardView { title: t, body: AidBodyView::Diagram { graph, lines }, .. })) => {
                title = t;
                layout = crate::map_card::layout(&graph);
                if layout.is_none() {
                    fallback = Some(mono_block(&lines.join("\n")).into_any_element());
                }
            }
            Some(c) => fallback = Some(self.drawer_card(c, cx).into_any_element()),
            None => fallback = b.empty.map(|e| div().text_color(rgb(DIM)).child(e).into_any_element()),
        }
        Some(crate::map_card::render(self, title, layout, controls, side, fallback, window, cx))
    }

    /// "Say" chips above the input; a click on the strip opens the Glossary modal.
    fn glossary_strip(&self, cx: &mut Context<Self>) -> Div {
        let cafe = effects::is_cafe(cx);
        let g = self.s.view_glossary();
        let mut strip = div()
            .id("glossary-strip")
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Glossary(0), window, cx)));
        if !g.chips.is_empty() {
            strip = strip.child(div().text_color(rgb(DIM)).mr_1().child("Say")).children(g.chips.iter().map(|w| {
                let chip = div().px_2().rounded_md().bg(rgb(RULE)).child(w.clone());
                if cafe { effects::lift(chip) } else { chip }
            }));
        }
        div().px_3().py_2().when(!cafe, |d| d.border_t_1().border_color(rgb(RULE))).child(strip.child(div().flex_1()).child(div().text_color(rgb(DIM)).child(g.toggle)))
    }

    /// The Glossary modal: "This slice" (swaps, latest story) on the left, earned terms on the
    /// right, a page at a time.
    fn glossary_body(&self, page: usize, cx: &mut Context<Self>) -> Div {
        let d = self.s.view_glossary_detail(page);
        let section = |t: &str| div().text_color(rgb(DIM)).font_weight(FontWeight::BOLD).child(t.to_string());
        let mut slice = div().w(px(300.0)).flex_shrink_0().flex().flex_col().gap_2().child(section("This slice"));
        if let Some(empty) = d.slice_empty {
            slice = slice.child(div().text_color(rgb(DIM)).child(empty));
        }
        for (avoid, say) in d.swaps {
            slice = slice.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(row(div().text_color(rgb(RED)).child("Not:"), div().text_color(rgb(DIM)).child(avoid)))
                    .child(row(div().text_color(rgb(GREEN)).child("Say:"), say)),
            );
        }
        if let Some(story) = d.story {
            slice = slice.child(div().flex().flex_col().gap_1().pt_2().child(section("Latest story")).child(div().italic().child(story)));
        }
        let mut earned = div().flex_1().min_w_0().flex().flex_col().gap_2().child(section("Earned"));
        if let Some(empty) = d.earned_empty {
            earned = earned.child(div().text_color(rgb(DIM)).child(empty));
        }
        for e in d.terms {
            let mut row = div().flex().flex_col().child(div().child(div().font_weight(FontWeight::BOLD).child(e.term)).child(div().text_color(rgb(TEXT)).child(e.definition)));
            if let Some(avoid) = e.avoid {
                row = row.child(div().text_color(rgb(DIM)).child(avoid));
            }
            earned = earned.child(row);
        }
        let (at, count) = d.page;
        if count > 1 {
            let turn = |id: &'static str, label: &'static str, to: Option<usize>, cx: &mut Context<Self>| {
                let b = button(id, label, if to.is_some() { TEXT } else { DIM });
                match to {
                    Some(to) => b.on_click(cx.listener(move |this, _, _, cx| {
                        this.modal = this.modal.map(|(_, opened)| (Modal::Glossary(to), opened));
                        cx.notify();
                    })),
                    None => b,
                }
            };
            earned = earned.child(div().flex_1()).child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(turn("glossary-prev", "‹ Newer", at.checked_sub(1), cx))
                    .child(div().text_color(rgb(DIM)).child(format!("{} of {}", at + 1, count)))
                    .child(turn("glossary-next", "Older ›", (at + 1 < count).then_some(at + 1), cx)),
            );
        }
        div().flex().flex_1().min_h_0().gap_6().child(slice).child(earned)
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cafe = effects::is_cafe(cx);
        // See-through: the pane is translucent, the desktop's blur shows through it (main.rs
        // `Blurred`). Café: no fill of its own; each part below floats as its own glass slab.
        let short = f32::from(window.viewport_size().height) < SHORT_H;
        let mut head = div().flex().flex_col().child(self.header(short, cx));
        if let Some(message) = self.s.view_connection() {
            // Daemon down: a quiet amber notice under the header.
            head = head.child(div().mx_3().mb_2().px_3().py_2().rounded(px(3.0)).border_1().border_color(rgba_of(AMBER, 0.45)).bg(rgba_of(AMBER, 0.10)).text_color(rgb(AMBER)).child(message));
        }
        let alarm = self.current_band().is_some_and(|(b, _)| band_neon(b.tone).is_some_and(|(_, flicker)| flicker));
        // Dropping the task stops the ticks when the alarm ends.
        if alarm != self.sizzle.is_some() {
            self.sizzle = alarm.then(|| {
                cx.spawn(async move |this, cx| loop {
                    // Under Reduce Motion the flicker is 0: no redraws, only a slow look at the
                    // setting, so turning it off starts the flicker within a second.
                    let still = gpui::reduce_motion();
                    cx.background_executor().timer(if still { REDUCE_POLL } else { SIZZLE_TICK }).await;
                    if still && gpui::reduce_motion() {
                        continue;
                    }
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                })
            });
        }
        let band = self.band(cx);
        // The band on top and Focus at the bottom stay put. The middle can scroll, but a normal
        // slice fits (checked by `overflow_probe`).
        let middle = div()
            .id("workspace-middle")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .px_3()
            .when(short, |d| d.pt_2().pb_1())
            .when(!short, |d| d.py_3())
            .overflow_y_scroll()
            .track_scroll(&self.middle_scroll)
            .child(overflow_probe("middle", self.middle_scroll.clone(), self.overflowing[0].clone()))
            .children(self.picker_cta(cx))
            .children(self.task_section(short, cx))
            .children(self.pair_card(cx))
            .children(self.challenge_pane(cx));
        let (glossary, focus) = (self.glossary_strip(cx), self.focus_region(window, cx));
        let root = div().id("workspace").flex().flex_col().size_full().text_color(rgb(TEXT)).text_size(px(SM));
        if !cafe {
            return root.bg(rgba_of(PANEL, effects::PANE_ALPHA)).child(head).children(band).child(middle).child(glossary).child(focus);
        }
        let slab = |inner: AnyElement| div().relative().flex_shrink_0().child(effects::section(effects::GlassKind::Clear, px(4.0))).child(inner);
        root.gap(px(effects::GUTTER))
            .child(slab(head.into_any_element()))
            .children(band.map(|b| slab(b.rounded(px(4.0)).into_any_element())))
            .child(slab(middle.into_any_element()).flex_1().min_h_0().flex().flex_col())
            .child(slab(glossary.into_any_element()))
            .child(slab(focus.into_any_element()))
    }
}

#[cfg(test)]
mod tests {
    use super::{check_label, quiz_pointer, review_line, shuffled, task_buttons};
    use symbiote_core::model::{ClientMsg, Flags};

    #[test]
    fn appearance_sits_after_general_with_every_look() {
        use super::{look_rows, Section, SECTIONS};
        use symbiote_core::model::Look;
        assert_eq!(SECTIONS[1], (Section::Appearance, "Appearance"));
        let rows = look_rows();
        assert_eq!(rows.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(Look::Cafe, "Café window"), (Look::Holiday, "Holiday window"), (Look::SeeThrough, "See-through")]);
    }

    #[test]
    fn task_buttons_follow_flags() {
        let none = Flags { generative_aids: false, architecture_map: false, education: false, probe_on_save: false, pair_mode: false };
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
        assert_eq!(quiz_pointer("green", Some(false)), Some("Quiz ready"));
        assert_eq!(quiz_pointer("green", Some(true)), Some("Quiz answered"));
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
