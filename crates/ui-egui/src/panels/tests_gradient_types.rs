//! Headless frames of the Gradient panel's conic and diamond types, Method, Spread and Repeats.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use serde_json::{Value, json};
use splinx_color::{GradientKind, GradientMethod, GradientPaint, GradientSpread, Paint};
use splinx_engine::Session;

use super::*;

/// A selected rectangle with a conic fill.
fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    run(&mut app, "file.new", json!({"width": 300, "height": 300}));
    run(&mut app, "shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 100}));
    run(&mut app, "paint.editGradient", json!({"kind": "conic"}));
    app
}

fn run(app: &mut SplinxApp, id: &str, p: Value) -> Value {
    app.session.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn fill(app: &SplinxApp) -> GradientPaint {
    match current_paints(app).0 {
        Paint::Gradient(g) => *g,
        p => panic!("expected a gradient fill, got {p:?}"),
    }
}

/// One frame of the panel with `events`: the texts drawn and their centres.
fn frame(ctx: &egui::Context, app: &mut SplinxApp, events: Vec<Event>) -> Vec<(String, Pos2)> {
    fn texts(s: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(280.0, 600.0))), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| gradient::show(app, ui));
    out.textures_delta.clear();
    let mut v = vec![];
    out.shapes.iter().for_each(|c| texts(&c.shape, &mut v));
    v
}

fn at(texts: &[(String, Pos2)], s: &str) -> Pos2 {
    texts.iter().find(|(t, _)| t == s).unwrap_or_else(|| panic!("`{s}` not drawn: {texts:?}")).1
}

fn click(ctx: &egui::Context, app: &mut SplinxApp, pos: Pos2) -> Vec<(String, Pos2)> {
    let b = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(ctx, app, vec![Event::PointerMoved(pos), b(true)]);
    frame(ctx, app, vec![b(false)]);
    frame(ctx, app, vec![])
}

#[test]
fn method_and_spread_menus_and_the_repeats_field_edit_the_gradient() {
    let mut app = app();
    let ctx = egui::Context::default();
    let texts = frame(&ctx, &mut app, vec![]);
    for label in ["Method:", "Spread:", "Repeats:", "Classic", "Pad"] {
        at(&texts, label);
    }
    // The Method menu lists every method; picking one sets it.
    let texts = click(&ctx, &mut app, at(&texts, "Classic"));
    click(&ctx, &mut app, at(&texts, "Hue Clockwise"));
    assert_eq!(fill(&app).gradient.method, GradientMethod::HueClockwise);
    let texts = frame(&ctx, &mut app, vec![]);
    let texts = click(&ctx, &mut app, at(&texts, "Pad"));
    click(&ctx, &mut app, at(&texts, "Reflect"));
    assert_eq!(fill(&app).gradient.spread, GradientSpread::Reflect);
    // Repeats: type a count into the field right of its label (showing 1).
    let texts = frame(&ctx, &mut app, vec![]);
    let label = at(&texts, "Repeats:");
    let field = texts
        .iter()
        .find(|(t, p)| t == "1" && p.x > label.x && (p.y - label.y).abs() < 6.0)
        .unwrap_or_else(|| panic!("no Repeats field: {texts:?}"))
        .1;
    click(&ctx, &mut app, field);
    let key = |k, modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers };
    frame(&ctx, &mut app, vec![key(Key::A, Modifiers::COMMAND), Event::Text("5".into())]);
    frame(&ctx, &mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    frame(&ctx, &mut app, vec![]);
    let g = fill(&app).gradient;
    assert_eq!((g.kind, g.repeats), (GradientKind::Conic, 5));
}

/// The Gradient panel on a conic colour wheel, as a picture for review. Ignored (renders on the GPU and writes
/// files): `SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib gradient_panel_picture -- --ignored`.
#[test]
#[ignore]
fn gradient_panel_picture() {
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let mut a = app();
        let stops = json!([{"offset": 0, "color": "#ff0000"}, {"offset": 0.5, "color": "#00ffff"}, {"offset": 1, "color": "#ff0000"}]);
        run(&mut a, "paint.editGradient", json!({"stops": stops, "method": "hue-counterclockwise", "spread": "reflect", "repeats": 2}));
        a.run("window.panel", json!({"panel": "gradient"})).unwrap();
        a.select_tool("gradient");
        crate::tests_gallery::shot(a, dark, &format!("{dir}/gradient-conic-{}.png", if dark { "dark" } else { "light" }));
    }
}
