//! Paints the reference (`reference_view.rs`): in the drawer, beside the learner's terminal, and
//! larger as a window. Opening a page never moves the keyboard; only the search field takes it,
//! and Esc gives it back.

use crate::aid::DrawerTab;
use crate::board::BOARD_W;
use crate::reference_view::Row;
use crate::workspace::{button, card_title, line_key, mono_block, LineKey, Modal, WorkspaceView, AMBER, CODE, DIM, HOVER, LG, RULE, TEXT};
use gpui::{div, prelude::*, px, rgb, Context, Div, FocusHandle, FontWeight, KeyDownEvent, ScrollHandle, SharedString, Stateful, Window};
use symbiote_core::model::{ClientMsg, RefLink};

const LIST_W: f32 = 236.0;

/// Focus and scrolling; what is open is `UiState.reference`.
pub(crate) struct ReferencePane {
    focus: FocusHandle,
    /// Where the keyboard was before the search field took it.
    back_to: Option<FocusHandle>,
    list: ScrollHandle,
    page: ScrollHandle,
}

impl ReferencePane {
    pub(crate) fn new(cx: &mut Context<WorkspaceView>) -> Self {
        Self { focus: cx.focus_handle(), back_to: None, list: ScrollHandle::new(), page: ScrollHandle::new() }
    }
}

impl WorkspaceView {
    pub(crate) fn reference_link(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let link = div().id("open-reference").flex_none().text_color(rgb(DIM)).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child("Reference");
        link.on_click(cx.listener(|this, _, window, cx| this.search_reference(window, cx)))
    }

    /// ⌘/ and the header's link: the Reference tab with the keyboard in its search field; once
    /// more puts both back.
    pub fn search_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reference.focus.is_focused(window) {
            self.leave_search(window);
            self.s.drawer.toggle(DrawerTab::Reference);
            return cx.notify();
        }
        self.close_modal(window, cx);
        self.s.drawer.open(DrawerTab::Reference);
        self.focus_search(window, cx);
        cx.notify();
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.app_focus(window, cx) {
            self.reference.back_to = Some(f);
        }
        window.focus(&self.reference.focus);
    }

    fn app_focus(&self, window: &Window, cx: &Context<Self>) -> Option<FocusHandle> {
        (!self.reference.focus.is_focused(window)).then(|| window.focused(cx)).flatten()
    }

    fn leave_search(&mut self, window: &mut Window) {
        if let Some(f) = self.reference.back_to.take() {
            window.focus(&f);
        }
    }

    /// Any link to a page. From the pane it opens beside the terminal; in the window it stays there.
    pub(crate) fn open_reference(&mut self, id: &str, cx: &mut Context<Self>) {
        symbiote_core::util::log("info", "reference_opened", serde_json::json!({"page": id}));
        self.s.reference.open_page(id);
        if !self.modal_is(Modal::Reference) {
            self.s.drawer.open(DrawerTab::Reference);
        }
        self.reference_top();
        cx.notify();
    }

    fn reference_top(&self) {
        self.reference.page.set_offset(gpui::point(px(0.0), px(0.0)));
    }

    /// Typing in the search field; the window sends its keys here too.
    pub(crate) fn on_reference_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut q = self.s.reference.query().to_string();
        if ev.keystroke.key == "escape" && q.is_empty() {
            self.leave_search(window);
            cx.stop_propagation();
            return cx.notify();
        }
        match line_key(&mut q, &ev.keystroke, cx) {
            LineKey::Pass => return,
            LineKey::Edited => {
                self.s.reference.set_query(q);
                self.reference.list.set_offset(gpui::point(px(0.0), px(0.0)));
            }
            LineKey::Enter => {
                if let Some(id) = self.s.best_hit() {
                    self.s.reference.open_hit(&id);
                }
            }
        }
        self.reference_top();
        cx.stop_propagation();
        cx.notify();
    }

    /// A link to a page as a small button.
    pub(crate) fn page_link(&self, id: impl Into<gpui::ElementId>, l: &RefLink, cx: &mut Context<Self>) -> Stateful<Div> {
        let page = l.id.clone();
        button(id, l.title.clone(), TEXT).on_click(cx.listener(move |this, _, _, cx| this.open_reference(&page, cx)))
    }

    /// `window`: the large version, whose keys always go to the search field.
    pub(crate) fn reference_body(&self, large: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let v = self.s.view_reference();
        let typing = large || self.reference.focus.is_focused(window);
        let hint = v.query.is_empty() && !typing;
        let shown = if hint { "Search  ⌘/".to_string() } else { format!("{}{}", v.query, if typing { "▏" } else { "" }) };
        let field = div()
            .id("reference-search")
            .flex_shrink_0()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(CODE))
            .border_1()
            .border_color(rgb(if typing { DIM } else { RULE }))
            .cursor_text()
            .text_color(rgb(if hint { DIM } else { TEXT }))
            .child(shown);
        // The window has the keyboard already.
        let field = if large { field } else { field.track_focus(&self.reference.focus).on_key_down(cx.listener(Self::on_reference_key)).on_click(cx.listener(|this, _, window, cx| this.focus_search(window, cx))) };

        let mut list = div().id("reference-list").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.reference.list);
        for (i, r) in v.rows.iter().enumerate() {
            list = list.child(self.reference_row(i, r, cx));
        }
        if v.nothing {
            list = list.child(div().py_1().text_color(rgb(DIM)).child("Nothing about that here. Try another word."));
        }
        let mut left = div().flex().flex_col().flex_shrink_0().w(px(if large { BOARD_W * 0.28 } else { LIST_W })).min_h_0().gap_2().child(field).child(list);
        if let Some(q) = v.ask {
            let ask = button("reference-ask", "Ask the assistant", crate::workspace::ASSISTANT).flex_shrink_0();
            left = left.child(ask.on_click(cx.listener(move |this, _, window, cx| {
                // The answer comes in the Focus pane, which the large window covers.
                this.close_modal(window, cx);
                this.send(ClientMsg::Input { text: q.clone() });
                cx.notify();
            })));
        }

        let mut right = div().id("reference-page").flex().flex_col().flex_1().min_w_0().min_h_0().gap_3().pr_2().overflow_y_scroll().track_scroll(&self.reference.page);
        if let Some(p) = v.page {
            right = right.child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(p.title)).child(crate::markdown::render(&p.markdown, TEXT, DIM, mono_block, cx));
            if !p.see.is_empty() {
                let links = p.see.iter().enumerate().map(|(i, l)| self.page_link(("reference-see", i), l, cx)).collect::<Vec<_>>();
                right = right.child(div().flex().flex_col().gap_1().child(card_title("See also")).child(div().flex().flex_wrap().gap_1().children(links)));
            }
            if !p.docs.is_empty() {
                let links = p.docs.iter().map(|d| crate::markdown::styled(d, TEXT, cx)).collect::<Vec<_>>();
                right = right.child(div().flex().flex_col().gap_1().child(card_title("Official documentation")).children(links));
            }
        }
        div().flex().flex_1().min_h_0().gap_4().child(left).child(right)
    }

    fn reference_row(&self, i: usize, r: &Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = |selected: bool| {
            let d = div().id(("reference-row", i)).flex_shrink_0().px_2().py(px(3.0)).rounded_md().cursor_pointer();
            if selected { d.bg(rgb(RULE)) } else { d.hover(|s| s.bg(rgb(HOVER))) }
        };
        match r {
            Row::Heading(t) => div().id(("reference-heading", i)).flex_shrink_0().px_2().pt_2().text_xs().text_color(rgb(DIM)).child(t.clone()),
            Row::Up => item(false).text_color(rgb(DIM)).child("‹ All topics").on_click(cx.listener(|this, _, _, cx| {
                this.s.reference.open_shelf(None);
                this.reference_top();
                cx.notify();
            })),
            Row::Shelf { id, title, about } => {
                let id = id.clone();
                item(false).child(div().font_weight(FontWeight::BOLD).child(title.clone())).child(div().text_xs().text_color(rgb(DIM)).child(about.clone())).on_click(cx.listener(move |this, _, _, cx| {
                    this.s.reference.open_shelf(Some(&id));
                    this.reference.list.set_offset(gpui::point(px(0.0), px(0.0)));
                    this.reference_top();
                    cx.notify();
                }))
            }
            Row::Page { id, title, selected } => {
                let id = id.clone();
                item(*selected).child(title.clone()).on_click(cx.listener(move |this, _, _, cx| this.open_reference(&id, cx)))
            }
            Row::Hit { id, title, shelf, selected } => {
                let id = id.clone();
                item(*selected).child(title.clone()).child(div().text_xs().text_color(rgb(DIM)).child(shelf.clone())).on_click(cx.listener(move |this, _, _, cx| {
                    this.s.reference.open_hit(&id);
                    this.reference_top();
                    cx.notify();
                }))
            }
        }
    }

    /// The Reference tab's buttons, on the drawer's bar.
    pub(crate) fn reference_controls(&self, cx: &mut Context<Self>) -> Div {
        let back = self.s.view_reference().can_back.then(|| {
            button("reference-back", "‹ Back", TEXT).on_click(cx.listener(|this, _, _, cx| {
                this.s.reference.go_back();
                this.reference_top();
                cx.notify();
            }))
        });
        let large = (!self.modal_is(Modal::Reference)).then(|| button("reference-large", "Open large", TEXT).on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Reference, window, cx))));
        div().flex().items_center().gap_2().children(back).children(large)
    }

    // ── pair mode ──

    /// The latest note, under the task. It waits there; nothing pops up or takes the keyboard.
    pub(crate) fn pair_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let n = self.s.view_pair_note()?;
        let turn = |id: &'static str, glyph: &'static str, to: Option<u64>, cx: &mut Context<Self>| match to {
            Some(to) => button(id, glyph, TEXT).on_click(cx.listener(move |this, _, _, cx| {
                this.s.pair_at = Some(to);
                cx.notify();
            })),
            None => button(id, glyph, RULE).cursor_default(),
        };
        let mut head = div().flex().items_center().gap_1().child(div().flex_1().font_weight(FontWeight::BOLD).text_color(rgb(crate::workspace::hex(n.tone))).child(n.by));
        if let Some(at) = n.at {
            head = head.child(turn("pair-prev", "‹", n.prev, cx)).child(div().text_xs().text_color(rgb(DIM)).child(at)).child(turn("pair-next", "›", n.next, cx));
        }
        let last = n.last;
        head = head.child(button("pair-dismiss", "×", DIM).on_click(cx.listener(move |this, _, _, cx| {
            this.s.pair_read = last;
            this.s.pair_at = None;
            cx.notify();
        })));
        let page = n.page.map(|p| div().flex().child(self.page_link("pair-page", &p, cx)));
        Some(div().flex().flex_col().gap_1().p_2().rounded_md().border_1().border_color(rgb(RULE)).child(head).child(crate::markdown::render(&n.text, TEXT, DIM, mono_block, cx)).children(page))
    }

    /// "Pair: off" beside the assistant's name; a click turns it on or off in the config file.
    pub(crate) fn pair_switch(&self, cx: &mut Context<Self>) -> Div {
        let on = self.s.flags.pair_mode;
        let label = div().id("pair-switch").text_xs().text_color(rgb(if on { TEXT } else { DIM })).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child(SharedString::from(self.s.view_pair_switch()));
        let label = label.on_click(cx.listener(move |this, _, _, cx| {
            this.pair_error = this.write_flag("pair_mode", !on).err();
            if this.pair_error.is_none() {
                this.s.flags.pair_mode = !on; // the daemon confirms within a few seconds
            }
            cx.notify();
        }));
        div().flex().flex_col().child(label).children(self.pair_error.clone().map(|e| div().text_xs().text_color(rgb(AMBER)).child(e)))
    }
}
