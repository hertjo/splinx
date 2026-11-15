//! TikZ figures in the app: compiled in the background, never on the UI thread.
//!
//! - Control requests that would compile a figure (`file.importTikz`, File › Place of a `.tikz` or
//!   `.tex` file; [`splinx_engine::Session::tikz_needs`]) wait with the equations' requests
//!   ([`crate::equations::park`]) until their figure is compiled, then run and find it ready.
//! - The Import TikZ dialog ([`crate::dialogs::import_tikz`]) compiles for its preview and for OK
//!   here, and shows the result when it arrives ([`poll`]).

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use splinx_engine::tikz::{TikzCompiler, TikzSource};

use crate::SplinxApp;
use crate::control::ControlRequest;

/// The preview's longest side (px).
pub const PREVIEW_PX: f64 = 1200.0;

/// A finished compilation: the source, and for a preview its picture (or why there is none).
struct Done {
    src: TikzSource,
    preview: Option<Result<egui::ColorImage, String>>,
}

/// Background compiling: a worker thread fed with sources, reporting the ones it finished.
#[derive(Default)]
pub struct TikzJobs {
    tx: Option<Sender<(TikzSource, bool)>>,
    done: Option<Receiver<Done>>,
    /// Asked for and not finished yet.
    pub inflight: HashSet<TikzSource>,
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
    /// Asked for and not shown yet.
    pub requested: Option<TikzSource>,
    /// The picture just decoded, waiting for a context to upload it.
    pending: Option<egui::ColorImage>,
}

/// The app's TikZ state.
#[derive(Default)]
pub struct TikzState {
    pub jobs: TikzJobs,
    pub preview: Preview,
    /// The dialog's OK waiting for its figure: the document it was pressed in and the
    /// `file.importTikz` params.
    pub place: Option<(u64, Value)>,
}

/// A preview image from PNG bytes.
fn decode(png: &[u8]) -> Result<egui::ColorImage, String> {
    let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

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
        let Some(tx) = &self.tx else { return false };
        if (self.inflight.insert(src.clone()) || preview) && tx.send((src.clone(), preview)).is_err() {
            self.inflight.remove(&src);
            return false;
        }
        true
    }

    fn start(&mut self, compiler: &Arc<TikzCompiler>, ctx: &egui::Context) -> bool {
        let (tx, rx) = std::sync::mpsc::channel::<(TikzSource, bool)>();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<Done>();
        let rx = Arc::new(Mutex::new(rx));
        let (compiler, ctx) = (compiler.clone(), ctx.clone());
        // One thread: LaTeX is heavy, and figures are compiled one at a time anyway.
        let spawned = std::thread::Builder::new().name("splinx-tikz".into()).spawn(move || {
            loop {
                let next = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok((src, preview)) = next else { break };
                // The result (or LaTeX's error) lands in the compiler's memo.
                let r = splinx_engine::guard::catch_panic(|| compiler.compile(&src));
                let preview = preview.then(|| match r {
                    Ok(Ok(pdf)) => splinx_engine::guard::catch_panic(|| splinx_engine::tikz::preview_png(&pdf, PREVIEW_PX))
                        .map_err(|e| format!("internal error: {e}"))
                        .and_then(|r| r.map_err(|e| e.to_string()))
                        .and_then(|png| decode(&png)),
                    Ok(Err(f)) => Err(f.message().to_string()),
                    Err(e) => Err(format!("internal error: {e}")),
                });
                if done_tx.send(Done { src, preview }).is_err() {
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

/// Show `src` in the dialog's preview: at once when its picture is the one shown, else compiled
/// (and rendered) in the background.
pub fn request_preview(app: &mut SplinxApp, ctx: &egui::Context, src: TikzSource) {
    if app.tikz.preview.src.as_ref() == Some(&src) || app.tikz.preview.requested.as_ref() == Some(&src) {
        return;
    }
    let compiler = app.session.tikz.clone();
    app.tikz.preview.requested = Some(src.clone());
    if !app.tikz.jobs.submit(&compiler, ctx, src.clone(), true) {
        let msg = match compiler.cached(&src) {
            Some(Err(f)) => f.message().to_string(),
            _ => "TikZ figures can't be compiled here".into(),
        };
        let p = &mut app.tikz.preview;
        p.requested = None;
        p.src = Some(src);
        p.texture = None;
        p.error = Some(msg);
    }
}

/// Is the dialog waiting for LaTeX (a preview or OK)?
pub fn busy(app: &SplinxApp) -> bool {
    app.tikz.preview.requested.is_some() || app.tikz.place.is_some()
}

/// Per frame: finished compilations go to the preview and to a waiting OK.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    for d in app.tikz.jobs.collect() {
        let p = &mut app.tikz.preview;
        if p.requested.as_ref() == Some(&d.src)
            && let Some(r) = d.preview
        {
            p.requested = None;
            p.src = Some(d.src.clone());
            match r {
                Ok(img) => {
                    p.size = img.size;
                    p.pending = Some(img);
                    p.error = None;
                }
                Err(e) => {
                    p.texture = None;
                    p.error = Some(e);
                }
            }
        }
    }
    if let Some(img) = app.tikz.preview.pending.take() {
        app.tikz.preview.texture = Some(ctx.load_texture("tikz-preview", img, egui::TextureOptions::LINEAR));
    }
    place_when_ready(app);
    if !app.tikz.jobs.inflight.is_empty() || busy(app) {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Is Import TikZ open?
fn dialog_open(app: &SplinxApp) -> bool {
    app.ui.dialog.as_ref().is_some_and(|d| d.kind == crate::dialogs::import_tikz::KIND)
}

/// A placement waiting for its figure (the dialog's OK, File › Place of a TikZ file), once the
/// figure is compiled: placed (the dialog closes), or LaTeX's error shown in the dialog (else in the
/// status bar).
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
    match app.session.tikz.cached(&src) {
        None if app.tikz.jobs.inflight.contains(&src) => {}
        // Lost (its thread is gone): given up; OK or Place again tries anew.
        None => app.tikz.place = None,
        Some(Err(f)) => {
            app.tikz.place = None;
            failed(app, f.message().to_string());
        }
        Some(Ok(_)) => {
            app.tikz.place = None;
            if app.session.active().map(|d| d.uid) != Some(doc) {
                failed(app, tl!("The document the figure was for is no longer active").into());
                return;
            }
            match app.run("file.importTikz", params) {
                Ok(_) if dialog_open(app) => crate::dialogs::cancel(app),
                Ok(_) => app.status(String::new()),
                Err(e) => failed(app, e),
            }
        }
    }
}

/// Does pasted text hold a TikZ figure (offered to Import TikZ rather than pasted as type)?
pub fn is_tikz(text: &str) -> bool {
    let t = text.trim_start();
    (t.contains("\\begin{tikzpicture}") && t.contains("\\end{tikzpicture}")) || (t.contains("\\begin{tikzcd}") && t.contains("\\end{tikzcd}"))
}
