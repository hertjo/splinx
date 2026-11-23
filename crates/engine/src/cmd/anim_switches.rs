//! Timeline switches (`anim.switches`): an object's eye and lock, solo, shy and label colour, as the switch columns
//! of the Timeline's rows set them.
//!
//! Eye and lock are the object's own visibility and lock (as in the Layers panel). Solo previews only the soloed
//! objects on the Timeline's canvas; rendered frames and exports still show everything. A shy object's row is left
//! out of the Timeline while Hide Shy Objects is on (`anim.settings {hideShy}`). A label colour marks the row and
//! the object's bar.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{Animation, Label};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.switches",
        "Timeline Switches",
        [],
        None,
        "{ids?: [id] (the selection; with neither, every object that has a switch on), visible?: bool (the eye), locked?: bool, solo?: bool (the Timeline's canvas shows only soloed objects; frames and exports show all), shy?: bool (its row is hidden while anim.settings hideShy is on), label?: \"red\"|\"orange\"|\"yellow\"|\"green\"|\"teal\"|\"blue\"|\"purple\"|\"pink\"|null} set the objects' Timeline switches (one undo step); without values, read them → {objects: [{id, name, visible, locked, solo, shy, label}], hideShy}",
        has_doc,
        switches
    )]
}

const KEYS: [&str; 6] = ["ids", "visible", "locked", "solo", "shy", "label"];

fn row(a: &Animation, d: &splinx_doc::Document, id: NodeId) -> Value {
    let sw = a.switches(id);
    let n = d.node(id);
    json!({
        "id": id.0,
        "name": n.and_then(|n| n.name.clone()),
        "visible": n.is_some_and(|n| n.visible),
        "locked": n.is_some_and(|n| n.locked),
        "solo": sw.solo,
        "shy": sw.shy,
        "label": sw.label.map(Label::name),
    })
}

fn switches(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.switches";
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !KEYS.contains(&k.as_str()))) {
        return Err(bad(C, format!("unknown parameter {k} (ids, visible, locked, solo, shy, label)")));
    }
    let flag = |k: &str| -> Result<Option<bool>> {
        match p.get(k) {
            None => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or_else(|| bad(C, format!("{k} must be true or false"))),
        }
    };
    let (visible, locked, solo, shy) = (flag("visible")?, flag("locked")?, flag("solo")?, flag("shy")?);
    let label: Option<Option<Label>> = match p.get("label") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(l)) => Some(Some(
            Label::parse(l).ok_or_else(|| bad(C, format!("unknown label {l:?}: red, orange, yellow, green, teal, blue, purple, pink or null")))?,
        )),
        Some(_) => return Err(bad(C, "label: a colour name or null")),
    };
    let setting = visible.is_some() || locked.is_some() || solo.is_some() || shy.is_some() || label.is_some();
    let st = s.doc()?;
    let cur = st.doc.animation.as_deref().cloned().unwrap_or_default();
    // nothing chosen and nothing to set: every object with a switch on
    if !setting && p.get("ids").is_none() && st.selection.objects.is_empty() {
        let ids: Vec<NodeId> = cur.switches.iter().map(|w| w.node).collect();
        return Ok(json!({"objects": ids.iter().map(|id| row(&cur, &st.doc, *id)).collect::<Vec<_>>(), "hideShy": cur.hide_shy}));
    }
    let ids = super::animation::targets(s, C, p)?;
    if !setting {
        let st = s.doc()?;
        return Ok(json!({"objects": ids.iter().map(|id| row(&cur, &st.doc, *id)).collect::<Vec<_>>(), "hideShy": cur.hide_shy}));
    }
    s.edit("Timeline Switches", |d, sel| {
        for id in &ids {
            let n = d.node_mut(*id).ok_or(EngineError::NoNode(*id))?;
            if let Some(v) = visible {
                n.visible = v;
            }
            if let Some(v) = locked {
                n.locked = v;
            }
        }
        if solo.is_some() || shy.is_some() || label.is_some() {
            let a = d.animation.get_or_insert_with(Default::default);
            for id in &ids {
                let mut sw = a.switches(*id);
                sw.solo = solo.unwrap_or(sw.solo);
                sw.shy = shy.unwrap_or(sw.shy);
                if let Some(l) = label {
                    sw.label = l;
                }
                a.set_switches(sw);
            }
        }
        // hidden or locked objects can't stay selected
        let gone: Vec<NodeId> = sel.objects.iter().copied().filter(|o| !d.is_editable(*o)).collect();
        for g in gone {
            sel.remove(g);
        }
        Ok(())
    })?;
    let st = s.doc()?;
    let a = st.doc.animation.as_deref().cloned().unwrap_or_default();
    Ok(json!({"objects": ids.iter().map(|id| row(&a, &st.doc, *id)).collect::<Vec<_>>(), "hideShy": a.hide_shy}))
}

#[cfg(test)]
mod tests {
    use crate::Session;
    use serde_json::json;

    #[test]
    fn switches_set_read_and_undo_as_one_step() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 50, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("anim.switches", &json!({"ids": [a], "solo": true, "label": "teal", "locked": true})).unwrap();
        assert_eq!(r["objects"][0]["solo"], true);
        assert_eq!(r["objects"][0]["label"], "teal");
        assert_eq!(r["objects"][0]["locked"], true);
        s.execute("anim.switches", &json!({"ids": [b], "shy": true})).unwrap();
        s.execute("anim.settings", &json!({"hideShy": true})).unwrap();
        s.execute("select.set", &json!({"ids": []})).unwrap();
        let all = s.execute("anim.switches", &json!({})).unwrap();
        assert_eq!(all["objects"].as_array().unwrap().len(), 2, "{all}");
        assert_eq!(all["hideShy"], true);
        assert!(s.execute("anim.switches", &json!({"ids": [a], "label": "mauve"})).is_err());
        assert!(s.execute("anim.switches", &json!({"ids": [a], "colour": "red"})).is_err(), "unknown params are refused");
        // the solo/label step undoes whole
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        let r = s.execute("anim.switches", &json!({"ids": [a]})).unwrap();
        assert_eq!(r["objects"][0]["solo"], false);
        assert_eq!(r["objects"][0]["locked"], false);
    }
}
