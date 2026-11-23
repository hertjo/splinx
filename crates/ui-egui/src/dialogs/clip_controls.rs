//! Object › Clip Controls…: the selected clip instance's controls (`anim.clip.*`), each with this instance's value
//! (a text field, a colour, a number or a checkbox), and a row that adds a control from an object inside the clip.

use serde_json::{Value, json};

use super::DialogSpec;
use crate::SplinxApp;
use crate::state::Dialog;
use crate::theme::Tokens;

/// The dialog kind of Clip Controls.
pub const KIND: &str = "clipControls";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |d| format!("{} {}", tl!("Clip Controls:"), d.str("symbol")),
    body,
    confirm: |app, _| {
        app.ui.dialog = None;
        Ok(Value::Null)
    },
    ok: None,
    min_width: 460.0,
    max_width: Some(560.0),
    ..DialogSpec::FORM
};

/// The properties a control can set, by the kind of object: (name, label).
const SHAPE_PROPS: &[(&str, &str)] = &[
    ("fill", "Fill colour"),
    ("stroke", "Stroke colour"),
    ("strokeWidth", "Stroke width"),
    ("opacity", "Opacity (%)"),
    ("x", "Position X"),
    ("y", "Position Y"),
    ("rotation", "Rotation"),
    ("scale", "Scale"),
    ("shown", "Shown (checkbox)"),
];
const TEXT_PROPS: &[(&str, &str)] =
    &[("text", "Text"), ("fill", "Fill colour"), ("opacity", "Opacity (%)"), ("x", "Position X"), ("y", "Position Y"), ("shown", "Shown (checkbox)")];

/// The selected clip instance, if any.
pub fn selected_instance(app: &SplinxApp) -> Option<u64> {
    let st = app.session.active()?;
    let id = *st.selection.objects.first()?;
    st.doc.clip_of(st.doc.node(id)?).map(|_| id.0)
}

pub fn open(app: &mut SplinxApp) {
    let Some(id) = selected_instance(app) else {
        app.status(tl!("Select an instance of a clip (Object › Make Clip makes one)"));
        return;
    };
    let symbol = app.run("anim.clip.controls", json!({"id": id})).ok().and_then(|v| v["symbol"].as_str().map(String::from)).unwrap_or_default();
    app.ui.dialog = Some(Dialog::new(KIND, json!({"id": id, "symbol": symbol, "part": 0, "prop": "", "name": ""})));
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let id = d.fields.get("id").and_then(Value::as_u64).unwrap_or(0);
    let Ok(listed) = app.run("anim.clip.controls", json!({"id": id})) else { return true };
    let controls = listed["controls"].as_array().cloned().unwrap_or_default();
    let parts = listed["parts"].as_array().cloned().unwrap_or_default();
    if controls.is_empty() {
        ui.label(egui::RichText::new(tl!("No controls yet: add one below. Every instance of the clip then sets it for itself.")).color(t.text_dim));
    }
    let set = |app: &mut SplinxApp, name: &str, v: Value| {
        let _ = app.run("anim.clip.set", json!({"ids": [id], "values": {name: v}}));
    };
    egui::Grid::new("clip-controls").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
        for c in &controls {
            let name = c["name"].as_str().unwrap_or("").to_string();
            ui.label(egui::RichText::new(&name).strong());
            let value = &c["value"];
            match c["kind"].as_str() {
                Some("text") => {
                    // while typing, the field keeps what is typed; otherwise it shows the instance's value
                    let key = format!("text:{name}");
                    let id = ui.make_persistent_id(&key);
                    let typing = ui.memory(|m| m.has_focus(id)) && d.fields.contains_key(&key);
                    let mut s = if typing { d.str(&key) } else { value.as_str().unwrap_or("").to_string() };
                    let r = ui.add_sized([220.0, 20.0], egui::TextEdit::singleline(&mut s).id(id));
                    d.fields.insert(key.clone(), json!(s));
                    if r.lost_focus() {
                        if value.as_str() != Some(s.as_str()) {
                            set(app, &name, json!(s));
                        }
                        d.fields.remove(&key);
                    }
                }
                Some("color") => {
                    let mut rgb = splinx_color::Color::from_hex(value.as_str().unwrap_or("#000000")).map_or([0, 0, 0], |c| {
                        let [r, g, b, _] = c.to_rgba8(1.0);
                        [r, g, b]
                    });
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        set(app, &name, json!(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])));
                    }
                }
                Some("checkbox") => {
                    let mut on = value.as_bool().unwrap_or(true);
                    if ui.checkbox(&mut on, "").changed() {
                        set(app, &name, json!(on));
                    }
                }
                _ => {
                    let mut x = value.as_f64().unwrap_or(0.0);
                    let r = ui.add(egui::DragValue::new(&mut x).speed(0.5));
                    if r.changed() && !r.dragged() || r.drag_stopped() {
                        set(app, &name, json!(x));
                    }
                }
            }
            ui.horizontal(|ui| {
                let reset =
                    ui.add_enabled(value != &c["default"], egui::Button::new(tl!("Default")).small()).on_hover_text(tl!("The clip's own value"));
                if reset.clicked() {
                    set(app, &name, Value::Null);
                }
                if ui.small_button(tl!("Remove")).on_hover_text(tl!("Take the control off the clip (every instance)")).clicked() {
                    let _ = app.run("anim.clip.control", json!({"ids": [id], "name": name, "remove": true}));
                }
            });
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.separator();
    ui.label(egui::RichText::new(tl!("Add a control")).strong());
    let part_names: Vec<String> = parts
        .iter()
        .map(|p| p["name"].as_str().map_or_else(|| format!("{} {}", p["kind"].as_str().unwrap_or("object"), p["id"]), String::from))
        .collect();
    let mut part = d.fields.get("part").and_then(Value::as_u64).unwrap_or(0) as usize;
    if part >= parts.len() {
        part = 0;
    }
    let props = if parts.get(part).is_some_and(|p| p["kind"] == "text") { TEXT_PROPS } else { SHAPE_PROPS };
    let mut prop = d.str("prop");
    if !props.iter().any(|(n, _)| *n == prop) {
        prop = props[0].0.to_string();
    }
    egui::Grid::new("clip-controls-add").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(tl!("Object:"));
        egui::ComboBox::from_id_salt("clip-control-part").width(240.0).selected_text(part_names.get(part).cloned().unwrap_or_default()).show_ui(
            ui,
            |ui| {
                for (k, n) in part_names.iter().enumerate() {
                    ui.selectable_value(&mut part, k, n);
                }
            },
        );
        ui.end_row();
        ui.label(tl!("Property:"));
        let shown = props.iter().find(|(n, _)| *n == prop).map_or("", |p| p.1);
        egui::ComboBox::from_id_salt("clip-control-prop").width(240.0).selected_text(shown).show_ui(ui, |ui| {
            for (n, l) in props {
                ui.selectable_value(&mut prop, n.to_string(), *l);
            }
        });
        ui.end_row();
        ui.label(tl!("Name:"));
        let mut name = d.str("name");
        ui.add(egui::TextEdit::singleline(&mut name).desired_width(240.0).hint_text(tl!("e.g. Title")));
        d.fields.insert("name".into(), json!(name));
        ui.end_row();
    });
    d.fields.insert("part".into(), json!(part));
    d.fields.insert("prop".into(), json!(prop));
    let name = d.str("name").trim().to_string();
    ui.horizontal(|ui| {
        ui.add_space(70.0);
        let add = ui.add_enabled(!name.is_empty() && !parts.is_empty(), egui::Button::new(tl!("Add Control")));
        if add.clicked()
            && let Some(target) = parts.get(part).and_then(|p| p["id"].as_u64())
        {
            match app.run("anim.clip.control", json!({"ids": [id], "name": name, "target": target, "prop": prop})) {
                Ok(_) => {
                    d.fields.insert("name".into(), json!(""));
                }
                Err(e) => app.status(e),
            }
        }
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tl!("Key a control on the Timeline: + Key › the control's name.")).color(t.text_dim));
    false
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    /// Add Control in the dialog exposes a property; the instance's value field then sets it for that instance.
    #[test]
    fn the_dialog_adds_a_control_and_sets_this_instances_value() {
        use egui_kittest::kittest::Queryable;
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let bar = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 100, "height": 30})).unwrap()["id"].as_u64().unwrap();
        app.run("object.setProps", json!({"name": "Bar"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 1, "value": 50})).unwrap();
        let inst = app.run("anim.clip.make", json!({"ids": [bar], "name": "Badge"})).unwrap()["id"].as_u64().unwrap();
        super::open(&mut app);
        let d = app.ui.dialog.as_mut().expect("open");
        d.fields.insert("name".into(), json!("Show"));
        d.fields.insert("prop".into(), json!("shown"));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Add Control").click();
        h.run_steps(3);
        let c = h.state_mut().run("anim.clip.controls", json!({"id": inst})).unwrap();
        assert_eq!(c["controls"][0]["name"], "Show", "{c}");
        assert_eq!(c["controls"][0]["kind"], "checkbox");
        h.state_mut().run("anim.clip.set", json!({"ids": [inst], "values": {"Show": false}})).unwrap();
        h.run_steps(2);
        assert!(h.query_by_label("Default").is_some(), "a changed value offers the default back");
        h.get_by_label("Default").click();
        h.run_steps(3);
        let c = h.state_mut().run("anim.clip.controls", json!({"id": inst})).unwrap();
        assert_eq!(c["controls"][0]["value"], true, "{c}");
    }
}
