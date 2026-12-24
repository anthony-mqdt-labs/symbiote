//! `.symbiote/` schemas (ARCHITECTURE.md §2) and the symbiote.sock wire protocol.

use crate::challenge::{Lang, Level};
use serde::{Deserialize, Serialize};

// ── state.json ─────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct State {
    pub track: Option<String>,
    pub capstone: Option<String>,
    pub ring: u32,
    pub slice_id: Option<String>,
    pub persona: String,
    pub baseline_zpd: Option<String>,
    pub probe_cmd: Option<String>,
    pub probe_status: String,
    pub last_err_hash: Option<String>,
    pub last_probe_ts: Option<String>,
    pub consecutive_same_err: u32,
    pub churn_sec: u64,
    pub active_misconception: Option<String>,
    pub parked_slices: Vec<String>,
    pub llm_mode: String,
    // Engine bookkeeping beyond the minimal schema.
    pub track_dir: Option<String>,
    pub passed_slices: Vec<String>,
    pub last_green_probe_cmd: Option<String>,
    pub slice_started_ts: Option<String>,
    pub slice_probe_runs: u32,
    pub slice_complete: bool,
    pub static_status: Vec<CheckStatus>,
    /// Last answered quiz, replayed to a freshly connected UI so an answer is never double-counted.
    #[serde(default)]
    pub last_quiz_result: Option<QuizResultState>,
    /// Hash of the slice's target files at the last red run. A repeat of the same red counts
    /// toward a stall only if they changed: re-running to read the red is not an attempt.
    pub last_red_src: Option<String>,
    /// The authored hint was earned (/hint or a stall), so the assistant may use it. Saved, so an
    /// earned hint is still there after a restart; cleared on green and on a new slice.
    pub hint_on: bool,
    /// The authored hint card (often the whole fix) is the last rung: second /hint or a stall.
    /// Tier 0 (no assistant, no input bar): the app's Show hint (`/hint`) or a stall reveals it at
    /// once. Until then the slice rule stays on.
    pub hint_card: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct QuizResultState {
    pub quiz_id: String,
    pub correct: bool,
    pub correct_index: usize,
    pub explanation: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            track: None,
            capstone: None,
            ring: 0,
            slice_id: None,
            persona: "mentor".into(),
            baseline_zpd: None,
            probe_cmd: None,
            probe_status: "unknown".into(),
            last_err_hash: None,
            last_probe_ts: None,
            consecutive_same_err: 0,
            churn_sec: 0,
            active_misconception: None,
            parked_slices: vec![],
            llm_mode: "tier0_offline".into(),
            track_dir: None,
            passed_slices: vec![],
            last_green_probe_cmd: None,
            slice_started_ts: None,
            slice_probe_runs: 0,
            slice_complete: false,
            static_status: vec![],
            last_quiz_result: None,
            last_red_src: None,
            hint_on: false,
            hint_card: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CheckStatus {
    pub cmd: String,
    /// `pending | running | pass | fail`
    pub status: String,
    #[serde(default)]
    pub output_head: String,
}

// ── blueprint.json ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Blueprint {
    pub track: String,
    pub capstone: String,
    pub baseline_zpd: Option<String>,
    pub rings: Vec<BlueprintRing>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BlueprintRing {
    pub ring: u32,
    pub slug: String,
    pub goal: String,
    /// `done | active | fog`
    pub status: String,
    /// Empty for fog-of-war rings.
    pub slices: Vec<String>,
}

// ── tracks/<track>/track.toml + slices/NN-slug/slice.toml (legacy .yaml still read) ──

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TrackDef {
    pub track: String,
    pub title: String,
    pub capstone: String,
    pub capstone_goal: String,
    pub rings: Vec<RingDef>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RingDef {
    pub ring: u32,
    pub slug: String,
    pub goal: String,
    #[serde(default)]
    pub slices: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Slice {
    pub id: String,
    pub ring: u32,
    pub goal: String,
    pub target_files: Vec<String>,
    pub probe_cmd: String,
    #[serde(default)]
    pub static_checks: Vec<String>,
    pub hint: String,
    /// Tier 0 structured lesson: the shape, shown before any quiz.
    #[serde(default)]
    pub lesson: Option<String>,
    pub trigger_words: Vec<String>,
    pub say_this_not_that: Vec<Swap>,
    pub story_template: String,
    pub concepts: Vec<String>,
    #[serde(default)]
    pub glossary: Vec<GlossaryEntry>,
    /// Slices whose code this slice builds on; a parked prerequisite is resurfaced first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Idempotent line appends into existing files (e.g. `pub mod x;` in lib.rs).
    #[serde(default)]
    pub wire: Vec<Wire>,
    pub tier0_drill: Drill,
    /// Practice-only quiz (Tier 0 Practice button). Never graded, never SRS; must differ from
    /// `tier0_drill`, which is graded — showing that one as practice would leak its answer.
    #[serde(default)]
    pub practice: Option<Quiz>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Swap {
    pub avoid: String,
    pub say: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GlossaryEntry {
    pub term: String,
    pub definition: String,
    #[serde(default)]
    pub avoid: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Wire {
    pub file: String,
    pub line: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Drill {
    pub prompt: String,
    pub quiz: Quiz,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Quiz {
    pub question: String,
    pub options: Vec<String>,
    pub answer_index: usize,
    #[serde(default)]
    pub explanation: Option<String>,
}

// ── events.jsonl ───────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Evidence {
    pub ts: String,
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<String>,
    /// `solid | shaky | wrong`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misconception_shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<String>,
}

// ── symbiote.sock protocol (newline-delimited JSON) ────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello { role: String },
    /// From the zsh precmd hook or `symbiote run`. `cmd` is observed, never executed.
    CmdEnd {
        cmd: String,
        exit_code: i32,
        duration_ms: u64,
        #[serde(default)]
        pipestatus: Vec<i32>,
        #[serde(default)]
        output_head: Option<String>,
    },
    Input { text: String },
    QuizAnswer { quiz_id: String, choice: usize },
    RunProbe,
    StartTrack { track: String },
    Advance,
    /// Layer 2: pushed by the Neovim plugin shim when a buffer's LSP error count changes.
    LspDiag { path: String, errors: u32 },
    /// Validated config change (ARCHITECTURE-NEXT §2). The reply goes to this connection only.
    /// There is deliberately no `source` field: any same-user process can reach the socket, so a
    /// self-declared role would be spoofable. The daemon treats every socket request as `Agent`.
    Control { req_id: String, op: ControlOp },
    /// "Map" button (only while `flags.architecture_map`): deterministic graph as a Diagram aid.
    /// Not tied to the input bar, so it works in Tier 0.
    ShowMap,
    /// "Practice" button / `/drill [topic]` (only while `flags.education`): a practice-only drill
    /// aid. Answering it never reaches the daemon.
    Practice { topic: Option<String> },
    /// The learner's own action on the capstone board (`capstone.rs`). Agents use the file or
    /// `symbiote capstone`, never this.
    Capstone { op: CapstoneOp },
    /// The learner's own action in the challenges folder (`daemon/challenges.rs`).
    Challenge { op: ChallengeOp },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ChallengeOp {
    /// Work on this problem. An existing file is kept.
    Open { id: String, lang: Lang },
    /// The samples only.
    Run,
    /// Samples and hidden cases; counts.
    Submit,
    /// `hint | approach`
    Reveal { what: String },
    StartTest { lang: Lang },
    EndTest,
    /// Have the assistant write a problem, checked in `lang` before it is offered.
    Make { topic: String, level: Level, lang: Lang },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum CapstoneOp {
    /// Create `CAPSTONE.md` from the track's template.
    Start,
    SetState { id: String, state: String },
    /// `ask`: also have the connected assistant answer on the board.
    Say { on: Option<String>, text: String, ask: bool },
}

// ── config + control (ARCHITECTURE-NEXT §1–2) ──────────────────────────────

/// Operator config file schema. Holds **no secret values by construction**: an endpoint names
/// the env var that carries its key, so a `Config` is always safe to log, dump or broadcast.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub flags: Flags,
    pub llm: LlmSettings,
    pub ui: UiSettings,
    /// `debug | info | warn | error`. Default `debug`: the vibes logging rule wants IPC events.
    pub log_level: String,
}

impl Default for Config {
    fn default() -> Self {
        Self { version: 1, flags: Flags::default(), llm: LlmSettings::default(), ui: UiSettings::default(), log_level: "debug".into() }
    }
}

/// Only the operator flips these (ROADMAP principle 11). The operator surfaced all three after
/// their reviews: `architecture_map` (2026-12-01), `education` and `generative_aids` (2026-12-02).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Flags {
    pub generative_aids: bool,
    pub architecture_map: bool,
    pub education: bool,
    /// Run the probe when a lesson file is saved. Off by default: the learner may want to think
    /// before seeing the result.
    pub probe_on_save: bool,
    /// Comment on the learner's steps when it is worth it (`daemon/pair.rs`). Off by default: it
    /// sends code changes to the connected assistant without being asked each time.
    pub pair_mode: bool,
}

impl Default for Flags {
    fn default() -> Self {
        Self { generative_aids: true, architecture_map: true, education: true, probe_on_save: false, pair_mode: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct LlmSettings {
    /// Operator allowlist. Control may select among these; it can never add one.
    pub endpoints: Vec<Endpoint>,
    /// `Endpoint::id` in use; `None` keeps the legacy env/default endpoint.
    pub selected: Option<String>,
    /// Overrides the derived JIT compile deadline; values < 15 are rejected.
    pub compile_timeout_s: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub model: Option<String>,
    /// Name of the env var holding the API key — never the key itself.
    #[serde(default)]
    pub key_env: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UiSettings {
    pub font: Option<String>,
    pub look: Look,
}

/// The app's look: the café window scene behind floating glass (default), or today's panes over
/// the blurred desktop.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    #[default]
    Cafe,
    SeeThrough,
    /// Christmas lights and snow behind a frosting window.
    Holiday,
}

impl Look {
    /// Does it draw a scene, with the app floating over it as glass slabs?
    pub fn has_scene(self) -> bool {
        self != Look::SeeThrough
    }
}

/// Who asked. All sources pass the same validator; only `Operator` may persist to the file.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlSource {
    Operator,
    Assistant,
    Agent,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ControlOp {
    /// Effective config.
    Get,
    /// Dotted key into `Config` (e.g. `flags.education`), applied to the in-memory overlay.
    Set { key: String, value: serde_json::Value },
    /// Drop the runtime overlay and re-read the file.
    Reload,
    /// Dev builds only: push an ephemeral aid as if the assistant had produced it.
    InjectAid { aid: Aid },
}

// ── ephemeral aids (ARCHITECTURE-NEXT §3–4) — never persisted ──────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Aid {
    pub id: String,
    pub title: String,
    #[serde(flatten)]
    pub body: AidBody,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum AidBody {
    Steps(Vec<String>),
    /// Practice only: answering never writes slice evidence or SRS.
    Drill(Quiz),
    Diagram(Graph),
}

/// Transient view of source files. Not learner state; never stored.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    /// `imports | calls`
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // short-lived wire values; boxing buys nothing
pub enum UiMsg {
    /// `reason`: why the last health check failed (e.g. model not served), for the setup flow.
    Mode {
        llm_mode: String,
        offline: bool,
        label: String,
        #[serde(default)]
        reason: Option<String>,
    },
    SetFocus { text: String, busy: bool },
    SetTasks(TasksView),
    UpsertGlossary(GlossaryView),
    PushQuiz { quiz: Option<QuizView> },
    QuizResult { quiz_id: String, correct: bool, correct_index: usize, explanation: Option<String> },
    /// Socket lifecycle. The daemon can be unavailable without sending any UI object.
    ConnectionStatus { connected: bool, error: Option<String> },
    TrackPicker { tracks: Vec<TrackInfo>, allow_custom: bool, message: Option<String> },
    /// Effective config after any change; also sent on UI hello.
    ConfigChanged { config: Config },
    /// Reply to one `ClientMsg::Control`, sent to the requester only.
    ControlResult { req_id: String, ok: bool, error: Option<String>, config: Option<Config> },
    /// Pin an ephemeral aid. The daemon gates each source on its flag: assistant/injected → generative_aids, map → architecture_map, practice → education.
    PushAid { aid: Aid },
    /// The capstone board after any change to it; `None` without a track.
    Capstone { board: Option<CapstoneView> },
    /// Pair mode's state and notes, after any change to them.
    Pair { view: PairView },
    /// The problem being worked on. Sent instead of `TrackPicker` in the challenges folder.
    Challenge { view: ChallengeView },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PairView {
    /// `off | paused` (not in this folder) `| tips` (no assistant) `| watching`
    pub state: String,
    /// Oldest first.
    pub notes: Vec<PairNote>,
    /// Times the assistant was asked since the app opened this folder, and roughly what that cost.
    pub looks: u32,
    pub tokens: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PairNote {
    pub id: u64,
    /// `tip` (built in) or `assistant`
    pub by: String,
    pub text: String,
    pub page: Option<RefLink>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ChallengeView {
    /// Empty: nothing opened yet.
    pub id: String,
    pub title: String,
    pub topic: String,
    pub topic_title: String,
    pub level: Option<Level>,
    pub lang: Option<Lang>,
    /// Path from the challenges folder.
    pub file: String,
    pub statement: String,
    pub input: String,
    pub output: String,
    pub samples: Vec<ChallengeSample>,
    /// Written by the assistant.
    pub made: bool,
    pub running: bool,
    pub result: Option<ChallengeResult>,
    pub solved: bool,
    /// Failed submissions.
    pub tries: u32,
    /// Present once shown.
    pub hint: Option<String>,
    pub approach: Option<String>,
    pub test: Option<TimedTest>,
    /// How the last timed test ended.
    pub summary: Option<String>,
    /// The assistant is writing a problem, or it is being checked.
    pub making: bool,
    /// The problem it finished.
    pub ready: Option<ChallengeRef>,
    pub notice: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ChallengeSample {
    pub input: String,
    pub output: String,
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ChallengeResult {
    pub submitted: bool,
    /// `pass | wrong | too_slow | crashed | build`
    pub verdict: String,
    pub passed: usize,
    pub total: usize,
    /// The first failing case. Withheld for hidden cases of a timed test and for large inputs.
    pub input: Option<String>,
    pub want: Option<String>,
    pub got: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TimedTest {
    pub problems: Vec<TestItem>,
    pub minutes_left: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestItem {
    pub id: String,
    pub title: String,
    pub passed: bool,
}

/// A problem or a topic, by id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ChallengeRef {
    pub id: String,
    pub title: String,
}

/// `CAPSTONE.md` as the app shows it (capstone.rs).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct CapstoneView {
    /// `false`: the project has no board yet (the app offers to create it).
    pub exists: bool,
    pub title: String,
    pub goal: String,
    pub steps: Vec<CapStep>,
    /// Oldest first.
    pub messages: Vec<CapMsg>,
    /// The assistant is writing an answer.
    pub pending: bool,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct CapStep {
    pub id: String,
    pub group: String,
    pub title: String,
    /// `todo | doing | review | done`
    pub state: String,
    /// Lesson this step waits for, if any.
    pub after: Option<String>,
    /// That lesson passed (or there is none).
    pub ready: bool,
    pub why: Option<String>,
    pub how: Vec<String>,
    pub check: Option<String>,
    /// How the check last ended, and when.
    pub checked: Option<String>,
    pub proof: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CapMsg {
    pub by: String,
    pub ts: String,
    /// The step it is about; `None` = the whole project.
    pub on: Option<String>,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct TasksView {
    pub capstone: String,
    pub ring: u32,
    pub ring_name: String,
    pub slice_id: String,
    pub goal: String,
    pub target_files: Vec<String>,
    pub probe_cmd: String,
    /// `red | green | running | verifying | unknown`
    pub probe_status: String,
    pub static_checks: Vec<CheckStatus>,
    pub steps: Vec<Step>,
    pub due_items: usize,
    pub open_misconceptions: usize,
    pub hint: Option<String>,
    pub stderr_pointer: Option<String>,
    pub lesson: Option<String>,
    pub anchor: Option<String>,
    pub notice: Option<String>,
    /// Neovim LSP errors per file, before save/test (Layer 2). Empty without Neovim.
    #[serde(default)]
    pub lsp_errors: Vec<String>,
    /// Model-written lesson: the daemon runs the probe in its sandbox, never a shell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sandboxed: bool,
    /// What the Practice tab's topic buttons offer (`ClientMsg::Practice.topic`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub practice_topics: Vec<String>,
    /// The challenge topic that goes with this finished lesson.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related: Option<ChallengeRef>,
    /// The reference pages this lesson needs, while it is open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<RefLink>,
    /// The page that explains the current red, with one plain sentence about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explain: Option<RefLink>,
}

/// A page of the reference library (`crate::reference`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RefLink {
    /// `go/select`
    pub id: String,
    pub title: String,
    /// Why it is offered: what an error means in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Step {
    pub text: String,
    pub done: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct GlossaryView {
    pub terms: Vec<GlossaryEntry>,
    pub trigger_words: Vec<String>,
    pub say_this_not_that: Vec<Swap>,
    pub story: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct QuizView {
    pub id: String,
    /// `drill | review | warmup`
    pub kind: String,
    pub prompt: Option<String>,
    pub question: String,
    /// Authored order. The widget shuffles at render time and answers with the authored index.
    pub options: Vec<String>,
    pub concept: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrackInfo {
    pub id: String,
    pub title: String,
    pub capstone_goal: String,
    pub recommended: bool,
}
