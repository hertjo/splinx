//! Shape morphing: one path turning into another, for shape keys and animated masks.
//!
//! Two outlines rarely have the same anchors, so a morph first puts them in **correspondence**
//! ([`Morph::new`]): it pairs the subpaths of the two paths, gives each pair the same number of
//! anchors and decides which anchor becomes which. Every in-between ([`Morph::at`]) is then a cheap
//! pass over the paired anchors, so an animation computes the correspondence once per pair of keys
//! and only the in-between per frame.
//!
//! - **Pairing subpaths.** Subpaths pair by kind (an outer outline with an outer one, a hole with a
//!   hole, an open path preferably with an open one), then greedily by how close their centres are
//!   and how alike their sizes. A subpath without a partner grows out of, or shrinks into, its own
//!   centre.
//! - **The same number of anchors.** Anchors are added by splitting segments (de Casteljau), so each
//!   outline stays exactly what it was; the added anchors go to the segments in proportion to their
//!   arc length, so the i-th anchor of each sits at a comparable fraction of its outline. With
//!   [`MorphOptions::polyline`] both are instead resampled at equal arc-length steps as polygons.
//! - **Which anchor becomes which.** Closed pairs are made to run the same way round (the second is
//!   reversed when their signed areas differ in sign), then the second is turned to the cyclic offset
//!   of least cost: the squared distances of the anchors after both shapes are centred and scaled to
//!   unit RMS radius, plus, with [`MorphOptions::quality`] above 0, the χ² distance of log-polar
//!   shape-context histograms (Belongie, Malik and Puzicha, 2002). An open pair is turned around when
//!   that brings its ends closer. [`MorphOptions::first_vertex`] keeps the anchors' own order.
//! - **In-betweens.** By default an anchor moves with the pair's best-fit rotation and scale
//!   (an orthogonal Procrustes fit), interpolated, plus the part that fit leaves over, blended in
//!   linearly: a shape that turns as it changes turns instead of collapsing through its centre.
//!   [`MorphOptions::bend`] weighs that rigid path against the straight one; [`MorphOptions::linear`]
//!   moves every anchor (and handle) on a straight line.

use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, Vec2};
use serde::{Deserialize, Serialize};

use crate::path::{Anchor, AnchorKind, PathData, SubPath};

/// How two shapes are matched and blended.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MorphOptions {
    /// Anchors move on straight lines (no rigid turning).
    pub linear: bool,
    /// Bending resistance, 0–100: how much the rigid (turn-and-scale) path counts against the
    /// straight one. 0 is the same as `linear`.
    pub bend: f64,
    /// Keep the anchors' own order: the first anchor of one becomes the first of the other.
    pub first_vertex: bool,
    /// 0–100: weight of the shape-context term in the matching cost (0: positions only, the fastest).
    pub quality: f64,
    /// Points of outline between anchors after anchors are added (0: only as many anchors as the
    /// larger shape has).
    pub spacing: f64,
    /// Resample both outlines as polygons with anchors at equal arc length (curves become lines).
    pub polyline: bool,
}

impl Default for MorphOptions {
    fn default() -> Self {
        Self { linear: false, bend: 50.0, first_vertex: false, quality: 0.0, spacing: 15.0, polyline: false }
    }
}

impl MorphOptions {
    /// A stable fingerprint of the options (for caching correspondences).
    pub fn bits(&self) -> [u64; 6] {
        [
            u64::from(self.linear),
            self.bend.to_bits(),
            u64::from(self.first_vertex),
            self.quality.to_bits(),
            self.spacing.to_bits(),
            u64::from(self.polyline),
        ]
    }
}

/// Most anchors a subpath is given; more would cost more than any outline needs.
const MAX_ANCHORS: usize = 2000;
/// Up to this many anchors every cyclic offset is tried; above, a coarse search and a refinement.
const EXHAUSTIVE: usize = 600;
/// Above this many anchors the (quadratic) shape contexts are skipped.
const MAX_CONTEXT: usize = 1024;
const RBINS: usize = 5;
const ABINS: usize = 12;
type Context = [f64; RBINS * ABINS];

/// One subpath as anchors with handles relative to them.
#[derive(Clone, Debug, PartialEq)]
struct Ring {
    p: Vec<Vec2>,
    hin: Vec<Vec2>,
    hout: Vec<Vec2>,
    kind: Vec<AnchorKind>,
    closed: bool,
}

impl Ring {
    fn of(sp: &SubPath) -> Self {
        let n = sp.anchors.len();
        let mut r = Ring {
            p: Vec::with_capacity(n),
            hin: Vec::with_capacity(n),
            hout: Vec::with_capacity(n),
            kind: Vec::with_capacity(n),
            closed: sp.closed,
        };
        for a in &sp.anchors {
            r.p.push(a.p.to_vec2());
            r.hin.push(a.h_in - a.p);
            r.hout.push(a.h_out - a.p);
            r.kind.push(a.kind);
        }
        r
    }

    fn len(&self) -> usize {
        self.p.len()
    }

    fn segments(&self) -> usize {
        let n = self.len();
        if n < 2 {
            0
        } else if self.closed {
            n
        } else {
            n - 1
        }
    }

    fn segment(&self, i: usize) -> CubicBez {
        let n = self.len();
        let j = (i + 1) % n;
        let (a, b) = (self.p[i], self.p[j]);
        CubicBez::new(a.to_point(), (a + self.hout[i]).to_point(), (b + self.hin[j]).to_point(), b.to_point())
    }

    fn is_line(&self, i: usize) -> bool {
        let j = (i + 1) % self.len();
        self.hout[i].hypot2() < 1e-18 && self.hin[j].hypot2() < 1e-18
    }

    fn length(&self) -> f64 {
        (0..self.segments()).map(|i| seg_len(&self.segment(i))).sum()
    }

    /// The same subpath as an editable one.
    fn to_subpath(&self) -> SubPath {
        let anchors = (0..self.len())
            .map(|i| {
                let p = self.p[i].to_point();
                Anchor { p, h_in: p + self.hin[i], h_out: p + self.hout[i], kind: self.kind[i] }
            })
            .collect();
        SubPath { anchors, closed: self.closed }
    }

    /// Start a closed ring at anchor `k`.
    fn rotated(&self, k: usize) -> Ring {
        let n = self.len();
        if n == 0 || k.is_multiple_of(n) {
            return self.clone();
        }
        let r = |v: &[Vec2]| -> Vec<Vec2> { (0..n).map(|i| v[(i + k) % n]).collect() };
        Ring { p: r(&self.p), hin: r(&self.hin), hout: r(&self.hout), kind: (0..n).map(|i| self.kind[(i + k) % n]).collect(), closed: self.closed }
    }

    /// The same outline traversed the other way (a closed ring keeps anchor 0 first).
    fn reversed(&self) -> Ring {
        let n = self.len();
        let idx: Vec<usize> = if self.closed { (0..n).map(|i| (n - i) % n).collect() } else { (0..n).rev().collect() };
        Ring {
            p: idx.iter().map(|i| self.p[*i]).collect(),
            hin: idx.iter().map(|i| self.hout[*i]).collect(),
            hout: idx.iter().map(|i| self.hin[*i]).collect(),
            kind: idx.iter().map(|i| self.kind[*i]).collect(),
            closed: self.closed,
        }
    }

    /// An open ring that traces a closed one, its start anchor repeated at the end.
    fn opened(&self) -> Ring {
        if !self.closed || self.p.is_empty() {
            return self.clone();
        }
        let mut r = self.clone();
        r.closed = false;
        r.p.push(self.p[0]);
        r.hin.push(self.hin[0]);
        r.hout.push(Vec2::ZERO);
        r.hin[0] = Vec2::ZERO;
        r.kind.push(self.kind[0]);
        r
    }

    /// The ring with every anchor at `c` and no handles (what a subpath without a partner grows out of).
    fn point(&self, c: Vec2) -> Ring {
        let n = self.len();
        Ring { p: vec![c; n], hin: vec![Vec2::ZERO; n], hout: vec![Vec2::ZERO; n], kind: self.kind.clone(), closed: self.closed }
    }

    /// From consecutive cubics (closed: the last ends where the first starts), lines kept as lines.
    fn from_cubics(cs: &[(CubicBez, bool, AnchorKind)], closed: bool, last_kind: AnchorKind) -> Ring {
        let n = if closed { cs.len() } else { cs.len() + 1 };
        let mut r = Ring { p: vec![Vec2::ZERO; n], hin: vec![Vec2::ZERO; n], hout: vec![Vec2::ZERO; n], kind: vec![AnchorKind::Corner; n], closed };
        for (i, (c, line, kind)) in cs.iter().enumerate() {
            let j = if closed { (i + 1) % n } else { i + 1 };
            r.p[i] = c.p0.to_vec2();
            r.kind[i] = *kind;
            if !line {
                r.hout[i] = c.p1 - c.p0;
                r.hin[j] = c.p2 - c.p3;
            }
            if !closed && j == n - 1 {
                r.p[j] = c.p3.to_vec2();
                r.kind[j] = last_kind;
            }
        }
        r
    }

    /// Exactly the same outline with `total` anchors (at least the current count): the added anchors
    /// go to the segments in proportion to their length, each segment split at equal arc lengths.
    fn with_anchors(&self, total: usize) -> Ring {
        let m = self.segments();
        let base = if self.closed { m } else { m + 1 };
        if m == 0 || total <= base {
            return self.clone();
        }
        let shares: Vec<f64> = (0..m).map(|i| seg_len(&self.segment(i))).collect();
        self.split(&pieces(&shares, total - base))
    }

    /// The same outline with segment `i` split into `k[i]` pieces of equal arc length.
    fn split(&self, k: &[usize]) -> Ring {
        let m = self.segments();
        if m == 0 || k.len() != m {
            return self.clone();
        }
        let segs: Vec<CubicBez> = (0..m).map(|i| self.segment(i)).collect();
        let mut cubics = Vec::with_capacity(k.iter().sum());
        for (i, (c, ki)) in segs.iter().zip(k).enumerate() {
            let line = self.is_line(i);
            let ts = arc_params(c, *ki);
            let mut t0 = 0.0;
            for (piece, t1) in ts.iter().copied().chain(std::iter::once(1.0)).enumerate() {
                let kind = match (piece, line) {
                    (0, _) => self.kind[i],
                    (_, true) => AnchorKind::Corner,
                    (_, false) => AnchorKind::Smooth,
                };
                cubics.push((c.subsegment(t0..t1), line, kind));
                t0 = t1;
            }
        }
        let last_kind = self.kind.last().copied().unwrap_or_default();
        Ring::from_cubics(&cubics, self.closed, last_kind)
    }

    /// The outline as a polygon of `total` anchors at equal arc-length steps, starting at anchor 0.
    fn polyline(&self, total: usize) -> Ring {
        let m = self.segments();
        if m == 0 || total < 2 {
            return self.clone();
        }
        const STEPS: usize = 32;
        let mut pts = Vec::with_capacity(m * STEPS + 1);
        pts.push(self.p[0]);
        for i in 0..m {
            let c = self.segment(i);
            for k in 1..=STEPS {
                pts.push(c.eval(k as f64 / STEPS as f64).to_vec2());
            }
        }
        let mut cum = Vec::with_capacity(pts.len());
        cum.push(0.0);
        for w in pts.windows(2) {
            let l = cum.last().copied().unwrap_or(0.0) + (w[1] - w[0]).hypot();
            cum.push(l);
        }
        let len = cum.last().copied().unwrap_or(0.0);
        let div = if self.closed { total as f64 } else { (total - 1) as f64 };
        let p: Vec<Vec2> = (0..total)
            .map(|j| {
                let target = len * j as f64 / div;
                let i = cum.partition_point(|v| *v < target).clamp(1, cum.len() - 1);
                let f = (target - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-12);
                pts[i - 1].lerp(pts[i], f)
            })
            .collect();
        Ring { hin: vec![Vec2::ZERO; total], hout: vec![Vec2::ZERO; total], kind: vec![AnchorKind::Corner; total], p, closed: self.closed }
    }
}

/// How many pieces each segment is cut into: one each, and `extra` more shared out in proportion to `shares`
/// (largest remainder).
fn pieces(shares: &[f64], extra: usize) -> Vec<usize> {
    let m = shares.len();
    let sum = shares.iter().sum::<f64>().max(1e-12);
    let want: Vec<f64> = shares.iter().map(|l| l / sum * extra as f64).collect();
    let mut k: Vec<usize> = want.iter().map(|w| 1 + w.floor() as usize).collect();
    let mut left = (m + extra).saturating_sub(k.iter().sum::<usize>());
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|a, b| (want[*b] - want[*b].floor()).total_cmp(&(want[*a] - want[*a].floor())).then(a.cmp(b)));
    for i in order.iter().cycle() {
        if left == 0 || m == 0 {
            break;
        }
        k[*i] += 1;
        left -= 1;
    }
    k
}

/// A segment's length, to well under a pixel.
fn seg_len(c: &CubicBez) -> f64 {
    c.arclen(1e-3)
}

/// Parameters splitting `c` into `k` pieces of about equal arc length.
fn arc_params(c: &CubicBez, k: usize) -> Vec<f64> {
    if k <= 1 {
        return vec![];
    }
    const S: usize = 64;
    let mut cum = [0.0; S + 1];
    let mut prev = c.p0;
    for i in 1..=S {
        let q = c.eval(i as f64 / S as f64);
        cum[i] = cum[i - 1] + (q - prev).hypot();
        prev = q;
    }
    let total = cum[S];
    if total < 1e-12 {
        return (1..k).map(|j| j as f64 / k as f64).collect();
    }
    (1..k)
        .map(|j| {
            let target = total * j as f64 / k as f64;
            let i = cum.partition_point(|v| *v < target).clamp(1, S);
            let f = (target - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-12);
            ((i - 1) as f64 + f) / S as f64
        })
        .collect()
}

/// Signed area of a polygon (positive: clockwise on screen, y down).
fn polygon_area(v: &[Vec2]) -> f64 {
    let n = v.len();
    (0..n).map(|i| v[i].cross(v[(i + 1) % n])).sum::<f64>() * 0.5
}

/// Centroid and RMS radius of points.
fn frame(v: &[Vec2]) -> (Vec2, f64) {
    let n = v.len().max(1) as f64;
    let c = v.iter().fold(Vec2::ZERO, |s, p| s + *p) / n;
    let r = (v.iter().map(|p| (*p - c).hypot2()).sum::<f64>() / n).sqrt().max(1e-9);
    (c, r)
}

/// Log-polar shape-context histograms of every point (radii relative to the RMS radius).
fn shape_contexts(v: &[Vec2]) -> Vec<Context> {
    let (_, r) = frame(v);
    let n = v.len();
    (0..n)
        .map(|i| {
            let mut h = [0.0; RBINS * ABINS];
            for (j, q) in v.iter().enumerate() {
                if i == j {
                    continue;
                }
                let d = *q - v[i];
                // log radius in [1/8, 2] → RBINS bins
                let lr = ((d.hypot() / r).max(1e-6).log2() + 3.0) / 4.0 * RBINS as f64;
                if !(0.0..RBINS as f64).contains(&lr) {
                    continue;
                }
                let a = (d.y.atan2(d.x) + std::f64::consts::PI) / std::f64::consts::TAU * ABINS as f64;
                let ai = (a as usize).min(ABINS - 1);
                h[lr as usize * ABINS + ai] += 1.0;
            }
            let s = h.iter().sum::<f64>().max(1.0);
            h.iter_mut().for_each(|x| *x /= s);
            h
        })
        .collect()
}

fn chi2(a: &Context, b: &Context) -> f64 {
    a.iter().zip(b).map(|(x, y)| if x + y > 1e-12 { (x - y) * (x - y) / (x + y) } else { 0.0 }).sum::<f64>() * 0.5
}

/// The cyclic offset `k` (b's anchor `i + k` for a's anchor `i`) of least matching cost.
fn best_offset(a: &[Vec2], b: &[Vec2], quality: f64) -> usize {
    let n = a.len();
    if n < 2 || b.len() != n {
        return 0;
    }
    let ((ca, ra), (cb, rb)) = (frame(a), frame(b));
    let na: Vec<Vec2> = a.iter().map(|p| (*p - ca) / ra).collect();
    let nb: Vec<Vec2> = b.iter().map(|p| (*p - cb) / rb).collect();
    let w = (quality / 100.0).clamp(0.0, 1.0);
    let ctx = (w > 0.0 && n <= MAX_CONTEXT).then(|| (shape_contexts(a), shape_contexts(b)));
    let cost = |k: usize| -> f64 {
        let mut c = 0.0;
        for i in 0..n {
            let j = (i + k) % n;
            c += (na[i] - nb[j]).hypot2();
            if let Some((sa, sb)) = &ctx {
                c += w * chi2(&sa[i], &sb[j]);
            }
        }
        c
    };
    let step = if n <= EXHAUSTIVE { 1 } else { (n as f64).sqrt().ceil() as usize };
    let mut best = (f64::MAX, 0usize);
    for k in (0..n).step_by(step) {
        let c = cost(k);
        if c < best.0 {
            best = (c, k);
        }
    }
    if step > 1 {
        let k0 = best.1;
        for d in 1..step {
            for k in [(k0 + d) % n, (k0 + n - d) % n] {
                let c = cost(k);
                if c < best.0 {
                    best = (c, k);
                }
            }
        }
    }
    best.1
}

/// One pair of corresponded subpaths, with its best-fit similarity (`b ≈ s·R(θ)(a − ca) + cb`).
#[derive(Clone, Debug, PartialEq)]
struct Pair {
    a: Ring,
    b: Ring,
    ca: Vec2,
    cb: Vec2,
    theta: f64,
    scale: f64,
    /// Grows out of or shrinks into a point: always straight lines.
    point: bool,
}

impl Pair {
    fn new(a: Ring, b: Ring, point: bool) -> Self {
        let (ca, _) = frame(&a.p);
        let (cb, _) = frame(&b.p);
        let (mut ss, mut dot, mut cross) = (0.0, 0.0, 0.0);
        for (p, q) in a.p.iter().zip(&b.p) {
            let (p, q) = (*p - ca, *q - cb);
            ss += p.hypot2();
            dot += p.dot(q);
            cross += p.cross(q);
        }
        let theta = cross.atan2(dot);
        let scale = if ss > 1e-12 { dot.hypot(cross) / ss } else { 1.0 };
        Pair { a, b, ca, cb, theta, scale, point }
    }

    fn at(&self, u: f64, o: &MorphOptions, out: &mut Vec<Anchor>) {
        let (a, b) = (&self.a, &self.b);
        let n = a.len().min(b.len());
        out.reserve(n);
        let w = if o.linear || self.point || self.scale < 1e-9 { 0.0 } else { (o.bend / 100.0).clamp(0.0, 1.0) };
        let kind = |i: usize| if u < 0.5 { a.kind[i] } else { b.kind[i] };
        if w == 0.0 {
            for i in 0..n {
                let p = a.p[i].lerp(b.p[i], u);
                let (hi, ho) = (a.hin[i].lerp(b.hin[i], u), a.hout[i].lerp(b.hout[i], u));
                out.push(Anchor { p: p.to_point(), h_in: (p + hi).to_point(), h_out: (p + ho).to_point(), kind: kind(i) });
            }
            return;
        }
        let rot = |v: Vec2, ang: f64, k: f64| {
            let (sn, cs) = ang.sin_cos();
            Vec2::new(k * (cs * v.x - sn * v.y), k * (sn * v.x + cs * v.y))
        };
        let (th, s) = (self.theta, self.scale);
        let (th_u, s_u) = (th * u, s.powf(u));
        let c_u = self.ca.lerp(self.cb, u);
        for i in 0..n {
            // the rigid path: a's anchor carried by the interpolated similarity, plus the part the full
            // similarity leaves over (b minus a fully transformed), blended in linearly
            let pa = a.p[i] - self.ca;
            let resid = b.p[i] - (rot(pa, th, s) + self.cb);
            let rigid = rot(pa, th_u, s_u) + c_u + resid * u;
            let p = a.p[i].lerp(b.p[i], u).lerp(rigid, w);
            let handle = |ta: Vec2, tb: Vec2| {
                let rigid = rot(ta, th_u, s_u) + (tb - rot(ta, th, s)) * u;
                ta.lerp(tb, u).lerp(rigid, w)
            };
            let (hi, ho) = (handle(a.hin[i], b.hin[i]), handle(a.hout[i], b.hout[i]));
            out.push(Anchor { p: p.to_point(), h_in: (p + hi).to_point(), h_out: (p + ho).to_point(), kind: kind(i) });
        }
    }
}

/// Two paths in correspondence: the in-betweens come from [`Morph::at`].
#[derive(Clone, Debug, PartialEq)]
pub struct Morph {
    pairs: Vec<Pair>,
    options: MorphOptions,
}

/// What kind of subpath it is, for pairing: an open path, an outer outline, or a hole.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Open,
    Outer,
    Hole,
}

struct Item {
    class: Class,
    centre: Vec2,
    size: f64,
}

fn items(p: &PathData) -> Vec<Option<Item>> {
    let big = p.subpaths.iter().filter(|s| s.closed && s.anchors.len() > 1).map(SubPath::signed_area).max_by(|a, b| a.abs().total_cmp(&b.abs()));
    p.subpaths
        .iter()
        .map(|s| {
            let b = s.anchors.iter().fold(None::<kurbo::Rect>, |r, a| Some(r.map_or(kurbo::Rect::from_points(a.p, a.p), |r| r.union_pt(a.p))))?;
            let area = s.signed_area();
            let class = if !s.closed {
                Class::Open
            } else if big.is_some_and(|g| g * area < 0.0) {
                Class::Hole
            } else {
                Class::Outer
            };
            let size = if s.closed && area.abs() > 1e-9 { area.abs().sqrt() } else { b.width() + b.height() };
            Some(Item { class, centre: b.center().to_vec2(), size: size.max(1e-6) })
        })
        .collect()
}

/// Which subpath of `b` each subpath of `a` becomes (greedily by centre distance and size).
fn pair_subpaths(a: &PathData, b: &PathData) -> Vec<(Option<usize>, Option<usize>)> {
    let (ia, ib) = (items(a), items(b));
    let la: Vec<usize> = (0..ia.len()).filter(|i| ia[*i].is_some()).collect();
    let lb: Vec<usize> = (0..ib.len()).filter(|i| ib[*i].is_some()).collect();
    if let ([i], [j]) = (la.as_slice(), lb.as_slice()) {
        return vec![(Some(*i), Some(*j))];
    }
    let span = match (a.bounds(), b.bounds()) {
        (Some(x), Some(y)) => {
            let u = x.union(y);
            u.width().hypot(u.height()).max(1.0)
        }
        _ => 1.0,
    };
    let mut cands: Vec<(f64, usize, usize)> = vec![];
    for &i in &la {
        for &j in &lb {
            let (Some(x), Some(y)) = (&ia[i], &ib[j]) else { continue };
            let penalty = match (x.class, y.class) {
                (p, q) if p == q => 0.0,
                (Class::Open, _) | (_, Class::Open) => 1.0,
                _ => continue,
            };
            let c = (x.centre - y.centre).hypot() / span + (x.size / y.size).ln().abs() * 0.5 + penalty;
            cands.push((c, i, j));
        }
    }
    cands.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut used_b = vec![false; ib.len()];
    let mut partner: Vec<Option<usize>> = vec![None; ia.len()];
    for (_, i, j) in cands {
        if partner[i].is_none() && !used_b[j] {
            used_b[j] = true;
            partner[i] = Some(j);
        }
    }
    let mut out: Vec<(Option<usize>, Option<usize>)> = la.iter().map(|i| (Some(*i), partner[*i])).collect();
    out.extend(lb.iter().filter(|j| !used_b[**j]).map(|j| (None, Some(*j))));
    out
}

/// Put two subpaths in correspondence.
fn correspond(a: &SubPath, b: &SubPath, o: &MorphOptions) -> Pair {
    let (mut ra, mut rb) = (Ring::of(a), Ring::of(b));
    // a closed subpath meeting an open one is traced as open, from its first anchor round to it again
    if ra.closed != rb.closed {
        ra = ra.opened();
        rb = rb.opened();
    }
    let longest = ra.length().max(rb.length());
    if ra.len() == rb.len() && ra.len() >= 2 && !o.polyline {
        return one_to_one(ra, rb, longest, o);
    }
    let mut n = ra.len().max(rb.len());
    if o.spacing > 0.0 && longest.is_finite() {
        n = n.max((longest / o.spacing.max(0.5)).ceil() as usize);
    }
    n = n.min(MAX_ANCHORS.max(ra.len()).max(rb.len()));
    let (pa, pb) = if o.polyline { (ra.polyline(n), rb.polyline(n)) } else { (ra.with_anchors(n), rb.with_anchors(n)) };
    let (ra, mut rb) = match (pa, pb) {
        (x, y) if x.len() == y.len() => (x, y),
        // a single anchor is a point the other grows out of
        (x, y) if x.len() < 2 => {
            let c = x.p.first().copied().unwrap_or(Vec2::ZERO);
            return Pair::new(y.point(c), y, true);
        }
        (x, y) if y.len() < 2 => {
            let c = y.p.first().copied().unwrap_or(Vec2::ZERO);
            let p = x.point(c);
            return Pair::new(x, p, true);
        }
        // proportional splitting ends at exactly n unless a ring had more than n already: resample then
        _ => (ra.polyline(n), rb.polyline(n)),
    };
    if ra.closed && ra.len() >= 3 {
        if polygon_area(&ra.p) * polygon_area(&rb.p) < 0.0 {
            rb = rb.reversed();
        }
        if !o.first_vertex {
            rb = rb.rotated(best_offset(&ra.p, &rb.p, o.quality));
        }
    } else if !ra.closed && !o.first_vertex && ra.len() >= 2 && rb.len() >= 2 {
        let (a0, a1) = (ra.p[0], ra.p[ra.len() - 1]);
        let (b0, b1) = (rb.p[0], rb.p[rb.len() - 1]);
        if (a0 - b1).hypot2() + (a1 - b0).hypot2() < (a0 - b0).hypot2() + (a1 - b1).hypot2() {
            rb = rb.reversed();
        }
    }
    Pair::new(ra, rb, false)
}

/// Two subpaths with as many anchors: the anchors themselves are matched (corners stay with corners), then each
/// pair of matched segments is cut into the same number of pieces, by the two segments' shares of their outlines.
fn one_to_one(ra: Ring, mut rb: Ring, longest: f64, o: &MorphOptions) -> Pair {
    if ra.closed && ra.len() >= 3 {
        if polygon_area(&ra.p) * polygon_area(&rb.p) < 0.0 {
            rb = rb.reversed();
        }
        if !o.first_vertex {
            rb = rb.rotated(best_offset(&ra.p, &rb.p, o.quality));
        }
    } else if !ra.closed && !o.first_vertex {
        let (a0, a1) = (ra.p[0], ra.p[ra.len() - 1]);
        let (b0, b1) = (rb.p[0], rb.p[rb.len() - 1]);
        if (a0 - b1).hypot2() + (a1 - b0).hypot2() < (a0 - b0).hypot2() + (a1 - b1).hypot2() {
            rb = rb.reversed();
        }
    }
    let m = ra.segments();
    let base = if ra.closed { m } else { m + 1 };
    let mut n = base;
    if o.spacing > 0.0 && longest.is_finite() {
        n = n.max((longest / o.spacing.max(0.5)).ceil() as usize);
    }
    n = n.min(MAX_ANCHORS.max(base));
    if n > base {
        let (la, lb): (Vec<f64>, Vec<f64>) = (0..m).map(|i| (seg_len(&ra.segment(i)), seg_len(&rb.segment(i)))).unzip();
        let (sa, sb) = (la.iter().sum::<f64>().max(1e-12), lb.iter().sum::<f64>().max(1e-12));
        let shares: Vec<f64> = la.iter().zip(&lb).map(|(x, y)| x / sa + y / sb).collect();
        let k = pieces(&shares, n - base);
        return Pair::new(ra.split(&k), rb.split(&k), false);
    }
    Pair::new(ra, rb, false)
}

impl Morph {
    /// Put `a` and `b` in correspondence (the costly part; do it once per pair of shapes).
    pub fn new(a: &PathData, b: &PathData, options: &MorphOptions) -> Self {
        let mut pairs = vec![];
        for (i, j) in pair_subpaths(a, b) {
            match (i.and_then(|i| a.subpaths.get(i)), j.and_then(|j| b.subpaths.get(j))) {
                (Some(x), Some(y)) => pairs.push(correspond(x, y, options)),
                (Some(x), None) => {
                    let r = Ring::of(x);
                    let p = r.point(frame(&r.p).0);
                    pairs.push(Pair::new(r, p, true));
                }
                (None, Some(y)) => {
                    let r = Ring::of(y);
                    pairs.push(Pair::new(r.point(frame(&r.p).0), r, true));
                }
                (None, None) => {}
            }
        }
        Morph { pairs, options: *options }
    }

    /// The shape a share `u` of the way (0: the first shape, 1: the second; outside, extrapolated).
    pub fn at(&self, u: f64) -> PathData {
        let mut out = PathData { subpaths: Vec::with_capacity(self.pairs.len()) };
        self.at_into(u, &mut out);
        out
    }

    /// [`Morph::at`] into `out`, reusing its allocations.
    pub fn at_into(&self, u: f64, out: &mut PathData) {
        out.subpaths.resize_with(self.pairs.len(), SubPath::default);
        for (pair, sp) in self.pairs.iter().zip(out.subpaths.iter_mut()) {
            sp.anchors.clear();
            sp.closed = pair.a.closed;
            pair.at(u, &self.options, &mut sp.anchors);
        }
    }

    /// The two shapes as corresponded: the same outlines, with matching anchors (a subpath without a
    /// partner appears on the other side as its centre, repeated).
    pub fn ends(&self) -> (PathData, PathData) {
        (
            PathData { subpaths: self.pairs.iter().map(|p| p.a.to_subpath()).collect() },
            PathData { subpaths: self.pairs.iter().map(|p| p.b.to_subpath()).collect() },
        )
    }

    /// How many anchors the in-betweens have.
    pub fn anchor_count(&self) -> usize {
        self.pairs.iter().map(|p| p.a.len().min(p.b.len())).sum()
    }

    /// How many pairs of anchor paths (straight lines from an anchor to its partner) cross: a measure
    /// of the correspondence (good matches don't make anchors pass through each other).
    pub fn crossings(&self) -> usize {
        let mut c = 0;
        let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).cross(p - a);
        for pair in &self.pairs {
            let (a, b) = (&pair.a.p, &pair.b.p);
            let n = a.len().min(b.len());
            for i in 0..n {
                for j in i + 1..n {
                    let (p1, p2, p3, p4) = (a[i], b[i], a[j], b[j]);
                    if side(p3, p4, p1) * side(p3, p4, p2) < 0.0 && side(p1, p2, p3) * side(p1, p2, p4) < 0.0 {
                        c += 1;
                    }
                }
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes;
    use kurbo::Point;

    fn poly(pts: &[(f64, f64)]) -> PathData {
        PathData::single(SubPath::polyline(&pts.iter().map(|(x, y)| Point::new(*x, *y)).collect::<Vec<_>>(), true))
    }

    fn star(c: (f64, f64), r: f64, k: usize, turn: f64) -> Vec<(f64, f64)> {
        (0..2 * k)
            .map(|i| {
                let a = turn + i as f64 * std::f64::consts::PI / k as f64;
                let rr = if i % 2 == 0 { r } else { r * 0.5 };
                (c.0 + rr * a.cos(), c.1 + rr * a.sin())
            })
            .collect()
    }

    fn area(p: &PathData) -> f64 {
        p.subpaths.iter().map(|s| s.area()).sum::<f64>().abs()
    }

    #[test]
    fn added_anchors_keep_the_outline_exactly() {
        let e = shapes::ellipse(kurbo::Rect::new(10.0, 30.0, 90.0, 70.0));
        let r = Ring::of(&e.subpaths[0]);
        let m = r.with_anchors(23);
        assert_eq!(m.len(), 23);
        assert!((m.length() - r.length()).abs() < 0.01, "{} vs {}", m.length(), r.length());
        for p in &m.p {
            let q = ((p.x - 50.0) / 40.0).powi(2) + ((p.y - 50.0) / 20.0).powi(2);
            assert!((q - 1.0).abs() < 1e-3, "{p:?}");
        }
        // a polygon's lines stay lines: corners are kept, no handles appear
        let sq = Ring::of(&poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]).subpaths[0]).with_anchors(10);
        assert_eq!(sq.len(), 10);
        assert!(sq.hin.iter().chain(&sq.hout).all(|h| h.hypot() < 1e-12));
        for c in [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)] {
            assert!(sq.p.iter().any(|p| (p.x - c.0).abs() < 1e-12 && (p.y - c.1).abs() < 1e-12), "corner {c:?} kept");
        }
    }

    #[test]
    fn the_matching_finds_the_turn_and_first_vertex_matching_crosses() {
        let a = poly(&star((100.0, 100.0), 60.0, 5, 0.0));
        let mut b0 = star((140.0, 110.0), 50.0, 5, 0.3);
        b0.rotate_left(3);
        let b = poly(&b0);
        let o = MorphOptions { spacing: 0.0, ..Default::default() };
        let m = Morph::new(&a, &b, &o);
        let (_, eb) = m.ends();
        // the tip that lines up with a's first tip is the unturned star's first point
        let want = star((140.0, 110.0), 50.0, 5, 0.3)[0];
        let got = eb.subpaths[0].anchors[0].p;
        assert!((got.x - want.0).abs() < 1e-9 && (got.y - want.1).abs() < 1e-9, "{got:?}");
        assert!(m.crossings() <= 1, "{}", m.crossings());
        let first = Morph::new(&a, &b, &MorphOptions { first_vertex: true, spacing: 0.0, ..Default::default() });
        assert!(first.crossings() > 5, "{}", first.crossings());
        let mid = m.at(0.5);
        let (aa, ab, am) = (area(&a), area(&b), area(&mid));
        assert!(am > aa.min(ab) * 0.8 && am < aa.max(ab) * 1.2, "{aa} {ab} {am}");
        // with the shape-context term the same correspondence is found
        let q = Morph::new(&a, &b, &MorphOptions { quality: 100.0, spacing: 0.0, ..Default::default() });
        assert_eq!(q.ends().1.subpaths[0].anchors[0].p, got);
    }

    #[test]
    fn different_anchor_counts_and_curves_are_matched() {
        let a = poly(&star((100.0, 100.0), 60.0, 5, 0.0));
        let c = shapes::ellipse(kurbo::Rect::new(40.0, 40.0, 160.0, 160.0));
        let m = Morph::new(&a, &c, &MorphOptions::default());
        let (ea, eb) = m.ends();
        assert_eq!(ea.anchor_count(), eb.anchor_count());
        assert!(ea.anchor_count() >= 25);
        assert!(m.crossings() <= ea.anchor_count() / 10, "{}", m.crossings());
        // the ends are the shapes themselves
        assert!((area(&ea) - area(&a)).abs() < 1e-6);
        assert!((area(&eb) - area(&c)).abs() / area(&c) < 1e-6);
        assert!((area(&m.at(0.0)) - area(&a)).abs() < 1e-6);
        assert!((area(&m.at(1.0)) - area(&c)).abs() / area(&c) < 1e-6);
    }

    #[test]
    fn outlines_with_as_many_anchors_keep_corners_with_corners() {
        // a thin strip growing into a wide card (a wipe): every in-between is a rectangle
        let strip = poly(&[(40.0, 40.0), (46.0, 40.0), (46.0, 140.0), (40.0, 140.0)]);
        let card = poly(&[(40.0, 40.0), (280.0, 40.0), (280.0, 140.0), (40.0, 140.0)]);
        let m = Morph::new(&strip, &card, &MorphOptions::default());
        assert!(m.anchor_count() > 4);
        for u in [0.25, 0.5, 0.75] {
            let p = m.at(u);
            let b = p.bounds().unwrap();
            for a in &p.subpaths[0].anchors {
                let on_edge =
                    (a.p.x - b.x0).abs() < 1e-6 || (a.p.x - b.x1).abs() < 1e-6 || (a.p.y - b.y0).abs() < 1e-6 || (a.p.y - b.y1).abs() < 1e-6;
                assert!(on_edge, "{u}: {:?} off the rectangle {b:?}", a.p);
            }
            assert!((area(&p) - b.area()).abs() < 1e-6, "a rectangle at {u}");
        }
    }

    #[test]
    fn rigid_in_betweens_turn_where_linear_ones_collapse() {
        let a = poly(&[(-50.0, -10.0), (50.0, -10.0), (50.0, 10.0), (-50.0, 10.0)]);
        let b = poly(&[(10.0, -50.0), (10.0, 50.0), (-10.0, 50.0), (-10.0, -50.0)]);
        let rigid = MorphOptions { bend: 100.0, first_vertex: true, spacing: 0.0, ..Default::default() };
        let m = Morph::new(&a, &b, &rigid).at(0.5);
        let v = &m.subpaths[0].anchors;
        assert!(((v[1].p - v[0].p).hypot() - 100.0).abs() < 1e-6);
        let lin = Morph::new(&a, &b, &MorphOptions { linear: true, ..rigid }).at(0.5);
        let v = &lin.subpaths[0].anchors;
        assert!((v[1].p - v[0].p).hypot() < 80.0);
    }

    #[test]
    fn compound_paths_pair_by_place_and_extra_subpaths_grow_from_a_point() {
        // a ring (outline and hole) and a ring plus a dot: the outlines pair, the dot grows out of its centre
        let disc = |c: (f64, f64), r: f64, rev: bool| {
            let mut s = shapes::ellipse(kurbo::Rect::new(c.0 - r, c.1 - r, c.0 + r, c.1 + r)).subpaths.remove(0);
            if rev {
                s.reverse();
            }
            s
        };
        let a = PathData::new(vec![disc((100.0, 100.0), 20.0, true), disc((100.0, 100.0), 50.0, false)]);
        let b = PathData::new(vec![disc((300.0, 100.0), 60.0, false), disc((300.0, 100.0), 30.0, true), disc((400.0, 100.0), 5.0, false)]);
        let m = Morph::new(&a, &b, &MorphOptions::default());
        let (ea, eb) = m.ends();
        assert_eq!(ea.subpaths.len(), 3);
        // the hole became the hole, the outline the outline
        assert!((eb.subpaths[0].area().abs() - b.subpaths[1].area().abs()).abs() < 1.0);
        assert!((eb.subpaths[1].area().abs() - b.subpaths[0].area().abs()).abs() < 1.0);
        // the dot starts as a point at its own centre and grows
        assert!(ea.subpaths[2].anchors.iter().all(|a| (a.p - Point::new(400.0, 100.0)).hypot() < 1e-9));
        let half = m.at(0.5);
        let r = half.subpaths[2].anchors.iter().map(|a| (a.p - Point::new(400.0, 100.0)).hypot()).fold(0.0, f64::max);
        assert!((r - 2.5).abs() < 1e-6, "{r}");
    }

    #[test]
    fn open_paths_turn_round_to_meet_and_large_shapes_stay_bounded() {
        let a = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(100.0, 0.0)], false));
        let b = PathData::single(SubPath::polyline(&[Point::new(100.0, 10.0), Point::new(50.0, 40.0), Point::new(0.0, 10.0)], false));
        let (_, eb) = Morph::new(&a, &b, &MorphOptions::default()).ends();
        assert!(eb.subpaths[0].anchors[0].p.x < 1.0, "turned round");
        let n = 20_000;
        let circle = |turn: f64| {
            let pts: Vec<Point> = (0..n)
                .map(|i| {
                    let a = turn + i as f64 * std::f64::consts::TAU / n as f64;
                    Point::new(100.0 * a.cos(), 100.0 * a.sin())
                })
                .collect();
            PathData::single(SubPath::polyline(&pts, true))
        };
        let t = std::time::Instant::now();
        let m = Morph::new(&circle(0.0), &circle(1.0), &MorphOptions { quality: 100.0, ..Default::default() });
        assert_eq!(m.anchor_count(), n);
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }

    #[test]
    fn empty_and_single_anchor_shapes_do_not_fail() {
        let e = PathData::default();
        let one = PathData::single(SubPath::polyline(&[Point::new(5.0, 5.0)], false));
        let tri = poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        for (a, b) in [(&e, &tri), (&tri, &e), (&one, &tri), (&tri, &one), (&e, &e), (&one, &one)] {
            let m = Morph::new(a, b, &MorphOptions::default());
            let _ = m.at(0.3);
            let _ = m.crossings();
        }
        let grow = Morph::new(&one, &tri, &MorphOptions::default());
        assert!(grow.ends().0.subpaths[0].anchors.iter().all(|a| a.p == Point::new(5.0, 5.0)));
    }

    /// Timings for the docs: `cargo test --release -p splinx-geom morph_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn morph_timing() {
        let blob = shapes::ellipse(kurbo::Rect::new(40.0, 40.0, 160.0, 160.0));
        let st = poly(&star((100.0, 100.0), 60.0, 5, 0.3));
        for (name, o) in [("default", MorphOptions::default()), ("quality 50", MorphOptions { quality: 50.0, ..Default::default() })] {
            let n = 200;
            let t = std::time::Instant::now();
            let mut m = Morph::new(&blob, &st, &o);
            for _ in 1..n {
                m = Morph::new(&blob, &st, &o);
            }
            let per = t.elapsed().as_secs_f64() / n as f64 * 1e6;
            let mut out = PathData::default();
            let k = 20_000;
            let t = std::time::Instant::now();
            for i in 0..k {
                m.at_into(i as f64 / k as f64, &mut out);
            }
            let frame = t.elapsed().as_secs_f64() / k as f64 * 1e6;
            println!("{name}: {} anchors, correspondence {per:.1} µs, in-between {frame:.2} µs", m.anchor_count());
        }
    }
}
