//! Paints the challenges window (topics and problems on the left; a study page or a problem on the
//! right) and the pane of the challenges folder. `challenge_view.rs` decides what shows. Opening a
//! problem is the learner's click; nothing here types into their shell or moves their focus.

use crate::board::BOARD_W;
use crate::challenge_view::{test_line, ChallengeCard, Pick, ProblemRow, ProblemText, Shelf, ShelfDetail, ShelfView, TestView};
use crate::view::{Button, Tone};
use crate::workspace::{button, card_title, hex, mono_block, pill, row, Modal, SwitchTrack, WorkspaceView, AMBER, DIM, HOVER, LG, MD, RULE, TEXT};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, Div, FontWeight, Stateful, Window};
use symbiote_core::challenge::{self, Lang};
use symbiote_core::model::{ChallengeOp, ClientMsg};

const LIST_W: f32 = BOARD_W * 0.3;

/// The window's own state: what was read from disk, what is selected, the chosen language.
#[derive(Default)]
pub(crate) struct ChallengesWindow {
    shelf: Shelf,
    pick: Option<Pick>,
    lang: Option<Lang>,
}

impl WorkspaceView {
    /// The header's link, in every window that has a home to keep challenges in.
    pub(crate) fn challenges_link(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.home.as_ref()?;
        let link = div().id("open-challenges").text_color(rgb(DIM)).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child("Challenges");
        Some(link.on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Challenges, window, cx))))
    }

    /// Reads the library and the record again (small files; when the window opens, and when the
    /// daemon reports a change while it is open).
    pub(crate) fn refresh_challenges(&mut self) {
        let Some(root) = self.home.as_ref().map(|h| h.join(challenge::FOLDER)) else { return };
        let w = &mut self.challenges;
        w.shelf = Shelf { topics: challenge::library(Some(&root)), rec: challenge::Record::load(&root), due: challenge::due_topics(&root) };
        if w.pick.is_none() {
            let first = w.shelf.due.first().or(w.shelf.topics.first().map(|t| &t.id));
            w.pick = first.map(|id| Pick::Topic(id.clone()));
        }
        if w.lang.is_none() {
            // The language of the last problem, else of the track this window shows.
            let track = self.probe_env.0.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let by_track = match track.as_str() {
                "go" | "go-mcp" => Lang::Go,
                "rust" => Lang::Rust,
                "ts" => Lang::Ts,
                _ => Lang::Python,
            };
            w.lang = Some(w.shelf.rec.current.as_ref().map_or(by_track, |c| c.lang));
        }
    }

    /// Does what a button in the window says. From a track's window this goes to the challenges
    /// folder, which has its own shell and daemon.
    fn challenge_go(&mut self, msg: ClientMsg, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.s.ch.is_some();
        if here && matches!(msg, ClientMsg::Challenge { op: ChallengeOp::Make { .. } }) {
            self.send(msg); // the window stays: the learner may go on reading
            return cx.notify();
        }
        let taken = self.home.as_ref().is_some_and(|h| symbiote_core::home::course(&h.join(challenge::FOLDER)).is_some());
        if taken {
            self.settings_error = Some("A course of yours already uses the folder named challenges. Rename that folder in Finder, then try again.".into());
            return cx.notify();
        }
        self.close_modal(window, cx);
        if here {
            self.send(msg);
        } else {
            symbiote_core::util::log("info", "track_switch_requested", serde_json::json!({"from": self.current_folder(), "to": challenge::FOLDER}));
            cx.emit(SwitchTrack { folder: challenge::FOLDER.into(), start: Some(msg) });
        }
    }

    fn window_button(&self, b: Button, cx: &mut Context<Self>) -> Stateful<Div> {
        if !b.enabled {
            return button(b.id, b.label, DIM).cursor_default();
        }
        button(b.id, b.label, TEXT).on_click(cx.listener(move |this, _, window, cx| this.challenge_go(b.msg.clone(), window, cx)))
    }

    pub(crate) fn challenges_body(&self, cx: &mut Context<Self>) -> Div {
        let w = &self.challenges;
        let making = self.s.ch.as_ref().is_some_and(|c| c.making);
        let v = w.shelf.view(w.pick.as_ref(), w.lang.unwrap_or(Lang::Python), self.s.offline, making);
        let mut body = div().flex().flex_col().flex_1().min_h_0().gap_3();
        if self.home.is_none() {
            return body.child(div().text_color(rgb(AMBER)).child(crate::view::SWITCH_OFF));
        }
        if let Some(e) = &self.settings_error {
            body = body.child(div().text_color(rgb(AMBER)).child(e.clone()));
        }
        let mut bar = div().flex().items_center().gap_1().child(div().text_color(rgb(DIM)).mr_1().child("Solve in"));
        for (i, (lang, on)) in v.langs.iter().enumerate() {
            let lang = *lang;
            let b = button(("challenge-lang", i), lang.label(), if *on { TEXT } else { DIM }).when(*on, |b| b.font_weight(FontWeight::BOLD).border_1().border_color(rgb(TEXT)));
            bar = bar.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.challenges.lang = Some(lang);
                cx.notify();
            })));
        }
        let test = self.window_button(Button { ..v.test.clone() }, cx);
        bar = bar.child(div().flex_1()).child(div().text_color(rgb(DIM)).mr_1().child(test_line())).child(test);
        let list = self.challenge_list(&v, cx);
        body.child(bar).child(div().flex().flex_1().min_h_0().gap_4().child(list).child(self.challenge_detail(v.detail, cx)))
    }

    fn challenge_list(&self, v: &ShelfView, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = div().id("challenge-list").flex().flex_col().flex_shrink_0().w(px(LIST_W)).min_h_0().gap_1().overflow_y_scroll();
        let item = |id: (&'static str, usize), selected: bool, pick: Pick, cx: &mut Context<Self>| {
            div()
                .id(id)
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .when(selected, |d| d.bg(rgb(RULE)))
                .when(!selected, |d| d.hover(|s| s.bg(rgb(HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.challenges.pick = Some(pick.clone());
                    cx.notify();
                }))
        };
        let mut n = 0;
        for (i, t) in v.topics.iter().enumerate() {
            let head = div().flex().items_center().gap_2().child(div().flex_1().min_w_0().font_weight(FontWeight::BOLD).child(t.title.clone())).children(t.due.then(|| div().text_color(rgb(AMBER)).child("review"))).child(div().text_color(rgb(DIM)).child(t.count.clone()));
            list = list.child(item(("challenge-topic", i), t.selected, Pick::Topic(t.id.clone()), cx).when(i > 0, |d| d.mt_2()).child(head));
            for p in &t.problems {
                n += 1;
                list = list.child(item(("challenge-problem", n), p.selected, Pick::Problem(p.id.clone()), cx).child(problem_row(p)));
            }
        }
        list
    }

    fn challenge_detail(&self, detail: Option<ShelfDetail>, cx: &mut Context<Self>) -> Stateful<Div> {
        let d = div().id("challenge-detail").flex().flex_col().flex_1().min_w_0().min_h_0().gap_3().overflow_y_scroll();
        match detail {
            None => d.child(div().text_color(rgb(DIM)).child("Pick a topic to read about it, or a problem to solve.")),
            Some(ShelfDetail::Problem { title, meta, text, start }) => {
                let head = div().flex().items_center().justify_between().gap_2().child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(title)).child(self.window_button(start, cx));
                self.problem_text(d.child(head).child(div().text_color(rgb(DIM)).child(meta)), text, cx)
            }
            Some(ShelfDetail::Topic { title, due, study, make }) => {
                let mut d = d.child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(title));
                if let Some(due) = due {
                    d = d.child(div().text_color(rgb(AMBER)).child(due));
                }
                d = d.child(crate::markdown::render(&study, TEXT, DIM, mono_block, cx));
                let mut foot = div().flex().items_center().gap_2().pt_2().border_t_1().border_color(rgb(RULE));
                match make {
                    Err(why) => foot = foot.child(div().text_color(rgb(DIM)).child(why)),
                    Ok(buttons) => {
                        for b in buttons {
                            foot = foot.child(self.window_button(b, cx));
                        }
                    }
                }
                let card = self.s.view_challenge();
                let state = card.map(|c| (c.writing, c.ready, c.notice)).unwrap_or_default();
                d.child(foot).children(self.writing_lines(state.0, state.1, state.2, cx))
            }
        }
    }

    /// Where the assistant's problem is: being written, ready to open, or why there is none.
    fn writing_lines(&self, writing: Option<&'static str>, ready: Option<(String, ClientMsg)>, notice: Option<String>, cx: &mut Context<Self>) -> Vec<Div> {
        let mut out = vec![];
        if let Some(n) = notice {
            out.push(div().text_color(rgb(AMBER)).child(n));
        }
        if let Some(w) = writing {
            out.push(div().text_color(rgb(DIM)).child(w));
        }
        if let Some((line, msg)) = ready {
            let open = button("challenge-ready", "Open", TEXT).on_click(cx.listener(move |this, _, window, cx| this.challenge_go(msg.clone(), window, cx)));
            out.push(div().flex().items_center().gap_2().child(line).child(open));
        }
        out
    }

    fn problem_text<D: ParentElement>(&self, d: D, p: ProblemText, cx: &mut Context<Self>) -> D {
        let mut d = d.child(crate::markdown::render(&p.statement, TEXT, DIM, mono_block, cx));
        for (label, text) in [("Input", &p.input), ("Output", &p.output)] {
            let lines = text.lines().map(|l| crate::markdown::styled(l, TEXT, cx)).collect::<Vec<_>>();
            d = d.child(div().flex().flex_col().child(card_title(label)).children(lines));
        }
        for s in p.samples {
            let side = |label: &str, text: &str| div().flex().flex_col().flex_1().min_w_0().gap_1().child(card_title(label)).child(mono_block(text));
            d = d.child(div().flex().flex_col().gap_1().child(div().flex().gap_2().child(side("Sample input", &s.input)).child(side("Answer", &s.output))).children(s.note.map(|n| div().text_color(rgb(DIM)).child(n))));
        }
        d
    }

    // ── the pane ──

    pub(crate) fn challenge_pane(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ChallengeCard { test, summary, notice, writing, ready, problem, .. } = self.s.view_challenge()?;
        let mut c = div().flex().flex_col().gap_3();
        if let Some(t) = test {
            c = c.child(self.test_strip(t, cx));
        }
        if let Some(s) = summary {
            c = c.child(div().p_2().rounded_md().border_1().border_color(rgb(RULE)).child(s));
        }
        c = c.children(self.writing_lines(writing, ready, notice, cx));
        let browse = button("browse-challenges", "All challenges…", TEXT).on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Challenges, window, cx)));
        let Some(p) = problem else {
            let text = "Short interview problems by topic, with a page to read for each. Your course stays where you left it.";
            return Some(c.child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child("Pick a problem")).child(div().text_color(rgb(DIM)).child(text)).child(div().flex().child(browse)).into_any_element());
        };
        c = c.child(div().flex().flex_col().child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child(p.title)).child(div().text_color(rgb(DIM)).child(p.meta)));
        c = self.problem_text(c, p.text, cx);
        for (label, text) in [("Hint", p.hint), ("Approach", p.approach)] {
            if let Some(t) = text {
                c = c.child(row(pill(label, AMBER), crate::markdown::render(&t, TEXT, DIM, mono_block, cx)));
            }
        }
        let mut buttons = div().flex().flex_wrap().gap_2();
        for b in p.buttons {
            buttons = buttons.child(self.action(b, TEXT, cx));
        }
        Some(c.child(buttons.child(browse)).into_any_element())
    }

    fn test_strip(&self, t: TestView, cx: &mut Context<Self>) -> Div {
        let mut problems = div().flex().flex_wrap().gap_2();
        for (i, (mark, title, on, msg)) in t.problems.into_iter().enumerate() {
            let b = button(("test-problem", i), format!("{mark} {title}"), if on { TEXT } else { DIM }).when(on, |b| b.border_1().border_color(rgb(TEXT)));
            problems = problems.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.send(msg.clone());
                cx.notify();
            })));
        }
        let head = div().flex().items_center().justify_between().child(div().text_color(rgb(AMBER)).font_weight(FontWeight::BOLD).child(t.line)).child(self.action(t.end, TEXT, cx));
        div().flex().flex_col().gap_2().p_2().rounded_md().border_1().border_color(rgb(RULE)).child(head).child(problems)
    }

    /// Under a finished lesson: a quiet way to the problems that use the same idea.
    pub(crate) fn related_link(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (id, label) = self.s.view_related()?;
        let link = div().id("related-challenges").text_color(rgb(DIM)).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child(label);
        Some(link.on_click(cx.listener(move |this, _, window, cx| {
            this.challenges.pick = Some(Pick::Topic(id.clone()));
            this.open_modal(Modal::Challenges, window, cx);
        })))
    }
}

fn problem_row(p: &ProblemRow) -> Div {
    let title = div().flex_1().min_w_0().text_color(rgb(if p.tone == Tone::Dim { DIM } else { TEXT })).child(p.title.clone());
    div().flex().items_center().gap_2().child(div().w(px(12.0)).flex_shrink_0().text_color(rgb(hex(p.tone))).child(p.mark)).child(title).children(p.made.then(|| div().text_color(rgb(hex(Tone::Assistant))).child("new"))).child(div().text_color(rgb(DIM)).child(p.level))
}
