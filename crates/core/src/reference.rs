//! The reference library: short pages about the languages, tools, systems and habits a project
//! needs. One Markdown file per shelf in `reference/`; nothing here needs a model or a network.
//!
//! ```text
//! # Go                                   the shelf's title
//! > Small language, sharp edges.         its one-line description
//! # Concurrency                          a section in its table of contents
//! ## select {#select}                    a page; its id is `go/select`
//! keys: promise race, wait for first     other words people search for
//! see: go/channels, go/context           related pages
//! docs: Go spec https://go.dev/ref/spec  official sources (repeatable)
//!
//! body: the Markdown subset of the app's `markdown.rs`
//! ```
//!
//! `lessons.toml` lists the pages each lesson needs; `errors.toml` turns a compiler or shell
//! message into one plain sentence and a page. In a code block a line that starts with `//# ` is
//! compiled by `scripts/check-reference.py` but never shown.

use crate::model::RefLink;
use crate::util::log;
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The shelves in the order they are listed. A file that isn't here goes last.
const ORDER: [&str; 10] = ["craft", "go", "rust", "ts", "tools", "os", "net", "api", "cs", "data"];

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub about: String,
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Page {
    /// `go/select`
    pub id: String,
    pub title: String,
    pub section: String,
    pub keys: Vec<String>,
    pub see: Vec<String>,
    /// (title, url)
    pub docs: Vec<(String, String)>,
    /// As written, with the hidden `//# ` lines (`shown` drops them).
    pub body: String,
}

impl Page {
    pub fn shown(&self) -> String {
        self.body.lines().filter(|l| !is_hidden(l)).collect::<Vec<_>>().join("\n")
    }

    pub fn link(&self, note: Option<String>) -> RefLink {
        RefLink { id: self.id.clone(), title: self.title.clone(), note }
    }
}

pub fn is_hidden(line: &str) -> bool {
    line.trim_start().starts_with("//#")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleDef {
    /// Regex, matched line by line.
    find: String,
    page: String,
    /// One plain sentence; `$1` is the first group.
    say: String,
    /// A real message this must recognise (checked by a test).
    #[cfg_attr(not(test), allow(dead_code))]
    example: String,
}

#[derive(Deserialize)]
struct RuleFile {
    rule: Vec<RuleDef>,
}

struct Rule {
    find: Regex,
    def: RuleDef,
}

pub struct Library {
    pub shelves: Vec<Shelf>,
    lessons: BTreeMap<String, Vec<String>>,
    rules: Vec<Rule>,
    index: Vec<Entry>,
    /// Word → number of pages that hold it.
    df: HashMap<String, usize>,
}

/// One page as the search sees it: word → weight.
struct Entry {
    at: (usize, usize),
    words: HashMap<String, f32>,
    /// Title and search words, for whole-phrase matches.
    names: String,
}

/// `$SYMBIOTE_REFERENCE`, else the bundle's, else the repo's `reference/`.
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SYMBIOTE_REFERENCE") {
        return PathBuf::from(d);
    }
    crate::util::running_bundle_resources()
        .map(|r| r.join("reference"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference")))
}

/// The library, read once per process.
pub fn library() -> &'static Library {
    static LIB: OnceLock<Library> = OnceLock::new();
    LIB.get_or_init(|| {
        let start = std::time::Instant::now();
        let (lib, problems) = Library::load(&dir());
        for p in &problems {
            log("warn", "reference_skipped", json!({"error_type": "parse", "message": p}));
        }
        log("info", "reference_loaded", json!({"shelves": lib.shelves.len(), "pages": lib.pages().count(), "problems": problems.len(), "ms": start.elapsed().as_millis() as u64}));
        lib
    })
}

fn parse_shelf(id: &str, text: &str) -> Result<Shelf, String> {
    let mut shelf = Shelf { id: id.into(), title: String::new(), about: String::new(), pages: vec![] };
    let (mut section, mut in_code, mut in_head) = (String::new(), false, false);
    for (n, line) in text.lines().enumerate() {
        let at = |what: &str| format!("{id}.md:{}: {what}", n + 1);
        if line.starts_with("```") {
            in_code = !in_code;
        }
        if !in_code {
            if let Some(t) = line.strip_prefix("# ") {
                if shelf.title.is_empty() {
                    shelf.title = t.trim().into();
                } else {
                    section = t.trim().into();
                }
                continue;
            }
            if let Some(t) = line.strip_prefix("## ") {
                let (title, slug) = t.trim().strip_suffix('}').and_then(|t| t.rsplit_once(" {#")).ok_or_else(|| at("a page needs an id: ## Title {#id}"))?;
                shelf.pages.push(Page { id: format!("{id}/{slug}"), title: title.into(), section: section.clone(), ..Default::default() });
                in_head = true;
                continue;
            }
        }
        let Some(page) = shelf.pages.last_mut() else {
            if let Some(a) = line.strip_prefix("> ") {
                shelf.about = a.trim().into();
            }
            continue;
        };
        if in_head && line.trim().is_empty() {
            in_head = false;
        } else if in_head {
            let (key, value) = line.split_once(": ").ok_or_else(|| at("expected key: value, or an empty line"))?;
            let list = || value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
            match key {
                "keys" => page.keys.extend(list()),
                "see" => page.see.extend(list()),
                "docs" => {
                    let (title, url) = value.trim().rsplit_once(' ').ok_or_else(|| at("docs: Title https://…"))?;
                    page.docs.push((title.into(), url.into()));
                }
                _ => return Err(at("unknown key")),
            }
        } else {
            page.body.push_str(line);
            page.body.push('\n');
        }
    }
    for p in &mut shelf.pages {
        p.body = p.body.trim().to_string();
    }
    if shelf.title.is_empty() || shelf.pages.is_empty() {
        return Err(format!("{id}.md: needs a title and at least one page"));
    }
    Ok(shelf)
}

/// Lowercase words. `c++`, `go.mod` and `try_send` also count as their parts.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// Words that say nothing about the topic of a question.
const STOP: &[&str] = &[
    "a", "an", "the", "is", "are", "do", "does", "i", "to", "of", "in", "on", "it", "how", "what", "why", "when", "my", "me", "and", "or", "for", "with", "can", "should", "you", "be", "this", "that", "if",
    "from", "use", "using", "work", "s", "t", "way", "between", "there",
];

impl Library {
    /// Everything that parses, and what did not.
    pub fn load(dir: &Path) -> (Library, Vec<String>) {
        let mut problems = vec![];
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .map(|d| d.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".md")).filter(|n| *n != "README").map(String::from)).collect())
            .unwrap_or_default();
        files.sort_by_key(|f| (ORDER.iter().position(|o| o == f).unwrap_or(ORDER.len()), f.clone()));
        let mut shelves = vec![];
        for id in files {
            match read(&format!("{id}.md")).and_then(|t| parse_shelf(&id, &t)) {
                Ok(s) => shelves.push(s),
                Err(e) => problems.push(e),
            }
        }
        let lessons = read("lessons.toml").and_then(|t| toml::from_str(&t).map_err(|e| format!("lessons.toml: {e}"))).unwrap_or_else(|e| {
            problems.push(e);
            BTreeMap::new()
        });
        let defs = read("errors.toml").and_then(|t| toml::from_str::<RuleFile>(&t).map_err(|e| format!("errors.toml: {e}"))).map(|f| f.rule).unwrap_or_else(|e| {
            problems.push(e);
            vec![]
        });
        let mut rules = vec![];
        for def in defs {
            match Regex::new(&def.find) {
                Ok(find) => rules.push(Rule { find, def }),
                Err(e) => problems.push(format!("errors.toml: {e}")),
            }
        }
        let (index, df) = build_index(&shelves);
        (Library { shelves, lessons, rules, index, df }, problems)
    }

    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.shelves.iter().flat_map(|s| &s.pages)
    }

    pub fn page(&self, id: &str) -> Option<&Page> {
        self.pages().find(|p| p.id == id)
    }

    pub fn shelf(&self, id: &str) -> Option<&Shelf> {
        self.shelves.iter().find(|s| s.id == id)
    }

    /// The pages a lesson needs, in reading order.
    pub fn for_lesson(&self, track: &str, slice: &str) -> Vec<RefLink> {
        self.lessons.get(&format!("{track}/{slice}")).into_iter().flatten().filter_map(|id| self.page(id)).map(|p| p.link(None)).collect()
    }

    /// The first rule that recognises a line of `output`, as a sentence and a page. Rules are in
    /// order of precision, so the earliest rule wins, not the earliest line.
    pub fn explain(&self, output: &str) -> Option<RefLink> {
        self.rules.iter().find_map(|r| {
            let c = output.lines().find_map(|l| r.find.captures(l))?;
            let mut say = String::new();
            c.expand(&r.def.say, &mut say);
            Some(self.page(&r.def.page)?.link(Some(say)))
        })
    }

    /// Pages that match `query`, best first. `near` (a shelf id) breaks ties towards the
    /// language in use. Rare words count for more; a word that matches nothing is retried as a
    /// prefix, then as a one-letter typo.
    pub fn search(&self, query: &str, near: Option<&str>, limit: usize) -> Vec<&Page> {
        let mut q: Vec<String> = words(query).filter(|w| !STOP.contains(&w.as_str())).collect();
        if q.is_empty() {
            q = words(query).collect();
        }
        if q.is_empty() {
            return vec![];
        }
        let phrase = words(query).collect::<Vec<_>>().join(" ");
        let total = self.index.len() as f32;
        // Each query word with the index words it stands for.
        let terms: Vec<Vec<(&str, f32)>> = q.iter().map(|w| self.expand(w)).collect();
        let mut hits: Vec<(f32, usize)> = vec![];
        for (i, e) in self.index.iter().enumerate() {
            let (mut score, mut matched) = (0.0, 0);
            for t in &terms {
                let best = t.iter().filter_map(|(w, k)| e.words.get(*w).map(|v| v * k * (1.0 + total / self.df[*w] as f32).ln())).fold(0.0, f32::max);
                score += best;
                matched += usize::from(best > 0.0);
            }
            if matched == 0 {
                continue;
            }
            // Half of a long question's words is a match; fewer is noise.
            if matched * 2 < terms.len() {
                continue;
            }
            score *= matched as f32 / terms.len() as f32;
            if phrase.len() > 2 && format!(" {} ", e.names).contains(&format!(" {phrase} ")) {
                score *= 2.0;
            }
            // The page is about exactly this, rather than mentioning it.
            if e.names.starts_with(&phrase) || self.shelves[e.at.0].pages[e.at.1].id.ends_with(&format!("/{phrase}")) {
                score *= 1.5;
            }
            if near.is_some_and(|s| self.shelves[e.at.0].id == s) {
                score *= 1.35;
            }
            hits.push((score, i));
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        hits.into_iter().take(limit).map(|(_, i)| self.index[i].at).map(|(s, p)| &self.shelves[s].pages[p]).collect()
    }

    fn expand(&self, w: &str) -> Vec<(&str, f32)> {
        let known = |f: &dyn Fn(&str) -> bool, k: f32| self.df.keys().filter(|x| f(x)).map(|x| (x.as_str(), k)).collect::<Vec<_>>();
        let mut out = known(&|x| x == w, 1.0);
        // "channels" finds "channel", and typing "chan" finds both.
        let stem = w.strip_suffix("es").or_else(|| w.strip_suffix('s')).filter(|s| s.len() > 2).unwrap_or(w);
        if w.len() > 2 {
            out.extend(known(&|x| x != w && (x.starts_with(w) || x == stem), 0.7));
        }
        if out.is_empty() && w.len() > 3 {
            out = known(&|x| one_typo(x, w), 0.6);
        }
        out
    }
}

/// `a` and `b` differ by one letter added, dropped, changed or swapped with its neighbour.
fn one_typo(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if long.len() - short.len() > 1 {
        return false;
    }
    let i = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    if short.len() < long.len() {
        return short[i..] == long[i + 1..];
    }
    let swapped = i + 1 < short.len() && short[i] == long[i + 1] && short[i + 1] == long[i] && short[i + 2..] == long[i + 2..];
    i == short.len() || short[i + 1..] == long[i + 1..] || swapped
}

fn build_index(shelves: &[Shelf]) -> (Vec<Entry>, HashMap<String, usize>) {
    let mut index = vec![];
    let mut df: HashMap<String, usize> = HashMap::new();
    for (s, shelf) in shelves.iter().enumerate() {
        for (p, page) in shelf.pages.iter().enumerate() {
            let mut w: HashMap<String, f32> = HashMap::new();
            // A word's best place counts, plus a little for each time the text repeats it.
            for (text, weight) in [(page.title.as_str(), 8.0), (&page.keys.join(" "), 6.0), (&page.section, 2.0), (&shelf.title, 2.0)] {
                for x in words(text) {
                    let v = w.entry(x).or_default();
                    *v = v.max(weight);
                }
            }
            let mut seen: HashMap<String, f32> = HashMap::new();
            for x in words(&page.shown()) {
                *seen.entry(x).or_default() += 1.0;
            }
            for (x, n) in seen {
                *w.entry(x).or_default() += 2.0 * n / (n + 1.5);
            }
            for x in w.keys() {
                *df.entry(x.clone()).or_default() += 1;
            }
            let names = std::iter::once(&page.title).chain(&page.keys).map(|t| words(t).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" ");
            index.push(Entry { at: (s, p), words: w, names });
        }
    }
    (index, df)
}

/// What the assistant is given to answer from: the best pages for `query`, trimmed to `max` bytes
/// in total. This is the retrieval half of RAG, without embeddings.
pub fn grounding(query: &str, near: Option<&str>, max: usize) -> Vec<serde_json::Value> {
    let mut left = max;
    let mut out = vec![];
    for p in library().search(query, near, 2) {
        let text = p.shown();
        let mut end = text.len().min(left);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if end < 200 {
            break;
        }
        left -= end;
        out.push(json!({"title": p.title, "id": p.id, "text": &text[..end], "docs": p.docs.iter().map(|d| &d.1).collect::<Vec<_>>()}));
    }
    out
}

/// The shelf of a track's language.
pub fn shelf_of_track(track: &str) -> Option<&'static str> {
    match track {
        "go" | "go-mcp" => Some("go"),
        "rust" => Some("rust"),
        "ts" => Some("ts"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> &'static Library {
        static L: OnceLock<Library> = OnceLock::new();
        L.get_or_init(|| {
            let (l, problems) = Library::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference")));
            assert_eq!(problems, Vec::<String>::new());
            l
        })
    }

    #[test]
    fn every_page_and_link_resolves() {
        let ids: Vec<&str> = lib().pages().map(|p| p.id.as_str()).collect();
        assert!(ids.len() > 100 && lib().shelves.len() == ORDER.len(), "{}", ids.len());
        for p in lib().pages() {
            assert_eq!(ids.iter().filter(|i| **i == p.id).count(), 1, "{}", p.id);
            assert!(!p.body.is_empty() && !p.section.is_empty() && !p.keys.is_empty(), "{}", p.id);
            for s in &p.see {
                assert!(ids.contains(&s.as_str()) && *s != p.id, "{} → {s}", p.id);
            }
        }
        for (lesson, pages) in &lib().lessons {
            assert!((1..=3).contains(&pages.len()), "{lesson}");
            assert_eq!(pages.iter().filter(|p| ids.contains(&p.as_str())).count(), pages.len(), "{lesson}: {pages:?}");
        }
    }

    #[test]
    fn every_bundled_lesson_has_pages() {
        for t in ["go", "go-mcp", "rust", "ts"] {
            for s in crate::track::load(&crate::track::tracks_dir().join(t)).unwrap().slices {
                assert!(!lib().for_lesson(t, &s.id).is_empty(), "{t}/{}", s.id);
            }
        }
    }

    /// The words people really type, and the page they should get first.
    #[test]
    fn search_finds_the_page_people_mean() {
        let mut wrong = vec![];
        for (q, near, want) in [
            ("select", Some("go"), "go/select"),
            ("switch case", Some("go"), "go/switch-select"),
            ("how do I send without blocking?", Some("go"), "go/select"),
            ("promise.all in go", Some("go"), "go/goroutines"),
            ("async await", Some("ts"), "ts/async"),
            ("async await", Some("rust"), "rust/async"),
            ("borrow checker", None, "rust/borrowing"),
            ("lifetmes", None, "rust/lifetimes"),
            ("mutex", Some("go"), "go/mutex"),
            ("undo a commit", None, "tools/git-undo"),
            ("exit vim", None, "tools/vim"),
            ("cors", None, "net/cookies"),
            ("prompt injection", None, "api/mcp-security"),
            ("what is mcp", None, "api/mcp"),
            ("big o", None, "cs/big-o"),
            ("0.1 + 0.2", None, "cs/numbers"),
            ("idempotency key", None, "api/idempotency"),
            ("wal", None, "os/durability"),
            ("port already in use", None, "net/ports"),
            ("jwt", None, "api/auth"),
            ("tech debt", None, "craft/debt"),
            ("system design interview", None, "craft/system-design"),
        ] {
            let hits: Vec<&str> = lib().search(q, near, 4).iter().map(|p| p.id.as_str()).collect();
            if hits.first() != Some(&want) {
                wrong.push(format!("{q}: want {want}, got {hits:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert!(lib().search("", None, 5).is_empty());
        assert!(lib().search("zzqx", None, 5).is_empty());
    }

    #[test]
    fn every_error_rule_recognises_its_own_example() {
        for r in &lib().rules {
            let got = lib().explain(&format!("some noise\n{}", r.def.example)).unwrap_or_else(|| panic!("{}: page missing", r.def.example));
            assert_eq!(got.id, r.def.page, "{}", r.def.example);
            let note = got.note.unwrap();
            assert!(!note.contains('$') && !note.contains("``"), "{note}");
        }
        assert!(lib().explain("ok  \tqueue\t0.2s").is_none());
    }

    /// The first lesson's real first errors (user log, 2026-12-14).
    #[test]
    fn the_first_error_is_the_one_explained() {
        let out = "# toolserver/queue\nqueue/queue.go:23:15: syntax error: unexpected newline, expected :\nqueue/queue.go:26:3: syntax error: non-declaration statement outside function body";
        assert_eq!(lib().explain(out).unwrap().note.unwrap(), "A `case` line has to end with a colon.");
        assert!(lib().explain("queue/queue.go:23:8: undefined: ch").unwrap().note.unwrap().contains("`ch`"));
    }

    #[test]
    fn hidden_lines_stay_hidden_and_bad_files_are_reported() {
        let s = parse_shelf("x", "# X\n> about\n# S\n## One {#one}\nkeys: a, b\ndocs: The spec https://e.org/a\n\n```go\n//# func f() {\n# not a heading\n```").unwrap();
        let p = &s.pages[0];
        assert_eq!((p.id.as_str(), p.section.as_str(), p.docs[0].0.as_str()), ("x/one", "S", "The spec"));
        assert_eq!(p.shown(), "```go\n# not a heading\n```");
        for bad in ["# X\n## No id\n\nx", "# X\n## A {#a}\nwhat: x\n\nx", "no title"] {
            assert!(parse_shelf("x", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn typos_are_one_letter() {
        assert!(one_typo("lifetimes", "lifetmes") && one_typo("select", "selcet") && one_typo("mutex", "nutex"));
        assert!(!one_typo("select", "slices") && !one_typo("go", "goto"));
    }
}
