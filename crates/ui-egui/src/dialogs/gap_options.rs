//! Object → Live Paint → Gap Options: whether the selected Live Paint groups close gaps between
//! their paths, and up to which size (Small, Medium or Large Gaps, or a custom size), previewed
//! live; Close Gaps with Paths turns the gaps found into real paths. OK runs
//! `livePaint.gapOptions` as one undo step.
//!
//! Fields: `detect` (bool), `stops` (`small`, `medium`, `large` or `custom`), `custom` (pt),
//! `preview`, and `action` = `closeGaps` (set by the button or `ui.dialog.set`).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::{SplinxApp, widgets};

/// The dialog kind of Gap Options.
pub const KIND: &str = "gapOptions";

const CMD: &str = "livePaint.gapOptions";
const STOPS: [(&str, &str); 4] = [("small", "Small Gaps"), ("medium", "Medium Gaps"), ("large", "Large Gaps"), ("custom", "Custom")];

pub(super) const SPEC: DialogSpec =
    DialogSpec { heading: |_| tl!("Gap Options").into(), body, confirm, preview: true, min_width: 340.0, ..DialogSpec::FORM };

/// Open Gap Options on the selected Live Paint group's settings.
pub fn open(app: &mut SplinxApp) -> Result<Value, String> {
    let q = app.run(CMD, json!({}))?;
    let size = q["size"].as_f64();
    let stops = match size {
        Some(x) => splinx_engine::cmd::buildcmds::GAP_SIZES.iter().find(|(_, v)| (*v - x).abs() < 1e-9).map_or("custom", |(k, _)| *k),
        None => "small",
    };
    let fields = json!({"detect": size.is_some(), "stops": stops, "custom": size.unwrap_or(3.0), "preview": true});
    app.ui.dialog = Some(Dialog::new(KIND, fields));
    Ok(Value::Null)
}

fn params(d: &Dialog) -> Value {
    if !d.bool("detect") {
        return json!({"gapDetection": false});
    }
    match d.str("stops").as_str() {
        "custom" => json!({"gapDetection": d.f64("custom", 3.0).clamp(0.01, 72.0)}),
        s => json!({"gapDetection": s}),
    }
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    form::check(ui, d, "detect", "Gap Detection");
    ui.add_enabled_ui(d.bool("detect"), |ui| {
        ui.horizontal(|ui| {
            widgets::dim_label(ui, tl!("Paint stops at:"));
            let cur = STOPS.iter().find(|s| s.0 == d.str("stops")).map_or(STOPS[0].1, |s| s.1);
            let labels: Vec<&str> = STOPS.iter().map(|s| s.1).collect();
            if let Some(i) = widgets::dropdown(ui, "gap-stops", cur, &labels, 130.0) {
                d.fields.insert("stops".into(), json!(STOPS[i].0));
            }
        });
        if d.str("stops") == "custom" {
            ui.horizontal(|ui| {
                widgets::dim_label(ui, tl!("Gap size:"));
                if let Some(v) = widgets::plain_field(ui, "gap-custom", d.f64("custom", 3.0), "pt", 1, 70.0) {
                    d.fields.insert("custom".into(), json!(v));
                }
            });
        }
        widgets::dim_label(ui, tl!("An open end this close to another path closes the area (red dashes on the canvas)."));
    });
    ui.add_space(6.0);
    if widgets::flat_button(ui, tl!("Close Gaps with Paths"), 170.0).on_hover_text(tl!("Turn the gaps found into real paths")).clicked() {
        d.fields.insert("action".into(), json!("closeGaps"));
    }
    if d.str("action") == "closeGaps" {
        d.fields.insert("action".into(), json!(""));
        // Keep the previewed size, then close what it finds, as one more step.
        let _ = form::commit_preview(app, CMD, params(d));
        if let Err(e) = app.run(CMD, json!({"closeGaps": true})) {
            app.status(e);
        }
        app.ui.dialog = None;
        return false;
    }
    let p = params(d);
    form::preview(app, ui, d, "Live Paint Gap Options", CMD, p);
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
    fn previews_the_gap_size_and_ok_keeps_it_in_one_step() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 400})).unwrap();
        let mut ids = vec![];
        for (a, b) in [((100.0, 300.0), (297.0, 300.0)), ((300.0, 297.0), (200.0, 103.0)), ((197.0, 100.0), (100.0, 297.0))] {
            let anchors = json!([{"x": a.0, "y": a.1}, {"x": b.0, "y": b.1}]);
            ids.push(
                app.run("path.create", json!({"anchors": anchors, "appearance": {"fill": null, "stroke": "#000000", "width": 1}})).unwrap()["id"]
                    .clone(),
            );
        }
        app.run("select.set", json!({"ids": ids})).unwrap();
        let g = app.run("livePaint.make", json!({})).unwrap()["id"].as_u64().unwrap();
        let undo = app.session.doc().unwrap().history.undo.len();
        app.run("ui.gapOptions", json!({})).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.kind, KIND);
        d.fields.insert("detect".into(), json!(true));
        d.fields.insert("stops".into(), json!("medium"));
        frame(&mut app);
        let faces = |app: &mut SplinxApp| app.run("livePaint.info", json!({"group": g})).unwrap()["faces"].as_array().unwrap().len();
        assert_eq!(faces(&mut app), 1, "previewed");
        crate::dialogs::confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none());
        assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + 1);
        assert_eq!(app.run(CMD, json!({"id": g})).unwrap()["size"], 6.0);
    }
}
