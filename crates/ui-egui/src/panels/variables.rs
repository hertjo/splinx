//! Variables panel (Window › Document › Variables): data-driven graphics. The data set row picks, steps through, captures and
//! deletes data sets; the list shows each variable with its kind and the object it is bound to; the buttons make the
//! selection dynamic, bind, unbind and delete; Import…, Export… and Batch Export… read and write data sets and write
//! one file per data set. Everything acts through the `variables.*` commands.

use egui::Ui;
use serde_json::{Value, json};
use splinx_doc::variables::{VariableKind, Variables};

use super::{pstate, set_pstate};
use crate::SplinxApp;
use crate::widgets;

/// The panel id (Window › Document › Variables).
pub const ID: &str = "variables";
/// Panel state: the selected row of the variable list.
const ROW: &str = "vars-row";

fn vars(app: &SplinxApp) -> Variables {
    app.session.active().and_then(|d| d.doc.variables.as_deref().cloned()).unwrap_or_default()
}

/// Run a command, its error to the status bar.
fn run(app: &mut SplinxApp, id: &str, p: Value) {
    if let Err(e) = app.run(id, p) {
        app.status(e);
    }
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        widgets::dim_label(ui, tl!("Open a document to give it variables."));
        return;
    }
    let v = vars(app);
    // the data set: pick one to apply it, step with the arrows, capture what the art shows
    ui.horizontal(|ui| {
        let names: Vec<&str> = v.data_sets.iter().map(|d| d.name.as_str()).collect();
        let shown = v.current.and_then(|i| names.get(i)).copied().unwrap_or(if names.is_empty() { "No Data Sets" } else { "—" });
        let enabled = !names.is_empty();
        let pick = ui.add_enabled_ui(enabled, |ui| widgets::dropdown(ui, "vars-set", shown, &names, 120.0)).inner;
        if let Some(i) = pick {
            run(app, "variables.apply", json!({"set": i}));
        }
        let n = names.len();
        let step = |d: isize| v.current.map_or(0, |c| (c as isize + d).rem_euclid(n.max(1) as isize) as usize);
        if widgets::icon_button_enabled(ui, "chevron-left", tl!("Previous Data Set"), false, enabled, 22.0).clicked() {
            run(app, "variables.apply", json!({"set": step(-1)}));
        }
        if widgets::icon_button_enabled(ui, "chevron-right", tl!("Next Data Set"), false, enabled, 22.0).clicked() {
            run(app, "variables.apply", json!({"set": step(1)}));
        }
        if widgets::icon_button_enabled(ui, "file-plus", tl!("Capture Data Set"), false, !v.variables.is_empty(), 22.0).clicked() {
            run(app, "variables.capture", json!({}));
        }
        if widgets::icon_button_enabled(ui, "trash-2", tl!("Delete Data Set"), false, v.current.is_some(), 22.0).clicked()
            && let Some(c) = v.current
        {
            run(app, "variables.removeDataSet", json!({"set": c}));
        }
    });
    widgets::divider(ui);
    // the variables: name, kind, bound object
    let d = app.session.active().map(|d| d.doc.clone());
    let row = pstate::<usize>(ui.ctx(), ROW);
    if v.variables.is_empty() {
        widgets::dim_label(ui, tl!("No variables. Select an object and make it dynamic below."));
    }
    for (k, x) in v.variables.iter().enumerate() {
        let object =
            x.object.and_then(|o| d.as_ref()?.node(splinx_doc::NodeId(o))).map(|n| n.name.clone().unwrap_or_else(|| format!("<{}>", n.kind_label())));
        let text = format!("{}   {}   {}", x.name, tl!(x.kind.label()), object.as_deref().unwrap_or(tl!("(unbound)")));
        if ui.selectable_label(row == k, text).clicked() {
            set_pstate(ui.ctx(), ROW, k);
        }
    }
    widgets::divider(ui);
    let selected = app.session.active().and_then(|d| d.selection.objects.first().copied());
    let current = v.variables.get(row.min(v.variables.len().saturating_sub(1))).filter(|_| !v.variables.is_empty()).cloned();
    ui.horizontal_wrapped(|ui| {
        for kind in VariableKind::ALL {
            let label = match kind {
                VariableKind::Text => "Make Text Dynamic",
                VariableKind::Visibility => "Make Visibility Dynamic",
                VariableKind::Image => "Make Linked File Dynamic",
                VariableKind::Graph => "Make Graph Dynamic",
            };
            if ui.add_enabled_ui(selected.is_some(), |ui| widgets::secondary_button(ui, tl!(label))).inner.clicked() {
                run(app, "variables.add", json!({"kind": kind.id()}));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let has = current.is_some();
        if ui.add_enabled_ui(has && selected.is_some(), |ui| widgets::secondary_button(ui, tl!("Bind to Selection"))).inner.clicked()
            && let Some(x) = &current
        {
            run(app, "variables.bind", json!({"name": x.name}));
        }
        if ui.add_enabled_ui(has, |ui| widgets::secondary_button(ui, tl!("Unbind"))).inner.clicked()
            && let Some(x) = &current
        {
            run(app, "variables.bind", json!({"name": x.name, "id": null}));
        }
        if ui.add_enabled_ui(has, |ui| widgets::secondary_button(ui, tl!("Delete Variable"))).inner.clicked()
            && let Some(x) = &current
        {
            run(app, "variables.remove", json!({"name": x.name}));
        }
    });
    widgets::divider(ui);
    ui.horizontal_wrapped(|ui| {
        if widgets::secondary_button(ui, tl!("Import…")).clicked() {
            run(app, "ui.variablesImport", json!({}));
        }
        if ui.add_enabled_ui(!v.is_empty(), |ui| widgets::secondary_button(ui, tl!("Export…"))).inner.clicked() {
            run(app, "ui.variablesExport", json!({}));
        }
        if ui.add_enabled_ui(!v.data_sets.is_empty(), |ui| widgets::secondary_button(ui, tl!("Batch Export…"))).inner.clicked() {
            run(app, "ui.variablesBatch", json!({}));
        }
    });
}

/// The panel's app commands: the file and folder dialogs of Import…, Export… and Batch Export…; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let pick_open = |app: &mut SplinxApp| {
        let pick = crate::FilePick { filters: vec![("Data Sets", &["csv", "tsv", "txt", "xml"])], ..Default::default() };
        app.services.pick_open.as_mut().and_then(|f| f(&pick))
    };
    Some(match id {
        "ui.variablesImport" => {
            let path = match p.get("path").and_then(Value::as_str) {
                Some(path) => path.to_string(),
                None => match pick_open(app) {
                    Some(path) => path,
                    None => return Some(Ok(Value::Null)),
                },
            };
            app.run("variables.import", json!({"path": path})).and_then(|r| {
                app.run("window.panel", json!({"panel": ID}))?;
                Ok(r)
            })
        }
        "ui.variablesExport" => {
            let path = match p.get("path").and_then(Value::as_str) {
                Some(path) => path.to_string(),
                None => {
                    let pick =
                        crate::FilePick { name: "data-sets.xml".into(), filters: vec![("XML", &["xml"]), ("CSV", &["csv"])], ..Default::default() };
                    match app.services.pick_save.as_mut().and_then(|f| f(&pick)) {
                        Some(path) => path,
                        None => return Some(Ok(Value::Null)),
                    }
                }
            };
            app.run("variables.export", json!({"path": path}))
        }
        "ui.variablesBatch" => {
            let folder = match p.get("folder").and_then(Value::as_str) {
                Some(f) => f.to_string(),
                None => match app.services.pick_folder.as_mut().and_then(|f| f()) {
                    Some(f) => f,
                    None => return Some(Ok(Value::Null)),
                },
            };
            let format = p.get("format").and_then(Value::as_str).unwrap_or("pdf");
            let r = app.run("variables.batch", json!({"folder": folder, "format": format}));
            if let Ok(r) = &r {
                let n = r["files"].as_array().map_or(0, Vec::len);
                app.status(format!("{n} {} {folder}", if n == 1 { "file written to" } else { "files written to" }));
            }
            r
        }
        _ => return None,
    })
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
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| show(app, ui));
        out.textures_delta.clear();
        let mut v = vec![];
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
        v
    }

    #[test]
    fn the_panel_lists_variables_and_data_sets_and_imports_through_its_command() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        app.run("text.create", json!({"x": 20, "y": 40, "text": "Placeholder"})).unwrap();
        app.run("variables.add", json!({"name": "title"})).unwrap();
        let dir = splinx_testkit::temp_dir("vars-panel");
        let file = dir.join("sets.csv");
        std::fs::write(&file, "dataset,title\nAlpha,First\nBeta,Second\n").unwrap();
        app.run("ui.variablesImport", json!({"path": file.to_string_lossy()})).unwrap();
        app.run("variables.apply", json!({"set": "Beta"})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let shown = texts(&ctx, &mut app);
        assert!(shown.iter().any(|t| t.starts_with("title") && t.contains("Text")), "{shown:?}");
        assert!(shown.iter().any(|t| t == "Beta"), "the current data set: {shown:?}");
        // Window › Document › Variables opens it
        let entry = crate::menus::menu_entries(&app).into_iter().find(|e| e.label == "Variables").unwrap();
        assert_eq!(entry.params["panel"].as_str(), Some(ID));
        // Batch Export… with a folder: one file per data set
        let out = dir.join("out");
        let r = app.run("ui.variablesBatch", json!({"folder": out.to_string_lossy(), "format": "txt"})).unwrap();
        assert_eq!(r["files"].as_array().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
