//! Aid emission (ARCHITECTURE-NEXT "Aid emission", "Education triggers"): pull the optional
//! ```symbiote-aid block out of a Tier 1 reply, and build/parse `/drill` practice quizzes.
//! Pure functions. Errors are short fixed strings and never echo model payloads.

use crate::control::check_aid;
use crate::model::{Aid, Graph, Quiz};

const FENCE: &str = "```symbiote-aid";
const MAX_BLOCK: usize = 16 * 1024;

/// Appended to the Tier 1 system prompt only while `generative_aids` is on. The three examples
/// are checked by a test to parse and pass `check_aid`.
pub const AID_PROMPT_ADDENDUM: &str = r#"Optional pinned aid: you may end a reply with ONE fenced block tagged symbiote-aid holding one JSON object.
Use it only when a pinned helper beats prose (ordered steps, a practice question, a small flow diagram); otherwise omit it.
At most one per reply. It is removed from the Focus text and shown as a card in the right pane.
Drills are practice only: they never grade the learner and never complete a slice.
Limits: id <= 64 chars, title <= 120; steps <= 12 items of <= 400 chars; drill 2-6 options with answer_index in range; diagram <= 200 nodes and <= 400 edges.
Shapes, one per kind (keys exactly as shown):
```symbiote-aid
{"id":"run-tests","title":"Run the tests","kind":"steps","payload":["cargo test","Read the first error only"]}
```
```symbiote-aid
{"id":"own-1","title":"Ownership","kind":"drill","payload":{"question":"Which binding frees the String?","options":["The owner","Any borrower"],"answer_index":0,"explanation":"Drop runs when the owner goes out of scope."}}
```
```symbiote-aid
{"id":"flow","title":"Job flow","kind":"diagram","payload":{"nodes":[{"id":"p","label":"producer"},{"id":"q","label":"queue"}],"edges":[{"from":"p","to":"q","kind":"calls"}]}}
```"#;

/// Strips every ```symbiote-aid block from `reply` and parses only the first. Text with no
/// block comes back byte-identical and `None`.
pub fn extract(reply: &str) -> (String, Option<Result<Aid, String>>) {
    if !reply.lines().any(|l| l.trim_end() == FENCE) {
        return (reply.to_string(), None);
    }
    let mut out = String::with_capacity(reply.len());
    let mut first: Option<Result<Aid, String>> = None;
    let mut body: Option<String> = None; // Some while inside a block
    let mut after_block = false;
    for line in reply.split_inclusive('\n') {
        let t = line.trim_end();
        match body.as_mut() {
            None if t == FENCE => body = Some(String::new()),
            None => {
                // Tidy: don't stack blank lines where a block was cut out.
                if after_block && t.is_empty() && (out.is_empty() || out.ends_with("\n\n")) {
                    continue;
                }
                after_block = false;
                out.push_str(line);
            }
            Some(_) if t == "```" => {
                let b = body.take().unwrap_or_default();
                if first.is_none() {
                    first = Some(parse_block(&b));
                }
                after_block = true;
            }
            Some(b) => {
                // Only the first block is parsed; stop buffering just past the cap.
                if first.is_none() && b.len() <= MAX_BLOCK {
                    b.push_str(line);
                }
            }
        }
    }
    if body.is_some() && first.is_none() {
        first = Some(Err("unterminated".into()));
    }
    (out, first)
}

fn parse_block(b: &str) -> Result<Aid, String> {
    if b.len() > MAX_BLOCK {
        return Err("too large".into());
    }
    // serde errors quote offending values; report the class only.
    let aid: Aid = serde_json::from_str(b).map_err(|_| "malformed json".to_string())?;
    check_aid(&aid)?;
    Ok(aid)
}

/// `/drill` reply: a raw JSON object, or the first ```json fenced block.
pub fn parse_quiz(reply: &str) -> Result<Quiz, String> {
    let t = reply.trim();
    let json = if t.starts_with('{') { t } else { fenced_json(t).ok_or("no quiz json")? };
    let q: Quiz = serde_json::from_str(json).map_err(|_| "malformed quiz json".to_string())?;
    let len = |s: &str| s.chars().count();
    if !(2..=6).contains(&q.options.len()) || q.answer_index >= q.options.len() {
        return Err("quiz needs 2-6 options and an in-range answer".into());
    }
    if len(&q.question) > 300 || q.options.iter().any(|o| len(o) > 200) || q.explanation.as_deref().is_some_and(|e| len(e) > 400) {
        return Err("quiz question or option too long".into());
    }
    Ok(q)
}

/// `/diagram`: one concept Graph (education diagram). Static, ≤ 12 nodes so it stays legible.
pub fn parse_graph(reply: &str) -> Result<Graph, String> {
    let t = reply.trim();
    let json = if t.starts_with('{') { t } else { fenced_json(t).ok_or("no graph json")? };
    let g: Graph = serde_json::from_str(json).map_err(|_| "malformed graph json".to_string())?;
    if g.nodes.is_empty() || g.nodes.len() > 12 || g.edges.len() > 24 {
        return Err("graph needs 1-12 nodes and at most 24 edges".into());
    }
    let ids: std::collections::HashSet<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    if g.edges.iter().any(|e| !ids.contains(e.from.as_str()) || !ids.contains(e.to.as_str())) {
        return Err("edge refers to an unknown node".into());
    }
    if g.nodes.iter().any(|n| n.label.chars().count() > 40) || g.edges.iter().any(|e| e.kind.chars().count() > 24) {
        return Err("label too long".into());
    }
    Ok(g)
}

/// Topic is user text: same sanitising as `drill_prompt`.
pub fn diagram_prompt(topic: &str) -> String {
    let topic: String = topic.chars().filter(|c| *c != '`').map(|c| if c.is_control() { ' ' } else { c }).take(80).collect();
    let topic = topic.trim();
    format!(
        "Draw one small concept diagram on this topic: {topic}\n\
         Reply with exactly one JSON object and nothing else, shaped like \
         {{\"nodes\":[{{\"id\":\"a\",\"label\":\"...\"}}],\"edges\":[{{\"from\":\"a\",\"to\":\"b\",\"kind\":\"verb\"}}]}}\n\
         Rules: 3-8 nodes (max 12), labels <= 40 chars, edge kinds are short verbs (<= 24 chars), \
         every edge refers to node ids. Show how the pieces interact at runtime. Explanation only, never a grade."
    )
}

fn fenced_json(t: &str) -> Option<&str> {
    let rest = &t[t.find("```json")?..];
    let rest = &rest[rest.find('\n')? + 1..];
    Some(&rest[..rest.find("```")?])
}

/// Instruction for one practice Quiz on `topic`. The topic is user text: backticks dropped,
/// control chars (newlines) flattened to spaces, capped at 80 chars.
pub fn drill_prompt(topic: &str) -> String {
    let topic: String = topic.chars().filter(|c| *c != '`').map(|c| if c.is_control() { ' ' } else { c }).take(80).collect();
    let topic = topic.trim();
    format!(
        "Write one multiple-choice practice question on this topic: {topic}\n\
         Reply with exactly one JSON object and nothing else, shaped like \
         {{\"question\":\"...\",\"options\":[\"...\",\"...\"],\"answer_index\":0,\"explanation\":\"...\"}}\n\
         Rules: 2-6 options with exactly one correct answer and plausible distractors; answer_index is the \
         0-based index of the correct option; question <= 300 chars, each option <= 200 chars; explanation is \
         one or two short sentences. This is practice, not a grade."
    )
}

/// True when an assistant Steps card only restates the reply it came with (every step's words
/// already appear in the reply) — it would just push a useful card out of the dock.
pub fn repeats_reply(aid: &Aid, reply: &str) -> bool {
    let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase().replace('`', "");
    let r = norm(reply);
    match &aid.body {
        crate::model::AidBody::Steps(steps) => !steps.is_empty() && steps.iter().all(|st| r.contains(&norm(st))),
        _ => false,
    }
}
