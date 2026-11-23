//! View › Check Layout (`document.checkLayout`): each kind of fault, from real glyph and path geometry, and the
//! cases that must stay quiet (a label in its box, a line between glyphs, objects marked lint-ok).

use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::{Appearance, CharStyle, Node, NodeKind, TextObject};
use splinx_geom::{PathData, Point, Rect, SubPath};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 120})).unwrap();
    s
}

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap()
}

fn id_of(v: Value) -> u64 {
    v["id"].as_u64().or_else(|| v["ids"][0].as_u64()).unwrap()
}

fn text(s: &mut Session, x: f64, y: f64, t: &str, size: f64) -> u64 {
    id_of(run(s, "text.create", json!({"x": x, "y": y, "text": t, "size": size})))
}

fn line(s: &mut Session, a: (f64, f64), b: (f64, f64)) -> u64 {
    id_of(run(
        s,
        "path.create",
        json!({"anchors": [{"x": a.0, "y": a.1}, {"x": b.0, "y": b.1}], "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
    ))
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> u64 {
    id_of(run(s, "shape.rectangle", json!({"x": x, "y": y, "width": w, "height": h, "appearance": {"fill": "#dde3f5", "stroke": null}})))
}

fn check(s: &mut Session, p: Value) -> Vec<Value> {
    run(s, "document.checkLayout", p)["issues"].as_array().unwrap().clone()
}

fn kinds(issues: &[Value]) -> Vec<String> {
    issues.iter().map(|i| i["kind"].as_str().unwrap().to_string()).collect()
}

fn of_kind<'a>(issues: &'a [Value], k: &str) -> Vec<&'a Value> {
    issues.iter().filter(|i| i["kind"] == k).collect()
}

/// The glyph ink boxes of a text object, in the document, as the check measures them.
fn glyph_boxes(s: &Session, id: u64) -> Vec<Rect> {
    let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
    let NodeKind::Text(t) = &n.kind else { panic!("not text") };
    splinx_text::layout(splinx_text::FontDb::global(), t)
        .glyphs
        .iter()
        .filter(|g| !g.outline.elements().is_empty())
        .map(|g| t.xf.transform_rect_bbox(kurbo::Shape::bounding_box(&g.outline)))
        .collect()
}

#[test]
fn a_new_document_is_empty() {
    let mut s = session();
    let issues = check(&mut s, json!({}));
    assert_eq!(kinds(&issues), ["empty"]);
    assert_eq!(issues[0]["bounds"], json!([0.0, 0.0, 200.0, 120.0]));
}

#[test]
fn a_clean_figure_has_no_issues() {
    let mut s = session();
    rect(&mut s, 10.0, 10.0, 120.0, 40.0);
    text(&mut s, 20.0, 36.0, "Inside the box", 12.0);
    line(&mut s, (10.0, 80.0), (190.0, 80.0));
    text(&mut s, 20.0, 100.0, "Below the line", 12.0);
    let r = run(&mut s, "document.checkLayout", json!({}));
    assert_eq!(r["issues"], json!([]), "{r}");
    assert_eq!(r["checked"], 4);
}

#[test]
fn overlapping_labels_are_found_glyph_against_glyph() {
    let mut s = session();
    let a = text(&mut s, 20.0, 40.0, "Alpha", 12.0);
    let b = text(&mut s, 24.0, 42.0, "Beta", 12.0);
    let issues = check(&mut s, json!({}));
    let o = of_kind(&issues, "overlap");
    assert_eq!(o.len(), 1, "{issues:?}");
    assert_eq!(o[0]["ids"], json!([a, b]));
    assert!(o[0]["message"].as_str().unwrap().starts_with("text 'Alpha' and 'Beta' overlap by"), "{}", o[0]["message"]);
    // Side by side, a point apart: no overlap.
    let mut s = session();
    let a = text(&mut s, 20.0, 40.0, "Left", 12.0);
    let right = glyph_boxes(&s, a).iter().map(|g| g.x1).fold(0.0, f64::max);
    text(&mut s, right + 1.0, 40.0, "Right", 12.0);
    assert!(of_kind(&check(&mut s, json!({})), "overlap").is_empty());
}

#[test]
fn text_and_images_past_the_artboard_are_off_canvas() {
    let mut s = session();
    let t = text(&mut s, 150.0, 60.0, "Runs past the edge", 12.0);
    let mut png = vec![];
    image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let im = run(
        &mut s,
        "file.place",
        json!({"name": "a.png", "dataBase64": splinx_format::base64_encode(&png), "rect": [-10, 90, 40, 40], "stretch": true}),
    )["ids"][0]
        .as_u64()
        .unwrap();
    let issues = check(&mut s, json!({}));
    let off = of_kind(&issues, "off-canvas");
    assert_eq!(off.len(), 2, "{issues:?}");
    assert_eq!(off[0]["ids"], json!([t]));
    assert!(off[0]["message"].as_str().unwrap().contains("runs past the right edge by"), "{}", off[0]["message"]);
    assert_eq!(off[1]["ids"], json!([im]));
    let m = off[1]["message"].as_str().unwrap();
    assert!(m.starts_with("an image runs past the left edge by 10.0 pt and the bottom edge by 10.0 pt"), "{m}");
}

#[test]
fn a_line_through_the_glyphs_crosses_but_one_between_them_does_not() {
    let mut s = session();
    let t = text(&mut s, 40.0, 60.0, "I       I", 24.0);
    let g = glyph_boxes(&s, t);
    assert_eq!(g.len(), 2);
    // Down the gap between the two letters: inside the label's box, clear of its glyphs.
    let mid = (g[0].x1 + g[1].x0) / 2.0;
    line(&mut s, (mid, 10.0), (mid, 110.0));
    assert!(of_kind(&check(&mut s, json!({})), "crossed").is_empty(), "a line between glyphs is fine");
    // Through the first letter.
    let x = (g[0].x0 + g[0].x1) / 2.0;
    let l = line(&mut s, (x - 3.0, 10.0), (x + 3.0, 110.0));
    let issues = check(&mut s, json!({}));
    let c = of_kind(&issues, "crossed");
    assert_eq!(c.len(), 1, "{issues:?}");
    assert_eq!(c[0]["ids"], json!([t, l]));
    assert_eq!(c[0]["message"], "text 'I       I' is crossed by a line");
}

#[test]
fn a_curve_crosses_by_its_real_shape_not_its_box() {
    let mut s = session();
    let t = text(&mut s, 60.0, 60.0, "Label", 12.0);
    let b = glyph_boxes(&s, t).into_iter().reduce(|a, b| a.union(b)).unwrap();
    // A quarter circle about a point just above the label's top left: its bounding box holds the label, the arc
    // itself stays 60 pt from that point, well clear of it.
    let (cx, cy, r) = (b.x0 - 4.0, b.y0 - 4.0, 60.0);
    assert!(Point::new(cx, cy).distance(Point::new(b.x1, b.y1)) < r - 10.0);
    let k = 0.5523 * r;
    id_of(run(
        &mut s,
        "path.create",
        json!({"anchors": [{"x": cx + r, "y": cy, "out": [cx + r, cy + k]}, {"x": cx, "y": cy + r, "in": [cx + k, cy + r]}],
               "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
    ));
    assert!(of_kind(&check(&mut s, json!({})), "crossed").is_empty());
    // The same arc about a point placed so that it runs through the middle of the third glyph: crossed.
    let g = glyph_boxes(&s, t)[2].center();
    let a = std::f64::consts::FRAC_PI_6;
    let (cx, cy) = (g.x - r * a.cos(), g.y - r * a.sin());
    id_of(run(
        &mut s,
        "path.create",
        json!({"anchors": [{"x": cx + r, "y": cy, "out": [cx + r, cy + k]}, {"x": cx, "y": cy + r, "in": [cx + k, cy + r]}],
               "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
    ));
    assert_eq!(kinds(&check(&mut s, json!({}))), ["crossed"]);
}

#[test]
fn a_label_partly_over_a_shape_is_covered_but_one_inside_a_box_is_not() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "Half on the box", 12.0);
    let g = glyph_boxes(&s, t).into_iter().reduce(|a, b| a.union(b)).unwrap();
    let r = rect(&mut s, g.center().x, 10.0, 100.0, 60.0);
    let issues = check(&mut s, json!({}));
    let c = of_kind(&issues, "covered");
    assert_eq!(c.len(), 1, "{issues:?}");
    assert_eq!(c[0]["ids"], json!([t, r]));
    assert!(c[0]["message"].as_str().unwrap().contains("lies partly over a shape (50 % of it)"), "{}", c[0]["message"]);

    // The label wholly inside a box drawn first (with the box's stroke round it): nothing to report.
    let mut s = session();
    id_of(run(
        &mut s,
        "shape.rectangle",
        json!({"x": 10, "y": 10, "width": 150, "height": 50, "appearance": {"fill": "#dde3f5", "stroke": "#0500b5", "width": 1}}),
    ));
    text(&mut s, 20.0, 40.0, "In its box", 12.0);
    assert_eq!(check(&mut s, json!({})), Vec::<Value>::new());

    // Near a circle: the circle's box takes a corner of the label, the circle itself none of it.
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "Near", 12.0);
    let g = glyph_boxes(&s, t).into_iter().reduce(|a, b| a.union(b)).unwrap();
    run(
        &mut s,
        "shape.ellipse",
        json!({"x": g.x1 - 6.0, "y": g.y1 - 6.0, "width": 60, "height": 60, "appearance": {"fill": "#dde3f5", "stroke": null}}),
    );
    assert!(of_kind(&check(&mut s, json!({})), "covered").is_empty(), "measured by the circle, not its box");
}

#[test]
fn lines_under_a_labels_backdrop_do_not_count() {
    let mut s = session();
    line(&mut s, (10.0, 36.0), (190.0, 36.0));
    let t = text(&mut s, 60.0, 40.0, "On a backdrop", 12.0);
    assert_eq!(kinds(&check(&mut s, json!({}))), ["crossed"]);
    // A backdrop drawn between the line and the label hides the line.
    let g = glyph_boxes(&s, t).into_iter().reduce(|a, b| a.union(b)).unwrap();
    let bg = rect(&mut s, g.x0 - 2.0, g.y0 - 2.0, g.width() + 4.0, g.height() + 4.0);
    s.edit("order", |d, _| {
        // the stack: line, backdrop, label
        let n = d.remove(NodeId(bg)).unwrap();
        let layer = d.layers[0].id;
        d.insert(Some(layer), 1, (*n).clone()).unwrap();
        Ok(())
    })
    .unwrap();
    assert_eq!(check(&mut s, json!({})), Vec::<Value>::new());
}

#[test]
fn small_text_is_tiny() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "fine print", 3.0);
    text(&mut s, 20.0, 80.0, "readable", 12.0);
    let issues = check(&mut s, json!({}));
    assert_eq!(kinds(&issues), ["tiny"]);
    assert_eq!(issues[0]["ids"], json!([t]));
    assert_eq!(issues[0]["message"], "text 'fine print' is 3.0 pt (min 4.5)");
    assert!(check(&mut s, json!({"minPt": 2})).is_empty());
    assert_eq!(kinds(&check(&mut s, json!({"minPt": 14}))), ["tiny", "tiny"]);
}

#[test]
fn lint_ok_in_a_note_or_name_leaves_an_object_out() {
    let mut s = session();
    let t = text(&mut s, 40.0, 60.0, "Crossed on purpose", 12.0);
    let g = glyph_boxes(&s, t).into_iter().reduce(|a, b| a.union(b)).unwrap();
    let l = line(&mut s, (g.x0, g.center().y), (g.x1, g.center().y));
    assert_eq!(kinds(&check(&mut s, json!({}))), ["crossed"]);
    run(&mut s, "attributes.set", json!({"ids": [l], "note": "lint-ok: strikes the label out"}));
    assert_eq!(check(&mut s, json!({})), Vec::<Value>::new());
    run(&mut s, "attributes.set", json!({"ids": [l], "note": ""}));
    assert_eq!(kinds(&check(&mut s, json!({}))), ["crossed"]);
    // A group marked in its name leaves out its members.
    run(&mut s, "select.set", json!({"ids": [l]}));
    let grp = id_of(run(&mut s, "object.group", json!({})));
    s.edit("name", |d, _| {
        d.node_mut(NodeId(grp)).unwrap().name = Some("strike (lint-ok)".into());
        Ok(())
    })
    .unwrap();
    assert_eq!(check(&mut s, json!({})), Vec::<Value>::new());
}

#[test]
fn ids_keep_the_issues_of_those_objects_and_artboard_scopes_the_check() {
    let mut s = session();
    let a = text(&mut s, 20.0, 40.0, "Alpha", 12.0);
    let b = text(&mut s, 24.0, 42.0, "Beta", 12.0);
    let c = text(&mut s, 20.0, 100.0, "tiny", 2.0);
    assert_eq!(kinds(&check(&mut s, json!({}))), ["overlap", "tiny"]);
    assert_eq!(kinds(&check(&mut s, json!({"ids": [b]}))), ["overlap"]);
    assert_eq!(kinds(&check(&mut s, json!({"ids": [c]}))), ["tiny"]);
    let _ = a;
    assert!(s.execute("document.checkLayout", &json!({"artboard": 3})).is_err());
    assert_eq!(kinds(&check(&mut s, json!({"artboard": 0}))), ["overlap", "tiny"]);
}

#[test]
fn equations_are_labels_measured_by_their_outlines() {
    let mut s = session();
    // Two glyph-like contours with a gap between them, typeset at 10 pt; placed at 20 pt.
    let outlines = json!({"d": "M0 0 L4 0 L4 7 L0 7 Z M10 0 L14 0 L14 7 L10 7 Z", "width": 14, "height": 7, "baseline": 7});
    let e =
        id_of(run(&mut s, "equation.create", json!({"latex": "$a\\quad b$", "x": 40, "y": 60, "size": 20, "valign": "top", "outlines": outlines})));
    // The glyphs: x 40–48 and 60–68, y 60–74. A line down the gap (x 54) crosses the equation's box only.
    line(&mut s, (54.0, 40.0), (54.0, 100.0));
    assert!(check(&mut s, json!({})).is_empty(), "{:?}", check(&mut s, json!({})));
    let l = line(&mut s, (44.0, 40.0), (44.0, 100.0));
    let issues = check(&mut s, json!({}));
    assert_eq!(kinds(&issues), ["crossed"]);
    assert_eq!(issues[0]["ids"], json!([e, l]));
    assert!(issues[0]["message"].as_str().unwrap().starts_with("text '$a\\quad b$'"));
}

#[test]
fn ten_thousand_objects_check_quickly() {
    let mut s = session();
    s.edit("many", |d, _| {
        let layer = d.layers[0].id;
        let mut kids = Vec::with_capacity(10_500);
        for i in 0..10_000 {
            let (x, y) = ((i % 100) as f64 * 2.0, (i / 100) as f64 * 1.2);
            let sp = SubPath::polyline(&[Point::new(x, y), Point::new(x + 1.0, y), Point::new(x + 1.0, y + 1.0), Point::new(x, y + 1.0)], true);
            let ap = Appearance::basic(Paint::solid(Color::BLACK), Paint::None, 0.0);
            kids.push(Arc::new(Node::path(d.alloc_id(), PathData::single(sp), ap)));
        }
        for i in 0..500 {
            let (x, y) = ((i % 20) as f64 * 10.0, (i / 20) as f64 * 4.8);
            let t = TextObject::point(Point::new(x, y + 4.0), "ab", CharStyle { size: 4.0, ..CharStyle::default() });
            kids.push(Arc::new(Node::new(d.alloc_id(), NodeKind::Text(Box::new(t)))));
        }
        let g = d.alloc_id();
        d.insert(Some(layer), usize::MAX, Node::group(g, kids)).unwrap();
        Ok(())
    })
    .unwrap();
    let t = Instant::now();
    let r = run(&mut s, "document.checkLayout", json!({"maxIssues": 10}));
    let took = t.elapsed();
    assert_eq!(r["checked"], 10_500);
    assert!(r["truncated"].as_u64().unwrap() > 0, "dense labels over dense dots: many issues");
    // Release builds take a fraction of this; unoptimised test builds are several times slower.
    assert!(took.as_secs_f64() < 10.0, "{took:?}");
}

// ---------- outlined text (scripts' sx.text and sx.tex outside the app) ----------

/// Two glyph-like contours (8 × 10 pt boxes, 4 pt apart) from `x`, top at `y`, as one filled path; tagged as
/// outlined text when `label` is given.
fn outlined(s: &mut Session, x: f64, y: f64, label: Option<Value>) -> u64 {
    let d = format!("M{x} {y} h8 v10 h-8 Z M{} {y} h8 v10 h-8 Z", x + 12.0);
    let mut p = json!({"d": d, "closed": true, "appearance": {"fill": "#16143c", "stroke": null}});
    if let Some(l) = label {
        p["label"] = l;
    }
    id_of(run(s, "path.create", p))
}

#[test]
fn outlined_text_tagged_as_a_label_is_checked_as_one() {
    // Untagged, two overlapping outline paths are just shapes: nothing to say about labels.
    let mut s = session();
    outlined(&mut s, 20.0, 20.0, None);
    outlined(&mut s, 24.0, 24.0, None);
    assert!(of_kind(&check(&mut s, json!({})), "overlap").is_empty());

    // Tagged, they are labels: measured by their contours and named by their text.
    let mut s = session();
    let a = outlined(&mut s, 20.0, 20.0, Some(json!({"text": "Alpha", "size": 12})));
    let b = outlined(&mut s, 24.0, 24.0, Some(json!({"text": "Beta", "size": 12})));
    let issues = check(&mut s, json!({}));
    let over = of_kind(&issues, "overlap");
    assert_eq!(over.len(), 1, "{issues:?}");
    assert_eq!(over[0]["ids"], json!([a, b]));
    assert!(over[0]["message"].as_str().unwrap().contains("'Alpha' and 'Beta'"), "{}", over[0]["message"]);
    assert!(of_kind(&issues, "covered").is_empty(), "a tagged path is no filled shape: {issues:?}");
    let n = s.doc().unwrap().doc.node(NodeId(a)).unwrap().clone();
    assert_eq!(n.attrs.unwrap().label.unwrap().text, "Alpha");
}

#[test]
fn outlined_labels_are_measured_by_their_glyph_contours() {
    let mut s = session();
    outlined(&mut s, 40.0, 40.0, Some(json!({"text": "ab", "size": 3})));
    // A vertical line through the gap between the two contours (x = 50) crosses no glyph.
    line(&mut s, (50.0, 30.0), (50.0, 60.0));
    let issues = check(&mut s, json!({}));
    assert!(of_kind(&issues, "crossed").is_empty(), "{issues:?}");
    // The size it was set at counts for `tiny`.
    assert_eq!(kinds(&of_kind(&issues, "tiny").into_iter().cloned().collect::<Vec<_>>()), ["tiny"]);
    // One through a contour does cross it.
    line(&mut s, (44.0, 30.0), (44.0, 60.0));
    let issues = check(&mut s, json!({}));
    let crossed = of_kind(&issues, "crossed");
    assert_eq!(crossed.len(), 1, "{issues:?}");
    assert!(crossed[0]["message"].as_str().unwrap().contains("'ab'"));
}

#[test]
fn pieces_of_one_outlined_label_never_overlap_each_other() {
    // A label drawn in two colours is two paths sharing a group.
    let mut s = session();
    outlined(&mut s, 20.0, 20.0, Some(json!({"text": "x+y", "size": 12, "group": 7})));
    outlined(&mut s, 24.0, 24.0, Some(json!({"text": "x+y", "size": 12, "group": 7})));
    assert!(of_kind(&check(&mut s, json!({})), "overlap").is_empty());
    // A bad tag is refused.
    let e = s.execute("path.create", &json!({"d": "M0 0 h5 v5 Z", "label": {"text": "x"}}));
    assert!(e.is_err());
}
