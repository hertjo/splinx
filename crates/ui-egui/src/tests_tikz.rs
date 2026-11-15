//! File › Import TikZ…: the dialog (code, preamble, Preview, Place) drawn in an offscreen window.
//! The steps that compile are skipped when tectonic isn't installed.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use splinx_doc::NodeKind;

use crate::SplinxApp;

fn latex() -> bool {
    splinx_engine::tex::find_tool("tectonic").is_some()
}

fn harness() -> Harness<'static, SplinxApp> {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    let mut fonts = false;
    let mut h = Harness::builder().with_size(vec2(1000.0, 800.0)).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            if !fonts {
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            let ctx = ui.ctx().clone();
            crate::equations::poll(app, &ctx);
            crate::dialogs::show(app, &ctx);
        },
        app,
    );
    h.run_steps(3);
    h
}

/// Frames until `done` holds (LaTeX runs on a thread of its own), at most a minute.
fn wait(h: &mut Harness<'_, SplinxApp>, done: impl Fn(&SplinxApp) -> bool) {
    for _ in 0..1200 {
        h.step();
        if done(h.state()) {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("timed out waiting for LaTeX");
}

fn set_code(h: &mut Harness<'_, SplinxApp>, code: &str) {
    h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("code".into(), json!(code));
    h.run_steps(2);
}

/// ⌘↩: Preview.
fn preview(h: &mut Harness<'_, SplinxApp>) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    h.run_steps(1);
}

fn figures(app: &SplinxApp) -> usize {
    let d = &app.session.active().unwrap().doc;
    d.layers
        .iter()
        .flat_map(|l| l.children().into_iter().flatten())
        .filter(|n| matches!(n.kind, NodeKind::Group { .. }) && n.name.as_deref() == Some("TikZ figure"))
        .count()
}

#[test]
fn import_tikz_dialog_previews_and_places() {
    let mut h = harness();
    // File › Import TikZ… (the menu runs the command without params).
    let r = h.state_mut().run("file.importTikz", json!({})).unwrap();
    assert_eq!(r, json!({"dialog": "importTikz"}));
    h.run_steps(3);
    for label in ["Import TikZ", "Optional: packages and macros the figure needs"] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
    assert!(h.query_by_label("Preview the figure here before placing it").is_some());
    // Place (OK, as ui.dialog.confirm presses it) without code says so and keeps the dialog.
    let e = crate::dialogs::confirm(h.state_mut()).unwrap_err();
    assert!(e.contains("Paste the TikZ code"), "{e}");
    h.run_steps(2);
    assert!(h.state().ui.dialog.is_some());
    if !latex() {
        return;
    }
    // A LaTeX error shows in the preview, with its line.
    set_code(&mut h, "\\begin{tikzpicture}\n\\drwa (0,0) circle (1);\n\\end{tikzpicture}");
    preview(&mut h);
    wait(&mut h, |a| a.tikz.preview.error.is_some());
    let e = h.state().tikz.preview.error.clone().unwrap();
    assert!(e.contains("line 2: Undefined control sequence"), "{e}");
    assert!(h.query_by_label_contains("line 2: Undefined control sequence").is_some());
    // Fixed: the preview shows the figure.
    set_code(&mut h, "\\begin{tikzpicture}\n\\fill[red] (0,0) circle (1);\n\\draw[->] (1.2,0) -- (3,1) node[right] {$x^2$};\n\\end{tikzpicture}");
    preview(&mut h);
    wait(&mut h, |a| a.tikz.preview.texture.is_some() && a.tikz.preview.requested.is_none());
    assert!(h.state().tikz.preview.error.is_none());
    let [w, ht] = h.state().tikz.preview.size;
    assert!(w > ht && w <= crate::tikz::PREVIEW_PX as usize, "{w} × {ht}");
    // Place: compiled already, so it lands at once, centred in the view, and the dialog closes.
    let _ = crate::dialogs::confirm(h.state_mut());
    h.run_steps(2);
    assert!(h.state().ui.dialog.is_none());
    assert_eq!(figures(h.state()), 1);
    // OK before any preview: compiled in the background, then placed.
    h.state_mut().run("file.importTikz", json!({})).unwrap();
    h.run_steps(2);
    set_code(&mut h, "\\draw[blue, dashed] (0,0) rectangle (2,1);");
    let _ = crate::dialogs::confirm(h.state_mut());
    h.run_steps(1);
    assert!(h.state().ui.dialog.is_some() && h.state().tikz.place.is_some(), "waits for LaTeX");
    wait(&mut h, |a| a.ui.dialog.is_none());
    assert_eq!(figures(h.state()), 2);
}

#[test]
fn tikz_text_is_recognised() {
    assert!(crate::tikz::is_tikz("% fig\n\\begin{tikzpicture}\\draw (0,0)--(1,1);\\end{tikzpicture}"));
    assert!(crate::tikz::is_tikz("\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}"));
    assert!(!crate::tikz::is_tikz("Use \\begin{tikzpicture} in your figures"));
    assert!(!crate::tikz::is_tikz("<svg/>"));
}
