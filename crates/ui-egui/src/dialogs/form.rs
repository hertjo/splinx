//! Field widgets shared by the dialogs: labelled text fields, checkboxes, the generic field grid
//! and the typed parameter editor of the command and effect dialogs.

use serde_json::{Value, json};
use splinx_doc::Unit;

use crate::state::Dialog;
use crate::theme::Tokens;

/// Width of a dialog's value fields ([`text`] and [`length`], frame included).
const FIELD_W: f32 = 132.0;

/// A labelled text field bound to `d.fields[key]` (one grid row).
pub(super) fn field(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str) {
    field_w(ui, d, key, label, FIELD_W - 12.0);
}

/// [`field`] `width` points wide.
pub(super) fn field_w(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, width: f32) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!(label)).color(t.text_dim));
    text(ui, d, key, width);
    ui.end_row();
}

/// A labelled [`length`] field (one grid row).
pub(super) fn length_field(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, unit: Unit) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!(label)).color(t.text_dim));
    length(ui, d, key, unit, FIELD_W);
    ui.end_row();
}

/// A distance field `width` wide bound to `d.fields[key]`: shown and typed in `unit` (a typed unit,
/// "5 mm", wins), kept in points (a string with a unit, "12 pt", also reads). Returns true when it
/// changed.
pub(super) fn length(ui: &mut egui::Ui, d: &mut Dialog, key: &str, unit: Unit, width: f32) -> bool {
    let value = d.fields.contains_key(key).then(|| d.f64(key, 0.0));
    let Some(v) = crate::widgets::num_field(ui, ("dlg-len", key), value, unit, width) else { return false };
    d.fields.insert(key.into(), json!(v));
    true
}

/// The fields of the form dialogs ([`grid`]) that are distances, by dialog kind.
fn lengths(kind: &str) -> &'static [&'static str] {
    match kind {
        "move" => &["dx", "dy"],
        "rectangle" | "ellipse" | "artboardOptions" => &["width", "height"],
        "roundedRectangle" => &["width", "height", "radius"],
        "polygon" => &["radius"],
        "star" => &["radius1", "radius2"],
        "lineSegment" => &["length"],
        "offsetPath" => &["offset"],
        "simplify" => &["tolerance"],
        "splitIntoGrid" => &["gutter"],
        _ => &[],
    }
}

/// A text field `width` wide bound to `d.fields[key]`. Returns true when it changed.
pub(super) fn text(ui: &mut egui::Ui, d: &mut Dialog, key: &str, width: f32) -> bool {
    text_edit(ui, d, key, width).changed()
}

/// [`text`] returning the field's response (focus, Enter).
pub(super) fn text_edit(ui: &mut egui::Ui, d: &mut Dialog, key: &str, width: f32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let mut s = d.str(key);
    let id = ui.id().with(("dlg-text", key));
    crate::widgets::take_dialog_focus(ui, id, &s);
    let r = egui::Frame::NONE
        .fill(t.input)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut s).id(id).frame(egui::Frame::NONE).desired_width(width)));
    if r.inner.changed() {
        d.fields.insert(key.into(), Value::String(s));
    }
    r.inner
}

/// A text box `rows` lines tall and `width` wide bound to `d.fields[key]`. Enter adds a line (it
/// doesn't press OK while the box has focus).
pub(super) fn text_area(ui: &mut egui::Ui, d: &mut Dialog, key: &str, width: f32, rows: usize) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let mut s = d.str(key);
    let r = egui::Frame::NONE
        .fill(t.input)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut s).frame(egui::Frame::NONE).desired_width(width).desired_rows(rows)));
    if r.inner.changed() {
        d.fields.insert(key.into(), Value::String(s));
    }
    if r.inner.has_focus() {
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    r.inner
}

/// A checkbox bound to `d.fields[key]`.
pub(super) fn check(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str) {
    let mut b = d.bool(key);
    if crate::widgets::check(ui, tl!(label), b, true) {
        b = !b;
        d.fields.insert(key.into(), Value::Bool(b));
    }
}

/// A dropdown row bound to the string `d.fields[key]`: `label` in a column `widths.0` wide, the
/// dropdown `widths.1` wide; `options` are (value, label).
pub(super) fn choice(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, widths: (f32, f32), options: &[(&str, &str)]) {
    let cur = d.str(key);
    let shown = options.iter().find(|(v, _)| v.eq_ignore_ascii_case(&cur)).map_or(cur.as_str(), |(_, l)| l);
    let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
    crate::widgets::label_row(ui, label, widths.0, |ui| {
        if let Some((value, _)) = crate::widgets::dropdown(ui, key, shown, &labels, widths.1).and_then(|i| options.get(i)) {
            d.fields.insert(key.into(), json!(value));
        }
    });
}

/// The documentation of what dialog `d` edits: its command's (`__command`, or the command whose menu item opens a
/// dialog of its kind) or its effect's (`__effect`).
fn spec_doc(d: &Dialog) -> Option<&'static str> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    let specs = splinx_engine::cmd::command_specs();
    let cmd = d.fields.get("__command").and_then(Value::as_str);
    if let Some(c) = cmd {
        return specs.iter().find(|s| s.id == c).map(|s| s.params);
    }
    if let Some(e) = d.fields.get("__effect").and_then(Value::as_str) {
        return splinx_effects::effect_info(e).map(|i| i.params);
    }
    // a menu dialog's kind → the command it was opened for
    static BY_KIND: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let by_kind = BY_KIND.get_or_init(|| {
        let mut m = HashMap::new();
        for s in specs {
            if let Some((kind, _)) = crate::menus::menu_dialog(s.id) {
                m.entry(kind).or_insert(s.params);
            }
        }
        m
    });
    by_kind.get(d.kind.as_str()).copied()
}

/// The choices a spec's documentation lists for `key` (`key: "a"|"b"|"c"`, or `key?: …`), when it lists two or more.
pub(super) fn spec_choices(doc: &str, key: &str) -> Option<Vec<String>> {
    let bytes = doc.as_bytes();
    let mut from = 0;
    while let Some(i) = doc[from..].find(key).map(|i| i + from) {
        from = i + key.len();
        // the key itself, not the end of a longer name
        if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            continue;
        }
        let mut rest = doc[from..].trim_start_matches('?');
        let Some(r) = rest.strip_prefix(':') else { continue };
        rest = r.trim_start();
        let mut out = vec![];
        // unquoted: `flat|center|edge`
        if !rest.starts_with('"') {
            let word = |r: &str| r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(r.len());
            let mut r = rest;
            loop {
                let n = word(r);
                if n == 0 {
                    break;
                }
                out.push(r[..n].to_string());
                match r[n..].strip_prefix('|') {
                    Some(next) => r = next,
                    None => break,
                }
            }
            if out.len() >= 2 {
                return Some(out);
            }
            continue;
        }
        while let Some(r) = rest.strip_prefix('"') {
            let Some(end) = r.find('"') else { break };
            out.push(r[..end].to_string());
            rest = &r[end + 1..];
            match rest.strip_prefix('|') {
                Some(r) => rest = r.trim_start(),
                None => break,
            }
        }
        if out.len() >= 2 {
            return Some(out);
        }
    }
    None
}

/// String parameters edited as several lines (Graph Data's CSV), whatever their text.
fn multiline(k: &str) -> bool {
    k == "csv"
}

/// Keys whose numbers are counts: edited as whole numbers.
fn counts(k: &str) -> bool {
    matches!(k, "rows" | "columns" | "cols" | "count" | "steps" | "sides" | "points" | "copies" | "levels" | "segments" | "colors" | "number")
}

/// A choice from `options` for the string field `k` (its label `Choice`), shown humanized.
fn choice_field(ui: &mut egui::Ui, d: &mut Dialog, k: &str, options: &[String]) -> bool {
    let cur = d.str(k);
    let labels: Vec<String> = options.iter().map(|o| humanize_value(o)).collect();
    let shown = options.iter().position(|o| o.eq_ignore_ascii_case(&cur)).map_or(cur.clone(), |i| labels[i].clone());
    let names: Vec<&str> = labels.iter().map(String::as_str).collect();
    match crate::widgets::dropdown(ui, k, &shown, &names, 160.0).and_then(|i| options.get(i)) {
        Some(v) => {
            d.fields.insert(k.into(), json!(v));
            true
        }
        None => false,
    }
}

/// A choice's value as words (`minusFront` → "Minus Front", `both` → "Both").
fn humanize_value(v: &str) -> String {
    humanize(v).trim_end_matches(':').to_string()
}

/// The generic dialog body: a field per non-boolean value (positions and indices hidden), the
/// distances in `unit`.
pub(super) fn grid(ui: &mut egui::Ui, d: &mut Dialog, unit: Unit) {
    let lengths = lengths(&d.kind);
    let doc = spec_doc(d);
    let keys: Vec<(String, Value)> = d.fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    egui::Grid::new("dlg").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
        for (k, v) in &keys {
            if k == "x" || k == "y" || k == "origin" || k == "index" || k.starts_with("__") || v.is_boolean() {
                continue;
            }
            let options = v.as_str().and_then(|_| doc.and_then(|doc| spec_choices(doc, k)));
            if let Some(options) = options {
                ui.label(humanized(k));
                choice_field(ui, d, k, &options);
                ui.end_row();
            } else if lengths.contains(&k.as_str()) {
                length_field(ui, d, k, &humanized(k), unit);
            } else {
                // a count typed as a whole number ("4", not "4.0"), still a field to type over
                if let Some(n) = v.as_f64().filter(|n| n.fract() == 0.0 && counts(k) && !v.is_i64()) {
                    d.fields.insert(k.clone(), json!(n as i64));
                }
                field(ui, d, k, &humanized(k));
            }
        }
    });
}

/// Command/effect parameters from the dialog fields (drop UI-only keys).
pub(super) fn params(d: &Dialog) -> Value {
    Value::Object(d.fields.iter().filter(|(k, _)| !k.starts_with("__") && k.as_str() != "preview").map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Generic editor for command/effect parameters: numbers, booleans, strings and colours; the
/// parameters `is_length` names are distances shown and typed in `unit`. Returns true when a
/// value changed.
pub(super) fn param_fields(ui: &mut egui::Ui, d: &mut Dialog, is_length: &dyn Fn(&str) -> bool, unit: Unit) -> bool {
    let t = Tokens::get(ui.ctx());
    let mut changed = false;
    let doc = spec_doc(d);
    egui::Grid::new("fxgrid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        let keys: Vec<(String, Value)> =
            d.fields.iter().filter(|(k, _)| !k.starts_with("__") && k.as_str() != "preview").map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, v) in keys {
            ui.label(egui::RichText::new(humanized(&k)).color(t.text));
            if let Some(cur) = crate::widgets::blend_param(&k, &v) {
                if let Some(m) = crate::widgets::blend_param_dropdown(ui, ("fx-blend", &k), cur) {
                    d.fields.insert(k, m);
                    changed = true;
                }
                ui.end_row();
                continue;
            }
            if is_length(&k) {
                changed |= length(ui, d, &k, unit, 140.0);
                ui.end_row();
                continue;
            }
            if let Some(options) = v.as_str().and_then(|_| spec_choices(doc.unwrap_or(""), &k)) {
                changed |= choice_field(ui, d, &k, &options);
                ui.end_row();
                continue;
            }
            match v {
                Value::Number(n) if n.as_f64().is_some_and(|x| x.fract() == 0.0) && counts(&k) => {
                    let mut x = n.as_f64().unwrap_or(0.0) as i64;
                    if ui.add(egui::DragValue::new(&mut x).speed(0.2)).changed() {
                        d.fields.insert(k, json!(x));
                        changed = true;
                    }
                }
                Value::Number(n) => {
                    let mut x = n.as_f64().unwrap_or(0.0);
                    let speed = if x.abs() > 20.0 { 1.0 } else { 0.1 };
                    if ui.add(egui::DragValue::new(&mut x).speed(speed).max_decimals(2)).changed() {
                        d.fields.insert(k, json!(x));
                        changed = true;
                    }
                }
                Value::Bool(mut b) => {
                    if crate::widgets::check(ui, "", b, true) {
                        b = !b;
                        d.fields.insert(k, json!(b));
                        changed = true;
                    }
                }
                Value::String(mut s) if multiline(&k) || s.contains('\n') => {
                    // Multi-line values (Graph Data CSV) get a text area of a fixed size (it stays a
                    // box when the text loses its line breaks). Enter adds a line; ⌘/Ctrl+Enter
                    // presses OK.
                    let r = ui.add_sized(
                        [260.0, 8.0 * ui.text_style_height(&egui::TextStyle::Monospace) + 8.0],
                        egui::TextEdit::multiline(&mut s).desired_rows(8).font(egui::TextStyle::Monospace),
                    );
                    if r.changed() {
                        d.fields.insert(k, json!(s));
                        changed = true;
                    }
                    if r.has_focus() {
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    }
                }
                Value::String(mut s) => {
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(140.0)).changed() {
                        d.fields.insert(k, json!(s));
                        changed = true;
                    }
                }
                other => {
                    ui.label(egui::RichText::new(other.to_string()).color(t.text_dim).size(11.0));
                }
            }
            ui.end_row();
        }
    });
    changed
}

/// Editor for a plug-in's parameters from its schema (plug-in filter and effect dialogs): numbers
/// within their range, whole numbers, checkboxes and dropdowns, in declaration order. Returns
/// true when a value changed. The labels (from the parameter keys) and choices are the plug-in's
/// text, shown as they are.
pub(super) fn schema_fields(ui: &mut egui::Ui, d: &mut Dialog, specs: &[(String, splinx_plugins::ParamSpec)]) -> bool {
    use splinx_plugins::ParamSpec;
    let t = Tokens::get(ui.ctx());
    let mut changed = false;
    egui::Grid::new("plugin-grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        for (k, spec) in specs {
            ui.label(egui::RichText::new(humanize(k)).color(t.text));
            let cur = d.fields.get(k).cloned().unwrap_or_else(|| spec.default_value());
            let new = match spec {
                ParamSpec::Number { min, max, .. } => {
                    let mut x = cur.as_f64().unwrap_or(*min).clamp(*min, *max);
                    let speed = ((max - min) / 200.0).clamp(0.01, 10.0);
                    ui.add(egui::DragValue::new(&mut x).range(*min..=*max).speed(speed).max_decimals(2)).changed().then(|| json!(x))
                }
                ParamSpec::Int { min, max, .. } => {
                    let mut x = cur.as_i64().unwrap_or(*min).clamp(*min, *max);
                    ui.add(egui::DragValue::new(&mut x).range(*min..=*max).speed(0.2)).changed().then(|| json!(x))
                }
                ParamSpec::Bool { .. } => {
                    let b = cur.as_bool().unwrap_or(false);
                    crate::widgets::check(ui, "", b, true).then(|| json!(!b))
                }
                ParamSpec::Choice { options, .. } => {
                    let labels: Vec<&str> = options.iter().map(String::as_str).collect();
                    crate::widgets::dropdown_names(ui, ("plugin-choice", k), cur.as_str().unwrap_or_default(), &labels, 140.0)
                        .and_then(|i| options.get(i))
                        .map(|o| json!(o))
                }
            };
            if let Some(v) = new {
                d.fields.insert(k.clone(), v);
                changed = true;
            }
            ui.end_row();
        }
    });
    changed
}

/// A field label from its camelCase key (`miterLimit` → "Miter Limit:").
pub(super) fn humanize(k: &str) -> String {
    let mut s = String::new();
    for (i, c) in k.chars().enumerate() {
        if i == 0 {
            s.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            s.push(' ');
            s.push(c);
        } else {
            s.push(c);
        }
    }
    match s.as_str() {
        "Dx" => "Horizontal".into(),
        "Dy" => "Vertical".into(),
        "Sx" => "Horizontal %".into(),
        "Sy" => "Vertical %".into(),
        "Cols" => "Columns:".into(),
        "By Column" => "Arrange by Column:".into(),
        "Radius1" => "Radius 1".into(),
        "Radius2" => "Radius 2".into(),
        "Include Cmy Blacks" => "Include Blacks with CMY:".into(),
        _ => format!("{s}:"),
    }
}

/// [`humanize`] translated where it is painted: the ":" stays outside the translated text.
fn humanized(k: &str) -> String {
    let h = humanize(k);
    match h.strip_suffix(':') {
        Some(base) => format!("{}:", tl!(base)),
        None => tl!(&h).to_string(),
    }
}

/// Widths of [`slider`]'s label column and rail.
pub(super) const SLIDER_LABEL: f32 = 64.0;
pub(super) const SLIDER_WIDTH: f32 = 180.0;

/// A labelled slider with a value field for the number `d.fields[key]` in `range` (whole numbers,
/// `suffix` after the value); `track(t)` colours the rail at 0..1.
pub(super) fn slider(
    ui: &mut egui::Ui,
    d: &mut Dialog,
    key: &str,
    label: &str,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
    track: &dyn Fn(f32) -> egui::Color32,
) {
    slider_w(ui, d, (key, label, SLIDER_LABEL), range, suffix, track);
}

/// [`slider`] with its label column `label_w` wide: (`key`, `label`, `label_w`).
pub(super) fn slider_w(
    ui: &mut egui::Ui,
    d: &mut Dialog,
    (key, label, label_w): (&str, &str, f32),
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
    track: &dyn Fn(f32) -> egui::Color32,
) {
    let t = Tokens::get(ui.ctx());
    let (min, max) = (*range.start(), *range.end());
    let v = d.f64(key, 0.0).clamp(min, max);
    let mut new = None;
    ui.horizontal(|ui| {
        ui.add_sized([label_w, 22.0], egui::Label::new(egui::RichText::new(tl!(label)).color(t.text)));
        if let (Some(x), _) = crate::widgets::color_slider(ui, ("dlg-slider", key), ((v - min) / (max - min)) as f32, SLIDER_WIDTH, track) {
            new = Some((min + x as f64 * (max - min)).round());
        }
        if let Some(x) = crate::widgets::plain_field(ui, ("dlg-field", key), v, suffix, 0, 52.0) {
            new = Some(x.round().clamp(min, max));
        }
    });
    if let Some(n) = new.filter(|n| *n != v) {
        d.fields.insert(key.into(), json!(n));
    }
}

/// The field where [`preview`] keeps the parameters it last previewed.
pub(super) const PREVIEWED: &str = "__previewed";

/// The Preview checkbox of a dialog that previews `cmd` on the canvas: while it is on, `params` run
/// again on the interaction's snapshot whenever they differ from the last preview (whether a widget
/// or `ui.dialog.set` changed them); turning it off rolls back.
pub(super) fn preview(app: &mut crate::SplinxApp, ui: &mut egui::Ui, d: &mut Dialog, label: &str, cmd: &str, params: Value) {
    const LAST: &str = PREVIEWED;
    ui.add_space(8.0);
    let mut on = d.bool("preview");
    if crate::widgets::check(ui, tl!("Preview"), on, true) {
        on = !on;
        d.fields.insert("preview".into(), json!(on));
    }
    if !on {
        if d.fields.remove(LAST).is_some() {
            let _ = app.session.cancel_interaction();
        }
        return;
    }
    if d.fields.get(LAST) != Some(&params) || !app.session.in_interaction() {
        let _ = app.session.begin_interaction(label);
        if let Err(e) = app.session.preview(cmd, &params) {
            app.status(e.to_string());
        }
        d.fields.insert(LAST.into(), params);
    }
}

/// OK of a dialog using [`preview`]: keep the previewed `cmd` as one undo step (or run it when no
/// preview runs) and close. On an error the dialog stays open.
pub(super) fn commit_preview(app: &mut crate::SplinxApp, cmd: &str, params: Value) -> Result<Value, String> {
    let r = if app.session.in_interaction() {
        match app.session.preview(cmd, &params) {
            Ok(_) => app.session.commit_interaction().map(|_| Value::Null).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    } else {
        app.run(cmd, params)
    };
    if r.is_ok() {
        app.ui.dialog = None;
    }
    r
}

/// The `[top, bottom, left, right]` bleed in `d.fields["bleed"]` (points).
pub(super) fn bleed_values(d: &Dialog) -> [f64; 4] {
    let mut out = [0.0; 4];
    if let Some(a) = d.fields.get("bleed").and_then(Value::as_array) {
        for (o, v) in out.iter_mut().zip(a) {
            *o = v.as_f64().unwrap_or(0.0);
        }
    }
    out
}

/// Bleed fields (Document Setup, New Document): Top, Bottom, Left and Right shown in `unit`, each
/// `width` wide with a caption above, and a link toggle (`bleedLinked`, on by default) that keeps
/// them equal. Values are clamped to 0–72 pt.
pub(super) fn bleed(ui: &mut egui::Ui, d: &mut Dialog, unit: splinx_doc::Unit, width: f32) {
    let t = Tokens::get(ui.ctx());
    let mut b = bleed_values(d);
    let linked = d.fields.get("bleedLinked").and_then(Value::as_bool).unwrap_or(true);
    let mut changed = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, side) in ["Top", "Bottom", "Left", "Right"].into_iter().enumerate() {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tl!(side)).size(11.0).color(t.text_dim));
                if let Some(v) = crate::widgets::num_field(ui, ("bleed", i), Some(b[i]), unit, width) {
                    changed = Some((i, v.clamp(0.0, splinx_doc::setup::MAX_BLEED)));
                }
            });
        }
        ui.vertical(|ui| {
            ui.add_space(15.0);
            let tip = if linked { tl!("Make the bleed values differ") } else { tl!("Make all bleed settings the same") };
            if crate::widgets::icon_button(ui, if linked { "link" } else { "link-2-off" }, tip, linked, 24.0).clicked() {
                d.fields.insert("bleedLinked".into(), json!(!linked));
                if !linked {
                    // Linking makes every side the top's.
                    changed = Some((0, b[0]));
                }
            }
        });
    });
    if let Some((i, v)) = changed {
        // Linked (also just now): every side takes the value.
        if d.fields.get("bleedLinked").and_then(Value::as_bool).unwrap_or(true) {
            b = [v; 4];
        } else {
            b[i] = v;
        }
        d.fields.insert("bleed".into(), json!(b));
    }
}

/// A small grey caption above a field (New Document's details column).
pub(super) fn caption(ui: &mut egui::Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!(text)).size(11.0).color(t.text_dim));
}

#[cfg(test)]
mod choice_tests {
    use super::spec_choices;

    #[test]
    fn choices_come_from_the_spec_documentation() {
        let doc = r#"{axis: "horizontal"|"vertical"|"both", scope?: "selection"|"document", maxis: "a"|"b", name: "x"}"#;
        assert_eq!(spec_choices(doc, "axis"), Some(vec!["horizontal".into(), "vertical".into(), "both".into()]));
        assert_eq!(spec_choices(doc, "scope"), Some(vec!["selection".into(), "document".into()]));
        // one value is not a choice, and a key inside a longer one doesn't count
        assert_eq!(spec_choices(doc, "name"), None);
        assert_eq!(spec_choices(r#"{maxis: "a"|"b"}"#, "axis"), None);
        // unquoted, and a plain value isn't a choice
        assert_eq!(
            spec_choices("{appearance?: flat|center|edge, rows?: n (4)}", "appearance"),
            Some(vec!["flat".into(), "center".into(), "edge".into()])
        );
        assert_eq!(spec_choices("{appearance?: flat|center|edge, rows?: n (4)}", "rows"), None);
    }

    /// The maths effects' dialogs offer their palettes, modulus styles and homotopies as choices.
    #[test]
    fn maths_effects_offer_their_choices() {
        let doc = |id: &str| splinx_effects::effect_info(id).unwrap().params;
        let d = doc(splinx_effects::DOMAIN_COLOR);
        assert_eq!(spec_choices(d, "palette"), Some(vec!["splinx".into(), "perceptual".into(), "classic".into()]));
        assert_eq!(spec_choices(d, "modulus"), Some(vec!["lines".into(), "shade".into(), "none".into()]));
        let m = doc(splinx_effects::CONFORMAL_MAP);
        assert_eq!(spec_choices(m, "homotopy"), Some(vec!["linear".into(), "power".into(), "custom".into()]));
    }

    /// The flow effects' dialogs offer their seeding, blending, modes and parts as choices.
    #[test]
    fn flow_effects_offer_their_choices() {
        let doc = |id: &str| splinx_effects::effect_info(id).unwrap().params;
        let f = doc(splinx_effects::FLOW);
        assert_eq!(spec_choices(f, "seeds"), Some(vec!["region".into(), "grid".into(), "ball".into(), "points".into()]));
        assert_eq!(spec_choices(f, "blend"), Some(vec!["normal".into(), "add".into()]));
        assert_eq!(spec_choices(doc(splinx_effects::FLOW3D), "mode"), Some(vec!["trajectory".into(), "cloud".into()]));
        assert_eq!(spec_choices(doc(splinx_effects::FLOW3D), "up"), Some(vec!["z".into(), "y".into()]));
        assert_eq!(spec_choices(doc(splinx_effects::SEPARATION_PLOT), "show"), Some(vec!["distance".into(), "slope".into()]));
        let parts = spec_choices(doc(splinx_effects::FIELD_PART), "part").unwrap();
        assert!(parts.contains(&"streamlines".to_string()) && parts.contains(&"separatrices".to_string()) && parts.len() == 11);
    }

    #[test]
    fn the_engine_documents_the_choices_the_dialogs_offer() {
        let specs = splinx_engine::cmd::command_specs();
        let doc = |id: &str| specs.iter().find(|s| s.id == id).map(|s| s.params).unwrap_or_default();
        assert!(spec_choices(doc("object.reflect"), "axis").is_some_and(|o| o.len() >= 2), "{}", doc("object.reflect"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn labels_spell_words_out() {
        // Create Gradient Mesh's `cols`
        assert_eq!(super::humanize("cols"), "Columns:");
        assert_eq!(super::humanize("miterLimit"), "Miter Limit:");
    }
}
