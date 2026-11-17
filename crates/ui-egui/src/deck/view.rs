//! The Deck view's drawing: a slim bar (title, slide n of N, ‹ ›), the thumbnail strip at the
//! left and the current slide large, an animation playing in place over it.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::pages::{Key, MAX_WIDTH, What};
use super::{DeckView, arrange};
use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// The bar's height and the strip's width (points).
pub const BAR: f32 = 34.0;
pub const STRIP: f32 = 148.0;
const THUMB: f32 = 120.0;
/// Thumbnails are made this many pixels wide (whatever the screen's scale).
const THUMB_PX: u32 = 256;
/// Animation frames made ahead of the one shown.
const AHEAD: usize = 24;

/// A width in pixels rounded up to a step, so resizing doesn't redraw every frame.
fn bucket(px: f32) -> u32 {
    let px = if px.is_finite() { px.clamp(64.0, MAX_WIDTH as f32) } else { 1024.0 };
    ((px / 128.0).ceil() as u32 * 128).min(MAX_WIDTH)
}

/// The slide's aspect (width / height), 16:9 when unknown.
fn aspect(v: &DeckView, page: usize) -> f32 {
    v.sizes.get(page).map(|(w, h)| (*w / h.max(1e-6)) as f32).filter(|a| a.is_finite() && *a > 0.05).unwrap_or(16.0 / 9.0)
}

/// Longest a slide is held waiting for the next animation's start frame (ms): past it the new
/// slide shows anyway (a frame that can't be made mustn't freeze the deck).
const HOLD_MAX: f64 = 2500.0;
/// Start frames of the next slide's animation made ahead while the current slide shows.
const NEXT_AHEAD: usize = 6;

/// Whether the animation starting on the current slide can be drawn as it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    Ready,
    Waiting,
    /// It never will be (no box found for it, or the pictures failed): show the slide.
    Never,
}

fn start(v: &DeckView, slide: Rect, ppp: f32) -> Start {
    let Some(play) = v.play else { return Start::Never };
    let Some(pages) = v.pages.as_ref() else { return Start::Waiting };
    if pages.error.is_some() || v.problem.is_some() {
        return Start::Never;
    }
    let ar = match pages.regions.get(&v.current) {
        None => return Start::Waiting,
        Some(None) => return Start::Never,
        Some(Some(_)) => anim_rect(v, v.current, slide),
    };
    let Some(ar) = ar else { return Start::Never };
    let page = pages.best(&What::Page(v.current), bucket(slide.width() * ppp)).is_some();
    let frame = pages.exact(&frame_what(v, v.current, play.anim, play.shown), bucket(ar.width() * ppp)).is_some();
    if page && frame { Start::Ready } else { Start::Waiting }
}

/// A slide held for the next animation: let go once its start can be drawn (the animation's
/// clock starts then), or when it never can or took too long.
fn settle(v: &mut DeckView, slide: Rect, ppp: f32) {
    let Some((_, since)) = v.held else { return };
    let now = crate::now_ms();
    let st = start(v, slide, ppp);
    if st == Start::Waiting && now - since < HOLD_MAX {
        // The animation hasn't started: its clock waits too.
        if let Some(p) = v.play.as_mut() {
            p.clock = 0.0;
            p.tick = now;
        }
        return;
    }
    v.held = None;
    if let Some(p) = v.play.as_mut() {
        p.clock = 0.0;
        p.tick = now;
    }
}

/// Advance the animation playing as far as its frames are made (it waits for a missing one).
fn tick(v: &mut DeckView, slide: Rect, ppp: f32, ctx: &egui::Context) {
    settle(v, slide, ppp);
    if v.held.is_some() {
        ctx.request_repaint();
        return;
    }
    let Some(play) = v.play else { return };
    let width = anim_rect(v, v.current, slide).map(|r| bucket(r.width() * ppp));
    let ready: Vec<bool> = (play.shown + 1..=(play.shown + AHEAD).min(play.to))
        .map(|k| match (v.pages.as_ref(), width) {
            (Some(pages), Some(w)) => pages.exact(&frame_what(v, v.current, play.anim, k), w).is_some(),
            _ => false,
        })
        .collect();
    let base = play.shown + 1;
    if v.advance(crate::now_ms(), |k| k.checked_sub(base).and_then(|i| ready.get(i).copied()).unwrap_or(false)) {
        ctx.request_repaint();
    }
}

/// Draw the Deck view in `full`.
pub fn show(app: &mut SplinxApp, ui: &mut Ui, full: Rect) {
    let t = Tokens::get(ui.ctx());
    let ppp = ui.ctx().pixels_per_point();
    if super::presenting(app) {
        present(app, ui, full);
        return;
    }
    ui.painter_at(full).rect_filled(full, 0.0, t.pasteboard);
    let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
    let strip = Rect::from_min_max(pos2(full.left(), bar.bottom()), pos2((full.left() + STRIP).min(full.right()), full.bottom()));
    let editing = app.decks.open.as_ref().is_some_and(|v| v.editor.is_some());
    let pane_w = if editing { ((full.width() - STRIP) * 0.46).clamp(300.0, 760.0).min((full.width() - STRIP - 200.0).max(0.0)) } else { 0.0 };
    let below = Rect::from_min_max(pos2(strip.right(), bar.bottom()), pos2(full.right() - pane_w, full.bottom()));
    let has_slides = app.decks.open.as_ref().is_some_and(|v| v.count() > 0);
    let notes_h =
        if app.decks.notes_hidden || !has_slides { 0.0 } else { (below.height() * 0.24).clamp(NOTES_MIN, NOTES_MAX).min(below.height() * 0.5) };
    let stage = Rect::from_min_max(below.min, pos2(below.right(), below.bottom() - notes_h));
    let notes = Rect::from_min_max(pos2(below.left(), stage.bottom()), below.max);
    let pane = Rect::from_min_max(pos2(below.right(), bar.bottom()), full.max);
    show_bar(app, ui, bar, &t);
    if let Some(v) = app.decks.open.as_mut() {
        v.typing = ui.ctx().memory(|m| m.focused().is_some());
        let r = slide_rect(v, stage);
        tick(v, r, ppp, ui.ctx());
        if let Some((from, to)) = thumbnails(v, ui, strip, &t) {
            let (slide, to) = (v.deck.frames[from].first + 1, v.deck.frames[to].first + 1);
            if let Err(e) = app.run("deck.moveSlide", serde_json::json!({"slide": slide, "to": to})) {
                app.status(e);
            }
        }
        let Some(v) = app.decks.open.as_mut() else { return };
        let resp = slide(v, ui, r, stage, &t, ppp, true);
        want(v, r, ppp);
        if resp.double_clicked() {
            if let Err(e) = super::edit::edit(app) {
                app.status(e);
            }
        } else if resp.clicked()
            && let Some(v) = app.decks.open.as_mut()
        {
            v.next();
        }
    }
    error_card(app, ui, stage, &t);
    if notes_h > 0.0 {
        notes_strip(app, ui, notes, &t);
    }
    if editing {
        editor_pane(app, ui, pane, &t);
    }
}

/// The notes strip's height range (points).
const NOTES_MIN: f32 = 96.0;
const NOTES_MAX: f32 = 220.0;

/// The notes strip under the slide: the current slide's speaker notes, typed in place. They are
/// written into the frame's source when the strip lets go of the keyboard or the slide changes.
fn notes_strip(app: &mut SplinxApp, ui: &mut Ui, r: Rect, t: &Tokens) {
    let Some(v) = app.decks.open.as_mut() else { return };
    let Some(fi) = v.deck.pages.get(v.current).map(|p| p.frame) else { return };
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, t.panel);
    p.line_segment([r.left_top() + vec2(0.0, 0.5), r.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, t.border));
    let f = &v.deck.frames[fi];
    let editable = f.is_frame && f.file.is_some() && f.end_line.is_some();
    let head = Rect::from_min_size(r.min + vec2(18.0, 8.0), vec2(r.width() - 36.0, 18.0));
    let label = p.layout_no_wrap(tl!("Notes").to_uppercase(), theme::semibold(10.5), t.text_dim);
    let lw = label.size().x;
    p.galley(pos2(head.left(), head.center().y - label.size().y / 2.0), label, t.text_dim);
    if !f.title.is_empty() && !f.title.contains('\\') {
        let g = p.layout_no_wrap(f.title.clone(), FontId::proportional(11.5), t.text_disabled);
        p.with_clip_rect(head).galley(pos2(head.left() + lw + 12.0, head.center().y - g.size().y / 2.0), g, t.text_disabled);
    }
    if v.notes_draft.as_ref().is_some_and(|d| d.frame != fi)
        && let Err(e) = arrange::commit(v)
    {
        app.status(e);
        return;
    }
    let Some(v) = app.decks.open.as_mut() else { return };
    let f = &v.deck.frames[fi];
    let draft = v.notes_draft.get_or_insert_with(|| arrange::NotesDraft { frame: fi, text: f.notes.clone() });
    let body = Rect::from_min_max(pos2(r.left() + 16.0, head.bottom() + 2.0), r.max - vec2(16.0, 6.0));
    let hint = if editable {
        tl!("Speaker notes for this slide: they show in the presenter view")
    } else {
        tl!("Notes go on slides made with \\begin{frame}")
    };
    let resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(body).id_salt("deck-notes"), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt("deck-notes-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_enabled(
                    editable,
                    egui::TextEdit::multiline(&mut draft.text)
                        .id_salt("deck-notes-text")
                        .frame(egui::Frame::NONE)
                        .font(theme::serif(14.5))
                        .text_color(t.text)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .lock_focus(false),
                )
            })
        })
        .inner
        .inner;
    if resp.lost_focus()
        && let Err(e) = arrange::commit(v)
    {
        app.status(e);
    }
}

/// Presenting: the slide alone on black, filling the window; a click goes on, a right click back.
/// In the presenter view: the slide, the next one, the notes and the time.
fn present(app: &mut SplinxApp, ui: &mut Ui, full: Rect) {
    if app.decks.open.as_ref().and_then(|v| v.present).is_some_and(|p| p.presenter) {
        presenter(app, ui, full);
        return;
    }
    let ppp = ui.ctx().pixels_per_point();
    ui.painter_at(full).rect_filled(full, 0.0, Color32::BLACK);
    let Some(v) = app.decks.open.as_mut() else { return };
    let r = fit(v, full);
    tick(v, r, ppp, ui.ctx());
    let t = Tokens::get(ui.ctx());
    let resp = slide(v, ui, r, full, &t, ppp, false);
    want(v, r, ppp);
    if v.present.is_some_and(|p| p.blank) {
        ui.painter_at(full).rect_filled(full, 0.0, Color32::BLACK);
    }
    if resp.clicked() {
        v.next();
    } else if resp.secondary_clicked() {
        v.back();
    }
}

/// The presenter view's colours: dark whatever the app's theme (a lit screen in a dark room),
/// warm like the rest of the app.
struct Stage {
    bg: Color32,
    panel: Color32,
    line: Color32,
    text: Color32,
    dim: Color32,
}

const STAGE: Stage = Stage {
    bg: Color32::from_rgb(22, 20, 18),
    panel: Color32::from_rgb(33, 30, 27),
    line: Color32::from_rgb(58, 53, 47),
    text: Color32::from_rgb(238, 232, 222),
    dim: Color32::from_rgb(160, 151, 139),
};

/// `ms` as m:ss (h:mm:ss past an hour).
pub fn clock(ms: f64) -> String {
    let s = (ms / 1000.0).floor().max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The presenter view is one window's layout, switched with S, rather than a second window for the
/// audience: egui can open more windows, but it can't put one on a given screen (and on Wayland no
/// app can), each window would draw the deck again every frame, and keys would only reach the window
/// in front. A layout works the same on macOS, Windows and Linux; the speaker extends the displays
/// and keeps it on their own screen.
///
/// The presenter view: a bar with the slide counter, the time presented (reset) and the way to the
/// audience's view; the current slide large at the left, the next one and the notes at the right.
/// Keys as when presenting, plus S (the audience's view) and R (the timer from zero).
fn presenter(app: &mut SplinxApp, ui: &mut Ui, full: Rect) {
    let ppp = ui.ctx().pixels_per_point();
    let t = Tokens::get(ui.ctx());
    let s = &STAGE;
    ui.painter_at(full).rect_filled(full, 0.0, s.bg);
    let Some(v) = app.decks.open.as_mut() else { return };
    let Some(pr) = v.present else { return };
    let now = crate::now_ms();
    let pad = (full.width() * 0.022).clamp(14.0, 36.0);
    let bar = Rect::from_min_size(full.min, vec2(full.width(), 52.0));
    let body = Rect::from_min_max(pos2(full.left() + pad, bar.bottom() + pad * 0.6), full.max - vec2(pad, pad));
    let side_w = (body.width() * 0.34).clamp(220.0, 560.0);
    let left = Rect::from_min_max(body.min, pos2(body.right() - side_w - pad, body.bottom()));
    let side = Rect::from_min_max(pos2(left.right() + pad, body.top()), body.max);
    let p = ui.painter_at(full);
    p.rect_filled(bar, 0.0, s.panel);
    p.line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, s.line));
    // The counter at the left, the time in the middle.
    let n = v.count();
    let mut counter = crate::i18n::fmt(tl!("Slide {n} of {total}"), &[("n", &(v.current + 1).min(n).to_string()), ("total", &n.to_string())]);
    if let Some(f) = v.deck.pages.get(v.current).and_then(|pg| v.deck.frames.get(pg.frame)).filter(|f| f.pages > 1) {
        counter.push_str(&format!("  ·  {}/{}", v.current - f.first + 1, f.pages));
    }
    p.text(pos2(bar.left() + pad, bar.center().y), Align2::LEFT_CENTER, counter, theme::semibold(15.0), s.text);
    let time = clock(pr.elapsed(now));
    let tg = p.layout_no_wrap(time, theme::mono(22.0), s.text);
    let tw = tg.size().x;
    p.galley(pos2(bar.center().x - tw / 2.0, bar.center().y - tg.size().y / 2.0), tg, s.text);
    // The next whole second: the clock repaints only then.
    let wait = 1000.0 - pr.elapsed(now) % 1000.0;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(wait.clamp(1.0, 1000.0) as u64 + 1));
    let dark = |r: Rect, icon: &str, tip: &str, ui: &mut Ui| {
        let resp = ui.interact(r, ui.id().with(("deck-presenter", icon)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, t.cr(), s.line);
        }
        crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), vec2(16.0, 16.0)), s.text);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        resp.on_hover_text(tip).clicked()
    };
    let reset = dark(
        Rect::from_center_size(pos2(bar.center().x + tw / 2.0 + 22.0, bar.center().y), vec2(28.0, 28.0)),
        "rotate-ccw",
        tl!("Reset the timer (R)"),
        ui,
    );
    let stop = dark(Rect::from_center_size(pos2(bar.right() - pad - 14.0, bar.center().y), vec2(28.0, 28.0)), "x", tl!("Stop presenting (Esc)"), ui);
    let audience =
        dark(Rect::from_center_size(pos2(bar.right() - pad - 50.0, bar.center().y), vec2(28.0, 28.0)), "monitor", tl!("Audience view (S)"), ui);
    let Some(v) = app.decks.open.as_mut() else { return };
    // The slide shown, as the audience sees it (its animation playing).
    let label = |p: &egui::Painter, at: Pos2, text: &str| {
        p.text(at, Align2::LEFT_BOTTOM, text.to_uppercase(), theme::semibold(11.0), s.dim);
    };
    let room = Rect::from_min_max(left.min + vec2(0.0, 22.0), left.max);
    let r = fit(v, room);
    let r = r.translate(vec2(0.0, room.top() - r.top()));
    label(&ui.painter_at(full), pos2(r.left(), r.top() - 6.0), tl!("Current"));
    tick(v, r, ppp, ui.ctx());
    let resp = slide(v, ui, r, full, &t, ppp, false);
    want(v, r, ppp);
    if pr.blank {
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, Color32::BLACK);
        p.text(r.center(), Align2::CENTER_CENTER, tl!("The screen is blank (B)"), theme::semibold(14.0), s.dim);
    }
    // The next slide: what the next press shows (the same page while an animation plays to its end).
    let next = if v.play.is_some() { None } else { Some(v.current + 1).filter(|&i| i < v.count()) };
    let ar = aspect(v, next.unwrap_or(v.current));
    let nw = side.width();
    let nr = Rect::from_min_size(side.min + vec2(0.0, 22.0), vec2(nw, nw / ar));
    let p = ui.painter_at(full);
    label(&p, pos2(nr.left(), nr.top() - 6.0), tl!("Next"));
    match next {
        Some(i) => {
            match v.pages.as_ref().and_then(|pg| pg.best(&What::Page(i), bucket(nr.width() * ppp))) {
                Some(tex) => {
                    p.image(tex.id(), nr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    p.rect_filled(nr, 2.0, s.panel);
                }
            }
            p.rect_stroke(nr, 2.0, Stroke::new(1.0, s.line), StrokeKind::Outside);
        }
        None => {
            p.rect_filled(nr, 2.0, s.panel);
            let msg = if v.play.is_some() { tl!("The animation plays on") } else { tl!("End of the deck") };
            p.text(nr.center(), Align2::CENTER_CENTER, msg, theme::semibold(13.0), s.dim);
        }
    }
    let next_click = ui.interact(nr, ui.id().with("deck-presenter-next"), Sense::click()).clicked();
    // The notes, large enough to read at a glance.
    let notes_top = nr.bottom() + 34.0;
    let nb = Rect::from_min_max(pos2(side.left(), notes_top), side.max);
    label(&p, pos2(nb.left(), nb.top() - 6.0), tl!("Notes"));
    p.line_segment([pos2(nb.left(), nb.top() - 1.0), pos2(nb.right(), nb.top() - 1.0)], Stroke::new(1.0, s.line));
    let fi = v.deck.pages.get(v.current).map(|pg| pg.frame);
    let draft = v.notes_draft.as_ref().filter(|d| Some(d.frame) == fi).map(|d| d.text.as_str());
    let notes = draft.or(fi.and_then(|f| v.deck.frames.get(f)).map(|f| f.notes.as_str())).unwrap_or_default();
    if nb.height() > 24.0 {
        let size = (side.width() / 22.0).clamp(15.0, 24.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(nb.shrink2(vec2(0.0, 8.0))).id_salt("deck-presenter-notes"), |ui| {
            ui.set_clip_rect(nb.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt(("deck-presenter-notes", fi)).auto_shrink([false, false]).show(ui, |ui| {
                if notes.is_empty() {
                    ui.label(egui::RichText::new(tl!("No notes for this slide")).font(theme::serif(size)).color(s.dim).italics());
                } else {
                    ui.label(egui::RichText::new(notes).font(theme::serif(size)).color(s.text));
                }
            });
        });
    }
    if resp.clicked() || next_click {
        v.next();
    } else if resp.secondary_clicked() {
        v.back();
    }
    if reset && let Some(p) = v.present.as_mut() {
        p.started = crate::now_ms();
    }
    if audience {
        super::presenter_view(app, false);
    } else if stop {
        let _ = super::present(app, false);
    }
}

/// A round button with an icon in the bar; whether it was clicked.
fn bar_button(ui: &mut Ui, r: Rect, icon: &str, tip: &str, enabled: bool, on: bool, t: &Tokens) -> bool {
    // the tip too: three bar buttons share the "x" icon (close the deck, dismiss, close the editor)
    let resp = ui.interact(r, ui.id().with(("deck-bar", icon, tip)), if enabled { Sense::click() } else { Sense::hover() });
    if on {
        ui.painter().rect_filled(r, t.cr(), t.tool_active);
    } else if resp.hovered() && enabled {
        ui.painter().rect_filled(r, t.cr(), t.hover);
    }
    crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), vec2(15.0, 15.0)), if enabled { t.icon } else { t.text_disabled });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tip));
    resp.on_hover_text(tip).clicked()
}

/// The bar over the view: the deck's title, the slide shown, the build under way; at the right
/// Edit, Rebuild, Present, ‹ › and close.
fn show_bar(app: &mut SplinxApp, ui: &mut Ui, bar: Rect, t: &Tokens) {
    let p = ui.painter_at(bar);
    p.rect_filled(bar, 0.0, t.panel);
    p.line_segment([bar.left_bottom() + vec2(0.0, -0.5), bar.right_bottom() + vec2(0.0, -0.5)], Stroke::new(1.0, t.border));
    let Some(v) = app.decks.open.as_ref() else { return };
    // A long title (or file name) ends in "…" after a whole word, its extension kept.
    let shown = crate::widgets::elide_name(ui, &v.deck.title, &theme::semibold(13.0), bar.width() * 0.4);
    let title = p.layout_no_wrap(shown, theme::semibold(13.0), t.text_strong);
    let tw = title.size().x.min(bar.width() * 0.4);
    p.with_clip_rect(Rect::from_min_size(bar.min, vec2(tw + 14.0, bar.height()))).galley(
        pos2(bar.left() + 14.0, bar.center().y - title.size().y / 2.0),
        title,
        t.text_strong,
    );
    let n = v.count();
    let mut where_ = if n == 0 {
        tl!("No slides").to_string()
    } else {
        crate::i18n::fmt(tl!("Slide {n} of {total}"), &[("n", &(v.current + 1).to_string()), ("total", &n.to_string())])
    };
    if let Some(f) = v.deck.pages.get(v.current).and_then(|pg| v.deck.frames.get(pg.frame)).filter(|f| f.pages > 1 && f.pages < n) {
        where_.push_str(&format!("  ·  {}/{}", v.current - f.first + 1, f.pages));
    }
    let x = bar.left() + 30.0 + tw;
    let g = p.layout_no_wrap(where_, FontId::proportional(12.0), t.text_dim);
    let gw = g.size().x;
    p.galley(pos2(x, bar.center().y - g.size().y / 2.0), g, t.text_dim);
    // The build under way.
    if let Some(b) = v.build.as_ref() {
        let secs = b.running.as_ref().map_or(0.0, |r| (crate::now_ms() - r.2) / 1000.0);
        let dots = ".".repeat(1 + (secs * 2.0) as usize % 3);
        let label = format!("{}{dots} {:.0} s", b.label().trim_end_matches('…'), secs);
        p.text(pos2(x + gw + 18.0, bar.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), t.accent);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    }
    let (first, last, playing) = (v.current == 0, v.current + 1 >= n, v.play.is_some());
    let target = v.deck.edit_target(v.current);
    let edit_tip = match &target {
        Some(super::EditTarget::Script(_)) => tl!("Edit the animation's script (E)"),
        _ => tl!("Edit this slide's source (E, or double-click)"),
    };
    let building = v.build.is_some();
    let editing = v.editor.is_some();
    let mut x = bar.right() - 8.0;
    let mut slot = || {
        let r = Rect::from_center_size(pos2(x - 13.0, bar.center().y), vec2(26.0, 24.0));
        x -= 30.0;
        r
    };
    let close = bar_button(ui, slot(), "x", tl!("Close the deck"), true, false, t);
    let sep = slot();
    ui.painter().line_segment([sep.center_top() + vec2(8.0, 4.0), sep.center_bottom() + vec2(8.0, -4.0)], Stroke::new(1.0, t.divider));
    let next = bar_button(ui, slot(), "chevron-right", tl!("Next (→, Space)"), !last || playing, false, t);
    let back = bar_button(ui, slot(), "chevron-left", tl!("Back (←)"), !first, false, t);
    let present = bar_button(ui, slot(), "monitor", tl!("Present (F5)"), n > 0, false, t);
    let presenter = bar_button(ui, slot(), "picture-in-picture-2", tl!("Present with the presenter view: notes, next slide, timer"), n > 0, false, t);
    let notes = bar_button(ui, slot(), "file-text", tl!("Show or hide the speaker notes"), n > 0, !app.decks.notes_hidden && n > 0, t);
    let rebuild = bar_button(ui, slot(), "rotate-cw", tl!("Rebuild the PDF"), !building, building, t);
    let edit = bar_button(ui, slot(), "pencil", edit_tip, target.is_some(), editing, t);
    if close {
        let _ = app.run("deck.close", serde_json::json!({}));
        return;
    }
    if notes {
        app.decks.notes_hidden = !app.decks.notes_hidden;
        if let Some(v) = app.decks.open.as_mut()
            && let Err(e) = arrange::commit(v)
        {
            app.status(e);
        }
    }
    let r = if edit {
        super::edit::edit(app).map(|_| ())
    } else if rebuild {
        super::edit::rebuild(app, &[]).map(|_| ())
    } else if present || presenter {
        super::presenter_view(app, presenter);
        super::present(app, true).map(|_| ())
    } else {
        if let Some(v) = app.decks.open.as_mut() {
            if next {
                v.next();
            } else if back {
                v.back();
            }
        }
        Ok(())
    };
    if let Err(e) = r {
        app.status(e);
    }
}

/// A failed build's excerpt over the stage's foot: what went wrong, the line, dismissable.
fn error_card(app: &mut SplinxApp, ui: &mut Ui, stage: Rect, t: &Tokens) {
    let Some(v) = app.decks.open.as_ref() else { return };
    let Some(err) = v.build_error.clone() else { return };
    let width = (stage.width() - 56.0).clamp(120.0, 720.0);
    let mut head = match &err.step {
        super::build::Step::Pdf => tl!("The deck didn't build").to_string(),
        super::build::Step::Frames(base, _) => crate::i18n::fmt(tl!("{base} didn't render"), &[("base", base)]),
    };
    if let Some(l) = err.line {
        head.push_str(&format!(" · {} {l}", tl!("line")));
    }
    let body = err.lines.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
    let p = ui.painter_at(stage);
    let hg = p.layout(head, theme::semibold(12.0), t.text_strong, width - 70.0);
    let bg = p.layout(body, theme::mono(11.0), t.text, width - 24.0);
    let h = hg.size().y + bg.size().y + 22.0;
    let r = Rect::from_min_size(pos2(stage.center().x - width / 2.0, stage.bottom() - h - 14.0), vec2(width, h));
    p.rect_filled(r, t.cr(), t.panel);
    p.rect_stroke(r, t.cr(), Stroke::new(1.0, t.error), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0.0, t.error);
    p.galley(r.min + vec2(12.0, 8.0), hg.clone(), t.text_strong);
    p.galley(r.min + vec2(12.0, 14.0 + hg.size().y), bg, t.text);
    let x = Rect::from_center_size(pos2(r.right() - 14.0, r.top() + 15.0), vec2(16.0, 16.0));
    let dismiss = bar_button(ui, x, "x", tl!("Dismiss"), true, false, t);
    let show = err.line.is_some() && err.step == super::build::Step::Pdf && {
        let lr = Rect::from_center_size(pos2(r.right() - 44.0, r.top() + 15.0), vec2(22.0, 18.0));
        bar_button(ui, lr, "text-cursor-input", tl!("Show the line"), true, false, t)
    };
    if let Some(v) = app.decks.open.as_mut() {
        if dismiss {
            v.build_error = None;
        } else if show && let Some(line) = err.line {
            let path = v.deck.tex_path();
            if let Err(e) = super::edit::open_tex(v, &path, line) {
                app.status(e);
            }
        }
    }
}

/// The editor pane: the frame's `.tex` (LaTeX colours), Save (⌘S) rebuilds, × closes.
fn editor_pane(app: &mut SplinxApp, ui: &mut Ui, pane: Rect, t: &Tokens) {
    let Some(v) = app.decks.open.as_mut() else { return };
    let error_line = v.build_error.as_ref().and_then(|e| e.line);
    let Some(e) = v.editor.as_mut() else { return };
    let head = Rect::from_min_size(pane.min, vec2(pane.width(), 30.0));
    let body = Rect::from_min_max(pos2(pane.left(), head.bottom()), pane.max);
    let p = ui.painter_at(pane);
    p.rect_filled(head, 0.0, t.panel);
    p.line_segment([pane.left_top(), pane.left_bottom()], Stroke::new(1.0, t.border));
    p.line_segment([head.left_bottom() + vec2(0.0, -0.5), head.right_bottom() + vec2(0.0, -0.5)], Stroke::new(1.0, t.border));
    let name = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let g = p.layout_no_wrap(name, theme::semibold(12.5), t.text_strong);
    let gw = g.size().x;
    p.galley(pos2(head.left() + 12.0, head.center().y - g.size().y / 2.0), g, t.text_strong);
    if e.dirty() {
        p.circle_filled(pos2(head.left() + 20.0 + gw, head.center().y), 3.0, t.text_dim);
    }
    let close_r = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), vec2(24.0, 22.0));
    let save_r = Rect::from_center_size(pos2(head.right() - 46.0, head.center().y), vec2(24.0, 22.0));
    let dirty = e.dirty();
    let close = bar_button(ui, close_r, "x", tl!("Close the editor"), true, false, t);
    let save_click = bar_button(ui, save_r, "save", tl!("Save and rebuild (⌘S)"), dirty, false, t);
    let markers: Vec<crate::code_editor::Marker> = error_line.map(|line| crate::code_editor::Marker { line, error: true }).into_iter().collect();
    let goto = e.goto.take().map(|l| (l, true));
    let reveal = e.reveal.take();
    let mut text = std::mem::take(&mut e.text);
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(body).id_salt("deck-tex"), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            let decor = crate::code_editor::Decor { reveal, latex: true, ..Default::default() };
            crate::code_editor::show(ui, "deck-tex", &mut text, &markers, goto, &decor)
        })
        .inner;
    e.text = text;
    if close {
        if e.dirty() {
            // Unsaved changes: the first × only warns, a second one drops them.
            e.saved = e.text.clone();
            app.status(tl!("The source has unsaved changes: Save, or close again to drop them"));
        } else {
            v.editor = None;
        }
        return;
    }
    if r.save || save_click {
        match super::edit::save(v) {
            Ok(()) => app.status(tl!("Saved: rebuilding…")),
            Err(err) => app.status(err),
        }
    }
}

/// The thumbnail strip: every slide small, the current one outlined, animations and notes
/// marked. Dragging a slide moves its frame: a line shows where it goes. Returns a move asked for
/// (frames, 0-based: from, to).
fn thumbnails(v: &mut DeckView, ui: &mut Ui, strip: Rect, t: &Tokens) -> Option<(usize, usize)> {
    ui.painter().rect_filled(strip, 0.0, t.panel_darker);
    ui.painter().line_segment([strip.right_top() + vec2(-0.5, 0.0), strip.right_bottom() + vec2(-0.5, 0.0)], Stroke::new(1.0, t.border));
    let n = v.count();
    let ar = aspect(v, 0);
    let th = THUMB / ar;
    let step = th + 22.0;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(strip.shrink2(vec2(0.0, 2.0))));
    let mut area = egui::ScrollArea::vertical().id_salt("deck-thumbs").auto_shrink([false, false]);
    if std::mem::take(&mut v.reveal) {
        // Keep the current slide in view (centred when it was out of it).
        area = area.vertical_scroll_offset((v.current as f32 * step - strip.height() / 2.0 + step / 2.0).max(0.0));
    }
    let mut go = None;
    let (pointer, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    let mut moved = None;
    area.show_viewport(&mut child, |ui, viewport| {
        ui.set_min_height(n as f32 * step + 12.0);
        let top = ui.min_rect().top();
        let first = ((viewport.top() - 12.0) / step).floor().max(0.0) as usize;
        let last = (((viewport.bottom()) / step).ceil().max(0.0) as usize).min(n);
        // Between two frames: the middle of the gap above a frame's first slide (or below the last).
        let gap = |page: usize| top + 10.0 + page as f32 * step - (step - th) / 2.0;
        if let Some((from, _)) = v.drag {
            let frames = &v.deck.frames;
            let to = pointer.filter(|_| frames.len() > 1).map(|pos| {
                let at = |b: usize| gap(frames.get(b).map_or(n, |f| f.first));
                let b = (0..=frames.len()).min_by(|&a, &b| (at(a) - pos.y).abs().total_cmp(&(at(b) - pos.y).abs())).unwrap_or(from);
                if b > from { b - 1 } else { b }
            });
            let to = to.filter(|&to| to != from);
            v.drag = Some((from, to));
            if let Some(pos) = pointer {
                // Near the strip's ends, it scrolls.
                let edge = 28.0;
                let dy = if pos.y < strip.top() + edge {
                    10.0
                } else if pos.y > strip.bottom() - edge {
                    -10.0
                } else {
                    0.0
                };
                if dy != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, dy));
                    ui.ctx().request_repaint();
                }
            }
            if !down {
                v.drag = None;
                moved = to.map(|to| (from, to));
            }
        }
        for i in first..last {
            let y = top + 10.0 + i as f32 * step;
            let r = Rect::from_min_size(pos2(strip.left() + (STRIP - THUMB) / 2.0 + 4.0, y), vec2(THUMB, th));
            let resp = ui.interact(r.expand(3.0), ui.id().with(("deck-thumb", i)), Sense::click_and_drag());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, crate::i18n::fmt(tl!("Slide {n}"), &[("n", &(i + 1).to_string())]))
            });
            if resp.drag_started()
                && let Some(pg) = v.deck.pages.get(i)
            {
                v.drag = Some((pg.frame, None));
            }
            let p = ui.painter();
            let current = i == v.current;
            match v.pages.as_ref().and_then(|pg| pg.best(&What::Page(i), THUMB_PX)) {
                Some(tex) => {
                    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    p.rect_filled(r, 2.0, t.panel);
                }
            }
            let ring = if current {
                Stroke::new(2.0, t.accent)
            } else if resp.hovered() {
                Stroke::new(1.0, t.text_dim)
            } else {
                Stroke::new(1.0, t.border)
            };
            p.rect_stroke(r.expand(if current { 2.0 } else { 0.5 }), 2.0, ring, StrokeKind::Middle);
            // The number at the left, an animation's mark under it.
            let num_color = if current { t.text_strong } else { t.text_dim };
            p.text(pos2(r.left() - 8.0, r.top() + 1.0), Align2::RIGHT_TOP, (i + 1).to_string(), FontId::proportional(10.5), num_color);
            if v.deck.segment(i).is_some() {
                let c = pos2(r.left() - 13.0, r.top() + 22.0);
                let tri = vec![c + vec2(-3.0, -4.0), c + vec2(4.5, 0.0), c + vec2(-3.0, 4.0)];
                p.add(egui::Shape::convex_polygon(tri, if current { t.accent } else { t.text_dim }, Stroke::NONE));
            }
            let pg = v.deck.pages.get(i);
            if pg.filter(|pg| pg.overlay == 0).and_then(|pg| v.deck.frames.get(pg.frame)).is_some_and(|f| !f.notes.is_empty()) {
                let c = pos2(r.left() - 13.0, r.bottom() - 7.0);
                crate::icons::paint(ui, "file-text", Rect::from_center_size(c, vec2(10.0, 10.0)), t.text_dim);
            }
            // The frame being dragged stays in place, faded.
            if v.drag.is_some_and(|(from, to)| to.is_some() && pg.is_some_and(|pg| pg.frame == from)) {
                ui.painter().rect_filled(r.expand(3.0), 2.0, t.panel_darker.gamma_multiply(0.7));
            }
            if resp.clicked() {
                go = Some(i);
            }
        }
        // Where it goes: a line in the gap, a dot at its start.
        if let Some((from, Some(to))) = v.drag {
            let frames = &v.deck.frames;
            let b = if to > from { to + 1 } else { to };
            let y = gap(frames.get(b).map_or(n, |f| f.first));
            let (x0, x1) = (strip.left() + (STRIP - THUMB) / 2.0 - 2.0, strip.left() + (STRIP + THUMB) / 2.0 + 10.0);
            let p = ui.painter();
            p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.5, t.accent));
            p.circle(pos2(x0, y), 3.5, t.panel_darker, Stroke::new(2.0, t.accent));
        }
    });
    // The slide dragged, under the pointer.
    if let (Some((from, Some(_))), Some(pos)) = (v.drag, pointer)
        && let Some(f) = v.deck.frames.get(from)
    {
        // (beside the pointer, below it: the line where it goes stays in sight)
        let r = Rect::from_min_size(pos + vec2(14.0, 12.0), vec2(THUMB * 0.62, th * 0.62));
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.id().with("deck-drag")));
        p.rect_filled(r.translate(vec2(0.0, 3.0)).expand(1.0), 3.0, Color32::from_black_alpha(60));
        match v.pages.as_ref().and_then(|pg| pg.best(&What::Page(f.first), THUMB_PX)) {
            Some(tex) => {
                p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(0.92));
            }
            None => {
                p.rect_filled(r, 2.0, t.panel);
            }
        }
        p.rect_stroke(r, 2.0, Stroke::new(1.5, t.accent), StrokeKind::Outside);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if let Some(i) = go {
        v.go(i, false);
        v.reveal = false;
    }
    moved
}

/// The picture of an animation frame on the current slide's colour.
fn frame_what(v: &DeckView, page: usize, anim: usize, k: usize) -> What {
    let bg = v.pages.as_ref().and_then(|p| p.regions.get(&page).copied().flatten()).map_or([255, 255, 255], |(_, bg)| bg);
    What::Frame { anim, k, bg }
}

/// The page's largest rectangle of its aspect in `room`.
fn fit(v: &DeckView, room: Rect) -> Rect {
    let ar = aspect(v, v.current);
    let (w, h) = if room.width() / room.height().max(1.0) > ar { (room.height() * ar, room.height()) } else { (room.width(), room.width() / ar) };
    Rect::from_center_size(room.center(), vec2(w.max(1.0), h.max(1.0)))
}

/// Where the slide shows in `stage` (the view's margins).
fn slide_rect(v: &DeckView, stage: Rect) -> Rect {
    fit(v, stage.shrink2(vec2(28.0, 22.0)))
}

/// The animation's box on page `page` drawn in `slide` (screen points), once known.
fn anim_rect(v: &DeckView, page: usize, slide: Rect) -> Option<Rect> {
    let (r, _) = v.pages.as_ref()?.regions.get(&page).copied().flatten()?;
    let (w, _) = v.sizes.get(page)?;
    let s = slide.width() / (*w as f32).max(1e-3);
    Some(Rect::from_min_max(slide.min + vec2(r.x0 as f32 * s, r.y0 as f32 * s), slide.min + vec2(r.x1 as f32 * s, r.y1 as f32 * s)))
}

/// The current slide in `r` (a shadow under it in the view); its response (clicks go on).
fn slide(v: &mut DeckView, ui: &mut Ui, r: Rect, clip: Rect, t: &Tokens, ppp: f32, shadow: bool) -> egui::Response {
    let p = ui.painter_at(clip);
    if shadow {
        p.rect_filled(r.translate(vec2(0.0, 2.0)).expand(1.0), 2.0, Color32::from_black_alpha(40));
    }
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let width = bucket(r.width() * ppp);
    // Held for an animation's start: the slide before, as it was (the new page shows its end).
    let page = v.held.map_or(v.current, |h| h.0);
    let mut painted = (page, None);
    match v.pages.as_ref().and_then(|pg| pg.best(&What::Page(page), width)) {
        Some(tex) => {
            p.image(tex.id(), r, uv, Color32::WHITE);
            if v.first_slide_ms.is_none() && v.pages.as_ref().is_some_and(|pg| pg.exact(&What::Page(v.current), width).is_some()) {
                v.first_slide_ms = Some(crate::now_ms() - v.opened_at);
            }
        }
        None => {
            p.rect_filled(r, 2.0, Color32::WHITE);
        }
    }
    // The animation playing, over its place on the slide.
    if let (Some(play), Some(ar), None) = (v.play, anim_rect(v, v.current, r), v.held) {
        let w = bucket(ar.width() * ppp);
        if let Some(tex) = v.pages.as_ref().and_then(|pg| pg.exact(&frame_what(v, v.current, play.anim, play.shown), w)) {
            p.image(tex.id(), ar, uv, Color32::WHITE);
            painted.1 = Some(play.shown);
        }
    }
    v.painted = Some(painted);
    if let Some(msg) = v.problem.as_ref().or(v.pages.as_ref().and_then(|pg| pg.error.as_ref())) {
        let g = p.layout(msg.clone(), FontId::proportional(12.0), t.text, (r.width() - 40.0).max(80.0));
        let br = Rect::from_min_size(pos2(r.left() + 12.0, r.top() + 12.0), g.size() + vec2(16.0, 10.0));
        p.rect_filled(br, t.cr(), t.panel.gamma_multiply(0.94));
        p.rect_stroke(br, t.cr(), Stroke::new(1.0, t.warning), StrokeKind::Inside);
        p.galley(br.min + vec2(8.0, 5.0), g, t.text);
    }
    ui.interact(r, ui.id().with("deck-slide"), Sense::click())
}

/// Ask for what the view shows now, then what it will show next, then the thumbnails.
fn want(v: &mut DeckView, r: Rect, ppp: f32) {
    let n = v.count();
    if n == 0 {
        return;
    }
    let width = bucket(r.width() * ppp);
    let page = |i: usize| Key { what: What::Page(i), width };
    let thumb = |i: usize| Key { what: What::Page(i), width: THUMB_PX };
    let mut keys = vec![page(v.current)];
    // The animation on this slide: where it sits, then the frames ahead of the one shown.
    if let Some(a) = v.deck.anim_of(v.current) {
        keys.push(Key { what: What::Region { page: v.current, anim: a }, width: 0 });
    }
    if let (Some(p), Some(ar)) = (v.play, anim_rect(v, v.current, r)) {
        let w = bucket(ar.width() * ppp);
        for k in p.shown..=(p.shown + AHEAD).min(p.to) {
            keys.push(Key { what: frame_what(v, v.current, p.anim, k), width: w });
        }
    }
    // The next slide, and the start of its animation (so going on shows it at once).
    let next = v.current + 1;
    if next < n {
        keys.push(page(next));
    }
    let ahead = (next < n).then(|| v.deck.segment(next)).flatten();
    if let Some((a, from, to)) = ahead {
        keys.push(Key { what: What::Region { page: next, anim: a }, width: 0 });
        if let Some(ar) = anim_rect(v, next, r) {
            let w = bucket(ar.width() * ppp);
            for k in from..=(from + NEXT_AHEAD).min(to) {
                keys.push(Key { what: frame_what(v, next, a, k), width: w });
            }
        }
    }
    keys.push(thumb(v.current));
    for i in [v.current.saturating_sub(1), v.current + 2] {
        if i < n {
            keys.push(page(i));
        }
    }
    // Thumbnails outwards from the current slide.
    for d in 1..n {
        for i in [v.current.checked_add(d), v.current.checked_sub(d)].into_iter().flatten() {
            if i < n {
                keys.push(thumb(i));
            }
        }
    }
    let current = v.current;
    let play = v.play;
    let Some(pages) = v.pages.as_mut() else { return };
    pages.want(keys);
    // Large pictures near the slide shown, thumbnails and the frames around the one playing stay.
    pages.retain(|k| match &k.what {
        What::Page(i) => k.width == THUMB_PX || i.abs_diff(current) <= 3,
        What::Frame { anim, k: f, .. } => {
            play.is_some_and(|p| p.anim == *anim && *f + 1 >= p.shown && *f <= p.shown + AHEAD)
                || ahead.is_some_and(|(a, from, _)| a == *anim && (from..=from + NEXT_AHEAD).contains(f))
        }
        What::Region { .. } => true,
    });
}
