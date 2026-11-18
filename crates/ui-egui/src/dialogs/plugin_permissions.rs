//! Install Plug-in: the permission prompt. Before a plug-in is installed it lists what the
//! plug-in asks to do, one checkbox per permission. Nothing is granted unless it is ticked
//! (deny by default); the permissions the plug-in's kind can't work without are ticked and fixed.
//! Install runs `plugin.install {grant}` with the ticked ones; Cancel installs nothing.
//!
//! Fields: `__source` (`path` or `dataBase64`), `__value` (the path or the module in base64),
//! `__name` (where it came from), `__label` (the plug-in's name), `__asks` (plugin.inspect's
//! `asks`), and a bool `grant.<permission>` per permission.

use serde_json::{Map, Value, json};

use super::DialogSpec;
use crate::state::Dialog;
use crate::{SplinxApp, widgets};

/// The dialog kind of the permission prompt.
pub const KIND: &str = "pluginPermissions";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |d| format!("{} {}", tl!("Install"), d.str("__label")),
    body,
    confirm,
    preview: false,
    min_width: 380.0,
    max_width: Some(460.0),
    ..DialogSpec::FORM
};

/// Opens the prompt for the module at `path` (or given as base64 `data`, named `name`).
pub fn open(app: &mut SplinxApp, path: Option<&str>, data: Option<(&str, String)>) -> Result<Value, String> {
    let (source, value, name) = match (path, data) {
        (Some(p), _) => ("path", p.to_string(), p.to_string()),
        (None, Some((n, b64))) => ("dataBase64", b64, n.to_string()),
        (None, None) => return Err("no plug-in to install".into()),
    };
    let info = app.run("plugin.inspect", json!({ source: value }))?;
    let mut fields = Map::new();
    fields.insert("__source".into(), json!(source));
    fields.insert("__value".into(), json!(value));
    fields.insert("__name".into(), json!(name));
    fields.insert("__label".into(), info["name"].clone());
    fields.insert("__description".into(), info["description"].clone());
    fields.insert("__installed".into(), info["installed"].clone());
    for a in info["asks"].as_array().into_iter().flatten() {
        let key = format!("grant.{}", a["permission"].as_str().unwrap_or_default());
        fields.insert(key, json!(a["required"].as_bool().unwrap_or(false)));
    }
    fields.insert("__asks".into(), info["asks"].clone());
    app.ui.dialog = Some(Dialog { kind: KIND.into(), fields });
    Ok(Value::Null)
}

/// The ticked permissions.
fn grant(d: &Dialog) -> Vec<String> {
    d.fields
        .iter()
        .filter_map(|(k, v)| k.strip_prefix("grant.").filter(|_| v.as_bool() == Some(true)).map(str::to_string))
        .collect()
}

fn body(_: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let desc = d.str("__description");
    if !desc.is_empty() {
        widgets::dim_label(ui, desc.as_str());
        ui.add_space(6.0);
    }
    let asks: Vec<Value> = d.fields.get("__asks").and_then(Value::as_array).cloned().unwrap_or_default();
    if asks.is_empty() {
        widgets::dim_label(ui, tl!("It asks for no permissions."));
    } else {
        ui.label(tl!("It asks to:"));
        ui.add_space(4.0);
        egui::Grid::new("plugin-permissions").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            for a in &asks {
                let name = a["permission"].as_str().unwrap_or_default();
                let key = format!("grant.{name}");
                let required = a["required"].as_bool().unwrap_or(false);
                let mut on = d.fields.get(&key).and_then(Value::as_bool).unwrap_or(false);
                let label = a["description"].as_str().unwrap_or(name);
                if ui.add_enabled(!required, egui::Checkbox::new(&mut on, label)).changed() {
                    d.fields.insert(key, json!(on));
                }
                let tag = if required { format!("{name} (needed)") } else { name.to_string() };
                widgets::dim_label(ui, &tag);
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        if widgets::flat_button(ui, tl!("Allow All"), 100.0).clicked() {
            for a in &asks {
                d.fields.insert(format!("grant.{}", a["permission"].as_str().unwrap_or_default()), json!(true));
            }
        }
    }
    ui.add_space(4.0);
    widgets::dim_label(ui, tl!("Only what you tick is allowed. You can change it later with plugin.grant."));
    if d.fields.get("__installed").and_then(Value::as_bool) == Some(true) {
        widgets::dim_label(ui, tl!("A plug-in with this id is installed: Install replaces it."));
    }
    false
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let mut p = json!({ "grant": grant(d) });
    p[d.str("__source")] = json!(d.str("__value"));
    if d.str("__source") == "dataBase64" {
        p["name"] = json!(d.str("__name"));
    }
    let r = app.run("plugin.install", p)?;
    app.ui.dialog = None;
    app.status(format!("Installed plug-in {}", r["name"].as_str().unwrap_or_default()));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_engine::Session;

    fn module(id: &str, perms: &str) -> String {
        let m = format!(r#"{{"id":"{id}","name":"Tidy","version":"1","kind":"filter","api":2,"permissions":[{perms}]}}"#);
        let wasm = wat::parse_str(splinx_plugins::wat::module(&m, splinx_plugins::wat::ECHO, "", 1)).unwrap();
        splinx_format::base64_encode(&wasm)
    }

    #[test]
    fn nothing_is_granted_that_was_not_ticked() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        open(&mut app, None, Some(("tidy.wasm", module("ui.test.prompt", r#""doc.read","doc.write","settings""#)))).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.kind, KIND);
        assert_eq!(grant(d), Vec::<String>::new(), "deny by default");
        assert!(splinx_plugins::registry::get("ui.test.prompt").is_none(), "nothing installed before Install");
        d.fields.insert("grant.doc.read".into(), json!(true));
        crate::dialogs::confirm(&mut app).unwrap();
        let p = splinx_plugins::registry::get("ui.test.prompt").unwrap();
        assert_eq!(p.granted(), [splinx_plugins::Permission::DocRead]);
        splinx_plugins::registry::remove("ui.test.prompt");
    }
}
