//! Object › Objects on Path › Options: how the selected Objects on Path group's objects sit along
//! its path, previewed live. OK runs `object.onPath.options` as one undo step.
//!
//! Fields: `auto` (bool: spread evenly), `spacing` (pt between neighbours along the path),
//! `start` (pt from the first anchor), `offset` (pt along the normal), `align` (Rotate with
//! Path), `rotate` (degrees), `preview`.

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::{SplinxApp, widgets};

/// The dialog kind of Objects on Path Options.
pub const KIND: &str = "onPathOptions";

const CMD: &str = "object.onPath.options";

pub(super) const SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Objects on Path Options").into(), body, confirm, preview: true, min_width: 320.0, ..DialogSpec::FORM };

/// Open the dialog on the selected group's settings.
pub fn open(app: &mut SplinxApp) -> Result<Value, String> {
    let q = app.run(CMD, json!({}))?;
    let spacing = q["spacing"].as_f64();
    let fields = json!({
        "auto": spacing.is_none(),
        "spacing": spacing.unwrap_or(20.0),
        "start": q["start"].as_f64().unwrap_or(0.0),
        "offset": q["offset"].as_f64().unwrap_or(0.0),
        "align": q["align"].as_bool().unwrap_or(true),
        "rotate": q["rotate"].as_f64().unwrap_or(0.0),
        "preview": true,
    });
    app.ui.dialog = Some(Dialog::new(KIND, fields));
    Ok(Value::Null)
}

fn params(d: &Dialog) -> Value {
    json!({
        "spacing": if d.bool("auto") { json!("auto") } else { json!(d.f64("spacing", 20.0).max(0.0)) },
        "start": d.f64("start", 0.0),
        "offset": d.f64("offset", 0.0),
        "align": d.bool("align"),
        "rotate": d.f64("rotate", 0.0),
    })
}

fn row(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, unit: &str) {
    ui.horizontal(|ui| {
        widgets::dim_label(ui, label);
        if let Some(v) = widgets::plain_field(ui, format!("onpath-{key}"), d.f64(key, 0.0), unit, 2, 80.0) {
            d.fields.insert(key.into(), json!(v));
        }
    });
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    form::check(ui, d, "auto", tl!("Auto Spacing"));
    ui.add_enabled_ui(!d.bool("auto"), |ui| row(ui, d, "spacing", tl!("Spacing:"), "pt"));
    row(ui, d, "start", tl!("Start:"), "pt");
    row(ui, d, "offset", tl!("Offset:"), "pt");
    form::check(ui, d, "align", tl!("Rotate with Path"));
    row(ui, d, "rotate", tl!("Rotate:"), "°");
    widgets::dim_label(ui, tl!("Spacing and Start are measured along the path; Offset across it, to the left of its direction."));
    let p = params(d);
    form::preview(app, ui, d, "Objects on Path Options", CMD, p);
    false
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    form::commit_preview(app, CMD, params(d))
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
    fn previews_the_spacing_and_ok_keeps_it_in_one_step() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 500, "height": 400})).unwrap();
        let line = app
            .run(
                "path.create",
                json!({"anchors": [{"x": 100, "y": 200}, {"x": 400, "y": 200}], "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
            )
            .unwrap()["id"]
            .clone();
        let a = app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].clone();
        let b = app.run("shape.rectangle", json!({"x": 30, "y": 0, "width": 10, "height": 10})).unwrap()["id"].clone();
        app.run("object.onPath.attach", json!({"path": line, "ids": [a, b.clone()]})).unwrap();
        let undo = app.session.doc().unwrap().history.undo.len();
        app.run("ui.onPathOptions", json!({})).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.kind, KIND);
        assert!(d.bool("auto"));
        d.fields.insert("auto".into(), json!(false));
        d.fields.insert("spacing".into(), json!(50.0));
        frame(&mut app);
        let x = |app: &SplinxApp| {
            let id = splinx_doc::NodeId(b.as_u64().unwrap());
            app.session.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().center().x
        };
        assert!((x(&app) - 150.0).abs() < 1e-6, "previewed");
        crate::dialogs::confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none());
        assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + 1);
        assert!((x(&app) - 150.0).abs() < 1e-6);
    }
}
