//! View › Check Layout: the menu item runs the engine's check, the panel lists the issues, the canvas outlines them,
//! a click selects an issue's objects and a fix takes it off the list.

use egui::{Event, PointerButton, Pos2, Rect, vec2};
use serde_json::json;
use splinx_engine::Session;

use crate::SplinxApp;

struct Window {
    app: SplinxApp,
    ctx: egui::Context,
    time: f64,
    texts: Vec<(String, Rect)>,
}

impl Window {
    fn new() -> Self {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("window.workspace", json!({"name": "Classic"})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut w = Self { app, ctx, time: 0.0, texts: vec![] };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 760.0)));
        let mut input = egui::RawInput { time: Some(self.time), events, screen_rect, ..Default::default() };
        self.app.raw_input_hook(&mut input);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, v: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        self.texts.clear();
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut self.texts));
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(vec![]);
        }
    }

    fn click(&mut self, at: Pos2) {
        let b = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![Event::PointerMoved(at), b(true)]);
        self.frame(vec![b(false)]);
        self.settle();
    }

    fn at(&self, text: &str) -> Pos2 {
        self.texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("{text:?} isn't drawn")).1.center()
    }

    fn drawn(&self, text: &str) -> Vec<Rect> {
        self.texts.iter().filter(|(t, _)| t == text).map(|(_, r)| *r).collect()
    }
}

/// A figure with two faults: two labels on top of each other, and a line through a third label.
fn faulty(w: &mut Window) -> (u64, u64) {
    let id = |v: serde_json::Value| v["id"].as_u64().unwrap();
    id(w.app.run("text.create", json!({"x": 60, "y": 80, "text": "Alpha", "size": 14})).unwrap());
    id(w.app.run("text.create", json!({"x": 66, "y": 84, "text": "Beta", "size": 14})).unwrap());
    let gamma = id(w.app.run("text.create", json!({"x": 200, "y": 180, "text": "Gamma", "size": 14})).unwrap());
    let line = id(w
        .app
        .run(
            "path.create",
            json!({"anchors": [{"x": 180, "y": 175}, {"x": 300, "y": 175}], "appearance": {"fill": null, "stroke": "#000000", "width": 1}}),
        )
        .unwrap());
    w.app.run("select.set", json!({"ids": []})).unwrap();
    w.settle();
    (gamma, line)
}

#[test]
fn view_check_layout_lists_outlines_and_selects_the_issues() {
    let mut w = Window::new();
    let (gamma, line) = faulty(&mut w);
    assert!(crate::menus::menu_entries(&w.app).iter().any(|e| e.path == ["View"] && e.label == "Check Layout" && e.enabled));
    // View › Check Layout.
    let view = w.at("View");
    w.click(view);
    let item = w.at("Check Layout");
    w.click(item);
    let c = &w.app.layout_check;
    assert!(c.open, "the menu item opened the panel");
    let kinds: Vec<&str> = c.issues.iter().map(|f| f.kind.as_str()).collect();
    assert_eq!(kinds, ["overlap", "crossed"]);
    // The panel: its title, the count and each issue's message.
    assert!(!w.drawn("Check Layout").is_empty() && !w.drawn("2 issues").is_empty());
    let crossed = w.app.layout_check.issues[1].clone();
    assert_eq!(crossed.ids, [gamma, line]);
    assert!(!w.drawn(&crossed.message).is_empty(), "{:?}", w.texts);
    // The overlay: each issue's number in a tab at its outline's top left on the canvas.
    let canvas = w.app.canvas_rect.unwrap();
    let xf = crate::canvas::Xf::new(canvas, w.app.view().unwrap());
    for (i, f) in w.app.layout_check.issues.clone().iter().enumerate() {
        let corner = xf.to_screen(splinx_geom::Point::new(f.bounds.x0, f.bounds.y0));
        let tab = w.drawn(&format!("{}", i + 1)).into_iter().filter(|r| canvas.contains(r.center())).find(|r| r.center().distance(corner) < 16.0);
        assert!(tab.is_some(), "issue {} has its tab at {corner:?}: {:?}", i + 1, w.drawn(&format!("{}", i + 1)));
    }
    // A click on an issue selects its objects.
    let row = w.at(&crossed.message);
    w.click(row);
    let mut sel: Vec<u64> = w.app.session.active().unwrap().selection.objects.iter().map(|i| i.0).collect();
    sel.sort();
    assert_eq!(sel, [gamma, line]);
    // Fixed (the line moved clear of the label), the issue leaves the list by itself.
    w.app.run("select.set", json!({"ids": [line]})).unwrap();
    w.app.run("object.move", json!({"dx": 0, "dy": 60})).unwrap();
    w.settle();
    let kinds: Vec<&str> = w.app.layout_check.issues.iter().map(|f| f.kind.as_str()).collect();
    assert_eq!(kinds, ["overlap"]);
    assert!(!w.drawn("1 issue").is_empty());
    // Closed, the panel and the outlines go.
    let b = w.app.layout_check.issues[0].bounds;
    let corner = xf.to_screen(splinx_geom::Point::new(b.x0, b.y0));
    let tab = |w: &Window| w.drawn("1").into_iter().any(|r| r.center().distance(corner) < 16.0);
    assert!(tab(&w) && !w.drawn("1 issue").is_empty());
    crate::layout_check::close(&mut w.app);
    w.settle();
    assert!(!w.app.layout_check.open && !tab(&w) && w.drawn("1 issue").is_empty());
}

#[test]
fn a_check_without_show_leaves_the_canvas_alone() {
    let mut w = Window::new();
    faulty(&mut w);
    let r = w.app.run("document.checkLayout", json!({"show": false})).unwrap();
    assert_eq!(r["issues"].as_array().unwrap().len(), 2);
    assert!(!w.app.layout_check.open);
    // Through the palette's path (the engine command with no params) it shows.
    w.app.run("document.checkLayout", json!({})).unwrap();
    w.settle();
    assert!(w.app.layout_check.open && !w.drawn("2 issues").is_empty());
}

/// The panel and the outlines as a picture, for looking at the design:
/// `SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib layout_check_picture -- --ignored`.
#[test]
#[ignore]
fn layout_check_picture() {
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let mut w = Window::new();
        faulty(&mut w);
        w.app.run("document.checkLayout", json!({})).unwrap();
        w.app.layout_check.hovered = Some(1);
        crate::tests_gallery::shot(w.app, dark, &format!("{dir}/check-layout-{}.png", if dark { "dark" } else { "light" }));
    }
}
