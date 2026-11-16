//! Preferences that change what the engine does: each test changes one and checks the behaviour
//! follows (Edit › Preferences ▸ General).

use serde_json::{Value, json};
use splinx_doc::{LiveShape, NodeKind};
use splinx_tools::{PointerEvent, PointerKind};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
    s
}

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn rect(s: &mut Session, x: f64, y: f64) -> NodeId {
    NodeId(run(s, "shape.rectangle", json!({"x": x, "y": y, "width": 40, "height": 40}))["id"].as_u64().unwrap())
}

fn set(s: &mut Session, key: &str, value: Value) {
    run(s, "prefs.set", json!({"key": key, "value": value}));
}

fn drag(s: &mut Session, from: (f64, f64), to: (f64, f64)) {
    let v = ViewInfo::default();
    s.pointer(&PointerEvent::new(PointerKind::Down, from.0, from.1), v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Drag, to.0, to.1), v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Up, to.0, to.1), v).unwrap();
}

/// The corner radius of the live rectangle last drawn.
fn last_radius(s: &Session) -> f64 {
    let st = s.doc().unwrap();
    let id = *st.selection.objects.first().unwrap();
    match &st.doc.node(id).unwrap().kind {
        NodeKind::Path { live: Some(LiveShape::Rectangle { radii, .. }), .. } => radii[0],
        k => panic!("not a live rectangle: {k:?}"),
    }
}

#[test]
fn corner_radius_is_the_rounded_rectangle_tools_radius() {
    let mut s = session();
    set(&mut s, "cornerRadius", json!(5));
    s.select_tool("roundedRectangle", ViewInfo::default()).unwrap();
    drag(&mut s, (10.0, 10.0), (110.0, 80.0));
    assert!((last_radius(&s) - 5.0).abs() < 1e-9);
    // Changed while the tool is chosen: the next rectangle takes it.
    set(&mut s, "cornerRadius", json!("3 mm"));
    drag(&mut s, (150.0, 150.0), (250.0, 220.0));
    assert!((last_radius(&s) - 3.0 * 72.0 / 25.4).abs() < 1e-6);
}

#[test]
fn double_click_to_isolate_decides_what_a_double_click_on_a_group_does() {
    let mut s = session();
    let (a, b) = (rect(&mut s, 10.0, 10.0), rect(&mut s, 60.0, 10.0));
    run(&mut s, "select.set", json!({"ids": [a.0, b.0]}));
    run(&mut s, "object.group", json!({}));
    run(&mut s, "select.none", json!({}));
    s.select_tool("selection", ViewInfo::default()).unwrap();
    let dbl = PointerEvent::new(PointerKind::DoubleClick, 30.0, 30.0);
    set(&mut s, "doubleClickToIsolate", json!(false));
    s.pointer(&dbl, ViewInfo::default()).unwrap();
    assert!(s.doc().unwrap().isolation.is_none(), "off: no isolation mode");
    set(&mut s, "doubleClickToIsolate", json!(true));
    s.pointer(&dbl, ViewInfo::default()).unwrap();
    assert!(s.doc().unwrap().isolation.is_some(), "on: the group is isolated");
}

#[test]
fn select_same_tint_percent_decides_whether_tints_must_match() {
    let mut s = session();
    run(&mut s, "swatch.new", json!({"name": "Ink", "color": "#cc0066", "spot": true}));
    let (a, b, c) = (rect(&mut s, 10.0, 10.0), rect(&mut s, 60.0, 10.0), rect(&mut s, 110.0, 10.0));
    run(&mut s, "paint.setFill", json!({"ids": [a.0], "swatch": "Ink", "tint": 40}));
    run(&mut s, "paint.setFill", json!({"ids": [b.0], "swatch": "Ink", "tint": 80}));
    run(&mut s, "paint.setFill", json!({"ids": [c.0], "color": "#00ff00"}));
    let same = |s: &mut Session| {
        run(s, "select.set", json!({"ids": [a.0]}));
        run(s, "select.same.fillColor", json!({}));
        let mut ids: Vec<u64> = s.doc().unwrap().selection.objects.iter().map(|i| i.0).collect();
        ids.sort();
        ids
    };
    // Off (the default): any tint of the spot colour.
    assert_eq!(same(&mut s), vec![a.0, b.0]);
    set(&mut s, "selectSameTintPercent", json!(true));
    assert_eq!(same(&mut s), vec![a.0], "on: the tint must match too");
}

#[test]
fn transform_pattern_tiles_moves_pattern_fills_with_the_object() {
    let mut s = session();
    let tile = rect(&mut s, 300.0, 300.0);
    run(&mut s, "select.set", json!({"ids": [tile.0]}));
    run(&mut s, "object.pattern.make", json!({"name": "Dots", "width": 20, "height": 20}));
    run(&mut s, "object.pattern.done", json!({}));
    let r = rect(&mut s, 10.0, 10.0);
    run(&mut s, "paint.setFill", json!({"ids": [r.0], "swatch": "Dots"}));
    run(&mut s, "select.set", json!({"ids": [r.0]}));
    let placement = |s: &Session| match s.doc().unwrap().doc.node(r).unwrap().appearance.fill_paint() {
        splinx_color::Paint::Pattern { xf, .. } => xf.translation(),
        p => panic!("not a pattern: {p:?}"),
    };
    let before = placement(&s);
    run(&mut s, "object.move", json!({"dx": 15, "dy": 0}));
    assert_eq!(placement(&s), before, "off (the default): the tiles stay on the page");
    set(&mut s, "transformPatternTiles", json!(true));
    run(&mut s, "object.move", json!({"dx": 15, "dy": 0}));
    assert!((placement(&s).x - before.x - 15.0).abs() < 1e-9, "on: the tiles move along");
    // A transform's own `patterns` param wins over the preference.
    run(&mut s, "object.move", json!({"dx": 15, "dy": 0, "patterns": false}));
    assert!((placement(&s).x - before.x - 15.0).abs() < 1e-9);
}

// ---------- Selection & Anchor Display ----------

/// Two clicks with `tool` start a path; the pointer then rests at (150, 80). Whether the tool
/// shows the next segment to it.
fn rubber_band(s: &mut Session, tool: &str) -> bool {
    let v = ViewInfo::default();
    s.select_tool(tool, v).unwrap();
    for (x, y) in [(10.0, 10.0), (100.0, 10.0)] {
        s.pointer(&PointerEvent::new(PointerKind::Down, x, y), v).unwrap();
        s.pointer(&PointerEvent::new(PointerKind::Up, x, y), v).unwrap();
    }
    s.pointer(&PointerEvent::new(PointerKind::Move, 150.0, 80.0), v).unwrap();
    s.overlays(v).iter().any(|o| matches!(o, splinx_tools::Overlay::Path { .. }))
}

#[test]
fn rubber_band_preferences_show_the_pen_and_curvature_tools_next_segment() {
    for (tool, key) in [("pen", "penRubberBand"), ("curvature", "curvatureRubberBand")] {
        let mut s = session();
        assert!(rubber_band(&mut s, tool), "{tool}: on (the default), the next segment follows the pointer");
        let mut s = session();
        set(&mut s, key, json!(false));
        assert!(!rubber_band(&mut s, tool), "{tool}: off, no rubber band");
    }
}

#[test]
fn move_locked_artwork_with_artboard_takes_locked_art_along() {
    let x0 = |s: &Session, id: NodeId| s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().x0;
    for on in [false, true] {
        let mut s = session();
        set(&mut s, "moveLockedWithArtboard", json!(on));
        let (free, locked) = (rect(&mut s, 10.0, 10.0), rect(&mut s, 100.0, 10.0));
        run(&mut s, "select.set", json!({"ids": [locked.0]}));
        run(&mut s, "object.lock", json!({}));
        run(&mut s, "artboard.move", json!({"index": 0, "dx": 50, "dy": 0, "moveArt": true}));
        assert_eq!(x0(&s, free), 60.0);
        assert_eq!(x0(&s, locked), if on { 150.0 } else { 100.0 }, "on: {on}");
    }
}

// ---------- Type, Units, Hyphenation ----------

fn first_style(s: &Session, id: NodeId) -> splinx_doc::CharStyle {
    match &s.doc().unwrap().doc.node(id).unwrap().kind {
        NodeKind::Text(t) => t.first_style(),
        _ => panic!("not text"),
    }
}

#[test]
fn type_increments_are_what_the_type_shortcuts_change_by() {
    let mut s = session();
    let id = NodeId(run(&mut s, "text.create", json!({"x": 10, "y": 50, "text": "Hello type", "size": 12}))["id"].as_u64().unwrap());
    run(&mut s, "select.set", json!({"ids": [id.0]}));
    let nudge = |s: &mut Session, attr: &str, steps: i64| run(s, "text.nudgeStyle", json!({"attr": attr, "steps": steps}));
    // The defaults: 2 pt, 20/1000 em, 2 pt.
    nudge(&mut s, "size", 1);
    assert_eq!(first_style(&s, id).size, 14.0);
    set(&mut s, "typeSizeIncrement", json!(0.5));
    nudge(&mut s, "size", -2);
    assert_eq!(first_style(&s, id).size, 13.0);
    // Auto leading starts from its value (120 %).
    nudge(&mut s, "leading", 1);
    assert!((first_style(&s, id).leading.unwrap() - (13.0 * 1.2 + 0.5)).abs() < 1e-9);
    set(&mut s, "trackingIncrement", json!(5));
    nudge(&mut s, "tracking", 3);
    assert_eq!(first_style(&s, id).tracking, 15.0);
    set(&mut s, "baselineShiftIncrement", json!("1 mm"));
    nudge(&mut s, "baselineShift", 1);
    assert!((first_style(&s, id).baseline_shift - 72.0 / 25.4).abs() < 1e-9);
    // A range of the text: only it changes.
    run(&mut s, "text.nudgeStyle", json!({"attr": "size", "steps": 2, "id": id.0, "start": 0, "end": 5}));
    let runs = match &s.doc().unwrap().doc.node(id).unwrap().kind {
        NodeKind::Text(t) => t.runs.clone(),
        _ => panic!("not text"),
    };
    assert_eq!((runs[0].text.as_str(), runs[0].style.size), ("Hello", 14.0));
    assert_eq!(runs.last().unwrap().style.size, 13.0);
}

/// A click with the Type tool at (100, 100); the text object it leaves, if any.
fn type_click(s: &mut Session) -> Option<String> {
    let v = ViewInfo::default();
    s.select_tool("type", v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Down, 100.0, 100.0), v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Up, 100.0, 100.0), v).unwrap();
    s.select_tool("selection", v).unwrap();
    let st = s.doc().unwrap();
    let mut texts = vec![];
    st.doc.walk(|n| {
        if let NodeKind::Text(t) = &n.kind {
            texts.push(t.plain_text());
        }
    });
    texts.pop()
}

#[test]
fn placeholder_text_fills_new_type() {
    let mut s = session();
    assert_eq!(type_click(&mut s), None, "off (the default): new type starts empty (and goes when left so)");
    let mut s = session();
    set(&mut s, "placeholderText", json!(true));
    let text = type_click(&mut s).expect("on: the new type stays, filled");
    assert!(text.starts_with("Sample copy"), "{text}");
}

#[test]
fn hyphenation_exceptions_reach_the_layout() {
    use splinx_text::hyphen::hyphen_points;
    let mut s = session();
    assert!(!hyphen_points("abracadabra").is_empty());
    set(&mut s, "hyphenationExceptions", json!("Abracadabra, kan-ga-roo"));
    assert!(hyphen_points("abracadabra").is_empty(), "never hyphenated");
    assert_eq!(hyphen_points("Kangaroo"), vec![3, 5], "only where marked");
    set(&mut s, "hyphenationExceptions", json!(""));
    assert!(!hyphen_points("abracadabra").is_empty());
}

// ---------- Guides & Grid, Smart Guides ----------

/// Drag with the Rectangle tool from (200, 200) to `to` and leave the button held: the overlays.
fn drawing_overlays(s: &mut Session, to: (f64, f64)) -> Vec<splinx_tools::Overlay> {
    let v = ViewInfo::default();
    s.select_tool("rectangle", v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Down, 200.0, 200.0), v).unwrap();
    s.pointer(&PointerEvent::new(PointerKind::Drag, to.0, to.1), v).unwrap();
    let o = s.overlays(v);
    s.pointer(&PointerEvent::new(PointerKind::Up, to.0, to.1), v).unwrap();
    o
}

#[test]
fn smart_guide_colour_labels_and_measurements_follow_their_preferences() {
    use splinx_tools::Overlay;
    let mut s = session();
    rect(&mut s, 10.0, 10.0);
    // 1 point from the rectangle's corner anchor at (50, 50).
    let o = drawing_overlays(&mut s, (51.0, 51.0));
    let pink = [0xff, 0x4a, 0xf0];
    assert!(o.iter().any(|o| matches!(o, Overlay::Label { text, color, .. } if text == "anchor" && *color == pink)), "{o:?}");
    assert!(o.iter().any(|o| matches!(o, Overlay::Measure { .. })));
    set(&mut s, "smartGuideColor", json!("#00ff00"));
    let o = drawing_overlays(&mut s, (51.0, 51.0));
    assert!(o.iter().any(|o| matches!(o, Overlay::Label { color, .. } if *color == [0, 255, 0])), "{o:?}");
    set(&mut s, "anchorPathLabels", json!(false));
    set(&mut s, "measurementLabels", json!(false));
    let o = drawing_overlays(&mut s, (51.0, 51.0));
    assert!(!o.iter().any(|o| matches!(o, Overlay::Label { .. } | Overlay::Measure { .. })), "{o:?}");
}

#[test]
fn snapping_tolerance_and_alignment_guides_decide_what_a_drawn_point_snaps_to() {
    // A rectangle drawn from (200, 200) to `to` next to a 40 × 40 one at (10, 10), with `prefs`:
    // where its left edge lands.
    let left = |prefs: Value, to: (f64, f64)| {
        let mut s = session();
        if prefs.as_object().is_some_and(|o| !o.is_empty()) {
            run(&mut s, "prefs.set", json!({ "values": prefs }));
        }
        rect(&mut s, 10.0, 10.0);
        drawing_overlays(&mut s, to);
        let st = s.doc().unwrap();
        st.doc.node(*st.selection.objects.first().unwrap()).unwrap().geometric_bounds().unwrap().x0
    };
    // 6 points right of the anchor at (50, 50): out of reach of the default 4.
    assert_eq!(left(json!({}), (56.0, 50.0)), 56.0);
    assert_eq!(left(json!({"snappingTolerance": 8}), (56.0, 50.0)), 50.0, "8 points: onto the anchor");
    // Into line with the rectangle's right edge (x = 50), away from its anchors.
    assert_eq!(left(json!({}), (52.0, 120.0)), 50.0, "alignment guides on: lined up");
    assert_eq!(left(json!({"alignmentGuides": false}), (52.0, 120.0)), 52.0, "off: not lined up");
}

#[test]
fn new_and_opened_documents_take_the_grid_preferences() {
    let mut s = Session::new();
    set(&mut s, "gridlineEvery", json!(50));
    set(&mut s, "gridSubdivisions", json!(5));
    run(&mut s, "file.new", json!({}));
    let g = &s.doc().unwrap().doc.grid;
    assert_eq!((g.spacing, g.subdivisions), (50.0, 5));
}
