//! Conformal Map (`math.conformalMap`): the art pushed through a complex map, its fills and strokes kept.
//!
//! The art's box is a window on the complex plane centred on (`cx`, `cy`), `span` wide; each point z of the art goes
//! to M_t(z), drawn back in the same window. `t` (keyable, 0…1) morphs from the identity:
//! - `linear`: M_t(z) = (1 − t) z + t f(z);
//! - `power`: M_t(z) = z^{1 + (k − 1) t} (principal branch), so angles at 0 open evenly by the factor k;
//! - `custom`: f itself, its parameter `t` set to the effect's t (any homotopy written out).
//!
//! Every segment is sampled where its image bends: an interval is halved while the image of its middle strays more
//! than `tolerance` pt from the chord, so lines stay smooth at any zoom of the map. A line breaks where the map is
//! not finite or runs off (a pole), or where one tiny step carries nearly all of a long one (a branch cut crossed).
//! With `clip`, the result is cut to the art's box: open lines into the pieces inside, closed shapes as polygons.

use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Rect};
use serde_json::{Value, json};
use splinx_geom::PathData;
use splinx_math::{C, Program};

/// The effect's id.
pub const CONFORMAL_MAP: &str = "math.conformalMap";

/// The effect's own parameter names (f may not use them, except `t` with `homotopy: custom`).
pub const CONFORMAL_KEYS: [&str; 9] = ["f", "t", "homotopy", "k", "cx", "cy", "span", "tolerance", "clip"];

/// Defaults (also the catalogue's).
pub fn conformal_defaults() -> Value {
    json!({"f": "z^2", "t": 1.0, "homotopy": "linear", "k": 2.0, "cx": 0.0, "cy": 0.0, "span": 4.0, "tolerance": 0.25, "clip": true})
}

/// The catalogue's documentation.
pub const CONFORMAL_DOC: &str = "{f: text (f(z), as math.domainColor's f; other names are parameters read from the effect's numbers, a = a + i aIm), t: 0–1 (1; keyable: 0 is the art as it is, 1 the art through f), homotopy: \"linear\"|\"power\"|\"custom\" (linear: (1 − t) z + t f(z); power: z^(1 + (k − 1) t), angles at 0 open evenly, f unused; custom: f with its parameter t set to the effect's t), k: the power (2), cx, cy: the window's centre (0, 0), span: the window's width in data units across the art's box (4), tolerance: pt a curve may stray from the drawn line (0.25), clip: bool (cut the result to the art's box; true)} the art pushed through a complex map, its fills and strokes kept: each point z of the art's box, read as a window on the complex plane, goes to M_t(z), sampled adaptively so lines stay smooth; lines break at poles and branch cuts. Grids stay at right angles where f is conformal (f' ≠ 0)";

#[derive(Clone, Copy, PartialEq)]
enum Homotopy {
    Linear,
    Power(f64),
    Custom,
}

struct Map {
    prog: Option<Program>,
    vals: Vec<C>,
    t: f64,
    how: Homotopy,
    /// The box's centre, the window's centre and data units per pt.
    fc: Point,
    dc: C,
    k: f64,
    /// Beyond this modulus a value counts as gone to infinity.
    big: f64,
}

impl Map {
    fn data(&self, p: Point) -> C {
        C { re: self.dc.re + (p.x - self.fc.x) * self.k, im: self.dc.im - (p.y - self.fc.y) * self.k }
    }

    fn page(&self, w: C) -> Point {
        Point::new(self.fc.x + (w.re - self.dc.re) / self.k, self.fc.y - (w.im - self.dc.im) / self.k)
    }

    /// The image of page point `p` (None: not finite or off to infinity).
    fn at(&self, p: Point, scratch: &mut Vec<C>) -> Option<Point> {
        let z = self.data(p);
        let f = |scratch: &mut Vec<C>| self.prog.as_ref().map_or(z, |pr| pr.eval_with(z, &self.vals, scratch));
        let w = match self.how {
            Homotopy::Linear => {
                if self.t <= 0.0 {
                    z
                } else if self.t >= 1.0 {
                    f(scratch)
                } else {
                    z * (1.0 - self.t) + f(scratch) * self.t
                }
            }
            Homotopy::Power(k) => {
                if z == C::ZERO {
                    C::ZERO
                } else {
                    (z.ln() * (1.0 + (k - 1.0) * self.t)).exp()
                }
            }
            Homotopy::Custom => f(scratch),
        };
        (w.is_finite() && (w - self.dc).abs() <= self.big).then(|| self.page(w))
    }
}

/// The most points one mapped path may have.
const MAX_POINTS: usize = 400_000;
/// Halvings of one interval at most.
const DEPTH: u32 = 12;

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// Is the effect's map the identity (t = 0, or f = z)? Then the art stays exactly as it is.
fn map_of(p: &Value, b: Rect) -> Option<Map> {
    let how = match p.get("homotopy").and_then(Value::as_str) {
        Some("power") => Homotopy::Power(num(p, "k", 2.0).clamp(-64.0, 64.0)),
        Some("custom") => Homotopy::Custom,
        _ => Homotopy::Linear,
    };
    let t = num(p, "t", 1.0);
    if how != Homotopy::Custom && t == 0.0 {
        return None;
    }
    let span = num(p, "span", 4.0);
    if !(span > 0.0 && span < 1e12 && b.width() > 0.0) {
        return None;
    }
    let (prog, vals) = match how {
        Homotopy::Power(_) => (None, vec![]),
        _ => {
            let prog = Program::compile(p.get("f").and_then(Value::as_str).unwrap_or("z")).ok()?;
            let custom = how == Homotopy::Custom;
            if prog.params().iter().any(|k| CONFORMAL_KEYS.contains(&k.as_str()) && !(custom && k == "t")) {
                return None;
            }
            let vals = prog.param_values(|k| if custom && k == "t" { Some(t) } else { p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()) });
            (Some(prog), vals)
        }
    };
    let k = span / b.width();
    let dc = C { re: num(p, "cx", 0.0), im: num(p, "cy", 0.0) };
    let reach = dc.abs() + span * b.height().max(b.width()) / b.width();
    Some(Map { prog, vals, t, how, fc: b.center(), dc, k, big: 1e3 * span + reach })
}

/// A run of mapped points; `closed` when its subpath was closed and nothing broke it.
struct Run {
    pts: Vec<Point>,
    closed: bool,
}

struct Sampler<'a> {
    map: &'a Map,
    tol: f64,
    jump: f64,
    count: usize,
    scratch: Vec<C>,
}

impl Sampler<'_> {
    fn at(&mut self, seg: &PathSeg, t: f64) -> Option<Point> {
        let p = seg.eval(t);
        self.map.at(p, &mut self.scratch)
    }

    /// Does the step from `a` (at ta) to `b` (at tb) jump: one of `k` sub-steps carrying nearly all of it, or the
    /// map not finite on the way?
    fn jumps(&mut self, seg: &PathSeg, ta: f64, tb: f64, a: Point, b: Point) -> bool {
        if a.distance(b) <= self.jump {
            return false;
        }
        const K: usize = 8;
        let mut prev = a;
        let (mut total, mut most) = (0.0f64, 0.0f64);
        for i in 1..=K {
            let t = ta + (tb - ta) * i as f64 / K as f64;
            let Some(q) = (if i == K { Some(b) } else { self.at(seg, t) }) else { return true };
            let d = prev.distance(q);
            total += d;
            most = most.max(d);
            prev = q;
        }
        most >= 0.9 * total
    }

    /// Sample `seg` from ta to tb (images `a`, `b`) into `out`: points after a, breaks as None.
    #[allow(clippy::too_many_arguments)]
    fn refine(&mut self, seg: &PathSeg, ta: f64, tb: f64, a: Option<Point>, b: Option<Point>, depth: u32, out: &mut Vec<Option<Point>>) {
        let tm = 0.5 * (ta + tb);
        let room = self.count < MAX_POINTS && depth < DEPTH && tb - ta > 1e-9;
        match (a, b) {
            (Some(pa), Some(pb)) => {
                if room {
                    let m = self.at(seg, tm);
                    let bent = m.is_none_or(|pm| pm.distance(pa.midpoint(pb)) > self.tol);
                    if bent {
                        self.count += 1;
                        self.refine(seg, ta, tm, a, m, depth + 1, out);
                        self.refine(seg, tm, tb, m, b, depth + 1, out);
                        return;
                    }
                }
                if self.jumps(seg, ta, tb, pa, pb) {
                    out.push(None);
                }
                out.push(b);
            }
            (None, None) => out.push(None),
            _ => {
                // one end gone: close in on where the map stops being finite
                if room {
                    let m = self.at(seg, tm);
                    self.count += 1;
                    self.refine(seg, ta, tm, a, m, depth + 1, out);
                    self.refine(seg, tm, tb, m, b, depth + 1, out);
                } else {
                    out.push(None);
                    out.push(b);
                }
            }
        }
    }
}

/// One side of a clipping box: which points are inside it, and where a segment crosses it.
type Side = (fn(Point, Rect) -> bool, fn(Point, Point, Rect) -> Point);

/// Cut a closed polygon to `r` (Sutherland–Hodgman).
fn clip_polygon(pts: &[Point], r: Rect) -> Vec<Point> {
    let mut poly = pts.to_vec();
    let edges: [Side; 4] = [
        (|p, r| p.x >= r.x0, |a, b, r| lerp_x(a, b, r.x0)),
        (|p, r| p.x <= r.x1, |a, b, r| lerp_x(a, b, r.x1)),
        (|p, r| p.y >= r.y0, |a, b, r| lerp_y(a, b, r.y0)),
        (|p, r| p.y <= r.y1, |a, b, r| lerp_y(a, b, r.y1)),
    ];
    for (inside, cut) in edges {
        let Some(&last) = poly.last() else { break };
        let mut out = Vec::with_capacity(poly.len() + 4);
        let mut prev = last;
        for &p in &poly {
            match (inside(prev, r), inside(p, r)) {
                (true, true) => out.push(p),
                (true, false) => out.push(cut(prev, p, r)),
                (false, true) => {
                    out.push(cut(prev, p, r));
                    out.push(p);
                }
                (false, false) => {}
            }
            prev = p;
        }
        poly = out;
    }
    poly
}

fn lerp_x(a: Point, b: Point, x: f64) -> Point {
    let t = if b.x != a.x { (x - a.x) / (b.x - a.x) } else { 0.0 };
    Point::new(x, a.y + (b.y - a.y) * t)
}

fn lerp_y(a: Point, b: Point, y: f64) -> Point {
    let t = if b.y != a.y { (y - a.y) / (b.y - a.y) } else { 0.0 };
    Point::new(a.x + (b.x - a.x) * t, y)
}

/// The part of segment a–b inside `r` (Liang–Barsky): the parameters it enters and leaves at.
fn clip_segment(a: Point, b: Point, r: Rect) -> Option<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x - r.x0), (dx, r.x1 - a.x), (-dy, a.y - r.y0), (dy, r.y1 - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// Open runs cut to `r`: the pieces inside.
fn clip_run(pts: &[Point], r: Rect) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut cur: Vec<Point> = vec![];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        match clip_segment(a, b, r) {
            Some((t0, t1)) => {
                let (p, q) = (a.lerp(b, t0), a.lerp(b, t1));
                if cur.is_empty() || t0 > 0.0 {
                    if cur.len() > 1 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur = vec![p];
                }
                cur.push(q);
                if t1 < 1.0 {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// The subpaths of `path` as (segments, closed).
fn subpaths(path: &BezPath) -> Vec<(Vec<PathSeg>, bool)> {
    let mut out = vec![];
    let (mut segs, mut start, mut last, mut closed) = (vec![], Point::ZERO, Point::ZERO, false);
    let flush = |segs: &mut Vec<PathSeg>, closed: bool, out: &mut Vec<(Vec<PathSeg>, bool)>| {
        if !segs.is_empty() {
            out.push((std::mem::take(segs), closed));
        }
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                flush(&mut segs, closed, &mut out);
                closed = false;
                start = p;
                last = p;
            }
            PathEl::LineTo(p) => {
                segs.push(PathSeg::Line(kurbo::Line::new(last, p)));
                last = p;
            }
            PathEl::QuadTo(a, p) => {
                segs.push(PathSeg::Quad(kurbo::QuadBez::new(last, a, p)));
                last = p;
            }
            PathEl::CurveTo(a, b, p) => {
                segs.push(PathSeg::Cubic(kurbo::CubicBez::new(last, a, b, p)));
                last = p;
            }
            PathEl::ClosePath => {
                if last.distance(start) > 1e-9 {
                    segs.push(PathSeg::Line(kurbo::Line::new(last, start)));
                }
                last = start;
                closed = true;
                flush(&mut segs, closed, &mut out);
                closed = false;
            }
        }
    }
    flush(&mut segs, closed, &mut out);
    out
}

/// `path` (art in the box `b`) through the effect's map.
pub fn conformal_map(path: &PathData, b: Rect, p: &Value) -> PathData {
    let Some(map) = map_of(p, b) else { return path.clone() };
    let tol = num(p, "tolerance", 0.25).clamp(0.01, 10.0);
    let clip = p.get("clip").and_then(Value::as_bool).unwrap_or(true);
    let mut s = Sampler { map: &map, tol, jump: 6.0_f64.max(4.0 * tol), count: 0, scratch: Vec::with_capacity(64) };
    let mut runs: Vec<Run> = vec![];
    for (segs, closed) in subpaths(&path.to_bezpath()) {
        let mut pts: Vec<Option<Point>> = vec![];
        let first = segs.first().and_then(|g| s.at(g, 0.0));
        pts.push(first);
        for seg in &segs {
            // a few even steps first, more on long segments, so the refinement can't miss a whole wiggle
            let n = ((seg.arclen(0.5) / 8.0).ceil() as usize).clamp(4, 64);
            let mut ta = 0.0;
            let mut a = pts.last().copied().flatten();
            for i in 1..=n {
                let tb = i as f64 / n as f64;
                let b = s.at(seg, tb);
                s.count += 1;
                s.refine(seg, ta, tb, a, b, 0, &mut pts);
                ta = tb;
                a = b;
            }
        }
        let broken = pts.iter().any(Option::is_none);
        let mut cur: Vec<Point> = vec![];
        let start = runs.len();
        for q in pts {
            match q {
                Some(q) => {
                    if cur.last().is_none_or(|l| l.distance(q) > 1e-9) {
                        cur.push(q);
                    }
                }
                None => {
                    if cur.len() > 1 {
                        runs.push(Run { pts: std::mem::take(&mut cur), closed: false });
                    }
                    cur.clear();
                }
            }
        }
        if cur.len() > 1 {
            runs.push(Run { pts: cur, closed: closed && !broken });
        }
        // a closed subpath broken somewhere: its last run continues into its first
        if closed && broken && runs.len() > start + 1 {
            let tail = runs.pop();
            if let (Some(mut tail), Some(head)) = (tail, runs.get_mut(start))
                && let (Some(a), Some(b)) = (tail.pts.last(), head.pts.first())
                && a.distance(*b) < 1e-6
            {
                tail.pts.extend(head.pts.drain(1..));
                head.pts = tail.pts;
            }
        }
    }
    let mut out = BezPath::new();
    let mut put = |pts: &[Point], close: bool| {
        let Some((&p0, rest)) = pts.split_first() else { return };
        out.move_to(p0);
        for &q in rest {
            out.line_to(q);
        }
        if close {
            out.close_path();
        }
    };
    for run in &runs {
        if !clip {
            put(&run.pts, run.closed);
        } else if run.closed {
            let poly = clip_polygon(&run.pts, b);
            if poly.len() > 2 {
                put(&poly, true);
            }
        } else {
            for piece in clip_run(&run.pts, b) {
                put(&piece, false);
            }
        }
    }
    PathData::from_bezpath(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> PathData {
        let mut p = BezPath::new();
        p.move_to(a);
        p.line_to(b);
        PathData::from_bezpath(&p)
    }

    const BOX: Rect = Rect::new(0.0, 0.0, 200.0, 200.0);

    fn pts(p: &PathData) -> Vec<Vec<Point>> {
        let mut out: Vec<Vec<Point>> = vec![];
        for el in p.to_bezpath().elements() {
            match *el {
                PathEl::MoveTo(q) => out.push(vec![q]),
                PathEl::LineTo(q) => {
                    if let Some(l) = out.last_mut() {
                        l.push(q)
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn t_zero_is_the_art_as_it_is() {
        let l = line((10.0, 20.0), (150.0, 90.0));
        assert_eq!(conformal_map(&l, BOX, &json!({"f": "exp(z)", "t": 0.0})), l);
        // f = z maps every point to itself (sampled as a line)
        let r = pts(&conformal_map(&l, BOX, &json!({"f": "z", "t": 1.0})));
        assert_eq!(r.len(), 1);
        assert!(r[0].iter().all(|q| ((q.y - 20.0) - (q.x - 10.0) * 70.0 / 140.0).abs() < 1e-9));
    }

    #[test]
    fn z_squared_bends_a_line_into_a_smooth_parabola() {
        // the vertical line Re z = 0.5 (x = 125 in a 200 pt box spanning 4) goes to the parabola u = 0.25 − v²
        let l = line((125.0, 0.0), (125.0, 200.0));
        let p = json!({"f": "z^2", "t": 1.0, "clip": false, "tolerance": 0.1});
        let r = pts(&conformal_map(&l, BOX, &p));
        assert_eq!(r.len(), 1);
        let k = 4.0 / 200.0;
        for q in &r[0] {
            let (u, v) = ((q.x - 100.0) * k, -(q.y - 100.0) * k);
            assert!((u - (0.25 - v * v)).abs() < 1e-9, "({u}, {v}) not on the parabola");
        }
        // smooth: every chord's middle within the tolerance of the curve
        for w in r[0].windows(2) {
            let m = w[0].midpoint(w[1]);
            let v = -(m.y - 100.0) * k;
            let u = 0.25 - v * v;
            assert!(((m.x - 100.0) * k - u).abs() / k < 0.11);
        }
    }

    #[test]
    fn grid_lines_stay_at_right_angles() {
        // horizontal and vertical lines through z0 = 0.6 + 0.4i under exp: their images cross at a right angle
        let (x, y) = (100.0 + 0.6 * 50.0, 100.0 - 0.4 * 50.0);
        let p = json!({"f": "exp(z)", "t": 1.0, "clip": false, "tolerance": 0.02});
        let h = pts(&conformal_map(&line((x - 10.0, y), (x + 10.0, y)), BOX, &p));
        let v = pts(&conformal_map(&line((x, y - 10.0), (x, y + 10.0)), BOX, &p));
        let w0 = {
            let z = C { re: 0.6, im: 0.4 }.exp();
            Point::new(100.0 + z.re * 50.0, 100.0 - z.im * 50.0)
        };
        let dir = |l: &Vec<Point>| {
            let i = (0..l.len() - 1).min_by(|&a, &b| l[a].distance(w0).total_cmp(&l[b].distance(w0))).unwrap();
            let d = l[i + 1] - l[i];
            d / d.hypot()
        };
        let (a, b) = (dir(&h[0]), dir(&v[0]));
        assert!(a.dot(b).abs() < 0.02, "cos of the angle {}", a.dot(b));
    }

    #[test]
    fn lines_break_at_a_pole_and_clip_to_the_box() {
        // 1/z along the real axis: the line breaks at 0 and both halves run off to infinity
        let l = line((0.0, 100.0), (200.0, 100.0));
        let r = pts(&conformal_map(&l, BOX, &json!({"f": "1/z", "clip": false})));
        assert_eq!(r.len(), 2, "{r:?}");
        let r = pts(&conformal_map(&l, BOX, &json!({"f": "1/z"})));
        assert!(r.iter().flatten().all(|q| BOX.inflate(1e-6, 1e-6).contains(*q)));
        // sqrt across its cut: the image jumps from +i to −i, so the line breaks
        let l = line((10.0, 90.0), (10.0, 110.0));
        let r = pts(&conformal_map(&l, BOX, &json!({"f": "sqrt(z)", "clip": false})));
        assert_eq!(r.len(), 2, "{r:?}");
    }

    #[test]
    fn closed_shapes_stay_closed() {
        let mut c = BezPath::new();
        c.move_to((90.0, 90.0));
        c.line_to((110.0, 90.0));
        c.line_to((110.0, 110.0));
        c.close_path();
        let r = conformal_map(&PathData::from_bezpath(&c), BOX, &json!({"f": "z^2 + 0.1"})).to_bezpath();
        assert!(matches!(r.elements().last(), Some(PathEl::ClosePath)));
        // the power path halfway: z^1.5
        let r = conformal_map(&PathData::from_bezpath(&c), BOX, &json!({"homotopy": "power", "k": 3, "t": 0.25}));
        assert!(!r.is_empty());
    }

    /// ms to map a 41 × 41-line grid (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_grid() {
        let mut p = BezPath::new();
        for k in 0..=40 {
            let c = 5.0 * f64::from(k);
            p.move_to((c, 0.0));
            p.line_to((c, 200.0));
            p.move_to((0.0, c));
            p.line_to((200.0, c));
        }
        let grid = PathData::from_bezpath(&p);
        for f in ["z^2", "exp(z)", "1/z", "(z - 0.5)/(1 - 0.5*z)", "zeta(z + 2)"] {
            let params = json!({"f": f, "t": 0.7});
            let start = std::time::Instant::now();
            let out = conformal_map(&grid, BOX, &params);
            let n = out.to_bezpath().elements().len();
            println!("{f:24} {:7.2} ms  {n} points", start.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
