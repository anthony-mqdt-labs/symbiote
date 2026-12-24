//! The capstone board's window: steps on the left; on the right the selected step (what to do,
//! its check, its state) above its conversation. `view.rs` decides what shows (`BoardView`); the
//! daemon owns `CAPSTONE.md`. Nothing here opens by itself or changes a step without a click.

use crate::effects;
use crate::view::{agent_brief, BoardCheck, BoardRow, BoardStep, BoardView, Tone};
use crate::workspace::{button, card_title, hex, line_key, pill, row, LineKey, Modal, WorkspaceView, AMBER, CODE, DIM, GREEN, HOVER, LG, MD, MONO, RED, RULE, TEXT};
use gpui::{div, prelude::*, px, rgb, ClipboardItem, Context, Div, FontWeight, KeyDownEvent, SharedString, Stateful, Window};
use std::time::Instant;
use symbiote_core::model::{CapstoneOp, ClientMsg};

/// Wider than the other windows: a list and a detail side by side.
pub const BOARD_W: f32 = 1040.0;
pub const BOARD_H: f32 = 680.0;
const LIST_W: f32 = 290.0;

impl WorkspaceView {
    /// The header's link to the board, beside the track's name.
    pub(crate) fn board_link(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (label, tone) = self.s.view_board_link()?;
        let link = div().id("open-capstone").min_w_0().truncate().text_color(rgb(hex(tone))).cursor_pointer().hover(|s| s.text_color(rgb(TEXT))).child(label);
        Some(link.on_click(cx.listener(|this, _, window, cx| this.open_modal(Modal::Capstone, window, cx))))
    }

    fn send_board(&mut self, op: CapstoneOp, cx: &mut Context<Self>) {
        self.send(ClientMsg::Capstone { op });
        cx.notify();
    }

    /// Posts what is typed. `ask`: the connected assistant answers on the board.
    fn post(&mut self, ask: bool, cx: &mut Context<Self>) {
        let text = self.board_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.board_input.clear();
        self.send_board(CapstoneOp::Say { on: self.s.board_step.clone(), text, ask }, cx);
    }

    pub(crate) fn on_board_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if !self.s.board.as_ref().is_some_and(|b| b.exists) {
            return;
        }
        match line_key(&mut self.board_input, &ev.keystroke, cx) {
            LineKey::Enter => self.post(false, cx),
            LineKey::Edited => {}
            LineKey::Pass => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Runs the step's check in the Probe session, like Run probe. Its result reaches the board
    /// through the shell hook. Starting the check starts the step.
    fn run_check(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.s.board_step.clone() else { return };
        if self.s.board.iter().flat_map(|b| &b.steps).any(|s| s.id == id && s.state == "todo") {
            self.send_board(CapstoneOp::SetState { id: id.clone(), state: "doing".into() }, cx);
        }
        self.board_note = None;
        if self.run_in_probe(cmd, window, cx) {
            self.s.board_check = Some((id, Instant::now()));
            self.s.drawer.arrived(crate::aid::DrawerTab::Probe, crate::view::PROBE_KEY);
        } else {
            self.board_note = Some("No shell to run it in. Run the command in your terminal; the result shows here.".into());
        }
        cx.notify();
    }

    pub(crate) fn board_body(&mut self, cx: &mut Context<Self>) -> Div {
        self.s.board_read();
        let Some(v) = self.s.view_board(Instant::now(), symbiote_core::util::now_ms()) else {
            return div().text_color(rgb(DIM)).child("Choose a track first: its capstone shows up here.");
        };
        let mut body = div().flex().flex_col().flex_1().min_h_0().gap_3();
        for e in v.error.iter().chain(&self.board_note) {
            body = body.child(div().text_color(rgb(AMBER)).child(e.clone()));
        }
        if let Some(op) = v.create.clone() {
            let make = button("board-create", "Create CAPSTONE.md", TEXT).on_click(cx.listener(move |this, _, _, cx| this.send_board(op.clone(), cx)));
            return body
                .child(div().child(v.goal.clone()))
                .child(div().text_color(rgb(DIM)).child("This project has no board yet. It is one Markdown file in your project: the steps no lesson can test, their state, and messages between you and any agent."))
                .child(div().flex().child(make));
        }
        body.child(div().flex().flex_1().min_h_0().gap_4().child(self.board_list(&v, cx)).child(self.board_detail(v, cx)))
    }

    fn board_list(&self, v: &BoardView, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = div().id("board-list").flex().flex_col().flex_shrink_0().w(px(LIST_W)).min_h_0().gap_1().overflow_y_scroll();
        let item = |i: usize, r: Option<&BoardRow>, selected: bool, cx: &mut Context<Self>| {
            let id = r.map(|r| r.id.clone());
            let (mark, tone, title, color) = r.map_or(("≡", Tone::Dim, "Whole project".to_string(), TEXT), |r| (r.mark, r.tone, r.title.clone(), if r.waits { DIM } else { TEXT }));
            div()
                .id(("board-step", i))
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .when(selected, |d| d.bg(rgb(RULE)))
                .when(!selected, |d| d.hover(|s| s.bg(rgb(HOVER))))
                .child(row(div().w(px(12.0)).flex_shrink_0().text_color(rgb(hex(tone))).child(mark), div().flex_1().min_w_0().text_color(rgb(color)).child(title)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.s.board_step = id.clone();
                    this.board_note = None;
                    cx.notify();
                }))
        };
        list = list.child(item(0, None, v.step.is_none(), cx));
        let mut i = 0;
        for (group, rows) in &v.groups {
            list = list.child(div().px_2().pt_2().text_color(rgb(DIM)).child(group.clone()));
            for r in rows {
                i += 1;
                list = list.child(item(i, Some(r), r.selected, cx));
            }
        }
        list
    }

    fn board_detail(&self, v: BoardView, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut d = div().id("board-detail").flex().flex_col().flex_1().min_w_0().min_h_0().gap_3().overflow_y_scroll();
        d = match v.step {
            Some(s) => self.board_step(d, s, cx),
            None => d
                .child(div().text_size(px(MD)).font_weight(FontWeight::BOLD).child(v.title))
                .child(div().child(v.goal))
                .child(div().text_color(rgb(DIM)).child("Everything here is CAPSTONE.md in your project. Any agent can read it and answer on it: copy the brief below into one to connect it. An agent can ask you to review a step; only you mark it done.")),
        };
        let brief = button("board-brief", "Copy brief for an agent", TEXT).on_click(cx.listener(|this, _, _, cx| {
            let text = agent_brief(this.root(), &crate::client::daemon_bin(), this.s.board_step.as_deref());
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            this.board_note = Some("Brief copied. Paste it into the agent you want to work with.".into());
            cx.notify();
        }));
        let open = button("board-open", "Open CAPSTONE.md", TEXT).on_click(cx.listener(|this, _, _, _| crate::settings::open_in_editor(&symbiote_core::capstone::path(this.root()))));
        let (typed, color) = if self.board_input.is_empty() { ("Write a message, then press Enter".to_string(), DIM) } else { (format!("{}▏", self.board_input), TEXT) };
        let field = div().id("board-input").flex_1().min_w_0().p_2().rounded_md().bg(rgb(CODE)).when(effects::is_cafe(cx), effects::inset).border_1().border_color(rgb(DIM)).cursor_text().text_color(rgb(color)).child(typed);
        let mut send = div().flex().items_center().gap_2().child(field).child(button("board-post", "Post", TEXT).on_click(cx.listener(|this, _, _, cx| this.post(false, cx))));
        if v.can_ask {
            send = send.child(button("board-ask", "Ask assistant", TEXT).on_click(cx.listener(|this, _, _, cx| this.post(true, cx))));
        }
        d = d.child(div().flex().items_center().gap_2().pt_2().border_t_1().border_color(rgb(RULE)).child(card_title("Messages")).child(div().flex_1()).child(brief).child(open)).child(send);
        if v.answering {
            d = d.child(div().text_color(rgb(DIM)).child("The assistant is writing…"));
        }
        if v.messages.is_empty() {
            d = d.child(div().text_color(rgb(DIM)).child("No messages here yet."));
        }
        for m in v.messages {
            // Plain text: a message can come from any agent, so nothing in it turns into a link.
            d = d.child(div().flex().flex_col().pl_2().border_l_2().border_color(rgb(hex(m.tone))).child(div().text_color(rgb(DIM)).child(m.head)).children(m.text.lines().map(|l| div().child(if l.is_empty() { " ".to_string() } else { l.to_string() }))));
        }
        d
    }

    fn board_step(&self, mut d: Stateful<Div>, s: BoardStep, cx: &mut Context<Self>) -> Stateful<Div> {
        d = d.child(div().text_size(px(LG)).font_weight(FontWeight::BOLD).child(s.title));
        let mut states = div().flex().items_center().gap_1();
        for (i, (label, on, op)) in s.states.into_iter().enumerate() {
            let b = button(("board-state", i), label, if on { TEXT } else { DIM }).when(on, |b| b.font_weight(FontWeight::BOLD).border_1().border_color(rgb(TEXT)));
            states = states.child(b.on_click(cx.listener(move |this, _, _, cx| this.send_board(op.clone(), cx))));
        }
        d = d.child(states);
        if let Some(w) = s.waits {
            d = d.child(div().text_color(rgb(AMBER)).child(w));
        }
        if let Some(w) = s.why {
            d = d.child(crate::markdown::styled(&w, TEXT, cx));
        }
        for (i, h) in s.how.iter().enumerate() {
            d = d.child(row(div().flex_shrink_0().text_color(rgb(DIM)).child(format!("{}.", i + 1)), div().flex_1().min_w_0().child(crate::markdown::styled(h, TEXT, cx))));
        }
        if let Some(c) = s.check {
            d = d.child(self.board_check(c, cx));
        }
        if let Some(p) = s.proof {
            d = d.child(row(pill("Done when", GREEN), div().flex_1().min_w_0().child(crate::markdown::styled(&p, TEXT, cx))));
        }
        d
    }

    fn board_check(&self, c: BoardCheck, cx: &mut Context<Self>) -> Div {
        let cmd = c.cmd.clone();
        let run = button("board-check", if c.running { "Running…" } else { "Run check" }, if c.running { DIM } else { TEXT });
        let run = if c.running { run.cursor_default() } else { run.on_click(cx.listener(move |this, _, window, cx| this.run_check(&cmd, window, cx))) };
        let line = div().flex().items_center().gap_2().child(div().flex_1().min_w_0().p_2().rounded_md().bg(rgb(CODE)).font_family(MONO).text_xs().child(SharedString::from(c.cmd))).child(run);
        let note = match c.result {
            Some((text, Tone::Red)) => row(div().text_color(rgb(RED)).child(text), div().text_color(rgb(DIM)).child(if self.s.probe.started { "The output is in the drawer's Probe tab." } else { "" })),
            Some((text, _)) => div().text_color(rgb(GREEN)).child(text),
            None if c.running => div().text_color(rgb(DIM)).child("The output is in the drawer's Probe tab."),
            None => div(),
        };
        div().flex().flex_col().gap_1().child(line).child(note)
    }
}
