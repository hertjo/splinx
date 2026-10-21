//! Transactions (a control-channel `batch`): one undo step per document for everything they
//! change, edits in place, and a consistent answer when a command fails partway.

use serde_json::{Value, json};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
    s
}

fn rect(x: f64) -> Value {
    json!({"x": x, "y": 10, "width": 5, "height": 5})
}

fn objects(s: &Session) -> usize {
    s.doc().unwrap().doc.layers.iter().map(|l| l.children().map_or(0, Vec::len)).sum()
}

fn undo_depth(s: &Session) -> usize {
    s.doc().unwrap().history.undo.len()
}

#[test]
fn a_transaction_is_one_undo_step() {
    let mut s = session();
    let depth = undo_depth(&s);
    assert!(s.begin_transaction("Figure"));
    assert!(!s.begin_transaction("nested"), "one transaction at a time");
    for i in 0..20 {
        s.execute("shape.rectangle", &rect(i as f64 * 10.0)).unwrap();
        s.execute("path.create", &json!({"d": "M0 0 L10 10 L0 10 Z", "closed": true, "appearance": {"fill": "#ff0000", "stroke": null}})).unwrap();
    }
    assert_eq!(undo_depth(&s), depth, "nothing recorded while it is open");
    s.end_transaction();
    assert_eq!(objects(&s), 40);
    assert_eq!(undo_depth(&s), depth + 1);
    assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Figure");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(objects(&s), 0, "one undo takes the whole transaction back");
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(objects(&s), 40);
}

#[test]
fn the_step_is_named_after_its_command_when_only_one_edited() {
    let mut s = session();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    s.execute("document.inspect", &json!({})).unwrap();
    s.end_transaction();
    assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Rectangle");
    // A styled create is several edits of one command: still named after it.
    s.begin_transaction("Batch");
    s.execute("path.create", &json!({"d": "M0 0 L10 10 Z", "appearance": {"stroke": "#00ff00", "width": 3}})).unwrap();
    s.end_transaction();
    assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Pen");
    // A transaction that changes nothing records nothing.
    let depth = undo_depth(&s);
    s.begin_transaction("Batch");
    s.execute("document.inspect", &json!({})).unwrap();
    s.end_transaction();
    assert_eq!(undo_depth(&s), depth);
}

#[test]
fn selection_revision_dirty_flag_and_journal_are_as_without_one() {
    let run = |txn: bool| {
        let mut s = session();
        s.execute("document.markSaved", &json!({})).ok();
        let (rev, journal) = (s.doc().unwrap().revision, s.journal.len());
        if txn {
            s.begin_transaction("Batch");
        }
        let a = s.execute("shape.rectangle", &rect(0.0)).unwrap();
        let b = s.execute("shape.ellipse", &rect(20.0)).unwrap();
        s.execute("select.set", &json!({"ids": [a["id"], b["id"]]})).unwrap();
        s.execute("object.group", &json!({})).unwrap();
        if txn {
            s.end_transaction();
        }
        let st = s.doc().unwrap();
        let moved = st.revision - rev;
        let layers = serde_json::to_value(&st.doc.layers).unwrap();
        (st.selection.objects.clone(), moved, st.is_dirty(), s.journal[journal..].to_vec(), layers)
    };
    let (sel, moved, dirty, journal, doc) = run(false);
    let (sel_t, moved_t, dirty_t, journal_t, doc_t) = run(true);
    assert_eq!(sel, sel_t);
    assert_eq!(moved, moved_t, "the revision moves with every edit");
    assert!(dirty && dirty_t);
    assert_eq!(journal, journal_t, "every command is journaled on its own, as outside a transaction");
    assert_eq!(doc, doc_t, "the same document either way");
}

#[test]
fn a_command_refused_before_it_changes_anything_fails_alone() {
    let mut s = session();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    assert!(s.execute("no.such.command", &json!({})).is_err());
    assert!(s.execute("shape.rectangle", &json!({"x": 0})).is_err(), "missing params");
    assert!(s.execute("path.create", &json!({"d": "not a path"})).is_err());
    assert!(!s.transaction_broken());
    s.execute("shape.rectangle", &rect(10.0)).unwrap();
    s.end_transaction();
    assert_eq!(objects(&s), 2);
}

#[test]
fn an_edit_that_fails_partway_takes_the_whole_transaction_back() {
    let mut s = session();
    s.execute("shape.ellipse", &rect(0.0)).unwrap();
    let (depth, before) = (undo_depth(&s), s.doc().unwrap().doc.clone());
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    // Made, then found out of range (the canvas check runs after the edit).
    let e = s.execute("shape.rectangle", &json!({"x": 3.9e6, "y": 0, "width": 2e5, "height": 5})).unwrap_err();
    assert!(e.to_string().contains("out of range"), "{e}");
    assert!(s.transaction_broken());
    assert!(Arc::ptr_eq(&s.doc().unwrap().doc, &before), "back to where it started");
    s.end_transaction();
    assert_eq!((objects(&s), undo_depth(&s)), (1, depth), "nothing recorded");
    assert!(!s.in_transaction());
}

#[test]
fn a_styled_create_whose_style_fails_takes_the_transaction_back() {
    let mut s = session();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    let r = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5, "appearance": {"fill": "not a colour"}}));
    assert!(r.is_err());
    assert!(s.transaction_broken());
    s.end_transaction();
    assert_eq!(objects(&s), 0);
}

#[test]
fn undo_inside_a_transaction_takes_back_what_it_did_so_far() {
    let mut s = session();
    s.execute("shape.ellipse", &rect(0.0)).unwrap();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    s.execute("shape.rectangle", &rect(10.0)).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(objects(&s), 1, "both rectangles, not the ellipse");
    s.execute("shape.rectangle", &rect(20.0)).unwrap();
    s.end_transaction();
    assert_eq!(objects(&s), 2);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(objects(&s), 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(objects(&s), 0, "then the ellipse");
    // Undo is available as soon as the transaction changed something, even with no history before.
    let mut s = session();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    s.end_transaction();
    assert_eq!(objects(&s), 0);
}

#[test]
fn each_document_gets_its_own_step() {
    let mut s = session();
    s.execute("file.new", &json!({"width": 100, "height": 100})).unwrap();
    s.begin_transaction("Batch");
    for i in 0..3 {
        s.in_document(Some(&json!(s.documents()[0].uid)), |s| s.execute("shape.rectangle", &rect(i as f64)).unwrap()).unwrap();
        s.execute("shape.ellipse", &rect(i as f64)).unwrap();
    }
    s.end_transaction();
    for st in s.documents() {
        assert_eq!(st.history.undo.len(), 1);
        assert_eq!(st.doc.layers[0].children().unwrap().len(), 3);
    }
}

#[test]
fn a_command_batch_inside_a_transaction_is_part_of_its_step() {
    let mut s = session();
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    let steps = json!([{"command": "shape.rectangle", "params": rect(10.0)}, {"command": "shape.ellipse", "params": rect(20.0)}]);
    s.execute("command.batch", &json!({"commands": steps})).unwrap();
    s.execute("shape.rectangle", &rect(30.0)).unwrap();
    s.end_transaction();
    assert_eq!((objects(&s), undo_depth(&s)), (4, 1));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(objects(&s), 0);
}

#[test]
fn edits_in_a_transaction_copy_the_layer_once() {
    let mut s = session();
    for i in 0..50 {
        s.execute("shape.rectangle", &rect(i as f64)).unwrap();
    }
    s.begin_transaction("Batch");
    s.execute("shape.rectangle", &rect(0.0)).unwrap();
    let layer = Arc::as_ptr(&s.doc().unwrap().doc.layers[0]);
    for i in 0..50 {
        s.execute("path.create", &json!({"d": format!("M{i} 0 L{i} 10 Z"), "appearance": {"fill": "#123456", "stroke": null}})).unwrap();
        assert_eq!(Arc::as_ptr(&s.doc().unwrap().doc.layers[0]), layer, "the layer was copied again");
    }
    s.end_transaction();
    assert_eq!(objects(&s), 101);
}
