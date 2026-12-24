//! UI surface audit (docs/UX-EPIC-PREP.md Phase 0). Test-only: compiled under `#[cfg(test)]`.
//!
//! Every wire field/variant the app can receive or send, and every daemon slash command, has one
//! catalogue entry saying where the user meets it. Three checks keep the catalogue honest:
//! - `names!` destructures each type with no `..` / `_`, so a new field or variant is a compile
//!   error here until it is listed (and then a test failure until it is catalogued);
//! - each `Wired` needle must appear in app non-test source, so a redesign that drops a feature fails;
//! - `docs/UX-STATES.md` is rendered from the catalogue and must match (`UPDATE=1` rewrites it).

use symbiote_core::home::{Course, Progress};
use symbiote_core::model::*;

/// `names!(struct T { a, b })`, `names!(enum T { A, B })`, `names!(variant T::V { a, b })`.
/// Emits a never-called fn whose pattern must name every field/variant (E0027 "pattern does not
/// mention field `x`" / E0004 "non-exhaustive patterns: `T::X { .. }` not covered"), and yields
/// the keys (`T.a`, `T.A`, `T.V.a`) as `&[&str]`.
macro_rules! names {
    (struct $t:ident { $($f:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn exhaustive(x: &$t) {
            let $t { $($f: _),* } = x;
        }
        &[$(concat!(stringify!($t), ".", stringify!($f))),*]
    }};
    (enum $t:ident { $($v:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn exhaustive(x: &$t) {
            match x {
                $($t::$v { .. } => {})*
            }
        }
        &[$(concat!(stringify!($t), ".", stringify!($v))),*]
    }};
    (variant $t:ident :: $v:ident { $($f:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn exhaustive(x: &$t) {
            if let $t::$v { $($f: _),* } = x {}
        }
        &[$(concat!(stringify!($t), ".", stringify!($v), ".", stringify!($f))),*]
    }};
}

fn type_names() -> Vec<&'static str> {
    let groups: [&[&str]; 46] = [
        names!(enum UiMsg { Mode, SetFocus, SetTasks, UpsertGlossary, PushQuiz, QuizResult, ConnectionStatus, TrackPicker, ConfigChanged, ControlResult, PushAid, Capstone, Challenge, Pair }),
        names!(variant UiMsg::Mode { llm_mode, offline, label, reason }),
        names!(variant UiMsg::SetFocus { text, busy }),
        names!(variant UiMsg::PushQuiz { quiz }),
        names!(variant UiMsg::QuizResult { quiz_id, correct, correct_index, explanation }),
        names!(variant UiMsg::ConnectionStatus { connected, error }),
        names!(variant UiMsg::TrackPicker { tracks, allow_custom, message }),
        names!(variant UiMsg::ConfigChanged { config }),
        names!(variant UiMsg::ControlResult { req_id, ok, error, config }),
        names!(variant UiMsg::PushAid { aid }),
        names!(struct TasksView { capstone, ring, ring_name, slice_id, goal, target_files, probe_cmd, probe_status, static_checks, steps, due_items, open_misconceptions, hint, stderr_pointer, lesson, anchor, notice, lsp_errors, sandboxed, practice_topics, related, refs, explain }),
        names!(struct Step { text, done }),
        names!(struct CheckStatus { cmd, status, output_head }),
        names!(struct GlossaryView { terms, trigger_words, say_this_not_that, story }),
        names!(struct GlossaryEntry { term, definition, avoid }),
        names!(struct Swap { avoid, say }),
        names!(struct QuizView { id, kind, prompt, question, options, concept }),
        names!(struct TrackInfo { id, title, capstone_goal, recommended }),
        names!(struct Aid { id, title, body }),
        names!(enum AidBody { Steps, Drill, Diagram }),
        names!(struct Quiz { question, options, answer_index, explanation }),
        names!(enum ClientMsg { Hello, CmdEnd, Input, QuizAnswer, RunProbe, StartTrack, Advance, LspDiag, Control, ShowMap, Practice, Capstone, Challenge }),
        names!(variant ClientMsg::Practice { topic }),
        names!(struct Flags { generative_aids, architecture_map, education, probe_on_save, pair_mode }),
        names!(struct Progress { track, title, goal, at, of, done }),
        names!(struct Course { brief, title, archived }),
        names!(variant UiMsg::Capstone { board }),
        names!(variant ClientMsg::Capstone { op }),
        names!(enum CapstoneOp { Start, SetState, Say }),
        names!(struct CapstoneView { exists, title, goal, steps, messages, pending, error }),
        names!(struct CapStep { id, group, title, state, after, ready, why, how, check, checked, proof }),
        names!(struct CapMsg { by, ts, on, text }),
        names!(variant UiMsg::Challenge { view }),
        names!(variant ClientMsg::Challenge { op }),
        names!(enum ChallengeOp { Open, Run, Submit, Reveal, StartTest, EndTest, Make }),
        names!(variant ChallengeOp::Make { topic, level, lang }),
        names!(struct ChallengeView { id, title, topic, topic_title, level, lang, file, statement, input, output, samples, made, running, result, solved, tries, hint, approach, test, summary, making, ready, notice }),
        names!(struct ChallengeSample { input, output, note }),
        names!(struct ChallengeResult { submitted, verdict, passed, total, input, want, got }),
        names!(struct TimedTest { problems, minutes_left }),
        names!(struct TestItem { id, title, passed }),
        names!(struct ChallengeRef { id, title }),
        names!(struct RefLink { id, title, note }),
        names!(variant UiMsg::Pair { view }),
        names!(struct PairView { state, notes, looks, tokens }),
        names!(struct PairNote { id, by, text, page }),
    ];
    groups.concat()
}

pub(crate) enum Status {
    /// Exact snippets that must appear in app non-test source.
    Wired(&'static [&'static str]),
    /// Not a UI concern; why.
    Internal(&'static str),
    /// Exposed in code but not surfaced to the user today; why.
    #[allow(dead_code)] // none today
    Gap(&'static str),
}
use Status::{Gap, Internal, Wired};

pub(crate) struct Entry {
    pub(crate) key: &'static str,
    pub(crate) region: &'static str,
    sees: &'static str,
    pub(crate) status: Status,
}

const fn e(key: &'static str, region: &'static str, sees: &'static str, status: Status) -> Entry {
    Entry { key, region, sees, status }
}

const CONTROL_ONLY: &str = "reply to `ClientMsg::Control`; the app never sends Control";

#[rustfmt::skip]
pub(crate) const CATALOGUE: &[Entry] = &[
    // ── Header ──
    e("UiMsg.Mode", "Header", "Tier pill under the Focus input: \"Assistant: <label>\" (assistant colour); offline, the daemon's label takes the input's place instead", Wired(&["UiMsg::Mode {", ".child(tier)"])),
    e("UiMsg.Mode.offline", "Header", "Pill text and colour; offline also replaces the Focus input with the daemon's label", Wired(&["self.offline = offline", "if self.offline {"])),
    e("UiMsg.Mode.label", "Header", "Pill text \"Assistant: <label>\" under the Focus input online; offline it fills the Focus region", Wired(&["format!(\"Assistant: {}\", self.mode_label)", "self.mode_label.clone()"])),
    e("UiMsg.Mode.llm_mode", "Header", "Raw tier id", Internal("the app shows `label`, which names the same tier")),
    e("UiMsg.ConnectionStatus", "Header", "Amber notice under the header while the daemon is down", Wired(&["UiMsg::ConnectionStatus { connected, error }"])),
    e("UiMsg.ConnectionStatus.connected", "Header", "Line hidden once connected", Wired(&["if !self.connected {"])),
    e("UiMsg.ConnectionStatus.error", "Header", "Line text, else \"Starting the symbiote daemon…\"", Wired(&["self.conn_error.clone().unwrap_or_else"])),
    // ── Focus ──
    e("UiMsg.SetFocus", "Focus", "Reply above the input at the bottom of the pane (Markdown)", Wired(&["UiMsg::SetFocus {"])),
    e("UiMsg.SetFocus.text", "Focus", "Rendered Markdown answer/explanation, with an assistant-colour rule; a long reply is split into pages that fit, with Back/Next and \"n of m\" instead of a scroll box", Wired(&["reply_pages(&self.focus_text)", "crate::markdown::render(&markdown", "\"focus-next\""])),
    e("UiMsg.SetFocus.busy", "Focus", "\"…\" while the model is working", Wired(&["busy: self.focus_busy", "if busy {"])),
    e("ClientMsg.Input", "Focus", "Enter in the bottom input (\"Ask, or type / for commands\"; Tier 1 only) sends the text or slash command; Show hint sends `/hint` at any tier", Wired(&["ClientMsg::Input { text }"])),
    e("Slash./hint", "Focus", "\"Show hint\" button under the task's Next line, any tier, until the hint shows or the probe is green; a click opens the drawer on Help. Tier 0: the slice hint at once; Tier 1: the model's nudge first, the slice hint on the second. Also typed; listed under the input when it starts with /", Wired(&["/hint", "SLASH_COMMANDS.iter()", "label: \"Show hint\"", "s.show_hint.clone()", "ClientMsg::Input { text } if text == \"/hint\" => Some(DrawerTab::Help)"])),
    e("Slash./wait-what", "Focus", "Jargon-free re-explanation; listed under the input on /", Wired(&["/wait-what"])),
    e("Slash./mock", "Focus", "One interview question, next input is graded; listed under the input on /", Wired(&["/mock"])),
    e("Slash./next", "Focus", "Park the slice and move on; listed under the input on /", Wired(&["/next"])),
    e("Slash./retro", "Focus", "Environment-improvement snippets; listed under the input on /", Wired(&["/retro"])),
    e("Slash./drill", "Focus", "`/drill [topic]`: practice drill aid; listed under the input on /", Wired(&["/drill"])),
    e("Slash./diagram", "Focus", "`/diagram [topic]`: concept diagram aid (education flag only); listed under the input on /", Wired(&["/diagram"])),
    // ── Track picker ──
    e("UiMsg.TrackPicker", "Track picker", "Sidebar: \"No track yet\" + \"Choose a track…\"; the picker itself is a modal, also open with a track running: View ▸ Choose Track…, or the header's quiet \"<track> ▾\" link", Wired(&["UiMsg::TrackPicker { tracks, allow_custom, message }", "fn picker_card", "MenuItem::action(\"Choose Track…\", ChooseTrack)", "fn track_link"])),
    e("UiMsg.TrackPicker.tracks", "Track picker", "One row per track in the Choose a track modal, with or without a track running; the current one has a \"Current\" pill and a bright border and is not clickable. A click on another switches the window to that track's own folder and session (its shell, pane and daemon; the one left keeps running, hidden) and closes the modal. Rows are inert, with an amber reason above, while switching is off", Wired(&["track_rows(tracks, &[], None)", "for (i, t) in v.tracks.iter().enumerate()", "pill(\"Current\", GREEN)", "this.pick_track(folder.clone(), msg.clone(), window, cx)", "cx.emit(SwitchTrack { folder, start })", "fn switch(&mut self, ev: &workspace::SwitchTrack", "SWITCH_OFF"])),
    e("UiMsg.TrackPicker.allow_custom", "Track picker", "\"Or describe what you want to build…\" line, only in a window with no track; the brief typed there starts the course in its own folder", Wired(&["allow_custom.then_some(", "if let Some(h) = v.custom_hint", "self.create_course(input, window, cx)"])),
    e("UiMsg.TrackPicker.message", "Track picker", "Amber message above the list", Wired(&["message: message.clone()", "if let Some(m) = &v.message"])),
    e("TrackInfo.id", "Track picker", "Click a row: opens that track's folder (`<home>/<id>/`) and starts it there if new, else resumes it", Wired(&["ClientMsg::StartTrack { track: t.id.clone() }", "let (folder, msg) = (t.folder.clone(), t.start.clone())"])),
    e("TrackInfo.title", "Track picker", "Row title (bold)", Wired(&["t.title.clone()"])),
    e("TrackInfo.capstone_goal", "Track picker", "Row subtitle", Wired(&["t.capstone_goal.clone()"])),
    e("TrackInfo.recommended", "Track picker", "\"Recommended\" pill + brighter border", Wired(&["t.recommended.then("])),
    e("ClientMsg.StartTrack", "Track picker", "Sent by a track-row click to that track's own daemon after the switch (a running track ignores it)", Wired(&["ClientMsg::StartTrack {", "w.send_to_daemon(m)"])),
    e("Progress.track", "Track picker", "Names the current row while switching is off", Wired(&["vec![(p.track.clone(), p)]"])),
    e("Progress.title", "Track picker", "Row title of a started custom track; its short name (before \" · \") is the header's \"<track> ▾\" link", Wired(&["title: p.title.clone()", "p.title.split(\" · \")"])),
    e("Progress.goal", "Track picker", "Row subtitle of a started custom track", Wired(&["goal: p.goal.clone()"])),
    e("Progress.at", "Track picker", "\"Slice n of m\" on a started track's row (dim, right)", Wired(&["format!(\"Slice {} of {}\", p.at, p.of)"])),
    e("Progress.of", "Track picker", "The m in \"Slice n of m\" / \"Done · m slices\"", Wired(&["format!(\"Done · {} slices\", p.of)"])),
    e("Progress.done", "Track picker", "\"Done · m slices\" instead of the slice count", Wired(&["if p.done {"])),
    // ── Courses ──
    e("Course.brief", "Courses", "View ▸ Courses… (or \"New or custom course: Courses…\" in Choose Track): a New course field takes a brief; Enter or Create makes a fresh folder for it and opens it, where the assistant generates the course (off with the reason while offline). Start over archives a course and starts its brief again in a new folder. Also typed into the Focus input of a window with no track", Wired(&["fn courses_body", "MenuItem::action(\"Courses…\", OpenCourses)", "symbiote_core::home::new_course(&home, &brief)", "\"Start over\"", "COURSES_OFFLINE", "cx.emit(SwitchTrack { folder, start: Some(ClientMsg::Input { text: brief }) })"])),
    e("Course.title", "Courses", "Row title (else the generated title, else the brief); Rename edits it in place, Enter saves; also the Choose Track row title", Wired(&["\"Rename\"", "CourseEdit::Rename(folder) =>", "unwrap_or_else(|| c.brief.chars().take(60).collect())"])),
    e("Course.archived", "Courses", "Archive hides a course from Choose Track (not the one on screen); \"Archived (n)\" lists them with Restore. The folder stays where it is. Show in Finder opens any course's folder", Wired(&["\"Archive\"", "\"Restore\"", "format!(\"Archived ({})\"", "\"Show in Finder\""])),
    // ── Capstone ──
    e("UiMsg.Capstone", "Capstone", "The Capstone window, opened from the header link \"Capstone 3/12\" (beside the track name; amber with \"1 to review · 2 new\" when something waits for the learner) or View ▸ Capstone…. Never opens itself; wider than the other windows", Wired(&["UiMsg::Capstone { board }", "fn view_board_link", "MenuItem::action(\"Capstone…\", OpenCapstone)", "open_modal(Modal::Capstone"])),
    e("UiMsg.Capstone.board", "Capstone", "None (no track yet): one line saying to choose a track", Wired(&["self.board = board", "Choose a track first"])),
    e("ClientMsg.Capstone", "Capstone", "Every button below; the daemon writes the file and sends the board back", Wired(&["ClientMsg::Capstone { op }"])),
    e("ClientMsg.Capstone.op", "Capstone", "See CapstoneOp", Wired(&["fn send_board"])),
    e("CapstoneOp.Start", "Capstone", "\"Create CAPSTONE.md\" in a project without one", Wired(&["\"Create CAPSTONE.md\""])),
    e("CapstoneOp.SetState", "Capstone", "To do · Doing · For review · Done on the step. Run check on a step not started marks it Doing", Wired(&["CapstoneOp::SetState {", "STATE_LABELS"])),
    e("CapstoneOp.Say", "Capstone", "Message field: Enter or Post writes it on the board; Ask assistant (online only) also has the assistant answer there", Wired(&["CapstoneOp::Say {", "\"Ask assistant\"", "\"Post\""])),
    e("CapstoneView.exists", "Capstone", "Without a board: what it is, and the button that creates it", Wired(&["create: (!b.exists).then_some(CapstoneOp::Start)"])),
    e("CapstoneView.title", "Capstone", "Heading of \"Whole project\"", Wired(&["child(v.title)"])),
    e("CapstoneView.goal", "Capstone", "Under that heading, with \"Copy brief for an agent\" (a prompt that connects any agent) and \"Open CAPSTONE.md\"", Wired(&["child(v.goal)", "fn agent_brief", "\"Open CAPSTONE.md\""])),
    e("CapstoneView.steps", "Capstone", "List on the left under its group names; opens on what waits for review, else what is being done, else the next ready step", Wired(&["fn board_list", "fn board_next"])),
    e("CapstoneView.messages", "Capstone", "Newest first under the step; all of them under Whole project. Plain text, no links", Wired(&["for m in v.messages"])),
    e("CapstoneView.pending", "Capstone", "\"The assistant is writing…\"; Ask assistant is hidden meanwhile", Wired(&["if v.answering"])),
    e("CapstoneView.error", "Capstone", "Amber line at the top (a damaged file, a refused write)", Wired(&["for e in v.error.iter()"])),
    e("CapStep.id", "Capstone", "Not shown; names the step in messages and commands", Wired(&["id: s.id.clone()"])),
    e("CapStep.group", "Capstone", "Dim heading in the list", Wired(&["s.group.clone()"])),
    e("CapStep.title", "Capstone", "Row, and heading of the detail", Wired(&["child(s.title)"])),
    e("CapStep.state", "Capstone", "Mark in the row: ○ to do, ● doing, ? for review, ✓ done; the current button is outlined", Wired(&["match s.state.as_str()"])),
    e("CapStep.after", "Capstone", "\"Comes after the lesson …. You can read ahead.\"", Wired(&["Comes after the lesson"])),
    e("CapStep.ready", "Capstone", "Until that lesson passes the row is dim", Wired(&["waits: !s.ready"])),
    e("CapStep.why", "Capstone", "First paragraph of the detail", Wired(&["s.why"])),
    e("CapStep.how", "Capstone", "Numbered instructions", Wired(&["s.how.iter().enumerate()"])),
    e("CapStep.check", "Capstone", "The command with Run check: runs in the Probe session, like Run probe. Never marks the step done", Wired(&["\"Run check\"", "fn run_check", "self.run_in_probe(cmd, window, cx)"])),
    e("CapStep.checked", "Capstone", "\"Last run passed 5 min ago\" (green) or failed (red); also after typing the command in the terminal", Wired(&["Last run {what}"])),
    e("CapStep.proof", "Capstone", "\"Done when\": what the learner must have seen before marking it done", Wired(&["pill(\"Done when\""])),
    e("CapMsg.by", "Capstone", "You, assistant, or the name an agent gave", Wired(&["m.by == YOU"])),
    e("CapMsg.ts", "Capstone", "\"5 min ago\"; newer than the last look counts as new in the header", Wired(&["ago(&m.ts, now_ms)", "m.ts > self.board_seen"])),
    e("CapMsg.on", "Capstone", "The step it is about, shown under Whole project", Wired(&["m.on.clone().filter(|_| sel.is_none())"])),
    e("CapMsg.text", "Capstone", "The message", Wired(&["m.text.lines()"])),
    // ── Challenges ──
    e("UiMsg.Challenge", "Challenges", "The challenges folder's pane: band, problem and buttons in place of a lesson. Its window (topics and problems; a study page or a problem) opens from the header's \"Challenges\" or View ▸ Challenges…, never by itself", Wired(&["UiMsg::Challenge { view }", "MenuItem::action(\"Challenges…\", OpenChallenges)", "fn challenges_body", "fn challenge_pane"])),
    e("UiMsg.Challenge.view", "Challenges", "See ChallengeView", Wired(&["self.ch = Some(view)"])),
    e("ClientMsg.Challenge", "Challenges", "Every button below. From a track's window it first shows the challenges folder, which has its own shell; the track keeps running", Wired(&["ClientMsg::Challenge { op }", "folder: challenge::FOLDER.into(), start: Some(msg)"])),
    e("ClientMsg.Challenge.op", "Challenges", "See ChallengeOp", Wired(&["fn send(op: ChallengeOp)"])),
    e("ChallengeOp.Open", "Challenges", "Start / Continue / Open again on a problem, in the language chosen at the top; also the two problems of a timed test and a new problem's Open. A file you already have is kept", Wired(&["ChallengeOp::Open { id: id.clone(), lang }", "\"Continue\"", "LANGS.iter()"])),
    e("ChallengeOp.Run", "Challenges", "\"Run samples\" on the band", Wired(&["\"Run samples\""])),
    e("ChallengeOp.Submit", "Challenges", "\"Submit\" beside it: the hidden cases too", Wired(&["\"Submit\", ChallengeOp::Submit", "submit.map(|s| on_band("])),
    e("ChallengeOp.Reveal", "Challenges", "\"Show hint\", \"Show approach\"; gone during a timed test", Wired(&["\"Show approach\"", "what: \"hint\".into()"])),
    e("ChallengeOp.StartTest", "Challenges", "\"Timed test\" at the top of the window, with what it is in one line", Wired(&["ChallengeOp::StartTest { lang }", "fn test_line"])),
    e("ChallengeOp.EndTest", "Challenges", "\"End test\" beside the time left", Wired(&["\"End test\""])),
    e("ChallengeOp.Make", "Challenges", "\"Write an easy one\" / \"Write a medium one\" under a topic's page, online only", Wired(&["\"Write an easy one\"", "\"Write a medium one\""])),
    e("ChallengeOp.Make.topic", "Challenges", "The topic whose page is open", Wired(&["topic: t.id.clone(), level, lang"])),
    e("ChallengeOp.Make.level", "Challenges", "One button per level", Wired(&["Level::Medium"])),
    e("ChallengeOp.Make.lang", "Challenges", "The chosen language: the problem is checked in it", Wired(&["topic: t.id.clone(), level, lang"])),
    e("ChallengeView.id", "Challenges", "Empty: \"Pick a problem\" and a button that opens the window", Wired(&["let open = !c.id.is_empty()", "\"Pick a problem\""])),
    e("ChallengeView.title", "Challenges", "Heading in the pane", Wired(&["title: c.title.clone()"])),
    e("ChallengeView.topic_title", "Challenges", "\"Stacks · Easy · Go\" under it", Wired(&["meta(&c.topic_title"])),
    e("ChallengeView.level", "Challenges", "In that line", Wired(&["c.level.unwrap_or("])),
    e("ChallengeView.lang", "Challenges", "In that line", Wired(&["c.lang.map_or("])),
    e("ChallengeView.file", "Challenges", "On the band with Copy, from the folder the shell starts in", Wired(&["open.then(|| c.file.clone())"])),
    e("ChallengeView.statement", "Challenges", "The problem (Markdown)", Wired(&["statement: c.statement.clone()"])),
    e("ChallengeView.input", "Challenges", "\"Input\": what each line holds", Wired(&["(\"Input\", &p.input)"])),
    e("ChallengeView.output", "Challenges", "\"Output\"", Wired(&["(\"Output\", &p.output)"])),
    e("ChallengeView.samples", "Challenges", "Sample input and answer, side by side", Wired(&["for s in p.samples"])),
    e("ChallengeView.made", "Challenges", "\"by your assistant\" in the line under the title; \"new\" in the list", Wired(&["by your assistant", "p.made.then("])),
    e("ChallengeView.running", "Challenges", "Band says Running; its buttons wait", Wired(&["_ if c.running =>"])),
    e("ChallengeView.result", "Challenges", "Band: Solved, Samples pass, Wrong answer, Too slow, Crashed, Doesn't build, with the first failing case under it", Wired(&["fn result_text"])),
    e("ChallengeView.solved", "Challenges", "\"Solved before\" on the band; Defend it (online) asks one interview question about your code and grades the answer", Wired(&["\"Solved before\"", "\"Defend it\""])),
    e("ChallengeView.tries", "Challenges", "\"try 3\" after a failed Submit", Wired(&["try {tries}"])),
    e("ChallengeView.hint", "Challenges", "Hint, once shown; works offline", Wired(&["(\"Hint\", p.hint)"])),
    e("ChallengeView.approach", "Challenges", "Approach, once shown: the idea and its cost, never code. Opening it before solving brings the topic back sooner", Wired(&["(\"Approach\", p.approach)"])),
    e("ChallengeView.test", "Challenges", "Box at the top of the pane while a timed test runs", Wired(&["fn test_strip"])),
    e("ChallengeView.summary", "Challenges", "How the last timed test went, until the next problem is opened", Wired(&["summary: c.summary.clone()"])),
    e("ChallengeView.making", "Challenges", "\"The assistant is writing a problem…\"", Wired(&["c.making.then_some("])),
    e("ChallengeView.ready", "Challenges", "\"New problem ready: …\" with Open; it never opens itself", Wired(&["New problem ready: {}"])),
    e("ChallengeView.notice", "Challenges", "Amber line: why something did not happen", Wired(&["notice: c.notice.clone()"])),
    e("ChallengeSample.input", "Challenges", "Mono block", Wired(&["side(\"Sample input\", &s.input)"])),
    e("ChallengeSample.output", "Challenges", "Mono block", Wired(&["side(\"Answer\", &s.output)"])),
    e("ChallengeSample.note", "Challenges", "Dim line under the sample", Wired(&["s.note.map("])),
    e("ChallengeResult.submitted", "Challenges", "\"cases\" or \"samples\" in the count", Wired(&["if r.submitted {"])),
    e("ChallengeResult.verdict", "Challenges", "The band's word", Wired(&["(\"too_slow\", _)"])),
    e("ChallengeResult.passed", "Challenges", "\"5 of 10 cases passed\"", Wired(&["{} of {} {cases} passed"])),
    e("ChallengeResult.total", "Challenges", "The 10 in that line", Wired(&["{} of {} {cases} passed"])),
    e("ChallengeResult.input", "Challenges", "\"input:\" of the first failing case, when it is small; never for a hidden case in a timed test", Wired(&["(\"input\", &r.input)"])),
    e("ChallengeResult.want", "Challenges", "\"expected:\"", Wired(&["(\"expected\", &r.want)"])),
    e("ChallengeResult.got", "Challenges", "\"yours:\", or the error", Wired(&["\"yours\""])),
    e("TimedTest.problems", "Challenges", "A button per problem", Wired(&["t.problems.iter().map("])),
    e("TimedTest.minutes_left", "Challenges", "\"Timed test · 43 min left\"", Wired(&["min left"])),
    e("TestItem.id", "Challenges", "Opens it", Wired(&["id: p.id.clone(), lang: c.lang"])),
    e("TestItem.title", "Challenges", "On the button", Wired(&["p.title.clone(), p.id == c.id"])),
    e("TestItem.passed", "Challenges", "✓ on the button", Wired(&["if p.passed { \"✓\" }"])),
    e("ChallengeRef.id", "Challenges", "What the link opens", Wired(&["Pick::Topic(id.clone())"])),
    e("ChallengeRef.title", "Challenges", "In the link", Wired(&["r.title"])),
    e("TasksView.related", "Challenges", "Dim link in a finished lesson's card, \"Interview problems on the same idea: Hash maps & sets…\"; opens the window at that topic", Wired(&["fn related_link", "fn view_related"])),
    e("ChallengeView.topic", "Challenges", "Topic id", Internal("the pane shows `topic_title`")),
    // ── Status band ──
    e("TasksView.probe_status", "Status band", "The band, a light tint of its colour, and its word lit as neon: Failing (red, flickering), Passing (green), Running / Verifying (amber), Not run yet (plain grey); drives the quiz pointer", Wired(&["match t.probe_status.as_str()", "band_colors(band.tone)", "effects::neon_text(band.status, color, alarm, ", "rgba_of(fill, BAND_TINT)", "quiz_pointer(&t.probe_status"])),
    e("TasksView.probe_cmd", "Status band", "Probe command on the band (monospace), with \"Copy\" beside it; Run probe types it into the Probe session", Wired(&["has_slice.then(|| t.probe_cmd.clone())", "if let Some(probe) = band.probe_cmd", "self.run_in_probe(&cmd", "t.run_in_background(cmd"])),
    e("TasksView.sandboxed", "Status band", "Model-written lesson", Internal("picks who runs the probe: the daemon in its sandbox, not the Probe shell; the result shows on the band as usual")),
    e("TasksView.stderr_pointer", "Status band", "Monospace error excerpt at the bottom of the band", Wired(&["stderr_pointer: t.stderr_pointer.clone()", "if let Some(p) = &band.stderr_pointer"])),
    e("ClientMsg.RunProbe", "Status band", "\"Run probe\" button on the band's first line: runs the probe in the Probe session (a second shell with the same zsh hooks, spawned on first use, shown in the drawer's Probe tab), which the daemon sees through the hook. The learner's terminal, focus and drawer are untouched; the Probe tab gets a dot. \"Running…\" (ignored) until the daemon picks the run up, and while the band is Running / Verifying. RunProbe itself is sent only when that shell can't open a PTY, or for a model-written lesson (the daemon sandboxes it)", Wired(&["msg: ClientMsg::RunProbe", "self.action(band.run", "ClientMsg::RunProbe => self.run_probe(window, cx)", "self.send(ClientMsg::RunProbe)", "TerminalView::new(root, env, false", "self.drawer.arrived(DrawerTab::Probe, PROBE_KEY)", "self.probe.busy("])),
    // ── Task ──
    e("UiMsg.SetTasks", "Task", "Status band and task under it (replace the picker)", Wired(&["UiMsg::SetTasks(t)"])),
    e("TasksView.capstone", "Task", "Quiet \"Part N · name · capstone\" line", Wired(&["t.ring + 1, t.ring_name, t.capstone"])),
    e("TasksView.ring", "Task", "Part number (ring + 1) in that line", Wired(&["t.ring + 1, t.ring_name, t.capstone"])),
    e("TasksView.ring_name", "Task", "Ring name in that line", Wired(&["t.ring + 1, t.ring_name, t.capstone"])),
    e("TasksView.slice_id", "Task", "Not shown (the title drops the id); empty hides the slice block, the probe command and Practice", Wired(&["!t.slice_id.is_empty()"])),
    e("TasksView.goal", "Task", "Slice title (the goal alone)", Wired(&["title: t.goal.clone()"])),
    e("TasksView.target_files", "Task", "\"files: …\" line", Wired(&["t.target_files.join(\", \")"])),
    e("TasksView.static_checks", "Task", "Each check is a step in the progress row (✓ ✗ ● ○) with its Copy", Wired(&["t.static_checks.iter()", "s.checks.iter().enumerate()"])),
    e("TasksView.steps", "Task", "\"Next: <current step>\" line, then the progress row: ✓ done, ● current, ○ pending", Wired(&["t.steps.iter().enumerate()", "format!(\"Next: {}\", t.steps[i].text)", "for st in &s.steps"])),
    e("TasksView.due_items", "Task", "\"N reviews due\", after the Part line", Wired(&["review_line(t.due_items, t.open_misconceptions)"])),
    e("TasksView.open_misconceptions", "Task", "\"N misconceptions to revisit\"", Wired(&["review_line(t.due_items, t.open_misconceptions)"])),
    e("TasksView.anchor", "Task", "Bordered anchor box above the slice title", Wired(&["anchor: t.anchor.as_ref()", "if let Some(a) = t.anchor"])),
    e("TasksView.notice", "Task", "Amber notice line", Wired(&["notice: t.notice.clone()", "if let Some(n) = t.notice"])),
    e("TasksView.lsp_errors", "Task", "\"nvim lsp · …\" lines", Wired(&["t.lsp_errors.iter().map(", "for e in t.lsp_errors"])),
    e("Step.text", "Task", "Step text (inline Markdown)", Wired(&["text: s.text.clone()", "crate::markdown::styled(&st.text"])),
    e("Step.done", "Task", "✓ and dimmed when done", Wired(&["if s.done {"])),
    e("CheckStatus.cmd", "Task", "Friendly check label; raw command on Copy", Wired(&["check_label(&ch.cmd)", "copy: ch.cmd.clone()", "copy_button((\"copy-check\", i), ch.copy.clone(), cx)"])),
    e("CheckStatus.status", "Task", "✓ pass / ✗ fail / ● running / ○ pending, coloured", Wired(&["ch.status.as_str()"])),
    e("CheckStatus.output_head", "Task", "First 6 output lines under the progress row", Wired(&["ch.output_head.lines()"])),
    // ── Drawer ──
    e("TasksView.hint", "Drawer", "Hint card in the drawer's Help tab (first page), once Show hint or a stall reveals it; unread dot on Help unless it is showing; its arrival never opens the drawer", Wired(&["t.hint.clone()", "self.drawer.arrived(DrawerTab::Help, HINT_KEY)", "DrawerCard::Hint(h)"])),
    e("TasksView.lesson", "Drawer", "\"Shape of the fix\" card in the drawer's Help tab (the lesson text, with or without an assistant; last page)", Wired(&["t.lesson.clone()", "DrawerCard::Lesson(l)"])),
    e("ClientMsg.ShowMap", "Drawer", "\"Show map\" button on the map card's header while Map is open (architecture_map flag); a click opens the drawer on Map, as does `/diagram`", Wired(&["(\"Show map\", ClientMsg::ShowMap)", "self.action(a, TEXT, cx)", "Some(\"/diagram\") => self.drawer.open(DrawerTab::Map)", "self.send(msg.clone())"])),
    e("ClientMsg.Practice", "Drawer", "\"Practice\" button on the drawer's tab bar while Practice is open (education flag, active slice; \"Working…\" until the aid lands); a click opens the drawer on Practice, as does `/drill`. Topics have their own buttons", Wired(&["(\"Practice\", ClientMsg::Practice { topic: None })", "Some(\"/drill\") => self.drawer.open(DrawerTab::Practice)", "self.send(msg.clone())", "self.practice_btn.waiting("])),
    e("ClientMsg.Practice.topic", "Drawer", "Practice on a chosen topic", Wired(&["ClientMsg::Practice { topic: Some(t.clone()) }"])),
    e("TasksView.practice_topics", "Drawer", "Topic buttons at the top of the Practice tab when there is more than one: the current slice's, then finished slices'. Offline each opens an authored question; with an assistant it writes one. Off while a drill is on its way", Wired(&["t.practice_topics.clone()", "b.topics"])),
    e("UiMsg.PushAid", "Drawer", "Card in its drawer tab (diagrams and map notes: Map, the floating map card with notes beside the diagram; drills and practice: Practice; others: Help); unread dot unless that tab is showing; never opens the drawer", Wired(&["UiMsg::PushAid { aid }", "self.drawer.arrived(tab, &key)", "this.s.drawer.toggle(tab)"])),
    e("UiMsg.PushAid.aid", "Drawer", "Card content; max 3 across the tabs; ‹ n of m › pages within a tab", Wired(&["self.aids.push(aid)"])),
    e("Aid.id", "Drawer", "\"×\" dismisses by id; same id replaces in place", Wired(&["id: p.aid.id.clone()", "this.s.aids.dismiss(&id)"])),
    e("Aid.title", "Drawer", "Card title; \"(assistant)\" suffix paints it the assistant colour and adds the may-be-wrong note", Wired(&["title: p.aid.title.clone()", "card_title(&p.title)", "aid.title.ends_with(\"(assistant)\")"])),
    e("Aid.body", "Drawer", "Card body by kind", Wired(&["match &p.aid.body"])),
    e("AidBody.Steps", "Drawer", "Numbered steps", Wired(&["AidBody::Steps(steps) =>"])),
    e("AidBody.Drill", "Drawer", "Practice drill: \"practice\" pill, local answer only", Wired(&["AidBody::Drill(q) =>", "PRACTICE_NOTE"])),
    e("AidBody.Diagram", "Drawer", "Floating map card over the terminal (Map tab): drag to move, corner to resize, scroll pans, ⌘-scroll and −/+ zoom, click a file to focus it (neighbours lit, rest dimmed), Fit/double-click shows it all, Center returns to the focus; once clicked, ⌘0 fits, ⌘= / ⌘- zoom, Esc clears focus; place and size kept between launches; map notes beside it; text fallback when too big", Wired(&["AidBody::Diagram(g) =>", "crate::map_card::render(", "fn toggle_focus", "fn zoom_at", "Drag::Resize", "Drag::Pan", "key_context(\"MapCard\")", "fn restored()"])),
    e("Quiz.question", "Drawer", "Drill question (bold)", Wired(&["q.question.clone()"])),
    e("Quiz.options", "Drawer", "Shuffled clickable options", Wired(&["q.options[orig].clone()"])),
    e("Quiz.answer_index", "Drawer", "Green option after answering", Wired(&["orig == q.answer_index"])),
    e("Quiz.explanation", "Drawer", "Explanation after answering", Wired(&["explanation: q.explanation.clone()", "if let Some(e) = r.explanation"])),
    // ── Quiz ──
    e("UiMsg.PushQuiz", "Quiz", "A line in the task card (Quiz ready / Quiz answered, or the quiz kind) with Take the quiz… / Review and continue…, which opens the Quiz modal; None removes it", Wired(&["UiMsg::PushQuiz { quiz }", "fn quiz_entry", "open_modal(Modal::Quiz", "fn quiz_body"])),
    e("UiMsg.PushQuiz.quiz", "Quiz", "Same id keeps order and answer across reconnects", Wired(&["prev.quiz.id == q.id"])),
    e("QuizView.id", "Quiz", "Sent back with the answer", Wired(&["let id = q.quiz.id.clone()"])),
    e("QuizView.kind", "Quiz", "Card title: Drill / Review / Warmup", Wired(&["match q.quiz.kind.as_str()"])),
    e("QuizView.prompt", "Quiz", "\"Do:\" row", Wired(&["prompt: q.quiz.prompt.clone()", "if let Some(p) = q.prompt"])),
    e("QuizView.question", "Quiz", "Question (bold)", Wired(&["q.quiz.question.clone()"])),
    e("QuizView.options", "Quiz", "Shuffled clickable options", Wired(&["q.quiz.options[orig]"])),
    e("QuizView.concept", "Quiz", "\"concept · …\" line", Wired(&["format!(\"concept · {}\", q.quiz.concept)"])),
    e("ClientMsg.QuizAnswer", "Quiz", "Click an option (once)", Wired(&["ClientMsg::QuizAnswer { quiz_id: id.clone(), choice: orig }"])),
    e("UiMsg.QuizResult", "Quiz", "Marks the answer; shows \"Continue →\", which also closes the Quiz modal", Wired(&["UiMsg::QuizResult { quiz_id, correct, correct_index, explanation }"])),
    e("UiMsg.QuizResult.quiz_id", "Quiz", "Ignored unless it matches the shown quiz", Wired(&["q.quiz.id == quiz_id"])),
    e("UiMsg.QuizResult.correct", "Quiz", "\"Correct.\" / \"Not quite — the green one holds.\"", Wired(&["result_line(*correct)", "if correct { \"Correct.\" }", "child(r.line)"])),
    e("UiMsg.QuizResult.correct_index", "Quiz", "Correct option turns green", Wired(&["Some((_, right, _)) if orig == *right"])),
    e("UiMsg.QuizResult.explanation", "Quiz", "Dim explanation line", Wired(&["explanation: expl.clone()", "if let Some(e) = r.explanation"])),
    e("ClientMsg.Advance", "Quiz", "\"Continue →\" button", Wired(&["msg: ClientMsg::Advance", "this.send(b.msg.clone())"])),
    // ── Glossary ──
    e("UiMsg.UpsertGlossary", "Glossary", "Chip strip above the input, replaced whole; a click opens the Glossary modal (This slice | Earned, terms paged newest first)", Wired(&["UiMsg::UpsertGlossary(g) => self.glossary = g", "this.open_modal(Modal::Glossary(0)", "fn view_glossary_detail"])),
    e("GlossaryView.trigger_words", "Glossary", "\"Say\" chips in the strip", Wired(&["chips: g.trigger_words.clone()", "g.chips.iter()"])),
    e("GlossaryView.say_this_not_that", "Glossary", "\"Not: / Say:\" pairs (Glossary modal)", Wired(&["g.say_this_not_that.iter().map(", "for (avoid, say) in d.swaps"])),
    e("GlossaryView.story", "Glossary", "\"Latest story\" (italic), under This slice in the Glossary modal", Wired(&["story: g.story.clone()", "if let Some(story) = d.story"])),
    e("GlossaryView.terms", "Glossary", "Earned terms with definitions (Glossary modal, newest first, Newer/Older pages); count on the strip's label", Wired(&["g.terms.iter()", "for e in d.terms"])),
    e("GlossaryEntry.term", "Glossary", "Term (bold)", Wired(&["format!(\"{}: \", e.term)"])),
    e("GlossaryEntry.definition", "Glossary", "Definition", Wired(&["e.definition.clone()"])),
    e("GlossaryEntry.avoid", "Glossary", "\"avoid: …\" line", Wired(&["e.avoid.join(\", \")"])),
    e("Swap.avoid", "Glossary", "\"Not:\" phrase", Wired(&["format!(\"“{}”\", s.avoid)"])),
    e("Swap.say", "Glossary", "\"Say:\" phrase", Wired(&["format!(\"“{}”\", s.say)"])),
    // ── Settings ──
    e("UiMsg.ConfigChanged", "Settings", "Settings modal values (⚙ or ⌘,: General · Assistant · Features · Terminal), terminal font, flag-gated buttons", Wired(&["UiMsg::ConfigChanged { config }"])),
    e("UiMsg.ConfigChanged.config", "Settings", "Stored for the Settings modal; flags copied for the dock buttons", Wired(&["self.config = config", "self.flags = config.flags.clone()", "t.set_config_font("])),
    e("UiMsg.Mode.reason", "Settings", "LLMs list status \"Tier 0 — <reason>\"", Wired(&["self.mode_reason = reason", "Some(r) => format!(\"Tier 0 — {r}\")"])),
    e("Flags.generative_aids", "Settings", "\"Generative aids\" toggle (Settings ▸ Features; a click writes the config file); any aid flag on shows aid cards", Wired(&["(\"Generative aids\".into()", "f.generative_aids ||"])),
    e("Flags.architecture_map", "Settings", "\"Architecture map\" toggle (Settings ▸ Features); gates \"Show map\"", Wired(&["(\"Architecture map\".into()", "if flags.architecture_map {"])),
    e("Flags.education", "Settings", "\"Education\" toggle (Settings ▸ Features); gates \"Practice\"", Wired(&["(\"Education\".into()", "flags.education && has_slice"])),
    e("Flags.probe_on_save", "Settings", "\"Run probe on save\" toggle (Settings ▸ Features), off by default; the daemon then runs the probe when a lesson file is saved", Wired(&["(\"Run probe on save\".into()"])),
    e("Flags.pair_mode", "Settings", "\"Pair mode\" toggle (Settings ▸ Features), off by default; also \"Pair: off\" under the Focus input", Wired(&["(\"Pair mode\".into()", "this.write_flag(\"pair_mode\", !on)"])),
    // ── Reference ──
    e("TasksView.refs", "Reference", "\"You'll need\" buttons in the task card, and \"For this lesson\" at the top of the Reference tab (header link, ⌘/ or View ▸ Search Reference; \"Open large\" makes it a window). They open the page beside the terminal", Wired(&["needs: t.refs.clone()", "child(\"You'll need\")", "Row::Heading(\"For this lesson\".into())", "MenuItem::action(\"Search Reference\", SearchReference)"])),
    e("TasksView.explain", "Reference", "Under the band's error excerpt: what the message means in one sentence, and \"Explain\", which opens the page", Wired(&["explain: t.explain.clone()", "if let Some(e) = &band.explain"])),
    e("RefLink.id", "Reference", "The page a link opens", Wired(&["let page = l.id.clone()"])),
    e("RefLink.title", "Reference", "The link's words", Wired(&["button(id, l.title.clone(), TEXT)"])),
    e("RefLink.note", "Reference", "The sentence beside \"Explain\"", Wired(&["e.note.clone().unwrap_or_default()"])),
    // ── Pair mode ──
    e("UiMsg.Pair", "Pair mode", "A small card under the task with the newest note; it waits there, never takes the keyboard and never opens anything", Wired(&["UiMsg::Pair { view }", ".children(self.pair_card(cx))"])),
    e("UiMsg.Pair.view", "Pair mode", "Kept whole; dismissing (×) is local to the app", Wired(&["self.pair = view", "this.s.pair_read = last"])),
    e("PairView.state", "Pair mode", "Words after \"Pair: on\" under the Focus input: watching, built-in tips only, quiet in this folder", Wired(&["match self.pair.state.as_str()", ".child(self.pair_switch(cx))"])),
    e("PairView.notes", "Pair mode", "‹ › between the notes that weren't dismissed", Wired(&["self.pair.notes.iter()", "\"pair-prev\""])),
    e("PairView.looks", "Pair mode", "\"3 looks, about 2400 tokens\" under the Focus input", Wired(&["self.pair.looks > 0"])),
    e("PairView.tokens", "Pair mode", "The same line", Wired(&["self.pair.tokens)"])),
    e("PairNote.id", "Pair mode", "Which note is shown and which were dismissed", Wired(&["n.id > self.pair_read"])),
    e("PairNote.by", "Pair mode", "\"Assistant\" (its colour) or \"Tip\" (built in)", Wired(&["n.by == \"assistant\""])),
    e("PairNote.text", "Pair mode", "The note", Wired(&["crate::markdown::render(&n.text"])),
    e("PairNote.page", "Pair mode", "A button to the reference page about it", Wired(&["self.page_link(\"pair-page\""])),
    // ── Not in the UI ──
    e("ClientMsg.Hello", "Connection", "Sent automatically on (re)connect", Wired(&["ClientMsg::Hello { role: \"ui\".into() }"])),
    e("ClientMsg.CmdEnd", "Terminal", "Probe/terminal results", Internal("sent by the zsh precmd hook / `symbiote run`, not the app")),
    e("ClientMsg.LspDiag", "Terminal", "Arrives back as TasksView.lsp_errors", Internal("sent by the Neovim plugin shim")),
    e("ClientMsg.Control", "Connection", "Config get/set over the socket", Internal("agents/CLI only; the Settings modal writes the config file in-process instead")),
    e("UiMsg.ControlResult", "Connection", "Control reply", Internal(CONTROL_ONLY)),
    e("UiMsg.ControlResult.req_id", "Connection", "Control reply", Internal(CONTROL_ONLY)),
    e("UiMsg.ControlResult.ok", "Connection", "Control reply", Internal(CONTROL_ONLY)),
    e("UiMsg.ControlResult.error", "Connection", "Control reply", Internal(CONTROL_ONLY)),
    e("UiMsg.ControlResult.config", "Connection", "Control reply", Internal(CONTROL_ONLY)),
];

/// Daemon slash commands: `"/xxx" =>` and `"/xxx" if …` match arms in daemon.rs.
fn slash_commands() -> Vec<String> {
    include_str!("../../core/src/daemon.rs")
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("\"/"))
        .filter_map(|l| {
            let name = l[1..].split('"').next()?;
            let rest = l[name.len() + 2..].trim_start();
            (rest.starts_with("=>") || rest.starts_with("if ")).then(|| name.to_string())
        })
        .collect()
}

/// App source minus `#[cfg(test)] mod tests { … }` blocks, `//` comment lines and this file.
fn app_source() -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "rs") && !p.ends_with("surface.rs")).collect();
    files.sort();
    files.iter().map(|p| strip_tests(&std::fs::read_to_string(p).unwrap())).collect::<Vec<_>>().join("\n")
}

// ponytail: brace counting ignores braces inside strings/chars; the "#[test]" assert below catches a miscount.
fn strip_tests(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find("#[cfg(test)]\nmod tests {") {
        out.push_str(&rest[..i]);
        let body = &rest[i..];
        let open = body.find('{').unwrap();
        let (mut depth, mut end) = (0, body.len());
        for (j, c) in body[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + j + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &body[end..];
    }
    out.push_str(rest);
    out.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

fn render_doc() -> String {
    let mut regions: Vec<&str> = vec![];
    for e in CATALOGUE {
        if !regions.contains(&e.region) {
            regions.push(e.region);
        }
    }
    let count = |f: fn(&Status) -> bool| CATALOGUE.iter().filter(|e| f(&e.status)).count();
    let mut s = String::from("# UX states: every surfaced feature\n\nGENERATED by crates/app/src/surface.rs — do not edit; UPDATE=1 cargo test -p symbiote-app surface to regenerate\n\n");
    s += &format!(
        "{} items. Wired: {}, internal: {}, known gap: {}. \"Wired\" means the code snippets listed in the catalogue are present in the app; a redesign that drops one fails `cargo test`.\n",
        CATALOGUE.len(),
        count(|s| matches!(s, Wired(_))),
        count(|s| matches!(s, Internal(_))),
        count(|s| matches!(s, Gap(_)))
    );
    for r in regions {
        s += &format!("\n## {r}\n\n| Item | User sees / does | Status |\n|---|---|---|\n");
        for e in CATALOGUE.iter().filter(|e| e.region == r) {
            let status = match &e.status {
                Wired(_) => "wired".to_string(),
                Internal(why) => format!("internal: {why}"),
                Gap(why) => format!("**known gap**: {why}"),
            };
            s += &format!("| `{}` | {} | {} |\n", e.key, e.sees.replace('|', "\\|"), status.replace('|', "\\|"));
        }
    }
    s
}

#[test]
fn surface_catalogue_matches_types_and_slash_commands() {
    let mut expected: Vec<String> = type_names().into_iter().map(String::from).collect();
    expected.extend(slash_commands().into_iter().map(|c| format!("Slash.{c}")));
    let keys: Vec<&str> = CATALOGUE.iter().map(|e| e.key).collect();
    let missing: Vec<_> = expected.iter().filter(|k| !keys.contains(&k.as_str())).collect();
    let extra: Vec<_> = keys.iter().filter(|k| !expected.iter().any(|x| x == *k)).collect();
    let mut dupes: Vec<_> = keys.iter().filter(|k| keys.iter().filter(|x| x == k).count() > 1).collect();
    dupes.dedup();
    assert!(missing.is_empty() && extra.is_empty() && dupes.is_empty(), "uncatalogued: {missing:?}; not in code: {extra:?}; duplicated: {dupes:?}");
    assert!(slash_commands().len() >= 7, "slash parser found too few arms: {:?}", slash_commands());
}

#[test]
fn surface_wired_features_are_still_in_the_app() {
    let src = app_source();
    assert!(!src.contains("#[test]"), "strip_tests left test code in the searched source");
    let lost: Vec<String> = CATALOGUE
        .iter()
        .flat_map(|e| match e.status {
            Wired(needles) => needles.iter().filter(|n| !src.contains(*n)).map(|n| format!("{} ({}): missing `{n}`", e.key, e.region)).collect(),
            _ => vec![],
        })
        .collect();
    assert!(lost.is_empty(), "surfaced features no longer wired in crates/app/src:\n{}", lost.join("\n"));
}

#[test]
fn surface_ux_states_doc_is_current() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/UX-STATES.md");
    let doc = render_doc();
    if std::env::var_os("UPDATE").is_some_and(|v| v == "1") {
        std::fs::write(path, &doc).unwrap();
        return;
    }
    let on_disk = std::fs::read_to_string(path).unwrap_or_default();
    assert!(on_disk == doc, "docs/UX-STATES.md is stale: run UPDATE=1 cargo test -p symbiote-app surface");
}
