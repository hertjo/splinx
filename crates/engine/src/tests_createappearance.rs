//! `appearance` on create commands: the new object's paint, stroke and opacity in the same call, one undo step.

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::{LineCap, Node};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn create(s: &mut Session, cmd: &str, p: Value) -> NodeId {
    NodeId(s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd}: {e}"))["id"].as_u64().unwrap())
}

fn node(s: &Session, id: NodeId) -> Node {
    s.doc().unwrap().doc.node(id).unwrap().clone()
}

fn undo_len(s: &Session) -> usize {
    s.doc().unwrap().history.undo.len()
}

fn count(s: &Session) -> usize {
    s.doc().unwrap().doc.layers[0].children().unwrap().len()
}

#[test]
fn a_styled_rectangle_gets_its_paint_stroke_and_opacity_in_one_undo_step() {
    let mut s = session();
    let before = undo_len(&s);
    let style = json!({"fill": "#2f6690", "stroke": "#b94700", "width": 2.5, "cap": "round", "dash": [3, 2], "opacity": 40});
    let id = create(&mut s, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 30, "appearance": style}));
    let n = node(&s, id);
    assert_eq!(n.appearance.fill_paint(), Paint::solid(Color::from_hex("#2f6690").unwrap()));
    let st = n.appearance.stroke().unwrap();
    assert_eq!(st.paint, Paint::solid(Color::from_hex("#b94700").unwrap()));
    assert_eq!((st.width, st.cap), (2.5, LineCap::Round));
    assert_eq!(st.dash.as_ref().map(|d| d.pattern.clone()), Some(vec![3.0, 2.0]));
    assert!((n.opacity - 0.4).abs() < 1e-6, "opacity {}", n.opacity);
    assert_eq!(undo_len(&s), before + 1, "creation and style are one undo step");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count(&s), 0, "one undo removes the styled object");
}

#[test]
fn style_leaves_the_paint_defaults_alone() {
    let mut s = session();
    create(&mut s, "shape.ellipse", json!({"x": 0, "y": 0, "width": 10, "height": 10, "appearance": {"fill": "#ff0000", "width": 6}}));
    s.execute("select.none", &json!({})).unwrap();
    let plain = create(&mut s, "shape.ellipse", json!({"x": 20, "y": 0, "width": 10, "height": 10}));
    let n = node(&s, plain);
    assert_ne!(n.appearance.fill_paint(), Paint::solid(Color::from_hex("#ff0000").unwrap()));
    assert_ne!(n.appearance.stroke().map(|st| st.width), Some(6.0));
}

#[test]
fn none_and_null_remove_fill_or_stroke() {
    let mut s = session();
    let id = create(&mut s, "path.create", json!({"d": "M0 0 L50 50", "appearance": {"fill": null, "stroke": "#000000", "width": 1}}));
    let n = node(&s, id);
    assert_eq!(n.appearance.fill_paint(), Paint::None);
    let id = create(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": {"stroke": "none", "fill": "#00ff00"}}));
    assert!(node(&s, id).appearance.stroke().is_none_or(|st| st.paint == Paint::None));
}

#[test]
fn a_bad_style_creates_nothing_and_says_why() {
    let mut s = session();
    let before = undo_len(&s);
    let e = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": {"colour": "#fff"}})).unwrap_err();
    assert!(e.to_string().contains("unknown appearance key `colour`"), "{e}");
    let e = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": {"fill": "not a colour"}}));
    assert!(e.is_err());
    assert_eq!(count(&s), 0, "the object is taken back out");
    assert_eq!(undo_len(&s), before);
    assert!(s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": "red"})).is_err());
    // text.create keeps `style` for the font style
    let id = create(&mut s, "text.create", json!({"x": 10, "y": 20, "text": "a", "style": "Regular", "appearance": {"fill": "#123456"}}));
    assert!(s.doc().unwrap().doc.node(id).is_some());
}

#[test]
fn style_is_ignored_on_commands_that_do_not_create() {
    let mut s = session();
    let id = create(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": null}));
    assert!(s.doc().unwrap().doc.node(id).is_some());
}

#[test]
fn every_create_command_takes_a_style() {
    let mut s = session();
    let style = json!({"fill": "#123456"});
    for (cmd, p) in [
        ("shape.ellipse", json!({"x": 0, "y": 0, "width": 9, "height": 9})),
        ("shape.polygon", json!({"cx": 50, "cy": 50, "radius": 10})),
        ("shape.star", json!({"cx": 80, "cy": 50, "radius1": 10, "radius2": 5})),
        ("path.create", json!({"d": "M0 0 L10 0 L10 10 Z"})),
        ("text.create", json!({"x": 10, "y": 100, "text": "abc"})),
    ] {
        let mut p = p;
        p["appearance"] = style.clone();
        let id = create(&mut s, cmd, p);
        assert!(s.doc().unwrap().doc.node(id).is_some(), "{cmd}");
    }
}

#[test]
fn a_new_object_takes_its_live_effects_in_the_same_step() {
    let mut s = session();
    let before = undo_len(&s);
    let style = json!({"stroke": "#1eaaf3", "width": 2, "effects": [
        {"effect": "stylize.outerGlow", "params": {"color": "#1eaaf3", "blur": 8, "opacity": 85, "mode": "screen"}},
        {"effect": "stylize.dropShadow"},
    ]});
    let id = create(&mut s, "path.create", json!({"d": "M0 0 C40 60 80 -20 120 40", "appearance": style}));
    let ids: Vec<String> = node(&s, id).appearance.effects.iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids, ["stylize.outerGlow", "stylize.dropShadow"], "in order, on the whole object");
    assert_eq!(node(&s, id).appearance.effects[0].params["blur"], 8);
    assert_eq!(undo_len(&s), before + 1, "creation, style and effects are one undo step");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count(&s), 0);
    for bad in [json!("glow"), json!([{"effect": "stylize.sparkles"}]), json!([{"effect": "stylize.outerGlow", "params": 3}])] {
        let e = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": {"effects": bad}}));
        assert!(e.is_err_and(|e| e.to_string().contains("effects")), "{bad}");
        assert_eq!(count(&s), 0, "nothing is created");
    }
}
