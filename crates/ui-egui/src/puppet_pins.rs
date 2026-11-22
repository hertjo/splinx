//! Live puppet pins on the canvas: each selected object with a Puppet Pins effect shows its pins where they are at
//! the playhead (where they sit on the drawn outline: a faint ring, joined to the pin when it is moved). Dragging a
//! pin moves it: with the Timeline open it is keyed at the playhead, else its rest offset changes
//! (`anim.puppet {pin, to, t}`, one undo step).

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, vec2};
use serde_json::json;
use splinx_doc::NodeId;
use splinx_doc::animation::Prop;
use splinx_effects::puppet;

use crate::SplinxApp;
use crate::theme::Tokens;

/// The pin being dragged: (object, pin, where the pointer is in page points).
#[derive(Clone, Copy)]
struct Drag(NodeId, usize, splinx_geom::Point);

/// Draw and drag the pins of the selected objects (up to four).
pub fn overlay(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf) {
    let Some(st) = app.session.active() else { return };
    let selected: Vec<NodeId> = st.selection.objects.iter().copied().take(4).collect();
    // the rest pose and the animation: the pins where they are at the playhead, whatever the canvas shows
    let Some(doc) = crate::timeline::rest_doc(app) else { return };
    let anim = doc.animation.as_deref().filter(|_| app.timeline.open);
    let time = anim.map_or(0.0, |a| a.time(app.timeline.t));
    let t = Tokens::get(ui.ctx());
    let drag_id = ui.id().with("puppet-pin-drag");
    let mut drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
    let mut commit: Option<Drag> = None;
    for id in selected {
        let Some(n) = doc.node(id) else { continue };
        let Some(e) = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == puppet::ID) else { continue };
        let Some(rest_box) = puppet::box_of(n) else { continue };
        // the box moves with the object (its transform at the playhead)
        let b = anim.map_or(rest_box, |a| a.world_transform_at(&doc, id, time).transform_rect_bbox(rest_box));
        let mut pins = puppet::pins(&e.params);
        if let Some(a) = anim {
            for (i, q) in pins.iter_mut().enumerate() {
                let num = |axis: &str| a.value(&doc, id, &Prop::Effect { effect: puppet::ID.into(), param: format!("/pins/{i}/{axis}") }, time).and_then(|v| v.number());
                q.dx = num("dx").unwrap_or(q.dx);
                q.dy = num("dy").unwrap_or(q.dy);
            }
        }
        for (i, q) in pins.iter().enumerate() {
            let rest = xf.to_screen(q.rest_in(b));
            let moving = drag.filter(|d| d.0 == id && d.1 == i).map(|d| d.2);
            let p: Pos2 = xf.to_screen(moving.unwrap_or_else(|| q.at_in(b)));
            if (p - rest).length() > 2.0 {
                painter.line_segment([rest, p], Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
                painter.circle_stroke(rest, 3.0, Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
            }
            let resp = ui.interact(Rect::from_center_size(p, vec2(16.0, 16.0)), ui.id().with(("puppet-pin", id.0, i)), Sense::drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("puppet pin {} {i}", id.0)));
            let r = if resp.hovered() || resp.dragged() { 6.5 } else { 5.0 };
            painter.circle(p, r, Color32::from_rgb(0xff, 0xd4, 0x3b), Stroke::new(1.6, t.text_strong));
            painter.circle_filled(p, 1.6, t.text_strong);
            if resp.hovered() && !resp.dragged() {
                let tip = if app.timeline.open { tl!("drag: key at the playhead") } else { tl!("drag to bend") };
                painter.text(p + vec2(10.0, -10.0), Align2::LEFT_BOTTOM, tip, FontId::proportional(10.5), t.text_strong);
            }
            if resp.dragged()
                && let Some(pp) = resp.interact_pointer_pos()
            {
                drag = Some(Drag(id, i, xf.to_doc(pp)));
            }
            if resp.drag_stopped()
                && let Some(d) = drag.take().filter(|d| d.0 == id && d.1 == i)
            {
                commit = Some(d);
            }
        }
    }
    ui.data_mut(|m| {
        if let Some(d) = drag {
            m.insert_temp(drag_id, d);
        } else {
            m.remove::<Drag>(drag_id);
        }
    });
    if let Some(Drag(id, i, to)) = commit {
        // the rest pose has the animation (the posed copy on the canvas doesn't)
        crate::timeline::unpose(app);
        let mut p = json!({"ids": [id.0], "pin": i, "to": [to.x, to.y]});
        if app.timeline.open {
            let anim = app.session.active().and_then(|st| st.doc.animation.as_deref().map(|a| a.time(app.timeline.t)));
            p["t"] = json!(anim.unwrap_or(app.timeline.t));
        }
        crate::menus::invoke(app, "anim.puppet", p);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    /// The pins of a selected object show on the canvas; dragging one with the Timeline open keys it at the
    /// playhead, and the rest outline stays a rectangle.
    #[test]
    fn dragging_a_pin_keys_it_at_the_playhead() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 50, "y": 140, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.puppet", json!({"ids": [id], "pins": [[60, 150], [340, 150]]})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "opacity", "t": 0, "value": 100})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let from = h.get_by_label(&format!("puppet pin {id} 1")).rect().center();
        let to = from + egui::vec2(0.0, -50.0);
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        for k in 1..=6 {
            h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
        let r = h.state_mut().run("anim.puppet", json!({"ids": [id], "t": 1})).unwrap();
        let pin = &r["puppets"][0]["pins"][1];
        assert_eq!(pin["keyed"], true, "{r}");
        assert!(pin["at"][1].as_f64().unwrap() < 140.0, "dragged up: {r}");
    }
}
