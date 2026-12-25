//! 3D booleans: `threeD.boolean` combines solids into one (union, subtract, intersect), live. Several selected
//! solids are grouped into a scene that combines them; a selected scene just takes the boolean (or drops it with
//! "none"). The solids stay editable: move one, change its depth or bevel, and the result follows.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.boolean",
        "3D Boolean",
        [],
        None,
        "{op: \"union\"|\"subtract\"|\"intersect\"|\"none\", ids?: [..] (default: the selection)} combine 3D solids into one, live: union merges them, subtract cuts the others out of the backmost, intersect keeps what they all fill; the result takes the backmost solid's material and colour. Several solids (Extrude, Revolve, Inflate, models) are grouped into a 3D scene that combines them; a selected scene takes the boolean, \"none\" turns it off. One undo step; the solids stay editable and the result follows them → {id (the scene), op}",
        has_doc,
        boolean
    )]
}

/// Does `n` carry a 3D effect of its own that makes a closed solid (not a scene, plane or splats)?
fn is_solid(n: &splinx_doc::Node) -> bool {
    n.appearance.effects.iter().rev().find(|e| e.visible && effects::is_three_d(&e.id)).is_some_and(|e| {
        e.id != effects::THREE_D_SCENE && e.id != effects::THREE_D_SPLATS && e.id != effects::THREE_D_DETAIL && e.id != "threeD.rotate"
    })
}

fn is_scene(n: &splinx_doc::Node) -> bool {
    n.appearance.effects.iter().rev().find(|e| e.visible && effects::is_three_d(&e.id)).is_some_and(|e| e.id == effects::THREE_D_SCENE)
}

fn boolean(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.boolean";
    let op = p.get("op").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `op`: \"union\", \"subtract\", \"intersect\" or \"none\""))?;
    let op = match op.trim().to_ascii_lowercase().as_str() {
        "none" | "off" => None,
        "union" | "unite" | "add" => Some("union"),
        "subtract" | "difference" | "minus" | "minusfront" => Some("subtract"),
        "intersect" | "intersection" => Some("intersect"),
        o => return Err(bad(C, format!("unknown op {o:?}: \"union\", \"subtract\", \"intersect\" or \"none\""))),
    };
    let ids = appearance_targets(s, p)?;
    let (scene, solids) = {
        let d = &s.doc()?.doc;
        let scene = match ids.as_slice() {
            [one] => d.node(*one).filter(|n| is_scene(n)).map(|n| n.id),
            _ => None,
        };
        let solids: Vec<NodeId> = ids.iter().filter(|id| d.node(**id).is_some_and(is_solid)).copied().collect();
        (scene, solids)
    };
    let set = |s: &mut Session, id: NodeId| -> Result<()> {
        s.edit("3D Boolean", |d, _| {
            let Some(n) = d.node_mut(id) else { return Ok(()) };
            let Some(e) = n.appearance.effects.iter_mut().rev().find(|e| e.visible && e.id == effects::THREE_D_SCENE) else { return Ok(()) };
            if !e.params.is_object() {
                e.params = json!({});
            }
            if let Value::Object(m) = &mut e.params {
                match op {
                    Some(o) => {
                        m.insert("boolean".into(), json!(o));
                    }
                    None => {
                        m.remove("boolean");
                    }
                }
            }
            Ok(())
        })?;
        Ok(())
    };
    if let Some(id) = scene {
        set(s, id)?;
        return Ok(json!({"id": id.0, "op": op.unwrap_or("none")}));
    }
    if op.is_none() {
        return Err(bad(C, "select a 3D scene to turn its boolean off"));
    }
    if solids.len() < 2 {
        return Err(bad(C, "select two or more 3D solids (Extrude, Revolve, Inflate or a model), or a 3D scene"));
    }
    let opened = s.begin_transaction("3D Boolean");
    let made = (|| -> Result<NodeId> {
        s.execute("select.set", &json!({"ids": solids.iter().map(|i| i.0).collect::<Vec<_>>()}))?;
        let g = NodeId(s.execute("object.group", &json!({}))?["id"].as_u64().ok_or_else(|| bad(C, "grouping made no group"))?);
        s.execute("effect.apply", &json!({"effect": effects::THREE_D_SCENE, "ids": [g.0]}))?;
        set(s, g)?;
        s.execute("select.set", &json!({"ids": [g.0]}))?;
        Ok(g)
    })();
    match made {
        Ok(g) => {
            if opened {
                s.end_transaction();
            }
            Ok(json!({"id": g.0, "op": op.unwrap_or("none")}))
        }
        Err(e) => {
            if opened {
                s.rollback_transaction();
            }
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::NodeId;
    use splinx_render::effects;

    use crate::Session;

    /// A box and a bar that pokes through it, both extruded; the bar drawn second (in front).
    fn box_and_bar() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 120, "height": 80})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 40}})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 140, "y": 60, "width": 30, "height": 160})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 80, "offsetZ": 20}})).unwrap();
        s.execute("select.all", &json!({})).unwrap();
        s
    }

    /// The faces of each solid the scene `id` makes.
    fn solids(s: &Session, id: u64) -> Vec<usize> {
        let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
        effects::three_d_export_solids(&n).unwrap_or_default().into_iter().map(|e| e.mesh.faces.len()).collect()
    }

    #[test]
    fn solids_become_one_scene_that_combines_them_in_one_undo_step() {
        let mut s = box_and_bar();
        let before = s.doc().unwrap().doc.layers.clone();
        let r = s.execute("threeD.boolean", &json!({"op": "subtract"})).unwrap();
        let g = r["id"].as_u64().unwrap();
        assert_eq!(r["op"], "subtract");
        // one solid comes out: the box with a slot cut through it (its walls round the slot, faces with holes)
        let out = solids(&s, g);
        assert_eq!(out.len(), 1);
        assert!(out[0] > 6, "more faces than a plain box: {}", out[0]);
        // the scene can switch to another boolean, or drop it
        s.execute("threeD.boolean", &json!({"op": "union"})).unwrap();
        assert_eq!(solids(&s, g).len(), 1);
        s.execute("threeD.boolean", &json!({"op": "none"})).unwrap();
        assert_eq!(solids(&s, g).len(), 2);
        for _ in 0..3 {
            s.execute("edit.undo", &json!({})).unwrap();
        }
        assert_eq!(s.doc().unwrap().doc.layers, before, "grouping, the scene and the boolean undo as one step");
    }

    #[test]
    fn it_asks_for_solids() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 120, "height": 80})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude"})).unwrap();
        assert!(s.execute("threeD.boolean", &json!({"op": "union"})).unwrap_err().to_string().contains("two or more"));
        assert!(s.execute("threeD.boolean", &json!({"op": "glue"})).unwrap_err().to_string().contains("unknown op"));
        let mut s = box_and_bar();
        assert!(s.execute("threeD.boolean", &json!({"op": "none"})).is_err());
    }
}
