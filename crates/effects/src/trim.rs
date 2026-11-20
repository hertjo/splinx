//! Trim Paths: the part of a path between two fractions of its length, the way a line is drawn on.
//!
//! `start` and `end` are percentages of the length and `offset` turns the window round the path (360° once round).
//! With `mode: "each"` every subpath is trimmed at the same fractions (a compound path draws on all at once); with
//! `"sequence"` the subpaths are one route, in order, so they draw on one after the other. Animate `end` from 0 to
//! 100 to draw a path on, or keep `end - start` fixed and animate `offset` for a dash that runs round a loop.

use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathSeg};

use serde_json::Value;
use splinx_geom::PathData;

use crate::util::num;

/// Arc length accuracy, points.
const ACCURACY: f64 = 1e-3;

/// The pieces of `[0, 1]` the window covers: `start` and `end` in 0–1 (either order), `offset` in turns. A window
/// that runs past the end continues from the start, as two pieces. `None`: everything.
pub fn intervals(start: f64, end: f64, offset: f64) -> Option<Vec<(f64, f64)>> {
    let (s, e) = (start.clamp(0.0, 1.0), end.clamp(0.0, 1.0));
    let (s, e) = if s <= e { (s, e) } else { (e, s) };
    if e - s >= 1.0 - 1e-9 {
        return None;
    }
    if e - s <= 1e-9 {
        return Some(vec![]);
    }
    let o = if offset.is_finite() { offset } else { 0.0 };
    let a = (s + o).rem_euclid(1.0);
    let b = a + (e - s);
    Some(if b <= 1.0 { vec![(a, b)] } else { vec![(a, 1.0), (0.0, b - 1.0)] })
}

/// One subpath as its segments with their lengths, and whether it closes.
struct Sub {
    segs: Vec<(PathSeg, f64)>,
    closed: bool,
}

impl Sub {
    fn length(&self) -> f64 {
        self.segs.iter().map(|s| s.1).sum()
    }
}

fn subpaths(path: &BezPath) -> Vec<Sub> {
    let mut out: Vec<Sub> = vec![];
    let mut cur = BezPath::new();
    let mut closed = false;
    let flush = |cur: &BezPath, closed: bool, out: &mut Vec<Sub>| {
        let segs: Vec<(PathSeg, f64)> = cur.segments().map(|s| (s, s.arclen(ACCURACY))).collect();
        if !segs.is_empty() {
            out.push(Sub { segs, closed });
        }
    };
    for el in path.elements() {
        if let kurbo::PathEl::MoveTo(_) = el {
            flush(&cur, closed, &mut out);
            cur = BezPath::new();
            closed = false;
        }
        if let kurbo::PathEl::ClosePath = el {
            closed = true;
        }
        cur.push(*el);
    }
    flush(&cur, closed, &mut out);
    out
}

/// The parameter of `seg` at arc length `s` from its start.
fn param_at(seg: &PathSeg, len: f64, s: f64) -> f64 {
    if s <= 0.0 {
        0.0
    } else if s >= len {
        1.0
    } else {
        seg.inv_arclen(s, ACCURACY)
    }
}

/// Append to `out` the stretch of `sub` from length `a` to `b`; `join` continues the current figure instead of
/// starting a new one.
fn stretch(sub: &Sub, a: f64, b: f64, out: &mut BezPath, join: bool) {
    let mut at = 0.0;
    let mut moved = join;
    for (seg, len) in &sub.segs {
        let (s0, s1) = (at, at + len);
        at = s1;
        if s1 <= a || s0 >= b || *len <= 0.0 {
            continue;
        }
        let t0 = param_at(seg, *len, a - s0);
        let t1 = param_at(seg, *len, b - s0);
        let part = seg.subsegment(t0..t1);
        if !moved {
            out.move_to(part.start());
            moved = true;
        }
        match part {
            PathSeg::Line(l) => out.line_to(l.p1),
            PathSeg::Quad(q) => out.quad_to(q.p1, q.p2),
            PathSeg::Cubic(c) => out.curve_to(c.p1, c.p2, c.p3),
        }
    }
}

/// Trim `path` by `p`: `{start: % (0), end: % (100), offset: deg (0), mode: "each"|"sequence"}`.
pub fn trim(path: &PathData, p: &Value) -> PathData {
    let windows = intervals(num(p, "start", 0.0) / 100.0, num(p, "end", 100.0) / 100.0, num(p, "offset", 0.0) / 360.0);
    let Some(windows) = windows else { return path.clone() };
    let subs = subpaths(&path.to_bezpath());
    let mut out = BezPath::new();
    let sequence = p.get("mode").and_then(Value::as_str) == Some("sequence");
    if sequence {
        // one route through every subpath: a window may span several of them
        let total: f64 = subs.iter().map(Sub::length).sum();
        for (a, b) in windows {
            let (a, b) = (a * total, b * total);
            let mut base = 0.0;
            for sub in &subs {
                let len = sub.length();
                if b > base && a < base + len {
                    stretch(sub, (a - base).max(0.0), (b - base).min(len), &mut out, false);
                }
                base += len;
            }
        }
    } else {
        for sub in &subs {
            let len = sub.length();
            // a closed loop's window that wraps round is one stroke across its start: the piece to the loop's end,
            // continued by the piece from its start (where the first one ended)
            let wrapped = sub.closed && windows.len() == 2;
            for (k, (a, b)) in windows.iter().enumerate() {
                stretch(sub, a * len, b * len, &mut out, wrapped && k == 1);
            }
        }
    }
    PathData::from_bezpath(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(len: f64) -> PathData {
        let mut b = BezPath::new();
        b.move_to((0.0, 0.0));
        b.line_to((len, 0.0));
        PathData::from_bezpath(&b)
    }

    fn square() -> PathData {
        let mut b = BezPath::new();
        b.move_to((0.0, 0.0));
        b.line_to((100.0, 0.0));
        b.line_to((100.0, 100.0));
        b.line_to((0.0, 100.0));
        b.close_path();
        PathData::from_bezpath(&b)
    }

    fn length(p: &PathData) -> f64 {
        p.to_bezpath().segments().map(|s| s.arclen(1e-6)).sum()
    }

    #[test]
    fn windows_wrap_and_swap() {
        assert_eq!(intervals(0.0, 1.0, 0.3), None, "everything");
        assert_eq!(intervals(0.2, 0.5, 0.0), Some(vec![(0.2, 0.5)]));
        assert_eq!(intervals(0.5, 0.2, 0.0), Some(vec![(0.2, 0.5)]), "start after end: the same window");
        let w = intervals(0.6, 0.9, 0.25).unwrap();
        assert!((w[0].0 - 0.85).abs() < 1e-12 && w[0].1 == 1.0 && w[1].0 == 0.0 && (w[1].1 - 0.15).abs() < 1e-12, "{w:?}");
        assert_eq!(intervals(0.4, 0.4, 0.0), Some(vec![]), "nothing");
    }

    #[test]
    fn a_line_is_cut_at_fractions_of_its_length() {
        let out = trim(&line(200.0), &json!({"start": 25, "end": 75}));
        assert!((length(&out) - 100.0).abs() < 1e-6);
        let b = out.bounds().unwrap();
        assert!((b.x0 - 50.0).abs() < 1e-6 && (b.x1 - 150.0).abs() < 1e-6, "{b:?}");
        assert!(trim(&line(200.0), &json!({"end": 0})).is_empty(), "nothing drawn yet");
        assert_eq!(trim(&square(), &json!({})), square(), "untouched at 0–100 %");
    }

    #[test]
    fn a_loop_wraps_through_its_start_in_one_piece() {
        // 30 % of a 400 pt square starting at 90 % of the way round: 40 pt before the start, 80 pt after
        let out = trim(&square(), &json!({"start": 0, "end": 30, "offset": 324}));
        assert!((length(&out) - 120.0).abs() < 1e-6);
        let figures = out.to_bezpath().elements().iter().filter(|e| matches!(e, kurbo::PathEl::MoveTo(_))).count();
        assert_eq!(figures, 1, "one stroke across the corner where the loop starts");
    }

    #[test]
    fn each_or_in_sequence() {
        let mut b = line(100.0).to_bezpath();
        b.move_to((0.0, 50.0));
        b.line_to((300.0, 50.0));
        let two = PathData::from_bezpath(&b);
        // each: both lines at half → 50 + 150
        assert!((length(&trim(&two, &json!({"end": 50}))) - 200.0).abs() < 1e-6);
        // in sequence: half of 400 → the first line and 100 of the second
        let seq = trim(&two, &json!({"end": 50, "mode": "sequence"}));
        assert!((length(&seq) - 200.0).abs() < 1e-6);
        assert!((seq.bounds().unwrap().x1 - 100.0).abs() < 1e-6, "the second line's first 100 pt only");
    }
}
