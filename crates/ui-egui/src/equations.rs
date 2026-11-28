//! Live equations in the app: typesetting in the background, the inline editor, the Inspector's
//! Equation section and Equation Settings.
//!
//! LaTeX never runs on the UI thread. [`TexJobs`] typesets on worker threads into the session's
//! shared [`Typesetter`] memo, and the equation commands run once what they need is there
//! (`Session::tex_blocking` is off in the app):
//! - control requests that would typeset ([`Session::tex_needs`]) or compile a TikZ figure
//!   ([`Session::tikz_needs`], [`crate::tikz`]) wait in a queue, in order, and run when their
//!   sources are typeset ([`park`], [`poll`]);
//! - the editor ([`Editor`]) typesets what is typed ~0.35 s after typing pauses, shows each result
//!   as a live preview of one interaction (the last good render stays while LaTeX works or fails),
//!   and keeps it as one undo step (Enter or a click elsewhere) or rolls it back (Esc);
//! - Equation Settings typesets every equation with the new preamble first, showing progress in
//!   the status bar, then applies them as one undo step ([`apply_settings`]).

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_engine::tex::{TexKey, Typesetter};

use crate::control::{ControlRequest, Outcome};
use crate::theme::Tokens;
use crate::{SplinxApp, widgets};

/// Seconds after the last keystroke before the editor typesets what was typed.
pub const DEBOUNCE: f64 = 0.35;
/// Threads typesetting at once.
const WORKERS: usize = 2;

/// Background typesetting: worker threads fed with keys, reporting the ones they finished.
#[derive(Default)]
pub struct TexJobs {
    tx: Option<Sender<TexKey>>,
    done: Option<Receiver<TexKey>>,
    /// Asked for and not finished yet.
    pub inflight: HashSet<TexKey>,
}

impl TexJobs {
    /// Typeset `keys` in the background (those not known or under way already). False when no
    /// thread could start (the web: nothing typesets there).
    pub fn submit(&mut self, typesetter: &Arc<Typesetter>, ctx: &egui::Context, keys: impl IntoIterator<Item = TexKey>) -> bool {
        if self.tx.is_none() && !self.start(typesetter, ctx) {
            return false;
        }
        let Some(tx) = &self.tx else { return false };
        for k in keys {
            if typesetter.cached(&k).is_none() && self.inflight.insert(k.clone()) && tx.send(k.clone()).is_err() {
                self.inflight.remove(&k);
                return false;
            }
        }
        true
    }

    fn start(&mut self, typesetter: &Arc<Typesetter>, ctx: &egui::Context) -> bool {
        if !typesetter.available() {
            return false;
        }
        let (tx, rx) = std::sync::mpsc::channel::<TexKey>();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<TexKey>();
        let rx = Arc::new(Mutex::new(rx));
        let mut started = 0;
        for i in 0..WORKERS {
            let (rx, done_tx, ts, ctx) = (rx.clone(), done_tx.clone(), typesetter.clone(), ctx.clone());
            let spawned = std::thread::Builder::new().name(format!("splinx-tex-{i}")).spawn(move || {
                loop {
                    // One key at a time; the lock is released before LaTeX runs.
                    let next = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(key) = next else { break };
                    // The result (or LaTeX's error) lands in the typesetter's memo.
                    let _ = splinx_engine::guard::catch_panic(|| ts.typeset(&key));
                    if done_tx.send(key).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
            if spawned.is_ok() {
                started += 1;
            }
        }
        if started == 0 {
            return false;
        }
        self.tx = Some(tx);
        self.done = Some(done_rx);
        true
    }

    /// Note the keys the workers finished.
    fn collect(&mut self) {
        if let Some(rx) = &self.done {
            while let Ok(k) = rx.try_recv() {
                self.inflight.remove(&k);
            }
        }
    }

    /// Is `key` neither known nor under way (a typesetting that failed without an answer)?
    fn lost(&self, typesetter: &Typesetter, key: &TexKey) -> bool {
        typesetter.cached(key).is_none() && !self.inflight.contains(key)
    }
}

/// Where the editor's text field is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Next to the equation on the canvas.
    Canvas,
    /// The Inspector's Equation section.
    Inspector,
}

/// An equation's source being edited (see the module docs).
#[derive(Clone, Debug, serde::Serialize)]
pub struct Editor {
    /// The open document ([`splinx_engine::DocState::uid`]) and the equation.
    pub doc: u64,
    pub id: u64,
    pub place: Place,
    /// The source when editing began.
    pub original: String,
    /// The field's text.
    pub text: String,
    /// The source the canvas shows (the last one that typeset).
    pub shown: String,
    /// Typesetting asked for and not shown yet.
    pub requested: Option<String>,
    /// When the text last changed (app time, s).
    #[serde(skip)]
    pub edited_at: f64,
    /// LaTeX's complaint about the text (the canvas keeps showing `shown`).
    pub error: Option<String>,
    /// Enter was pressed while the text was still typesetting: keep it once it arrives.
    pub closing: bool,
    /// The field takes the keyboard focus next frame.
    #[serde(skip)]
    pub focus: bool,
    /// The field's screen rect last frame (a press outside it commits).
    #[serde(skip)]
    pub rect: Option<egui::Rect>,
    /// The Edit Equation window is open on this editor ([`show_window`]).
    pub window: bool,
    /// Typeset the text now, live preview or not (Render, ⌘↩).
    pub render: bool,
    /// The window's screen rect last frame, and whether its source takes the focus next frame.
    #[serde(skip)]
    pub window_rect: Option<egui::Rect>,
    #[serde(skip)]
    pub window_focus: bool,
    /// Editing a step of the equation's derivation: the step's time (its source is edited, not the equation's).
    pub step: Option<f64>,
}

/// A change of Equation Settings waiting for its typesetting.
#[derive(Clone, Debug)]
pub struct SettingsJob {
    pub doc: u64,
    pub params: Value,
    pub keys: Vec<TexKey>,
}

/// The app's equation state.
#[derive(Default)]
pub struct Equations {
    pub jobs: TexJobs,
    pub editor: Option<Editor>,
    /// Control requests waiting for typesetting, in arrival order (later requests wait behind them).
    pub parked: VecDeque<ControlRequest>,
    pub settings: Option<SettingsJob>,
    /// Type › Insert Equation waiting for its first typesetting: `equation.create` params.
    pub insert: Option<(u64, Value)>,
    /// The equation whose editor opens next frame (Insert Equation finished typesetting).
    pub pending_editor: Option<u64>,
    /// The UI's context, for code reached without one (tool requests).
    pub ctx: Option<egui::Context>,
    /// The Edit Equation window's preview: (what it shows, its texture), and its zoom (1 = fit).
    pub preview: Option<(u64, egui::TextureHandle)>,
    pub preview_zoom: f32,
    /// Bumped when the Edit Equation window is to be placed afresh ([`show_window`]).
    pub window_gen: u64,
    /// Equation steps on the Timeline ([`crate::eqsteps_ui`]).
    pub steps_ui: crate::eqsteps_ui::StepsUi,
}

fn now(ctx: &egui::Context) -> f64 {
    ctx.input(|i| i.time)
}

/// The one selected object, when it is a live equation.
pub fn selected(app: &SplinxApp) -> Option<u64> {
    let st = app.session.active()?;
    match st.selection.objects[..] {
        [id] if st.doc.node(id).is_some_and(|n| n.equation.is_some()) => Some(id.0),
        _ => None,
    }
}

/// The preamble an equation was typeset with.
fn preamble_of(app: &SplinxApp, id: u64) -> Option<String> {
    app.session.active()?.doc.node(NodeId(id))?.equation.as_ref().map(|e| e.preamble.clone())
}

fn latex_of(app: &SplinxApp, id: u64) -> Option<String> {
    app.session.active()?.doc.node(NodeId(id))?.equation.as_ref().map(|e| e.latex.clone())
}

// ---------- control requests ----------

/// The typesetting a control request waits for (engine commands, also inside a batch).
fn request_needs(app: &SplinxApp, req: &ControlRequest) -> Vec<TexKey> {
    let p = &req.params;
    let s = &app.session;
    let command = |p: &Value| p.get("command").or_else(|| p.get("id")).and_then(Value::as_str).map(str::to_string);
    let params = |p: &Value| p.get("params").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({}));
    match req.method.as_str() {
        "engine.execute" | "ui.menu.invoke" | "command" if p.get("doc").is_none_or(Value::is_null) => {
            command(p).map(|c| s.tex_needs(&c, &params(p))).unwrap_or_default()
        }
        "batch" if p.get("doc").is_none_or(Value::is_null) => {
            let mut head: Option<String> = None;
            let mut out: Vec<TexKey> = vec![];
            for call in p.get("calls").and_then(Value::as_array).into_iter().flatten() {
                let m = call.get("method").and_then(Value::as_str).unwrap_or_default();
                let cp = call.get("params").cloned().unwrap_or_else(|| json!({}));
                if !matches!(m, "engine.execute" | "ui.menu.invoke" | "command") || cp.get("doc").is_some_and(|d| !d.is_null()) {
                    continue;
                }
                let Some(c) = command(&cp) else { continue };
                let inner = params(&cp);
                for k in s.tex_needs_with(&c, &inner, head.as_deref()) {
                    if !out.contains(&k) {
                        out.push(k);
                    }
                }
                if c == "equation.preamble" {
                    head = s.tex_head_after(&inner).or(head);
                }
            }
            out
        }
        _ => vec![],
    }
}

/// Requests an open editor gives way to: whatever may change the document.
fn interrupts_editor(req: &ControlRequest) -> bool {
    matches!(req.method.as_str(), "engine.execute" | "ui.menu.invoke" | "command" | "batch" | "app.open" | "app.save" | "app.quit" | "ui.pointer")
}

/// Hold `req` back when it must wait for typesetting (or for requests ahead of it that do).
/// Returns it when it can run now.
pub fn park(app: &mut SplinxApp, ctx: &egui::Context, req: ControlRequest) -> Option<ControlRequest> {
    if app.equations.editor.is_some() && interrupts_editor(&req) {
        commit(app, ctx);
    }
    if !app.equations.parked.is_empty() {
        app.equations.parked.push_back(req);
        return None;
    }
    let needs = request_needs(app, &req);
    let figures = crate::tikz::request_needs(app, &req);
    if needs.is_empty() && figures.is_empty() {
        return Some(req);
    }
    let ts = app.session.typesetter.clone();
    // Nothing can typeset or compile here: the command reports that itself.
    let typesetting = !needs.is_empty() && app.equations.jobs.submit(&ts, ctx, needs);
    let compiling = crate::tikz::submit_needs(app, ctx, figures);
    if !typesetting && !compiling {
        return Some(req);
    }
    app.equations.parked.push_back(req);
    None
}

/// Requests whose typesetting finished, to run now (in order).
fn ready_requests(app: &mut SplinxApp, ctx: &egui::Context) -> Vec<ControlRequest> {
    let mut out = vec![];
    while let Some(front) = app.equations.parked.front() {
        let needs = request_needs(app, front);
        let ts = app.session.typesetter.clone();
        let waiting: Vec<TexKey> = needs.into_iter().filter(|k| !app.equations.jobs.lost(&ts, k)).collect();
        if !waiting.is_empty() {
            // Submitting again is a no-op for keys under way (a batch may need new ones).
            app.equations.jobs.submit(&ts, ctx, waiting);
            break;
        }
        // TikZ figures compiling (those lost are compiled again).
        let figures = crate::tikz::request_needs(app, front);
        if crate::tikz::submit_needs(app, ctx, figures) {
            break;
        }
        if let Some(r) = app.equations.parked.pop_front() {
            out.push(r);
        }
    }
    out
}

/// Equation steps: their sources typeset in the background, then put where frames find them (a frame holds the last
/// step it can show until then).
fn steps_frame(app: &mut SplinxApp, ctx: &egui::Context) {
    let missing = app.session.step_keys_missing();
    if !missing.is_empty() {
        let ts = app.session.typesetter.clone();
        app.equations.jobs.submit(&ts, ctx, missing);
    }
    if app.session.sync_steps_ready() > 0 {
        ctx.request_repaint();
    }
}

// ---------- the frame ----------

/// Per frame, before the control channel and the canvas: finished typesetting, waiting requests,
/// the editor's debounce and previews, Equation Settings' progress, a click away from the editor.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    if app.equations.ctx.is_none() {
        app.equations.ctx = Some(ctx.clone());
    }
    app.equations.jobs.collect();
    crate::tikz::poll(app, ctx);
    for req in ready_requests(app, ctx) {
        let reply = req.reply.clone();
        let outcome = splinx_engine::guard::catch_panic(|| crate::control::handle(app, ctx, &req))
            .unwrap_or_else(|msg| crate::control::err(format!("internal error: {msg} (please report this bug)")));
        match outcome {
            Outcome::Done(v) => {
                let _ = reply.send(v);
            }
            Outcome::Screenshot { path } => app.queue_screenshot(ctx, path, reply),
        }
    }
    editor_frame(app, ctx);
    settings_frame(app);
    insert_frame(app);
    steps_frame(app, ctx);
    let live = app.ui.equation_live;
    if !app.equations.jobs.inflight.is_empty() || app.equations.editor.as_ref().is_some_and(|e| live && e.text != e.shown || e.requested.is_some()) {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// The editor's state, as `ui.inspect` reports it (`equationEditor`).
pub fn inspect(app: &SplinxApp) -> Value {
    let settings = app.equations.settings.as_ref().map(|job| {
        let done = job.keys.iter().filter(|k| !app.equations.jobs.inflight.contains(*k)).count();
        json!({ "done": done, "total": job.keys.len() })
    });
    json!({
        "editor": serde_json::to_value(&app.equations.editor).unwrap_or_default(),
        "settings": settings,
        "typesetting": app.equations.jobs.inflight.len(),
        "waitingRequests": app.equations.parked.len(),
    })
}

// ---------- the editor ----------

/// Edit equation `id` (the selected one when `None`) in a field at `place`.
pub fn open_editor(app: &mut SplinxApp, ctx: &egui::Context, id: Option<u64>, place: Place) -> Result<Value, String> {
    let id = match id {
        Some(i) => i,
        None => app.session.execute("equation.inspect", &json!({})).map_err(|e| e.to_string())?["id"].as_u64().ok_or("select an equation")?,
    };
    if app.equations.editor.as_ref().is_some_and(|e| e.id == id) {
        if let Some(e) = app.equations.editor.as_mut() {
            e.place = place;
            e.focus = true;
        }
        return Ok(json!({ "id": id }));
    }
    if app.equations.editor.is_some() {
        commit(app, ctx);
    }
    let latex = latex_of(app, id).ok_or_else(|| format!("#{id} isn't an equation"))?;
    let doc = app.session.active().map(|d| d.uid).ok_or("no document")?;
    app.session.select(|_, sel| sel.set([NodeId(id)])).map_err(|e| e.to_string())?;
    app.session.begin_interaction("Edit Equation").map_err(|e| e.to_string())?;
    app.equations.editor = Some(Editor {
        doc,
        id,
        place,
        original: latex.clone(),
        text: latex.clone(),
        shown: latex,
        requested: None,
        edited_at: now(ctx),
        error: None,
        closing: false,
        focus: true,
        rect: None,
        window: false,
        render: false,
        window_rect: None,
        window_focus: false,
        step: None,
    });
    Ok(json!({ "id": id }))
}

/// The source of the step of equation `id` at `t`, and whether it is the first step.
fn step_latex(app: &SplinxApp, id: u64, t: f64) -> Option<(String, bool)> {
    let tr = app.session.active()?.doc.animation.as_ref()?.track(NodeId(id), &splinx_doc::animation::Prop::Latex)?;
    let i = tr.keys.iter().position(|k| (k.t - t).abs() < 1e-4)?;
    let k = tr.keys.get(i)?;
    Some((splinx_doc::eqmorph::steps::key_latex(k)?.to_string(), i == 0))
}

/// Edit the source of the step of equation `id` (the selected one when `None`) at `t` in the Edit Equation window
/// (the UI command `equation.editStep`; double-clicking a step's chip on the Timeline). The playhead goes to the
/// step, so the canvas shows the source being typed; Apply keeps it as one undo step.
pub fn open_step_editor(app: &mut SplinxApp, ctx: &egui::Context, id: Option<u64>, t: f64) -> Result<Value, String> {
    let id = match id {
        Some(i) => i,
        None => selected(app).ok_or("select an equation (or give `id`)")?,
    };
    let (latex, _) = step_latex(app, id, t).ok_or_else(|| format!("#{id} has no step at {t} s"))?;
    if app.equations.editor.is_some() {
        commit(app, ctx);
    }
    // the window's preview shows the step's source from the start
    if let Some(head) = preamble_of(app, id) {
        let ts = app.session.typesetter.clone();
        app.equations.jobs.submit(&ts, ctx, [TexKey::new(head, latex.clone())]);
    }
    let doc = app.session.active().map(|d| d.uid).ok_or("no document")?;
    crate::timeline::scrub_to(app, t, false);
    app.session.select(|_, sel| sel.set([NodeId(id)])).map_err(|e| e.to_string())?;
    app.session.begin_interaction("Edit Equation Step").map_err(|e| e.to_string())?;
    app.equations.window_gen += 1;
    app.equations.preview_zoom = 1.0;
    app.equations.editor = Some(Editor {
        doc,
        id,
        place: Place::Canvas,
        original: latex.clone(),
        text: latex.clone(),
        shown: latex,
        requested: None,
        edited_at: now(ctx),
        error: None,
        closing: false,
        focus: true,
        rect: None,
        window: true,
        render: false,
        window_rect: None,
        window_focus: true,
        step: Some(t),
    });
    Ok(json!({ "id": id, "t": t }))
}

/// The field's text changed.
fn typed(app: &mut SplinxApp, ctx: &egui::Context, text: String) {
    let t = now(ctx);
    if let Some(e) = app.equations.editor.as_mut()
        && e.text != text
    {
        e.text = text;
        e.edited_at = t;
    }
}

/// Show `latex` on the canvas (typeset already): as the equation's source, or as the source of its step at `step`
/// (the first step is the equation's own source too).
fn preview(app: &mut SplinxApp, id: u64, step: Option<f64>, latex: &str) -> Result<(), String> {
    let r = match step {
        None => app.session.preview("equation.edit", &json!({ "id": id, "latex": latex })),
        Some(t) => {
            let first = step_latex(app, id, t).is_some_and(|(_, f)| f);
            let set = json!({"command": "equation.stepOptions", "params": {"id": id, "t": t, "latex": latex}});
            if first {
                let edit = json!({"command": "equation.edit", "params": {"id": id, "latex": latex}});
                app.session.preview("command.batch", &json!({"commands": [edit, set]}))
            } else {
                app.session.preview(set["command"].as_str().unwrap_or_default(), &set["params"])
            }
        }
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

fn editor_frame(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(ed) = app.equations.editor.clone() else { return };
    // The document or the equation went away, or the interaction ended (undo, a tool): done.
    let alive = app.session.active().is_some_and(|d| d.uid == ed.doc && d.interaction.is_some()) && latex_of(app, ed.id).is_some();
    if !alive {
        if app.session.active().is_some_and(|d| d.uid == ed.doc) {
            let _ = app.session.commit_interaction();
        }
        app.equations.editor = None;
        return;
    }
    // A press outside the field keeps what the canvas shows (before the canvas sees the press).
    let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    let inside = |p: egui::Pos2, r: Option<egui::Rect>| r.is_some_and(|r| r.contains(p));
    if let Some(p) = pressed
        && (ed.rect.is_some() || ed.window_rect.is_some())
        && !inside(p, ed.rect)
        && !inside(p, ed.window_rect)
        && !ed.closing
    {
        commit(app, ctx);
        return;
    }
    if ed.closing && pressed.is_some() {
        finish(app);
        return;
    }
    let t = now(ctx);
    let Some(head) = preamble_of(app, ed.id) else { return };
    let ts = app.session.typesetter.clone();
    // Typeset what was typed once typing pauses.
    if ed.text != ed.shown
        && !ed.text.trim().is_empty()
        && ed.requested.as_deref() != Some(ed.text.as_str())
        && (ed.closing || ed.render || app.ui.equation_live && t - ed.edited_at >= DEBOUNCE)
    {
        app.equations.jobs.submit(&ts, ctx, [TexKey::new(head.clone(), ed.text.clone())]);
        if let Some(e) = app.equations.editor.as_mut() {
            e.requested = Some(e.text.clone());
            e.render = false;
        }
    } else if ed.render
        && let Some(e) = app.equations.editor.as_mut()
    {
        e.render = false;
    }
    // A result arrived: show it, or say what LaTeX didn't like.
    let Some(req) = app.equations.editor.as_ref().and_then(|e| e.requested.clone()) else {
        if ed.closing {
            finish(app);
        }
        return;
    };
    let key = TexKey::new(head, req.clone());
    let result = ts.cached(&key);
    if result.is_none() && !app.equations.jobs.lost(&ts, &key) {
        return;
    }
    let outcome = match result {
        Some(Ok(_)) => preview(app, ed.id, ed.step, &req).map(|_| req.clone()),
        Some(Err(e)) => Err(e),
        None => Err("typesetting failed".into()),
    };
    let failed_preview = outcome.is_err() && matches!(ts.cached(&key), Some(Ok(_)));
    if failed_preview && ed.shown != ed.original {
        // The failed preview put the original back: show the last good one again.
        let _ = preview(app, ed.id, ed.step, &ed.shown);
    }
    if let Some(e) = app.equations.editor.as_mut() {
        e.requested = None;
        match outcome {
            Ok(shown) => {
                e.shown = shown;
                e.error = None;
            }
            Err(msg) => e.error = Some(short_error(&msg)),
        }
    }
    if ed.closing {
        finish(app);
    }
}

/// LaTeX's first error line, kept short for the field.
fn short_error(msg: &str) -> String {
    let m = msg.trim();
    let m: String = m.chars().take(140).collect();
    if m.len() < msg.trim().len() { format!("{m}…") } else { m }
}

/// Enter or a click elsewhere: keep the text once it is typeset (at once when it is).
pub fn commit(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(ed) = app.equations.editor.clone() else { return };
    if ed.text == ed.shown || ed.text.trim().is_empty() || ed.error.is_some() && ed.requested.is_none() {
        if ed.error.is_some() && ed.text != ed.shown {
            app.status(format!("Kept the last equation that typeset: {}", ed.error.as_deref().unwrap_or_default()));
        }
        finish(app);
        return;
    }
    let ts = app.session.typesetter.clone();
    if let Some(head) = preamble_of(app, ed.id) {
        let key = TexKey::new(head, ed.text.clone());
        if let Some(Ok(_)) = ts.cached(&key) {
            if preview(app, ed.id, ed.step, &ed.text).is_err() && ed.shown != ed.original {
                let _ = preview(app, ed.id, ed.step, &ed.shown);
            }
            finish(app);
            return;
        }
        if ts.cached(&key).is_none() && app.equations.jobs.submit(&ts, ctx, [key]) {
            // Still typesetting: the field closes and the result is kept when it arrives.
            if let Some(e) = app.equations.editor.as_mut() {
                e.requested = Some(e.text.clone());
                e.closing = true;
            }
            return;
        }
    }
    finish(app);
}

/// Keep what the canvas shows as one undo step and close the editor.
fn finish(app: &mut SplinxApp) {
    let Some(ed) = app.equations.editor.take() else { return };
    if app.session.active().is_some_and(|d| d.uid == ed.doc)
        && let Err(e) = app.session.commit_interaction()
    {
        app.status(e.to_string());
    }
}

/// Esc: put the equation back as it was.
pub fn cancel(app: &mut SplinxApp) {
    let Some(ed) = app.equations.editor.take() else { return };
    if app.session.active().is_some_and(|d| d.uid == ed.doc) {
        let _ = app.session.cancel_interaction();
    }
}

/// The source field (both places): typing, Enter, Esc, the hint or error line under it.
fn source_field(app: &mut SplinxApp, ui: &mut egui::Ui, width: f32) {
    let Some(ed) = app.equations.editor.clone() else { return };
    let t = Tokens::get(ui.ctx());
    let mut text = ed.text.clone();
    // ⌘⇧↩ opens the Edit Equation window (taken before the field sees the Enter).
    let expand_key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Enter));
    let mut expand = false;
    let row = ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(egui::Id::new(("equation-source", ed.place)))
                .font(egui::TextStyle::Monospace)
                .desired_width((width - 30.0).max(60.0))
                .hint_text(tl!("LaTeX, e.g. $f(x)=\\sin x$")),
        );
        if widgets::icon_button(ui, "maximize-2", tl!("Edit in a large window (⌘⇧↩)"), ed.window, 24.0).clicked() {
            expand = true;
        }
        r
    });
    let (resp, row_rect) = (row.inner, row.response.rect);
    if expand || expand_key && (resp.has_focus() || resp.lost_focus()) {
        open_window(app);
    }
    if ed.focus {
        resp.request_focus();
        if let Some(e) = app.equations.editor.as_mut() {
            e.focus = false;
        }
    }
    let ctx = ui.ctx().clone();
    typed(app, &ctx, text);
    let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    // The whole row, expand button included: a press on it isn't a click elsewhere.
    let mut rect = row_rect;
    let status = match (&ed.error, ed.requested.is_some() || ed.text != ed.shown && !ed.text.trim().is_empty()) {
        (Some(e), _) => Some((e.clone(), t.error)),
        (None, true) if !app.ui.equation_live && ed.requested.is_none() => {
            Some((tl!("Live preview is off: Render in the window, or Enter to apply").to_string(), t.text_dim))
        }
        (None, true) => Some((tl!("Typesetting…").to_string(), t.text_dim)),
        (None, false) => Some((tl!("Enter to apply · Esc to cancel").to_string(), t.text_dim)),
    };
    if let Some((msg, color)) = status {
        let r = ui.add(egui::Label::new(egui::RichText::new(msg).size(11.0).color(color)).wrap());
        rect = rect.union(r.rect);
    }
    if let Some(e) = app.equations.editor.as_mut() {
        e.rect = Some(rect.expand(4.0));
    }
    if esc && (resp.has_focus() || resp.lost_focus()) {
        cancel(app);
    } else if enter && resp.lost_focus() {
        commit(app, &ctx);
    }
}

/// The editor next to its equation on the canvas.
pub fn show_inline(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(ed) = app.equations.editor.clone() else { return };
    // The Edit Equation window shows the same text: the field gives way to it until it closes.
    if ed.place != Place::Canvas || ed.closing || ed.window {
        if ed.window
            && let Some(e) = app.equations.editor.as_mut()
        {
            e.rect = None;
        }
        return;
    }
    let (Some(rect), Some(view)) = (app.canvas_rect, app.view().copied()) else { return };
    let Some(bounds) = app.session.active().and_then(|d| d.doc.node(NodeId(ed.id))).and_then(|n| n.geometric_bounds()) else { return };
    let xf = crate::canvas::Xf::new(rect, &view);
    let b = xf.rect_to_screen(bounds);
    let width = (b.width() + 40.0).clamp(300.0, 560.0);
    let below = egui::pos2(b.left(), b.bottom() + 10.0);
    let pos = if below.y + 70.0 > rect.bottom() { egui::pos2(b.left(), b.top() - 80.0) } else { below };
    let pos = egui::pos2(pos.x.clamp(rect.left() + 6.0, (rect.right() - width - 30.0).max(rect.left() + 6.0)), pos.y.max(rect.top() + 6.0));
    let t = Tokens::get(ctx);
    egui::Area::new(egui::Id::new("equation-editor")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
        egui::Frame::popup(&ctx.global_style()).fill(t.panel).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(width);
            source_field(app, ui, width);
        });
    });
}

/// The Inspector's Equation section for the selected equation `id`.
pub fn inspector_section(app: &mut SplinxApp, ui: &mut egui::Ui, id: u64) {
    let Some(info) = app.session.execute("equation.inspect", &json!({ "id": id })).ok() else { return };
    widgets::section_header(ui, tl!("Equation"));
    let w = ui.available_width();
    let editing_here = app.equations.editor.as_ref().is_some_and(|e| e.id == id && e.place == Place::Inspector && !e.closing);
    if editing_here {
        source_field(app, ui, w);
    } else {
        let mut text = app
            .equations
            .editor
            .as_ref()
            .filter(|e| e.id == id)
            .map_or_else(|| info["latex"].as_str().unwrap_or_default().to_string(), |e| e.text.clone());
        let resp =
            ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::new("equation-source-idle")).font(egui::TextStyle::Monospace).desired_width(w));
        if resp.gained_focus() || resp.has_focus() {
            let ctx = ui.ctx().clone();
            if open_editor(app, &ctx, Some(id), Place::Inspector).is_ok() {
                typed(app, &ctx, text);
            }
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Size:"));
        let size = info["shownSize"].as_f64().unwrap_or(12.0);
        if let Some(v) = widgets::plain_field(ui, ("equation-size", id), size, "pt", 1, 64.0) {
            // The shown size includes any scale the object took: set the size before it.
            let k = size / info["size"].as_f64().unwrap_or(size).max(1e-9);
            if app.equations.editor.is_some() {
                let ctx = ui.ctx().clone();
                commit(app, &ctx);
            }
            let _ = app.run("equation.edit", json!({ "id": id, "size": v / k.max(1e-9) }));
        }
        widgets::dim_label(ui, tl!("Anchor:"));
        let anchors = ["left", "center", "right"];
        let labels = ["Left", "Center", "Right"];
        let cur = anchors.iter().position(|a| info["anchor"] == *a).and_then(|i| labels.get(i)).copied().unwrap_or("Left");
        if let Some(i) = widgets::dropdown(ui, ("equation-anchor", id), cur, &labels, 76.0)
            && let Some(a) = anchors.get(i)
        {
            let _ = app.run("equation.edit", json!({ "id": id, "anchor": a }));
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Color:"));
        let hex = info["color"].as_str().unwrap_or("#000000").to_string();
        let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        if let Some(c) = hex_rgb(&hex) {
            let t = Tokens::get(ui.ctx());
            ui.painter().rect_filled(r, 3.0, c);
            ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        }
        // The hex being typed lives in egui's memory until Enter (or leaving the field) applies it.
        let key = egui::Id::new(("equation-color", id));
        let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| hex.clone());
        let resp = ui.add(egui::TextEdit::singleline(&mut text).id(key.with("field")).font(egui::TextStyle::Monospace).desired_width(84.0));
        ui.data_mut(|d| d.insert_temp(key.with("rect"), resp.rect));
        if resp.changed() {
            ui.data_mut(|d| d.insert_temp(key, text.clone()));
        }
        if resp.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(key));
            let typed = text.trim();
            let typed = if typed.starts_with('#') { typed.to_string() } else { format!("#{typed}") };
            if hex_rgb(&typed).is_some() && !typed.eq_ignore_ascii_case(&hex) {
                if app.equations.editor.is_some() {
                    let ctx = ui.ctx().clone();
                    commit(app, &ctx);
                }
                let _ = app.run("equation.edit", json!({ "id": id, "color": typed }));
            }
        } else if !resp.has_focus() {
            ui.data_mut(|d| d.remove::<String>(key));
        }
    });
    ui.add_space(4.0);
    let half = (w - 6.0) / 2.0;
    ui.horizontal(|ui| {
        if widgets::flat_button(ui, tl!("Edit on Canvas"), half).clicked() {
            let ctx = ui.ctx().clone();
            if let Err(e) = open_editor(app, &ctx, Some(id), Place::Canvas) {
                app.status(e);
            }
        }
        if widgets::flat_button(ui, tl!("Equation Settings…"), half).clicked() {
            crate::menus::invoke(app, "equation.preamble", json!({}));
        }
    });
    if widgets::flat_button(ui, tl!("Edit in Window…"), w).clicked() {
        let ctx = ui.ctx().clone();
        match open_editor(app, &ctx, Some(id), Place::Inspector) {
            Ok(_) => open_window(app),
            Err(e) => app.status(e),
        }
    }
}

// ---------- the Edit Equation window ----------

/// Show the open editor in the Edit Equation window.
pub fn open_window(app: &mut SplinxApp) {
    if let Some(e) = app.equations.editor.as_mut() {
        e.window = true;
        e.window_focus = true;
    }
    app.equations.preview_zoom = 1.0;
}

/// `equation.editor {id?, open?, live?, text?, render?, apply?, cancel?}`: the Edit Equation window, for
/// agents and tests → the editor's state (`ui.inspect` `equations.editor`) and `live`.
pub fn editor_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let ctx = app.equations.ctx.clone().unwrap_or_default();
    if let Some(live) = p.get("live").and_then(Value::as_bool) {
        app.ui.equation_live = live;
    }
    let b = |k: &str| p.get(k).and_then(Value::as_bool);
    match b("open") {
        Some(false) => {
            if let Some(e) = app.equations.editor.as_mut() {
                e.window = false;
            }
        }
        _ if b("apply") != Some(true) && b("cancel") != Some(true) => {
            let id = p.get("id").and_then(Value::as_u64);
            let current = app.equations.editor.as_ref().filter(|e| id.is_none_or(|i| i == e.id)).map(|e| e.id);
            if current.is_none() {
                open_editor(app, &ctx, id, Place::Canvas)?;
            }
            if !app.equations.editor.as_ref().is_some_and(|e| e.window) {
                open_window(app);
            }
        }
        _ => {}
    }
    if let Some(t) = p.get("text").and_then(Value::as_str) {
        typed(app, &ctx, t.to_string());
    }
    if b("render") == Some(true)
        && let Some(e) = app.equations.editor.as_mut()
    {
        e.render = true;
    }
    if b("apply") == Some(true) {
        commit(app, &ctx);
    } else if b("cancel") == Some(true) {
        cancel(app);
    }
    Ok(json!({ "editor": serde_json::to_value(&app.equations.editor).unwrap_or_default(), "live": app.ui.equation_live }))
}

/// The Edit Equation window's egui id (a new one each time it is placed afresh).
fn window_id(app: &SplinxApp) -> egui::Id {
    egui::Id::new(("equation-window", app.equations.window_gen))
}

/// Does the Edit Equation window remember a place (`last`: its rect last frame) that isn't wholly
/// inside the app's window (it shrank, or moved to a smaller display)? egui would only push it in
/// at the edge.
fn window_off_screen(ctx: &egui::Context, last: Option<egui::Rect>) -> bool {
    let screen = ctx.content_rect();
    last.is_some_and(|r| r.width() <= screen.width() && r.height() <= screen.height() && !screen.expand(1.0).contains_rect(r))
}

/// The Edit Equation window: the source on the left (several lines, wrapped), the typeset preview on
/// the right (scaled to fit, zoomable), Live preview, Render, Cancel and Apply below.
pub fn show_window(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(ed) = app.equations.editor.clone() else { return };
    if !ed.window || ed.closing {
        return;
    }
    let t = Tokens::get(ctx);
    let mut open = true;
    // Centred in the app's window the first time; later where it was left, unless that no longer
    // lies inside the app's window (it shrank, or moved to a smaller display): then it starts
    // afresh, centred. (egui ignores a new position for a window dragged by its title bar, so a
    // fresh id is the way to place it again.)
    if window_off_screen(ctx, ed.window_rect) {
        app.equations.window_gen += 1;
    }
    let id = window_id(app);
    let centre = ctx.content_rect().center();
    let title = match ed.step {
        Some(t) => format!("{} · {t:.2} s", tl!("Edit Equation Step")),
        None => tl!("Edit Equation").to_string(),
    };
    let window = egui::Window::new(title)
        .id(id)
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_size([880.0, 460.0])
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(centre)
        .min_size([480.0, 260.0])
        .frame(egui::Frame::window(&ctx.global_style()).fill(t.panel));
    let resp = window.show(ctx, |ui| window_body(app, ui, &ed));
    if let (Some(r), Some(e)) = (resp, app.equations.editor.as_mut()) {
        e.window_rect = Some(r.response.rect);
    }
    if !open {
        cancel(app);
    }
}

fn window_body(app: &mut SplinxApp, ui: &mut egui::Ui, ed: &Editor) {
    let t = Tokens::get(ui.ctx());
    let ctx = ui.ctx().clone();
    // ⌘↩ renders (taken before the source sees the Enter).
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
        && let Some(e) = app.equations.editor.as_mut()
    {
        e.render = true;
    }
    let avail = ui.available_size();
    let body_h = (avail.y - 44.0).max(140.0);
    let left_w = (avail.x * 0.46).max(220.0);
    let mut cancelled = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(left_w, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_size(egui::vec2(left_w, body_h));
            egui::Frame::NONE
                .fill(t.code_bg)
                .stroke(egui::Stroke::new(1.0, t.input_border))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("equation-window-source").auto_shrink([false, false]).show(ui, |ui| {
                        let mut text = ed.text.clone();
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .id(egui::Id::new("equation-window-source"))
                                .frame(egui::Frame::NONE)
                                .font(egui::FontId::monospace(14.0))
                                .desired_width(f32::INFINITY)
                                .desired_rows(((body_h - 16.0) / 18.0).max(4.0) as usize)
                                .lock_focus(true),
                        );
                        if ed.window_focus {
                            resp.request_focus();
                            if let Some(e) = app.equations.editor.as_mut() {
                                e.window_focus = false;
                            }
                        }
                        typed(app, &ctx, text);
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && (resp.has_focus() || resp.lost_focus()) {
                            cancelled = true;
                        }
                    });
                });
        });
        ui.add_space(6.0);
        let right_w = (ui.available_width()).max(160.0);
        ui.allocate_ui_with_layout(egui::vec2(right_w, body_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_size(egui::vec2(right_w, body_h));
            preview_pane(app, ui, ed, egui::vec2(right_w, body_h));
        });
    });
    if cancelled {
        cancel(app);
        return;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let live = app.ui.equation_live;
        if widgets::check(ui, tl!("Live preview"), live, true) {
            app.ui.equation_live = !live;
        }
        if widgets::flat_button(ui, tl!("Render"), 80.0).on_hover_text(tl!("Typeset now (⌘↩)")).clicked()
            && let Some(e) = app.equations.editor.as_mut()
        {
            e.render = true;
        }
        ui.add_space(10.0);
        widgets::dim_label(ui, tl!("Preview:"));
        for (label, tip, z, w) in [("−", tl!("Zoom Out"), 0.8f32, 28.0), ("Fit", tl!("Fit"), 0.0, 40.0), ("+", tl!("Zoom In"), 1.25, 28.0)] {
            if widgets::flat_button(ui, label, w).on_hover_text(tip).clicked() {
                app.equations.preview_zoom = if z == 0.0 { 1.0 } else { (app.equations.preview_zoom * z).clamp(0.25, 8.0) };
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, tl!("Apply")).clicked() {
                commit(app, &ctx);
            }
            if widgets::flat_button(ui, tl!("Cancel"), 80.0).clicked() {
                cancel(app);
            }
        });
    });
}

/// The typeset preview of what the canvas shows, on white, scaled to fit (times the zoom), with
/// LaTeX's complaint or "Typesetting…" under it.
fn preview_pane(app: &mut SplinxApp, ui: &mut egui::Ui, ed: &Editor, size: egui::Vec2) {
    let t = Tokens::get(ui.ctx());
    let status_h = 34.0;
    let area = egui::vec2(size.x, (size.y - status_h).max(60.0));
    let (rect, _) = ui.allocate_exact_size(area, egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, egui::Color32::WHITE);
    ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let ts = app.session.typesetter.clone();
    let typeset = preamble_of(app, ed.id).and_then(|h| ts.cached(&TexKey::new(h, ed.shown.clone()))).and_then(Result::ok);
    // a step's source: drawn from the typeset steps the frames use (scaled to fit, as below)
    let step_thumb = ed.step.and_then(|_| {
        let head = preamble_of(app, ed.id)?;
        let sp = splinx_doc::eqmorph::store::get(&head, &ed.shown)?;
        let margin = 16.0;
        let (w, h) = (sp.bx.width.max(1.0) as f32, sp.bx.height.max(1.0) as f32);
        let fit = ((rect.width() - 2.0 * margin) / w).min((rect.height() - 2.0 * margin) / h).max(0.05);
        let scale = (fit * app.equations.preview_zoom).min(60.0);
        crate::eqsteps_ui::thumbnail(ui, &head, &ed.shown, (h * scale).min(2000.0), egui::Color32::from_rgb(0x14, 0x17, 0x21))
    });
    if let Some((tex, size)) = step_thumb {
        let r = egui::Rect::from_center_size(rect.center(), size);
        ui.painter_at(rect).image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    } else if let Some(ty) = typeset {
        let ppp = ui.ctx().pixels_per_point();
        let margin = 16.0;
        let (w, h) = (ty.bx.width.max(1.0) as f32, ty.bx.height.max(1.0) as f32);
        let fit = ((rect.width() - 2.0 * margin) / w).min((rect.height() - 2.0 * margin) / h).max(0.05);
        let scale = (fit * app.equations.preview_zoom).min(60.0);
        let (pw, ph) = ((w * scale * ppp).min(4096.0), (h * scale * ppp).min(4096.0));
        let px_scale = f64::from(pw / w);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            (ed.id, &ed.shown, pw as u32, ph as u32).hash(&mut hs);
            hs.finish()
        };
        if app.equations.preview.as_ref().is_none_or(|(k, _)| *k != key)
            && let Some(img) = render_preview(app, &ty, px_scale)
        {
            let tex = ui.ctx().load_texture("equation-preview", img, egui::TextureOptions::LINEAR);
            app.equations.preview = Some((key, tex));
        }
        if let Some((_, tex)) = &app.equations.preview {
            let shown = egui::vec2(w * scale, h * scale);
            let r = egui::Rect::from_center_size(rect.center(), shown);
            let painter = ui.painter_at(rect);
            painter.image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    }
    let (msg, color) = match (&ed.error, ed.requested.is_some(), ed.text != ed.shown && !ed.text.trim().is_empty()) {
        (Some(e), _, _) => (e.clone(), t.error),
        (None, true, _) => (tl!("Typesetting…").to_string(), t.text_dim),
        (None, false, true) if !app.ui.equation_live => (tl!("Live preview is off: Render (⌘↩) to see the changes").to_string(), t.text_dim),
        _ => (String::new(), t.text_dim),
    };
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(msg).size(11.5).color(color)).wrap());
}

/// The typeset outlines on white at `scale` pixels per point (a one-path document, rendered).
fn render_preview(app: &mut SplinxApp, ty: &splinx_engine::tex::Typeset, scale: f64) -> Option<egui::ColorImage> {
    let (w, h) = (ty.bx.width.max(1.0), ty.bx.height.max(1.0));
    let mut doc = splinx_doc::Document::new(w, h);
    let layer = doc.default_layer();
    let id = doc.alloc_id();
    let fill = splinx_color::Paint::solid(splinx_color::Color::rgb(0.08, 0.09, 0.13));
    let node = splinx_doc::Node::path(
        id,
        splinx_geom::PathData::from_bezpath(&ty.path),
        splinx_doc::Appearance::basic(fill, splinx_color::Paint::None, 0.0),
    );
    doc.insert(layer, usize::MAX, node).ok()?;
    let region = splinx_geom::Rect::new(0.0, 0.0, w, h);
    splinx_render::raster_size(region, scale).ok()?;
    let img = app.canvas.renderer.render_region(&doc, region, scale, true);
    Some(egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels))
}

/// `#rrggbb` as a colour (the swatch beside the hex field).
fn hex_rgb(s: &str) -> Option<egui::Color32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let c = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    Some(egui::Color32::from_rgb(c(0)?, c(2)?, c(4)?))
}

// ---------- Equation Settings ----------

/// Apply Equation Settings (`equation.preamble` params): typeset every equation first, in the
/// background, then change them all as one undo step.
pub fn apply_settings(app: &mut SplinxApp, ctx: &egui::Context, params: Value) -> Result<Value, String> {
    let doc = app.session.active().map(|d| d.uid).ok_or("no document")?;
    let keys = app.session.tex_needs("equation.preamble", &params);
    if keys.is_empty() {
        return app.run("equation.preamble", params);
    }
    let ts = app.session.typesetter.clone();
    if !app.equations.jobs.submit(&ts, ctx, keys.clone()) {
        return app.run("equation.preamble", params);
    }
    let n = keys.len();
    app.equations.settings = Some(SettingsJob { doc, params, keys });
    app.status(format!("Typesetting equations… 0/{n}"));
    Ok(json!({ "typesetting": n }))
}

fn settings_frame(app: &mut SplinxApp) {
    let Some(job) = app.equations.settings.clone() else { return };
    let ts = app.session.typesetter.clone();
    let done = job.keys.iter().filter(|k| !app.equations.jobs.inflight.contains(*k)).count();
    if done < job.keys.len() {
        app.status(format!("Typesetting equations… {done}/{}", job.keys.len()));
        return;
    }
    app.equations.settings = None;
    if !app.session.active().is_some_and(|d| d.uid == job.doc) {
        app.status("Equation Settings weren't applied: the document isn't active any more");
        return;
    }
    if let Some(e) = job.keys.iter().find_map(|k| match ts.cached(k) {
        Some(Err(e)) => Some(e),
        None => Some("typesetting failed".to_string()),
        Some(Ok(_)) => None,
    }) {
        app.status(format!("Equation Settings weren't applied: {}", short_error(&e)));
        return;
    }
    match app.run("equation.preamble", job.params.clone()) {
        Ok(v) => {
            let n = v["equations"].as_u64().unwrap_or(0);
            app.status(crate::i18n::tn(n, "Typeset {n} equation again", "Typeset {n} equations again"));
        }
        Err(e) => app.status(e),
    }
}

// ---------- Insert Equation ----------

/// Type › Insert Equation: a new equation (`$x^2$` unless `latex` is given) at the centre of the
/// view (or `x`, `y`), then its editor.
pub fn insert(app: &mut SplinxApp, ctx: &egui::Context, p: &Value) -> Result<Value, String> {
    let st = app.session.active().ok_or("no document")?;
    let doc = st.uid;
    let center = app.view().map(|v| v.center).unwrap_or_default();
    let mut params = json!({
        "latex": p.get("latex").and_then(Value::as_str).unwrap_or("$x^2$"),
        "x": p.get("x").and_then(Value::as_f64).unwrap_or(center.x),
        "y": p.get("y").and_then(Value::as_f64).unwrap_or(center.y),
        "size": p.get("size").and_then(Value::as_f64).unwrap_or(st.doc.label_size()),
    });
    if let Some(c) = p.get("color") {
        params["color"] = c.clone();
    }
    let keys = app.session.tex_needs("equation.create", &params);
    let ts = app.session.typesetter.clone();
    if !keys.is_empty() && app.equations.jobs.submit(&ts, ctx, keys) {
        app.equations.insert = Some((doc, params));
        return Ok(json!({ "typesetting": true }));
    }
    let r = app.run("equation.create", params)?;
    open_editor(app, ctx, r["id"].as_u64(), Place::Canvas)
}

fn insert_frame(app: &mut SplinxApp) {
    let Some((doc, params)) = app.equations.insert.clone() else { return };
    let ts = app.session.typesetter.clone();
    if app.session.tex_needs("equation.create", &params).iter().any(|k| !app.equations.jobs.lost(&ts, k)) {
        return;
    }
    app.equations.insert = None;
    if !app.session.active().is_some_and(|d| d.uid == doc) {
        return;
    }
    match app.run("equation.create", params) {
        // The editor opens next frame, where the context is at hand.
        Ok(r) => app.equations.pending_editor = r["id"].as_u64(),
        Err(e) => app.status(e),
    }
}

/// Open the editor a finished Insert Equation asked for.
pub fn open_pending(app: &mut SplinxApp, ctx: &egui::Context) {
    if let Some(id) = app.equations.pending_editor.take()
        && let Err(e) = open_editor(app, ctx, Some(id), Place::Canvas)
    {
        app.status(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_engine::Session;

    fn app() -> (SplinxApp, egui::Context, u64) {
        let mut app = SplinxApp::new(splinx_testkit::fixtures::session_new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let ctx = egui::Context::default();
        app.session.tex_blocking = false;
        // The fixture typesetter answers at once; give the app the source first.
        let key = TexKey::new(app.session.active().unwrap().doc.tex.head(), "$ab$");
        app.session.typesetter.typeset(&key).unwrap();
        let id = app.run("equation.create", json!({"latex": "$ab$", "x": 50, "y": 100, "size": 10})).unwrap()["id"].as_u64().unwrap();
        (app, ctx, id)
    }

    /// Run frames until `done` (the workers finish in the background).
    fn settle(app: &mut SplinxApp, ctx: &egui::Context, done: impl Fn(&SplinxApp) -> bool) {
        for _ in 0..400 {
            poll(app, ctx);
            if done(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never settled: {}", inspect(app));
    }

    fn width(app: &SplinxApp, id: u64) -> f64 {
        app.session.active().unwrap().doc.node(NodeId(id)).unwrap().geometric_bounds().unwrap().width()
    }

    fn type_text(app: &mut SplinxApp, ctx: &egui::Context, text: &str) {
        typed(app, ctx, text.to_string());
        // As if typing paused a while ago.
        app.equations.editor.as_mut().unwrap().edited_at = -10.0;
    }

    #[test]
    fn typing_typesets_in_the_background_and_commits_as_one_undo_step() {
        let (mut app, ctx, id) = app();
        let undo = app.session.active().unwrap().history.undo.len();
        let w0 = width(&app, id);
        open_editor(&mut app, &ctx, None, Place::Canvas).unwrap();
        assert!(app.session.in_interaction());
        type_text(&mut app, &ctx, "$abcd$");
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.shown == "$abcd$"));
        assert!((width(&app, id) - w0 - 10.0).abs() < 1e-6, "the canvas shows it while editing");
        commit(&mut app, &ctx);
        assert!(app.equations.editor.is_none() && !app.session.in_interaction());
        let st = app.session.active().unwrap();
        assert_eq!(st.history.undo.len(), undo + 1);
        assert_eq!(st.history.undo.last().unwrap().label, "Edit Equation");
        assert_eq!(latex_of(&app, id).unwrap(), "$abcd$");
    }

    #[test]
    fn a_latex_error_shows_and_keeps_the_last_good_render() {
        let (mut app, ctx, id) = app();
        open_editor(&mut app, &ctx, Some(id), Place::Canvas).unwrap();
        type_text(&mut app, &ctx, "$abc$");
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.shown == "$abc$"));
        let w = width(&app, id);
        type_text(&mut app, &ctx, "$abc\\bad$");
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.error.is_some()));
        assert!(app.equations.editor.as_ref().unwrap().error.as_ref().unwrap().contains("Undefined control sequence"));
        assert_eq!(width(&app, id), w, "last good render kept");
        // Enter keeps the last good one.
        commit(&mut app, &ctx);
        assert_eq!(latex_of(&app, id).unwrap(), "$abc$");
        assert!(app.ui.status.contains("Kept the last equation"));
    }

    #[test]
    fn escape_puts_it_back() {
        let (mut app, ctx, id) = app();
        let before = app.session.active().unwrap().doc.clone();
        open_editor(&mut app, &ctx, Some(id), Place::Inspector).unwrap();
        type_text(&mut app, &ctx, "$zzz$");
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.shown == "$zzz$"));
        cancel(&mut app);
        assert!(Arc::ptr_eq(&before, &app.session.active().unwrap().doc));
        assert!(!app.session.in_interaction());
    }

    #[test]
    fn enter_while_typesetting_keeps_the_result_when_it_arrives() {
        let (mut app, ctx, id) = app();
        open_editor(&mut app, &ctx, Some(id), Place::Canvas).unwrap();
        typed(&mut app, &ctx, "$abcdef$".into());
        commit(&mut app, &ctx);
        assert!(app.equations.editor.as_ref().is_some_and(|e| e.closing));
        settle(&mut app, &ctx, |a| a.equations.editor.is_none());
        assert_eq!(latex_of(&app, id).unwrap(), "$abcdef$");
    }

    #[test]
    fn control_requests_wait_for_typesetting_in_order() {
        let (mut app, ctx, _) = app();
        let (req, rx) = ControlRequest::new("engine.execute", json!({"command": "equation.create", "params": {"latex": "$new$", "x": 10, "y": 10}}));
        assert!(park(&mut app, &ctx, req).is_none(), "waits");
        let (req2, rx2) = ControlRequest::new("document.inspect", json!({}));
        assert!(park(&mut app, &ctx, req2).is_none(), "waits behind it");
        settle(&mut app, &ctx, |a| a.equations.parked.is_empty());
        let r = rx.recv().unwrap();
        assert_eq!(r["ok"], true, "{r}");
        let d = rx2.recv().unwrap();
        assert_eq!(d["result"]["history"], json!(["Equation", "Equation"]), "ran after the create: {d}");
        // Known now: runs at once.
        let (req, _) = ControlRequest::new("engine.execute", json!({"command": "equation.create", "params": {"latex": "$new$", "x": 30, "y": 10}}));
        assert!(park(&mut app, &ctx, req).is_some());
        // A batch setting the preamble, then creating: waits for both.
        let calls = json!({"calls": [
            {"method": "engine.execute", "params": {"command": "equation.preamble", "params": {"font": "stix"}}},
            {"method": "engine.execute", "params": {"command": "equation.create", "params": {"latex": "$q$", "x": 5, "y": 5}}},
        ]});
        let (req, rx) = ControlRequest::new("batch", calls);
        let needs = request_needs(&app, &req);
        assert!(needs.len() >= 3 && needs.iter().all(|k| k.head.contains("stix2")), "{needs:?}");
        assert!(park(&mut app, &ctx, req).is_none());
        settle(&mut app, &ctx, |a| a.equations.parked.is_empty());
        let r = rx.recv().unwrap();
        assert_eq!(r["result"]["completed"], 2, "{r}");
    }

    #[test]
    fn settings_typeset_everything_first_then_apply_as_one_step() {
        let (mut app, ctx, id) = app();
        let w = width(&app, id);
        let r = apply_settings(&mut app, &ctx, json!({"font": "stix", "preamble": "\\newcommand{\\R}{\\mathbb{R}}"})).unwrap();
        assert_eq!(r["typesetting"], 1);
        assert!(app.ui.status.starts_with("Typesetting equations"));
        settle(&mut app, &ctx, |a| a.equations.settings.is_none());
        assert!(width(&app, id) > w);
        assert_eq!(app.session.active().unwrap().history.undo.last().unwrap().label, "Equation Settings");
        // One that fails changes nothing.
        let before = app.session.active().unwrap().doc.clone();
        apply_settings(&mut app, &ctx, json!({"preamble": "\\bad"})).unwrap();
        settle(&mut app, &ctx, |a| a.equations.settings.is_none());
        assert!(Arc::ptr_eq(&before, &app.session.active().unwrap().doc));
        assert!(app.ui.status.contains("weren't applied"), "{}", app.ui.status);
    }

    #[test]
    fn double_click_and_enter_open_the_editor() {
        let (mut app, ctx, id) = app();
        app.equations.ctx = Some(ctx.clone());
        app.run("select.none", json!({})).unwrap();
        let b = app.session.active().unwrap().doc.node(NodeId(id)).unwrap().geometric_bounds().unwrap();
        // Between the glyphs (not on ink) still hits the equation.
        let p = splinx_geom::Point::new(b.x0 + 4.5, b.center().y);
        let view = app.view_info();
        crate::canvas::dispatch(&mut app, &splinx_tools::PointerEvent::new(splinx_tools::PointerKind::DoubleClick, p.x, p.y), view);
        assert_eq!(app.equations.editor.as_ref().map(|e| (e.id, e.place)), Some((id, Place::Canvas)));
        cancel(&mut app);
        app.run("select.set", json!({"ids": [id]})).unwrap();
        let r = app.session.tool_key(splinx_tools::ToolKey::Enter, Default::default(), view).unwrap();
        crate::canvas::apply_requests(&mut app, Ok(r));
        assert!(app.equations.editor.is_some());
        let ui = inspect(&app);
        assert_eq!(ui["editor"]["id"], id);
        let _ = Session::new();
    }

    #[test]
    fn the_inspector_colour_field_takes_a_hex() {
        let (mut app, ctx, id) = app();
        app.run("select.set", json!({"ids": [id]})).unwrap();
        // The whole window, as the app draws it.
        let draw: fn(&mut SplinxApp, &mut egui::Ui) = |app, ui| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        };
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        let r: egui::Rect = ctx.data(|d| d.get_temp(egui::Id::new(("equation-color", id)).with("rect"))).unwrap();
        let c = r.center();
        crate::tests_synthetic::control(&mut app, &ctx, "ui.click", json!({"x": c.x, "y": c.y}));
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        crate::tests_synthetic::control(&mut app, &ctx, "ui.key", json!({"key": "A", "cmd": true}));
        crate::tests_synthetic::control(&mut app, &ctx, "ui.text", json!({"text": "#5546AE"}));
        crate::tests_synthetic::control(&mut app, &ctx, "ui.key", json!({"key": "Enter"}));
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        let info = app.session.execute("equation.inspect", &json!({"id": id})).unwrap();
        assert_eq!(info["color"].as_str().unwrap().to_lowercase(), "#5546ae", "{info}");
    }

    #[test]
    fn the_window_edits_several_lines_and_applies_as_one_step() {
        let (mut app, ctx, id) = app();
        app.equations.ctx = Some(ctx.clone());
        let undo = app.session.active().unwrap().history.undo.len();
        let r = app.run("equation.editor", json!({"id": id})).unwrap();
        assert_eq!(r["editor"]["window"], true);
        assert_eq!(r["live"], true);
        app.run("equation.editor", json!({"text": "$a$\n$bcd$"})).unwrap();
        app.equations.editor.as_mut().unwrap().edited_at = -10.0;
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.shown == "$a$\n$bcd$"));
        // The window draws the source, the preview and its buttons.
        let text = crate::tests_labels::painted_text(&mut app, |app, ui| show_window(app, ui.ctx()));
        for l in ["Edit Equation", "Live preview", "Render", "Apply", "Cancel"] {
            assert!(text.contains(l), "{l} in {text}");
        }
        assert!(app.equations.preview.is_some(), "the preview rendered");
        app.run("equation.editor", json!({"apply": true})).unwrap();
        assert!(app.equations.editor.is_none());
        let st = app.session.active().unwrap();
        assert_eq!(st.history.undo.len(), undo + 1);
        assert_eq!(latex_of(&app, id).unwrap(), "$a$\n$bcd$");
    }

    #[test]
    fn the_window_opens_centred_and_comes_back_when_off_screen() {
        let (mut app, ctx, id) = app();
        app.equations.ctx = Some(ctx.clone());
        app.run("equation.editor", json!({"id": id})).unwrap();
        crate::theme::install_fonts(&ctx);
        let frame = |app: &mut SplinxApp, w: f32, h: f32| {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show_window(app, ui.ctx()));
            out.textures_delta.clear();
        };
        let rect = |app: &SplinxApp| egui::AreaState::load(&ctx, window_id(app)).unwrap().rect();
        for _ in 0..3 {
            frame(&mut app, 2560.0, 1440.0);
        }
        let c = rect(&app).center();
        assert!((c.x - 1280.0).abs() < 2.0 && (c.y - 720.0).abs() < 2.0, "centred in the app's window: {:?}", rect(&app));
        // The app's window shrinks: the remembered place is off it, so it is centred again.
        for _ in 0..3 {
            frame(&mut app, 1100.0, 700.0);
        }
        let c = rect(&app).center();
        assert!((c.x - 550.0).abs() < 2.0 && (c.y - 350.0).abs() < 2.0, "centred again: {:?}", rect(&app));
        // Inside the window, a place is kept (here: where it is).
        frame(&mut app, 1300.0, 800.0);
        let c = rect(&app).center();
        assert!((c.x - 550.0).abs() < 2.0, "kept: {:?}", rect(&app));
    }

    #[test]
    fn the_inline_expand_button_opens_the_window() {
        let (mut app, ctx, id) = app();
        app.equations.ctx = Some(ctx.clone());
        crate::theme::install_fonts(&ctx);
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 40.0), egui::vec2(1000.0, 700.0)));
        // The logic pass (a press elsewhere commits) and the popup, as the app's frame runs them.
        let draw: fn(&mut SplinxApp, &mut egui::Ui) = |app, ui| {
            poll(app, ui.ctx());
            show_inline(app, ui.ctx());
        };
        open_editor(&mut app, &ctx, Some(id), Place::Canvas).unwrap();
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        // The button sits at the right end of the row the editor treats as its own.
        let r = app.equations.editor.as_ref().unwrap().rect.unwrap();
        let p = egui::pos2(r.right() - 4.0 - 12.0, r.top() + 4.0 + 12.0);
        crate::tests_synthetic::control(&mut app, &ctx, "ui.click", json!({"x": p.x, "y": p.y}));
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        let e = app.equations.editor.as_ref().expect("still editing");
        assert!(e.window, "the window opened");
        // The field gives way to the window (which shows the same text).
        crate::tests_synthetic::run_synthetic(&mut app, &ctx, draw);
        assert!(app.equations.editor.as_ref().unwrap().rect.is_none());
    }

    #[test]
    fn without_live_preview_only_render_typesets() {
        let (mut app, ctx, id) = app();
        app.equations.ctx = Some(ctx.clone());
        app.run("equation.editor", json!({"id": id, "live": false, "text": "$abcd$"})).unwrap();
        assert!(!app.ui.equation_live, "kept with the preferences");
        app.equations.editor.as_mut().unwrap().edited_at = -10.0;
        for _ in 0..20 {
            poll(&mut app, &ctx);
        }
        let e = app.equations.editor.as_ref().unwrap();
        assert!(e.requested.is_none() && e.shown == "$ab$", "nothing typeset while live preview is off");
        app.run("equation.editor", json!({"render": true})).unwrap();
        settle(&mut app, &ctx, |a| a.equations.editor.as_ref().is_some_and(|e| e.shown == "$abcd$"));
        // Cancel puts it back; the inline field and the window share the text.
        app.run("equation.editor", json!({"text": "$q$"})).unwrap();
        assert_eq!(app.equations.editor.as_ref().unwrap().text, "$q$");
        app.run("equation.editor", json!({"cancel": true})).unwrap();
        assert_eq!(latex_of(&app, id).unwrap(), "$ab$");
        // Apply typesets what isn't yet, then keeps it.
        app.run("equation.editor", json!({"id": id, "text": "$zz$"})).unwrap();
        app.run("equation.editor", json!({"apply": true})).unwrap();
        settle(&mut app, &ctx, |a| a.equations.editor.is_none());
        assert_eq!(latex_of(&app, id).unwrap(), "$zz$");
    }

    #[test]
    fn the_settings_dialog_and_inspector_section_show() {
        let (mut app, _, id) = app();
        crate::dialogs::equation_settings::open(&mut app).unwrap();
        let text = crate::tests_labels::painted_text(&mut app, |app, ui| crate::dialogs::show(app, ui.ctx()));
        for l in ["Equation Settings", "Font:", "Latin Modern", "Preamble:", "OK"] {
            assert!(text.contains(l), "{l} in {text}");
        }
        app.ui.dialog = None;
        app.run("select.set", json!({"ids": [id]})).unwrap();
        let text = crate::tests_labels::painted_text(&mut app, crate::panels::properties::show);
        for l in ["Equation", "$ab$", "Size:", "Color:", "#000000", "Edit on Canvas", "Equation Settings…", "Edit in Window…"] {
            assert!(text.contains(l), "{l} in {text}");
        }
    }
}
