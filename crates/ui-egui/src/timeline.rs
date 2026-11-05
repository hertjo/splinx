//! The Timeline (Window › Timeline): the document's keyframe animation ([`splinx_doc::animation`]) at a playhead.
//!
//! A strip under the canvas: play / pause, back to the start, the time, loop, the length and frame rate, and + Key
//! (a key at the playhead on the selected objects, with the value each has there now). Below, a ruler to scrub on and
//! a row per animated object (the selected ones, else all of them), its properties beneath it, each key a diamond:
//! click to select it (and move the playhead there), drag it to another time, right-click for its ease or to delete
//! it, Delete removes the selected key. While the Timeline is open, the canvas shows the document at the playhead.
//!
//! `timeline.show`, `timeline.seek`, `timeline.play` and `timeline.status` drive it from scripts and agents; the keys
//! themselves are `anim.*` commands (one undo step each).

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use splinx_doc::animation::{Animation, Prop};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;
use crate::theme::Tokens;

/// The Timeline's state (not saved with the document).
#[derive(Default)]
pub struct Timeline {
    /// The strip is shown.
    pub open: bool,
    /// The playhead, in seconds.
    pub t: f64,
    /// Playing since (wall-clock ms, the playhead then).
    playing: Option<(f64, f64)>,
    /// The key last clicked: (object, property, time).
    selected: Option<(NodeId, Prop, f64)>,
    /// A key being dragged: (object, property, its time, the time it is dragged to).
    dragging: Option<(NodeId, Prop, f64, f64)>,
    /// The last frame made: (document uid, revision, time) and it.
    cache: Option<((u64, u64, u64), Arc<Document>)>,
}

/// Row height, label column width, ruler height.
const ROW: f32 = 20.0;
const LABELS: f32 = 170.0;
const RULER: f32 = 20.0;
/// At most this many rows show (the strip's height follows its rows).
const MAX_ROWS: usize = 12;

impl Timeline {
    pub fn playing(&self) -> bool {
        self.playing.is_some()
    }
}

/// The document as the canvas should show it: at the playhead while the Timeline is open and it has keys.
pub fn frame(app: &mut SplinxApp, doc: &Arc<Document>, uid: u64, revision: u64) -> Option<Arc<Document>> {
    let tl = &mut app.timeline;
    if !tl.open {
        return None;
    }
    let a = doc.animation.as_deref().filter(|a| !a.tracks.is_empty())?;
    let t = a.time(tl.t);
    // a key being dragged shows where it goes
    let preview;
    let anim = if let Some((node, prop, from, to)) = &tl.dragging {
        let mut moved = a.clone();
        if let Some(tr) = moved.tracks.iter_mut().find(|tr| tr.node == *node && tr.prop == *prop)
            && let Some(i) = tr.keys.iter().position(|k| (k.t - from).abs() < 1e-4)
        {
            let k = tr.keys.remove(i);
            tr.set(*to, k.value, Some(k.ease));
        }
        preview = moved;
        &preview
    } else {
        a
    };
    let key = (uid, revision, t.to_bits() ^ u64::from(tl.dragging.is_some()));
    if let Some((k, f)) = &tl.cache
        && *k == key
        && tl.dragging.is_none()
    {
        return Some(f.clone());
    }
    let f = Arc::new(anim.frame(doc, t));
    tl.cache = Some((key, f.clone()));
    Some(f)
}

/// Each frame: move the playhead while playing.
pub fn tick(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some((since, from)) = app.timeline.playing else { return };
    let (duration, looping) = app.session.active().and_then(|s| s.doc.animation.as_deref().map(|a| (a.duration, a.looping))).unwrap_or((5.0, false));
    let t = from + (crate::now_ms() - since) / 1000.0;
    if t >= duration && !looping {
        app.timeline.t = duration;
        app.timeline.playing = None;
    } else {
        app.timeline.t = if looping { t.rem_euclid(duration.max(1e-3)) } else { t };
        ctx.request_repaint();
    }
}

fn play(app: &mut SplinxApp, on: bool) {
    let duration = app.session.active().and_then(|s| s.doc.animation.as_deref().map(|a| a.duration)).unwrap_or(5.0);
    if on {
        // from the start again when at the end
        if app.timeline.t >= duration - 1e-6 {
            app.timeline.t = 0.0;
        }
        app.timeline.open = true;
        app.timeline.playing = Some((crate::now_ms(), app.timeline.t));
    } else {
        app.timeline.playing = None;
    }
}

fn seek(app: &mut SplinxApp, t: f64) {
    app.timeline.t = t.max(0.0);
    if app.timeline.playing.is_some() {
        app.timeline.playing = Some((crate::now_ms(), app.timeline.t));
    }
}

/// The `timeline.*` commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let flag = |cur: bool| p.get("on").and_then(Value::as_bool).unwrap_or(!cur);
    Some(match id {
        "timeline.show" => {
            app.timeline.open = flag(app.timeline.open);
            if !app.timeline.open {
                app.timeline.playing = None;
            }
            Ok(json!(app.timeline.open))
        }
        "timeline.seek" => match p.get("t").and_then(Value::as_f64) {
            Some(t) if t.is_finite() => {
                app.timeline.open = true;
                seek(app, t);
                Ok(json!(app.timeline.t))
            }
            _ => Err("t must be a time in seconds".into()),
        },
        "timeline.play" => {
            let on = flag(app.timeline.playing.is_some());
            play(app, on);
            Ok(json!(on))
        }
        "timeline.status" => Ok(json!({"open": app.timeline.open, "t": app.timeline.t, "playing": app.timeline.playing.is_some()})),
        _ => return None,
    })
}

/// The properties + Key offers: (name, label).
const PROPS: &[(&str, &str)] = &[
    ("x", "Position X"),
    ("y", "Position Y"),
    ("rotation", "Rotation"),
    ("scale", "Scale"),
    ("opacity", "Opacity"),
    ("fill", "Fill colour"),
    ("stroke", "Stroke colour"),
    ("strokeWidth", "Stroke width"),
];

/// A property's label in the rows.
fn label(p: &Prop) -> String {
    match p {
        Prop::Effect { effect, param } => format!("{} {}", effect.rsplit('.').next().unwrap_or(effect), param.trim_start_matches('/').replace('/', ".")),
        other => PROPS.iter().find(|(n, _)| *n == other.name()).map_or(other.name(), |(_, l)| (*l).to_string()),
    }
}

/// The numbers of the selected objects' live effects a key can animate: (property name, label).
fn effect_props(doc: &Document, ids: &[NodeId]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for id in ids {
        let Some(n) = doc.node(*id) else { continue };
        for e in n.appearance.effects.iter().filter(|e| e.visible) {
            let mut push = |path: &str| {
                let name = format!("effect:{}:{path}", e.id);
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, format!("{} › {}", e.id.rsplit('.').next().unwrap_or(&e.id), path.trim_start_matches('/').replace('/', "."))));
                }
            };
            if let Some(o) = e.params.as_object() {
                for (k, v) in o {
                    if v.is_number() {
                        push(&format!("/{k}"));
                    } else if let Some(inner) = v.as_object() {
                        for (k2, v2) in inner {
                            if v2.is_number() {
                                push(&format!("/{k}/{k2}"));
                            }
                        }
                    }
                }
            }
            // a 3D object's turn, and a fog's drift, even when not set yet
            if e.id.starts_with("threeD.") {
                for p in ["/rotateX", "/rotateY", "/rotateZ", "/spin"] {
                    push(p);
                }
                if e.params.get("fog").is_some_and(Value::is_object) {
                    push("/fog/smokeTime");
                }
            }
        }
    }
    out.truncate(24);
    out
}

/// The strip under the canvas, when it is open.
pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    if !app.timeline.open {
        return;
    }
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let anim: Animation = doc.animation.as_deref().cloned().unwrap_or_default();
    let selected: Vec<NodeId> = st.selection.objects.to_vec();
    // the rows: the selected animated objects, else every animated one
    let animated = anim.nodes();
    let shown: Vec<NodeId> = {
        let sel: Vec<NodeId> = animated.iter().copied().filter(|n| selected.contains(n)).collect();
        if sel.is_empty() { animated.clone() } else { sel }
    };
    let mut rows: Vec<(NodeId, Option<Prop>)> = vec![];
    for n in &shown {
        rows.push((*n, None));
        for tr in anim.tracks.iter().filter(|tr| tr.node == *n) {
            rows.push((*n, Some(tr.prop.clone())));
        }
    }
    let extra = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    let t = Tokens::get(ui.ctx());
    let height = 34.0 + RULER + ROW * rows.len().max(1) as f32 + 8.0;
    egui::Panel::bottom("timeline").exact_size(height).frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border))).show(ui, |ui| {
        header(app, ui, &anim, &doc, &selected);
        body(app, ui, &anim, &doc, &rows, extra);
    });
}

fn header(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, doc: &Document, selected: &[NodeId]) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.set_height(32.0);
        if ui.button("⏮").on_hover_text(tl!("Back to the start")).clicked() {
            seek(app, 0.0);
        }
        let playing = app.timeline.playing();
        if ui.button(if playing { "⏸" } else { "▶" }).on_hover_text(if playing { tl!("Pause") } else { tl!("Play") }).clicked() {
            play(app, !playing);
        }
        let now = anim.time(app.timeline.t);
        ui.label(egui::RichText::new(format!("{:>5.2} / {:.2} s", now, anim.duration)).monospace().size(12.0).color(t.text_strong));
        ui.separator();
        let mut looping = anim.looping;
        if ui.checkbox(&mut looping, tl!("Loop")).changed() {
            crate::menus::invoke(app, "anim.settings", json!({"loop": looping}));
        }
        ui.label(egui::RichText::new(tl!("Length")).color(t.text_dim));
        let mut d = anim.duration;
        if ui.add(egui::DragValue::new(&mut d).range(0.1..=600.0).speed(0.1).suffix(" s").max_decimals(2)).changed() {
            crate::menus::invoke(app, "anim.settings", json!({"duration": d}));
        }
        let mut fps = anim.fps;
        if ui.add(egui::DragValue::new(&mut fps).range(1.0..=120.0).speed(1.0).suffix(" fps").max_decimals(0)).changed() {
            crate::menus::invoke(app, "anim.settings", json!({"fps": fps}));
        }
        ui.separator();
        // + Key: a key at the playhead on the selected objects, with the value each has there now
        let enabled = !selected.is_empty();
        let resp = ui.add_enabled(enabled, egui::Button::new(tl!("+ Key ▾"))).on_hover_text(tl!("Set a keyframe at the playhead on the selected objects"));
        egui::Popup::menu(&resp).show(|ui| {
            for (name, lab) in PROPS {
                if ui.button(tl!(lab)).clicked() {
                    crate::menus::invoke(app, "anim.setKey", json!({"prop": name, "t": now}));
                    ui.close();
                }
            }
            let fx = effect_props(doc, selected);
            if !fx.is_empty() {
                ui.separator();
                for (name, lab) in fx {
                    if ui.button(&lab).clicked() {
                        crate::menus::invoke(app, "anim.setKey", json!({"prop": name, "t": now}));
                        ui.close();
                    }
                }
            }
        });
        if !enabled {
            ui.label(egui::RichText::new(tl!("Select an object to key it")).size(11.0).color(t.text_dim));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            if ui.small_button("✕").on_hover_text(tl!("Close the Timeline")).clicked() {
                app.timeline.open = false;
                app.timeline.playing = None;
            }
        });
    });
}

fn body(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, doc: &Document, rows: &[(NodeId, Option<Prop>)], extra: usize) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(pos2(full.left() + LABELS, full.top()), pos2(full.right() - 14.0, full.bottom() - 4.0));
    let duration = anim.duration.max(1e-3);
    let x_of = |s: f64| area.left() + (s / duration).clamp(0.0, 1.0) as f32 * area.width();
    let t_of = |x: f32| ((x - area.left()) / area.width().max(1.0)).clamp(0.0, 1.0) as f64 * duration;
    let painter = ui.painter_at(full);
    // the ruler: whole seconds (or tenths, for a short timeline), scrubbed by click and drag
    let ruler = Rect::from_min_size(pos2(area.left(), area.top()), vec2(area.width(), RULER));
    let rr = ui.interact(ruler, ui.id().with("timeline-ruler"), Sense::click_and_drag());
    if (rr.clicked() || rr.dragged())
        && let Some(p) = rr.interact_pointer_pos()
    {
        seek(app, t_of(p.x));
    }
    painter.rect_filled(ruler, CornerRadius::ZERO, t.panel_darker);
    let step = if duration <= 3.0 { 0.25 } else if duration <= 12.0 { 1.0 } else if duration <= 60.0 { 5.0 } else { 15.0 };
    let mut s = 0.0;
    while s <= duration + 1e-9 {
        let x = x_of(s);
        painter.line_segment([pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())], Stroke::new(1.0, t.text_dim));
        painter.text(pos2(x + 3.0, ruler.top() + 2.0), Align2::LEFT_TOP, format!("{s}s"), FontId::proportional(10.0), t.text_dim);
        s += step;
    }
    // the rows
    let mut y = ruler.bottom();
    let selected_key = app.timeline.selected.clone();
    let mut action: Option<Action> = None;
    for (i, (node, prop)) in rows.iter().enumerate() {
        let row = Rect::from_min_size(pos2(full.left(), y), vec2(full.width(), ROW));
        if i % 2 == 1 {
            painter.rect_filled(row, CornerRadius::ZERO, t.panel_darker.gamma_multiply(0.5));
        }
        let name = match prop {
            None => doc.node(*node).and_then(|n| n.name.clone()).unwrap_or_else(|| format!("Object {}", node.0)),
            Some(p) => format!("   {}", label(p)),
        };
        let color = if prop.is_none() { t.text_strong } else { t.text_dim };
        painter.text(pos2(full.left() + 10.0, row.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.5), color);
        // the keys: the object's row shows all its keys' times, a property's row its own
        let keys: Vec<(Prop, f64)> = match prop {
            Some(p) => anim.track(*node, p).map(|tr| tr.keys.iter().map(|k| (p.clone(), k.t)).collect()).unwrap_or_default(),
            None => {
                let mut ts: Vec<(Prop, f64)> = vec![];
                for tr in anim.tracks.iter().filter(|tr| tr.node == *node) {
                    for k in &tr.keys {
                        if !ts.iter().any(|(_, t0)| (t0 - k.t).abs() < 1e-4) {
                            ts.push((tr.prop.clone(), k.t));
                        }
                    }
                }
                ts
            }
        };
        for (kp, kt) in keys {
            let shown_t = match &app.timeline.dragging {
                Some((n, p, from, to)) if *n == *node && *p == kp && (from - kt).abs() < 1e-4 && prop.is_some() => *to,
                _ => kt,
            };
            let c = pos2(x_of(shown_t), row.center().y);
            let r = if prop.is_none() { 4.0 } else { 5.0 };
            let id = ui.id().with(("key", node.0, kp.name(), (kt * 1e4) as i64, prop.is_none()));
            let resp = ui.interact(Rect::from_center_size(c, vec2(12.0, 14.0)), id, if prop.is_some() { Sense::click_and_drag() } else { Sense::click() });
            let is_sel = prop.is_some() && selected_key.as_ref().is_some_and(|(n, p, st)| n == node && *p == kp && (st - kt).abs() < 1e-4);
            let fill = if is_sel { t.accent } else if resp.hovered() { t.text_strong } else if prop.is_none() { t.text_dim } else { t.text };
            diamond(&painter, c, r, fill);
            if resp.clicked() {
                let (n, kp2) = (*node, kp.clone());
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    app.timeline.selected = Some((n, kp2, kt));
                    seek(app, kt);
                }));
            }
            if prop.is_some() {
                if resp.dragged()
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    app.timeline.dragging = Some((*node, kp.clone(), kt, snap(t_of(p.x), anim.fps)));
                }
                if resp.drag_stopped()
                    && let Some((n, p, from, to)) = app.timeline.dragging.take()
                    && (to - from).abs() > 1e-4
                {
                    action = Some(Box::new(move |app: &mut SplinxApp| {
                        crate::menus::invoke(app, "anim.moveKey", json!({"ids": [n.0], "prop": p.name(), "from": from, "to": to}));
                        app.timeline.selected = Some((n, p, to));
                    }));
                }
                let (n, kp2) = (*node, kp.clone());
                resp.context_menu(|ui| {
                    for (e, lab) in [("linear", "Linear"), ("smooth", "Smooth"), ("in", "Ease in"), ("out", "Ease out"), ("hold", "Hold")] {
                        if ui.button(tl!(lab)).clicked() {
                            crate::menus::invoke(app, "anim.setEase", json!({"ids": [n.0], "prop": kp2.name(), "t": kt, "ease": e}));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(tl!("Delete Keyframe")).clicked() {
                        crate::menus::invoke(app, "anim.removeKey", json!({"ids": [n.0], "prop": kp2.name(), "t": kt}));
                        ui.close();
                    }
                });
            }
        }
        y += ROW;
    }
    if rows.is_empty() {
        painter.text(
            pos2(area.left() + 8.0, y + ROW / 2.0),
            Align2::LEFT_CENTER,
            tl!("No keyframes yet: select an object, move the playhead, and press + Key"),
            FontId::proportional(11.5),
            t.text_dim,
        );
    } else if extra > 0 {
        painter.text(pos2(full.left() + 10.0, y + 6.0), Align2::LEFT_TOP, format!("+{extra} more rows (select fewer objects)"), FontId::proportional(10.5), t.text_dim);
    }
    // the playhead, over everything
    let px = x_of(anim.time(app.timeline.t));
    painter.line_segment([pos2(px, ruler.top()), pos2(px, area.bottom())], Stroke::new(1.5, t.accent));
    painter.add(egui::Shape::convex_polygon(vec![pos2(px - 5.0, ruler.top()), pos2(px + 5.0, ruler.top()), pos2(px, ruler.top() + 7.0)], t.accent, Stroke::NONE));
    // Delete removes the selected key
    if let Some((n, p, kt)) = selected_key.clone()
        && ui.rect_contains_pointer(full)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
    {
        action = Some(Box::new(move |app: &mut SplinxApp| {
            crate::menus::invoke(app, "anim.removeKey", json!({"ids": [n.0], "prop": p.name(), "t": kt}));
            app.timeline.selected = None;
        }));
    }
    ui.allocate_rect(full, Sense::hover());
    if let Some(f) = action {
        f(app);
    }
}

/// What a click or drag in the rows does, run once the rows are drawn.
type Action = Box<dyn FnOnce(&mut SplinxApp)>;

/// `t` on the nearest frame.
fn snap(t: f64, fps: f64) -> f64 {
    let fps = fps.max(1.0);
    (t * fps).round() / fps
}

fn diamond(p: &egui::Painter, c: Pos2, r: f32, fill: Color32) {
    p.add(egui::Shape::convex_polygon(vec![pos2(c.x, c.y - r), pos2(c.x + r, c.y), pos2(c.x, c.y + r), pos2(c.x - r, c.y)], fill, Stroke::new(1.0, Color32::from_black_alpha(90))));
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    #[test]
    fn the_canvas_shows_the_frame_at_the_playhead_while_the_timeline_is_open() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 2, "value": 100})).unwrap();
        let (doc, uid, rev) = {
            let st = app.session.active().unwrap();
            (st.doc.clone(), st.uid, st.revision)
        };
        assert!(super::frame(&mut app, &doc, uid, rev).is_none(), "closed: the rest pose");
        app.run("timeline.seek", json!({"t": 1})).unwrap();
        let f = super::frame(&mut app, &doc, uid, rev).unwrap();
        let cx = f.node(splinx_doc::NodeId(id)).unwrap().geometric_bounds().unwrap().center().x;
        assert!((cx - 110.0).abs() < 1e-6, "{cx}");
        let s = app.run("timeline.status", json!({})).unwrap();
        assert_eq!((s["open"].as_bool(), s["t"].as_f64()), (Some(true), Some(1.0)));
        assert_eq!(app.run("timeline.play", json!({})).unwrap(), json!(true));
        assert!(app.timeline.playing());
        app.run("timeline.show", json!({"on": false})).unwrap();
        assert!(!app.timeline.playing(), "closing stops it");
    }

    #[test]
    fn effect_numbers_are_offered_as_keys() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        app.run("effect.apply", json!({"effect": "threeD.extrude", "params": {"depth": 20, "fog": {"density": 40, "smoke": "plume"}}})).unwrap();
        let st = app.session.active().unwrap();
        let props = super::effect_props(&st.doc, &[splinx_doc::NodeId(id)]);
        let names: Vec<&str> = props.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"effect:threeD.extrude:/depth") && names.contains(&"effect:threeD.extrude:/rotateY") && names.contains(&"effect:threeD.extrude:/fog/smokeTime"), "{names:?}");
    }
}
