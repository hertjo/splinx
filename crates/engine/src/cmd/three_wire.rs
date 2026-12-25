//! Expand as Wireframes: `threeD.expandWireframes` turns 3D objects into the edges of their faces as plain
//! stroked paths, seen as the page shows them (their hidden edges kept, dashed or left out), for clean vector
//! line drawings of solids. The live counterpart is the 3D effect's `render: "wireframe"`.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_doc::{Node, NodeId};
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "threeD.expandWireframes",
        "Expand as Wireframes",
        ["Object"],
        None,
        "{ids?: [..] (default: the selection), edges?: \"all\"|\"outline\" (outline: the silhouette, creases sharper than crease and open borders), hidden?: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), crease?: ° (30), color?: #rrggbb (the object's stroke colour, else black), width?: pt (0.5)} replace each 3D object (solid, plane or scene) with the edges of its faces as plain stroked paths, seen as the page shows it: a group of the seen edges and, with hidden \"dash\", a group of the hidden ones, each line of edges meeting end to end one path. Options not given are the effect's own (wireEdges, wireHidden, wireCrease, wireColor, wireWidth). One undo step → {ids, paths}",
        can_expand_wireframes,
        expand_wireframes
    )]
}

/// The 3D effect of `n` that draws it, if it can be drawn as edges (not Gaussian splats or a detail view).
fn wire_effect(n: &Node) -> Option<usize> {
    let (i, e) = n.appearance.effects.iter().enumerate().rev().find(|(_, e)| e.visible && effects::is_three_d(&e.id))?;
    (![effects::THREE_D_SPLATS, effects::THREE_D_DETAIL].contains(&e.id.as_str())).then_some(i)
}

fn can_expand_wireframes(s: &Session) -> std::result::Result<(), String> {
    has_doc(s)?;
    let d = &s.doc().map_err(|e| e.to_string())?.doc;
    let ids = appearance_targets(s, &Value::Null).map_err(|e| e.to_string())?;
    if ids.iter().filter_map(|id| d.node(*id)).any(|n| wire_effect(n).is_some()) {
        Ok(())
    } else {
        Err("select a 3D solid, plane or scene (Effect › 3D and Materials)".into())
    }
}

/// The options given, as the 3D effect's wireframe parameters.
fn wire_params(p: &Value) -> Result<Map<String, Value>> {
    const C: &str = "threeD.expandWireframes";
    let mut m = Map::new();
    m.insert("render".into(), json!("wireframe"));
    if let Some(v) = p.get("edges") {
        let e = v.as_str().filter(|e| matches!(*e, "all" | "outline")).ok_or_else(|| bad(C, "edges: \"all\" or \"outline\""))?;
        m.insert("wireEdges".into(), json!(e));
    }
    if let Some(v) = p.get("hidden") {
        let h = v.as_str().filter(|h| matches!(*h, "show" | "hide" | "dash")).ok_or_else(|| bad(C, "hidden: \"show\", \"hide\" or \"dash\""))?;
        m.insert("wireHidden".into(), json!(h));
    }
    for (key, name, lo, hi) in [("crease", "wireCrease", 0.0, 180.0), ("width", "wireWidth", 0.01, 100.0)] {
        if let Some(v) = p.get(key) {
            let x =
                v.as_f64().filter(|x| x.is_finite() && (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("{key}: a number from {lo} to {hi}")))?;
            m.insert(name.into(), json!(x));
        }
    }
    if let Some(v) = p.get("color") {
        let c = color_value(v).ok_or_else(|| bad(C, "color: #rrggbb"))?;
        let [r, g, b] = c.to_rgb().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        m.insert("wireColor".into(), json!(format!("#{r:02x}{g:02x}{b:02x}")));
    }
    Ok(m)
}

fn expand_wireframes(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.expandWireframes";
    let params = wire_params(p)?;
    let ids: Vec<NodeId> = {
        let d = &s.doc()?.doc;
        appearance_targets(s, p)?.into_iter().filter(|id| d.node(*id).is_some_and(|n| wire_effect(n).is_some())).collect()
    };
    if ids.is_empty() {
        return Err(bad(C, "select a 3D solid, plane or scene (Effect › 3D and Materials)"));
    }
    let (done, paths) = s.edit("Expand as Wireframes", |d, _| {
        let (mut done, mut paths) = (vec![], 0usize);
        for id in &ids {
            let Some(mut n) = d.node(*id).cloned() else { continue };
            let Some(i) = wire_effect(&n) else { continue };
            let e = &mut n.appearance.effects[i];
            let mut merged = effects::merged_params(&e.id, &e.params);
            if let Value::Object(m) = &mut merged {
                m.extend(params.clone());
            }
            e.params = merged;
            let Some(mut art) = effects::three_d_art(&n) else { continue };
            if art.name.is_none() {
                art.name = Some("Wireframe".into());
            }
            let mut seen = std::collections::HashSet::from([*id]);
            for c in art.children_mut().into_iter().flatten() {
                effects::fresh_ids(d, Arc::make_mut(c), &mut seen);
            }
            paths += count_paths(&art);
            if let Some(slot) = d.node_mut(*id) {
                *slot = art;
                done.push(*id);
            }
        }
        Ok((done, paths))
    })?;
    Ok(json!({"ids": done.iter().map(|i| i.0).collect::<Vec<_>>(), "paths": paths}))
}

fn count_paths(n: &Node) -> usize {
    match n.children() {
        Some(c) => c.iter().map(|c| count_paths(c)).sum(),
        None => usize::from(matches!(n.kind, splinx_doc::NodeKind::Path { .. })),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::Session;

    fn doc() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s
    }

    fn strokes(n: &splinx_doc::Node, out: &mut Vec<(Option<String>, bool, f64)>) {
        match n.children() {
            Some(c) => c.iter().for_each(|c| strokes(c, out)),
            None => {
                let st = n.appearance.stroke().expect("an edge is stroked");
                assert!(n.appearance.fill().is_none(), "an edge has no fill");
                let hex = st.paint.color().map(|c| c.to_rgb().map(|v| (v * 255.0).round() as u8)).map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
                out.push((hex, st.dash.is_some(), st.width));
            }
        }
    }

    #[test]
    fn a_cube_expands_into_its_seen_and_dashed_hidden_edges() {
        let mut s = doc();
        let id = s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 80, "height": 80})).unwrap()["id"].as_u64().unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 80, "rotateX": -30, "rotateY": 40, "rotateZ": 0}}))
            .unwrap();
        let r = s.execute("threeD.expandWireframes", &json!({"hidden": "dash", "color": "#3b5bdb", "width": 1})).unwrap();
        assert_eq!(r["ids"], json!([id]));
        assert!(r["paths"].as_u64().unwrap() >= 2, "{r}");
        let n = s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().clone();
        assert!(n.appearance.effects.is_empty(), "plain paths, no effect left");
        let groups: Vec<Option<String>> = n.children().unwrap().iter().map(|c| c.name.clone()).collect();
        assert_eq!(groups, [Some("Hidden edges".into()), Some("Edges".into())]);
        let mut all = vec![];
        strokes(&n, &mut all);
        assert!(all.iter().all(|(c, _, w)| c.as_deref() == Some("#3B5BDB") && (*w - 1.0).abs() < 1e-9), "{all:?}");
        assert!(all.iter().any(|(_, dash, _)| *dash) && all.iter().any(|(_, dash, _)| !*dash));
        // one undo brings the solid back
        s.execute("edit.undo", &json!({})).unwrap();
        let n = s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().clone();
        assert_eq!(n.appearance.effects.len(), 1);
    }

    #[test]
    fn the_live_wireframe_and_bad_options() {
        let mut s = doc();
        s.execute("shape.ellipse", &json!({"x": 100, "y": 100, "width": 80, "height": 80})).unwrap();
        // nothing 3D selected yet
        assert!(s.execute("threeD.expandWireframes", &json!({})).is_err());
        s.execute("effect.apply", &json!({"effect": "threeD.revolve", "params": {"render": "wireframe", "wireEdges": "outline"}})).unwrap();
        assert!(s.execute("threeD.expandWireframes", &json!({"hidden": "sometimes"})).unwrap_err().to_string().contains("hidden"));
        assert!(s.execute("threeD.expandWireframes", &json!({"width": -1})).is_err());
        let fx: Value = s.execute("effect.list", &json!({})).unwrap()["applied"][0]["effects"][0]["params"].clone();
        assert_eq!(fx["render"], "wireframe");
        // every edge of the swept surface, against its outline alone: a few lines
        let all = s.execute("threeD.expandWireframes", &json!({"hidden": "hide", "edges": "all"})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        let outline = s.execute("threeD.expandWireframes", &json!({"hidden": "hide"})).unwrap();
        assert!(outline["paths"].as_u64().unwrap() <= 6 && all["paths"].as_u64().unwrap() > 20, "{outline} {all}");
    }
}
