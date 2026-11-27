//! Dragging a construction's points on the canvas: each selected construction (`math.construction`, or a member of
//! one) shows a handle on every point that can move: free points (filled) and points on an object (a ring). Dragging a
//! handle moves the point live, everything built from it following each frame (`math.construction.move {to}` as the
//! preview of one interaction, one undo step). A point on a circle, arc or line stays on it. With the Timeline open
//! the drag ends in keys at the playhead (`math.construction.move {to, at}`), so the Timeline plays the move.

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};
use splinx_doc::{Document, NodeId};
use splinx_render::effects;

use crate::SplinxApp;
use crate::theme::Tokens;

/// The point being dragged: (construction, point's name).
#[derive(Clone)]
struct Drag(NodeId, String);

/// The construction `id` is, or is a member of.
fn construction_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    let mut at = Some(id);
    while let Some(i) = at {
        if doc.node(i)?.appearance.effects.iter().any(|e| e.visible && e.id == effects::CONSTRUCTION) {
            return Some(i);
        }
        at = doc.parent_of(i);
    }
    None
}

/// The selected constructions (at most four).
fn selected(app: &SplinxApp) -> Vec<NodeId> {
    let Some(st) = app.session.active() else { return vec![] };
    let mut out: Vec<NodeId> = vec![];
    for &id in st.selection.objects.iter().take(32) {
        if let Some(g) = construction_of(&st.doc, id)
            && !out.contains(&g)
        {
            out.push(g);
        }
    }
    out.truncate(4);
    out
}

/// The handles of construction `g` as the canvas shows it: (name, page point, free: a free point rather than a point
/// on an object).
pub fn handles(doc: &Document, g: NodeId) -> Vec<(String, splinx_geom::Point, bool)> {
    let Some(n) = doc.node(g) else { return vec![] };
    let Some(e) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == effects::CONSTRUCTION) else { return vec![] };
    let params = effects::merged_params(&e.id, &e.params);
    let Some(fig) = effects::Figure::new(&params, n.geometric_bounds().unwrap_or_default()) else { return vec![] };
    let Some(objects) = params.get("objects").and_then(Value::as_object) else { return vec![] };
    let mut out = vec![];
    for (name, def) in objects {
        let free = match def.get("kind").and_then(Value::as_str) {
            Some("point") => true,
            Some("on") => false,
            _ => continue,
        };
        if let Some(p) = fig.value(name).and_then(|v| v.point()) {
            out.push((name.clone(), fig.page(p), free));
        }
    }
    out
}

/// The playhead's time in the animation (with the Timeline open).
fn key_time(app: &SplinxApp) -> Option<f64> {
    if !app.timeline.open {
        return None;
    }
    let doc = crate::timeline::rest_doc(app)?;
    Some(doc.animation.as_deref().map_or(app.timeline.t, |a| a.time(app.timeline.t)))
}

/// Draw the handles of the selected constructions and drag them.
pub fn overlay(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf) {
    let groups = selected(app);
    let drag_id = ui.id().with("construction-point-drag");
    let mut drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
    if groups.is_empty() && drag.is_none() {
        return;
    }
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else { return };
    let t = Tokens::get(ui.ctx());
    let mut moved: Option<(NodeId, String, splinx_geom::Point)> = None;
    let mut ended: Option<(NodeId, String, splinx_geom::Point)> = None;
    for g in groups {
        for (name, at, free) in handles(&doc, g) {
            let p: Pos2 = xf.to_screen(at);
            let resp = ui.interact(Rect::from_center_size(p, vec2(16.0, 16.0)), ui.id().with(("construction-point", g.0, &name)), Sense::drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("construction point {} {name}", g.0)));
            let hot = resp.hovered() || resp.dragged();
            let r = if hot { 6.5 } else { 5.0 };
            if free {
                painter.circle(p, r, Color32::from_rgb(0x1e, 0xaa, 0xf3), Stroke::new(1.6, t.text_strong));
            } else {
                painter.circle_stroke(p, r, Stroke::new(2.2, Color32::from_rgb(0x1e, 0xaa, 0xf3)));
            }
            if resp.hovered() && !resp.dragged() {
                let tip = match (free, app.timeline.open) {
                    (_, true) => tl!("drag: key at the playhead"),
                    (true, false) => tl!("drag: everything built from it follows"),
                    (false, false) => tl!("drag along what it lies on"),
                };
                crate::canvas::canvas_tip(painter, p + vec2(10.0, -10.0), tip, &t);
            }
            if let Some(pp) = resp.interact_pointer_pos() {
                if resp.drag_started() {
                    drag = Some(Drag(g, name.clone()));
                }
                if resp.dragged() && drag.as_ref().is_some_and(|d| d.0 == g && d.1 == name) {
                    moved = Some((g, name.clone(), xf.to_doc(pp)));
                }
            }
            if resp.drag_stopped() && drag.as_ref().is_some_and(|d| d.0 == g && d.1 == name) {
                let to = resp.interact_pointer_pos().map_or(at, |pp| xf.to_doc(pp));
                ended = Some((g, name.clone(), to));
                drag = None;
            }
        }
    }
    ui.data_mut(|m| match &drag {
        Some(d) => {
            m.insert_temp(drag_id, d.clone());
        }
        None => m.remove::<Drag>(drag_id),
    });
    if let Some((g, name, to)) = moved {
        // live: the move is the preview of one interaction, everything following it each frame
        if !app.session.in_interaction() && app.session.begin_interaction("Move Construction Point").is_err() {
            return;
        }
        let _ = app.session.preview("math.construction.move", &json!({"id": g.0, "name": name, "to": [to.x, to.y]}));
    }
    if let Some((g, name, to)) = ended {
        match key_time(app) {
            Some(time) => {
                // keys at the playhead, set on the rest pose
                let _ = app.session.cancel_interaction();
                crate::timeline::unpose(app);
                crate::menus::invoke(app, "math.construction.move", json!({"id": g.0, "name": name, "to": [to.x, to.y], "at": time}));
            }
            None => {
                let _ = app.session.preview("math.construction.move", &json!({"id": g.0, "name": name, "to": [to.x, to.y]}));
                let _ = app.session.commit_interaction();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    fn harness(app: SplinxApp) -> egui_kittest::Harness<'static, SplinxApp> {
        egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        )
    }

    fn drag(h: &mut egui_kittest::Harness<'static, SplinxApp>, from: egui::Pos2, to: egui::Pos2) {
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        for k in 1..=6 {
            h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }

    fn objects() -> serde_json::Value {
        json!({
            "O": {"kind": "point", "x": 0, "y": 0},
            "B": {"kind": "point", "x": 2, "y": 0},
            "c": {"kind": "circle", "of": ["O", "B"]},
            "P": {"kind": "on", "of": ["c"], "t": 1.0},
            "M": {"kind": "midpoint", "of": ["O", "B"]},
        })
    }

    /// Dragging a free point moves it and everything built from it, as one undo step; a point on a circle stays on
    /// the circle; points built from others have no handle.
    #[test]
    fn dragging_a_point_moves_the_figure_in_one_undo_step() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let g = app.run("math.construction.create", json!({"x": 0, "y": 0, "width": 400, "height": 300, "objects": objects()})).unwrap()["id"]
            .as_u64()
            .unwrap();
        let mut h = harness(app);
        h.run_steps(3);
        assert!(h.query_by_label(&format!("construction point {g} M")).is_none(), "a midpoint is built, not dragged");
        let from = h.get_by_label(&format!("construction point {g} B")).rect().center();
        drag(&mut h, from, from + egui::vec2(0.0, -60.0));
        let l = h.state_mut().run("math.construction.list", json!({"id": g})).unwrap();
        let b = l["values"]["B"].as_array().unwrap().clone();
        assert!(b[1].as_f64().unwrap() > 0.5, "B moved up: {l}");
        let m = l["values"]["M"].as_array().unwrap();
        assert!((m[1].as_f64().unwrap() - b[1].as_f64().unwrap() / 2.0).abs() < 1e-9, "M follows");
        h.state_mut().run("edit.undo", json!({})).unwrap();
        let l = h.state_mut().run("math.construction.list", json!({"id": g})).unwrap();
        assert_eq!(l["values"]["B"], json!([2.0, 0.0]), "one undo step");
        // P stays on its circle wherever it is dragged
        h.run_steps(2);
        let from = h.get_by_label(&format!("construction point {g} P")).rect().center();
        drag(&mut h, from, egui::pos2(from.x + 90.0, from.y + 140.0));
        let l = h.state_mut().run("math.construction.list", json!({"id": g})).unwrap();
        let p = l["values"]["P"].as_array().unwrap();
        let r = p[0].as_f64().unwrap().hypot(p[1].as_f64().unwrap());
        assert!((r - 2.0).abs() < 1e-9, "on the circle: {l}");
        assert!((l["objects"]["P"]["t"].as_f64().unwrap() - 1.0).abs() > 0.1, "moved along it");
    }

    /// With the Timeline open, a drag keys the point at the playhead.
    #[test]
    fn with_the_timeline_open_a_drag_keys_the_point() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let g = app.run("math.construction.create", json!({"x": 0, "y": 0, "width": 400, "height": 300, "objects": objects()})).unwrap()["id"]
            .as_u64()
            .unwrap();
        app.run("anim.setKey", json!({"ids": [g], "prop": "effect:math.construction:/objects/B/x", "t": 0, "value": 2})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let mut h = harness(app);
        h.run_steps(3);
        let from = h.get_by_label(&format!("construction point {g} B")).rect().center();
        drag(&mut h, from, from + egui::vec2(-80.0, 0.0));
        let r = h.state_mut().run("anim.list", json!({})).unwrap();
        let tracks = r["tracks"].as_array().unwrap();
        let x = tracks.iter().find(|tr| tr["prop"] == "effect:math.construction:/objects/B/x").expect("B's x is keyed");
        let keys = x["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 2, "{x}");
        assert!(keys[1]["value"].as_f64().unwrap() < 1.5, "{x}");
    }
}
