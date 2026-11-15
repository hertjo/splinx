//! The Studio layout in whole-window frames: the floating tool dock instead of the tool column,
//! one Inspector without panel icons, panels from the command palette; Classic one switch away.

use egui::{Event, PointerButton, Pos2, Rect, vec2};
use serde_json::json;
use splinx_engine::Session;

use crate::SplinxApp;
use crate::toolbar::tests::widget_rects;

const SCREEN: egui::Vec2 = vec2(1400.0, 900.0);

/// Whole-window frames of an app with a 400 × 300 document and a rectangle in it.
struct Window {
    app: SplinxApp,
    ctx: egui::Context,
    time: f64,
    /// The text the last frame drew, with where.
    texts: Vec<(String, Rect)>,
}

impl Window {
    fn new() -> Self {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 40})).unwrap();
        app.run("select.none", json!({})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut w = Self { app, ctx, time: 0.0, texts: vec![] };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let mut input =
            egui::RawInput { time: Some(self.time), events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..Default::default() };
        // what agents and scripts send (ui.click, ui.key) goes in as the host passes it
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

    /// Where the last frame drew `text`.
    fn text(&self, text: &str) -> Pos2 {
        self.texts.iter().find(|(t, _)| t == text).map(|(_, r)| r.center()).unwrap_or_else(|| panic!("{text:?} isn't drawn"))
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(vec![]);
        }
    }

    fn press(&mut self, at: Pos2, button: PointerButton, hold: f64) {
        let b = |pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        self.frame(vec![Event::PointerMoved(at), b(true)]);
        let end = self.time + hold;
        while self.time < end {
            self.frame(vec![]);
        }
        self.frame(vec![b(false)]);
        self.settle();
    }

    fn click(&mut self, at: Pos2) {
        self.press(at, PointerButton::Primary, 0.0);
    }

    /// Where the tool dock was drawn.
    fn dock(&self) -> Option<Rect> {
        self.ctx.memory(|m| m.area_rect(crate::toolbar::dock_id()))
    }

    /// The tool dock's tool buttons, left to right (Edit Toolbar, the last button, left out).
    fn dock_buttons(&self) -> Vec<Rect> {
        let mut r = widget_rects(&self.ctx, crate::toolbar::DOCK_CELL);
        r.sort_by(|a, b| a.left().total_cmp(&b.left()));
        r.pop();
        r
    }

    /// The tool column's buttons.
    fn column_buttons(&self) -> Vec<Rect> {
        widget_rects(&self.ctx, vec2(34.0, 32.0))
    }

    /// The panel icons of the column beside the dock.
    fn panel_icons(&self) -> Vec<Rect> {
        widget_rects(&self.ctx, vec2(30.0, 30.0))
    }
}

#[test]
fn studio_floats_the_tools_in_a_dock_and_hides_the_column_and_the_panel_icons() {
    let w = Window::new();
    assert_eq!(w.app.ui.workspace, "Studio");
    let dock = w.dock().expect("the tool dock is drawn");
    let canvas = w.app.canvas_rect.unwrap();
    assert!(w.column_buttons().is_empty(), "no tool column");
    assert!(w.panel_icons().is_empty(), "no panel icons");
    // At the bottom centre of the canvas, inside it.
    assert!(canvas.contains_rect(dock), "{dock:?} in {canvas:?}");
    assert!((dock.center().x - canvas.center().x).abs() < 2.0 && canvas.bottom() - dock.bottom() < 30.0, "{dock:?} in {canvas:?}");
    // One button per slot of the Basic toolbar, in one row.
    let buttons = w.dock_buttons();
    let slots: usize = crate::toolbar::BASIC.iter().map(|(_, s)| s.len()).sum();
    assert_eq!(buttons.len(), slots);
    assert!(buttons.iter().all(|b| (b.top() - buttons[0].top()).abs() < 0.5 && dock.contains_rect(*b)));
    // The canvas reaches the window's left edge (no column) and the Inspector's left edge.
    assert!(canvas.left() < 1.0, "{canvas:?}");
}

#[test]
fn the_dock_selects_a_tool_and_opens_a_flyout_upwards() {
    let mut w = Window::new();
    let buttons = w.dock_buttons();
    // Selection, Direct Selection, Lasso, then the Shapes slots: Rectangle (with its flyout), Ellipse.
    w.click(buttons[4].center());
    assert_eq!(w.app.session.tool_id(), "ellipse");
    // A right-click on the Rectangle slot opens its flyout above the dock.
    w.press(buttons[3].center(), PointerButton::Secondary, 0.0);
    assert!(w.app.ui.flyout.is_some(), "the flyout is open");
    let menu = w.ctx.memory(|m| m.area_rect(egui::Id::new("tool-flyout"))).expect("the flyout is shown");
    let dock = w.dock().unwrap();
    assert!(menu.bottom() <= dock.top(), "the flyout {menu:?} opens above the dock {dock:?}");
    assert_eq!(w.app.session.tool_id(), "ellipse", "a right-click only opens the flyout");
    // Its rows are 30 points: the second is Rounded Rectangle.
    w.click(egui::pos2(menu.left() + 60.0, menu.top() + 4.0 + 45.0));
    assert_eq!((w.app.session.tool_id(), w.app.ui.flyout), ("roundedRectangle", None));
    // The slot now shows the tool chosen, and a long press opens the flyout too.
    w.press(buttons[3].center(), PointerButton::Primary, 0.5);
    assert!(w.app.ui.flyout.is_some(), "a long press opens the flyout");
}

#[test]
fn the_task_bar_keeps_above_the_dock() {
    let mut w = Window::new();
    // A selection low on the artboard: the task bar would sit under it, where the dock is.
    w.app.run("shape.rectangle", json!({"x": 100, "y": 280, "width": 200, "height": 20})).unwrap();
    w.app.run("view.setZoom", json!({"zoom": 100, "center": [200, 150]})).unwrap();
    w.settle();
    let bar = w.ctx.memory(|m| m.area_rect(egui::Id::new("task-bar"))).expect("the task bar shows");
    let dock = w.dock().unwrap();
    assert!(bar.bottom() <= dock.top(), "the task bar {bar:?} keeps above the dock {dock:?}");
}

#[test]
fn the_task_bar_has_fill_and_stroke_chips_that_open_their_editors() {
    let mut w = Window::new();
    w.app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 200, "height": 60})).unwrap();
    w.app.run("view.setZoom", json!({"zoom": 100, "center": [200, 150]})).unwrap();
    w.settle();
    let bar = w.ctx.memory(|m| m.area_rect(egui::Id::new("task-bar"))).expect("the task bar shows");
    let chips: Vec<Rect> = widget_rects(&w.ctx, vec2(22.0, 22.0)).into_iter().filter(|r| bar.contains_rect(*r)).collect();
    assert_eq!(chips.len(), 2, "fill and stroke chips: {chips:?}");
    // The stroke chip brings the stroke forward and opens its swatches; the fill chip the fill's.
    w.click(chips[1].center());
    assert!(!w.app.session.fill_active, "the stroke is active");
    assert!(egui::Popup::is_any_open(&w.ctx), "its editor opened");
    w.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
    w.settle();
    assert!(!egui::Popup::is_any_open(&w.ctx));
    w.click(chips[0].center());
    assert!(w.app.session.fill_active, "the fill is active");
    assert!(egui::Popup::is_any_open(&w.ctx), "its editor opened");
}

#[test]
fn the_task_bar_stays_inside_the_canvas() {
    let mut w = Window::new();
    // Text (the widest set of actions) at the canvas's right edge.
    w.app.run("text.create", json!({"x": 390, "y": 150, "text": "Label"})).unwrap();
    w.app.run("view.setZoom", json!({"zoom": 300, "center": [300, 150]})).unwrap();
    for panel in [false, true] {
        // With the assistant and the Script panel open the canvas is narrower than the labelled bar: it shows icons alone.
        w.app.run("agent.panel", json!({"on": panel})).ok();
        if panel {
            w.app.run("script.new", json!({"discard": true})).ok();
        }
        w.settle();
        let bar = w.ctx.memory(|m| m.area_rect(egui::Id::new("task-bar"))).expect("the task bar shows");
        let canvas = w.app.canvas_rect.unwrap();
        assert!(canvas.contains_rect(bar), "the task bar {bar:?} stays inside the canvas {canvas:?} (assistant open: {panel})");
    }
}

#[test]
fn closing_compare_then_clicking_undo_undoes_without_comparing_again() {
    let mut w = Window::new();
    crate::agent::changes::begin(&mut w.app);
    w.app.run("shape.ellipse", json!({"x": 100, "y": 100, "width": 60, "height": 60})).unwrap();
    crate::agent::changes::finish(&mut w.app);
    w.app.run("agent.panel", json!({"on": true})).unwrap();
    w.settle();
    w.click(w.text("Compare"));
    assert!(w.app.agent.changes.compare.is_some(), "Compare opens the comparison");
    // A click outside the picture closes it; the next click is on the card's Undo.
    w.click(egui::pos2(30.0, SCREEN.y - 30.0));
    assert!(w.app.agent.changes.compare.is_none(), "a click outside closes it");
    w.click(w.text("Undo"));
    assert!(w.app.agent.changes.compare.is_none(), "Undo doesn't open the comparison again");
    assert!(matches!(w.app.agent.entries.last(), Some(crate::agent::Entry::Changes { undone: true, .. })), "Undo undid the turn");
    // Esc closes it too, with the pointer still where Compare was clicked.
    w.click(w.text("Redo"));
    w.click(w.text("Compare"));
    assert!(w.app.agent.changes.compare.is_some());
    let esc = |pressed| Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    w.frame(vec![esc(true)]);
    w.frame(vec![esc(false)]);
    w.settle();
    assert!(w.app.agent.changes.compare.is_none(), "Esc closes it");
    w.click(w.text("Undo"));
    assert!(w.app.agent.changes.compare.is_none(), "Undo after Esc doesn't open the comparison again");
    assert!(matches!(w.app.agent.entries.last(), Some(crate::agent::Entry::Changes { undone: true, .. })), "Undo undid the turn");
    // As an agent drives it, with the message field holding the keyboard: ui.key Escape, then ui.click on Undo.
    w.click(w.text("Redo"));
    w.click(w.text("Compare"));
    assert!(w.app.agent.changes.compare.is_some());
    w.app.agent.focus_input = true;
    w.settle();
    crate::tests_synthetic::control(&mut w.app, &w.ctx.clone(), "ui.key", json!({"key": "Escape"}));
    w.settle();
    assert!(w.app.agent.changes.compare.is_none(), "Esc closes it while the message field has the keyboard");
    let undo = w.text("Undo");
    crate::tests_synthetic::control(&mut w.app, &w.ctx.clone(), "ui.click", json!({"x": undo.x, "y": undo.y}));
    w.settle();
    w.settle();
    assert!(w.app.agent.changes.compare.is_none(), "a scripted Undo doesn't open the comparison again");
    assert!(matches!(w.app.agent.entries.last(), Some(crate::agent::Entry::Changes { undone: true, .. })), "the scripted Undo undid the turn");
}

#[test]
fn classic_shows_the_tool_column_and_the_panel_icons() {
    let mut w = Window::new();
    w.app.run("window.workspace", json!({"name": "Classic"})).unwrap();
    // A fresh context: area rects stay in memory once drawn.
    w.ctx = egui::Context::default();
    crate::theme::install_fonts(&w.ctx);
    w.settle();
    assert!(w.dock().is_none(), "no tool dock");
    assert!(!w.column_buttons().is_empty(), "the tool column");
    assert!(!w.panel_icons().is_empty(), "the panel icons");
    // Each flag on its own: the dock comes back over the canvas.
    assert_eq!(w.app.run("window.toolDock", json!({})), Ok(json!(true)));
    w.settle();
    assert!(w.dock().is_some() && w.column_buttons().is_empty());
    assert_eq!(w.app.run("window.iconColumn", json!({"on": false})), Ok(json!(false)));
    w.settle();
    assert!(w.panel_icons().is_empty());
    assert!(w.app.run("window.compactMenu", json!({"on": "yes"})).is_err());
    assert_eq!(crate::menus::checked(&w.app, "window.toolDock", &json!({})), Some(true));
}

#[test]
fn a_panel_opens_next_to_the_inspector() {
    let mut w = Window::new();
    w.app.run("window.panel", json!({"panel": "swatches"})).unwrap();
    w.settle();
    let panel = w.ctx.memory(|m| m.area_rect(egui::Id::new("icon-panel"))).expect("the panel pops out");
    // Left of the Inspector (300 points at the window's right), on screen.
    assert!(panel.right() <= SCREEN.x - 300.0 && panel.left() >= 0.0, "{panel:?}");
    // The Inspector is the Properties panel, under its new name.
    assert_eq!(crate::state::DockTab::Properties.info().1, "Inspector");
    assert!(w.app.run("window.panel", json!({"panel": "Inspector"})).is_ok());
}

#[test]
fn the_palette_lists_the_panels_and_opens_them() {
    let items = crate::palette::items();
    for (label, id) in [("Panel: Layers", "panel:layers"), ("Panel: Swatches", "panel:swatches"), ("Panel: Inspector", "panel:properties")] {
        assert!(items.iter().any(|(l, i, _)| l == label && i == id), "{label}");
    }
    let mut w = Window::new();
    w.app.ui.palette_open = true;
    w.app.ui.palette_query = "panel swatches".into();
    w.settle();
    let enter = |pressed| Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    w.frame(vec![enter(true), enter(false)]);
    w.settle();
    assert!(!w.app.ui.palette_open);
    assert_eq!(w.app.ui.open_panel.as_deref(), Some("swatches"));
}
