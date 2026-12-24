//! What the reference shows, as plain data: the shelf list or one shelf's contents or the search
//! hits on the left, a page on the right. The pages are `symbiote_core::reference`;
//! `reference.rs` paints this in the drawer's Reference tab and, larger, as a window.

use crate::view::UiState;
use symbiote_core::model::RefLink;
use symbiote_core::reference::{library, Page};

/// Shown until the learner opens something.
const START: &str = "craft/start";
const MAX_HITS: usize = 14;

/// Where the learner is. Local; nothing here reaches the daemon.
#[derive(Default)]
pub struct Reference {
    shelf: Option<String>,
    page: Option<String>,
    query: String,
    /// A hit was opened: typing on goes back to showing the best one.
    picked: bool,
    back: Vec<(Option<String>, Option<String>)>,
}

impl Reference {
    fn leave(&mut self) {
        if self.page.is_some() || self.shelf.is_some() {
            self.back.push((self.shelf.clone(), self.page.clone()));
            if self.back.len() > 50 {
                self.back.remove(0);
            }
        }
    }

    /// A link to a page: its shelf's contents show beside it.
    pub fn open_page(&mut self, id: &str) {
        if library().page(id).is_none() || (self.page.as_deref() == Some(id) && self.query.is_empty()) {
            return;
        }
        self.leave();
        self.shelf = id.split_once('/').map(|(s, _)| s.to_string());
        self.page = Some(id.to_string());
        self.query.clear();
    }

    /// A search hit: the hits stay on the left.
    pub fn open_hit(&mut self, id: &str) {
        self.leave();
        self.page = Some(id.to_string());
        self.picked = true;
    }

    /// `None`: all shelves.
    pub fn open_shelf(&mut self, id: Option<&str>) {
        self.leave();
        self.shelf = id.map(String::from);
        self.page = id.and_then(|id| library().shelf(id)).and_then(|s| s.pages.first()).map(|p| p.id.clone());
        self.query.clear();
    }

    pub fn go_back(&mut self) {
        if let Some((shelf, page)) = self.back.pop() {
            (self.shelf, self.page) = (shelf, page);
            self.query.clear();
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, q: String) {
        self.query = q;
        self.picked = false;
    }
}

#[derive(Debug, PartialEq)]
pub enum Row {
    /// "‹ All topics"
    Up,
    Heading(String),
    Shelf { id: String, title: String, about: String },
    Page { id: String, title: String, selected: bool },
    /// A page found by the search, with its shelf's name.
    Hit { id: String, title: String, shelf: String, selected: bool },
}

#[derive(Debug)]
pub struct PageOut {
    pub title: String,
    pub markdown: String,
    pub see: Vec<RefLink>,
    /// Markdown links to the official documentation.
    pub docs: Vec<String>,
}

#[derive(Debug)]
pub struct ReferenceView {
    pub query: String,
    pub rows: Vec<Row>,
    pub page: Option<PageOut>,
    pub can_back: bool,
    /// Nothing matches the search.
    pub nothing: bool,
    /// What "Ask the assistant" sends: the typed words, while one is connected.
    pub ask: Option<String>,
}

fn page_out(p: &Page) -> PageOut {
    PageOut {
        title: p.title.clone(),
        markdown: p.shown(),
        see: p.see.iter().filter_map(|id| library().page(id)).map(|p| p.link(None)).collect(),
        docs: p.docs.iter().map(|(t, u)| format!("[{t}]({u})")).collect(),
    }
}

impl UiState {
    /// The shelf whose hits come first: the open one, else the lesson's language.
    fn near(&self) -> Option<String> {
        let lesson = || self.tasks.iter().flat_map(|t| &t.refs).filter_map(|r| r.id.split_once('/')).map(|(s, _)| s).find(|s| ["go", "rust", "ts"].contains(s));
        self.reference.shelf.as_deref().or_else(lesson).map(String::from)
    }

    /// The first hit, for Enter.
    pub fn best_hit(&self) -> Option<String> {
        library().search(&self.reference.query, self.near().as_deref(), 1).first().map(|p| p.id.clone())
    }

    pub fn view_reference(&self) -> ReferenceView {
        let (lib, r) = (library(), &self.reference);
        let mut rows = vec![];
        let mut open = r.page.clone();
        let searching = !r.query.trim().is_empty();
        if searching {
            let hits = lib.search(&r.query, self.near().as_deref(), MAX_HITS);
            if !r.picked {
                open = hits.first().map(|p| p.id.clone());
            }
            for p in hits {
                let shelf = p.id.split_once('/').and_then(|(s, _)| lib.shelf(s)).map(|s| s.title.clone()).unwrap_or_default();
                rows.push(Row::Hit { id: p.id.clone(), title: p.title.clone(), shelf, selected: open.as_ref() == Some(&p.id) });
            }
        } else if let Some(s) = r.shelf.as_deref().and_then(|s| lib.shelf(s)) {
            rows.push(Row::Up);
            let mut section = "";
            for p in &s.pages {
                if p.section != section {
                    section = &p.section;
                    rows.push(Row::Heading(section.into()));
                }
                rows.push(Row::Page { id: p.id.clone(), title: p.title.clone(), selected: open.as_ref() == Some(&p.id) });
            }
        } else {
            let refs = self.tasks.as_ref().map(|t| t.refs.as_slice()).unwrap_or_default();
            if !refs.is_empty() {
                rows.push(Row::Heading("For this lesson".into()));
                rows.extend(refs.iter().map(|l| Row::Page { id: l.id.clone(), title: l.title.clone(), selected: open.as_ref() == Some(&l.id) }));
                rows.push(Row::Heading("All topics".into()));
            }
            rows.extend(lib.shelves.iter().map(|s| Row::Shelf { id: s.id.clone(), title: s.title.clone(), about: s.about.clone() }));
        }
        let nothing = searching && rows.is_empty();
        let page = if nothing { None } else { open.as_deref().and_then(|id| lib.page(id)).or_else(|| lib.page(START)).map(page_out) };
        // Without a lesson the Focus input starts a course, so a question has nowhere to go.
        let can_ask = searching && !self.offline && !self.focus_busy && self.picker.is_none() && self.tasks.is_some();
        ReferenceView {
            query: r.query.clone(),
            rows,
            page,
            can_back: !r.back.is_empty(),
            nothing,
            // A leading "/" would be a command.
            ask: can_ask.then(|| r.query.trim().trim_start_matches('/').trim().to_string()).filter(|q| !q.is_empty()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbiote_core::model::TasksView;

    /// The open page's title, and the title of page `id`.
    fn open(s: &UiState) -> Option<String> {
        s.view_reference().page.map(|p| p.title)
    }

    fn named(id: &str) -> Option<String> {
        Some(library().page(id).unwrap().title.clone())
    }

    fn ids(v: &ReferenceView) -> Vec<&str> {
        v.rows.iter().filter_map(|r| match r {
            Row::Page { id, .. } | Row::Hit { id, .. } | Row::Shelf { id, .. } => Some(id.as_str()),
            _ => None,
        }).collect()
    }

    #[test]
    fn from_the_shelves_to_a_page_and_back() {
        let mut s = UiState { tasks: Some(TasksView { refs: vec![library().page("go/select").unwrap().link(None)], ..Default::default() }), ..Default::default() };
        let v = s.view_reference();
        assert_eq!(v.rows[0], Row::Heading("For this lesson".into()));
        assert!(ids(&v).starts_with(&["go/select", "craft", "go"]), "{:?}", ids(&v));
        assert_eq!((open(&s), v.can_back), (named(START), false));
        s.reference.open_shelf(Some("go"));
        let v = s.view_reference();
        assert_eq!((&v.rows[0], open(&s)), (&Row::Up, named("go/primer")));
        s.reference.open_page("net/ports");
        let v = s.view_reference();
        assert!(ids(&v).iter().all(|i| i.starts_with("net/")) && !v.page.as_ref().unwrap().see.is_empty());
        s.reference.go_back();
        assert_eq!(open(&s), named("go/primer"));
        s.reference.open_page("go/invented");
        assert_eq!(open(&s), named("go/primer"), "a link to nowhere changes nothing");
    }

    #[test]
    fn typing_shows_the_best_page_at_once() {
        let mut s = UiState::default();
        s.reference.set_query("mutex".into());
        let v = s.view_reference();
        assert_eq!(named(ids(&v)[0]), open(&s));
        assert_eq!(v.ask, None, "nobody to ask");
        // A second hit stays open until the words change.
        let second = ids(&v)[1].to_string();
        s.reference.open_hit(&second);
        assert_eq!(open(&s), named(&second));
        s.reference.set_query("dns".into());
        assert_eq!(open(&s), named("net/dns"));
        s.reference.set_query("zzqx".into());
        let v = s.view_reference();
        assert!(v.nothing && v.page.is_none());
        (s.offline, s.tasks) = (false, Some(TasksView::default()));
        s.reference.set_query(" /why use select? ".into());
        assert_eq!(s.view_reference().ask.as_deref(), Some("why use select?"));
    }
}
