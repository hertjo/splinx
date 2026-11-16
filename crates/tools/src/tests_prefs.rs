//! The preferences the tools follow ([`crate::ToolPrefs`]): each test changes one and checks the
//! tool's behaviour follows.

use serde_json::json;
use splinx_doc::{Appearance, Document, Node, NodeId, Selection};
use splinx_geom::{Point, Rect, shapes};

use crate::testutil::*;
use crate::{Action, Mods, PointerEvent, PointerKind, Tool, ToolContext};

fn down(t: &mut dyn Tool, cx: &ToolContext, x: f64, y: f64, mods: Mods) -> Vec<Action> {
    t.pointer(cx, &PointerEvent::new(PointerKind::Down, x, y).with_mods(mods))
}

fn selects(a: &[Action], id: NodeId) -> bool {
    a.iter().any(|a| matches!(a, Action::Exec(c, v) if c == "select.set" && v["ids"] == json!([id.0])))
}

#[test]
fn selection_tolerance_is_how_near_a_click_must_land() {
    let (d, id) = doc_with_rect();
    let (s, p) = (Selection::default(), paint());
    // 5 px right of the right edge (x = 200).
    let mut c = cx(&d, &s, &p);
    c.prefs.path_only = true;
    let mut t = crate::create("selection");
    assert!(!selects(&down(t.as_mut(), &c, 205.0, 150.0, Mods::default()), id), "3 px (the default): a miss");
    c.prefs.selection_tolerance = 8.0;
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 205.0, 150.0, Mods::default()), id), "8 px: a hit");
}

#[test]
fn object_selection_by_path_only_ignores_fills() {
    let (d, id) = doc_with_rect();
    let (s, p) = (Selection::default(), paint());
    let mut c = cx(&d, &s, &p);
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 150.0, 150.0, Mods::default()), id), "off: the fill selects");
    c.prefs.path_only = true;
    let mut t = crate::create("selection");
    assert!(!selects(&down(t.as_mut(), &c, 150.0, 150.0, Mods::default()), id), "on: only the path");
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 100.5, 150.0, Mods::default()), id), "on: the path still does");
}

#[test]
fn command_click_selects_the_object_behind_the_selection() {
    let (mut d, below) = doc_with_rect();
    let l = d.layers[0].id;
    let above = d.alloc_id();
    d.insert(Some(l), 1, Node::path(above, shapes::rectangle(Rect::new(120.0, 120.0, 220.0, 220.0)), Appearance::default_art())).unwrap();
    let mut s = Selection::default();
    s.add(above);
    let p = paint();
    let mut c = cx(&d, &s, &p);
    let cmd = Mods { cmd: true, ..Mods::default() };
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 150.0, 150.0, cmd), below), "on (the default): the one behind");
    c.prefs.cmd_click_behind = false;
    let mut t = crate::create("selection");
    assert!(!selects(&down(t.as_mut(), &c, 150.0, 150.0, cmd), below), "off: a Cmd-click is a click");
}

#[test]
fn snap_to_point_tolerance_is_how_near_a_picked_point_snaps() {
    let (d, id) = doc_with_rect();
    let mut s = Selection::default();
    s.add(id);
    let p = paint();
    let mut c = cx(&d, &s, &p);
    c.smart_guides = false;
    // 4 px from the corner anchor at (100, 100).
    let at = Point::new(104.0, 100.0);
    assert_eq!(crate::guides::snap_pick(&c, at).0, at, "2 px (the default): no snap");
    c.prefs.snap_point_tolerance = 6.0;
    assert_eq!(crate::guides::snap_pick(&c, at).0, Point::new(100.0, 100.0), "6 px: onto the anchor");
}

#[test]
fn corner_widgets_hide_on_corners_more_open_than_the_preference() {
    use crate::corners::CornerWidgets;
    use splinx_doc::{LiveShape, NodeKind};
    // A live rectangle sheared 30°: two corners of 60°, two of 120°.
    let mut d = Document::new(500.0, 500.0);
    let l = d.layers[0].id;
    let id = d.alloc_id();
    let xf = splinx_geom::Affine::new([1.0, 0.0, 30f64.to_radians().tan(), 1.0, 100.0, 100.0]);
    let live = LiveShape::Rectangle { w: 100.0, h: 100.0, radii: [0.0; 4], xf };
    let mut n = Node::path(id, live.to_path(), Appearance::default_art());
    if let NodeKind::Path { live: slot, .. } = &mut n.kind {
        *slot = Some(live);
    }
    d.insert(Some(l), 0, n).unwrap();
    let mut s = Selection::default();
    s.add(id);
    let shown = |above: f64| CornerWidgets::of(&d, &s, 1.0, above).map(|w| w.shown.iter().filter(|x| **x).count());
    assert_eq!(shown(177.0), Some(4), "the default shows all four");
    assert_eq!(shown(90.0), Some(2), "only the 60° corners");
    assert_eq!(shown(45.0), None, "none left: no widgets");
    let p = paint();
    let mut c = cx(&d, &s, &p);
    c.prefs.hide_corner_above = 90.0;
    assert_eq!(CornerWidgets::for_tool(&c).map(|w| w.shown), shown(90.0).and(CornerWidgets::of(&d, &s, 1.0, 90.0).map(|w| w.shown)));
}

#[test]
fn type_object_selection_by_path_only_picks_type_by_its_frame() {
    // 120 × 40 area type at (300, 300).
    let (d, id) = doc_with_area_type();
    let (s, p) = (Selection::default(), paint());
    let mut c = cx(&d, &s, &p);
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 360.0, 320.0, Mods::default()), id), "off: anywhere in the type");
    c.prefs.type_path_only = true;
    let mut t = crate::create("selection");
    assert!(!selects(&down(t.as_mut(), &c, 360.0, 320.0, Mods::default()), id), "on: not in the middle");
    let mut t = crate::create("selection");
    assert!(selects(&down(t.as_mut(), &c, 360.0, 300.5, Mods::default()), id), "on: on its frame");
}

#[test]
fn transform_tools_guides_snap_a_bounding_box_resize() {
    // The selected 100 × 100 square at (100, 100) and another object whose left edge is x = 300.
    let (mut d, a) = doc_with_rect();
    let l = d.layers[0].id;
    let b = d.alloc_id();
    d.insert(Some(l), 1, Node::path(b, shapes::rectangle(Rect::new(300.0, 0.0, 340.0, 40.0)), Appearance::default_art())).unwrap();
    let mut s = Selection::default();
    s.add(a);
    let p = paint();
    // Drag the right handle to x = 298: 2 px short of the edge.
    let width_scale = |c: &ToolContext| {
        let mut t = crate::create("selection");
        down(t.as_mut(), c, 200.0, 150.0, Mods::default());
        let acts = t.pointer(c, &PointerEvent::new(PointerKind::Drag, 298.0, 150.0));
        acts.iter()
            .find_map(|a| match a {
                Action::Preview(_, v) => v["matrix"][0].as_f64(),
                _ => None,
            })
            .unwrap()
    };
    let mut c = cx(&d, &s, &p);
    assert!((width_scale(&c) - 2.0).abs() < 1e-9, "on: the edge lands on x = 300");
    c.prefs.transform_guides = false;
    assert!((width_scale(&c) - 1.98).abs() < 1e-9, "off: where the pointer is");
}
