//! Connectors: a path that joins two objects and stays joined. Its geometry follows its ends: the engine draws it again
//! whenever either object moves or changes size ([`Connector::path`]); its look is the path's own (stroke, dashes,
//! arrowheads).
//!
//! Each end is an object and a side of its bounds: `auto` picks the sides facing each other (left/right when the
//! objects sit more side by side, top/bottom when more above one another), or `top`, `right`, `bottom`, `left` or
//! `center`. A connector is drawn `straight` (between the bounds, aimed centre to centre when both sides are automatic),
//! `elbow` (horizontal and vertical runs) or `curved` (a cubic leaving and arriving square to its sides). It stops
//! `gap` points short of each object.

use serde::{Deserialize, Serialize};
use splinx_geom::{PathData, Point, Rect, SubPath, Vec2};

use crate::{Document, NodeId};

/// Where on an object's bounds a connector ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Auto,
    Top,
    Right,
    Bottom,
    Left,
    Center,
}

impl Side {
    pub fn parse(s: &str) -> Option<Side> {
        Some(match s.to_ascii_lowercase().as_str() {
            "auto" => Side::Auto,
            "top" => Side::Top,
            "right" => Side::Right,
            "bottom" => Side::Bottom,
            "left" => Side::Left,
            "center" | "centre" => Side::Center,
            _ => return None,
        })
    }

    /// The way out of the object from this side (y down).
    fn normal(self) -> Vec2 {
        match self {
            Side::Top => Vec2::new(0.0, -1.0),
            Side::Bottom => Vec2::new(0.0, 1.0),
            Side::Left => Vec2::new(-1.0, 0.0),
            Side::Right | Side::Auto => Vec2::new(1.0, 0.0),
            Side::Center => Vec2::ZERO,
        }
    }

    fn horizontal(self) -> bool {
        matches!(self, Side::Left | Side::Right | Side::Center | Side::Auto)
    }
}

/// One end: an object and a side of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub node: NodeId,
    #[serde(default)]
    pub side: Side,
}

/// How a connector runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    #[default]
    Straight,
    Elbow,
    Curved,
}

impl Route {
    pub fn parse(s: &str) -> Option<Route> {
        Some(match s.to_ascii_lowercase().as_str() {
            "straight" | "line" => Route::Straight,
            "elbow" | "orthogonal" | "step" => Route::Elbow,
            "curved" | "curve" | "bezier" => Route::Curved,
            _ => return None,
        })
    }
}

fn gap() -> f64 {
    4.0
}

/// A connector's ends and routing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub from: End,
    pub to: End,
    #[serde(default)]
    pub route: Route,
    /// How far short of each object it stops (pt).
    #[serde(default = "gap")]
    pub gap: f64,
}

impl Connector {
    pub fn new(from: NodeId, to: NodeId) -> Self {
        Self { from: End { node: from, side: Side::Auto }, to: End { node: to, side: Side::Auto }, route: Route::Straight, gap: gap() }
    }

    /// Does it end on `id`?
    pub fn touches(&self, id: NodeId) -> bool {
        self.from.node == id || self.to.node == id
    }

    /// The sides it leaves and arrives at: automatic ones face each other.
    fn sides(&self, a: Rect, b: Rect) -> (Side, Side) {
        let d = b.center() - a.center();
        // side by side, or one above the other (by how far apart they are against how big)
        let across = d.x.abs() / (a.width() + b.width()).max(1e-9);
        let down = d.y.abs() / (a.height() + b.height()).max(1e-9);
        let (fa, fb) = if across >= down {
            if d.x >= 0.0 { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) }
        } else if d.y >= 0.0 {
            (Side::Bottom, Side::Top)
        } else {
            (Side::Top, Side::Bottom)
        };
        let pick = |s: Side, auto: Side| if s == Side::Auto { auto } else { s };
        (pick(self.from.side, fa), pick(self.to.side, fb))
    }

    /// Its path in `doc` (None when an end is gone or has no bounds).
    pub fn path(&self, doc: &Document) -> Option<PathData> {
        let a = doc.node(self.from.node)?.geometric_bounds()?;
        let b = doc.node(self.to.node)?.geometric_bounds()?;
        self.path_between(a, b)
    }

    /// Its path between bounds `a` (from) and `b` (to).
    pub fn path_between(&self, a: Rect, b: Rect) -> Option<PathData> {
        let (sa, sb) = self.sides(a, b);
        let g = self.gap.max(0.0);
        let side_point = |r: Rect, s: Side| -> Point {
            let c = r.center();
            match s {
                Side::Top => Point::new(c.x, r.y0 - g),
                Side::Bottom => Point::new(c.x, r.y1 + g),
                Side::Left => Point::new(r.x0 - g, c.y),
                Side::Right | Side::Auto => Point::new(r.x1 + g, c.y),
                Side::Center => c,
            }
        };
        let sp = match self.route {
            Route::Straight => {
                // both automatic: aimed centre to centre, ending where that line leaves each (padded) box
                let (pa, pb) = if self.from.side == Side::Auto && self.to.side == Side::Auto {
                    (exit(a.inflate(g, g), a.center(), b.center()), exit(b.inflate(g, g), b.center(), a.center()))
                } else {
                    (side_point(a, sa), side_point(b, sb))
                };
                SubPath::polyline(&[pa, pb], false)
            }
            Route::Elbow => {
                let (pa, pb) = (side_point(a, sa), side_point(b, sb));
                let pts = match (sa.horizontal(), sb.horizontal()) {
                    (true, true) => {
                        let mx = 0.5 * (pa.x + pb.x);
                        vec![pa, Point::new(mx, pa.y), Point::new(mx, pb.y), pb]
                    }
                    (false, false) => {
                        let my = 0.5 * (pa.y + pb.y);
                        vec![pa, Point::new(pa.x, my), Point::new(pb.x, my), pb]
                    }
                    (true, false) => vec![pa, Point::new(pb.x, pa.y), pb],
                    (false, true) => vec![pa, Point::new(pa.x, pb.y), pb],
                };
                let mut pts = pts;
                pts.dedup_by(|p, q| (*p - *q).hypot() < 1e-9);
                SubPath::polyline(&pts, false)
            }
            Route::Curved => {
                let (pa, pb) = (side_point(a, sa), side_point(b, sb));
                let k = 0.5 * (pb - pa).hypot();
                let mut bp = kurbo::BezPath::new();
                bp.move_to(pa);
                bp.curve_to(pa + sa.normal() * k, pb + sb.normal() * k, pb);
                return Some(PathData::from_bezpath(&bp));
            }
        };
        Some(PathData::single(sp))
    }
}

/// Where the ray from `inside` towards `toward` leaves `r` (`inside` when `toward` is inside too).
fn exit(r: Rect, inside: Point, toward: Point) -> Point {
    let d = toward - inside;
    let mut t = f64::INFINITY;
    for (o, dd, lo, hi) in [(inside.x, d.x, r.x0, r.x1), (inside.y, d.y, r.y0, r.y1)] {
        if dd > 1e-12 {
            t = t.min((hi - o) / dd);
        } else if dd < -1e-12 {
            t = t.min((lo - o) / dd);
        }
    }
    if t.is_finite() && t < 1.0 { inside + d * t } else { inside }
}

/// Draw every connector in `doc` again (its ends may have moved): → whether any changed.
pub fn refresh(doc: &mut Document) -> bool {
    let mut work: Vec<(NodeId, Connector)> = vec![];
    doc.walk(|n| {
        if let Some(c) = &n.connector {
            work.push((n.id, (**c).clone()));
        }
    });
    let mut changed = false;
    for (id, c) in work {
        let Some(path) = c.path(doc) else { continue };
        if let Some(n) = doc.node_mut(id)
            && let crate::NodeKind::Path { path: p, .. } = &mut n.kind
            && *p != path
        {
            *p = path;
            changed = true;
        }
    }
    changed
}

/// Does `doc` have connectors?
pub fn any(doc: &Document) -> bool {
    let mut found = false;
    doc.walk(|n| found |= n.connector.is_some());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64) -> Rect {
        Rect::new(x, y, x + 40.0, y + 20.0)
    }

    fn points(p: &PathData) -> Vec<Point> {
        p.subpaths[0].anchors.iter().map(|a| a.p).collect()
    }

    #[test]
    fn side_by_side_objects_join_left_to_right_and_stacked_ones_top_to_bottom() {
        let mut c = Connector::new(NodeId(1), NodeId(2));
        c.route = Route::Elbow;
        let p = points(&c.path_between(r(0.0, 0.0), r(200.0, 60.0)).unwrap());
        assert_eq!(p.first().copied(), Some(Point::new(44.0, 10.0)), "leaves the right side");
        assert_eq!(p.last().copied(), Some(Point::new(196.0, 70.0)), "arrives at the left side");
        assert_eq!(p.len(), 4, "out, across at half way, in");
        let p = points(&c.path_between(r(0.0, 0.0), r(10.0, 200.0)).unwrap());
        assert_eq!((p[0], *p.last().unwrap()), (Point::new(20.0, 24.0), Point::new(30.0, 196.0)), "bottom to top");
    }

    #[test]
    fn a_straight_connector_aims_centre_to_centre_and_stops_short() {
        let c = Connector::new(NodeId(1), NodeId(2));
        let p = points(&c.path_between(r(0.0, 0.0), r(100.0, 100.0)).unwrap());
        // on the line between the centres (20, 10) and (120, 110), outside both padded boxes
        for q in &p {
            assert!(((q.y - 10.0) - (q.x - 20.0)).abs() < 1e-9, "{q:?}");
        }
        assert!((p[0].y - 24.0).abs() < 1e-9, "leaves through the bottom, 4 pt below it: {:?}", p[0]);
    }

    #[test]
    fn chosen_sides_and_curves() {
        let mut c = Connector::new(NodeId(1), NodeId(2));
        c.from.side = Side::Top;
        c.to.side = Side::Top;
        c.route = Route::Curved;
        let p = c.path_between(r(0.0, 100.0), r(200.0, 100.0)).unwrap();
        let bp = p.to_bezpath();
        let b = kurbo::Shape::bounding_box(&bp);
        assert!(b.y0 < 96.0, "it arcs up over both: {b:?}");
        assert_eq!(Side::parse("Centre"), Some(Side::Center));
        assert_eq!(Route::parse("orthogonal"), Some(Route::Elbow));
        let back: Connector = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
