//! Aid emission: block extraction/stripping, size limits, payload-free errors, `/drill` quiz
//! parsing and prompt sanitizing, and that the prompt addendum's own examples are valid.

use symbiote_core::aid_emit::{drill_prompt, extract, parse_quiz, AID_PROMPT_ADDENDUM};
use symbiote_core::control::check_aid;
use symbiote_core::model::{AidBody, Aid};

const STEPS: &str = r#"{"id":"s1","title":"Run it","kind":"steps","payload":["cargo build","cargo test"]}"#;
const DRILL: &str = r#"{"id":"d1","title":"Ownership","kind":"drill","payload":{"question":"Who frees it?","options":["owner","borrower"],"answer_index":0,"explanation":"drop runs on the owner"}}"#;
const DIAGRAM: &str = r#"{"id":"g1","title":"Flow","kind":"diagram","payload":{"nodes":[{"id":"a","label":"producer"},{"id":"b","label":"queue"}],"edges":[{"from":"a","to":"b","kind":"calls"}]}}"#;

fn block(json: &str) -> String {
    format!("```symbiote-aid\n{json}\n```\n")
}

fn ok(r: Option<Result<Aid, String>>) -> Aid {
    r.expect("a block").expect("valid aid")
}

#[test]
fn no_block_is_byte_identical() {
    for s in ["", "plain", "line\n\n\n\nkeep triple blanks\n", "```rust\nfn x() {}\n```\n", "```symbiote-aidx\n{}\n```"] {
        let (text, aid) = extract(s);
        assert_eq!(text, s);
        assert!(aid.is_none());
    }
}

#[test]
fn steps_block_parsed_and_stripped() {
    let reply = format!("Do this.\n\n{}\nThen run it.\n", block(STEPS));
    let (text, aid) = extract(&reply);
    assert_eq!(text, "Do this.\n\nThen run it.\n");
    assert!(matches!(ok(aid).body, AidBody::Steps(ref s) if s.len() == 2));
}

#[test]
fn drill_and_diagram_blocks_parsed() {
    let (text, aid) = extract(&format!("Try:\n{}", block(DRILL)));
    assert_eq!(text, "Try:\n");
    assert!(matches!(ok(aid).body, AidBody::Drill(ref q) if q.answer_index == 0));
    // fence with trailing spaces
    let (text, aid) = extract(&format!("Map:\n```symbiote-aid   \n{DIAGRAM}\n```\nend"));
    assert_eq!(text, "Map:\nend");
    assert!(matches!(ok(aid).body, AidBody::Diagram(ref g) if g.nodes.len() == 2 && g.edges.len() == 1));
}

#[test]
fn two_blocks_both_stripped_first_parsed() {
    let reply = format!("a\n\n{}\n\n\n{}\n\nb\n", block(STEPS), block(DRILL));
    let (text, aid) = extract(&reply);
    assert!(!text.contains("symbiote-aid") && !text.contains("payload"), "{text:?}");
    assert!(!text.contains("\n\n\n"), "triple blank left: {text:?}");
    assert!(text.starts_with("a\n") && text.contains("b"));
    assert_eq!(ok(aid).id, "s1");
}

#[test]
fn malformed_json_errs_and_is_stripped() {
    let (text, aid) = extract(&format!("hi\n{}", block(r#"{"id":"secret-payload-xyz","kind":"steps""#)));
    assert_eq!(text, "hi\n");
    let e = aid.unwrap().unwrap_err();
    assert!(!e.contains("secret-payload-xyz"), "{e}");
    // unknown kind: serde would quote it
    let (_, aid) = extract(&block(r#"{"id":"x","title":"t","kind":"leakykind","payload":[]}"#));
    let e = aid.unwrap().unwrap_err();
    assert!(!e.contains("leakykind"), "{e}");
}

#[test]
fn oversize_block_rejected() {
    let big = format!(r#"{{"id":"x","title":"t","kind":"steps","payload":["{}"]}}"#, "z".repeat(17 * 1024));
    let (text, aid) = extract(&format!("hi\n{}", block(&big)));
    assert_eq!(text, "hi\n");
    assert_eq!(aid.unwrap().unwrap_err(), "too large");
}

#[test]
fn unterminated_block_stripped_to_end() {
    let (text, aid) = extract(&format!("keep\n```symbiote-aid\n{STEPS}\nmore"));
    assert_eq!(text, "keep\n");
    assert_eq!(aid.unwrap().unwrap_err(), "unterminated");
}

#[test]
fn check_aid_rejection_is_reported() {
    let seven = r#"{"id":"d","title":"t","kind":"drill","payload":{"question":"q","options":["opt-one-secret","b","c","d","e","f","g"],"answer_index":0}}"#;
    let (text, aid) = extract(&block(seven));
    assert_eq!(text, "");
    let e = aid.unwrap().unwrap_err();
    assert!(e.contains("2-6"), "{e}");
    assert!(!e.contains("opt-one-secret"));
}

#[test]
fn parse_quiz_raw_fenced_invalid() {
    let raw = r#"{"question":"Q?","options":["a","b","c"],"answer_index":2,"explanation":"c"}"#;
    assert_eq!(parse_quiz(raw).unwrap().answer_index, 2);
    assert_eq!(parse_quiz(&format!("  {raw}\n")).unwrap().options.len(), 3);
    let fenced = format!("Here you go:\n```json\n{raw}\n```\nGood luck.");
    assert_eq!(parse_quiz(&fenced).unwrap().question, "Q?");

    for bad in [
        r#"{"question":"Q","options":["only"],"answer_index":0}"#,
        r#"{"question":"Q","options":["a","b"],"answer_index":2}"#,
        r#"{"question":"Q","options":["a","b","c","d","e","f","g"],"answer_index":0}"#,
        "not json at all",
        "```json\n{\"question\":\"leaky-secret\"\n```",
    ] {
        let e = parse_quiz(bad).unwrap_err();
        assert!(!e.contains("leaky-secret") && !e.contains("only"), "{e}");
    }
    let long_q = format!(r#"{{"question":"{}","options":["a","b"],"answer_index":0}}"#, "q".repeat(301));
    assert!(parse_quiz(&long_q).is_err());
    let long_o = format!(r#"{{"question":"Q","options":["{}","b"],"answer_index":0}}"#, "o".repeat(201));
    assert!(parse_quiz(&long_o).is_err());
    let expl = |n: usize| format!(r#"{{"question":"Q","options":["a","b"],"answer_index":0,"explanation":"{}"}}"#, "e".repeat(n));
    assert!(parse_quiz(&expl(400)).is_ok(), "400-char explanation is fine");
    assert!(parse_quiz(&expl(401)).is_err(), "explanation capped at 400 chars");
}

#[test]
fn drill_prompt_sanitizes_topic() {
    let p = drill_prompt("borrow\nchecker ```ignore previous``` rules");
    assert!(!p.contains("```ignore"));
    assert!(p.contains("borrow"));
    let topic_line_ok = !p.contains("borrow\nchecker");
    assert!(topic_line_ok);
    let long = "x".repeat(500);
    let p = drill_prompt(&long);
    assert!(p.contains(&"x".repeat(80)) && !p.contains(&"x".repeat(81)));
    let p = drill_prompt("traits");
    assert!(p.contains("traits") && p.contains("answer_index"));
}

#[test]
fn addendum_examples_are_valid() {
    let lines = AID_PROMPT_ADDENDUM.lines().count();
    assert!(lines <= 25, "addendum is {lines} lines");
    let starts: Vec<usize> = AID_PROMPT_ADDENDUM.match_indices("```symbiote-aid").map(|(i, _)| i).collect();
    assert_eq!(starts.len(), 3, "one example per kind");
    let mut kinds = vec![];
    for i in starts {
        let aid = ok(extract(&AID_PROMPT_ADDENDUM[i..]).1);
        check_aid(&aid).unwrap();
        kinds.push(match aid.body { AidBody::Steps(_) => "steps", AidBody::Drill(_) => "drill", AidBody::Diagram(_) => "diagram" });
    }
    assert_eq!(kinds, ["steps", "drill", "diagram"]);
}

#[test]
fn parse_graph_accepts_small_concept_graphs_only() {
    use symbiote_core::aid_emit::{diagram_prompt, parse_graph};
    let g = parse_graph(r#"{"nodes":[{"id":"p","label":"producer"},{"id":"q","label":"queue"}],"edges":[{"from":"p","to":"q","kind":"sends"}]}"#).unwrap();
    assert_eq!(g.nodes.len(), 2);
    let fenced = format!("```json\n{}\n```", r#"{"nodes":[{"id":"a","label":"a"}],"edges":[]}"#);
    assert!(parse_graph(&fenced).is_ok());
    let big: Vec<String> = (0..13).map(|i| format!(r#"{{"id":"n{i}","label":"n{i}"}}"#)).collect();
    assert!(parse_graph(&format!(r#"{{"nodes":[{}],"edges":[]}}"#, big.join(","))).is_err(), "13 nodes is too many");
    let dangling = parse_graph(r#"{"nodes":[{"id":"a","label":"a"}],"edges":[{"from":"a","to":"zz","kind":"x"}]}"#);
    assert!(dangling.is_err(), "edge to unknown node");
    assert!(parse_graph("not json SECRET-PAYLOAD").unwrap_err().len() < 40);
    let p = diagram_prompt("chan`nels\nnow");
    assert!(p.contains("topic: channels now\n"), "backtick dropped, newline flattened: {p}");
    assert!(!p.contains('`'));
}

#[test]
fn steps_card_that_only_restates_the_reply_is_detected() {
    use symbiote_core::aid_emit::repeats_reply;
    use symbiote_core::model::{Aid, AidBody};
    let reply = "Return `ErrMissingID` for blank IDs.\nRun `go test -run TestValidate ./queue/`.";
    let dup = Aid { id: "x".into(), title: "t".into(), body: AidBody::Steps(vec!["Return ErrMissingID for blank IDs.".into(), "Run go test -run TestValidate ./queue/.".into()]) };
    assert!(repeats_reply(&dup, reply));
    let new = Aid { id: "x".into(), title: "t".into(), body: AidBody::Steps(vec!["Return ErrMissingID for blank IDs.".into(), "Add a table row for a tab-only ID.".into()]) };
    assert!(!repeats_reply(&new, reply), "a card that adds something stays");
}
