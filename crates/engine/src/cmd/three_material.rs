//! 3D material presets: `threeD.materialPresets` lists them (chrome, hammered copper, frosted glass, oak, marble,
//! neon…) and `threeD.applyMaterial` gives the selected solids one in a single step: the material options it sets
//! (the others back to their defaults) and its colour where it has one. A scene's solids all take it.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::color::Paint;
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "threeD.materialPresets",
            "3D Material Presets",
            [],
            None,
            "{} → {presets: [{id, name, group (Metal, Glass, Plastic, Natural, Light), color (#RRGGBB, or null: the object keeps its colour), params (the 3D effect options it sets)}]}",
            always,
            list
        ),
        cmd!(
            "threeD.applyMaterial",
            "Apply 3D Material",
            [],
            None,
            "{preset: id or name (threeD.materialPresets: e.g. \"chrome\", \"hammered-copper\", \"frosted-glass\", \"oak\", \"marble\", \"neon\"), ids?: [..] (default: the selection)} give the 3D solids and planes a material preset in one undo step: its material options (material, roughness, opacity, subsurface, emission, dispersion, surface detail; the ones it doesn't set back to their defaults) and its fill colour where the preset has one; a selected scene's solids all take it → {ids, preset}",
            has_doc,
            apply
        ),
    ]
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let presets: Vec<Value> = effects::material_presets()
        .into_iter()
        .map(|p| json!({"id": p.id, "name": p.name, "group": p.group, "color": p.color, "params": p.params}))
        .collect();
    Ok(json!({ "presets": presets }))
}

/// The solids and planes under `id` a preset applies to: the object itself when it has a 3D effect of its own, a
/// scene's members (in groups too).
fn solids_under(n: &splinx_doc::Node, out: &mut Vec<NodeId>) {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && effects::is_three_d(&e.id));
    match fx {
        // a detail view has its source's material
        Some(e) if e.id == effects::THREE_D_DETAIL => {}
        Some(e) if e.id != effects::THREE_D_SCENE => out.push(n.id),
        _ => {
            for c in n.children().into_iter().flatten() {
                solids_under(c, out);
            }
        }
    }
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.applyMaterial";
    let name = p.get("preset").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `preset` (see threeD.materialPresets)"))?;
    let preset = effects::material_preset(name).ok_or_else(|| {
        let ids: Vec<&str> = effects::material_presets().iter().map(|p| p.id).collect();
        bad(C, format!("no preset {name:?}; one of {}", ids.join(", ")))
    })?;
    let mut ids = vec![];
    {
        let d = &s.doc()?.doc;
        for id in appearance_targets(s, p)? {
            if let Some(n) = d.node(id) {
                solids_under(n, &mut ids);
            }
        }
    }
    if ids.is_empty() {
        return Err(bad(C, "select a 3D solid, plane or scene (Effect › 3D and Materials)"));
    }
    let params = effects::preset_params(&preset);
    let color = preset.color.and_then(|c| color_value(&json!(c)));
    let done = s.edit("Apply 3D Material", |d, _| {
        for id in &ids {
            let Some(n) = d.node_mut(*id) else { continue };
            let Some(e) = n.appearance.effects.iter_mut().rev().find(|e| e.visible && effects::is_three_d(&e.id)) else { continue };
            if !e.params.is_object() {
                e.params = effects::merged_params(&e.id, &Value::Null);
            }
            if let (Value::Object(m), Value::Object(new)) = (&mut e.params, &params) {
                for (k, v) in new {
                    // a model's `detail` is its triangle budget unless a preset sets a surface pattern
                    if k == "detail" && v.is_null() && m.get(k).is_some_and(Value::is_number) {
                        continue;
                    }
                    m.insert(k.clone(), v.clone());
                }
            }
            if let Some(c) = color {
                n.appearance.set_fill(Paint::solid(c));
            }
        }
        Ok(ids.clone())
    })?;
    Ok(json!({"ids": done.iter().map(|i| i.0).collect::<Vec<_>>(), "preset": preset.id}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn a_preset_sets_the_material_resets_the_rest_and_colours_the_solid() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"emission": 3}})).unwrap();
        let list = s.execute("threeD.materialPresets", &json!({})).unwrap();
        assert!(list["presets"].as_array().unwrap().len() >= 20);
        s.execute("threeD.applyMaterial", &json!({"preset": "Hammered Copper"})).unwrap();
        let fx = s.execute("effect.list", &json!({})).unwrap()["applied"][0]["effects"][0]["params"].clone();
        assert_eq!(fx["material"], "metal");
        assert_eq!(fx["detail"]["pattern"], "hammered");
        assert!(fx["emission"].is_null(), "the glow it had is reset: {fx}");
        // its fill took the copper colour; one undo brings back both
        let id = splinx_doc::NodeId(s.execute("effect.list", &json!({})).unwrap()["applied"][0]["id"].as_u64().unwrap());
        let fill = |s: &Session| s.doc().unwrap().doc.node(id).and_then(|n| n.appearance.fill().map(|f| f.paint.clone()));
        let copper = crate::cmd::color_value(&json!("#D98A5A")).unwrap();
        assert_eq!(fill(&s), Some(splinx_doc::color::Paint::solid(copper)));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_ne!(fill(&s), Some(splinx_doc::color::Paint::solid(copper)), "the fill came back too");
        let fx = s.execute("effect.list", &json!({})).unwrap()["applied"][0]["effects"][0]["params"].clone();
        assert_eq!(fx["emission"], 3, "one undo step");
        // a preset that keeps the object's colour, by id
        s.execute("threeD.applyMaterial", &json!({"preset": "neon"})).unwrap();
        assert!(s.execute("threeD.applyMaterial", &json!({"preset": "unobtainium"})).unwrap_err().to_string().contains("no preset"));
    }

    #[test]
    fn a_scene_gives_every_solid_the_preset() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 20, "y": 50, "width": 100, "height": 60})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude"})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 200, "y": 50, "width": 100, "height": 60})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.inflate"})).unwrap();
        s.execute("select.all", &json!({})).unwrap();
        s.execute("object.group", &json!({})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene"})).unwrap();
        let r = s.execute("threeD.applyMaterial", &json!({"preset": "chrome"})).unwrap();
        assert_eq!(r["ids"].as_array().unwrap().len(), 2);
    }
}
