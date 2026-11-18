//! Headless frames of brush and symbol libraries in the library panel: a click on a brush adds and
//! applies it, a click on a symbol adds it and places an instance; the Window menu lists the
//! built-in libraries and library files open in the panel.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use serde_json::json;
use splinx_engine::Session;

use super::brush_symbol_libraries::{BrushLibraries, SymbolLibraries};
use super::library_panel::{self, LibraryKind};
use crate::SplinxApp;

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
    app
}

fn frame(ctx: &egui::Context, events: Vec<Event>, time: f64, mut draw: impl FnMut(&mut egui::Ui)) {
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0)));
    let input = egui::RawInput { events, time: Some(time), screen_rect, ..Default::default() };
    let mut out = ctx.run_ui(input, &mut draw);
    out.textures_delta.clear();
}

fn click<K: LibraryKind>(app: &mut SplinxApp, ctx: &egui::Context, name: &str) {
    for t in [0.0, 0.25] {
        frame(ctx, vec![], t, |ui| library_panel::show_window(app, ui.ctx()));
    }
    let at = ctx.read_response(library_panel::tile_id::<K>(name)).unwrap_or_else(|| panic!("no tile for {name}")).rect.center();
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(ctx, vec![Event::PointerMoved(at), button(true), button(false)], 0.5, |ui| library_panel::show_window(app, ui.ctx()));
}

#[test]
fn clicking_a_library_brush_adds_and_applies_it() {
    let mut app = app();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let p = app.run("path.create", json!({"anchors": [{"x": 10, "y": 10}, {"x": 150, "y": 60}]})).unwrap()["id"].as_u64().unwrap();
    app.run("select.set", json!({"ids": [p]})).unwrap();
    app.run("window.brushLibrary", json!({"library": "Science Lines"})).unwrap();
    assert_eq!(app.ui.library_panel.as_ref().map(|o| (o.kind.as_str(), o.id.as_str())), Some(("brushes", "science-lines")));
    click::<BrushLibraries>(&mut app, &ctx, "Spring");
    let n = app.session.doc().unwrap().doc.node(splinx_doc::NodeId(p)).unwrap().clone();
    assert_eq!(n.appearance.stroke().and_then(|s| s.brush.clone()).as_deref(), Some("Spring"));
}

#[test]
fn clicking_a_library_symbol_adds_it_and_places_an_instance() {
    let mut app = app();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    app.run("window.symbolLibrary", json!({"library": "lab-equipment"})).unwrap();
    click::<SymbolLibraries>(&mut app, &ctx, "Beaker");
    let d = &app.session.doc().unwrap().doc;
    assert!(d.symbols.iter().any(|s| s.name == "Beaker"));
    let sel = app.session.doc().unwrap().selection.objects.clone();
    assert!(matches!(d.node(sel[0]).unwrap().kind, splinx_doc::NodeKind::SymbolInstance { .. }));
}

#[test]
fn the_window_menu_lists_the_libraries_and_library_files_open_in_the_panel() {
    let items = super::brush_symbol_libraries::symbol_window_menu();
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|i| match i {
            crate::menus::Item::Cmd(l, ..) => Some(*l),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"Circuit Elements") && labels.contains(&"Other Library…") && labels.contains(&"Save Symbol Library…"));
    let mut app = app();
    let r = app.run("symbol.addFromLibrary", json!({"library": "annotations", "name": "Scale Bar"})).unwrap();
    assert_eq!(r["added"], json!(["Scale Bar"]));
    let data = app.run("symbol.saveLibrary", json!({"name": "Mine"})).unwrap()["data"].as_str().unwrap().to_string();
    crate::io::open_bytes(&mut app, "Mine.sxsymbols", data.as_bytes(), None).unwrap();
    assert_eq!(app.ui.library_panel.as_ref().map(|o| o.kind.as_str()), Some("symbols"));
    let data = app.run("brush.saveLibrary", json!({"name": "Mine"})).unwrap()["data"].as_str().unwrap().to_string();
    crate::io::open_bytes(&mut app, "Mine.sxbrushes", data.as_bytes(), None).unwrap();
    assert_eq!(app.ui.library_panel.as_ref().map(|o| o.kind.as_str()), Some("brushes"));
    // Save Brush Library opens its dialog.
    app.run("ui.saveBrushLibrary", json!({})).unwrap();
    assert_eq!(app.ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(crate::dialogs::save_brush_symbol_library::BRUSHES));
}
