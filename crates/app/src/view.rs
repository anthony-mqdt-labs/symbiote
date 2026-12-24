//! What the workspace pane shows and lets the user do, as plain data (docs/UX-EPIC-PREP.md
//! Phase 3). `UiState` is what the daemon has told the app; each `view_*` turns it into the
//! strings, tones and buttons a painter in workspace.rs draws. No GPUI here, so every region is
//! snapshot-tested (tests below; files in crates/app/tests/snapshots/). Painters only add styling.
//! Every view field is read by a painter: an unread one is a dead-code warning.
//!
//! Layout (UX direction C, "split instrument"): the left column is the terminal with a drawer
//! under it (tab bar Map · Help · Practice · Probe · Reference, always visible; body collapsible). The right pane is
//! the header, a full-width status band filled by the probe result, the task, the graded quiz, a glossary
//! chip strip, and the Focus reply and input at the bottom.

use crate::aid::{aid_tab, assistant_written, diagram_lines, is_practice, Aids, Drawer, DrawerTab, PinnedAid, PracticeButton, ASSISTANT_NOTE, PRACTICE_NOTE, TABS};
use crate::workspace::{check_label, quiz_pointer, review_line, seed, shuffled, task_buttons};
use std::path::Path;
use std::time::Instant;
use symbiote_core::capstone::YOU;
use symbiote_core::model::*;
use symbiote_core::util::parse_iso;

/// Colour by name; workspace.rs maps each to its rgb. Colour means state; `Assistant` marks what
/// the model wrote.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Text,
    Dim,
    Assistant,
    Red,
    Green,
    Amber,
}

pub struct QuizState {
    pub quiz: QuizView,
    /// Render-time permutation of authored option indexes (kills LLM slot-A bias).
    pub order: Vec<usize>,
    pub chosen: Option<usize>,
    pub result: Option<(bool, usize, Option<String>)>,
}

/// Everything the daemon has sent, plus the local UI state that changes what is shown.
pub struct UiState {
    pub offline: bool,
    pub mode_label: String,
    /// `Mode.reason`: why Tier 1 is unavailable, for the LLMs list.
    pub mode_reason: Option<String>,
    pub focus_text: String,
    pub focus_busy: bool,
    /// Which page of a long reply is shown; back to 0 when a new reply starts.
    pub focus_page: usize,
    pub tasks: Option<TasksView>,
    pub picker: Option<(Vec<TrackInfo>, bool, Option<String>)>,
    pub glossary: GlossaryView,
    pub quiz: Option<QuizState>,
    pub connected: bool,
    pub conn_error: Option<String>,
    /// Ephemeral, flag-gated; empty (and unrendered) while `generative_aids` is off.
    pub aids: Aids,
    pub practice_btn: PracticeButton,
    /// Open tab, visible card per tab, unread dots.
    pub drawer: Drawer,
    /// From the last `ConfigChanged`; gates the drawer's Show map / Practice buttons.
    pub flags: Flags,
    /// Last `ConfigChanged` in full, for the Settings card.
    pub config: Config,
    /// The band's Run probe and the Probe session it types into.
    pub probe: ProbeRun,
    /// The capstone board; `None` without a track.
    pub board: Option<CapstoneView>,
    /// The step the board shows; `None` = the whole project.
    pub board_step: Option<String>,
    /// Time of the newest message the learner has had on screen.
    pub board_seen: String,
    /// The step whose check was started from the board, until its result arrives.
    pub board_check: Option<(String, Instant)>,
    /// The challenges folder's problem; `Some` only in that window's session.
    pub ch: Option<ChallengeView>,
    /// Where the learner is in the reference.
    pub reference: crate::reference_view::Reference,
    pub pair: PairView,
    /// The pair note being read; `None` = the newest.
    pub pair_at: Option<u64>,
    /// Notes up to this one were dismissed.
    pub pair_read: u64,
}

/// How long Run probe stays busy if the daemon never picks the run up (no zsh hook report): as
/// long as the daemon would let the probe itself run.
pub const PROBE_WAIT: std::time::Duration = symbiote_core::verify::PROBE_TIMEOUT;

/// Run probe types the probe into the Probe session, a second shell whose zsh hook reports the
/// run to the daemon. Busy from the click until the daemon reports it running (then the band's
/// own Running / Verifying keeps it busy); a click while busy is ignored, not queued. Local UI
/// state only.
#[derive(Default)]
pub struct ProbeRun {
    /// The session's shell has been spawned (the first Run probe does it).
    pub started: bool,
    sent: Option<Instant>,
}

impl ProbeRun {
    /// `status`: the band's `probe_status`.
    pub fn busy(&self, status: &str, now: Instant) -> bool {
        matches!(status, "running" | "verifying") || self.sent.is_some_and(|t| now.duration_since(t) < PROBE_WAIT)
    }

    /// `true` if the click should run the probe; `false` while busy.
    pub fn click(&mut self, status: &str, now: Instant) -> bool {
        if self.busy(status, now) {
            return false;
        }
        self.sent = Some(now);
        true
    }

    /// The daemon took the run over: from here the band's status says when it's done.
    pub fn on_status(&mut self, status: &str) {
        if matches!(status, "running" | "verifying") {
            self.sent = None;
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            offline: true,
            mode_label: "connecting…".into(),
            mode_reason: None,
            focus_text: String::new(),
            focus_busy: false,
            focus_page: 0,
            tasks: None,
            picker: None,
            glossary: GlossaryView::default(),
            quiz: None,
            connected: false,
            conn_error: None,
            aids: Aids::default(),
            practice_btn: PracticeButton::default(),
            drawer: Drawer::default(),
            flags: Flags::default(),
            config: Config::default(),
            probe: ProbeRun::default(),
            board: None,
            board_step: None,
            board_seen: String::new(),
            board_check: None,
            ch: None,
            reference: Default::default(),
            pair: PairView::default(),
            pair_at: None,
            pair_read: 0,
        }
    }
}

/// The capstone board's window (`CAPSTONE.md`, capstone.rs in core).
#[derive(Clone, Debug, PartialEq)]
pub struct BoardView {
    pub title: String,
    pub goal: String,
    pub error: Option<String>,
    /// There is no board yet: the button that makes it.
    pub create: Option<CapstoneOp>,
    pub groups: Vec<(String, Vec<BoardRow>)>,
    /// `None`: the whole project is selected.
    pub step: Option<BoardStep>,
    /// Newest first; only the selected step's, unless the whole project is selected.
    pub messages: Vec<BoardMsg>,
    pub answering: bool,
    pub can_ask: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoardRow {
    pub id: String,
    pub mark: &'static str,
    pub tone: Tone,
    pub title: String,
    /// Its lesson has not passed yet: shown dim, still readable.
    pub waits: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoardStep {
    pub title: String,
    /// (label, current, what a click sends)
    pub states: [(&'static str, bool, CapstoneOp); 4],
    pub waits: Option<String>,
    pub why: Option<String>,
    pub how: Vec<String>,
    pub check: Option<BoardCheck>,
    pub proof: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoardCheck {
    pub cmd: String,
    pub running: bool,
    pub result: Option<(String, Tone)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoardMsg {
    pub head: String,
    pub tone: Tone,
    pub text: String,
}

const STATE_LABELS: [(&str, &str); 4] = [("todo", "To do"), ("doing", "Doing"), ("review", "For review"), ("done", "Done")];

/// "just now", "5 min ago", "3 h ago", "2 days ago"; empty for a time we can't read.
fn ago(ts: &str, now_ms: i64) -> String {
    let Some(t) = parse_iso(ts) else { return String::new() };
    match (now_ms - t).max(0) / 60_000 {
        0 => "just now".into(),
        m @ 1..=59 => format!("{m} min ago"),
        m @ 60..=1439 => format!("{} h ago", m / 60),
        m => format!("{} day{} ago", m / 1440, if m < 2880 { "" } else { "s" }),
    }
}

/// What the learner pastes to any agent so that it finds the board and the rules.
pub fn agent_brief(root: &Path, bin: &Path, step: Option<&str>) -> String {
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
    let cmd = format!("{} capstone --root {}", q(bin), q(root));
    let about = step.map_or("Read the whole board and tell me what you would do next.".to_string(), |s| format!("Help me with the step \"{s}\"."));
    let on = step.map(|s| format!(" --on {s}")).unwrap_or_default();
    format!(
        "Work with me on the project in {root}. Read CAPSTONE.md there (our shared board), and AGENTS.md if there is one. {about}\n\nThis is a learning project: I write the code. Plan, review and explain; write code only if I ask. Only I mark a step done.\n\nTalk to me on the board (use your own name for NAME):\n  {cmd} say \"your message\" --as NAME{on}\n  {cmd} wait --as NAME        # waits for my answer\n  {cmd} set STEP review --as NAME   # when you think a step is ready for me to check",
        root = q(root)
    )
}

/// A clickable action that talks to the daemon. Disabled ones are dim, with no click handler.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: &'static str,
    pub label: &'static str,
    pub msg: ClientMsg,
    pub enabled: bool,
}

#[derive(Debug)]
pub struct HeaderView {
    pub pill: String,
    pub pill_tone: Tone,
}

#[derive(Debug)]
pub enum FocusView {
    /// The daemon's offline `Mode.label` says what still works and where to connect. No input.
    Offline { label: String },
    /// `markdown` is the shown page of the reply; `page` is (index, count), count 1 if it fits.
    Online { markdown: String, page: (usize, usize), busy: bool, input: InputView },
}

/// The Focus input line at the bottom; Enter sends `ClientMsg::Input`.
#[derive(Debug)]
pub struct InputView {
    pub text: String,
    pub tone: Tone,
    pub focused: bool,
    /// (command, what it does), listed while the input starts with "/".
    pub commands: Vec<(&'static str, &'static str)>,
}

/// Daemon slash commands, listed under the input when it starts with "/".
pub const SLASH_COMMANDS: [(&str, &str); 7] = [
    ("/hint", "a hint for this step"),
    ("/wait-what", "explain that again, plainly"),
    ("/mock", "one interview question; your next message is graded"),
    ("/next", "park this slice and move on"),
    ("/retro", "ideas to improve your setup"),
    ("/drill", "/drill [topic]: a practice drill"),
    ("/diagram", "/diagram [topic]: a concept diagram"),
];

#[derive(Debug)]
pub struct PickerView {
    pub message: Option<String>,
    pub tracks: Vec<TrackRow>,
    pub custom_hint: Option<&'static str>,
}

#[derive(Debug)]
pub struct TrackRow {
    pub title: String,
    pub goal: String,
    pub recommended: bool,
    /// The track's folder under the home (a bundled track's is its id).
    pub folder: String,
    /// Sent to the track's own daemon after the switch; `None` for a started custom track.
    pub start: Option<ClientMsg>,
    /// "Slice 3 of 10" or "Done · 10 slices", once the track has been started.
    pub progress: Option<String>,
    /// The track this window shows.
    pub current: bool,
}

/// Choose Track rows: every bundled track (recommended first), then started custom tracks. A
/// started one carries its progress; `current` is the folder this window shows.
/// "Slice 3 of 10", or "Done · 10 slices".
pub fn progress_label(p: &symbiote_core::home::Progress) -> String {
    if p.done {
        format!("Done · {} slices", p.of)
    } else {
        format!("Slice {} of {}", p.at, p.of)
    }
}

pub fn track_rows(bundled: &[TrackInfo], started: &[(String, symbiote_core::home::Progress)], current: Option<&str>) -> Vec<TrackRow> {
    let label = progress_label;
    let mut rows: Vec<TrackRow> = bundled
        .iter()
        .map(|t| {
            let s = started.iter().find(|(f, _)| *f == t.id);
            TrackRow { title: t.title.clone(), goal: t.capstone_goal.clone(), recommended: t.recommended, folder: t.id.clone(), start: Some(ClientMsg::StartTrack { track: t.id.clone() }), progress: s.map(|(_, p)| label(p)), current: current == Some(t.id.as_str()) }
        })
        .collect();
    for (f, p) in started.iter().filter(|(f, _)| !bundled.iter().any(|t| t.id == *f)) {
        rows.push(TrackRow { title: p.title.clone(), goal: p.goal.clone(), recommended: false, folder: f.clone(), start: None, progress: Some(label(p)), current: current == Some(f.as_str()) });
    }
    rows
}

#[derive(Debug)]
pub struct CourseRowView {
    pub folder: String,
    pub title: String,
    pub progress: String,
    /// The course this window shows: it opens nowhere new and is not archived from here.
    pub current: bool,
}

/// The Courses window: the New course field (or why it is off), live courses, archived ones.
#[derive(Debug)]
pub struct CoursesView {
    pub message: Option<&'static str>,
    pub new_off: Option<&'static str>,
    pub active: Vec<CourseRowView>,
    pub archived: Vec<CourseRowView>,
}

pub const COURSES_OFFLINE: &str = "A new course is generated by the assistant: connect one in Settings ▸ Assistant.";

pub fn courses_view(rows: &[(String, symbiote_core::home::Course, Option<symbiote_core::home::Progress>)], current: Option<&str>, offline: bool, switching: bool) -> CoursesView {
    let row = |(f, c, p): &(String, symbiote_core::home::Course, Option<symbiote_core::home::Progress>)| CourseRowView {
        folder: f.clone(),
        title: c.title.clone().or_else(|| p.as_ref().map(|p| p.title.clone())).unwrap_or_else(|| c.brief.chars().take(60).collect()),
        progress: p.as_ref().map(progress_label).unwrap_or_else(|| "Not generated yet".into()),
        current: current == Some(f.as_str()),
    };
    CoursesView {
        message: (!switching).then_some(SWITCH_OFF),
        new_off: if !switching { Some(SWITCH_OFF) } else { offline.then_some(COURSES_OFFLINE) },
        active: rows.iter().filter(|r| !r.1.archived).map(row).collect(),
        archived: rows.iter().filter(|r| r.1.archived).map(row).collect(),
    }
}

/// Shown above the rows when this window cannot switch (home.rs: a single-track folder that
/// could not be moved yet).
const CUSTOM_HINT: &str = "Or describe what you want to build in the Focus input — Symbiote compiles a course for it.";

pub const SWITCH_OFF: &str = "Switching tracks needs this project in its own folder, and Symbiote could not move it yet (another Symbiote window may be using it). Quit Symbiote and open it again to retry.";

#[derive(Debug)]
pub struct TaskView {
    pub band: BandView,
    pub anchor: Option<Vec<String>>,
    /// `None` while there is no active slice (the slice block is hidden).
    pub slice: Option<SliceView>,
    /// "Part N · ring name · capstone".
    pub part: Option<String>,
    pub lsp_errors: Vec<String>,
    pub notice: Option<String>,
    pub quiz_pointer: Option<&'static str>,
    pub reviews: Option<String>,
    /// Reference pages for this lesson, while it is open.
    pub needs: Vec<RefLink>,
}

/// The status band across the top of the pane: the probe result is its fill. "Run probe" sits on
/// the band's first line: it runs the probe in the Probe session (`ProbeRun`), never in the
/// learner's terminal. The probe command has "Copy" next to it; then the error pointer.
#[derive(Debug)]
pub struct BandView {
    pub status: &'static str,
    pub tone: Tone,
    /// `None` with no active slice.
    pub probe_cmd: Option<String>,
    pub run: Button,
    pub stderr_pointer: Option<String>,
    /// What the red means in one sentence, and the page about it.
    pub explain: Option<RefLink>,
}

/// One of pair mode's notes, with the way to its neighbours.
#[derive(Debug)]
pub struct PairNoteView {
    pub by: &'static str,
    pub tone: Tone,
    pub text: String,
    pub page: Option<RefLink>,
    /// "2 of 3", when there are several.
    pub at: Option<String>,
    pub prev: Option<u64>,
    pub next: Option<u64>,
    /// What dismissing marks as read.
    pub last: u64,
}

#[derive(Debug)]
pub struct SliceView {
    /// The goal, without the slice id.
    pub title: String,
    /// "Next: <current step>"; `None` once every step is done.
    pub next: Option<String>,
    pub files: Option<String>,
    pub steps: Vec<StepView>,
    pub checks: Vec<CheckView>,
    /// "Show hint" (`/hint`, any tier) until the hint shows or the probe is green.
    pub show_hint: Option<Button>,
}

#[derive(Debug)]
pub struct StepView {
    pub mark: &'static str,
    pub mark_tone: Tone,
    /// Inline Markdown.
    pub text: String,
    pub text_tone: Tone,
}

/// One static check, shown as a step in the progress row; `copy` is the raw command its Copy
/// button copies.
#[derive(Debug)]
pub struct CheckView {
    pub mark: &'static str,
    pub tone: Tone,
    pub label: String,
    pub copy: String,
    pub output: Option<String>,
}

#[derive(Debug)]
pub struct QuizCardView {
    pub title: &'static str,
    pub concept: Option<String>,
    pub prompt: Option<String>,
    pub question: String,
    pub options: Vec<OptionView>,
    pub result: Option<ResultView>,
    pub advance: Option<Button>,
}

/// An answer option, in painted (shuffled) order. `choice` is its authored index.
#[derive(Debug)]
pub struct OptionView {
    pub text: String,
    pub choice: usize,
    pub state: OptionState,
}

#[derive(Debug)]
pub enum OptionState {
    /// Clickable. `Some`: the message the click sends; `None`: answered locally, nothing sent.
    Open(Option<ClientMsg>),
    Right,
    WrongPick,
    Other,
}

#[derive(Debug)]
pub struct ResultView {
    pub line: &'static str,
    pub tone: Tone,
    pub explanation: Option<String>,
}

/// The drawer under the terminal: the tab bar (always shown) and, when expanded, the body.
#[derive(Debug)]
pub struct DrawerView {
    pub tabs: Vec<TabView>,
    /// `None` while collapsed: only the tab bar takes terminal rows.
    pub body: Option<DrawerBody>,
}

/// The open tab: one card, ‹ › paging when it has several.
#[derive(Debug)]
pub struct DrawerBody {
    pub card: Option<DrawerCard>,
    /// Map tab: the newest map notes, beside the diagram.
    pub side: Option<DrawerCard>,
    pub page: Option<PageView>,
    /// Shown when the open tab has no card.
    pub empty: Option<&'static str>,
    /// Probe tab with its session started: the body is that shell.
    pub probe_terminal: bool,
    /// The open tab's trigger: Show map (Map) or Practice (Practice), flag-gated.
    pub action: Option<Button>,
    /// Practice tab: the topics to choose from (none when there is only one to offer).
    pub topics: Vec<String>,
}

#[derive(Debug)]
pub struct TabView {
    pub tab: DrawerTab,
    pub label: &'static str,
    /// The drawer is expanded on this tab; a click on it collapses the drawer.
    pub open: bool,
    /// A card arrived while this tab wasn't showing.
    pub unread: bool,
    pub count: usize,
}

/// "2 of 3"; `prev`/`next` are the card keys the arrows show.
#[derive(Debug)]
pub struct PageView {
    pub at: String,
    pub prev: Option<String>,
    pub next: Option<String>,
}

#[derive(Debug)]
pub enum DrawerCard {
    /// `TasksView.hint`.
    Hint(String),
    /// `TasksView.lesson`: the shape of the fix (Tier 0).
    Lesson(String),
    Aid(AidCardView),
}

/// An aid card; its "×" dismisses `id`.
#[derive(Debug)]
pub struct AidCardView {
    pub id: String,
    pub title: String,
    /// Model-written: painted in the assistant colour.
    pub assistant: bool,
    pub practice_pill: bool,
    pub body: AidBodyView,
}

#[derive(Debug)]
pub enum AidBodyView {
    /// Numbered, inline Markdown.
    Steps(Vec<String>),
    /// Drawn from `graph`; `lines` is the text fallback (too big to draw, or nothing to draw).
    Diagram { lines: Vec<String>, graph: Graph },
    Drill { question: String, practice_note: Option<&'static str>, assistant_note: Option<&'static str>, options: Vec<OptionView>, result: Option<ResultView> },
}

/// The slim strip above the input: "Say" chips; a click expands the full glossary.
#[derive(Debug)]
pub struct GlossaryCardView {
    pub chips: Vec<String>,
    /// "Glossary" or "Glossary · n earned": opens the Glossary modal.
    pub toggle: String,
}

#[derive(Debug)]
pub struct GlossaryDetail {
    pub slice_empty: Option<&'static str>,
    /// ("Not:" phrase, "Say:" phrase), quoted.
    pub swaps: Vec<(String, String)>,
    pub earned_empty: Option<&'static str>,
    pub story: Option<String>,
    /// One page of earned terms, newest first.
    pub terms: Vec<TermView>,
    /// (index, count) of the terms pages; count is 1 when they all fit.
    pub page: (usize, usize),
}

/// Earned terms on one page of the Glossary modal's right column.
pub const TERMS_PER_PAGE: usize = 6;

#[derive(Debug)]
pub struct TermView {
    pub term: String,
    pub definition: String,
    pub avoid: Option<String>,
}

fn result_line(correct: bool) -> (&'static str, Tone) {
    (if correct { "Correct." } else { "Not quite — the green one holds." }, if correct { Tone::Green } else { Tone::Amber })
}

const HINT_KEY: &str = "task:hint";
const LESSON_KEY: &str = "task:lesson";
pub const PROBE_KEY: &str = "probe:run";

/// The tab a trigger button opens.
fn button_tab(m: &ClientMsg) -> Option<DrawerTab> {
    match m {
        ClientMsg::ShowMap => Some(DrawerTab::Map),
        ClientMsg::Practice { .. } => Some(DrawerTab::Practice),
        ClientMsg::Input { text } if text == "/hint" => Some(DrawerTab::Help),
        _ => None,
    }
}

fn aid_card(p: &PinnedAid) -> AidCardView {
    AidCardView {
        id: p.aid.id.clone(),
        title: p.aid.title.clone(),
        assistant: assistant_written(&p.aid),
        practice_pill: is_practice(&p.aid.body),
        body: match &p.aid.body {
            AidBody::Steps(steps) => AidBodyView::Steps(steps.clone()),
            AidBody::Diagram(g) => AidBodyView::Diagram { lines: diagram_lines(g), graph: g.clone() },
            AidBody::Drill(q) => AidBodyView::Drill {
                question: q.question.clone(),
                practice_note: is_practice(&p.aid.body).then_some(PRACTICE_NOTE),
                assistant_note: assistant_written(&p.aid).then_some(ASSISTANT_NOTE),
                options: p
                    .order
                    .iter()
                    .map(|&orig| OptionView {
                        text: q.options[orig].clone(),
                        choice: orig,
                        state: match p.practice {
                            Some(_) if orig == q.answer_index => OptionState::Right,
                            Some(r) if r.chosen == orig => OptionState::WrongPick,
                            Some(_) => OptionState::Other,
                            None => OptionState::Open(None),
                        },
                    })
                    .collect(),
                result: p.practice.map(|r| {
                    let (line, tone) = result_line(r.correct);
                    ResultView { line, tone, explanation: q.explanation.clone() }
                }),
            },
        },
    }
}

impl UiState {
    /// Folds in one daemon message. A new card (aid, hint, lesson) lands in its drawer tab. The
    /// terminal font is the caller's.
    pub fn apply(&mut self, m: UiMsg) {
        match m {
            UiMsg::Mode { offline, label, reason, .. } => {
                self.offline = offline;
                self.mode_label = label;
                self.mode_reason = reason;
            }
            UiMsg::SetFocus { text, busy } => {
                // Streaming resends the whole reply so far; anything else is a new reply.
                if !text.starts_with(&self.focus_text) {
                    self.focus_page = 0;
                }
                self.focus_text = text;
                self.focus_busy = busy;
            }
            UiMsg::SetTasks(t) => {
                self.aids.on_slice(&t.slice_id, &t.probe_status);
                self.probe.on_status(&t.probe_status);
                let (old_hint, old_lesson) = self.tasks.as_ref().map(|o| (o.hint.clone(), o.lesson.clone())).unwrap_or_default();
                let (new_hint, new_lesson) = (t.hint.is_some() && t.hint != old_hint, t.lesson.is_some() && t.lesson != old_lesson);
                self.tasks = Some(t);
                self.picker = None;
                if new_lesson {
                    self.drawer.arrived(DrawerTab::Help, LESSON_KEY);
                }
                if new_hint {
                    self.drawer.arrived(DrawerTab::Help, HINT_KEY);
                }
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
                self.flags = config.flags.clone();
                self.config = config;
            }
            UiMsg::PushAid { aid } => {
                self.practice_btn.on_aid(&aid);
                let (tab, key) = (aid_tab(&aid), format!("aid:{}", aid.id));
                if self.aids.push(aid) {
                    self.drawer.arrived(tab, &key);
                }
            }
            UiMsg::Capstone { board } => {
                let checked = |b: &Option<CapstoneView>, id: &str| b.as_ref().and_then(|b| b.steps.iter().find(|s| s.id == id)).and_then(|s| s.checked.clone());
                if self.board_check.as_ref().is_some_and(|(id, _)| checked(&self.board, id) != checked(&board, id)) {
                    self.board_check = None;
                }
                self.board = board;
                // The file can change under the app: never keep showing a step that is gone.
                if self.board_step.as_ref().is_some_and(|id| !self.board.iter().flat_map(|b| &b.steps).any(|s| s.id == *id)) {
                    self.board_step = None;
                }
            }
            UiMsg::Challenge { view } => self.ch = Some(view),
            UiMsg::Pair { view } => {
                // A restarted daemon counts from one again.
                let newest = |v: &PairView| v.notes.last().map_or(0, |n| n.id);
                if newest(&view) < newest(&self.pair) {
                    (self.pair_at, self.pair_read) = (None, 0);
                }
                self.pair = view;
            }
            UiMsg::ControlResult { .. } => {}
        }
    }

    /// The local effect of clicking a daemon button, before its message is sent. `false`: the
    /// click is swallowed (Practice already waiting, Run probe busy). Show map, Practice and Show
    /// hint open the drawer on their tab: the learner asked, so the drawer may take terminal rows.
    /// Run probe never opens or switches anything: its output only dots the Probe tab.
    pub fn clicked(&mut self, msg: &ClientMsg, now: Instant) -> bool {
        if matches!(msg, ClientMsg::Practice { .. }) && !self.practice_btn.click(now) {
            return false;
        }
        if matches!(msg, ClientMsg::RunProbe) {
            let status = self.tasks.as_ref().map_or("", |t| t.probe_status.as_str());
            if !self.probe.click(status, now) {
                return false;
            }
            // A sandboxed run has no shell to show: its result is on the band alone.
            if !self.tasks.as_ref().is_some_and(|t| t.sandboxed) {
                self.drawer.arrived(DrawerTab::Probe, PROBE_KEY);
            }
        }
        if let Some(tab) = button_tab(msg) {
            self.drawer.open(tab);
        }
        true
    }

    /// The local effect of sending Focus input: `/diagram` and `/drill` open the drawer on the
    /// tab their card lands in.
    pub fn submitted(&mut self, text: &str) {
        match text.split_whitespace().next() {
            Some("/diagram") => self.drawer.open(DrawerTab::Map),
            Some("/drill") => self.drawer.open(DrawerTab::Practice),
            _ => {}
        }
    }

    /// The board is on screen: its messages count as read.
    pub fn board_read(&mut self) {
        if let Some(m) = self.board.as_ref().and_then(|b| b.messages.last()) {
            self.board_seen = m.ts.clone();
        }
    }

    /// Where to look first: what waits for the learner's review, else what they are doing, else
    /// the next step whose lesson is done.
    pub fn board_next(&self) -> Option<String> {
        let steps = &self.board.as_ref()?.steps;
        let find = |f: fn(&CapStep) -> bool| steps.iter().find(|s| f(s)).map(|s| s.id.clone());
        find(|s| s.state == "review").or_else(|| find(|s| s.state == "doing")).or_else(|| find(|s| s.state == "todo" && s.ready))
    }

    /// The header's link to the board: progress, then what is waiting for the learner.
    pub fn view_board_link(&self) -> Option<(String, Tone)> {
        let b = self.board.as_ref()?;
        if !b.exists || b.steps.is_empty() {
            return Some(("Capstone".into(), if b.error.is_some() { Tone::Amber } else { Tone::Dim }));
        }
        let count = |st: &str| b.steps.iter().filter(|s| s.state == st).count();
        let label = format!("Capstone {}/{}", count("done"), b.steps.len());
        let unread = b.messages.iter().filter(|m| m.by != YOU && m.ts > self.board_seen).count();
        let waiting: Vec<String> = [(count("review"), "to review"), (unread, "new")].into_iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {w}")).collect();
        Some(if waiting.is_empty() { (label, Tone::Dim) } else { (format!("{label} · {}", waiting.join(" · ")), Tone::Amber) })
    }

    pub fn view_board(&self, now: Instant, now_ms: i64) -> Option<BoardView> {
        let b = self.board.as_ref()?;
        let sel = self.board_step.as_deref();
        let mut groups: Vec<(String, Vec<BoardRow>)> = vec![];
        for s in &b.steps {
            let (mark, tone) = match s.state.as_str() {
                "done" => ("✓", Tone::Green),
                "review" => ("?", Tone::Amber),
                "doing" => ("●", Tone::Text),
                _ => ("○", Tone::Dim),
            };
            let row = BoardRow { id: s.id.clone(), mark, tone, title: s.title.clone(), waits: !s.ready, selected: sel == Some(&s.id) };
            match groups.last_mut().filter(|(g, _)| *g == s.group) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((s.group.clone(), vec![row])),
            }
        }
        let step = b.steps.iter().find(|s| Some(s.id.as_str()) == sel).map(|s| {
            let running = self.board_check.as_ref().is_some_and(|(id, t)| *id == s.id && now.duration_since(*t) < PROBE_WAIT);
            BoardStep {
                title: s.title.clone(),
                states: STATE_LABELS.map(|(state, label)| (label, s.state == state, CapstoneOp::SetState { id: s.id.clone(), state: state.into() })),
                waits: s.after.as_ref().filter(|_| !s.ready).map(|a| format!("Comes after the lesson {a}. You can read ahead.")),
                why: s.why.clone(),
                how: s.how.clone(),
                check: s.check.clone().map(|cmd| BoardCheck {
                    result: s.checked.as_ref().filter(|_| !running).map(|c| {
                        let (what, ts) = c.rsplit_once(" · ").unwrap_or((c, ""));
                        (format!("Last run {what} {}", ago(ts, now_ms)).trim().to_string(), if what == "passed" { Tone::Green } else { Tone::Red })
                    }),
                    running,
                    cmd,
                }),
                proof: s.proof.clone(),
            }
        });
        let messages = b.messages.iter().rev().filter(|m| sel.is_none() || m.on.as_deref() == sel);
        Some(BoardView {
            title: if b.title.is_empty() { "Capstone".into() } else { b.title.clone() },
            goal: b.goal.clone(),
            error: b.error.clone(),
            create: (!b.exists).then_some(CapstoneOp::Start),
            groups,
            step,
            messages: messages
                .map(|m| BoardMsg {
                    head: [Some(if m.by == YOU { "You".to_string() } else { m.by.clone() }), Some(ago(&m.ts, now_ms)), m.on.clone().filter(|_| sel.is_none())].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
                    tone: if m.by == YOU { Tone::Text } else { Tone::Assistant },
                    text: m.text.clone(),
                })
                .collect(),
            answering: b.pending,
            can_ask: !self.offline && !b.pending,
        })
    }

    /// The pair note to show: the one being read, else the newest that wasn't dismissed.
    pub fn view_pair_note(&self) -> Option<PairNoteView> {
        let notes: Vec<&PairNote> = self.pair.notes.iter().filter(|n| n.id > self.pair_read).collect();
        let last = notes.last().filter(|_| self.pair.state != "off")?.id;
        let i = self.pair_at.and_then(|id| notes.iter().position(|n| n.id == id)).unwrap_or(notes.len() - 1);
        let n = notes[i];
        let (by, tone) = if n.by == "assistant" { ("Assistant", Tone::Assistant) } else { ("Tip", Tone::Text) };
        Some(PairNoteView {
            by,
            tone,
            text: n.text.clone(),
            page: n.page.clone(),
            at: (notes.len() > 1).then(|| format!("{} of {}", i + 1, notes.len())),
            prev: i.checked_sub(1).map(|i| notes[i].id),
            next: notes.get(i + 1).map(|n| n.id),
            last,
        })
    }

    /// Pair mode's line under the input: whether it is on, and what the assistant has cost so far.
    pub fn view_pair_switch(&self) -> String {
        if !self.flags.pair_mode {
            return "Pair: off".into();
        }
        match self.pair.state.as_str() {
            "tips" => "Pair: on · built-in tips only, no assistant".into(),
            "paused" => "Pair: on · quiet in this folder".into(),
            "watching" if self.pair.looks > 0 => format!("Pair: on · {} look{}, about {} tokens", self.pair.looks, if self.pair.looks == 1 { "" } else { "s" }, self.pair.tokens),
            "watching" => "Pair: on · watching".into(),
            _ => "Pair: on…".into(),
        }
    }

    pub fn view_header(&self) -> HeaderView {
        // Offline, the Focus region shows the daemon's own label; the pill stays short.
        if self.offline {
            return HeaderView { pill: "Offline".into(), pill_tone: Tone::Dim };
        }
        HeaderView { pill: format!("Assistant: {}", self.mode_label), pill_tone: Tone::Assistant }
    }

    /// `input`: the text typed so far; `focused`: the input has keyboard focus.
    pub fn view_focus(&self, input: &str, focused: bool) -> FocusView {
        if self.offline {
            return FocusView::Offline { label: self.mode_label.clone() };
        }
        let placeholder = "Ask, or type / for commands";
        let (text, tone) = if input.is_empty() && !focused { (placeholder.to_string(), Tone::Dim) } else { (format!("{}{}", input, if focused { "▏" } else { "" }), Tone::Text) };
        let word = input.split_whitespace().next().unwrap_or("");
        let commands = if input.starts_with('/') { SLASH_COMMANDS.iter().copied().filter(|(c, _)| c.starts_with(word)).collect() } else { vec![] };
        let mut pages = reply_pages(&self.focus_text);
        let page = self.focus_page.min(pages.len() - 1);
        let markdown = std::mem::take(&mut pages[page]);
        FocusView::Online { markdown, page: (page, pages.len()), busy: self.focus_busy, input: InputView { text, tone, focused, commands } }
    }

    /// The amber line under the header while the daemon is down.
    pub fn view_connection(&self) -> Option<String> {
        if !self.connected {
            return Some(self.conn_error.clone().unwrap_or_else(|| "Starting the symbiote daemon…".into()));
        }
        None
    }

    pub fn view_picker(&self) -> Option<PickerView> {
        let (tracks, allow_custom, message) = self.picker.as_ref()?;
        Some(PickerView {
            message: message.clone(),
            tracks: track_rows(tracks, &[], None),
            custom_hint: allow_custom.then_some(CUSTOM_HINT),
        })
    }

    /// The Choose Track window, with or without a track running: the daemon's picker when it sent
    /// one, else `bundled`; `started` and `current` from the home's folders (home.rs). A custom
    /// brief only starts from a window with no track, where the Focus input is free for it.
    pub fn view_tracks(&self, bundled: &[TrackInfo], started: &[(String, symbiote_core::home::Progress)], current: Option<&str>, switching: bool) -> PickerView {
        let (bundled, allow_custom, message) = match &self.picker {
            Some((t, a, m)) => (t.as_slice(), *a, m.clone()),
            None => (bundled, false, None),
        };
        PickerView {
            message: message.or_else(|| (!switching).then(|| SWITCH_OFF.to_string())),
            tracks: track_rows(bundled, started, current),
            custom_hint: (allow_custom && switching).then_some(CUSTOM_HINT),
        }
    }

    pub fn view_task(&self, now: Instant) -> Option<TaskView> {
        let t = self.tasks.as_ref()?;
        let has_slice = !t.slice_id.is_empty();
        let (status, tone) = match t.probe_status.as_str() {
            "green" => ("Passing", Tone::Green),
            "red" => ("Failing", Tone::Red),
            "running" => ("Running", Tone::Amber),
            "verifying" => ("Verifying", Tone::Amber),
            _ => ("Not run yet", Tone::Dim),
        };
        let band = BandView {
            status,
            tone,
            probe_cmd: has_slice.then(|| t.probe_cmd.clone()),
            run: {
                let busy = self.probe.busy(&t.probe_status, now);
                Button { id: "run-probe", label: if busy { "Running…" } else { "Run probe" }, msg: ClientMsg::RunProbe, enabled: has_slice && !busy }
            },
            stderr_pointer: t.stderr_pointer.clone(),
            explain: t.explain.clone(),
        };
        let slice = has_slice.then(|| {
            let next = t.steps.iter().position(|s| !s.done);
            let steps = t.steps.iter().enumerate()
                .map(|(i, s)| {
                    let (mark, mark_tone) = if s.done { ("✓", Tone::Green) } else if Some(i) == next { ("●", Tone::Text) } else { ("○", Tone::Dim) };
                    StepView { mark, mark_tone, text: s.text.clone(), text_tone: if s.done { Tone::Dim } else { Tone::Text } }
                })
                .collect();
            let checks = t.static_checks.iter()
                .map(|ch| {
                    let (mark, tone) = match ch.status.as_str() {
                        "pass" => ("✓", Tone::Green),
                        "fail" => ("✗", Tone::Red),
                        "running" => ("●", Tone::Amber),
                        _ => ("○", Tone::Dim),
                    };
                    CheckView {
                        mark,
                        tone,
                        label: check_label(&ch.cmd).to_string(),
                        copy: ch.cmd.clone(),
                        output: (!ch.output_head.is_empty()).then(|| ch.output_head.lines().take(6).collect::<Vec<_>>().join("\n")),
                    }
                })
                .collect();
            SliceView {
                title: t.goal.clone(),
                next: next.map(|i| format!("Next: {}", t.steps[i].text)),
                files: (!t.target_files.is_empty()).then(|| format!("files: {}", t.target_files.join(", "))),
                steps,
                checks,
                show_hint: (t.hint.is_none() && t.probe_status != "green").then(|| Button { id: "show-hint", label: "Show hint", msg: ClientMsg::Input { text: "/hint".into() }, enabled: true }),
            }
        });
        Some(TaskView {
            band,
            anchor: t.anchor.as_ref().map(|a| a.lines().map(str::to_string).collect()),
            slice,
            part: (!t.capstone.is_empty()).then(|| format!("Part {} · {} · {}", t.ring + 1, t.ring_name, t.capstone)),
            lsp_errors: t.lsp_errors.iter().map(|e| format!("nvim lsp · {e}")).collect(),
            notice: t.notice.clone(),
            quiz_pointer: quiz_pointer(&t.probe_status, self.quiz.as_ref().map(|q| q.result.is_some())),
            reviews: review_line(t.due_items, t.open_misconceptions),
            needs: t.refs.clone(),
        })
    }

    pub fn view_quiz(&self) -> Option<QuizCardView> {
        let q = self.quiz.as_ref()?;
        let title = match q.quiz.kind.as_str() {
            "review" => "Review",
            "warmup" => "Warmup",
            _ => "Drill",
        };
        let id = q.quiz.id.clone();
        let options = q
            .order
            .iter()
            .map(|&orig| OptionView {
                text: q.quiz.options[orig].clone(),
                choice: orig,
                state: match &q.result {
                    Some((_, right, _)) if orig == *right => OptionState::Right,
                    Some(_) if q.chosen == Some(orig) => OptionState::WrongPick,
                    Some(_) => OptionState::Other,
                    None => OptionState::Open(Some(ClientMsg::QuizAnswer { quiz_id: id.clone(), choice: orig })),
                },
            })
            .collect();
        let result = q.result.as_ref().map(|(correct, _, expl)| {
            let (line, tone) = result_line(*correct);
            ResultView { line, tone, explanation: expl.clone() }
        });
        Some(QuizCardView {
            title,
            concept: (!q.quiz.concept.is_empty()).then(|| format!("concept · {}", q.quiz.concept)),
            prompt: q.quiz.prompt.clone(),
            question: q.quiz.question.clone(),
            options,
            advance: result.is_some().then_some(Button { id: "advance", label: "Continue →", msg: ClientMsg::Advance, enabled: true }),
            result,
        })
    }

    /// One tab's cards with their keys, in paging order. Help: the hint, assistant notes (newest
    /// first), the lesson. Map and Practice: their aids, newest first. Drill answers stay local
    /// (`Aids::answer`); nothing is sent to the daemon.
    fn drawer_cards(&self, tab: DrawerTab) -> Vec<(String, DrawerCard)> {
        let t = self.tasks.as_ref();
        let mut v = vec![];
        if let Some(h) = t.and_then(|t| t.hint.clone()).filter(|_| tab == DrawerTab::Help) {
            v.push((HINT_KEY.to_string(), DrawerCard::Hint(h)));
        }
        v.extend(self.aids.pinned().iter().rev().filter(|p| aid_tab(&p.aid) == tab).map(|p| (format!("aid:{}", p.aid.id), DrawerCard::Aid(aid_card(p)))));
        if let Some(l) = t.and_then(|t| t.lesson.clone()).filter(|_| tab == DrawerTab::Help) {
            v.push((LESSON_KEY.to_string(), DrawerCard::Lesson(l)));
        }
        v
    }

    pub fn view_drawer(&self, now: Instant) -> DrawerView {
        let tabs = TABS
            .iter()
            .map(|&tab| {
                let count = if tab == DrawerTab::Probe { usize::from(self.probe.started) } else { self.drawer_cards(tab).len() };
                TabView { tab, label: tab.label(), open: self.drawer.expanded && tab == self.drawer.active, unread: self.drawer.unread(tab) && count > 0, count }
            })
            .collect();
        DrawerView { tabs, body: self.drawer.expanded.then(|| self.drawer_body(now)) }
    }

    fn drawer_body(&self, now: Instant) -> DrawerBody {
        let active = self.drawer.active;
        let mut cards = self.drawer_cards(active);
        // Map: with a diagram to show, the newest map notes sit beside it instead of on a page.
        let is_diagram = |c: &DrawerCard| matches!(c, DrawerCard::Aid(a) if matches!(a.body, AidBodyView::Diagram { .. }));
        let is_notes = |c: &DrawerCard| matches!(c, DrawerCard::Aid(a) if matches!(a.body, AidBodyView::Steps(_)));
        let side = (active == DrawerTab::Map && cards.iter().any(|(_, c)| is_diagram(c))).then(|| cards.iter().position(|(_, c)| is_notes(c))).flatten().map(|i| cards.remove(i).1);
        let keys: Vec<String> = cards.iter().map(|(k, _)| k.clone()).collect();
        let at = self.drawer.shown(active).and_then(|k| keys.iter().position(|x| x == k)).unwrap_or(0);
        let page = (keys.len() > 1).then(|| PageView { at: format!("{} of {}", at + 1, keys.len()), prev: at.checked_sub(1).map(|i| keys[i].clone()), next: keys.get(at + 1).cloned() });
        let card = (at < cards.len()).then(|| cards.swap_remove(at).1);
        // Not tied to the input bar, so these work in Tier 0. None while the tab's flag is off.
        let has_slice = self.tasks.as_ref().map(|t| !t.slice_id.is_empty());
        let action = has_slice.and_then(|has_slice| {
            task_buttons(&self.flags, has_slice).into_iter().find(|(_, m)| button_tab(m) == Some(active)).map(|(label, msg)| {
                // Disabled until the practice aid lands or the wait times out.
                let waiting = matches!(msg, ClientMsg::Practice { .. }) && self.practice_btn.waiting(now);
                Button { id: label, label: if waiting { "Working…" } else { label }, msg, enabled: !waiting }
            })
        });
        let topics = match (&self.tasks, &action) {
            (Some(t), Some(_)) if active == DrawerTab::Practice && t.practice_topics.len() > 1 => t.practice_topics.clone(),
            _ => vec![],
        };
        // The Probe tab has no cards: once its session is started, the body is that shell.
        let probe_terminal = active == DrawerTab::Probe && self.probe.started;
        DrawerBody {
            empty: (card.is_none() && !probe_terminal && active != DrawerTab::Reference).then_some(match active {
                DrawerTab::Help => "Hints, the shape of the fix and assistant notes appear here.",
                DrawerTab::Map => "Show map draws the files this slice touches.",
                DrawerTab::Practice => "Practice drills appear here. They don't count toward the slice.",
                DrawerTab::Probe => "Run probe runs the probe here, in a shell of its own; your terminal is left alone.",
                DrawerTab::Reference => "",
            }),
            probe_terminal,
            card,
            side,
            page,
            action,
            topics,
        }
    }

    pub fn view_glossary(&self) -> GlossaryCardView {
        let g = &self.glossary;
        let toggle = match g.terms.len() {
            0 => "Glossary".to_string(),
            n => format!("Glossary · {n} earned"),
        };
        GlossaryCardView { chips: g.trigger_words.clone(), toggle }
    }

    /// The Glossary modal. "This slice": vocabulary shown from slice start. "Earned": terms and the
    /// story, added at green; newest term first, `TERMS_PER_PAGE` to a page (`page` is clamped).
    pub fn view_glossary_detail(&self, page: usize) -> GlossaryDetail {
        let g = &self.glossary;
        let count = g.terms.len().div_ceil(TERMS_PER_PAGE).max(1);
        let page = page.min(count - 1);
        GlossaryDetail {
            slice_empty: (g.trigger_words.is_empty() && g.say_this_not_that.is_empty()).then_some("Words to use appear here when a slice starts."),
            swaps: g.say_this_not_that.iter().map(|s| (format!("“{}”", s.avoid), format!("“{}”", s.say))).collect(),
            earned_empty: (g.terms.is_empty() && g.story.is_none()).then_some("Terms are earned: they appear here when a slice goes green."),
            story: g.story.clone(),
            terms: g.terms.iter().rev().skip(page * TERMS_PER_PAGE).take(TERMS_PER_PAGE)
                .map(|e| TermView { term: format!("{}: ", e.term), definition: e.definition.clone(), avoid: (!e.avoid.is_empty()).then(|| format!("avoid: {}", e.avoid.join(", "))) })
                .collect(),
            page: (page, count),
        }
    }
}

/// Rows one sidebar page holds, and characters per row, at the 12 px pane font in the 520 px pane.
const PAGE_ROWS: usize = 11;
const ROW_CHARS: usize = 64;

/// Splits a Markdown reply into pages that fit the Focus region without scrolling. Breaks fall
/// between blocks (blank lines outside code fences); a block taller than a page is cut between
/// its lines, and a cut code block is closed and reopened so each page still renders as code.
/// Always at least one page.
// ponytail: row count is an estimate from character width; the region still scrolls if a page overflows.
pub fn reply_pages(md: &str) -> Vec<String> {
    fn rows(line: &str) -> usize {
        line.chars().count().div_ceil(ROW_CHARS).max(1)
    }
    // Blocks as lists of source lines.
    let mut blocks: Vec<Vec<&str>> = vec![];
    let (mut cur, mut fenced) = (vec![], false);
    for l in md.lines() {
        if l.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if l.trim().is_empty() && !fenced {
            if !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(l);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur);
    }
    let mut pages: Vec<String> = vec![];
    let (mut page, mut used) = (String::new(), 0);
    let mut flush = |page: &mut String, used: &mut usize| {
        if !page.is_empty() {
            pages.push(std::mem::take(page));
        }
        *used = 0;
    };
    for b in blocks {
        let code = b[0].trim_start().starts_with("```");
        let h: usize = b.iter().map(|l| rows(l)).sum::<usize>() + 1; // +1: the gap between blocks
        if used + h > PAGE_ROWS {
            flush(&mut page, &mut used);
        }
        if h <= PAGE_ROWS {
            page.push_str(&b.join("\n"));
            page.push_str("\n\n");
            used += h;
            continue;
        }
        // Taller than a page: cut between lines.
        let fence = if code { b[0] } else { "" };
        let body = if code { &b[1..b.len() - usize::from(b.len() > 1 && b[b.len() - 1].trim_start().starts_with("```"))] } else { &b[..] };
        let mut chunk: Vec<&str> = vec![];
        let mut ch = usize::from(code) * 2;
        for l in body {
            if ch + rows(l) > PAGE_ROWS && !chunk.is_empty() {
                page = if code { format!("{fence}\n{}\n```\n\n", chunk.join("\n")) } else { format!("{}\n\n", chunk.join("\n")) };
                flush(&mut page, &mut used);
                chunk.clear();
                ch = usize::from(code) * 2;
            }
            chunk.push(l);
            ch += rows(l);
        }
        page = if code { format!("{fence}\n{}\n```\n\n", chunk.join("\n")) } else { format!("{}\n\n", chunk.join("\n")) };
        used = ch + 1;
    }
    flush(&mut page, &mut used);
    for p in &mut pages {
        p.truncate(p.trim_end().len());
    }
    if pages.is_empty() {
        pages.push(String::new());
    }
    pages
}

#[cfg(test)]
mod tests {
    #[test]
    fn earned_terms_page_newest_first() {
        let mut s = super::UiState::default();
        s.glossary.terms = (0..8).map(|i| symbiote_core::model::GlossaryEntry { term: format!("t{i}"), definition: String::new(), avoid: vec![] }).collect();
        let p0 = s.view_glossary_detail(0);
        assert_eq!((p0.page, p0.terms.len(), p0.terms[0].term.as_str()), ((0, 2), super::TERMS_PER_PAGE, "t7: "));
        let p1 = s.view_glossary_detail(9);
        assert_eq!((p1.page, p1.terms.len(), p1.terms[1].term.as_str()), ((1, 2), 2, "t0: "), "past the end clamps to the last page");
        s.glossary.terms.clear();
        assert_eq!(s.view_glossary_detail(0).page, (0, 1));
    }

    /// Reading clears "new" but not "to review"; a check stops running when its result arrives,
    /// not when someone else's message does; a step that left the file is no longer selected.
    #[test]
    fn board_follows_the_file() {
        let step = |checked: Option<&str>| CapStep { id: "a".into(), state: "review".into(), checked: checked.map(Into::into), ..Default::default() };
        let msg = |ts: &str| CapMsg { by: "codex".into(), ts: ts.into(), on: None, text: String::new() };
        let send = |s: &mut UiState, steps: Vec<CapStep>, messages: Vec<CapMsg>| s.apply(UiMsg::Capstone { board: Some(CapstoneView { exists: true, steps, messages, ..Default::default() }) });
        let mut s = UiState::default();
        send(&mut s, vec![step(None)], vec![msg("1")]);
        assert_eq!(s.view_board_link().unwrap().0, "Capstone 0/1 · 1 to review · 1 new");
        s.board_read();
        assert_eq!(s.view_board_link().unwrap().0, "Capstone 0/1 · 1 to review");
        s.board_step = Some("a".into());
        s.board_check = Some(("a".into(), Instant::now()));
        send(&mut s, vec![step(None)], vec![msg("1"), msg("2")]);
        assert!(s.board_check.is_some() && s.view_board_link().unwrap().0.ends_with("1 new"));
        send(&mut s, vec![step(Some("passed · x"))], vec![msg("1")]);
        assert!(s.board_check.is_none());
        send(&mut s, vec![], vec![]);
        assert_eq!(s.board_step, None);
    }

    /// The pasted brief must work in a shell from any folder, whatever the path looks like.
    #[test]
    fn the_brief_quotes_its_paths() {
        let b = agent_brief(Path::new("/tmp/it's here"), Path::new("/Apps/My App/symbiote"), Some("a"));
        assert!(b.contains(r"'/Apps/My App/symbiote' capstone --root '/tmp/it'\''s here' say"), "{b}");
        assert!(b.contains("--on a"));
    }

    #[test]
    fn short_replies_are_one_page_and_long_ones_split_between_blocks() {
        assert_eq!(super::reply_pages(""), vec![String::new()]);
        assert_eq!(super::reply_pages("Hello **there**.\n\nSecond."), vec!["Hello **there**.\n\nSecond.".to_string()]);
        let paras: Vec<String> = (0..8).map(|i| format!("Paragraph {i}.")).collect();
        let pages = super::reply_pages(&paras.join("\n\n"));
        assert_eq!(pages.len(), 2, "{pages:?}");
        assert!(pages[0].starts_with("Paragraph 0.") && pages[1].starts_with("Paragraph 5."), "{pages:?}");
        assert_eq!(pages.concat().matches("Paragraph").count(), 8, "nothing is lost");
    }

    #[test]
    fn a_tall_code_block_is_cut_and_each_piece_stays_code() {
        let code: Vec<String> = (0..30).map(|i| format!("let x{i} = {i};")).collect();
        let pages = super::reply_pages(&format!("```rust\n{}\n```", code.join("\n")));
        assert!(pages.len() >= 3, "{pages:?}");
        for p in &pages {
            assert!(p.starts_with("```rust\n") && p.ends_with("\n```"), "{p}");
        }
        assert_eq!(pages.concat().matches("let x").count(), 30);
    }

    #[test]
    fn streaming_keeps_the_page_and_a_new_reply_resets_it() {
        let mut s = super::UiState::default();
        let focus = |t: &str| symbiote_core::model::UiMsg::SetFocus { text: t.into(), busy: true };
        s.apply(focus("Part one."));
        s.focus_page = 1;
        s.apply(focus("Part one. And more."));
        assert_eq!(s.focus_page, 1);
        s.apply(focus("Another answer."));
        assert_eq!(s.focus_page, 0);
    }

    use super::*;
    use crate::aid::PRACTICE_WAIT;
    use std::path::{Path, PathBuf};

    /// The whole pane top to bottom, minus Settings (not split: it reads the config file and env).
    #[derive(Debug)]
    #[allow(dead_code)] // read through Debug only
    struct Screen {
        header: HeaderView,
        connection: Option<String>,
        picker: Option<PickerView>,
        task: Option<TaskView>,
        quiz: Option<QuizCardView>,
        drawer: DrawerView,
        glossary: GlossaryCardView,
        focus: FocusView,
    }

    fn screen(s: &UiState, now: Instant) -> String {
        let v = Screen {
            header: s.view_header(),
            connection: s.view_connection(),
            picker: s.view_picker(),
            task: s.view_task(now),
            quiz: s.view_quiz(),
            drawer: s.view_drawer(now),
            glossary: s.view_glossary(),
            focus: s.view_focus("", false),
        };
        format!("{v:#?}\n")
    }

    /// Option order is shuffled at random; snapshots show authored order.
    fn unshuffle(s: &mut UiState) {
        if let Some(q) = &mut s.quiz {
            q.order = (0..q.quiz.options.len()).collect();
        }
        for p in s.aids.pinned_mut() {
            p.order = (0..p.order.len()).collect();
        }
    }

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// One snapshot per journey step: the daemon stream recorded in fixtures/journeys, plus the
    /// local effect of the user action the golden's step label names, as the app would apply them.
    fn journey(name: &str, now: Instant, out: &mut Vec<(String, String)>) {
        let fixture = std::fs::read_to_string(repo().join(format!("fixtures/journeys/{name}.jsonl"))).unwrap();
        let golden = std::fs::read_to_string(repo().join(format!("crates/core/tests/golden/{name}.txt"))).unwrap();
        let msgs: Vec<(usize, UiMsg)> = fixture
            .lines()
            .map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).unwrap();
                (v["step"].as_u64().unwrap() as usize, serde_json::from_value(v).unwrap())
            })
            .collect();
        let labels: Vec<&str> = golden.lines().filter_map(|l| l.strip_prefix("## step ")).collect();
        assert!(msgs.iter().all(|(n, _)| *n < labels.len()), "{name}: fixture has steps the golden doesn't name");
        let mut s = UiState::default();
        // client.rs reports the connection before the daemon's first message.
        s.apply(UiMsg::ConnectionStatus { connected: true, error: None });
        for (i, label) in labels.iter().enumerate() {
            let (n, action) = label.split_once(": ").unwrap();
            assert_eq!(n.parse::<usize>().unwrap(), i, "{name}: step labels out of order");
            if let (Some(c), Some(q)) = (action.strip_prefix("quiz_answer "), s.quiz.as_mut()) {
                q.chosen = Some(c.parse().unwrap());
            }
            match action {
                "practice" => assert!(s.clicked(&ClientMsg::Practice { topic: None }, now)),
                "show_map" => assert!(s.clicked(&ClientMsg::ShowMap, now)),
                _ => {}
            }
            if let Some(text) = action.strip_prefix("input ") {
                s.submitted(text);
            }
            for (_, m) in msgs.iter().filter(|(k, _)| *k == i) {
                s.apply(m.clone());
            }
            unshuffle(&mut s);
            out.push((format!("{name}_{i:02}"), format!("# {name} step {label}\n{}", screen(&s, now))));
        }
    }

    fn state(msgs: Vec<UiMsg>) -> UiState {
        let mut s = UiState::default();
        s.apply(UiMsg::ConnectionStatus { connected: true, error: None });
        for m in msgs {
            s.apply(m);
        }
        unshuffle(&mut s);
        s
    }

    fn config(flags: Flags) -> UiMsg {
        UiMsg::ConfigChanged { config: Config { flags, ..Config::default() } }
    }

    fn online() -> UiMsg {
        UiMsg::Mode { llm_mode: "tier1".into(), offline: false, label: "Tier 1 · qwen3-coder".into(), reason: None }
    }

    fn tasks(status: &str) -> TasksView {
        let step = |text: &str, done| Step { text: text.into(), done };
        TasksView {
            capstone: "A durable job queue".into(),
            ring: 1,
            ring_name: "core".into(),
            slice_id: "01-retry".into(),
            goal: "Retry failed jobs with backoff".into(),
            probe_cmd: "go test -run TestRetry ./queue/".into(),
            probe_status: status.into(),
            steps: vec![step("Run the probe and read the `red`", true), step("Add **Retry**", false), step("Re-run the probe", false)],
            ..TasksView::default()
        }
    }

    fn quiz(kind: &str, prompt: Option<&str>, concept: &str) -> UiMsg {
        let options = vec!["right".into(), "wrong one".into(), "wrong two".into()];
        UiMsg::PushQuiz { quiz: Some(QuizView { id: "q1".into(), kind: kind.into(), prompt: prompt.map(Into::into), question: "Which holds?".into(), options, concept: concept.into() }) }
    }

    fn drill(id: &str, title: &str) -> UiMsg {
        let quiz = Quiz { question: "Does errors.Is see through %v?".into(), options: vec!["No".into(), "Yes".into()], answer_index: 0, explanation: Some("%v drops the chain.".into()) };
        UiMsg::PushAid { aid: Aid { id: id.into(), title: title.into(), body: AidBody::Drill(quiz) } }
    }

    fn map_aid() -> UiMsg {
        let n = |id: &str| GraphNode { id: id.into(), label: id.into() };
        let graph = Graph { nodes: vec![n("retry.go"), n("job.go")], edges: vec![GraphEdge { from: "retry.go".into(), to: "job.go".into(), kind: "calls".into() }] };
        UiMsg::PushAid { aid: Aid { id: "map".into(), title: "Map".into(), body: AidBody::Diagram(graph) } }
    }

    fn map_notes() -> UiMsg {
        UiMsg::PushAid { aid: Aid { id: "map-notes".into(), title: "Map notes (assistant)".into(), body: AidBody::Steps(vec!["retry.go wraps job.go".into()]) } }
    }

    fn dbg(v: impl std::fmt::Debug) -> String {
        format!("{v:#?}\n")
    }

    /// Every snapshot case: (file stem, rendered view). Journeys first, then targeted states.
    fn cases() -> Vec<(String, String)> {
        let now = Instant::now();
        let mut out = vec![];
        for j in ["go_tier0", "go_tier1", "go_tier1_offline"] {
            journey(j, now, &mut out);
        }
        let mut case = |name: &str, text: String| out.push((name.to_string(), text));

        // Connection.
        case("screen_fresh", screen(&UiState::default(), now));
        let lost = state(vec![UiMsg::ConnectionStatus { connected: false, error: Some("daemon exited (code 1); restarting…".into()) }]);
        case("connection_lost", dbg(lost.view_connection()));

        // Header and Focus, offline vs online.
        let off = state(vec![UiMsg::Mode { llm_mode: "tier0_offline".into(), offline: true, label: "No assistant connected".into(), reason: Some("nothing listening".into()) }]);
        case("focus_offline", dbg((off.view_header(), off.view_focus("typed while offline", true))));
        let busy = state(vec![online(), UiMsg::SetFocus { text: "An **answer** with `code`".into(), busy: true }]);
        case("focus_online_busy", dbg((busy.view_header(), busy.view_focus("", false))));
        case("focus_online_typing", dbg(busy.view_focus("how do I", true)));
        // "/" lists every command; more letters narrow it.
        case("focus_slash_all", dbg(busy.view_focus("/", true)));
        case("focus_slash_narrowed", dbg(busy.view_focus("/d", true)));

        // Capstone board: 1 done, 1 for review, 1 being done with a failed check, 1 that waits.
        let step = |id: &str, group: &str, state: &str| CapStep { id: id.into(), group: group.into(), title: format!("Title of {id}"), state: state.into(), ready: true, ..Default::default() };
        let msg = |by: &str, ts: &str, on: Option<&str>, text: &str| CapMsg { by: by.into(), ts: ts.into(), on: on.map(Into::into), text: text.into() };
        let board = CapstoneView {
            exists: true,
            title: "Capstone: server".into(),
            goal: "Make it real.".into(),
            steps: vec![
                step("main", "First demo", "done"),
                step("client", "First demo", "review"),
                CapStep {
                    why: Some("Because.".into()),
                    how: vec!["Do this.".into(), "Then that.".into()],
                    check: Some("go test ./...".into()),
                    checked: Some("failed (exit 1) · 2026-12-15T11:55:00.000Z".into()),
                    proof: Some("You saw it work.".into()),
                    ..step("tools", "Real system", "doing")
                },
                CapStep { after: Some("12-tool-caller".into()), ready: false, ..step("split", "Real system", "todo") },
            ],
            messages: vec![msg("you", "2026-12-15T10:00:00.000Z", Some("tools"), "Is this right?"), msg("codex", "2026-12-15T11:59:00.000Z", Some("tools"), "Line one.\nLine two."), msg("assistant", "2026-12-13T12:00:00.000Z", None, "Welcome.")],
            pending: false,
            error: None,
        };
        let at = parse_iso("2026-12-15T12:00:00.000Z").unwrap();
        let mut b = state(vec![online(), UiMsg::Capstone { board: Some(board.clone()) }]);
        case("capstone_whole_project", dbg((b.view_board_link(), b.board_next(), b.view_board(now, at))));
        b.board_step = Some("tools".into());
        case("capstone_step", dbg(b.view_board(now, at).unwrap().step));
        b.board_step = Some("split".into());
        case("capstone_step_waits", dbg(b.view_board(now, at)));
        let none = state(vec![UiMsg::Capstone { board: Some(CapstoneView { goal: "Make it real.".into(), ..Default::default() }) }]);
        case("capstone_not_created", dbg((none.view_board_link(), none.view_board(now, at))));

        // Challenges: the pane through a problem, then a timed test, then the window.
        use crate::challenge_view::{Pick, Shelf};
        use symbiote_core::challenge::{Case, Current, Entry, Lang, Level, Problem, Record, Topic};
        let sample = ChallengeSample { input: "3\n1 2 3".into(), output: "6".into(), note: Some("1 + 2 + 3".into()) };
        let ch = ChallengeView { id: "sum".into(), title: "Sum it".into(), topic: "maps".into(), topic_title: "Hash maps".into(), level: Some(Level::Easy), lang: Some(Lang::Go), file: "sum/main.go".into(), statement: "Add **them**.".into(), input: "Line 1: `n`".into(), output: "The sum.".into(), samples: vec![sample], ..Default::default() };
        let pane = |v: ChallengeView, on: bool| {
            let mut m = vec![UiMsg::Challenge { view: v }];
            if on {
                m.push(online());
            }
            let s = state(m);
            dbg((s.challenge_status(), s.view_challenge()))
        };
        case("challenge_none_open", pane(ChallengeView { notice: Some("That problem is no longer there.".into()), making: true, ..Default::default() }, true));
        case("challenge_open", pane(ch.clone(), false));
        let result = |verdict: &str, submitted| ChallengeResult { submitted, verdict: verdict.into(), passed: 1, total: 10, input: Some("2\n5 5".into()), want: Some("10".into()), got: Some("5".into()) };
        case("challenge_wrong", pane(ChallengeView { result: Some(result("wrong", true)), tries: 3, hint: Some("Add.".into()), approach: Some("One pass.".into()), ..ch.clone() }, false));
        case("challenge_too_slow", pane(ChallengeView { result: Some(ChallengeResult { input: None, want: None, got: None, ..result("too_slow", true) }), ..ch.clone() }, false));
        case("challenge_build", pane(ChallengeView { result: Some(ChallengeResult { input: None, want: None, got: Some("./main.go:3: bad".into()), ..result("build", false) }), ..ch.clone() }, false));
        case("challenge_solved", pane(ChallengeView { result: Some(result("pass", true)), solved: true, made: true, summary: Some("Timed test finished: 2 of 2 solved in 9 min.".into()), ready: Some(ChallengeRef { id: "new".into(), title: "New one".into() }), ..ch.clone() }, true));
        let item = |id: &str, passed| TestItem { id: id.into(), title: format!("Title of {id}"), passed };
        case("challenge_test", pane(ChallengeView { running: true, test: Some(TimedTest { problems: vec![item("sum", false), item("hops", true)], minutes_left: 43 }), ..ch }, true));
        let c = |i: &str| Case { input: i.into(), output: "HIDDEN".into(), note: None };
        let entry = |id: &str, level, made| Entry { id: id.into(), dir: PathBuf::new(), made, problem: Problem { title: format!("Title of {id}"), level, statement: "Do it.".into(), input: "In.".into(), output: "Out.".into(), hint: "HIDDEN".into(), approach: "HIDDEN".into(), limit_ms: 2000, sample: vec![Case { output: "1".into(), ..c("1") }], case: vec![c("HIDDEN")] } };
        let topic = |id: &str, problems| Topic { id: id.into(), title: format!("Topic {id}"), study: "**Use it when**".into(), concepts: vec![], problems };
        let rec = Record { current: Some(Current { id: "b".into(), lang: Lang::Rust }), solved: [("a".to_string(), false)].into(), tries: [("b".to_string(), 1)].into(), ..Default::default() };
        let shelf = Shelf { topics: vec![topic("maps", vec![entry("a", Level::Easy, false), entry("b", Level::Medium, false), entry("c", Level::Easy, true)]), topic("stacks", vec![])], rec, due: vec!["maps".into()] };
        case("challenges_topic_online", dbg(shelf.view(Some(&Pick::Topic("maps".into())), Lang::Go, false, false)));
        let offline = shelf.view(Some(&Pick::Topic("stacks".into())), Lang::Go, true, false);
        case("challenges_topic_offline", dbg(offline.detail));
        let problem = dbg(shelf.view(Some(&Pick::Problem("b".into())), Lang::Rust, true, false).detail);
        assert!(!problem.contains("HIDDEN"), "the window must not give away hidden cases, the hint or the approach");
        case("challenges_problem", problem);
        let done = state(vec![UiMsg::SetTasks(TasksView { related: Some(ChallengeRef { id: "maps".into(), title: "Hash maps".into() }), ..tasks("green") })]);
        case("challenges_related", dbg(done.view_related()));

        // Track picker.
        let track = |id: &str, rec| TrackInfo { id: id.into(), title: format!("{id} track"), capstone_goal: format!("{id} capstone"), recommended: rec };
        let picker = |allow_custom, message: Option<&str>| state(vec![UiMsg::TrackPicker { tracks: vec![track("go", true), track("rust", false)], allow_custom, message: message.map(Into::into) }]);
        case("picker_message_custom", dbg(picker(true, Some("That track failed to load; pick another.")).view_picker()));
        case("picker_plain", dbg(picker(false, None).view_picker()));
        // Choose Track with a track running: every track listed, started ones with progress.
        let prog = |t: &str, at, of, done| symbiote_core::home::Progress { track: t.into(), title: format!("{t} track"), goal: format!("{t} capstone"), at, of, done };
        let started = vec![("go".to_string(), prog("go", 3, 10, false)), ("kv-store".to_string(), prog("kv", 4, 4, true))];
        case("tracks_switching", dbg(UiState::default().view_tracks(&[track("go", true), track("rust", false)], &started, Some("go"), true)));
        let course = |brief: &str, title: Option<&str>, archived| symbiote_core::home::Course { brief: brief.into(), title: title.map(Into::into), archived };
        let rows = vec![
            ("kv-store".to_string(), course("A key/value store", Some("My KV"), false), Some(prog("kv", 2, 6, false))),
            ("chat-server".to_string(), course("A chat server with rooms", None, false), None),
            ("old-try".to_string(), course("A tiny shell", None, true), Some(prog("sh", 6, 6, true))),
        ];
        case("courses_online", dbg(courses_view(&rows, Some("kv-store"), false, true)));
        case("courses_offline", dbg(courses_view(&rows[..1], None, true, true)));
        case("tracks_switch_off", dbg(UiState::default().view_tracks(&[track("go", true), track("rust", false)], &started[..1], Some("go"), false)));

        // Task: every optional field present, then all absent.
        let full = TasksView {
            target_files: vec!["queue/retry.go".into(), "queue/retry_test.go".into()],
            static_checks: vec![
                CheckStatus { cmd: "go vet ./...".into(), status: "pass".into(), output_head: String::new() },
                CheckStatus { cmd: "test -z \"$(gofmt -l . | tee /dev/stderr)\"".into(), status: "fail".into(), output_head: "l1\nl2\nl3\nl4\nl5\nl6\nl7 (cut)\n".into() },
                CheckStatus { cmd: "cargo clippy".into(), status: "running".into(), output_head: String::new() },
                CheckStatus { cmd: "! grep -n TODO queue/".into(), status: "pending".into(), output_head: String::new() },
            ],
            due_items: 2,
            open_misconceptions: 1,
            hint: Some("Wrap with %w.".into()),
            stderr_pointer: Some("retry_test.go:14: got 0 retries\nwant 3".into()),
            lesson: Some("A retry loop:\n  for i := 0; i < n; i++ { ... }".into()),
            anchor: Some("You built Validate.\nNow: retries.".into()),
            notice: Some("Parked 00-anchor; moved on.".into()),
            lsp_errors: vec!["queue/retry.go: 2 errors".into(), "queue/job.go: 1 error".into()],
            ..tasks("red")
        };
        let mut all = state(vec![config(Flags::default()), UiMsg::SetTasks(full)]);
        case("task_all_present", dbg(all.view_task(now)));
        // The hint and lesson arrived: Help gets a dot, the drawer stays collapsed.
        case("drawer_collapsed_help_dot", dbg(all.view_drawer(now)));
        // The learner clicks Help: the hint first, the lesson last, paged.
        all.drawer.toggle(DrawerTab::Help);
        case("drawer_help_hint_and_lesson", dbg(all.view_drawer(now)));
        let mut lesson = all;
        lesson.drawer.show(DrawerTab::Help, LESSON_KEY);
        case("drawer_help_paged_to_lesson", dbg(lesson.view_drawer(now)));
        // What the red means, the lesson's pages, and pair mode's notes.
        let link = |id: &str, note: Option<&str>| RefLink { id: id.into(), title: format!("Title of {id}"), note: note.map(Into::into) };
        let mut help = state(vec![online(), UiMsg::SetTasks(TasksView { stderr_pointer: Some("./queue.go:9:3: undefined: ch".into()), explain: Some(link("go/undefined", Some("Go does not know the name `ch`."))), refs: vec![link("go/select", None)], ..tasks("red") })]);
        let t = help.view_task(now).unwrap();
        case("task_reference_links", dbg((t.band, t.needs)));
        let note = |id: u64, by: &str| PairNote { id, by: by.into(), text: format!("Note {id}."), page: (id == 2).then(|| link("tools/git-undo", None)) };
        help.flags.pair_mode = true;
        help.apply(UiMsg::Pair { view: PairView { state: "watching".into(), notes: vec![note(1, "tip"), note(2, "tip"), note(3, "assistant")], looks: 2, tokens: 1400 } });
        let newest = help.view_pair_note();
        help.pair_at = Some(2);
        case("pair_notes", dbg((newest, help.view_pair_note(), help.view_pair_switch())));
        // Dismissed: nothing until a new note; a restarted daemon counts from one again.
        help.pair_read = 3;
        assert!(help.view_pair_note().is_none());
        help.apply(UiMsg::Pair { view: PairView { state: "tips".into(), notes: vec![note(1, "tip")], ..Default::default() } });
        assert_eq!(help.view_pair_note().unwrap().text, "Note 1.");
        help.apply(UiMsg::Pair { view: PairView { state: "off".into(), notes: vec![note(1, "tip")], ..Default::default() } });
        assert!(help.view_pair_note().is_none(), "off shows nothing");
        case("task_all_absent", dbg(state(vec![config(Flags::default()), UiMsg::SetTasks(TasksView { probe_status: "unknown".into(), ..TasksView::default() })]).view_task(now)));
        for st in ["green", "red", "running", "verifying", "unknown"] {
            let b = state(vec![UiMsg::SetTasks(tasks(st))]).view_task(now).unwrap().band;
            case(&format!("task_probe_{st}"), dbg((b.status, b.tone)));
        }

        // Drawer buttons: Practice waiting, then back; flags off. No slice: no buttons.
        let mut wait = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red"))]);
        assert!(wait.clicked(&ClientMsg::Practice { topic: None }, now));
        assert!(!wait.clicked(&ClientMsg::Practice { topic: None }, now), "a second click while waiting is swallowed");
        case("drawer_practice_waiting", dbg(wait.view_drawer(now)));
        wait.tasks.as_mut().unwrap().practice_topics = vec!["retries".into(), "sentinel-errors".into()];
        case("drawer_practice_topics", dbg(wait.view_drawer(now + PRACTICE_WAIT)));
        case("drawer_practice_wait_over", dbg(wait.view_drawer(now + PRACTICE_WAIT).body.unwrap().action));
        let mut map = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red"))]);
        map.clicked(&ClientMsg::ShowMap, now);
        case("drawer_map_empty", dbg(map.view_drawer(now)));
        let off_flags = Flags { generative_aids: false, architecture_map: false, education: false, probe_on_save: false, pair_mode: false };
        let mut off = state(vec![config(off_flags), UiMsg::SetTasks(tasks("red"))]);
        let off_actions: Vec<Option<Button>> = TABS.iter().map(|&t| {
            off.drawer.open(t);
            off.view_drawer(now).body.unwrap().action
        }).collect();
        case("drawer_buttons_flags_off", dbg(off_actions));
        let mut no_slice = state(vec![config(Flags::default()), UiMsg::SetTasks(TasksView::default())]);
        no_slice.drawer.open(DrawerTab::Practice);
        case("drawer_practice_no_slice", dbg(no_slice.view_drawer(now).body.unwrap().action));

        // Run probe: the Probe tab before any run explains itself.
        let mut probe = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red"))]);
        probe.drawer.open(DrawerTab::Probe);
        case("drawer_probe_before_run", dbg(probe.view_drawer(now).body.unwrap()));
        probe.drawer.toggle(DrawerTab::Probe);
        // A click runs it in the Probe session (workspace.rs spawns it): the drawer stays shut and
        // on its tab, Probe gets a dot, the button is busy and a second click is ignored.
        let before = (probe.drawer.expanded, probe.drawer.active);
        assert!(probe.clicked(&ClientMsg::RunProbe, now));
        probe.probe.started = true;
        assert_eq!((probe.drawer.expanded, probe.drawer.active), before, "Run probe never opens or switches the drawer");
        assert!(!probe.clicked(&ClientMsg::RunProbe, now), "a click while the run is pending is ignored");
        case("drawer_probe_dot_after_run", dbg((probe.view_task(now).unwrap().band.run, probe.view_drawer(now))));
        // The hook reports the run: the daemon's Running keeps it busy; its result frees it.
        probe.apply(UiMsg::SetTasks(tasks("running")));
        assert!(!probe.view_task(now).unwrap().band.run.enabled, "busy while the band says Running");
        probe.apply(UiMsg::SetTasks(tasks("red")));
        assert!(probe.view_task(now).unwrap().band.run.enabled, "free again once the result lands");
        // Without the daemon picking it up, the wait expires on its own.
        let mut stuck = state(vec![UiMsg::SetTasks(tasks("red"))]);
        assert!(stuck.clicked(&ClientMsg::RunProbe, now));
        assert!(stuck.view_task(now + PROBE_WAIT).unwrap().band.run.enabled);
        // The learner opens Probe: the body is the session's shell.
        probe.drawer.toggle(DrawerTab::Probe);
        case("drawer_probe_open", dbg(probe.view_drawer(now)));

        // Show hint: under the task until the hint shows or the probe is green; a click opens Help.
        let hint_btn = |t: TasksView| state(vec![UiMsg::SetTasks(t)]).view_task(now).unwrap().slice.unwrap().show_hint;
        let shown = TasksView { hint: Some("Wrap with %w.".into()), ..tasks("red") };
        case("task_show_hint", dbg([("red, no hint", hint_btn(tasks("red"))), ("hint shown", hint_btn(shown)), ("green", hint_btn(tasks("green")))]));
        let mut ask = state(vec![UiMsg::SetTasks(tasks("red"))]);
        let msg = hint_btn(tasks("red")).unwrap().msg;
        assert!(ask.clicked(&msg, now));
        assert_eq!((ask.drawer.expanded, ask.drawer.active), (true, DrawerTab::Help), "the learner asked: the drawer opens on Help");

        // Unread dots: the hint and the map land while the drawer is collapsed; it stays shut.
        let mut unread = state(vec![config(Flags::default()), UiMsg::SetTasks(TasksView { hint: Some("Wrap with %w.".into()), ..tasks("red") })]);
        unread.drawer.toggle(DrawerTab::Help);
        // The learner reads the hint in Help; the map arrives: a dot on Map, no switch.
        unread.apply(map_aid());
        unread.apply(map_notes());
        case("drawer_unread_map", dbg(unread.view_drawer(now)));
        // Clicking Map opens it there: the diagram at full width, the notes beside it.
        unread.drawer.toggle(DrawerTab::Map);
        case("drawer_map_with_notes", dbg(unread.view_drawer(now)));
        // Clicking the open tab collapses the drawer.
        unread.drawer.toggle(DrawerTab::Map);
        case("drawer_map_toggled_closed", dbg(unread.view_drawer(now)));
        // Collapsed, nothing arrives open: a fresh map card only dots its tab.
        let mut fresh = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red")), map_aid()]);
        case("drawer_collapsed_map_dot", dbg(fresh.view_drawer(now)));
        // The learner's own actions open the drawer: /diagram on Map, /drill on Practice; plain
        // input doesn't.
        fresh.submitted("how do retries work?");
        let plain = fresh.drawer.expanded;
        fresh.submitted("/drill sentinel-errors");
        let drill_tab = (fresh.drawer.expanded, fresh.drawer.active);
        fresh.drawer.toggle(DrawerTab::Practice);
        fresh.submitted("/diagram retries");
        case("drawer_user_action_opens", dbg((("plain input opens", plain), ("/drill opens", drill_tab), fresh.view_drawer(now))));

        // Graded quiz: unanswered, correct, incorrect.
        case("quiz_unanswered", dbg(state(vec![quiz("warmup", Some("Run the probe again"), "retries")]).view_quiz()));
        let mut right = state(vec![quiz("drill", Some("Wrap it"), "retries")]);
        right.quiz.as_mut().unwrap().chosen = Some(0);
        right.apply(UiMsg::QuizResult { quiz_id: "q1".into(), correct: true, correct_index: 0, explanation: Some("Because.".into()) });
        case("quiz_correct", dbg(right.view_quiz()));
        let mut wrong = state(vec![quiz("review", None, "")]);
        wrong.quiz.as_mut().unwrap().chosen = Some(2);
        wrong.apply(UiMsg::QuizResult { quiz_id: "q1".into(), correct: false, correct_index: 0, explanation: None });
        case("quiz_incorrect", dbg(wrong.view_quiz()));

        // Aids: steps, an assistant drill answered wrong, a practice drill answered right. Every
        // card of every tab, as the drawer would page through them.
        let mut aids = state(vec![
            config(Flags::default()),
            UiMsg::PushAid { aid: Aid { id: "notes".into(), title: "Notes (assistant)".into(), body: AidBody::Steps(vec!["first".into(), "then `this`".into()]) } },
            drill("ai-drill", "Drill (assistant)"),
            drill("practice", "Practice: sentinel-errors"),
        ]);
        aids.aids.answer("ai-drill", 1);
        aids.aids.answer("practice", 0);
        let every: Vec<(String, DrawerCard)> = TABS.iter().flat_map(|&t| aids.drawer_cards(t)).collect();
        case("aids_answered", dbg(every));
        // The learner opens Practice: the newest drill, paged.
        aids.drawer.toggle(DrawerTab::Practice);
        case("drawer_practice_open", dbg(aids.view_drawer(now)));

        // Glossary: the strip, then expanded with every part.
        let g = GlossaryView {
            terms: vec![
                GlossaryEntry { term: "Sentinel error".into(), definition: "A package-level error value.".into(), avoid: vec!["error code".into(), "error string".into()] },
                GlossaryEntry { term: "Backoff".into(), definition: "Waiting longer between retries.".into(), avoid: vec![] },
            ],
            trigger_words: vec!["retry".into(), "backoff".into()],
            say_this_not_that: vec![Swap { avoid: "try again".into(), say: "retry with backoff".into() }],
            story: Some("Jobs failed once and were lost; now they retry.".into()),
        };
        let gl = state(vec![UiMsg::UpsertGlossary(g)]);
        case("glossary_strip", dbg(gl.view_glossary()));
        case("glossary_full", dbg(gl.view_glossary_detail(0)));
        out
    }

    const SNAPSHOTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots");

    // ponytail: positional, not LCS; an inserted line shows every later line as changed. Enough to point at the change.
    fn diff(old: &str, new: &str) -> String {
        let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        (0..a.len().max(b.len()))
            .filter(|&i| a.get(i) != b.get(i))
            .take(4)
            .map(|i| format!("    line {}:\n      - {}\n      + {}", i + 1, a.get(i).unwrap_or(&"<none>"), b.get(i).unwrap_or(&"<none>")))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Each case must match crates/app/tests/snapshots/<name>.txt; a file no case produced is an
    /// orphan and fails too. `UPDATE=1` rewrites every snapshot and deletes orphans.
    #[test]
    fn view_snapshots() {
        let update = std::env::var_os("UPDATE").is_some_and(|v| v == "1");
        let cases = cases();
        let names: std::collections::BTreeSet<&str> = cases.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names.len(), cases.len(), "duplicate snapshot case names");
        let mut bad = vec![];
        if update {
            std::fs::create_dir_all(SNAPSHOTS).unwrap();
        }
        for (name, text) in &cases {
            let path = format!("{SNAPSHOTS}/{name}.txt");
            if update {
                std::fs::write(&path, text).unwrap();
                continue;
            }
            match std::fs::read_to_string(&path) {
                Ok(old) if old == *text => {}
                Ok(old) => bad.push(format!("{name}: changed\n{}", diff(&old, text))),
                Err(_) => bad.push(format!("{name}: no snapshot file")),
            }
        }
        for f in std::fs::read_dir(SNAPSHOTS).unwrap() {
            let path = f.unwrap().path();
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            if !names.contains(stem.as_str()) {
                if update {
                    std::fs::remove_file(&path).unwrap();
                } else {
                    bad.push(format!("{stem}: orphan snapshot (no case produces it)"));
                }
            }
        }
        assert!(bad.is_empty(), "{} view snapshot(s) differ. Review, then accept with UPDATE=1 cargo test -p symbiote-app view_snapshots\n{}", bad.len(), bad.join("\n"));
    }

    /// Wired catalogue entries (surface.rs) of the split regions, each with text that a snapshot
    /// only contains when that feature is shown (in the state the entry names).
    const SHOWN_BY: &[(&str, &str)] = &[
        ("Progress.track", "current: true"),
        ("Progress.title", "title: \"kv track\""),
        ("Progress.goal", "goal: \"kv capstone\""),
        ("Progress.at", "Slice 3 of 10"),
        ("Progress.of", "Done · 4 slices"),
        ("Progress.done", "Done · 4 slices"),
        ("UiMsg.Mode", "pill_tone: Assistant"),
        ("UiMsg.Mode.offline", "Offline {"),
        ("UiMsg.Mode.label", "pill: \"Assistant: Tier 1 · qwen3-coder\""),
        ("UiMsg.ConnectionStatus", "connection: Some("),
        ("UiMsg.ConnectionStatus.connected", "connection: None"),
        ("UiMsg.ConnectionStatus.error", "daemon exited (code 1)"),
        ("UiMsg.SetFocus", "Online {"),
        ("UiMsg.SetFocus.text", "An **answer** with `code`"),
        ("UiMsg.SetFocus.busy", "busy: true"),
        ("ClientMsg.Input", "text: \"how do I▏\""),
        ("Slash./hint", "label: \"Show hint\""),
        ("Slash./wait-what", "\"/wait-what\","),
        ("Slash./mock", "\"/mock\","),
        ("Slash./next", "\"/next\","),
        ("Slash./retro", "\"/retro\","),
        ("Slash./drill", "\"/drill\","),
        ("Slash./diagram", "\"/diagram\","),
        ("UiMsg.TrackPicker", "picker: Some("),
        ("UiMsg.TrackPicker.tracks", "TrackRow {"),
        ("UiMsg.TrackPicker.allow_custom", "custom_hint: Some("),
        ("UiMsg.TrackPicker.message", "That track failed to load"),
        ("TrackInfo.id", "track: \"rust\""),
        ("TrackInfo.title", "title: \"rust track\""),
        ("TrackInfo.capstone_goal", "goal: \"rust capstone\""),
        ("TrackInfo.recommended", "recommended: true"),
        ("ClientMsg.StartTrack", "StartTrack {"),
        ("UiMsg.SetTasks", "task: Some("),
        ("TasksView.capstone", "Part 2 · core · A durable job queue"),
        ("TasksView.ring", "Part 2 ·"),
        ("TasksView.ring_name", "· core ·"),
        ("TasksView.slice_id", "slice: Some("),
        ("TasksView.goal", "title: \"Retry failed jobs with backoff\""),
        ("TasksView.target_files", "files: queue/retry.go, queue/retry_test.go"),
        ("TasksView.probe_cmd", "\"go test -run TestRetry ./queue/\""),
        ("TasksView.probe_status", "\"Verifying\""),
        ("TasksView.static_checks", "CheckView {"),
        ("TasksView.steps", "StepView {"),
        ("TasksView.due_items", "2 reviews due"),
        ("TasksView.open_misconceptions", "1 misconception to revisit"),
        ("TasksView.hint", "Hint("),
        ("TasksView.stderr_pointer", "stderr_pointer: Some("),
        ("TasksView.lesson", "Lesson("),
        ("TasksView.anchor", "anchor: Some("),
        ("TasksView.notice", "notice: Some("),
        ("TasksView.lsp_errors", "nvim lsp · queue/retry.go: 2 errors"),
        ("Step.text", "Add **Retry**"),
        ("Step.done", "mark: \"✓\""),
        ("CheckStatus.cmd", "label: \"gofmt clean\""),
        ("CheckStatus.status", "mark: \"✗\""),
        ("CheckStatus.output_head", "output: Some("),
        ("ClientMsg.RunProbe", "msg: RunProbe"),
        ("ClientMsg.ShowMap", "msg: ShowMap"),
        ("ClientMsg.Practice", "label: \"Working…\""),
        ("ClientMsg.Practice.topic", "topics: [\n"),
        ("TasksView.practice_topics", "topics: [\n"),
        ("UiMsg.PushAid", "AidCardView {"),
        ("UiMsg.PushAid.aid", "id: \"practice\""),
        ("Aid.id", "id: \"ai-drill\""),
        ("Aid.title", "title: \"Drill (assistant)\""),
        ("Aid.body", "body: "),
        ("AidBody.Steps", "Steps("),
        ("AidBody.Drill", "practice_note: Some("),
        ("AidBody.Diagram", "Diagram {"),
        ("Quiz.question", "Does errors.Is see through %v?"),
        ("Quiz.options", "text: \"Yes\""),
        ("Quiz.answer_index", "state: Right"),
        ("Quiz.explanation", "%v drops the chain."),
        ("UiMsg.PushQuiz", "quiz: Some("),
        ("UiMsg.PushQuiz.quiz", "QuizCardView {"),
        ("QuizView.id", "quiz_id: \"q1\""),
        ("QuizView.kind", "title: \"Warmup\""),
        ("QuizView.prompt", "prompt: Some("),
        ("QuizView.question", "question: \"Which holds?\""),
        ("QuizView.options", "text: \"wrong two\""),
        ("QuizView.concept", "concept · retries"),
        ("ClientMsg.QuizAnswer", "QuizAnswer {"),
        ("UiMsg.QuizResult", "result: Some("),
        ("UiMsg.QuizResult.quiz_id", "result: Some("),
        ("UiMsg.QuizResult.correct", "Not quite — the green one holds."),
        ("UiMsg.QuizResult.correct_index", "state: WrongPick"),
        ("UiMsg.QuizResult.explanation", "\"Because.\""),
        ("ClientMsg.Advance", "msg: Advance"),
        ("UiMsg.UpsertGlossary", "GlossaryCardView {"),
        ("GlossaryView.trigger_words", "\"backoff\""),
        ("GlossaryView.say_this_not_that", "“retry with backoff”"),
        ("GlossaryView.story", "story: Some("),
        ("GlossaryView.terms", "TermView {"),
        ("GlossaryEntry.term", "\"Sentinel error: \""),
        ("GlossaryEntry.definition", "A package-level error value."),
        ("GlossaryEntry.avoid", "avoid: error code, error string"),
        ("Swap.avoid", "“try again”"),
        ("Swap.say", "“retry with backoff”"),
    ];

    /// Proves: every wired catalogue entry of a split region (Header, Focus, Track picker, Status
    /// band, Task, Drawer, Quiz, Glossary) has a SHOWN_BY marker, and some snapshot produced this run
    /// contains it. So a view that stops showing a feature, or a case table that stops reaching
    /// it, fails here. Doesn't prove the marker text can only come from that feature: markers are
    /// chosen to be specific, and the per-case snapshots catch the rest.
    #[test]
    fn every_wired_feature_of_a_split_region_shows_in_a_snapshot() {
        use crate::surface::{Status, CATALOGUE};
        let split = ["Header", "Focus", "Track picker", "Status band", "Task", "Drawer", "Quiz", "Glossary"];
        let all: String = cases().into_iter().map(|(_, t)| t).collect();
        let mut bad = vec![];
        for e in CATALOGUE.iter().filter(|e| split.contains(&e.region) && matches!(e.status, Status::Wired(_))) {
            match SHOWN_BY.iter().find(|(k, _)| *k == e.key) {
                None => bad.push(format!("{}: no SHOWN_BY entry", e.key)),
                Some((_, marker)) if !all.contains(marker) => bad.push(format!("{}: no snapshot contains {marker:?}", e.key)),
                _ => {}
            }
        }
        for (k, _) in SHOWN_BY {
            if !CATALOGUE.iter().any(|e| e.key == *k && split.contains(&e.region) && matches!(e.status, Status::Wired(_))) {
                bad.push(format!("{k}: in SHOWN_BY but not a wired split-region catalogue key"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
