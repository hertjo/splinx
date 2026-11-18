//! What a turn changed, and taking it back: before the agent starts a turn every open document is kept as it was (a
//! checkpoint: the documents share their structure, so this costs a pointer each). When the turn ends, the documents it
//! changed get a card under the answer: Compare shows them before and after with a slider between, Undo puts them back
//! as they were (one undo step per document, so ⌘Z brings the agent's version back), Redo the agent's version again.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::{Value, json};
use splinx_doc::Document;

use super::transcript::Entry;
use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// The documents as a turn found them and left them.
#[derive(Clone, Debug, Default)]
pub struct Checkpoint {
    /// (document uid, title, the document before the turn)
    pub before: Vec<(u64, String, Arc<Document>)>,
    /// (document uid, the document after the turn): only the ones the turn changed
    pub after: Vec<(u64, Arc<Document>)>,
}

/// The comparison open over the window: a turn's changes, which changed document, where the slider is (0–1 across
/// the picture), and the two pictures once rendered.
#[derive(Clone, Default)]
pub struct Compare {
    pub id: u64,
    pub doc: usize,
    pub split: f32,
    pub pictures: Option<(egui::TextureHandle, egui::TextureHandle, f32)>,
}

/// The state kept in the panel's runtime.
#[derive(Clone, Default)]
pub struct Changes {
    /// The documents as the turn under way found them.
    pub pending: Option<Vec<(u64, String, Arc<Document>)>>,
    pub done: HashMap<u64, Checkpoint>,
    pub next: u64,
    pub compare: Option<Compare>,
}

/// Before a turn: keep every open document as it is.
pub fn begin(app: &mut SplinxApp) {
    let docs = app.session.documents().iter().map(|d| (d.uid, d.title(), d.doc.clone())).collect();
    app.agent.changes.pending = Some(docs);
}

/// After a turn (the panel calls this each frame; it acts once the agent is idle): the documents it changed get a card.
pub fn finish(app: &mut SplinxApp) {
    if app.agent.busy.is_some() {
        return;
    }
    let Some(before) = app.agent.changes.pending.take() else { return };
    let now: HashMap<u64, Arc<Document>> = app.session.documents().iter().map(|d| (d.uid, d.doc.clone())).collect();
    let changed: Vec<(u64, String, Arc<Document>)> =
        before.into_iter().filter(|(uid, _, doc)| now.get(uid).is_some_and(|n| !Arc::ptr_eq(n, doc) && **n != **doc)).collect();
    if changed.is_empty() {
        return;
    }
    let after = changed.iter().filter_map(|(uid, ..)| now.get(uid).map(|d| (*uid, d.clone()))).collect();
    let ch = &mut app.agent.changes;
    ch.next += 1;
    let id = ch.next;
    let docs = changed.iter().map(|(_, t, _)| t.clone()).collect();
    ch.done.insert(id, Checkpoint { before: changed, after });
    app.agent.push(Entry::Changes { id, docs, undone: false });
}

/// Put the documents of turn `id` back as they were before it (`undo`) or as it left them.
pub fn restore(app: &mut SplinxApp, id: u64, undo: bool) -> Result<Value, String> {
    let cp = app.agent.changes.done.get(&id).cloned().ok_or("those changes are no longer kept")?;
    let docs: Vec<(u64, Arc<Document>)> = if undo { cp.before.iter().map(|(u, _, d)| (*u, d.clone())).collect() } else { cp.after.clone() };
    let back = app.session.active_index();
    let mut n = 0;
    for (uid, doc) in docs {
        let Some(index) = app.session.documents().iter().position(|d| d.uid == uid) else { continue };
        app.session.set_active(index);
        let label = if undo { "Undo Agent Changes" } else { "Redo Agent Changes" };
        app.session
            .edit(label, |d, sel| {
                *d = (*doc).clone();
                // What stays in the document stays selected (whole objects: anchor numbers may
                // differ in the other version).
                sel.prune(d);
                sel.anchors.clear();
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        n += 1;
    }
    if let Some(i) = back {
        app.session.set_active(i);
    }
    for e in app.agent.entries.iter_mut() {
        if let Entry::Changes { id: eid, undone, .. } = e
            && *eid == id
        {
            *undone = undo;
        }
    }
    app.sync_views();
    Ok(json!({"documents": n, "undone": undo}))
}

/// `agent.changes`, `agent.undoTurn`, `agent.redoTurn`, `agent.compare`.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let change = || p.get("id").and_then(Value::as_u64).ok_or_else(|| "id must be a change card's id (agent.changes)".to_string());
    Some(match id {
        "agent.changes" => Ok(json!({"changes": app.agent.entries.iter().filter_map(|e| match e {
            Entry::Changes { id, docs, undone } => Some(json!({"id": id, "documents": docs, "undone": undone})),
            _ => None,
        }).collect::<Vec<_>>()})),
        "agent.undoTurn" => change().and_then(|c| restore(app, c, true)),
        "agent.redoTurn" => change().and_then(|c| restore(app, c, false)),
        "agent.compare" => match p.get("on").and_then(Value::as_bool).unwrap_or(true) {
            false => {
                app.agent.changes.compare = None;
                Ok(Value::Null)
            }
            true => change().and_then(|c| {
                if !app.agent.changes.done.contains_key(&c) {
                    return Err("those changes are no longer kept".into());
                }
                let doc = p.get("document").and_then(Value::as_u64).unwrap_or(0) as usize;
                app.agent.changes.compare = Some(Compare { id: c, doc, split: 0.5, pictures: None });
                Ok(Value::Null)
            }),
        },
        _ => return None,
    })
}

/// The card under an answer: what the turn changed, Compare, and Undo (or Redo once undone). Returns what was clicked.
pub fn card(ui: &mut Ui, id: u64, docs: &[String], undone: bool) -> Option<(&'static str, Value)> {
    let t = Tokens::get(ui.ctx());
    let mut out = None;
    let what = match docs {
        [one] => one.clone(),
        many => format!("{} {}", many.len(), tl!("documents")),
    };
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin { left: 10, right: 6, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui, if undone { "rotate-ccw" } else { "dt-pencil" }, r.shrink(1.0), if undone { t.text_dim } else { t.accent });
                let verb = if undone { tl!("Undid the changes to") } else { tl!("Changed") };
                ui.label(egui::RichText::new(verb).size(12.0).color(t.text_dim));
                ui.label(egui::RichText::new(&what).font(theme::semibold(12.0)).color(t.text_strong));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, if undone { tl!("Redo") } else { tl!("Undo") }, false).clicked() {
                        out = Some((if undone { "agent.redoTurn" } else { "agent.undoTurn" }, json!({"id": id})));
                    }
                    if pill(ui, tl!("Compare"), true).clicked() {
                        out = Some(("agent.compare", json!({"id": id})));
                    }
                });
            });
        });
    out
}

/// A small pill button of the card (`strong`: the accent).
fn pill(ui: &mut Ui, text: &str, strong: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(text.to_string(), theme::semibold(11.5), if strong { t.accent } else { t.text_strong });
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 24.0), Sense::click());
    let fill = match (strong, resp.hovered()) {
        (true, true) => t.accent.gamma_multiply(0.22),
        (true, false) => t.accent.gamma_multiply(0.12),
        (false, true) => t.hover,
        (false, false) => t.panel,
    };
    ui.painter().rect_filled(r, CornerRadius::same(12), fill);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(12),
        Stroke::new(1.0, if strong { t.accent.gamma_multiply(0.5) } else { t.divider }),
        StrokeKind::Inside,
    );
    ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
    resp
}

/// A document's first artboard as a texture, `px` wide.
fn picture(ctx: &egui::Context, doc: &Document, px: u32, name: &str) -> Option<(egui::TextureHandle, f32)> {
    let board = doc.artboards.first()?.rect;
    let scale = px as f64 / board.width().max(1.0);
    let img = splinx_render::Renderer::new().render_region(doc, board, scale, true);
    let aspect = img.width as f32 / img.height.max(1) as f32;
    let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
    Some((ctx.load_texture(name, color, egui::TextureOptions::LINEAR), aspect))
}

/// The comparison over the window: before on the left of the slider, after on the right; drag to move it, Esc or a
/// click outside closes it.
pub fn overlay(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(mut cmp) = app.agent.changes.compare.clone() else { return };
    let Some(cp) = app.agent.changes.done.get(&cmp.id).cloned() else {
        app.agent.changes.compare = None;
        return;
    };
    let n = cp.before.len();
    cmp.doc = cmp.doc.min(n.saturating_sub(1));
    let Some((uid, title, before)) = cp.before.get(cmp.doc).cloned() else { return };
    let after = cp.after.iter().find(|(u, _)| *u == uid).map(|(_, d)| d.clone()).unwrap_or_else(|| before.clone());
    if cmp.pictures.is_none() {
        let a = picture(ctx, &before, 1600, &format!("cmp-before-{}-{uid}", cmp.id));
        let b = picture(ctx, &after, 1600, &format!("cmp-after-{}-{uid}", cmp.id));
        if let (Some((a, aspect)), Some((b, _))) = (a, b) {
            cmp.pictures = Some((a, b, aspect));
        }
    }
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::new("agent-compare")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(8, 10, 30, 215));
        let Some((a, b, aspect)) = &cmp.pictures else { return };
        let area = r.shrink2(vec2(r.width() * 0.08, r.height() * 0.13));
        let size = if area.width() / area.height() > *aspect {
            vec2(area.height() * aspect, area.height())
        } else {
            vec2(area.width(), area.width() / aspect)
        };
        let pic = Rect::from_center_size(area.center() + vec2(0.0, 8.0), size);
        ui.painter().add(
            egui::epaint::Shadow { offset: [0, 12], blur: 44, spread: 0, color: Color32::from_black_alpha(130) }
                .as_shape(pic, CornerRadius::same(12)),
        );
        // the slider: drag anywhere on the picture
        let drag = ui.interact(pic, ui.id().with("cmp-drag"), Sense::click_and_drag());
        if let Some(p) = drag.interact_pointer_pos() {
            cmp.split = ((p.x - pic.left()) / pic.width()).clamp(0.0, 1.0);
        }
        if drag.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let x = pic.left() + pic.width() * cmp.split;
        let left = Rect::from_min_max(pic.min, egui::pos2(x, pic.bottom()));
        let right = Rect::from_min_max(egui::pos2(x, pic.top()), pic.max);
        let uv = |r: Rect| {
            Rect::from_min_max(egui::pos2((r.left() - pic.left()) / pic.width(), 0.0), egui::pos2((r.right() - pic.left()) / pic.width(), 1.0))
        };
        ui.painter().rect_filled(pic, CornerRadius::same(12), Color32::WHITE);
        egui::Image::new((a.id(), left.size())).uv(uv(left)).corner_radius(CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }).paint_at(ui, left);
        egui::Image::new((b.id(), right.size())).uv(uv(right)).corner_radius(CornerRadius { nw: 0, sw: 0, ne: 12, se: 12 }).paint_at(ui, right);
        // the divider and its handle
        // an accent line with a soft shadow (it reads on white art and dark), a filled handle in the middle
        let (top, bottom) = (egui::pos2(x, pic.top()), egui::pos2(x, pic.bottom()));
        ui.painter().line_segment([top, bottom], Stroke::new(6.0, Color32::from_black_alpha(40)));
        ui.painter().line_segment([top, bottom], Stroke::new(2.5, t.accent));
        let knob = egui::pos2(x, pic.center().y);
        ui.painter().circle_filled(knob + vec2(0.0, 2.0), 17.0, Color32::from_black_alpha(60));
        ui.painter().circle_filled(knob, 16.0, t.accent);
        ui.painter().circle_stroke(knob, 16.0, Stroke::new(2.0, Color32::WHITE));
        icons::paint(ui, "arrow-left-right", Rect::from_center_size(knob, vec2(16.0, 16.0)), Color32::WHITE);
        // labels on the two sides
        let tag = |ui: &Ui, at: egui::Pos2, text: &str, align: egui::Align2| {
            let g = ui.painter().layout_no_wrap(text.to_string(), theme::semibold(12.0), Color32::WHITE);
            let r = align.anchor_size(at, g.size() + vec2(18.0, 10.0));
            ui.painter().rect_filled(r, CornerRadius::same(11), Color32::from_rgba_unmultiplied(15, 17, 41, 200));
            ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
        };
        tag(ui, pic.left_top() + vec2(12.0, 12.0), tl!("Before"), egui::Align2::LEFT_TOP);
        tag(ui, pic.right_top() + vec2(-12.0, 12.0), tl!("After the agent"), egui::Align2::RIGHT_TOP);
        // title and the documents
        ui.painter().text(egui::pos2(r.center().x, pic.top() - 26.0), egui::Align2::CENTER_CENTER, &title, theme::semibold(15.0), Color32::WHITE);
        if n > 1 {
            let line = egui::pos2(r.center().x, pic.bottom() + 26.0);
            ui.painter().text(
                line,
                egui::Align2::CENTER_CENTER,
                format!("{} / {n}  ·  ← →", cmp.doc + 1),
                egui::FontId::proportional(12.5),
                Color32::from_white_alpha(200),
            );
            if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                cmp.doc = (cmp.doc + 1) % n;
                cmp.pictures = None;
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                cmp.doc = (cmp.doc + n - 1) % n;
                cmp.pictures = None;
            }
        }
        close |= resp.clicked() && !drag.hovered();
    });
    app.agent.changes.compare = if close { None } else { Some(cmp) };
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Undoing a turn keeps the objects that are still there selected.
    #[test]
    fn undoing_a_turn_keeps_the_selection() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        let mine = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 40, "height": 20})).unwrap()["id"].clone();
        begin(&mut app);
        // the agent recolours it and adds a second object
        app.run("paint.setFill", json!({"color": "#3b5bdb"})).unwrap();
        app.run("shape.ellipse", json!({"x": 80, "y": 10, "width": 30, "height": 30})).unwrap();
        finish(&mut app);
        let id = match app.agent.entries.last() {
            Some(Entry::Changes { id, .. }) => *id,
            e => panic!("{e:?}"),
        };
        app.run("select.set", json!({"ids": [mine]})).unwrap();
        app.run("agent.undoTurn", json!({"id": id})).unwrap();
        let sel: Vec<u64> = app.session.doc().unwrap().selection.objects.iter().map(|n| n.0).collect();
        assert_eq!(sel, [mine.as_u64().unwrap()], "the rectangle stays selected");
    }

    #[test]
    fn a_turn_that_changes_a_document_can_be_undone_and_redone() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 100})).unwrap();
        let shapes = |app: &SplinxApp| app.session.doc().unwrap().doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum::<usize>();
        begin(&mut app);
        // the agent draws (its tools run commands in the app)
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 40, "height": 20})).unwrap();
        finish(&mut app);
        let id = match app.agent.entries.last() {
            Some(Entry::Changes { id, docs, undone: false }) if docs.len() == 1 => *id,
            e => panic!("{e:?}"),
        };
        assert_eq!(shapes(&app), 1);
        app.run("agent.undoTurn", json!({"id": id})).unwrap();
        assert_eq!(shapes(&app), 0, "back as it was");
        assert!(matches!(app.agent.entries.last(), Some(Entry::Changes { undone: true, .. })));
        // ⌘Z brings the agent's version back; so does Redo
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(shapes(&app), 1);
        app.run("agent.undoTurn", json!({"id": id})).unwrap();
        app.run("agent.redoTurn", json!({"id": id})).unwrap();
        assert_eq!(shapes(&app), 1);
        // a turn that changes nothing gets no card
        let n = app.agent.entries.len();
        begin(&mut app);
        finish(&mut app);
        assert_eq!(app.agent.entries.len(), n);
        app.run("agent.compare", json!({"id": id})).unwrap();
        assert!(app.agent.changes.compare.is_some());
    }
}

#[cfg(test)]
mod card_tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};

    #[test]
    fn the_cards_buttons_do_what_they_say() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let run = |events: Vec<Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420.0, 200.0))), events, ..Default::default() };
            let mut clicked = None;
            let mut texts = vec![];
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| clicked = super::card(ui, 7, &["Results plot".to_string()], false));
            });
            out.textures_delta.clear();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            (clicked.map(|c| c.0), texts)
        };
        let (_, texts) = run(vec![]);
        let at = |s: &str| texts.iter().find(|(t, _)| t == s).map(|(_, r)| r.center()).unwrap_or_else(|| panic!("{s}: {texts:?}"));
        let click = |p: Pos2| {
            let b = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            run(vec![Event::PointerMoved(p)]);
            run(vec![b(true)]);
            run(vec![b(false)]).0
        };
        let undo = at("Undo");
        let compare = at("Compare");
        assert_eq!(click(undo), Some("agent.undoTurn"));
        assert_eq!(click(compare), Some("agent.compare"));
    }
}
