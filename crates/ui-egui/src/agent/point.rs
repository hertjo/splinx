//! Point and ask: drag a box on the canvas and the agent gets a picture of it (its surroundings too, the box marked
//! and the rest dimmed) and where it is: the box in document points and the objects in it. "Make this thicker" then
//! means exactly what was pointed at.

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, vec2};
use splinx_geom::Rect as DocRect;

use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// Pointing: since the button was pressed, and where a drag started (screen).
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointing {
    pub on: bool,
    pub from: Option<egui::Pos2>,
}

/// Start (or stop) pointing at the canvas.
pub fn toggle(app: &mut SplinxApp, on: Option<bool>) {
    let on = on.unwrap_or(!app.agent.pointing.on) && app.session.active().is_some();
    app.agent.pointing = Pointing { on, from: None };
}

/// The objects of `doc` whose bounds meet `r` (top level and in groups, up to 24): `name (#id)` or their kind.
fn objects_in(doc: &splinx_doc::Document, r: DocRect) -> Vec<String> {
    fn walk(n: &splinx_doc::Node, r: DocRect, out: &mut Vec<String>) {
        if out.len() >= 24 || !n.visible {
            return;
        }
        let meets = n.geometric_bounds().is_some_and(|b| b.x0 < r.x1 && b.x1 > r.x0 && b.y0 < r.y1 && b.y1 > r.y0);
        if !meets {
            return;
        }
        match n.children() {
            Some(kids) if matches!(n.kind, splinx_doc::NodeKind::Layer { .. }) || kids.len() > 12 => {
                for c in kids {
                    walk(c, r, out);
                }
            }
            _ => out.push(format!("{} (#{})", n.display_name(), n.id.0)),
        }
    }
    let mut out = vec![];
    for l in &doc.layers {
        walk(l, r, &mut out);
    }
    out
}

/// The picture of `r` with its surroundings: the box marked in the accent, the rest dimmed; PNG bytes.
fn picture(doc: &splinx_doc::Document, r: DocRect, accent: Color32) -> Option<Vec<u8>> {
    let pad = (r.width().max(r.height()) * 0.35).max(12.0);
    let region = DocRect::new(r.x0 - pad, r.y0 - pad, r.x1 + pad, r.y1 + pad);
    let scale = (1400.0 / region.width().max(region.height()).max(1.0)).clamp(0.5, 8.0);
    let img = splinx_render::Renderer::new().render_region(doc, region, scale, true);
    let (w, h) = (img.width, img.height);
    let mut rgba = image::RgbaImage::from_raw(w, h, img.pixels.clone())?;
    let bx = |x: f64| ((x - region.x0) * scale).round() as i64;
    let by = |y: f64| ((y - region.y0) * scale).round() as i64;
    let (x0, y0, x1, y1) = (bx(r.x0), by(r.y0), bx(r.x1), by(r.y1));
    let thick = 3i64;
    for (x, y, p) in rgba.enumerate_pixels_mut() {
        let (x, y) = (i64::from(x), i64::from(y));
        let inside = x >= x0 && x <= x1 && y >= y0 && y <= y1;
        let edge = inside && (x - x0 < thick || x1 - x < thick || y - y0 < thick || y1 - y < thick);
        if edge {
            *p = image::Rgba([accent.r(), accent.g(), accent.b(), 255]);
        } else if !inside {
            // dimmed, toward a cool grey
            for c in &mut p.0[..3] {
                *c = (f32::from(*c) * 0.62 + 18.0) as u8;
            }
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Attach what is in `r` (document points): its picture, and a note of where it is and what it holds.
pub fn attach(app: &mut SplinxApp, r: DocRect, accent: Color32) -> Result<(), String> {
    let doc = app.session.doc().map_err(|e| e.to_string())?.doc.clone();
    let png = picture(&doc, r, accent).ok_or("couldn't draw that area")?;
    super::attach::add_bytes(app, "Pointed", "png", &png)?;
    let things = objects_in(&doc, r);
    let note = format!(
        "The user pointed at a box on the canvas: x {:.1}–{:.1} pt, y {:.1}–{:.1} pt (document coordinates), marked in the attached picture.{}",
        r.x0,
        r.x1,
        r.y0,
        r.y1,
        if things.is_empty() { " Nothing is drawn there.".to_string() } else { format!(" In it: {}.", things.join(", ")) }
    );
    app.agent.pointed.push(note);
    Ok(())
}

/// While pointing: the canvas dims a little, a crosshair and the box being dragged; a release attaches it.
pub fn overlay(app: &mut SplinxApp, ctx: &egui::Context) {
    if !app.agent.pointing.on {
        return;
    }
    let (Some(rect), Some(view)) = (app.canvas_rect, app.view().cloned()) else {
        app.agent.pointing = Pointing::default();
        return;
    };
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.agent.pointing = Pointing::default();
        return;
    }
    let t = Tokens::get(ctx);
    let xf = crate::canvas::Xf::new(rect, &view);
    let mut done = None;
    egui::Area::new(egui::Id::new("agent-point")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(rect.size(), Sense::drag());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(10, 12, 40, 40));
        p.rect_stroke(r.shrink(1.0), CornerRadius::ZERO, Stroke::new(2.0, t.accent), StrokeKind::Inside);
        if resp.drag_started() {
            app.agent.pointing.from = resp.interact_pointer_pos();
        }
        let now = ui.input(|i| i.pointer.latest_pos());
        if let (Some(a), Some(b)) = (app.agent.pointing.from, now) {
            let box_ = Rect::from_two_pos(a, b);
            p.rect_filled(box_, CornerRadius::same(4), t.accent.gamma_multiply(0.12));
            p.rect_stroke(box_, CornerRadius::same(4), Stroke::new(2.0, t.accent), StrokeKind::Middle);
            if resp.drag_stopped() && box_.width() > 6.0 && box_.height() > 6.0 {
                let (d0, d1) = (xf.to_doc(box_.min), xf.to_doc(box_.max));
                done = Some(DocRect::new(d0.x.min(d1.x), d0.y.min(d1.y), d0.x.max(d1.x), d0.y.max(d1.y)));
            }
        }
        // the hint along the top
        let hint = tl!("Drag a box around what you mean  ·  esc cancels");
        let g = ui.painter().layout_no_wrap(hint.to_string(), theme::semibold(12.5), Color32::WHITE);
        let pill = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 26.0), g.size() + vec2(44.0, 16.0));
        ui.painter().rect_filled(pill, CornerRadius::same(15), t.accent);
        icons::paint(ui, "dt-point", Rect::from_center_size(pill.left_center() + vec2(18.0, 0.0), vec2(15.0, 15.0)), Color32::WHITE);
        ui.painter().galley(egui::pos2(pill.left() + 32.0, pill.center().y - g.size().y / 2.0), g, Color32::WHITE);
    });
    if let Some(r) = done {
        app.agent.pointing = Pointing::default();
        match attach(app, r, t.accent) {
            Ok(()) => {
                app.ui.agent.open = true;
                app.agent.focus_input = true;
            }
            Err(e) => app.status(e),
        }
    }
}

/// The composer's Point button (on while pointing).
pub fn button(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let on = app.agent.pointing.on;
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), if on { t.accent.gamma_multiply(0.2) } else { t.hover });
    }
    icons::paint(ui, "dt-point", rect.shrink(3.0), if on { t.accent } else { t.icon });
    if resp.on_hover_text(tl!("Point at the canvas: drag a box around what you mean")).clicked() {
        toggle(app, None);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_box_names_what_is_in_it_and_its_picture_marks_it() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 40, "height": 30})).unwrap();
        app.run("shape.ellipse", json!({"x": 200, "y": 120, "width": 40, "height": 40})).unwrap();
        let doc = app.session.doc().unwrap().doc.clone();
        let found = objects_in(&doc, DocRect::new(10.0, 10.0, 80.0, 70.0));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(objects_in(&doc, DocRect::new(100.0, 10.0, 150.0, 40.0)).is_empty());
        let png = picture(&doc, DocRect::new(10.0, 10.0, 80.0, 70.0), Color32::from_rgb(59, 91, 219)).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(img.pixels().any(|p| p.0 == [59, 91, 219, 255]), "the box is marked");
    }
}
