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

use egui::{Color32, CornerRadius, vec2};
use serde_json::{Value, json};
use splinx_doc::{NodeId, Source, provenance};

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
    fn labels_name_the_callers() {
        let s = |lines: Vec<u32>| Source { run: 1, file: None, lines };
        assert_eq!(label(&s(vec![9])), "line 9");
        assert_eq!(label(&s(vec![9, 12, 14])), "line 9 \u{2190} 12, 14");
    }
}
