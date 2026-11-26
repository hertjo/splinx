//! SVG Interactivity panel (Window › Document › SVG Interactivity): the selected object's JavaScript event handlers (an event
//! picked from the SVG event attributes, its code) and its SVG `<title>`, and the JavaScript files the document links.
//! SVG export writes them; everything acts through `svg.setInteractivity` and `svg.setScripts`.

use egui::Ui;
use serde_json::{Value, json};
use splinx_doc::SVG_EVENTS;

use super::first_selected;
use crate::SplinxApp;
use crate::widgets;

/// The panel id (Window › Document › SVG Interactivity).
pub const ID: &str = "svgInteractivity";
const LABEL_W: f32 = 58.0;
/// Panel state: the event the Event menu shows (an index into [`SVG_EVENTS`]).
const EVENT: &str = "svgi-event";

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    match first_selected(app) {
        None => {
            widgets::dim_label(ui, tl!("Select an object to give it events and a title in SVG output."));
        }
        Some(n) => {
            let attrs = n.attrs.as_deref().cloned().unwrap_or_default();
            widgets::label_row(ui, tl!("Title:"), LABEL_W, |ui| {
                let width = ui.available_width().max(80.0);
                if let Some(t) = widgets::text_field(ui, ("svgi-title", n.id.0), Some(&attrs.svg_title), width, 1) {
                    run(app, json!({"title": t}));
                }
            });
            widgets::divider(ui);
            widgets::section_header(ui, tl!("Events"));
            let k = super::pstate::<usize>(ui.ctx(), EVENT).min(SVG_EVENTS.len() - 1);
            let event = SVG_EVENTS[k];
            widgets::label_row(ui, tl!("Event:"), LABEL_W, |ui| {
                if let Some(i) = widgets::dropdown(ui, "svgi-event-menu", event, &SVG_EVENTS, 130.0) {
                    super::set_pstate(ui.ctx(), EVENT, i);
                }
            });
            widgets::label_row(ui, tl!("JavaScript:"), LABEL_W, |ui| {
                let width = ui.available_width().max(80.0);
                let code = attrs.events.get(event).map(String::as_str);
                if let Some(c) = widgets::text_field(ui, ("svgi-code", n.id.0, event), code, width, 3) {
                    run(app, json!({"events": {event: c}}));
                }
            });
            // the events the object has, each with a button that removes it
            let mut remove = None;
            for (name, code) in &attrs.events {
                ui.horizontal(|ui| {
                    if widgets::icon_button(ui, "x", tl!("Remove this event"), false, 18.0).clicked() {
                        remove = Some(name.clone());
                    }
                    let first = code.lines().next().unwrap_or_default();
                    ui.label(egui::RichText::new(format!("{name}: {first}")).monospace().size(11.0));
                });
            }
            if let Some(name) = remove {
                run(app, json!({"events": {name: Value::Null}}));
            }
            if !attrs.events.is_empty() && widgets::secondary_button(ui, tl!("Clear Events")).clicked() {
                run(app, json!({"events": {}, "replace": true}));
            }
        }
    }
    widgets::divider(ui);
    widgets::section_header(ui, tl!("JavaScript Files"));
    let scripts = app.session.active().map(|d| d.doc.svg_scripts.clone()).unwrap_or_default();
    let mut list = scripts.clone();
    let mut changed = false;
    for (k, src) in scripts.iter().enumerate() {
        ui.horizontal(|ui| {
            if widgets::icon_button(ui, "x", tl!("Unlink this file"), false, 18.0).clicked() {
                list.remove(k);
                changed = true;
            }
            ui.label(egui::RichText::new(src).monospace().size(11.0));
        });
    }
    widgets::label_row(ui, tl!("Link:"), LABEL_W, |ui| {
        let width = ui.available_width().max(80.0);
        if let Some(src) = widgets::text_field(ui, "svgi-new-script", None, width, 1).filter(|s| !s.trim().is_empty()) {
            list.push(src.trim().to_string());
            changed = true;
        }
    });
    if changed && let Err(e) = app.run("svg.setScripts", json!({"scripts": list})) {
        app.status(e);
    }
}

/// `svg.setInteractivity` on the selection with `p` (errors to the status bar).
fn run(app: &mut SplinxApp, p: Value) {
    if let Err(e) = app.run("svg.setInteractivity", p) {
        app.status(e);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, Rect, vec2};
    use serde_json::json;
    use splinx_engine::Session;

    use super::*;

    fn texts(ctx: &egui::Context, app: &mut SplinxApp) -> Vec<String> {
        fn walk(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| show(app, ui));
        out.textures_delta.clear();
        let mut v = vec![];
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
        v
    }

    #[test]
    fn the_panel_lists_the_objects_events_and_the_documents_scripts() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        assert!(texts(&ctx, &mut app).iter().any(|t| t.starts_with("Select an object")));
        app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 60, "height": 40})).unwrap();
        app.run("svg.setInteractivity", json!({"events": {"onclick": "highlight(evt)"}, "title": "Sample A"})).unwrap();
        app.run("svg.setScripts", json!({"scripts": ["figure.js"]})).unwrap();
        let shown = texts(&ctx, &mut app);
        for want in ["onclick: highlight(evt)", "figure.js", "Sample A", "Clear Events"] {
            assert!(shown.iter().any(|t| t == want), "{want} not drawn: {shown:?}");
        }
        // Window › Document › SVG Interactivity opens it
        let entry = crate::menus::menu_entries(&app).into_iter().find(|e| e.label == "SVG Interactivity").unwrap();
        assert_eq!((entry.command.as_deref(), entry.params["panel"].as_str()), (Some("window.panel"), Some(ID)));
    }
}
