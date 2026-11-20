//! Live Follow Path: an object travelling along a path, measured afresh every frame.
//!
//! A [`Follow`] in [`crate::animation::Animation::follows`] binds an object to a path. Its position on the path is
//! the number property [`crate::animation::Prop::Along`]: the share of the path's length travelled, in percent,
//! keyed and eased like any other number or driven by an expression. Each frame the object's rest centre goes to
//! the point at that share of the length; with `orient` it also turns so that its right (its x axis as drawn: draw an
//! arrow or a vehicle facing right) faces the way the path goes there. Because nothing is baked, editing the path
//! (or animating it) moves and turns the object with it.
//!
//! The path is flattened into a polyline ([`Route`]) within [`TOLERANCE`] of the curve, with running lengths, so the
//! point at a length is a binary search and a blend. Each piece keeps its direction (unwrapped, so it never jumps by
//! a turn), and within 2 pt of a vertex (half a piece, for the short pieces of a curve) it blends into the mean of
//! the two pieces meeting there: an object turning with a curve turns smoothly instead of in steps of the
//! flattening, and on a straight side it keeps its direction up to the corner.

use splinx_geom::{PathData, Point};

/// How far the polyline may stray from the curve (points).
pub const TOLERANCE: f64 = 0.05;

/// Over how much length (points) either side of a vertex the direction turns from one piece's to the next's.
const BLEND: f64 = 2.0;

/// An object that travels along a path ([`crate::animation::Prop::Along`] says how far).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Follow {
    /// The object that travels.
    pub node: crate::NodeId,
    /// The path it travels along (its first subpath).
    pub path: crate::NodeId,
    /// It turns to face the way the path goes (its right, as drawn, forward).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub orient: bool,
}

/// A path's first subpath measured for travel: points, running lengths and directions.
#[derive(Clone, Debug)]
pub struct Route {
    pts: Vec<Point>,
    cum: Vec<f64>,
    /// Each piece's direction, radians counter-clockwise on the page, unwrapped along the route.
    piece: Vec<f64>,
    /// The direction at each vertex: the mean of the pieces meeting there.
    dir: Vec<f64>,
    closed: bool,
}

impl Route {
    /// `None` for a path without length.
    pub fn new(path: &PathData) -> Option<Self> {
        let sp = path.subpaths.first()?;
        let mut bp = kurbo::BezPath::new();
        sp.to_bezpath_into(&mut bp);
        let mut pts: Vec<Point> = Vec::new();
        kurbo::flatten(bp, TOLERANCE, |el| {
            if let kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) = el
                && p.x.is_finite()
                && p.y.is_finite()
                && pts.last().is_none_or(|q| q.distance(p) > 1e-9)
            {
                pts.push(p);
            }
        });
        if sp.closed && pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) > 1e-9 {
            pts.push(pts[0]);
        }
        if pts.len() < 2 {
            return None;
        }
        let mut cum = Vec::with_capacity(pts.len());
        let mut d = 0.0;
        for (i, p) in pts.iter().enumerate() {
            if i > 0 {
                d += p.distance(pts[i - 1]);
            }
            cum.push(d);
        }
        if d < 1e-9 {
            return None;
        }
        // each piece's direction, unwrapped so neighbours differ by less than half a turn
        let mut piece: Vec<f64> = Vec::with_capacity(pts.len() - 1);
        for w in pts.windows(2) {
            let v = w[1] - w[0];
            let a = (-v.y).atan2(v.x);
            let a = match piece.last() {
                Some(prev) => prev + wrap(a - prev),
                None => a,
            };
            piece.push(a);
        }
        let closed = sp.closed;
        let n = piece.len();
        let mut dir = Vec::with_capacity(pts.len());
        for i in 0..pts.len() {
            dir.push(match (i, closed) {
                (0, false) => piece[0],
                (i, false) if i == n => piece[n - 1],
                // a closed route's start and end vertex is one corner: average the last piece with the first
                (0, true) => piece[0] + wrap(piece[n - 1] - piece[0]) / 2.0,
                (i, true) if i == n => piece[n - 1] + wrap(piece[0] - piece[n - 1]) / 2.0,
                (i, _) => piece[i - 1] + (piece[i] - piece[i - 1]) / 2.0,
            });
        }
        Some(Self { pts, cum, piece, dir, closed })
    }

    /// Its length in points.
    pub fn length(&self) -> f64 {
        *self.cum.last().unwrap_or(&0.0)
    }

    /// Is it a loop (its subpath closed)?
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// The point a share `f` of the way along (0 the start, 1 the end; beyond, a loop goes round again and an open
    /// path holds its end), and the direction there (radians, counter-clockwise on the page; on a loop, whole
    /// turns are added each time round, so the direction keeps growing).
    pub fn at(&self, f: f64) -> (Point, f64) {
        let f = if f.is_finite() { f } else { 0.0 };
        let (laps, f) = if self.closed { (f.floor(), f - f.floor()) } else { (0.0, f.clamp(0.0, 1.0)) };
        let s = f * self.length();
        let last = self.pts.len() - 2;
        let i = self.cum.partition_point(|c| *c <= s).saturating_sub(1).min(last);
        let (c0, c1) = (self.cum[i], self.cum[i + 1]);
        let u = ((s - c0) / (c1 - c0).max(1e-12)).clamp(0.0, 1.0);
        let turn = self.dir[self.dir.len() - 1] - self.dir[0] + wrap(self.dir[0] - self.dir[self.dir.len() - 1]);
        // the piece's own direction, blended into the vertex directions within BLEND of each end (half a short
        // piece): a flattened curve turns smoothly, a long straight side keeps its direction up to its corner
        let len = c1 - c0;
        let r = (len / 2.0).clamp(1e-12, BLEND);
        let (d0, d1) = (u * len, (1.0 - u) * len);
        let mid = self.piece[i];
        let dir = if d0 < r {
            self.dir[i] + (mid - self.dir[i]) * (d0 / r)
        } else if d1 < r {
            self.dir[i + 1] + (mid - self.dir[i + 1]) * (d1 / r)
        } else {
            mid
        };
        (self.pts[i].lerp(self.pts[i + 1], u), dir + laps * turn)
    }
}

/// An angle wrapped into (−π, π].
fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let r = (a + std::f64::consts::PI).rem_euclid(t) - std::f64::consts::PI;
    if r <= -std::f64::consts::PI { r + t } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_geom::shapes;

    fn line(d: &str) -> PathData {
        PathData::from_bezpath(&kurbo::BezPath::from_svg(d).unwrap())
    }

    #[test]
    fn points_are_spaced_by_length_and_hold_at_the_ends() {
        let r = Route::new(&line("M0 0 L100 0 L100 50")).unwrap();
        assert!((r.length() - 150.0).abs() < 1e-9);
        let (p, a) = r.at(0.5);
        assert!((p.x - 75.0).abs() < 1e-9 && p.y.abs() < 1e-9 && a.abs() < 1e-9);
        assert_eq!(r.at(2.0).0, Point::new(100.0, 50.0), "an open path holds its end");
        // past the corner the direction blends towards straight down the page: −90°
        assert!((r.at(1.0).1 + std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn a_loop_turns_smoothly_and_keeps_turning_each_lap() {
        let circle = shapes::ellipse(kurbo::Rect::new(-50.0, -50.0, 50.0, 50.0));
        let r = Route::new(&circle).unwrap();
        assert!(r.closed());
        assert!((r.length() - std::f64::consts::TAU * 50.0).abs() < 0.05);
        // the direction rises steadily through every sample: no steps of the flattening, no jump at the seam
        let mut prev = r.at(0.0).1;
        let mut worst = 0.0f64;
        for k in 1..=2000 {
            let a = r.at(f64::from(k) / 1000.0).1;
            worst = worst.max((a - prev).abs());
            prev = a;
        }
        let turned = r.at(2.0).1 - r.at(0.0).1;
        assert!((turned.abs() - 2.0 * std::f64::consts::TAU).abs() < 1e-6, "two laps: two full turns, {turned}");
        assert!(worst < 0.01, "the largest step between samples {worst} rad");
        assert!(r.at(1.25).0.distance(r.at(0.25).0) < 1e-9, "a lap later, the same place");
    }
}
