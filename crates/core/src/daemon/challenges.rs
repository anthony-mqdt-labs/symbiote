//! The daemon in the challenges folder: one problem at a time, judged off the actor thread.
//! Everything here is a no-op in a track's folder (`Daemon::ch` is `None`).

use super::{Daemon, LlmKind, MakeAsk, Msg};
use crate::challenge::{self, Current, Entry, Fail, Lang, Outcome, Record, Report, Test, Topic};
use crate::llm::LlmError;
use crate::model::*;
use crate::srs;
use crate::util::{log, now_ms, parse_iso};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// A failing case longer than this is not worth reading.
const MAX_SHOWN: usize = 400;

const RULE: &str = "\n\n## Challenge rule\nThe learner is solving the interview problem in `challenge` alone. Until it is solved, never give code, pseudocode for the whole solution, or the name of the full method. Ask what they tried, or name one thing to check. If `approach` is present they have read it, so you may discuss the idea, still without code. Once it is solved, talk about cost, edge cases and how to explain it aloud.";

pub(super) struct Session {
    rec: Record,
    running: bool,
    result: Option<ChallengeResult>,
    making: bool,
    ready: Option<ChallengeRef>,
    summary: Option<String>,
    notice: Option<String>,
    /// Last pushed, so the clock redraws once a minute.
    minutes: i64,
}

impl Session {
    pub(super) fn open(root: &Path) -> Option<Self> {
        challenge::is_work_folder(root).then(|| Session { rec: Record::load(root), running: false, result: None, making: false, ready: None, summary: None, notice: None, minutes: 0 })
    }
}

fn minutes_left(t: &Test) -> i64 {
    ((t.ends_ms - now_ms()).max(0) + 59_999) / 60_000
}

impl Daemon {
    fn lib(&self) -> Vec<Topic> {
        challenge::library(Some(&self.root))
    }

    /// The open problem, unless its files are gone.
    fn open_problem(&self) -> Option<(Topic, Entry, Lang)> {
        let cur = self.ch.as_ref()?.rec.current.as_ref()?;
        let lib = self.lib();
        challenge::find(&lib, &cur.id).map(|(t, e)| (t.clone(), e.clone(), cur.lang))
    }

    pub(super) fn challenge_topic(&self) -> Option<String> {
        self.open_problem().map(|(t, _, _)| t.id)
    }

    pub(super) fn related_challenges(&self) -> Option<ChallengeRef> {
        let s = self.slice().filter(|_| self.st.slice_complete && self.root.parent().is_some_and(crate::home::is_home))?;
        challenge::related(&s.concepts).map(|(id, title)| ChallengeRef { id, title })
    }

    fn save_record(&self) {
        let Some(ch) = &self.ch else { return };
        if let Err(e) = ch.rec.save(&self.root) {
            log("error", "challenge_record_write_failed", json!({"error_type": "io", "message": e.to_string()}));
        }
    }

    pub fn challenge_view(&self) -> ChallengeView {
        let Some(ch) = &self.ch else { return ChallengeView::default() };
        let mut v = ChallengeView {
            running: ch.running,
            result: ch.result.clone(),
            summary: ch.summary.clone(),
            making: ch.making,
            ready: ch.ready.clone(),
            notice: ch.notice.clone(),
            ..Default::default()
        };
        if let Some(t) = &ch.rec.test {
            let lib = self.lib();
            let item = |id: &String| TestItem { id: id.clone(), title: challenge::find(&lib, id).map_or(id.clone(), |(_, e)| e.problem.title.clone()), passed: t.passed.contains(id) };
            v.test = Some(TimedTest { problems: t.ids.iter().map(item).collect(), minutes_left: minutes_left(t) });
        }
        let Some((t, e, lang)) = self.open_problem() else { return v };
        let p = &e.problem;
        let shown = |what: &str, text: &str| (v.test.is_none() && ch.rec.revealed.contains(&format!("{}:{what}", e.id))).then(|| text.to_string());
        ChallengeView {
            title: p.title.clone(),
            topic: t.id,
            topic_title: t.title,
            level: Some(p.level),
            lang: Some(lang),
            file: format!("{}/{}", e.id, lang.file()),
            statement: p.statement.clone(),
            input: p.input.clone(),
            output: p.output.clone(),
            samples: challenge::samples(p),
            made: e.made,
            solved: ch.rec.solved.contains_key(&e.id),
            tries: ch.rec.tries.get(&e.id).copied().unwrap_or(0),
            hint: shown("hint", &p.hint),
            approach: shown("approach", &p.approach),
            id: e.id,
            ..v
        }
    }

    pub(super) fn push_challenge(&mut self) {
        let view = self.challenge_view();
        self.send_ui(&UiMsg::Challenge { view });
    }

    pub(super) fn on_challenge(&mut self, op: ChallengeOp) {
        let name = serde_json::to_value(&op).ok().and_then(|v| v["op"].as_str().map(str::to_string));
        let Some(ch) = &mut self.ch else {
            return log("warn", "challenge_ignored", json!({"op": name, "reason": "not the challenges folder"}));
        };
        ch.notice = None;
        let r = match op {
            ChallengeOp::Open { id, lang } => self.open_challenge(&id, lang),
            ChallengeOp::Run => self.judge(false),
            ChallengeOp::Submit => self.judge(true),
            ChallengeOp::Reveal { what } => self.reveal(&what),
            ChallengeOp::StartTest { lang } => self.start_test(lang),
            ChallengeOp::EndTest => {
                self.end_test("ended early");
                Ok(())
            }
            ChallengeOp::Make { topic, level, lang } => self.make_challenge(MakeAsk { topic, level, lang, attempt: 0 }),
        };
        log(if r.is_ok() { "info" } else { "warn" }, "challenge_op", json!({"op": name, "ok": r.is_ok(), "error": r.as_ref().err()}));
        if let (Err(e), Some(ch)) = (r, &mut self.ch) {
            ch.notice = Some(e);
        }
        self.push_challenge();
    }

    fn open_challenge(&mut self, id: &str, lang: Lang) -> Result<(), String> {
        let lib = self.lib();
        let (_, e) = challenge::find(&lib, id).ok_or("That problem is no longer there.")?;
        let Some(ch) = &mut self.ch else { return Ok(()) };
        if ch.rec.test.as_ref().is_some_and(|t| !t.ids.contains(&e.id)) {
            return Err("The timed test is still running. End it to open another problem.".into());
        }
        challenge::start(&self.root, e, lang)?;
        ch.rec.current = Some(Current { id: e.id.clone(), lang });
        ch.result = None;
        ch.summary = None;
        ch.ready.take_if(|r| r.id == e.id);
        // An unanswered interview question was about the other problem.
        self.mock_q = None;
        if !self.focus_busy {
            self.set_focus("", false);
        }
        self.save_record();
        Ok(())
    }

    fn judge(&mut self, submit: bool) -> Result<(), String> {
        let (_, e, lang) = self.open_problem().ok_or("Pick a problem first.")?;
        let file = challenge::work_file(&self.root, &e.id, lang);
        let source = fs::read_to_string(&file).map_err(|_| format!("{}/{} can't be read. Open the problem again to get a new file.", e.id, lang.file()))?;
        let Some(ch) = self.ch.as_mut().filter(|c| !c.running) else { return Ok(()) };
        ch.running = true;
        ch.result = None;
        let started = now_ms();
        self.spawn(move || {
            let report = challenge::judge(&e.problem, lang, &source, submit);
            log("info", "challenge_judged", json!({"id": e.id, "lang": lang.ext(), "submitted": submit, "passed": report.passed, "total": report.total, "duration_ms": now_ms() - started}));
            Msg::Judged { id: e.id, report }
        });
        Ok(())
    }

    pub(super) fn on_judged(&mut self, id: &str, r: Report) {
        let lib = self.lib();
        let Some(ch) = &mut self.ch else { return };
        ch.running = false;
        let Some((topic, e)) = challenge::find(&lib, id) else { return self.push_challenge() };
        let ok = r.fail.is_none();
        if ch.rec.current.as_ref().is_some_and(|c| c.id == id) {
            ch.result = Some(result_view(&r, &e.problem, ch.rec.test.is_some()));
        }
        let mut test_done = false;
        if r.submitted && ok {
            let helped = ch.rec.revealed.contains(&format!("{id}:approach"));
            let first = !ch.rec.solved.contains_key(id);
            ch.rec.solved.entry(id.to_string()).or_insert(helped);
            if let Some(t) = &mut ch.rec.test {
                t.passed.insert(id.to_string());
                test_done = t.ids.iter().all(|i| t.passed.contains(i));
            }
            // Submitting the same answer again proves nothing new, unless a review was due.
            let events = self.store.load_events();
            let due = srs::latest_by_concept(&events).get(&topic.id).and_then(|e| parse_iso(e.due_at.as_deref()?)).is_some_and(|t| t <= now_ms());
            if first || due {
                let grade = if helped { "shaky" } else { "solid" };
                let _ = self.store.append_event(&srs::grade_event(&events, now_ms(), "challenge_pass", Some(id), &topic.id, grade, None));
            }
        } else if r.submitted {
            *ch.rec.tries.entry(id.to_string()).or_default() += 1;
        }
        self.save_record();
        if test_done {
            self.end_test("finished");
        }
        self.push_challenge();
    }

    fn reveal(&mut self, what: &str) -> Result<(), String> {
        let (_, e, _) = self.open_problem().ok_or("Pick a problem first.")?;
        let Some(ch) = &mut self.ch else { return Ok(()) };
        if ch.rec.test.is_some() {
            return Err("No help during the timed test.".into());
        }
        if !matches!(what, "hint" | "approach") {
            return Err("There is only a hint and an approach.".into());
        }
        ch.rec.revealed.insert(format!("{}:{what}", e.id));
        self.save_record();
        Ok(())
    }

    // ── timed test ──

    fn start_test(&mut self, lang: Lang) -> Result<(), String> {
        let lib = self.lib();
        let Some(ch) = self.ch.as_mut().filter(|c| c.rec.test.is_none()) else { return Ok(()) };
        let ids = ch.rec.pick_test(&lib, now_ms());
        let first = ids.first().cloned().ok_or("There are no problems to pick from.")?;
        ch.rec.test = Some(Test { ids, started_ms: now_ms(), ends_ms: now_ms() + challenge::TEST_MINUTES * 60_000, passed: Default::default() });
        self.epoch += 1; // an answer still on its way is help
        self.focus_busy = false;
        self.ch.iter_mut().for_each(|c| c.making = false);
        self.open_challenge(&first, lang)
    }

    fn end_test(&mut self, how: &str) {
        let lib = self.lib();
        let Some(ch) = &mut self.ch else { return };
        let Some(t) = ch.rec.test.take() else { return };
        let mark = |id: &String| format!("{} {}", if t.passed.contains(id) { "✓" } else { "✗" }, challenge::find(&lib, id).map_or(id.as_str(), |(_, e)| &e.problem.title));
        let minutes = (now_ms().min(t.ends_ms) - t.started_ms + 59_999) / 60_000;
        ch.summary = Some(format!("Timed test {how}: {} of {} solved in {minutes} min. {}", t.passed.len(), t.ids.len(), t.ids.iter().map(mark).collect::<Vec<_>>().join(" · ")));
        log("info", "timed_test_ended", json!({"how": how, "passed": t.passed.len(), "of": t.ids.len(), "minutes": minutes}));
        self.save_record();
    }

    pub(super) fn challenge_tick(&mut self) {
        let Some((left, seen)) = self.ch.as_ref().and_then(|c| Some((minutes_left(c.rec.test.as_ref()?), c.minutes))) else { return };
        if left == 0 {
            self.end_test("out of time");
        }
        if left != seen {
            self.ch.iter_mut().for_each(|c| c.minutes = left);
            self.push_challenge();
        }
    }

    // ── the assistant ──

    /// Returns true when the text needs nothing further.
    pub(super) fn challenge_input(&mut self, text: &str) -> bool {
        let Some(ch) = &self.ch else { return false };
        if ch.rec.test.is_some() {
            self.set_focus("The assistant is off during the timed test. It's back when the test ends.", false);
            return true;
        }
        // The authored hint first; the assistant's own from the second time on.
        let first_hint = text.split_whitespace().next() == Some("/hint") && ch.rec.current.as_ref().is_some_and(|c| !ch.rec.revealed.contains(&format!("{}:hint", c.id)));
        if first_hint {
            self.on_challenge(ChallengeOp::Reveal { what: "hint".into() });
        }
        first_hint
    }

    pub(super) fn challenge_rule(&self) -> &'static str {
        if self.ch.is_some() { RULE } else { "" }
    }

    pub(super) fn challenge_context(&self) -> Value {
        let Some((t, e, lang)) = self.open_problem() else { return Value::Null };
        let v = self.challenge_view();
        let code = fs::read_to_string(challenge::work_file(&self.root, &e.id, lang)).unwrap_or_default();
        json!({
            "title": v.title, "topic": t.title, "statement": v.statement, "input": v.input, "output": v.output,
            "language": lang.label(), "code": code.chars().take(6000).collect::<String>(), "last_result": v.result,
            "solved": v.solved, "hint": v.hint, "approach": v.approach,
        })
    }

    fn make_challenge(&mut self, ask: MakeAsk) -> Result<(), String> {
        if !self.tier1() {
            return Err("Writing a new problem needs an assistant. Connect one in Settings ⚙".into());
        }
        let lib = self.lib();
        let topic = lib.iter().find(|t| t.id == ask.topic).ok_or("That topic is not there.")?;
        let Some(ch) = self.ch.as_mut().filter(|c| !c.making) else { return Ok(()) };
        if ch.rec.test.is_some() {
            return Err("The timed test is still running.".into());
        }
        ch.making = true;
        ch.ready = None;
        self.request_challenge(ask, &topic.title, &topic.problems, None);
        Ok(())
    }

    fn request_challenge(&mut self, ask: MakeAsk, title: &str, have: &[Entry], error: Option<&str>) {
        let have: Vec<String> = have.iter().map(|e| e.problem.title.clone()).collect();
        let prompt = challenge::make_prompt(title, ask.level, ask.lang, &have, error);
        self.ask(LlmKind::MakeChallenge(ask), prompt);
    }

    /// `None`: abandoned, since the assistant went offline or a timed test began.
    pub(super) fn on_made_reply(&mut self, ask: MakeAsk, reply: Option<Result<String, LlmError>>) {
        if !self.ch.as_ref().is_some_and(|c| c.making) {
            return;
        }
        match reply {
            Some(Ok(text)) => {
                let root = self.root.clone();
                self.spawn(move || {
                    let result = challenge::make(&root, &ask.topic, ask.level, ask.lang, &text);
                    Msg::Made { ask, result }
                });
            }
            failed => {
                log("warn", "side_request_failed", json!({"error_class": if failed.is_some() { "backend" } else { "abandoned" }}));
                self.made_nothing("The assistant didn't finish the problem. Try again.");
            }
        }
    }

    fn made_nothing(&mut self, why: &str) {
        if let Some(ch) = &mut self.ch {
            ch.making = false;
            ch.notice = Some(why.into());
        }
        self.push_challenge();
    }

    pub(super) fn on_made(&mut self, ask: MakeAsk, result: Result<(String, String), String>) {
        let Some(ch) = self.ch.as_mut().filter(|c| c.making) else { return };
        match result {
            Ok((id, title)) => {
                log("info", "challenge_made", json!({"id": id, "topic": ask.topic, "attempt": ask.attempt}));
                ch.making = false;
                ch.ready = Some(ChallengeRef { id, title });
                self.push_challenge();
            }
            Err(e) => {
                log("warn", "challenge_rejected", json!({"topic": ask.topic, "attempt": ask.attempt, "message": challenge::clip(&e)}));
                let lib = self.lib();
                match lib.iter().find(|t| t.id == ask.topic) {
                    Some(t) if ask.attempt == 0 && self.tier1() => self.request_challenge(MakeAsk { attempt: 1, ..ask }, &t.title, &t.problems, Some(&e)),
                    _ => self.made_nothing("The assistant's problem didn't pass its own check, so it was thrown away. Try again."),
                }
            }
        }
    }
}

fn result_view(r: &Report, p: &challenge::Problem, in_test: bool) -> ChallengeResult {
    let mut v = ChallengeResult { submitted: r.submitted, verdict: "pass".into(), passed: r.passed, total: r.total, ..Default::default() };
    match &r.fail {
        None => {}
        Some(Fail::Build(e)) => {
            v.verdict = "build".into();
            v.got = Some(cut(e));
        }
        Some(Fail::Case { input, want, got }) => {
            let (verdict, got) = match got {
                Outcome::Printed(o) => ("wrong", Some(if o.trim().is_empty() { "(nothing)".into() } else { cut(o.trim_end()) })),
                Outcome::TooSlow => ("too_slow", None),
                Outcome::Crashed(e) => ("crashed", Some(cut(e))),
            };
            v.verdict = verdict.into();
            if in_test && !p.sample.iter().any(|s| s.input == *input) {
                return v;
            }
            v.got = got;
            if input.len() <= MAX_SHOWN {
                v.input = Some(input.clone());
                v.want = Some(cut(want));
            }
        }
    }
    v
}

fn cut(s: &str) -> String {
    super::clip(s, MAX_SHOWN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::challenge::Level;
    use crate::store::Store;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Duration;

    fn daemon(tag: &str) -> (Daemon, Receiver<Msg>) {
        let home = std::env::temp_dir().join(format!("sym-ch-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("challenges")).unwrap();
        crate::home::set_active(&home, None).unwrap();
        let root = home.join("challenges");
        let (tx, rx) = channel();
        let mut cfg = crate::llm::config();
        cfg.url = "http://127.0.0.1:9/v1".into(); // nothing listens: replies are handed in directly
        (Daemon::new(root.clone(), Store::open(&root).unwrap(), tx, cfg), rx)
    }

    fn online(d: &mut Daemon) {
        d.st.llm_mode = "tier1_spark".into();
        d.model = Some("m".into());
    }

    fn op(d: &mut Daemon, op: ChallengeOp) -> ChallengeView {
        d.on_challenge(op);
        d.challenge_view()
    }

    fn report(passed: usize, fail: Option<Fail>) -> Report {
        Report { submitted: true, passed, total: 10, fail }
    }

    /// The next result of background work; the assistant's unreachable replies are skipped.
    fn next(d: &mut Daemon, rx: &Receiver<Msg>, want: fn(&Msg) -> bool) {
        loop {
            let m = rx.recv_timeout(Duration::from_secs(90)).expect("background work never reported");
            if want(&m) {
                d.handle(m);
                return;
            }
        }
    }

    #[test]
    fn a_problem_is_opened_solved_and_recorded_without_losing_the_learners_file() {
        let (mut d, _rx) = daemon("solve");
        assert_eq!(d.challenge_view(), ChallengeView::default());
        let v = op(&mut d, ChallengeOp::Open { id: "gift-card".into(), lang: Lang::Go });
        assert_eq!((v.file.as_str(), v.topic.as_str(), v.solved), ("gift-card/main.go", "hash-maps", false));
        let f = d.root.join("gift-card/main.go");
        fs::write(&f, "mine").unwrap();
        op(&mut d, ChallengeOp::Open { id: "gift-card".into(), lang: Lang::Go });
        assert_eq!(fs::read_to_string(&f).unwrap(), "mine");
        assert_eq!(v.approach, None);
        let wrong = Fail::Case { input: "3 1\n1 2 3".into(), want: "none".into(), got: Outcome::Printed("\n".into()) };
        d.on_judged("gift-card", report(3, Some(wrong)));
        let v = d.challenge_view();
        assert_eq!((v.tries, v.solved, v.result.unwrap().got.as_deref()), (1, false, Some("(nothing)")));
        d.on_judged("gift-card", report(10, None));
        d.on_judged("gift-card", report(10, None));
        assert!(d.challenge_view().solved);
        let events = d.store.load_events();
        assert_eq!(events.len(), 1, "the same answer twice is one piece of evidence");
        assert_eq!((events[0].concept.as_deref(), events[0].grade.as_deref()), (Some("hash-maps"), Some("solid")));
        // A restart keeps all of it.
        let (tx, _rx) = channel();
        let again = Daemon::new(d.root.clone(), Store::open(&d.root).unwrap(), tx, d.cfg.clone());
        assert!(again.challenge_view().solved && again.challenge_view().id == "gift-card");
    }

    #[test]
    fn solving_with_the_approach_open_counts_as_shaky() {
        let (mut d, _rx) = daemon("helped");
        op(&mut d, ChallengeOp::Open { id: "fewest-hops".into(), lang: Lang::Python });
        d.on_input("/hint".into());
        assert!(d.challenge_view().hint.is_some(), "the authored hint works offline");
        assert!(op(&mut d, ChallengeOp::Reveal { what: "approach".into() }).approach.is_some());
        d.on_judged("fewest-hops", report(10, None));
        assert_eq!(d.store.load_events()[0].grade.as_deref(), Some("shaky"));
        assert_eq!(challenge::due_topics(&d.root), Vec::<String>::new(), "due tomorrow, not now");
    }

    #[test]
    fn a_timed_test_gives_no_help_and_ends_by_itself() {
        let (mut d, _rx) = daemon("test");
        online(&mut d);
        let v = op(&mut d, ChallengeOp::StartTest { lang: Lang::Go });
        let t = v.test.unwrap();
        assert_eq!((t.minutes_left, t.problems.len(), v.id.as_str()), (45, 2, t.problems[0].id.as_str()));
        assert!(op(&mut d, ChallengeOp::Reveal { what: "hint".into() }).hint.is_none());
        d.on_input("what is the trick?".into());
        assert!(d.focus.contains("off during the timed test") && !d.focus_busy);
        let other = if t.problems.iter().any(|p| p.id == "gift-card") { "back-button" } else { "gift-card" };
        let other = if t.problems.iter().any(|p| p.id == other) { "folder-sizes" } else { other };
        assert!(op(&mut d, ChallengeOp::Open { id: other.into(), lang: Lang::Go }).notice.is_some());
        let hidden = Fail::Case { input: "secret".into(), want: "1".into(), got: Outcome::Printed("2".into()) };
        d.on_judged(&t.problems[0].id, report(4, Some(hidden)));
        let r = d.challenge_view().result.unwrap();
        assert_eq!((r.verdict.as_str(), r.input, r.want, r.got), ("wrong", None, None, None));
        d.on_judged(&t.problems[0].id, report(10, None));
        d.ch.as_mut().unwrap().rec.test.as_mut().unwrap().ends_ms = now_ms() - 1;
        d.challenge_tick();
        let v = d.challenge_view();
        assert!(v.test.is_none() && v.summary.as_ref().unwrap().contains("out of time: 1 of 2 solved"), "{:?}", v.summary);
        // Solving everything ends it too.
        let ids: Vec<String> = op(&mut d, ChallengeOp::StartTest { lang: Lang::Go }).test.unwrap().problems.into_iter().map(|p| p.id).collect();
        ids.iter().for_each(|i| d.on_judged(i, report(10, None)));
        assert!(d.challenge_view().summary.unwrap().contains("finished: 2 of 2"));
    }

    fn written(brute: &str) -> String {
        let py = |body: &str| format!("import sys\na = [int(x) for x in sys.stdin.read().split()]\n{body}\n");
        json!({
            "title": "Sum of steps", "statement": "Add them.", "input": "Numbers.", "output": "The sum.", "hint": "Add.", "approach": "Add.",
            "samples": [{"input": "1 2", "output": "3"}], "cases": ["0", "-1 1", "5", "{seq 4 1 1}"],
            "solution": py("print(sum(a))"), "brute": py(brute), "wrong": [{"why": "first only", "code": py("print(a[0])")}]
        })
        .to_string()
    }

    #[test]
    fn a_problem_the_assistant_wrote_is_offered_only_once_it_proves_itself() {
        if !cfg!(target_os = "macos") {
            return; // the sandbox is macOS only, and nothing unsandboxed runs
        }
        let (mut d, rx) = daemon("make");
        let make = || ChallengeOp::Make { topic: "stacks".into(), level: Level::Easy, lang: Lang::Python };
        assert!(op(&mut d, make()).notice.unwrap().contains("needs an assistant"));
        online(&mut d);
        assert!(op(&mut d, make()).making);
        assert!(d.focus.is_empty(), "writing a problem never takes over the answer area");
        let ask = |attempt| MakeAsk { topic: "stacks".into(), level: Level::Easy, lang: Lang::Python, attempt };
        // Its brute force disagrees: refused, asked once more, then given up.
        for attempt in [0, 1] {
            d.on_llm(d.epoch, LlmKind::MakeChallenge(ask(attempt)), Ok(written("print(max(a))")));
            next(&mut d, &rx, |m| matches!(m, Msg::Made { .. }));
            assert_eq!(d.challenge_view().making, attempt == 0);
        }
        assert!(d.challenge_view().notice.unwrap().contains("thrown away"));
        op(&mut d, make());
        d.on_llm(d.epoch, LlmKind::MakeChallenge(ask(0)), Ok(written("t = 0\nfor x in a: t += x\nprint(t)")));
        next(&mut d, &rx, |m| matches!(m, Msg::Made { .. }));
        let v = d.challenge_view();
        assert_eq!(v.ready.as_ref().map(|r| r.id.as_str()), Some("sum-of-steps"), "{:?}", v.notice);
        assert_eq!(v.id, "", "offered, never opened by itself");
        let v = op(&mut d, ChallengeOp::Open { id: "sum-of-steps".into(), lang: Lang::Python });
        assert!(v.made && v.topic == "stacks" && v.ready.is_none());
        fs::write(d.root.join("sum-of-steps/main.py"), "import sys\nprint(sum(int(x) for x in sys.stdin.read().split()))\n").unwrap();
        op(&mut d, ChallengeOp::Submit);
        next(&mut d, &rx, |m| matches!(m, Msg::Judged { .. }));
        assert!(d.challenge_view().solved);
    }

    #[test]
    fn the_assistant_sees_the_problem_and_the_code_but_no_hidden_case() {
        let (mut d, _rx) = daemon("ctx");
        op(&mut d, ChallengeOp::Open { id: "gift-card".into(), lang: Lang::Ts });
        let c = d.context()["challenge"].clone();
        assert!(c["code"].as_str().unwrap().contains("function solve") && c["approach"].is_null() && c["hint"].is_null());
        assert!(!c.to_string().contains("{seq") && d.challenge_rule().contains("never give code"));
        assert_eq!(d.challenge_topic().as_deref(), Some("hash-maps"));
    }
}
