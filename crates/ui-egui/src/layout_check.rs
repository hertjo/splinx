//! View › Check Layout in the app: the engine's layout check (`document.checkLayout`) shown over the canvas.
//!
//! Running the command (the menu, the command palette, a script or the agent) opens a small panel at the canvas's
//! top right listing what it found, and outlines each problem on the canvas with its number. Hovering a row
//! highlights its outline; clicking it selects the objects involved. While the panel is open the check runs again
//! after every change to the document (it takes milliseconds), so fixing a fault takes it off the list. `{show:
//! false}` runs the check without the panel.

use egui::{Color32, CornerRadius, Sense, Shape, Stroke, vec2};
use serde_json::{Value, json};
use splinx_geom::{Point, Rect};

use crate::SplinxApp;
use crate::canvas::Xf;
use crate::theme::Tokens;
use crate::widgets;

/// The command it shows.
pub const COMMAND: &str = "document.checkLayout";
/// The panel's width (screen points).
const WIDTH: f32 = 300.0;
/// Rows the list shows before it scrolls.
const MAX_HEIGHT: f32 = 320.0;
/// Outlines drawn at most (the list holds them all).
const MAX_OUTLINES: usize = 400;

/// One issue as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: String,
    pub message: String,
    pub ids: Vec<u64>,
    pub bounds: Rect,
}

/// The panel's state.
#[derive(Clone, Debug, Default)]
pub struct LayoutCheck {
    pub open: bool,
    /// The parameters it ran with (run again with them after each change).
    pub params: Value,
    /// The document and revision checked.
    pub key: (u64, u64),
    pub issues: Vec<Found>,
    pub checked: usize,
    pub truncated: usize,
    /// The row under the pointer (its outline is highlighted).
    pub hovered: Option<usize>,
}

fn parse(v: &Value) -> Vec<Found> {
    v["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            let b: Vec<f64> = i["bounds"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            Found {
                kind: i["kind"].as_str().unwrap_or_default().to_string(),
                message: i["message"].as_str().unwrap_or_default().to_string(),
                ids: i["ids"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect(),
                bounds: if b.len() == 4 { Rect::new(b[0], b[1], b[2], b[3]) } else { Rect::ZERO },
            }
        })
        .collect()
}

fn doc_key(app: &SplinxApp) -> Option<(u64, u64)> {
    app.session.active().map(|d| (d.uid, d.revision))
}

fn store(app: &mut SplinxApp, params: Value, v: &Value) {
    let key = doc_key(app).unwrap_or_default();
    let c = &mut app.layout_check;
    c.issues = parse(v);
    c.checked = v["checked"].as_u64().unwrap_or(0) as usize;
    c.truncated = v["truncated"].as_u64().unwrap_or(0) as usize;
    c.params = params;
    c.hovered = None;
    c.open = true;
    c.key = key;
}

/// `document.checkLayout` through the app: the engine's result, and the panel with it (unless `show: false`).
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if id != COMMAND {
        return None;
    }
    let mut params = if p.is_object() { p.clone() } else { json!({}) };
    let show = params.as_object_mut().and_then(|o| o.remove("show")).and_then(|v| v.as_bool()) != Some(false);
    let r = app.session.execute(COMMAND, &params).map_err(|e| e.to_string());
    if let Ok(v) = &r
        && show
    {
        store(app, params, v);
    }
    Some(r)
}

/// Close the panel (its outlines go with it).
pub fn close(app: &mut SplinxApp) {
    app.layout_check = LayoutCheck::default();
}

/// Check again when the document changed (or another one became active) since the last run.
fn refresh(app: &mut SplinxApp) {
    if !app.layout_check.open {
        return;
    }
    let Some(key) = doc_key(app) else {
        close(app);
        return;
    };
    if key == app.layout_check.key {
        return;
    }
    let params = app.layout_check.params.clone();
    match app.session.execute(COMMAND, &params) {
        Ok(v) => {
            let hovered = app.layout_check.hovered;
            store(app, params, &v);
            app.layout_check.hovered = hovered.filter(|h| *h < app.layout_check.issues.len());
        }
        // (an artboard that no longer exists): checked as a whole
        Err(_) => match app.session.execute(COMMAND, &json!({})) {
            Ok(v) => store(app, json!({}), &v),
            Err(_) => close(app),
        },
    }
}

/// The colour an issue is outlined in.
pub fn color(t: &Tokens, kind: &str) -> Color32 {
    match kind {
        "tiny" | "empty" => t.warning,
        _ => t.error,
    }
}

fn quad(xf: &Xf, r: Rect, grow: f32) -> Vec<egui::Pos2> {
    let pts = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].map(|p| xf.to_screen(p));
    let c = pts.iter().fold(egui::Pos2::ZERO, |a, p| a + p.to_vec2() / 4.0);
    pts.iter()
        .map(|p| {
            let d = *p - c;
            let n = vec2(d.x.signum(), d.y.signum());
            *p + n * grow
        })
        .collect()
}

/// The outlines on the canvas: each issue's place, a little outside it, with its number at its top left.
pub fn paint(app: &mut SplinxApp, p: &egui::Painter, xf: &Xf) {
    refresh(app);
    let c = &app.layout_check;
    if !c.open || c.issues.is_empty() {
        return;
    }
    let t = Tokens::get(p.ctx());
    let font = egui::FontId::proportional(10.0);
    for (i, f) in c.issues.iter().enumerate().take(MAX_OUTLINES) {
        let col = color(&t, &f.kind);
        let hot = c.hovered == Some(i);
        let pts = quad(xf, f.bounds, 3.0);
        if hot {
            p.add(Shape::convex_polygon(pts.clone(), col.gamma_multiply(0.14), Stroke::NONE));
        }
        let stroke = Stroke::new(if hot { 2.0 } else { 1.25 }, col);
        if hot {
            p.add(Shape::closed_line(pts.clone(), stroke));
        } else {
            let mut ring = pts.clone();
            ring.push(pts[0]);
            p.extend(Shape::dashed_line(&ring, stroke, 4.0, 2.5));
        }
        // the number, in a tab on the outline's top-left corner
        let corner = pts.iter().copied().fold(pts[0], |a, b| if b.y + b.x < a.y + a.x { b } else { a });
        let text = format!("{}", i + 1);
        let galley = p.layout_no_wrap(text, font.clone(), Color32::WHITE);
        let tab = egui::Rect::from_min_size(corner - vec2(0.0, galley.size().y + 2.0), galley.size() + vec2(6.0, 2.0));
        p.rect_filled(tab, CornerRadius::same(3), col);
        p.galley(tab.min + vec2(3.0, 1.0), galley, Color32::WHITE);
    }
}

/// A short name for an issue's kind, as the list shows it.
fn kind_label(kind: &str) -> &'static str {
    match kind {
        "overlap" => "Overlap",
        "off-canvas" => "Off canvas",
        "crossed" => "Crossed",
        "covered" => "Covered",
        "tiny" => "Too small",
        "empty" => "Empty",
        _ => "Issue",
    }
}

/// The panel at the canvas's top right.
pub fn show(app: &mut SplinxApp, ctx: &egui::Context) {
    if !app.layout_check.open {
        return;
    }
    let Some(canvas) = crate::split::area(app) else { return };
    let t = Tokens::get(ctx);
    let mut pick: Option<usize> = None;
    let mut hovered = None;
    let (mut again, mut shut) = (false, false);
    let pos = egui::pos2(canvas.right() - WIDTH - 14.0, canvas.top() + 12.0);
    egui::Area::new(egui::Id::new("layout-check")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
        egui::Frame::popup(&ctx.global_style())
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(CornerRadius::same(t.radius.max(6)))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(WIDTH);
                let c = &app.layout_check;
                ui.horizontal(|ui| {
                    crate::icons::icon(ui, "sx-check-layout", 16.0, t.icon);
                    ui.label(egui::RichText::new(tl!("Check Layout")).strong().color(t.text_strong));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        shut = widgets::icon_button(ui, "x", "Close", false, 20.0).clicked();
                        again = widgets::icon_button(ui, "rotate-cw", "Check Again", false, 20.0).clicked();
                    });
                });
                ui.add_space(2.0);
                let n = c.issues.len() + c.truncated;
                let summary = match n {
                    0 => format!("No issues in {} objects", c.checked),
                    1 => "1 issue".to_string(),
                    n => format!("{n} issues"),
                };
                ui.label(egui::RichText::new(summary).color(t.text_dim).size(t.font_size - 1.0));
                if c.issues.is_empty() {
                    return;
                }
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(MAX_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, f) in c.issues.iter().enumerate() {
                        let col = color(&t, &f.kind);
                        let row = ui.horizontal(|ui| {
                            let (badge, _) = ui.allocate_exact_size(vec2(20.0, 16.0), Sense::hover());
                            ui.painter().rect_filled(badge, CornerRadius::same(3), col);
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", i + 1),
                                egui::FontId::proportional(10.0),
                                Color32::WHITE,
                            );
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tl!(kind_label(&f.kind))).color(col).size(t.font_size - 1.0));
                                ui.add(egui::Label::new(egui::RichText::new(&f.message).color(t.text)).wrap());
                            });
                        });
                        let r = row.response.rect.expand2(vec2(4.0, 2.0));
                        let resp = ui.interact(r, egui::Id::new(("layout-check-row", i)), Sense::click());
                        if resp.hovered() {
                            hovered = Some(i);
                            ui.painter().rect_filled(r, CornerRadius::same(4), t.hover.gamma_multiply(0.6));
                        }
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &f.message));
                        if resp.clicked() {
                            pick = Some(i);
                        }
                        ui.add_space(4.0);
                    }
                    if c.truncated > 0 {
                        ui.label(egui::RichText::new(format!("{} more not listed", c.truncated)).color(t.text_dim));
                    }
                });
            });
    });
    app.layout_check.hovered = hovered;
    if shut {
        close(app);
        return;
    }
    if again {
        let params = app.layout_check.params.clone();
        let _ = command(app, COMMAND, &params);
    }
    if let Some(i) = pick {
        select_issue(app, i);
    }
}

/// Select the objects of issue `i` (the list's click).
pub fn select_issue(app: &mut SplinxApp, i: usize) {
    let Some(f) = app.layout_check.issues.get(i) else { return };
    let ids: Vec<u64> =
        f.ids.iter().copied().filter(|id| app.session.active().is_some_and(|d| d.doc.node(splinx_doc::NodeId(*id)).is_some())).collect();
    if !ids.is_empty() {
        let _ = app.run("select.set", json!({ "ids": ids }));
    }
}
