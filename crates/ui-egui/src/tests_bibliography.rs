//! Citations in the app: the Insert Citation dialog, the Bibliography panel and the Paragraph
//! panel's list buttons, drawn in an offscreen window and clicked as a user would.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use splinx_doc::{NodeId, NodeKind};

use crate::SplinxApp;

const BIB: &str = r#"
@article{smith2021, author = {Smith, Jane and M{\"u}ller, J{\"o}rg and Lee, Kim}, title = {Diffusion models for protein design},
  journal = {Nature}, year = 2021, volume = 600, pages = {123--130}}
@book{knuth1984, author = {Knuth, Donald E.}, title = {The {\TeX}book}, publisher = {Addison-Wesley}, year = 1984}
"#;

/// A document with the two works and a text object (selected) → (app, text id).
fn app() -> (SplinxApp, u64) {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app.run("bib.import", json!({"text": BIB})).unwrap();
    let id = app.run("text.create", json!({"x": 20, "y": 60, "text": "As shown "})).unwrap()["id"].as_u64().unwrap();
    app.run("select.set", json!({"ids": [id]})).unwrap();
    (app, id)
}

fn text(app: &SplinxApp, id: u64) -> String {
    match &app.session.active().unwrap().doc.node(NodeId(id)).unwrap().kind {
        NodeKind::Text(t) => t.plain_text(),
        _ => panic!("not text"),
    }
}

fn harness(app: SplinxApp, draw: fn(&mut SplinxApp, &mut egui::Ui)) -> Harness<'static, SplinxApp> {
    let mut fonts = false;
    let mut h = Harness::builder().with_size(vec2(900.0, 760.0)).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            if !fonts {
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            draw(app, ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn dialogs(app: &mut SplinxApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    crate::dialogs::show(app, &ctx);
}

#[test]
fn insert_citation_dialog_searches_ticks_and_cites() {
    let (mut app, id) = app();
    let r = app.run("ui.insertCitation", json!({})).unwrap();
    assert_eq!(r, json!({"dialog": "insertCitation"}));
    let mut h = harness(app, dialogs);
    let painted = crate::tests_labels::painted_text(h.state_mut(), dialogs);
    for label in ["Insert Citation", "Smith et al. (2021)", "Knuth (1984)", "Diffusion models for protein design", "Insert"] {
        assert!(painted.contains(label), "{label}: {painted}");
    }
    // Search narrows the list.
    h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("query".into(), json!("knuth"));
    h.run_steps(2);
    assert!(h.query_by_label_contains("Smith et al.").is_none());
    h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("query".into(), json!(""));
    h.run_steps(2);
    // Tick Knuth, then Smith: cited in that order, previewed as the style sets it.
    h.get_by_label_contains("Knuth (1984)").click();
    h.run_steps(2);
    h.get_by_label_contains("Smith et al. (2021)").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.dialog.as_ref().unwrap().fields["keys"], json!(["knuth1984", "smith2021"]));
    let painted = crate::tests_labels::painted_text(h.state_mut(), dialogs);
    assert!(painted.contains("Cites: [1,2]"), "{painted}");
    h.get_by_label("Insert").click();
    h.run_steps(2);
    assert!(h.state().ui.dialog.is_none());
    assert_eq!(text(h.state(), id), "As shown [1,2]");
}

#[test]
fn insert_citation_needs_text_and_offers_imports_on_an_empty_bibliography() {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    assert!(app.run("ui.insertCitation", json!({})).is_err(), "no text to cite in");
    let id = app.run("text.create", json!({"x": 20, "y": 60, "text": "x"})).unwrap()["id"].as_u64().unwrap();
    app.run("select.set", json!({"ids": [id]})).unwrap();
    app.run("ui.insertCitation", json!({})).unwrap();
    let mut h = harness(app, dialogs);
    let painted = crate::tests_labels::painted_text(h.state_mut(), dialogs);
    assert!(painted.contains("The bibliography has no works yet."), "{painted}");
    h.get_by_label("Add by DOI…").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.dialog.as_ref().unwrap().kind, "addDoi");
    let painted = crate::tests_labels::painted_text(h.state_mut(), dialogs);
    assert!(painted.contains("doi.org"), "the dialog says it asks doi.org: {painted}");
}

fn panel(app: &mut SplinxApp, ui: &mut egui::Ui) {
    crate::panels::bibliography::show(app, ui);
}

#[test]
fn bibliography_panel_lists_works_marks_cited_and_edits() {
    let (mut app, id) = app();
    app.run("text.insertCitation", json!({"id": id, "keys": ["knuth1984"]})).unwrap();
    let mut h = harness(app, panel);
    let painted = crate::tests_labels::painted_text(h.state_mut(), panel);
    for label in ["Numeric (Vancouver)", "By first citation", "Smith et al. (2021)", "Knuth (1984)", "Import…", "Paste…", "Add by DOI…"] {
        assert!(painted.contains(label), "{label}: {painted}");
    }
    // The cited work carries its number.
    assert!(painted.contains("[1]"), "{painted}");
    // Choosing a work shows its fields; New adds one to fill in; Delete removes it.
    h.get_by_label_contains("Smith et al. (2021)").click();
    h.run_steps(2);
    let painted = crate::tests_labels::painted_text(h.state_mut(), panel);
    assert!(painted.contains("Diffusion models for protein design") && painted.contains("Müller, Jörg"), "{painted}");
    h.get_by_label("New work").click();
    h.run_steps(2);
    let list = h.state_mut().run("bib.list", json!({})).unwrap();
    assert_eq!(list["total"], 3);
    h.get_by_label("Delete work").click();
    h.run_steps(2);
    assert_eq!(h.state_mut().run("bib.list", json!({})).unwrap()["total"], 2);
    // Another style relabels the citation.
    h.state_mut().run("bib.setStyle", json!({"style": "apa"})).unwrap();
    h.run_steps(2);
    let painted = crate::tests_labels::painted_text(h.state_mut(), panel);
    assert!(painted.contains("Author–date (APA)"), "{painted}");
    assert_eq!(text(h.state(), id), "As shown (Knuth, 1984)");
}

fn paragraph(app: &mut SplinxApp, ui: &mut egui::Ui) {
    crate::panels::paragraph::show(app, ui);
}

fn list(app: &SplinxApp, id: u64) -> Option<Value> {
    match &app.session.active().unwrap().doc.node(NodeId(id)).unwrap().kind {
        NodeKind::Text(t) => t.para.list.as_ref().map(|l| serde_json::to_value(l).unwrap()),
        _ => None,
    }
}

#[test]
fn paragraph_list_buttons_make_lists_and_nest_items() {
    let (mut app, _) = app();
    let id = app.run("text.create", json!({"x": 20, "y": 120, "text": "One\nTwo"})).unwrap()["id"].as_u64().unwrap();
    app.run("select.set", json!({"ids": [id]})).unwrap();
    let mut h = harness(app, paragraph);
    assert!(list(h.state(), id).is_none());
    h.get_by_label("Bulleted list").click();
    h.run_steps(2);
    assert_eq!(list(h.state(), id).unwrap()["kind"], "bullet");
    let painted = crate::tests_labels::painted_text(h.state_mut(), paragraph);
    assert!(painted.contains("Bullet") && painted.contains("•"), "{painted}");
    h.get_by_label("Numbered list").click();
    h.run_steps(2);
    assert_eq!(list(h.state(), id).unwrap()["kind"], "number");
    let painted = crate::tests_labels::painted_text(h.state_mut(), paragraph);
    assert!(painted.contains("Continue numbering") && painted.contains("1."), "{painted}");
    // Levels: every paragraph of the selected text one deeper, and back.
    h.get_by_label_contains("Increase list level").click();
    h.run_steps(2);
    assert_eq!(text(h.state(), id), "\tOne\n\tTwo");
    h.get_by_label("Decrease list level").click();
    h.run_steps(2);
    assert_eq!(text(h.state(), id), "One\nTwo");
    // Clicking the lit button again ends the list.
    h.get_by_label("Numbered list").click();
    h.run_steps(2);
    assert!(list(h.state(), id).is_none());
}
