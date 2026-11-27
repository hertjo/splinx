//! Phase portraits of plane systems x' = u(x, y), y' = v(x, y): fixed points found by Newton's method and classified
//! by the Jacobian there, nullclines (u = 0 and v = 0) by marching squares, and the separatrices of saddles.
//!
//! Near a fixed point the flow follows its linearisation, so the trace τ and determinant Δ of the Jacobian J
//! classify it: Δ < 0 a saddle; Δ > 0 and τ² > 4Δ a node, τ² < 4Δ a spiral (τ = 0: a centre), τ² = 4Δ a star or a
//! degenerate node; stable when τ < 0. Ported from `splinx.math.phase`, with the same tolerances.

use crate::contour::contours;
use crate::linalg::{Eigen, Mat, eigen};
use crate::ode::rk4_step;

/// The kind of a fixed point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Saddle,
    Node,
    Spiral,
    Centre,
    /// A node with equal eigenvalues and every direction an eigendirection.
    Star,
    /// Equal eigenvalues, one eigendirection.
    DegenerateNode,
    /// det J = 0: not isolated, or not decided by the linearisation.
    NonIsolated,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Saddle => "saddle",
            Kind::Node => "node",
            Kind::Spiral => "spiral",
            Kind::Centre => "centre",
            Kind::Star => "star",
            Kind::DegenerateNode => "degenerate node",
            Kind::NonIsolated => "non-isolated",
        }
    }
}

/// A fixed point and its linearisation.
#[derive(Clone, Debug)]
pub struct FixedPoint {
    pub at: [f64; 2],
    /// [[∂u/∂x, ∂u/∂y], [∂v/∂x, ∂v/∂y]].
    pub jacobian: [[f64; 2]; 2],
    pub trace: f64,
    pub det: f64,
    pub kind: Kind,
    /// Some(true) every eigenvalue's real part negative, Some(false) some positive, None a centre or not isolated.
    pub stable: Option<bool>,
    pub eigen: Eigen,
}

impl FixedPoint {
    /// "stable spiral", "saddle", "unstable node"…
    pub fn name(&self) -> String {
        match (self.kind, self.stable) {
            (Kind::Saddle | Kind::Centre | Kind::NonIsolated, _) | (_, None) => self.kind.name().to_string(),
            (k, Some(true)) => format!("stable {}", k.name()),
            (k, Some(false)) => format!("unstable {}", k.name()),
        }
    }

    /// The Jacobian as a matrix.
    pub fn matrix(&self) -> Mat {
        let j = self.jacobian;
        Mat::new2(j[0][0], j[0][1], j[1][0], j[1][1])
    }
}

/// The kind of a fixed point with Jacobian `j`, and whether it is stable (`tol` relative to the size of J).
pub fn classify(j: [[f64; 2]; 2], tol: f64) -> (Kind, Option<bool>) {
    let s = j.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
    let tr = j[0][0] + j[1][1];
    let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
    let disc = tr * tr - 4.0 * det;
    if det.abs() <= tol * s * s {
        return (Kind::NonIsolated, None);
    }
    if det < 0.0 {
        return (Kind::Saddle, Some(false));
    }
    let stable = if tr.abs() <= tol * s { None } else { Some(tr < 0.0) };
    if disc.abs() <= tol * s * s * 4.0 {
        let off = j[0][1].abs() + j[1][0].abs() + (j[0][0] - j[1][1]).abs();
        return (if off <= tol * s * 4.0 { Kind::Star } else { Kind::DegenerateNode }, stable);
    }
    if disc > 0.0 {
        return (Kind::Node, stable);
    }
    match stable {
        None => (Kind::Centre, None),
        s => (Kind::Spiral, s),
    }
}

/// The Jacobian of `f` at (x, y) by central differences (step `1e-6` times the point's size).
pub fn jacobian(f: &mut impl FnMut([f64; 2]) -> [f64; 2], x: f64, y: f64) -> [[f64; 2]; 2] {
    let (hx, hy) = (1e-6 * x.abs().max(1.0), 1e-6 * y.abs().max(1.0));
    let (a, b) = (f([x + hx, y]), f([x - hx, y]));
    let (c, d) = (f([x, y + hy]), f([x, y - hy]));
    [[(a[0] - b[0]) / (2.0 * hx), (c[0] - d[0]) / (2.0 * hy)], [(a[1] - b[1]) / (2.0 * hx), (c[1] - d[1]) / (2.0 * hy)]]
}

/// The fixed points of `f` in `window` = [x0, y0, x1, y1]: Newton's method from an `n` × `n` grid of seeds (steps
/// never longer than a tenth of the window, so a seed does not leap into another basin), points where |f| is tiny
/// kept once each, ordered by x then y, and classified.
pub fn fixed_points(f: &mut impl FnMut([f64; 2]) -> [f64; 2], window: [f64; 4], n: usize) -> Vec<FixedPoint> {
    let [x0, y0, x1, y1] = window;
    let size = (x1 - x0).max(y1 - y0);
    if !(size > 0.0 && size.is_finite()) {
        return vec![];
    }
    let n = n.clamp(2, 64);
    let tol = 1e-10;
    let mut found: Vec<([f64; 2], f64)> = vec![];
    for j in 0..n {
        for i in 0..n {
            let mut p = [x0 + (x1 - x0) * i as f64 / (n - 1) as f64, y0 + (y1 - y0) * j as f64 / (n - 1) as f64];
            for _ in 0..60 {
                let v = f(p);
                let jac = jacobian(f, p[0], p[1]);
                let det = jac[0][0] * jac[1][1] - jac[0][1] * jac[1][0];
                let dx = (jac[1][1] * v[0] - jac[0][1] * v[1]) / det;
                let dy = (-jac[1][0] * v[0] + jac[0][0] * v[1]) / det;
                if !(dx.is_finite() && dy.is_finite()) {
                    break;
                }
                let norm = dx.hypot(dy);
                let k = if norm > 0.1 * size { 0.1 * size / norm } else { 1.0 };
                p = [p[0] - dx * k, p[1] - dy * k];
                if norm < tol * size {
                    break;
                }
            }
            let v = f(p);
            let res = v[0].hypot(v[1]);
            let pad = 1e-9 * size;
            if res.is_finite() && res < tol * size.max(1.0) * 1e3 && p[0] >= x0 - pad && p[0] <= x1 + pad && p[1] >= y0 - pad && p[1] <= y1 + pad {
                found.push((p, res));
            }
        }
    }
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut kept: Vec<[f64; 2]> = vec![];
    for (p, _) in found {
        if kept.iter().all(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-6 * size) {
            kept.push(p);
        }
    }
    let key = |p: &[f64; 2]| ((p[0] / size * 1e7).round(), (p[1] / size * 1e7).round());
    kept.sort_by(|a, b| key(a).0.total_cmp(&key(b).0).then(key(a).1.total_cmp(&key(b).1)));
    kept.into_iter()
        .map(|p| {
            let jac = jacobian(f, p[0], p[1]);
            let (kind, stable) = classify(jac, 1e-9);
            let m = Mat::new2(jac[0][0], jac[0][1], jac[1][0], jac[1][1]);
            FixedPoint { at: p, jacobian: jac, trace: m.trace(), det: m.det(), kind, stable, eigen: eigen(&m) }
        })
        .collect()
}

/// The nullclines of `f` in `window`: polylines where u = 0, and where v = 0, by marching squares on an `n` × `n`
/// grid. A crossing through a pole (a sign change by way of infinity, as tan) is left out.
pub fn nullclines(f: &mut impl FnMut([f64; 2]) -> [f64; 2], window: [f64; 4], n: usize) -> [Vec<Vec<[f64; 2]>>; 2] {
    let n = n.clamp(8, 1000);
    let [x0, y0, x1, y1] = window;
    let mut u = Vec::with_capacity(n * n);
    let mut v = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let q = f([x0 + (x1 - x0) * i as f64 / (n - 1) as f64, y0 + (y1 - y0) * j as f64 / (n - 1) as f64]);
            u.push(q[0]);
            v.push(q[1]);
        }
    }
    let mut out = [vec![], vec![]];
    for (k, vals) in [u, v].iter().enumerate() {
        let mut finite: Vec<f64> = vals.iter().filter(|x| x.is_finite()).map(|x| x.abs()).collect();
        let big = if finite.is_empty() {
            1.0
        } else {
            let at = ((finite.len() - 1) as f64 * 0.99) as usize;
            let (_, b, _) = finite.select_nth_unstable_by(at, f64::total_cmp);
            *b
        };
        for line in contours(vals, n, n, window, 0.0) {
            if line.len() < 2 {
                continue;
            }
            let mid = line[line.len() / 2];
            let val = f(mid)[k];
            if val.is_finite() && val.abs() <= big.max(1e-12) * 0.5 {
                out[k].push(line);
            }
        }
    }
    out
}

/// The separatrices of saddle `fp`: [stable, stable, unstable, unstable] branches, each starting `eps` (times the
/// window's size) off the point along an eigenvector and followed by RK4 steps of `h` for at most `t` time units
/// (backwards along the stable eigenvector), stopped just outside `window`. Not a saddle: none.
pub fn separatrices(f: &mut impl FnMut([f64; 2]) -> [f64; 2], fp: &FixedPoint, window: [f64; 4], t: f64, h: f64) -> Vec<Vec<[f64; 2]>> {
    if fp.kind != Kind::Saddle || fp.eigen.lines.len() < 2 {
        return vec![];
    }
    let [x0, y0, x1, y1] = window;
    let size = (x1 - x0).max(y1 - y0);
    let h = if h > 0.0 && h.is_finite() { h } else { 0.01 };
    let steps = ((t.abs() / h).ceil() as usize).clamp(2, 200_000);
    let pad = 0.02 * size;
    let mut out = vec![];
    // the stable eigenvalue is negative (lines: λ descending, so the last), the unstable one positive
    let stable = fp.eigen.lines.iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|l| l.1);
    let unstable = fp.eigen.lines.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|l| l.1);
    for (dir, sign) in [(stable, -1.0), (unstable, 1.0)] {
        let Some(e) = dir else { continue };
        let n = e[0].hypot(e[1]);
        if n <= 0.0 {
            continue;
        }
        for s in [1.0, -1.0] {
            let mut p = [fp.at[0] + s * 1e-4 * size * e[0] / n, fp.at[1] + s * 1e-4 * size * e[1] / n, 0.0];
            let mut path = vec![fp.at, [p[0], p[1]]];
            let mut g = |q: [f64; 3], _t: f64| {
                let v = f([q[0], q[1]]);
                [sign * v[0], sign * v[1], 0.0]
            };
            for k in 0..steps {
                p = rk4_step(&mut g, p, k as f64 * h, h);
                if !(p[0].is_finite() && p[1].is_finite()) {
                    break;
                }
                path.push([p[0], p[1]]);
                if p[0] < x0 - pad || p[0] > x1 + pad || p[1] < y0 - pad || p[1] > y1 + pad {
                    break;
                }
            }
            out.push(path);
        }
    }
    out
}
