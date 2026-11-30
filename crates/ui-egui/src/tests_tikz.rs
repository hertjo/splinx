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
    // File › Import TikZ… (the menu runs the command without params): it opens on an example.
    let r = h.state_mut().run("file.importTikz", json!({})).unwrap();
    assert_eq!(r, json!({"dialog": "importTikz"}));
    h.run_steps(3);
    for label in [
        "Import TikZ",
        "Packages and macros the figure needs (optional)",
        "Examples",
        "Natural size (1 pt = 1 pt)",
        "Editable text",
        "Outlines",
        "Live preview",
    ] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
    // Place (OK, as ui.dialog.confirm presses it) without code says so and keeps the dialog.
    set_code(&mut h, "  ");
    let e = crate::dialogs::confirm(h.state_mut()).unwrap_err();
    assert!(e.contains("TikZ code"), "{e}");
    h.run_steps(2);
    assert!(h.state().ui.dialog.is_some());
    if !latex() {
        return;
    }
    // A LaTeX error shows in the preview, and its line is marked in the code with the message.
    set_code(&mut h, "\\begin{tikzpicture}\n\\drwa (0,0) circle (1);\n\\end{tikzpicture}");
    preview(&mut h);
    wait(&mut h, |a| a.tikz.preview.error.is_some());
    let e = h.state().tikz.preview.error.clone().unwrap();
    assert!(e.contains("line 2: Undefined control sequence"), "{e}");
    assert!(h.query_by_label_contains("line 2: Undefined control sequence").is_some());
    let (preamble, line, msg) = crate::dialogs::import_tikz::error_line(&e).unwrap();
    assert_eq!((preamble, line), (false, 2));
    assert!(msg.starts_with("Undefined control sequence"), "{msg}");
    assert_eq!(crate::dialogs::import_tikz::error_line("preamble line 1: no").map(|(p, n, _)| (p, n)), Some((true, 1)));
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
    // Opened again: the code used last is back.
    h.state_mut().run("file.importTikz", json!({})).unwrap();
    h.run_steps(2);
    assert!(h.state().ui.dialog.as_ref().unwrap().str("code").contains("\\fill[red]"));
    // Place before any preview, at a set width: compiled in the background, then placed.
    set_code(&mut h, "\\draw[blue, dashed] (0,0) rectangle (2,1);");
    {
        let d = h.state_mut().ui.dialog.as_mut().unwrap();
        d.fields.insert("size".into(), json!("width"));
        d.fields.insert("width".into(), json!(144.0));
        d.fields.insert("live".into(), json!(false));
    }
    let _ = crate::dialogs::confirm(h.state_mut());
    h.run_steps(1);
    assert!(h.state().ui.dialog.is_some() && h.state().tikz.place.is_some(), "waits for LaTeX");
    assert!(h.query_by_label_contains("Compiling…").is_some(), "the time it takes shows");
    wait(&mut h, |a| a.ui.dialog.is_none());
    assert_eq!(figures(h.state()), 2);
    let sel = h.state().session.active().unwrap().selection.objects[0];
    let info = h.state_mut().session.execute("tikz.inspect", &json!({"id": sel.0})).unwrap();
    assert!((info["size"][0].as_f64().unwrap() * info["scale"].as_f64().unwrap() - 144.0).abs() < 1e-6, "{info}");
}

#[test]
fn the_examples_menu_inserts_a_snippet_and_the_preview_follows_typing() {
    let mut h = harness();
    h.state_mut().run("file.importTikz", json!({})).unwrap();
    h.run_steps(3);
    h.get_by_label("Examples").click();
    h.run_steps(2);
    let entries: Vec<&str> = splinx_engine::tikz_examples::EXAMPLES.iter().map(|e| e.label).collect();
    for label in &entries {
        assert!(h.query_by_label(label).is_some(), "{label} in the menu (preview error: {:?})", h.state().tikz.preview.error);
    }
    assert!(entries.iter().any(|l| l.starts_with("Transformer")));
    h.get_by_label("Commutative diagram (tikz-cd)").click();
    h.run_steps(2);
    let code = h.state().ui.dialog.as_ref().unwrap().str("code");
    assert!(code.contains("\\begin{tikzcd}"), "{code}");
    if !latex() {
        return;
    }
    // The example is previewed at once.
    wait(&mut h, |a| a.tikz.preview.texture.is_some() && a.tikz.preview.requested.is_none());
    // Typing: a preview about 0.7 s after it stops (and not before).
    set_code(&mut h, "\\draw[green] (0,0) -- (2,2);");
    let now = h.ctx.input(|i| i.time);
    h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("__edited".into(), json!(now));
    h.run_steps(2);
    assert!(h.state().tikz.preview.requested.is_none(), "not while typing");
    for _ in 0..120 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
        if h.state().tikz.preview.requested.is_some() || h.state().tikz.preview.src.as_ref().is_some_and(|s| s.code.contains("green")) {
            break;
        }
    }
    wait(&mut h, |a| a.tikz.preview.src.as_ref().is_some_and(|s| s.code.contains("green")) && a.tikz.preview.requested.is_none());
    // Back to the example: its picture was kept, so it shows at once.
    set_code(&mut h, &code);
    preview(&mut h);
    assert!(h.state().tikz.preview.requested.is_none() && h.state().tikz.preview.src.as_ref().is_some_and(|s| s.code == code));
}

#[test]
fn edit_tikz_updates_the_figure_in_place() {
    if !latex() {
        return;
    }
    let mut h = harness();
    let r = h.state_mut().run("file.importTikz", json!({"code": "\\draw (0,0) rectangle (2,1);", "at": [120, 90], "labels": "outlines"})).unwrap();
    h.run_steps(1);
    // Placed straight away (headless engine call) only when compiled: wait for the background.
    let id = match r.get("id").and_then(serde_json::Value::as_u64) {
        Some(id) => id,
        None => {
            wait(&mut h, |a| a.tikz.place.is_none());
            h.state().session.active().unwrap().selection.objects[0].0
        }
    };
    h.state_mut().run("object.rotate", json!({"angle": 20})).unwrap();
    let before = h.state_mut().session.execute("tikz.inspect", &json!({"id": id})).unwrap();
    // Object › Edit TikZ… (enabled with the figure selected) opens the dialog on its code.
    assert!(crate::tikz::selected_figure(h.state()) == Some(id));
    let r = h.state_mut().run("object.editTikz", json!({})).unwrap();
    assert_eq!(r["replace"], id);
    h.run_steps(3);
    assert!(h.query_all_by_label("Edit TikZ").next().is_some());
    assert!(h.query_by_label("Keep its size and place").is_some());
    assert_eq!(h.state().ui.dialog.as_ref().unwrap().str("code"), "\\draw (0,0) rectangle (2,1);");
    set_code(&mut h, "\\draw[red] (0,0) rectangle (3,1);");
    let _ = crate::dialogs::confirm(h.state_mut());
    wait(&mut h, |a| a.ui.dialog.is_none());
    let after = h.state_mut().session.execute("tikz.inspect", &json!({"id": id})).unwrap();
    assert_eq!(after["code"], "\\draw[red] (0,0) rectangle (3,1);");
    for i in 0..2 {
        assert!((after["center"][i].as_f64().unwrap() - before["center"][i].as_f64().unwrap()).abs() < 1e-6, "{before} {after}");
    }
    assert!((after["rotation"].as_f64().unwrap() - before["rotation"].as_f64().unwrap()).abs() < 1e-6);
    assert_eq!(figures(h.state()), 1, "replaced, not added");
    // A double-click on the figure opens it too.
    let c = after["center"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    h.state_mut().run("select.none", json!({})).unwrap();
    let view = h.state().view_info();
    let p = splinx_tools::PointerEvent::new(splinx_tools::PointerKind::DoubleClick, c[0] + 30.0, c[1]);
    crate::canvas::dispatch(h.state_mut(), &p, view);
    let _ = p;
    assert_eq!(h.state().tikz.editing, Some(id), "double-click edits the figure");
    // The task bar offers Edit TikZ for a selected figure.
    h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
    let st = h.state().session.active().unwrap();
    let items = crate::canvas::task_items(&st.doc, &st.selection);
    assert!(items.iter().any(|t| t.command == "object.editTikz"), "{items:?}");
}

#[test]
fn tikz_text_is_recognised() {
    assert!(crate::tikz::is_tikz("% fig\n\\begin{tikzpicture}\\draw (0,0)--(1,1);\\end{tikzpicture}"));
    assert!(crate::tikz::is_tikz("\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}"));
    assert!(!crate::tikz::is_tikz("Use \\begin{tikzpicture} in your figures"));
    assert!(!crate::tikz::is_tikz("<svg/>"));
    // ⌘/ in the TikZ editor comments lines out with %.
    assert_eq!(crate::code_editor::toggle_comment_with("\\draw a;\n\\draw b;", 0, 12, '%').text, "% \\draw a;\n% \\draw b;");
    assert!(crate::tikz::is_tikz("\\begin{circuitikz}\\draw (0,0) to[R] (2,0);\\end{circuitikz}"));
}
