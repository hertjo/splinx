//! What a script run changed, on the canvas: the Script panel snapshots each document a run
//! touches, compares it with what the run left ([`crate::script_diff`]) and highlights the
//! difference over the art, without touching the document (no undo step, no unsaved changes).
//!
//! **Snapshots.** While a script runs, the first control request it sends with a document active
//! takes a snapshot of that document ([`before_request`], called by [`crate::control::handle`])
//! before the request runs: in live mode the package activates the figure's document, then
//! deletes and redraws its art, so the snapshot holds the previous run's figure. A snapshot is
//! the document's layer list (shared `Arc`s: no copy of the art). No call from the script is
//! needed, whichever document it draws into. When the run ends, the snapshots of documents whose
//! revision moved are compared with their art now (the active one wins); an empty snapshot (a
//! figure's first run) shows nothing.
//!
//! **Overlay.** Added objects are outlined in `diff_added`, changed ones in `diff_changed` (their
//! old outline dashed beside them), removed ones as a dashed ghost of their old outline in
//! `diff_removed`. It holds for a second and fades out by 2.5 s (repaints are asked for only
//! while it fades); Show Changes (`script.showChanges`) keeps it until the next run. At most
//! [`MAX_MARKS`] objects are outlined, a note counts the rest.
//!
//! **Compare.** Holding the Script toolbar's Previous button (or `script.compare {on: true}`)
//! renders the document the run started from instead of the current one (a copy with the
//! snapshot's layers, cached; the document itself is untouched).

use std::sync::Arc;

use egui::{Color32, CornerRadius, Shape, Stroke, vec2};
use serde_json::{Value, json};
use splinx_doc::{Document, Node};
use splinx_geom::{BezPath, Rect, Shape as _};

use crate::SplinxApp;
use crate::canvas::Xf;
use crate::script_diff;
use crate::theme::{self, Tokens};

/// Objects outlined at most.
pub const MAX_MARKS: usize = 5000;
/// Screen points the overlay draws in a frame at most. Past them an object is outlined by its bounding box: a run
/// that draws a scatter plot of 200,000 dots (500 compound paths of 400) would otherwise ask the GPU for more than it
/// can hold in one buffer, and the app stopped.
const MAX_POINTS: usize = 150_000;
/// Seconds the overlay shows at full strength, and when it is gone.
const HOLD: f64 = 1.0;
const GONE: f64 = 2.5;
/// Documents a run snapshots at most.
const MAX_SNAPSHOTS: usize = 16;

/// A document as a run found it.
struct Snapshot {
    uid: u64,
    revision: u64,
    layers: Vec<Arc<Node>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Added,
    Changed,
    Removed,
}

/// One highlighted object: its outline now (removed: before), and before (changed).
#[derive(Clone, Debug)]
pub struct Mark {
    pub kind: MarkKind,
    pub outline: BezPath,
    pub old: Option<BezPath>,
    /// Both outlines' bounds (culling).
    pub bounds: Rect,
    /// The object's stroke weight (pt; 0: none): the highlight rings the stroke instead of
    /// covering it.
    pub weight: f64,
}

/// What the last run changed in one document.
pub struct RunChanges {
    /// The document ([`splinx_engine::DocState::uid`]) and its name.
    pub uid: u64,
    pub name: String,
    pub unchanged: usize,
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
    /// What the canvas outlines (removed first, so they lie underneath), and how many more there are.
    pub marks: Vec<Mark>,
    pub more: usize,
    /// When the run ended ([`crate::now_ms`]).
    pub at: f64,
    /// The art before the run (Compare).
    pub before: Vec<Arc<Node>>,
}

impl RunChanges {
    /// `12 unchanged · 3 changed · 1 added · 2 removed`, or `No visual changes`.
    pub fn summary(&self) -> String {
        if self.changed + self.added + self.removed == 0 {
            return tl!("No visual changes").to_string();
        }
        self.parts().into_iter().map(|(text, _)| text).collect::<Vec<_>>().join(" · ")
    }

    /// The summary's parts, each with the kind of change it counts (none: unchanged).
    pub fn parts(&self) -> Vec<(String, Option<MarkKind>)> {
        let mut out = vec![];
        if self.unchanged > 0 {
            out.push((format!("{} {}", self.unchanged, tl!("unchanged")), None));
        }
        for (n, label, kind) in [
            (self.changed, tl!("changed"), MarkKind::Changed),
            (self.added, tl!("added"), MarkKind::Added),
            (self.removed, tl!("removed"), MarkKind::Removed),
        ] {
            if n > 0 {
                out.push((format!("{n} {label}"), Some(kind)));
            }
        }
        out
    }
}

/// The Script panel's comparison state.
#[derive(Default)]
pub struct Changes {
    snapshots: Vec<Snapshot>,
    /// The last run's changes.
    pub result: Option<RunChanges>,
    /// The Previous button is held down / `script.compare` is on.
    pub held: bool,
    pub compare: bool,
    /// The document Compare shows: (uid, revision it was made for, the copy with the old art).
    compare_doc: Option<(u64, u64, Arc<Document>)>,
}

impl Changes {
    /// A run starts: forget the last one's snapshots and changes.
    pub fn start(&mut self) {
        self.snapshots.clear();
        self.result = None;
        self.compare = false;
        self.held = false;
        self.compare_doc = None;
    }

    /// Compare is on.
    pub fn comparing(&self) -> bool {
        (self.held || self.compare) && self.result.is_some()
    }
}

/// Before a control request runs: while a script runs, the active document's first snapshot.
pub fn before_request(app: &mut SplinxApp) {
    if !app.script.running() {
        return;
    }
    let Some(st) = app.session.active() else { return };
    let c = &mut app.script.changes;
    if c.snapshots.len() >= MAX_SNAPSHOTS || c.snapshots.iter().any(|s| s.uid == st.uid) {
        return;
    }
    c.snapshots.push(Snapshot { uid: st.uid, revision: st.revision, layers: st.doc.layers.clone() });
}

/// The run ended: compare the documents it changed with their snapshots.
pub fn run_ended(app: &mut SplinxApp) {
    let snapshots = std::mem::take(&mut app.script.changes.snapshots);
    let active = app.session.active().map(|s| s.uid);
    let mut pick: Option<(Snapshot, Vec<Arc<Node>>, String)> = None;
    for s in snapshots {
        let Some(d) = app.session.documents().iter().find(|d| d.uid == s.uid) else { continue };
        if d.revision == s.revision {
            continue;
        }
        let prefer = active == Some(s.uid);
        if pick.is_none() || prefer {
            pick = Some((s, d.doc.layers.clone(), d.title()));
        }
    }
    let Some((s, now, name)) = pick else { return };
    app.script.changes.result = compare(s.uid, name, s.layers, &now, crate::now_ms());
}

/// The changes from `before` to `after` (none when `before` is empty: a first drawing).
pub fn compare(uid: u64, name: String, before: Vec<Arc<Node>>, after: &[Arc<Node>], at: f64) -> Option<RunChanges> {
    let old = script_diff::objects(&before);
    if old.is_empty() {
        return None;
    }
    let new = script_diff::objects(after);
    let d = script_diff::diff(&old, &new);
    let mut marks = vec![];
    let total = d.removed.len() + d.changed.len() + d.added.len();
    let outline = |it: Option<&script_diff::Item>| it.map(|i| crate::canvas::node_outline(&i.node));
    let weight = |it: Option<&script_diff::Item>| it.map_or(0.0, |i| stroke_weight(&i.node));
    for &i in &d.removed {
        if marks.len() >= MAX_MARKS {
            break;
        }
        if let Some(o) = outline(old.get(i)) {
            marks.push(mark(MarkKind::Removed, o, None, weight(old.get(i))));
        }
    }
    for &(i, j) in &d.changed {
        if marks.len() >= MAX_MARKS {
            break;
        }
        if let Some(o) = outline(new.get(j)) {
            marks.push(mark(MarkKind::Changed, o, outline(old.get(i)), weight(new.get(j))));
        }
    }
    for &j in &d.added {
        if marks.len() >= MAX_MARKS {
            break;
        }
        if let Some(o) = outline(new.get(j)) {
            marks.push(mark(MarkKind::Added, o, None, weight(new.get(j))));
        }
    }
    Some(RunChanges {
        uid,
        name,
        unchanged: d.unchanged,
        changed: d.changed.len(),
        added: d.added.len(),
        removed: d.removed.len(),
        more: total.saturating_sub(marks.len()),
        marks,
        at,
        before,
    })
}

fn mark(kind: MarkKind, outline: BezPath, old: Option<BezPath>, weight: f64) -> Mark {
    let mut bounds = outline.bounding_box();
    if let Some(o) = &old {
        bounds = bounds.union(o.bounding_box());
    }
    Mark { kind, outline, old, bounds, weight: if weight.is_finite() { weight.clamp(0.0, 1000.0) } else { 0.0 } }
}

/// The weight of the stroke `n` shows (0: none).
fn stroke_weight(n: &Node) -> f64 {
    n.appearance.stroke().filter(|s| s.visible && !s.paint.is_none()).map_or(0.0, |s| s.width)
}

/// The document to draw instead of the active one while comparing (`doc`, uid and revision: the
/// active one's).
pub fn compare_doc(c: &mut Changes, doc: &Arc<Document>, uid: u64, revision: u64) -> Option<Arc<Document>> {
    if !c.comparing() {
        return None;
    }
    let r = c.result.as_ref().filter(|r| r.uid == uid)?;
    if let Some((u, rev, d)) = &c.compare_doc
        && *u == uid
        && *rev == revision
    {
        return Some(d.clone());
    }
    let mut copy = (**doc).clone();
    copy.layers = r.before.clone();
    let copy = Arc::new(copy);
    c.compare_doc = Some((uid, revision, copy.clone()));
    Some(copy)
}

/// How strongly the overlay shows `secs` after the run (1 → 0).
pub fn strength(secs: f64, keep: bool) -> f32 {
    if keep {
        return 1.0;
    }
    if !secs.is_finite() || secs >= GONE {
        return 0.0;
    }
    if secs <= HOLD {
        return 1.0;
    }
    let x = ((secs - HOLD) / (GONE - HOLD)).clamp(0.0, 1.0);
    (1.0 - x * x * (3.0 - 2.0 * x)) as f32
}

/// The colour of a kind of change.
pub fn color(t: &Tokens, kind: MarkKind) -> Color32 {
    match kind {
        MarkKind::Added => t.diff_added,
        MarkKind::Changed => t.diff_changed,
        MarkKind::Removed => t.diff_removed,
    }
}

/// Draw the last run's changes over the art of the active document (and, comparing, a badge).
pub fn paint(app: &SplinxApp, ui: &egui::Ui, p: &egui::Painter, xf: &Xf) {
    let c = &app.script.changes;
    let Some(r) = c.result.as_ref() else { return };
    let Some(st) = app.session.active() else { return };
    if st.uid != r.uid {
        return;
    }
    let t = Tokens::get(ui.ctx());
    if c.comparing() {
        badge(p, &t, tl!("Previous run"));
        return;
    }
    let keep = app.ui.script.show_changes;
    let secs = (crate::now_ms() - r.at) / 1000.0;
    let a = strength(secs, keep);
    if a <= 0.0 {
        return;
    }
    if !keep {
        // Only while it fades.
        ui.ctx().request_repaint();
    }
    let clip = p.clip_rect();
    let mut budget = MAX_POINTS;
    for m in &r.marks {
        let screen = xf.rect_to_screen(m.bounds);
        if !screen.expand(8.0).intersects(clip) {
            continue;
        }
        let col = color(&t, m.kind);
        // A stroke wider than a hairline on screen gets a ring around it (the art shows through
        // in the middle); fills and hairlines a soft band and a line along their edge.
        let weight = (m.weight * xf.zoom) as f32;
        let ring = weight >= 2.0;
        // Small things (glyphs) read better as a plain line than dashed.
        let small = screen.width().max(screen.height()) < 48.0;
        // the outline's screen points, or (past the frame's budget) none: its bounding box stands in
        let Some(lines) = within(&m.outline, xf, &mut budget) else {
            p.rect_stroke(screen, 0.0, Stroke::new(1.2, col.gamma_multiply(0.9 * a)), egui::StrokeKind::Outside);
            continue;
        };
        match m.kind {
            MarkKind::Removed => {
                let s = Stroke::new(1.3, col.gamma_multiply(0.9 * a));
                if small { solid(p, lines, s) } else { dashed(p, lines, s) }
            }
            MarkKind::Changed | MarkKind::Added => {
                if let Some(old) = &m.old
                    && let Some(old) = within(old, xf, &mut budget)
                {
                    let s = Stroke::new(1.0, col.gamma_multiply(0.6 * a));
                    if small { solid(p, old, s) } else { dashed(p, old, s) }
                }
                for line in lines {
                    if ring {
                        p.add(Shape::line(line, Stroke::new(weight + 5.0, col.gamma_multiply(0.45 * a))));
                    } else {
                        p.add(Shape::line(line.clone(), Stroke::new(4.5, col.gamma_multiply(0.2 * a))));
                        p.add(Shape::line(line, Stroke::new(1.4, col.gamma_multiply(a))));
                    }
                }
            }
        }
    }
    legend(p, &t, r, a);
}

/// `bp` on screen, if its points fit in what is left of the frame's `budget` (then taken from it).
fn within(bp: &BezPath, xf: &Xf, budget: &mut usize) -> Option<Vec<Vec<egui::Pos2>>> {
    // a cheap bound first: a path with more elements than the budget can't fit, whatever its flattening
    if bp.elements().len() > *budget {
        return None;
    }
    let lines = crate::canvas::to_screen_path(bp, xf);
    let n: usize = lines.iter().map(Vec::len).sum();
    if n > *budget {
        return None;
    }
    *budget -= n;
    Some(lines)
}

fn solid(p: &egui::Painter, lines: Vec<Vec<egui::Pos2>>, s: Stroke) {
    for line in lines {
        p.add(Shape::line(line, s));
    }
}

fn dashed(p: &egui::Painter, lines: Vec<Vec<egui::Pos2>>, s: Stroke) {
    for line in lines {
        p.extend(Shape::dashed_line(&line, s, 5.0, 3.5));
    }
}

/// The summary over the canvas's top edge, its counts in their colours.
fn legend(p: &egui::Painter, t: &Tokens, r: &RunChanges, a: f32) {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(12.0);
    let dot = |job: &mut egui::text::LayoutJob, c: Color32| {
        job.append("● ", 0.0, egui::text::TextFormat { font_id: egui::FontId::proportional(10.0), color: c.gamma_multiply(a), ..Default::default() });
    };
    let parts = r.parts();
    if r.changed + r.added + r.removed == 0 {
        job.append(
            tl!("No visual changes"),
            0.0,
            egui::text::TextFormat { font_id: font.clone(), color: t.text.gamma_multiply(a), ..Default::default() },
        );
    }
    for (k, (text, kind)) in parts.iter().enumerate().filter(|_| r.changed + r.added + r.removed > 0) {
        if k > 0 {
            job.append("   ", 0.0, egui::text::TextFormat { font_id: font.clone(), color: t.text_dim, ..Default::default() });
        }
        if let Some(kind) = kind {
            dot(&mut job, color(t, *kind));
        }
        let fg = if kind.is_some() { t.text_strong } else { t.text_dim };
        job.append(text, 0.0, egui::text::TextFormat { font_id: font.clone(), color: fg.gamma_multiply(a), ..Default::default() });
    }
    if r.more > 0 {
        let more = crate::i18n::fmt(tl!("  (+{n} more not outlined)"), &[("n", &r.more.to_string())]);
        job.append(&more, 0.0, egui::text::TextFormat { font_id: font, color: t.text_dim.gamma_multiply(a), ..Default::default() });
    }
    let galley = p.layout_job(job);
    let clip = p.clip_rect();
    let size = galley.size() + vec2(24.0, 12.0);
    let rect = egui::Rect::from_center_size(egui::pos2(clip.center().x, clip.top() + 14.0 + size.y / 2.0), size);
    p.rect_filled(rect, CornerRadius::same(8), t.panel.gamma_multiply(0.94 * a));
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, t.border.gamma_multiply(a)), egui::StrokeKind::Inside);
    p.galley(rect.min + vec2(12.0, 6.0), galley, t.text);
}

/// A pill over the canvas's top edge (comparing).
fn badge(p: &egui::Painter, t: &Tokens, text: &str) {
    let galley = p.layout_no_wrap(text.to_string(), theme::semibold(12.0), Color32::WHITE);
    let clip = p.clip_rect();
    let size = galley.size() + vec2(28.0, 10.0);
    let rect = egui::Rect::from_center_size(egui::pos2(clip.center().x, clip.top() + 16.0 + size.y / 2.0), size);
    p.rect_filled(rect, CornerRadius::same(12), t.accent_strong);
    p.galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
}

/// `script.showChanges` and `script.compare`; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let on = match p.get("on") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return Some(Err("on must be true or false".into())),
    };
    Some(match id {
        "script.showChanges" => {
            let v = on.unwrap_or(!app.ui.script.show_changes);
            app.ui.script.show_changes = v;
            // Turned off long after the run: the overlay goes now rather than fading again.
            Ok(json!(v))
        }
        "script.compare" => {
            if app.script.changes.result.is_none() && on != Some(false) {
                return Some(Err(tl!("Run the script twice to compare runs").to_string()));
            }
            let v = on.unwrap_or(!app.script.changes.compare);
            app.script.changes.compare = v;
            Ok(json!(v))
        }
        _ => return None,
    })
}

/// `script.status`'s `changes`.
pub fn status(app: &SplinxApp) -> Value {
    let c = &app.script.changes;
    c.result.as_ref().map_or(Value::Null, |r| {
        json!({
            "document": r.name,
            "unchanged": r.unchanged,
            "changed": r.changed,
            "added": r.added,
            "removed": r.removed,
            "summary": r.summary(),
            "outlined": r.marks.len(),
            "more": r.more,
        })
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};

    use egui::{Pos2, vec2};
    use serde_json::json;
    use splinx_engine::Session;

    use super::*;
    use crate::control::ControlRequest;
    use crate::{ScriptEvent, ScriptJob, ScriptRun, Services};

    type EventSender = Arc<Mutex<Option<Sender<ScriptEvent>>>>;

    /// An app with a figure document and a script runner the test drives.
    fn app() -> (SplinxApp, EventSender) {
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
        (app, sender)
    }

    /// A control request from the script.
    fn ex(app: &mut SplinxApp, command: &str, params: Value) {
        let (req, _rx) = ControlRequest::new("engine.execute", json!({"command": command, "params": params}));
        let ctx = egui::Context::default();
        let _ = crate::control::handle(app, &ctx, &req);
    }

    fn rect(x: f64, y: f64, w: f64) -> Value {
        json!({"x": x, "y": y, "width": w, "height": w})
    }

    /// One run the way live mode draws: everything deleted, then `shapes` drawn.
    fn live_run(app: &mut SplinxApp, sender: &EventSender, shapes: &[Value]) {
        app.run("script.run", json!({})).unwrap();
        ex(app, "document.list", json!({}));
        ex(app, "select.all", json!({}));
        ex(app, "edit.clear", json!({}));
        for s in shapes {
            ex(app, "shape.rectangle", s.clone());
        }
        ex(app, "select.none", json!({}));
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Exit(Some(0))).unwrap();
        crate::script::poll(app, &egui::Context::default());
    }

    #[test]
    fn a_rerun_is_compared_with_the_run_before() {
        let (mut app, sender) = app();
        // First run: nothing to compare with.
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0), rect(50.0, 10.0, 20.0), rect(90.0, 10.0, 20.0)]);
        assert!(app.script.changes.result.is_none(), "a first drawing shows nothing");
        let undo = app.session.active().unwrap().history.undo.len();
        // Second run: one kept, one moved, one gone, one new.
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0), rect(50.0, 60.0, 20.0), rect(200.0, 150.0, 8.0)]);
        let r = app.script.changes.result.as_ref().unwrap();
        assert_eq!((r.unchanged, r.changed, r.added, r.removed), (1, 1, 1, 1), "{}", r.summary());
        assert_eq!(r.summary(), "1 unchanged · 1 changed · 1 added · 1 removed");
        assert_eq!(r.marks.len(), 3);
        assert_eq!(r.marks[0].kind, MarkKind::Removed, "ghosts lie underneath");
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!((st["changes"]["changed"].as_u64(), st["changes"]["document"].as_str()), (Some(1), Some("fig")));
        // Comparing touched neither the history nor the document's state.
        let d = app.session.active().unwrap();
        assert!(d.history.undo.len() > undo, "the run's own edits only");
        let (rev, undo) = (d.revision, d.history.undo.len());
        crate::script_changes::run_ended(&mut app);
        let d = app.session.active().unwrap();
        assert_eq!((d.revision, d.history.undo.len()), (rev, undo));
        // An identical run: no visual changes.
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0), rect(50.0, 60.0, 20.0), rect(200.0, 150.0, 8.0)]);
        let r = app.script.changes.result.as_ref().unwrap();
        assert_eq!(r.summary(), "No visual changes");
        assert!(r.marks.is_empty());
    }

    #[test]
    fn show_changes_and_compare_commands() {
        let (mut app, sender) = app();
        assert!(app.run("script.compare", json!({})).is_err(), "nothing to compare yet");
        assert!(!crate::menus::enabled(&app, "script.compare"));
        assert_eq!(app.run("script.showChanges", json!({})).unwrap(), json!(true));
        assert_eq!(crate::menus::checked(&app, "script.showChanges", &json!({})), Some(true));
        assert_eq!(app.run("script.showChanges", json!({"on": false})).unwrap(), json!(false));
        assert!(app.run("script.showChanges", json!({"on": 1})).is_err());
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0)]);
        live_run(&mut app, &sender, &[rect(40.0, 10.0, 20.0)]);
        assert!(crate::menus::enabled(&app, "script.compare"));
        assert_eq!(app.run("script.compare", json!({"on": true})).unwrap(), json!(true));
        assert!(app.script.changes.comparing());
        // The canvas draws the art from before the run: a copy, the document untouched.
        let st = app.session.active().unwrap();
        let (doc, uid, rev) = (st.doc.clone(), st.uid, st.revision);
        let old = compare_doc(&mut app.script.changes, &doc, uid, rev).unwrap();
        let x0 = |d: &Document| d.art_bounds().unwrap().x0;
        assert_eq!((x0(&old), x0(&doc)), (9.5, 39.5), "with half the stroke");
        assert!(Arc::ptr_eq(&old, &compare_doc(&mut app.script.changes, &doc, uid, rev).unwrap()), "cached");
        assert_eq!(app.run("script.status", json!({})).unwrap()["comparing"], true);
        // A new run ends it.
        app.run("script.run", json!({})).unwrap();
        assert!(!app.script.changes.comparing() && app.script.changes.result.is_none());
    }

    #[test]
    fn the_overlay_holds_then_fades() {
        assert_eq!(strength(0.2, false), 1.0);
        assert_eq!(strength(HOLD, false), 1.0);
        let mid = strength((HOLD + GONE) / 2.0, false);
        assert!(mid > 0.0 && mid < 1.0, "{mid}");
        assert_eq!(strength(GONE, false), 0.0);
        assert_eq!(strength(60.0, true), 1.0, "Show Changes keeps it");
        assert_eq!(strength(f64::NAN, false), 0.0);
    }

    /// Lines the canvas drew in the highlight colours, and the texts.
    fn frame(app: &mut SplinxApp, ctx: &egui::Context) -> (usize, Vec<String>) {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(app, ui));
        out.textures_delta.clear();
        let t = Tokens::get(ctx);
        let hues = [t.diff_added, t.diff_changed, t.diff_removed];
        let (mut lines, mut texts) = (0, vec![]);
        fn walk(s: &Shape, hues: &[Color32], lines: &mut usize, texts: &mut Vec<String>) {
            match s {
                Shape::Path(p) => {
                    let c = match &p.stroke.color {
                        egui::epaint::ColorMode::Solid(c) => *c,
                        _ => Color32::TRANSPARENT,
                    };
                    // The highlight's hue at any strength.
                    let [r, g, b, a] = c.to_srgba_unmultiplied();
                    let close = |x: u8, y: u8| x.abs_diff(y) <= 4;
                    if a > 8 && hues.iter().any(|h| close(h.r(), r) && close(h.g(), g) && close(h.b(), b)) {
                        *lines += 1;
                    }
                }
                Shape::Text(t) => texts.push(t.galley.text().to_string()),
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, hues, lines, texts)),
                _ => {}
            }
        }
        for c in &out.shapes {
            walk(&c.shape, &hues, &mut lines, &mut texts);
        }
        (lines, texts)
    }

    #[test]
    fn the_canvas_outlines_the_changes_after_a_run_then_fades_them() {
        let (mut app, sender) = app();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0), rect(50.0, 10.0, 20.0)]);
        assert_eq!(frame(&mut app, &ctx).0, 0, "nothing after a first run");
        live_run(&mut app, &sender, &[rect(10.0, 10.0, 20.0), rect(50.0, 80.0, 20.0), rect(150.0, 150.0, 10.0)]);
        let (lines, texts) = frame(&mut app, &ctx);
        assert!(lines >= 2, "the changed and added outlines at full strength: {lines}");
        assert!(texts.iter().any(|t| t.contains("1 changed") && t.contains("1 added")), "{texts:?}");
        // 2.5 s later it's gone (and asks for no more repaints).
        if let Some(r) = app.script.changes.result.as_mut() {
            r.at -= 3000.0;
        }
        let (lines, texts) = frame(&mut app, &ctx);
        assert_eq!(lines, 0);
        assert!(!texts.iter().any(|t| t.contains("changed")));
        // Show Changes keeps it.
        app.run("script.showChanges", json!({"on": true})).unwrap();
        assert!(frame(&mut app, &ctx).0 >= 2);
        // Comparing shows the run before instead, with a badge.
        app.run("script.compare", json!({"on": true})).unwrap();
        let (lines, texts) = frame(&mut app, &ctx);
        assert_eq!(lines, 0);
        assert!(texts.iter().any(|t| t == "Previous run"), "{texts:?}");
        // The canvas renders on a background worker: give it a few frames (a loaded machine is slow).
        for _ in 0..200 {
            if app.canvas.key.as_ref().is_some_and(|k| k.compare) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            frame(&mut app, &ctx);
        }
        assert!(app.canvas.key.as_ref().is_some_and(|k| k.compare), "rendered as before the run");
    }

    /// A run full of data (compound paths of thousands of dots): the overlay's geometry stays bounded, so the frame
    /// fits the GPU's buffers (a 200,000-dot scatter re-run stopped the app).
    #[test]
    fn heavy_outlines_stay_within_the_frames_budget() {
        let (mut app, sender) = app();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        // 30 compound paths of 3,000 small circles each, drawn twice (the second run changes them all)
        let dots = |dx: f64| {
            (0..3000)
                .map(|k| {
                    let (x, y) = (20.0 + dx + f64::from(k % 60) * 12.0, 20.0 + f64::from(k / 60) * 12.0);
                    format!("M{},{} A4,4 0 1 1 {},{} A4,4 0 1 1 {},{} Z", x + 4.0, y, x - 4.0, y, x + 4.0, y)
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let run = |app: &mut SplinxApp, dx: f64| {
            app.run("script.run", json!({})).unwrap();
            ex(app, "document.list", json!({}));
            ex(app, "select.all", json!({}));
            ex(app, "edit.clear", json!({}));
            for i in 0..30 {
                ex(app, "path.create", json!({"d": dots(dx + f64::from(i) * 0.05), "closed": true}));
            }
            ex(app, "select.none", json!({}));
            let tx = sender.lock().unwrap().clone().unwrap();
            tx.send(ScriptEvent::Exit(Some(0))).unwrap();
            crate::script::poll(app, &egui::Context::default());
        };
        run(&mut app, 0.0);
        run(&mut app, 3.0);
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(&mut app, ui));
        out.textures_delta.clear();
        let indices: usize = ctx
            .tessellate(out.shapes, 1.0)
            .iter()
            .map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(m) => m.indices.len(),
                _ => 0,
            })
            .sum();
        // bounded by the overlay's budget (without it this frame takes over 4 million indices, and a real 200,000-dot
        // scatter plot a hundred million: past the GPU's 256 MB buffer)
        assert!(indices < 2_000_000, "{indices} indices in one frame");
        assert!(app.script.changes.result.as_ref().is_some_and(|r| !r.marks.is_empty()), "the changes are still outlined");
    }

    /// Thousands of changes: a capped number outlined, the rest counted.
    #[test]
    fn outlines_are_capped() {
        let layer = |dx: f64| {
            let kids: Vec<Arc<Node>> = (0..6000)
                .map(|k| {
                    let r = Rect::new(
                        f64::from(k % 100) * 3.0 + dx,
                        f64::from(k / 100) * 3.0,
                        f64::from(k % 100) * 3.0 + dx + 1.0,
                        f64::from(k / 100) * 3.0 + 1.0,
                    );
                    Arc::new(Node::path(splinx_doc::NodeId(k as u64 + 10), splinx_geom::shapes::rectangle(r), Default::default()))
                })
                .collect();
            let mut l = Node::layer(splinx_doc::NodeId(1), "Layer 1", splinx_doc::LayerColor::Preset(0));
            if let Some(c) = l.children_mut() {
                *c = kids;
            }
            vec![Arc::new(l)]
        };
        let r = compare(1, "fig".into(), layer(0.0), &layer(0.5), 0.0).unwrap();
        assert_eq!(r.changed, 6000);
        assert_eq!((r.marks.len(), r.more), (MAX_MARKS, 1000));
    }
}
