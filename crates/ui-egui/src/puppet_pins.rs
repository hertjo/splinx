//! Live puppet pins on the canvas: each selected object with a Puppet Pins effect shows its pins where they are at
//! the playhead (where they sit on the drawn outline: a faint ring, joined to the pin when it is moved). The pins sit
//! on the object's own box, so they turn and move with it. Dragging a pin moves it: with the Timeline open it is
//! keyed at the playhead, else its rest offset changes (`anim.puppet {pin, to, t}`, one undo step).
//!
//! With the Puppet Pins row selected in the Appearance panel, a click on the art adds a pin there
//! (`anim.puppet {add}`), and an Alt-click on a pin removes it (`anim.puppet {removePin}`).

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, vec2};
use serde_json::json;
use splinx_doc::animation::{Animation, Prop};
use splinx_doc::{Document, Node, NodeId};
use splinx_effects::puppet;

use crate::SplinxApp;
use crate::theme::Tokens;

/// The pin being dragged: (object, pin, where the pointer is in page points).
#[derive(Clone, Copy)]
struct Drag(NodeId, usize, splinx_geom::Point);

/// Object `id` of the rest pose `doc` as the canvas shows it at `time` (moved, turned and scaled by its animation)
/// with its puppet pins (`dx`, `dy` as keyed then): the node and the effect's parameters.
fn posed(doc: &Document, anim: Option<&Animation>, id: NodeId, time: f64) -> Option<(Node, serde_json::Value)> {
    let n = doc.node(id)?;
    let e = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == puppet::ID)?;
    let mut params = splinx_effects::merged_params(puppet::ID, &e.params);
    let mut shown = n.clone();
    if let Some(a) = anim {
        let xf = a.world_transform_at(doc, id, time);
        if xf != splinx_geom::Affine::IDENTITY {
            shown.transform(xf, true);
        }
        if let Some(list) = params.get_mut("pins").and_then(|v| v.as_array_mut()) {
            for (i, q) in list.iter_mut().enumerate() {
                for axis in ["dx", "dy"] {
                    let prop = Prop::Effect { effect: puppet::ID.into(), param: format!("/pins/{i}/{axis}") };
                    if let Some(v) = a
                        .track(id, &prop)
                        .filter(|tr| !tr.keys.is_empty() || tr.expr.is_some())
                        .and_then(|_| a.value(doc, id, &prop, time))
                        .and_then(|v| v.number())
                    {
                        q[axis] = json!(v);
                    }
                }
            }
        }
    }
    Some((shown, params))
}

/// The object whose Puppet Pins effect is selected in the Appearance panel, when it is selected on the canvas.
fn pin_mode(app: &SplinxApp, ctx: &egui::Context) -> Option<NodeId> {
    let (id, k) = crate::panels::appearance::selected_effect(app, ctx)?;
    let n = app.session.active()?.doc.node(id)?;
    n.appearance.effects.get(k).filter(|e| e.visible && e.id == puppet::ID).map(|_| id)
}

/// The rest pose, the animation the canvas shows (with the Timeline open) and its time.
fn scene(app: &SplinxApp) -> Option<(std::sync::Arc<Document>, f64)> {
    let doc = crate::timeline::rest_doc(app)?;
    let time = doc.animation.as_deref().filter(|_| app.timeline.open).map_or(0.0, |a| a.time(app.timeline.t));
    Some((doc, time))
}

/// A press on the canvas at page point `at`: with the Puppet Pins row selected, a press on the object's art adds a
/// pin there (keyed nowhere: it holds that spot) and is the canvas tool's no more. False: not on the art.
pub fn press(app: &mut SplinxApp, ctx: &egui::Context, at: splinx_geom::Point) -> bool {
    let Some(id) = pin_mode(app, ctx) else { return false };
    let Some((doc, time)) = scene(app) else { return false };
    let anim = doc.animation.as_deref().filter(|_| app.timeline.open);
    let Some((shown, params)) = posed(&doc, anim, id, time) else { return false };
    if puppet::unbent(&shown, &params, at).is_none() {
        return false;
    }
    crate::timeline::unpose(app);
    let mut p = json!({"ids": [id.0], "add": [at.x, at.y]});
    if anim.is_some() {
        p["t"] = json!(time);
    }
    crate::menus::invoke(app, "anim.puppet", p);
    true
}

/// Draw and drag the pins of the selected objects (up to four).
pub fn overlay(app: &mut SplinxApp, ui: &mut Ui, painter: &egui::Painter, xf: &crate::canvas::Xf) {
    let Some(st) = app.session.active() else { return };
    let selected: Vec<NodeId> = st.selection.objects.iter().copied().take(4).collect();
    // the rest pose and the animation: the pins where they are at the playhead, whatever the canvas shows
    let Some((doc, time)) = scene(app) else { return };
    let anim = doc.animation.as_deref().filter(|_| app.timeline.open);
    let t = Tokens::get(ui.ctx());
    let drag_id = ui.id().with("puppet-pin-drag");
    let mut drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
    let mut commit: Option<Drag> = None;
    let mut remove: Option<(NodeId, usize)> = None;
    let adding = pin_mode(app, ui.ctx());
    for id in selected {
        // the object as the canvas shows it: its own box turns and moves with it
        let Some((shown, params)) = posed(&doc, anim, id, time) else { continue };
        let Some(b) = puppet::frame_of(&shown) else { continue };
        let pins = puppet::pins(&params);
        for (i, q) in pins.iter().enumerate() {
            let rest = xf.to_screen(q.rest_on(&b));
            let moving = drag.filter(|d| d.0 == id && d.1 == i).map(|d| d.2);
            let p: Pos2 = xf.to_screen(moving.unwrap_or_else(|| q.at_on(&b)));
            if (p - rest).length() > 2.0 {
                painter.line_segment([rest, p], Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
                painter.circle_stroke(rest, 3.0, Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
            }
            let resp = ui.interact(Rect::from_center_size(p, vec2(16.0, 16.0)), ui.id().with(("puppet-pin", id.0, i)), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("puppet pin {} {i}", id.0)));
            let r = if resp.hovered() || resp.dragged() { 6.5 } else { 5.0 };
            painter.circle(p, r, Color32::from_rgb(0xff, 0xd4, 0x3b), Stroke::new(1.6, t.text_strong));
            painter.circle_filled(p, 1.6, t.text_strong);
            if resp.hovered() && !resp.dragged() {
                let tip = match (adding == Some(id), app.timeline.open) {
                    (true, _) => tl!("drag to bend, Alt-click to remove"),
                    (false, true) => tl!("drag: key at the playhead"),
                    (false, false) => tl!("drag to bend"),
                };
                crate::canvas::canvas_tip(painter, p + vec2(10.0, -10.0), tip, &t);
            }
            if resp.clicked() && ui.input(|inp| inp.modifiers.alt) {
                remove = Some((id, i));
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
    if let Some((id, i)) = remove {
        crate::timeline::unpose(app);
        crate::menus::invoke(app, "anim.puppet", json!({"ids": [id.0], "removePin": i}));
        return;
    }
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

    fn harness(app: SplinxApp) -> egui_kittest::Harness<'static, SplinxApp> {
        egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        )
    }

    fn click(h: &mut egui_kittest::Harness<'static, SplinxApp>, at: egui::Pos2, modifiers: egui::Modifiers) {
        h.event(egui::Event::ModifiersChanged(modifiers));
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(1);
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers });
        h.run_steps(1);
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers });
        h.run_steps(2);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run_steps(1);
    }

    fn pin_count(app: &mut SplinxApp, id: u64) -> usize {
        app.run("anim.puppet", json!({"ids": [id]})).unwrap()["puppets"][0]["pins"].as_array().unwrap().len()
    }

    /// The pins of a bar turned a quarter turn (keyed) stand one above the other on the canvas, as the bar does.
    #[test]
    fn pins_on_the_canvas_turn_with_the_object() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 400})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 50, "y": 190, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.puppet", json!({"ids": [id], "pins": [[60, 200], [340, 200]]})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "rotation", "t": 0, "value": 90})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        let mut h = harness(app);
        h.run_steps(3);
        let (a, b) = (h.get_by_label(&format!("puppet pin {id} 0")).rect().center(), h.get_by_label(&format!("puppet pin {id} 1")).rect().center());
        assert!((a.x - b.x).abs() < 1.0 && (a.y - b.y).abs() > 50.0, "one above the other: {a:?} {b:?}");
        // turned counter-clockwise, the bar's right end (pin 1) is at the top
        assert!(b.y < a.y, "{a:?} {b:?}");
    }

    /// With Puppet Pins selected in the Appearance panel, a click on the art adds a pin there and an Alt-click on a
    /// pin removes it; without the row selected a click on the art adds nothing.
    #[test]
    fn clicking_the_art_adds_a_pin_and_alt_clicking_a_pin_removes_it() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 50, "y": 140, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.puppet", json!({"ids": [id], "pins": [[60, 150], [340, 150]]})).unwrap();
        app.run("select.set", json!({"ids": [id]})).unwrap();
        let mut h = harness(app);
        h.run_steps(3);
        let (a, b) = (h.get_by_label(&format!("puppet pin {id} 0")).rect().center(), h.get_by_label(&format!("puppet pin {id} 1")).rect().center());
        let middle = a + (b - a) * 0.5;
        click(&mut h, middle, egui::Modifiers::NONE);
        assert_eq!(pin_count(h.state_mut(), id), 2, "no pin without the effect row selected");
        let ctx = h.ctx.clone();
        crate::panels::appearance::select_row(h.state_mut(), &ctx, crate::panels::appearance::Sel::Effect(0));
        h.run_steps(2);
        click(&mut h, middle, egui::Modifiers::NONE);
        let r = h.state_mut().run("anim.puppet", json!({"ids": [id]})).unwrap();
        let pins = r["puppets"][0]["pins"].as_array().unwrap().clone();
        assert_eq!(pins.len(), 3, "{r}");
        assert!((pins[2]["x"].as_f64().unwrap() - 200.0).abs() < 3.0 && (pins[2]["y"].as_f64().unwrap() - 150.0).abs() < 3.0, "{r}");
        assert_eq!(h.state_mut().session.active().unwrap().selection.subjects(), &[splinx_doc::NodeId(id)], "the bar stays selected");
        h.run_steps(2);
        let pin = h.get_by_label(&format!("puppet pin {id} 2")).rect().center();
        click(&mut h, pin, egui::Modifiers::ALT);
        assert_eq!(pin_count(h.state_mut(), id), 2, "Alt-click removes the pin");
    }

    /// A pin's hint is drawn on the dark measurement chip in white, so it reads over white art in the dark theme too.
    #[test]
    fn a_pins_hint_sits_on_its_own_chip() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 50, "y": 140, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.puppet", json!({"ids": [id], "pins": [[60, 150], [340, 150]]})).unwrap();
        let mut h = harness(app);
        h.ctx.set_visuals(egui::Visuals::dark());
        h.run_steps(3);
        let pin = h.get_by_label(&format!("puppet pin {id} 1")).rect().center();
        h.event(egui::Event::PointerMoved(pin));
        h.run_steps(3);
        let chip = crate::theme::Tokens::get(&h.ctx).measure_bg;
        let (mut chips, mut white_text) = (0, false);
        fn walk(s: &egui::Shape, chip: egui::Color32, chips: &mut usize, white: &mut bool) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, chip, chips, white)),
                egui::Shape::Rect(r) if r.fill == chip => *chips += 1,
                egui::Shape::Text(t) if t.galley.text().contains("drag to bend") => {
                    *white = t.fallback_color == egui::Color32::WHITE || t.galley.job.sections.iter().all(|s| s.format.color == egui::Color32::WHITE)
                }
                _ => {}
            }
        }
        for c in &h.output().shapes {
            walk(&c.shape, chip, &mut chips, &mut white_text);
        }
        assert!(chips >= 1 && white_text, "chips {chips}, white text {white_text}");
    }
}
