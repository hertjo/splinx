//! Geometric constructions: Trim at Crossings (the stretch at a point, the stretches a rectangle
//! touches or a line crosses, one undo step, what takes no part), Tangent Circle (two shapes and a
//! radius, three shapes, one circle picked, errors) and Common Tangents (the lines, their paint,
//! one undo step, the cases with no tangent).

use serde_json::{Value, json};
use splinx_doc::{LiveShape, NodeId, NodeKind};
use splinx_geom::{PathData, Point, Vec2};

use crate::Session;

const TRIM: &str = "path.trimAtCrossings";
const TANGENT_CIRCLE: &str = "path.tangentCircle";
const C: &str = "path.commonTangents";


fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn line(s: &mut Session, pts: &[(f64, f64)], closed: bool) -> NodeId {
    let anchors: Vec<Value> = pts.iter().map(|(x, y)| json!({"x": x, "y": y})).collect();
    let id = NodeId(s.execute("path.create", &json!({"anchors": anchors, "closed": closed})).unwrap()["id"].as_u64().unwrap());
    s.execute("select.none", &json!({})).unwrap();
    id
}

/// A line across at y = 100 from x = 0 to 300, and two uprights across it at x = 100 and x = 200.
fn across_and_uprights(s: &mut Session) -> (NodeId, NodeId, NodeId) {
    let h = line(s, &[(0.0, 100.0), (300.0, 100.0)], false);
    let v1 = line(s, &[(100.0, 50.0), (100.0, 150.0)], false);
    let v2 = line(s, &[(200.0, 50.0), (200.0, 150.0)], false);
    (h, v1, v2)
}

fn path(s: &Session, id: NodeId) -> PathData {
    s.doc().unwrap().doc.node(id).unwrap().path_data().unwrap().clone()
}

fn exists(s: &Session, id: NodeId) -> bool {
    s.doc().unwrap().doc.node(id).is_some()
}

/// The first and last anchor of the path's only subpath.
fn ends(s: &Session, id: NodeId) -> (Point, Point) {
    let p = path(s, id);
    assert_eq!(p.subpaths.len(), 1);
    (p.subpaths[0].anchors.first().unwrap().p, p.subpaths[0].anchors.last().unwrap().p)
}

fn near(p: Point, x: f64, y: f64) -> bool {
    p.distance(Point::new(x, y)) < 1e-6
}

fn steps(s: &Session) -> usize {
    s.doc().unwrap().history.undo.len()
}

fn ids(v: &Value) -> Vec<NodeId> {
    v["ids"].as_array().unwrap().iter().map(|x| NodeId(x.as_u64().unwrap())).collect()
}

/// The ids of the first layer's objects, bottom to top.
fn stack(s: &Session) -> Vec<NodeId> {
    s.doc().unwrap().doc.layers[0].children().unwrap().iter().map(|n| n.id).collect()
}

fn set_flags(s: &mut Session, id: NodeId, locked: bool, visible: bool) {
    s.edit("flags", |d, _| {
        let n = d.node_mut(id).unwrap();
        n.locked = locked;
        n.visible = visible;
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_point_between_two_crossings_removes_that_stretch_and_splits_the_path() {
    let mut s = session();
    let (h, v1, v2) = across_and_uprights(&mut s);
    let look = s.doc().unwrap().doc.node(h).unwrap().appearance.clone();
    let (before, n) = (stack(&s), steps(&s));
    let r = s.execute(TRIM, &json!({"at": [150, 101]})).unwrap();
    assert_eq!(r["removed"], json!(1));
    let made = ids(&r);
    assert_eq!(made.len(), 2, "{r}");
    assert_eq!(made[0], h, "the first piece keeps the id");
    let (a, b) = (ends(&s, made[0]), ends(&s, made[1]));
    assert!(near(a.0, 0.0, 100.0) && near(a.1, 100.0, 100.0), "{a:?}");
    assert!(near(b.0, 200.0, 100.0) && near(b.1, 300.0, 100.0), "{b:?}");
    // Both pieces look as the path did and stand where it stood, under the uprights.
    assert!(made.iter().all(|id| s.doc().unwrap().doc.node(*id).unwrap().appearance == look));
    assert_eq!(stack(&s), [made[0], made[1], v1, v2]);
    assert_eq!(before, [h, v1, v2]);
    // The uprights are as they were, nothing got selected, and it is one undo step.
    assert_eq!((path(&s, v1).anchor_count(), path(&s, v2).anchor_count()), (2, 2));
    assert!(s.doc().unwrap().selection.is_empty());
    assert_eq!(steps(&s), n + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(stack(&s), before);
    assert!(near(ends(&s, h).1, 300.0, 100.0));
}

#[test]
fn an_end_stretch_runs_to_the_open_end_and_the_rest_stays_one_path() {
    let mut s = session();
    let (h, ..) = across_and_uprights(&mut s);
    let r = s.execute(TRIM, &json!({"at": [40, 100]})).unwrap();
    assert_eq!((ids(&r), r["removed"].clone()), (vec![h], json!(1)));
    let e = ends(&s, h);
    assert!(near(e.0, 100.0, 100.0) && near(e.1, 300.0, 100.0), "{e:?}");
    // No anchor is added at the crossing the rest runs through.
    assert_eq!(path(&s, h).anchor_count(), 2);
    // A point on no path within the tolerance removes nothing and makes no step.
    let n = steps(&s);
    assert_eq!(s.execute(TRIM, &json!({"at": [250, 110]})).unwrap(), json!({"ids": [], "removed": 0}));
    assert_eq!(s.execute(TRIM, &json!({"at": [250, 110], "tolerance": 0})).unwrap()["removed"], json!(0));
    assert_eq!(steps(&s), n);
    assert_eq!(s.execute(TRIM, &json!({"at": [250, 110], "tolerance": 12})).unwrap()["removed"], json!(1));
    assert!(near(ends(&s, h).1, 200.0, 100.0));
}

#[test]
fn a_closed_path_that_loses_a_stretch_opens() {
    let mut s = session();
    let sq = NodeId(s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 100})).unwrap()["id"].as_u64().unwrap());
    s.execute("select.none", &json!({})).unwrap();
    line(&mut s, &[(50.0, 150.0), (250.0, 150.0)], false);
    // The top half of the square's outline, between the two places the line crosses it.
    let r = s.execute(TRIM, &json!({"at": [150, 100]})).unwrap();
    assert_eq!((ids(&r), r["removed"].clone()), (vec![sq], json!(1)));
    let p = path(&s, sq);
    assert_eq!(p.subpaths.len(), 1);
    assert!(!p.subpaths[0].closed);
    let pts: Vec<Point> = p.subpaths[0].anchors.iter().map(|a| a.p).collect();
    assert_eq!(pts.len(), 4, "{pts:?}");
    assert!(pts.iter().all(|q| q.y >= 150.0 - 1e-6), "only the lower half is left: {pts:?}");
    assert!(pts.iter().any(|q| near(*q, 100.0, 200.0)) && pts.iter().any(|q| near(*q, 200.0, 200.0)));
    // It is a plain path now.
    assert!(matches!(&s.doc().unwrap().doc.node(sq).unwrap().kind, NodeKind::Path { live: None, .. }));
}

#[test]
fn a_rectangle_removes_every_stretch_it_touches_as_one_step() {
    let mut s = session();
    let (h, v1, v2) = across_and_uprights(&mut s);
    let h2 = line(&mut s, &[(0.0, 120.0), (300.0, 120.0)], false);
    let n = steps(&s);
    // Over the middle of both lines across, touching neither upright.
    let r = s.execute(TRIM, &json!({"rect": [140, 90, 20, 40]})).unwrap();
    assert_eq!(r["removed"], json!(2));
    assert_eq!(ids(&r).len(), 4);
    assert_eq!(steps(&s), n + 1, "one undo step");
    assert!(near(ends(&s, h).1, 100.0, 100.0) && near(ends(&s, h2).1, 100.0, 120.0));
    assert_eq!((path(&s, v1).anchor_count(), path(&s, v2).anchor_count()), (2, 2));
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(near(ends(&s, h).1, 300.0, 100.0) && near(ends(&s, h2).1, 300.0, 120.0));
    // A rectangle given from its far corner is the same one; one over empty space removes nothing.
    assert_eq!(s.execute(TRIM, &json!({"rect": [160, 130, -20, -40]})).unwrap()["removed"], json!(2));
    let n = steps(&s);
    assert_eq!(s.execute(TRIM, &json!({"rect": [300, 200, 50, 50]})).unwrap()["removed"], json!(0));
    assert_eq!(steps(&s), n);
    // An upright's stretches: above the upper line, between the two, below the lower. A rectangle
    // over its top end takes the first only.
    assert_eq!(s.execute(TRIM, &json!({"rect": [95, 45, 10, 10]})).unwrap()["removed"], json!(1));
    assert!(near(ends(&s, v1).0, 100.0, 100.0) && near(ends(&s, v1).1, 100.0, 150.0));
}

#[test]
fn a_line_through_points_removes_the_stretches_it_crosses() {
    let mut s = session();
    let (h, v1, v2) = across_and_uprights(&mut s);
    let n = steps(&s);
    // Down through the middle of the line across, then right through the lower end of the second upright.
    let r = s.execute(TRIM, &json!({"points": [[150, 80], [150, 130], [250, 130]]})).unwrap();
    assert_eq!(r["removed"], json!(2));
    assert_eq!(steps(&s), n + 1);
    assert!(near(ends(&s, h).1, 100.0, 100.0));
    assert!(near(ends(&s, v2).0, 200.0, 50.0) && near(ends(&s, v2).1, 200.0, 100.0));
    assert_eq!(path(&s, v1).anchor_count(), 2);
}


#[test]
fn locked_and_hidden_paths_are_not_trimmed_and_do_not_count_as_crossing() {
    let mut s = session();
    let (h, v1, v2) = across_and_uprights(&mut s);
    set_flags(&mut s, v1, true, true);
    set_flags(&mut s, v2, false, false);
    let n = steps(&s);
    // On the locked upright: nothing goes.
    assert_eq!(s.execute(TRIM, &json!({"at": [100, 60]})).unwrap()["removed"], json!(0));
    assert_eq!(steps(&s), n);
    // Neither marks a place on the line across: with nothing else crossing it, it goes whole.
    assert_eq!(s.execute(TRIM, &json!({"at": [150, 100]})).unwrap(), json!({"ids": [], "removed": 1}));
    assert!(!exists(&s, h) && exists(&s, v1) && exists(&s, v2));
}

// ---------- Tangent Circle ----------

fn ellipse(s: &mut Session, x: f64, y: f64, w: f64, h: f64, rotation: f64) -> u64 {
    let id = s.execute("shape.ellipse", &json!({"x": x, "y": y, "width": w, "height": h, "rotation": rotation})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.none", &json!({})).unwrap();
    id
}

fn circle_u(s: &mut Session, cx: f64, cy: f64, r: f64) -> u64 {
    ellipse(s, cx - r, cy - r, 2.0 * r, 2.0 * r, 0.0)
}

fn undo_steps(s: &Session) -> usize {
    s.doc().unwrap().history.undo.len()
}

fn count_objects(s: &Session) -> usize {
    s.doc().unwrap().doc.layers[0].children().unwrap().len()
}

/// The circle path `id` is: (center, radius) from its live ellipse.
fn drawn(s: &Session, id: &Value) -> (Point, f64) {
    let n = s.doc().unwrap().doc.node(NodeId(id.as_u64().unwrap())).unwrap();
    let NodeKind::Path { live: Some(live), .. } = &n.kind else { panic!("not a live shape") };
    let LiveShape::Ellipse { w, h, xf, .. } = live else { panic!("not an ellipse") };
    assert!((w - h).abs() < 1e-9);
    (*xf * Point::new(w / 2.0, h / 2.0), w / 2.0)
}

fn refused(s: &mut Session, p: Value) -> String {
    let (steps, objects) = (undo_steps(s), count_objects(s));
    let e = s.execute(TANGENT_CIRCLE, &p).unwrap_err().to_string();
    assert_eq!((undo_steps(s), count_objects(s)), (steps, objects), "{p} changed the document");
    e
}


#[test]
fn two_circles_and_a_radius_draw_every_circle_as_one_step() {
    let mut s = session();
    let a = circle_u(&mut s, 100.0, 100.0, 10.0);
    let b = circle_u(&mut s, 130.0, 100.0, 10.0);
    s.execute("paint.setFill", &json!({"color": "#12ab34"})).unwrap();
    let steps = undo_steps(&s);
    let r = s.execute(TANGENT_CIRCLE, &json!({"ids": [a, b], "radius": 20})).unwrap();
    assert_eq!(r["found"], 6);
    let ids = r["ids"].as_array().unwrap().clone();
    assert_eq!(ids.len(), 6);
    assert_eq!(undo_steps(&s), steps + 1);
    assert_eq!(count_objects(&s), 8);
    let st = s.doc().unwrap();
    assert_eq!(st.selection.objects.len(), 6);
    let fill = st.doc.node(NodeId(ids[0].as_u64().unwrap())).unwrap().appearance.fill_paint();
    assert_eq!(fill, s.paint.fill);
    // Outside both: 30 from each center, at x = 115.
    let h = (900.0f64 - 225.0).sqrt();
    let centers: Vec<(Point, f64)> = ids.iter().map(|id| drawn(&s, id)).collect();
    for want in [Point::new(115.0, 100.0 - h), Point::new(115.0, 100.0 + h)] {
        // Within the Bézier circles' own error (0.0273% of the radius) of the ideal answer.
        assert!(centers.iter().any(|(c, r)| (*c - want).hypot() < 0.02 && (r - 20.0).abs() < 1e-9), "{centers:?}");
    }
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count_objects(&s), 2);
}

#[test]
fn three_circles_and_one_picked() {
    let mut s = session();
    let ids = [circle_u(&mut s, 100.0, 100.0, 10.0), circle_u(&mut s, 180.0, 100.0, 10.0), circle_u(&mut s, 100.0, 160.0, 10.0)];
    s.execute("select.set", &json!({"ids": ids})).unwrap();
    // The selection: all eight, smallest first; the first is the one outside all three, about the
    // circumcenter (140, 130), 50 from each center.
    let r = s.execute(TANGENT_CIRCLE, &json!({"circle": 1})).unwrap();
    assert_eq!(r["found"], 8);
    let one = r["ids"].as_array().unwrap();
    assert_eq!(one.len(), 1);
    let (c, radius) = drawn(&s, &one[0]);
    assert!((c - Point::new(140.0, 130.0)).hypot() < 0.05 && (radius - 40.0).abs() < 0.05, "{c:?} {radius}");
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("select.set", &json!({"ids": ids})).unwrap();
    assert_eq!(s.execute(TANGENT_CIRCLE, &json!({})).unwrap()["ids"].as_array().unwrap().len(), 8);
    assert!(refused(&mut s, json!({"ids": ids, "circle": 9})).contains("past the last circle found (8)"));
}

// ---------- Common Tangents ----------

fn id_of(v: &Value) -> NodeId {
    NodeId(v["id"].as_u64().unwrap())
}

fn circle(s: &mut Session, cx: f64, cy: f64, r: f64) -> NodeId {
    id_of(&s.execute("shape.ellipse", &json!({"x": cx - r, "y": cy - r, "width": 2.0 * r, "height": 2.0 * r})).unwrap())
}

fn select(s: &mut Session, ids: &[NodeId]) {
    s.execute("select.set", &json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()})).unwrap();
}


/// The ends of each new line, as `ids` lists them.
fn lines(s: &Session, r: &Value) -> Vec<(Point, Point)> {
    let d = &s.doc().unwrap().doc;
    r["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let n = d.node(NodeId(v.as_u64().unwrap())).unwrap();
            let NodeKind::Path { path, .. } = &n.kind else { panic!("not a path") };
            assert_eq!(path.subpaths.len(), 1);
            let sp = &path.subpaths[0];
            assert!(!sp.closed);
            assert_eq!(sp.anchors.len(), 2);
            (sp.anchors[0].p, sp.anchors[1].p)
        })
        .collect()
}

fn close(p: Point, q: Point) -> bool {
    p.distance(q) < 1e-6
}

fn has_line(found: &[(Point, Point)], p: Point, q: Point) -> bool {
    found.iter().any(|(a, b)| (close(*a, p) && close(*b, q)) || (close(*a, q) && close(*b, p)))
}

#[test]
fn two_circles_get_four_tangents_at_the_exact_points_as_one_undo_step() {
    let mut s = session();
    let a = circle(&mut s, 100.0, 200.0, 20.0);
    let b = circle(&mut s, 300.0, 200.0, 40.0);
    select(&mut s, &[a, b]);
    let before = steps(&s);
    let r = s.execute(C, &json!({})).unwrap();
    assert_eq!((r["external"].as_u64(), r["internal"].as_u64(), r["centerline"].is_null()), (Some(2), Some(2), true), "{r}");
    assert_eq!(steps(&s), before + 1);
    let found = lines(&s, &r);
    assert_eq!(found.len(), 4);
    let (c1, c2) = (Point::new(100.0, 200.0), Point::new(300.0, 200.0));
    // External: (c1 - c2) · n = r2 - r1, n.x = -0.1; internal: (c1 - c2) · n = -(r1 + r2), n.x = 0.3.
    for (nx, external) in [(-0.1f64, true), (0.3, false)] {
        for sy in [1.0, -1.0] {
            let n = Vec2::new(nx, sy * (1.0 - nx * nx).sqrt());
            let far = if external { c2 + n * 40.0 } else { c2 - n * 40.0 };
            assert!(has_line(&found, c1 + n * 20.0, far), "{n:?} in {found:?}");
        }
    }
    // The lines are the selection, above the two circles.
    let st = s.doc().unwrap();
    assert_eq!(st.selection.objects.len(), 4);
    let ids: Vec<NodeId> = r["ids"].as_array().unwrap().iter().map(|v| NodeId(v.as_u64().unwrap())).collect();
    let order = st.doc.paint_order([a, b].into_iter().chain(ids.iter().copied()));
    assert_eq!(&order[..2], &[a, b]);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(ids.iter().all(|id| s.doc().unwrap().doc.node(*id).is_none()), "one undo step removes them all");
}

// ---------- Crossings ----------

#[test]
fn crossings_lists_each_place_once_and_changes_nothing() {
    let mut s = session();
    let (h, v1, v2) = across_and_uprights(&mut s);
    let n = steps(&s);
    let r = s.execute("path.crossings", &json!({"ids": [h.0, v1.0, v2.0]})).unwrap();
    let pts = r["points"].as_array().unwrap();
    assert_eq!(pts.len(), 2, "{r}");
    assert_eq!(r["places"][0].as_array().unwrap().len(), 2, "two places on the line across");
    assert_eq!(steps(&s), n);
    // A bow crosses itself once; asked not to look, it doesn't.
    let bow = line(&mut s, &[(0.0, 0.0), (100.0, 100.0), (100.0, 0.0), (0.0, 100.0)], false);
    let r = s.execute("path.crossings", &json!({"ids": [bow.0]})).unwrap();
    assert_eq!(r["points"], json!([[50.0, 50.0]]));
    assert!(s.execute("path.crossings", &json!({"ids": [bow.0], "self": false})).unwrap()["points"].as_array().unwrap().is_empty());
}
