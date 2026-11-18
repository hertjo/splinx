//! Window › Split View: two panes on one document, each with its own zoom, scroll and Outline/Preview,
//! sharing the document, the selection and undo.

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use serde_json::{Value, json};
use splinx_engine::Session;

use crate::SplinxApp;
use crate::split::Mode;

const SIZE: egui::Vec2 = vec2(1000.0, 600.0);

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    // a small square, selected: the detail pane zooms in on it
    app.run("shape.rectangle", json!({"x": 180, "y": 130, "width": 40, "height": 40})).unwrap();
    app
}

fn harness(app: SplinxApp) -> Harness<'static, SplinxApp> {
    let mut fonts = false;
    let mut h = Harness::builder().with_size(SIZE).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            if !fonts {
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| crate::canvas::show(app, ui));
        },
        app,
    );
    h.run_steps(3);
    h
}

fn status(h: &Harness<'_, SplinxApp>) -> Value {
    crate::split::status(h.state())
}

fn zoom(h: &Harness<'_, SplinxApp>, pane: usize) -> f64 {
    status(h)["panes"][pane]["zoom"].as_f64().unwrap()
}

fn rect(h: &Harness<'_, SplinxApp>, pane: usize) -> egui::Rect {
    h.state().split.rects[pane].unwrap()
}

fn click(h: &mut Harness<'_, SplinxApp>, p: Pos2) {
    h.hover_at(p);
    h.run_steps(1);
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn drag(h: &mut Harness<'_, SplinxApp>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for k in 1..=6 {
        h.hover_at(from + (to - from) * (k as f32 / 6.0));
        h.run_steps(1);
    }
    h.drop_at(to);
    h.run_steps(2);
}

#[test]
fn a_split_shows_two_panes_and_the_second_zooms_in_on_the_selection() {
    let mut h = harness(app());
    let before = h.state().view().unwrap().zoom;
    let r = h.state_mut().run("view.split", json!({"mode": "horizontal"})).unwrap();
    assert_eq!(r["mode"], "horizontal");
    h.run_steps(3);
    let (a, b) = (rect(&h, 0), rect(&h, 1));
    assert!((a.width() - b.width()).abs() <= 1.0 && a.right() < b.left(), "side by side, halves: {a:?} {b:?}");
    assert!(a.top() == b.top() && a.height() == b.height() && a.height() > SIZE.y - 40.0, "full height: {a:?} {b:?}");
    // the first pane keeps the view; the second shows the selected square close up
    assert!((zoom(&h, 0) / 100.0 - before).abs() < 1e-9);
    assert!(zoom(&h, 1) > 3.0 * zoom(&h, 0), "detail {} vs overview {}", zoom(&h, 1), zoom(&h, 0));
    let c = &status(&h)["panes"][1]["center"];
    assert!((c[0].as_f64().unwrap() - 200.0).abs() < 1e-6 && (c[1].as_f64().unwrap() - 150.0).abs() < 1e-6, "{c}");
    // stacked: one above the other
    h.state_mut().run("view.split", json!({"mode": "vertical", "ratio": 0.3})).unwrap();
    h.run_steps(2);
    let (a, b) = (rect(&h, 0), rect(&h, 1));
    assert!(a.bottom() < b.top() && (a.height() / (a.height() + b.height()) - 0.3).abs() < 0.01, "{a:?} {b:?}");
}

#[test]
fn zoom_and_view_commands_act_on_the_active_pane_or_the_one_named() {
    let mut h = harness(app());
    h.state_mut().run("view.split", json!({"mode": "horizontal"})).unwrap();
    h.run_steps(3);
    let (z0, z1) = (zoom(&h, 0), zoom(&h, 1));
    // the active pane (the first) zooms; the other keeps its zoom
    h.state_mut().run("view.zoomIn", json!({})).unwrap();
    assert!(zoom(&h, 0) > z0 && zoom(&h, 1) == z1);
    // `pane` targets one pane without changing which is active
    h.state_mut().run("view.setZoom", json!({"zoom": 50, "pane": 1})).unwrap();
    assert_eq!((zoom(&h, 1), status(&h)["active"].as_u64()), (50.0, Some(0)));
    h.state_mut().run("view.setZoom", json!({"zoom": 800, "pane": "detail"})).unwrap();
    assert_eq!(zoom(&h, 1), 800.0);
    // Outline per pane
    h.state_mut().run("view.outline", json!({"pane": 1})).unwrap();
    let s = status(&h);
    assert_eq!((s["panes"][0]["outline"].as_bool(), s["panes"][1]["outline"].as_bool()), (Some(false), Some(true)));
    assert!(!h.state().ui.view.outline, "the active pane stays in Preview");
    h.run_steps(2);
    // a saved view goes to one pane
    h.state_mut().run("view.saved.new", json!({"name": "Corner", "center": [20, 20], "zoom": 6})).unwrap();
    h.state_mut().run("view.goto1", json!({"pane": 1})).unwrap();
    assert_eq!(zoom(&h, 1), 600.0);
    assert!(zoom(&h, 0) != 600.0);
    // without a split there is no second pane
    h.state_mut().run("view.split", json!({"mode": "off"})).unwrap();
    assert!(h.state_mut().run("view.zoomIn", json!({"pane": 1})).is_err());
    assert!(h.state_mut().run("view.zoomIn", json!({"pane": 0})).is_ok());
    assert!(h.state_mut().run("view.split", json!({"mode": "diagonal"})).is_err());
}

#[test]
fn clicking_a_pane_makes_it_active_and_zoom_follows_it() {
    let mut h = harness(app());
    h.state_mut().run("view.split", json!({"mode": "horizontal"})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().split.active, 0);
    // a click on empty canvas in the right pane (above the square)
    let b = rect(&h, 1);
    click(&mut h, pos2(b.center().x, b.top() + 20.0));
    assert_eq!(h.state().split.active, 1);
    let (z0, z1) = (zoom(&h, 0), zoom(&h, 1));
    h.state_mut().run("view.zoomOut", json!({})).unwrap();
    assert!(zoom(&h, 1) < z1 && zoom(&h, 0) == z0, "Zoom Out acts on the clicked pane");
    assert_eq!(h.state().view().map(|v| v.zoom * 100.0), Some(zoom(&h, 1)), "app.view() is the active pane's");
    // Next Pane goes back
    h.state_mut().run("view.split.nextPane", json!({})).unwrap();
    assert_eq!(h.state().split.active, 0);
    h.run_steps(2);
    // the frame marks the active pane: an accent stroke along the left pane's edge
    let a = rect(&h, 0);
    let accent = crate::theme::Tokens::get(&h.ctx).accent.gamma_multiply(0.8);
    let framed = h.output().shapes.iter().any(|c| match &c.shape {
        egui::Shape::Rect(r) => r.stroke.color == accent && (r.rect.left() - a.left()).abs() < 2.0 && (r.rect.right() - a.right()).abs() < 2.0,
        _ => false,
    });
    assert!(framed, "the active pane has its frame");
}

#[test]
fn dragging_the_divider_resizes_the_panes() {
    let mut h = harness(app());
    h.state_mut().run("view.split", json!({"mode": "horizontal"})).unwrap();
    h.run_steps(3);
    let mid = pos2((rect(&h, 0).right() + rect(&h, 1).left()) / 2.0, 300.0);
    drag(&mut h, mid, mid + vec2(200.0, 0.0));
    let r = h.state().split.ratio;
    assert!((r - 0.7).abs() < 0.02, "ratio {r}");
    assert!(rect(&h, 0).width() > 1.5 * rect(&h, 1).width());
    // the divider stops short of squeezing a pane away
    let mid = pos2((rect(&h, 0).right() + rect(&h, 1).left()) / 2.0, 300.0);
    drag(&mut h, mid, pos2(995.0, 300.0));
    assert!((h.state().split.ratio - (1.0 - crate::split::MIN_RATIO)).abs() < 1e-4);
    // no tool acted on the document while the divider moved
    assert_eq!(h.state().session.active().unwrap().doc.layers[0].children().unwrap().len(), 1);
}

#[test]
fn an_edit_in_one_pane_shows_in_both() {
    let mut app = app();
    // every frame renders what it shows (no render worker), however slow a loaded machine renders
    app.canvas.worker_started = true;
    let mut h = harness(app);
    h.state_mut().run("view.split", json!({"mode": "horizontal"})).unwrap();
    h.run_steps(3);
    h.state_mut().select_tool("rectangle");
    // draw a rectangle in the left pane, on the artboard's left half (empty)
    let a = rect(&h, 0);
    let from = a.center() - vec2(120.0, 40.0);
    drag(&mut h, from, from + vec2(60.0, 40.0));
    let st = h.state().session.active().unwrap();
    assert_eq!(st.doc.layers[0].children().unwrap().len(), 2, "the rectangle was drawn");
    let rev = st.revision;
    h.run_steps(2);
    // both panes have drawn the document as it is now
    let keys = crate::split::rendered_revisions(h.state_mut());
    assert_eq!(keys, [Some(rev), Some(rev)], "both panes show the edit");
    // undo is shared: one Undo removes it, both panes redraw
    h.state_mut().run("edit.undo", json!({})).unwrap();
    h.run_steps(2);
    let st = h.state().session.active().unwrap();
    assert_eq!(st.doc.layers[0].children().unwrap().len(), 1);
    let rev = st.revision;
    assert_eq!(crate::split::rendered_revisions(h.state_mut()), [Some(rev), Some(rev)]);
}

#[test]
fn single_keeps_the_active_panes_view_and_the_menu_toggles() {
    let mut h = harness(app());
    // the menu item toggles the split; its check mark follows
    h.state_mut().run("view.split.sideBySide", json!({})).unwrap();
    assert_eq!(h.state().split.mode, Mode::Horizontal);
    assert_eq!(crate::menus::checked(h.state(), "view.split.sideBySide", &Value::Null), Some(true));
    h.run_steps(3);
    h.state_mut().run("view.split", json!({"active": 1})).unwrap();
    h.state_mut().run("view.setZoom", json!({"zoom": 300})).unwrap();
    h.state_mut().run("view.outline", json!({})).unwrap();
    h.state_mut().run("view.split.sideBySide", json!({})).unwrap();
    assert_eq!(h.state().split.mode, Mode::Off);
    assert_eq!(h.state().view().unwrap().zoom, 3.0, "the active pane's view stays");
    assert!(h.state().ui.view.outline, "with its Outline mode");
    h.run_steps(2);
    assert!(h.state().split.rects.iter().all(Option::is_none));
    // a second document opened during a split gets a view in both panes; closing one keeps them aligned
    h.state_mut().run("view.split.stacked", json!({})).unwrap();
    h.run_steps(2);
    h.state_mut().run("file.new", json!({"width": 200, "height": 200})).unwrap();
    h.run_steps(2);
    let s = status(&h);
    assert!(s["panes"][0]["zoom"].is_number() && s["panes"][1]["zoom"].is_number(), "{s}");
    h.state_mut().run("file.close", json!({"index": 0})).unwrap();
    h.run_steps(2);
    assert_eq!(status(&h)["panes"].as_array().map(Vec::len), Some(2));
}

#[test]
fn window_menu_offers_split_view_instead_of_new_window() {
    let app = app();
    let entries = crate::menus::menu_entries(&app);
    for (label, id) in [("Side by Side", "view.split.sideBySide"), ("Stacked", "view.split.stacked"), ("Single", "view.split.single")] {
        let e = entries.iter().find(|e| e.path == ["Window", "Split View"] && e.label == label).expect(label);
        assert_eq!(e.command.as_deref(), Some(id));
        assert!(e.enabled);
    }
    assert!(!entries.iter().any(|e| e.path == ["Window"] && e.label == "New Window"), "the placeholder is gone");
    assert!(!entries.iter().any(|e| e.label == "Consolidate All Windows"));
    // shortcuts: one chord each, none taken by another command
    let all = crate::shortcuts::all_shortcuts();
    for id in ["view.split.sideBySide", "view.split.stacked", "view.split.nextPane"] {
        let (sc, ..) = all.iter().find(|(_, c, _)| *c == id).expect(id);
        let users: Vec<_> = all.iter().filter(|(s, ..)| s == sc).map(|(_, c, _)| *c).collect();
        assert_eq!(users, [id], "{id}'s chord is its own");
    }
}

/// The split view as a picture, for checking its look: the full window, light and dark. Ignored (renders
/// on the GPU, writes files): `SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib render_split_view -- --ignored`.
#[test]
#[ignore]
fn render_split_view() {
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 480, "height": 320, "name": "Figure 3"})).unwrap();
        let blue = json!({"fill": "#3B5BDB", "stroke": null});
        let orange = json!({"fill": "#E8590C", "stroke": null});
        app.run("shape.ellipse", json!({"x": 60, "y": 70, "width": 150, "height": 150, "appearance": blue})).unwrap();
        app.run("shape.rectangle", json!({"x": 250, "y": 90, "width": 170, "height": 110, "radius": 10, "appearance": orange})).unwrap();
        app.run(
            "shape.star",
            json!({"cx": 140, "cy": 255, "radius1": 34, "radius2": 15, "points": 5, "appearance": {"fill": "#F2C14E", "stroke": null}}),
        )
        .unwrap();
        app.run(
            "shape.ellipse",
            json!({"x": 300, "y": 120, "width": 56, "height": 56, "appearance": {"fill": "#FFFFFF", "stroke": "#1F1F1F", "width": 1.5}}),
        )
        .unwrap();
        app.run("view.split", json!({"mode": "horizontal", "ratio": 0.55, "active": 1})).unwrap();
        let name = if dark { "split-view-dark.png" } else { "split-view.png" };
        crate::tests_gallery::shot_sized(app, dark, &format!("{dir}/{name}"), vec2(1400.0, 860.0));
    }
}

/// Frame times with and without the split on a 20,000-path document: still frames, panning the active pane
/// and editing (every frame a new revision, so both panes draw). Rendering is synchronous (no render
/// worker), the worst case. Ignored (timing): `cargo test --release -p splinx-ui-egui --lib
/// split_view_frame_times -- --ignored --nocapture`.
#[test]
#[ignore]
fn split_view_frame_times() {
    let n = std::env::var("SX_PATHS").ok().and_then(|s| s.parse().ok()).unwrap_or(20_000usize);
    let mut app = SplinxApp::new(Session::new(), Default::default());
    // no render worker: every frame renders what it shows (the second pane follows the first)
    app.canvas.worker_started = true;
    app.session.add_document(big_document(n), None);
    let id = app.session.active().unwrap().doc.layers[0].children().unwrap()[0].id;
    app.run("select.set", json!({"ids": [id.0]})).unwrap();
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0));
    let frame = |app: &mut SplinxApp| {
        let t = std::time::Instant::now();
        let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(app, ui));
        out.textures_delta.clear();
        t.elapsed().as_secs_f64() * 1000.0
    };
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut report = vec![];
    for mode in ["off", "horizontal"] {
        app.run("view.split", json!({"mode": mode})).unwrap();
        app.run("view.fitAll", json!({"pane": 0})).unwrap();
        for _ in 0..3 {
            frame(&mut app);
        }
        let still = median((0..15).map(|_| frame(&mut app)).collect());
        let pan = median(
            (0..15)
                .map(|k| {
                    if let Some(v) = app.view_mut() {
                        v.center.x += if k % 2 == 0 { 7.0 } else { -7.0 };
                    }
                    frame(&mut app)
                })
                .collect(),
        );
        let edit = median(
            (0..15)
                .map(|k| {
                    app.run("object.move", json!({"dx": if k % 2 == 0 { 1.0 } else { -1.0 }, "dy": 0})).unwrap();
                    frame(&mut app)
                })
                .collect(),
        );
        report.push(format!("split {mode:>10}: still {still:7.2} ms   pan {pan:7.2} ms   edit {edit:7.2} ms"));
    }
    println!("{n} paths, 1600 × 1000 window\n{}", report.join("\n"));
}

/// `n` mixed paths (stroked circles, translucent rectangles, stroked stars) on a 1600 × 1200 page.
fn big_document(n: usize) -> splinx_doc::Document {
    use splinx_color::{Color, Paint};
    use splinx_doc::{Appearance, Node};
    use splinx_geom::{Point, Rect, shapes};
    let mut d = splinx_doc::Document::new(1600.0, 1200.0);
    let l = d.layers.first().map(|l| l.id);
    let mut seed = 42u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1_000_000) as f64 / 1_000_000.0
    };
    for i in 0..n {
        let (x, y, s) = (rnd() * 1600.0, rnd() * 1200.0, 3.0 + rnd() * 22.0);
        let c = Color::rgb(rnd() as f32, rnd() as f32, rnd() as f32);
        let id = d.alloc_id();
        let mut node = match i % 3 {
            0 => Node::path(
                id,
                shapes::ellipse(Rect::from_center_size(Point::new(x, y), (2.0 * s, 2.0 * s))),
                Appearance::basic(Paint::solid(c), Paint::solid(Color::BLACK), 0.5),
            ),
            1 => Node::path(id, shapes::rectangle(Rect::new(x, y, x + 2.0 * s, y + s)), Appearance::basic(Paint::solid(c), Paint::None, 0.0)),
            _ => Node::path(id, shapes::star(Point::new(x, y), s, s / 2.0, 5, 0.0), Appearance::basic(Paint::None, Paint::solid(c), 2.0)),
        };
        if i % 3 == 1 {
            node.opacity = 0.8;
        }
        d.insert(l, usize::MAX, node).unwrap();
    }
    d
}
