//! The Deck view (File › Open Deck…): a slim viewer of a lecture deck made with `sx.deck` (its
//! folder with `deck.json`, `main.tex`, `figs/` and `build/`). It shows the built presentation PDF
//! (`build/<slug>.pdf`) as slides: a thin thumbnail strip, the current slide large, ‹ ›. The
//! content stays in LaTeX and the figure scripts; the view only clicks through it and opens the
//! right source to edit.
//!
//! Keys while it shows: → / Space / PageDown / a click go on, ← / PageUp back, Home / End, a
//! thumbnail goes to its slide. An animation slide (`\janim`) plays its frames in place from
//! the previous slide stop to its own and holds, as the web build does; a press while it plays
//! finishes it.
//!
//! F5 presents full screen: the slide alone, or the presenter view (the slide, the next one, the
//! notes, a timer; S switches between the two, R starts the timer again). The presenter view
//! is a layout of the one window, not a second window: see [`view`].
//!
//! Each slide has speaker notes, typed in the strip under it (Beamer `\note`s in the source, see
//! [`source`]); a slide moves by dragging it in the slide strip or with ⌥↑ / ⌥↓, which moves its
//! frame in the source. Both are undone with ⌘Z ([`arrange`]).
//!
//! Commands: `deck.open {path?}`, `deck.close`, `deck.show {on?}`, `deck.goto {slide, play?}`,
//! `deck.next`, `deck.back`, `deck.status`, `deck.notes {slide?, all?}`, `deck.setNotes {slide?,
//! notes}`, `deck.moveSlide {slide?, to? | by?}`, `deck.undo`, `deck.redo`.

pub mod arrange;
pub mod build;
pub mod edit;
pub mod model;
pub mod pages;
pub mod source;
pub(crate) mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::Key;
use serde_json::{Value, json};

use crate::SplinxApp;
pub use model::{Deck, EditTarget};
use pages::{Pages, Source};

/// The deck open in the app (one at a time) and whether its view shows.
#[derive(Default)]
pub struct Decks {
    pub open: Option<Box<DeckView>>,
    pub shown: bool,
    /// The notes strip under the slide is hidden.
    pub notes_hidden: bool,
    /// Presenting starts in the presenter view (the last one used).
    pub presenter: bool,
}

/// An animation playing on the current slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub anim: usize,
    /// Its frames played, 1-based: from `from` to `to`; `shown` is on screen.
    pub from: usize,
    pub to: usize,
    pub shown: usize,
    /// Animation time played (ms) and the clock it was last advanced at.
    pub clock: f64,
    pub tick: f64,
}

/// An open deck and where the viewer is in it.
pub struct DeckView {
    pub deck: Deck,
    pub pdf: Arc<Vec<u8>>,
    /// Each page's size in points.
    pub sizes: Vec<(f64, f64)>,
    /// The pictures (made once the view first shows: the workers need its context).
    pub pages: Option<Pages>,
    /// The slide shown (0-based page of the PDF).
    pub current: usize,
    pub play: Option<Play>,
    /// When the deck opened and how long its first slide took to show (ms).
    pub opened_at: f64,
    pub first_slide_ms: Option<f64>,
    /// Scroll the thumbnail strip to the current slide next frame.
    pub reveal: bool,
    /// Why the PDF couldn't be shown (not built yet, unreadable).
    pub problem: Option<String>,
    /// Each page's fingerprint (a rebuild redraws the pages whose fingerprint changed) and how
    /// many the last rebuild changed.
    pub prints: Vec<u64>,
    pub changed: usize,
    /// The TeX file in the editor pane ([`edit`]).
    pub editor: Option<edit::TexEditor>,
    /// The rebuild under way, the one a save asked for (when, ms), the last one's failure, and the
    /// animations rendered again since the PDF was last read.
    pub build: Option<build::Build>,
    pub rebuild_at: Option<f64>,
    pub build_error: Option<edit::BuildError>,
    pub rerendered: Vec<String>,
    /// Presenting full screen (F5).
    pub present: Option<Presenting>,
    /// Going on to an animation slide: the slide shown before (and since when, ms), kept on
    /// screen until the animation's start frame can be drawn, so its end never flashes first.
    pub held: Option<(usize, f64)>,
    /// What the slide area drew last: the page and the animation frame over it (for tests).
    pub painted: Option<(usize, Option<usize>)>,
    /// The PDF page each slide shows after slides moved, until the rebuild (empty: in order).
    pub order: Arc<Vec<usize>>,
    /// The deck's own undo and redo (notes and moves).
    pub history: arrange::History,
    /// The notes being typed in the strip.
    pub notes_draft: Option<arrange::NotesDraft>,
    /// A text field has the keyboard (⌘Z is the field's then).
    pub typing: bool,
    /// The frame being dragged in the slide strip and where it would go (0-based frames).
    pub drag: Option<(usize, Option<usize>)>,
}

/// Presenting the deck full screen: the screen mode and full-screen state to go back to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presenting {
    pub screen_mode: u8,
    /// The window's full-screen state before (known once the window was asked).
    pub was_fullscreen: Option<bool>,
    /// The window's full-screen state to set next frame.
    pub set: Option<bool>,
    pub blank: bool,
    /// The presenter view (the slide, the next one, the notes and a timer), else the audience's.
    pub presenter: bool,
    /// When the timer started (ms; R starts it again).
    pub started: f64,
}

impl Presenting {
    /// The time presented (ms).
    pub fn elapsed(&self, now: f64) -> f64 {
        (now - self.started).max(0.0)
    }
}

impl DeckView {
    pub fn count(&self) -> usize {
        self.deck.pages.len()
    }

    /// Go to page `i` (clamped), playing its animation when `play` and it has one.
    pub fn go(&mut self, i: usize, play: bool) {
        let Some(last) = self.count().checked_sub(1) else { return };
        // What is on screen now: a slide still held, else the current one.
        let before = self.held.map_or(self.current, |h| h.0);
        self.current = i.min(last);
        self.reveal = true;
        let now = crate::now_ms();
        self.play = play.then(|| self.deck.segment(self.current)).flatten().map(|(anim, from, to)| Play {
            anim,
            from,
            to,
            shown: from,
            clock: 0.0,
            tick: now,
        });
        // The page shows the animation's end: the slide before stays until its start is drawn.
        self.held = self.play.map(|_| (before, now));
    }

    /// The next press: finish the animation playing, else the next slide (playing).
    pub fn next(&mut self) {
        if self.play.take().is_some() {
            self.held = None;
            return;
        }
        if self.current + 1 < self.count() {
            self.go(self.current + 1, true);
        }
    }

    /// Back: the slide before, as it ends.
    pub fn back(&mut self) {
        self.go(self.current.saturating_sub(1), false);
    }

    /// Advance the animation playing to `now` (ms) as far as frames are `ready`; it stalls on a
    /// frame not made yet rather than skipping it. Returns whether it still plays.
    pub fn advance(&mut self, now: f64, ready: impl Fn(usize) -> bool) -> bool {
        let Some(p) = self.play.as_mut() else { return false };
        let fps = self.deck.anims.get(p.anim).map_or(30.0, |a| a.fps);
        let dt = (now - p.tick).clamp(0.0, 250.0);
        p.tick = now;
        p.clock += if dt.is_finite() { dt } else { 0.0 };
        let steps = (p.clock / 1000.0 * fps).floor();
        let target = if steps.is_finite() { p.from.saturating_add(steps.min(1.0e6) as usize).min(p.to) } else { p.from };
        while p.shown < target && ready(p.shown + 1) {
            p.shown += 1;
        }
        if p.shown < target {
            // Waiting for a frame: the clock waits at its time too (it shows once it arrives).
            p.clock = p.clock.min((p.shown + 1 - p.from) as f64 * 1000.0 / fps);
        }
        if p.shown >= p.to {
            self.play = None;
            return false;
        }
        true
    }
}

pub fn shown(app: &SplinxApp) -> bool {
    app.decks.shown && app.decks.open.is_some()
}

/// The status bar's line while the Deck view shows: "Slide n of N" (none: no slides yet).
pub fn status_label(app: &SplinxApp) -> Option<String> {
    let v = app.decks.open.as_ref()?;
    let n = v.count();
    (n > 0).then(|| crate::i18n::fmt(tl!("Slide {n} of {count}"), &[("n", &(v.current.min(n - 1) + 1).to_string()), ("count", &n.to_string())]))
}

/// The deck's title for its tab, and whether its view shows.
pub fn tab(app: &SplinxApp) -> Option<(String, bool)> {
    app.decks.open.as_ref().map(|d| (d.deck.title.clone(), app.decks.shown))
}

/// The deck folder `path` names (a deck folder, its `deck.json` or its built PDF).
pub fn deck_for(path: &str) -> Option<PathBuf> {
    model::deck_dir(Path::new(path))
}

/// Read the deck in `dir` (the PDF's bytes and pages) and show it.
pub fn open(app: &mut SplinxApp, dir: &Path) -> Result<Value, String> {
    let t0 = crate::now_ms();
    let (pdf, sizes, problem) = read_pdf(&model::pdf_path(dir));
    let deck = model::load(dir, Some(sizes.len()));
    let mut v = DeckView {
        deck,
        pdf: Arc::new(pdf),
        sizes,
        pages: None,
        current: 0,
        play: None,
        opened_at: t0,
        first_slide_ms: None,
        reveal: true,
        problem,
        prints: vec![],
        changed: 0,
        editor: None,
        build: None,
        rebuild_at: None,
        build_error: None,
        rerendered: vec![],
        present: None,
        held: None,
        painted: None,
        order: Arc::default(),
        history: arrange::History::default(),
        notes_draft: None,
        typing: false,
        drag: None,
    };
    v.prints = splinx_pdf::page_fingerprints(&v.pdf).unwrap_or_default();
    // The same deck again keeps its place, its editor and its undo.
    if let Some(mut old) = app.decks.open.take().filter(|o| o.deck.dir == v.deck.dir) {
        if let Err(e) = arrange::commit(&mut old) {
            app.ui.status = e;
        }
        v.current = old.current.min(v.count().saturating_sub(1));
        v.editor = old.editor;
        v.history = old.history;
    }
    let slides = v.count();
    app.decks.open = Some(Box::new(v));
    app.decks.shown = true;
    app.ui.home = None;
    app.status(crate::i18n::fmt(tl!("Opened deck {title}"), &[("title", &title(app))]));
    Ok(json!({"dir": dir.display().to_string(), "slides": slides}))
}

fn title(app: &SplinxApp) -> String {
    app.decks.open.as_ref().map(|d| d.deck.title.clone()).unwrap_or_default()
}

/// The PDF's bytes and page sizes, or why it can't be shown.
pub(crate) fn read_pdf(path: &Path) -> (Vec<u8>, Vec<(f64, f64)>, Option<String>) {
    match std::fs::read(path) {
        Ok(bytes) => match splinx_pdf::info(&bytes, None) {
            Ok(info) => (bytes, info.pages.iter().take(model::MAX_PAGES).map(|p| (p.width, p.height)).collect(), None),
            Err(e) => (vec![], vec![], Some(format!("{}: {e}", path.display()))),
        },
        Err(_) => {
            (vec![], vec![], Some(crate::i18n::fmt(tl!("No built PDF yet ({path}): Rebuild makes it."), &[("path", &path.display().to_string())])))
        }
    }
}

/// Per frame: the pictures that arrived.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(v) = app.decks.open.as_mut() else { return };
    if v.pages.is_none() && app.decks.shown {
        let anims = v.deck.anims.iter().map(|a| (a.prefix.clone(), a.width, a.height)).collect();
        v.pages = Some(Pages::new(ctx, Source { pdf: v.pdf.clone(), anims, generation: 0, order: v.order.clone() }));
    }
    if let Some(p) = v.pages.as_mut() {
        p.poll(ctx);
    }
    // Full screen on and off (asked for by commands, which have no context).
    if let Some(pr) = v.present.as_mut()
        && let Some(on) = pr.set.take()
    {
        if pr.was_fullscreen.is_none() {
            pr.was_fullscreen = Some(ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)));
        }
        if on && pr.was_fullscreen != Some(true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }
    edit::poll(app, ctx);
}

/// Present the deck full screen from the slide shown (F5), or stop.
pub fn present(app: &mut SplinxApp, on: bool) -> Result<Value, String> {
    let Some(v) = app.decks.open.as_mut() else { return Err(tl!("No deck is open: File › Open Deck…").to_string()) };
    if let Err(e) = arrange::commit(v) {
        app.ui.status = e;
    }
    let Some(v) = app.decks.open.as_mut() else { return Ok(json!({"presenting": false})) };
    match (on, v.present) {
        (true, None) => {
            v.present = Some(Presenting {
                screen_mode: app.ui.screen_mode,
                was_fullscreen: None,
                set: Some(true),
                blank: false,
                presenter: app.decks.presenter,
                started: crate::now_ms(),
            });
            app.ui.screen_mode = 3;
            app.decks.shown = true;
            app.ui.home = None;
        }
        (false, Some(p)) => {
            v.present = None;
            app.ui.screen_mode = p.screen_mode;
            if p.was_fullscreen != Some(true) {
                app.pending_fullscreen = Some(false);
            }
        }
        _ => {}
    }
    Ok(json!({"presenting": on}))
}

/// Show the presenter view (or the audience's) while presenting; the next presentation starts in it.
pub fn presenter_view(app: &mut SplinxApp, on: bool) {
    app.decks.presenter = on;
    if let Some(p) = app.decks.open.as_mut().and_then(|v| v.present.as_mut()) {
        p.presenter = on;
    }
}

pub fn presenting(app: &SplinxApp) -> bool {
    shown(app) && app.decks.open.as_ref().is_some_and(|v| v.present.is_some())
}

/// The deck view's keys (true: it took them). Text fields keep theirs.
pub fn handle_keys(app: &mut SplinxApp, ctx: &egui::Context) -> bool {
    let presenting = presenting(app);
    if !shown(app) || (!presenting && (ctx.memory(|m| m.focused().is_some()) || app.ui.dialog.is_some() || app.ui.palette_open)) {
        return false;
    }
    let keys: Vec<(Key, egui::Modifiers)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    let mut took = false;
    for (key, m) in keys {
        // ⌥↑ / ⌥↓: the slide's frame one up or down.
        if m.alt && !m.command && !m.ctrl && !presenting && matches!(key, Key::ArrowUp | Key::ArrowDown) {
            let by = if key == Key::ArrowUp { -1 } else { 1 };
            if let Err(e) = app.run("deck.moveSlide", json!({"by": by})) {
                app.status(e);
            }
            took = true;
            continue;
        }
        if m.command || m.ctrl || m.alt {
            continue;
        }
        if key_press(app, key) {
            took = true;
        }
    }
    if took || presenting {
        // No tool shortcut behind the deck (Space, arrows…).
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    }
    took || presenting
}

/// One key in the deck view; whether it was the deck's.
pub fn key_press(app: &mut SplinxApp, key: Key) -> bool {
    let Some(v) = app.decks.open.as_mut() else { return false };
    let presenting = v.present.is_some();
    match key {
        Key::F5 => {
            let _ = present(app, !presenting);
            return true;
        }
        Key::Escape if presenting => {
            let _ = present(app, false);
            return true;
        }
        Key::B | Key::Period if presenting => {
            if let Some(p) = v.present.as_mut() {
                p.blank = !p.blank;
            }
            return true;
        }
        // The presenter view and the audience's; the timer from zero.
        Key::S if presenting => {
            let on = v.present.is_some_and(|p| !p.presenter);
            presenter_view(app, on);
            return true;
        }
        Key::R if presenting => {
            if let Some(p) = v.present.as_mut() {
                p.started = crate::now_ms();
            }
            return true;
        }
        Key::E if !presenting => {
            if let Err(e) = edit::edit(app) {
                app.status(e);
            }
            return true;
        }
        Key::ArrowRight | Key::ArrowDown | Key::Space | Key::PageDown | Key::Enter | Key::N => v.next(),
        Key::ArrowLeft | Key::ArrowUp | Key::PageUp | Key::Backspace | Key::P => v.back(),
        Key::Home => v.go(0, false),
        Key::End => v.go(usize::MAX, false),
        _ => return false,
    }
    true
}

/// `deck.status`: the slides, the one shown and which are animations.
pub fn status(app: &SplinxApp) -> Value {
    let Some(v) = app.decks.open.as_ref() else { return json!({"open": false}) };
    let d = &v.deck;
    let anims: Vec<Value> = d
        .frames
        .iter()
        .filter_map(|f| {
            let a = d.anims.get(f.anim?)?;
            Some(json!({
                "slides": [f.first + 1, f.first + f.pages],
                "base": a.base,
                "frames": a.frames,
                "fps": a.fps,
                "keyframes": a.keyframes,
                "script": a.script.as_ref().map(|s| s.display().to_string()),
            }))
        })
        .collect();
    let frame = d.pages.get(v.current).and_then(|p| d.frames.get(p.frame));
    let notes = v.notes_draft.as_ref().filter(|n| d.pages.get(v.current).is_some_and(|p| p.frame == n.frame)).map(|n| n.text.trim());
    json!({
        "open": true,
        "shown": app.decks.shown,
        "dir": d.dir.display().to_string(),
        "title": d.title,
        "pdf": d.pdf.display().to_string(),
        "slides": v.count(),
        "current": v.current + 1,
        "frame": frame.map(|f| json!({"title": f.title, "file": f.file.as_ref().map(|p| p.display().to_string()), "line": f.line, "slides": [f.first + 1, f.first + f.pages]})),
        "notes": notes.or(frame.map(|f| f.notes.as_str())),
        "undo": v.history.undo.last().map(|c| c.label),
        "redo": v.history.redo.last().map(|c| c.label),
        "rebuildPending": v.rebuild_at.is_some() || !v.order.is_empty(),
        "playing": v.play.map(|p| json!({"frame": p.shown, "from": p.from, "to": p.to})),
        "animations": anims,
        "problem": v.problem,
        "presenting": v.present.is_some(),
        "presenter": v.present.map(|p| p.presenter),
        "elapsedMs": v.present.map(|p| p.elapsed(crate::now_ms()).round()),
        "editing": v.editor.as_ref().map(|e| json!({"path": e.path.display().to_string(), "dirty": e.dirty()})),
        "building": v.build.as_ref().map(|b| b.label()),
        "buildError": v.build_error.as_ref().map(|e| json!({"lines": e.lines, "line": e.line})),
        "changedPages": v.changed,
        "firstSlideMs": v.first_slide_ms.map(|ms| ms.round()),
    })
}

/// The `deck.*` commands (None: not one of them).
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if !id.starts_with("deck.") {
        return None;
    }
    let need = |app: &SplinxApp| if app.decks.open.is_some() { Ok(()) } else { Err(tl!("No deck is open: File › Open Deck…").to_string()) };
    Some(match id {
        "deck.open" => match p.get("path").and_then(Value::as_str) {
            Some(path) => {
                let path = expand(path);
                match deck_for(&path) {
                    Some(dir) => open(app, &dir).map(|_| status(app)),
                    None => Err(crate::i18n::fmt(
                        tl!("{path} is not a deck: give its folder (with deck.json), deck.json or build/<slug>.pdf"),
                        &[("path", &path)],
                    )),
                }
            }
            None => open_dialog(app),
        },
        "deck.close" => {
            let _ = present(app, false);
            if let Some(v) = app.decks.open.as_mut()
                && let Err(e) = arrange::commit(v)
            {
                app.ui.status = e;
            }
            app.decks.open = None;
            app.decks.shown = false;
            Ok(json!({"open": false}))
        }
        "deck.show" => need(app).map(|()| {
            app.decks.shown = p.get("on").and_then(Value::as_bool).unwrap_or(!app.decks.shown);
            if app.decks.shown {
                app.ui.home = None;
            }
            json!({"shown": app.decks.shown})
        }),
        "deck.goto" => need(app).and_then(|()| {
            let v = app.decks.open.as_mut().ok_or("no deck")?;
            let n = v.count();
            let i = p.get("slide").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok()).filter(|i| (1..=n).contains(i));
            let i = i.ok_or_else(|| format!("slide must be 1 to {n}"))?;
            v.go(i - 1, p.get("play").and_then(Value::as_bool).unwrap_or(false));
            app.decks.shown = true;
            Ok(status(app))
        }),
        "deck.next" | "deck.back" => need(app).map(|()| {
            if let Some(v) = app.decks.open.as_mut() {
                if id == "deck.next" { v.next() } else { v.back() }
            }
            status(app)
        }),
        "deck.status" => Ok(status(app)),
        "deck.sheet" => need(app).and_then(|()| sheet(app, p)),
        "deck.edit" => need(app).and_then(|()| {
            if let Some(i) = p.get("slide").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok())
                && let Some(v) = app.decks.open.as_mut()
            {
                if !(1..=v.count()).contains(&i) {
                    return Err(format!("slide must be 1 to {}", v.count()));
                }
                v.go(i - 1, false);
            }
            app.decks.shown = true;
            edit::edit(app)
        }),
        "deck.save" => need(app).and_then(|()| {
            let v = app.decks.open.as_mut().ok_or("no deck")?;
            edit::save(v)?;
            Ok(json!({"saved": v.editor.as_ref().map(|e| e.path.display().to_string())}))
        }),
        "deck.rebuild" => need(app).and_then(|()| {
            let force: Vec<String> = p
                .get("animations")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            edit::rebuild(app, &force)
        }),
        "deck.present" => need(app).and_then(|()| {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!presenting(app));
            if let Some(view) = p.get("presenter").and_then(Value::as_bool) {
                presenter_view(app, view);
            }
            if p.get("resetTimer").and_then(Value::as_bool).unwrap_or(false)
                && let Some(pr) = app.decks.open.as_mut().and_then(|v| v.present.as_mut())
            {
                pr.started = crate::now_ms();
            }
            present(app, on)?;
            Ok(json!({"presenting": on, "presenter": on && app.decks.presenter}))
        }),
        "deck.notes" => need(app).and_then(|()| notes(app, p)),
        "deck.setNotes" => need(app).and_then(|()| {
            let text = p.get("notes").and_then(Value::as_str).ok_or("notes must be text (\"\" removes them)")?;
            let v = app.decks.open.as_mut().ok_or("no deck")?;
            let i = slide_param(v, p)?;
            let f = arrange::frame_of(v, i).ok_or("no such slide")?;
            v.notes_draft = None;
            arrange::set_notes(v, f, text)
        }),
        "deck.moveSlide" => need(app).and_then(|()| {
            let v = app.decks.open.as_mut().ok_or("no deck")?;
            arrange::commit(v)?;
            let i = slide_param(v, p)?;
            let from = arrange::frame_of(v, i).ok_or("no such slide")?;
            let last = v.deck.frames.len().saturating_sub(1);
            let to = match (p.get("to").and_then(Value::as_u64), p.get("by").and_then(Value::as_i64)) {
                (Some(t), _) => {
                    let t =
                        usize::try_from(t).ok().filter(|t| (1..=v.count()).contains(t)).ok_or_else(|| format!("to must be 1 to {}", v.count()))?;
                    arrange::frame_of(v, t - 1).ok_or("no such slide")?
                }
                (None, Some(by)) => from.saturating_add_signed(by.clamp(-10_000, 10_000) as isize).min(last),
                (None, None) => return Err("give to (the slide whose place it takes) or by (frames up, negative, or down)".into()),
            };
            arrange::move_frame(v, from, to)
        }),
        "deck.undo" | "deck.redo" => need(app).and_then(|()| {
            let v = app.decks.open.as_mut().ok_or("no deck")?;
            arrange::commit(v)?;
            arrange::undo(v, id == "deck.redo")
        }),
        _ => Err(format!("unknown deck command {id}")),
    })
}

/// The slide a command names (`slide`, 1-based; default the one shown), 0-based.
fn slide_param(v: &DeckView, p: &Value) -> Result<usize, String> {
    let n = v.count();
    match p.get("slide").and_then(Value::as_u64) {
        Some(i) => usize::try_from(i).ok().filter(|i| (1..=n).contains(i)).map(|i| i - 1).ok_or_else(|| format!("slide must be 1 to {n}")),
        None if n > 0 => Ok(v.current.min(n - 1)),
        None => Err(tl!("The deck has no slides yet").to_string()),
    }
}

/// `deck.notes {slide?, all?}`: a slide's speaker notes, or every slide's.
fn notes(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    let v = app.decks.open.as_ref().ok_or("no deck")?;
    let draft = |i: usize| v.notes_draft.as_ref().filter(|d| d.frame == i).map(|d| d.text.trim().to_string());
    let one = |i: usize, f: &model::Frame| json!({"slide": f.first + 1, "slides": [f.first + 1, f.first + f.pages], "title": f.title, "notes": draft(i).unwrap_or_else(|| f.notes.clone())});
    if p.get("all").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(json!({"slides": v.deck.frames.iter().enumerate().map(|(i, f)| one(i, f)).collect::<Vec<_>>()}));
    }
    let i = slide_param(v, p)?;
    let f = arrange::frame_of(v, i).ok_or("no such slide")?;
    Ok(one(f, &v.deck.frames[f]))
}

/// ⌘Z / ⇧⌘Z (Edit › Undo, Redo) while the Deck view shows and no field has the keyboard: the
/// deck's own undo, when it has something to undo.
pub fn redirect(app: &SplinxApp, id: &str) -> Option<&'static str> {
    let v = app.decks.open.as_ref().filter(|_| shown(app) && !presenting(app))?;
    if v.typing {
        return None;
    }
    match id {
        "edit.undo" if !v.history.undo.is_empty() => Some("deck.undo"),
        "edit.redo" if !v.history.redo.is_empty() => Some("deck.redo"),
        _ => None,
    }
}

/// `deck.sheet {slides?: [first, last], cols?, width?}`: the slides small side by side in one PNG,
/// each under its number (▶ on animation slides) → `{pngBase64, width, height, slides}`.
fn sheet(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    use image::{Rgba, RgbaImage};
    const GAP: u32 = 6;
    const HEADER: u32 = 18;
    let v = app.decks.open.as_ref().ok_or("no deck")?;
    let n = v.count();
    if n == 0 {
        return Err(v.problem.clone().unwrap_or_else(|| tl!("The deck has no slides yet").to_string()));
    }
    let range: Vec<usize> =
        p.get("slides").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect()).unwrap_or_default();
    let first = range.first().copied().unwrap_or(1).clamp(1, n);
    let last = range.get(1).copied().unwrap_or(n).clamp(first, n).min(first + 47);
    let width = p.get("width").and_then(Value::as_u64).map_or(320, |w| w.clamp(80, 800) as u32);
    let count = last - first + 1;
    let cols = p.get("cols").and_then(Value::as_u64).map_or(count.min(4), |c| c.clamp(1, 12) as usize);
    let mut r = splinx_render::Renderer::new();
    let mut tiles = vec![];
    for i in first - 1..last {
        let doc = pages::import(&v.pdf, v.order.get(i).copied().unwrap_or(i))?;
        let img = pages::render(&mut r, &doc, width, [255, 255, 255])?;
        let [w, h] = img.size;
        let px: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
        tiles.push(RgbaImage::from_raw(w as u32, h as u32, px).ok_or("a slide's picture is the wrong size")?);
    }
    let th = tiles.iter().map(RgbaImage::height).max().unwrap_or(1);
    let rows = count.div_ceil(cols);
    let (sw, sh) = (GAP + cols as u32 * (width + GAP), GAP + rows as u32 * (th + HEADER + GAP));
    let mut img = RgbaImage::from_pixel(sw, sh, Rgba([40, 40, 46, 255]));
    let mut info = vec![];
    for (j, tile) in tiles.iter().enumerate() {
        let i = first - 1 + j;
        let (x, y) = (GAP + (j % cols) as u32 * (width + GAP), GAP + (j / cols) as u32 * (th + HEADER + GAP));
        let anim = v.deck.anim_of(i).and_then(|a| v.deck.anims.get(a)).map(|a| a.base.clone());
        let text = match &anim {
            Some(b) => format!("{} > {b}", i + 1),
            None => (i + 1).to_string(),
        };
        crate::script_review::label(&mut img, x + 2, y + 3, &text, 2, Rgba([235, 235, 240, 255]));
        image::imageops::overlay(&mut img, tile, i64::from(x), i64::from(y + HEADER));
        let frame = v.deck.pages.get(i).and_then(|pg| v.deck.frames.get(pg.frame));
        info.push(json!({"slide": i + 1, "title": frame.map(|f| f.title.clone()), "animation": anim}));
    }
    let mut png = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(json!({"pngBase64": splinx_format::base64_encode(&png), "width": sw, "height": sh, "slides": info, "of": n}))
}

fn expand(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => std::env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or_else(|_| path.to_string()),
        None => path.to_string(),
    }
}

/// File › Open Deck…: pick the deck's `deck.json` or its built PDF.
fn open_dialog(app: &mut SplinxApp) -> Result<Value, String> {
    let pick = crate::FilePick { filters: vec![("Decks", &["json", "pdf"])], ..Default::default() };
    let path = app.services.pick_open.as_mut().and_then(|f| f(&pick)).ok_or("cancelled")?;
    let dir =
        deck_for(&path).ok_or_else(|| crate::i18n::fmt(tl!("{path} is not a deck: pick its deck.json or build/<slug>.pdf"), &[("path", &path)]))?;
    open(app, &dir).map(|_| status(app))
}

pub use view::show;

#[cfg(test)]
mod tests;
