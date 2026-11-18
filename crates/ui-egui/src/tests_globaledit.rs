//! Select › Start Global Edit in the UI: the menu item turns into Stop Global Edit while it is on.

use serde_json::json;
use splinx_engine::Session;

use crate::{SplinxApp, menus};

#[test]
fn the_select_menu_starts_and_stops_global_edit() {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
    let a = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 40, "height": 20})).unwrap()["id"].as_u64().unwrap();
    app.run("shape.rectangle", json!({"x": 150, "y": 100, "width": 40, "height": 20})).unwrap();
    app.run("select.set", json!({"ids": [a]})).unwrap();
    assert_eq!(menus::dynamic_label(&app, "select.globalEdit", "Start Global Edit"), "Start Global Edit");
    assert!(menus::enabled(&app, "select.globalEdit"));
    app.run("select.globalEdit", json!({})).unwrap();
    assert_eq!(menus::dynamic_label(&app, "select.globalEdit", "Start Global Edit"), "Stop Global Edit");
    // The copy is outlined in orange on the canvas.
    let view = app.view_info();
    let orange = app.session.overlays(view).iter().filter(|o| matches!(o, splinx_tools::Overlay::Path { color: [232, 89, 12], .. })).count();
    assert_eq!(orange, 1);
    app.run("select.globalEdit", json!({})).unwrap();
    assert_eq!(menus::dynamic_label(&app, "select.globalEdit", "Start Global Edit"), "Start Global Edit");
}
