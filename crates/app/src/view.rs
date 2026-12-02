//! What the workspace pane shows and lets the user do, as plain data (docs/UX-EPIC-PREP.md
//! Phase 3). `UiState` is what the daemon has told the app; each `view_*` turns it into the
//! strings, tones and buttons a painter in workspace.rs draws. No GPUI here, so every region is
//! snapshot-tested (tests below; files in crates/app/tests/snapshots/). Painters only add styling.
//! Every view field is read by a painter: an unread one is a dead-code warning.

use crate::aid::{assistant_written, diagram_lines, is_practice, Aids, PinNotice, PracticeButton, ASSISTANT_NOTE, PRACTICE_NOTE};
use crate::workspace::{check_label, quiz_pointer, review_line, seed, shuffled, task_buttons};
use std::time::Instant;
use symbiote_core::model::*;

/// Colour by name; workspace.rs maps each to its rgb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Text,
    Dim,
    Accent,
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
    pub tasks: Option<TasksView>,
    pub picker: Option<(Vec<TrackInfo>, bool, Option<String>)>,
    pub glossary: GlossaryView,
    pub quiz: Option<QuizState>,
    pub connected: bool,
    pub conn_error: Option<String>,
    /// Ephemeral, flag-gated; empty (and unrendered) while `generative_aids` is off.
    pub aids: Aids,
    pub practice_btn: PracticeButton,
    /// "Pinned: <title> ↓" on the Task card: new cards can land below the fold.
    pub pin_notice: PinNotice,
    /// From the last `ConfigChanged`; gates the Task-card trigger buttons.
    pub flags: Flags,
    /// Last `ConfigChanged` in full, for the Settings card.
    pub config: Config,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            offline: true,
            mode_label: "connecting…".into(),
            mode_reason: None,
            focus_text: String::new(),
            focus_busy: false,
            tasks: None,
            picker: None,
            glossary: GlossaryView::default(),
            quiz: None,
            connected: false,
            conn_error: None,
            aids: Aids::default(),
            practice_btn: PracticeButton::default(),
            pin_notice: PinNotice::default(),
            flags: Flags::default(),
            config: Config::default(),
        }
    }
}

/// A clickable action that talks to the daemon. Enabled buttons are painted in the accent
/// colour; disabled ones dim, with no click handler.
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
    Online { markdown: String, busy: bool, input: InputView },
}

/// The Focus input line; Enter sends `ClientMsg::Input`.
#[derive(Debug)]
pub struct InputView {
    pub text: String,
    pub tone: Tone,
    pub focused: bool,
}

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
    pub start: ClientMsg,
}

#[derive(Debug)]
pub struct TaskView {
    pub pin_notice: Option<String>,
    pub anchor: Option<Vec<String>>,
    pub capstone: Option<String>,
    /// `None` while there is no active slice (the slice block is hidden).
    pub slice: Option<SliceView>,
    pub hint: Option<String>,
    pub stderr_pointer: Option<String>,
    pub lsp_errors: Vec<String>,
    pub lesson: Option<String>,
    pub notice: Option<String>,
    pub quiz_pointer: Option<&'static str>,
    pub reviews: Option<String>,
    pub buttons: Vec<Button>,
}

/// The probe command has "Run in terminal" and "Copy" next to it.
#[derive(Debug)]
pub struct SliceView {
    pub title: String,
    pub status: &'static str,
    pub status_tone: Tone,
    pub files: Option<String>,
    pub probe_cmd: String,
    pub steps: Vec<StepView>,
    pub checks: Vec<CheckView>,
}

#[derive(Debug)]
pub struct StepView {
    pub mark: &'static str,
    pub mark_tone: Tone,
    /// Inline Markdown.
    pub text: String,
    pub text_tone: Tone,
}

/// One static check; `copy` is the raw command its Copy button copies.
#[derive(Debug)]
pub struct CheckView {
    pub status: String,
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

/// A pinned aid card; its "×" dismisses `id`.
#[derive(Debug)]
pub struct AidCardView {
    pub id: String,
    pub title: String,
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

#[derive(Debug)]
pub struct GlossaryCardView {
    pub slice_empty: Option<&'static str>,
    pub trigger_words: Vec<String>,
    /// ("Not:" phrase, "Say:" phrase), quoted.
    pub swaps: Vec<(String, String)>,
    pub earned_empty: Option<&'static str>,
    pub story: Option<String>,
    pub terms: Vec<TermView>,
}

#[derive(Debug)]
pub struct TermView {
    pub term: String,
    pub definition: String,
    pub avoid: Option<String>,
}

fn result_line(correct: bool) -> (&'static str, Tone) {
    (if correct { "Correct." } else { "Not quite — the green one holds." }, if correct { Tone::Green } else { Tone::Amber })
}

impl UiState {
    /// Folds in one daemon message. `true` when an aid was pinned: the caller scrolls to it and
    /// repaints when the pin notice expires. The terminal font is the caller's.
    pub fn apply(&mut self, m: UiMsg, now: Instant) -> bool {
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
                self.flags = config.flags.clone();
                self.config = config;
            }
            UiMsg::PushAid { aid } => {
                self.practice_btn.on_aid(&aid);
                let title = aid.title.clone();
                if self.aids.push(aid) {
                    self.pin_notice.pinned(&title, now);
                    return true;
                }
            }
            UiMsg::ControlResult { .. } => {}
        }
        false
    }

    pub fn view_header(&self) -> HeaderView {
        // Offline, the Focus region shows the daemon's own label; the pill stays short.
        HeaderView { pill: if self.offline { "Tier 0".to_string() } else { self.mode_label.clone() }, pill_tone: if self.offline { Tone::Amber } else { Tone::Green } }
    }

    /// `input`: the text typed so far; `focused`: the input has keyboard focus.
    pub fn view_focus(&self, input: &str, focused: bool) -> FocusView {
        if self.offline {
            return FocusView::Offline { label: self.mode_label.clone() };
        }
        let placeholder = "Ask, or /hint /wait-what /mock /next /retro /drill /diagram";
        let (text, tone) = if input.is_empty() && !focused { (placeholder.to_string(), Tone::Dim) } else { (format!("{}{}", input, if focused { "▏" } else { "" }), Tone::Text) };
        FocusView::Online { markdown: self.focus_text.clone(), busy: self.focus_busy, input: InputView { text, tone, focused } }
    }

    /// The amber line under Focus while the daemon is down.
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
            tracks: tracks.iter().map(|t| TrackRow { title: t.title.clone(), goal: t.capstone_goal.clone(), recommended: t.recommended, start: ClientMsg::StartTrack { track: t.id.clone() } }).collect(),
            custom_hint: allow_custom.then_some("Or describe what you want to build in the Focus input — Symbiote compiles a course for it."),
        })
    }

    pub fn view_task(&self, now: Instant) -> Option<TaskView> {
        let t = self.tasks.as_ref()?;
        let (status, status_tone) = match t.probe_status.as_str() {
            "green" => ("GREEN", Tone::Green),
            "red" => ("RED", Tone::Red),
            "running" => ("RUNNING", Tone::Accent),
            "verifying" => ("VERIFYING", Tone::Accent),
            _ => ("—", Tone::Dim),
        };
        let slice = (!t.slice_id.is_empty()).then(|| {
            let next = t.steps.iter().position(|s| !s.done);
            let steps = t.steps.iter().enumerate()
                .map(|(i, s)| {
                    let (mark, mark_tone) = if s.done { ("✓", Tone::Green) } else if Some(i) == next { ("▸", Tone::Accent) } else { ("○", Tone::Dim) };
                    StepView { mark, mark_tone, text: s.text.clone(), text_tone: if s.done { Tone::Dim } else { Tone::Text } }
                })
                .collect();
            let checks = t.static_checks.iter()
                .map(|ch| CheckView {
                    status: ch.status.clone(),
                    tone: match ch.status.as_str() {
                        "pass" => Tone::Green,
                        "fail" => Tone::Red,
                        "running" => Tone::Accent,
                        _ => Tone::Dim,
                    },
                    label: check_label(&ch.cmd).to_string(),
                    copy: ch.cmd.clone(),
                    output: (!ch.output_head.is_empty()).then(|| ch.output_head.lines().take(6).collect::<Vec<_>>().join("\n")),
                })
                .collect();
            SliceView {
                title: format!("{} · {}", t.slice_id, t.goal),
                status,
                status_tone,
                files: (!t.target_files.is_empty()).then(|| format!("files: {}", t.target_files.join(", "))),
                probe_cmd: t.probe_cmd.clone(),
                steps,
                checks,
            }
        });
        let mut buttons = vec![Button { id: "run-probe", label: "Run probe", msg: ClientMsg::RunProbe, enabled: true }];
        // Not tied to the input bar, so these work in Tier 0. Empty while both flags are off.
        for (label, msg) in task_buttons(&self.flags, !t.slice_id.is_empty()) {
            // Disabled until the practice aid lands or the wait times out.
            let waiting = matches!(msg, ClientMsg::Practice { .. }) && self.practice_btn.waiting(now);
            buttons.push(Button { id: label, label: if waiting { "Working…" } else { label }, msg, enabled: !waiting });
        }
        Some(TaskView {
            pin_notice: self.pin_notice.line(now).map(str::to_string),
            anchor: t.anchor.as_ref().map(|a| a.lines().map(str::to_string).collect()),
            capstone: (!t.capstone.is_empty()).then(|| format!("Ring {} · {} — {}", t.ring, t.ring_name, t.capstone)),
            slice,
            hint: t.hint.clone(),
            stderr_pointer: t.stderr_pointer.clone(),
            lsp_errors: t.lsp_errors.iter().map(|e| format!("nvim lsp · {e}")).collect(),
            lesson: t.lesson.clone(),
            notice: t.notice.clone(),
            quiz_pointer: quiz_pointer(&t.probe_status, self.quiz.as_ref().map(|q| q.result.is_some())),
            reviews: review_line(t.due_items, t.open_misconceptions),
            buttons,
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

    /// Pinned aids, newest first: the aid just asked for is the one under the Task card.
    /// Drill answers stay local (`Aids::answer`); nothing is sent to the daemon.
    pub fn view_aids(&self) -> Vec<AidCardView> {
        self.aids
            .pinned()
            .iter()
            .rev()
            .map(|p| AidCardView {
                id: p.aid.id.clone(),
                title: p.aid.title.clone(),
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
            })
            .collect()
    }

    pub fn view_glossary(&self) -> GlossaryCardView {
        let g = &self.glossary;
        // "This slice": vocabulary shown from slice start. "Earned": terms + story, added at green.
        GlossaryCardView {
            slice_empty: (g.trigger_words.is_empty() && g.say_this_not_that.is_empty()).then_some("Words to use appear here when a slice starts."),
            trigger_words: g.trigger_words.clone(),
            swaps: g.say_this_not_that.iter().map(|s| (format!("“{}”", s.avoid), format!("“{}”", s.say))).collect(),
            earned_empty: (g.terms.is_empty() && g.story.is_none()).then_some("Terms are earned: they appear here when a slice goes green."),
            story: g.story.clone(),
            terms: g.terms.iter()
                .map(|e| TermView { term: format!("{}: ", e.term), definition: e.definition.clone(), avoid: (!e.avoid.is_empty()).then(|| format!("avoid: {}", e.avoid.join(", "))) })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::{PIN_NOTICE_TTL, PRACTICE_WAIT};
    use std::path::{Path, PathBuf};

    /// The whole pane top to bottom, minus Settings (not split: it reads the config file and env).
    #[derive(Debug)]
    #[allow(dead_code)] // read through Debug only
    struct Screen {
        header: HeaderView,
        focus: FocusView,
        connection: Option<String>,
        picker: Option<PickerView>,
        task: Option<TaskView>,
        aids: Vec<AidCardView>,
        quiz: Option<QuizCardView>,
        glossary: GlossaryCardView,
    }

    fn screen(s: &UiState, now: Instant) -> String {
        let v = Screen {
            header: s.view_header(),
            focus: s.view_focus("", false),
            connection: s.view_connection(),
            picker: s.view_picker(),
            task: s.view_task(now),
            aids: s.view_aids(),
            quiz: s.view_quiz(),
            glossary: s.view_glossary(),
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
        s.apply(UiMsg::ConnectionStatus { connected: true, error: None }, now);
        for (i, label) in labels.iter().enumerate() {
            let (n, action) = label.split_once(": ").unwrap();
            assert_eq!(n.parse::<usize>().unwrap(), i, "{name}: step labels out of order");
            // Each step is a user action, which retires the pin notice.
            s.pin_notice.clear();
            if let (Some(c), Some(q)) = (action.strip_prefix("quiz_answer "), s.quiz.as_mut()) {
                q.chosen = Some(c.parse().unwrap());
            }
            if action == "practice" {
                s.practice_btn.click(now);
            }
            for (_, m) in msgs.iter().filter(|(k, _)| *k == i) {
                s.apply(m.clone(), now);
            }
            unshuffle(&mut s);
            out.push((format!("{name}_{i:02}"), format!("# {name} step {label}\n{}", screen(&s, now))));
        }
    }

    fn state(msgs: Vec<UiMsg>, now: Instant) -> UiState {
        let mut s = UiState::default();
        s.apply(UiMsg::ConnectionStatus { connected: true, error: None }, now);
        for m in msgs {
            s.apply(m, now);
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
        let lost = state(vec![UiMsg::ConnectionStatus { connected: false, error: Some("daemon exited (code 1); restarting…".into()) }], now);
        case("connection_lost", dbg(lost.view_connection()));

        // Header and Focus, offline vs online.
        let off = state(vec![UiMsg::Mode { llm_mode: "tier0_offline".into(), offline: true, label: "No assistant connected".into(), reason: Some("nothing listening".into()) }], now);
        case("focus_offline", dbg((off.view_header(), off.view_focus("typed while offline", true))));
        let busy = state(vec![online(), UiMsg::SetFocus { text: "An **answer** with `code`".into(), busy: true }], now);
        case("focus_online_busy", dbg((busy.view_header(), busy.view_focus("", false))));
        case("focus_online_typing", dbg(busy.view_focus("how do I", true)));

        // Track picker.
        let track = |id: &str, rec| TrackInfo { id: id.into(), title: format!("{id} track"), capstone_goal: format!("{id} capstone"), recommended: rec };
        let picker = |allow_custom, message: Option<&str>| state(vec![UiMsg::TrackPicker { tracks: vec![track("go", true), track("rust", false)], allow_custom, message: message.map(Into::into) }], now);
        case("picker_message_custom", dbg(picker(true, Some("That track failed to load; pick another.")).view_picker()));
        case("picker_plain", dbg(picker(false, None).view_picker()));

        // Task card: every optional field present, then all absent.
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
        case("task_all_present", dbg(state(vec![config(Flags::default()), UiMsg::SetTasks(full)], now).view_task(now)));
        case("task_all_absent", dbg(state(vec![config(Flags::default()), UiMsg::SetTasks(TasksView { probe_status: "unknown".into(), ..TasksView::default() })], now).view_task(now)));
        for st in ["green", "red", "running", "verifying", "unknown"] {
            let v = state(vec![UiMsg::SetTasks(tasks(st))], now).view_task(now).unwrap().slice.unwrap();
            case(&format!("task_probe_{st}"), dbg((v.status, v.status_tone)));
        }

        // Task buttons: Practice waiting, then back; flags off. No slice: task_all_absent.
        let mut wait = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red"))], now);
        wait.practice_btn.click(now);
        case("task_buttons_practice_waiting", dbg(wait.view_task(now).unwrap().buttons));
        case("task_buttons_practice_wait_over", dbg(wait.view_task(now + PRACTICE_WAIT).unwrap().buttons));
        let off_flags = Flags { generative_aids: false, architecture_map: false, education: false };
        case("task_buttons_flags_off", dbg(state(vec![config(off_flags), UiMsg::SetTasks(tasks("red"))], now).view_task(now).unwrap().buttons));

        // Pin notice: shown on pin, gone after its TTL.
        let pinned = state(vec![config(Flags::default()), UiMsg::SetTasks(tasks("red")), drill("practice", "Practice: retries")], now);
        case("task_pin_notice", dbg((pinned.view_task(now).unwrap().pin_notice, pinned.view_task(now + PIN_NOTICE_TTL).unwrap().pin_notice)));

        // Graded quiz: unanswered, correct, incorrect.
        case("quiz_unanswered", dbg(state(vec![quiz("warmup", Some("Run the probe again"), "retries")], now).view_quiz()));
        let mut right = state(vec![quiz("drill", Some("Wrap it"), "retries")], now);
        right.quiz.as_mut().unwrap().chosen = Some(0);
        right.apply(UiMsg::QuizResult { quiz_id: "q1".into(), correct: true, correct_index: 0, explanation: Some("Because.".into()) }, now);
        case("quiz_correct", dbg(right.view_quiz()));
        let mut wrong = state(vec![quiz("review", None, "")], now);
        wrong.quiz.as_mut().unwrap().chosen = Some(2);
        wrong.apply(UiMsg::QuizResult { quiz_id: "q1".into(), correct: false, correct_index: 0, explanation: None }, now);
        case("quiz_incorrect", dbg(wrong.view_quiz()));

        // Aids: steps, an assistant drill answered wrong, a practice drill answered right.
        let mut aids = state(
            vec![
                config(Flags::default()),
                UiMsg::PushAid { aid: Aid { id: "notes".into(), title: "Notes (assistant)".into(), body: AidBody::Steps(vec!["first".into(), "then `this`".into()]) } },
                drill("ai-drill", "Drill (assistant)"),
                drill("practice", "Practice: sentinel-errors"),
            ],
            now,
        );
        aids.aids.answer("ai-drill", 1);
        aids.aids.answer("practice", 0);
        case("aids_answered", dbg(aids.view_aids()));

        // Glossary with every part.
        let g = GlossaryView {
            terms: vec![
                GlossaryEntry { term: "Sentinel error".into(), definition: "A package-level error value.".into(), avoid: vec!["error code".into(), "error string".into()] },
                GlossaryEntry { term: "Backoff".into(), definition: "Waiting longer between retries.".into(), avoid: vec![] },
            ],
            trigger_words: vec!["retry".into(), "backoff".into()],
            say_this_not_that: vec![Swap { avoid: "try again".into(), say: "retry with backoff".into() }],
            story: Some("Jobs failed once and were lost; now they retry.".into()),
        };
        case("glossary_full", dbg(state(vec![UiMsg::UpsertGlossary(g)], now).view_glossary()));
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
        ("UiMsg.Mode", "pill_tone: Green"),
        ("UiMsg.Mode.offline", "Offline {"),
        ("UiMsg.Mode.label", "pill: \"Tier 1 · qwen3-coder\""),
        ("UiMsg.ConnectionStatus", "connection: Some("),
        ("UiMsg.ConnectionStatus.connected", "connection: None"),
        ("UiMsg.ConnectionStatus.error", "daemon exited (code 1)"),
        ("UiMsg.SetFocus", "Online {"),
        ("UiMsg.SetFocus.text", "An **answer** with `code`"),
        ("UiMsg.SetFocus.busy", "busy: true"),
        ("ClientMsg.Input", "text: \"how do I▏\""),
        ("Slash./hint", "/hint"),
        ("Slash./wait-what", "/wait-what"),
        ("Slash./mock", "/mock"),
        ("Slash./next", "/next"),
        ("Slash./retro", "/retro"),
        ("Slash./drill", "/drill"),
        ("Slash./diagram", "/diagram"),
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
        ("TasksView.capstone", "Ring 1 · core — A durable job queue"),
        ("TasksView.ring", "Ring 1 ·"),
        ("TasksView.ring_name", "· core —"),
        ("TasksView.slice_id", "01-retry · "),
        ("TasksView.goal", "· Retry failed jobs with backoff"),
        ("TasksView.target_files", "files: queue/retry.go, queue/retry_test.go"),
        ("TasksView.probe_cmd", "probe_cmd: \"go test -run TestRetry ./queue/\""),
        ("TasksView.probe_status", "\"VERIFYING\""),
        ("TasksView.static_checks", "CheckView {"),
        ("TasksView.steps", "StepView {"),
        ("TasksView.due_items", "2 reviews due"),
        ("TasksView.open_misconceptions", "1 misconception to revisit"),
        ("TasksView.hint", "hint: Some("),
        ("TasksView.stderr_pointer", "stderr_pointer: Some("),
        ("TasksView.lesson", "lesson: Some("),
        ("TasksView.anchor", "anchor: Some("),
        ("TasksView.notice", "notice: Some("),
        ("TasksView.lsp_errors", "nvim lsp · queue/retry.go: 2 errors"),
        ("Step.text", "Add **Retry**"),
        ("Step.done", "mark: \"✓\""),
        ("CheckStatus.cmd", "label: \"gofmt clean\""),
        ("CheckStatus.status", "status: \"fail\""),
        ("CheckStatus.output_head", "output: Some("),
        ("ClientMsg.RunProbe", "msg: RunProbe"),
        ("ClientMsg.ShowMap", "msg: ShowMap"),
        ("ClientMsg.Practice", "label: \"Working…\""),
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

    /// Proves: every wired catalogue entry of a split region (Header, Focus, Track picker, Task
    /// card, Aids, Quiz, Glossary) has a SHOWN_BY marker, and some snapshot produced this run
    /// contains it. So a view that stops showing a feature, or a case table that stops reaching
    /// it, fails here. Doesn't prove the marker text can only come from that feature: markers are
    /// chosen to be specific, and the per-case snapshots catch the rest.
    #[test]
    fn every_wired_feature_of_a_split_region_shows_in_a_snapshot() {
        use crate::surface::{Status, CATALOGUE};
        let split = ["Header", "Focus", "Track picker", "Task card", "Aids", "Quiz", "Glossary"];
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
