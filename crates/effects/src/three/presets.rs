//! Material presets for 3D solids: named looks (chrome, hammered copper, frosted glass, oak, marble, neon…) that set a
//! solid's material options in one pick, and its colour where the look has one of its own (gold is gold; a glossy
//! plastic keeps the object's colour). Applied with the `threeD.applyMaterial` command, listed by
//! `threeD.materialPresets`; the 3D panel's Preset menu and Python's `preset=` use them.

use serde_json::{Value, json};

/// The options a preset sets; any it doesn't name are reset to their defaults when it is applied (oak after chrome
/// drops chrome's polish; chrome after oak drops the grain).
pub const MATERIAL_KEYS: [&str; 8] = ["material", "opacity", "roughness", "subsurface", "scatterDistance", "emission", "dispersion", "detail"];

/// One preset: its id (for commands and scripts), name, group (for menus), colour (`None`: the object keeps its own)
/// and the options it sets.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub color: Option<&'static str>,
    pub params: Value,
}

/// Every preset, by group.
pub fn material_presets() -> Vec<MaterialPreset> {
    let p = |id, name, group, color, params| MaterialPreset { id, name, group, color, params };
    vec![
        // metals
        p("chrome", "Chrome", "Metal", Some("#E8ECF4"), json!({"material": "metal", "roughness": 4})),
        p("gold", "Polished Gold", "Metal", Some("#E2B04A"), json!({"material": "metal", "roughness": 10})),
        p(
            "brushed-steel",
            "Brushed Steel",
            "Metal",
            Some("#C9CDD4"),
            json!({"material": "metal", "roughness": 26, "detail": {"pattern": "brushed", "scale": 5, "bump": 30, "roughness": 20}}),
        ),
        p(
            "hammered-copper",
            "Hammered Copper",
            "Metal",
            Some("#D98A5A"),
            json!({"material": "metal", "roughness": 14, "detail": {"pattern": "hammered", "scale": 7, "bump": 45, "roughness": 30}}),
        ),
        p(
            "aged-bronze",
            "Aged Bronze",
            "Metal",
            Some("#9C6B3C"),
            json!({"material": "metal", "roughness": 42, "detail": {"pattern": "noise", "scale": 4, "bump": 25, "roughness": 30, "color": 35}}),
        ),
        // glass and liquids
        p("clear-glass", "Clear Glass", "Glass", Some("#F2F6FF"), json!({"material": "glass", "opacity": 14})),
        p("frosted-glass", "Frosted Glass", "Glass", Some("#EEF3FF"), json!({"material": "glass", "opacity": 14, "roughness": 22})),
        p("crystal", "Crystal", "Glass", Some("#FFFFFF"), json!({"material": "glass", "opacity": 8, "dispersion": 60})),
        p("water", "Water", "Glass", Some("#DDEBFF"), json!({"material": "water"})),
        // plastics (the object's own colour)
        p("glossy-plastic", "Glossy Plastic", "Plastic", None, json!({"material": "plastic", "roughness": 8})),
        p("satin-plastic", "Satin Plastic", "Plastic", None, json!({"material": "plastic", "roughness": 30})),
        p("rubber", "Rubber", "Plastic", Some("#2B2B30"), json!({"material": "matte", "roughness": 90})),
        p("ceramic", "Glazed Ceramic", "Plastic", Some("#F4F1EA"), json!({"material": "plastic", "roughness": 6, "subsurface": 15})),
        // natural
        p(
            "oak",
            "Oak",
            "Natural",
            Some("#B8743F"),
            json!({"material": "plastic", "roughness": 38, "detail": {"pattern": "wood", "scale": 9, "bump": 25, "roughness": 20, "color": 45}}),
        ),
        p(
            "walnut",
            "Walnut",
            "Natural",
            Some("#6E4128"),
            json!({"material": "plastic", "roughness": 30, "detail": {"pattern": "wood", "scale": 6, "bump": 20, "roughness": 30, "color": 55}}),
        ),
        p("marble", "Marble", "Natural", Some("#ECE8E1"), json!({"material": "plastic", "roughness": 12, "subsurface": 45, "scatterDistance": 14})),
        p("jade", "Jade", "Natural", Some("#5FA07A"), json!({"material": "plastic", "roughness": 15, "subsurface": 70, "scatterDistance": 18})),
        p("wax", "Wax", "Natural", Some("#F2E6C8"), json!({"material": "plastic", "roughness": 40, "subsurface": 80, "scatterDistance": 12})),
        p(
            "stone",
            "Stone",
            "Natural",
            Some("#8F8A80"),
            json!({"material": "matte", "detail": {"pattern": "noise", "scale": 3, "bump": 40, "roughness": 20, "color": 35}}),
        ),
        // light
        p("neon", "Neon", "Light", None, json!({"material": "plastic", "roughness": 20, "emission": 3})),
        p("lamp", "Warm Lamp", "Light", Some("#FFF1D6"), json!({"material": "plastic", "roughness": 30, "emission": 2})),
    ]
}

/// The preset named `id` (its id or its name, any case, spaces or dashes).
pub fn material_preset(id: &str) -> Option<MaterialPreset> {
    let norm = |s: &str| s.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    let want = norm(id);
    material_presets().into_iter().find(|p| p.id == want || norm(p.name) == want)
}

/// The options to merge into a solid's 3D effect for `preset`: its own, and `null` (the default) for every other
/// material option.
pub fn preset_params(preset: &MaterialPreset) -> Value {
    let mut out = serde_json::Map::new();
    for k in MATERIAL_KEYS {
        out.insert(k.to_string(), preset.params.get(k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_unique_known_and_reset_what_they_dont_set() {
        let all = material_presets();
        assert!(all.len() >= 20);
        let mut ids: Vec<&str> = all.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "unique ids");
        for p in &all {
            // only material options, a known material kind, a valid colour
            assert!(p.params.as_object().unwrap().keys().all(|k| MATERIAL_KEYS.contains(&k.as_str())), "{}", p.id);
            assert!(splinx_three::MaterialKind::parse(p.params["material"].as_str().unwrap()).is_some(), "{}", p.id);
            if let Some(c) = p.color {
                assert!(c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit()), "{}", p.id);
            }
            if let Some(d) = p.params.get("detail") {
                assert!(splinx_three::Pattern::parse(d["pattern"].as_str().unwrap()).is_some(), "{}", p.id);
            }
        }
        let chrome = preset_params(&material_preset("Chrome").unwrap());
        assert_eq!(chrome["material"], "metal");
        assert!(chrome["detail"].is_null() && chrome["emission"].is_null(), "the rest reset: {chrome}");
        assert_eq!(material_preset("hammered copper").unwrap().id, "hammered-copper");
        assert!(material_preset("unobtainium").is_none());
    }
}
