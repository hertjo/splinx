//! Preferences › Agent Style: the house style agents work with (`style.json` in Splinx's support
//! folder): named palette colours, backgrounds, fonts, what to avoid and rules. The dialog edits
//! it in fields of its own (`__style*`, never sent to `prefs.set`); OK writes the file when it
//! changed. The agent workspace's `CLAUDE.md` is written from it when a session starts, and
//! scripts read it with `sx.style_profile()`.

use serde_json::{Map, Value, json};

use crate::state::Dialog;
use crate::theme::Tokens;
use crate::widgets;

/// The category's name in the dialog's list.
pub const CATEGORY: &str = "Agent Style";

const PALETTE: &str = "__stylePalette";
const BACKGROUNDS: &str = "__styleBackgrounds";
const FONTS: &str = "__styleFonts";
const AVOID: &str = "__styleAvoid";
const RULES: &str = "__styleRules";
const ORIGINAL: &str = "__styleOriginal";

fn pairs(v: Option<&Value>) -> Value {
    let rows: Vec<Value> =
        v.and_then(Value::as_object).map(|o| o.iter().map(|(k, v)| json!([k, v.as_str().unwrap_or("")])).collect()).unwrap_or_default();
    Value::Array(rows)
}

fn lines(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// Put `style` into the dialog's fields.
pub fn load_into(fields: &mut Map<String, Value>, style: &Value) {
    fields.insert(PALETTE.into(), pairs(style.get("palette")));
    fields.insert(BACKGROUNDS.into(), pairs(style.get("backgrounds")));
    let fonts: Vec<String> = style
        .get("fonts")
        .and_then(Value::as_object)
        .map(|o| o.iter().map(|(k, v)| format!("{k}: {}", v.as_str().unwrap_or(""))).collect())
        .unwrap_or_default();
    fields.insert(FONTS.into(), json!(fonts.join("\n")));
    fields.insert(AVOID.into(), json!(lines(style.get("avoid"))));
    fields.insert(RULES.into(), json!(lines(style.get("rules"))));
    fields.insert(ORIGINAL.into(), style.clone());
}

/// The house style the dialog's fields hold (keys it doesn't edit are kept from the file).
pub fn style_from(fields: &Map<String, Value>) -> Value {
    let mut out = fields.get(ORIGINAL).and_then(Value::as_object).cloned().unwrap_or_default();
    let colours = |key: &str| -> Value {
        let mut m = Map::new();
        for row in fields.get(key).and_then(Value::as_array).into_iter().flatten() {
            let name = row.get(0).and_then(Value::as_str).unwrap_or("").trim();
            let hex = row.get(1).and_then(Value::as_str).unwrap_or("").trim();
            if !name.is_empty() && !hex.is_empty() {
                m.insert(name.to_string(), json!(hex.to_uppercase()));
            }
        }
        Value::Object(m)
    };
    let text = |key: &str| fields.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let list = |key: &str| -> Value { text(key).lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| json!(l)).collect() };
    let mut fonts = Map::new();
    for line in text(FONTS).lines() {
        if let Some((k, v)) = line.split_once(':')
            && !k.trim().is_empty()
        {
            fonts.insert(k.trim().to_string(), json!(v.trim()));
        }
    }
    out.insert("palette".into(), colours(PALETTE));
    out.insert("backgrounds".into(), colours(BACKGROUNDS));
    out.insert("fonts".into(), Value::Object(fonts));
    out.insert("avoid".into(), list(AVOID));
    out.insert("rules".into(), list(RULES));
    Value::Object(out)
}

/// Open: the house style from its file (the default when there is none yet).
pub fn open(fields: &mut Map<String, Value>) {
    let style = super::workspace::style_path().map(|p| splinx_engine::agent_workspace::load_style(&p)).unwrap_or(Value::Null);
    load_into(fields, &style);
}

/// OK: write the house style when it changed; whether it was written.
pub fn confirm(fields: &Map<String, Value>) -> Result<bool, String> {
    if !fields.contains_key(ORIGINAL) {
        return Ok(false);
    }
    let style = style_from(fields);
    if fields.get(ORIGINAL) == Some(&style) {
        return Ok(false);
    }
    let path = super::workspace::style_path().ok_or("no folder for the house style")?;
    let text = serde_json::to_string_pretty(&style).map_err(|e| e.to_string())? + "\n";
    splinx_engine::cmd::fileio::write_atomic(&path, text.as_bytes()).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    Ok(true)
}

fn colour_rows(ui: &mut egui::Ui, d: &mut Dialog, key: &str, add_label: &str) {
    let mut rows: Vec<(String, String)> = d
        .fields
        .get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|r| (r[0].as_str().unwrap_or("").to_string(), r[1].as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    let mut changed = false;
    let mut remove = None;
    for (i, (name, hex)) in rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            changed |= ui.add(egui::TextEdit::singleline(name).desired_width(130.0).id_salt((key, i, "name"))).changed();
            let c = splinx_color::Color::from_hex(hex).map(|c| c.to_rgba8(1.0)).unwrap_or([0, 0, 0, 255]);
            let mut rgb = [c[0], c[1], c[2]];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                changed = true;
            }
            changed |= ui.add(egui::TextEdit::singleline(hex).desired_width(80.0).id_salt((key, i, "hex"))).changed();
            if ui.small_button("×").on_hover_text(tl!("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
        changed = true;
    }
    if widgets::secondary_button(ui, tl!(add_label)).clicked() {
        rows.push((format!("colour{}", rows.len() + 1), "#808080".into()));
        changed = true;
    }
    if changed {
        d.fields.insert(key.into(), json!(rows.iter().map(|(n, h)| json!([n, h])).collect::<Vec<_>>()));
    }
}

fn text_box(ui: &mut egui::Ui, d: &mut Dialog, key: &str, rows: usize) {
    let mut s = d.fields.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    if ui.add(egui::TextEdit::multiline(&mut s).desired_rows(rows).desired_width(500.0).id_salt(key)).changed() {
        d.fields.insert(key.into(), json!(s));
    }
}

/// The category's fields.
pub fn show(ui: &mut egui::Ui, d: &mut Dialog) {
    let t = Tokens::get(ui.ctx());
    let heading = |ui: &mut egui::Ui, s: &str| {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tl!(s)).font(crate::theme::semibold(12.5)).color(t.text_strong));
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(tl!(
                "The house style agents work with: written into the agent workspace's instructions when a session starts; scripts read it with sx.style_profile()."
            ))
            .color(t.text_dim)
            .size(11.0),
        )
        .wrap(),
    );
    heading(ui, "Palette");
    colour_rows(ui, d, PALETTE, "Add Colour");
    heading(ui, "Backgrounds");
    colour_rows(ui, d, BACKGROUNDS, "Add Background");
    heading(ui, "Fonts (one per line, role: font)");
    text_box(ui, d, FONTS, 2);
    heading(ui, "Avoid (one per line)");
    text_box(ui, d, AVOID, 2);
    heading(ui, "Rules (one per line)");
    text_box(ui, d, RULES, 3);
    ui.add_space(6.0);
    if widgets::secondary_button(ui, tl!("Default House Style")).clicked() {
        let original = d.fields.get(ORIGINAL).cloned();
        let default: Value = serde_json::from_str(splinx_engine::agent_workspace::DEFAULT_STYLE).unwrap_or(Value::Null);
        load_into(&mut d.fields, &default);
        // Still compared with the file as it is, so OK writes the default.
        if let Some(o) = original {
            d.fields.insert(ORIGINAL.into(), o);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_round_trip_and_keep_other_keys() {
        let mut style: Value = serde_json::from_str(splinx_engine::agent_workspace::DEFAULT_STYLE).unwrap();
        style["extra"] = json!({"keep": 1});
        let mut f = Map::new();
        load_into(&mut f, &style);
        assert_eq!(style_from(&f), style, "unchanged fields give the same style back");
        f.insert(PALETTE.into(), json!([["ink", "#abcdef"], ["", "#000000"]]));
        f.insert(RULES.into(), json!("one\n\n two "));
        f.insert(FONTS.into(), json!("labels: Inter\nnot a font line"));
        let s = style_from(&f);
        assert_eq!(s["palette"], json!({"ink": "#ABCDEF"}));
        assert_eq!(s["rules"], json!(["one", "two"]));
        assert_eq!(s["fonts"], json!({"labels": "Inter"}));
        assert_eq!(s["extra"], json!({"keep": 1}));
    }

    #[test]
    fn ok_writes_the_style_only_when_it_changed() {
        let mut f = Map::new();
        open(&mut f);
        assert_eq!(confirm(&f), Ok(false));
        f.insert(AVOID.into(), json!("neon green"));
        assert_eq!(confirm(&f), Ok(true));
        let path = super::super::workspace::style_path().unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["avoid"], json!(["neon green"]));
        std::fs::write(&path, splinx_engine::agent_workspace::DEFAULT_STYLE).unwrap();
    }
}
