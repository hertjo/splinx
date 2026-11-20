//! The Timeline's graph editor: a number property's value over time as a curve, its keys as points to drag (value
//! up and down, time across) and each stretch's ease as two Bézier handles to drag.
//!
//! The curve is the property as frames draw it (keys, then expression), sampled across the timeline; the axes fit
//! the curve and its handles. A stretch from key (t₀, v₀) to key (t₁, v₁) with the ease `cubic-bezier(x₁, y₁, x₂,
//! y₂)` shows its handles at (t₀ + x₁·Δt, v₀ + y₁·Δv) and (t₀ + x₂·Δt, v₀ + y₂·Δv): dragging one writes the ease
//! back (`anim.setEase`), its time share kept within the stretch. **Easy Ease** flattens the handles beside the
//! selected key (or every key) so the motion leaves and arrives at zero speed (`anim.easyEase`); **Rove** re-times a
//! move's keys for one constant speed along its path (`anim.rove`). Every change is one undo step.

use std::sync::Arc;

use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use splinx_doc::animation::{AnimValue, Animation, Prop};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;
use crate::theme::Tokens;

/// Something to do once the graph is drawn.
type Action = Box<dyn FnOnce(&mut SplinxApp)>;

/// The graph editor's state.
#[derive(Default)]
pub struct GraphState {
    /// Shown instead of the key rows.
    pub on: bool,
    /// The property shown (object, property); none: the first number property of the rows.
    pub focus: Option<(NodeId, Prop)>,
    /// The key last clicked (its time).
    selected: Option<f64>,
    drag: Option<Drag>,
}

#[derive(Clone, Debug)]
enum Drag {
    /// A key: its time, and where it is dragged to (time, value).
    Key { t: f64, to: (f64, f64) },
    /// A stretch's handles while one is dragged: the stretch's first key time and the handles.
    Handle { t: f64, h: [f64; 4] },
}

/// The units commands speak for a property's value (opacity in percent).
fn to_command(prop: &Prop, v: f64) -> f64 {
    if *prop == Prop::Opacity { v * 100.0 } else { v }
}

/// The number properties among `rows` that have keys or an expression.
pub fn number_tracks(anim: &Animation, rows: &[(NodeId, Option<Prop>)]) -> Vec<(NodeId, Prop)> {
    rows.iter()
        .filter_map(|(n, p)| p.clone().map(|p| (*n, p)))
        .filter(|(n, p)| anim.track(*n, p).is_some_and(|tr| tr.keys.iter().all(|k| matches!(k.value, AnimValue::Number(_)))))
        .collect()
}

/// The graph of one property: time → x across `area`, value → y fitted to `lo..hi`.
struct Axes {
    area: Rect,
    duration: f64,
    lo: f64,
    hi: f64,
}

impl Axes {
    fn x(&self, t: f64) -> f32 {
        self.area.left() + (t / self.duration).clamp(0.0, 1.0) as f32 * self.area.width()
    }
    fn y(&self, v: f64) -> f32 {
        self.area.bottom() - ((v - self.lo) / (self.hi - self.lo)) as f32 * self.area.height()
    }
    fn t(&self, x: f32) -> f64 {
        ((x - self.area.left()) / self.area.width().max(1.0)).clamp(0.0, 1.0) as f64 * self.duration
    }
    fn v(&self, y: f32) -> f64 {
        self.lo + (self.area.bottom() - y) as f64 / self.area.height().max(1.0) as f64 * (self.hi - self.lo)
    }
}

/// The handles of a stretch's ease in graph space: its out handle and its in handle.
pub fn handle_points(k0: (f64, f64), k1: (f64, f64), h: [f64; 4]) -> ((f64, f64), (f64, f64)) {
    let (dt, dv) = (k1.0 - k0.0, k1.1 - k0.1);
    ((k0.0 + h[0] * dt, k0.1 + h[1] * dv), (k0.0 + h[2] * dt, k0.1 + h[3] * dv))
}

/// The ease a handle dragged to (t, v) gives the stretch from `k0` to `k1` (the other handle kept): its time share
/// kept within 0–1; a stretch that doesn't change value keeps its value shares.
pub fn dragged(k0: (f64, f64), k1: (f64, f64), mut h: [f64; 4], out: bool, at: (f64, f64)) -> [f64; 4] {
    let (dt, dv) = (k1.0 - k0.0, k1.1 - k0.1);
    let x = if dt.abs() > 1e-9 { ((at.0 - k0.0) / dt).clamp(0.0, 1.0) } else { 0.5 };
    let i = if out { 0 } else { 2 };
    h[i] = (x * 1000.0).round() / 1000.0;
    if dv.abs() > 1e-9 {
        h[i + 1] = (((at.1 - k0.1) / dv) * 1000.0).round() / 1000.0;
    }
    h
}

/// Show the graph in `full` (the rows' area of the Timeline).
pub fn show(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, rest: &Arc<Document>, rows: &[(NodeId, Option<Prop>)], labels: f32) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    let painter = ui.painter_at(full);
    let tracks = number_tracks(anim, rows);
    // the property list on the left: click one to show it
    let mut y = full.top() + 4.0;
    let focus = app.timeline.graph.focus.clone().filter(|f| tracks.contains(f)).or_else(|| tracks.first().cloned());
    for (n, p) in &tracks {
        let name = format!("{} {}", rest.node(*n).and_then(|nd| nd.name.clone()).unwrap_or_else(|| format!("#{}", n.0)), p.name());
        let r = Rect::from_min_size(pos2(full.left() + 6.0, y), vec2(labels - 12.0, 18.0));
        let resp = ui.interact(r, ui.id().with(("graph-prop", n.0, p.name())), Sense::click());
        let label = name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
        let on = focus.as_ref() == Some(&(*n, p.clone()));
        if on {
            painter.rect_filled(r, CornerRadius::same(3), t.accent.gamma_multiply(0.18));
        }
        painter.text(
            pos2(r.left() + 4.0, r.center().y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(11.0),
            if on { t.text_strong } else { t.text_dim },
        );
        if resp.clicked() {
            app.timeline.graph.focus = Some((*n, p.clone()));
            app.timeline.graph.selected = None;
        }
        y += 20.0;
    }
    let Some((node, prop)) = focus else {
        painter.text(
            full.center(),
            Align2::CENTER_CENTER,
            "Select an animated object: its number properties show here",
            FontId::proportional(11.0),
            t.text_dim,
        );
        return;
    };
    let Some(track) = anim.track(node, &prop) else { return };
    let keys: Vec<(f64, f64)> = track.keys.iter().map(|k| (k.t, k.value.number().unwrap_or(0.0))).collect();
    let duration = anim.duration.max(1e-3);
    // the curve as frames draw it
    let samples: Vec<(f64, f64)> = (0..=240)
        .map(|i| {
            let tt = duration * i as f64 / 240.0;
            (tt, anim.value(rest, node, &prop, tt).and_then(|v| v.number()).unwrap_or(0.0))
        })
        .collect();
    let mut handles: Vec<((f64, f64), (f64, f64))> = vec![];
    for (k, w) in keys.windows(2).enumerate() {
        let mut h = crate::graph_editor::ease_handles(track.keys[k].ease);
        if let Some(Drag::Handle { t: ht, h: dh }) = &app.timeline.graph.drag
            && (*ht - w[0].0).abs() < 1e-9
        {
            h = Some(*dh);
        }
        if let Some(h) = h {
            handles.push(handle_points(w[0], w[1], h));
        }
    }
    let (mut lo, mut hi) = samples
        .iter()
        .chain(handles.iter().flat_map(|(a, b)| [a, b]))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (_, v)| (lo.min(*v), hi.max(*v)));
    if !(hi - lo).is_finite() || hi - lo < 1e-6 {
        (lo, hi) = (lo - 1.0, hi + 1.0);
    }
    let pad = (hi - lo) * 0.12;
    let area = Rect::from_min_max(pos2(full.left() + labels, full.top() + 8.0), pos2(full.right() - 110.0, full.bottom() - 10.0));
    let ax = Axes { area, duration, lo: lo - pad, hi: hi + pad };
    painter.rect_filled(area, CornerRadius::same(2), t.panel_darker);
    for v in [lo, (lo + hi) / 2.0, hi] {
        let yy = ax.y(v);
        painter.line_segment([pos2(area.left(), yy), pos2(area.right(), yy)], Stroke::new(1.0, t.border));
        painter.text(
            pos2(area.left() - 4.0, yy),
            Align2::RIGHT_CENTER,
            format!("{:.1}", to_command(&prop, v)),
            FontId::proportional(9.0),
            t.text_dim,
        );
    }
    // the playhead
    let px = ax.x(app.timeline.t);
    painter.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
    let pts: Vec<Pos2> = samples.iter().map(|(tt, v)| pos2(ax.x(*tt), ax.y(*v))).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.0, t.accent)));
    // handles of each stretch, dragged to reshape its ease
    let mut action: Option<Action> = None;
    let pid = prop.name();
    for (k, w) in keys.windows(2).enumerate() {
        let Some(h0) = ease_handles(track.keys[k].ease) else { continue };
        let h = match &app.timeline.graph.drag {
            Some(Drag::Handle { t: ht, h }) if (*ht - w[0].0).abs() < 1e-9 => *h,
            _ => h0,
        };
        let (o, i) = handle_points(w[0], w[1], h);
        for (side, (at, key)) in [(true, (o, w[0])), (false, (i, w[1]))] {
            let (hp, kp) = (pos2(ax.x(at.0), ax.y(at.1)), pos2(ax.x(key.0), ax.y(key.1)));
            painter.line_segment([kp, hp], Stroke::new(1.0, t.text_dim));
            painter.circle_filled(hp, 3.5, t.warning);
            let resp = ui.interact(Rect::from_center_size(hp, vec2(10.0, 10.0)), ui.id().with(("graph-handle", k, side)), Sense::drag());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("ease handle {k} {}", if side { "out" } else { "in" }))
            });
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                app.timeline.graph.drag = Some(Drag::Handle { t: w[0].0, h: dragged(w[0], w[1], h, side, (ax.t(p.x), ax.v(p.y))) });
            }
            if resp.drag_stopped()
                && let Some(Drag::Handle { t: ht, h }) = app.timeline.graph.drag.take()
            {
                let ease = format!("cubic-bezier({}, {}, {}, {})", h[0], h[1], h[2], h[3]);
                let pid = pid.clone();
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    crate::menus::invoke(app, "anim.setEase", json!({"ids": [node.0], "prop": pid, "t": ht, "ease": ease}));
                }));
            }
        }
    }
    // keys: click to select (and go there), drag to change value and time
    for (k, key) in keys.iter().enumerate() {
        let shown = match &app.timeline.graph.drag {
            Some(Drag::Key { t: kt, to }) if (*kt - key.0).abs() < 1e-9 => *to,
            _ => *key,
        };
        let c = pos2(ax.x(shown.0), ax.y(shown.1));
        let sel = app.timeline.graph.selected.is_some_and(|s| (s - key.0).abs() < 1e-9);
        painter.circle_filled(c, if sel { 5.5 } else { 4.5 }, if sel { t.text_strong } else { t.accent });
        let resp = ui.interact(Rect::from_center_size(c, vec2(12.0, 12.0)), ui.id().with(("graph-key", k)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("graph key {k}")));
        if resp.clicked() {
            app.timeline.graph.selected = Some(key.0);
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let to = (crate::timeline::snap_time(ax.t(p.x), anim.fps), ax.v(p.y));
            app.timeline.graph.drag = Some(Drag::Key { t: key.0, to });
        }
        if resp.drag_stopped()
            && let Some(Drag::Key { t: kt, to }) = app.timeline.graph.drag.take()
        {
            let (pid, value) = (pid.clone(), to_command(&prop, to.1));
            app.timeline.graph.selected = Some(to.0);
            action = Some(Box::new(move |app: &mut SplinxApp| {
                crate::menus::invoke(app, "anim.setKey", json!({"ids": [node.0], "prop": pid, "t": kt, "value": value}));
                if (to.0 - kt).abs() > 1e-6 {
                    crate::menus::invoke(app, "anim.moveKey", json!({"ids": [node.0], "prop": pid, "from": kt, "to": to.0}));
                }
            }));
        }
    }
    // Easy Ease and Rove
    let side = Rect::from_min_max(pos2(area.right() + 10.0, area.top()), pos2(full.right() - 8.0, area.bottom()));
    let mut col = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
    let at = app.timeline.graph.selected;
    if col
        .button("Easy Ease")
        .on_hover_text(if at.is_some() {
            "The motion leaves and arrives at the selected key at zero speed"
        } else {
            "The motion leaves and arrives at every key at zero speed"
        })
        .clicked()
    {
        let mut p = json!({"ids": [node.0], "prop": pid});
        if let Some(t) = at {
            p["t"] = json!(t);
        }
        action = Some(Box::new(move |app: &mut SplinxApp| {
            crate::menus::invoke(app, "anim.easyEase", p);
        }));
    }
    if matches!(prop, Prop::X | Prop::Y)
        && col.button("Rove").on_hover_text("Re-time the move's keys for one constant speed along its path").clicked()
    {
        action = Some(Box::new(move |app: &mut SplinxApp| {
            crate::menus::invoke(app, "anim.rove", json!({"ids": [node.0]}));
        }));
    }
    if let Some(f) = action {
        f(app);
    }
}

/// A key's ease as Bézier handles (a hold has none).
pub fn ease_handles(e: splinx_doc::animation::Ease) -> Option<[f64; 4]> {
    splinx_engine::cmd::anim_graph::handles(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_sit_by_their_shares_and_a_drag_writes_them_back() {
        let (k0, k1) = ((1.0, 10.0), (3.0, 30.0));
        let (o, i) = handle_points(k0, k1, [0.25, 0.0, 0.75, 1.0]);
        assert_eq!((o, i), ((1.5, 10.0), (2.5, 30.0)));
        // the out handle dragged to (2, 20): halfway in time and value
        assert_eq!(dragged(k0, k1, [0.25, 0.0, 0.75, 1.0], true, (2.0, 20.0)), [0.5, 0.5, 0.75, 1.0]);
        // past the stretch's end in time: kept at its end
        assert_eq!(dragged(k0, k1, [0.25, 0.0, 0.75, 1.0], false, (9.0, 40.0))[2], 1.0);
        // a flat stretch keeps its value shares
        assert_eq!(dragged((0.0, 5.0), (1.0, 5.0), [0.3, 0.1, 0.7, 0.9], true, (0.5, 99.0)), [0.5, 0.1, 0.7, 0.9]);
    }

    #[test]
    fn the_graph_shows_the_focused_property_and_easy_ease_flattens_it() {
        use splinx_engine::Session;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        let id = app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"ids": [id], "prop": "x", "t": 1, "value": 100})).unwrap();
        app.timeline.open = true;
        app.timeline.graph.on = true;
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut texts = vec![];
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| crate::timeline::show(&mut app, ui));
            out.textures_delta.clear();
            texts = out
                .shapes
                .iter()
                .filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some(t.galley.text().to_string()) } else { None })
                .collect::<Vec<_>>();
        }
        assert!(texts.iter().any(|s| s.ends_with(" x")), "the x property listed: {texts:?}");
        assert!(texts.iter().any(|s| s == "Easy Ease") && texts.iter().any(|s| s == "Rove"), "{texts:?}");
        app.run("anim.easyEase", json!({"ids": [id], "prop": "x"})).unwrap();
        let l = app.run("anim.list", json!({})).unwrap();
        assert_eq!(l["tracks"][0]["keys"][0]["ease"], "smooth");
    }
}
