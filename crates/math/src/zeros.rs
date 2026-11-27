//! Zeros and poles of f in a window, by the argument principle.
//!
//! The window is cut into square-ish cells. Around each cell the phase of f is followed (every step of it short
//! enough that the change of phase is unambiguous, halving steps where it turns fast): the total turn divided by 2π
//! is the number of zeros minus the number of poles inside, counted with order. A cell with a non-zero count holds a
//! zero (count > 0) or a pole (count < 0); Newton's method on f (or on 1/f for a pole), with the multiplicity as
//! step factor, finds it to about 1e−10 of the window. Where the phase cannot be followed (a branch cut or an
//! essential singularity crossing the cell's edge, or f not finite on it) the cell is skipped.

use crate::complex::{C, c};

/// A zero (order > 0) or a pole (order < 0) of f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub at: C,
    pub order: i32,
}

/// The most cells across the window.
pub const MAX_CELLS: usize = 256;
/// Sub-steps per cell edge before any halving.
const STEPS: usize = 4;
/// Halvings of one sub-step at most.
const DEPTH: u32 = 7;

/// Change of phase from `a` to `b` in (−π, π].
fn turn(a: C, b: C) -> f64 {
    (b / a).arg()
}

/// The change of phase of f along the straight edge from `p` to `q` (`fp`, `fq` its values there), or None where
/// it can't be followed.
fn edge(f: &dyn Fn(C) -> C, p: C, q: C, fp: C, fq: C) -> Option<f64> {
    let mut total = 0.0;
    let mut prev = (p, fp);
    for k in 1..=STEPS {
        let s = k as f64 / STEPS as f64;
        let z = p + (q - p) * s;
        let fz = if k == STEPS { fq } else { f(z) };
        total += part(f, prev.0, z, prev.1, fz, 0)?;
        prev = (z, fz);
    }
    Some(total)
}

fn part(f: &dyn Fn(C) -> C, a: C, b: C, fa: C, fb: C, depth: u32) -> Option<f64> {
    if !(fa.is_finite() && fb.is_finite()) || fa == C::ZERO || fb == C::ZERO {
        return None;
    }
    let d = turn(fa, fb);
    let m = (a + b) * 0.5;
    let fm = f(m);
    if !fm.is_finite() || fm == C::ZERO {
        return None;
    }
    // small, and the middle agrees (a turn of nearly 2π would look small from the ends alone)
    let (d1, d2) = (turn(fa, fm), turn(fm, fb));
    let small = std::f64::consts::FRAC_PI_4;
    if d.abs() <= small && d1.abs() <= small && d2.abs() <= small && (d1 + d2 - d).abs() < 1e-9 {
        return Some(d);
    }
    if depth >= DEPTH {
        // still turning fast: a jump (cut) if over 2π/3, else trust it
        return (d.abs() < 2.0 * std::f64::consts::FRAC_PI_3).then_some(d);
    }
    Some(part(f, a, m, fa, fm, depth + 1)? + part(f, m, b, fm, fb, depth + 1)?)
}

/// Newton's method on g from `z0` with step factor `m` (the multiplicity), staying within `reach` of `z0`.
fn newton(g: &dyn Fn(C) -> C, z0: C, m: f64, reach: f64, h: f64) -> Option<C> {
    let mut z = z0;
    for _ in 0..60 {
        let gz = g(z);
        if !gz.is_finite() {
            return None;
        }
        if gz == C::ZERO {
            return Some(z);
        }
        let d = (g(z + c(h, 0.0)) - g(z - c(h, 0.0))) * (0.5 / h);
        if !d.is_finite() || d == C::ZERO {
            return None;
        }
        let step = gz / d * m;
        z = z - step;
        if (z - z0).abs() > reach || !z.is_finite() {
            return None;
        }
        if step.abs() < 1e-13 * reach.max(1e-300) {
            return Some(z);
        }
    }
    Some(z)
}

/// The zeros and poles of `f` in the window `[x0, y0, x1, y1]` (data units, y up), with `cells` cells across the
/// longer side (capped at [`MAX_CELLS`]). Sorted: zeros first, then poles, each left to right.
pub fn zeros_poles(f: &dyn Fn(C) -> C, window: [f64; 4], cells: usize) -> Vec<Root> {
    let [x0, y0, x1, y1] = window;
    let (w, h) = (x1 - x0, y1 - y0);
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return vec![];
    }
    let n = cells.clamp(2, MAX_CELLS) as f64;
    let cell = w.max(h) / n;
    // the grid shifted by an odd fraction of a cell and one cell wider all round, so a root on the window's
    // symmetry lines (the real axis, say) sits inside a cell rather than on its edge
    let (ox, oy) = (x0 - cell * (1.0 - 0.3711), y0 - cell * (1.0 - 0.4533));
    let cols = ((w / cell).ceil() as usize + 2).min(MAX_CELLS + 2);
    let rows = ((h / cell).ceil() as usize + 2).min(MAX_CELLS + 2);
    let node = |r: usize, k: usize| c(ox + k as f64 * cell, oy + r as f64 * cell);
    let vals: Vec<C> = (0..=rows).flat_map(|r| (0..=cols).map(move |k| (r, k))).map(|(r, k)| f(node(r, k))).collect();
    let val = |r: usize, k: usize| vals.get(r * (cols + 1) + k).copied().unwrap_or(c(f64::NAN, 0.0));
    // phase change along horizontal edges (left to right) and vertical edges (upwards)
    let hor: Vec<Option<f64>> =
        (0..=rows).flat_map(|r| (0..cols).map(move |k| (r, k))).map(|(r, k)| edge(f, node(r, k), node(r, k + 1), val(r, k), val(r, k + 1))).collect();
    let ver: Vec<Option<f64>> =
        (0..rows).flat_map(|r| (0..=cols).map(move |k| (r, k))).map(|(r, k)| edge(f, node(r, k), node(r + 1, k), val(r, k), val(r + 1, k))).collect();
    let hget = |r: usize, k: usize| hor.get(r * cols + k).copied().flatten();
    let vget = |r: usize, k: usize| ver.get(r * (cols + 1) + k).copied().flatten();
    let inv = |z: C| C::ONE / f(z);
    let mut out: Vec<Root> = vec![];
    for r in 0..rows {
        for k in 0..cols {
            let (Some(b), Some(rt), Some(t), Some(l)) = (hget(r, k), vget(r, k + 1), hget(r + 1, k), vget(r, k)) else { continue };
            let wind = (b + rt - t - l) / std::f64::consts::TAU;
            let order = wind.round();
            if order == 0.0 || (wind - order).abs() > 0.2 || order.abs() > 64.0 {
                continue;
            }
            let centre = node(r, k) + c(cell * 0.5, cell * 0.5);
            let g: &dyn Fn(C) -> C = if order > 0.0 { f } else { &inv };
            let at = newton(g, centre, order.abs(), 1.5 * cell, 1e-7 * cell.max(1e-300)).unwrap_or(centre);
            if !(at.re >= x0 && at.re <= x1 && at.im >= y0 && at.im <= y1) {
                continue;
            }
            if out.iter().any(|q| (q.at - at).abs() < 0.5 * cell && q.order.signum() == order.signum() as i32) {
                continue;
            }
            out.push(Root { at, order: order as i32 });
        }
    }
    out.sort_by(|a, b| (b.order > 0).cmp(&(a.order > 0)).then(a.at.re.total_cmp(&b.at.re)).then(a.at.im.total_cmp(&b.at.im)));
    out
}
