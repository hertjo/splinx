//! TikZ figures in the app: compiled in the background, never on the UI thread.
//!
//! - Control requests that would compile a figure (`file.importTikz`, File › Place of a `.tikz` or
//!   `.tex` file; [`splinx_engine::Session::tikz_needs`]) wait with the equations' requests
//!   ([`crate::equations::park`]) until their figure is compiled, then run and find it ready.
//! - The Import TikZ dialog ([`crate::dialogs::import_tikz`]) compiles for its preview (live, ~0.7 s
//!   after typing stops) and for Place here, and shows the result when it arrives ([`poll`]). A
//!   preview of code typed over is stopped (its LaTeX run killed) unless Place waits for it.
//!   Pictures shown recently are kept, so going back to earlier code shows its picture at once.
//! - The first time the dialog opens, a small figure is compiled to warm tectonic's cache.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{Value, json};
use splinx_engine::tikz::{TikzCompiler, TikzFailure, TikzSource};

use crate::SplinxApp;
use crate::control::ControlRequest;

/// The preview's longest side (px).
pub const PREVIEW_PX: f64 = 1200.0;

/// Pictures kept for sources shown before.
const PICTURES_KEPT: usize = 12;

/// A finished compilation: the source, and for a preview its picture (or why there is none).
struct Done {
    src: TikzSource,
    preview: Option<Result<egui::ColorImage, String>>,
}

/// A compilation asked of the worker. `preview`: the number of the preview request (a later one
/// makes it stale).
struct Job {
    src: TikzSource,
    preview: Option<u64>,
}

/// Background compiling: a worker thread fed with sources, reporting the ones it finished.
#[derive(Default)]
pub struct TikzJobs {
    tx: Option<Sender<Job>>,
    done: Option<Receiver<Done>>,
    /// Asked for and not finished yet.
    pub inflight: HashSet<TikzSource>,
    /// The latest preview request: older previews are stale.
    latest: Arc<AtomicU64>,
    /// A source a placement waits for: never cancelled.
    keep: Arc<Mutex<Option<TikzSource>>>,
    /// The cache was warmed (once per process).
    warmed: bool,
}

/// The Import TikZ dialog's preview: what it shows (a source and its picture, or LaTeX's error).
#[derive(Default)]
pub struct Preview {
    /// The source the picture or error is of.
    pub src: Option<TikzSource>,
    pub texture: Option<egui::TextureHandle>,
    /// The picture's size (px).
    pub size: [usize; 2],
    pub error: Option<String>,
    /// Asked for and not shown yet, and since when.
    pub requested: Option<TikzSource>,
    pub since: Option<Instant>,
    /// The picture just decoded, waiting for a context to upload it.
    pending: Option<egui::ColorImage>,
    /// Pictures shown recently (newest last).
    kept: Vec<(TikzSource, egui::TextureHandle, [usize; 2])>,
}

/// The app's TikZ state.
#[derive(Default)]
pub struct TikzState {
    pub jobs: TikzJobs,
    pub preview: Preview,
    /// A placement waiting for its figure (the dialog's Place, File › Place of a TikZ file): the
    /// document it is for, the `file.importTikz` params, and since when.
    pub place: Option<(u64, Value)>,
    pub place_since: Option<Instant>,
    /// The figure the open dialog edits (Edit TikZ…).
    pub editing: Option<u64>,
    /// The dialog's fields when it was last closed (code, preamble and options), for next time.
    pub last: Option<Value>,
}

/// A preview image from PNG bytes.
fn decode(png: &[u8]) -> Result<egui::ColorImage, String> {
    let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// A small figure with a label and maths: compiling it fetches what most figures use.
const WARM_UP: &str = "\\begin{tikzpicture}\\draw[->] (0,0) -- (1,0) node[right] {$x$};\\node at (0,1) {warm};\\end{tikzpicture}";

impl TikzJobs {
    /// Compile `src` in the background (unless known or under way), with a preview picture when
    /// `preview`. False when nothing can compile in the background (no thread; the web compiles
    /// nothing and answers at once).
    pub fn submit(&mut self, compiler: &Arc<TikzCompiler>, ctx: &egui::Context, src: TikzSource, preview: bool) -> bool {
        if !compiler.available() {
            // Answers at once (and remembers it): there is nothing to wait for.
            let _ = compiler.compile(&src);
            return false;
        }
        if self.tx.is_none() && !self.start(compiler, ctx) {
            return false;
        }
        if !preview && compiler.cached(&src).is_some() {
            return true;
        }
        let number = preview.then(|| self.latest.fetch_add(1, Ordering::SeqCst) + 1);
        let Some(tx) = &self.tx else { return false };
        if (self.inflight.insert(src.clone()) || preview) && tx.send(Job { src: src.clone(), preview: number }).is_err() {
            self.inflight.remove(&src);
            return false;
        }
        true
    }

    /// Compile the warm-up figure once (the first figure then finds tectonic's cache ready).
    pub fn warm(&mut self, compiler: &Arc<TikzCompiler>, ctx: &egui::Context) {
        if self.warmed || !compiler.available() {
            return;
        }
        self.warmed = true;
        let src = TikzSource { labels: true, ..TikzSource::new(WARM_UP) };
        if compiler.cached(&src).is_none() {
            self.submit(compiler, ctx, src, false);
        }
    }

    /// Never stop the compile of `src` (a placement waits for it).
    pub fn keep(&self, src: Option<TikzSource>) {
        *self.keep.lock().unwrap_or_else(|e| e.into_inner()) = src;
    }

    fn start(&mut self, compiler: &Arc<TikzCompiler>, ctx: &egui::Context) -> bool {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<Done>();
        let rx = Arc::new(Mutex::new(rx));
        let (compiler, ctx, latest, keep) = (compiler.clone(), ctx.clone(), self.latest.clone(), self.keep.clone());
        // One thread: LaTeX is heavy, and figures are compiled one at a time anyway.
        let spawned = std::thread::Builder::new().name("splinx-tikz".into()).spawn(move || {
            loop {
                let next = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok(Job { src, preview }) = next else { break };
                // A preview typed over is stopped, unless a placement waits for its source.
                let stale = || {
                    preview.is_some_and(|g| g != latest.load(Ordering::SeqCst))
                        && keep.lock().unwrap_or_else(|e| e.into_inner()).as_ref() != Some(&src)
                };
                let r = splinx_engine::guard::catch_panic(|| compiler.compile_with(&src, &stale));
                let shown = match &r {
                    Ok(Err(TikzFailure::Cancelled)) => Some(Err("cancelled".to_string())),
                    _ if preview.is_none() => None,
                    Ok(Ok(out)) => Some(
                        splinx_engine::guard::catch_panic(|| splinx_engine::tikz::preview_png(&out.pdf, PREVIEW_PX))
                            .map_err(|e| format!("internal error: {e}"))
                            .and_then(|r| r.map_err(|e| e.to_string()))
                            .and_then(|png| decode(&png)),
                    ),
                    Ok(Err(f)) => Some(Err(f.message().to_string())),
                    Err(e) => Some(Err(format!("internal error: {e}"))),
                };
                if done_tx.send(Done { src, preview: shown }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        if spawned.is_err() {
            return false;
        }
        self.tx = Some(tx);
        self.done = Some(done_rx);
        true
    }

    /// The compilations finished since last asked.
    fn collect(&mut self) -> Vec<Done> {
        let mut out = vec![];
        if let Some(rx) = &self.done {
            while let Ok(d) = rx.try_recv() {
                self.inflight.remove(&d.src);
                out.push(d);
            }
        }
        out
    }
}

// ---------- control requests ----------

/// The figures a control request waits for (engine commands, also inside a batch).
pub fn request_needs(app: &SplinxApp, req: &ControlRequest) -> Vec<TikzSource> {
    let p = &req.params;
    let s = &app.session;
    let command = |p: &Value| p.get("command").or_else(|| p.get("id")).and_then(Value::as_str).map(str::to_string);
    let params = |p: &Value| p.get("params").cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({}));
    let mut out: Vec<TikzSource> = vec![];
    let mut add = |c: Option<String>, p: Value| {
        for src in c.map(|c| s.tikz_needs(&c, &p)).unwrap_or_default() {
            if !out.contains(&src) {
                out.push(src);
            }
        }
    };
    match req.method.as_str() {
        "engine.execute" | "ui.menu.invoke" | "command" if p.get("doc").is_none_or(Value::is_null) => add(command(p), params(p)),
        "batch" if p.get("doc").is_none_or(Value::is_null) => {
            for call in p.get("calls").and_then(Value::as_array).into_iter().flatten() {
                let m = call.get("method").and_then(Value::as_str).unwrap_or_default();
                let cp = call.get("params").cloned().unwrap_or_else(|| json!({}));
                if matches!(m, "engine.execute" | "ui.menu.invoke" | "command") && cp.get("doc").is_none_or(Value::is_null) {
                    add(command(&cp), params(&cp));
                }
            }
        }
        _ => {}
    }
    out
}

/// Compile what `needs` lists in the background. True when the request is to wait for it.
pub fn submit_needs(app: &mut SplinxApp, ctx: &egui::Context, needs: Vec<TikzSource>) -> bool {
    let compiler = app.session.tikz.clone();
    let mut waiting = false;
    for src in needs {
        if app.tikz.jobs.inflight.contains(&src) {
            waiting = true;
        } else if compiler.cached(&src).is_none() {
            waiting |= app.tikz.jobs.submit(&compiler, ctx, src, false);
        }
    }
    waiting
}

// ---------- the dialog ----------

/// Show `src` in the dialog's preview: at once when its picture is the one shown or one kept,
/// else compiled (and rendered) in the background; an earlier preview still compiling is stopped.
pub fn request_preview(app: &mut SplinxApp, ctx: &egui::Context, src: TikzSource) {
    let p = &mut app.tikz.preview;
    if p.src.as_ref() == Some(&src) && p.requested.is_none() || p.requested.as_ref() == Some(&src) {
        return;
    }
    if let Some(i) = p.kept.iter().position(|(s, _, _)| *s == src) {
        let (s, tex, size) = p.kept.remove(i);
        p.kept.push((s.clone(), tex.clone(), size));
        p.src = Some(s);
        p.texture = Some(tex);
        p.size = size;
        p.error = None;
        p.requested = None;
        p.since = None;
        return;
    }
    let compiler = app.session.tikz.clone();
    p.requested = Some(src.clone());
    p.since = Some(Instant::now());
    if !app.tikz.jobs.submit(&compiler, ctx, src.clone(), true) {
        let msg = match compiler.cached(&src) {
            Some(Err(f)) => f.message().to_string(),
            _ => "TikZ figures can't be compiled here".into(),
        };
        let p = &mut app.tikz.preview;
        p.requested = None;
        p.since = None;
        p.src = Some(src);
        p.texture = None;
        p.error = Some(msg);
    }
}

/// Is the dialog waiting for LaTeX (a preview or Place)?
pub fn busy(app: &SplinxApp) -> bool {
    app.tikz.preview.requested.is_some() || app.tikz.place.is_some()
}

/// How long the dialog has waited for LaTeX (seconds), while it waits.
pub fn waiting_for(app: &SplinxApp) -> Option<f32> {
    let since = [app.tikz.place_since.filter(|_| app.tikz.place.is_some()), app.tikz.preview.since.filter(|_| app.tikz.preview.requested.is_some())];
    since.into_iter().flatten().min().map(|t| t.elapsed().as_secs_f32())
}

/// Per frame: finished compilations go to the preview and to a waiting placement.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    for d in app.tikz.jobs.collect() {
        let p = &mut app.tikz.preview;
        if p.requested.as_ref() == Some(&d.src)
            && let Some(r) = d.preview
        {
            match r {
                // Stopped for newer code: the newer request is the one shown.
                Err(e) if e == "cancelled" => {}
                Ok(img) => {
                    p.requested = None;
                    p.since = None;
                    p.src = Some(d.src.clone());
                    p.size = img.size;
                    p.pending = Some(img);
                    p.error = None;
                }
                Err(e) => {
                    p.requested = None;
                    p.since = None;
                    p.src = Some(d.src.clone());
                    p.texture = None;
                    p.error = Some(e);
                }
            }
        }
    }
    if let Some(img) = app.tikz.preview.pending.take() {
        let p = &mut app.tikz.preview;
        let tex = ctx.load_texture("tikz-preview", img, egui::TextureOptions::LINEAR);
        if let Some(src) = p.src.clone() {
            p.kept.retain(|(s, _, _)| *s != src);
            p.kept.push((src, tex.clone(), p.size));
            if p.kept.len() > PICTURES_KEPT {
                drop(p.kept.remove(0));
            }
        }
        p.texture = Some(tex);
    }
    place_when_ready(app);
    if !app.tikz.jobs.inflight.is_empty() || busy(app) {
        // The elapsed time ticks while it waits.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Is Import TikZ open?
fn dialog_open(app: &SplinxApp) -> bool {
    app.ui.dialog.as_ref().is_some_and(|d| d.kind == crate::dialogs::import_tikz::KIND)
}

/// Start a placement: `params` for `file.importTikz` (or, with `__queue`, the file to load into
/// the place cursor) in document `doc`, once its figure is compiled.
pub fn wait_and_place(app: &mut SplinxApp, ctx: &egui::Context, doc: u64, params: Value, src: TikzSource) {
    app.tikz.jobs.keep(Some(src.clone()));
    app.tikz.place = Some((doc, params));
    app.tikz.place_since = Some(Instant::now());
    let compiler = app.session.tikz.clone();
    if !app.tikz.jobs.inflight.contains(&src) {
        app.tikz.jobs.submit(&compiler, ctx, src, false);
    }
}

/// A placement waiting for its figure (the dialog's Place, File › Place of a TikZ file), once the
/// figure is compiled: placed (the dialog closes) or loaded into the place cursor, or LaTeX's
/// error shown in the dialog (else in the status bar).
fn place_when_ready(app: &mut SplinxApp) {
    let Some((doc, params)) = app.tikz.place.as_ref() else { return };
    let (doc, params) = (*doc, params.clone());
    let Ok(src) = splinx_engine::tikz::source_of(&params) else {
        app.tikz.place = None;
        return;
    };
    let failed = |app: &mut SplinxApp, msg: String| {
        if dialog_open(app) {
            let p = &mut app.tikz.preview;
            p.src = Some(src.clone());
            p.texture = None;
            p.error = Some(msg);
        } else {
            app.status(msg);
        }
    };
    let done = |app: &mut SplinxApp| {
        app.tikz.place = None;
        app.tikz.place_since = None;
        app.tikz.jobs.keep(None);
    };
    match app.session.tikz.cached(&src) {
        None if app.tikz.jobs.inflight.contains(&src) => {}
        // Lost (its thread is gone): given up; Place again tries anew.
        None => done(app),
        Some(Err(f)) => {
            done(app);
            failed(app, f.message().to_string());
        }
        Some(Ok(_)) => {
            done(app);
            if app.session.active().map(|d| d.uid) != Some(doc) {
                failed(app, tl!("The document the figure was for is no longer active").into());
                return;
            }
            // From File › Place: the place cursor, so a click puts the figure there.
            if params.get("__queue").is_some() {
                let mut q = json!({});
                if let Some(path) = params.get("path").filter(|v| !v.is_null()) {
                    q["paths"] = json!([path]);
                } else if let (Some(n), Some(d)) = (params.get("name"), params.get("dataBase64")) {
                    q["files"] = json!([{ "name": n, "dataBase64": d }]);
                }
                match crate::place::queue(app, &q) {
                    Ok(_) => app.status(tl!("Click to place the TikZ figure, or drag to size it").to_string()),
                    Err(e) => app.status(e),
                }
                return;
            }
            let mut params = params;
            if let Some(o) = params.as_object_mut() {
                o.remove("__queue");
            }
            match app.run("file.importTikz", params) {
                Ok(_) if dialog_open(app) => {
                    crate::dialogs::import_tikz::remember(app);
                    crate::dialogs::cancel(app)
                }
                Ok(_) => app.status(String::new()),
                Err(e) => failed(app, e),
            }
        }
    }
}

/// Does pasted text hold a TikZ figure (offered to Import TikZ rather than pasted as type)?
pub fn is_tikz(text: &str) -> bool {
    let t = text.trim_start();
    ["tikzpicture", "tikzcd", "circuitikz"].iter().any(|e| t.contains(&format!("\\begin{{{e}}}")) && t.contains(&format!("\\end{{{e}}}")))
}

/// The TikZ figure selected (one object), if any.
pub fn selected_figure(app: &SplinxApp) -> Option<u64> {
    let st = app.session.active()?;
    match st.selection.objects[..] {
        [id] => st.doc.node(id).filter(|n| n.tikz.is_some()).map(|_| id.0),
        _ => None,
    }
}

/// Object › Edit TikZ… (`object.editTikz {id?}`): the figure's code in the Import TikZ dialog, whose
/// Update compiles it again in place.
pub fn edit_command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let id = p.get("id").and_then(Value::as_u64).or_else(|| selected_figure(app)).ok_or_else(|| tl!("Select a TikZ figure to edit").to_string())?;
    crate::dialogs::import_tikz::open_edit(app, id)
}
