//! What the challenges window and pane show, as plain data (like view.rs; no GPUI here). The
//! painters are in challenges.rs, the rules in `symbiote_core::challenge` and its daemon module.

use crate::view::{BandView, Button, Tone, UiState};
use symbiote_core::challenge::{Lang, Level, Problem, Record, Topic, LANGS, TEST_MINUTES};
use symbiote_core::model::*;

/// The library and the learner's record, read from disk when the window opens.
#[derive(Default)]
pub struct Shelf {
    pub topics: Vec<Topic>,
    pub rec: Record,
    pub due: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Topic(String),
    Problem(String),
}

fn send(op: ChallengeOp) -> ClientMsg {
    ClientMsg::Challenge { op }
}

#[derive(Debug)]
pub struct ShelfView {
    pub topics: Vec<TopicRow>,
    pub detail: Option<ShelfDetail>,
    /// (label, chosen)
    pub langs: Vec<(Lang, bool)>,
    pub test: Button,
}

#[derive(Debug)]
pub struct TopicRow {
    pub id: String,
    pub title: String,
    /// "1/3"
    pub count: String,
    pub due: bool,
    pub selected: bool,
    pub problems: Vec<ProblemRow>,
}

#[derive(Debug)]
pub struct ProblemRow {
    pub id: String,
    pub mark: &'static str,
    pub tone: Tone,
    pub title: String,
    pub level: &'static str,
    pub made: bool,
    pub selected: bool,
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // one value, built per paint and consumed at once
pub enum ShelfDetail {
    Topic {
        title: String,
        due: Option<&'static str>,
        study: String,
        /// "Write me a new one": buttons, or why there are none.
        make: Result<Vec<Button>, &'static str>,
    },
    Problem {
        title: String,
        meta: String,
        text: ProblemText,
        start: Button,
    },
}

#[derive(Debug)]
pub struct ProblemText {
    pub statement: String,
    pub input: String,
    pub output: String,
    pub samples: Vec<ChallengeSample>,
}

impl Shelf {
    /// `writing`: the assistant is at work on a problem. The hidden cases and the approach never
    /// get this far.
    pub fn view(&self, pick: Option<&Pick>, lang: Lang, offline: bool, writing: bool) -> ShelfView {
        let current = self.rec.current.as_ref();
        let row = |id: &str, p: &Problem, made: bool| {
            let (mark, tone) = if self.rec.solved.contains_key(id) {
                ("✓", Tone::Green)
            } else if current.is_some_and(|c| c.id == id) || self.rec.tries.contains_key(id) {
                ("●", Tone::Text)
            } else {
                ("○", Tone::Dim)
            };
            ProblemRow { id: id.into(), mark, tone, title: p.title.clone(), level: p.level.label(), made, selected: pick == Some(&Pick::Problem(id.into())) }
        };
        let topics = self
            .topics
            .iter()
            .map(|t| TopicRow {
                id: t.id.clone(),
                title: t.title.clone(),
                count: format!("{}/{}", t.problems.iter().filter(|p| self.rec.solved.contains_key(&p.id)).count(), t.problems.len()),
                due: self.due.contains(&t.id),
                selected: pick == Some(&Pick::Topic(t.id.clone())),
                problems: t.problems.iter().map(|p| row(&p.id, &p.problem, p.made)).collect(),
            })
            .collect();
        let detail = pick.and_then(|p| match p {
            Pick::Topic(id) => self.topics.iter().find(|t| t.id == *id).map(|t| self.topic(t, lang, offline, writing)),
            Pick::Problem(id) => symbiote_core::challenge::find(&self.topics, id).map(|(t, e)| ShelfDetail::Problem {
                title: e.problem.title.clone(),
                meta: meta(&t.title, e.problem.level, e.made),
                text: ProblemText { statement: e.problem.statement.clone(), input: e.problem.input.clone(), output: e.problem.output.clone(), samples: symbiote_core::challenge::samples(&e.problem) },
                start: Button { id: "challenge-start", label: if self.rec.solved.contains_key(id) { "Open again" } else if self.rec.tries.contains_key(id) { "Continue" } else { "Start" }, msg: send(ChallengeOp::Open { id: id.clone(), lang }), enabled: true },
            }),
        });
        let running = self.rec.test.is_some();
        ShelfView {
            topics,
            detail,
            langs: LANGS.iter().map(|l| (*l, *l == lang)).collect(),
            test: Button { id: "challenge-test", label: if running { "Timed test running" } else { "Timed test" }, msg: send(ChallengeOp::StartTest { lang }), enabled: !running },
        }
    }

    fn topic(&self, t: &Topic, lang: Lang, offline: bool, writing: bool) -> ShelfDetail {
        let button = |id, label, level| Button { id, label, msg: send(ChallengeOp::Make { topic: t.id.clone(), level, lang }), enabled: !writing };
        ShelfDetail::Topic {
            title: t.title.clone(),
            due: self.due.contains(&t.id).then_some("Time to come back to this one: solve any problem in it again."),
            study: t.study.clone(),
            make: if offline {
                Err("With an assistant connected, it can write new problems for this topic.")
            } else if self.rec.test.is_some() {
                Err("New problems can be written once the timed test is over.")
            } else {
                Ok(vec![button("make-easy", "Write an easy one", Level::Easy), button("make-medium", "Write a medium one", Level::Medium)])
            },
        }
    }
}

/// What the Timed test button does, in one line.
pub fn test_line() -> String {
    format!("Two problems, {TEST_MINUTES} minutes, no help. End it whenever you like.")
}

fn meta(topic: &str, level: Level, made: bool) -> String {
    format!("{topic} · {}{}", level.label(), if made { " · by your assistant" } else { "" })
}

/// The pane in the challenges folder.
#[derive(Debug)]
pub struct ChallengeCard {
    pub band: BandView,
    pub submit: Button,
    pub test: Option<TestView>,
    pub summary: Option<String>,
    pub notice: Option<String>,
    pub writing: Option<&'static str>,
    pub ready: Option<(String, ClientMsg)>,
    /// `None`: nothing opened yet.
    pub problem: Option<OpenProblem>,
}

#[derive(Debug)]
pub struct TestView {
    pub line: String,
    /// (mark, title, on screen, what a click sends)
    pub problems: Vec<(&'static str, String, bool, ClientMsg)>,
    pub end: Button,
}

#[derive(Debug)]
pub struct OpenProblem {
    pub title: String,
    pub meta: String,
    pub text: ProblemText,
    /// Show hint, Show approach, Defend it: those that apply now.
    pub buttons: Vec<Button>,
    pub hint: Option<String>,
    pub approach: Option<String>,
}

impl UiState {
    /// "green | red | running | ", for the café light and the band's flicker.
    pub fn challenge_status(&self) -> &'static str {
        let Some(c) = &self.ch else { return "" };
        match &c.result {
            _ if c.running => "running",
            Some(r) if r.verdict == "pass" => "green",
            Some(_) => "red",
            None => "",
        }
    }

    pub fn view_challenge(&self) -> Option<ChallengeCard> {
        let c = self.ch.as_ref()?;
        let open = !c.id.is_empty();
        let button = |id, label, op| Button { id, label, msg: send(op), enabled: open && !c.running };
        let (status, tone) = match c.result.as_ref().map(|r| (r.verdict.as_str(), r.submitted)) {
            _ if c.running => ("Running", Tone::Amber),
            Some(("pass", true)) => ("Solved", Tone::Green),
            Some(("pass", false)) => ("Samples pass", Tone::Green),
            Some(("wrong", _)) => ("Wrong answer", Tone::Red),
            Some(("too_slow", _)) => ("Too slow", Tone::Red),
            Some(("build", _)) => ("Doesn't build", Tone::Red),
            Some(_) => ("Crashed", Tone::Red),
            None if c.solved => ("Solved before", Tone::Dim),
            None => ("Not run yet", Tone::Dim),
        };
        let test = c.test.as_ref().map(|t| TestView {
            line: format!("Timed test · {} min left", t.minutes_left),
            problems: t.problems.iter().map(|p| (if p.passed { "✓" } else { "○" }, p.title.clone(), p.id == c.id, send(ChallengeOp::Open { id: p.id.clone(), lang: c.lang.unwrap_or(Lang::Python) }))).collect(),
            end: Button { id: "test-end", label: "End test", msg: send(ChallengeOp::EndTest), enabled: true },
        });
        let mut buttons = vec![];
        if c.test.is_none() {
            if c.hint.is_none() && !c.solved {
                buttons.push(button("show-hint", "Show hint", ChallengeOp::Reveal { what: "hint".into() }));
            }
            if c.approach.is_none() {
                buttons.push(button("show-approach", "Show approach", ChallengeOp::Reveal { what: "approach".into() }));
            }
            if c.solved && !self.offline {
                // One interview question about their own code; the next message is graded.
                buttons.push(Button { id: "defend", label: "Defend it", msg: ClientMsg::Input { text: "/mock".into() }, enabled: !self.focus_busy });
            }
        }
        Some(ChallengeCard {
            band: BandView { status, tone, probe_cmd: open.then(|| c.file.clone()), run: button("run-samples", "Run samples", ChallengeOp::Run), stderr_pointer: c.result.as_ref().and_then(|r| result_text(r, c.tries)), explain: None },
            submit: button("submit", "Submit", ChallengeOp::Submit),
            test,
            summary: c.summary.clone(),
            notice: c.notice.clone(),
            writing: c.making.then_some("The assistant is writing a problem. It is run and checked before you see it, which can take a few minutes."),
            ready: c.ready.as_ref().map(|r| (format!("New problem ready: {}", r.title), send(ChallengeOp::Open { id: r.id.clone(), lang: c.lang.unwrap_or(Lang::Python) }))),
            problem: open.then(|| OpenProblem {
                title: c.title.clone(),
                meta: format!("{} · {}", meta(&c.topic_title, c.level.unwrap_or(Level::Easy), c.made), c.lang.map_or("", |l| l.label())),
                text: ProblemText { statement: c.statement.clone(), input: c.input.clone(), output: c.output.clone(), samples: c.samples.clone() },
                buttons,
                hint: c.hint.clone(),
                approach: c.approach.clone(),
            }),
        })
    }

    /// Under a finished lesson: the challenge topic that uses the same idea.
    pub fn view_related(&self) -> Option<(String, String)> {
        let r = self.tasks.as_ref()?.related.as_ref()?;
        Some((r.id.clone(), format!("Interview problems on the same idea: {}…", r.title)))
    }
}

/// The band's mono lines after a run that did not pass.
fn result_text(r: &ChallengeResult, tries: u32) -> Option<String> {
    if r.verdict == "pass" {
        return None;
    }
    let mut out = vec![];
    if r.verdict != "build" {
        let cases = if r.submitted { "cases" } else { "samples" };
        out.push(format!("{} of {} {cases} passed{}", r.passed, r.total, if r.submitted && tries > 1 { format!(" · try {tries}") } else { String::new() }));
    }
    for (label, text) in [("input", &r.input), ("expected", &r.want), (if r.verdict == "wrong" { "yours" } else { "error" }, &r.got)] {
        if let Some(t) = text {
            // The build's own words need no label.
            out.push(if r.verdict == "build" { head(t, 6) } else if t.contains('\n') { format!("{label}:\n{}", head(t, 6)) } else { format!("{label}: {t}") });
        }
    }
    Some(out.join("\n"))
}

fn head(t: &str, lines: usize) -> String {
    let mut v: Vec<&str> = t.lines().take(lines).collect();
    if t.lines().count() > lines {
        v.push("…");
    }
    v.join("\n")
}
