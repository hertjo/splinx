//! Menus in whole-window frames: long menus and submenus stay inside the window and scroll.

use egui::{Event, PointerButton, Pos2, Rect, vec2};
use serde_json::json;
use splinx_engine::Session;

use crate::SplinxApp;

/// Whole-window frames of an app with a document open, `size` points.
struct Window {
    app: SplinxApp,
    ctx: egui::Context,
    time: f64,
    size: egui::Vec2,
    /// The text the last frame drew: (text, where, the part of it not clipped away).
    texts: Vec<(String, Rect, Rect)>,
}

impl Window {
    fn new(width: f32, height: f32, workspace: &str) -> Self {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("window.workspace", json!({"name": workspace})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut w = Self { app, ctx, time: 0.0, size: vec2(width, height), texts: vec![] };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
        let mut input = egui::RawInput { time: Some(self.time), events, screen_rect, ..Default::default() };
        self.app.raw_input_hook(&mut input);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, clip: Rect, v: &mut Vec<(String, Rect, Rect)>) {
            match s {
                egui::Shape::Text(t) => {
                    let r = t.galley.rect.translate(t.pos.to_vec2());
                    v.push((t.galley.text().to_string(), r, r.intersect(clip)));
                }
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, clip, v)),
                _ => {}
            }
        }
        self.texts.clear();
        out.shapes.iter().for_each(|c| walk(&c.shape, c.clip_rect, &mut self.texts));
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

    fn hover(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.settle();
    }

    /// Where the last frame drew `text` (the first such text), if it did.
    fn find(&self, text: &str) -> Option<(Rect, Rect)> {
        self.texts.iter().find(|(t, ..)| t == text).map(|(_, r, c)| (*r, *c))
    }

    fn at(&self, text: &str) -> Pos2 {
        self.find(text).unwrap_or_else(|| panic!("{text:?} isn't drawn")).0.center()
    }

    /// Whether a menu item labelled `label` is drawn whole and inside the window (an item that can be on or off
    /// has a check mark or its room before the label).
    fn item_visible(&self, label: &str) -> bool {
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
        self.texts.iter().any(|(t, r, c)| {
            t.trim_start_matches(['✓', ' ']) == label && c.height() >= r.height() - 0.5 && screen.contains_rect(*r)
        })
    }

    /// Whether `text` is drawn whole and inside the window.
    fn visible(&self, text: &str) -> bool {
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
        self.texts.iter().any(|(t, r, c)| t == text && c.height() >= r.height() - 0.5 && screen.contains_rect(*r))
    }

    /// Turn the mouse wheel over `at` until `text` shows (at most `turns` turns).
    fn scroll_to(&mut self, at: Pos2, text: &str, turns: usize) -> bool {
        for _ in 0..turns {
            if self.visible(text) {
                return true;
            }
            self.frame(crate::toolbar::tests::wheel(at, 120.0));
            self.settle();
        }
        self.visible(text)
    }
}

fn rects(w: &Window, size: egui::Vec2) -> Vec<Rect> {
    crate::toolbar::tests::widget_rects(&w.ctx, size)
}

/// The foreground area (popover) last drawn, and the right edge of the widgets in it.
fn popover(w: &Window) -> Option<(Rect, f32)> {
    let area =
        w.ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Foreground).find_map(|l| m.area_rect(l.id)))?;
    let right = w.ctx.viewport(|v| {
        // (the area's own widgets, as wide as it, aside)
        v.prev_pass
            .widgets
            .layers()
            .filter(|(l, _)| l.order == egui::Order::Foreground)
            .flat_map(|(_, ws)| ws.iter())
            .filter(|w| w.rect.width() < area.width() - 1.0)
            .map(|w| w.rect.right())
            .fold(0.0f32, f32::max)
    });
    Some((area, right))
}

/// A selected rectangle in the Studio window, the Inspector showing its Fill and Stroke rows.
fn with_rectangle() -> Window {
    let mut w = Window::new(1000.0, 640.0, "Studio");
    let id = w.app.run("shape.rectangle", json!({"x": 360, "y": 250, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
    w.app.run("select.set", json!({"ids": [id]})).unwrap();
    w.settle();
    w
}

#[test]
fn the_swatch_popovers_content_stays_inside_it() {
    for row in ["Fill", "Stroke"] {
        let mut w = with_rectangle();
        let label = w.find(row).filter(|(r, _)| r.left() > 700.0).expect("the Inspector row").0;
        // The chip left of the row's label.
        w.click(label.left_center() - vec2(17.0, 0.0));
        let (area, right) = popover(&w).expect("the swatch popover opened");
        assert!(area.right() <= 1000.0, "{area:?}");
        // Inside its frame: nothing reaches into the margin, where it would be cut.
        assert!(right <= area.right() - 4.0, "{row}: widgets reach {right}, the popover ends at {}", area.right());
    }
}

/// The last item of top-level menu `title` as the menu shows it (a submenu's name, an item's label).
fn last_item(title: &str) -> &'static str {
    let tree = crate::menus::menu_tree();
    let items = &tree.iter().find(|(t, _)| *t == title).unwrap().1;
    items
        .iter()
        .rev()
        .find_map(|it| match it {
            crate::menus::Item::Cmd(l, ..) | crate::menus::Item::Todo(l) | crate::menus::Item::Sub(l, _) => Some(*l),
            _ => None,
        })
        .unwrap()
}

#[test]
fn long_menus_and_submenus_stay_in_the_window_and_scroll() {
    // The File menu in a 640 pt window: cut by the window, it scrolls to its last item.
    let mut w = Window::new(1000.0, 640.0, "Classic");
    let file = w.at("File");
    w.click(file);
    let last = last_item("File");
    assert!(!w.visible(last), "{last} starts below the window");
    let at = w.at("Save");
    assert!(w.scroll_to(at, last, 20), "{last} is reached");
    // The Object menu even in a 1000 pt window: Plug-ins at its end, and its submenu.
    let mut w = Window::new(1000.0, 1000.0, "Classic");
    let object = w.at("Object");
    w.click(object);
    let at = w.at("Group");
    assert!(w.scroll_to(at, "Plug-ins", 20));
    let plugins = w.at("Plug-ins");
    w.hover(plugins);
    assert!(w.visible("Install Plug-in…"), "the Plug-ins submenu shows inside the window");
    // Studio's compact menu: the Object submenu, taller than the window, scrolls too.
    let mut w = studio_menu();
    let object = w.at("Object");
    w.hover(object);
    let last = last_item("Object");
    // an item of it (not one opening a submenu), right of the compact menu
    let group = w.texts.iter().filter(|(t, r, _)| t == "Group" && r.left() > object.x + 60.0).map(|(_, r, _)| r.center()).next();
    let at = group.unwrap_or_else(|| panic!("the Object submenu: {:?}", open_popups(&w))) + vec2(60.0, 0.0);
    w.hover(at);
    assert!(!w.visible(last));
    let reached = w.scroll_to(at, last, 30);
    let low: Vec<_> = w.texts.iter().filter(|(_, r, _)| r.left() > object.x + 60.0 && r.top() > 560.0).map(|(t, r, c)| (t.clone(), r.top(), c.height())).collect();
    assert!(reached, "{last} is reached in the submenu at {at:?}: {:?}; near the bottom: {low:?}", open_popups(&w));
}

/// Studio's window, 1000 × 640 pt, with its compact menu open.
fn studio_menu() -> Window {
    let mut w = Window::new(1000.0, 640.0, "Studio");
    let mut top: Vec<Rect> = rects(&w, vec2(28.0, 28.0)).into_iter().filter(|r| r.top() < 40.0).collect();
    top.sort_by(|a, b| a.left().total_cmp(&b.left()));
    // the Home mark, then the menu button
    let menu = top[1];
    w.click(menu.center());
    w
}

/// The Window menu fits a 640 pt window whole, in Studio (where it opens halfway down, from
/// the compact menu) and in Classic: every item shows without scrolling, 3D and Materials too.
#[test]
fn the_window_menu_fits_a_640_pt_window() {
    let tree = crate::menus::menu_tree();
    let items: Vec<&str> = tree
        .iter()
        .find(|(t, _)| *t == "Window")
        .unwrap()
        .1
        .iter()
        .filter_map(|it| match it {
            crate::menus::Item::Cmd(l, ..) | crate::menus::Item::Sub(l, _) => Some(*l),
            _ => None,
        })
        .collect();
    assert!(items.len() <= 18, "{} items: {items:?}", items.len());
    let mut w = studio_menu();
    let window = w.at("Window");
    w.hover(window);
    for label in &items {
        assert!(w.item_visible(label), "Studio: {label} shows without scrolling: {:?}", open_popups(&w));
    }
    let mut w = Window::new(1000.0, 640.0, "Classic");
    let title = w.texts.iter().filter(|(t, r, _)| t == "Window" && r.top() < 40.0).map(|(_, r, _)| r.center()).next().expect("the Window title");
    w.click(title);
    for label in &items {
        assert!(w.item_visible(label), "Classic: {label} shows without scrolling: {:?}", open_popups(&w));
    }
}

#[test]
fn resting_on_a_long_menus_end_scrolls_it() {
    let mut w = Window::new(1000.0, 640.0, "Classic");
    let file = w.at("File");
    w.click(file);
    let last = last_item("File");
    // The list ends 12 pt above the window's bottom; its last 16 pt show the arrow.
    let x = w.at("Save").x;
    let bottom = w.texts.iter().filter(|(_, r, c)| c.height() < r.height() - 0.5 && r.left() < x).map(|(_, _, c)| c.bottom()).fold(0.0, f32::max);
    assert!(bottom > 500.0, "an item is cut at the menu's end ({bottom})");
    w.frame(vec![Event::PointerMoved(Pos2::new(x, bottom - 6.0))]);
    for _ in 0..80 {
        w.frame(vec![]);
    }
    assert!(w.visible(last), "{last} scrolled into view");
}

#[test]
fn items_without_a_command_show_no_shortcut_and_help_opens_the_docs() {
    let mut w = Window::new(1000.0, 640.0, "Classic");
    for e in crate::menus::menu_entries(&w.app) {
        assert!(e.command.is_some() || e.shortcut.is_empty(), "{:?} › {} shows {}", e.path, e.label, e.shortcut);
    }
    // Help › Splinx Help… and F1: the documentation in the browser.
    assert_eq!(crate::menus::shortcut_of("help.docs"), Some("F1"));
    let help = crate::menus::menu_entries(&w.app).into_iter().find(|e| e.label == "Splinx Help…").unwrap();
    assert_eq!((help.command.as_deref(), help.enabled), (Some("help.docs"), true));
    let r = w.app.run("help.docs", json!({})).unwrap();
    assert_eq!(r["url"], crate::menus::DOCS_URL);
    w.frame(vec![Event::Key { key: egui::Key::F1, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
    assert_eq!(w.app.ui.status, format!("Opened {}", crate::menus::DOCS_URL));
}

#[test]
fn data_recovery_without_a_folder_says_so() {
    let w = Window::new(1000.0, 640.0, "Classic");
    assert!(splinx_engine::cmd::recovery::store(&w.app.session).is_none(), "tests keep no recovery folder");
    let items: Vec<_> = crate::menus::menu_entries(&w.app).into_iter().filter(|e| e.path == ["File", "Data Recovery"]).collect();
    assert_eq!(items.len(), 1, "{:?}", items.iter().map(|e| &e.label).collect::<Vec<_>>());
    assert_eq!((items[0].label.as_str(), items[0].enabled), ("No Recovery Folder: Choose One…", true));
    let mut app = w.app;
    app.run("ui.recoverySettings", json!({})).unwrap();
    let d = app.ui.dialog.as_ref().expect("Preferences opened");
    assert_eq!(d.str("__focus"), "recoveryFolder");
}

#[test]
fn new_workspace_takes_the_typing_and_is_no_taller_than_its_fields() {
    let mut w = Window::new(1000.0, 640.0, "Studio");
    let tool = w.app.session.tool_id().to_string();
    w.app.run("window.workspace.new", json!({})).unwrap();
    w.settle();
    w.frame(vec![Event::Text("Mine".into())]);
    w.settle();
    let d = w.app.ui.dialog.as_ref().expect("the dialog stays open");
    assert_eq!(d.str("name"), "Mine", "typing replaced the suggested name");
    assert_eq!(w.app.session.tool_id(), tool, "no tool shortcut fired");
    // The buttons sit right under the fields: no empty area between.
    let hint = w.find("Saves the current bars, toolbar and panel layout.").unwrap().0;
    let ok = w.find("OK").unwrap().0;
    assert!(ok.top() - hint.bottom() < 32.0, "{hint:?} {ok:?}");
    let r = w.ctx.memory(|m| m.area_rect(egui::Id::new("dialog-workspace"))).unwrap();
    assert!(r.bottom() - ok.bottom() < 40.0, "{r:?} {ok:?}");
}

#[test]
fn an_arrowhead_chosen_in_the_stroke_options_keeps_them_open() {
    let mut w = with_rectangle();
    // The Inspector's Stroke row: chip, label, weight, then the options button at its end.
    let label = w.find("Stroke").filter(|(r, _)| r.left() > 700.0).expect("the Stroke row").0;
    let more = rects(&w, vec2(22.0, 22.0))
        .into_iter()
        .filter(|r| (r.center().y - label.center().y).abs() < 4.0)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    w.click(more.center());
    assert!(w.visible("Arrowheads:"), "the Stroke options popover opened");
    // The end arrowhead's list (the second of the two arrowhead buttons), then Triangle in it.
    let row = w.at("Arrowheads:").y;
    let mut heads: Vec<Rect> = rects(&w, vec2(64.0, 24.0)).into_iter().filter(|r| (r.center().y - row).abs() < 6.0).collect();
    heads.sort_by(|a, b| a.left().total_cmp(&b.left()));
    heads.dedup();
    assert_eq!(heads.len(), 2, "{heads:?}");
    w.click(heads[1].center());
    let triangle = w.at("Triangle");
    w.click(triangle);
    assert!(w.visible("Arrowheads:"), "the popover stays open after the choice");
    let st = crate::panels::current_stroke(&w.app).expect("a stroke");
    assert_eq!(st.end_arrow, Some(splinx_doc::Arrowhead::Triangle), "the end arrowhead is set");
    // A click on the canvas still closes it.
    let canvas = w.app.canvas_rect.unwrap();
    w.click(canvas.center() + vec2(150.0, 150.0));
    assert!(!w.visible("Arrowheads:"), "a click outside closes it");
}

/// View › Snap to Glyph is a switch the tools see; Type › Optical Margin Alignment is ticked while the selected text
/// has it.
#[test]
fn snap_to_glyph_and_optical_margin_alignment_are_switches() {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    let entry = |app: &SplinxApp, label: &str| crate::menus::menu_entries(app).into_iter().find(|e| e.label == label).unwrap();
    assert_eq!(entry(&app, "Snap to Glyph").command.as_deref(), Some("view.snapToGlyph"));
    assert!(!app.view_info().snap_to_glyph);
    app.run("view.snapToGlyph", json!({})).unwrap();
    assert!(app.view_info().snap_to_glyph && crate::menus::checked(&app, "view.snapToGlyph", &serde_json::Value::Null) == Some(true));
    app.run("text.create", json!({"x": 20, "y": 40, "text": "\u{201C}Hi", "area": {"width": 100, "height": 60}})).unwrap();
    assert_eq!(entry(&app, "Optical Margin Alignment").command.as_deref(), Some("type.opticalMargin"));
    assert_eq!(crate::menus::checked(&app, "type.opticalMargin", &serde_json::Value::Null), Some(false));
    app.run("type.opticalMargin", json!({})).unwrap();
    assert_eq!(crate::menus::checked(&app, "type.opticalMargin", &serde_json::Value::Null), Some(true));
}

/// The foreground areas (menus, submenus, popovers) the last frame drew, top to bottom.
fn open_popups(w: &Window) -> Vec<Rect> {
    let mut r: Vec<Rect> = w.ctx.memory(|m| {
        m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Foreground).filter_map(|l| m.area_rect(l.id)).collect()
    });
    r.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
    r
}

#[test]
fn an_open_menu_taller_than_the_window_stays_still() {
    // Studio's compact menu, its Window submenu moved up to fit a 640 pt window and the pointer
    // resting in it (as the docs' clips do): no input, so nothing may move. A submenu taller than
    // the room below its item used to come down a few points a frame and jump back up, over and over.
    let mut w = Window::new(1000.0, 640.0, "Studio");
    let mut top: Vec<Rect> = rects(&w, vec2(28.0, 28.0)).into_iter().filter(|r| r.top() < 40.0).collect();
    top.sort_by(|a, b| a.left().total_cmp(&b.left()));
    w.click(top[1].center());
    let window = w.at("Window");
    w.hover(window);
    w.frame(vec![Event::PointerMoved(Pos2::new(330.0, 292.0))]);
    w.settle();
    let item = |w: &Window| w.texts.iter().find(|(t, ..)| t.ends_with("3D and Materials")).map(|(_, r, _)| r.top());
    let (popups, at) = (open_popups(&w), item(&w));
    assert!(at.is_some(), "the Window submenu is open");
    let submenu = *popups.iter().max_by(|a, b| a.height().total_cmp(&b.height())).unwrap();
    assert!(submenu.bottom() <= 640.0 && submenu.top() >= 0.0, "inside the window: {submenu:?}");
    for frame in 0..90 {
        w.frame(vec![]);
        assert_eq!(open_popups(&w), popups, "frame {frame}: a menu moved");
        assert_eq!(item(&w), at, "frame {frame}: the submenu's items moved");
    }
    // The File menu of the Classic bar, cut by the window, holds still too.
    let mut w = Window::new(1000.0, 640.0, "Classic");
    let file = w.at("File");
    w.click(file);
    let (popups, at) = (open_popups(&w), w.find("Save").map(|r| r.0));
    for frame in 0..60 {
        w.frame(vec![]);
        assert_eq!(open_popups(&w), popups, "frame {frame}: the File menu moved");
        assert_eq!(w.find("Save").map(|r| r.0), at, "frame {frame}");
    }
}
