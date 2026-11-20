//! Lottie keyframes from per-frame values: sample, then key.
//!
//! The exporter evaluates every property at every frame (keys, expressions, parents, followed paths, clip clocks:
//! whatever Splinx computes), and this module writes each list of values as few Lottie keyframes as draw the same
//! frames. A Lottie key either holds (`h: 1`) or travels to the next key's value along one cubic Bézier ease from
//! (0, 0) to (1, 1) through its out handle `o` and the next key's in handle `i` (time across, share of the change
//! up). Splinx's eases are all such cubics (linear, smooth, in, out, custom Béziers), so the candidates are the
//! eases the document's keys use. From each frame the longest span that one candidate draws is taken, **every frame
//! of it checked** against the sampled values as a Lottie player computes them, with the keys rounded as written;
//! where values stay, one hold key; where nothing fits (an expression's wiggle), a hold key per frame, exact at
//! every frame.

/// A cubic ease: the out handle of a key and the in handle of the next, CSS-style `(x1, y1, x2, y2)`.
pub type Ease = [f64; 4];

/// The linear ease as a cubic.
pub const LINEAR: Ease = [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];

/// Longest span (frames) one fit may cover, and the work allowed per property (frames checked).
const MAX_SPAN: usize = 2400;
const BUDGET: u64 = 2_000_000;

/// How a key leaves for the next.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Hold,
    Ease(Ease),
    End,
}

/// One keyframe: its frame, value and the way to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub t: f64,
    pub s: Vec<f64>,
    pub out: Out,
}

/// A number as written: three decimals.
pub fn r3(v: f64) -> f64 {
    let r = (v * 1000.0).round() / 1000.0;
    if r.is_finite() && r != 0.0 { r } else { 0.0 }
}

fn bez(s: f64, p: [f64; 4]) -> f64 {
    let u = 1.0 - s;
    u * u * u * p[0] + 3.0 * u * u * s * p[1] + 3.0 * u * s * s * p[2] + s * s * s * p[3]
}

/// The ease's share of the change at time share `x` (bisection guarded Newton on x(s), monotonic for x handles in
/// 0..1).
pub fn ease_at(e: &Ease, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let xs = [0.0, e[0].clamp(0.0, 1.0), e[2].clamp(0.0, 1.0), 1.0];
    let (mut lo, mut hi, mut s) = (0.0f64, 1.0f64, x);
    for _ in 0..60 {
        let fx = bez(s, xs) - x;
        if fx.abs() < 1e-12 {
            break;
        }
        if fx > 0.0 {
            hi = s;
        } else {
            lo = s;
        }
        let u = 1.0 - s;
        let d = 3.0 * u * u * xs[1] + 6.0 * u * s * (xs[2] - xs[1]) + 3.0 * s * s * (1.0 - xs[2]);
        let next = if d.abs() > 1e-12 { s - fx / d } else { f64::NAN };
        s = if next.is_finite() && next > lo && next < hi { next } else { 0.5 * (lo + hi) };
    }
    bez(s, [0.0, e[1], e[3], 1.0])
}

/// The value `keys` give at frame `t`, as a Lottie player computes it.
pub fn value_at(keys: &[Key], t: f64) -> Option<Vec<f64>> {
    let first = keys.first()?;
    if t <= first.t {
        return Some(first.s.clone());
    }
    let k = keys.partition_point(|k| k.t <= t).saturating_sub(1);
    let a = keys.get(k)?;
    let Some(b) = keys.get(k + 1) else { return Some(a.s.clone()) };
    match &a.out {
        Out::Hold | Out::End => Some(a.s.clone()),
        Out::Ease(e) => {
            let span = b.t - a.t;
            let y = ease_at(e, if span > 0.0 { (t - a.t) / span } else { 1.0 });
            Some(a.s.iter().zip(&b.s).map(|(p, q)| p + (q - p) * y).collect())
        }
    }
}

/// Sampled values, one per frame, and how close a written value must come.
pub struct Series<'a> {
    pub values: &'a [Vec<f64>],
    pub tol: f64,
}

impl Series<'_> {
    fn close(&self, got: &[f64], want: &[f64]) -> bool {
        got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() <= self.tol + 2e-6 * w.abs())
    }
}

/// The key starting span `a..=b` eased by `e`, when it draws every frame of the span.
fn try_span(s: &Series<'_>, a: usize, b: usize, e: &Ease, work: &mut u64) -> Option<Key> {
    let (va, vb) = (s.values.get(a)?, s.values.get(b)?);
    let d = (b - a) as f64;
    let rounded = |v: &[f64]| v.iter().map(|x| r3(*x)).collect::<Vec<f64>>();
    let keys = [Key { t: a as f64, s: rounded(va), out: Out::Ease(*e) }, Key { t: b as f64, s: rounded(vb), out: Out::End }];
    // the first inside frame turns most misfits away
    for f in (a + 1..b).chain(std::iter::once(b)) {
        *work += 1;
        let got = value_at(&keys, f as f64)?;
        if !s.close(&got, s.values.get(f)?) {
            return None;
        }
    }
    let _ = d;
    let [k, _] = keys;
    Some(k)
}

/// The fewest keys (greedily, longest span first) that draw every frame of `s` with the eases `eases`.
pub fn fit(s: &Series<'_>, eases: &[Ease]) -> Vec<Key> {
    let n = s.values.len();
    let mut keys: Vec<Key> = vec![];
    let Some(last) = s.values.last() else { return keys };
    let rounded = |i: usize| s.values[i].iter().map(|x| r3(*x)).collect::<Vec<f64>>();
    let mut work = 0u64;
    let mut a = 0usize;
    while a + 1 < n {
        let va = &s.values[a];
        let mut hold_end = a;
        while hold_end + 1 < n && s.close(va, &s.values[hold_end + 1]) {
            hold_end += 1;
        }
        let mut best: Option<(usize, Key)> = None;
        let far = (a + MAX_SPAN).min(n - 1);
        'span: for b in (a + 1..=far).rev() {
            if b <= hold_end || work > BUDGET {
                break;
            }
            for e in eases {
                if let Some(k) = try_span(s, a, b, e, &mut work) {
                    best = Some((b, k));
                    break 'span;
                }
            }
        }
        match best {
            Some((b, k)) => {
                keys.push(k);
                a = b;
            }
            None => {
                keys.push(Key { t: a as f64, s: rounded(a), out: Out::Hold });
                a = hold_end.max(a + 1);
            }
        }
    }
    keys.push(Key { t: (n - 1) as f64, s: last.iter().map(|x| r3(*x)).collect(), out: Out::End });
    // one hold for a run of holds of one value, and no last key repeating a held value
    let mut out: Vec<Key> = Vec::with_capacity(keys.len());
    for k in keys {
        if k.out == Out::Hold && out.last().is_some_and(|p: &Key| p.out == Out::Hold && p.s == k.s) {
            continue;
        }
        out.push(k);
    }
    if out.len() >= 2 && out[out.len() - 2].out == Out::Hold && out[out.len() - 2].s == out[out.len() - 1].s {
        out.pop();
        if let Some(p) = out.last_mut() {
            p.out = Out::End;
        }
    }
    out
}

/// A Lottie property from per-frame values: `{"a": 0, "k": value}` when it never changes, else its keys. `scalar`
/// writes one-number values bare (opacity, rotation), as players expect.
pub fn property(values: &[Vec<f64>], tol: f64, eases: &[Ease], scalar: bool) -> serde_json::Value {
    use serde_json::json;
    let v = |s: &[f64]| if scalar && s.len() == 1 { json!(s[0]) } else { json!(s) };
    let Some(first) = values.first() else { return json!({"a": 0, "k": 0}) };
    let series = Series { values, tol };
    if values.iter().all(|x| series.close(first, x)) {
        return json!({"a": 0, "k": v(&first.iter().map(|x| r3(*x)).collect::<Vec<_>>())});
    }
    let keys = fit(&series, eases);
    let dims = first.len();
    let k: Vec<serde_json::Value> = keys
        .iter()
        .map(|k| {
            let mut o = json!({"t": k.t, "s": json!(k.s)});
            match &k.out {
                Out::Hold => o["h"] = json!(1),
                Out::Ease(e) => {
                    let r = |x: f64| (x * 1e6).round() / 1e6;
                    o["o"] = json!({"x": vec![r(e[0]); dims], "y": vec![r(e[1]); dims]});
                    o["i"] = json!({"x": vec![r(e[2]); dims], "y": vec![r(e[3]); dims]});
                }
                Out::End => {}
            }
            o
        })
        .collect();
    json!({"a": 1, "k": k})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eased(e: &Ease, from: f64, to: f64, frames: usize, hold: usize) -> Vec<Vec<f64>> {
        let mut v: Vec<Vec<f64>> = (0..=frames).map(|f| vec![from + (to - from) * ease_at(e, f as f64 / frames as f64)]).collect();
        v.extend((0..hold).map(|_| vec![to]));
        v
    }

    fn check(keys: &[Key], vals: &[Vec<f64>], tol: f64) {
        for (f, want) in vals.iter().enumerate() {
            let got = value_at(keys, f as f64).unwrap();
            assert!((got[0] - want[0]).abs() <= tol + 1e-9, "frame {f}: {got:?} vs {want:?} with {keys:?}");
        }
    }

    #[test]
    fn an_eased_move_is_one_key_then_a_hold() {
        let smooth = [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0];
        let v = eased(&smooth, 0.0, 300.0, 24, 10);
        let keys = fit(&Series { values: &v, tol: 2e-3 }, &[LINEAR, smooth]);
        assert_eq!(keys.len(), 2, "{keys:?}");
        assert_eq!(keys[0].out, Out::Ease(smooth));
        assert_eq!((keys[1].t, keys[1].out.clone()), (24.0, Out::End));
        check(&keys, &v, 2e-3);
    }

    #[test]
    fn what_no_ease_draws_is_held_frame_by_frame_and_exact() {
        let v: Vec<Vec<f64>> = (0..20).map(|f| vec![(f as f64 * 1.7).sin() * 10.0]).collect();
        let keys = fit(&Series { values: &v, tol: 2e-3 }, &[LINEAR]);
        check(&keys, &v, 2e-3);
        assert!(keys.len() >= 15);
    }

    #[test]
    fn the_ease_solver_inverts_time() {
        let e = [0.42, 0.0, 0.58, 1.0];
        for k in 0..=10 {
            let x = k as f64 / 10.0;
            // x(s) and y(s) of the same s
            let s = x;
            let (bx, by) = (bez(s, [0.0, e[0], e[2], 1.0]), bez(s, [0.0, e[1], e[3], 1.0]));
            assert!((ease_at(&e, bx) - by).abs() < 1e-9);
        }
    }
}
