//! Connectors: a path that joins two objects and stays joined. Its geometry follows its ends: the engine draws it again
//! whenever either object moves or changes size ([`Connector::path`]); its look is the path's own (stroke, dashes,
//! arrowheads).
//!
//! Each end is an object and a side of its bounds: `auto` picks the sides facing each other (left/right when the
//! objects sit more side by side, top/bottom when more above one another), or `top`, `right`, `bottom`, `left` or
//! `center`. A connector is drawn `straight` (between the bounds, aimed centre to centre when both sides are automatic),
//! `elbow` (horizontal and vertical runs, around the objects in the way: [`route_around`]) or `curved` (a cubic leaving
//! and arriving square to its sides). It stops `gap` points short of each object.
//!
//! An object drawn other than its geometry (a 3D effect draws a solid round a flat shape) is joined where its drawn
//! art is: the engine passes that art ([`Drawn`]), each end is measured on it, and the line stops `gap` points short
//! of the art's own outline rather than its box ([`refresh_drawn`]).
//!
//! In an animation's frames a connector follows its ends as they are drawn then ([`follow`]): an end that moves, and
//! an end inside a 3D scene whose camera moves, where the engine says it is drawn ([`set_frame_ends`]).
//!
//! A connector may carry a label: a text object it keeps centred on a point along itself (`at`, 0 to 1 of its
//! length), the line broken round it.

use serde::{Deserialize, Serialize};
use splinx_geom::{PathData, Point, Rect, SubPath, Vec2};

use crate::{Document, Node, NodeId};

/// The art an object is drawn as when that differs from its geometry (a 3D effect's solid), or None.
pub type Drawn<'a> = &'a dyn Fn(&Node) -> Option<Node>;

/// A test for a point inside an end's drawn art.
type Inside<'a> = Option<&'a dyn Fn(Point) -> bool>;

/// `p`, an end placed on (or `g` outside) a box, moved in through the box's centre `c` until it is `g` short of the
/// art `inside` describes: the first crossing into the art on the way to the far side (sampled, then bisected), or
/// `p` when the way never enters it.
fn settle(p: Point, c: Point, g: f64, inside: Inside) -> Point {
    let Some(inside) = inside else { return p };
    let d = (c - p) * 2.0;
    let len = d.hypot();
    if len < 1e-9 || inside(p) {
        return p;
    }
    const STEPS: usize = 64;
    let at = |t: f64| p + d * t;
    let Some(k) = (1..=STEPS).find(|k| inside(at(*k as f64 / STEPS as f64))) else { return p };
    let (mut lo, mut hi) = ((k - 1) as f64 / STEPS as f64, k as f64 / STEPS as f64);
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        if inside(at(mid)) { hi = mid } else { lo = mid }
    }
    // `g` short of the crossing, never back past where it started
    let t = (lo - g / len).max(0.0);
    at(t)
}

/// Where on an object's bounds a connector ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Auto,
    Top,
    Right,
    Bottom,
    Left,
    Center,
}

impl Side {
    pub fn parse(s: &str) -> Option<Side> {
        Some(match s.to_ascii_lowercase().as_str() {
            "auto" => Side::Auto,
            "top" => Side::Top,
            "right" => Side::Right,
            "bottom" => Side::Bottom,
            "left" => Side::Left,
            "center" | "centre" => Side::Center,
            _ => return None,
        })
    }

    /// The way out of the object from this side (y down).
    fn normal(self) -> Vec2 {
        match self {
            Side::Top => Vec2::new(0.0, -1.0),
            Side::Bottom => Vec2::new(0.0, 1.0),
            Side::Left => Vec2::new(-1.0, 0.0),
            Side::Right | Side::Auto => Vec2::new(1.0, 0.0),
            Side::Center => Vec2::ZERO,
        }
    }

    fn horizontal(self) -> bool {
        matches!(self, Side::Left | Side::Right | Side::Center | Side::Auto)
    }
}

/// One end: an object and a side of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub node: NodeId,
    #[serde(default)]
    pub side: Side,
}

/// How a connector runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    #[default]
    Straight,
    Elbow,
    Curved,
}

impl Route {
    pub fn parse(s: &str) -> Option<Route> {
        Some(match s.to_ascii_lowercase().as_str() {
            "straight" | "line" => Route::Straight,
            "elbow" | "orthogonal" | "step" => Route::Elbow,
            "curved" | "curve" | "bezier" => Route::Curved,
            _ => return None,
        })
    }
}

fn gap() -> f64 {
    4.0
}

fn half() -> f64 {
    0.5
}

/// A connector's label: a text object kept centred on the connector at `at` (0 at its start, 1 at its end, along its
/// length), the line broken round it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub node: NodeId,
    #[serde(default = "half")]
    pub at: f64,
}

/// A connector's ends and routing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub from: End,
    pub to: End,
    #[serde(default)]
    pub route: Route,
    /// How far short of each object it stops (pt).
    #[serde(default = "gap")]
    pub gap: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
}

impl Connector {
    pub fn new(from: NodeId, to: NodeId) -> Self {
        Self { from: End { node: from, side: Side::Auto }, to: End { node: to, side: Side::Auto }, route: Route::Straight, gap: gap(), label: None }
    }

    /// Does it end on `id`?
    pub fn touches(&self, id: NodeId) -> bool {
        self.from.node == id || self.to.node == id
    }

    /// The sides it leaves and arrives at: automatic ones face each other.
    fn sides(&self, a: Rect, b: Rect) -> (Side, Side) {
        let d = b.center() - a.center();
        // side by side, or one above the other (by how far apart they are against how big)
        let across = d.x.abs() / (a.width() + b.width()).max(1e-9);
        let down = d.y.abs() / (a.height() + b.height()).max(1e-9);
        let (fa, fb) = if across >= down {
            if d.x >= 0.0 { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) }
        } else if d.y >= 0.0 {
            (Side::Bottom, Side::Top)
        } else {
            (Side::Top, Side::Bottom)
        };
        let pick = |s: Side, auto: Side| if s == Side::Auto { auto } else { s };
        (pick(self.from.side, fa), pick(self.to.side, fb))
    }

    /// Its path in `doc` (None when an end is gone or has no bounds); an elbow goes round the objects in the way.
    pub fn path(&self, doc: &Document) -> Option<PathData> {
        self.path_drawn(doc, None)
    }

    /// [`Connector::path`] with the ends that are drawn other than their geometry measured on their drawn art.
    pub fn path_drawn(&self, doc: &Document, drawn: Option<Drawn>) -> Option<PathData> {
        let end = |id: NodeId| -> Option<(Rect, Option<Node>)> {
            let n = doc.node(id)?;
            match drawn.and_then(|f| f(n)).and_then(|art| Some((art.geometric_bounds()?, art))) {
                Some((r, art)) => Some((r, Some(art))),
                None => Some((n.geometric_bounds()?, None)),
            }
        };
        let (a, art_a) = end(self.from.node)?;
        let (b, art_b) = end(self.to.node)?;
        let (fa, fb) = (art_a.map(|n| n.contains_fn()), art_b.map(|n| n.contains_fn()));
        let (ia, ib): (Inside, Inside) = (fa.as_ref().map(|f| f as &dyn Fn(Point) -> bool), fb.as_ref().map(|f| f as &dyn Fn(Point) -> bool));
        if self.route == Route::Elbow {
            let obstacles = obstacles(doc, self, a, b);
            if !obstacles.is_empty()
                && let Some(p) = self.elbow_around_in(a, b, &obstacles, ia, ib)
            {
                return Some(p);
            }
        }
        self.path_between_in(a, b, ia, ib)
    }

    /// An elbow from `a` to `b` around `obstacles`: out of each side square to it, then the shortest run of
    /// horizontal and vertical segments with few bends that crosses none of them ([`route_around`]).
    pub fn elbow_around(&self, a: Rect, b: Rect, obstacles: &[Rect]) -> Option<PathData> {
        self.elbow_around_in(a, b, obstacles, None, None)
    }

    /// [`Connector::elbow_around`] stopping short of the drawn art `ia` / `ib` (inside tests) of the ends.
    fn elbow_around_in(&self, a: Rect, b: Rect, obstacles: &[Rect], ia: Inside, ib: Inside) -> Option<PathData> {
        let (sa, sb) = self.sides(a, b);
        let g = self.gap.max(0.0);
        let (pa, pb) = (self.side_point(a, sa, ia), self.side_point(b, sb, ib));
        // a short stub out of each side, so the route leaves and arrives square to it
        let stub = MARGIN.max(g);
        let (qa, qb) = (pa + sa.normal() * stub, pb + sb.normal() * stub);
        let mut pts = vec![pa];
        pts.extend(route_around(qa, qb, obstacles)?);
        pts.push(pb);
        Some(PathData::single(SubPath::polyline(&simplify(pts), false)))
    }

    /// Where it leaves side `s` of box `r`, `gap` outside it; with drawn art (`inside`), moved in square to the side
    /// until `gap` short of the art.
    fn side_point(&self, r: Rect, s: Side, inside: Inside) -> Point {
        let g = self.gap.max(0.0);
        let c = r.center();
        let p = match s {
            Side::Top => Point::new(c.x, r.y0 - g),
            Side::Bottom => Point::new(c.x, r.y1 + g),
            Side::Left => Point::new(r.x0 - g, c.y),
            Side::Right | Side::Auto => Point::new(r.x1 + g, c.y),
            Side::Center => return c,
        };
        settle(p, c, g, inside)
    }

    /// Its path between bounds `a` (from) and `b` (to).
    pub fn path_between(&self, a: Rect, b: Rect) -> Option<PathData> {
        self.path_between_in(a, b, None, None)
    }

    /// [`Connector::path_between`] stopping short of the drawn art `ia` / `ib` (inside tests) of the ends.
    fn path_between_in(&self, a: Rect, b: Rect, ia: Inside, ib: Inside) -> Option<PathData> {
        let (sa, sb) = self.sides(a, b);
        let g = self.gap.max(0.0);
        let side_point = |r: Rect, s: Side, inside: Inside| self.side_point(r, s, inside);
        let sp = match self.route {
            Route::Straight => {
                // both automatic: aimed centre to centre, ending where that line leaves each (padded) box, or
                // the drawn art
                let (pa, pb) = if self.from.side == Side::Auto && self.to.side == Side::Auto {
                    let pa = exit(a.inflate(g, g), a.center(), b.center());
                    let pb = exit(b.inflate(g, g), b.center(), a.center());
                    (settle(pa, a.center(), g, ia), settle(pb, b.center(), g, ib))
                } else {
                    (side_point(a, sa, ia), side_point(b, sb, ib))
                };
                SubPath::polyline(&[pa, pb], false)
            }
            Route::Elbow => {
                let (pa, pb) = (side_point(a, sa, ia), side_point(b, sb, ib));
                let pts = match (sa.horizontal(), sb.horizontal()) {
                    (true, true) => {
                        let mx = 0.5 * (pa.x + pb.x);
                        vec![pa, Point::new(mx, pa.y), Point::new(mx, pb.y), pb]
                    }
                    (false, false) => {
                        let my = 0.5 * (pa.y + pb.y);
                        vec![pa, Point::new(pa.x, my), Point::new(pb.x, my), pb]
                    }
                    (true, false) => vec![pa, Point::new(pb.x, pa.y), pb],
                    (false, true) => vec![pa, Point::new(pa.x, pb.y), pb],
                };
                let mut pts = pts;
                pts.dedup_by(|p, q| (*p - *q).hypot() < 1e-9);
                SubPath::polyline(&pts, false)
            }
            Route::Curved => {
                let (pa, pb) = (side_point(a, sa, ia), side_point(b, sb, ib));
                let k = 0.5 * (pb - pa).hypot();
                let mut bp = kurbo::BezPath::new();
                bp.move_to(pa);
                bp.curve_to(pa + sa.normal() * k, pb + sb.normal() * k, pb);
                return Some(PathData::from_bezpath(&bp));
            }
        };
        Some(PathData::single(sp))
    }
}

/// Room kept round obstacles, and the length of the stub out of each end (pt).
const MARGIN: f64 = 12.0;

/// The objects an elbow from `a` to `b` steers round: the other top-level objects near them (not connectors, not
/// either end, nothing enclosing an end, such as a background or a frame they sit in), padded by [`MARGIN`].
fn obstacles(doc: &Document, c: &Connector, a: Rect, b: Rect) -> Vec<Rect> {
    let span = a.union(b);
    let pad = span.width().max(span.height()) * 0.5 + 60.0;
    let reach = span.inflate(pad, pad);
    let mut labels = vec![];
    doc.walk(|n| labels.extend(n.connector.as_ref().and_then(|c| c.label).map(|l| l.node)));
    let mut out = vec![];
    for layer in &doc.layers {
        if !layer.visible {
            continue;
        }
        for n in layer.children().into_iter().flatten() {
            if !n.visible || n.connector.is_some() || c.touches(n.id) || labels.contains(&n.id) {
                continue;
            }
            let Some(r) = n.geometric_bounds() else { continue };
            let encloses = |q: Rect| r.contains(q.center());
            if encloses(a) || encloses(b) || r.intersect(reach).area() <= 0.0 {
                continue;
            }
            out.push(r.inflate(MARGIN, MARGIN));
        }
    }
    out
}

/// The shortest path of horizontal and vertical segments from `from` to `to` crossing none of `obstacles`, with a
/// penalty per bend (A* over the grid the obstacles' edges and the two points make). None when walled in.
pub fn route_around(from: Point, to: Point, obstacles: &[Rect]) -> Option<Vec<Point>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let inside = |p: Point| obstacles.iter().any(|r| p.x > r.x0 + 1e-9 && p.x < r.x1 - 1e-9 && p.y > r.y0 + 1e-9 && p.y < r.y1 - 1e-9);
    let mut xs = vec![from.x, to.x];
    let mut ys = vec![from.y, to.y];
    for r in obstacles {
        xs.extend([r.x0, r.x1]);
        ys.extend([r.y0, r.y1]);
    }
    let sort = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    };
    sort(&mut xs);
    sort(&mut ys);
    let (nx, ny) = (xs.len(), ys.len());
    let idx = |v: &[f64], x: f64| v.iter().position(|q| (q - x).abs() < 1e-6);
    let (si, sj, ti, tj) = (idx(&xs, from.x)?, idx(&ys, from.y)?, idx(&xs, to.x)?, idx(&ys, to.y)?);
    // a bend costs as much as this much length
    let bend = 0.15 * ((to - from).hypot() + 40.0);
    // state: grid point and the direction it was reached in (0 → +x, 1 → −x, 2 → +y, 3 → −y, 4 at the start)
    let key = |i: usize, j: usize, d: usize| (i * ny + j) * 5 + d;
    let mut best = vec![f64::INFINITY; nx * ny * 5];
    let mut prev: Vec<Option<usize>> = vec![None; nx * ny * 5];
    let h = |i: usize, j: usize| (xs[i] - to.x).abs() + (ys[j] - to.y).abs();
    let mut heap = BinaryHeap::new();
    let start = key(si, sj, 4);
    best[start] = 0.0;
    heap.push((Reverse(ordered(h(si, sj))), start));
    while let Some((_, k)) = heap.pop() {
        let (cell, d) = (k / 5, k % 5);
        let (i, j) = (cell / ny, cell % ny);
        if i == ti && j == tj {
            // walk back
            let mut out = vec![];
            let mut cur = Some(k);
            while let Some(c) = cur {
                let cell = c / 5;
                out.push(Point::new(xs[cell / ny], ys[cell % ny]));
                cur = prev[c];
            }
            out.reverse();
            return Some(out);
        }
        let g0 = best[k];
        let steps: [(isize, isize, usize); 4] = [(1, 0, 0), (-1, 0, 1), (0, 1, 2), (0, -1, 3)];
        for (di, dj, nd) in steps {
            let (ni, nj) = (i as isize + di, j as isize + dj);
            if ni < 0 || nj < 0 || ni as usize >= nx || nj as usize >= ny {
                continue;
            }
            let (ni, nj) = (ni as usize, nj as usize);
            let (a, b) = (Point::new(xs[i], ys[j]), Point::new(xs[ni], ys[nj]));
            // no going through an obstacle (its inside: its edges are free)
            if inside(b) || inside(Point::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y))) {
                continue;
            }
            let turn = if d == 4 || d == nd { 0.0 } else { bend };
            let g = g0 + (b - a).hypot() + turn;
            let nk = key(ni, nj, nd);
            if g + 1e-9 < best[nk] {
                best[nk] = g;
                prev[nk] = Some(k);
                heap.push((Reverse(ordered(g + h(ni, nj))), nk));
            }
        }
    }
    None
}

/// An f64 that sorts (for the heap).
fn ordered(x: f64) -> u64 {
    // positive costs only: their bits sort as the numbers do
    x.max(0.0).to_bits()
}

/// Drop points in the middle of straight runs.
fn simplify(pts: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    for p in pts {
        if out.last().is_some_and(|q| (*q - p).hypot() < 1e-9) {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let collinear = ((b.x - a.x) * (p.y - b.y) - (b.y - a.y) * (p.x - b.x)).abs() < 1e-6;
            if collinear {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// Where the ray from `inside` towards `toward` leaves `r` (`inside` when `toward` is inside too).
fn exit(r: Rect, inside: Point, toward: Point) -> Point {
    let d = toward - inside;
    let mut t = f64::INFINITY;
    for (o, dd, lo, hi) in [(inside.x, d.x, r.x0, r.x1), (inside.y, d.y, r.y0, r.y1)] {
        if dd > 1e-12 {
            t = t.min((hi - o) / dd);
        } else if dd < -1e-12 {
            t = t.min((lo - o) / dd);
        }
    }
    if t.is_finite() && t < 1.0 { inside + d * t } else { inside }
}

/// Draw every connector in `doc` again (its ends may have moved): → whether any changed.
pub fn refresh(doc: &mut Document) -> bool {
    refresh_drawn(doc, None)
}

/// [`refresh`] with the ends drawn other than their geometry joined at their drawn art ([`Drawn`]).
pub fn refresh_drawn(doc: &mut Document, drawn: Option<Drawn>) -> bool {
    let mut work: Vec<(NodeId, Connector)> = vec![];
    doc.walk(|n| {
        if let Some(c) = &n.connector {
            work.push((n.id, (**c).clone()));
        }
    });
    let mut changed = false;
    for (id, c) in work {
        let Some(mut path) = c.path_drawn(doc, drawn) else { continue };
        if let Some(l) = c.label {
            changed |= place_label(doc, l, &path);
            if let Some(b) = doc.node(l.node).filter(|n| n.visible).and_then(|n| n.geometric_bounds()) {
                path = cut(&path, b.inflate(LABEL_ROOM, LABEL_ROOM));
            }
        }
        if let Some(n) = doc.node_mut(id)
            && let crate::NodeKind::Path { path: p, .. } = &mut n.kind
            && *p != path
        {
            *p = path;
            changed = true;
        }
    }
    changed
}

/// How a posed frame measures an end drawn other than its geometry: `(the frame, the end) →` its art on the page
/// (a 3D solid's faces, a scene member where its scene's camera draws it), or `None` for its own geometry.
pub type FrameEnds = fn(&Document, &Node) -> Option<Node>;

static FRAME_ENDS: std::sync::OnceLock<FrameEnds> = std::sync::OnceLock::new();

/// Set how frames measure drawn ends (the engine does, once; later calls change nothing).
pub fn set_frame_ends(f: FrameEnds) {
    let _ = FRAME_ENDS.set(f);
}

/// The connectors of posed frame `out` drawn again between their ends as the frame has them (moved by keys, or drawn
/// through a 3D scene's camera, [`set_frame_ends`]): → whether any changed. Nothing to do without connectors.
pub fn follow(out: &mut Document) -> bool {
    let mut any = false;
    out.walk(|n| any |= n.connector.is_some());
    if !any {
        return false;
    }
    match FRAME_ENDS.get() {
        Some(f) => {
            let frame = out.clone();
            let drawn = |n: &Node| f(&frame, n);
            refresh_drawn(out, Some(&drawn))
        }
        None => refresh(out),
    }
}

/// Room left between a label and its connector's line (pt).
const LABEL_ROOM: f64 = 4.0;

/// Move label `l` so its bounds are centred on `path` at `l.at`; whether it moved.
fn place_label(doc: &mut Document, l: Label, path: &PathData) -> bool {
    let Some(p) = point_along(path, l.at) else { return false };
    let Some(n) = doc.node_mut(l.node) else { return false };
    let Some(b) = n.geometric_bounds() else { return false };
    let d = p - b.center();
    if d.hypot() < 1e-6 {
        return false;
    }
    n.transform(kurbo::Affine::translate(d), true);
    true
}

/// The point `at` (0 to 1) of the way along `path`'s first subpath, by length.
pub fn point_along(path: &PathData, at: f64) -> Option<Point> {
    use kurbo::{ParamCurve, ParamCurveArclen};
    let sp = path.subpaths.first()?;
    let segs: Vec<_> = (0..sp.segment_count()).map(|i| sp.segment(i)).collect();
    let lens: Vec<f64> = segs.iter().map(|c| c.arclen(1e-3)).collect();
    let total: f64 = lens.iter().sum();
    if segs.is_empty() || total <= 0.0 {
        return sp.anchors.first().map(|a| a.p);
    }
    let mut left = at.clamp(0.0, 1.0) * total;
    for (c, len) in segs.iter().zip(&lens) {
        if left <= *len {
            return Some(c.eval(c.inv_arclen(left, 1e-3)));
        }
        left -= len;
    }
    segs.last().map(|c| c.p3)
}

/// `path` with the parts inside `hole` taken out (the line broken round a label).
pub fn cut(path: &PathData, hole: Rect) -> PathData {
    use kurbo::{BezPath, ParamCurve};
    let inside = |p: Point| p.x > hole.x0 && p.x < hole.x1 && p.y > hole.y0 && p.y < hole.y1;
    let mut out = BezPath::new();
    for sp in &path.subpaths {
        let mut open = false;
        for i in 0..sp.segment_count() {
            let c = sp.segment(i);
            // where the segment crosses the hole's edge: sampled, then bisected
            const N: usize = 48;
            let mut ts = vec![0.0];
            for k in 1..=N {
                let (t0, t1) = ((k - 1) as f64 / N as f64, k as f64 / N as f64);
                if inside(c.eval(t0)) != inside(c.eval(t1)) {
                    let (mut lo, mut hi) = (t0, t1);
                    for _ in 0..30 {
                        let m = 0.5 * (lo + hi);
                        if inside(c.eval(m)) == inside(c.eval(t0)) { lo = m } else { hi = m }
                    }
                    ts.push(0.5 * (lo + hi));
                }
            }
            ts.push(1.0);
            for w in ts.windows(2) {
                let (t0, t1) = (w[0], w[1]);
                if inside(c.eval(0.5 * (t0 + t1))) {
                    open = false;
                    continue;
                }
                let piece = c.subsegment(t0..t1);
                if !open {
                    out.move_to(piece.p0);
                    open = true;
                }
                if sp.segment_is_line(i) {
                    out.line_to(piece.p3);
                } else {
                    out.curve_to(piece.p1, piece.p2, piece.p3);
                }
            }
        }
    }
    PathData::from_bezpath(&out)
}

/// Does `doc` have connectors?
pub fn any(doc: &Document) -> bool {
    let mut found = false;
    doc.walk(|n| found |= n.connector.is_some());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64) -> Rect {
        Rect::new(x, y, x + 40.0, y + 20.0)
    }

    fn points(p: &PathData) -> Vec<Point> {
        p.subpaths[0].anchors.iter().map(|a| a.p).collect()
    }

    #[test]
    fn side_by_side_objects_join_left_to_right_and_stacked_ones_top_to_bottom() {
        let mut c = Connector::new(NodeId(1), NodeId(2));
        c.route = Route::Elbow;
        let p = points(&c.path_between(r(0.0, 0.0), r(200.0, 60.0)).unwrap());
        assert_eq!(p.first().copied(), Some(Point::new(44.0, 10.0)), "leaves the right side");
        assert_eq!(p.last().copied(), Some(Point::new(196.0, 70.0)), "arrives at the left side");
        assert_eq!(p.len(), 4, "out, across at half way, in");
        let p = points(&c.path_between(r(0.0, 0.0), r(10.0, 200.0)).unwrap());
        assert_eq!((p[0], *p.last().unwrap()), (Point::new(20.0, 24.0), Point::new(30.0, 196.0)), "bottom to top");
    }

    #[test]
    fn a_straight_connector_aims_centre_to_centre_and_stops_short() {
        let c = Connector::new(NodeId(1), NodeId(2));
        let p = points(&c.path_between(r(0.0, 0.0), r(100.0, 100.0)).unwrap());
        // on the line between the centres (20, 10) and (120, 110), outside both padded boxes
        for q in &p {
            assert!(((q.y - 10.0) - (q.x - 20.0)).abs() < 1e-9, "{q:?}");
        }
        assert!((p[0].y - 24.0).abs() < 1e-9, "leaves through the bottom, 4 pt below it: {:?}", p[0]);
    }

    #[test]
    fn an_elbow_goes_round_what_is_in_the_way() {
        let mut c = Connector::new(NodeId(1), NodeId(2));
        c.route = Route::Elbow;
        // a wall between two boxes side by side
        let (a, b) = (r(0.0, 100.0), r(300.0, 100.0));
        let wall = Rect::new(140.0, 40.0, 160.0, 180.0).inflate(MARGIN, MARGIN);
        let p = c.elbow_around(a, b, &[wall]).unwrap();
        let pts = points(&p);
        assert_eq!((pts[0], *pts.last().unwrap()), (Point::new(44.0, 110.0), Point::new(296.0, 110.0)));
        // every segment horizontal or vertical, none through the wall
        for w in pts.windows(2) {
            assert!(w[0].x == w[1].x || w[0].y == w[1].y, "{w:?}");
            let m = Point::new(0.5 * (w[0].x + w[1].x), 0.5 * (w[0].y + w[1].y));
            assert!(!(m.x > wall.x0 && m.x < wall.x1 && m.y > wall.y0 && m.y < wall.y1), "through the wall: {w:?}");
        }
        // round it, not a staircase: out, up (or down) past the wall, across, back, in
        assert!(pts.len() <= 8, "{pts:?}");
        // walled in entirely: no route
        let ring = [
            Rect::new(-100.0, 0.0, 400.0, 60.0),
            Rect::new(-100.0, 200.0, 400.0, 300.0),
            Rect::new(-100.0, 0.0, 20.0, 300.0),
            Rect::new(280.0, 0.0, 400.0, 300.0),
        ];
        assert!(route_around(Point::new(50.0, 110.0), Point::new(500.0, 110.0), &ring).is_none());
    }

    #[test]
    fn a_label_sits_at_its_place_along_the_line_which_breaks_round_it() {
        let line = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0)], false));
        assert_eq!(point_along(&line, 0.5), Some(Point::new(100.0, 0.0)));
        let q = point_along(&line, 0.25).unwrap();
        assert!((q.x - 50.0).abs() < 1e-3 && q.y.abs() < 1e-6, "{q:?}");
        let broken = cut(&line, Rect::new(40.0, -10.0, 60.0, 10.0));
        assert_eq!(broken.subpaths.len(), 2);
        let ends: Vec<Point> = broken.subpaths.iter().flat_map(|s| [s.anchors[0].p, s.anchors.last().unwrap().p]).collect();
        for (got, want) in ends.iter().zip([Point::new(0.0, 0.0), Point::new(40.0, 0.0), Point::new(60.0, 0.0), Point::new(100.0, 100.0)]) {
            assert!((*got - want).hypot() < 1e-6, "{ends:?}");
        }
        // the second piece keeps the corner
        assert_eq!(broken.subpaths[1].anchors.len(), 3);
        // a curve stays a curve on either side of the hole
        let curve = PathData::single(SubPath::new(
            vec![
                splinx_geom::Anchor::with_handles(Point::new(0.0, 0.0), Point::new(0.0, 0.0), Point::new(0.0, 80.0)),
                splinx_geom::Anchor::with_handles(Point::new(100.0, 0.0), Point::new(100.0, 80.0), Point::new(100.0, 0.0)),
            ],
            false,
        ));
        let mid = point_along(&curve, 0.5).unwrap();
        let broken = cut(&curve, Rect::new(mid.x - 10.0, mid.y - 10.0, mid.x + 10.0, mid.y + 10.0));
        assert_eq!(broken.subpaths.len(), 2);
        assert!(!broken.subpaths[0].segment_is_line(0));
    }

    #[test]
    fn chosen_sides_and_curves() {
        let mut c = Connector::new(NodeId(1), NodeId(2));
        c.from.side = Side::Top;
        c.to.side = Side::Top;
        c.route = Route::Curved;
        let p = c.path_between(r(0.0, 100.0), r(200.0, 100.0)).unwrap();
        let bp = p.to_bezpath();
        let b = kurbo::Shape::bounding_box(&bp);
        assert!(b.y0 < 96.0, "it arcs up over both: {b:?}");
        assert_eq!(Side::parse("Centre"), Some(Side::Center));
        assert_eq!(Route::parse("orthogonal"), Some(Route::Elbow));
        let back: Connector = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn an_end_drawn_as_other_art_is_joined_at_that_art() {
        use crate::{Appearance, Node};
        // two small squares whose drawn art is a large diamond round each: the line stops short of the diamonds
        let mut doc = Document::new(400.0, 200.0);
        let layer = doc.layers[0].id;
        for (id, x) in [(10, 40.0), (11, 240.0)] {
            let sq = Node::path(NodeId(id), splinx_geom::shapes::rectangle(Rect::new(x, 90.0, x + 20.0, 110.0)), Appearance::default_art());
            doc.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        let diamond = |n: &Node| -> Option<Node> {
            let c = n.geometric_bounds()?.center();
            let pts = [Point::new(c.x - 50.0, c.y), Point::new(c.x, c.y - 50.0), Point::new(c.x + 50.0, c.y), Point::new(c.x, c.y + 50.0)];
            Some(Node::path(n.id, PathData::single(SubPath::polyline(&pts, true)), Appearance::default_art()))
        };
        let c = Connector::new(NodeId(10), NodeId(11));
        let plain = points(&c.path(&doc).unwrap());
        assert!((plain[0].x - 64.0).abs() < 1e-6 && (plain[1].x - 236.0).abs() < 1e-6, "{plain:?}");
        let drawn = points(&c.path_drawn(&doc, Some(&diamond)).unwrap());
        // the diamonds' tips are at x = 100 and x = 200; the line stops the gap (4) short of them
        assert!((drawn[0].x - 104.0).abs() < 0.05 && (drawn[1].x - 196.0).abs() < 0.05, "{drawn:?}");
        // an elbow from the top of a triangle whose box is empty above its centre: in square to the side, to the
        // slanted edge (which crosses the centre line at the centre itself)
        let wedge = |n: &Node| -> Option<Node> {
            let c = n.geometric_bounds()?.center();
            let pts = [Point::new(c.x - 50.0, c.y + 50.0), Point::new(c.x + 50.0, c.y + 50.0), Point::new(c.x - 50.0, c.y - 50.0)];
            Some(Node::path(n.id, PathData::single(SubPath::polyline(&pts, true)), Appearance::default_art()))
        };
        let mut up = c.clone();
        (up.route, up.from.side, up.to.side) = (Route::Elbow, Side::Top, Side::Top);
        let e = points(&up.path_drawn(&doc, Some(&wedge)).unwrap());
        assert!((e[0].x - 50.0).abs() < 1e-6 && (e[0].y - 96.0).abs() < 0.05, "{e:?}");
    }

}
