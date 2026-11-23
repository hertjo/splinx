//! Lines in space (`threeD.line`): an open path whose points each have a depth, so it can join two points of a 3D
//! scene at different heights (a query to its nearest neighbours inside a point cloud).
//!
//! The effect's `points` are scene points `[x, y, z]`: x and y on the page, z off it, as flat members are placed
//! (Place in 3D). Every number is keyable (`effect:threeD.line:/points/1/2`), so an expression can make an end follow
//! a moving member. With no points, the path's own anchor points are used at depth `z`. In a 3D scene the line is
//! projected through the scene's camera, point by point, and drawn among the other members by the mean depth of its
//! points; its strokes keep their width on the page whatever the camera's zoom or the line's distance. Outside a
//! scene it is the flat polyline through its points.

use serde_json::Value;
use splinx_doc::{AppearanceItem, Node, NodeKind};
use splinx_geom::{PathData, Point, SubPath};

/// The effect's id.
pub const LINE: &str = "threeD.line";

/// The most points a line takes (the rest are left out).
pub const MAX_POINTS: usize = 10_000;

/// Is this a line in space: a path with a visible `threeD.line` effect?
pub fn is_line(n: &Node) -> bool {
    matches!(n.kind, NodeKind::Path { .. }) && n.appearance.effects.iter().any(|e| e.visible && e.id == LINE)
}

/// The points of line `n` in scene space, at least two, all finite; `None` when it isn't a line.
pub fn points_of(n: &Node) -> Option<Vec<[f64; 3]>> {
    if !is_line(n) {
        return None;
    }
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == LINE)?;
    let mut pts = given_points(&fx.params);
    if pts.len() < 2 {
        let z = fx.params.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()).unwrap_or(0.0);
        pts = match &n.kind {
            NodeKind::Path { path, .. } => {
                path.subpaths.first().map(|sp| sp.anchors.iter().map(|a| [a.p.x, a.p.y, z]).take(MAX_POINTS).collect()).unwrap_or_default()
            }
            _ => vec![],
        };
    }
    (pts.len() >= 2).then_some(pts)
}

/// `points: [[x, y, z], …]` of the effect's parameters (items that aren't two or three finite numbers are left out;
/// a point without z is at 0).
fn given_points(p: &Value) -> Vec<[f64; 3]> {
    let Some(a) = p.get("points").and_then(Value::as_array) else { return vec![] };
    a.iter()
        .filter_map(|q| {
            let q = q.as_array()?;
            let v: Vec<f64> = q.iter().take(3).map(|v| v.as_f64().filter(|v| v.is_finite())).collect::<Option<_>>()?;
            match v[..] {
                [x, y, z] => Some([x, y, z]),
                [x, y] => Some([x, y, 0.0]),
                _ => None,
            }
        })
        .take(MAX_POINTS)
        .collect()
}

/// The flat polyline through the points (x, y) of `p`: the effect outside a scene. The path is unchanged when the
/// effect gives fewer than two points of its own.
pub fn flat(path: &PathData, p: &Value) -> PathData {
    let pts = given_points(p);
    if pts.len() < 2 {
        return path.clone();
    }
    PathData::single(SubPath::polyline(&pts.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), false))
}

/// Line `n` drawn through `project` (a scene point to its place on the page and its view depth, larger is nearer):
/// its art, an open path through the projected points with the line's own paint, strokes divided by `zoom` (the
/// scene's lens enlarges everything after), and the mean depth of its points. `None` when it isn't a line.
pub fn drawn(n: &Node, project: &dyn Fn([f64; 3]) -> ([f64; 2], f64), zoom: f64) -> Option<(f64, Node)> {
    let pts = points_of(n)?;
    let mut depth = 0.0;
    let mut page = Vec::with_capacity(pts.len());
    for q in &pts {
        let (a, d) = project(*q);
        depth += d;
        page.push(Point::new(a[0], a[1]));
    }
    let depth = depth / pts.len() as f64;
    let mut art = n.clone();
    art.appearance.effects.retain(|e| e.id != LINE && !super::is_three_d(&e.id));
    if let NodeKind::Path { path, live, .. } = &mut art.kind {
        *live = None;
        *path = PathData::single(SubPath::polyline(&page, false));
    }
    let k = if zoom.is_finite() && zoom > 0.0 { 1.0 / zoom } else { 1.0 };
    for item in art.appearance.items.iter_mut() {
        if let AppearanceItem::Stroke(s) = item {
            s.width *= k;
            if let Some(d) = s.dash.as_mut() {
                d.pattern.iter_mut().for_each(|v| *v *= k);
                d.offset *= k;
            }
        }
    }
    Some((depth, art))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;
    use splinx_doc::color::{Color, Paint};
    use splinx_doc::{Appearance, Effect, NodeId};

    use super::*;

    /// A 2 pt black line from (0, 0) to (10, 0) with the line effect's `params`.
    pub fn line(id: u64, params: Value) -> Node {
        let path = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(10.0, 0.0)], false));
        let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::None, Paint::solid(Color::BLACK), 2.0));
        n.appearance.effects.push(Effect { id: LINE.into(), params, visible: true });
        n
    }

    #[test]
    fn points_come_from_the_effect_else_the_path() {
        let n = line(1, json!({"points": [[0, 0, 10], [50, 20, -30], ["x"], [1, 2]]}));
        assert_eq!(points_of(&n).unwrap(), vec![[0.0, 0.0, 10.0], [50.0, 20.0, -30.0], [1.0, 2.0, 0.0]]);
        let n = line(1, json!({"z": 7}));
        assert_eq!(points_of(&n).unwrap(), vec![[0.0, 0.0, 7.0], [10.0, 0.0, 7.0]]);
        let n = line(1, json!({"points": [[3, 3, 1]]}));
        assert_eq!(points_of(&n).unwrap(), vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], "one point: the path's");
        let mut hidden = line(1, json!({}));
        hidden.appearance.effects[0].visible = false;
        assert!(points_of(&hidden).is_none());
    }

    #[test]
    fn drawn_through_the_projection_keeps_its_page_width() {
        let n = line(1, json!({"points": [[0, 0, 10], [100, 0, -30]]}));
        let (depth, art) = drawn(&n, &|q| ([q[0] * 2.0, q[1] + q[2]], q[2]), 4.0).unwrap();
        assert_eq!(depth, -10.0, "the mean depth of its points");
        let NodeKind::Path { path, .. } = &art.kind else { panic!() };
        let pts: Vec<Point> = path.subpaths[0].anchors.iter().map(|a| a.p).collect();
        assert_eq!(pts, vec![Point::new(0.0, 10.0), Point::new(200.0, -30.0)]);
        assert!(!path.subpaths[0].closed);
        assert_eq!(art.appearance.stroke().unwrap().width, 0.5, "2 pt shown at a zoom of 4 is drawn at 0.5 before it");
        assert!(art.appearance.effects.is_empty());
    }

    #[test]
    fn in_a_scene_a_line_is_drawn_among_the_members_by_depth_and_under_its_ends() {
        use splinx_doc::Place3d;
        let dot = |id: u64, x: f64, y: f64, z: f64| {
            let path = PathData::single(SubPath::polyline(
                &[Point::new(x - 5.0, y - 5.0), Point::new(x + 5.0, y - 5.0), Point::new(x + 5.0, y + 5.0), Point::new(x - 5.0, y + 5.0)],
                true,
            ));
            let mut n = Node::path(NodeId(id), path, Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0));
            n.place3d = Some(Place3d { z, face: true });
            std::sync::Arc::new(n)
        };
        // seen straight on: a line from a near dot (z 80) to a far one (z −80), its mean depth 0, and two dots off its
        // ends at z 70 and −70
        let ln = line(5, json!({"points": [[50, 50, 80], [150, 50, -80]]}));
        let kids = vec![
            dot(1, 50.0, 50.0, 80.0),
            dot(2, 150.0, 50.0, -80.0),
            dot(3, 100.0, 120.0, 70.0),
            dot(4, 100.0, 140.0, -70.0),
            std::sync::Arc::new(ln),
        ];
        let mut g = Node::group(NodeId(9), kids);
        g.appearance.effects.push(Effect {
            id: super::super::SCENE.into(),
            params: json!({"rotateX": 0, "rotateY": 0, "rotateZ": 0}),
            visible: true,
        });
        let art = super::super::three_d_art(&g).unwrap();
        let mut order = vec![];
        art.walk(&mut |n: &Node| {
            if n.children().is_none() {
                order.push(n.id.0);
            }
        });
        let at = |id: u64| order.iter().position(|x| *x == id).unwrap();
        assert!(at(5) < at(1) && at(5) < at(2), "under both its ends: {order:?}");
        assert_eq!(order, vec![4, 5, 2, 3, 1]);
        assert!(at(4) < at(5) && at(5) < at(3), "after the far dot, before the near one: {order:?}");
    }

    #[test]
    fn outside_a_scene_it_is_the_flat_polyline() {
        let p = PathData::single(SubPath::polyline(&[Point::new(0.0, 0.0), Point::new(1.0, 1.0)], false));
        let out = flat(&p, &json!({"points": [[5, 5, 100], [9, 1, -4], [2, 2, 0]]}));
        let pts: Vec<Point> = out.subpaths[0].anchors.iter().map(|a| a.p).collect();
        assert_eq!(pts, vec![Point::new(5.0, 5.0), Point::new(9.0, 1.0), Point::new(2.0, 2.0)]);
        assert_eq!(flat(&p, &json!({})), p);
    }
}
