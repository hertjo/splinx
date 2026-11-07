//! The Insert gallery (the dock's Insert tab): ready-made, editable building blocks for figures — labels, arrows,
//! callouts, braces, scale bars, axes and plots, panel grids, legends, flowcharts, networks — as thumbnails by
//! category, with a search. A click puts one at the centre of the view (`insert.item`), sized for the document.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Sense, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;
use splinx_engine::cmd::insert::{ITEMS, Item};

use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// A thumbnail of `it`, made once per size in a scratch document of its own.
fn thumb(ui: &Ui, it: &Item, px: u32) -> Option<egui::TextureHandle> {
    thread_local! {
        static RENDERER: RefCell<splinx_render::Renderer> = RefCell::new(splinx_render::Renderer::new());
        static CACHE: RefCell<HashMap<(&'static str, u32), Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
    }
    if let Some(t) = CACHE.with(|c| c.borrow().get(&(it.id, px)).cloned()) {
        return t;
    }
    let made = (|| {
        let mut s = splinx_engine::Session::new();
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

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(8.0);
    let q = crate::widgets::search_field(ui, ui.id().with("insert-search"), "Search: brace, axes, legend, flow…");
    ui.add_space(6.0);
    if app.session.active().is_none() {
        crate::widgets::dim_label(ui, "Open or start a document to insert into it.");
        return;
    }
    let tile = vec2(((ui.available_width() - 12.0) / 2.0).clamp(96.0, 160.0), 0.0);
    let thumb_h = tile.x * 0.62;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut shown = 0;
        let mut category = "";
        let mut clicked = None;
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
                        let (rect, resp) = ui.allocate_exact_size(vec2(tile.x, thumb_h + 24.0), Sense::click());
                        let card = rect.shrink(2.0);
                        let hovered = resp.hovered();
                        ui.painter().rect_filled(card, t.cr(), if hovered { t.hover } else { t.input });
                        ui.painter().rect_stroke(card, t.cr(), Stroke::new(1.0, if hovered { t.accent } else { t.border }), StrokeKind::Inside);
                        let well = egui::Rect::from_min_size(card.min + vec2(6.0, 6.0), vec2(card.width() - 12.0, thumb_h - 6.0));
                        ui.painter().rect_filled(well, 4.0, egui::Color32::WHITE);
                        let px = (well.height().min(well.width()) * ui.ctx().pixels_per_point()).round() as u32;
                        if let Some(tex) = thumb(ui, it, px.max(16)) {
                            let s = tex.size_vec2();
                            let k = ((well.width() - 10.0) / s.x).min((well.height() - 10.0) / s.y);
                            let r = egui::Rect::from_center_size(well.center(), s * k);
                            ui.painter().image(
                                tex.id(),
                                r,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                egui::Color32::WHITE,
                            );
                        }
                        ui.painter().text(
                            egui::pos2(card.center().x, card.max.y - 11.0),
                            egui::Align2::CENTER_CENTER,
                            it.name,
                            egui::FontId::proportional(t.font_size - 1.0),
                            if hovered { t.text_strong } else { t.text },
                        );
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
    }

    #[test]
    fn every_item_has_a_thumbnail() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for it in ITEMS {
                assert!(thumb(ui, it, 64).is_some(), "{}", it.id);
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
