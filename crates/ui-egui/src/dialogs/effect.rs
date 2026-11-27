//! Live effect dialogs (Effect menu, Appearance panel): the effect's parameters (`__effect`, headed
//! `__label`) with a live Preview that OK keeps as one undo step and Cancel rolls back. `__item`,
//! when present, is the appearance item the effect goes to (else the Appearance panel's active
//! item applies). With `__index` the dialog edits that applied effect in place
//! (`effect.setParams`) instead of adding one (`effect.apply`).
//!
//! Choosing an effect that the target already carries first asks ([`EXISTS`]) whether to edit it
//! or add another one.

use serde_json::{Map, Value, json};

use splinx_color::Color;

use super::{DialogSpec, form};
use crate::panels::c32;
use crate::state::Dialog;
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

pub(super) const SPEC: DialogSpec = DialogSpec { heading: |d| heading_label(d), body, confirm, preview: true, ..DialogSpec::FORM };

/// The effect's name (`__label`, English) in the UI language: the catalog may carry it with or
/// without its trailing ellipsis. A plug-in effect's name is shown as it is.
fn heading_label(d: &Dialog) -> String {
    let label = d.str("__label");
    if splinx_plugins::effect::plugin_id(&d.str("__effect")).is_some() {
        return label;
    }
    let dotted = format!("{label}…");
    let shown = tl!(&dotted);
    if shown != dotted { shown.trim_end_matches('…').to_string() } else { tl!(&label).to_string() }
}

/// The dialog kind asking whether to edit an effect that is already applied or add another.
/// Fields: `__effect`, `__label`, `__item?` (as given to `effect.dialog`), `__target` and
/// `__index` (the applied effect's item and position). OK edits it; `discard: true` then OK adds
/// a new one.
pub const EXISTS: &str = "effectExists";

pub(super) const EXISTS_SPEC: DialogSpec = DialogSpec {
    heading: |d| crate::i18n::fmt(tl!("{effect} is already applied"), &[("effect", &heading_label(d))]),
    body: |_, ui, _| {
        ui.label(egui::RichText::new(tl!("Edit the applied effect, or add another one?")).color(Tokens::get(ui.ctx()).text_dim));
        false
    },
    confirm: confirm_exists,
    ok: Some("Edit"),
    discard: Some("Add New"),
    max_width: Some(420.0),
    ..DialogSpec::FORM
};

/// `effect.dialog {effect, index?, item?}`: edit applied effect `index` of `item` (null: the
/// object's effects; omitted: the active item's, else the object's) prefilled with its values,
/// or add `effect`, first asking when that list already has it.
pub fn open(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let id = p.get("effect").and_then(Value::as_str).unwrap_or_default();
    let info = splinx_effects::effect_info(id).ok_or_else(|| format!("unknown effect `{id}`"))?;
    // The list the effect goes to: `item` as given, else the active item's (the object's without
    // one). A new effect keeps `item` unresolved, so `effect.apply` targets each object as usual.
    let target = p.get("item").cloned().unwrap_or_else(|| json!(app.session.appearance_item()));
    let applied = target_effects(app, &target);
    let mut fields = Map::new();
    fields.insert("__effect".into(), json!(id));
    fields.insert("__label".into(), json!(info.label.trim_end_matches('…')));
    if let Some(item) = p.get("item") {
        fields.insert("__item".into(), item.clone());
    }
    match p.get("index").and_then(Value::as_u64) {
        Some(k) => {
            let e = applied.get(k as usize).ok_or_else(|| format!("no effect at index {k}"))?;
            if e.id != id {
                return Err(format!("effect {k} is `{}`, not `{id}`", e.id));
            }
            fields.insert("__item".into(), target);
            fields.insert("__index".into(), json!(k));
            fields.extend(params_of(e));
        }
        None => {
            if let Some(k) = applied.iter().rposition(|e| e.id == id) {
                fields.insert("__target".into(), target);
                fields.insert("__index".into(), json!(k));
                app.ui.dialog = Some(Dialog { kind: EXISTS.into(), fields });
                return Ok(json!({ "pending": EXISTS }));
            }
            fields.extend(info.defaults.as_object().cloned().unwrap_or_default());
        }
    }
    fields.insert("preview".into(), json!(true));
    app.ui.dialog = Some(Dialog { kind: "effect".into(), fields });
    Ok(Value::Null)
}

/// The effects of the first selected object that `item` (an index or null) addresses.
fn target_effects(app: &SplinxApp, item: &Value) -> Vec<splinx_doc::Effect> {
    let Some(st) = app.session.active() else { return vec![] };
    let node = st.selection.objects.first().and_then(|id| st.doc.node(*id));
    node.and_then(|n| n.appearance.effects_at(item.as_u64().map(|i| i as usize))).cloned().unwrap_or_default()
}

/// An applied effect's values over its defaults.
fn params_of(e: &splinx_doc::Effect) -> Map<String, Value> {
    match splinx_effects::merged_params(&e.id, &e.params) {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// OK in [`EXISTS`]: the dialog editing the applied effect, or (`discard`) a fresh one.
fn confirm_exists(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let mut fields = d.fields.clone();
    fields.remove("discard");
    let target = fields.remove("__target").unwrap_or(Value::Null);
    if d.bool("discard") {
        fields.remove("__index");
        let defaults = splinx_effects::default_params(&d.str("__effect"));
        fields.extend(defaults.and_then(|v| v.as_object().cloned()).unwrap_or_default());
    } else {
        let k = fields.get("__index").and_then(Value::as_u64).unwrap_or(0) as usize;
        fields.extend(target_effects(app, &target).get(k).map(params_of).unwrap_or_default());
        fields.insert("__item".into(), target);
    }
    fields.insert("preview".into(), json!(true));
    app.ui.dialog = Some(Dialog { kind: "effect".into(), fields });
    Ok(Value::Null)
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let (id, relative) = (d.str("__effect"), d.bool("relative"));
    if id == splinx_effects::DOMAIN_COLOR || id == splinx_effects::CONFORMAL_MAP {
        math_parameter_fields(d);
    }
    let flow_dim = match id.as_str() {
        splinx_effects::FIELD | splinx_effects::FLOW => Some(2),
        splinx_effects::FLOW3D => Some(3),
        splinx_effects::SEPARATION_PLOT => Some(0),
        _ => None,
    };
    let mut preset_changed = false;
    if let Some(dim) = flow_dim {
        if dim != 0 {
            preset_changed = flow_presets(ui, d, dim);
        }
        field_parameter_fields(d, dim);
    }
    // Plug-in effects get fields from their parameter schema; colour adjustments their sliders.
    let changed = match splinx_plugins::effect::installed(&id) {
        Some(plugin) => form::schema_fields(ui, d, &plugin.manifest().params),
        None if splinx_effects::is_adjustment(&id) => adjust_fields(ui, d),
        None if id == splinx_effects::SVG_FILTER => svg_filter_fields(app, ui, d),
        None if id == splinx_effects::LINEAR_MAP => linear_map_fields(ui, d, app.session.general_unit()),
        None if id == splinx_effects::CONSTRUCTION => construction_fields(ui, d, app.session.general_unit()),
        None => form::param_fields(ui, d, &|k| splinx_effects::is_length(&id, k, relative), app.session.general_unit()),
    } || preset_changed;
    ui.add_space(6.0);
    let mut pv = d.bool("preview");
    let pv_changed = crate::widgets::check(ui, tl!("Preview"), pv, true);
    if pv_changed {
        pv = !pv;
    }
    d.fields.insert("preview".into(), json!(pv));
    if pv && (changed || pv_changed || !app.session.in_interaction()) {
        let label = d.str("__label");
        let _ = app.session.begin_interaction(&label);
        let (cmd, p) = command(d);
        let _ = app.session.preview(cmd, &p);
    } else if !pv && pv_changed {
        let _ = app.session.cancel_interaction();
    }
    false
}

/// Matrices one click away in the Linear Map dialog: (label, [[a, b], [c, d]]).
pub(crate) const LINEAR_PRESETS: [(&str, [f64; 4]); 6] = [
    ("Identity", [1.0, 0.0, 0.0, 1.0]),
    ("Shear", [1.0, 1.0, 0.0, 1.0]),
    ("Quarter Turn", [0.0, -1.0, 1.0, 0.0]),
    ("Stretch", [2.0, 0.0, 0.0, 0.5]),
    ("Reflect", [-1.0, 0.0, 0.0, 1.0]),
    ("Symmetric", [2.0, 1.0, 1.0, 2.0]),
];

/// Linear Map: the matrix as a 2 × 2 grid of entries (`a b` over `c d`), a row of presets, its determinant, then the
/// other settings. Returns whether anything changed.
fn linear_map_fields(ui: &mut egui::Ui, d: &mut Dialog, unit: splinx_doc::Unit) -> bool {
    let mut changed = false;
    ui.label(tl!("Matrix"));
    egui::Grid::new("fx-matrix").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        for row in [["a", "b"], ["c", "d"]] {
            for k in row {
                let mut x = d.fields.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                if ui.add(egui::DragValue::new(&mut x).speed(0.02).max_decimals(3)).changed() {
                    d.fields.insert(k.into(), json!(x));
                    changed = true;
                }
            }
            ui.end_row();
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (name, m) in LINEAR_PRESETS {
            if ui.small_button(tl!(name)).clicked() {
                for (k, v) in ["a", "b", "c", "d"].iter().zip(m) {
                    d.fields.insert((*k).into(), json!(v));
                }
                d.fields.remove("matrices");
                changed = true;
            }
        }
    });
    let det = {
        let g = |k: &str| d.fields.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        g("a") * g("d") - g("b") * g("c")
    };
    ui.label(format!("det = {}", splinx_effects::fmt_num(det)));
    ui.add_space(4.0);
    // the rest through the generic form (a sequence of matrices is kept as it is)
    let held: Vec<(String, Value)> =
        ["a", "b", "c", "d", "matrices"].iter().filter_map(|k| d.fields.remove(*k).map(|v| ((*k).to_string(), v))).collect();
    changed |= form::param_fields(ui, d, &|_| false, unit);
    for (k, v) in held {
        d.fields.insert(k, v);
    }
    changed
}

/// Construction: the free numbers of the construction as drag fields (a free point's x and y, a point on an object's
/// t, a rotation's angle, a translation's t), the other objects with what they are built from and their values now,
/// then the window. With Preview on, dragging a field moves the figure at once. Returns whether anything changed.
fn construction_fields(ui: &mut egui::Ui, d: &mut Dialog, unit: splinx_doc::Unit) -> bool {
    let mut changed = false;
    let objects = d.fields.get("objects").and_then(Value::as_object).cloned().unwrap_or_default();
    let built = splinx_effects::construction_of(&json!({"objects": objects}));
    let values = match &built {
        Ok(c) => splinx_effects::values_json(c, &c.eval()),
        Err(e) => {
            ui.colored_label(egui::Color32::from_rgb(0xe0, 0x60, 0x60), e);
            serde_json::Map::new()
        }
    };
    ui.label(tl!("Free points"));
    let mut edited = objects.clone();
    egui::Grid::new("fx-construction-free").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
        for (name, def) in &objects {
            let keys: &[&str] = match def.get("kind").and_then(Value::as_str) {
                Some("point") => &["x", "y"],
                Some("on" | "translate") => &["t"],
                Some("rotate") => &["angle"],
                _ => continue,
            };
            ui.label(name);
            for k in keys {
                let mut x = def.get(*k).and_then(Value::as_f64).unwrap_or(0.0);
                let speed = if *k == "angle" { 0.5 } else { 0.01 };
                let r = ui.add(egui::DragValue::new(&mut x).speed(speed).max_decimals(3).prefix(format!("{k} ")));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("construction {name} {k}")));
                if r.changed()
                    && let Some(o) = edited.get_mut(name).and_then(Value::as_object_mut)
                {
                    o.insert((*k).into(), json!(x));
                    changed = true;
                }
            }
            if keys.len() == 1 {
                ui.label("");
            }
            ui.end_row();
        }
    });
    if changed {
        d.fields.insert("objects".into(), Value::Object(edited));
    }
    // what the rest is built from, with its value now
    let others: Vec<(String, String)> = objects
        .iter()
        .filter(|(_, def)| !matches!(def.get("kind").and_then(Value::as_str), Some("point" | "on" | "rotate" | "translate")))
        .map(|(name, def)| {
            let kind = def.get("kind").and_then(Value::as_str).unwrap_or("?");
            let of: Vec<&str> = def.get("of").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let v = match values.get(name) {
                Some(Value::Null) | None => tl!("undefined").to_string(),
                Some(Value::Number(n)) => splinx_effects::fmt_num(n.as_f64().unwrap_or(0.0)),
                Some(o) if o.get("degrees").is_some() => format!("{}°", splinx_effects::fmt_num(o["degrees"].as_f64().unwrap_or(0.0))),
                Some(_) => String::new(),
            };
            (name.clone(), format!("{kind}({}) {v}", of.join(", ")))
        })
        .collect();
    if !others.is_empty() {
        egui::CollapsingHeader::new(tl!("Built from them")).default_open(false).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                for (name, text) in &others {
                    ui.label(format!("{name} = {text}"));
                }
            });
        });
    }
    ui.add_space(4.0);
    // the window through the generic form (the objects are kept as they are)
    let held = d.fields.remove("objects");
    changed |= form::param_fields(ui, d, &|_| false, unit);
    if let Some(v) = held {
        d.fields.insert("objects".into(), v);
    }
    changed
}

/// A maths effect's dialog gets a field for each parameter its f uses (`a` and its imaginary part `aIm`), so
/// dragging one recolours or reshapes the preview at once.
fn math_parameter_fields(d: &mut Dialog) {
    let Some(prog) = d.fields.get("f").and_then(Value::as_str).and_then(|f| splinx_math::Program::compile(f).ok()) else { return };
    for k in prog.params() {
        if k == "t" {
            continue;
        }
        for key in [k.clone(), format!("{k}Im")] {
            d.fields.entry(key).or_insert(json!(0.0));
        }
    }
}

/// A flow effect's dialog gets a field for each parameter its vector field uses (`damping`, `rho` …), so dragging one
/// redraws the preview at once. `dim` 2 or 3, or 0 for either (in space first).
fn field_parameter_fields(d: &mut Dialog, dim: usize) {
    let Some(src) = d.fields.get("f").and_then(Value::as_str) else { return };
    let field = match dim {
        0 => splinx_math::field::Field::compile(src, 3).or_else(|_| splinx_math::field::Field::compile(src, 2)),
        n => splinx_math::field::Field::compile(src, n),
    };
    let Ok(field) = field else { return };
    for k in field.param_names() {
        let usual = splinx_math::field::PRESETS.iter().find_map(|p| p.param(k));
        d.fields.entry(k.clone()).or_insert(json!(usual.unwrap_or(0.0)));
    }
}

/// The named systems one click away in a flow dialog: each sets the field, its usual parameters and (in the plane)
/// its window. Returns whether one was chosen.
fn flow_presets(ui: &mut egui::Ui, d: &mut Dialog, dim: usize) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for p in splinx_math::field::PRESETS.iter().filter(|p| p.dim == dim) {
            if ui.small_button(tl!(preset_label(p.name))).clicked() {
                d.fields.insert("f".into(), json!(p.f));
                for (k, v) in p.params {
                    d.fields.insert((*k).into(), json!(v));
                }
                if dim == 2 {
                    let w = p.window;
                    d.fields.insert("cx".into(), json!((w[0] + w[2]) / 2.0));
                    d.fields.insert("cy".into(), json!((w[1] + w[3]) / 2.0));
                    d.fields.insert("span".into(), json!(w[2] - w[0]));
                } else {
                    d.fields.insert("start".into(), json!(p.start));
                    d.fields.insert("dt".into(), json!(p.dt));
                }
                changed = true;
            }
        }
    });
    changed
}

/// A preset's name in the dialog.
pub(crate) fn preset_label(name: &str) -> &'static str {
    match name {
        "pendulum" => "Pendulum",
        "dipole" => "Dipole",
        "vortex" => "Vortex",
        "saddle" => "Saddle",
        "vanDerPol" => "Van der Pol",
        "duffing" => "Duffing",
        "predatorPrey" => "Predator–Prey",
        "lorenz" => "Lorenz",
        "rossler" => "Rössler",
        _ => "System",
    }
}

/// Apply SVG Filter (Effect › SVG Filters): the filter (the defaults, then the document's), its
/// code, which may be edited (the effect then carries the edited code), and the scale. Returns
/// whether the values differ from those last previewed.
fn svg_filter_fields(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    const LABEL_W: f32 = 84.0;
    const CODE_W: f32 = 460.0;
    let doc = app.session.active().map(|st| &*st.doc);
    let listed = match doc {
        Some(doc) => splinx_engine::cmd::svgfilter::listed(doc),
        None => vec![],
    };
    if d.fields.get("xml").and_then(Value::as_str).is_none() {
        let code = splinx_engine::cmd::svgfilter::code_of(doc, &d.str("name")).unwrap_or_default();
        d.fields.insert("xml".into(), json!(code));
    }
    let names: Vec<&str> = listed.iter().map(|(f, _, _)| f.name.as_str()).collect();
    let name = d.str("name");
    widgets::label_row(ui, tl!("Filter"), LABEL_W, |ui| {
        if let Some(i) = widgets::dropdown(ui, "svg-filter", &name, &names, 220.0)
            && let Some((f, _, _)) = listed.get(i)
        {
            d.fields.insert("name".into(), json!(f.name));
            d.fields.insert("xml".into(), json!(f.xml));
        }
    });
    widgets::label_row(ui, tl!("Scale"), LABEL_W, |ui| {
        let mut k = d.f64("scale", 1.0);
        if ui.add(egui::DragValue::new(&mut k).speed(0.01).range(0.01..=100.0).max_decimals(3)).changed() {
            d.fields.insert("scale".into(), json!(k));
        }
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tl!("Code")).color(Tokens::get(ui.ctx()).text_dim));
    let t = Tokens::get(ui.ctx());
    let mut code = d.str("xml");
    let edited = egui::Frame::NONE
        .fill(t.input)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut code).code_editor().frame(egui::Frame::NONE).desired_width(CODE_W).desired_rows(6))
            })
        })
        .inner
        .inner;
    if edited.has_focus() {
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    if edited.changed() {
        d.fields.insert("xml".into(), json!(code));
    }
    if let Err(e) = splinx_effects::svg_filter::check(&code) {
        ui.label(egui::RichText::new(e).color(t.error));
        return false;
    }
    let params = form::params(d);
    let changed = d.fields.get(form::PREVIEWED) != Some(&params);
    d.fields.insert(form::PREVIEWED.into(), params);
    changed
}

/// A slider of a colour adjustment dialog: (effect, field, label, range, rail colour at 0..1).
type Slider = (&'static str, &'static str, &'static str, (f64, f64), fn(f32) -> egui::Color32);

fn rgb(r: f32, g: f32, b: f32) -> egui::Color32 {
    c32(&Color::rgb(r, g, b))
}

fn grey_rail(x: f32) -> egui::Color32 {
    rgb(x, x, x)
}

fn hue_rail(x: f32) -> egui::Color32 {
    c32(&Color::from_hsb(((x - 0.5) * 360.0).rem_euclid(360.0), 0.8, 0.9))
}

fn saturation_rail(x: f32) -> egui::Color32 {
    c32(&Color::from_hsb(0.0, x, 0.9))
}

fn temperature_rail(x: f32) -> egui::Color32 {
    rgb(0.35 + 0.65 * x, 0.55 + 0.05 * x, 1.0 - 0.8 * x)
}

fn tint_rail(x: f32) -> egui::Color32 {
    rgb(0.3 + 0.6 * x, 0.85 - 0.55 * x, 0.3 + 0.6 * x)
}

const SLIDERS: [Slider; 12] = [
    ("adjust.brightnessContrast", "brightness", "Brightness", (-100.0, 100.0), grey_rail),
    ("adjust.brightnessContrast", "contrast", "Contrast", (-100.0, 100.0), grey_rail),
    ("adjust.hueSaturation", "hue", "Hue", (-180.0, 180.0), hue_rail),
    ("adjust.hueSaturation", "saturation", "Saturation", (-100.0, 100.0), saturation_rail),
    ("adjust.hueSaturation", "lightness", "Lightness", (-100.0, 100.0), grey_rail),
    ("adjust.levels", "inputBlack", "Input Black", (0.0, 255.0), grey_rail),
    ("adjust.levels", "inputWhite", "Input White", (0.0, 255.0), grey_rail),
    ("adjust.levels", "outputBlack", "Output Black", (0.0, 255.0), grey_rail),
    ("adjust.levels", "outputWhite", "Output White", (0.0, 255.0), grey_rail),
    ("adjust.shiftToColor", "amount", "Amount", (0.0, 100.0), grey_rail),
    ("adjust.temperatureTint", "temperature", "Temperature", (-100.0, 100.0), temperature_rail),
    ("adjust.temperatureTint", "tint", "Tint", (-100.0, 100.0), tint_rail),
];

/// The colour adjustment dialogs (Effect → Color Adjustments): a slider per amount, then the
/// channel as a menu and the other values (Curves' points, Levels' gamma, the target colour) in
/// the same label column, and the options. Returns whether the values differ from those last
/// previewed.
fn adjust_fields(ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    const LABEL_W: f32 = 84.0;
    let id = d.str("__effect");
    for (_, key, label, (min, max), rail) in SLIDERS.iter().filter(|s| s.0 == id) {
        form::slider_w(ui, d, (key, label, LABEL_W), *min..=*max, "", rail);
    }
    if d.fields.contains_key("channel") {
        form::choice(
            ui,
            d,
            "channel",
            tl!("Channel"),
            (LABEL_W, 120.0),
            &[("rgb", "RGB"), ("red", tl!("Red")), ("green", tl!("Green")), ("blue", tl!("Blue"))],
        );
    }
    if d.fields.contains_key("points") {
        ui.horizontal(|ui| {
            ui.add_space(LABEL_W + ui.spacing().item_spacing.x);
            curve_graph(ui, d);
        });
    }
    for (key, label, width) in [("points", tl!("Points"), 220.0), ("color", tl!("Color"), 120.0)] {
        if d.fields.contains_key(key) {
            widgets::label_row(ui, label, LABEL_W, |ui| {
                form::text(ui, d, key, width);
            });
        }
    }
    if d.fields.contains_key("gamma") {
        widgets::label_row(ui, tl!("Gamma"), LABEL_W, |ui| {
            let mut g = d.f64("gamma", 1.0);
            if ui.add(egui::DragValue::new(&mut g).speed(0.01).range(0.1..=10.0).max_decimals(2)).changed() {
                d.fields.insert("gamma".into(), json!(g));
            }
        });
    }
    for (key, label) in [("colorize", tl!("Colorize")), ("preserveLightness", tl!("Preserve Lightness"))] {
        if d.fields.contains_key(key) {
            form::check(ui, d, key, label);
        }
    }
    let params = form::params(d);
    let changed = d.fields.get(form::PREVIEWED) != Some(&params);
    d.fields.insert(form::PREVIEWED.into(), params);
    changed
}

/// Curves' graph of its `points` (input across, output up, 0..255): drag a point to move it
/// between its neighbours, press on the graph away from the points to add one there, drag one
/// off the graph to remove it (two always stay).
fn curve_graph(ui: &mut egui::Ui, d: &mut Dialog) {
    const SIZE: f32 = 200.0;
    /// How near (screen points) a press must be to take a point.
    const GRAB: f32 = 8.0;
    let t = Tokens::get(ui.ctx());
    let mut pts = splinx_effects::curve_points(d.fields.get("points"));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(SIZE, SIZE), egui::Sense::click_and_drag());
    let screen = |(x, y): (f32, f32)| egui::pos2(rect.left() + x * SIZE, rect.bottom() - y * SIZE);
    let unit = |p: egui::Pos2| (((p.x - rect.left()) / SIZE).clamp(0.0, 1.0), ((rect.bottom() - p.y) / SIZE).clamp(0.0, 1.0));
    let held = ui.id().with("curve-point");
    let mut grabbed: Option<usize> = ui.data(|m| m.get_temp(held)).flatten();
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos()
        && resp.drag_started()
    {
        let near =
            pts.iter().enumerate().map(|(i, q)| (i, screen(*q).distance(p))).filter(|(_, dist)| *dist <= GRAB).min_by(|a, b| a.1.total_cmp(&b.1));
        grabbed = match near {
            Some((i, _)) => Some(i),
            None => {
                let q = unit(p);
                let i = pts.partition_point(|a| a.0 < q.0);
                pts.insert(i, q);
                changed = true;
                Some(i)
            }
        };
    }
    if let (Some(i), Some(p)) = (grabbed, resp.interact_pointer_pos())
        && resp.dragged()
    {
        if !rect.expand(24.0).contains(p) && pts.len() > 2 {
            pts.remove(i.min(pts.len() - 1));
            grabbed = None;
        } else {
            let step = 1.0 / 255.0;
            let lo = if i == 0 { 0.0 } else { pts.get(i - 1).map_or(0.0, |a| a.0 + step) };
            let hi = pts.get(i + 1).map_or(1.0, |a| a.0 - step);
            let (x, y) = unit(p);
            if let Some(q) = pts.get_mut(i) {
                *q = (x.clamp(lo, hi.max(lo)), y);
            }
        }
        changed = true;
    }
    if resp.drag_stopped() {
        grabbed = None;
    }
    ui.data_mut(|m| m.insert_temp(held, grabbed));
    // The graph: quarter grid, the identity line, the curve and its points.
    let painter = ui.painter_at(rect.expand(4.0));
    painter.rect_filled(rect, 2.0, t.input);
    let faint = egui::Stroke::new(1.0, t.input_border);
    for k in 1..4 {
        let f = k as f32 / 4.0;
        painter.line_segment([screen((f, 0.0)), screen((f, 1.0))], faint);
        painter.line_segment([screen((0.0, f)), screen((1.0, f))], faint);
    }
    painter.line_segment([screen((0.0, 0.0)), screen((1.0, 1.0))], faint);
    let curve: Vec<egui::Pos2> = (0..=64).map(|k| k as f32 / 64.0).map(|x| screen((x, splinx_effects::curve_at(&pts, x)))).collect();
    painter.add(egui::Shape::line(curve, egui::Stroke::new(1.5, t.text)));
    for (i, q) in pts.iter().enumerate() {
        let fill = if Some(i) == grabbed { t.accent } else { t.panel };
        painter.circle(screen(*q), 4.0, fill, egui::Stroke::new(1.5, t.text));
    }
    painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    if changed {
        let text: Vec<String> = pts.iter().map(|(x, y)| format!("{},{}", (x * 255.0).round(), (y * 255.0).round())).collect();
        d.fields.insert("points".into(), json!(text.join(" ")));
    }
}

/// What OK runs: `effect.setParams` on the edited effect (`__index`), else `effect.apply` of the
/// dialog's effect with its values on the target item.
fn command(d: &Dialog) -> (&'static str, Value) {
    let params = form::params(d);
    let item = d.fields.get("__item").cloned();
    if let Some(index) = d.fields.get("__index") {
        return ("effect.setParams", json!({"index": index, "item": item.unwrap_or(Value::Null), "params": params}));
    }
    let mut p = json!({"effect": d.str("__effect"), "params": params});
    if let Some(item) = item {
        p["item"] = item;
    }
    ("effect.apply", p)
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    let (cmd, p) = command(d);
    let r = if app.session.in_interaction() {
        // Live preview already applied: keep it (the interaction commits as one undo step).
        let _ = app.session.preview(cmd, &p);
        app.session.commit_interaction().map(|_| Value::Null).map_err(|e| e.to_string())
    } else {
        app.run(cmd, p.clone())
    };
    // Last Effect repeats applied effects, not edits.
    if cmd == "effect.apply" {
        app.last_effect = Some((d.str("__effect"), p["params"].clone()));
    }
    app.ui.dialog = None;
    r
}
