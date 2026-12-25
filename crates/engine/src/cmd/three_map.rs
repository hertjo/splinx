//! Map Art: `threeD.mapArt` prints art onto a 3D object's faces: a document symbol or the selected flat art,
//! placed on one of the solid's UV islands (the front or back cap, the side walls of an extrusion, the swept side of
//! a revolve, which it wraps round, or a model's surface) and drawn there with the face, foreshortened, shaded and
//! hidden with it. The art becomes the effect's `maps`, so it stays live as the solid turns.

use serde_json::{Value, json};
use splinx_doc::{Node, NodeId};
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.mapArt",
        "Map Art",
        [],
        None,
        "{symbol?: a document symbol's name, art?: [ids] of flat art (default: the selected objects without a 3D effect), ids?: [..] the 3D objects (default: the selected ones), island?: \"front\"|\"back\"|\"sides\"|\"surface\"|\"all\" (front; sides: an extrusion's walls, a revolve's swept side, wrapped round it), x?, y?: pt (0: moved in the island's own coordinates), scale?: (1), rotate?: ° (0), align?: \"art\"|\"center\" (a symbol: center, on the island's middle; selected art on the front or back: art, where it was drawn over the solid), shade?: bool (true: lit like the surface), keep?: bool (false: the selected art is removed once it is on the solid)} print art onto the faces of 3D solids through their UV layout (the effect's `maps`), live as they turn; filled shapes keep their colour and opacity, strokes and images are left out. One undo step → {ids, maps (on the first), shapes}",
        has_doc,
        map_art
    )]
}

/// The 3D effect of `n` art can be mapped onto: a solid's or a plane's (not a scene's, splats' or a detail view's).
fn mapped_effect(n: &Node) -> Option<usize> {
    let (i, e) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| e.visible && effects::is_three_d(&e.id))?;
    (![effects::THREE_D_SCENE, effects::THREE_D_SPLATS, effects::THREE_D_DETAIL].contains(&e.id.as_str())).then_some(i)
}

fn map_art(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.mapArt";
    let island = p.get("island").and_then(Value::as_str).unwrap_or("front");
    if !matches!(island, "front" | "back" | "sides" | "surface" | "all") {
        return Err(bad(C, "island: \"front\", \"back\", \"sides\", \"surface\" or \"all\""));
    }
    let symbol = p.get("symbol").and_then(Value::as_str);
    let (solids, art_ids, shapes) = {
        let d = &s.doc()?.doc;
        let picked: Vec<NodeId> = if p.get("ids").is_some() { appearance_targets(s, p)? } else { appearance_targets(s, &Value::Null)? };
        let solids: Vec<NodeId> = picked.iter().copied().filter(|id| d.node(*id).is_some_and(|n| mapped_effect(n).is_some())).collect();
        if solids.is_empty() {
            return Err(bad(C, "select a 3D solid or plane (Effect › 3D and Materials) to map art onto"));
        }
        let lookup = |name: &str| d.symbols.iter().find(|s| s.name == name).map(|s| s.art.clone());
        let (art_ids, shapes): (Vec<NodeId>, Vec<Value>) = match symbol {
            Some(name) => {
                let art = lookup(name).ok_or_else(|| bad(C, format!("no symbol {name:?} in the document")))?;
                (vec![], effects::map_art_shapes(&art, &lookup))
            }
            None => {
                let ids: Vec<NodeId> = match p.get("art").and_then(Value::as_array) {
                    Some(a) => a.iter().filter_map(Value::as_u64).map(NodeId).collect(),
                    None => picked.iter().copied().filter(|id| !solids.contains(id)).collect(),
                };
                let mut shapes = vec![];
                for id in &ids {
                    let n = d.node(*id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
                    shapes.extend(effects::map_art_shapes(n, &lookup));
                }
                (ids, shapes)
            }
        };
        (solids, art_ids, shapes)
    };
    if shapes.is_empty() {
        return Err(bad(C, "give a symbol, or select filled flat art next to the solid"));
    }
    let mut entry = json!({"art": shapes, "island": island});
    for key in ["x", "y", "scale", "rotate"] {
        if let Some(v) = p.get(key) {
            let x = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(C, format!("{key}: a number")))?;
            entry[key] = json!(x);
        }
    }
    match p.get("align").and_then(Value::as_str) {
        Some(a @ ("art" | "center")) => entry["align"] = json!(a),
        Some(_) => return Err(bad(C, "align: \"art\" or \"center\"")),
        None if symbol.is_some() => entry["align"] = json!("center"),
        None => {}
    }
    if let Some(v) = p.get("shade") {
        entry["shade"] = json!(v.as_bool().ok_or_else(|| bad(C, "shade: true or false"))?);
    }
    let keep = p.get("keep").and_then(Value::as_bool).unwrap_or(false);
    let count = entry["art"].as_array().map_or(0, Vec::len);
    let maps = s.edit("Map Art", |d, _| {
        let mut first = None;
        for id in &solids {
            let Some(n) = d.node_mut(*id) else { continue };
            let Some(i) = mapped_effect(n) else { continue };
            let e = &mut n.appearance.effects[i];
            if !e.params.is_object() {
                e.params = json!({});
            }
            let list = e.params.as_object_mut().map(|m| m.entry("maps").or_insert_with(|| json!([])));
            if let Some(Value::Array(list)) = list {
                list.push(entry.clone());
                first.get_or_insert(list.len());
            } else if let Some(m) = e.params.as_object_mut() {
                m.insert("maps".into(), json!([entry.clone()]));
                first.get_or_insert(1);
            }
        }
        if !keep {
            for id in &art_ids {
                let _ = d.remove(*id);
            }
        }
        Ok(first.unwrap_or(0))
    })?;
    Ok(json!({"ids": solids.iter().map(|i| i.0).collect::<Vec<_>>(), "maps": maps, "shapes": count}))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::Session;

    fn maps(s: &mut Session, id: u64) -> Vec<Value> {
        s.execute("select.set", &json!({"ids": [id]})).unwrap();
        let fx = s.execute("effect.list", &json!({})).unwrap()["applied"][0]["effects"][0]["params"].clone();
        fx["maps"].as_array().cloned().unwrap_or_default()
    }

    #[test]
    fn a_symbol_wraps_round_a_revolve_and_selected_art_lands_on_a_cap() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        // a symbol: a red square with a half-transparent blue disc on it
        let sq = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("paint.setFill", &json!({"color": "#ff0000"})).unwrap();
        let disc = s.execute("shape.ellipse", &json!({"x": 14, "y": 14, "width": 12, "height": 12})).unwrap()["id"].as_u64().unwrap();
        s.execute("paint.setFill", &json!({"color": "#0000ff"})).unwrap();
        s.execute("transparency.set", &json!({"opacity": 50})).unwrap();
        s.execute("select.set", &json!({"ids": [sq, disc]})).unwrap();
        s.execute("symbol.new", &json!({"name": "Badge"})).unwrap();
        // a revolved cup and an extruded block
        let cup = s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 40, "height": 80})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.revolve"})).unwrap();
        let r = s.execute("threeD.mapArt", &json!({"symbol": "Badge", "island": "sides", "ids": [cup]})).unwrap();
        assert_eq!((r["maps"].as_u64(), r["shapes"].as_u64()), (Some(1), Some(2)), "{r}");
        let m = maps(&mut s, cup);
        assert_eq!((m[0]["island"].as_str(), m[0]["align"].as_str()), (Some("sides"), Some("center")));
        let art = m[0]["art"].as_array().unwrap();
        assert_eq!(art[0]["fill"], "#ff0000");
        assert_eq!((art[1]["fill"].as_str(), art[1]["opacity"].as_f64()), (Some("#0000ff"), Some(50.0)));
        let block = s.execute("shape.rectangle", &json!({"x": 220, "y": 100, "width": 100, "height": 80})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude"})).unwrap();
        let star = s.execute("shape.star", &json!({"cx": 270, "cy": 140, "radius1": 20, "radius2": 9, "points": 5})).unwrap()["id"].as_u64().unwrap();
        s.execute("paint.setFill", &json!({"color": "#ffcc00"})).unwrap();
        s.execute("select.set", &json!({"ids": [block, star]})).unwrap();
        let r = s.execute("threeD.mapArt", &json!({})).unwrap();
        assert_eq!(r["ids"], json!([block]));
        assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(star)).is_none(), "the art now lives on the solid");
        let m = maps(&mut s, block);
        assert_eq!(m[0]["island"], "front");
        assert!(m[0].get("align").is_none(), "front art lands where it was drawn");
        // one undo brings the star back
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(star)).is_some());
        // errors
        assert!(s.execute("threeD.mapArt", &json!({"symbol": "Nope", "ids": [block]})).unwrap_err().to_string().contains("no symbol"));
        assert!(s.execute("threeD.mapArt", &json!({"symbol": "Badge", "ids": [block], "island": "top"})).is_err());
        s.execute("select.set", &json!({"ids": [star]})).unwrap();
        assert!(s.execute("threeD.mapArt", &json!({})).unwrap_err().to_string().contains("3D solid"));
    }
}
