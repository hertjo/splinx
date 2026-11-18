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
const SKIP: &[&str] =
    &["file.open", "file.place", "file.saveAs", "file.saveACopy", "file.export", "file.import", "window.panel", "app.quit", "file.close"];

fn app() -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app.run("shape.rectangle", json!({"x": 60, "y": 60, "width": 160, "height": 110})).unwrap();
    app
}

fn name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}

pub(crate) fn shot(app: SplinxApp, dark: bool, path: &str) {
    shot_sized(app, dark, path, egui::vec2(1000.0, 720.0));
}

/// [`shot`] of a window `size` points large.
pub(crate) fn shot_sized(app: SplinxApp, dark: bool, path: &str, size: egui::Vec2) {
    let mut styled = false;
    let mut h = egui_kittest::Harness::builder().with_size(size).with_pixels_per_point(2.0).wgpu().build_ui_state(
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

/// Your own pieces in the Insert gallery, through the panel: Save selection, name it, Enter; it shows under Yours
/// and places into another document. Ignored (writes to the support folder, renders on the GPU); run with a scratch
/// folder: `SPLINX_SUPPORT_DIR=$(mktemp -d) SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib your_pieces -- --ignored`.
#[test]
#[ignore]
fn your_pieces_save_from_the_insert_gallery_and_place() {
    use egui_kittest::kittest::Queryable;
    let support = std::env::var("SPLINX_SUPPORT_DIR").expect("a scratch SPLINX_SUPPORT_DIR (this writes to it)");
    assert!(support.contains("tmp") || support.contains("var/folders"), "{support}: use a scratch folder");
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = SplinxApp::new(Session::new(), Default::default());
    a.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    // a small legend: two swatches and their labels
    let mut ids = vec![];
    for (i, (c, l)) in [("#3B5BDB", "Ours"), ("#E8590C", "Baseline")].iter().enumerate() {
        let y = 60.0 + i as f64 * 22.0;
        let r = a.run("shape.rectangle", json!({"x": 60, "y": y, "width": 14, "height": 14})).unwrap();
        a.run("paint.setFill", json!({"color": c})).unwrap();
        ids.push(r["id"].clone());
        let t = a.run("text.create", json!({"x": 82, "y": y + 11.0, "text": l})).unwrap();
        ids.push(t["id"].clone());
    }
    a.run("select.set", json!({"ids": ids})).unwrap();
    a.run("window.panel", json!({"panel": "libraries"})).unwrap();
    let mut styled = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 720.0)).with_pixels_per_point(2.0).wgpu().build_ui_state(
        move |ui, app: &mut SplinxApp| {
            let ctx = ui.ctx().clone();
            if !styled {
                crate::theme::install_fonts(&ctx);
                styled = true;
                return;
            }
            app.logic(ui.ctx());
            app.ui(ui);
        },
        a,
    );
    h.run_steps(4);
    h.get_by_label_contains("Save selection to Yours").click();
    h.run_steps(3);
    if let Ok(img) = h.render() {
        let _ = img.save(format!("{dir}/insert-naming.png"));
    }
    h.event(egui::Event::Text("Legend".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(6);
    let mine = splinx_engine::cmd::insert::mine();
    assert_eq!(mine.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["Legend"], "saved from the panel");
    assert!(h.state().ui.status.contains("Saved Legend"), "{}", h.state().ui.status);
    h.state_mut().run("select.none", json!({})).unwrap();
    h.run_steps(6);
    if let Ok(img) = h.render() {
        let _ = img.save(format!("{dir}/insert-yours.png"));
    }
    // placed into a new document
    h.state_mut().run("file.new", json!({"width": 400, "height": 300})).unwrap();
    h.run_steps(4);
    crate::panels::insert::insert_mine(h.state_mut(), &mine[0].1);
    let n = h.state().session.doc().unwrap().selection.objects.len();
    assert_eq!(n, 4, "the legend's four objects, selected");
    h.run_steps(6);
    if let Ok(img) = h.render() {
        let _ = img.save(format!("{dir}/insert-placed.png"));
    }
}

/// What the documentation's reference needs from the app, as JSON: the menus (the real click path, label and
/// shortcut of every command), the canvas context menu, the app's own commands, the tools and the panels, with the
/// icon each shows. Ignored (writes a file): `SX_DOCS_OUT=docs-site/data cargo test -p splinx-ui-egui --lib
/// export_for_docs -- --ignored`.
#[test]
#[ignore]
fn export_for_docs() {
    let dir = std::env::var("SX_DOCS_OUT").unwrap_or_else(|_| "/tmp/sx-docs".into());
    std::fs::create_dir_all(&dir).unwrap();
    // a document with a selection, so the menus list what they show while working
    let a = app();
    let tools: Vec<Value> = splinx_tools::catalog::all_tools()
        .map(|t| json!({"id": t.id, "label": t.label, "shortcut": t.shortcut, "icon": crate::icons::tool_icon(t.icon)}))
        .collect();
    let panels: Vec<Value> = ICON_PANELS.iter().map(|(id, label, icon)| json!({"id": id, "label": label, "icon": icon})).collect();
    let ui: Vec<Value> = crate::menus::UI_COMMANDS
        .iter()
        .map(|(id, label, shortcut, params)| json!({"id": id, "label": label, "shortcut": shortcut, "params": params}))
        .collect();
    let out = json!({
        "menus": crate::menus::menu_entries(&a),
        "context": crate::menus::context_entries(&a),
        "uiCommands": ui,
        "tools": tools,
        "panels": panels,
    });
    std::fs::write(format!("{dir}/app.json"), serde_json::to_string_pretty(&out).unwrap()).unwrap();
}

/// Each page of Edit › Preferences as a picture (light theme), for checking what a page shows. Ignored (GPU, writes
/// files): `SX_UI_OUT=dir cargo test -p splinx-ui-egui --lib render_preferences_pages -- --ignored`; one
/// `prefs-{category}.png` per category the dialog lists.
#[test]
#[ignore]
fn render_preferences_pages() {
    let dir = std::env::var("SX_UI_OUT").unwrap_or_else(|_| "/tmp/sx-ui".into());
    let _ = std::fs::create_dir_all(&dir);
    let mut cats: Vec<String> = splinx_engine::cmd::prefscmds::PREF_CATEGORIES.iter().map(|c| c.to_string()).collect();
    cats.extend([crate::agent::style_prefs::CATEGORY, crate::storage_prefs::CATEGORY].map(str::to_string));
    for c in cats {
        let mut a = app();
        crate::prefs_dialog::open(&mut a, Some(&c));
        // A category the dialog doesn't list opens on General: no picture for it.
        if a.ui.dialog.as_ref().is_some_and(|d| d.str("__category") == c) {
            shot(a, false, &format!("{dir}/prefs-{}.png", name(&c)));
        }
    }
}
