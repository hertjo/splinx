//! Integrating dx/dt = f(x, t): fourth-order Runge–Kutta with a fixed step (what the live effects use, so every frame
//! of an export is the same on every machine) and adaptive Dormand–Prince 5(4) for queries that want an error bound.
//! Also the distance between two trajectories that start close together, and the largest Lyapunov exponent.
//!
//! Points are `[f64; 3]`; a plane field leaves the third coordinate at 0. The arithmetic is plain f64 in a fixed
//! order (Rust does not fuse multiply–adds unless asked), so a field built only from + − × ÷ (Lorenz, Rössler) gives
//! the same bits everywhere; library functions (`sin`, `exp`) may round differently on another system.

/// The most steps one call takes.
pub const MAX_STEPS: usize = 2_000_000;

/// One RK4 step of size `h` from `x` at time `t`.
#[inline]
pub fn rk4_step(f: &mut impl FnMut([f64; 3], f64) -> [f64; 3], x: [f64; 3], t: f64, h: f64) -> [f64; 3] {
    let add = |a: [f64; 3], k: [f64; 3], s: f64| [a[0] + s * k[0], a[1] + s * k[1], a[2] + s * k[2]];
    let k1 = f(x, t);
    let k2 = f(add(x, k1, h * 0.5), t + h * 0.5);
    let k3 = f(add(x, k2, h * 0.5), t + h * 0.5);
    let k4 = f(add(x, k3, h), t + h);
    let s = h / 6.0;
    [
        x[0] + s * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]),
        x[1] + s * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]),
        x[2] + s * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]),
    ]
}

fn finite(x: [f64; 3]) -> bool {
    x.iter().all(|v| v.is_finite())
}

/// A trajectory: times and points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trajectory {
    pub t: Vec<f64>,
    pub x: Vec<[f64; 3]>,
    /// Steps tried and rejected (adaptive only).
    pub rejected: usize,
}

/// `steps` RK4 steps of size `h` from `x0` at `t0` (the start included; stops early at a value that is not finite).
pub fn rk4(f: &mut impl FnMut([f64; 3], f64) -> [f64; 3], x0: [f64; 3], t0: f64, h: f64, steps: usize) -> Trajectory {
    let steps = steps.min(MAX_STEPS);
    let mut out = Trajectory { t: Vec::with_capacity(steps + 1), x: Vec::with_capacity(steps + 1), rejected: 0 };
    let mut x = x0;
    out.t.push(t0);
    out.x.push(x);
    for k in 0..steps {
        let t = t0 + k as f64 * h;
        x = rk4_step(f, x, t, h);
        if !finite(x) {
            break;
        }
        out.t.push(t0 + (k + 1) as f64 * h);
        out.x.push(x);
    }
    out
}

// Dormand–Prince 5(4) coefficients.
const A21: f64 = 1.0 / 5.0;
const A31: f64 = 3.0 / 40.0;
const A32: f64 = 9.0 / 40.0;
const A41: f64 = 44.0 / 45.0;
const A42: f64 = -56.0 / 15.0;
const A43: f64 = 32.0 / 9.0;
const A51: f64 = 19372.0 / 6561.0;
const A52: f64 = -25360.0 / 2187.0;
const A53: f64 = 64448.0 / 6561.0;
const A54: f64 = -212.0 / 729.0;
const A61: f64 = 9017.0 / 3168.0;
const A62: f64 = -355.0 / 33.0;
const A63: f64 = 46732.0 / 5247.0;
const A64: f64 = 49.0 / 176.0;
const A65: f64 = -5103.0 / 18656.0;
const B1: f64 = 35.0 / 384.0;
const B3: f64 = 500.0 / 1113.0;
const B4: f64 = 125.0 / 192.0;
const B5: f64 = -2187.0 / 6784.0;
const B6: f64 = 11.0 / 84.0;
// fifth minus fourth order weights: the error estimate
const E1: f64 = 71.0 / 57600.0;
const E3: f64 = -71.0 / 16695.0;
const E4: f64 = 71.0 / 1920.0;
const E5: f64 = -17253.0 / 339200.0;
const E6: f64 = 22.0 / 525.0;
const E7: f64 = -1.0 / 40.0;

/// Adaptive Dormand–Prince 5(4) from `x0` at `t0` to `t1` (either direction), each step's local error kept under
/// `tol` (absolute and relative to the point's size). Every accepted point is kept (at most `max_steps`).
pub fn rk45(f: &mut impl FnMut([f64; 3], f64) -> [f64; 3], x0: [f64; 3], t0: f64, t1: f64, tol: f64, max_steps: usize) -> Trajectory {
    let max_steps = max_steps.min(MAX_STEPS);
    let tol = if tol.is_finite() && tol > 0.0 { tol.max(1e-14) } else { 1e-8 };
    let mut out = Trajectory { t: vec![t0], x: vec![x0], rejected: 0 };
    let span = t1 - t0;
    if !(span.is_finite() && finite(x0)) || span == 0.0 {
        return out;
    }
    let dir = span.signum();
    let lin = |a: [f64; 3], terms: &[(f64, [f64; 3])], h: f64| {
        let mut r = a;
        for (c, k) in terms {
            for i in 0..3 {
                r[i] += h * c * k[i];
            }
        }
        r
    };
    let (mut t, mut x) = (t0, x0);
    let mut k1 = f(x, t);
    // a first step from the field's size
    let scale = x.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1.0);
    let speed = k1.iter().map(|v| v.abs()).fold(0.0, f64::max);
    let mut h = if speed > 0.0 { (0.01 * scale / speed).min(span.abs()) } else { span.abs() * 1e-3 };
    h = h.max(span.abs() * 1e-12);
    let mut tries = 0usize;
    while (t1 - t) * dir > 0.0 && out.x.len() <= max_steps && tries < 4 * max_steps + 16 {
        tries += 1;
        let hs = dir * h.min((t1 - t).abs());
        let k2 = f(lin(x, &[(A21, k1)], hs), t + hs / 5.0);
        let k3 = f(lin(x, &[(A31, k1), (A32, k2)], hs), t + hs * 0.3);
        let k4 = f(lin(x, &[(A41, k1), (A42, k2), (A43, k3)], hs), t + hs * 0.8);
        let k5 = f(lin(x, &[(A51, k1), (A52, k2), (A53, k3), (A54, k4)], hs), t + hs * 8.0 / 9.0);
        let k6 = f(lin(x, &[(A61, k1), (A62, k2), (A63, k3), (A64, k4), (A65, k5)], hs), t + hs);
        let y = lin(x, &[(B1, k1), (B3, k3), (B4, k4), (B5, k5), (B6, k6)], hs);
        let k7 = f(y, t + hs);
        let mut err = 0.0f64;
        for i in 0..3 {
            let e = hs * (E1 * k1[i] + E3 * k3[i] + E4 * k4[i] + E5 * k5[i] + E6 * k6[i] + E7 * k7[i]);
            let sc = tol + tol * x[i].abs().max(y[i].abs());
            err = err.max((e / sc).abs());
        }
        if !err.is_finite() || !finite(y) {
            h *= 0.25;
            out.rejected += 1;
            if h < span.abs() * 1e-14 {
                break;
            }
            continue;
        }
        if err <= 1.0 {
            t += hs;
            x = y;
            k1 = k7;
            out.t.push(t);
            out.x.push(x);
        } else {
            out.rejected += 1;
        }
        // the usual controller: safety 0.9, growth between 0.2 and 5
        let grow = if err == 0.0 { 5.0 } else { (0.9 * err.powf(-0.2)).clamp(0.2, 5.0) };
        h *= grow;
        if h < span.abs() * 1e-14 {
            break;
        }
    }
    out
}

/// Two trajectories from `a` and `a + delta`, by RK4 steps of `h`: their distance every `every` steps, as
/// `(t, distance)` from t0 (at most `steps` steps).
pub fn separation(
    f: &mut impl FnMut([f64; 3], f64) -> [f64; 3],
    a: [f64; 3],
    delta: [f64; 3],
    t0: f64,
    h: f64,
    steps: usize,
    every: usize,
) -> Vec<(f64, f64)> {
    let steps = steps.min(MAX_STEPS);
    let every = every.max(1);
    let mut p = a;
    let mut q = [a[0] + delta[0], a[1] + delta[1], a[2] + delta[2]];
    let dist = |p: [f64; 3], q: [f64; 3]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
    let mut out = vec![(t0, dist(p, q))];
    for k in 0..steps {
        let t = t0 + k as f64 * h;
        p = rk4_step(f, p, t, h);
        q = rk4_step(f, q, t, h);
        if !(finite(p) && finite(q)) {
            break;
        }
        if (k + 1) % every == 0 {
            out.push((t0 + (k + 1) as f64 * h, dist(p, q)));
        }
    }
    out
}

/// The largest Lyapunov exponent along the trajectory from `x0` (Benettin's method): a neighbour `d0` away is
/// followed by RK4 steps of `h` and pulled back to `d0` every `renorm` steps; the mean of the logarithms of the
/// stretch per unit time, over `steps` steps after `transient` steps. Returns `(λ, the running estimate at each
/// renormalisation as (t, λ))`.
pub fn lyapunov(
    f: &mut impl FnMut([f64; 3], f64) -> [f64; 3],
    x0: [f64; 3],
    h: f64,
    transient: usize,
    steps: usize,
    renorm: usize,
    d0: f64,
) -> (f64, Vec<(f64, f64)>) {
    let renorm = renorm.max(1);
    let d0 = if d0 > 0.0 && d0.is_finite() { d0 } else { 1e-8 };
    let mut x = x0;
    let mut t = 0.0;
    for _ in 0..transient.min(MAX_STEPS) {
        x = rk4_step(f, x, t, h);
        t += h;
        if !finite(x) {
            return (f64::NAN, vec![]);
        }
    }
    let mut y = [x[0] + d0, x[1], x[2]];
    let mut sum = 0.0;
    let mut elapsed = 0.0;
    let mut track = vec![];
    for k in 0..steps.min(MAX_STEPS) {
        x = rk4_step(f, x, t, h);
        y = rk4_step(f, y, t, h);
        t += h;
        if (k + 1) % renorm == 0 {
            let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
            let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if !(n.is_finite() && n > 0.0 && finite(x)) {
                break;
            }
            sum += (n / d0).ln();
            elapsed += renorm as f64 * h;
            track.push((elapsed, sum / elapsed));
            let s = d0 / n;
            y = [x[0] + d[0] * s, x[1] + d[1] * s, x[2] + d[2] * s];
        }
    }
    (if elapsed > 0.0 { sum / elapsed } else { f64::NAN }, track)
}
