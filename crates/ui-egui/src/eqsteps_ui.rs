//! Equation steps on the Timeline ([`splinx_doc::eqmorph::steps`]).
//!
//! An equation with steps has a `latex` row. Each step shows there as a **chip** (its typeset source, small) at the
//! time it is complete, after a **transition bar** that runs from where the transition starts. Dragging the bar's
//! left end changes the step's `duration`; a step that starts on a narration word shows the word on its bar.
//! Double-clicking a chip opens the Edit Equation window on that step's source ([`crate::equations::open_step_editor`]).
//! The chip's menu: Edit Step…, Start on Word ▸, Ease ▸, Mode ▸, Pairs… ([`crate::eqsteps_pairs`]), Copy Step, Insert
//! Step After, Delete Step.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use splinx_doc::animation::{Animation, Prop, Tied};
use splinx_doc::eqmorph::steps::{StepOptions, key_latex};
use splinx_doc::{Document, NodeId};

use crate::SplinxApp;
use crate::theme::Tokens;

/// A deferred change, run once the Timeline is drawn.
pub type Action = Box<dyn FnOnce(&mut SplinxApp)>;

/// The steps' UI state.
#[derive(Default)]
pub struct StepsUi {
    /// A transition bar's left end being dragged: (equation, the step's time, the duration it is dragged to).
    dur_drag: Option<(NodeId, f64, f64)>,
    /// The chip clicked last and when (app time, s): a second click soon after is a double click.
    last_click: Option<(egui::Id, f64)>,
    /// The Pairs… window ([`crate::eqsteps_pairs`]).
    pub pairs: Option<crate::eqsteps_pairs::PairsEdit>,
}

/// The highest a chip's thumbnail is, in points.
const CHIP_H: f32 = 15.0;
/// The widest a chip is, in points.
const CHIP_MAX_W: f32 = 120.0;

/// The preamble of equation `id`.
pub(crate) fn head_of(doc: &Document, id: NodeId) -> Option<String> {
    doc.node(id)?.equation.as_ref().map(|e| e.preamble.clone())
}

/// The word (name, n) a step starting on a word is tied to, and whether it starts there.
fn word_of(anim: &Animation, id: NodeId, t: f64) -> Option<(String, u32, bool)> {
    let tie = anim.ties.iter().find(|x| x.node == id && x.what == Tied::Key(Prop::Latex) && (x.t - t).abs() < 1e-4)?;
    let on = anim.track(id, &Prop::Latex)?.keys.iter().find(|k| (k.t - t).abs() < 1e-4)?.step.as_ref().is_some_and(|o| o.on_word);
    Some((tie.cue.marker.clone(), tie.cue.n, on))
}

/// The typeset source as a small texture, `h` points high (none until it is typeset).
pub(crate) fn thumbnail(ui: &Ui, head: &str, latex: &str, h: f32, color: Color32) -> Option<(egui::TextureHandle, egui::Vec2)> {
    let sp = splinx_doc::eqmorph::store::get(head, latex)?;
    let (bw, bh) = (sp.bx.width.max(1.0), sp.bx.height.max(1.0));
    let scale = f64::from(h) / bh;
    let size = vec2((bw * scale) as f32, h);
    let key = format!("eqstep:{head}:{latex}:{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
    let path = sp.path.clone();
    let rgb = [f64::from(color.r()) / 255.0, f64::from(color.g()) / 255.0, f64::from(color.b()) / 255.0];
    let tex = crate::widgets::doc_preview(ui, &key, size, move |w, hh| {
        let mut doc = Document::new(w, hh);
        let layer = doc.default_layer();
        let id = doc.alloc_id();
        let fill = splinx_color::Paint::solid(splinx_color::Color::rgb(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32));
        let mut p = path;
        p.apply_affine(splinx_geom::Affine::scale(scale));
        let node =
            splinx_doc::Node::path(id, splinx_geom::PathData::from_bezpath(&p), splinx_doc::Appearance::basic(fill, splinx_color::Paint::None, 0.0));
        doc.insert(layer, usize::MAX, node).ok()?;
        Some(doc)
    })?;
    Some((tex, size))
}

/// Draw the steps of equation `id` along its `latex` row `row` (before the row's diamonds), with their bars, chips
/// and menus. `x_of` and `t_of` map time and x.
#[allow(clippy::too_many_arguments)]
pub fn row(
    app: &mut SplinxApp,
    ui: &mut Ui,
    painter: &egui::Painter,
    anim: &Animation,
    doc: &Document,
    id: NodeId,
    row: Rect,
    x_of: &dyn Fn(f64) -> f32,
    t_of: &dyn Fn(f32) -> f64,
) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    let tr = anim.track(id, &Prop::Latex)?;
    let head = head_of(doc, id)?;
    let keys = tr.keys.clone();
    let mut action: Option<Action> = None;
    let cy = row.center().y;
    for (i, k) in keys.iter().enumerate() {
        let o: StepOptions = k.step.as_deref().cloned().unwrap_or_default();
        let latex = key_latex(k).unwrap_or("").to_string();
        // the transition bar: from where the transition starts to the step
        let dur = match app.equations.steps_ui.dur_drag {
            Some((n, kt, d)) if n == id && (kt - k.t).abs() < 1e-6 => d,
            _ => o.duration,
        };
        let word = word_of(anim, id, k.t);
        if i > 0 && dur > 0.0 {
            let (x0, x1) = (x_of(k.t - dur), x_of(k.t));
            let bar = Rect::from_min_max(pos2(x0, cy - 2.5), pos2(x1.max(x0 + 1.0), cy + 2.5));
            painter.rect_filled(bar, CornerRadius::same(2), t.accent.gamma_multiply(0.35));
            if let Some((w, n, true)) = &word {
                let label = if *n > 1 { format!("{w} {n}") } else { w.clone() };
                let g = painter.layout_no_wrap(label, FontId::proportional(9.0), t.text_dim);
                if g.size().x + 6.0 < bar.width() {
                    painter.galley(pos2(bar.left() + 3.0, row.top() + 1.0), g, t.text_dim);
                }
            }
            // its left end: drag to change the duration (the step stays where it is)
            let grip = Rect::from_center_size(pos2(x0, cy), vec2(7.0, 12.0));
            let resp = ui.interact(grip, ui.id().with(("step-bar", id.0, (k.t * 1e4) as i64)), Sense::drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("step transition {:.2}", k.t)));
            let hot = resp.hovered() || resp.dragged();
            painter.rect_filled(Rect::from_center_size(pos2(x0, cy), vec2(if hot { 4.0 } else { 2.5 }, 10.0)), CornerRadius::same(1), t.accent);
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let d = (k.t - t_of(p.x)).clamp(0.0, 600.0);
                app.equations.steps_ui.dur_drag = Some((id, k.t, (d * 100.0).round() / 100.0));
            }
            if resp.drag_stopped()
                && let Some((n, kt, d)) = app.equations.steps_ui.dur_drag.take()
                && (d - o.duration).abs() > 1e-4
            {
                action = Some(Box::new(move |app: &mut SplinxApp| {
                    crate::menus::invoke(app, "equation.stepOptions", json!({"id": n.0, "t": kt, "duration": d}));
                }));
            }
            resp.on_hover_text(format!("{} · {dur:.2} s", tl!("Transition: drag its start to make it longer or shorter")));
        }
        // the chip: right of the key, as wide as the source (up to where the next transition starts)
        let x0 = x_of(k.t) + 7.0;
        let limit = keys.get(i + 1).map_or(f32::INFINITY, |n| {
            let nd = n.step.as_ref().map_or(1.0, |s| s.duration);
            x_of(n.t - nd) - 3.0
        });
        let thumb = thumbnail(ui, &head, &latex, CHIP_H - 3.0, t.text_strong);
        let want = thumb.as_ref().map_or(40.0, |(_, s)| s.x + 8.0).min(CHIP_MAX_W);
        let w = want.min(limit - x0);
        if w < 10.0 {
            continue;
        }
        let chip = Rect::from_min_size(pos2(x0, cy - CHIP_H / 2.0), vec2(w, CHIP_H));
        let resp = ui.interact(chip, ui.id().with(("step-chip", id.0, (k.t * 1e4) as i64)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("step {:.2}", k.t)));
        let fill = if resp.hovered() { t.panel } else { t.panel_darker };
        painter.rect_filled(chip, CornerRadius::same(3), fill);
        painter.rect_stroke(chip, CornerRadius::same(3), Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
        let clip = painter.with_clip_rect(chip.shrink(1.0).intersect(painter.clip_rect()));
        match &thumb {
            Some((tex, size)) => {
                let r = Rect::from_min_size(pos2(chip.left() + 4.0, cy - size.y / 2.0), *size);
                clip.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                clip.text(pos2(chip.left() + 4.0, cy), Align2::LEFT_CENTER, &latex, FontId::monospace(9.5), t.text_dim);
            }
        }
        let (kt, n) = (k.t, id);
        // a second click on the same chip soon after the first is a double click (also where the clicks come from a
        // harness whose clock egui's own double-click doesn't see)
        let now = ui.input(|inp| inp.time);
        let mut double = resp.double_clicked();
        if resp.clicked() {
            let id = resp.id;
            double |= app.equations.steps_ui.last_click.is_some_and(|(i, at)| i == id && now - at < 0.55);
            app.equations.steps_ui.last_click = if double { None } else { Some((id, now)) };
        }
        if double {
            action = Some(Box::new(move |app: &mut SplinxApp| {
                crate::menus::invoke(app, "equation.editStep", json!({"id": n.0, "t": kt}));
            }));
        }
        let tip = match &word {
            Some((w, wn, true)) => format!("{latex}\n{} “{w}” ({wn}) · {kt:.2} s", tl!("Starts on")),
            Some((w, wn, false)) => format!("{latex}\n{} “{w}” ({wn}) · {kt:.2} s", tl!("Complete on")),
            None => format!("{latex}\n{kt:.2} s"),
        };
        resp.on_hover_text(format!("{tip}\n{}", tl!("Double-click to edit this step; right-click for its menu")))
            .context_menu(|ui| step_menu(app, ui, anim, n, kt, i == 0));
    }
    action
}

/// The narration words (and hand-made markers) a step can start on: (name, n), in time order.
fn words(anim: &Animation) -> Vec<(String, u32, f64)> {
    let mut seen: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut out = vec![];
    let mut ms: Vec<_> = anim.markers.iter().collect();
    ms.sort_by(|a, b| a.t.total_cmp(&b.t));
    for m in ms {
        let c = seen.entry(m.name.to_lowercase()).or_insert(0);
        *c += 1;
        out.push((m.name.clone(), *c, m.t));
    }
    out
}

/// A step's menu (the chip's right-click).
pub fn step_menu(app: &mut SplinxApp, ui: &mut Ui, anim: &Animation, id: NodeId, t: f64, first: bool) {
    let key = anim.track(id, &Prop::Latex).and_then(|tr| tr.keys.iter().find(|k| (k.t - t).abs() < 1e-4).cloned());
    let Some(key) = key else { return };
    let o = key.step.as_deref().cloned().unwrap_or_default();
    if ui.button(tl!("Edit Step…")).clicked() {
        crate::menus::invoke(app, "equation.editStep", json!({"id": id.0, "t": t}));
        ui.close();
    }
    if !first {
        ui.menu_button(tl!("Start on Word"), |ui| {
            let now = word_of(anim, id, t).filter(|w| w.2).map(|w| (w.0, w.1));
            let list = words(anim);
            if list.is_empty() {
                ui.label(tl!("No narration words or markers yet"));
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (name, n, at) in list.iter().take(400) {
                    let on = now.as_ref().is_some_and(|(w, k)| w == name && k == n);
                    let label = if *n > 1 { format!("{name} ({n}) · {at:.2} s") } else { format!("{name} · {at:.2} s") };
                    if ui.add(egui::Button::new(label).selected(on)).clicked() {
                        crate::menus::invoke(app, "equation.stepOptions", json!({"id": id.0, "t": t, "word": name, "n": n}));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.add_enabled(now.is_some(), egui::Button::new(tl!("Not on a Word"))).clicked() {
                crate::menus::invoke(app, "equation.stepOptions", json!({"id": id.0, "t": t, "word": null}));
                ui.close();
            }
        });
        ui.menu_button(tl!("Ease"), |ui| {
            for (e, lab) in [
                ("smooth", "Smooth"),
                ("linear", "Linear"),
                ("in", "Ease in"),
                ("out", "Ease out"),
                ("back", "Back"),
                ("expo", "Expo"),
                ("spring", "Spring"),
            ] {
                if ui.add(egui::Button::new(tl!(lab)).selected(key.ease.name() == e)).clicked() {
                    crate::menus::invoke(app, "equation.stepOptions", json!({"id": id.0, "t": t, "ease": e}));
                    ui.close();
                }
            }
        });
        ui.menu_button(tl!("Mode"), |ui| {
            use splinx_doc::eqmorph::steps::StepMode;
            for (m, id_, lab, tip) in [
                (StepMode::Rewrite, "rewrite", "Rewrite", "The equation rewrites itself where it stands"),
                (StepMode::Below, "below", "Below", "The step is built on the next line; the line above stays"),
                (StepMode::Replace, "replace", "Replace", "The old statement gives way to the new one"),
            ] {
                if ui.add(egui::Button::new(tl!(lab)).selected(o.mode == m)).on_hover_text(tl!(tip)).clicked() {
                    crate::menus::invoke(app, "equation.stepOptions", json!({"id": id.0, "t": t, "mode": id_}));
                    ui.close();
                }
            }
        });
        if ui.button(tl!("Pairs…")).on_hover_text(tl!("Which glyph of the step before becomes which glyph of this one")).clicked() {
            crate::menus::invoke(app, "equation.pairs", json!({"id": id.0, "t": t}));
            ui.close();
        }
    }
    ui.separator();
    if ui.button(tl!("Copy Step")).on_hover_text(tl!("Copy this step's LaTeX source")).clicked() {
        ui.ctx().copy_text(key_latex(&key).unwrap_or("").to_string());
        ui.close();
    }
    if ui.button(tl!("Insert Step After")).on_hover_text(tl!("A copy of this step after it, to edit into the next")).clicked() {
        crate::menus::invoke(app, "equation.insertStep", json!({"id": id.0, "t": t}));
        ui.close();
    }
    if ui.button(tl!("Delete Step")).clicked() {
        crate::menus::invoke(app, "anim.removeKey", json!({"ids": [id.0], "prop": "latex", "t": t}));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;
    use serde_json::json;
    use splinx_doc::NodeId;
    use splinx_doc::animation::Prop;

    use crate::SplinxApp;

    /// An app with an equation of three steps (typeset by the fixture typesetter) and the Timeline open.
    fn app() -> (SplinxApp, u64) {
        let mut app = SplinxApp::new(splinx_testkit::fixtures::session_new(), Default::default());
        // the fixture typesetter answers at once: typeset where the commands ask
        app.session.tex_blocking = true;
        app.run("file.new", json!({"width": 400, "height": 200})).unwrap();
        let id = app.run("equation.create", json!({"latex": "ab = c", "x": 40, "y": 100, "size": 20})).unwrap()["id"].as_u64().unwrap();
        app.run(
            "equation.steps",
            json!({"id": id, "steps": [{"latex": "ab = c", "t": 0}, {"latex": "b = c", "t": 2}, {"latex": "c = b", "t": 4, "duration": 0.5}]}),
        )
        .unwrap();
        app.run("anim.settings", json!({"duration": 6})).unwrap();
        app.run("timeline.show", json!({"on": true})).unwrap();
        (app, id)
    }

    fn latex_at(app: &SplinxApp, id: u64, t: f64) -> Option<String> {
        let tr = app.session.active()?.doc.animation.as_ref()?.track(NodeId(id), &Prop::Latex)?.clone();
        tr.keys.iter().find(|k| (k.t - t).abs() < 1e-4).and_then(|k| splinx_doc::eqmorph::steps::key_latex(k).map(str::to_string))
    }

    /// The `latex` row shows a chip per step and a transition bar before each later one; a chip's menu inserts a copy
    /// of its step after it.
    #[test]
    fn steps_show_as_chips_with_a_menu() {
        let (mut app, id) = app();
        app.run("select.set", json!({"ids": [id]})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        for t in ["0.00", "2.00", "4.00"] {
            assert!(h.query_by_label(&format!("step {t}")).is_some(), "chip {t}");
        }
        assert!(h.query_by_label("step transition 2.00").is_some() && h.query_by_label("step transition 4.00").is_some());
        assert!(h.query_by_label("step transition 0.00").is_none(), "the first step has no transition");
        // the chip's menu: Insert Step After puts a copy between it and the next step
        h.get_by_label("step 2.00").click_secondary();
        h.run_steps(3);
        h.get_by_label("Insert Step After").click();
        h.run_steps(3);
        assert_eq!(latex_at(h.state(), id, 3.0).as_deref(), Some("b = c"), "halfway to the next step");
        assert!(h.query_by_label("step 3.00").is_some());
        // a double click on a chip opens the step in the Edit Equation window
        let at = h.get_by_label("step 4.00").rect().center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..2 {
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
            h.step();
        }
        h.run_steps(3);
        let ed = h.state().equations.editor.clone().unwrap_or_else(|| panic!("the step editor is open: {}", h.state().ui.status));
        assert_eq!((ed.id, ed.step, ed.text.as_str(), ed.window), (id, Some(4.0), "c = b", true));
    }

    /// The step editor: typing previews the step's new source, Apply keeps it as one undo step, the equation's own
    /// source stays.
    #[test]
    fn the_step_editor_sets_the_steps_source_as_one_undo_step() {
        let (mut app, id) = app();
        let r = app.run("equation.editStep", json!({"id": id, "t": 4})).unwrap();
        assert_eq!(r["t"], 4.0);
        app.run("equation.editor", json!({"text": "c = 2b", "render": true})).unwrap();
        let ctx = egui::Context::default();
        for _ in 0..200 {
            crate::equations::poll(&mut app, &ctx);
            if app.equations.editor.as_ref().is_some_and(|e| e.shown == "c = 2b") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.run("equation.editor", json!({"apply": true})).unwrap();
        for _ in 0..200 {
            crate::equations::poll(&mut app, &ctx);
            if app.equations.editor.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.equations.editor.is_none());
        assert_eq!(latex_at(&app, id, 4.0).as_deref(), Some("c = 2b"));
        let eq = app.session.active().unwrap().doc.node(NodeId(id)).unwrap().equation.as_ref().unwrap().latex.clone();
        assert_eq!(eq, "ab = c", "the equation's own source stays");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(latex_at(&app, id, 4.0).as_deref(), Some("c = b"));
        assert!(app.run("equation.editStep", json!({"id": id, "t": 3})).is_err(), "no step there");
    }
}
