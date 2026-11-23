//! Object → Graph → Design…, Column… and Marker…: graph designs (art saved under a name) and the
//! column and marker designs of the selected graph (or of the series selected in it with the Group
//! Selection tool). Engine: `graph.design`, `graph.design.edit`, `graph.column`, `graph.marker`.
//!
//! Design… fields: `selected` (a design's name), `name` (rename it), `slide` (its sliding line,
//! 0–1), `action` = new|rename|delete|slide. Column… fields: `design` ("" = none), `style`
//! (vertical|uniform|repeat|sliding), `unit`, `chop`. Marker… fields: `design`.

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub const DESIGN: &str = "graphDesign";
pub const COLUMN: &str = "graphColumn";
pub const MARKER: &str = "graphMarker";

const STYLES: [(&str, &str); 4] =
    [("vertical", "Vertically Scaled"), ("uniform", "Uniformly Scaled"), ("repeat", "Repeating"), ("sliding", "Sliding")];

fn close(app: &mut SplinxApp, _: &Dialog) -> Result<Value, String> {
    app.ui.dialog = None;
    Ok(Value::Null)
}

pub(super) const DESIGN_SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Graph Design").into(), body: design_body, confirm: close, ok: None, min_width: 380.0, ..DialogSpec::FORM };
pub(super) const COLUMN_SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Graph Column").into(), body: column_body, confirm: column_ok, min_width: 360.0, ..DialogSpec::FORM };
pub(super) const MARKER_SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Graph Marker").into(), body: marker_body, confirm: marker_ok, min_width: 320.0, ..DialogSpec::FORM };

fn designs(app: &mut SplinxApp) -> Vec<String> {
    app.run("graph.design.list", json!({}))
        .ok()
        .and_then(|v| v["designs"].as_array().map(|a| a.iter().filter_map(|d| d["name"].as_str().map(str::to_string)).collect()))
        .unwrap_or_default()
}

/// Open Design…, Column… or Marker… (`kind`).
pub fn open(app: &mut SplinxApp, kind: &str) -> Result<Value, String> {
    let first = designs(app).into_iter().next().unwrap_or_default();
    let fields = match kind {
        DESIGN => json!({"selected": first, "name": first, "slide": 0.5, "action": ""}),
        COLUMN => json!({"design": first, "style": "vertical", "unit": 1, "chop": true}),
        _ => json!({"design": first}),
    };
    app.ui.dialog = Some(Dialog::new(kind, fields));
    Ok(Value::Null)
}

/// A list of the designs (and None first when `none`), the picked one in field `key`.
fn design_list(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog, key: &str, none: bool) {
    let t = Tokens::get(ui.ctx());
    let names = designs(app);
    widgets::list_box(ui, |ui| {
        egui::ScrollArea::vertical().id_salt(("graph-designs", key)).min_scrolled_height(140.0).max_height(140.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(140.0);
            let cur = d.str(key);
            if none && ui.selectable_label(cur.is_empty(), tl!("None")).clicked() {
                d.fields.insert(key.into(), json!(""));
            }
            if names.is_empty() {
                ui.label(egui::RichText::new(tl!("No designs yet: select art and choose Object › Graph › Design… › New Design.")).color(t.text_dim));
            }
            for n in &names {
                if ui.selectable_label(*n == cur, n).clicked() {
                    d.fields.insert(key.into(), json!(n));
                    if key == "selected" {
                        d.fields.insert("name".into(), json!(n));
                    }
                }
            }
        });
    });
}

fn design_body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let action = d.str("action");
    if !action.is_empty() {
        d.fields.insert("action".into(), json!(""));
        let sel = d.str("selected");
        let r = match action.as_str() {
            "new" => app.run("graph.design", json!({})).map(|v| {
                let n = v["name"].as_str().unwrap_or("").to_string();
                d.fields.insert("selected".into(), json!(n));
                d.fields.insert("name".into(), json!(n));
            }),
            "rename" if !sel.is_empty() => app.run("graph.design.edit", json!({"name": sel, "newName": d.str("name")})).map(|_| {
                d.fields.insert("selected".into(), json!(d.str("name")));
            }),
            "slide" if !sel.is_empty() => app.run("graph.design.edit", json!({"name": sel, "slide": d.f64("slide", 0.5)})).map(|_| ()),
            "delete" if !sel.is_empty() => app.run("graph.design.edit", json!({"name": sel, "delete": true})).map(|_| {
                d.fields.insert("selected".into(), json!(""));
            }),
            _ => Ok(()),
        };
        if let Err(e) = r {
            app.status(e);
        }
    }
    design_list(app, ui, d, "selected", false);
    ui.add_space(8.0);
    let mut act = None;
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Name:"));
        let r = form::text_edit(ui, d, "name", 150.0);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            act = Some("rename");
        }
    });
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Sliding line:"));
        if let Some(v) = widgets::plain_field(ui, "graph-slide", d.f64("slide", 0.5) * 100.0, "%", 0, 60.0) {
            d.fields.insert("slide".into(), json!((v / 100.0).clamp(0.0, 1.0)));
            act = Some("slide");
        }
        widgets::dim_label(ui, tl!("from the top (Sliding columns)"));
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let has_sel = app.session.active().is_some_and(|s| !s.selection.objects.is_empty());
        if ui
            .add_enabled_ui(has_sel, |ui| widgets::flat_button(ui, tl!("New Design"), 96.0))
            .inner
            .on_hover_text(tl!("Save the selected art as a design"))
            .clicked()
        {
            act = Some("new");
        }
        let picked = !d.str("selected").is_empty();
        if ui.add_enabled_ui(picked, |ui| widgets::flat_button(ui, tl!("Rename"), 70.0)).inner.clicked() {
            act = Some("rename");
        }
        if ui.add_enabled_ui(picked, |ui| widgets::flat_button(ui, tl!("Delete Design"), 100.0)).inner.clicked() {
            act = Some("delete");
        }
    });
    if let Some(a) = act {
        d.fields.insert("action".into(), json!(a));
    }
    false
}

fn column_body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    widgets::dim_label(ui, tl!("Choose Column Design:"));
    design_list(app, ui, d, "design", true);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Column Type:"));
        let cur = STYLES.iter().find(|s| s.0 == d.str("style")).map_or(STYLES[0].1, |s| s.1);
        let labels: Vec<&str> = STYLES.iter().map(|s| s.1).collect();
        if let Some(i) = widgets::dropdown(ui, "graph-col-style", cur, &labels, 150.0) {
            d.fields.insert("style".into(), json!(STYLES[i].0));
        }
    });
    if d.str("style") == "repeat" {
        ui.horizontal(|ui| {
            widgets::dim_label(ui, tl!("Each Design Represents:"));
            if let Some(v) = widgets::plain_field(ui, "graph-col-unit", d.f64("unit", 1.0), "units", 2, 70.0) {
                d.fields.insert("unit".into(), json!(v.max(1e-6)));
            }
        });
        ui.horizontal(|ui| {
            widgets::dim_label(ui, tl!("For Fractions:"));
            if widgets::radio(ui, tl!("Chop Design"), d.bool("chop"), true) {
                d.fields.insert("chop".into(), json!(true));
            }
            if widgets::radio(ui, tl!("Scale Design"), !d.bool("chop"), true) {
                d.fields.insert("chop".into(), json!(false));
            }
        });
    }
    false
}

fn design_value(d: &Dialog) -> Value {
    let n = d.str("design");
    if n.is_empty() { Value::Null } else { json!(n) }
}

fn column_ok(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let p = json!({"design": design_value(d), "style": d.str("style"), "unit": d.f64("unit", 1.0), "chop": d.bool("chop")});
    let r = app.run("graph.column", p)?;
    app.ui.dialog = None;
    Ok(r)
}

fn marker_body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    widgets::dim_label(ui, tl!("Choose Marker Design:"));
    design_list(app, ui, d, "design", true);
    false
}

fn marker_ok(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let r = app.run("graph.marker", json!({"design": design_value(d)}))?;
    app.ui.dialog = None;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_engine::Session;

    fn frame(app: &mut SplinxApp) {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| super::super::show(app, ui.ctx()));
        out.textures_delta.clear();
    }

    #[test]
    fn design_column_and_marker_dialogs() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 600, "height": 600})).unwrap();
        let art = app.run("shape.ellipse", json!({"x": 400, "y": 400, "width": 10, "height": 20})).unwrap()["id"].as_u64().unwrap();
        app.run("select.set", json!({"ids": [art]})).unwrap();
        app.run("ui.graphDesign", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("action".into(), json!("new"));
        frame(&mut app);
        assert_eq!(app.ui.dialog.as_ref().unwrap().str("selected"), "New Design");
        crate::dialogs::confirm(&mut app).unwrap();
        let g = app.run("graph.create", json!({"type": "column", "x": 50, "y": 50, "width": 300, "height": 200})).unwrap()["id"].as_u64().unwrap();
        app.run("select.set", json!({"ids": [g]})).unwrap();
        app.run("ui.graphColumn", json!({})).unwrap();
        frame(&mut app);
        assert_eq!(app.ui.dialog.as_ref().unwrap().str("design"), "New Design");
        app.ui.dialog.as_mut().unwrap().fields.insert("style".into(), json!("repeat"));
        frame(&mut app);
        crate::dialogs::confirm(&mut app).unwrap();
        let spec = app.session.doc().unwrap().doc.node(splinx_doc::NodeId(g)).unwrap().graph.clone().unwrap();
        assert_eq!(spec.designs[0].column.as_ref().map(|c| c.style), Some(splinx_doc::ColumnStyle::Repeat));
        // Marker… on a column graph: the engine says why not, the dialog stays open.
        app.run("ui.graphMarker", json!({})).unwrap();
        assert!(crate::dialogs::confirm(&mut app).is_err());
    }
}
