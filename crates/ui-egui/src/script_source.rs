//! Click to source: from a shape on the canvas to the line of the Script panel's script that drew
//! it.
//!
//! Objects a script draws keep where it drew them (`splinx_doc::Node::source`: the line, the
//! script's lines that called the code that drew it, and the panel's run). Only the last run's
//! objects link to the editor, whose text is the one that run ran.
//!
//! - Selecting an object (with the Script panel showing) bands its line in the editor and scrolls
//!   to it, the lines that called it more faintly; the cursor and the keyboard stay where they are.
//! - Show Source Line (`script.sourceOf`, the canvas's context menu, ⌘⌥L) does so for the
//!   selection and shows the panel.
//! - Holding ⌥ over an object with the Selection tools shows `line N` next to the pointer.
//! - The other way: the line the editor's cursor is on (while it has the keyboard) or the pointer
//!   is over outlines on the canvas every object it drew, or that code it called drew
//!   (`script.objectsOf {line?, select?}` lists or selects them).

use egui::{Color32, CornerRadius, vec2};
use serde_json::{Value, json};
use splinx_doc::{NodeId, Source, provenance};

use splinx_geom::{BezPath, Rect, Shape as _};

use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// The editor's link to what is selected on the canvas.
#[derive(Default)]
pub struct SourceLinks {
    /// The selection last looked at (document uid and its objects).
    seen: Option<(u64, Vec<NodeId>)>,
    /// The lines of the selected object's source: where it was drawn first, then its callers.
    pub linked: Vec<usize>,
    /// Scroll the editor to this line next frame (without moving its cursor).
    pub reveal: Option<usize>,
    /// The editor line under the pointer, and the cursor's line while the editor has the keyboard
    /// (the panel sets them every frame).
    pub hovered: Option<usize>,
    pub cursor: Option<usize>,
    /// What the canvas outlines for that line.
    pub glow: Option<Glow>,
    /// How many objects each line drew in the active document (the gutter's counts), with the
    /// document uid and revision and the run they were counted for.
    pub counts: Option<(CountKey, std::collections::BTreeMap<u32, usize>)>,
}

/// What line counts were counted for: the document's uid and revision and the run.
pub type CountKey = (u64, u64, u64);

/// The objects of one line, outlined on the canvas.
pub struct Glow {
    /// Document uid and revision, the line and the run it was worked out for.
    key: (u64, u64, usize, u64),
    pub line: usize,
    pub ids: Vec<NodeId>,
    /// Outlines and their bounds (at most [`MAX_GLOW`]).
    pub marks: Vec<(BezPath, Rect)>,
}

/// Objects outlined at most for a line.
pub const MAX_GLOW: usize = 5000;

/// The line whose objects the canvas outlines: the one under the pointer, else the cursor's.
pub fn glow_line(app: &SplinxApp) -> Option<usize> {
    let l = &app.script.source;
    l.hovered.or(l.cursor)
}

/// Keep the outlined objects in step with the line and the document (worked out again only when
/// either changes). True when what the canvas outlines changed.
fn update_glow(app: &mut SplinxApp) -> bool {
    let line = if app.script.runs > 0 && crate::script::panel_shown(app) { glow_line(app) } else { None };
    let Some((line, st)) = line.zip(app.session.active()) else {
        return app.script.source.glow.take().is_some_and(|g| !g.marks.is_empty());
    };
    let key = (st.uid, st.revision, line, app.script.runs);
    if app.script.source.glow.as_ref().is_some_and(|g| g.key == key) {
        return false;
    }
    let before = app.script.source.glow.as_ref().map(|g| (g.key.0, g.ids.clone()));
    let ids = objects_of(app, line);
    let marks = ids
        .iter()
        .take(MAX_GLOW)
        .filter_map(|id| st.doc.node(*id))
        .map(|n| {
            let o = crate::canvas::node_outline(n);
            let b = o.bounding_box();
            (o, b)
        })
        .collect();
    let changed = before.is_none_or(|(uid, old)| uid != key.0 || old != ids || !ids.is_empty());
    app.script.source.glow = Some(Glow { key, line, ids, marks });
    changed
}

/// The objects in the active document the last run drew at `line` (or code called from it).
pub fn objects_of(app: &SplinxApp, line: usize) -> Vec<NodeId> {
    let (Some(st), Ok(line)) = (app.session.active(), u32::try_from(line)) else { return vec![] };
    if app.script.runs == 0 {
        return vec![];
    }
    provenance::objects_of(&st.doc.layers, line, Some(app.script.runs), None)
}

/// `src` belongs to the last run of the panel's script (its line numbers are the editor's).
pub fn current(app: &SplinxApp, src: &Source) -> bool {
    app.script.runs > 0 && src.run == app.script.runs && src.file.is_none()
}

/// The source of `id` in the active document, when the last run drew it.
pub fn source_of(app: &SplinxApp, id: NodeId) -> Option<Source> {
    let st = app.session.active()?;
    provenance::source_of(&st.doc, id).filter(|s| current(app, s)).cloned()
}

/// The source of the first selected object that has one from the last run.
fn selection_source(app: &SplinxApp) -> Option<Source> {
    let st = app.session.active()?;
    st.selection.objects.iter().find_map(|id| provenance::source_of(&st.doc, *id).filter(|s| current(app, s)).cloned())
}

fn link(app: &mut SplinxApp, src: &Source) {
    let lines = app.ui.script.text.split('\n').count();
    app.script.source.linked = src.lines.iter().map(|l| (*l as usize).clamp(1, lines.max(1))).collect();
    app.script.source.reveal = app.script.source.linked.first().copied();
}

/// Per frame: a new selection links the editor to its line (or unlinks it).
pub fn poll(app: &mut SplinxApp) {
    if app.script.runs == 0 {
        return;
    }
    let now = app.session.active().map(|st| (st.uid, st.selection.objects.clone()));
    if now == app.script.source.seen {
        return;
    }
    app.script.source.seen = now;
    match selection_source(app) {
        Some(src) if crate::script::panel_shown(app) => link(app, &src),
        _ => app.script.source.linked.clear(),
    }
}

/// Per frame, after the panel: the canvas outlines the objects of the line under the pointer or
/// the cursor.
/// True when the canvas has to be drawn again (the canvas was drawn before the panel this frame).
pub fn after_panel(app: &mut SplinxApp) -> bool {
    let glow = update_glow(app);
    update_counts(app);
    glow
}

/// Count the objects of each line again when the document or the run changed.
fn update_counts(app: &mut SplinxApp) {
    let Some(st) = app.session.active().filter(|_| app.script.runs > 0) else {
        app.script.source.counts = None;
        return;
    };
    let key = (st.uid, st.revision, app.script.runs);
    if app.script.source.counts.as_ref().is_some_and(|c| c.0 == key) {
        return;
    }
    let counts = provenance::line_counts(&st.doc.layers, Some(app.script.runs), None);
    app.script.source.counts = Some((key, counts));
}

/// The gutter's count of `line` was clicked: select its objects (and show their document).
pub fn select_line(app: &mut SplinxApp, line: usize) {
    // An error here means nothing to select, which the count wouldn't show.
    let _ = objects_command(app, &json!({"line": line, "select": true}));
}

/// `script.objectsOf {line?, select?}`: the objects the last run drew at `line` (default: the
/// cursor's line) in the active document → `{line, ids, count}`; `select` selects them.
pub fn objects_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let line = match p.get("line") {
        None | Some(Value::Null) => app.script.cursor.0,
        Some(v) => v.as_u64().filter(|l| *l >= 1).and_then(|l| usize::try_from(l).ok()).ok_or("line must be a line number (1 or more)")?,
    };
    let ids = objects_of(app, line);
    if p.get("select").and_then(Value::as_bool).unwrap_or(false) {
        app.run("select.set", json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))?;
    }
    Ok(json!({"line": line, "count": ids.len(), "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

/// Outline the objects of the line under the pointer or the cursor.
pub fn paint_glow(app: &SplinxApp, ui: &egui::Ui, p: &egui::Painter, xf: &crate::canvas::Xf) {
    let Some(g) = app.script.source.glow.as_ref() else { return };
    let Some(st) = app.session.active() else { return };
    if g.key.0 != st.uid || g.marks.is_empty() {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let clip = p.clip_rect();
    for (outline, bounds) in &g.marks {
        if !xf.rect_to_screen(*bounds).expand(8.0).intersects(clip) {
            continue;
        }
        for line in crate::canvas::to_screen_path(outline, xf) {
            // A soft halo, then a line that reads on any fill.
            p.add(egui::Shape::line(line.clone(), egui::Stroke::new(7.0, t.accent.gamma_multiply(0.35))));
            p.add(egui::Shape::line(line, egui::Stroke::new(2.0, t.accent_strong)));
        }
    }
}

/// Whether Show Source Line can run: something selected that the last run drew.
pub fn can_show(app: &SplinxApp) -> bool {
    selection_source(app).is_some()
}

/// `script.sourceOf {id?, goto?}`: the source of `id` (default: the selection) → `{id, line,
/// lines, file, run, current}` or null; with `goto` (default true) and a source of the last run,
/// the editor shows its line.
pub fn command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let st = app.session.active().ok_or("no document")?;
    let id = match p.get("id") {
        None | Some(Value::Null) => {
            let found = st.selection.objects.iter().find(|id| provenance::source_of(&st.doc, **id).is_some());
            match found.or(st.selection.objects.first()) {
                Some(id) => *id,
                None => return Err("select an object, or pass its id".into()),
            }
        }
        Some(v) => NodeId(v.as_u64().ok_or("id must be an object id")?),
    };
    if st.doc.node(id).is_none() {
        return Err(format!("no such object {id}"));
    }
    let Some(src) = provenance::source_of(&st.doc, id).cloned() else { return Ok(Value::Null) };
    let is_current = current(app, &src);
    if is_current && p.get("goto").and_then(Value::as_bool).unwrap_or(true) {
        if !crate::script::panel_shown(app) {
            // An error here is only a bad panel name, which this isn't.
            let _ = app.run("window.panel", json!({"panel": "script"}));
        }
        link(app, &src);
    }
    Ok(json!({"id": id.0, "line": src.line(), "lines": src.lines, "file": src.file, "run": src.run, "current": is_current}))
}

/// The label ⌥ shows over an object: `line 9`, `line 9 ← 12, 14` with its callers.
pub fn label(src: &Source) -> String {
    let mut s = format!("line {}", src.line());
    if src.lines.len() > 1 {
        let callers: Vec<String> = src.lines.iter().skip(1).map(u32::to_string).collect();
        s.push_str(" \u{2190} ");
        s.push_str(&callers.join(", "));
    }
    s
}

/// With ⌥ held over an object the last run drew: its line next to the pointer.
pub fn paint_hover(app: &SplinxApp, ui: &egui::Ui, p: &egui::Painter, xf: &crate::canvas::Xf) {
    if app.script.runs == 0 || !ui.input(|i| i.modifiers.alt) {
        return;
    }
    let Some(h) = app.hover_doc else { return };
    if app.session.tool_busy() || !matches!(app.session.tool_id(), "selection" | "directSelection" | "groupSelection") {
        return;
    }
    let Some(hit) = crate::canvas::hit_at(app, h, xf.zoom) else { return };
    let Some(src) = source_of(app, hit.leaf) else { return };
    let t = Tokens::get(ui.ctx());
    let at = xf.to_screen(h);
    let galley = p.layout_no_wrap(label(&src), theme::mono(11.5), Color32::WHITE);
    let rect = egui::Rect::from_min_size(at + vec2(14.0, 14.0), galley.size() + vec2(12.0, 6.0));
    p.rect_filled(rect, CornerRadius::same(4), t.accent_strong);
    p.galley(rect.min + vec2(6.0, 3.0), galley, Color32::WHITE);
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};

    use serde_json::json;
    use splinx_engine::Session;

    use super::*;
    use crate::control::{ControlRequest, Outcome};
    use crate::{ScriptEvent, ScriptJob, ScriptRun, Services};

    pub type EventSender = Arc<Mutex<Option<Sender<ScriptEvent>>>>;

    /// An app with a figure document, the Script panel showing and a script runner the test drives.
    pub fn app() -> (SplinxApp, EventSender) {
        let sender: EventSender = Arc::new(Mutex::new(None));
        let s = sender.clone();
        let services = Services {
            run_script: Some(Box::new(move |_: &ScriptJob| {
                let (tx, rx) = channel();
                *s.lock().unwrap() = Some(tx);
                Ok(ScriptRun { path: "/tmp/sx-run/fig.py".into(), events: rx, stop: Box::new(|| {}) })
            })),
            start_control: Some(Box::new(|| {
                let (_tx, rx) = channel();
                Ok((54321, rx))
            })),
            ..Default::default()
        };
        let mut app = SplinxApp::new(Session::new(), services);
        app.run("file.new", json!({"name": "fig", "width": 300, "height": 200})).unwrap();
        app.ui.script.text = (1..=40).map(|i| format!("x{i} = {i}")).collect::<Vec<_>>().join("\n");
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        (app, sender)
    }

    /// A rectangle the script draws at `line` (with its callers in `lines`) → its id.
    pub fn draw(app: &mut SplinxApp, x: f64, line: u64, lines: Value) -> u64 {
        let params =
            json!({"command": "shape.rectangle", "params": {"x": x, "y": 10, "width": 20, "height": 20}, "source": {"line": line, "lines": lines}});
        let (req, _rx) = ControlRequest::new("engine.execute", params);
        let Outcome::Done(r) = crate::control::handle(app, &egui::Context::default(), &req) else { panic!("not done") };
        r["result"]["id"].as_u64().unwrap()
    }

    pub fn end_run(app: &mut SplinxApp, sender: &EventSender) {
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Exit(Some(0))).unwrap();
        crate::script::poll(app, &egui::Context::default());
    }

    #[test]
    fn selecting_a_drawn_object_links_the_editor_to_its_line() {
        let (mut app, sender) = app();
        app.run("script.run", json!({})).unwrap();
        let a = draw(&mut app, 10.0, 9, json!([9, 30]));
        let b = draw(&mut app, 60.0, 12, json!([12]));
        end_run(&mut app, &sender);
        app.run("select.set", json!({"ids": [a]})).unwrap();
        poll(&mut app);
        assert_eq!(app.script.source.linked, vec![9, 30]);
        assert_eq!(app.script.source.reveal, Some(9));
        assert!(crate::menus::enabled(&app, "script.sourceOf"));
        app.script.source.reveal = None;
        poll(&mut app);
        assert_eq!(app.script.source.reveal, None, "only a new selection scrolls");
        app.run("select.set", json!({"ids": [b]})).unwrap();
        poll(&mut app);
        assert_eq!(app.script.source.linked, vec![12]);
        app.run("select.none", json!({})).unwrap();
        poll(&mut app);
        assert!(app.script.source.linked.is_empty());
        assert!(!crate::menus::enabled(&app, "script.sourceOf"));
        // The command: an object's source (or the selection's), and the editor shows it.
        let r = app.run("script.sourceOf", json!({"id": a})).unwrap();
        assert_eq!((r["line"].clone(), r["current"].clone()), (json!(9), json!(true)), "{r}");
        assert_eq!(app.script.source.linked, vec![9, 30]);
        assert!(app.run("script.sourceOf", json!({})).is_err(), "nothing selected");
        // A new run: the old objects no longer link to the editor's lines.
        app.run("script.run", json!({})).unwrap();
        let r = app.run("script.sourceOf", json!({"id": b})).unwrap();
        assert_eq!(r["current"], false, "{r}");
        app.run("select.set", json!({"ids": [b]})).unwrap();
        assert!(!crate::menus::enabled(&app, "script.sourceOf"));
    }

    #[test]
    fn show_source_line_is_in_the_context_menu_of_drawn_objects() {
        let (mut app, sender) = app();
        app.run("script.run", json!({})).unwrap();
        let a = draw(&mut app, 10.0, 5, json!([5]));
        end_run(&mut app, &sender);
        let has = |app: &SplinxApp| crate::menus::context_entries(app).iter().any(|e| e.command.as_deref() == Some("script.sourceOf"));
        app.run("select.set", json!({"ids": [a]})).unwrap();
        assert!(has(&app));
        app.run("shape.ellipse", json!({"x": 0, "y": 0, "width": 5, "height": 5})).unwrap();
        assert!(!has(&app), "drawn by hand: no source");
    }

    #[test]
    fn a_line_outlines_the_objects_it_drew() {
        let (mut app, sender) = app();
        app.run("script.run", json!({})).unwrap();
        let a = draw(&mut app, 10.0, 9, json!([9, 30]));
        let b = draw(&mut app, 60.0, 9, json!([9, 31]));
        let c = draw(&mut app, 110.0, 12, json!([12]));
        end_run(&mut app, &sender);
        app.script.source.cursor = Some(9);
        assert!(after_panel(&mut app), "new outlines: the canvas is drawn again");
        assert!(!after_panel(&mut app), "the same: nothing to redraw");
        let g = app.script.source.glow.as_ref().unwrap();
        assert_eq!((g.line, g.ids.clone(), g.marks.len()), (9, vec![NodeId(a), NodeId(b)], 2));
        // The pointer's line wins over the cursor's; a caller's line outlines what it called.
        app.script.source.hovered = Some(31);
        after_panel(&mut app);
        assert_eq!(app.script.source.glow.as_ref().unwrap().ids, vec![NodeId(b)]);
        app.script.source.hovered = None;
        app.script.source.cursor = Some(3);
        after_panel(&mut app);
        assert!(app.script.source.glow.as_ref().unwrap().ids.is_empty());
        app.script.source.cursor = None;
        after_panel(&mut app);
        assert!(app.script.source.glow.is_none(), "editor without the keyboard: nothing outlined");
        // The command lists and selects them.
        let r = app.run("script.objectsOf", json!({"line": 12, "select": true})).unwrap();
        assert_eq!((r["count"].clone(), r["ids"].clone()), (json!(1), json!([c])), "{r}");
        assert_eq!(app.session.active().unwrap().selection.objects, vec![NodeId(c)]);
        assert!(app.run("script.objectsOf", json!({"line": 0})).is_err());
        // A new run: until it draws, the old objects belong to no line.
        app.run("script.run", json!({})).unwrap();
        assert_eq!(app.run("script.objectsOf", json!({"line": 9})).unwrap()["count"], 0);
    }

    #[test]
    fn the_canvas_outlines_the_cursor_lines_objects() {
        let (mut app, sender) = app();
        app.run("script.run", json!({})).unwrap();
        draw(&mut app, 10.0, 4, json!([4]));
        end_run(&mut app, &sender);
        app.script.source.cursor = Some(4);
        after_panel(&mut app);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, false);
        let count = |app: &mut SplinxApp| {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 700.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(app, ui));
            out.textures_delta.clear();
            let accent = Tokens::get(&ctx).accent_strong;
            fn walk(s: &egui::Shape, accent: Color32, n: &mut usize) {
                match s {
                    egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == accent) => *n += 1,
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, accent, n)),
                    _ => {}
                }
            }
            let mut n = 0;
            out.shapes.iter().for_each(|c| walk(&c.shape, accent, &mut n));
            n
        };
        assert!(count(&mut app) >= 1, "the rectangle of line 4 outlined");
        app.script.source.cursor = None;
        after_panel(&mut app);
        assert_eq!(count(&mut app), 0);
    }

    #[test]
    fn the_gutter_counts_each_lines_objects_and_a_click_selects_them() {
        let (mut app, sender) = app();
        app.ui.script.text = "a = 1\nb = 2\nc = 3".into();
        app.run("script.run", json!({})).unwrap();
        let ids: Vec<u64> = (0..12).map(|k| draw(&mut app, 10.0 + 12.0 * f64::from(k), 2, json!([2, 3]))).collect();
        draw(&mut app, 200.0, 3, json!([3]));
        end_run(&mut app, &sender);
        after_panel(&mut app);
        let counts = app.script.source.counts.as_ref().unwrap().1.clone();
        assert_eq!(counts.into_iter().collect::<Vec<_>>(), vec![(2, 12), (3, 13)]);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, false);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0));
        let frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| crate::dock::show(app, ui));
            out.textures_delta.clear();
            out
        };
        frame(&mut app, vec![]);
        let out = frame(&mut app, vec![]);
        // The count "12" (no line is numbered 12) where it was painted.
        fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.0),
                egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        let at = out.shapes.iter().find_map(|c| find(&c.shape, "12")).expect("the count is shown");
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&mut app, vec![egui::Event::PointerMoved(at)]);
        frame(&mut app, vec![press(true)]);
        frame(&mut app, vec![press(false)]);
        let selected: Vec<u64> = app.session.active().unwrap().selection.objects.iter().map(|i| i.0).collect();
        assert_eq!(selected, ids);
    }

    #[test]
    fn counts_read_past_ninety_nine() {
        assert_eq!(crate::code_editor::count_label(7), "7");
        assert_eq!(crate::code_editor::count_label(250), "99+");
    }

    #[test]
    fn labels_name_the_callers() {
        let s = |lines: Vec<u32>| Source { run: 1, file: None, lines };
        assert_eq!(label(&s(vec![9])), "line 9");
        assert_eq!(label(&s(vec![9, 12, 14])), "line 9 \u{2190} 12, 14");
    }
}
