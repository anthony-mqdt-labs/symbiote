//! Interview challenges: small stdin/stdout problems, solved in any of four languages.
//! Design: docs/superpowers/specs/2026-12-21-challenges-design.md.
//!
//! ```text
//! challenges/<topic>/topic.toml, study.md
//! challenges/<topic>/<id>/problem.toml      text, samples, hidden cases
//! challenges/<topic>/<id>/solution.go       and brute.go, wrong-*.go: what `prove` runs
//! ```
//!
//! Problems the assistant wrote have the same shape under `<work folder>/.symbiote/made/`.

use crate::model::{ChallengeSample, Evidence};
use crate::util::{log, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The work folder's name under the home. `home::new_course` never hands it out.
pub const FOLDER: &str = "challenges";
const BUILD_TIMEOUT: Duration = Duration::from_secs(60);
/// More output than this is not an answer; reading stops so a print loop can't fill memory.
const MAX_OUTPUT: u64 = 1 << 20;
/// How long output may take to arrive once the program has ended.
const DRAIN_GRACE: Duration = Duration::from_secs(1);
/// An expanded input can't be larger than this.
const MAX_INPUT: usize = 8 << 20;
pub const TEST_MINUTES: i64 = 45;

// ── languages ──────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Go,
    Rust,
    Ts,
    Python,
}

pub const LANGS: [Lang; 4] = [Lang::Go, Lang::Rust, Lang::Ts, Lang::Python];

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Lang::Go => "Go",
            Lang::Rust => "Rust",
            Lang::Ts => "TypeScript",
            Lang::Python => "Python",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Lang::Go => "go",
            Lang::Rust => "rs",
            Lang::Ts => "ts",
            Lang::Python => "py",
        }
    }

    pub fn file(self) -> String {
        format!("main.{}", self.ext())
    }

    /// Run inside a private folder holding only the source and `target/` (the one place in it the
    /// sandbox lets a build write).
    fn build_cmd(self) -> Option<&'static str> {
        match self {
            Lang::Go => Some("go build -o target/main main.go"),
            Lang::Rust => Some("rustc --edition 2021 -O -o target/main main.rs"),
            Lang::Ts | Lang::Python => None,
        }
    }

    fn run_cmd(self) -> &'static str {
        match self {
            Lang::Go | Lang::Rust => "exec ./target/main",
            // Without --no-install Bun downloads whatever a script imports from npm.
            Lang::Ts => "exec bun run --no-install main.ts",
            Lang::Python => "exec python3 -I main.py",
        }
    }

    /// Interpreters get twice the time.
    fn limit(self, ms: u64) -> Duration {
        Duration::from_millis(if matches!(self, Lang::Ts | Lang::Python) { ms * 2 } else { ms })
    }

    /// Reads the input and compiles as it is; what is left is the problem.
    fn starter(self, title: &str) -> String {
        // The assistant may have written the title, and this file runs outside the sandbox: a line
        // break of any kind would end the comment and make the rest code.
        let title: String = title.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
        match self {
            Lang::Go => format!("package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n\t\"os\"\n\t\"strings\"\n)\n\n// {title}\nfunc solve(lines []string) string {{\n\t// TODO: lines holds the input, one entry per line. Return the answer.\n\treturn \"\"\n}}\n\nfunc main() {{\n\tdata, _ := io.ReadAll(os.Stdin)\n\tfmt.Println(solve(strings.Split(strings.TrimRight(string(data), \"\\n\"), \"\\n\")))\n}}\n"),
            Lang::Rust => format!("use std::io::Read;\n\n// {title}\nfn solve(lines: &[&str]) -> String {{\n    // TODO: lines holds the input, one entry per line. Return the answer.\n    let _ = lines;\n    String::new()\n}}\n\nfn main() {{\n    let mut input = String::new();\n    std::io::stdin().read_to_string(&mut input).unwrap();\n    println!(\"{{}}\", solve(&input.lines().collect::<Vec<_>>()));\n}}\n"),
            Lang::Ts => format!("// {title}\nfunction solve(lines: string[]): string | number {{\n  // TODO: lines holds the input, one entry per line. Return the answer.\n  return \"\";\n}}\n\nconst input = await Bun.stdin.text();\nconsole.log(solve(input.trimEnd().split(\"\\n\")));\n"),
            Lang::Python => format!("import sys\n\n\n# {title}\ndef solve(lines):\n    # TODO: lines holds the input, one entry per line. Return the answer.\n    return \"\"\n\n\nprint(solve(sys.stdin.read().splitlines()))\n"),
        }
    }
}

// ── the library ────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Easy,
    Medium,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Easy => "Easy",
            Level::Medium => "Medium",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Case {
    /// May hold macros (`expand`).
    pub input: String,
    /// Empty only before `prove(.., fill)` has run.
    #[serde(default)]
    pub output: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    pub title: String,
    pub level: Level,
    /// Markdown, short: what to work out.
    pub statement: String,
    /// What each input line holds, and the limits.
    pub input: String,
    pub output: String,
    pub hint: String,
    /// Markdown: the idea, its cost, the trap.
    pub approach: String,
    #[serde(default = "default_limit")]
    pub limit_ms: u64,
    pub sample: Vec<Case>,
    pub case: Vec<Case>,
}

fn default_limit() -> u64 {
    2000
}

#[derive(Deserialize)]
struct TopicDef {
    title: String,
    order: u32,
    /// Lesson concepts (slice.toml) this topic goes with.
    #[serde(default)]
    concepts: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub dir: PathBuf,
    /// The assistant wrote it.
    pub made: bool,
    pub problem: Problem,
}

#[derive(Clone, Debug)]
pub struct Topic {
    pub id: String,
    pub title: String,
    pub study: String,
    pub concepts: Vec<String>,
    pub problems: Vec<Entry>,
}

/// `$SYMBIOTE_CHALLENGES`, else the bundle's, else the repo's `challenges/`.
pub fn library_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SYMBIOTE_CHALLENGES") {
        return PathBuf::from(d);
    }
    crate::util::running_bundle_resources()
        .map(|r| r.join("challenges"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../challenges")))
}

fn made_dir(root: &Path) -> PathBuf {
    root.join(".symbiote/made")
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn entries(dir: &Path, made: bool) -> Vec<Entry> {
    let read = |d: PathBuf| match read_toml::<Problem>(&d.join("problem.toml")) {
        Ok(problem) => Some(Entry { id: name(&d), made, problem, dir: d }),
        Err(e) => {
            log("warn", "challenge_skipped", json!({"error_type": "parse", "message": e}));
            None
        }
    };
    subdirs(dir).into_iter().filter_map(read).collect()
}

/// Every topic in order, each with its bundled problems (easy first), then those the assistant
/// wrote in the work folder `root`.
pub fn library(root: Option<&Path>) -> Vec<Topic> {
    let mut out: Vec<(u32, Topic)> = vec![];
    for d in subdirs(&library_dir()) {
        let def: TopicDef = match read_toml(&d.join("topic.toml")) {
            Ok(t) => t,
            Err(e) => {
                log("warn", "challenge_topic_skipped", json!({"error_type": "parse", "message": e}));
                continue;
            }
        };
        let id = name(&d);
        let mut problems = entries(&d, false);
        problems.sort_by_key(|p| (p.problem.level != Level::Easy, p.id.clone()));
        problems.extend(root.iter().flat_map(|r| entries(&made_dir(r).join(&id), true)));
        out.push((def.order, Topic { id, title: def.title, study: fs::read_to_string(d.join("study.md")).unwrap_or_default(), concepts: def.concepts, problems }));
    }
    out.sort_by_key(|(o, _)| *o);
    out.into_iter().map(|(_, t)| t).collect()
}

pub fn find<'a>(lib: &'a [Topic], id: &str) -> Option<(&'a Topic, &'a Entry)> {
    lib.iter().find_map(|t| t.problems.iter().find(|p| p.id == id).map(|p| (t, p)))
}

/// The topic that goes with a finished lesson, as (id, title).
pub fn related(concepts: &[String]) -> Option<(String, String)> {
    library(None).into_iter().find(|t| t.concepts.iter().any(|c| concepts.contains(c))).map(|t| (t.id, t.title))
}

/// Is `root` the challenges folder of a home?
pub fn is_work_folder(root: &Path) -> bool {
    name(root) == FOLDER && root.parent().is_some_and(crate::home::is_home) && crate::home::course(root).is_none()
}

// ── the learner's record (`<work folder>/.symbiote/challenges.json`) ───────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Current {
    pub id: String,
    pub lang: Lang,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Test {
    pub ids: Vec<String>,
    pub started_ms: i64,
    pub ends_ms: i64,
    #[serde(default)]
    pub passed: BTreeSet<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Record {
    pub current: Option<Current>,
    /// Problem id → was the approach open when it was first solved?
    pub solved: BTreeMap<String, bool>,
    /// Failed submissions.
    pub tries: BTreeMap<String, u32>,
    /// `<id>:hint`, `<id>:approach`.
    pub revealed: BTreeSet<String>,
    pub test: Option<Test>,
}

fn record_path(root: &Path) -> PathBuf {
    root.join(".symbiote/challenges.json")
}

impl Record {
    pub fn load(root: &Path) -> Self {
        fs::read_to_string(record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(&record_path(root), &serde_json::to_vec_pretty(self)?)
    }

    /// An easy and a medium problem from different topics, unsolved ones first.
    pub fn pick_test(&self, lib: &[Topic], seed: i64) -> Vec<String> {
        let pick = |level: Level, not: Option<&str>| {
            let mut v: Vec<(&str, &str)> = lib.iter().filter(|t| Some(t.id.as_str()) != not).flat_map(|t| t.problems.iter().filter(|p| p.problem.level == level).map(|p| (t.id.as_str(), p.id.as_str()))).collect();
            if v.iter().any(|(_, p)| !self.solved.contains_key(*p)) {
                v.retain(|(_, p)| !self.solved.contains_key(*p));
            }
            (!v.is_empty()).then(|| v[seed.unsigned_abs() as usize % v.len()])
        };
        let first = pick(Level::Easy, None);
        let second = pick(Level::Medium, first.map(|(t, _)| t));
        first.into_iter().chain(second).map(|(_, p)| p.to_string()).collect()
    }
}

/// Topics whose review is due, from the work folder's evidence.
pub fn due_topics(root: &Path) -> Vec<String> {
    let text = fs::read_to_string(root.join(".symbiote/events.jsonl")).unwrap_or_default();
    let events: Vec<Evidence> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let due = |e: &Evidence| e.due_at.as_deref().and_then(crate::util::parse_iso).is_some_and(|t| t <= now_ms());
    crate::srs::latest_by_concept(&events).into_iter().filter(|(_, e)| due(e)).map(|(c, _)| c).collect()
}

pub fn work_file(root: &Path, id: &str, lang: Lang) -> PathBuf {
    root.join(id).join(lang.file())
}

/// Writes the starter unless the learner already has a file there.
pub fn start(root: &Path, e: &Entry, lang: Lang) -> Result<PathBuf, String> {
    let f = work_file(root, &e.id, lang);
    if !f.exists() {
        fs::create_dir_all(root.join(&e.id)).and_then(|_| fs::write(&f, lang.starter(&e.problem.title))).map_err(|x| format!("{}: {x}", f.display()))?;
    }
    Ok(f)
}

// ── inputs ─────────────────────────────────────────────────────────────────

/// Replaces macros in a case's input, so that a large one stays a line of text:
/// `{ints n lo hi seed}` random integers, `{seq n start step}`, `{rep n text}` the text n times,
/// `{parents n seed}` a random tree (each node's parent comes before it, the first is -1).
/// All are space-separated, except `rep`, which adds nothing. Anything else in braces is kept.
pub fn expand(input: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = input;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find('}');
        match end.and_then(|e| generate(&rest[1..e]).map(|g| (e, g))) {
            Some((e, g)) => {
                out.push_str(&g?);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
        if out.len() > MAX_INPUT {
            return Err("a case's input is too large".into());
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// `None`: not a macro.
fn generate(body: &str) -> Option<Result<String, String>> {
    let (kind, args) = body.split_once(' ')?;
    if !matches!(kind, "ints" | "seq" | "rep" | "parents") {
        return None;
    }
    let (n, tail) = args.split_once(' ')?;
    let bad = || Some(Err(format!("bad macro {{{body}}}")));
    let Some(n) = n.parse::<usize>().ok().filter(|n| *n <= 1_000_000) else { return bad() };
    if kind == "rep" {
        return Some(if n * tail.len() <= MAX_INPUT { Ok(tail.repeat(n)) } else { Err("a case's input is too large".into()) });
    }
    let nums: Vec<i64> = tail.split(' ').filter_map(|x| x.parse().ok()).collect();
    let mut s = nums.last().map_or(1, |x| (*x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut below = |m: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % m.max(1)
    };
    let list: Vec<String> = match (kind, nums.as_slice()) {
        ("ints", [lo, hi, _]) if lo <= hi && hi.checked_sub(*lo).is_some_and(|d| d < i64::MAX) => (0..n).map(|_| (lo + below((hi - lo) as u64 + 1) as i64).to_string()).collect(),
        ("seq", [start, step]) => (0..n as i64).map(|i| start.wrapping_add(step.wrapping_mul(i)).to_string()).collect(),
        ("parents", [_]) => (0..n).map(|i| if i == 0 { "-1".into() } else { below(i as u64).to_string() }).collect(),
        _ => return bad(),
    };
    Some(Ok(list.join(" ")))
}

// ── running ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Printed(String),
    TooSlow,
    Crashed(String),
}

/// A program ready to run: a private folder, removed on drop.
pub struct Program {
    dir: PathBuf,
    lang: Lang,
    sandboxed: bool,
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Program {
    /// `sandboxed`: the source is not the learner's own.
    pub fn build(lang: Lang, source: &str, sandboxed: bool) -> Result<Self, String> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("symbiote-challenge-{}-{}-{n}", std::process::id(), now_ms()));
        let p = Program { dir, lang, sandboxed };
        fs::create_dir_all(p.dir.join("target")).and_then(|_| fs::write(p.dir.join(lang.file()), source)).map_err(|e| e.to_string())?;
        if let Some(cmd) = lang.build_cmd() {
            match p.exec(cmd, String::new(), BUILD_TIMEOUT) {
                Outcome::Printed(_) => {}
                Outcome::TooSlow => return Err("the build took too long".into()),
                Outcome::Crashed(e) => return Err(e),
            }
        }
        Ok(p)
    }

    pub fn run(&self, input: String, limit_ms: u64) -> Outcome {
        self.exec(self.lang.run_cmd(), input, self.lang.limit(limit_ms))
    }

    fn exec(&self, cmd: &str, input: String, timeout: Duration) -> Outcome {
        let path = crate::verify::augmented_path();
        // Kept until the process is done: dropping it removes the sandbox's temp dir.
        let mut sandbox = None;
        let mut c = if self.sandboxed {
            match crate::sandbox::shell(cmd, &self.dir, &path) {
                Ok(mut s) => {
                    let c = std::mem::replace(&mut s.command, Command::new("true"));
                    sandbox = Some(s);
                    c
                }
                Err(e) => return Outcome::Crashed(format!("the sandbox is unavailable, so this was not run: {e}")),
            }
        } else {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", cmd]).current_dir(&self.dir).env("PATH", path);
            c
        };
        let start = Instant::now();
        let mut child = match c.env("NO_COLOR", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0).spawn() {
            Ok(c) => c,
            Err(e) => return Outcome::Crashed(format!("could not start: {e}")),
        };
        if let Some(mut w) = child.stdin.take() {
            // A program may stop reading early: a closed pipe is not our error.
            std::thread::spawn(move || w.write_all(input.as_bytes()));
        }
        // Past the cap the pipe closes, and a runaway printer dies on its next write.
        fn drain(r: Option<impl Read + Send + 'static>) -> std::sync::mpsc::Receiver<(String, bool)> {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut buf = vec![];
                if let Some(r) = r {
                    let _ = r.take(MAX_OUTPUT + 1).read_to_end(&mut buf);
                }
                let _ = tx.send((String::from_utf8_lossy(&buf).into_owned(), buf.len() as u64 > MAX_OUTPUT));
            });
            rx
        }
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let kill = |pid: u32| {
            // SAFETY: a negative pid is the process group made by process_group(0).
            unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
        };
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(2)),
                _ => {
                    kill(child.id());
                    let _ = child.wait();
                    break None;
                }
            }
        };
        // Anything it left running would hold the pipes open.
        kill(child.id());
        // A child that moved to its own session survives that and keeps the pipes open: don't wait.
        let (out, err) = (out.recv_timeout(DRAIN_GRACE), err.recv_timeout(DRAIN_GRACE));
        drop(sandbox);
        let (Ok((out, flooded)), Ok((err, _))) = (out, err) else {
            return if status.is_none() { Outcome::TooSlow } else { Outcome::Crashed("it left another program still running".into()) };
        };
        match status {
            _ if flooded => Outcome::Crashed("printed more than 1 MB".into()),
            None => Outcome::TooSlow,
            Some(s) if s.success() => Outcome::Printed(out),
            Some(s) if s.code() == Some(127) => Outcome::Crashed(format!("{} is not installed, or not on the PATH", self.lang.label())),
            Some(s) => {
                let why = if err.trim().is_empty() { format!("it stopped with {s}") } else { err.trim().replace(&*self.dir.to_string_lossy(), ".") };
                Outcome::Crashed(why)
            }
        }
    }
}

/// Trailing spaces and blank lines at the end never matter.
pub fn same(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim_end().lines().map(|l| l.trim_end().to_string()).collect::<Vec<_>>();
    norm(a) == norm(b)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub submitted: bool,
    pub passed: usize,
    pub total: usize,
    /// The first failure, or why it did not build.
    pub fail: Option<Fail>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Build(String),
    Case { input: String, want: String, got: Outcome },
}

/// The learner's program on the samples, or (`submit`) on the samples and every hidden case.
/// Stops at the first case that is too slow: the rest would be too.
pub fn judge(p: &Problem, lang: Lang, source: &str, submit: bool) -> Report {
    let cases: Vec<&Case> = p.sample.iter().chain(p.case.iter().filter(|_| submit)).collect();
    let mut r = Report { submitted: submit, passed: 0, total: cases.len(), fail: None };
    let prog = match Program::build(lang, source, false) {
        Ok(p) => p,
        Err(e) => {
            r.fail = Some(Fail::Build(e));
            return r;
        }
    };
    for c in cases {
        let input = expand(&c.input).unwrap_or_else(|_| c.input.clone());
        let got = prog.run(input.clone(), p.limit_ms);
        if matches!(&got, Outcome::Printed(o) if same(o, &c.output)) {
            r.passed += 1;
            continue;
        }
        let slow = got == Outcome::TooSlow;
        if r.fail.is_none() || slow {
            r.fail = Some(Fail::Case { input, want: c.output.clone(), got });
        }
        if slow {
            break;
        }
    }
    r
}

// ── the check ──────────────────────────────────────────────────────────────

/// The author's programs. Only `prove` runs them.
pub struct Proof {
    pub lang: Lang,
    pub solution: String,
    pub brute: Option<String>,
    /// (the mistake, its program)
    pub wrong: Vec<(String, String)>,
}

/// A problem is usable only if its solution gives every expected output, a brute force agrees
/// wherever it finishes in time, and every tempting mistake fails a hidden case. `fill`: take
/// missing outputs of hidden cases from the solution first. Returns how many cases are too much for
/// the brute force.
pub fn prove(p: &mut Problem, proof: &Proof, fill: bool, sandboxed: bool) -> Result<usize, String> {
    if p.sample.is_empty() || p.case.len() < 4 {
        return Err("needs at least 1 sample and 4 hidden cases".into());
    }
    if proof.wrong.is_empty() {
        return Err("needs at least 1 wrong program".into());
    }
    let build = |what: &str, src: &str| Program::build(proof.lang, src, sandboxed).map_err(|e| format!("{what} does not build: {}", clip(&e)));
    let samples = p.sample.len();
    let mut inputs = vec![];
    for c in p.sample.iter().chain(&p.case) {
        inputs.push(expand(&c.input)?);
    }
    let solution = build("solution", &proof.solution)?;
    for (i, c) in p.sample.iter_mut().chain(&mut p.case).enumerate() {
        match solution.run(inputs[i].clone(), p.limit_ms) {
            Outcome::Printed(o) if fill && i >= samples && c.output.is_empty() => c.output = o.trim_end().to_string(),
            Outcome::Printed(o) if same(&o, &c.output) => {}
            Outcome::Printed(o) => return Err(format!("{}: expected {:?}, but the solution prints {:?}", label(i, samples), clip(&c.output), clip(o.trim_end()))),
            Outcome::TooSlow => return Err(format!("{}: the solution is too slow", label(i, samples))),
            Outcome::Crashed(e) => return Err(format!("{}: the solution crashed: {}", label(i, samples), clip(&e))),
        }
        if c.output.trim().is_empty() {
            return Err(format!("{}: the answer is empty", label(i, samples)));
        }
    }
    let wants: Vec<&str> = p.sample.iter().chain(&p.case).map(|c| c.output.as_str()).collect();
    let mut slow = 0;
    if let Some(src) = &proof.brute {
        let brute = build("brute force", src)?;
        let mut finished = 0;
        for (i, want) in wants.iter().enumerate() {
            match brute.run(inputs[i].clone(), p.limit_ms) {
                Outcome::Printed(o) if same(&o, want) => finished += 1,
                Outcome::Printed(o) => return Err(format!("{}: the solution prints {:?}, but the brute force prints {:?}", label(i, samples), clip(want), clip(o.trim_end()))),
                Outcome::TooSlow => slow += 1,
                Outcome::Crashed(e) => return Err(format!("{}: the brute force crashed: {}", label(i, samples), clip(&e))),
            }
        }
        if finished < samples + 3 {
            return Err("the brute force finishes too few cases to check the solution".into());
        }
    }
    for (why, src) in &proof.wrong {
        let prog = build(&format!("wrong program ({why})"), src)?;
        let caught = (samples..wants.len()).any(|i| !matches!(prog.run(inputs[i].clone(), p.limit_ms), Outcome::Printed(o) if same(&o, wants[i])));
        if !caught {
            return Err(format!("no hidden case catches this mistake: {why}"));
        }
    }
    Ok(slow)
}

fn label(i: usize, samples: usize) -> String {
    if i < samples { format!("sample {}", i + 1) } else { format!("case {}", i - samples + 1) }
}

pub fn clip(s: &str) -> String {
    let t: String = s.chars().take(300).collect();
    if t.len() < s.len() { format!("{t}…") } else { t }
}

/// The programs beside a bundled problem. The mistake is the wrong program's first comment.
pub fn read_proof(dir: &Path) -> Result<Proof, String> {
    let read = |n: &str| fs::read_to_string(dir.join(n)).map_err(|e| format!("{n}: {e}"));
    let mut files: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    files.sort();
    let mut wrong = vec![];
    for f in files.iter().filter(|f| f.starts_with("wrong-")) {
        let src = read(f)?;
        wrong.push((src.lines().next().unwrap_or(f).trim_start_matches("// ").to_string(), src));
    }
    Ok(Proof { lang: Lang::Go, solution: read("solution.go")?, brute: read("brute.go").ok(), wrong })
}

/// `symbiote verify-challenges [id] [--fill]`: the check for every bundled problem, one thread per
/// topic. Returns the number of failures; checking nothing is one.
pub fn verify_library(only: Option<&str>, fill: bool) -> usize {
    let check = |e: &mut Entry| -> Result<String, String> {
        let proof = read_proof(&e.dir)?;
        let slow = prove(&mut e.problem, &proof, fill, false)?;
        if fill {
            fs::write(e.dir.join("problem.toml"), crate::track::to_toml(&e.problem)?).map_err(|x| x.to_string())?;
        }
        Ok(format!("{} cases ({slow} too much for the brute force), {} mistakes caught", e.problem.case.len(), proof.wrong.len()))
    };
    let run = |t: Topic| {
        let mut ok = vec![];
        for mut e in t.problems.into_iter().filter(|e| only.is_none_or(|o| o == e.id)) {
            let r = check(&mut e);
            println!("{} {:<20} {}", if r.is_ok() { "✓" } else { "✗" }, e.id, r.as_ref().unwrap_or_else(|e| e));
            ok.push(r.is_ok());
        }
        ok
    };
    let results: Vec<bool> = std::thread::scope(|s| {
        let threads: Vec<_> = library(None).into_iter().map(|t| s.spawn(|| run(t))).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_else(|_| vec![false])).collect()
    });
    if results.is_empty() { 1 } else { results.iter().filter(|ok| !**ok).count() }
}

// ── problems the assistant writes ──────────────────────────────────────────

pub fn make_prompt(topic: &str, level: Level, lang: Lang, have: &[String], error: Option<&str>) -> String {
    format!(
        "Interview Problem Writer. Write one original {level} problem on the topic \"{topic}\", with a small everyday software story. It must not be a known site's problem reworded, and must differ from these: {have}.\n\
The program reads all input from stdin and prints the answer to stdout. One answer only: say how ties are broken.\n\
Reply with ONLY one JSON object:\n\
{{\"title\":\"2-4 words\",\"statement\":\"at most 60 words\",\"input\":\"what each line holds, with limits\",\"output\":\"what to print\",\"hint\":\"one sentence, not the solution\",\"approach\":\"at most 80 words: the idea, its cost, the usual mistake\",\"samples\":[{{\"input\":\"…\",\"output\":\"…\"}}],\"cases\":[\"input\",\"input\"],\"solution\":\"complete program\",\"brute\":\"complete program: the simplest correct way, using a different idea\",\"wrong\":[{{\"why\":\"the mistake in one line\",\"code\":\"complete program with that mistake\"}}]}}\n\
Rules: 1-2 samples; 6-10 cases, inputs only (the outputs are computed from your solution), covering the smallest input, ties and the edges; 1-2 wrong programs that a person might really write, each failing at least one case. \
For a large case use a macro inside the input: {{ints n lo hi seed}} random integers, {{seq n start step}}, {{rep n text}}, {{parents n seed}} a random tree. \
All programs in {lang}, standard library only, no network, no files; each case must finish in 2 seconds. Everything is run and checked before the learner sees it.{retry}",
        level = level.label().to_lowercase(),
        have = have.join(", "),
        lang = lang.label(),
        retry = error.map(|e| format!("\nYour previous attempt was rejected: {e}")).unwrap_or_default(),
    )
}

/// Checks a problem the assistant wrote, in the sandbox, and stores it. Returns (id, title).
pub fn make(root: &Path, topic: &str, level: Level, lang: Lang, text: &str) -> Result<(String, String), String> {
    let v = crate::llm::extract_json(text).ok_or("the reply holds no JSON object")?;
    let s = |v: &Value, k: &str, max: usize| match v[k].as_str().map(str::trim) {
        Some(t) if !t.is_empty() && t.len() <= max => Ok(t.to_string()),
        _ => Err(format!("{k}: needs text, at most {max} bytes")),
    };
    let list = |k: &str, max: usize| v[k].as_array().filter(|a| !a.is_empty() && a.len() <= max).ok_or(format!("{k}: needs 1 to {max} entries"));
    let mut sample = vec![];
    for c in list("samples", 3)? {
        sample.push(Case { input: s(c, "input", 500)?, output: s(c, "output", 500)?, note: None });
    }
    let mut case = vec![];
    for c in list("cases", 20)? {
        case.push(Case { input: c.as_str().filter(|c| c.len() <= 4000).ok_or("cases: each is a string, at most 4000 bytes")?.to_string(), output: String::new(), note: None });
    }
    let mut wrong = vec![];
    for w in list("wrong", 3)? {
        wrong.push((s(w, "why", 200)?, s(w, "code", 20_000)?));
    }
    let title = s(&v, "title", 60)?.replace('\n', " ");
    let mut p = Problem { title: title.clone(), level, statement: s(&v, "statement", 1200)?, input: s(&v, "input", 600)?, output: s(&v, "output", 400)?, hint: s(&v, "hint", 400)?, approach: s(&v, "approach", 1200)?, limit_ms: default_limit(), sample, case };
    let proof = Proof { lang, solution: s(&v, "solution", 20_000)?, brute: Some(s(&v, "brute", 20_000)?), wrong };
    prove(&mut p, &proof, true, true)?;
    let lib = library(Some(root));
    if !lib.iter().any(|t| t.id == topic) {
        return Err(format!("no topic {topic:?}"));
    }
    let base = crate::home::folder_name(&title);
    let id = (1..).map(|i| if i == 1 { base.clone() } else { format!("{base}-{i}") }).find(|id| find(&lib, id).is_none() && !root.join(id).exists()).unwrap_or(base);
    let dir = made_dir(root).join(topic).join(&id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("problem.toml"), crate::track::to_toml(&p)?).map_err(|e| e.to_string())?;
    Ok((id, title))
}

pub fn samples(p: &Problem) -> Vec<ChallengeSample> {
    p.sample.iter().map(|c| ChallengeSample { input: c.input.clone(), output: c.output.clone(), note: c.note.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macros_expand_the_same_way_every_time_and_leave_other_braces() {
        assert_eq!(expand("3\n{seq 3 5 -2}\n{rep 3 (}{rep 2 ab}").unwrap(), "3\n5 3 1\n(((abab");
        assert_eq!(expand("{} {[()]} {x y}").unwrap(), "{} {[()]} {x y}");
        let a = expand("{ints 500 -3 3 7}").unwrap();
        assert_eq!(a, expand("{ints 500 -3 3 7}").unwrap());
        assert_ne!(a, expand("{ints 500 -3 3 8}").unwrap());
        let v: Vec<i64> = a.split(' ').map(|x| x.parse().unwrap()).collect();
        assert!(v.len() == 500 && (-3..=3).all(|x| v.contains(&x)) && v.iter().all(|x| (-3..=3).contains(x)));
        let t: Vec<i64> = expand("{parents 50 1}").unwrap().split(' ').map(|x| x.parse().unwrap()).collect();
        assert!(t[0] == -1 && t.iter().enumerate().skip(1).all(|(i, p)| (0..i as i64).contains(p)));
        for bad in ["{ints 5 9 1 1}", "{ints x 1 2 3}", "{seq 99999999 1 1}", "{rep 1000000 aaaaaaaaaaaaaaaaaaaa}"] {
            assert!(expand(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_trailing_space_is_forgiven() {
        assert!(same("1 2 \n3\n\n", "1 2\n3"));
        assert!(!same("1  2", "1 2") && !same("\n1", "1") && !same("", "0"));
    }

    /// The bundled library parses, ids are unique across topics (they name work folders), and every
    /// lesson concept a topic claims exists.
    #[test]
    fn the_library_is_well_formed() {
        let lib = library(None);
        let on_disk: usize = subdirs(&library_dir()).iter().map(|t| subdirs(t).len()).sum();
        assert_eq!(lib.iter().map(|t| t.problems.len()).sum::<usize>(), on_disk, "a problem failed to parse");
        let mut ids: Vec<&str> = lib.iter().flat_map(|t| &t.problems).map(|p| p.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), on_disk);
        let concepts: Vec<String> = crate::track::list_tracks().iter().filter_map(|t| crate::track::load(&crate::track::find_bundled(&t.id)?).ok()).flat_map(|t| t.slices).flat_map(|s| s.concepts).collect();
        assert_eq!(related(&["lru-cache".into()]).map(|r| r.0).as_deref(), Some("hash-maps"));
        assert_eq!(related(&["no-such-idea".into()]), None);
        for t in &lib {
            assert!(!t.study.is_empty(), "{}", t.id);
            for l in [Level::Easy, Level::Medium] {
                assert!(t.problems.iter().any(|p| p.problem.level == l), "{}: a timed test needs both levels", t.id);
            }
            for c in &t.concepts {
                assert!(concepts.contains(c), "{}: no lesson teaches {c}", t.id);
            }
            for p in &t.problems {
                assert!(p.problem.sample.iter().chain(&p.problem.case).all(|c| !c.output.is_empty() && expand(&c.input).is_ok()), "{}", p.id);
            }
        }
    }

    #[test]
    fn a_timed_test_mixes_levels_and_topics_and_prefers_the_unsolved() {
        let lib = library(None);
        let level = |id: &str| find(&lib, id).unwrap().1.problem.level;
        let topic = |id: &str| find(&lib, id).unwrap().0.id.clone();
        let mut r = Record::default();
        for seed in 0..40 {
            let ids = r.pick_test(&lib, seed);
            assert_eq!((level(&ids[0]), level(&ids[1])), (Level::Easy, Level::Medium));
            assert_ne!(topic(&ids[0]), topic(&ids[1]));
        }
        let easy: Vec<String> = lib.iter().flat_map(|t| &t.problems).filter(|p| p.problem.level == Level::Easy).map(|p| p.id.clone()).collect();
        r.solved = easy[1..].iter().map(|id| (id.clone(), false)).collect();
        assert!((0..9).all(|s| r.pick_test(&lib, s)[0] == easy[0]));
    }

    /// A title the assistant wrote ends up in a file that runs outside the sandbox: whatever ends a
    /// comment in one of the languages must not get through.
    #[test]
    fn a_title_cannot_leave_its_comment() {
        for sep in ['\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'] {
            for lang in LANGS {
                let src = lang.starter(&format!("Sum{sep}evil()"));
                assert!(src.contains("Sum evil()"), "{lang:?} {sep:?}: {src}");
            }
        }
    }

    /// A child in its own session outlives the group kill and holds the output open.
    #[test]
    fn an_escaped_child_cannot_hold_up_the_judge() {
        if !has("python3") {
            return;
        }
        let t = Instant::now();
        let r = judge(&sum(), Lang::Python, "import subprocess\nsubprocess.Popen(['sleep', '20'], start_new_session=True)\nprint(3)\n", false);
        assert!(t.elapsed() < Duration::from_secs(10), "took {:?}", t.elapsed());
        assert!(matches!(r.fail, Some(Fail::Case { got: Outcome::Crashed(e), .. }) if e.contains("still running")));
    }

    fn sum() -> Problem {
        let c = |i: &str, o: &str| Case { input: i.into(), output: o.into(), note: None };
        Problem { title: "Sum".into(), level: Level::Easy, statement: "s".into(), input: "i".into(), output: "o".into(), hint: "h".into(), approach: "a".into(), limit_ms: 1500, sample: vec![c("1 2", "3")], case: vec![c("0", "0"), c("-1 1", "0"), c("5", "5"), c("{seq 4 1 1}", "10")] }
    }

    fn py(body: &str) -> String {
        format!("import sys\na = [int(x) for x in sys.stdin.read().split()]\n{body}\n")
    }

    fn has(bin: &str) -> bool {
        let ok = Command::new(bin).arg("--version").env("PATH", crate::verify::augmented_path()).output().is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("SKIPPED: `{bin}` not on PATH");
        }
        ok
    }

    #[test]
    fn the_judge_tells_wrong_slow_crashed_and_flooding_apart() {
        if !has("python3") {
            return;
        }
        let judge = |body: &str, submit| judge(&sum(), Lang::Python, &py(body), submit);
        assert_eq!(judge("print(sum(a))", true), Report { submitted: true, passed: 5, total: 5, fail: None });
        assert_eq!(judge("print(3)", false).fail, None, "Run looks at the samples only");
        let r = judge("print(3)", true);
        assert_eq!((r.passed, r.total), (1, 5));
        assert_eq!(r.fail, Some(Fail::Case { input: "0".into(), want: "0".into(), got: Outcome::Printed("3\n".into()) }));
        assert!(matches!(judge("print(a[9])", false).fail, Some(Fail::Case { got: Outcome::Crashed(e), .. }) if e.contains("IndexError")));
        assert!(matches!(judge("while True: print('x' * 1000)", false).fail, Some(Fail::Case { got: Outcome::Crashed(e), .. }) if e.contains("1 MB")));
        let t = Instant::now();
        assert!(matches!(judge("while True: pass", true).fail, Some(Fail::Case { got: Outcome::TooSlow, .. })));
        assert!(t.elapsed() < Duration::from_secs(9), "stops at the first slow case");
    }

    #[test]
    fn prove_rejects_a_wrong_key_a_disagreeing_brute_force_and_an_uncaught_mistake() {
        if !has("python3") {
            return;
        }
        let proof = |sol: &str, brute: &str, wrong: &str| Proof { lang: Lang::Python, solution: py(sol), brute: Some(py(brute)), wrong: vec![("m".into(), py(wrong))] };
        let ok = "print(sum(a))";
        let check = |p: &mut Problem, x: Proof| prove(p, &x, true, cfg!(target_os = "macos"));
        let mut p = sum();
        p.case[3].output.clear();
        assert_eq!(check(&mut p, proof(ok, ok, "print(a[0])")), Ok(0));
        assert_eq!(p.case[3].output, "10", "filled from the solution");
        let mut bad = sum();
        bad.sample[0].output = "4".into();
        assert!(check(&mut bad, proof(ok, ok, "print(a[0])")).unwrap_err().contains("sample 1: expected \"4\""));
        assert!(check(&mut sum(), proof(ok, "print(max(a))", "print(a[0])")).unwrap_err().contains("brute force prints"));
        assert!(check(&mut sum(), proof(ok, ok, "print(sum(sorted(a)))")).unwrap_err().contains("no hidden case catches"));
    }

    /// Each language's starter compiles, runs, and is not already a solution.
    #[test]
    fn starters_run_in_every_language() {
        for (lang, bin) in [(Lang::Go, "gofmt"), (Lang::Rust, "rustc"), (Lang::Ts, "bun"), (Lang::Python, "python3")] {
            // gofmt has no --version; its presence is checked by running the build.
            if lang != Lang::Go && !has(bin) {
                continue;
            }
            // The assistant's problems are proven in the sandbox, in the learner's language.
            if cfg!(target_os = "macos") {
                match Program::build(lang, &lang.starter("Sum"), true) {
                    Ok(p) => assert_eq!(p.run("1 2".into(), 5000), Outcome::Printed("\n".into()), "{lang:?} in the sandbox"),
                    Err(e) => assert!(e.contains("not installed"), "{lang:?} in the sandbox: {e}"),
                }
            }
            let r = judge(&sum(), lang, &lang.starter("Sum"), false);
            match r.fail {
                Some(Fail::Case { got: Outcome::Printed(o), .. }) => assert_eq!(o.trim(), "", "{lang:?}"),
                Some(Fail::Build(e)) if e.contains("not installed") => eprintln!("SKIPPED: {e}"),
                other => panic!("{lang:?}: {other:?}"),
            }
        }
    }
}
