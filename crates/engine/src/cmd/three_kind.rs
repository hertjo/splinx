//! `threeD.setKind`: Effect › 3D and Materials › Extrude & Bevel…, Revolve…, Inflate… and Rotate… on the selection.
//! An object without a 3D effect gets one of that kind; a solid or plane that has one changes kind in place, keeping
//! its view, light, material and render (what the 3D panel's kind buttons keep), so choosing the menu item twice
//! never stacks two 3D effects.

use serde_json::{Map, Value, json};
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.setKind",
        "Make 3D",
        [],
        None,
        "{kind: \"plane\"|\"extrude\"|\"revolve\"|\"inflate\" (or the effect id: threeD.rotate, threeD.extrude…), params?: {..} options to set as well (the 3D effect's options, see effect.list), ids?: [..] (default: the selection)} make the objects 3D of that kind in one undo step: an object without a 3D effect gets one; a plane or solid changes kind in place (same place in its effects), keeping its rotation, perspective, lighting, material and render and dropping only the old kind's own options (depth, bevel, angle…); scenes, models and splats keep their kind → {ids, effect, created: [ids that had no 3D effect]}",
        has_doc,
        set_kind
    )]
}

/// The kinds the command switches between: name and effect id.
const KINDS: [(&str, &str); 4] = [
    ("plane", effects::THREE_D_ROTATE),
    ("extrude", effects::THREE_D_EXTRUDE),
    ("revolve", effects::THREE_D_REVOLVE),
    ("inflate", effects::THREE_D_INFLATE),
];

/// Options every kind shares: kept when the kind changes even where the old kind's defaults list them.
const SHARED: [&str; 12] = [
    "rotateX",
    "rotateY",
    "rotateZ",
    "perspective",
    "smooth",
    "material",
    "ambient",
    "lightAngle",
    "lightHeight",
    "lightIntensity",
    "highlight",
    "highlightSize",
];

/// The effect id of `kind` (a kind name or an effect id).
fn effect_of(kind: &str) -> Option<&'static str> {
    KINDS.iter().find(|(k, e)| k.eq_ignore_ascii_case(kind) || *e == kind).map(|(_, e)| *e)
}

/// The options `old` (an effect of kind `from`) passes on to a new kind: everything but `from`'s own options.
fn carried(from: &str, old: &Value) -> Map<String, Value> {
    let own = effects::merged_params(from, &Value::Null);
    let own = own.as_object();
    old.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| SHARED.contains(&k.as_str()) || !own.is_some_and(|o| o.contains_key(*k)))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn set_kind(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.setKind";
    let kind = p.get("kind").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `kind`: plane, extrude, revolve or inflate"))?;
    let effect = effect_of(kind).ok_or_else(|| bad(C, format!("no kind {kind:?}; one of plane, extrude, revolve, inflate")))?;
    let extra = match p.get("params") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err(bad(C, "`params` must be an object")),
    };
    let ids = appearance_targets(s, p)?;
    if ids.is_empty() {
        return Err(bad(C, "select objects or give ids"));
    }
    let (done, created) = s.edit("Make 3D", |d, _| {
        let (mut done, mut created) = (vec![], vec![]);
        for id in &ids {
            let Some(n) = d.node_mut(*id) else { continue };
            let fx = &mut n.appearance.effects;
            match fx.iter().rposition(|e| effects::is_three_d(&e.id)) {
                // a scene, a model or splats: not a kind to switch
                Some(k) if !KINDS.iter().any(|(_, e)| *e == fx[k].id) => continue,
                Some(k) => {
                    let mut params = carried(&fx[k].id, &fx[k].params);
                    params.extend(extra.clone());
                    let visible = fx[k].visible;
                    let Some(mut e) = effects::new_effect(effect, &Value::Object(params)) else { continue };
                    e.visible = visible;
                    fx[k] = e;
                }
                None => {
                    let Some(e) = effects::new_effect(effect, &Value::Object(extra.clone())) else { continue };
                    fx.push(e);
                    created.push(id.0);
                }
            }
            done.push(id.0);
        }
        Ok((done, created))
    })?;
    if done.is_empty() {
        return Err(bad(C, "the selection is a 3D scene, model or splats, which keep their kind"));
    }
    Ok(json!({"ids": done, "effect": effect, "created": created}))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::Session;

    fn effects(s: &mut Session) -> Vec<Value> {
        s.execute("effect.list", &json!({})).unwrap()["applied"][0]["effects"].as_array().unwrap().clone()
    }

    #[test]
    fn a_flat_object_becomes_3d_and_a_solid_changes_kind_in_place() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
        s.execute("effect.apply", &json!({"effect": "stylize.dropShadow"})).unwrap();
        let r = s.execute("threeD.setKind", &json!({"kind": "extrude", "params": {"depth": 30}})).unwrap();
        assert_eq!(r["created"].as_array().unwrap().len(), 1);
        let fx = effects(&mut s);
        assert_eq!((fx.len(), fx[1]["id"].as_str()), (2, Some("threeD.extrude")));
        assert_eq!(fx[1]["params"]["depth"], 30.0);
        // turned, lit and given a material, then revolved: one 3D effect still, in the same place
        s.execute(
            "effect.setParams",
            &json!({"index": 1, "params": {"rotateX": -40, "lightAngle": 200, "material": "metal", "roughness": 30, "bevel": "round"}}),
        )
        .unwrap();
        let r = s.execute("threeD.setKind", &json!({"kind": "threeD.revolve"})).unwrap();
        assert!(r["created"].as_array().unwrap().is_empty());
        let fx = effects(&mut s);
        assert_eq!((fx.len(), fx[1]["id"].as_str()), (2, Some("threeD.revolve")));
        let p = &fx[1]["params"];
        assert_eq!((p["rotateX"].as_f64(), p["lightAngle"].as_f64()), (Some(-40.0), Some(200.0)), "view and light kept: {p}");
        assert_eq!((p["material"].as_str(), p["roughness"].as_f64()), (Some("metal"), Some(30.0)), "material kept: {p}");
        assert!(p.get("depth").is_none() && p.get("bevel").is_none(), "the extrusion's own options went: {p}");
        assert_eq!(p["angle"], 360.0, "the revolve's own defaults came");
        // one undo step back to the extrusion
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(effects(&mut s)[1]["id"], "threeD.extrude");
    }

    #[test]
    fn scenes_keep_their_kind_and_unknown_kinds_are_refused() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
        assert!(s.execute("threeD.setKind", &json!({"kind": "cube"})).unwrap_err().to_string().contains("no kind"));
        s.execute("object.group", &json!({})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.scene"})).unwrap();
        assert!(s.execute("threeD.setKind", &json!({"kind": "plane"})).unwrap_err().to_string().contains("keep their kind"));
    }
}
