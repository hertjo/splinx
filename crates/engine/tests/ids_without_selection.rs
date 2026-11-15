//! A command that acts on the selection also takes the objects it acts on as `ids`: given those, nothing has to
//! be selected (agents and scripts address objects directly).

#![allow(clippy::unwrap_used)]

use serde_json::json;
use splinx_engine::{EngineError, Session, command_specs};

fn doc_with_rect() -> (Session, u64) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
    let id = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 40, "height": 30})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.set", &json!({"ids": []})).unwrap();
    (s, id)
}

#[test]
fn clear_with_ids_needs_no_selection() {
    let (mut s, id) = doc_with_rect();
    s.execute("edit.clear", &json!({"ids": [id]})).unwrap();
    assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).is_none(), "the rectangle is gone");
    // without ids, an empty selection still refuses
    assert!(matches!(s.execute("edit.clear", &json!({})), Err(EngineError::Disabled(..))));
}

#[test]
fn no_command_that_takes_ids_refuses_them_for_want_of_a_selection() {
    let mut refused = vec![];
    for spec in command_specs() {
        // the parameters, not what the command returns
        let takes = spec.params.split('→').next().unwrap_or_default();
        if !takes.contains("ids?") {
            continue;
        }
        let (mut s, id) = doc_with_rect();
        if let Err(EngineError::Disabled(_, why)) = s.execute(spec.id, &json!({"ids": [id]}))
            && why == "nothing selected"
        {
            refused.push(spec.id);
        }
    }
    assert!(refused.is_empty(), "refused ids for want of a selection: {refused:?}");
}
