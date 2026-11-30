//! The Insert gallery (the dock's Insert tab): ready-made, editable building blocks for figures — labels, arrows,
//! callouts, braces, scale bars, axes and plots, panel grids, legends, flowcharts, networks — as thumbnails by
//! category, with a search. A click puts one at the centre of the view (`insert.item`), sized for the document.
//! Your own pieces come first ("Yours"): Save Selection keeps the selected objects as one (`insert.save`), placed
//! at the size they were saved; right-click one to delete it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;
use splinx_engine::cmd::insert::{ITEMS, Item};
use splinx_engine::tex::Typesetter;

use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// A thumbnail of `it`, made once per size in a scratch document of its own, its equations set by `typesetter`.
fn thumb(ui: &Ui, it: &Item, px: u32, typesetter: &Arc<Typesetter>) -> Option<egui::TextureHandle> {
    thread_local! {
        static RENDERER: RefCell<splinx_render::Renderer> = RefCell::new(splinx_render::Renderer::new());
        static CACHE: RefCell<HashMap<(&'static str, u32), Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
    }
    if let Some(t) = CACHE.with(|c| c.borrow().get(&(it.id, px)).cloned()) {
        return t;
    }
    let made = (|| {
        let mut s = splinx_engine::Session::new();
        s.typesetter = typesetter.clone();
        s.execute("file.new", &json!({"width": 400, "height": 300})).ok()?;
        s.edit("Size", |d, _| {
            d.label_size = Some(10.0);
            Ok(())
        })
        .ok()?;
        let r = s.execute("insert.item", &json!({"item": it.id})).ok()?;
        let ids: Vec<u64> = r["ids"].as_array()?.iter().filter_map(|v| v.as_u64()).collect();
        let id = if ids.len() == 1 {
            ids[0]
        } else {
            s.execute("select.set", &json!({"ids": ids})).ok()?;
            s.execute("object.group", &json!({})).ok()?["id"].as_u64()?
        };
        let doc = s.doc().ok()?.doc.clone();
        let img = RENDERER.with(|r| r.borrow_mut().render_thumbnail(&doc, splinx_doc::NodeId(id), px))?;
        let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
        Some(ui.ctx().load_texture(format!("insert-{}-{px}", it.id), color, egui::TextureOptions::LINEAR))
    })();
    CACHE.with(|c| c.borrow_mut().insert((it.id, px), made.clone()));
    made
}

/// A thumbnail of your insert at `path` (its page, rendered once per file version and size).
fn thumb_mine(ui: &Ui, path: &str, modified: u64, px: u32) -> Option<egui::TextureHandle> {
    thread_local! {
        static CACHE: RefCell<HashMap<(String, u64, u32), Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
    }
    let key = (path.to_string(), modified, px);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let made = (|| {
        let mut s = splinx_engine::Session::new();
        s.execute("document.open", &json!({"path": path})).ok()?;
        let doc = s.doc().ok()?.doc.clone();
        let board = doc.artboards.first()?.rect;
        let scale = f64::from(px) / board.width().max(board.height()).max(1.0);
        let img = splinx_render::Renderer::new().render_region(&doc, board, scale, true);
        let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
        Some(ui.ctx().load_texture(format!("insert-mine-{path}-{modified}-{px}"), color, egui::TextureOptions::LINEAR))
    })();
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made
}

/// One of your inserts: name, path, modified (unix s).
type Mine = (String, String, u64);

/// Your inserts, the folder read again every few seconds (one saved elsewhere shows up).
fn mine(ui: &Ui) -> Vec<Mine> {
    let id = egui::Id::new("insert-mine");
    let now = ui.input(|i| i.time);
    let cached: Option<(f64, Vec<Mine>)> = ui.data(|d| d.get_temp(id));
    match cached {
        Some((at, list)) if now - at < 2.0 && now >= at => list,
        _ => {
            let list = splinx_engine::cmd::insert::mine();
            ui.data_mut(|d| d.insert_temp(id, (now, list.clone())));
            list
        }
    }
}

/// Forget the cached list of your inserts (one was saved or deleted).
fn reread_mine(ui: &Ui) {
    ui.data_mut(|d| d.remove::<(f64, Vec<Mine>)>(egui::Id::new("insert-mine")));
}

/// One gallery tile: a white well with the thumbnail `tex`, the name under it.
fn paint_tile(
    ui: &mut Ui,
    t: &Tokens,
    size: egui::Vec2,
    thumb_h: f32,
    name: &str,
    tex: impl FnOnce(&Ui, u32) -> Option<egui::TextureHandle>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let card = rect.shrink(2.0);
    let hovered = resp.hovered();
    ui.painter().rect_filled(card, t.cr(), if hovered { t.hover } else { t.input });
    ui.painter().rect_stroke(card, t.cr(), Stroke::new(1.0, if hovered { t.accent } else { t.border }), StrokeKind::Inside);
    let well = egui::Rect::from_min_size(card.min + vec2(6.0, 6.0), vec2(card.width() - 12.0, thumb_h - 6.0));
    ui.painter().rect_filled(well, 4.0, egui::Color32::WHITE);
    let px = (well.height().min(well.width()) * ui.ctx().pixels_per_point()).round() as u32;
    if let Some(tex) = tex(ui, px.max(16)) {
        let s = tex.size_vec2();
        let k = ((well.width() - 10.0) / s.x).min((well.height() - 10.0) / s.y);
        let r = egui::Rect::from_center_size(well.center(), s * k);
        ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_string(),
        egui::FontId::proportional(t.font_size - 1.0),
        if hovered { t.text_strong } else { t.text },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(card.width() - 10.0);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(card.center().x - g.size().x / 2.0, card.max.y - 11.0 - g.size().y / 2.0), g, t.text);
    resp
}

/// Save Selection: a button, or (once pressed) a name field with Save. → a name to save the selection as.
fn save_row(app: &SplinxApp, ui: &mut Ui, t: &Tokens) -> Option<String> {
    let has_selection = app.session.active().is_some_and(|d| !d.selection.is_empty());
    let id = ui.id().with("insert-save-name");
    let mut naming: Option<String> = ui.data(|d| d.get_temp(id));
    if !has_selection {
        if naming.is_some() {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        return None;
    }
    let mut out = None;
    match naming.as_mut() {
        None => {
            let resp = ui.add_sized(
                vec2(ui.available_width(), 26.0),
                egui::Button::new(egui::RichText::new(format!("＋  {}", tl!("Save selection to Yours"))).color(t.accent_strong))
                    .fill(t.hover)
                    .corner_radius(t.cr()),
            );
            if resp.on_hover_text(tl!("Keep the selected objects as your own piece, to insert into any document")).clicked() {
                ui.data_mut(|d| d.insert_temp(id, String::new()));
            }
        }
        Some(name) => {
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(name).hint_text(tl!("Name it")).desired_width(ui.available_width() - 120.0));
                if !field.has_focus() && name.is_empty() && !field.lost_focus() {
                    field.request_focus();
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let save = ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tl!("Save"))).clicked();
                let cancel = ui.button(tl!("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                if (enter || save) && !name.trim().is_empty() {
                    out = Some(name.trim().to_string());
                }
                if out.is_some() || cancel {
                    ui.data_mut(|d| d.remove::<String>(id));
                } else {
                    let keep = name.clone();
                    ui.data_mut(|d| d.insert_temp(id, keep));
                }
            });
        }
    }
    ui.add_space(4.0);
    out
}

/// Does `it` match every word of `q`?
fn matches(it: &Item, q: &str) -> bool {
    let hay = format!("{} {} {}", it.name, it.category, it.keywords).to_lowercase();
    q.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

/// Put `id` at the centre of the view.
pub fn insert(app: &mut SplinxApp, id: &str) {
    let mut p = json!({ "item": id });
    if let Some(c) = app.view().map(|v| v.center) {
        p["x"] = json!(c.x);
        p["y"] = json!(c.y);
    }
    if let Err(e) = app.run("insert.item", p) {
        app.status(e);
    }
}

/// Put your insert at `path` at the centre of the view.
pub fn insert_mine(app: &mut SplinxApp, path: &str) {
    let mut p = json!({ "path": path });
    if let Some(c) = app.view().map(|v| v.center) {
        p["x"] = json!(c.x);
        p["y"] = json!(c.y);
    }
    if let Err(e) = app.run("insert.item", p) {
        app.status(e);
    }
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(8.0);
    let q = crate::widgets::search_field(ui, ui.id().with("insert-search"), "Search: brace, axes, legend, flow…");
    ui.add_space(6.0);
    if app.session.active().is_none() {
        crate::widgets::dim_label(ui, "Open or start a document to insert into it.");
        return;
    }
    if let Some(name) = save_row(app, ui, &t) {
        match app.run("insert.save", json!({ "name": name })) {
            Ok(r) => app.status(format!("Saved {} to Yours in the Insert gallery", r["name"].as_str().unwrap_or("it"))),
            Err(e) => app.status(e),
        }
        reread_mine(ui);
    }
    let tile = vec2(((ui.available_width() - 12.0) / 2.0).clamp(96.0, 160.0), 0.0);
    let thumb_h = tile.x * 0.62;
    let typesetter = app.session.typesetter.clone();
    let yours: Vec<Mine> = {
        let words: Vec<String> = q.to_lowercase().split_whitespace().map(str::to_string).collect();
        mine(ui)
            .into_iter()
            .filter(|(n, _, _)| words.iter().all(|w| n.to_lowercase().contains(w) || "yours mine my own".contains(w.as_str())))
            .collect()
    };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut shown = 0;
        let mut category = "";
        let mut clicked = None;
        let mut place: Option<String> = None;
        let mut delete: Option<String> = None;
        if !yours.is_empty() {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(tl!("Yours")).font(theme::semibold(t.font_size)).color(t.text_dim));
            ui.add_space(4.0);
            for pair in yours.chunks(2) {
                ui.horizontal(|ui| {
                    for (name, path, modified) in pair {
                        let resp = paint_tile(ui, &t, vec2(tile.x, thumb_h + 24.0), thumb_h, name, |ui, px| thumb_mine(ui, path, *modified, px));
                        resp.context_menu(|ui| {
                            if ui.button(tl!("Delete")).clicked() {
                                delete = Some(path.clone());
                                ui.close();
                            }
                        });
                        if resp.on_hover_text(format!("Insert {name} at the centre of the view (right-click to delete)")).clicked() {
                            place = Some(path.clone());
                        }
                        shown += 1;
                    }
                });
            }
        }
        let items: Vec<&Item> = ITEMS.iter().filter(|i| matches(i, &q)).collect();
        let mut i = 0;
        while i < items.len() {
            if items[i].category != category {
                category = items[i].category;
                ui.add_space(if shown == 0 { 2.0 } else { 10.0 });
                ui.label(egui::RichText::new(category).font(theme::semibold(t.font_size)).color(t.text_dim));
                ui.add_space(4.0);
            }
            // a row of tiles of one category
            let row: Vec<&Item> = items[i..].iter().take_while(|x| x.category == category).copied().collect();
            for pair in row.chunks(2) {
                ui.horizontal(|ui| {
                    for it in pair {
                        let resp = paint_tile(ui, &t, vec2(tile.x, thumb_h + 24.0), thumb_h, it.name, |ui, px| thumb(ui, it, px, &typesetter));
                        if resp.on_hover_text(format!("Insert {} at the centre of the view", it.name)).clicked() {
                            clicked = Some(it.id);
                        }
                        shown += 1;
                    }
                });
            }
            i += row.len();
        }
        if shown == 0 {
            crate::widgets::dim_label(ui, "Nothing matches.");
        }
        if let Some(id) = clicked {
            insert(app, id);
        }
        if let Some(path) = place {
            insert_mine(app, &path);
        }
        if let Some(path) = delete {
            if let Err(e) = app.run("insert.delete", json!({ "path": path })) {
                app.status(e);
            }
            reread_mine(ui);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_finds_items_by_name_category_and_words() {
        let find = |q: &str| ITEMS.iter().filter(|i| matches(i, q)).map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(find("brace"), ["brace"]);
        assert!(find("diagram").contains(&"flow") && find("diagram").contains(&"tree"));
        assert_eq!(find("neural"), ["network"]);
        assert!(find("x y axis").contains(&"axes"));
        assert!(find("zzz").is_empty());
        assert_eq!(find("complex"), ["domain-coloring", "conformal-grid"]);
        assert_eq!(find("eigenvalue"), ["eigenvectors"]);
        assert!(find("matrix").contains(&"linear-map") && find("svd") == ["svd"]);
        assert_eq!(find("hypotenuse"), ["proof-pythagoras"]);
        assert!(find("proof").len() == 4 && find("euclid") == ["construction"]);
        assert_eq!(find("nullcline"), ["phase-portrait"]);
        assert_eq!(find("lyapunov"), ["separation"]);
        assert!(find("chaos").contains(&"lorenz") && find("vortex") == ["flowing-particles"] && find("dipole") == ["stream-lines"]);
    }

    #[test]
    fn every_item_has_a_thumbnail() {
        // equations set without LaTeX, so the test runs where it isn't installed
        let typesetter = Arc::new(Typesetter::new(Some(Arc::new(splinx_testkit::fixtures::BoxTypesetter))));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for it in ITEMS {
                assert!(thumb(ui, it, 64, &typesetter).is_some(), "{}", it.id);
            }
        });
        out.textures_delta.clear();
    }
}

#[cfg(test)]
mod render_templates {
    /// Writes every template, in every look, to $SX_TPL_OUT as PNGs (animated ones at 70 % of their time).
    #[test]
    #[ignore]
    fn render_all_templates() {
        let out = std::env::var("SX_TPL_OUT").unwrap_or_else(|_| "/tmp/tpl".into());
        let mut r = splinx_render::Renderer::new();
        for t in splinx_engine::cmd::templates::TEMPLATES {
            for l in splinx_engine::cmd::templates::LOOKS {
                let mut s = splinx_engine::Session::new();
                s.execute("template.new", &serde_json::json!({"template": t.id, "look": l.id})).unwrap();
                let doc = s.doc().unwrap().doc.clone();
                let doc = match (&doc.animation, t.duration) {
                    (Some(a), Some(d)) => a.frame(&doc, d * 0.7),
                    _ => (*doc).clone(),
                };
                let board = doc.artboards[0].rect;
                let scale = 900.0 / board.width().max(board.height());
                let img = r.render_region(&doc, board, scale, true);
                let im = image::RgbaImage::from_raw(img.width, img.height, img.pixels.clone()).unwrap();
                im.save(format!("{out}/{}-{}.png", t.id, l.id)).unwrap();
            }
        }
    }
}
