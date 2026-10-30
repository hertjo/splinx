//! `artboard.finish`: keys merge into the artboard's finish, neutral removes it, bad input is
//! refused without editing, one undo step, and it survives a save.

use serde_json::json;

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn finish(s: &Session, i: usize) -> Option<splinx_doc::Finish> {
    s.doc().unwrap().doc.artboards[i].finish.as_deref().cloned()
}

#[test]
fn keys_merge_and_neutral_removes_it() {
    let mut s = session();
    let r = s.execute("artboard.finish", &json!({"bloom": 0.8, "tone": "filmic"})).unwrap();
    assert_eq!(r["finish"]["bloom"], 0.8);
    s.execute("artboard.finish", &json!({"vignette": 0.4})).unwrap();
    let f = finish(&s, 0).unwrap();
    assert_eq!((f.bloom, f.vignette, f.tone), (0.8, 0.4, splinx_doc::Tone::Filmic), "earlier keys stay");
    s.execute("artboard.finish", &json!({"reset": true, "grain": 0.3})).unwrap();
    let f = finish(&s, 0).unwrap();
    assert_eq!((f.bloom, f.grain), (0.0, 0.3), "reset starts from neutral");
    s.execute("artboard.finish", &json!({"reset": true})).unwrap();
    assert!(finish(&s, 0).is_none(), "neutral: no finish at all");
}

#[test]
fn values_are_clamped_and_bad_requests_change_nothing() {
    let mut s = session();
    s.execute("artboard.finish", &json!({"vignette": 5.0, "exposure": -100})).unwrap();
    let f = finish(&s, 0).unwrap();
    assert_eq!((f.vignette, f.exposure), (1.0, -8.0));
    let before = finish(&s, 0);
    assert!(s.execute("artboard.finish", &json!({"bloom": 1, "sparkle": 2})).is_err(), "unknown key");
    assert!(s.execute("artboard.finish", &json!({"index": 7, "bloom": 1})).is_err(), "no such artboard");
    assert!(s.execute("artboard.finish", &json!({"tone": "sepia"})).is_err(), "unknown tone");
    assert_eq!(finish(&s, 0), before);
}

#[test]
fn every_artboard_one_undo_step_and_saved() {
    let mut s = session();
    s.execute("artboard.new", &json!({"x": 500, "y": 0, "width": 200, "height": 200})).unwrap();
    s.execute("artboard.finish", &json!({"index": "all", "grain": 0.5, "grainSeed": 9})).unwrap();
    assert_eq!(finish(&s, 1).unwrap().grain_seed, 9);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(finish(&s, 0).is_none() && finish(&s, 1).is_none());
    s.execute("edit.redo", &json!({})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let text = serde_json::to_string(&*doc).unwrap();
    let back: splinx_doc::Document = serde_json::from_str(&text).unwrap();
    assert_eq!(back.artboards[1].finish.as_deref().map(|f| f.grain), Some(0.5));
}
