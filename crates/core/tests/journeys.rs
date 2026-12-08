//! Protocol freeze (docs/UX-EPIC-PREP.md Phase 2): scripted journeys against the real daemon.
//!
//! After each step the UI connection is drained until quiet and every message is folded into a
//! settled state. The state is compared to `tests/golden/<journey>.txt`; the raw normalized
//! stream is written to `fixtures/journeys/<journey>.jsonl` for replay. Both are generated:
//! `UPDATE=1 cargo test -p symbiote-core --test journeys` rewrites them. Never edit by hand.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod support;
use support::*;

/// A step is settled once its `until` holds and no message arrived for this long.
const QUIET: Duration = Duration::from_millis(400);

enum Act {
    /// Connect is step 0: the hello replay.
    Hello,
    Send(&'static str),
    /// Answer the pending quiz with this authored index.
    Answer(usize),
    /// The learner writes a slice's authored solution into the project.
    Solve(&'static str),
    /// Take the fake LLM down (false) or bring it back (true).
    Llm(bool),
}

struct Step {
    name: &'static str,
    act: Act,
    /// Extra settle condition over the folded state and this step's messages.
    until: fn(&State, &[Value]) -> bool,
}

fn step(name: &'static str, act: Act, until: fn(&State, &[Value]) -> bool) -> Step {
    Step { name, act, until }
}

fn any(_: &State, _: &[Value]) -> bool {
    true
}

/// A probe finished: red or green, and the run step ticked.
fn probed(s: &State, _: &[Value]) -> bool {
    matches!(s.tasks["probe_status"].as_str(), Some("red" | "green")) && s.tasks["steps"][0]["done"] == true
}

/// The assistant answered in this step (busy went back to false).
fn answered(_: &State, m: &[Value]) -> bool {
    m.iter().any(|v| v["type"] == "set_focus" && v["busy"] == false && v["text"] != "")
}

fn red(slice: &'static str) -> impl Fn(&State) -> bool {
    move |s| s.tasks["slice_id"] == slice && s.tasks["probe_status"] == "red"
}

/// Everything the UI would hold after a step. Sections are whole last-received payloads, except
/// aids (keyed by id, arrival order, no cap: what the daemon pushed) and config (flags only).
#[derive(Default)]
struct State {
    mode: Value,
    focus: Value,
    tasks: Value,
    track_picker: Value,
    quiz: Value,
    quiz_result: Value,
    glossary: Value,
    aids: Vec<(String, Value)>,
    flags: Value,
    /// Any variant this file doesn't know yet: shows up in the golden instead of vanishing.
    other: Map<String, Value>,
}

impl State {
    fn fold(&mut self, v: &Value) {
        let mut body = v.clone();
        let ty = body.as_object_mut().unwrap().remove("type").unwrap();
        let ty = ty.as_str().unwrap();
        match ty {
            "mode" => self.mode = body,
            "set_focus" => self.focus = body,
            "set_tasks" => self.tasks = body,
            "track_picker" => self.track_picker = body,
            "push_quiz" => {
                // A new (or cleared) quiz drops the previous answer, as the app does.
                self.quiz = body["quiz"].clone();
                self.quiz_result = Value::Null;
            }
            "quiz_result" => self.quiz_result = body,
            "upsert_glossary" => self.glossary = body,
            "config_changed" => self.flags = body["config"]["flags"].clone(),
            "push_aid" => {
                let mut aid = body["aid"].clone();
                let id = aid.as_object_mut().unwrap().remove("id").unwrap().as_str().unwrap().to_string();
                match self.aids.iter_mut().find(|(k, _)| *k == id) {
                    Some(slot) => slot.1 = aid,
                    None => self.aids.push((id, aid)),
                }
            }
            _ => {
                self.other.insert(ty.to_string(), body);
            }
        }
    }

    /// Flattened `path = json` lines, sections in a fixed order.
    fn lines(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let order: Vec<Value> = self.aids.iter().map(|(k, _)| json!(k)).collect();
        let aids: Map<String, Value> = self.aids.iter().cloned().collect();
        let sections = [
            ("mode", &self.mode),
            ("focus", &self.focus),
            ("tasks", &self.tasks),
            ("track_picker", &self.track_picker),
            ("quiz", &self.quiz),
            ("quiz_result", &self.quiz_result),
            ("glossary", &self.glossary),
            ("aids.order", &Value::Array(order)),
            ("aids", &Value::Object(aids)),
            ("flags", &self.flags),
            ("other", &Value::Object(self.other.clone())),
        ];
        for (name, v) in sections {
            flatten(name, v, &mut out);
        }
        out
    }
}

fn flatten(path: &str, v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        // Sorted explicitly: a workspace build can turn on serde_json's `preserve_order`.
        Value::Object(m) if !m.is_empty() => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            keys.into_iter().for_each(|k| flatten(&format!("{path}.{k}"), &m[k], out))
        }
        Value::Array(a) if !a.is_empty() && a.iter().any(|x| x.is_object() || x.is_array()) => {
            a.iter().enumerate().for_each(|(i, v)| flatten(&format!("{path}[{i}]"), v, out))
        }
        _ => out.push((path.to_string(), v.to_string())),
    }
}

/// Everything nondeterministic on the wire, replaced in the raw line before parsing:
/// - the temp workspace root (and its /private alias on macOS) → `<root>`
/// - ISO-8601 timestamps and durations like `0.012s` / `35ms` (go test, probe timings) → `<t>`
/// - loopback ports (the fake LLM binds port 0) → `<port>`
///
/// Quiz ids (`<slice>:<kind>`) and aid ids are already deterministic and stay as sent. Message
/// order within a step does not matter for the golden: it compares only the folded state.
struct Norm {
    root: Vec<String>,
    ts: Regex,
    dur: Regex,
    port: Regex,
}

impl Norm {
    fn new(root: &Path) -> Self {
        let r = root.to_string_lossy().to_string();
        let canon = root.canonicalize().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| r.clone());
        let mut root = vec![canon, format!("/private{r}"), r];
        root.sort_by_key(|s| std::cmp::Reverse(s.len())); // longest first
        Norm {
            root,
            ts: Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:?\d{2})?").unwrap(),
            dur: Regex::new(r"\b\d+(\.\d+)?(ms|s)\b").unwrap(),
            port: Regex::new(r"(127\.0\.0\.1|localhost):\d+").unwrap(),
        }
    }

    fn apply(&self, line: &str) -> String {
        let mut s = line.to_string();
        for r in &self.root {
            s = s.replace(r.as_str(), "<root>");
        }
        let s = self.ts.replace_all(&s, "<t>");
        let s = self.dur.replace_all(&s, "<t>");
        self.port.replace_all(&s, "$1:<port>").into_owned()
    }
}

struct Run {
    golden: String,
    fixture: String,
}

fn run(tag: &str, llm: Option<Arc<AtomicBool>>, steps: &[Step]) -> Run {
    let root = workspace(tag);
    let url = llm.clone().map(fake_llm).unwrap_or_else(|| "http://127.0.0.1:9/v1".into());
    let _d = spawn(&root, &url);
    let norm = Norm::new(&root);
    let mut ui: Option<Ui> = None;
    let mut st = State::default();
    let mut prev: Vec<(String, String)> = Vec::new();
    let (mut golden, mut fixture) = (String::new(), String::new());
    let mut pending = String::new();

    for (i, s) in steps.iter().enumerate() {
        match &s.act {
            Act::Hello => ui = Some(Ui::connect(&root)),
            Act::Send(line) => ui.as_mut().unwrap().send(line),
            Act::Answer(choice) => {
                let id = st.quiz["id"].as_str().expect("no quiz to answer").to_string();
                ui.as_mut().unwrap().send(&format!(r#"{{"type":"quiz_answer","quiz_id":"{id}","choice":{choice}}}"#));
            }
            Act::Solve(slice) => {
                let sol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tracks/go/slices").join(slice).join("solution");
                copy_tree(&sol, &root);
            }
            Act::Llm(on) => llm.as_ref().expect("journey has no fake LLM").store(*on, Ordering::SeqCst),
        }
        let ui = ui.as_mut().unwrap();
        let (start, mut last) = (Instant::now(), Instant::now());
        let mut msgs = Vec::new();
        loop {
            // Keep a partial line across read timeouts; only a full line is a message.
            if ui.r.read_line(&mut pending).is_ok_and(|n| n > 0) && pending.ends_with('\n') {
                let raw = norm.apply(pending.trim_end());
                pending.clear();
                let v: Value = serde_json::from_str(&raw).unwrap();
                st.fold(&v);
                // The daemon's own bytes (normalized) with the step spliced in front: independent
                // of serde_json's map ordering.
                fixture.push_str(&format!("{{\"step\":{i},{}\n", &raw[1..]));
                msgs.push(v);
                last = Instant::now();
            }
            if (s.until)(&st, &msgs) && last.elapsed() >= QUIET {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(TOOLCHAIN_WAIT_S), "{tag} step {i} ({}) never settled; got {msgs:#?}", s.name);
        }

        let cur = st.lines();
        golden.push_str(&format!("## step {i}: {}\n", s.name));
        // Which messages arrived, as sorted counts: order within a step is not part of the contract.
        let mut kinds = std::collections::BTreeMap::new();
        msgs.iter().for_each(|m| *kinds.entry(m["type"].as_str().unwrap().to_string()).or_insert(0) += 1);
        let kinds: Vec<String> = kinds.iter().map(|(k, n)| format!("{k}×{n}")).collect();
        golden.push_str(&format!("  received: {}\n", if kinds.is_empty() { "nothing".into() } else { kinds.join(", ") }));
        let before: std::collections::HashMap<_, _> = prev.iter().cloned().collect();
        let after: std::collections::HashSet<_> = cur.iter().map(|(k, _)| k.clone()).collect();
        let mut changed = 0;
        for (k, v) in &cur {
            if before.get(k) != Some(v) {
                golden.push_str(&format!("  {k} = {v}\n"));
                changed += 1;
            }
        }
        for (k, _) in &prev {
            // A leaf that became an object (or back) is shown by the new lines alone.
            let reshaped = cur.iter().any(|(c, _)| nested(k, c) || nested(c, k));
            if !after.contains(k) && !reshaped {
                golden.push_str(&format!("  {k} = <removed>\n"));
                changed += 1;
            }
        }
        if changed == 0 {
            golden.push_str("  (no change)\n");
        }
        prev = cur;
    }
    Run { golden, fixture }
}

/// `child` is a path strictly inside `parent` (`tasks.goal` in `tasks`).
fn nested(child: &str, parent: &str) -> bool {
    child.strip_prefix(parent).is_some_and(|r| r.starts_with('.') || r.starts_with('['))
}

fn copy_tree(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&dst).unwrap();
            copy_tree(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

/// Compare to the committed golden; `UPDATE=1` rewrites golden and fixture instead.
fn check(journey: &str, r: Run) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let golden: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{journey}.txt"));
    let fixture = repo.join("fixtures/journeys").join(format!("{journey}.jsonl"));
    if std::env::var_os("UPDATE").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::create_dir_all(fixture.parent().unwrap()).unwrap();
        std::fs::write(&golden, &r.golden).unwrap();
        std::fs::write(&fixture, &r.fixture).unwrap();
        return;
    }
    let Ok(want) = std::fs::read_to_string(&golden) else {
        panic!("missing golden {}: record it with `UPDATE=1 cargo test -p symbiote-core --test journeys` and review the diff", golden.display());
    };
    if want == r.golden {
        return;
    }
    let (w, g): (Vec<&str>, Vec<&str>) = (want.lines().collect(), r.golden.lines().collect());
    let first = w.iter().zip(&g).position(|(a, b)| a != b).unwrap_or(w.len().min(g.len()));
    let from = first.saturating_sub(3);
    let mut d = format!("--- {} (committed)\n+++ generated\n@@ line {} @@\n", golden.display(), first + 1);
    for l in &w[from..first] {
        d.push_str(&format!(" {l}\n"));
    }
    // The hunk runs until the two line up again at the same offset (in-place edits), at most 12.
    let n = (1..12).find(|&k| w.get(first + k).is_some_and(|a| g.get(first + k) == Some(a))).unwrap_or(12);
    for l in w.iter().skip(first).take(n) {
        d.push_str(&format!("-{l}\n"));
    }
    for l in g.iter().skip(first).take(n) {
        d.push_str(&format!("+{l}\n"));
    }
    panic!("journey {journey} drifted from its golden protocol transcript.\n{d}\nIf the change is intended: UPDATE=1 cargo test -p symbiote-core --test journeys, and review the diff.");
}

/// Tier 0: no assistant. Picker → slice 00 red → probe → solve → green + drill → answer → advance.
#[test]
fn go_tier0() {
    if !toolchain("go") {
        return;
    }
    let steps = [
        step("connect", Act::Hello, |s, _| !s.track_picker.is_null() && !s.mode.is_null()),
        step("start_track go", Act::Send(r#"{"type":"start_track","track":"go"}"#), |s, _| red("00-anchor")(s)),
        step("run_probe", Act::Send(r#"{"type":"run_probe"}"#), probed),
        // The app's Show hint button: at Tier 0 the daemon ignores every other input, but /hint
        // reveals the authored hint at once (no assistant, no ladder).
        step("input /hint", Act::Send(r#"{"type":"input","text":"/hint"}"#), |s, _| !s.tasks["hint"].is_null()),
        step("solve 00-anchor", Act::Solve("00-anchor"), any),
        step("run_probe", Act::Send(r#"{"type":"run_probe"}"#), |s, _| s.tasks["probe_status"] == "green" && !s.quiz.is_null()),
        step("quiz_answer 0", Act::Answer(0), |s, _| !s.quiz_result.is_null()),
        step("advance", Act::Send(r#"{"type":"advance"}"#), |s, _| red("01-bounded-enqueue")(s)),
    ];
    check("go_tier0", run("j-t0", None, &steps));
}

/// Tier 1 with the fake LLM: kickoff, a question, the hint ladder, map, practice, green review.
#[test]
fn go_tier1() {
    if !toolchain("go") {
        return;
    }
    let steps = [
        step("connect", Act::Hello, |s, _| s.mode["offline"] == false && !s.track_picker.is_null()),
        step("start_track go", Act::Send(r#"{"type":"start_track","track":"go"}"#), |s, m| red("00-anchor")(s) && answered(s, m)),
        step("input question", Act::Send(r#"{"type":"input","text":"why is the probe red?"}"#), answered),
        step("input /hint (assistant nudge only)", Act::Send(r#"{"type":"input","text":"/hint"}"#), answered),
        step("input /hint (authored hint)", Act::Send(r#"{"type":"input","text":"/hint"}"#), answered),
        step("show_map", Act::Send(r#"{"type":"show_map"}"#), |s, _| ["map", "map-notes"].iter().all(|id| s.aids.iter().any(|(k, _)| k == id))),
        step("practice", Act::Send(r#"{"type":"practice","topic":null}"#), |s, _| s.aids.iter().any(|(k, _)| k == "practice")),
        step("solve 00-anchor", Act::Solve("00-anchor"), any),
        step("run_probe", Act::Send(r#"{"type":"run_probe"}"#), |s, m| s.tasks["probe_status"] == "green" && !s.quiz.is_null() && answered(s, m)),
        step("quiz_answer 0", Act::Answer(0), |s, _| !s.quiz_result.is_null()),
        step("advance", Act::Send(r#"{"type":"advance"}"#), |s, m| red("01-bounded-enqueue")(s) && answered(s, m)),
    ];
    check("go_tier1", run("j-t1", Some(Arc::new(AtomicBool::new(true))), &steps));
}

/// Heavy tier (SYMBIOTE_HEAVY=1 … -- --ignored): the LLM dies mid-session, Tier 0 takes over,
/// and the session returns to Tier 1 when it comes back (waits on the health-check tick).
#[test]
#[ignore]
fn go_tier1_offline() {
    if std::env::var_os("SYMBIOTE_HEAVY").is_none() || !toolchain("go") {
        eprintln!("SKIPPED: heavy tier, set SYMBIOTE_HEAVY=1");
        return;
    }
    let steps = [
        step("connect", Act::Hello, |s, _| s.mode["offline"] == false && !s.track_picker.is_null()),
        step("start_track go", Act::Send(r#"{"type":"start_track","track":"go"}"#), |s, m| red("00-anchor")(s) && answered(s, m)),
        step("llm down", Act::Llm(false), any),
        step("input question (first failure)", Act::Send(r#"{"type":"input","text":"why is it red?"}"#), answered),
        step("input question (fallback)", Act::Send(r#"{"type":"input","text":"still red?"}"#), |s, _| s.mode["offline"] == true),
        step("llm up", Act::Llm(true), |s, _| s.mode["offline"] == false),
        step("input question (back)", Act::Send(r#"{"type":"input","text":"back?"}"#), answered),
    ];
    check("go_tier1_offline", run("j-t1off", Some(Arc::new(AtomicBool::new(true))), &steps));
}
