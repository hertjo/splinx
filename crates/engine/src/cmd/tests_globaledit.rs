use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
    s
}

fn id(v: Value) -> u64 {
    v["id"].as_u64().unwrap()
}

fn path_of(s: &Session, id: u64) -> PathData {
    match &s.doc().unwrap().doc.node(NodeId(id)).unwrap().kind {
        NodeKind::Path { path, .. } => path.clone(),
        _ => panic!("not a path"),
    }
}

fn poly(s: &mut Session, pts: &[[f64; 2]]) -> u64 {
    let anchors: Vec<Value> = pts.iter().map(|p| json!({"x": p[0], "y": p[1]})).collect();
    id(s.execute("path.create", &json!({"anchors": anchors, "closed": true})).unwrap())
}

/// A quadrilateral without symmetry (so its fit is unique).
fn shape(s: &mut Session, x: f64, y: f64) -> u64 {
    poly(s, &[[x, y], [x + 40.0, y + 5.0], [x + 30.0, y + 30.0], [x + 8.0, y + 22.0]])
}

fn xform(s: &mut Session, id: u64, cmd: &str, p: Value) {
    s.execute("select.set", &json!({"ids": [id]})).unwrap();
    s.execute(cmd, &p).unwrap();
}

fn ids(v: &Value) -> Vec<u64> {
    v["matches"].as_array().unwrap().iter().map(|m| m["id"].as_u64().unwrap()).collect()
}

#[test]
fn fit_recovers_a_similarity_transform() {
    let x = [Point::new(0.0, 0.0), Point::new(4.0, 1.0), Point::new(3.0, 5.0), Point::new(-1.0, 2.0)];
    let t = Affine::translate((10.0, -3.0)) * Affine::rotate(0.7) * Affine::scale(2.5);
    let y: Vec<Point> = x.iter().map(|p| t * *p).collect();
    let f = fit(&x, &y, false).unwrap();
    assert!(f.misfit < 1e-12, "{f:?}");
    assert!((f.scale - 2.5).abs() < 1e-12 && (f.rotation + 0.7f64.to_degrees()).abs() < 1e-9);
    let fy: Vec<Point> = x.iter().map(|p| f.xf * *p).collect();
    assert!(fy.iter().zip(&y).all(|(a, b)| (*a - *b).hypot() < 1e-9));
    // A mirror image fits only with reflection allowed.
    let m: Vec<Point> = x.iter().map(|p| Point::new(-p.x, p.y)).collect();
    assert!(fit(&x, &m, false).unwrap().misfit > 0.1);
    let r = fit(&x, &m, true).unwrap();
    assert!(r.reflected && r.misfit < 1e-12);
    assert!(fit(&x[..1], &y[..1], false).is_none());
}

#[test]
fn finds_moved_rotated_scaled_copies_but_not_other_shapes() {
    let mut s = session();
    let a = shape(&mut s, 20.0, 20.0);
    let moved = shape(&mut s, 200.0, 50.0);
    let rotated = shape(&mut s, 300.0, 200.0);
    xform(&mut s, rotated, "object.rotate", json!({"angle": 50}));
    let scaled = shape(&mut s, 100.0, 250.0);
    xform(&mut s, scaled, "object.scale", json!({"sx": 150}));
    let other = poly(&mut s, &[[400.0, 20.0], [440.0, 20.0], [440.0, 60.0], [400.0, 60.0]]);
    let r = s.execute("select.sameShape", &json!({"id": a})).unwrap();
    let mut m = ids(&r);
    m.sort();
    assert_eq!(m, vec![moved, rotated, scaled]);
    assert!(!m.contains(&other));
    let same_size = ids(&s.execute("select.sameShape", &json!({"id": a, "size": "same"})).unwrap());
    assert!(same_size.contains(&moved) && same_size.contains(&rotated) && !same_size.contains(&scaled));
    let no_rot = ids(&s.execute("select.sameShape", &json!({"id": a, "rotation": false})).unwrap());
    assert!(!no_rot.contains(&rotated) && no_rot.contains(&scaled));
    // Drawn from another corner, and the other way round: still the same shape.
    let start_shift = poly(&mut s, &[[440.0, 305.0], [430.0, 330.0], [408.0, 322.0], [400.0, 300.0]]);
    let reversed = poly(&mut s, &[[500.0, 300.0], [508.0, 322.0], [530.0, 330.0], [540.0, 305.0]]);
    let m = ids(&s.execute("select.sameShape", &json!({"id": a})).unwrap());
    assert!(m.contains(&start_shift) && m.contains(&reversed), "{m:?}");
}

#[test]
fn edits_of_the_source_reach_the_copies_in_one_undo_step() {
    let mut s = session();
    let a = shape(&mut s, 20.0, 20.0);
    let b = shape(&mut s, 200.0, 50.0);
    let c = shape(&mut s, 300.0, 200.0);
    xform(&mut s, c, "object.rotate", json!({"angle": 90}));
    s.execute("select.set", &json!({"ids": [b]})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#ff0000"})).unwrap();
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    let r = s.execute("select.globalEdit", &json!({})).unwrap();
    assert_eq!(r["on"], true);
    assert_eq!(ids(&r).len(), 2);
    let undo = s.doc().unwrap().history.undo.len();
    // Move the second anchor of the source.
    s.execute("path.setAnchors", &json!({"id": a, "subpaths": [{"anchors": [{"x": 20, "y": 20}, {"x": 70, "y": 10}, {"x": 50, "y": 50}, {"x": 28, "y": 42}], "closed": true}]})).unwrap();
    assert_eq!(path_of(&s, a).subpaths[0].anchors[1].p, Point::new(70.0, 10.0));
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    // b is a copy moved by (180, 30): its anchor moved the same way.
    let pb = path_of(&s, b).subpaths[0].anchors[1].p;
    assert!((pb - Point::new(250.0, 40.0)).hypot() < 1e-6, "{pb:?}");
    // c was rotated 90° about its centre: the edit rotated with it.
    let f = fit(
        &signature(s.doc().unwrap().doc.node(NodeId(a)).unwrap()).unwrap().1,
        &signature(s.doc().unwrap().doc.node(NodeId(c)).unwrap()).unwrap().1,
        false,
    )
    .unwrap();
    assert!(f.misfit < 1e-9 && (f.rotation - 90.0).abs() < 1e-6, "{f:?}");
    // b kept its red fill (matched on shape alone).
    let fill = s.doc().unwrap().doc.node(NodeId(b)).unwrap().appearance.fill_paint().color().unwrap().to_hex();
    assert_eq!(fill.to_lowercase(), "#ff0000");
    // Undo takes back the source's edit and the copies'.
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(path_of(&s, b).subpaths[0].anchors[1].p, Point::new(240.0, 55.0));
    // Moving the source as a whole moves only it.
    xform(&mut s, a, "object.move", json!({"dx": 5, "dy": 5}));
    assert_eq!(path_of(&s, b).subpaths[0].anchors[0].p, Point::new(200.0, 50.0));
    // Stop.
    assert_eq!(s.execute("select.globalEdit", &json!({})).unwrap()["on"], false);
    assert_eq!(s.execute("select.globalEdit.status", &json!({})).unwrap()["on"], false);
}

#[test]
fn appearance_matching_carries_the_look() {
    let mut s = session();
    let a = shape(&mut s, 20.0, 20.0);
    let b = shape(&mut s, 200.0, 50.0);
    let c = shape(&mut s, 300.0, 200.0);
    s.execute("select.set", &json!({"ids": [c]})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#00ff00"})).unwrap();
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    let r = s.execute("select.globalEdit", &json!({"appearance": true})).unwrap();
    assert_eq!(ids(&r), vec![b]);
    s.execute("paint.setFill", &json!({"color": "#0000ff"})).unwrap();
    let hex = |s: &Session, id: u64| s.doc().unwrap().doc.node(NodeId(id)).unwrap().appearance.fill_paint().color().unwrap().to_hex().to_lowercase();
    assert_eq!(hex(&s, b), "#0000ff");
    assert_eq!(hex(&s, c), "#00ff00");
}

#[test]
fn groups_match_part_by_part_and_errors_are_clear() {
    let mut s = session();
    let p1 = shape(&mut s, 20.0, 20.0);
    let p2 = id(s.execute("shape.ellipse", &json!({"x": 30, "y": 60, "width": 20, "height": 10})).unwrap());
    s.execute("select.set", &json!({"ids": [p1, p2]})).unwrap();
    let g = id(s.execute("object.group", &json!({})).unwrap());
    s.execute("select.set", &json!({"ids": [g]})).unwrap();
    let copy = s.execute("edit.duplicate", &json!({"dx": 250, "dy": 0})).unwrap();
    let _ = copy;
    let r = s.execute("select.sameShape", &json!({"id": g})).unwrap();
    assert_eq!(ids(&r).len(), 1);
    // The ellipse alone: its copy inside the duplicated group.
    assert_eq!(ids(&s.execute("select.sameShape", &json!({"id": p2})).unwrap()).len(), 1);
    let t = id(s.execute("text.create", &json!({"x": 10, "y": 300, "text": "x"})).unwrap());
    assert!(s.execute("select.globalEdit", &json!({"id": t})).is_err());
}
