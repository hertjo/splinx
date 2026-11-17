use super::*;

fn session() -> (Session, u64) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    let id = s.execute("text.create", &json!({"x": 50, "y": 150, "text": "Wave", "size": 40})).unwrap()["id"].as_u64().unwrap();
    (s, id)
}

fn boxes(s: &mut Session, id: u64) -> Vec<Value> {
    s.execute("type.touchInfo", &json!({"id": id})).unwrap()["characters"].as_array().unwrap().clone()
}

fn left(v: &Value) -> (f64, f64) {
    (v["quad"][0][0].as_f64().unwrap(), v["quad"][0][1].as_f64().unwrap())
}

#[test]
fn moves_one_character_and_leaves_the_others() {
    let (mut s, id) = session();
    let before = boxes(&mut s, id);
    let undo = s.doc().unwrap().history.undo.len();
    let r = s.execute("type.touch", &json!({"id": id, "index": 1, "dx": 6, "dy": -10})).unwrap();
    assert_eq!(r["movedAcross"], true);
    assert_eq!(r["baselineShift"], 10.0);
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    let after = boxes(&mut s, id);
    let (b, a) = (left(&before[1]), left(&after[1]));
    assert!((a.0 - b.0 - 6.0).abs() < 0.05 && (a.1 - b.1 + 10.0).abs() < 0.05, "{b:?} → {a:?}");
    for k in [0, 2, 3] {
        let (b, a) = (left(&before[k]), left(&after[k]));
        assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05, "char {k}: {b:?} → {a:?}");
    }
    // Still one text object with the same text.
    let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
    let NodeKind::Text(t) = &n.kind else { panic!() };
    assert_eq!(t.plain_text(), "Wave");
}

#[test]
fn scales_and_turns_a_character() {
    let (mut s, id) = session();
    let r = s.execute("type.touch", &json!({"id": id, "index": 2, "scaleX": 1.5, "scaleY": 2.0, "rotate": 30})).unwrap();
    assert_eq!((r["hScale"].as_f64(), r["vScale"].as_f64(), r["rotation"].as_f64()), (Some(150.0), Some(200.0), Some(30.0)));
    let r = s.execute("type.touch", &json!({"id": id, "index": 2, "rotate": -50})).unwrap();
    assert_eq!(r["rotation"], -20.0);
    let c = &boxes(&mut s, id)[2];
    assert_eq!(c["char"], "v");
}

#[test]
fn the_first_character_of_a_line_moves_up_and_down_only() {
    let (mut s, id) = session();
    let r = s.execute("type.touch", &json!({"id": id, "index": 0, "dx": 8, "dy": 4})).unwrap();
    assert_eq!(r["movedAcross"], false);
    assert_eq!(r["baselineShift"], -4.0);
    assert!(s.execute("type.touch", &json!({"id": id, "index": 9})).is_err());
    assert!(s.execute("type.touch", &json!({"id": id, "index": 1, "scaleX": 0})).is_err());
}

#[test]
fn moves_follow_a_rotated_text_object() {
    let (mut s, id) = session();
    s.execute("select.set", &json!({"ids": [id]})).unwrap();
    s.execute("object.rotate", &json!({"angle": 90})).unwrap();
    let before = boxes(&mut s, id);
    s.execute("type.touch", &json!({"id": id, "index": 1, "dx": 0, "dy": -5})).unwrap();
    let after = boxes(&mut s, id);
    let (b, a) = (left(&before[1]), left(&after[1]));
    assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1 + 5.0).abs() < 0.05, "{b:?} → {a:?}");
}
