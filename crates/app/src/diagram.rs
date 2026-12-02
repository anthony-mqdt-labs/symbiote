//! Static node-link layout for Diagram aids (ROADMAP Chunk 2, static first). Pure and
//! deterministic: no GPUI types, so the same `Graph` always yields the same `Layout`.
//! Layered (Sugiyama-lite): longest-path layers, barycenter ordering, rows wrap at `max_w`.

use symbiote_core::model::{Graph, GraphNode};

/// Above this the card falls back to the text lines (`aid::diagram_lines`).
pub const MAX_NODES: usize = 40;
pub const MAX_BOX_W: f32 = 180.0;

#[derive(Clone, Debug, PartialEq)]
pub struct NodeBox {
    pub id: String,
    /// One or two display lines.
    pub lines: Vec<String>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeSeg {
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// Bend points between `from` and `to`; empty for a straight edge.
    pub waypoints: Vec<(f32, f32)>,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub nodes: Vec<NodeBox>,
    pub edges: Vec<EdgeSeg>,
    pub width: f32,
    pub height: f32,
    pub too_big: bool,
    /// Layer index per node, parallel to `nodes`.
    pub layers: Vec<usize>,
}

/// Menlo at `text_xs` (12px) is ~7.2px per char.
pub const CHAR_W: f32 = 7.2;
const PAD_X: f32 = 16.0;
const MIN_BOX_W: f32 = 48.0;
pub const BOX_H: f32 = 26.0;
/// Extra height per wrapped label line (boxes set this line height).
pub const LINE_H: f32 = 15.0;
const GAP_X: f32 = 12.0;
/// Vertical gap between rows; room for the edge lines.
const GAP_Y: f32 = 30.0;

pub fn layout(g: &Graph, max_w: f32) -> Layout {
    let mut nodes: Vec<_> = g.nodes.iter().collect();
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    nodes.dedup_by(|a, b| a.id == b.id);
    if nodes.len() > MAX_NODES {
        return Layout { too_big: true, ..Layout::default() };
    }
    let n = nodes.len();
    let idx = |id: &str| nodes.binary_search_by(|x| x.id.as_str().cmp(id)).ok();
    // Edges to unknown ids are dropped; sorted so node indexes (id order) drive the DFS.
    let mut edges: Vec<(usize, usize, &str)> = g.edges.iter().filter_map(|e| Some((idx(&e.from)?, idx(&e.to)?, e.kind.as_str()))).collect();
    edges.sort();
    edges.dedup();
    let mut succ = vec![vec![]; n];
    for &(f, t, _) in &edges {
        if succ[f].last() != Some(&t) {
            succ[f].push(t);
        }
    }

    // DFS in id order; an edge into a node still on the stack is a back edge and is ignored for
    // layering (self-loops included). Reverse post-order is a topological order of what remains.
    fn dfs(u: usize, succ: &[Vec<usize>], state: &mut [u8], fwd: &mut Vec<(usize, usize)>, post: &mut Vec<usize>) {
        state[u] = 1;
        for &v in &succ[u] {
            if state[v] == 1 {
                continue;
            }
            fwd.push((u, v));
            if state[v] == 0 {
                dfs(v, succ, state, fwd, post);
            }
        }
        state[u] = 2;
        post.push(u);
    }
    let (mut state, mut fwd, mut post) = (vec![0u8; n], vec![], vec![]);
    for u in 0..n {
        if state[u] == 0 {
            dfs(u, &succ, &mut state, &mut fwd, &mut post);
        }
    }
    let mut layer = vec![0usize; n];
    let mut preds = vec![vec![]; n];
    for &(u, v) in &fwd {
        preds[v].push(u);
    }
    for &u in post.iter().rev() {
        for &(a, v) in &fwd {
            if a == u {
                layer[v] = layer[v].max(layer[u] + 1);
            }
        }
    }

    let box_max = MAX_BOX_W.min(max_w).max(MIN_BOX_W);
    let max_chars = ((box_max - PAD_X) / CHAR_W).floor().max(1.0) as usize;
    let shown = display_labels(&nodes.iter().map(|&nd| nd.clone()).collect::<Vec<_>>());
    let mut boxes: Vec<NodeBox> = nodes
        .iter()
        .zip(shown)
        .map(|(nd, full)| {
            let lines = wrap_label(&full, max_chars);
            let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let w = (widest as f32 * CHAR_W + PAD_X).clamp(MIN_BOX_W, box_max);
            let h = BOX_H + LINE_H * (lines.len() - 1) as f32;
            NodeBox { id: nd.id.clone(), lines, x: 0.0, y: 0.0, w, h }
        })
        .collect();

    // Place layer by layer: order by barycenter of already-placed predecessors' centers, ties by
    // id; wrap into centered rows when a layer is wider than `max_w`.
    let mut y = 0.0;
    for l in 0..=layer.iter().copied().max().unwrap_or(0) {
        let bary = |v: usize, b: &[NodeBox]| if preds[v].is_empty() { 0.0 } else { preds[v].iter().map(|&p| b[p].x + b[p].w / 2.0).sum::<f32>() / preds[v].len() as f32 };
        let mut members: Vec<(f32, usize)> = (0..n).filter(|&v| layer[v] == l).map(|v| (bary(v, &boxes), v)).collect();
        members.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut row: Vec<usize> = vec![];
        let flush = |row: &mut Vec<usize>, boxes: &mut [NodeBox], y: &mut f32| {
            if row.is_empty() {
                return;
            }
            let row_w = row.iter().map(|&v| boxes[v].w).sum::<f32>() + GAP_X * (row.len() - 1) as f32;
            let row_h = row.iter().map(|&v| boxes[v].h).fold(BOX_H, f32::max);
            let mut x = ((max_w - row_w) / 2.0).max(0.0);
            for &v in row.iter() {
                boxes[v].x = x;
                boxes[v].y = *y;
                x += boxes[v].w + GAP_X;
            }
            *y += row_h + GAP_Y;
            row.clear();
        };
        let mut row_w = 0.0;
        for (_, v) in members {
            let w = boxes[v].w;
            if !row.is_empty() && row_w + GAP_X + w > max_w {
                flush(&mut row, &mut boxes, &mut y);
                row_w = 0.0;
            }
            row_w += if row.is_empty() { w } else { GAP_X + w };
            row.push(v);
        }
        flush(&mut row, &mut boxes, &mut y);
    }

    // Straight segments between facing sides: down/up between rows, sideways within a row.
    let live: Vec<(usize, usize, &str)> = edges.iter().copied().filter(|(f, t, _)| f != t).collect();
    let mut segs: Vec<EdgeSeg> = live
        .iter()
        .map(|&(f, t, kind)| {
            let (a, b) = (&boxes[f], &boxes[t]);
            let (from, to) = if b.y > a.y {
                ((a.x + a.w / 2.0, a.y + a.h), (b.x + b.w / 2.0, b.y))
            } else if b.y < a.y {
                ((a.x + a.w / 2.0, a.y), (b.x + b.w / 2.0, b.y + b.h))
            } else if b.x > a.x {
                ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + b.h / 2.0))
            } else {
                ((a.x, a.y + a.h / 2.0), (b.x + b.w, b.y + b.h / 2.0))
            };
            EdgeSeg { from, to, waypoints: vec![], kind: kind.to_string() }
        })
        .collect();
    // Edges arriving on the same side (top/bottom) of one box would share one arrowhead point;
    // spread them along that side instead, ordered by source x so they don't cross. Ties by edge
    // order, so the layout stays deterministic. Sideways (same-row) edges keep their midpoint.
    let mut groups: std::collections::BTreeMap<(usize, bool), Vec<usize>> = Default::default();
    for (i, &(_, t, _)) in live.iter().enumerate() {
        if segs[i].from.1 != segs[i].to.1 {
            groups.entry((t, segs[i].to.1 == boxes[t].y)).or_default().push(i);
        }
    }
    for ((t, _), mut group) in groups {
        if group.len() < 2 {
            continue;
        }
        group.sort_by(|&a, &b| segs[a].from.0.total_cmp(&segs[b].from.0).then(a.cmp(&b)));
        let (b, k) = (&boxes[t], group.len() as f32);
        for (j, &i) in group.iter().enumerate() {
            segs[i].to.0 = b.x + b.w * (j as f32 + 1.0) / (k + 1.0);
        }
    }
    // Edges that skip rows would run straight through boxes in the rows between (and read as a
    // duplicate arrow). Bend those down a clear vertical lane beside the boxes they'd cross, on
    // the side nearer the straight line (right if left would leave the card).
    // ponytail: the first/last leg can still clip a taller neighbor in the source row's corner.
    for e in segs.iter_mut() {
        let (lo, hi) = (e.from.1.min(e.to.1), e.from.1.max(e.to.1));
        let mid: Vec<&NodeBox> = boxes.iter().filter(|b| b.y >= lo && b.y + b.h <= hi).collect();
        let x_at = |y: f32| e.from.0 + (e.to.0 - e.from.0) * (y - e.from.1) / (e.to.1 - e.from.1);
        let hit: Vec<&&NodeBox> = mid
            .iter()
            .filter(|b| {
                let (p, q) = (x_at(b.y), x_at(b.y + b.h));
                p.max(q) > b.x && p.min(q) < b.x + b.w
            })
            .collect();
        if hit.is_empty() {
            continue;
        }
        let lane = |mut x: f32, left: bool| {
            while let Some(b) = mid.iter().find(|b| x > b.x - 1.0 && x < b.x + b.w + 1.0) {
                x = if left { b.x - GAP_X / 2.0 } else { b.x + b.w + GAP_X / 2.0 };
            }
            x
        };
        let left = lane(hit.iter().map(|b| b.x).fold(f32::MAX, f32::min) - GAP_X / 2.0, true);
        let right = lane(hit.iter().map(|b| b.x + b.w).fold(0.0, f32::max) + GAP_X / 2.0, false);
        let m = x_at((lo + hi) / 2.0);
        let wx = if left < 0.0 || right - m < m - left { right } else { left };
        let top = mid.iter().map(|b| b.y).fold(f32::MAX, f32::min) - GAP_Y / 2.0;
        let bot = mid.iter().map(|b| b.y + b.h).fold(0.0, f32::max) + GAP_Y / 2.0;
        e.waypoints = if e.from.1 < e.to.1 { vec![(wx, top), (wx, bot)] } else { vec![(wx, bot), (wx, top)] };
    }
    let width = boxes.iter().map(|b| b.x + b.w).chain(segs.iter().flat_map(|e| e.waypoints.iter().map(|p| p.0))).fold(0.0, f32::max);
    Layout { nodes: boxes, edges: segs, width, height: (y - GAP_Y).max(0.0), too_big: false, layers: layer }
}

/// At most two lines of at most `max` chars. Breaks after the last `/`, space, `.`, `(`, `,`, `_`
/// or `-` that fits (if past the first third), else mid-word; an overflowing second line ends in `…`.
fn wrap_label(s: &str, max: usize) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= max {
        return vec![s.to_string()];
    }
    let cut = (1..=max).rev().find(|&i| i > max / 3 && matches!(c[i - 1], '/' | ' ' | '.' | '(' | ',' | '_' | '-')).unwrap_or(max);
    let first: String = c[..cut].iter().collect::<String>().trim_end().to_string();
    let rest: Vec<char> = c[cut..].iter().copied().skip_while(|ch| *ch == ' ').collect();
    let second: String = if rest.len() > max { rest[..max - 1].iter().chain(['…'].iter()).collect() } else { rest.iter().collect() };
    vec![first, second]
}

/// Labels to show per node, parallel to `nodes`. Unique labels stay as-is; a label shared with a
/// node of a different id becomes the shortest `/`-suffix of its id that no such node shares
/// (`src/key.rs` vs `tests/key.rs`), or the whole id if none does.
pub fn display_labels(nodes: &[GraphNode]) -> Vec<String> {
    // Byte index where the last `k` segments of `id` start (0 = whole id).
    let suffix = |id: &str, k: usize| id.rmatch_indices('/').nth(k - 1).map_or(0, |(i, _)| i + 1);
    nodes
        .iter()
        .map(|n| {
            let rivals: Vec<&str> = nodes.iter().filter(|m| m.label == n.label && m.id != n.id).map(|m| m.id.as_str()).collect();
            if rivals.is_empty() {
                return n.label.clone();
            }
            let segs = n.id.split('/').count();
            (1..=segs)
                .map(|k| &n.id[suffix(&n.id, k)..])
                .find(|s| rivals.iter().all(|r| *r != *s && !r.ends_with(&format!("/{s}"))))
                .unwrap_or(&n.id)
                .to_string()
        })
        .collect()
}

/// First line of the text fallback when the graph is too big to draw.
pub fn fallback_header(files: usize) -> String {
    format!("{files} files — too many to draw; showing connections as text")
}

/// Edge kinds present in the layout, sorted: the legend shows only these.
pub fn legend_kinds(l: &Layout) -> Vec<&str> {
    let kinds: std::collections::BTreeSet<&str> = l.edges.iter().map(|e| e.kind.as_str()).collect();
    kinds.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbiote_core::model::{GraphEdge, GraphNode};

    fn graph(nodes: &[&str], edges: &[(&str, &str)]) -> Graph {
        Graph {
            nodes: nodes.iter().map(|n| GraphNode { id: n.to_string(), label: n.to_string() }).collect(),
            edges: edges.iter().map(|(f, t)| GraphEdge { from: f.to_string(), to: t.to_string(), kind: "calls".into() }).collect(),
        }
    }

    fn layer_of(l: &Layout, id: &str) -> usize {
        l.layers[l.nodes.iter().position(|n| n.id == id).unwrap()]
    }

    fn node<'a>(l: &'a Layout, id: &str) -> &'a NodeBox {
        l.nodes.iter().find(|n| n.id == id).unwrap()
    }

    /// Does segment p→q pass through the interior of `b` (touching its border doesn't count)?
    /// Liang–Barsky clip against the box shrunk by half a pixel.
    fn seg_hits_box(p: (f32, f32), q: (f32, f32), b: &NodeBox) -> bool {
        let (x0, y0, x1, y1) = (b.x + 0.5, b.y + 0.5, b.x + b.w - 0.5, b.y + b.h - 0.5);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (pk, qk) in [(-dx, p.0 - x0), (dx, x1 - p.0), (-dy, p.1 - y0), (dy, y1 - p.1)] {
            if pk == 0.0 {
                if qk < 0.0 {
                    return false;
                }
            } else if pk < 0.0 {
                t0 = t0.max(qk / pk);
            } else {
                t1 = t1.min(qk / pk);
            }
        }
        t0 < t1
    }

    /// The box whose border holds point `p` (an edge's own endpoint box).
    fn owns(b: &NodeBox, p: (f32, f32)) -> bool {
        p.0 >= b.x - 0.01 && p.0 <= b.x + b.w + 0.01 && p.1 >= b.y - 0.01 && p.1 <= b.y + b.h + 0.01
    }

    #[test]
    fn skip_layer_edges_route_around_boxes() {
        // The go track's slice 00 map: validate_test.go → job.go skips a row past validate.go.
        let g = graph(&["validate_test.go", "validate.go", "job.go"], &[("validate_test.go", "validate.go"), ("validate.go", "job.go"), ("validate_test.go", "job.go")]);
        for w in [180.0, 300.0, 400.0, 600.0] {
            let l = layout(&g, w);
            assert_eq!(l, layout(&g, w));
            assert_eq!([layer_of(&l, "validate_test.go"), layer_of(&l, "validate.go"), layer_of(&l, "job.go")], [0, 1, 2]);
            for e in &l.edges {
                let pts: Vec<(f32, f32)> = std::iter::once(e.from).chain(e.waypoints.iter().copied()).chain(std::iter::once(e.to)).collect();
                for s in pts.windows(2) {
                    for b in l.nodes.iter().filter(|b| !owns(b, e.from) && !owns(b, e.to)) {
                        assert!(!seg_hits_box(s[0], s[1], b), "w={w}: segment {s:?} of {e:?} crosses {}", b.id);
                    }
                }
            }
            assert_eq!(l.edges.iter().filter(|e| !e.waypoints.is_empty()).count(), 1, "only the skip edge bends: {:?}", l.edges);
            assert!(l.edges.iter().flat_map(|e| &e.waypoints).all(|p| p.0 >= 0.0 && p.0 <= l.width), "bends stay inside the card");
        }
    }

    #[test]
    fn same_graph_same_layout() {
        let g = graph(&["c", "a", "b", "d"], &[("a", "b"), ("b", "c"), ("a", "d"), ("d", "c")]);
        let l = layout(&g, 400.0);
        assert_eq!(l.nodes.len(), 4);
        assert_eq!(l, layout(&g, 400.0));
        assert_eq!(l, layout(&g.clone(), 400.0));
    }

    #[test]
    fn chain_gives_three_layers_in_order() {
        let l = layout(&graph(&["c", "b", "a"], &[("a", "b"), ("b", "c")]), 400.0);
        assert_eq!([layer_of(&l, "a"), layer_of(&l, "b"), layer_of(&l, "c")], [0, 1, 2]);
        assert!(node(&l, "a").y < node(&l, "b").y && node(&l, "b").y < node(&l, "c").y);
        assert_eq!(l.edges.len(), 2);
    }

    #[test]
    fn cycle_terminates_and_is_deterministic() {
        let g = graph(&["a", "b", "c"], &[("a", "b"), ("b", "c"), ("c", "a")]);
        let l = layout(&g, 400.0);
        assert_eq!(l, layout(&g, 400.0));
        // DFS from "a" (sorted first) keeps a→b→c and drops the back edge c→a.
        assert_eq!([layer_of(&l, "a"), layer_of(&l, "b"), layer_of(&l, "c")], [0, 1, 2]);
        assert_eq!(l.edges.len(), 3, "back edge is still drawn");
    }

    #[test]
    fn barycenter_orders_children_under_their_parents() {
        // Layer 0: p, q (by id). x hangs under q, y under p → layer 1 order is y, x.
        let l = layout(&graph(&["p", "q", "x", "y"], &[("q", "x"), ("p", "y")]), 400.0);
        assert!(node(&l, "p").x < node(&l, "q").x);
        assert!(node(&l, "y").x < node(&l, "x").x);
        // Ties (same barycenter) break by id.
        let l = layout(&graph(&["r", "m", "k"], &[("r", "m"), ("r", "k")]), 400.0);
        assert!(node(&l, "k").x < node(&l, "m").x);
    }

    #[test]
    fn over_forty_nodes_is_too_big() {
        let ids: Vec<String> = (0..41).map(|i| format!("n{i}")).collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let l = layout(&graph(&refs, &[]), 400.0);
        assert!(l.too_big);
        assert!(l.nodes.is_empty());
        assert!(!layout(&graph(&refs[..40], &[]), 400.0).too_big);
    }

    #[test]
    fn twelve_nodes_never_overlap_and_fit_width() {
        let ids: Vec<String> = (0..12).map(|i| format!("module_{i}")).collect();
        let r: Vec<&str> = ids.iter().map(String::as_str).collect();
        let edges = [(r[0], r[1]), (r[0], r[2]), (r[0], r[3]), (r[0], r[4]), (r[0], r[5]), (r[0], r[6]), (r[1], r[7]), (r[2], r[8]), (r[3], r[9]), (r[9], r[10]), (r[10], r[11]), (r[4], r[11])];
        let l = layout(&graph(&r, &edges), 300.0);
        assert_eq!(l.nodes.len(), 12);
        for (i, a) in l.nodes.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= 300.0 + 0.01, "{} outside width", a.id);
            for b in &l.nodes[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{} overlaps {}", a.id, b.id);
            }
        }
        assert!(l.height >= l.nodes.iter().map(|n| n.y + n.h).fold(0.0, f32::max));
    }

    #[test]
    fn many_edges_into_one_box_spread_along_its_top() {
        let g = graph(&["a", "b", "c", "d", "t"], &[("a", "t"), ("b", "t"), ("c", "t"), ("d", "t")]);
        let l = layout(&g, 400.0);
        assert_eq!(l, layout(&g, 400.0));
        let t = node(&l, "t");
        assert!(l.edges.iter().all(|e| e.to.1 == t.y && e.to.0 > t.x && e.to.0 < t.x + t.w), "{:?}", l.edges);
        // Ordered by source x (no crossings) and therefore all distinct.
        let mut e = l.edges.clone();
        e.sort_by(|a, b| a.from.0.total_cmp(&b.from.0));
        assert!(e.windows(2).all(|w| w[0].to.0 < w[1].to.0), "{e:?}");
        // A single incoming edge keeps the center.
        let one = layout(&graph(&["a", "t"], &[("a", "t")]), 400.0);
        let t = node(&one, "t");
        assert_eq!(one.edges[0].to.0, t.x + t.w / 2.0);
    }

    #[test]
    fn legend_lists_only_present_kinds() {
        assert_eq!(legend_kinds(&layout(&graph(&["a", "b"], &[("a", "b")]), 400.0)), ["calls"]);
        assert!(legend_kinds(&layout(&graph(&["a"], &[]), 400.0)).is_empty());
        let mut g = graph(&["a", "b", "c"], &[("a", "b"), ("b", "c")]);
        g.edges[1].kind = "imports".into();
        assert_eq!(legend_kinds(&layout(&g, 400.0)), ["calls", "imports"]);
    }

    fn gn(id: &str) -> GraphNode {
        GraphNode { id: id.into(), label: id.rsplit('/').next().unwrap().into() }
    }

    fn labels(ids: &[&str]) -> Vec<String> {
        display_labels(&ids.iter().map(|i| gn(i)).collect::<Vec<_>>())
    }

    #[test]
    fn display_labels_unique_names_stay_short() {
        assert_eq!(labels(&["src/main.rs", "src/lib.rs", "a/b/c/util.rs"]), ["main.rs", "lib.rs", "util.rs"]);
    }

    #[test]
    fn display_labels_src_vs_tests() {
        assert_eq!(labels(&["src/key.rs", "tests/key.rs", "src/main.rs"]), ["src/key.rs", "tests/key.rs", "main.rs"]);
        assert_eq!(labels(&["src/index/mod.rs", "src/mod.rs"]), ["index/mod.rs", "src/mod.rs"]);
    }

    #[test]
    fn display_labels_three_way_collision_needs_two_segments() {
        assert_eq!(labels(&["a/src/x.rs", "b/src/x.rs", "tests/x.rs"]), ["a/src/x.rs", "b/src/x.rs", "tests/x.rs"]);
        assert_eq!(labels(&["a/x.rs", "b/x.rs", "c/x.rs"]), ["a/x.rs", "b/x.rs", "c/x.rs"]);
    }

    #[test]
    fn display_labels_deeply_nested() {
        assert_eq!(labels(&["p/q/r/s/t/mod.rs", "p/q/r/z/t/mod.rs", "mod.rs"]), ["s/t/mod.rs", "z/t/mod.rs", "mod.rs"]);
        // One id is a suffix of another: the shorter falls back to its whole id.
        assert_eq!(labels(&["x/mod.rs", "y/x/mod.rs"]), ["x/mod.rs", "y/x/mod.rs"]);
        // Duplicate ids are the same file, not a collision.
        assert_eq!(labels(&["src/a.rs", "src/a.rs"]), ["a.rs", "a.rs"]);
    }

    #[test]
    fn colliding_box_labels_are_distinct_and_deterministic() {
        let g = Graph { nodes: vec![gn("tests/key.rs"), gn("src/key.rs"), gn("src/main.rs")], edges: vec![] };
        let l = layout(&g, 400.0);
        assert_eq!(l, layout(&g, 400.0));
        assert_eq!(node(&l, "src/key.rs").lines, ["src/key.rs"]);
        assert_eq!(node(&l, "tests/key.rs").lines, ["tests/key.rs"]);
        assert_eq!(node(&l, "src/main.rs").lines, ["main.rs"]);
    }

    #[test]
    fn fallback_header_says_why() {
        assert_eq!(fallback_header(57), "57 files — too many to draw; showing connections as text");
    }

    #[test]
    fn long_labels_wrap_to_two_lines_then_truncate() {
        // max_w 180 → 22 chars per line: wraps at the space, nothing lost.
        let g = Graph { nodes: vec![GraphNode { id: "a".into(), label: "errors.Is(wrapped, ErrNotFound)".into() }], edges: vec![] };
        let n = &layout(&g, 180.0).nodes[0];
        assert_eq!(n.lines, ["errors.Is(wrapped,", "ErrNotFound)"]);
        assert_eq!(n.h, BOX_H + LINE_H);
        // Short labels stay one line at the one-line height.
        let n = &layout(&graph(&["main.rs"], &[]), 400.0).nodes[0];
        assert_eq!((n.lines.clone(), n.h), (vec!["main.rs".to_string()], BOX_H));
        // Past two lines: second line ends in an ellipsis, width still clamped.
        let g = Graph { nodes: vec![GraphNode { id: "a".into(), label: "x".repeat(200) }], edges: vec![] };
        let n = &layout(&g, 400.0).nodes[0];
        assert!(n.w <= MAX_BOX_W);
        assert_eq!(n.lines.len(), 2);
        assert!(n.lines[1].ends_with('…'));
        assert!(n.lines.iter().all(|l| l.chars().count() as f32 * CHAR_W + 16.0 <= n.w + 0.01));
    }

    #[test]
    fn two_line_boxes_never_overlap() {
        let ids: Vec<String> = (0..10).map(|i| if i % 2 == 0 { format!("pkg/handlers/very_long_name_{i}.go") } else { format!("m{i}") }).collect();
        let r: Vec<&str> = ids.iter().map(String::as_str).collect();
        let edges = [(r[0], r[1]), (r[0], r[2]), (r[1], r[3]), (r[2], r[4]), (r[4], r[5]), (r[5], r[6]), (r[6], r[7]), (r[7], r[8]), (r[8], r[9])];
        let g = Graph { nodes: r.iter().map(|n| GraphNode { id: n.to_string(), label: n.to_string() }).collect(), edges: edges.iter().map(|(f, t)| GraphEdge { from: f.to_string(), to: t.to_string(), kind: "calls".into() }).collect() };
        let l = layout(&g, 300.0);
        assert_eq!(l, layout(&g, 300.0));
        assert!(l.nodes.iter().any(|n| n.lines.len() == 2));
        for (i, a) in l.nodes.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= 300.0 + 0.01, "{} outside width", a.id);
            for b in &l.nodes[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{} overlaps {}", a.id, b.id);
            }
        }
        assert!(l.height >= l.nodes.iter().map(|n| n.y + n.h).fold(0.0, f32::max));
    }
}
