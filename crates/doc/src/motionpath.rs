//! Motion paths: an object's position keys as points on a curve.
//!
//! When an object's x and y keys sit at the same times with the same eases, its position keys are points of one
//! path: between two keys the object travels along a cubic Bézier from one point to the next, whose inner control
//! points are the keys' spatial handles ([`PathKey::tin`], [`PathKey::tout`], offsets from the key's point). A key
//! without handles of its own is *auto*: its out handle is a sixth of the way from the previous key's point to the
//! next one's and its in handle the mirror of that (Catmull-Rom), so the path passes smoothly through every key; an
//! end key uses its one neighbour, so a move with two keys stays a straight line. Handles of length zero make a
//! corner, and a path of corners is the straight polyline the separate x and y keys would give.
//!
//! The key's ease says how far along the stretch the object is, as a share of the stretch's *length*: the object is
//! placed by arc length, so a linear ease is a constant speed along the curve however its handles bend it. Past the
//! ends of a stretch (an overshooting ease) it carries on along the tangent there.
//!
//! When x and y keys differ in time or ease, each dimension keeps its own keys (separate dimensions).

use kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, Point, Vec2};

use crate::NodeId;
use crate::animation::{Animation, Ease, Prop, Track};

/// Samples per stretch for the arc-length table.
const ARC_SAMPLES: usize = 32;

/// One position key on a motion path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathKey {
    pub t: f64,
    /// The point (the x and y offsets keyed).
    pub p: Point,
    /// The ease of the stretch that follows.
    pub ease: Ease,
    /// The handles in effect: towards the previous key and towards the next, offsets from `p`.
    pub tin: Vec2,
    pub tout: Vec2,
    /// Whether the handles are worked out from the neighbours (none stored).
    pub auto: bool,
}

/// The track that carries a moving object's handles: its x track, else its y track.
pub fn lead(anim: &Animation, node: NodeId) -> Option<Prop> {
    if anim.track(node, &Prop::X).is_some_and(|t| !t.keys.is_empty()) {
        Some(Prop::X)
    } else if anim.track(node, &Prop::Y).is_some_and(|t| !t.keys.is_empty()) {
        Some(Prop::Y)
    } else {
        None
    }
}

/// `node`'s position keys as a motion path, or `None` when its x and y keys don't move together (different times or
/// eases), there are fewer than two of them, or they aren't numbers.
pub fn keys(anim: &Animation, node: NodeId) -> Option<Vec<PathKey>> {
    let (tx, ty) = (nonempty(anim.track(node, &Prop::X)), nonempty(anim.track(node, &Prop::Y)));
    let lead = tx.or(ty)?;
    if lead.keys.len() < 2 {
        return None;
    }
    if let (Some(a), Some(b)) = (tx, ty)
        && (a.keys.len() != b.keys.len() || a.keys.iter().zip(&b.keys).any(|(p, q)| (p.t - q.t).abs() > 1e-4 || p.ease != q.ease))
    {
        return None;
    }
    let num = |tr: Option<&Track>, i: usize| -> Option<f64> {
        match tr {
            Some(tr) => tr.keys[i].value.number(),
            None => Some(0.0),
        }
    };
    let mut out = Vec::with_capacity(lead.keys.len());
    for (i, k) in lead.keys.iter().enumerate() {
        out.push(PathKey {
            t: k.t,
            p: Point::new(num(tx, i)?, num(ty, i)?),
            ease: k.ease,
            tin: Vec2::ZERO,
            tout: Vec2::ZERO,
            auto: k.path.is_none(),
        });
    }
    for i in 0..out.len() {
        let (tin, tout) = match lead.keys[i].path {
            Some([a, b, c, d]) => (Vec2::new(a, b), Vec2::new(c, d)),
            None => auto_handles(&out, i),
        };
        out[i].tin = tin;
        out[i].tout = tout;
    }
    Some(out)
}

fn nonempty(t: Option<&Track>) -> Option<&Track> {
    t.filter(|t| !t.keys.is_empty())
}

/// Auto handles of key `i`: the out handle a sixth of the way from the previous point to the next (the key's own
/// point standing in for a missing neighbour), the in handle its mirror; a side facing a key at the same point has
/// none, so the object holds still between two equal keys.
pub fn auto_handles(keys: &[PathKey], i: usize) -> (Vec2, Vec2) {
    let n = keys.len();
    if n < 2 || i >= n {
        return (Vec2::ZERO, Vec2::ZERO);
    }
    let (a, p, c) = (keys[i.saturating_sub(1)].p, keys[i].p, keys[(i + 1).min(n - 1)].p);
    let out = (c - a) / 6.0;
    let tin = if i > 0 && a == p { Vec2::ZERO } else { -out };
    let tout = if i + 1 < n && c == p { Vec2::ZERO } else { out };
    (tin, tout)
}

/// Whether the path bends anywhere (a straight path is drawn the same with or without it).
pub fn bends(keys: &[PathKey]) -> bool {
    keys.windows(2).any(|w| {
        let chord = w[1].p - w[0].p;
        let off = |v: Vec2| chord.cross(v).abs() > 1e-9 * (1.0 + chord.hypot() * v.hypot());
        off(w[0].tout) || off(w[1].tin)
    })
}

/// The stretch from key `a` to key `b` as a cubic Bézier.
pub fn stretch(a: &PathKey, b: &PathKey) -> CubicBez {
    CubicBez::new(a.p, a.p + a.tout, b.p + b.tin, b.p)
}

/// The arc length of a stretch.
pub fn length(c: &CubicBez) -> f64 {
    table(c).last().copied().unwrap_or(0.0)
}

/// Cumulative lengths at ARC_SAMPLES + 1 evenly spaced parameters.
fn table(c: &CubicBez) -> [f64; ARC_SAMPLES + 1] {
    let mut acc = [0.0; ARC_SAMPLES + 1];
    let mut prev = c.p0;
    for k in 1..=ARC_SAMPLES {
        let q = c.eval(k as f64 / ARC_SAMPLES as f64);
        acc[k] = acc[k - 1] + (q - prev).hypot();
        prev = q;
    }
    acc
}

/// The point a share `s` of the way along the stretch by length; past 0 or 1 along its end tangents.
pub fn along(c: &CubicBez, s: f64) -> Point {
    let acc = table(c);
    let total = acc[ARC_SAMPLES];
    if total < 1e-12 {
        return c.p0;
    }
    let dir = |u: f64| {
        let d = c.deriv().eval(u).to_vec2();
        let d = if d.hypot() < 1e-9 { c.p3 - c.p0 } else { d };
        if d.hypot() < 1e-12 { Vec2::ZERO } else { d / d.hypot() }
    };
    if s <= 0.0 {
        return c.p0 + dir(0.0) * (s * total);
    }
    if s >= 1.0 {
        return c.p3 + dir(1.0) * ((s - 1.0) * total);
    }
    let want = s * total;
    let k = acc.partition_point(|v| *v < want).clamp(1, ARC_SAMPLES);
    let (l0, l1) = (acc[k - 1], acc[k]);
    let f = if l1 - l0 > 1e-12 { (want - l0) / (l1 - l0) } else { 0.0 };
    // the parameter there, refined by Newton steps on the length within the sample (where the speed changes fast,
    // as round a tight bend, a linear blend of the table alone is off by a few per cent)
    let (u0, u1) = ((k as f64 - 1.0) / ARC_SAMPLES as f64, k as f64 / ARC_SAMPLES as f64);
    let start = c.eval(u0);
    let mut u = u0 + f * (u1 - u0);
    for _ in 0..3 {
        let speed = c.deriv().eval(u).to_vec2().hypot();
        if speed < 1e-9 {
            break;
        }
        let got = l0 + (c.eval(u) - start).hypot();
        u = (u - (got - want) / speed).clamp(u0, u1);
    }
    c.eval(u)
}

/// Where the path puts the object at `t` (its x and y offsets).
pub fn at(keys: &[PathKey], t: f64) -> Point {
    let Some(first) = keys.first() else { return Point::ZERO };
    if t <= first.t {
        return first.p;
    }
    let i = keys.iter().rposition(|k| k.t <= t).unwrap_or(0);
    let Some(b) = keys.get(i + 1) else { return keys[i].p };
    let a = &keys[i];
    let s = a.ease.at((t - a.t) / (b.t - a.t).max(1e-9));
    along(&stretch(a, b), s)
}

impl Animation {
    /// `node`'s position at `t` along its motion path, when it has one that bends (else `None`: x and y are read
    /// from their own keys, which a straight path gives too).
    pub fn path_position(&self, node: NodeId, t: f64) -> Option<Point> {
        let keys = keys(self, node)?;
        bends(&keys).then(|| at(&keys, t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimValue, Animation};

    fn moving(points: &[(f64, f64, f64)]) -> (Animation, NodeId) {
        let mut a = Animation::default();
        let id = NodeId(7);
        for (t, x, y) in points {
            a.track_mut(id, &Prop::X).set(*t, AnimValue::Number(*x), Some(Ease::Linear));
            a.track_mut(id, &Prop::Y).set(*t, AnimValue::Number(*y), Some(Ease::Linear));
        }
        (a, id)
    }

    #[test]
    fn two_keys_stay_a_straight_line_and_three_keys_curve_through_every_key() {
        let (a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0)]);
        assert!(a.path_position(id, 0.5).is_none(), "a straight move needs no path");
        let (a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)]);
        for (t, x, y) in [(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)] {
            let p = a.path_position(id, t).unwrap();
            assert!((p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9, "{t}: {p:?}");
        }
        // the corner is rounded: half way through the first stretch it has dipped below the straight line
        let p = a.path_position(id, 0.75).unwrap();
        assert!(p.y < -1.0, "{p:?}");
        // the direction is continuous through the middle key
        let d = |t0: f64, t1: f64| {
            let v = a.path_position(id, t1).unwrap() - a.path_position(id, t0).unwrap();
            v / v.hypot()
        };
        assert!((d(0.999, 1.0) - d(1.0, 1.001)).hypot() < 0.02);
    }

    #[test]
    fn a_linear_ease_is_a_constant_speed_along_the_curve() {
        let (a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)]);
        let steps: Vec<f64> =
            (0..20).map(|k| (a.path_position(id, k as f64 * 0.05 + 0.05).unwrap() - a.path_position(id, k as f64 * 0.05).unwrap()).hypot()).collect();
        let (lo, hi) = steps.iter().fold((f64::MAX, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        // chords of equal arcs: shorter only where the path bends most
        assert!(hi / lo < 1.015, "{lo} … {hi}");
    }

    #[test]
    fn corner_handles_give_the_polyline_and_differing_keys_keep_separate_dimensions() {
        let (mut a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)]);
        for k in &mut a.track_mut(id, &Prop::X).keys {
            k.path = Some([0.0; 4]);
        }
        assert!(a.path_position(id, 0.5).is_none());
        let (mut a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)]);
        a.track_mut(id, &Prop::Y).keys[1].ease = Ease::Smooth;
        assert!(keys(&a, id).is_none());
    }

    /// A document saved before motion paths (its keys have no `path`) plays exactly as it did: straight lines.
    #[test]
    fn documents_saved_before_motion_paths_keep_their_straight_moves() {
        let key = |t: f64, v: f64| format!(r#"{{"t": {t}, "value": {v}, "ease": "linear"}}"#);
        let track = |prop: &str, vals: [f64; 3]| {
            format!(r#"{{"node": 7, "prop": "{prop}", "keys": [{}, {}, {}]}}"#, key(0.0, vals[0]), key(1.0, vals[1]), key(2.0, vals[2]))
        };
        let json = format!(r#"{{"duration": 2.0, "fps": 30.0, "tracks": [{}, {}]}}"#, track("x", [0.0, 100.0, 100.0]), track("y", [0.0, 0.0, 100.0]));
        let a: Animation = serde_json::from_str(&json).unwrap();
        let id = NodeId(7);
        assert!(a.path_position(id, 0.75).is_none(), "corners: no curve");
        for k in 0..=40 {
            let t = k as f64 / 20.0;
            let (x, y) = (a.number_at(id, &Prop::X, t), a.number_at(id, &Prop::Y, t));
            let want = if t <= 1.0 { (100.0 * t, 0.0) } else { (100.0, 100.0 * (t - 1.0)) };
            assert!((x - want.0).abs() < 1e-9 && (y - want.1).abs() < 1e-9, "{t}: {x} {y}");
        }
        // saved again it stays a corner; a new key is auto and is saved as such
        let mut b: Animation = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(b, a);
        b.track_mut(id, &Prop::X).set(3.0, AnimValue::Number(0.0), None);
        let again: Animation = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        let ks = &again.track(id, &Prop::X).unwrap().keys;
        assert_eq!(ks[0].path, crate::animation::CORNER);
        assert_eq!(ks[3].path, None);
    }

    #[test]
    fn an_overshooting_ease_carries_on_along_the_tangent() {
        let (mut a, id) = moving(&[(0.0, 0.0, 0.0), (1.0, 100.0, 0.0), (2.0, 100.0, 100.0)]);
        for p in [Prop::X, Prop::Y] {
            a.track_mut(id, &p).keys[1].ease = Ease::Back(crate::animation::BACK);
        }
        let ks = keys(&a, id).unwrap();
        let peak = (0..100).map(|k| at(&ks, 1.0 + k as f64 / 100.0).y).fold(f64::MIN, f64::max);
        assert!(peak > 100.5, "{peak}");
    }
}
