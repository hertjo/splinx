//! Live Paint gap detection: short invisible segments that close the gaps between the end of an
//! open path and the nearest other path, so the area they almost enclose becomes a face.
//!
//! Each end of an open subpath is projected onto every other part of the drawing (flattened to
//! line segments): other paths, other subpaths, and the far part of its own subpath. The nearest
//! point within `size` is joined to the end. A closer is extended a little past the point it
//! reaches so the planar sweep sees it cross the path there.

use kurbo::{BezPath, PathEl, Point};
use splinx_geom::PathData;

/// A segment closing a gap: from the end of an open path to the nearest point on another path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GapCloser {
    pub from: Point,
    pub to: Point,
}

/// One flattened line segment: its ends, which subpath it belongs to and where along it (arc
/// length) it starts and ends.
struct Seg {
    a: Point,
    b: Point,
    sub: usize,
    s0: f64,
    s1: f64,
}

/// The nearest point to `p` on segment `a`–`b` and its parameter.
fn project(p: Point, a: Point, b: Point) -> (Point, f64) {
    let d = b - a;
    let l2 = d.hypot2();
    if l2 <= 1e-24 {
        return (a, 0.0);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    (a + d * t, t)
}

/// The gap closers for `paths` with gaps up to `size` (document units). Ends closer than a
/// hundredth of a unit to another path are already joined and get none.
pub fn gap_closers(paths: &[PathData], size: f64) -> Vec<GapCloser> {
    if !(size.is_finite() && size > 0.0) {
        return vec![];
    }
    let tol = (size / 20.0).clamp(1e-3, 0.25);
    let mut segs: Vec<Seg> = vec![];
    // Open subpaths' ends: (point, subpath, arc position).
    let mut ends: Vec<(Point, usize, f64)> = vec![];
    let mut sub = 0usize;
    for path in paths {
        for sp in &path.subpaths {
            sub += 1;
            if sp.anchors.len() < 2 {
                continue;
            }
            let mut bp = BezPath::new();
            sp.to_bezpath_into(&mut bp);
            let mut pts: Vec<Point> = vec![];
            kurbo::flatten(bp.iter(), tol, |el| match el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => pts.push(p),
                PathEl::ClosePath => {
                    if let Some(&f) = pts.first() {
                        pts.push(f);
                    }
                }
                _ => {}
            });
            if pts.len() > 100_000 {
                continue;
            }
            let mut s = 0.0;
            for w in pts.windows(2) {
                let l = (w[1] - w[0]).hypot();
                segs.push(Seg { a: w[0], b: w[1], sub, s0: s, s1: s + l });
                s += l;
            }
            if !sp.closed
                && let (Some(&first), Some(&last)) = (pts.first(), pts.last())
            {
                ends.push((first, sub, 0.0));
                ends.push((last, sub, s));
            }
        }
    }
    let mut out: Vec<GapCloser> = vec![];
    for &(e, sub, at) in &ends {
        let mut best: Option<(f64, Point)> = None;
        for g in &segs {
            // The path's own part near this end isn't a gap to close.
            if g.sub == sub && (g.s1 >= at - 2.0 * size && g.s0 <= at + 2.0 * size) {
                continue;
            }
            let (q, _) = project(e, g.a, g.b);
            let d = (q - e).hypot();
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, q));
            }
        }
        let Some((d, q)) = best else { continue };
        if d > size || d < 1e-2 {
            continue;
        }
        // The same gap seen from its other end (two ends facing each other): close it once.
        // (Both ends of this closer lie on, or close to, one already made.)
        let near = |c: &GapCloser, p: Point| (project(p, c.from, c.to).0 - p).hypot() <= 0.5 * size;
        if out.iter().any(|c| near(c, e) && near(c, q)) {
            continue;
        }
        let dir = (q - e) / d;
        let reach = (0.5 * tol).max(1e-2);
        out.push(GapCloser { from: e, to: q + dir * reach });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_geom::SubPath;

    fn open(pts: &[(f64, f64)]) -> PathData {
        PathData::single(SubPath::polyline(&pts.iter().map(|&(x, y)| Point::new(x, y)).collect::<Vec<_>>(), false))
    }

    #[test]
    fn closes_a_gap_to_the_nearest_path_within_the_size() {
        // A "U" whose open top almost touches a line above it: 3 units away.
        let u = open(&[(0.0, 3.0), (0.0, 50.0), (50.0, 50.0), (50.0, 3.0)]);
        let lid = open(&[(-10.0, 0.0), (60.0, 0.0)]);
        let c = gap_closers(&[u.clone(), lid.clone()], 5.0);
        assert_eq!(c.len(), 2, "{c:?}");
        for g in &c {
            assert!((g.from.y - 3.0).abs() < 1e-9 && g.to.y < 0.0 && g.to.y > -0.5, "{g:?}");
        }
        assert!(gap_closers(&[u, lid], 2.0).is_empty());
    }

    #[test]
    fn two_ends_facing_each_other_get_one_closer() {
        let a = open(&[(0.0, 0.0), (40.0, 0.0)]);
        let b = open(&[(44.0, 0.0), (80.0, 0.0)]);
        let c = gap_closers(&[a, b], 6.0);
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(gap_closers(&[], 6.0).is_empty());
        assert!(gap_closers(&[open(&[(0.0, 0.0), (1.0, 0.0)])], f64::NAN).is_empty());
    }

    #[test]
    fn neighbouring_corners_each_get_their_closer() {
        // A box of four lines, each stopping 4 short of the next: four gaps, four closers.
        let lines = [
            open(&[(0.0, 0.0), (96.0, 0.0)]),
            open(&[(100.0, 4.0), (100.0, 96.0)]),
            open(&[(96.0, 100.0), (4.0, 100.0)]),
            open(&[(0.0, 96.0), (0.0, 4.0)]),
        ];
        assert_eq!(gap_closers(&lines, 6.0).len(), 4);
    }

    #[test]
    fn an_almost_closed_path_closes_on_itself() {
        // A "C" whose ends are 4 apart, but far along the path from each other.
        let c = open(&[(30.0, 2.0), (0.0, 2.0), (0.0, 40.0), (30.0, 40.0), (30.0, 6.0)]);
        let g = gap_closers(&[c], 5.0);
        assert_eq!(g.len(), 1, "{g:?}");
    }
}
