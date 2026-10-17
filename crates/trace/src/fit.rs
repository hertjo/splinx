//! Boundary loop → smooth Bézier contour.
//!
//! 1. **Staircase removal.** A pixel boundary is a sequence of axis-aligned runs. Every run is
//!    replaced by its midpoint, which lies on the edge the pixels approximate (for a digital
//!    straight line the run midpoints are exactly collinear). A run end is kept as a vertex only
//!    where the boundary really turns: between two runs of at least 2 px (rectangle and L corners)
//!    or at the ends of a thin line (two same-direction turns around a short run).
//! 2. **Corners.** The turning angle at each point is measured between chords reaching a few
//!    pixels back and forward (robust to the remaining half-pixel jitter); local maxima above the
//!    `corners` threshold split the contour into sections.
//! 3. **Curves.** Each section is fitted with cubic Béziers by least squares with fixed end
//!    tangents, Newton–Raphson reparameterisation and recursive splitting at the worst point until
//!    the error is within tolerance (P. J. Schneider, "An Algorithm for Automatically Fitting
//!    Digitized Curves", Graphics Gems, 1990). Joins inside a section share a tangent (smooth).
//! 4. **Splicing.** Neighbouring curves of a section are merged back when one curve still fits
//!    their points within tolerance.

use splinx_geom::{Anchor, AnchorKind, CubicBez, ParamCurve, Point, SubPath, Vec2};

use crate::contour::Loop;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FitOptions {
    /// Maximum distance (px) of the curves from the smoothed boundary.
    pub tol: f64,
    /// Turning angle (degrees) at which a point becomes a corner.
    pub corner_angle: f64,
    pub snap_lines: bool,
    /// Smoothing passes over the de-staired boundary (removes pixel-scale wiggles).
    pub smooth: usize,
}

/// Arc length (px) of the chords used to measure turning angles and tangents.
const WINDOW: f64 = 2.5;
/// Spacing (px) of the samples the curves are fitted to.
const SAMPLE: f64 = 1.5;

pub(crate) fn seg_dist(p: Point, a: Point, b: Point) -> f64 {
    let ab = b - a;
    let l2 = ab.hypot2();
    if l2 < 1e-18 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The boundary with the pixel staircase removed (see the module docs). `v` are the vertices of a
/// closed loop or of an open chain (whose ends are kept). Each point comes with whether it is a
/// kept pixel corner (chain ends count as corners).
pub(crate) fn destair(v: &[(i32, i32)], closed: bool) -> Vec<(Point, bool)> {
    let n0 = v.len();
    let pt = |(x, y): (i32, i32)| Point::new(x as f64, y as f64);
    // Drop collinear vertices (and repeats) so every vertex is a turn.
    let mut t: Vec<(i32, i32)> = Vec::with_capacity(n0);
    for i in 0..n0 {
        if !closed && (i == 0 || i + 1 == n0) {
            t.push(v[i]);
            continue;
        }
        let (a, b, c) = (v[(i + n0 - 1) % n0], v[i], v[(i + 1) % n0]);
        let (d1, d2) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
        let cross = d1.0 as i64 * d2.1 as i64 - d1.1 as i64 * d2.0 as i64;
        if cross != 0 {
            t.push(b);
        }
    }
    let n = t.len();
    if (closed && n < 4) || (!closed && n <= 2) {
        return t.iter().map(|&p| (pt(p), true)).collect();
    }
    let runs = if closed { n } else { n - 1 };
    // Run i goes from t[i] to t[i+1].
    let len = |i: usize| {
        let (a, b) = (t[i % n], t[(i + 1) % n]);
        (b.0 - a.0).abs() + (b.1 - a.1).abs()
    };
    let dir = |i: usize| {
        let (a, b) = (t[i % n], t[(i + 1) % n]);
        ((b.0 - a.0).signum(), (b.1 - a.1).signum())
    };
    // Turn at vertex i (from run i-1 to run i); none at the ends of an open chain.
    let turn = |i: isize| -> Option<i32> {
        let i = if closed { i.rem_euclid(n as isize) as usize } else { usize::try_from(i).ok()? };
        if !closed && (i == 0 || i >= n - 1) {
            return None;
        }
        let (a, b) = (dir((i + n - 1) % n), dir(i % n));
        Some((a.0 * b.1 - a.1 * b.0).signum())
    };
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..runs {
        let interior = closed || i > 0;
        if interior {
            let (lin, lout) = (len((i + n - 1) % n), len(i));
            let ti = turn(i as isize);
            let keep = (lin >= 2 && lout >= 2)
                || (ti == turn(i as isize + 1) && lin >= 2 && lout <= 2)
                || (ti == turn(i as isize - 1) && lout >= 2 && lin <= 2);
            if keep {
                out.push((pt(t[i]), true));
            }
        } else {
            out.push((pt(t[0]), true));
        }
        let (a, b) = (t[i], t[(i + 1) % n]);
        out.push((Point::new((a.0 + b.0) as f64 / 2.0, (a.1 + b.1) as f64 / 2.0), false));
    }
    if !closed {
        out.push((pt(t[n - 1]), true));
    }
    out
}

/// Insert points so no two consecutive points of the polygon are more than `step` apart
/// (inserted points are not pixel corners).
fn resample(poly: &[(Point, bool)], step: f64, closed: bool) -> (Vec<Point>, Vec<bool>) {
    let n = poly.len();
    let (mut out, mut flags) = (Vec::with_capacity(n * 2), Vec::with_capacity(n * 2));
    for i in 0..n {
        let ((a, fa), (b, _)) = (poly[i], poly[(i + 1) % n]);
        out.push(a);
        flags.push(fa);
        if !closed && i + 1 == n {
            break;
        }
        let d = a.distance(b);
        if d.is_finite() && d > step {
            let k = (d / step).ceil().min(10_000.0) as usize;
            for j in 1..k {
                out.push(a.lerp(b, j as f64 / k as f64));
                flags.push(false);
            }
        }
    }
    (out, flags)
}

/// Index of the point at least `dist` away along the polyline from `i` (backward or forward),
/// giving up after half a closed loop or at the end of an open one.
fn reach(pts: &[Point], i: usize, dist: f64, forward: bool, closed: bool) -> usize {
    let n = pts.len();
    let mut j = i;
    let mut acc = 0.0;
    for _ in 0..if closed { n / 2 } else { n } {
        if !closed && ((forward && j + 1 >= n) || (!forward && j == 0)) {
            break;
        }
        let k = if forward { (j + 1) % n } else { (j + n - 1) % n };
        acc += pts[j].distance(pts[k]);
        j = k;
        if acc >= dist {
            break;
        }
    }
    j
}

/// Turning angle (degrees) at every point of the polyline, measured between chords reaching
/// `WINDOW` back and forward. Anti-aliasing rounds a sharp corner over a pixel or so, which makes
/// short chords underestimate it; where chords twice as long see almost the same turn (the turn is
/// concentrated in one spot, as at a corner, rather than spread along a curve, where it would
/// double) the longer measure is used.
fn turn_angles(pts: &[Point], closed: bool) -> Vec<f64> {
    let angle = |i: usize, w: f64| {
        let (a, b) = (pts[reach(pts, i, w, false, closed)], pts[reach(pts, i, w, true, closed)]);
        let (u, v) = (pts[i] - a, b - pts[i]);
        if u.hypot2() < 1e-12 || v.hypot2() < 1e-12 {
            return 0.0;
        }
        u.cross(v).atan2(u.dot(v)).abs().to_degrees()
    };
    (0..pts.len())
        .map(|i| {
            let (near, far) = (angle(i, WINDOW), angle(i, 2.0 * WINDOW));
            if far > near && far <= 1.4 * near { far } else { near }
        })
        .collect()
}

/// Corner indices (ascending). Pixel corners kept by [`destair`] whose turning angle reaches
/// `threshold` are corners; elsewhere the sharpest points at or above it are, at least
/// `WINDOW` apart. The ends of an open polyline are not returned (they always split it) and no
/// corner is placed within `WINDOW` of them.
fn corners(pts: &[Point], pixel_corner: &[bool], threshold: f64, closed: bool) -> Vec<usize> {
    let n = pts.len();
    let ang = turn_angles(pts, closed);
    let mut blocked = vec![false; n];
    let mut out: Vec<usize> = Vec::new();
    let block = |i: usize, blocked: &mut [bool]| {
        let (lo, hi) = (reach(pts, i, WINDOW, false, closed), reach(pts, i, WINDOW, true, closed));
        let mut j = lo;
        loop {
            blocked[j] = true;
            if j == hi {
                break;
            }
            j = (j + 1) % n;
        }
    };
    if !closed && n > 0 {
        block(0, &mut blocked);
        block(n - 1, &mut blocked);
    }
    for (i, &a) in ang.iter().enumerate() {
        if pixel_corner.get(i).copied().unwrap_or(false) && a >= threshold && !blocked[i] {
            out.push(i);
        }
    }
    for &i in &out {
        block(i, &mut blocked);
    }
    let mut cand: Vec<usize> = (0..n).filter(|&i| ang[i] >= threshold && !blocked[i]).collect();
    cand.sort_by(|&a, &b| ang[b].total_cmp(&ang[a]).then(a.cmp(&b)));
    for i in cand {
        if !blocked[i] {
            out.push(i);
            block(i, &mut blocked);
        }
    }
    out.sort_unstable();
    out
}

fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.hypot();
    (l > 1e-12 && l.is_finite()).then(|| v / l)
}

/// One cubic with chosen end tangents fitted to `d` at parameters `u` (least squares on the
/// handle lengths).
fn generate(d: &[Point], u: &[f64], t1: Vec2, t2: Vec2) -> CubicBez {
    let (p0, p3) = (d[0], d[d.len() - 1]);
    let mut c = [[0.0f64; 2]; 2];
    let mut x = [0.0f64; 2];
    for (&p, &t) in d.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * t * s * s, 3.0 * t * t * s, t * t * t);
        let (a1, a2) = (t1 * b1, t2 * b2);
        c[0][0] += a1.dot(a1);
        c[0][1] += a1.dot(a2);
        c[1][1] += a2.dot(a2);
        let tmp = p.to_vec2() - (p0.to_vec2() * (b0 + b1) + p3.to_vec2() * (b2 + b3));
        x[0] += a1.dot(tmp);
        x[1] += a2.dot(tmp);
    }
    c[1][0] = c[0][1];
    let det = c[0][0] * c[1][1] - c[1][0] * c[0][1];
    let seg = p0.distance(p3);
    let (mut al, mut ar) =
        if det.abs() > 1e-12 { ((x[0] * c[1][1] - c[0][1] * x[1]) / det, (c[0][0] * x[1] - c[1][0] * x[0]) / det) } else { (seg / 3.0, seg / 3.0) };
    let eps = 1e-6 * seg;
    if !al.is_finite() || !ar.is_finite() || al < eps || ar < eps {
        al = seg / 3.0;
        ar = seg / 3.0;
    }
    // Long handles make loops; the points never need handles longer than the chord.
    al = al.min(seg);
    ar = ar.min(seg);
    CubicBez::new(p0, p0 + t1 * al, p3 + t2 * ar, p3)
}

/// Worst distance and its index.
fn max_error(d: &[Point], u: &[f64], c: &CubicBez) -> (f64, usize) {
    let mut best = (0.0, d.len() / 2);
    for (i, (&p, &t)) in d.iter().zip(u).enumerate() {
        let e = c.eval(t).distance(p);
        if e > best.0 {
            best = (e, i);
        }
    }
    best
}

/// Newton–Raphson step towards each point's closest parameter.
fn reparameterize(d: &[Point], u: &mut [f64], c: &CubicBez) {
    let q1 = [(c.p1 - c.p0) * 3.0, (c.p2 - c.p1) * 3.0, (c.p3 - c.p2) * 3.0];
    let q2 = [(q1[1] - q1[0]) * 2.0, (q1[2] - q1[1]) * 2.0];
    for (p, t) in d.iter().zip(u.iter_mut()) {
        let s = 1.0 - *t;
        let q = c.eval(*t).to_vec2();
        let d1 = q1[0] * (s * s) + q1[1] * (2.0 * s * *t) + q1[2] * (*t * *t);
        let d2 = q2[0] * s + q2[1] * *t;
        let f = q - p.to_vec2();
        let num = f.dot(d1);
        let den = d1.dot(d1) + f.dot(d2);
        if den.abs() > 1e-12 {
            let nt = *t - num / den;
            if nt.is_finite() {
                *t = nt.clamp(0.0, 1.0);
            }
        }
    }
}

fn chord_params(d: &[Point]) -> Vec<f64> {
    let mut u = Vec::with_capacity(d.len());
    let mut acc = 0.0;
    u.push(0.0);
    for w in d.windows(2) {
        acc += w[0].distance(w[1]);
        u.push(acc);
    }
    if acc > 0.0 {
        for t in &mut u {
            *t /= acc;
        }
    }
    u
}

/// Fit one cubic to all of `d` (end tangents fixed); returns it and its error.
fn fit_one(d: &[Point], t1: Vec2, t2: Vec2, tol: f64) -> (CubicBez, f64, usize) {
    let mut u = chord_params(d);
    let mut c = generate(d, &u, t1, t2);
    let (mut err, mut split) = max_error(d, &u, &c);
    if err > tol && err < (tol * 6.0).max(4.0) {
        for _ in 0..6 {
            reparameterize(d, &mut u, &c);
            let c2 = generate(d, &u, t1, t2);
            let (e2, s2) = max_error(d, &u, &c2);
            if e2 < err {
                (c, err, split) = (c2, e2, s2);
            }
            if err <= tol {
                break;
            }
        }
    }
    (c, err, split)
}

/// Taubin smoothing (alternating shrink and inflate steps, so shapes don't shrink) of the
/// polyline, keeping the corner points (and the ends of an open polyline) fixed.
fn smooth(pts: &[Point], corners: &[usize], passes: usize, closed: bool) -> Vec<Point> {
    let n = pts.len();
    if n < 5 || passes == 0 {
        return pts.to_vec();
    }
    let mut fixed = vec![false; n];
    if !closed {
        fixed[0] = true;
        fixed[n - 1] = true;
    }
    for &c in corners {
        if let Some(f) = fixed.get_mut(c) {
            *f = true;
        }
    }
    let mut cur = pts.to_vec();
    let mut next = cur.clone();
    for k in 0..passes * 2 {
        let f = if k % 2 == 0 { 0.5 } else { -0.53 };
        for i in 0..n {
            if fixed[i] {
                next[i] = cur[i];
                continue;
            }
            let (a, b) = (cur[(i + n - 1) % n], cur[(i + 1) % n]);
            let mid = a.midpoint(b);
            next[i] = cur[i] + (mid - cur[i]) * f;
        }
        std::mem::swap(&mut cur, &mut next);
    }
    cur
}

/// Unit tangent at `d[i]` from the points about `WINDOW` before and after it (within `d`).
fn center_tangent(d: &[Point], i: usize) -> Option<Vec2> {
    let mut a = i;
    while a > 0 && d[a].distance(d[i]) < WINDOW {
        a -= 1;
    }
    let mut b = i;
    while b + 1 < d.len() && d[b].distance(d[i]) < WINDOW {
        b += 1;
    }
    unit(d[b] - d[a])
}

/// Largest change of direction (degrees) one curve may make between its ends. A single cubic
/// can follow a half circle within a pixel, but it visibly flattens it; four curves per circle
/// (the usual construction) keep round shapes round.
const MAX_SWEEP: f64 = 120.0;

/// Whether a curve leaving along `t1` and arriving along `-t2` turns by at most [`MAX_SWEEP`].
fn sweep_ok(t1: Vec2, t2: Vec2) -> bool {
    let end = -t2;
    t1.cross(end).atan2(t1.dot(end)).abs().to_degrees() <= MAX_SWEEP
}

/// Schneider fitting of the open polyline `d` with end tangents `t1` (leaving `d[0]`) and `t2`
/// (pointing back from the last point). Returns the curves in order with the index range of the
/// points each one covers.
fn fit_cubics(d: &[Point], t1: Vec2, t2: Vec2, tol: f64) -> Vec<(CubicBez, usize, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![(0usize, d.len().saturating_sub(1), t1, t2)];
    while let Some((a, b, t1, t2)) = stack.pop() {
        if b <= a {
            continue;
        }
        let pts = &d[a..=b];
        if pts.len() == 2 {
            let dist = pts[0].distance(pts[1]) / 3.0;
            out.push((CubicBez::new(pts[0], pts[0] + t1 * dist, pts[1] + t2 * dist, pts[1]), a, b));
            continue;
        }
        let (c, err, split) = fit_one(pts, t1, t2, tol);
        if (err <= tol && sweep_ok(t1, t2)) || pts.len() <= 3 {
            out.push((c, a, b));
            continue;
        }
        // Long runs split away from their ends, so the work stays O(n log n) whatever the input.
        let m = pts.len();
        let margin = if m > 64 { m / 8 } else { 1 };
        let s = a + split.clamp(margin, m - 1 - margin);
        let tc = center_tangent(d, s).unwrap_or_else(|| unit(d[s + 1] - d[s - 1]).unwrap_or(Vec2::new(1.0, 0.0)));
        // Right half first so the left half is popped (and emitted) first.
        stack.push((s, b, tc, t2));
        stack.push((a, s, t1, -tc));
    }
    // Splice: merge neighbours that one curve still fits.
    let mut i = 0;
    while i + 1 < out.len() {
        let (c0, a, _) = out[i];
        let (c1, _, b) = out[i + 1];
        let (Some(t1), Some(t2)) = (unit(c0.p1 - c0.p0), unit(c1.p2 - c1.p3)) else {
            i += 1;
            continue;
        };
        let (c, err, _) = fit_one(&d[a..=b], t1, t2, tol);
        if err <= tol && sweep_ok(t1, t2) {
            out[i] = (c, a, b);
            out.remove(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// A section between corners that stays this close (px) to its chord is a straight line, whatever
/// the fidelity: anti-aliased straight edges wobble by about half a pixel, and a curve following
/// that wobble reads as a bowed edge.
const LINE_TOL: f64 = 0.8;

/// Fit an open section from corner to corner. Straight sections become lines.
fn fit_section(d: &[Point], tol: f64) -> Vec<CubicBez> {
    let (Some(&p0), Some(&p3)) = (d.first(), d.last()) else { return Vec::new() };
    if d.len() <= 2 || d.iter().all(|&p| seg_dist(p, p0, p3) <= LINE_TOL.max(tol * 0.75)) {
        return vec![CubicBez::new(p0, p0, p3, p3)];
    }
    let t1 = {
        let mut k = 1;
        while k + 1 < d.len() && d[k].distance(p0) < WINDOW {
            k += 1;
        }
        unit(d[k] - p0)
    };
    let t2 = {
        let mut k = d.len() - 2;
        while k > 0 && d[k].distance(p3) < WINDOW {
            k -= 1;
        }
        unit(d[k] - p3)
    };
    let (Some(t1), Some(t2)) = (t1, t2) else { return vec![CubicBez::new(p0, p0, p3, p3)] };
    fit_cubics(d, t1, t2, tol).into_iter().map(|c| c.0).collect()
}

/// Fit a closed loop (`closed`) or an open chain of pixel-corner vertices with cubic Béziers.
/// Each curve comes with whether it starts at a corner. An open chain runs exactly from its first
/// to its last vertex (both corners), so chains fitted separately join without gaps. A closed
/// loop gives at least two curves (or none when it is degenerate).
pub(crate) fn fit_chain(v: &[(i32, i32)], closed: bool, o: &FitOptions) -> Vec<(CubicBez, bool)> {
    let poly = destair(v, closed);
    if poly.len() < if closed { 3 } else { 2 } {
        return Vec::new();
    }
    let (pts, pixel_corner) = resample(&poly, SAMPLE, closed);
    let n = pts.len();
    let cs = corners(&pts, &pixel_corner, o.corner_angle, closed);
    let pts = smooth(&pts, &cs, o.smooth, closed);
    let mut segs: Vec<(CubicBez, bool)> = Vec::new();
    if !closed {
        let mut breaks = Vec::with_capacity(cs.len() + 2);
        breaks.push(0);
        breaks.extend(cs.iter().copied().filter(|&c| c > 0 && c + 1 < n));
        breaks.push(n - 1);
        // A chain that returns to its start (a loop through one junction) also breaks at its
        // farthest point, so it never collapses into one degenerate curve.
        if breaks.len() == 2 && pts[0].distance(pts[n - 1]) < 1e-9 && n > 2 {
            let far = (1..n - 1).max_by(|&a, &b| pts[a].distance(pts[0]).total_cmp(&pts[b].distance(pts[0]))).unwrap_or(n / 2);
            breaks.insert(1, far);
        }
        for w in breaks.windows(2) {
            let Some(sec) = pts.get(w[0]..=w[1]) else { continue };
            for (i, c) in fit_section(sec, o.tol).into_iter().enumerate() {
                segs.push((c, i == 0));
            }
        }
        return segs;
    }
    if cs.is_empty() {
        // One smooth closed curve, starting where the boundary is straightest.
        let mut ring: Vec<Point> = pts.clone();
        ring.push(pts[0]);
        let (a, b) = (pts[reach(&pts, 0, WINDOW, false, true)], pts[reach(&pts, 0, WINDOW, true, true)]);
        let Some(t) = unit(b - a) else { return Vec::new() };
        for (c, ..) in fit_cubics(&ring, t, -t, o.tol) {
            segs.push((c, false));
        }
    } else {
        for (k, &c0) in cs.iter().enumerate() {
            let c1 = cs[(k + 1) % cs.len()];
            let mut sec = Vec::new();
            let mut j = c0;
            loop {
                sec.push(pts[j]);
                if sec.len() > 1 && j == c1 {
                    break;
                }
                j = (j + 1) % n;
                if sec.len() > n + 1 {
                    break;
                }
            }
            for (i, c) in fit_section(&sec, o.tol).into_iter().enumerate() {
                segs.push((c, i == 0));
            }
        }
    }
    if segs.len() == 1 {
        // A closed path needs two anchors: split the single curve in half.
        let (c, corner) = segs[0];
        let (a, b) = c.subdivide();
        segs = vec![(a, corner), (b, false)];
    }
    segs
}

/// A closed subpath through `segs` (each curve with whether it starts at a corner); optionally
/// with nearly straight curves snapped to lines.
pub(crate) fn subpath_from_curves(segs: &[(CubicBez, bool)], snap_lines: Option<f64>) -> Option<SubPath> {
    if segs.len() < 2 {
        return None;
    }
    let m = segs.len();
    let mut anchors: Vec<Anchor> = segs
        .iter()
        .map(|(c, corner)| Anchor { p: c.p0, h_in: c.p0, h_out: c.p1, kind: if *corner { AnchorKind::Corner } else { AnchorKind::Smooth } })
        .collect();
    for (i, (c, _)) in segs.iter().enumerate() {
        anchors[(i + 1) % m].h_in = c.p2;
    }
    for a in &mut anchors {
        if !a.has_in() || !a.has_out() {
            a.kind = AnchorKind::Corner;
        }
    }
    let mut sp = SubPath::new(anchors, true);
    if let Some(tol) = snap_lines {
        snap_to_lines(&mut sp, tol);
    }
    Some(sp)
}

/// Fit one boundary loop into a closed Bézier subpath (pixel coordinates).
pub(crate) fn fit_loop(l: &Loop, o: &FitOptions) -> Option<SubPath> {
    subpath_from_curves(&fit_chain(&l.pts, true, o), o.snap_lines.then_some((o.tol * 2.0).max(1.5)))
}

/// Retract the handles of curves that stay within `tol` of their chord.
fn snap_to_lines(sp: &mut SubPath, tol: f64) {
    let n = sp.anchors.len();
    for i in 0..sp.segment_count() {
        let j = (i + 1) % n;
        let (a, b) = (sp.anchors[i], sp.anchors[j]);
        if !a.has_out() && !b.has_in() {
            continue;
        }
        let c = CubicBez::new(a.p, a.h_out, b.h_in, b.p);
        if (1..8).all(|k| seg_dist(c.eval(k as f64 / 8.0), a.p, b.p) <= tol) {
            sp.anchors[i].h_out = a.p;
            sp.anchors[j].h_in = b.p;
        }
    }
    for a in &mut sp.anchors {
        if !a.has_in() || !a.has_out() {
            a.kind = AnchorKind::Corner;
        }
    }
}

/// Fit an open polyline with the curve fitter (exposed for tests).
#[cfg(test)]
pub(crate) fn fit_polyline(d: &[Point], tol: f64) -> Vec<CubicBez> {
    fit_section(d, tol)
}
