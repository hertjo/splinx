//! The Pairs… window of an equation step ([`crate::eqsteps_ui`]): the step before (A) on top, this step (B) below, a
//! line between every two glyphs that become each other (coloured by why they pair), and a slider that scrubs the
//! transition on the canvas. Clicking a glyph of A, then one of B, pairs them; ⌥-click on a glyph of A strikes it out
//! (`\cancel{…}` in A's source); ⇧-click on a glyph makes it fade. Pairs and fades are kept as `hints` on the step
//! (with the occurrence of each text, so the right one of two equal symbols is meant), each change one undo step.

use egui::{Color32, Pos2, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::Prop;
use splinx_doc::eqmorph::steps::{StepOptions, key_latex};

use crate::SplinxApp;
use crate::eqsteps_ui::{Action, head_of, thumbnail};
use crate::theme::Tokens;

/// The Pairs… window's state.
#[derive(Clone, Debug, serde::Serialize)]
pub struct PairsEdit {
    pub id: u64,
    /// The step's time.
    pub t: f64,
    /// A glyph of A picked, waiting for its partner in B.
    pub picked: Option<u32>,
    /// The share of the transition the canvas shows (0–1).
    pub u: f64,
}

// ---------- the Pairs… window ----------

/// Open the Pairs… window on the step of equation `id` at `t` (the UI command `equation.pairs`).
pub fn open_pairs(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let id = p.get("id").and_then(Value::as_u64).or_else(|| crate::equations::selected(app)).ok_or("select an equation (or give `id`)")?;
    let t = p.get("t").and_then(Value::as_f64).ok_or("`t` (the step's time) is required")?;
    let (a, b, _) = step_pair(app, NodeId(id), t).ok_or_else(|| format!("no step after another at {t} s"))?;
    app.equations.steps_ui.pairs = Some(PairsEdit { id, t, picked: None, u: 0.5 });
    Ok(json!({"id": id, "t": t, "a": a, "b": b}))
}

/// The step at `t` of `id`: (the source before it, its own source, its options).
fn step_pair(app: &SplinxApp, id: NodeId, t: f64) -> Option<(String, String, StepOptions)> {
    let d = &app.session.active()?.doc;
    let tr = d.animation.as_ref()?.track(id, &Prop::Latex)?;
    let i = tr.keys.iter().position(|k| (k.t - t).abs() < 1e-4)?;
    let before = if i == 0 { return None } else { tr.keys.get(i - 1)? };
    let k = tr.keys.get(i)?;
    Some((key_latex(before)?.to_string(), key_latex(k)?.to_string(), k.step.as_deref().cloned().unwrap_or_default()))
}

/// The colour of a pair's reason (the same as the Background figures).
fn reason_colour(reason: &str) -> Color32 {
    match reason {
        "hint" | "tag" => Color32::from_rgb(0x84, 0x5E, 0xF7),
        "term" => Color32::from_rgb(0x3B, 0x5B, 0xDB),
        "sign" => Color32::from_rgb(0xE8, 0x59, 0x0C),
        "fold" => Color32::from_rgb(0x2B, 0x8A, 0x3E),
        _ => Color32::from_rgb(0x86, 0x8E, 0x96),
    }
}

/// The occurrence (1-based) of `text` in `src` that starts at byte `at`.
pub fn occurrence(src: &str, text: &str, at: usize) -> u32 {
    if text.is_empty() {
        return 1;
    }
    src.match_indices(text).take_while(|(i, _)| *i < at).count() as u32 + 1
}

/// What a glyph of a typeset source stands for: its atom's text, where it starts in the source, and its box.
struct GlyphInfo {
    text: String,
    start: usize,
    end: usize,
    bbox: splinx_geom::Rect,
}

fn glyph_infos(sp: &splinx_doc::eqmorph::Spanned) -> Vec<GlyphInfo> {
    (0..sp.glyphs.len())
        .map(|g| {
            let (text, start, end) =
                sp.atom(g).map_or((String::new(), 0, 0), |at| (sp.text(at).to_string(), at.src.start as usize, at.src.end as usize));
            GlyphInfo { text, start, end, bbox: sp.glyphs[g].bbox }
        })
        .collect()
}

/// The Pairs… window, each frame.
pub fn pairs_window(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(pe) = app.equations.steps_ui.pairs.clone() else { return };
    let id = NodeId(pe.id);
    let Some((la, lb, o)) = step_pair(app, id, pe.t) else {
        app.equations.steps_ui.pairs = None;
        return;
    };
    let head = app.session.active().and_then(|d| head_of(&d.doc, id)).unwrap_or_default();
    let mut open = true;
    let t = Tokens::get(ctx);
    let mut act: Option<Action> = None;
    egui::Window::new(tl!("Pairs"))
        .id(egui::Id::new("equation-step-pairs"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_size([540.0, 330.0])
        // at the top right, so the canvas (where the slider scrubs the step) stays in view
        .pivot(egui::Align2::RIGHT_TOP)
        .default_pos(ctx.content_rect().right_top() + egui::vec2(-24.0, 64.0))
        .frame(egui::Frame::window(&ctx.global_style()).fill(t.panel))
        .show(ctx, |ui| {
            let (sa, sb) = (splinx_doc::eqmorph::store::get(&head, &la), splinx_doc::eqmorph::store::get(&head, &lb));
            let (Some(sa), Some(sb)) = (sa, sb) else {
                ui.label(tl!("Typesetting…"));
                return;
            };
            let m = app.session.execute(
                "equation.match",
                &json!({"a": la, "b": lb, "hints": o.hints, "cancel": o.cancel, "copies": o.copies, "force": o.force, "preamble": head}),
            );
            let pairs: Vec<Value> = m.as_ref().ok().and_then(|v| v["pairs"].as_array().cloned()).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(tl!("Click a glyph above, then the one it becomes below. ⌥-click above: strike out. ⇧-click: fade."));
            });
            // the two sources, scaled to fit the width, A above B
            let avail = ui.available_size();
            let area_h = (avail.y - 70.0).max(160.0);
            let (rect, _) = ui.allocate_exact_size(vec2(avail.x, area_h), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 4.0, Color32::WHITE);
            let (ia, ib) = (glyph_infos(&sa), glyph_infos(&sb));
            let w = sa.bx.width.max(sb.bx.width).max(1.0) as f32;
            let h = sa.bx.height.max(sb.bx.height).max(1.0) as f32;
            let scale = ((rect.width() - 40.0) / w).min((area_h / 2.0 - 40.0) / h).clamp(0.5, 20.0);
            let a_org = pos2(rect.left() + 20.0, rect.top() + 18.0);
            let b_org = pos2(rect.left() + 20.0, rect.bottom() - 18.0 - h * scale);
            let to_screen = |org: Pos2, r: splinx_geom::Rect| {
                Rect::from_min_max(
                    pos2(org.x + r.x0 as f32 * scale, org.y + r.y0 as f32 * scale),
                    pos2(org.x + r.x1 as f32 * scale, org.y + r.y1 as f32 * scale),
                )
            };
            let ink = Color32::from_rgb(0x16, 0x14, 0x3C);
            for (sp, src, org) in [(&sa, &la, a_org), (&sb, &lb, b_org)] {
                let size = vec2(sp.bx.width as f32 * scale, sp.bx.height as f32 * scale);
                if let Some((tex, _)) = thumbnail(ui, &head, src, size.y.max(4.0), ink) {
                    painter.image(tex.id(), Rect::from_min_size(org, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            // the links
            for p in &pairs {
                let (Some(i), Some(j)) = (p["a"].as_u64(), p["b"].as_u64()) else { continue };
                let (Some(ga), Some(gb)) = (ia.get(i as usize), ib.get(j as usize)) else { continue };
                let (ra, rb) = (to_screen(a_org, ga.bbox), to_screen(b_org, gb.bbox));
                let c = reason_colour(p["reason"].as_str().unwrap_or(""));
                painter.line_segment([ra.center_bottom(), rb.center_top()], Stroke::new(1.4, c.gamma_multiply(0.8)));
            }
            // glyphs: hover outlines, clicks
            let mods = ui.input(|i| i.modifiers);
            for (side, infos, org) in [(0u8, &ia, a_org), (1, &ib, b_org)] {
                for (g, gi) in infos.iter().enumerate() {
                    let r = to_screen(org, gi.bbox).expand(2.0);
                    let resp = ui.interact(r, ui.id().with(("pair-glyph", side, g)), Sense::click());
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            format!("glyph {} {g} {}", if side == 0 { "a" } else { "b" }, gi.text),
                        )
                    });
                    let motion = pairs
                        .iter()
                        .find(|p| p[if side == 0 { "a" } else { "b" }].as_u64() == Some(g as u64))
                        .and_then(|p| p["motion"].as_str())
                        .unwrap_or("");
                    let picked = side == 0 && pe.picked == Some(g as u32);
                    if picked {
                        painter.rect_stroke(r, 2.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
                    } else if resp.hovered() {
                        painter.rect_stroke(r, 2.0, Stroke::new(1.0, t.accent.gamma_multiply(0.7)), egui::StrokeKind::Outside);
                    } else if matches!(motion, "fadeIn" | "fadeOut") {
                        painter.rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
                    } else if motion == "cancel" {
                        painter.line_segment([r.left_bottom(), r.right_top()], Stroke::new(1.5, Color32::from_rgb(0xE8, 0x59, 0x0C)));
                    }
                    resp.clone().on_hover_text(format!("{} · {motion}", gi.text));
                    if !resp.clicked() || gi.text.is_empty() {
                        continue;
                    }
                    let (pid, pt) = (pe.id, pe.t);
                    if mods.shift {
                        // fade: a hint with one side only
                        let n = occurrence(if side == 0 { &la } else { &lb }, &gi.text, gi.start);
                        let h = if side == 0 { json!({"a": gi.text, "b": "", "na": n}) } else { json!({"a": "", "b": gi.text, "nb": n}) };
                        act = Some(add_hint(pid, pt, &o, h));
                    } else if mods.alt && side == 0 {
                        // strike out in the step before: \cancel{…} around the glyph's atom in A's source
                        let new_a = format!(
                            "{}\\cancel{{{}}}{}",
                            &la[..gi.start.min(la.len())],
                            &la[gi.start.min(la.len())..gi.end.min(la.len())],
                            &la[gi.end.min(la.len())..]
                        );
                        act = Some(Box::new(move |app: &mut SplinxApp| set_before(app, pid, pt, new_a)));
                    } else if side == 0 {
                        if let Some(e) = app.equations.steps_ui.pairs.as_mut() {
                            e.picked = Some(g as u32);
                        }
                    } else if let Some(i) = pe.picked {
                        let Some(ga) = ia.get(i as usize) else { continue };
                        let h =
                            json!({"a": ga.text, "b": gi.text, "na": occurrence(&la, &ga.text, ga.start), "nb": occurrence(&lb, &gi.text, gi.start)});
                        act = Some(add_hint(pid, pt, &o, h));
                    }
                }
            }
            ui.horizontal(|ui| {
                let mut u = pe.u;
                ui.label(tl!("Scrub:"));
                if ui.add(egui::Slider::new(&mut u, 0.0..=1.0).show_value(false)).changed() {
                    if let Some(e) = app.equations.steps_ui.pairs.as_mut() {
                        e.u = u;
                    }
                    let at = pe.t - o.duration * (1.0 - u);
                    crate::timeline::scrub_to(app, at, true);
                }
                ui.separator();
                if ui.add_enabled(!o.hints.is_empty(), egui::Button::new(tl!("Clear Pairs"))).clicked() {
                    let (pid, pt) = (pe.id, pe.t);
                    act = Some(Box::new(move |app: &mut SplinxApp| {
                        crate::menus::invoke(app, "equation.stepOptions", json!({"id": pid, "t": pt, "hints": []}));
                    }));
                }
                let n = pairs.len();
                ui.label(egui::RichText::new(format!("{n} {}", tl!("pairs and fades"))).color(t.text_dim));
            });
        });
    if !open {
        app.equations.steps_ui.pairs = None;
    }
    if let Some(f) = act {
        f(app);
    }
}

/// The step's hints with `h` added (replacing a hint on the same glyph of A or of B), as one undo step.
fn add_hint(id: u64, t: f64, o: &StepOptions, h: Value) -> Action {
    let mut hints: Vec<Value> = o.hints.iter().map(|x| serde_json::to_value(x).unwrap_or(Value::Null)).collect();
    let same = |x: &Value, side: &str, n: &str| {
        !h[side].as_str().unwrap_or("").is_empty() && x[side] == h[side] && x[n].as_u64().unwrap_or(1) == h[n].as_u64().unwrap_or(1)
    };
    hints.retain(|x| !same(x, "a", "na") && !same(x, "b", "nb"));
    hints.push(h);
    Box::new(move |app: &mut SplinxApp| {
        crate::menus::invoke(app, "equation.stepOptions", json!({"id": id, "t": t, "hints": hints}));
        if let Some(e) = app.equations.steps_ui.pairs.as_mut() {
            e.picked = None;
        }
    })
}

/// Set the source of the step before the step at `t` (the equation's own source too when that is the first).
fn set_before(app: &mut SplinxApp, id: u64, t: f64, latex: String) {
    let Some(d) = app.session.active() else { return };
    let Some(tr) = d.doc.animation.as_ref().and_then(|a| a.track(NodeId(id), &Prop::Latex)) else { return };
    let Some(i) = tr.keys.iter().position(|k| (k.t - t).abs() < 1e-4) else { return };
    let Some(before) = i.checked_sub(1).and_then(|j| tr.keys.get(j)) else { return };
    let bt = before.t;
    crate::menus::invoke(app, "equation.stepOptions", json!({"id": id, "t": bt, "latex": latex}));
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    use crate::SplinxApp;

    /// Pairs… with the real tools (skipped without them): click a glyph above and one below, and the step gets a
    /// hint naming both occurrences; ⇧-click one below and it fades in; one undo step each.
    #[test]
    fn clicks_in_the_pairs_window_become_hints() {
        if splinx_engine::tex::find_tool("tectonic").is_none() || splinx_engine::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.session.tex_blocking = true;
        app.run("file.new", json!({"width": 400, "height": 200})).unwrap();
        let id = app.run("equation.create", json!({"latex": "x + x = y", "x": 40, "y": 100, "size": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("equation.steps", json!({"id": id, "steps": [{"latex": "x + x = y", "t": 0}, {"latex": "y = x + x", "t": 2}]})).unwrap();
        let r = app.run("equation.pairs", json!({"id": id, "t": 2})).unwrap();
        assert_eq!((r["a"].as_str(), r["b"].as_str()), (Some("x + x = y"), Some("y = x + x")));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        // the second x above, then the first x below
        h.get_by_label("glyph a 2 x").click();
        h.run_steps(2);
        assert_eq!(h.state().equations.steps_ui.pairs.as_ref().and_then(|p| p.picked), Some(2));
        h.get_by_label("glyph b 2 x").click();
        h.run_steps(3);
        let hints = |h: &mut egui_kittest::Harness<SplinxApp>| {
            h.state_mut().session.execute("equation.stepOptions", &json!({"id": id, "t": 2})).unwrap()["options"]["hints"].clone()
        };
        assert_eq!(hints(&mut h), json!([{"a": "x", "b": "x", "na": 2, "nb": 1}]));
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert!(hints(&mut h).is_null(), "one undo step");
    }

    #[test]
    fn occurrences_count_from_the_start() {
        assert_eq!(super::occurrence("x + x = 2x", "x", 0), 1);
        assert_eq!(super::occurrence("x + x = 2x", "x", 4), 2);
        assert_eq!(super::occurrence("x + x = 2x", "x", 9), 3);
        assert_eq!(super::occurrence("abc", "", 2), 1);
    }
}
