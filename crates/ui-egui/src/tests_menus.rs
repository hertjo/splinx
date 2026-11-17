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
    // Studio's compact menu: the Window submenu, taller than the window, scrolls too.
    let mut w = Window::new(1000.0, 640.0, "Studio");
    let mut top: Vec<Rect> = rects(&w, vec2(28.0, 28.0)).into_iter().filter(|r| r.top() < 40.0).collect();
    top.sort_by(|a, b| a.left().total_cmp(&b.left()));
    // the Home mark, then the menu button
    let menu = top[1];
    w.click(menu.center());
    let window = w.at("Window");
    w.hover(window);
    let last = last_item("Window");
    let at = w.at("Workspace") + vec2(60.0, 0.0);
    w.hover(at);
    assert!(!w.visible(last));
    assert!(w.scroll_to(at, last, 30), "{last} is reached in the submenu");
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
