//! Automatic layout of diagrams: boxes and the edges between them placed as a layered graph (pipelines, dependency
//! graphs, flowcharts), a tree, or by forces (networks). Pure geometry: sizes and edges in, centres out; the
//! `diagram.layout` command moves the objects and their connectors follow.

use splinx_geom::Point;

/// How to lay out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// In layers along the direction, each edge pointing on from one layer to a later one, few crossings.
    #[default]
    Layered,
    /// A tree: each node centred over its children.
    Tree,
    /// Edges pull, everything pushes apart: networks without a direction.
    Force,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.to_ascii_lowercase().as_str() {
            "layered" | "layers" | "hierarchy" | "flow" | "dag" => Kind::Layered,
            "tree" => Kind::Tree,
            "force" | "network" | "organic" => Kind::Force,
            _ => return None,
        })
    }
}

/// Which way the layers (or a tree's levels) run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Down,
    Right,
    Up,
    Left,
}

impl Direction {
    pub fn parse(s: &str) -> Option<Direction> {
        Some(match s.to_ascii_lowercase().as_str() {
            "down" | "tb" | "top-bottom" => Direction::Down,
            "right" | "lr" | "left-right" => Direction::Right,
            "up" | "bt" | "bottom-top" => Direction::Up,
            "left" | "rl" | "right-left" => Direction::Left,
            _ => return None,
        })
    }

    fn across(self) -> bool {
        matches!(self, Direction::Right | Direction::Left)
    }
}

/// Layout options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub kind: Kind,
    pub direction: Direction,
    /// Between neighbours in a layer (pt).
    pub gap: f64,
    /// Between layers (pt).
    pub layer_gap: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self { kind: Kind::Layered, direction: Direction::Down, gap: 40.0, layer_gap: 60.0 }
    }
}

/// The centres for boxes of `sizes` (width, height) joined by `edges` (from, to), the layout's bounds starting at
/// (0, 0). `start` (the boxes' centres now) seeds the force layout so it tidies rather than reshuffles.
pub fn layout(sizes: &[(f64, f64)], edges: &[(usize, usize)], start: Option<&[Point]>, o: &Options) -> Vec<Point> {
    let n = sizes.len();
    if n == 0 {
        return vec![];
    }
    let mut edges: Vec<(usize, usize)> = edges.iter().copied().filter(|&(a, b)| a != b && a < n && b < n).collect();
    edges.sort_unstable();
    edges.dedup();
    let centres = match o.kind {
        Kind::Force => force(sizes, &edges, start, o),
        kind => {
            // worked out going down; across, the boxes are turned for it and the answer turned back
            let s: Vec<(f64, f64)> = if o.direction.across() { sizes.iter().map(|&(w, h)| (h, w)).collect() } else { sizes.to_vec() };
            let p = if kind == Kind::Tree { tree(&s, &edges, o) } else { layered(&s, &edges, o) };
            let p: Vec<Point> = if o.direction.across() { p.iter().map(|q| Point::new(q.y, q.x)).collect() } else { p };
            match o.direction {
                Direction::Up => p.iter().map(|q| Point::new(q.x, -q.y)).collect(),
                Direction::Left => p.iter().map(|q| Point::new(-q.x, q.y)).collect(),
                _ => p,
            }
        }
    };
    normalize(&centres, sizes)
}

/// Shift so the boxes' bounds start at (0, 0).
fn normalize(c: &[Point], sizes: &[(f64, f64)]) -> Vec<Point> {
    let x0 = c.iter().zip(sizes).map(|(p, s)| p.x - s.0 / 2.0).fold(f64::INFINITY, f64::min);
    let y0 = c.iter().zip(sizes).map(|(p, s)| p.y - s.1 / 2.0).fold(f64::INFINITY, f64::min);
    c.iter().map(|p| Point::new(p.x - x0, p.y - y0)).collect()
}

/// The edges with the cycles broken: each edge that closes a cycle (found depth first) turned round.
fn acyclic(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out_edges = vec![vec![]; n];
    for &(a, b) in edges {
        out_edges[a].push(b);
    }
    // 0 unseen, 1 on the stack, 2 done
    let mut state = vec![0u8; n];
    let mut back = std::collections::HashSet::new();
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0usize)];
        state[root] = 1;
        while let Some(&mut (v, ref mut i)) = stack.last_mut() {
            if let Some(&w) = out_edges[v].get(*i) {
                *i += 1;
                match state[w] {
                    0 => {
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => {
                        back.insert((v, w));
                    }
                    _ => {}
                }
            } else {
                state[v] = 2;
                stack.pop();
            }
        }
    }
    edges.iter().map(|&(a, b)| if back.contains(&(a, b)) { (b, a) } else { (a, b) }).collect()
}

/// Each node's layer: the longest path into it (sources in layer 0).
fn ranks(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0; n];
    let mut out_edges = vec![vec![]; n];
    for &(a, b) in edges {
        out_edges[a].push(b);
        indeg[b] += 1;
    }
    let mut rank = vec![0; n];
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&v| indeg[v] == 0).collect();
    while let Some(v) = queue.pop_front() {
        for &w in &out_edges[v] {
            rank[w] = rank[w].max(rank[v] + 1);
            indeg[w] -= 1;
            if indeg[w] == 0 {
                queue.push_back(w);
            }
        }
    }
    rank
}

/// The layered layout (Sugiyama's method), going down: cycles broken, layers by longest path, edges across several
/// layers given a point in each, the order in each layer by barycentres (sweeping down and up, the order with the
/// fewest crossings kept), then each node as near the mean of its neighbours as the gaps allow ([`pack`]).
fn layered(sizes: &[(f64, f64)], edges: &[(usize, usize)], o: &Options) -> Vec<Point> {
    let n = sizes.len();
    let dag = acyclic(n, edges);
    let rank = ranks(n, &dag);
    // the graph with points on long edges: nodes n.. are those points, no size
    let mut w: Vec<f64> = sizes.iter().map(|s| s.0).collect();
    let mut rank = rank;
    let mut links: Vec<(usize, usize)> = vec![];
    // each point's edge: its two ends
    let mut chain: Vec<Option<(usize, usize)>> = vec![None; n];
    for &(a, b) in &dag {
        let mut prev = a;
        for r in rank[a] + 1..rank[b] {
            let v = w.len();
            w.push(0.0);
            rank.push(r);
            chain.push(Some((a, b)));
            links.push((prev, v));
            prev = v;
        }
        links.push((prev, b));
    }
    let m = w.len();
    let layers_n = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut up = vec![vec![]; m];
    let mut down = vec![vec![]; m];
    for &(a, b) in &links {
        down[a].push(b);
        up[b].push(a);
    }
    // first order: as met depth first from the sources, so a node's children start out together
    let mut layers: Vec<Vec<usize>> = vec![vec![]; layers_n];
    let mut seen = vec![false; m];
    let visit = |root: usize, layers: &mut Vec<Vec<usize>>, seen: &mut Vec<bool>| {
        let mut stack = vec![root];
        while let Some(v) = stack.pop() {
            if seen[v] {
                continue;
            }
            seen[v] = true;
            layers[rank[v]].push(v);
            stack.extend(down[v].iter().rev().copied());
        }
    };
    for (v, ins) in up.iter().enumerate() {
        if ins.is_empty() {
            visit(v, &mut layers, &mut seen);
        }
    }
    for v in 0..m {
        visit(v, &mut layers, &mut seen);
    }
    let crossings = |layers: &[Vec<usize>]| -> usize {
        let mut pos = vec![0usize; m];
        for l in layers {
            for (i, &v) in l.iter().enumerate() {
                pos[v] = i;
            }
        }
        let mut total = 0;
        for l in layers {
            let es: Vec<(usize, usize)> = l.iter().flat_map(|&v| down[v].iter().map(move |&u| (v, u))).map(|(a, b)| (pos[a], pos[b])).collect();
            for i in 0..es.len() {
                for j in i + 1..es.len() {
                    let (a, b) = (es[i], es[j]);
                    if (a.0 < b.0 && a.1 > b.1) || (a.0 > b.0 && a.1 < b.1) {
                        total += 1;
                    }
                }
            }
        }
        total
    };
    let mut best = layers.clone();
    let mut best_x = crossings(&layers);
    for sweep in 0..16 {
        let downward = sweep % 2 == 0;
        let order: Vec<usize> = if downward { (1..layers_n).collect() } else { (0..layers_n.saturating_sub(1)).rev().collect() };
        for l in order {
            let mut pos = vec![0.0f64; m];
            let near = if downward { l - 1 } else { l + 1 };
            for (i, &v) in layers[near].iter().enumerate() {
                pos[v] = i as f64;
            }
            let mut keyed: Vec<(f64, usize, usize)> = layers[l]
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let nb = if downward { &up[v] } else { &down[v] };
                    let b = if nb.is_empty() { i as f64 } else { nb.iter().map(|&u| pos[u]).sum::<f64>() / nb.len() as f64 };
                    (b, i, v)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            layers[l] = keyed.into_iter().map(|k| k.2).collect();
        }
        let x = crossings(&layers);
        if x < best_x {
            best_x = x;
            best = layers.clone();
        }
    }
    let layers = best;
    // down: each layer as tall as its tallest node, the nodes centred in it
    let mut depth = vec![0.0f64; layers_n];
    let tall: Vec<f64> = (0..layers_n).map(|l| layers[l].iter().filter(|&&v| v < n).map(|&v| sizes[v].1).fold(0.0, f64::max)).collect();
    for l in 1..layers_n {
        depth[l] = depth[l - 1] + tall[l - 1] / 2.0 + o.layer_gap + tall[l] / 2.0;
    }
    // long edges' points hold their place as firmly as they are pulled
    let weight: Vec<f64> = chain.iter().map(|c| if c.is_some() { LONG } else { 1.0 }).collect();
    // across: packed, then each node pulled towards its neighbours' mean, sweeping down and up
    let mut x = vec![0.0f64; m];
    for l in &layers {
        let want: Vec<f64> = vec![0.0; l.len()];
        let xs = pack(l, &w, &want, &weight, o.gap);
        for (&v, xv) in l.iter().zip(xs) {
            x[v] = xv;
        }
    }
    for sweep in 0..48 {
        let downward = sweep % 2 == 0;
        let order: Vec<usize> = if downward { (1..layers_n).collect() } else { (0..layers_n.saturating_sub(1)).rev().collect() };
        for l in order {
            let want: Vec<f64> = layers[l]
                .iter()
                .map(|&v| {
                    // both neighbours on the last sweeps, so a parent sits between its children and parents
                    let nb: Vec<usize> = if sweep >= 8 {
                        up[v].iter().chain(&down[v]).copied().collect()
                    } else if downward {
                        up[v].clone()
                    } else {
                        down[v].clone()
                    };
                    // links to a long edge's points pull harder (Gansner et al.), so long edges run straight
                    // and the nodes they pass make way
                    let k = |u: usize| if chain[u].is_some() || chain[v].is_some() { LONG } else { 1.0 };
                    let total: f64 = nb.iter().map(|&u| k(u)).sum();
                    if nb.is_empty() { x[v] } else { nb.iter().map(|&u| k(u) * x[u]).sum::<f64>() / total }
                })
                .collect();
            let xs = pack(&layers[l], &w, &want, &weight, o.gap);
            for (&v, xv) in layers[l].iter().zip(xs) {
                x[v] = xv;
            }
        }
    }
    (0..n).map(|v| Point::new(x[v], depth[rank[v]])).collect()
}

/// How much harder a long edge pulls than a short one.
const LONG: f64 = 8.0;

/// Positions for the nodes `order` of widths `w`, in that order with `gap` between them, as near (least squares)
/// (weighted) to `want` as that allows: the centres less the room before each must not decrease, so that is an isotonic
/// regression, solved by pooling adjacent violators.
fn pack(order: &[usize], w: &[f64], want: &[f64], weight: &[f64], gap: f64) -> Vec<f64> {
    // offset of each from the first: the least distance from it
    let mut off = vec![0.0f64; order.len()];
    for i in 1..order.len() {
        off[i] = off[i - 1] + w[order[i - 1]] / 2.0 + gap + w[order[i]] / 2.0;
    }
    // pools of (weighted sum, weight, count), each a run of nodes sharing one start
    let mut pools: Vec<(f64, f64, usize)> = vec![];
    for i in 0..order.len() {
        let k = weight[order[i]];
        pools.push(((want[i] - off[i]) * k, k, 1));
        while pools.len() >= 2 {
            let (s1, k1, c1) = pools[pools.len() - 1];
            let (s0, k0, c0) = pools[pools.len() - 2];
            if s0 / k0 > s1 / k1 {
                pools.truncate(pools.len() - 2);
                pools.push((s0 + s1, k0 + k1, c0 + c1));
            } else {
                break;
            }
        }
    }
    let mut out = Vec::with_capacity(order.len());
    for (s, k, c) in pools {
        for _ in 0..c {
            let i = out.len();
            out.push(s / k + off[i]);
        }
    }
    out
}

/// The tree layout, going down: the roots (no edge in; else the first node) and each node's children in a first
/// walk, breadth first, any other edges left out; each node centred over its children, subtrees side by side.
fn tree(sizes: &[(f64, f64)], edges: &[(usize, usize)], o: &Options) -> Vec<Point> {
    let n = sizes.len();
    let mut out_edges = vec![vec![]; n];
    let mut indeg = vec![0; n];
    for &(a, b) in edges {
        out_edges[a].push(b);
        indeg[b] += 1;
    }
    let mut children: Vec<Vec<usize>> = vec![vec![]; n];
    let mut depth = vec![0usize; n];
    let mut seen = vec![false; n];
    let mut roots = vec![];
    let starts: Vec<usize> = (0..n).filter(|&v| indeg[v] == 0).chain(0..n).collect();
    for r in starts {
        if seen[r] {
            continue;
        }
        seen[r] = true;
        roots.push(r);
        let mut queue = std::collections::VecDeque::from([r]);
        while let Some(v) = queue.pop_front() {
            for &w in &out_edges[v] {
                if !seen[w] {
                    seen[w] = true;
                    depth[w] = depth[v] + 1;
                    children[v].push(w);
                    queue.push_back(w);
                }
            }
        }
    }
    // each subtree's width: its children side by side, or its own when wider
    fn span(v: usize, sizes: &[(f64, f64)], children: &[Vec<usize>], gap: f64, memo: &mut [f64]) -> f64 {
        let kids: f64 =
            children[v].iter().map(|&c| span(c, sizes, children, gap, memo)).sum::<f64>() + gap * children[v].len().saturating_sub(1) as f64;
        memo[v] = kids.max(sizes[v].0);
        memo[v]
    }
    let mut spans = vec![0.0; n];
    for &r in &roots {
        span(r, sizes, &children, o.gap, &mut spans);
    }
    let mut x = vec![0.0f64; n];
    fn place(v: usize, left: f64, spans: &[f64], children: &[Vec<usize>], gap: f64, x: &mut [f64]) {
        x[v] = left + spans[v] / 2.0;
        let kids: f64 = children[v].iter().map(|&c| spans[c]).sum::<f64>() + gap * children[v].len().saturating_sub(1) as f64;
        let mut l = left + (spans[v] - kids) / 2.0;
        for &c in &children[v] {
            place(c, l, spans, children, gap, x);
            l += spans[c] + gap;
        }
        // over the middle of its children (not of their room)
        if let (Some(&a), Some(&b)) = (children[v].first(), children[v].last()) {
            x[v] = (x[a] + x[b]) / 2.0;
        }
    }
    let mut left = 0.0;
    for &r in &roots {
        place(r, left, &spans, &children, o.gap, &mut x);
        left += spans[r] + o.gap;
    }
    let levels = depth.iter().copied().max().unwrap_or(0) + 1;
    let tall: Vec<f64> = (0..levels).map(|l| (0..n).filter(|&v| depth[v] == l).map(|v| sizes[v].1).fold(0.0, f64::max)).collect();
    let mut y = vec![0.0f64; levels];
    for l in 1..levels {
        y[l] = y[l - 1] + tall[l - 1] / 2.0 + o.layer_gap + tall[l] / 2.0;
    }
    (0..n).map(|v| Point::new(x[v], y[depth[v]])).collect()
}

/// The force layout (Fruchterman and Reingold): edges pull as d²/k, every pair pushes as k²/d for the ideal
/// length k (the boxes' mean size plus the gap), the steps capped by a cooling temperature; then overlapping
/// boxes pushed apart. Seeded from `start` (else a circle), so it is the same every time.
fn force(sizes: &[(f64, f64)], edges: &[(usize, usize)], start: Option<&[Point]>, o: &Options) -> Vec<Point> {
    let n = sizes.len();
    let mean = sizes.iter().map(|s| (s.0 + s.1) / 2.0).sum::<f64>() / n as f64;
    let k = mean + o.gap.max(o.layer_gap);
    let mut p: Vec<Point> = match start {
        Some(s) if s.len() == n => s.to_vec(),
        _ => (0..n)
            .map(|i| {
                let a = i as f64 / n as f64 * std::f64::consts::TAU;
                Point::new(k * n as f64 / 4.0 * a.cos(), k * n as f64 / 4.0 * a.sin())
            })
            .collect(),
    };
    // nudge coincident starts apart, the same way every time
    for i in 0..n {
        for j in 0..i {
            if (p[i] - p[j]).hypot() < 1e-6 {
                let a = i as f64 * 2.399963;
                p[i] += splinx_geom::Vec2::new(a.cos(), a.sin()) * k * 0.1;
            }
        }
    }
    let iterations = 300;
    let mut temp = k * 2.0;
    for _ in 0..iterations {
        let mut d = vec![splinx_geom::Vec2::ZERO; n];
        for i in 0..n {
            for j in i + 1..n {
                let v = p[i] - p[j];
                let len = v.hypot().max(1.0);
                let f = v / len * (k * k / len);
                d[i] += f;
                d[j] -= f;
            }
        }
        for &(a, b) in edges {
            let v = p[a] - p[b];
            let len = v.hypot().max(1.0);
            let f = v / len * (len * len / k);
            d[a] -= f;
            d[b] += f;
        }
        for i in 0..n {
            let len = d[i].hypot();
            if len > 0.0 {
                p[i] += d[i] / len * len.min(temp);
            }
        }
        temp = (temp * 0.985).max(k * 0.01);
    }
    // no overlaps: push overlapping pairs apart along the shallower way
    for _ in 0..100 {
        let mut moved = false;
        for i in 0..n {
            for j in i + 1..n {
                let ox = (sizes[i].0 + sizes[j].0) / 2.0 + o.gap / 2.0 - (p[i].x - p[j].x).abs();
                let oy = (sizes[i].1 + sizes[j].1) / 2.0 + o.gap / 2.0 - (p[i].y - p[j].y).abs();
                if ox > 0.0 && oy > 0.0 {
                    moved = true;
                    if ox < oy {
                        let s = if p[i].x >= p[j].x { 1.0 } else { -1.0 };
                        p[i].x += s * ox / 2.0;
                        p[j].x -= s * ox / 2.0;
                    } else {
                        let s = if p[i].y >= p[j].y { 1.0 } else { -1.0 };
                        p[i].y += s * oy / 2.0;
                        p[j].y -= s * oy / 2.0;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(c: &[Point], s: &[(f64, f64)]) -> bool {
        (0..c.len()).any(|i| (0..i).any(|j| (c[i].x - c[j].x).abs() < (s[i].0 + s[j].0) / 2.0 && (c[i].y - c[j].y).abs() < (s[i].1 + s[j].1) / 2.0))
    }

    #[test]
    fn layers_run_down_with_every_edge_pointing_on_and_nothing_overlapping() {
        // a diamond and a tail: 0 → 1, 0 → 2, 1 → 3, 2 → 3, 3 → 4, and a shortcut 0 → 4
        let s = vec![(100.0, 40.0); 5];
        let e = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (0, 4)];
        let c = layout(&s, &e, None, &Options::default());
        for &(a, b) in &e {
            assert!(c[b].y > c[a].y, "{a} → {b}: {c:?}");
        }
        assert_eq!(c[1].y, c[2].y);
        assert_eq!(c[1].y - c[0].y, 100.0, "40 tall + 60 apart");
        assert!(!overlap(&c, &s), "{c:?}");
        // a diamond alone is symmetric: its top and bottom centred between its sides
        let d = layout(&s[..4], &e[..4], None, &Options::default());
        assert!((d[0].x - (d[1].x + d[2].x) / 2.0).abs() < 1e-6 && (d[3].x - d[0].x).abs() < 1e-6, "{d:?}");
        // bounds from (0, 0)
        assert_eq!(c.iter().zip(&s).map(|(p, s)| p.y - s.1 / 2.0).fold(f64::INFINITY, f64::min), 0.0);
        // to the right: the same, turned
        let r = layout(&s, &e, None, &Options { direction: Direction::Right, ..Default::default() });
        for &(a, b) in &e {
            assert!(r[b].x > r[a].x);
        }
        assert_eq!(r[1].x - r[0].x, 160.0, "100 wide + 60 apart");
        // a cycle still lays out
        let c = layout(&s[..3], &[(0, 1), (1, 2), (2, 0)], None, &Options::default());
        assert!(!overlap(&c, &s[..3]));
    }

    #[test]
    fn a_long_edge_runs_straight_past_the_layers_it_skips() {
        // a pipeline with a shortcut over its second step: 1 → 3 past 2
        let s = vec![(150.0, 56.0); 6];
        let e = [(0, 1), (1, 2), (2, 3), (1, 3), (3, 4), (4, 5)];
        let c = layout(&s, &e, None, &Options { gap: 60.0, layer_gap: 54.0, ..Default::default() });
        // the line from 1's centre to 3's, where it passes 2's layer, clears 2's box by the gap
        let t = (c[2].y - c[1].y) / (c[3].y - c[1].y);
        let x = c[1].x + (c[3].x - c[1].x) * t;
        assert!((x - c[2].x).abs() >= 75.0 + 30.0, "{c:?}");
        // and the steps after it in line
        assert!((c[3].x - c[5].x).abs() < 1.0, "{c:?}");
    }

    #[test]
    fn barycentres_untangle_crossings() {
        // two parents whose children start out crossed
        let s = vec![(40.0, 20.0); 4];
        let c = layout(&s, &[(0, 3), (1, 2)], None, &Options::default());
        assert_eq!((c[0].x < c[1].x), (c[3].x < c[2].x), "no crossing: {c:?}");
    }

    #[test]
    fn a_tree_centres_each_parent_over_its_children() {
        let s = vec![(60.0, 30.0); 6];
        let e = [(0, 1), (0, 2), (0, 3), (1, 4), (1, 5)];
        let c = layout(&s, &e, None, &Options { kind: Kind::Tree, ..Default::default() });
        assert!((c[0].x - (c[1].x + c[3].x) / 2.0).abs() < 1e-6, "{c:?}");
        assert!((c[1].x - (c[4].x + c[5].x) / 2.0).abs() < 1e-6, "{c:?}");
        assert_eq!(c[4].y, c[5].y);
        assert!(!overlap(&c, &s));
    }

    #[test]
    fn forces_pull_neighbours_close_and_push_the_rest_apart_without_overlaps() {
        // two triangles joined by one edge
        let s = vec![(50.0, 30.0); 6];
        let e = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 3)];
        let c = layout(&s, &e, None, &Options { kind: Kind::Force, ..Default::default() });
        assert!(!overlap(&c, &s), "{c:?}");
        let d = |a: usize, b: usize| (c[a] - c[b]).hypot();
        assert!(d(0, 1) < d(0, 4) && d(3, 4) < d(1, 4), "{c:?}");
        // the same every time
        assert_eq!(c, layout(&s, &e, None, &Options { kind: Kind::Force, ..Default::default() }));
    }

    #[test]
    fn pack_keeps_order_and_gaps_nearest_to_what_is_wanted() {
        let w = [10.0, 10.0, 10.0];
        // all want 0: spread round it
        assert_eq!(pack(&[0, 1, 2], &w, &[0.0, 0.0, 0.0], &[1.0; 3], 10.0), vec![-20.0, 0.0, 20.0]);
        // far apart already: as wanted
        assert_eq!(pack(&[0, 1, 2], &w, &[0.0, 100.0, 200.0], &[1.0; 3], 10.0), vec![0.0, 100.0, 200.0]);
    }
}
