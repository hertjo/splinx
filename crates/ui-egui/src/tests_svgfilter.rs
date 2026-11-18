//! Effect › SVG Filters: the submenu lists the default filters and Apply SVG Filter… opens a dialog
//! with the filter, its scale and its code, previewing live.

use serde_json::json;
use splinx_engine::Session;

use crate::{SplinxApp, dialogs, menus, tests_labels::painted_text};

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
    app
}

fn effects(app: &SplinxApp) -> Vec<splinx_doc::Effect> {
    let st = app.session.active().unwrap();
    st.doc.node(st.selection.objects[0]).unwrap().appearance.effects.clone()
}

#[test]
fn the_submenu_lists_the_defaults_and_applies_them() {
    let tree = menus::menu_tree();
    let effect = format!("{:?}", tree.iter().find(|(t, _)| *t == "Effect").unwrap().1);
    for label in ["SVG Filters", "Apply SVG Filter…", "Import SVG Filter…", "Drop Shadow", "Bevel", "Rough Edges", "Hue Shift"] {
        assert!(effect.contains(label), "{label}");
    }
    assert!(!effect.contains("Todo(\"Apply SVG Filter…\")"), "the item works");
    let mut app = app();
    app.run("svgFilter.apply", json!({"name": "Bevel"})).unwrap();
    assert_eq!(effects(&app)[0].params["name"], "Bevel");
}

#[test]
fn the_dialog_picks_a_filter_shows_its_code_and_previews() {
    let mut app = app();
    app.run("effect.dialog", json!({"effect": "svg.filter"})).unwrap();
    let text = painted_text(&mut app, |app, ui| dialogs::show(app, ui.ctx()));
    for s in ["Filter", "Scale", "Code", "Preview"] {
        assert!(text.lines().any(|l| l == s), "{s} in {text}");
    }
    assert!(text.contains("feGaussianBlur"), "the default's code: {text}");
    assert!(app.session.in_interaction(), "the preview runs");
    let d = app.ui.dialog.as_mut().unwrap();
    d.fields.insert("name".into(), json!("Mine"));
    d.fields.insert("xml".into(), json!("<filter id=\"Mine\"><feOffset dx=\"4\"/></filter>"));
    painted_text(&mut app, |app, ui| dialogs::show(app, ui.ctx()));
    let before = app.session.doc().unwrap().history.undo.len();
    dialogs::confirm(&mut app).unwrap();
    assert_eq!(app.session.doc().unwrap().history.undo.len(), before + 1, "one undo step");
    let fx = effects(&app);
    assert_eq!((fx.len(), fx[0].params["name"].as_str()), (1, Some("Mine")));
    // Broken code is named in the dialog and not previewed.
    app.run("effect.dialog", json!({"effect": "svg.filter", "index": 0})).unwrap();
    app.ui.dialog.as_mut().unwrap().fields.insert("xml".into(), json!("<filter>"));
    let text = painted_text(&mut app, |app, ui| dialogs::show(app, ui.ctx()));
    assert!(text.contains("not valid XML"), "{text}");
}
