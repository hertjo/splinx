//! Editing on the spot: Edit on an animation slide opens its script in the Script panel (a run
//! there renders the animation's frames into the deck again and rebuilds); on a text slide it
//! opens the frame's `.tex` (the main file or the one it `\input`s the frame from) at the frame's
//! line in the view's editor pane. Saving rebuilds the PDF in
//! the background (debounced), and only the pages that changed are drawn again; the slide shown
//! stays.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use super::build::{Build, Outcome, Step};
use super::model::{self, EditTarget};
use super::pages::{Source, What};
use super::{DeckView, read_pdf};
use crate::SplinxApp;

/// A save rebuilds after this pause (ms), so saves in a row build once.
pub const REBUILD_DELAY_MS: f64 = 700.0;

/// The deck's TeX file open in the view's editor pane.
#[derive(Clone, Debug, PartialEq)]
pub struct TexEditor {
    pub path: PathBuf,
    pub text: String,
    /// The text as last read or saved.
    pub saved: String,
    /// Put the cursor on this 1-based line next frame (and give the editor the keyboard).
    pub goto: Option<usize>,
    /// Scroll this line into view next frame (the cursor stays).
    pub reveal: Option<usize>,
}

impl TexEditor {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

/// The last rebuild's failure: its log excerpt and the main file's line it names.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildError {
    pub lines: Vec<String>,
    pub line: Option<usize>,
    pub step: Step,
}

/// Edit the slide shown (`deck.edit`): its animation's script, else its source line.
pub fn edit(app: &mut SplinxApp) -> Result<Value, String> {
    let v = app.decks.open.as_mut().ok_or_else(|| tl!("No deck is open: File › Open Deck…").to_string())?;
    let target = v.deck.edit_target(v.current).ok_or_else(|| tl!("No slide to edit").to_string())?;
    match target {
        EditTarget::Script(path) => {
            let p = path.display().to_string();
            app.run("window.panel", json!({"panel": "script"}))?;
            let r = app.run("script.open", json!({"path": p}))?;
            Ok(json!({"script": p, "opened": r}))
        }
        EditTarget::Tex(path, line) => {
            open_tex(v, &path, line)?;
            Ok(json!({"tex": path.display().to_string(), "line": line}))
        }
    }
}

/// Open a TeX file of the deck in the editor pane at `line` (the file open there stays as it is;
/// another one with unsaved changes is saved first).
pub fn open_tex(v: &mut DeckView, path: &Path, line: usize) -> Result<(), String> {
    match v.editor.as_mut().filter(|e| e.path == path) {
        Some(e) => e.goto = Some(line),
        None => {
            if v.editor.as_ref().is_some_and(TexEditor::dirty) {
                save(v)?;
            }
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            v.editor = Some(TexEditor { path: path.to_path_buf(), saved: text.clone(), text, goto: Some(line), reveal: None });
        }
    }
    Ok(())
}

/// Save the editor pane's text and rebuild soon.
pub fn save(v: &mut DeckView) -> Result<(), String> {
    let Some(e) = v.editor.as_mut() else { return Ok(()) };
    std::fs::write(&e.path, &e.text).map_err(|err| format!("{}: {err}", e.path.display()))?;
    e.saved = e.text.clone();
    v.rebuild_at = Some(crate::now_ms() + REBUILD_DELAY_MS);
    Ok(())
}

/// The steps a rebuild takes: the animations whose script changed since their frames (or `force`
/// ones), then the PDF.
pub fn steps(v: &DeckView, force: &[String]) -> Vec<Step> {
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut out = vec![];
    for a in &v.deck.anims {
        let Some(script) = a.script.clone() else { continue };
        let manifest = a.prefix.with_file_name(format!("{}.slides.json", a.base));
        // (a second's slack: copies of a deck get their files' times in any order)
        let stale = matches!((mtime(&script), mtime(&manifest)), (Some(s), Some(m)) if s.duration_since(m).is_ok_and(|d| d.as_secs_f64() > 1.0));
        if stale || force.contains(&a.base) {
            out.push(Step::Frames(a.base.clone(), script));
        }
    }
    out.push(Step::Pdf);
    out
}

/// Start a rebuild (`deck.rebuild`); one already under way finishes first.
pub fn rebuild(app: &mut SplinxApp, force: &[String]) -> Result<Value, String> {
    let v = app.decks.open.as_mut().ok_or_else(|| tl!("No deck is open: File › Open Deck…").to_string())?;
    if let Some(b) = v.build.as_ref() {
        return Ok(json!({"building": true, "step": b.label(), "queued": false}));
    }
    let steps = steps(v, force);
    let names: Vec<String> = steps
        .iter()
        .map(|s| match s {
            Step::Frames(b, _) => format!("frames {b}"),
            Step::Pdf => "pdf".into(),
        })
        .collect();
    v.build = Some(Build::new(steps));
    v.rebuild_at = None;
    Ok(json!({"building": true, "steps": names}))
}

/// The Python the deck builds with: the Script panel's.
fn python(app: &SplinxApp) -> crate::script::PythonCommand {
    let job = crate::script::job(app, 0);
    match app.services.python_command.as_ref() {
        Some(cmd) => cmd(&job),
        None => crate::script::PythonCommand { program: std::env::var("SPLINX_PYTHON").unwrap_or_else(|_| "python3".into()), ..Default::default() },
    }
}

/// Per frame: a save's rebuild when its pause is over, the next step, a step that finished.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(v) = app.decks.open.as_mut() else { return };
    if let Some(at) = v.rebuild_at {
        let wait = at - crate::now_ms();
        if wait <= 0.0 {
            let _ = rebuild(app, &[]);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(wait as u64 + 1));
            return;
        }
    }
    let python = python(app);
    let Some(v) = app.decks.open.as_mut() else { return };
    let Some(b) = v.build.as_mut() else { return };
    if b.running.is_none() {
        if b.steps.is_empty() {
            v.build = None;
            return;
        }
        let step = b.steps.remove(0);
        let c = ctx.clone();
        let rx = super::build::start(&python, &v.deck.dir, step.clone(), move || c.request_repaint());
        b.running = Some((step, rx, crate::now_ms()));
    }
    let done = b.running.as_ref().and_then(|(_, rx, _)| rx.try_recv().ok());
    match done {
        Some(outcome) => finished(app, outcome),
        None => ctx.request_repaint_after(std::time::Duration::from_millis(250)),
    }
}

/// A step ended: on to the next, or stop at a failure; the PDF built shows.
pub fn finished(app: &mut SplinxApp, o: Outcome) {
    let Some(v) = app.decks.open.as_mut() else { return };
    if let Some(b) = v.build.as_mut() {
        b.running = None;
    }
    if !o.ok {
        v.build = None;
        let what = match &o.step {
            Step::Pdf => tl!("The deck didn't build").to_string(),
            Step::Frames(base, _) => crate::i18n::fmt(tl!("{base} didn't render"), &[("base", base)]),
        };
        app.ui.status = what;
        if let Some(v) = app.decks.open.as_mut() {
            v.build_error = Some(BuildError { lines: o.excerpt, line: o.line, step: o.step });
        }
        return;
    }
    if let Step::Frames(base, _) = &o.step {
        v.rerendered.push(base.clone());
    }
    // (a newer change waits to build: its build reads the deck, this one's PDF is already old)
    if o.step == Step::Pdf && v.rebuild_at.is_none() {
        v.build_error = None;
        reload(v);
        app.ui.status = crate::i18n::fmt(tl!("Deck rebuilt in {secs} s"), &[("secs", &format!("{:.1}", o.secs))]);
    }
}

/// Read the deck again after a build: the pages that changed are drawn again, the others keep
/// their pictures; the slide shown stays (the same frame and overlay when it still exists).
pub fn reload(v: &mut DeckView) {
    // Notes being typed are written first: the frames are read again.
    let _ = super::arrange::commit(v);
    let (pdf, sizes, problem) = read_pdf(&model::pdf_path(&v.deck.dir));
    let deck = model::load(&v.deck.dir, Some(sizes.len()));
    let old_prints = std::mem::take(&mut v.prints);
    let prints = splinx_pdf::page_fingerprints(&pdf).unwrap_or_default();
    let at = v.deck.pages.get(v.current).cloned();
    let anims_changed: Vec<String> = std::mem::take(&mut v.rerendered);
    v.current = at
        .and_then(|p| deck.frames.get(p.frame).map(|f| f.first + p.overlay.min(f.pages.saturating_sub(1))))
        .unwrap_or(v.current)
        .min(deck.pages.len().saturating_sub(1));
    v.play = None;
    v.problem = problem;
    v.pdf = Arc::new(pdf);
    v.sizes = sizes;
    v.deck = deck;
    v.order = Arc::default();
    let unchanged: Vec<bool> = prints.iter().enumerate().map(|(i, p)| old_prints.get(i) == Some(p)).collect();
    v.prints = prints;
    v.changed = unchanged.iter().filter(|u| !**u).count();
    if let Some(pages) = v.pages.as_mut() {
        let anims = v.deck.anims.iter().map(|a| (a.prefix.clone(), a.width, a.height)).collect();
        let keep_regions: Vec<(usize, super::pages::Region)> =
            pages.regions.iter().filter(|(p, _)| unchanged.get(**p).copied().unwrap_or(false)).map(|(p, r)| (*p, *r)).collect();
        let fresh: Vec<String> = anims_changed;
        let deck_anims: Vec<String> = v.deck.anims.iter().map(|a| a.base.clone()).collect();
        pages.set_source(Source { pdf: v.pdf.clone(), anims, generation: 0, order: Arc::default() });
        pages.carry(|w| match w {
            What::Page(i) => unchanged.get(*i).copied().unwrap_or(false),
            What::Frame { anim, .. } => deck_anims.get(*anim).is_some_and(|b| !fresh.contains(b)),
            What::Region { .. } => false,
        });
        pages.regions.extend(keep_regions);
    }
    if let Some(e) = v.editor.as_mut()
        && let Some(f) = v.deck.frames.get(v.deck.pages.get(v.current).map_or(0, |p| p.frame))
        && f.file.as_deref() == Some(e.path.as_path())
        && let Some(line) = f.line
    {
        e.reveal = Some(line);
    }
    v.reveal = true;
}

/// The Script panel's run ended: when it ran a deck animation's script, render that animation
/// into the deck again (the script saved first) and rebuild.
pub fn script_ended(app: &mut SplinxApp, code: Option<i32>) {
    if code != Some(0) {
        return;
    }
    let Some(path) = app.ui.script.path.clone() else { return };
    let Some(v) = app.decks.open.as_ref() else { return };
    let same = |a: &Path| a == Path::new(&path) || std::fs::canonicalize(a).ok() == std::fs::canonicalize(&path).ok();
    let Some(base) = v.deck.anims.iter().find(|a| a.script.as_deref().is_some_and(same)).map(|a| a.base.clone()) else { return };
    if app.ui.script.dirty {
        let _ = app.run("script.save", json!({}));
    }
    let _ = rebuild(app, &[base]);
}
