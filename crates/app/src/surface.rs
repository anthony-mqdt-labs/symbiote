//! UI surface audit (docs/UX-EPIC-PREP.md Phase 0). Test-only: compiled under `#[cfg(test)]`.
//!
//! Every wire field/variant the app can receive or send, and every daemon slash command, has one
//! catalogue entry saying where the user meets it. Three checks keep the catalogue honest:
//! - `names!` destructures each type with no `..` / `_`, so a new field or variant is a compile
//!   error here until it is listed (and then a test failure until it is catalogued);
//! - each `Wired` needle must appear in app non-test source, so a redesign that drops a feature fails;
//! - `docs/UX-STATES.md` is rendered from the catalogue and must match (`UPDATE=1` rewrites it).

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
    let groups: [&[&str]; 24] = [
        names!(enum UiMsg { Mode, SetFocus, SetTasks, UpsertGlossary, PushQuiz, QuizResult, ConnectionStatus, TrackPicker, ConfigChanged, ControlResult, PushAid }),
        names!(variant UiMsg::Mode { llm_mode, offline, label, reason }),
        names!(variant UiMsg::SetFocus { text, busy }),
        names!(variant UiMsg::PushQuiz { quiz }),
        names!(variant UiMsg::QuizResult { quiz_id, correct, correct_index, explanation }),
        names!(variant UiMsg::ConnectionStatus { connected, error }),
        names!(variant UiMsg::TrackPicker { tracks, allow_custom, message }),
        names!(variant UiMsg::ConfigChanged { config }),
        names!(variant UiMsg::ControlResult { req_id, ok, error, config }),
        names!(variant UiMsg::PushAid { aid }),
        names!(struct TasksView { capstone, ring, ring_name, slice_id, goal, target_files, probe_cmd, probe_status, static_checks, steps, due_items, open_misconceptions, hint, stderr_pointer, lesson, anchor, notice, lsp_errors }),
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
        names!(enum ClientMsg { Hello, CmdEnd, Input, QuizAnswer, RunProbe, StartTrack, Advance, LspDiag, Control, ShowMap, Practice }),
        names!(variant ClientMsg::Practice { topic }),
        names!(struct Flags { generative_aids, architecture_map, education }),
    ];
    groups.concat()
}

pub(crate) enum Status {
    /// Exact snippets that must appear in app non-test source.
    Wired(&'static [&'static str]),
    /// Not a UI concern; why.
    Internal(&'static str),
    /// Exposed in code but not surfaced to the user today; why.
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
    e("UiMsg.Mode", "Header", "Tier pill: \"Tier 0\" (amber) or the model label (green)", Wired(&["UiMsg::Mode {"])),
    e("UiMsg.Mode.offline", "Header", "Pill colour; offline also disables the Focus input", Wired(&["self.offline = offline", "if self.offline {"])),
    e("UiMsg.Mode.label", "Header", "Pill text online; offline it fills the Focus region", Wired(&["self.mode_label.clone()"])),
    e("UiMsg.Mode.llm_mode", "Header", "Raw tier id", Internal("the app shows `label`, which names the same tier")),
    e("UiMsg.ConnectionStatus", "Header", "Amber line under Focus while the daemon is down", Wired(&["UiMsg::ConnectionStatus { connected, error }"])),
    e("UiMsg.ConnectionStatus.connected", "Header", "Line hidden once connected", Wired(&["if !self.connected {"])),
    e("UiMsg.ConnectionStatus.error", "Header", "Line text, else \"Starting the symbiote daemon…\"", Wired(&["self.conn_error.clone().unwrap_or_else"])),
    // ── Focus ──
    e("UiMsg.SetFocus", "Focus", "Focus card body (Markdown)", Wired(&["UiMsg::SetFocus {"])),
    e("UiMsg.SetFocus.text", "Focus", "Rendered Markdown answer/explanation", Wired(&["markdown: self.focus_text.clone()", "crate::markdown::render(&markdown"])),
    e("UiMsg.SetFocus.busy", "Focus", "\"…\" while the model is working", Wired(&["busy: self.focus_busy", "if busy {"])),
    e("ClientMsg.Input", "Focus", "Enter in the Focus input (Tier 1 only) sends the text or slash command", Wired(&["ClientMsg::Input { text }"])),
    e("Slash./hint", "Focus", "Hint card + model nudge; advertised in the input placeholder", Wired(&["/hint"])),
    e("Slash./wait-what", "Focus", "Jargon-free re-explanation; advertised in the placeholder", Wired(&["/wait-what"])),
    e("Slash./mock", "Focus", "One interview question, next input is graded; advertised in the placeholder", Wired(&["/mock"])),
    e("Slash./next", "Focus", "Park the slice and move on; advertised in the placeholder", Wired(&["/next"])),
    e("Slash./retro", "Focus", "Environment-improvement snippets; advertised in the placeholder", Wired(&["/retro"])),
    e("Slash./drill", "Focus", "`/drill [topic]`: practice drill aid; advertised in the placeholder", Wired(&["/drill"])),
    e("Slash./diagram", "Focus", "`/diagram [topic]`: concept diagram aid (education flag only); advertised in the placeholder", Wired(&["/diagram"])),
    // ── Track picker ──
    e("UiMsg.TrackPicker", "Track picker", "\"Pick a track\" card replaces the Task card", Wired(&["UiMsg::TrackPicker { tracks, allow_custom, message }", "fn picker_card"])),
    e("UiMsg.TrackPicker.tracks", "Track picker", "One clickable row per track", Wired(&["tracks.iter().map(|t| TrackRow", "for (i, t) in v.tracks.iter().enumerate()"])),
    e("UiMsg.TrackPicker.allow_custom", "Track picker", "\"Or describe what you want to build…\" line", Wired(&["allow_custom.then_some(", "if let Some(h) = v.custom_hint"])),
    e("UiMsg.TrackPicker.message", "Track picker", "Amber message above the list", Wired(&["message: message.clone()", "if let Some(m) = &v.message"])),
    e("TrackInfo.id", "Track picker", "Click a row: starts that track", Wired(&["ClientMsg::StartTrack { track: t.id.clone() }", "let msg = t.start.clone()"])),
    e("TrackInfo.title", "Track picker", "Row title (bold)", Wired(&["t.title.clone()"])),
    e("TrackInfo.capstone_goal", "Track picker", "Row subtitle", Wired(&["t.capstone_goal.clone()"])),
    e("TrackInfo.recommended", "Track picker", "\"Recommended\" pill + accent border", Wired(&["t.recommended.then("])),
    e("ClientMsg.StartTrack", "Track picker", "Sent by a track-row click", Wired(&["ClientMsg::StartTrack {"])),
    // ── Task card ──
    e("UiMsg.SetTasks", "Task card", "Task List card (replaces the picker)", Wired(&["UiMsg::SetTasks(t)"])),
    e("TasksView.capstone", "Task card", "\"Ring N · name — capstone\" line", Wired(&["t.ring, t.ring_name, t.capstone"])),
    e("TasksView.ring", "Task card", "Ring number in that line", Wired(&["t.ring, t.ring_name, t.capstone"])),
    e("TasksView.ring_name", "Task card", "Ring name in that line", Wired(&["t.ring, t.ring_name, t.capstone"])),
    e("TasksView.slice_id", "Task card", "\"slice · goal\" title; empty hides the slice block and Practice", Wired(&["t.slice_id, t.goal", "!t.slice_id.is_empty()"])),
    e("TasksView.goal", "Task card", "Goal in the slice title", Wired(&["t.slice_id, t.goal"])),
    e("TasksView.target_files", "Task card", "\"files: …\" line", Wired(&["t.target_files.join(\", \")"])),
    e("TasksView.probe_cmd", "Task card", "Probe command with \"Run in terminal\" and \"Copy\"", Wired(&["probe_cmd: t.probe_cmd.clone()", "let probe = s.probe_cmd.clone()", "t.type_command(&probe"])),
    e("TasksView.probe_status", "Task card", "GREEN/RED/RUNNING/VERIFYING pill; drives the quiz pointer", Wired(&["match t.probe_status.as_str()", "quiz_pointer(&t.probe_status"])),
    e("TasksView.static_checks", "Task card", "One row per static check", Wired(&["t.static_checks.iter()", "s.checks.iter().enumerate()"])),
    e("TasksView.steps", "Task card", "Step list: ✓ done, ▸ next, ○ later", Wired(&["t.steps.iter().enumerate()", "for st in &s.steps"])),
    e("TasksView.due_items", "Task card", "\"N reviews due\"", Wired(&["review_line(t.due_items, t.open_misconceptions)"])),
    e("TasksView.open_misconceptions", "Task card", "\"N misconceptions to revisit\"", Wired(&["review_line(t.due_items, t.open_misconceptions)"])),
    e("TasksView.hint", "Task card", "Amber HINT box", Wired(&["hint: t.hint.clone()", "if let Some(h) = t.hint"])),
    e("TasksView.stderr_pointer", "Task card", "Monospace error excerpt", Wired(&["stderr_pointer: t.stderr_pointer.clone()", "if let Some(p) = &t.stderr_pointer"])),
    e("TasksView.lesson", "Task card", "SHAPE block (Tier 0 lesson)", Wired(&["lesson: t.lesson.clone()", "if let Some(l) = &t.lesson"])),
    e("TasksView.anchor", "Task card", "Accent-bordered anchor box at the top", Wired(&["anchor: t.anchor.as_ref()", "if let Some(a) = t.anchor"])),
    e("TasksView.notice", "Task card", "Amber notice line", Wired(&["notice: t.notice.clone()", "if let Some(n) = t.notice"])),
    e("TasksView.lsp_errors", "Task card", "\"nvim lsp · …\" lines", Wired(&["t.lsp_errors.iter().map(", "for e in t.lsp_errors"])),
    e("Step.text", "Task card", "Step text (inline Markdown)", Wired(&["text: s.text.clone()", "crate::markdown::styled(&st.text"])),
    e("Step.done", "Task card", "✓ and dimmed when done", Wired(&["if s.done {"])),
    e("CheckStatus.cmd", "Task card", "Friendly check label; raw command on Copy", Wired(&["check_label(&ch.cmd)", "copy: ch.cmd.clone()", "copy_button((\"copy-check\", i), ch.copy.clone(), cx)"])),
    e("CheckStatus.status", "Task card", "pass/fail/running/pending, coloured", Wired(&["ch.status.as_str()"])),
    e("CheckStatus.output_head", "Task card", "First 6 output lines under a check", Wired(&["ch.output_head.lines()"])),
    e("ClientMsg.RunProbe", "Task card", "\"Run probe\" button", Wired(&["msg: ClientMsg::RunProbe", "this.send(msg.clone())"])),
    e("ClientMsg.ShowMap", "Task card", "\"Show map\" button (architecture_map flag)", Wired(&["(\"Show map\", ClientMsg::ShowMap)", "this.send(msg.clone())"])),
    e("ClientMsg.Practice", "Task card", "\"Practice\" button (education flag, active slice; \"Working…\" until the aid lands). Topic only via /drill", Wired(&["(\"Practice\", ClientMsg::Practice { topic: None })", "this.send(msg.clone())", "self.practice_btn.waiting("])),
    e("ClientMsg.Practice.topic", "Task card", "Practice on a chosen topic", Gap("the Practice button always sends `topic: None`; a topic is reachable only by typing `/drill <topic>` in Tier 1 (Focus input is disabled in Tier 0)")),
    // ── Aids ──
    e("UiMsg.PushAid", "Aids", "Pinned card under the Task card; \"Pinned: <title> ↓\" notice", Wired(&["UiMsg::PushAid { aid }"])),
    e("UiMsg.PushAid.aid", "Aids", "Card content; max 3 pinned", Wired(&["self.aids.push(aid)"])),
    e("Aid.id", "Aids", "\"×\" dismisses by id; same id replaces in place", Wired(&["id: p.aid.id.clone()", "this.s.aids.dismiss(&id)"])),
    e("Aid.title", "Aids", "Card title; \"(assistant)\" suffix adds the may-be-wrong note", Wired(&["title: p.aid.title.clone()", "card_title(&p.title)", "aid.title.ends_with(\"(assistant)\")"])),
    e("Aid.body", "Aids", "Card body by kind", Wired(&["match &p.aid.body"])),
    e("AidBody.Steps", "Aids", "Numbered steps", Wired(&["AidBody::Steps(steps) =>"])),
    e("AidBody.Drill", "Aids", "Practice drill: \"practice\" pill, local answer only", Wired(&["AidBody::Drill(q) =>", "PRACTICE_NOTE"])),
    e("AidBody.Diagram", "Aids", "Node-link diagram; text fallback when too big", Wired(&["AidBody::Diagram(g) =>", "diagram_view(&l)"])),
    e("Quiz.question", "Aids", "Drill question (bold)", Wired(&["q.question.clone()"])),
    e("Quiz.options", "Aids", "Shuffled clickable options", Wired(&["q.options[orig].clone()"])),
    e("Quiz.answer_index", "Aids", "Green option after answering", Wired(&["orig == q.answer_index"])),
    e("Quiz.explanation", "Aids", "Explanation after answering", Wired(&["explanation: q.explanation.clone()", "if let Some(e) = r.explanation"])),
    // ── Quiz ──
    e("UiMsg.PushQuiz", "Quiz", "Graded quiz card (None removes it)", Wired(&["UiMsg::PushQuiz { quiz }", "fn quiz_card"])),
    e("UiMsg.PushQuiz.quiz", "Quiz", "Same id keeps order and answer across reconnects", Wired(&["prev.quiz.id == q.id"])),
    e("QuizView.id", "Quiz", "Sent back with the answer", Wired(&["let id = q.quiz.id.clone()"])),
    e("QuizView.kind", "Quiz", "Card title: Drill / Review / Warmup", Wired(&["match q.quiz.kind.as_str()"])),
    e("QuizView.prompt", "Quiz", "\"Do:\" row", Wired(&["prompt: q.quiz.prompt.clone()", "if let Some(p) = q.prompt"])),
    e("QuizView.question", "Quiz", "Question (bold)", Wired(&["q.quiz.question.clone()"])),
    e("QuizView.options", "Quiz", "Shuffled clickable options", Wired(&["q.quiz.options[orig]"])),
    e("QuizView.concept", "Quiz", "\"concept · …\" line", Wired(&["format!(\"concept · {}\", q.quiz.concept)"])),
    e("ClientMsg.QuizAnswer", "Quiz", "Click an option (once)", Wired(&["ClientMsg::QuizAnswer { quiz_id: id.clone(), choice: orig }"])),
    e("UiMsg.QuizResult", "Quiz", "Marks the answer; shows \"Continue →\"", Wired(&["UiMsg::QuizResult { quiz_id, correct, correct_index, explanation }"])),
    e("UiMsg.QuizResult.quiz_id", "Quiz", "Ignored unless it matches the shown quiz", Wired(&["q.quiz.id == quiz_id"])),
    e("UiMsg.QuizResult.correct", "Quiz", "\"Correct.\" / \"Not quite — the green one holds.\"", Wired(&["result_line(*correct)", "if correct { \"Correct.\" }", "child(r.line)"])),
    e("UiMsg.QuizResult.correct_index", "Quiz", "Correct option turns green", Wired(&["Some((_, right, _)) if orig == *right"])),
    e("UiMsg.QuizResult.explanation", "Quiz", "Dim explanation line", Wired(&["explanation: expl.clone()", "if let Some(e) = r.explanation"])),
    e("ClientMsg.Advance", "Quiz", "\"Continue →\" button", Wired(&["msg: ClientMsg::Advance", "this.send(b.msg.clone())"])),
    // ── Glossary ──
    e("UiMsg.UpsertGlossary", "Glossary", "Glossary & Speech card, replaced whole", Wired(&["UiMsg::UpsertGlossary(g) => self.glossary = g"])),
    e("GlossaryView.trigger_words", "Glossary", "\"This slice\" word pills", Wired(&["trigger_words: g.trigger_words.clone()", "g.trigger_words.iter()"])),
    e("GlossaryView.say_this_not_that", "Glossary", "\"Not: / Say:\" pairs", Wired(&["g.say_this_not_that.iter().map(", "for (avoid, say) in g.swaps"])),
    e("GlossaryView.story", "Glossary", "\"Latest story\" (italic), under Earned", Wired(&["story: g.story.clone()", "if let Some(story) = g.story"])),
    e("GlossaryView.terms", "Glossary", "Earned terms with definitions", Wired(&["g.terms.iter()", "for e in g.terms"])),
    e("GlossaryEntry.term", "Glossary", "Term (bold)", Wired(&["format!(\"{}: \", e.term)"])),
    e("GlossaryEntry.definition", "Glossary", "Definition", Wired(&["e.definition.clone()"])),
    e("GlossaryEntry.avoid", "Glossary", "\"avoid: …\" line", Wired(&["e.avoid.join(\", \")"])),
    e("Swap.avoid", "Glossary", "\"Not:\" phrase", Wired(&["format!(\"“{}”\", s.avoid)"])),
    e("Swap.say", "Glossary", "\"Say:\" phrase", Wired(&["format!(\"“{}”\", s.say)"])),
    // ── Settings ──
    e("UiMsg.ConfigChanged", "Settings", "Settings card values, terminal font, flag-gated buttons", Wired(&["UiMsg::ConfigChanged { config }"])),
    e("UiMsg.ConfigChanged.config", "Settings", "Stored for the card; flags copied for the Task card", Wired(&["self.config = config", "self.flags = config.flags.clone()", "t.set_config_font("])),
    e("UiMsg.Mode.reason", "Settings", "LLMs list status \"Tier 0 — <reason>\"", Wired(&["self.mode_reason = reason", "Some(r) => format!(\"Tier 0 — {r}\")"])),
    e("Flags.generative_aids", "Settings", "\"Generative aids\" on/off row; any aid flag on shows aid cards", Wired(&["(\"Generative aids\".into()", "f.generative_aids ||"])),
    e("Flags.architecture_map", "Settings", "\"Architecture map\" row; gates \"Show map\"", Wired(&["(\"Architecture map\".into()", "if flags.architecture_map {"])),
    e("Flags.education", "Settings", "\"Education\" row; gates \"Practice\"", Wired(&["(\"Education\".into()", "flags.education && has_slice"])),
    // ── Not in the UI ──
    e("ClientMsg.Hello", "Connection", "Sent automatically on (re)connect", Wired(&["ClientMsg::Hello { role: \"ui\".into() }"])),
    e("ClientMsg.CmdEnd", "Terminal", "Probe/terminal results", Internal("sent by the zsh precmd hook / `symbiote run`, not the app")),
    e("ClientMsg.LspDiag", "Terminal", "Arrives back as TasksView.lsp_errors", Internal("sent by the Neovim plugin shim")),
    e("ClientMsg.Control", "Connection", "Config get/set over the socket", Internal("agents/CLI only; the Settings card writes the config file in-process instead")),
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
