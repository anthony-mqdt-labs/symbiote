//! The map as a floating card over the terminal (docs/UX-ROADMAP-MODES.md, Phase 3). The drawer's
//! Map tab opens it; the terminal keeps its rows. Drag the header to move it and the corner to
//! resize it. Scroll pans; ⌘- or ctrl-scroll zooms at the cursor; −/+ zoom at the centre. A click
//! on a file focuses it: it and its neighbours stay lit, the rest dims, and the view centres on
//! it. Fit shows the whole map; a double click on the background does the same.
//!
//! `Cam` and `neighbours` are pure, so the maths is tested without a window.

use crate::app_menu::{MapFit, MapUnfocus, MapZoomIn, MapZoomOut};
use crate::diagram::{self, Layout};
use crate::effects;
use crate::workspace::{WorkspaceView, DRAWER_BAR_H, PANE_W};
use gpui::{
    canvas, div, point, prelude::*, px, rgb, size, AnyElement, Bounds, Context, CursorStyle, DispatchPhase, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point,
    ScrollWheelEvent, Size, Window,
};
use std::cell::Cell;
use serde_json::json;
use std::rc::Rc;
use symbiote_core::util::log;

const PANEL: u32 = 0x1c1d21;
const RULE: u32 = 0x2a2c31;
const TEXT: u32 = 0xe6e4df;
const DIM: u32 = 0x9a9890;
const HOVER: u32 = 0x34363c;
/// Edges away from the focus: faint, still traceable.
const FADED: u32 = 0x45474d;
const MONO: &str = "Menlo";

/// The layout is computed once at this width; zoom and pan do the rest, so resizing never reflows.
const LAYOUT_W: f32 = 900.0;
const HEADER_H: f32 = 36.0;
const FOOTER_H: f32 = 28.0;
pub const SIDE_W: f32 = 240.0;
const MIN_W: f32 = 360.0;
const MIN_H: f32 = 240.0;
/// Space kept between the card and the column edges when it is placed or clamped.
const MARGIN: f32 = 16.0;
const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 4.0;
/// Zoom factor per −/+ click.
const STEP: f32 = 1.25;
/// A focused file is shown at least this large.
const FOCUS_ZOOM: f32 = 1.0;

/// Content → viewport: `screen = content * zoom + pan`, in viewport pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub zoom: f32,
    pub pan: (f32, f32),
}

impl Cam {
    /// The whole layout, centred, as large as fits (never above 1.5×: small maps stay legible, not huge).
    pub fn fit(content: (f32, f32), view: (f32, f32)) -> Cam {
        let pad = 24.0;
        let zoom = ((view.0 - 2.0 * pad) / content.0.max(1.0)).min((view.1 - 2.0 * pad) / content.1.max(1.0)).clamp(ZOOM_MIN, 1.5);
        Cam { zoom, pan: ((view.0 - content.0 * zoom) / 2.0, (view.1 - content.1 * zoom) / 2.0) }
    }

    /// Zoom by `factor`, keeping the content under `anchor` (viewport px) where it is.
    pub fn zoom_at(self, factor: f32, anchor: (f32, f32)) -> Cam {
        let zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let k = zoom / self.zoom;
        Cam { zoom, pan: (anchor.0 - (anchor.0 - self.pan.0) * k, anchor.1 - (anchor.1 - self.pan.1) * k) }
    }

    /// Put content point `p` in the middle of the viewport at `zoom`.
    pub fn center_on(p: (f32, f32), zoom: f32, view: (f32, f32)) -> Cam {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        Cam { zoom, pan: (view.0 / 2.0 - p.0 * zoom, view.1 / 2.0 - p.1 * zoom) }
    }

    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x * self.zoom + self.pan.0, y * self.zoom + self.pan.1)
    }
}

/// Which nodes and edges stay lit when node `i` is focused: it, the edges touching it, and the
/// nodes at their other ends. Edges carry points, not ids, so an edge touches a box when one of
/// its ends lies on that box's border (layout puts every end on one).
pub fn neighbours(l: &Layout, i: usize) -> (Vec<bool>, Vec<bool>) {
    let on = |p: (f32, f32), n: &diagram::NodeBox| p.0 >= n.x - 1.5 && p.0 <= n.x + n.w + 1.5 && p.1 >= n.y - 1.5 && p.1 <= n.y + n.h + 1.5;
    let mut nodes = vec![false; l.nodes.len()];
    nodes[i] = true;
    let edges: Vec<bool> = l
        .edges
        .iter()
        .map(|e| {
            let touches = on(e.from, &l.nodes[i]) || on(e.to, &l.nodes[i]);
            if touches {
                for (j, n) in l.nodes.iter().enumerate() {
                    if on(e.from, n) || on(e.to, n) {
                        nodes[j] = true;
                    }
                }
            }
            touches
        })
        .collect();
    (nodes, edges)
}

#[derive(Clone, Copy, Debug)]
enum Drag {
    Move { grab: Point<Pixels>, start: Point<Pixels> },
    Pan { grab: Point<Pixels>, start: (f32, f32) },
    Resize { grab: Point<Pixels>, start: Size<Pixels> },
}

/// Where the card sits (relative to the terminal column), its size, and the view inside it.
/// Kept while the app runs, so closing and reopening the map puts it back where it was.
pub struct MapCard {
    /// `None` until first shown: then it is placed top-right in the column.
    origin: Option<Point<Pixels>>,
    size: Size<Pixels>,
    /// `None` = fit on the next render (first show, or a new map arrived).
    cam: Option<Cam>,
    /// The focused file's id.
    focus: Option<String>,
    drag: Option<Drag>,
    /// The layout the camera was set for (size + node count); a different one refits.
    seen: Option<(u32, u32, usize)>,
    /// The viewport's window position, written at paint, read by the zoom-at-cursor handler.
    viewport: Rc<Cell<Point<Pixels>>>,
}

/// Where the card's place and size are kept between launches.
const SAVED: &str = "map-card.json";

/// A saved place and size, if readable and at least the card's minimum. The column clamps it on
/// first show, so a smaller window still gets a card that fits.
fn parse_saved(text: &str) -> Option<(Point<Pixels>, Size<Pixels>)> {
    let b = crate::app_menu::parse_bounds(text)?;
    (f32::from(b.size.width) >= MIN_W && f32::from(b.size.height) >= MIN_H).then_some((b.origin, b.size))
}

impl Default for MapCard {
    fn default() -> Self {
        MapCard { origin: None, size: size(px(760.0), px(520.0)), cam: None, focus: None, drag: None, seen: None, viewport: Rc::new(Cell::new(Point::default())) }
    }
}

impl MapCard {
    /// The card where it was left last time, if that was saved.
    pub fn restored() -> Self {
        let saved = crate::app_menu::support_path(SAVED).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| parse_saved(&t));
        let mut m = MapCard::default();
        if let Some((o, sz)) = saved {
            (m.origin, m.size) = (Some(o), sz);
        }
        m
    }

    fn save(&self) {
        let (Some(o), Some(path)) = (self.origin, crate::app_menu::support_path(SAVED)) else { return };
        let res = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, crate::app_menu::frame_json(Bounds::new(o, self.size))));
        log(if res.is_ok() { "info" } else { "warn" }, "map_card_frame_saved", json!({"ok": res.is_ok(), "w": f32::from(self.size.width), "h": f32::from(self.size.height)}));
    }
}

/// The terminal column's size: the window minus the pane, the titlebar and the drawer's tab bar.
fn column(window: &Window) -> Size<Pixels> {
    let v = window.viewport_size();
    size(v.width - px(PANE_W + 1.0), v.height - px(crate::TITLEBAR_H + DRAWER_BAR_H + 1.0))
}

impl MapCard {
    fn view_size(&self, side: bool) -> (f32, f32) {
        let w = f32::from(self.size.width) - if side { SIDE_W } else { 0.0 };
        (w.max(1.0), (f32::from(self.size.height) - HEADER_H - FOOTER_H).max(1.0))
    }

    /// Keep the card inside the column, shrinking it if the window got smaller.
    fn clamp(&mut self, col: Size<Pixels>) {
        let (cw, ch) = (f32::from(col.width), f32::from(col.height));
        let w = f32::from(self.size.width).min(cw - 2.0 * MARGIN).max(MIN_W.min(cw));
        let h = f32::from(self.size.height).min(ch - 2.0 * MARGIN).max(MIN_H.min(ch));
        self.size = size(px(w), px(h));
        let o = self.origin.unwrap_or(point(px(cw - w - MARGIN), px(MARGIN)));
        let x = f32::from(o.x).clamp(0.0, (cw - w).max(0.0));
        let y = f32::from(o.y).clamp(0.0, (ch - h).max(0.0));
        self.origin = Some(point(px(x), px(y)));
    }

    fn drag_to(&mut self, at: Point<Pixels>, col: Size<Pixels>) -> bool {
        match self.drag {
            Some(Drag::Move { grab, start }) => self.origin = Some(start + (at - grab)),
            Some(Drag::Pan { grab, start }) => {
                let d = at - grab;
                if let Some(c) = self.cam.as_mut() {
                    c.pan = (start.0 + f32::from(d.x), start.1 + f32::from(d.y));
                }
            }
            Some(Drag::Resize { grab, start }) => {
                let d = at - grab;
                self.size = size((start.width + d.x).max(px(MIN_W)), (start.height + d.y).max(px(MIN_H)));
            }
            None => return false,
        }
        self.clamp(col);
        true
    }

    fn zoom(&mut self, factor: f32, side: bool) {
        let v = self.view_size(side);
        if let Some(c) = self.cam {
            self.cam = Some(c.zoom_at(factor, (v.0 / 2.0, v.1 / 2.0)));
        }
    }

    /// Focus file `i` (a second click on it clears focus) and centre the view on it.
    fn toggle_focus(&mut self, l: &Layout, i: usize, side: bool) {
        let n = &l.nodes[i];
        if self.focus.as_deref() == Some(n.id.as_str()) {
            self.focus = None;
            return;
        }
        self.focus = Some(n.id.clone());
        let zoom = self.cam.map_or(FOCUS_ZOOM, |c| c.zoom.max(FOCUS_ZOOM));
        self.cam = Some(Cam::center_on((n.x + n.w / 2.0, n.y + n.h / 2.0), zoom, self.view_size(side)));
    }

    /// Centre the view on the focused file, keeping the zoom.
    fn center(&mut self, l: &Layout, side: bool) {
        let Some(n) = self.focus.as_ref().and_then(|f| l.nodes.iter().find(|n| &n.id == f)) else { return };
        let zoom = self.cam.map_or(FOCUS_ZOOM, |c| c.zoom);
        self.cam = Some(Cam::center_on((n.x + n.w / 2.0, n.y + n.h / 2.0), zoom, self.view_size(side)));
    }

    /// Fit: the whole map, centred. Focus stays, so the lit neighbourhood is still marked.
    fn fit(&mut self, l: &Layout, side: bool) {
        self.cam = Some(Cam::fit((l.width, l.height), self.view_size(side)));
    }
}

/// The diagram's layout at the card's fixed layout width, or `None` when it can't be drawn
/// (over the node cap, or empty): the card then shows the text fallback instead.
/// Trimmed to what is drawn: the layout's own width is the wrap width (900), so a three-file
/// map would otherwise fit as a speck off to one side (seen 2026-12-08).
pub fn layout(graph: &symbiote_core::model::Graph) -> Option<Layout> {
    let mut l = diagram::layout(graph, LAYOUT_W);
    if l.too_big || l.nodes.is_empty() {
        return None;
    }
    let pts = l.nodes.iter().flat_map(|n| [(n.x, n.y), (n.x + n.w, n.y + n.h)]).chain(l.edges.iter().flat_map(|e| e.waypoints.iter().copied().chain([e.from, e.to])));
    let (x0, y0, x1, y1) = pts.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(a, b, c, d), (x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)));
    let shift = |p: &mut (f32, f32)| *p = (p.0 - x0, p.1 - y0);
    for n in &mut l.nodes {
        (n.x, n.y) = (n.x - x0, n.y - y0);
    }
    for e in &mut l.edges {
        shift(&mut e.from);
        shift(&mut e.to);
        e.waypoints.iter_mut().for_each(shift);
    }
    (l.width, l.height) = (x1 - x0, y1 - y0);
    Some(l)
}

fn tool(id: &'static str, label: impl Into<gpui::SharedString>) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .px_2()
        .py(px(2.0))
        .rounded(px(3.0))
        .bg(rgb(RULE))
        .text_color(rgb(TEXT))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(HOVER)))
        // A press on a control is not a press on the header: no drag starts.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
}

/// The card, absolutely placed in the terminal column. `title`, `controls` (paging, Show map),
/// `side` (map notes) and `fallback` (no drawable diagram: a card or the empty text) come from
/// the workspace's drawer view. `close` collapses the drawer.
#[allow(clippy::too_many_arguments)]
pub fn render(
    ws: &mut WorkspaceView,
    title: String,
    diagram: Option<Layout>,
    controls: Div,
    side: Option<Div>,
    fallback: Option<AnyElement>,
    window: &mut Window,
    cx: &mut Context<WorkspaceView>,
) -> gpui::Stateful<Div> {
    let has_side = side.is_some();
    let m = &mut ws.map;
    m.clamp(column(window));
    let sig = diagram.as_ref().map(|l| (l.width as u32, l.height as u32, l.nodes.len()));
    if sig != m.seen {
        m.seen = sig;
        m.cam = None;
        m.focus = None;
    }
    if let (None, Some(l)) = (m.cam, diagram.as_ref()) {
        m.cam = Some(Cam::fit((l.width, l.height), m.view_size(has_side)));
    }
    let origin = m.origin.unwrap_or_default();
    let card_size = m.size;
    let cam = m.cam;
    let focus = diagram.as_ref().and_then(|l| m.focus.as_ref().and_then(|f| l.nodes.iter().position(|n| &n.id == f)));
    let viewport_at = m.viewport.clone();
    let diagram = diagram.map(Rc::new);
    let diagram_for_keys = diagram.clone();

    // Window-wide move/up while dragging: the pointer may leave the card mid-drag (fast moves,
    // the resize corner) and the drag must follow it.
    let this = cx.entity().downgrade();
    let tracker = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let (a, b) = (this.clone(), this.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    let col = column(window);
                    let _ = a.update(cx, |w, cx| {
                        if w.map.drag_to(e.position, col) {
                            cx.notify();
                        }
                    });
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    let _ = b.update(cx, |w, cx| {
                        match w.map.drag.take() {
                            Some(Drag::Move { .. } | Drag::Resize { .. }) => w.map.save(),
                            Some(Drag::Pan { .. }) => {}
                            None => return,
                        }
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .size_0();

    // Header: title, focus chip, the drawer's controls, zoom tools, close. Drag it to move the card.
    let mut header = div()
        .id("map-header")
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(HEADER_H))
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgb(RULE))
        .cursor(CursorStyle::OpenHand)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|w, e: &MouseDownEvent, _, _| {
                w.map.drag = Some(Drag::Move { grab: e.position, start: w.map.origin.unwrap_or_default() });
            }),
        )
        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().font_weight(gpui::FontWeight::BOLD).child(title));
    if let (Some(i), Some(l)) = (focus, diagram.as_ref()) {
        let name = l.nodes[i].lines.join(" ");
        header = header.child(tool("map-unfocus", format!("{name}  ×")).flex_shrink_0().on_click(cx.listener(|w, _, _, cx| {
            w.map.focus = None;
            cx.notify();
        })));
    }
    header = header.child(div().flex_shrink_0().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(controls));
    if let (Some(c), Some(l)) = (cam, diagram.clone()) {
        let (l1, l2) = (l.clone(), l.clone());
        header = header
            .child(tool("map-zoom-out", "−").on_click(cx.listener(move |w, _, _, cx| {
                w.map.zoom(1.0 / STEP, has_side);
                cx.notify();
            })))
            .child(div().w(px(44.0)).flex_shrink_0().text_center().text_color(rgb(DIM)).child(format!("{:.0}%", c.zoom * 100.0)))
            .child(tool("map-zoom-in", "+").on_click(cx.listener(move |w, _, _, cx| {
                w.map.zoom(STEP, has_side);
                cx.notify();
            })))
            .child(tool("map-fit", "Fit").on_click(cx.listener(move |w, _, _, cx| {
                w.map.fit(&l1, has_side);
                cx.notify();
            })))
            .when(focus.is_some(), |h| {
                h.child(tool("map-center", "Center").on_click(cx.listener(move |w, _, _, cx| {
                    w.map.center(&l2, has_side);
                    cx.notify();
                })))
            });
    }
    header = header.child(tool("map-close", "×").on_click(cx.listener(|w, _, _, cx| w.toggle_drawer(cx))));

    // Body: the zoomable viewport, or the fallback card; the notes column beside it.
    let main: AnyElement = match (diagram, cam) {
        (Some(l), Some(c)) => viewport(l, c, focus, viewport_at, has_side, cx).into_any_element(),
        _ => div().flex_1().p_3().children(fallback).into_any_element(),
    };
    let mut body = div().flex().flex_1().min_h_0().child(main);
    if let Some(s) = side {
        body = body.child(div().w(px(SIDE_W)).flex_shrink_0().p_3().border_l_1().border_color(rgb(RULE)).child(s));
    }
    let footer = div()
        .flex()
        .items_center()
        .h(px(FOOTER_H))
        .px_3()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(RULE))
        .text_xs()
        .text_color(rgb(DIM))
        .child("Scroll to pan · ⌘-scroll or ⌘+/⌘− to zoom · ⌘0 fits · click a file to focus, Esc clears");
    let grip = div()
        .id("map-resize")
        .absolute()
        .right_0()
        .bottom_0()
        .size(px(16.0))
        .cursor(CursorStyle::ResizeUpLeftDownRight)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|w, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                w.map.drag = Some(Drag::Resize { grab: e.position, start: w.map.size });
            }),
        )
        .child(div().absolute().right(px(3.0)).bottom(px(3.0)).size(px(7.0)).border_r_1().border_b_1().border_color(rgb(DIM)));

    let keys = ws.map_keys.clone();
    let fit_l = diagram_for_keys;
    div()
        .id("map-card")
        .track_focus(&ws.map_keys)
        .key_context("MapCard")
        .capture_any_mouse_down(cx.listener(move |w, _, window, cx| {
            if !keys.is_focused(window) {
                w.map_return = window.focused(cx);
                window.focus(&keys);
            }
        }))
        .on_action(cx.listener(move |w, _: &MapFit, _, cx| {
            if let Some(l) = &fit_l {
                w.map.fit(l, has_side);
                cx.notify();
            }
        }))
        .on_action(cx.listener(move |w, _: &MapZoomIn, _, cx| {
            w.map.zoom(STEP, has_side);
            cx.notify();
        }))
        .on_action(cx.listener(move |w, _: &MapZoomOut, _, cx| {
            w.map.zoom(1.0 / STEP, has_side);
            cx.notify();
        }))
        .on_action(cx.listener(move |w, _: &MapUnfocus, _, cx| {
            if w.map.focus.take().is_some() {
                cx.notify();
            }
        }))
        .absolute()
        .left(origin.x)
        .top(origin.y)
        .w(card_size.width)
        .h(card_size.height)
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(4.0))
        .border_1()
        .border_color(rgb(RULE))
        .text_color(rgb(TEXT))
        .text_size(px(13.0))
        .occlude()
        .child(if effects::is_cafe(cx) { effects::kind_glass(effects::GlassKind::Frost, px(4.0), 1.0) } else { effects::glass(px(4.0), effects::modal_glass(PANEL, 1.0)) })
        .child(tracker)
        .child(header)
        .child(body)
        .child(footer)
        .child(grip)
}

/// The zoomable diagram: edges painted on a canvas, file boxes placed over it, both through `cam`.
fn viewport(l: Rc<Layout>, cam: Cam, focus: Option<usize>, viewport_at: Rc<Cell<Point<Pixels>>>, has_side: bool, cx: &mut Context<WorkspaceView>) -> gpui::Stateful<Div> {
    let lit = focus.map(|i| neighbours(&l, i));
    let node_lit = |i: usize| lit.as_ref().is_none_or(|(n, _)| n[i]);
    let edges_l = l.clone();
    let edge_lit: Vec<bool> = (0..l.edges.len()).map(|k| lit.as_ref().is_none_or(|(_, e)| e[k])).collect();
    let lines = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            viewport_at.set(bounds.origin);
            let o = bounds.origin;
            let at = |p: (f32, f32)| {
                let (x, y) = cam.at(p);
                point(o.x + px(x), o.y + px(y))
            };
            for (e, &on) in edges_l.edges.iter().zip(&edge_lit) {
                let (x0, y0) = cam.at(e.waypoints.last().copied().unwrap_or(e.from));
                let (x1, y1) = cam.at(e.to);
                let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(0.001);
                let (dx, dy) = ((x1 - x0) / len, (y1 - y0) / len);
                let head = 6.0 * cam.zoom.clamp(0.6, 2.0);
                let mut b = PathBuilder::stroke(px(if on && focus.is_some() { 2.0 } else { 1.25 }));
                b.move_to(at(e.from));
                for &w in &e.waypoints {
                    b.line_to(at(w));
                }
                b.line_to(at(e.to));
                let tip = point(o.x + px(x1), o.y + px(y1));
                for side in [-1.0, 1.0] {
                    b.move_to(tip);
                    b.line_to(point(o.x + px(x1 - dx * head - dy * head * 0.6 * side), o.y + px(y1 - dy * head + dx * head * 0.6 * side)));
                }
                if let Ok(path) = b.build() {
                    window.paint_path(path, rgb(if on { crate::workspace::edge_color(&e.kind) } else { FADED }));
                }
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();

    let boxes = l.nodes.iter().enumerate().map(|(i, n)| {
        let (x, y) = cam.at((n.x, n.y));
        let z = cam.zoom;
        let focused = focus == Some(i);
        let ll = l.clone();
        div()
            .id(("map-node", i))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(n.w * z))
            .h(px(n.h * z))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(px(3.0))
            .border_1()
            .border_color(rgb(if focused { TEXT } else { RULE }))
            .bg(rgb(PANEL))
            .opacity(if node_lit(i) { 1.0 } else { 0.35 })
            .font_family(MONO)
            .text_size(px(12.0 * z))
            .line_height(px(diagram::LINE_H * z))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(DIM)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |w, _, _, cx| {
                w.map.toggle_focus(&ll, i, has_side);
                cx.notify();
            }))
            .children(n.lines.iter().map(|t| div().child(t.clone())))
    });

    let legend = div()
        .absolute()
        .left(px(12.0))
        .bottom(px(8.0))
        .flex()
        .gap_3()
        .text_xs()
        .children(diagram::legend_kinds(&l).into_iter().map(|k| div().text_color(rgb(crate::workspace::edge_color(k))).child(format!("── {k}"))));

    let lf = l.clone();
    div()
        .id("map-viewport")
        .relative()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .cursor(CursorStyle::OpenHand)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |w, e: &MouseDownEvent, _, cx| {
                if e.click_count == 2 {
                    w.map.fit(&lf, has_side);
                    cx.notify();
                } else if let Some(c) = w.map.cam {
                    w.map.drag = Some(Drag::Pan { grab: e.position, start: c.pan });
                }
            }),
        )
        .on_scroll_wheel(cx.listener(move |w, e: &ScrollWheelEvent, _, cx| {
            let Some(c) = w.map.cam else { return };
            let d = e.delta.pixel_delta(px(16.0));
            let (dx, dy) = (f32::from(d.x), f32::from(d.y));
            w.map.cam = Some(if e.modifiers.platform || e.modifiers.control {
                let o = w.map.viewport.get();
                let anchor = (f32::from(e.position.x - o.x), f32::from(e.position.y - o.y));
                c.zoom_at((dy * 0.01).exp(), anchor)
            } else {
                Cam { pan: (c.pan.0 + dx, c.pan.1 + dy), ..c }
            });
            cx.notify();
        }))
        .child(lines)
        .children(boxes)
        .child(legend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbiote_core::model::{Graph, GraphEdge, GraphNode};

    #[test]
    fn fit_centres_and_zoom_keeps_the_anchor_still() {
        let c = Cam::fit((400.0, 200.0), (800.0, 400.0));
        assert!((c.zoom - 1.5).abs() < 1e-4, "a small map is capped at 1.5×, got {}", c.zoom);
        let mid = c.at((200.0, 100.0));
        assert!((mid.0 - 400.0).abs() < 1e-3 && (mid.1 - 200.0).abs() < 1e-3, "content centre lands on the view centre");
        let big = Cam::fit((4000.0, 400.0), (800.0, 400.0));
        assert!(big.zoom < 1.0, "a wide map shrinks to fit");

        let anchor = (123.0, 77.0);
        let before = ((anchor.0 - c.pan.0) / c.zoom, (anchor.1 - c.pan.1) / c.zoom);
        let z = c.zoom_at(1.7, anchor);
        let after = z.at(before);
        assert!((after.0 - anchor.0).abs() < 1e-3 && (after.1 - anchor.1).abs() < 1e-3, "the point under the cursor stays put");
        assert_eq!(Cam::fit((10.0, 10.0), (100.0, 100.0)).zoom_at(1000.0, (0.0, 0.0)).zoom, ZOOM_MAX);

        let f = Cam::center_on((50.0, 20.0), 2.0, (300.0, 200.0));
        assert_eq!(f.at((50.0, 20.0)), (150.0, 100.0));
    }

    #[test]
    fn layout_is_trimmed_to_what_is_drawn() {
        let node = |id: &str| GraphNode { id: id.into(), label: id.into() };
        let g = Graph { nodes: vec![node("a"), node("b")], edges: vec![GraphEdge { from: "a".into(), to: "b".into(), kind: "calls".into() }] };
        let l = layout(&g).unwrap();
        assert!(l.width < 200.0, "two small boxes, not the 900 px wrap width: {}", l.width);
        let x0 = l.nodes.iter().map(|n| n.x).fold(f32::MAX, f32::min);
        let y0 = l.nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
        assert_eq!((x0, y0), (0.0, 0.0), "drawn content starts at the origin");
    }

    #[test]
    fn focus_lights_a_file_its_edges_and_their_other_ends_only() {
        let node = |id: &str| GraphNode { id: id.into(), label: id.into() };
        let edge = |f: &str, t: &str| GraphEdge { from: f.into(), to: t.into(), kind: "calls".into() };
        let g = Graph { nodes: vec![node("a"), node("b"), node("c"), node("d")], edges: vec![edge("a", "b"), edge("b", "c"), edge("c", "d")] };
        let l = diagram::layout(&g, LAYOUT_W);
        let idx = |id: &str| l.nodes.iter().position(|n| n.id == id).unwrap();
        let (nodes, edges) = neighbours(&l, idx("b"));
        assert!(nodes[idx("a")] && nodes[idx("b")] && nodes[idx("c")], "b and both neighbours lit");
        assert!(!nodes[idx("d")], "d is two hops away: dimmed");
        assert_eq!(edges.iter().filter(|&&e| e).count(), 2, "a→b and b→c lit, c→d dimmed");
    }

    #[test]
    fn a_saved_frame_is_restored_only_if_sane() {
        let b = Bounds::new(point(px(40.0), px(30.0)), size(px(500.0), px(300.0)));
        assert_eq!(parse_saved(&crate::app_menu::frame_json(b)), Some((b.origin, b.size)));
        assert_eq!(parse_saved(r#"{"x":0,"y":0,"w":100,"h":300}"#), None, "narrower than the minimum");
        assert_eq!(parse_saved("garbage"), None);
    }

    #[test]
    fn the_card_stays_in_the_column() {
        let mut m = MapCard::default();
        let col = size(px(900.0), px(600.0));
        m.clamp(col);
        let o = m.origin.unwrap();
        assert_eq!((f32::from(o.x), f32::from(o.y)), (900.0 - 760.0 - MARGIN, MARGIN), "first shown top-right");
        m.drag = Some(Drag::Move { grab: point(px(0.0), px(0.0)), start: o });
        m.drag_to(point(px(5000.0), px(-5000.0)), col);
        let o = m.origin.unwrap();
        assert_eq!((f32::from(o.x), f32::from(o.y)), (900.0 - 760.0, 0.0), "dragged far: pinned to the edge");
        m.drag = Some(Drag::Resize { grab: point(px(0.0), px(0.0)), start: m.size });
        m.drag_to(point(px(-5000.0), px(-5000.0)), col);
        assert_eq!((f32::from(m.size.width), f32::from(m.size.height)), (MIN_W, MIN_H), "resize stops at the minimum");
        m.clamp(size(px(300.0), px(200.0)));
        assert!(f32::from(m.size.width) <= 300.0 && f32::from(m.size.height) <= 200.0, "a small window shrinks the card");
    }
}
