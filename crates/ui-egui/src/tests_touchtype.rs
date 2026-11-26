//! The Touch Type tool in the app: a character's box shows while its text is selected and goes
//! when the text is deselected.

use serde_json::json;
use splinx_engine::Session;
use splinx_tools::{Overlay, PointerEvent, PointerKind};

use crate::SplinxApp;

#[test]
fn deselecting_hides_the_touch_type_box() {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 480, "height": 300})).unwrap();
    let id = app.run("text.create", json!({"x": 130, "y": 130, "text": "E = mc2", "size": 54})).unwrap()["id"].as_u64().unwrap();
    app.run("select.none", json!({})).unwrap();
    app.run("tool.select", json!({"tool": "touchType"})).unwrap();
    // A click into the 2 (the last character) picks it and selects the text.
    let info = app.run("type.touchInfo", json!({"id": id, "index": 6})).unwrap();
    let q = &info["characters"][0]["quad"];
    let (x, y) = ((q[0][0].as_f64().unwrap() + q[2][0].as_f64().unwrap()) / 2.0, (q[0][1].as_f64().unwrap() + q[2][1].as_f64().unwrap()) / 2.0);
    let view = app.view_info();
    app.session.pointer(&PointerEvent::new(PointerKind::Down, x, y), view).unwrap();
    app.session.pointer(&PointerEvent::new(PointerKind::Up, x, y), view).unwrap();
    let blue = |app: &mut SplinxApp| {
        let view = app.view_info();
        app.session.overlays(view).iter().filter(|o| matches!(o, Overlay::Path { color: [79, 128, 255], .. } | Overlay::Anchor { .. })).count()
    };
    assert_eq!(blue(&mut app), 4, "the box and three corner handles");
    app.run("select.none", json!({})).unwrap();
    assert_eq!(blue(&mut app), 0, "Select › Deselect leaves no box behind");
    // Selecting the text again shows the picked character's box again.
    app.run("select.set", json!({"ids": [id]})).unwrap();
    assert_eq!(blue(&mut app), 4);
}
