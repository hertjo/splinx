//! A text field with the keyboard owns the text-editing chords (⌘A, ⌘C/⌘X/⌘V, ⌘Z/⌘⇧Z, word and
//! line moves): the system menu bar's commands bound to them go to the field, and the keyboard's
//! never reach the canvas, while other command shortcuts still fire. With the canvas focused the
//! commands act on the document as before.

use egui::{Key, KeyboardShortcut, Modifiers};
use serde_json::json;
use splinx_engine::cmd::clipboard::TEXT;

use crate::shortcuts::{self, is_text_chord};
use crate::tests_sysclip::{app as app_with_clipboard, copy_elsewhere};
use crate::{SplinxApp, theme};

/// One frame as the desktop host runs it: the input hook (synthetic input), the keyboard
/// shortcuts, then the dock with the Script panel.
fn frame(app: &mut SplinxApp, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
    let mut raw = egui::RawInput { time: Some(time), events, screen_rect: Some(screen), ..Default::default() };
    app.raw_input_hook(&mut raw);
    let mut out = ctx.run_ui(raw, |ui| {
        shortcuts::handle(app, ui.ctx());
        crate::dock::show(app, ui);
    });
    out.textures_delta.clear();
}

fn key(key: Key, modifiers: Modifiers) -> Vec<egui::Event> {
    let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    vec![ev(true), ev(false)]
}

/// A document with two squares, nothing selected, the system clipboard holding `clip`, and the
/// Script panel's editor holding `code` with the keyboard and its cursor at the end.
fn editing(code: &str, clip: &str) -> (SplinxApp, egui::Context, egui::Id) {
    let (mut app, board) = app_with_clipboard();
    copy_elsewhere(&board, vec![(TEXT, clip.as_bytes().to_vec())]);
    for x in [10, 50] {
        app.run("shape.rectangle", json!({"x": x, "y": 10, "width": 20, "height": 20})).unwrap();
    }
    app.run("select.none", json!({})).unwrap();
    app.run("window.panel", json!({"panel": "script"})).unwrap();
    app.run("script.setText", json!({"text": code})).unwrap();
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, true);
    frame(&mut app, &ctx, 0.0, vec![]);
    app.run("script.goto", json!({"line": 1})).unwrap();
    frame(&mut app, &ctx, 0.1, vec![]);
    let id = ctx.memory(|m| m.focused()).expect("the editor has the keyboard");
    assert!(ctx.text_edit_focused());
    set_cursor(&ctx, id, code.chars().count());
    (app, ctx, id)
}

fn set_cursor(ctx: &egui::Context, id: egui::Id, at: usize) {
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(at))));
    st.store(ctx, id);
}

/// The editor's selection, as (start, end) characters.
fn selection(ctx: &egui::Context, id: egui::Id) -> (usize, usize) {
    let r = egui::text_edit::TextEditState::load(ctx, id).unwrap().cursor.char_range().unwrap();
    let (a, b) = (r.primary.index.0, r.secondary.index.0);
    (a.min(b), a.max(b))
}

fn selected(app: &SplinxApp) -> usize {
    app.session.active().unwrap().selection.len()
}

fn objects(app: &SplinxApp) -> usize {
    app.session.active().unwrap().doc.layers[0].children().unwrap().len()
}

#[test]
fn text_chords_are_the_editing_ones() {
    let sc = |m, k| KeyboardShortcut::new(m, k);
    let cmd = Modifiers::COMMAND;
    for (m, k) in [
        (cmd, Key::A),
        (cmd, Key::C),
        (cmd, Key::X),
        (cmd, Key::V),
        (cmd | Modifiers::SHIFT, Key::V),
        (cmd, Key::Z),
        (cmd | Modifiers::SHIFT, Key::Z),
        (Modifiers::ALT, Key::ArrowLeft),
        (Modifiers::ALT | Modifiers::SHIFT, Key::ArrowRight),
        (cmd, Key::ArrowLeft),
        (cmd | Modifiers::SHIFT, Key::ArrowDown),
        (Modifiers::NONE, Key::Backspace),
        (Modifiers::ALT, Key::Backspace),
        (cmd, Key::Delete),
        (cmd, Key::Enter),
        (cmd, Key::Slash),
    ] {
        assert!(is_text_chord(&sc(m, k)), "{m:?} {k:?}");
    }
    for (m, k) in [
        (cmd, Key::S),
        (cmd, Key::E),
        (cmd, Key::D),
        (cmd, Key::Y),
        (cmd | Modifiers::SHIFT, Key::A),
        (cmd | Modifiers::ALT, Key::ArrowRight),
        (Modifiers::NONE, Key::ArrowLeft),
        (cmd | Modifiers::ALT, Key::Z),
    ] {
        assert!(!is_text_chord(&sc(m, k)), "{m:?} {k:?}");
    }
}

#[test]
fn select_all_from_the_menu_bar_selects_the_editors_text_not_the_objects() {
    let code = "x = 1\ny = 2";
    let (mut app, ctx, id) = editing(code, "");
    shortcuts::menu_command(&mut app, &ctx, "select.all", json!({}));
    frame(&mut app, &ctx, 0.2, vec![]);
    assert_eq!(selection(&ctx, id), (0, code.chars().count()), "the whole text is selected");
    assert_eq!(selected(&app), 0, "no objects selected");
    // The keyboard's ⌘A (no menu bar) too.
    set_cursor(&ctx, id, 0);
    frame(&mut app, &ctx, 0.3, key(Key::A, Modifiers::COMMAND));
    assert_eq!(selection(&ctx, id), (0, code.chars().count()));
    assert_eq!(selected(&app), 0);
}

#[test]
fn paste_from_the_menu_bar_inserts_the_clipboards_text() {
    // Text copied in another app, Windows line breaks and all, and a lot of it.
    let big: String = (0..2000).map(|i| format!("v{i} = {i}\r\n")).collect();
    let (mut app, ctx, _) = editing("# top\n", &big);
    let before = objects(&app);
    shortcuts::menu_command(&mut app, &ctx, "edit.paste", json!({}));
    frame(&mut app, &ctx, 0.2, vec![]);
    let want = format!("# top\n{}", big.replace("\r\n", "\n"));
    assert_eq!(app.ui.script.text, want, "pasted as typed, with \\n line breaks");
    assert!(app.ui.script.dirty);
    assert_eq!(objects(&app), before, "nothing pasted on the canvas");
    // A paste the window gets itself (the web, no menu bar) loses its \r too.
    frame(&mut app, &ctx, 0.3, vec![egui::Event::Paste("a\r\nb\rc".into())]);
    assert!(app.ui.script.text.ends_with("a\nb\nc"), "{:?}", &app.ui.script.text[app.ui.script.text.len() - 10..]);
    assert_eq!(objects(&app), before);
}

#[test]
fn copy_and_cut_from_the_menu_bar_take_the_editors_selection() {
    let (mut app, ctx, id) = editing("alpha beta", "");
    let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(6), egui::text::CCursor::new(10))));
    st.store(&ctx, id);
    let before = objects(&app);
    shortcuts::menu_command(&mut app, &ctx, "edit.cut", json!({}));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
    let mut raw = egui::RawInput { time: Some(0.2), screen_rect: Some(screen), ..Default::default() };
    app.raw_input_hook(&mut raw);
    let out = ctx.run_ui(raw, |ui| {
        shortcuts::handle(&mut app, ui.ctx());
        crate::dock::show(&mut app, ui);
    });
    let copied: Vec<_> = out
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, ["beta"], "the field's text goes to the clipboard");
    assert_eq!(app.ui.script.text, "alpha ");
    assert_eq!(objects(&app), before, "no objects cut");
}

#[test]
fn undo_from_the_menu_bar_undoes_typing_not_the_document() {
    let (mut app, ctx, _) = editing("a = 1", "");
    let before = objects(&app);
    frame(&mut app, &ctx, 2.0, vec![egui::Event::Text("23".into())]);
    frame(&mut app, &ctx, 4.0, vec![]);
    assert_eq!(app.ui.script.text, "a = 123");
    shortcuts::menu_command(&mut app, &ctx, "edit.undo", json!({}));
    frame(&mut app, &ctx, 4.1, vec![]);
    assert_eq!(app.ui.script.text, "a = 1", "the typing is undone");
    assert_eq!(objects(&app), before, "the document keeps its squares");
    shortcuts::menu_command(&mut app, &ctx, "edit.redo", json!({}));
    frame(&mut app, &ctx, 4.2, vec![]);
    assert_eq!(app.ui.script.text, "a = 123", "and redone");
    // The keyboard's ⌘Z as well.
    frame(&mut app, &ctx, 4.3, key(Key::Z, Modifiers::COMMAND));
    assert_eq!(app.ui.script.text, "a = 1");
    assert_eq!(objects(&app), before);
}

#[test]
fn editing_keys_stay_in_the_editor() {
    let (mut app, ctx, id) = editing("one two", "");
    app.run("select.all", json!({})).unwrap();
    let (x0, _) = first_left(&app);
    // ⌥← moves by word, Backspace deletes a character: no nudge, no clearing the selection.
    frame(&mut app, &ctx, 0.2, key(Key::ArrowLeft, Modifiers::ALT));
    assert_eq!(selection(&ctx, id), (4, 4));
    frame(&mut app, &ctx, 0.3, key(Key::Backspace, Modifiers::NONE));
    assert_eq!(app.ui.script.text, "onetwo");
    frame(&mut app, &ctx, 0.4, key(Key::ArrowRight, Modifiers::SHIFT | Modifiers::COMMAND));
    let (a, b) = selection(&ctx, id);
    assert!(a == 3 && b > 3, "⇧ extends the text's selection: {a}..{b}");
    assert_eq!(selected(&app), 2, "the objects stay selected");
    assert_eq!(first_left(&app).0, x0, "and where they were");
}

#[test]
fn other_command_shortcuts_still_fire_while_typing() {
    let (mut app, ctx, _) = editing("x", "");
    let outline = |app: &SplinxApp| app.ui.view.outline;
    let was = outline(&app);
    frame(&mut app, &ctx, 0.2, key(Key::Y, Modifiers::COMMAND));
    assert_ne!(outline(&app), was, "⌘Y toggles Outline");
    assert_eq!(app.ui.script.text, "x");
}

#[test]
fn with_the_canvas_focused_the_commands_act_on_the_document() {
    let (mut app, ctx, _) = editing("x = 1", "");
    ctx.memory_mut(|m| m.surrender_focus(m.focused().unwrap()));
    frame(&mut app, &ctx, 0.2, vec![]);
    assert!(!ctx.text_edit_focused());
    shortcuts::menu_command(&mut app, &ctx, "select.all", json!({}));
    frame(&mut app, &ctx, 0.3, vec![]);
    assert_eq!(selected(&app), 2, "⌘A selects every object");
    let before = objects(&app);
    frame(&mut app, &ctx, 0.4, key(Key::Backspace, Modifiers::NONE));
    assert_eq!(objects(&app), before - 2, "Backspace clears them");
    shortcuts::menu_command(&mut app, &ctx, "edit.undo", json!({}));
    frame(&mut app, &ctx, 0.5, vec![]);
    assert_eq!(objects(&app), before, "⌘Z undoes the document");
    assert_eq!(app.ui.script.text, "x = 1");
}

fn first_left(app: &SplinxApp) -> (f64, f64) {
    let d = app.session.active().unwrap();
    let b = d.doc.layers[0].children().unwrap()[0].geometric_bounds().unwrap();
    (b.x0, b.y0)
}
