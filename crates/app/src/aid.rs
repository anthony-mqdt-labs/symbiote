//! Ephemeral aid cards (ARCHITECTURE-NEXT §3): plain-data state behind the drawer
//! under the terminal (Map · Help · Practice · Probe). In memory only — never persisted, gone on restart. Drill answers are local practice:
//! this module holds no client and sends nothing, so practice can never count as proof.

use std::time::{Duration, Instant};
use symbiote_core::model::{Aid, AidBody, Config, Graph};

pub const MAX_PINNED: usize = 3;
pub const MAX_DIAGRAM_LINES: usize = 30;

pub struct PinnedAid {
    pub aid: Aid,
    /// Render-time permutation of authored drill option indexes (empty for non-drills).
    pub order: Vec<usize>,
    /// Local practice result for a drill; never leaves this struct.
    pub practice: Option<Practice>,
}

/// Outcome of answering a drill aid. Local only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Practice {
    pub chosen: usize,
    pub correct: bool,
}

#[derive(Default)]
pub struct Aids {
    enabled: bool,
    pinned: Vec<PinnedAid>,
    /// Slice id from the last `SetTasks`; `None` before the first.
    slice: Option<String>,
}

impl Aids {
    /// The daemon gates each aid kind on its own flag; the app shows aids while any aid-producing
    /// flag is on, and drops every pinned aid once all of them are off.
    pub fn apply_config(&mut self, c: &Config) {
        let f = &c.flags;
        self.enabled = f.generative_aids || f.architecture_map || f.education;
        if !self.enabled {
            self.pinned.clear();
        }
    }

    /// Cards belong to the slice they were asked on: a different slice id drops them all. A green
    /// probe also drops the daemon's stall-time "Practice?" offer: the learner is unstuck.
    pub fn on_slice(&mut self, slice_id: &str, probe_status: &str) {
        if self.slice.as_deref().is_some_and(|s| s != slice_id) {
            self.pinned.clear();
        }
        if probe_status == "green" {
            self.dismiss("practice-offer");
        }
        self.slice = Some(slice_id.to_string());
    }

    /// Ignored while the flag is off. Same id replaces in place (fresh practice state);
    /// otherwise appended, dropping the oldest beyond `MAX_PINNED`. `true` if pinned.
    pub fn push(&mut self, aid: Aid) -> bool {
        if !self.enabled {
            return false;
        }
        let order = match &aid.body {
            AidBody::Drill(q) => crate::workspace::shuffled(q.options.len(), crate::workspace::seed()),
            _ => vec![],
        };
        let new = PinnedAid { aid, order, practice: None };
        if let Some(slot) = self.pinned.iter_mut().find(|p| p.aid.id == new.aid.id) {
            *slot = new;
            return true;
        }
        self.pinned.push(new);
        if self.pinned.len() > MAX_PINNED {
            // Over the cap, the oldest assistant card goes first: a model card never evicts the
            // map or a practice card the learner is in the middle of.
            let victim = self.pinned.iter().position(|p| assistant_written(&p.aid)).unwrap_or(0);
            self.pinned.remove(victim);
        }
        true
    }

    pub fn dismiss(&mut self, id: &str) {
        self.pinned.retain(|p| p.aid.id != id);
    }

    /// Records the first choice on a drill aid. `None` if not a drill, already answered,
    /// or out of range. Local only: nothing is sent anywhere.
    pub fn answer(&mut self, id: &str, authored_index: usize) -> Option<Practice> {
        let p = self.pinned.iter_mut().find(|p| p.aid.id == id && p.practice.is_none())?;
        let AidBody::Drill(q) = &p.aid.body else { return None };
        if authored_index >= q.options.len() {
            return None;
        }
        let r = Practice { chosen: authored_index, correct: authored_index == q.answer_index };
        p.practice = Some(r);
        Some(r)
    }

    pub fn pinned(&self) -> &[PinnedAid] {
        &self.pinned
    }

    /// View snapshots fix the random drill option order.
    #[cfg(test)]
    pub fn pinned_mut(&mut self) -> &mut [PinnedAid] {
        &mut self.pinned
    }
}

/// Static text form of a diagram: a "too many to draw" header when over `diagram::MAX_NODES`
/// files, then one sorted `from ─kind→ to` line per edge (display labels where known, see
/// `diagram::display_labels`), then nodes with no edges, capped at `MAX_DIAGRAM_LINES` plus a
/// "+N more" line. Sorted throughout, so input order never changes the output.
pub fn diagram_lines(g: &Graph) -> Vec<String> {
    let shown = crate::diagram::display_labels(&g.nodes);
    let label = |id: &str| g.nodes.iter().position(|n| n.id == id).map_or(id, |i| shown[i].as_str()).to_string();
    let mut lines: Vec<String> = g.edges.iter().map(|e| format!("{} ─{}→ {}", label(&e.from), e.kind, label(&e.to))).collect();
    lines.sort();
    lines.dedup();
    let mut lone: Vec<String> = g.nodes.iter().filter(|n| !g.edges.iter().any(|e| e.from == n.id || e.to == n.id)).map(|n| label(&n.id)).collect();
    lone.sort();
    lone.dedup();
    lines.extend(lone);
    if lines.len() > MAX_DIAGRAM_LINES {
        let more = lines.len() - MAX_DIAGRAM_LINES;
        lines.truncate(MAX_DIAGRAM_LINES);
        lines.push(format!("+{more} more"));
    }
    let files: std::collections::BTreeSet<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    if files.len() > crate::diagram::MAX_NODES {
        lines.insert(0, crate::diagram::fallback_header(files.len()));
    }
    lines
}

/// Dim line under a practice drill's question, so it never reads as the graded quiz.
/// Shown on model-written drills (`/drill`, assistant cards): their marked answer can be wrong.
pub const ASSISTANT_NOTE: &str = "Assistant-written — may be wrong.";

/// Cards the assistant wrote (the daemon marks their titles); authored and system cards are not.
pub fn assistant_written(aid: &Aid) -> bool {
    aid.title.ends_with("(assistant)")
}

pub const PRACTICE_NOTE: &str = "Practice — doesn't count toward the slice.";

/// Every drill aid is practice (graded drills come as `Quiz`, not as an aid): it gets the
/// coloured "practice" pill and `PRACTICE_NOTE`. Other aid kinds get neither.
pub fn is_practice(body: &AidBody) -> bool {
    matches!(body, AidBody::Drill(_))
}

/// How long the Practice button stays in "working…" with no answer from the daemon.
pub const PRACTICE_WAIT: Duration = Duration::from_secs(20);

/// Practice button feedback: idle → waiting(started_at) on click → idle when a practice aid
/// arrives or `PRACTICE_WAIT` passes. Local UI state only.
#[derive(Default)]
pub struct PracticeButton {
    since: Option<Instant>,
}

impl PracticeButton {
    pub fn waiting(&self, now: Instant) -> bool {
        self.since.is_some_and(|t| now.duration_since(t) < PRACTICE_WAIT)
    }

    /// `true` if the click should go to the daemon; `false` while already waiting.
    pub fn click(&mut self, now: Instant) -> bool {
        if self.waiting(now) {
            return false;
        }
        self.since = Some(now);
        true
    }

    /// The daemon's practice answer: a drill or steps aid whose id starts with "practice".
    pub fn on_aid(&mut self, aid: &Aid) {
        if aid.id.starts_with("practice") && matches!(aid.body, AidBody::Drill(_) | AidBody::Steps(_)) {
            self.since = None;
        }
    }
}

/// The tabs of the drawer under the terminal (UX direction C), in tab-bar order. One card visible
/// at a time, so a new card replaces rather than stacks. Probe holds the Probe session's shell
/// instead of cards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DrawerTab {
    #[default]
    Map,
    Help,
    Practice,
    Probe,
    /// The reference library (`reference.rs`); it has no cards either.
    Reference,
}

pub const TABS: [DrawerTab; 5] = [DrawerTab::Map, DrawerTab::Help, DrawerTab::Practice, DrawerTab::Probe, DrawerTab::Reference];

impl DrawerTab {
    pub fn label(self) -> &'static str {
        match self {
            DrawerTab::Map => "Map",
            DrawerTab::Help => "Help",
            DrawerTab::Practice => "Practice",
            DrawerTab::Probe => "Probe",
            DrawerTab::Reference => "Reference",
        }
    }
}

/// Which tab an aid lands in: diagrams and map notes in Map; drills and the practice offer or
/// fallback in Practice; everything else (assistant notes) in Help.
pub fn aid_tab(aid: &Aid) -> DrawerTab {
    match &aid.body {
        AidBody::Diagram(_) => DrawerTab::Map,
        AidBody::Drill(_) => DrawerTab::Practice,
        AidBody::Steps(_) if aid.id.starts_with("map") => DrawerTab::Map,
        AidBody::Steps(_) if aid.id.starts_with("practice") => DrawerTab::Practice,
        AidBody::Steps(_) => DrawerTab::Help,
    }
}

/// Drawer state: whether the body is expanded, the selected tab, the card each tab shows (by key,
/// so it survives other cards coming and going), and an unread dot per tab. Local UI state only.
/// Only the learner opens the drawer; an arriving card never does (they may be typing in the
/// terminal, whose rows the open drawer takes).
#[derive(Default)]
pub struct Drawer {
    pub active: DrawerTab,
    /// The body is showing. Collapsed by default: only the tab bar takes terminal rows.
    pub expanded: bool,
    shown: [Option<String>; TABS.len()],
    unread: [bool; TABS.len()],
}

impl Drawer {
    /// The learner's own action (a tab click, Show map, Practice, /diagram, /drill): open on `tab`.
    pub fn open(&mut self, tab: DrawerTab) {
        self.active = tab;
        self.expanded = true;
        self.unread[tab as usize] = false;
    }

    /// A tab click: the open tab collapses the drawer; any other tab opens it there.
    pub fn toggle(&mut self, tab: DrawerTab) {
        if self.expanded && self.active == tab {
            self.expanded = false;
        } else {
            self.open(tab);
        }
    }

    pub fn show(&mut self, tab: DrawerTab, key: &str) {
        self.shown[tab as usize] = Some(key.to_string());
    }

    pub fn shown(&self, tab: DrawerTab) -> Option<&str> {
        self.shown[tab as usize].as_deref()
    }

    pub fn unread(&self, tab: DrawerTab) -> bool {
        self.unread[tab as usize]
    }

    /// A card arrived in `tab`: it becomes that tab's visible card. Unless the learner is looking
    /// at that tab right now, it gets a dot. Never opens the drawer or switches tabs.
    pub fn arrived(&mut self, tab: DrawerTab, key: &str) {
        self.show(tab, key);
        if !(self.expanded && self.active == tab) {
            self.unread[tab as usize] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbiote_core::model::{GraphEdge, GraphNode, Quiz};

    fn on() -> Config {
        let mut c = Config::default();
        c.flags.generative_aids = true;
        c
    }

    fn steps(id: &str, title: &str) -> Aid {
        Aid { id: id.into(), title: title.into(), body: AidBody::Steps(vec!["a".into(), "b".into()]) }
    }

    fn drill(id: &str) -> Aid {
        let quiz = Quiz { question: "q?".into(), options: vec!["right".into(), "w1".into(), "w2".into()], answer_index: 0, explanation: Some("because".into()) };
        Aid { id: id.into(), title: "Drill".into(), body: AidBody::Drill(quiz) }
    }

    /// Every flag off (the default now has the map on).
    fn all_off() -> Config {
        Config { flags: symbiote_core::model::Flags { generative_aids: false, architecture_map: false, education: false, probe_on_save: false, pair_mode: false }, ..Default::default() }
    }

    fn ids(a: &Aids) -> Vec<&str> {
        a.pinned().iter().map(|p| p.aid.id.as_str()).collect()
    }

    #[test]
    fn assistant_cards_are_evicted_before_system_cards() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.push(steps("map", "Map"));
        a.push(steps("practice", "Practice: x"));
        a.push(steps("ai-1", "One (assistant)"));
        a.push(steps("ai-2", "Two (assistant)"));
        assert_eq!(ids(&a), ["map", "practice", "ai-2"], "the oldest assistant card goes, not the map");
        assert!(assistant_written(&a.pinned()[2].aid) && !assistant_written(&a.pinned()[0].aid));
    }

    #[test]
    fn all_flags_off_ignores_push() {
        let mut a = Aids::default();
        a.apply_config(&all_off());
        a.push(steps("x", "X"));
        assert!(a.pinned().is_empty());
    }

    #[test]
    fn flag_on_pins_push() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.push(steps("x", "X"));
        assert_eq!(ids(&a), ["x"]);
    }

    #[test]
    fn any_single_aid_flag_enables() {
        for set in [|c: &mut Config| c.flags.architecture_map = true, |c: &mut Config| c.flags.education = true] {
            let mut c = Config::default();
            set(&mut c);
            let mut a = Aids::default();
            a.apply_config(&c);
            a.push(steps("x", "X"));
            assert_eq!(ids(&a), ["x"]);
        }
    }

    #[test]
    fn same_id_replaces_in_place() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.push(steps("x", "old"));
        a.push(steps("y", "Y"));
        a.push(steps("x", "new"));
        assert_eq!(ids(&a), ["x", "y"]);
        assert_eq!(a.pinned()[0].aid.title, "new");
    }

    #[test]
    fn map_repush_replaces_the_card_in_place() {
        let n = |id: &str| GraphNode { id: id.into(), label: id.into() };
        let map = |nodes: Vec<GraphNode>| Aid { id: "map".into(), title: "Map".into(), body: AidBody::Diagram(Graph { nodes, edges: vec![] }) };
        let mut c = Config::default();
        c.flags.architecture_map = true;
        let mut a = Aids::default();
        a.apply_config(&c);
        a.push(map(vec![n("old")]));
        a.push(steps("x", "X"));
        a.push(map(vec![n("new")]));
        assert_eq!(ids(&a), ["map", "x"]);
        let AidBody::Diagram(g) = &a.pinned()[0].aid.body else { panic!("not a diagram") };
        assert_eq!(g.nodes[0].id, "new");
    }

    #[test]
    fn caps_at_three_dropping_oldest() {
        let mut a = Aids::default();
        a.apply_config(&on());
        for id in ["1", "2", "3", "4"] {
            a.push(steps(id, id));
        }
        assert_eq!(ids(&a), ["2", "3", "4"]);
    }

    #[test]
    fn turning_the_last_flag_off_clears() {
        let mut a = Aids::default();
        let mut c = on();
        c.flags.education = true;
        a.apply_config(&c);
        a.push(steps("x", "X"));
        // One flag still on: aids stay.
        c.flags.generative_aids = false;
        a.apply_config(&c);
        assert_eq!(ids(&a), ["x"]);
        a.apply_config(&all_off());
        assert!(a.pinned().is_empty());
        a.push(steps("y", "Y"));
        assert!(a.pinned().is_empty());
    }

    #[test]
    fn advancing_the_slice_drops_pinned_cards() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.on_slice("s1", "red");
        a.push(steps("map", "Map"));
        a.push(steps("x", "X"));
        // Same slice re-sent (status update, reconnect): cards stay.
        a.on_slice("s1", "red");
        assert_eq!(ids(&a), ["map", "x"]);
        a.on_slice("s2", "red");
        assert!(a.pinned().is_empty(), "previous slice's cards are gone");
        assert!(a.push(steps("y", "Y")));
        assert_eq!(ids(&a), ["y"]);
        // Cards pinned before the first SetTasks survive it.
        let mut b = Aids::default();
        b.apply_config(&on());
        b.push(steps("early", "E"));
        b.on_slice("s1", "red");
        assert_eq!(ids(&b), ["early"]);
    }

    #[test]
    fn green_probe_drops_the_practice_offer() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.on_slice("s1", "red");
        a.push(steps("map", "Map"));
        a.push(steps("practice-offer", "Practice?"));
        a.on_slice("s1", "running");
        assert_eq!(ids(&a), ["map", "practice-offer"], "still stuck: the offer stays");
        a.on_slice("s1", "green");
        assert_eq!(ids(&a), ["map"], "green: the offer is moot, other cards stay");
    }

    #[test]
    fn drawer_opens_only_on_the_learners_action() {
        let mut d = Drawer::default();
        assert_eq!((d.active, d.expanded), (DrawerTab::Map, false), "collapsed by default");
        // Collapsed: the map arriving dots its tab; the drawer stays shut.
        d.arrived(DrawerTab::Map, "aid:map");
        assert_eq!((d.expanded, d.unread(DrawerTab::Map)), (false, true));
        assert_eq!(d.shown(DrawerTab::Map), Some("aid:map"));
        // A tab click opens it there and clears the dot.
        d.toggle(DrawerTab::Map);
        assert_eq!((d.expanded, d.active, d.unread(DrawerTab::Map)), (true, DrawerTab::Map, false));
        // Arriving in the visible tab: shown, no dot.
        d.arrived(DrawerTab::Map, "aid:map-notes");
        assert_eq!((d.shown(DrawerTab::Map), d.unread(DrawerTab::Map)), (Some("aid:map-notes"), false));
        // Another tab: a dot, no switch.
        d.arrived(DrawerTab::Practice, "aid:practice");
        assert_eq!((d.active, d.unread(DrawerTab::Practice)), (DrawerTab::Map, true));
        d.toggle(DrawerTab::Map);
        assert!(!d.expanded, "clicking the open tab collapses");
        // Collapsed on the selected tab: still a dot, the card isn't visible.
        d.arrived(DrawerTab::Map, "aid:map2");
        assert!(d.unread(DrawerTab::Map));
        d.toggle(DrawerTab::Help);
        d.toggle(DrawerTab::Practice);
        assert_eq!((d.expanded, d.active, d.unread(DrawerTab::Practice)), (true, DrawerTab::Practice, false), "another tab switches and stays open");
        let mut off = Aids::default();
        assert!(!off.push(steps("x", "X")), "flag off: nothing pinned, nothing arrives");
    }

    #[test]
    fn aids_land_in_their_tab() {
        let diagram = Aid { id: "map".into(), title: "Map".into(), body: AidBody::Diagram(Graph { nodes: vec![], edges: vec![] }) };
        assert_eq!(aid_tab(&diagram), DrawerTab::Map);
        assert_eq!(aid_tab(&steps("map-notes", "Map notes (assistant)")), DrawerTab::Map);
        assert_eq!(aid_tab(&drill("ai-drill")), DrawerTab::Practice);
        assert_eq!(aid_tab(&steps("practice-offer", "Practice?")), DrawerTab::Practice);
        assert_eq!(aid_tab(&steps("notes", "Notes (assistant)")), DrawerTab::Help);
    }

    #[test]
    fn dismiss_removes() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.push(steps("x", "X"));
        a.push(steps("y", "Y"));
        a.dismiss("x");
        assert_eq!(ids(&a), ["y"]);
    }

    #[test]
    fn drill_answer_records_correctness_locally() {
        let mut a = Aids::default();
        a.apply_config(&on());
        a.push(drill("d"));
        assert_eq!(a.pinned()[0].order.len(), 3);
        assert_eq!(a.answer("d", 1), Some(Practice { chosen: 1, correct: false }));
        // First choice sticks, like the quiz widget.
        assert_eq!(a.answer("d", 0), None);
        assert_eq!(a.pinned()[0].practice, Some(Practice { chosen: 1, correct: false }));

        a.push(drill("e"));
        assert_eq!(a.answer("e", 0), Some(Practice { chosen: 0, correct: true }));
        assert_eq!(a.answer("missing", 0), None);
    }

    #[test]
    fn only_drill_aids_get_the_practice_marker() {
        assert!(is_practice(&drill("practice").body));
        assert!(!is_practice(&steps("practice", "P").body));
        assert!(PRACTICE_NOTE.contains("doesn't count"));
    }

    #[test]
    fn practice_button_waits_until_aid_or_timeout() {
        let t0 = Instant::now();
        let mut b = PracticeButton::default();
        assert!(!b.waiting(t0));
        assert!(b.click(t0));
        assert!(b.waiting(t0 + Duration::from_secs(5)));
        // Repeat click while waiting is swallowed.
        assert!(!b.click(t0 + Duration::from_secs(5)));
        // Unrelated aids don't end the wait.
        b.on_aid(&steps("hint", "H"));
        b.on_aid(&drill("other"));
        assert!(b.waiting(t0 + Duration::from_secs(6)));
        // The practice answer does.
        b.on_aid(&drill("practice"));
        assert!(!b.waiting(t0 + Duration::from_secs(6)));
        // Steps fallback ends it too.
        assert!(b.click(t0));
        b.on_aid(&steps("practice", "P"));
        assert!(!b.waiting(t0));
        // Timeout: idle again, clickable again.
        assert!(b.click(t0));
        assert!(!b.waiting(t0 + PRACTICE_WAIT));
        assert!(b.click(t0 + PRACTICE_WAIT));
    }

    /// Practice is not proof: the non-test half of this module must have no route to the daemon.
    #[test]
    fn aid_module_cannot_reach_the_daemon() {
        let src = include_str!("aid.rs");
        let logic = &src[..src.find("#[cfg(test)]").unwrap()];
        for banned in ["Client", "QuizAnswer", ".send(", "crate::client"] {
            assert!(!logic.contains(banned), "aid.rs logic mentions {banned}");
        }
    }

    #[test]
    fn diagram_renders_sorted_edges_isolated_nodes_and_caps() {
        let n = |id: &str| GraphNode { id: id.into(), label: id.into() };
        let e = |f: &str, t: &str| GraphEdge { from: f.into(), to: t.into(), kind: "calls".into() };
        let g = Graph { nodes: vec![n("b"), n("a"), n("lone")], edges: vec![e("b", "a"), e("a", "b")] };
        assert_eq!(diagram_lines(&g), ["a ─calls→ b", "b ─calls→ a", "lone"]);

        let big = Graph { nodes: vec![], edges: (0..40).map(|i| e(&format!("n{i:02}"), "z")).collect() };
        let lines = diagram_lines(&big);
        assert_eq!(lines.len(), MAX_DIAGRAM_LINES + 1);
        assert_eq!(lines.last().unwrap(), "+10 more");
    }

    #[test]
    fn too_big_fallback_has_header_qualified_labels_and_stable_cap() {
        let n = |id: &str| GraphNode { id: id.into(), label: id.rsplit('/').next().unwrap().into() };
        let e = |f: &str, t: &str| GraphEdge { from: f.into(), to: t.into(), kind: "imports".into() };
        let mut nodes: Vec<GraphNode> = (0..45).map(|i| n(&format!("src/z{i:02}.rs"))).collect();
        nodes.extend([n("src/main.rs"), n("src/index/mod.rs"), n("src/mod.rs")]);
        let mut edges = vec![e("src/main.rs", "src/index/mod.rs"), e("src/main.rs", "src/mod.rs")];
        edges.extend((0..45).map(|i| e("src/main.rs", &format!("src/z{i:02}.rs"))));
        let lines = diagram_lines(&Graph { nodes: nodes.clone(), edges: edges.clone() });
        assert_eq!(lines[0], "48 files — too many to draw; showing connections as text");
        assert!(lines.contains(&"main.rs ─imports→ index/mod.rs".to_string()), "{lines:?}");
        assert!(lines.contains(&"main.rs ─imports→ src/mod.rs".to_string()), "{lines:?}");
        assert_eq!(lines.len(), 1 + MAX_DIAGRAM_LINES + 1);
        assert_eq!(lines.last().unwrap(), "+17 more");
        // Input order never changes the output.
        nodes.reverse();
        edges.reverse();
        assert_eq!(diagram_lines(&Graph { nodes, edges }), lines);
    }
}
