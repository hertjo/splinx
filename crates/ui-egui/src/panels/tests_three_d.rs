//! Headless frames of the 3D and Materials panel: dragging the trackball turns the object, dragging
//! the light ball moves the light, the kind tabs switch the effect keeping the view.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use serde_json::{Value, json};
use splinx_engine::Session;

use super::*;

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    run(&mut app, "file.new", json!({"width": 300, "height": 300}));
    run(&mut app, "shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 60}));
    run(&mut app, "effect.apply", json!({"effect": "threeD.extrude"}));
    app
}

fn run(app: &mut SplinxApp, id: &str, p: Value) -> Value {
    app.session.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn params(app: &SplinxApp) -> (String, Value) {
    let n = first_selected(app).expect("selected");
    let e = n.appearance.effects.last().expect("a 3D effect").clone();
    (e.id, e.params)
}

fn frame(ctx: &egui::Context, app: &mut SplinxApp, events: Vec<Event>) -> Vec<(String, Pos2)> {
    fn texts(s: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(280.0, 1800.0))), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| three_d::show(app, ui));
    out.textures_delta.clear();
    let mut v = vec![];
    out.shapes.iter().for_each(|c| texts(&c.shape, &mut v));
    v
}

fn at(texts: &[(String, Pos2)], s: &str) -> Pos2 {
    texts.iter().find(|(t, _)| t.eq_ignore_ascii_case(s)).unwrap_or_else(|| panic!("`{s}` not drawn: {texts:?}")).1
}

/// Press at `from`, move to `to` over several frames, release.
fn drag(ctx: &egui::Context, app: &mut SplinxApp, from: Pos2, to: Pos2) {
    let b = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(ctx, app, vec![Event::PointerMoved(from), b(from, true)]);
    for i in 1..=6 {
        frame(ctx, app, vec![Event::PointerMoved(from + (to - from) * (i as f32 / 6.0))]);
    }
    frame(ctx, app, vec![b(to, false)]);
    frame(ctx, app, vec![]);
}

#[test]
fn trackball_light_and_kind_tabs_edit_the_effect() {
    let mut app = app();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let texts = frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    // the trackball sits between the Rotation header and the X field, centred in the panel
    let (head, x) = (at(&texts, "Rotation"), at(&texts, "X"));
    let ball = Pos2::new(140.0, (head.y + x.y) / 2.0);
    let undo_before = app.session.doc().map(|d| d.history.undo.len()).unwrap_or(0);
    drag(&ctx, &mut app, ball, ball + vec2(40.0, 0.0));
    let (_, p) = params(&app);
    let y = p["rotateY"].as_f64().unwrap();
    assert!(y > -26.0 + 10.0, "dragging right turns about Y: {p}");
    assert_eq!(app.session.doc().map(|d| d.history.undo.len()).unwrap_or(0), undo_before + 1, "one undo step per drag");
    // the light ball sits between the Lighting header and the Light field
    let texts = frame(&ctx, &mut app, vec![]);
    let (head, light) = (at(&texts, "Lighting"), at(&texts, "Light"));
    let centre = Pos2::new(140.0, (head.y + light.y) / 2.0);
    drag(&ctx, &mut app, centre + vec2(-20.0, -20.0), centre + vec2(30.0, 0.0));
    let (_, p) = params(&app);
    let a = p["lightAngle"].as_f64().unwrap();
    assert!(!(100.0..=160.0).contains(&a), "the light moved to the right: {p}");
    // switching to Inflate keeps the view
    let texts = frame(&ctx, &mut app, vec![]);
    let tab = at(&texts, "Inflate");
    let b = |pressed| Event::PointerButton { pos: tab, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&ctx, &mut app, vec![Event::PointerMoved(tab), b(true)]);
    frame(&ctx, &mut app, vec![b(false)]);
    frame(&ctx, &mut app, vec![]);
    let (id, q) = params(&app);
    assert_eq!(id, "threeD.inflate");
    assert_eq!(q["rotateY"], p["rotateY"]);
    assert_eq!(q["lightAngle"], p["lightAngle"]);
}

#[test]
fn the_uv_map_panel_draws_the_islands_of_the_selected_solid() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut app = app();
    let shapes = |ctx: &egui::Context, app: &mut SplinxApp| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| uv_map::show(app, ui));
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, texts: &mut Vec<String>, lines: &mut usize) {
            match s {
                egui::Shape::Text(t) => texts.push(t.galley.text().to_string()),
                // the map itself: a rendered image
                egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => *lines += 1,
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts, lines)),
                _ => {}
            }
        }
        let (mut texts, mut lines) = (vec![], 0);
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts, &mut lines));
        (texts, lines)
    };
    let (texts, lines) = shapes(&ctx, &mut app);
    // the extruded rectangle: its three islands labelled over the rendered map
    assert!(["Front", "Back", "Sides"].iter().all(|l| texts.iter().any(|t| t == l)), "{texts:?}");
    assert_eq!(lines, 1);
    // a scene: its solids as tabs, the first one's UV map shown
    run(&mut app, "shape.ellipse", json!({"x": 20, "y": 20, "width": 40, "height": 40}));
    run(&mut app, "effect.apply", json!({"effect": "threeD.revolve"}));
    run(&mut app, "select.all", json!({}));
    run(&mut app, "object.group", json!({}));
    run(&mut app, "effect.apply", json!({"effect": "threeD.scene"}));
    let (texts, lines) = shapes(&ctx, &mut app);
    assert!(texts.iter().any(|t| t == "Extrude 1") && texts.iter().any(|t| t == "Revolve 2"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Front") && lines == 1, "{texts:?}");
    // nothing 3D selected: a hint instead
    run(&mut app, "select.none", json!({}));
    let (texts, _) = shapes(&ctx, &mut app);
    assert!(texts.iter().any(|t| t.contains("Select a 3D solid")), "{texts:?}");
}

#[test]
fn the_uv_map_lays_front_and_back_on_top_and_the_sides_below() {
    let mut app = app();
    run(
        &mut app,
        "effect.setParams",
        json!({"index": 0, "item": null, "params": {"maps": [{"island": "front", "art": [{"d": "M 110 110 L 150 110 L 150 140 Z", "fill": "#ff0000"}]}]}}),
    );
    let n = first_selected(&app).unwrap();
    let map = splinx_effects::uv_map(&n).unwrap();
    assert_eq!(map.art.len(), 1, "the mapped art comes with the map");
    let placed = uv_map::layout_for_tests(&map, 400.0, 300.0).unwrap();
    let at = |i| placed.iter().find(|p| p.0 == i).unwrap().2;
    let (front, back, sides) = (at(splinx_three::Island::Front), at(splinx_three::Island::Back), at(splinx_three::Island::Sides));
    assert_eq!(front[1], back[1]);
    assert!(back[0] > front[0] && sides[1] > front[1], "{front:?} {back:?} {sides:?}");
    // the whole fits the view
    let doc = uv_map::doc_for_tests(&map, &placed, 400.0, 300.0);
    let b = doc.layers[0].visual_bounds().unwrap();
    assert!(b.x0 >= 0.0 && b.y0 >= 0.0 && b.x1 <= 400.0 && b.y1 <= 300.0, "{b:?}");
}

#[test]
fn an_environment_shows_the_lights_inactive_and_keep_lights_brings_them_back() {
    let mut app = app();
    run(&mut app, "effect.setParams", json!({"index": 0, "item": null, "params": {"render": "raytraced", "environment": {"preset": "studio"}}}));
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    at(&texts, "Lit by the environment: the lights are off.");
    // dragging the (inactive) light ball changes nothing
    let (head, light) = (at(&texts, "Lighting"), at(&texts, "Light"));
    let before = params(&app).1;
    let centre = Pos2::new(140.0, (head.y + light.y) / 2.0);
    drag(&ctx, &mut app, centre + vec2(-20.0, -20.0), centre + vec2(30.0, 0.0));
    assert_eq!(params(&app).1["lightAngle"], before["lightAngle"], "the light didn't move");
    // Keep lights: the lights are back, and the note gone
    let texts = frame(&ctx, &mut app, vec![]);
    let keep = at(&texts, "Keep lights");
    let b = |pressed| Event::PointerButton { pos: keep, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&ctx, &mut app, vec![Event::PointerMoved(keep), b(true)]);
    frame(&ctx, &mut app, vec![b(false)]);
    assert_eq!(params(&app).1["environment"]["keepLights"], true);
    let texts = frame(&ctx, &mut app, vec![]);
    assert!(!texts.iter().any(|(t, _)| t.starts_with("Lit by the environment")), "{texts:?}");
}

#[test]
fn a_plane_shows_its_render_and_lights_only_when_ray_traced() {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    run(&mut app, "file.new", json!({"width": 300, "height": 300}));
    run(&mut app, "shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 60}));
    run(&mut app, "effect.apply", json!({"effect": "threeD.rotate"}));
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    let has = |texts: &[(String, Pos2)], s: &str| texts.iter().any(|(t, _)| t.eq_ignore_ascii_case(s));
    assert!(has(&texts, "Render") && has(&texts, "Export 3D…"), "{texts:?}");
    assert!(!has(&texts, "Lighting"), "a vector plane has no light to set");
    run(&mut app, "effect.setParams", json!({"index": 0, "item": null, "params": {"render": "raytraced"}}));
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    assert!(has(&texts, "Lighting") && has(&texts, "Material"), "{texts:?}");
}

#[test]
fn a_preset_picked_in_the_panel_gives_the_solid_its_material() {
    let mut app = app();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    // a fresh solid matches no preset
    assert!(texts.iter().any(|(t, _)| t == "Custom"), "{texts:?}");
    app.run("threeD.applyMaterial", json!({"preset": "oak"})).unwrap();
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    assert!(texts.iter().any(|(t, _)| t == "Oak"), "the panel names the preset: {texts:?}");
    assert_eq!(params(&app).1["detail"]["pattern"], "wood");
}

#[test]
fn several_solids_combine_into_one_and_the_scene_switches_its_boolean() {
    let click = |ctx: &egui::Context, app: &mut SplinxApp, label: &str| {
        let texts = frame(ctx, app, vec![]);
        let p = at(&texts, label);
        let b = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(ctx, app, vec![Event::PointerMoved(p), b(true)]);
        frame(ctx, app, vec![b(false)]);
        frame(ctx, app, vec![]);
    };
    let mut app = app();
    run(&mut app, "shape.rectangle", json!({"x": 130, "y": 90, "width": 30, "height": 100}));
    run(&mut app, "effect.apply", json!({"effect": "threeD.extrude", "params": {"depth": 120, "offsetZ": 40}}));
    run(&mut app, "select.all", json!({}));
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    click(&ctx, &mut app, "Subtract");
    let (id, p) = params(&app);
    assert_eq!(id, "threeD.scene");
    assert_eq!(p["boolean"], "subtract");
    // the scene's Combine tabs switch it
    click(&ctx, &mut app, "Union");
    assert_eq!(params(&app).1["boolean"], "union");
    click(&ctx, &mut app, "Separate");
    assert!(params(&app).1.get("boolean").is_none());
}

fn click(ctx: &egui::Context, app: &mut SplinxApp, pos: Pos2) {
    let b = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(ctx, app, vec![Event::PointerMoved(pos)]);
    frame(ctx, app, vec![b(true)]);
    frame(ctx, app, vec![b(false)]);
    frame(ctx, app, vec![]);
}

/// Render › Wireframe shows the wireframe rows (Edges, Hidden, Line Weight) and Expand as Wireframes, which turns
/// the solid into plain stroked paths in one undo step; Cast shadows shows where the shadow falls.
#[test]
fn wireframe_rows_and_expand_as_wireframes() {
    let mut app = app();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let texts = frame(&ctx, &mut app, vec![]);
    assert!(!texts.iter().any(|(t, _)| t == "Expand as Wireframes"), "vector: no wireframe rows");
    run(&mut app, "effect.setParams", json!({"index": 0, "params": {"render": "wireframe", "wireHidden": "dash", "shadow": true}}));
    let texts = frame(&ctx, &mut app, vec![]);
    for label in ["Edges", "Hidden", "Line Weight", "Dashed", "Position", "Distance", "Bounds", "Light softness"] {
        at(&texts, label);
    }
    // the live wireframe draws stroked edges only
    let n = first_selected(&app).unwrap();
    let art = splinx_effects::three_d_art(&n).expect("wireframe art");
    let names: Vec<_> = art.children().unwrap().iter().map(|c| c.name.clone().unwrap_or_default()).collect();
    assert_eq!(names, ["Hidden edges", "Edges"]);
    let id = n.id;
    let undo = app.session.doc().map(|d| d.history.undo.len()).unwrap_or(0);
    click(&ctx, &mut app, at(&texts, "Expand as Wireframes"));
    let n = app.session.doc().unwrap().doc.node(id).unwrap().clone();
    assert!(n.appearance.effects.is_empty(), "plain paths now");
    assert_eq!(app.session.doc().map(|d| d.history.undo.len()).unwrap_or(0), undo + 1, "one undo step");
}

/// Map Art: a document symbol picked under Map Art is printed onto the chosen faces; the mapped art shows with
/// its Scale, and the bin takes it off again.
#[test]
fn map_art_maps_a_symbol_and_takes_it_off() {
    let mut app = app();
    let solid = first_selected(&app).unwrap().id;
    run(&mut app, "shape.rectangle", json!({"x": 10, "y": 10, "width": 20, "height": 20}));
    run(&mut app, "symbol.new", json!({"name": "Mark"}));
    run(&mut app, "select.set", json!({"ids": [solid.0]}));
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let texts = frame(&ctx, &mut app, vec![]);
    for label in ["MAP ART", "Faces", "Front", "Symbol"] {
        at(&texts, label);
    }
    // what picking Mark from the Symbol list runs
    app.run("threeD.mapArt", json!({"symbol": "Mark", "island": "sides"})).unwrap();
    let texts = frame(&ctx, &mut app, vec![]);
    at(&texts, "Art on Sides");
    at(&texts, "Scale");
    let (_, p) = params(&app);
    assert_eq!(p["maps"][0]["island"], "sides");
    // the bin sits at the end of the "Art on Sides" row
    let row = at(&texts, "Art on Sides");
    click(&ctx, &mut app, Pos2::new(row.x + 50.0, row.y));
    let (_, p) = params(&app);
    assert_eq!(p["maps"].as_array().map(Vec::len), Some(0), "{p}");
}

#[test]
fn the_3d_menu_items_switch_the_kind_and_materials_opens_the_material_rows() {
    let mut app = app();
    // every item of Effect › 3D and Materials runs a command (no placeholders), Materials… last
    let menu: Vec<_> = crate::menus::menu_entries(&app)
        .into_iter()
        .filter(|e| e.path.last().is_some_and(|p| p == "3D and Materials") && e.path[0] == "Effect")
        .collect();
    let labels: Vec<&str> = menu.iter().map(|e| e.label.as_str()).collect();
    assert!(menu.iter().all(|e| e.command.is_some()), "{labels:?}");
    for want in ["Extrude & Bevel…", "Revolve…", "Inflate…", "Rotate…", "Materials…"] {
        assert!(labels.contains(&want), "{want} missing: {labels:?}");
    }
    assert_eq!(labels.last(), Some(&"Materials…"));
    // Revolve… on an extruded object: the same one 3D effect, now a revolve, turned as it was
    run(&mut app, "effect.setParams", json!({"index": 0, "params": {"rotateX": -50}}));
    app.run("effect.dialog", json!({"effect": "threeD.revolve"})).unwrap();
    let n = first_selected(&app).unwrap();
    assert_eq!(n.appearance.effects.len(), 1, "no second 3D effect stacked");
    let (id, p) = params(&app);
    assert_eq!((id.as_str(), p["rotateX"].as_f64()), ("threeD.revolve", Some(-50.0)));
    // Materials… on flat art: a ray-traced plane, the panel open, scrolled to the material once
    run(&mut app, "shape.ellipse", json!({"x": 20, "y": 20, "width": 60, "height": 60}));
    app.run("threeD.materials", json!({})).unwrap();
    let (id, p) = params(&app);
    assert_eq!((id.as_str(), p["render"].as_str()), ("threeD.rotate", Some("raytraced")));
    assert!(app.ui.three_d_materials);
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let texts = frame(&ctx, &mut app, vec![]);
    at(&texts, "Preset");
    assert!(!app.ui.three_d_materials, "the scroll request is used once");
}
