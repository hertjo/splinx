//! Every surface of the app as a picture, for reviewing the design: each docked panel and each dialog a menu
//! item opens, in the light and the dark theme, over a document with a selected rectangle. Ignored (it renders on
//! the GPU and writes files): `SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib render_every_surface -- --ignored`.
//! Each picture is named `{kind}-{name}-{theme}.png`; `base-{theme}.png` is the window with nothing open.

use serde_json::{Value, json};
use splinx_engine::Session;

use crate::SplinxApp;
use crate::menus::{Item, click_target, invoke, menu_tree};
use crate::state::ICON_PANELS;

/// Commands whose "…" item doesn't open a dialog of its own (a file chooser, a panel, a mode).
const SKIP: &[&str] = &["file.open", "file.place", "file.saveAs", "file.saveACopy", "file.export", "file.import", "window.panel", "app.quit", "file.close"];

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app.run("shape.rectangle", json!({"x": 60, "y": 60, "width": 160, "height": 110})).unwrap();
    app
}

fn name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}

fn shot(app: SplinxApp, dark: bool, path: &str) {
    let mut styled = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 720.0)).with_pixels_per_point(2.0).wgpu().build_ui_state(
        move |ui, app: &mut SplinxApp| {
            let ctx = ui.ctx().clone();
            if !styled {
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                styled = true;
                return;
            }
            crate::theme::apply(&ctx, dark);
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    for _ in 0..8 {
        h.run_steps(1);
    }
    if let Ok(img) = h.render() {
        let _ = img.save(path);
    }
}

fn dialogs(items: &[Item], out: &mut Vec<(&'static str, &'static str, Value)>) {
    for it in items {
        match it {
            Item::Cmd(label, id, p) if label.ends_with('…') && !SKIP.contains(id) => out.push((label, id, p.clone())),
            Item::Sub(_, items) => dialogs(items, out),
            _ => {}
        }
    }
}

#[test]
#[ignore]
fn render_every_surface() {
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SX_UI_ONLY").ok();
    let mut items = vec![];
    for (_, menu) in menu_tree() {
        dialogs(&menu, &mut items);
    }
    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        shot(app(), dark, &format!("{dir}/base-{theme}.png"));
        if only.as_deref().is_none_or(|o| o == "panel") {
            for (id, label, _) in ICON_PANELS.iter() {
                let mut a = app();
                if a.run("window.panel", json!({"panel": id})).is_ok() {
                    shot(a, dark, &format!("{dir}/panel-{}-{theme}.png", name(label)));
                }
            }
        }
        if only.as_deref().is_none_or(|o| o == "dialog") {
            let mut seen = std::collections::HashSet::new();
            for (label, id, p) in &items {
                if !seen.insert(*id) {
                    continue;
                }
                let mut a = app();
                let (cmd, params) = click_target(label, id, p);
                invoke(&mut a, &cmd, params);
                if a.ui.dialog.is_some() {
                    shot(a, dark, &format!("{dir}/dialog-{}-{theme}.png", name(label)));
                }
            }
        }
    }
}
