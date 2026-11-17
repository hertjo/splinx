//! The Narration panel (Window › Narration, a tab next to Script): the narration as a script of lines.
//!
//! At the top the narrator: the document's default voice and rate. Below, the lines in order, each a card with its
//! text (edited in place; Enter keeps the edit, Shift+Enter starts a new line of text), its sound's state (made, being
//! made, stale), its voice, rate and pause, what it is pinned to, its length and a ▶ that plays it with the animation.
//! A line running past its segment says so and offers "Extend segment" or "Speed up line". Drag a card by its grip to
//! reorder. Lines a script placed with `sx.voiceover` follow, read-only and marked "from the script".
//!
//! Selecting a card selects its clip on the tracks, and the other way round. Every change is a `narration.*` command:
//! one undo step, saved with the document.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;
use splinx_audio::mix::Track;
use splinx_doc::narration::{Line, PinKind};

use super::assemble::{Assembly, Clip, Source, Status};
use super::speech;
use super::tracks::{clock, spinner};
use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// Show the panel in the space `ui` has.
pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let asm = app.narration.asm.clone();
    if asm.doc.is_none() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| ui.label(RichText::new(tl!("Open a document to narrate it.")).color(t.text_dim)));
        return;
    }
    app.narration.speech.list_system_voices();
    let full = ui.available_rect_before_wrap();
    egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 14, top: 12, bottom: 8 }).show(ui, |ui| {
        ui.set_width(full.width() - 30.0);
        summary(app, ui, &asm, &t);
        ui.add_space(10.0);
        narrator(app, ui, &asm, &t);
        ui.add_space(12.0);
    });
    let rest = ui.available_rect_before_wrap();
    egui::ScrollArea::vertical().id_salt("narration-lines").auto_shrink([false, false]).max_height(rest.height() - 52.0).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin { left: 10, right: 12, top: 0, bottom: 8 }).show(ui, |ui| {
            ui.set_width(full.width() - 24.0);
            lines(app, ui, &asm, &t);
            script_lines(app, ui, &asm, &t);
        });
    });
    egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 14, top: 6, bottom: 10 }).show(ui, |ui| {
        ui.set_width(full.width() - 30.0);
        new_line(app, ui, &t);
    });
}

/// The panel's title row: what there is and how long it runs.
fn summary(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let own = asm.narration.lines.len();
    let script = asm.clips.iter().filter(|c| c.track == Track::Narration && matches!(c.source, Source::Script(_))).count();
    let spoken: f64 = asm.on(Track::Narration).map(|c| c.end - c.start).sum();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Narration")).font(theme::serif(19.0)).color(t.text_strong));
        ui.add_space(6.0);
        let mut parts = vec![format!("{own} {}", if own == 1 { tl!("line") } else { tl!("lines") })];
        if script > 0 {
            parts.push(format!("{script} {}", tl!("from the script")));
        }
        parts.push(format!("{} {}", clock(spoken), tl!("spoken")));
        ui.label(RichText::new(parts.join(" · ")).size(11.5).color(t.text_dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let open = app.narration.view.open;
            let label = if open { tl!("Hide tracks") } else { tl!("Show tracks") };
            if ui
                .add(egui::Button::new(RichText::new(label).size(11.5)).frame(true))
                .on_hover_text(tl!("The audio tracks under the canvas"))
                .clicked()
            {
                let _ = app.run("narration.tracks", json!({"on": !open}));
            }
            let making = app.narration.speech.pending.len();
            if making > 0 {
                ui.label(RichText::new(format!("{} {making}", tl!("making"))).size(11.0).color(t.text_dim));
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                spinner(ui, r.center(), 4.5, t.accent);
            }
        });
    });
}

/// The voice picker: the narrator's (none), the neural voices, the system's. Returns the voice picked.
fn voice_menu(
    app: &SplinxApp,
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: Option<&str>,
    default_label: &str,
    width: f32,
    recording: bool,
) -> Option<Option<String>> {
    let mut pick = None;
    let shown = current.map_or_else(|| default_label.to_string(), str::to_string);
    egui::ComboBox::from_id_salt(id).width(width).height(360.0).selected_text(RichText::new(shown).size(11.5)).show_ui(ui, |ui| {
        if ui.selectable_label(current.is_none(), default_label).clicked() {
            pick = Some(None);
        }
        ui.separator();
        ui.label(RichText::new(tl!("Neural voices")).size(10.5).strong());
        for v in speech::KOKORO_VOICES {
            let r = ui.selectable_label(current == Some(*v), format!("{v}   {}", speech::describe(v)));
            if r.clicked() {
                pick = Some(Some((*v).to_string()));
            }
        }
        let sys = &app.narration.speech.system_voices;
        if !sys.is_empty() {
            ui.separator();
            ui.label(RichText::new(tl!("System voices")).size(10.5).strong());
            for v in sys {
                if ui.selectable_label(current == Some(v.as_str()), v).clicked() {
                    pick = Some(Some(v.clone()));
                }
            }
        }
        if recording {
            ui.separator();
            if ui.selectable_label(false, tl!("Use a recording of the line…")).clicked() {
                pick = Some(Some(USE_FILE.to_string()));
            }
        }
    });
    pick
}

/// What [`voice_menu`] returns for "Use a recording of the line…".
const USE_FILE: &str = "\u{1}file";

/// Choose a sound file as the line's take.
fn pick_recording(app: &mut SplinxApp, id: u64) {
    let pick = crate::FilePick { filters: vec![("Sound", &["wav", "aif", "aiff", "mp3", "m4a", "flac"])], ..Default::default() };
    if let Some(path) = app.services.pick_open.as_mut().and_then(|f| f(&pick)) {
        cmd(app, "narration.edit", json!({"id": id, "file": path}));
    }
}

/// The narrator: the document's voice and rate.
fn narrator(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let n = &asm.narration;
    egui::Frame::NONE.fill(t.panel_darker).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tl!("Narrator")).size(12.0).strong().color(t.text_strong));
            ui.add_space(8.0);
            if let Some(v) = voice_menu(app, ui, "narrator-voice", n.voice.as_deref(), tl!("Best installed (af_heart)"), 170.0, false) {
                cmd(app, "narration.narrator", json!({"voice": v}));
            }
            let busy = app.narration.preview_want.is_some() || app.narration.preview.is_some();
            let preview = play_round(ui, "narrator-preview", busy, t.accent, t).on_hover_text(tl!("Hear this voice"));
            if preview.clicked() {
                preview_voice(app, n.voice.clone());
            }
            ui.add_space(10.0);
            let mut on = n.rate.is_some();
            let mut rate = n.rate.unwrap_or(165.0);
            if ui
                .checkbox(&mut on, RichText::new(tl!("Rate")).size(11.5).color(t.text_dim))
                .on_hover_text(tl!("Set a rate (off: each voice's own)"))
                .changed()
            {
                cmd(app, "narration.narrator", json!({"rate": if on { json!(rate) } else { json!(null) }}));
            }
            let r = ui.add_enabled(on, egui::DragValue::new(&mut rate).range(80.0..=300.0).speed(1.0).suffix(" wpm"));
            if r.drag_stopped() || r.lost_focus() {
                cmd(app, "narration.narrator", json!({"rate": rate}));
            }
        });
    });
}

/// Run a narration command on the narration's document; failures go to the status bar.
fn cmd(app: &mut SplinxApp, id: &str, p: serde_json::Value) {
    if let Err(e) = super::run(app, id, p) {
        app.status(e);
    }
}

/// Hear a voice: a sample sentence made in it, played on its own.
pub fn preview_voice(app: &mut SplinxApp, voice: Option<String>) {
    let text = tl!("Here is how this voice reads a line of narration.").to_string();
    let key = format!("preview|{}|{text}", voice.clone().unwrap_or_default());
    app.narration.preview_want = Some(key.clone());
    let py = super::python(app);
    app.narration.speech.request(vec![speech::Job { key, text, voice, rate: None }], py, true);
}

/// The lines of the panel.
fn lines(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let n = &asm.narration;
    if n.lines.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new(tl!("No lines yet. Type the first one below: it is spoken in the narrator's voice and placed on the Narration track."))
                .size(12.0)
                .color(t.text_dim),
        );
        ui.add_space(6.0);
    }
    let mut rows: Vec<Rect> = Vec::new();
    let mut moved: Option<(u64, usize)> = None;
    for (i, line) in n.lines.iter().enumerate() {
        let clip = asm.clip(Source::Line(line.id)).cloned();
        let r = line_card(app, ui, asm, i, line, clip.as_ref(), t);
        rows.push(r);
        ui.add_space(6.0);
    }
    // reordering: the line held by its grip goes where the pointer is
    if let Some((id, y)) = app.narration.reorder {
        let to = rows.iter().position(|r| y < r.center().y).unwrap_or(rows.len());
        let from = n.index(id).unwrap_or(0);
        let line_y = rows.get(to).map_or_else(|| rows.last().map_or(0.0, |r| r.bottom() + 3.0), |r| r.top() - 3.0);
        if let Some(first) = rows.first() {
            ui.painter().line_segment([pos2(first.left(), line_y), pos2(first.right(), line_y)], Stroke::new(2.0, t.accent));
        }
        if !ui.input(|i| i.pointer.any_down()) {
            app.narration.reorder = None;
            let to = if to > from { to - 1 } else { to };
            if to != from {
                moved = Some((id, to));
            }
        }
    }
    if let Some((id, to)) = moved {
        cmd(app, "narration.move", json!({"id": id, "to": to}));
    }
}

/// One line's card. Returns its rectangle.
#[allow(clippy::too_many_arguments)]
fn line_card(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, i: usize, line: &Line, clip: Option<&Clip>, t: &Tokens) -> Rect {
    let n = &asm.narration;
    let selected = app.narration.view.selected == Some(Source::Line(line.id));
    let fill = if selected { t.row_selected } else { t.panel };
    let stroke = if selected { Stroke::new(1.0, t.track_voice.gamma_multiply(0.7)) } else { Stroke::new(1.0, t.divider) };
    // the card senses clicks behind its controls (registered before them)
    let scope = ui.scope_builder(egui::UiBuilder::new().id_salt(("narration-card", line.id)).sense(Sense::click()), |ui| {
        egui::Frame::NONE
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin { left: 30, right: 10, top: 8, bottom: 8 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // the text, edited in place
                let editing = app.narration.editing.as_ref().filter(|(id, _)| *id == line.id).map(|(_, s)| s.clone());
                let mut text = editing.clone().unwrap_or_else(|| line.text.clone());
                let id = ui.id().with(("narration-text", line.id));
                let te = egui::TextEdit::multiline(&mut text)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .desired_rows(1)
                    .desired_width(ui.available_width())
                    .font(FontId::proportional(13.5))
                    .text_color(t.text_strong)
                    .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter));
                let r = ui
                    .horizontal_top(|ui| {
                        let w = ui.available_width() - 104.0;
                        let r = ui.add(te.desired_width(w.max(80.0)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            let on = super::clip_playing(app, Source::Line(line.id));
                            let tip = if on { tl!("Stop") } else { tl!("Play this line with the animation") };
                            if play_round(ui, ("line-play", line.id), on, t.track_voice, t).on_hover_text(tip).clicked() {
                                super::toggle_clip(app, Source::Line(line.id));
                            }
                            if let Some(c) = clip {
                                let len = c.end - c.start;
                                let text = if c.measured { format!("{len:.1} s") } else { format!("≈{len:.0} s") };
                                let tempo = if (c.tempo - 1.0).abs() > 1e-6 { format!("\n{:.2}×", c.tempo) } else { String::new() };
                                ui.label(RichText::new(format!("{}\n{text}{tempo}", clock(c.start))).font(theme::mono(10.5)).color(t.text_dim))
                                    .on_hover_text(tl!("Where it starts, and how long it lasts"));
                            }
                        });
                        r
                    })
                    .inner;
                if r.changed() || (r.has_focus() && editing.is_none()) {
                    app.narration.editing = Some((line.id, text.clone()));
                }
                if r.gained_focus() {
                    super::select(app, Some(Source::Line(line.id)));
                    app.narration.view.reveal = false;
                }
                let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                if enter {
                    r.surrender_focus();
                }
                if (r.lost_focus() || enter)
                    && app.narration.editing.as_ref().is_some_and(|(id, _)| *id == line.id)
                    && let Some((_, s)) = app.narration.editing.take()
                {
                    let s = s.trim().to_string();
                    if !s.is_empty() && s != line.text {
                        cmd(app, "narration.edit", json!({"id": line.id, "text": s}));
                    }
                }
                ui.add_space(4.0);
                meta_row(app, ui, asm, line, clip, t);
                if let Some(c) = clip.filter(|c| c.overflow > 0.0) {
                    overflow_row(app, ui, asm, line, c, t);
                }
                if let Some(Status::Failed(e)) = clip.map(|c| &c.status) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} {e}", tl!("Couldn't make its sound:"))).size(11.0).color(t.error));
                        if ui.small_button(tl!("Try again")).clicked() {
                            let _ = app.run("narration.generate", json!({"ids": [line.id]}));
                        }
                    });
                }
                let _ = n;
            })
    });
    let rect = scope.inner.response.rect;
    let card = scope.response;
    // the left gutter: grip and number, the status mark
    let p = ui.painter();
    let gutter = Rect::from_min_max(rect.min, pos2(rect.left() + 26.0, rect.bottom()));
    let num_y = rect.top() + 17.0;
    p.text(
        pos2(gutter.center().x + 1.0, num_y),
        Align2::CENTER_CENTER,
        format!("{}", i + 1),
        theme::mono(10.5),
        if selected { t.text_strong } else { t.text_dim },
    );
    let dot = pos2(gutter.center().x + 1.0, num_y + 16.0);
    match clip.map(|c| &c.status) {
        Some(Status::Made) => {
            p.circle_filled(dot, 3.5, t.track_voice);
        }
        Some(Status::Making) => spinner(ui, dot, 4.0, t.track_voice),
        Some(Status::Failed(_)) => {
            p.circle_filled(dot, 4.5, t.error);
            p.text(dot, Align2::CENTER_CENTER, "!", theme::semibold(8.5), Color32::WHITE);
        }
        _ => {
            p.circle_stroke(dot, 3.5, Stroke::new(1.2, t.text_dim));
        }
    }
    let status_tip = match clip.map(|c| &c.status) {
        Some(Status::Made) => tl!("Made"),
        Some(Status::Making) => tl!("Being made…"),
        Some(Status::Failed(_)) => tl!("Couldn't be made"),
        _ => tl!("Stale: made again in a moment"),
    };
    ui.interact(Rect::from_center_size(dot, vec2(12.0, 12.0)), ui.id().with(("narration-status", line.id)), Sense::hover()).on_hover_text(status_tip);
    // the grip
    let grip = Rect::from_center_size(pos2(gutter.center().x + 1.0, rect.bottom() - 14.0), vec2(14.0, 16.0));
    let gr = ui.interact(grip, ui.id().with(("narration-grip", line.id)), Sense::drag());
    let gc = if gr.hovered() || gr.dragged() { t.text } else { t.text_disabled };
    for dy in [-4.0, 0.0, 4.0] {
        for dx in [-2.5, 2.5] {
            p.circle_filled(grip.center() + vec2(dx, dy), 1.1, gc);
        }
    }
    if gr.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if gr.dragged()
        && let Some(pt) = ui.ctx().pointer_interact_pos()
    {
        app.narration.reorder = Some((line.id, pt.y));
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    gr.on_hover_text(tl!("Drag to reorder"));
    if selected {
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)), CornerRadius::same(2), t.track_voice);
    }
    // a click on the card selects it
    if card.clicked() {
        super::select(app, Some(Source::Line(line.id)));
        app.narration.view.reveal = false;
    }
    if selected && app.narration.view.reveal {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
        app.narration.view.reveal = false;
    }
    rect
}

/// A round play button: a ring in `tint` that fills on hover, a play triangle centred on its centroid (it looks
/// centred, not shifted left), or a stop square while `playing`.
fn play_round(ui: &mut Ui, id: impl std::hash::Hash, playing: bool, tint: Color32, t: &Tokens) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let _ = id;
    let c = r.center();
    let hot = resp.hovered() || playing;
    let p = ui.painter();
    p.circle_filled(c, 11.0, if hot { tint } else { tint.gamma_multiply(if t.dark { 0.16 } else { 0.10 }) });
    if !hot {
        p.circle_stroke(c, 10.5, Stroke::new(1.0, tint.gamma_multiply(0.55)));
    }
    let fg = if hot { Color32::WHITE } else { tint };
    if playing {
        p.rect_filled(Rect::from_center_size(c, vec2(7.0, 7.0)), CornerRadius::same(1), fg);
    } else {
        // vertices (-3, ±4.5) and (5.5, 0): their centroid sits at x = −1/6; shifted onto the centre
        let o = c + vec2(1.0 / 6.0, 0.0);
        let tri = vec![o + vec2(-3.0, -4.5), o + vec2(5.5, 0.0), o + vec2(-3.0, 4.5)];
        p.add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A chip: a small rounded label, clickable.
fn chip(ui: &mut Ui, id: impl std::hash::Hash, text: &str, tint: Color32, t: &Tokens) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.0), tint);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 20.0), Sense::click());
    let _ = id;
    ui.painter().rect_filled(r, CornerRadius::same(10), if resp.hovered() { t.hover } else { t.input });
    ui.painter().rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, t.input_border), StrokeKind::Inside);
    ui.painter().galley(pos2(r.left() + 7.0, r.center().y - galley.size().y / 2.0), galley, tint);
    resp
}

/// Voice, rate, pause, pin, length and play.
fn meta_row(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, line: &Line, clip: Option<&Clip>, t: &Tokens) {
    let n = &asm.narration;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        // voice
        let def = format!("{} ({})", tl!("Narrator"), n.voice.as_deref().unwrap_or("af_heart"));
        match voice_menu(app, ui, ("line-voice", line.id), line.voice.as_deref(), &def, 132.0, true) {
            Some(Some(v)) if v == USE_FILE => pick_recording(app, line.id),
            Some(v) => cmd(app, "narration.edit", json!({"id": line.id, "voice": v})),
            None => {}
        }
        // rate
        let rate_text = match line.rate {
            Some(r) => format!("{r:.0} wpm"),
            None => tl!("rate").to_string(),
        };
        let rr = chip(ui, ("rate", line.id), &rate_text, if line.rate.is_some() { t.text } else { t.text_dim }, t)
            .on_hover_text(tl!("Speaking rate (words a minute)"));
        egui::Popup::menu(&rr).show(|ui| {
            let mut v = line.rate.or(n.rate).unwrap_or(165.0);
            ui.horizontal(|ui| {
                ui.label(tl!("Rate"));
                let r = ui.add(egui::DragValue::new(&mut v).range(80.0..=300.0).speed(1.0).suffix(" wpm"));
                if r.drag_stopped() || r.lost_focus() {
                    cmd(app, "narration.edit", json!({"id": line.id, "rate": v}));
                }
            });
            if ui.button(tl!("Use the narrator's")).clicked() {
                cmd(app, "narration.edit", json!({"id": line.id, "rate": null}));
                ui.close();
            }
        });
        // a recording instead of the voice: shown only on lines that use one (the voice menu offers it)
        if let Some(name) = line.file.as_deref().and_then(|f| std::path::Path::new(f).file_name()).map(|f| f.to_string_lossy().into_owned()) {
            let rr = chip(ui, ("rec", line.id), &format!("{} {name}", tl!("take:")), t.track_voice, t)
                .on_hover_text(tl!("This line plays a recording instead of a voice"));
            egui::Popup::menu(&rr).show(|ui| {
                if ui.button(tl!("Use another recording…")).clicked() {
                    pick_recording(app, line.id);
                    ui.close();
                }
                if ui.button(tl!("Read it with the voice")).clicked() {
                    cmd(app, "narration.edit", json!({"id": line.id, "file": null}));
                    ui.close();
                }
            });
        }
        // pause after
        let pr = chip(ui, ("pause", line.id), &format!("{} {:.2} s", tl!("pause"), line.pause), t.text_dim, t)
            .on_hover_text(tl!("Silence after the line before the next flowing line"));
        egui::Popup::menu(&pr).show(|ui| {
            let mut v = line.pause;
            ui.horizontal(|ui| {
                ui.label(tl!("Pause after"));
                let r = ui.add(egui::DragValue::new(&mut v).range(0.0..=10.0).speed(0.01).suffix(" s"));
                if r.drag_stopped() || r.lost_focus() {
                    cmd(app, "narration.edit", json!({"id": line.id, "pause": v}));
                }
            });
        });
        // pin
        let pin_text = match (&line.pin, clip.map(|c| c.lost)) {
            (Some(p), Some(true)) => format!("⚠ {}", p.label),
            (Some(p), _) => format!("{} {}", if p.kind == PinKind::Segment { tl!("during") } else { tl!("in scene") }, p.label),
            (None, _) => tl!("not pinned").to_string(),
        };
        let tint = if line.pin.is_some() { t.track_voice } else { t.text_dim };
        let pr = chip(ui, ("pin", line.id), &pin_text, tint, t)
            .on_hover_text(tl!("Pin the line to a segment or scene: it plays from its start and moves with it"));
        egui::Popup::menu(&pr).show(|ui| {
            ui.set_min_width(220.0);
            if asm.segments.is_empty() {
                ui.label(RichText::new(tl!("Run an animation script with a sequence to pin lines to its segments.")).size(11.0));
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                if !asm.scenes.is_empty() {
                    ui.label(RichText::new(tl!("Scenes")).size(10.5).strong());
                    for (k, s) in asm.scenes.iter().enumerate() {
                        let occ = splinx_doc::narration::occurrence_of(&asm.scenes, k);
                        let on = line.pin.as_ref().is_some_and(|p| p.kind == PinKind::Scene && p.label == s.label && p.occurrence == occ);
                        if ui.selectable_label(on, format!("{}  ·  {}", s.label, clock(asm.scenes_out.get(k).map_or(0.0, |o| o.start)))).clicked() {
                            cmd(app, "narration.pin", json!({"id": line.id, "scene": s.label, "occurrence": occ}));
                            ui.close();
                        }
                    }
                    ui.separator();
                }
                if !asm.segments.is_empty() {
                    ui.label(RichText::new(tl!("Segments")).size(10.5).strong());
                }
                for (k, s) in asm.segments.iter().enumerate() {
                    let occ = splinx_doc::narration::occurrence_of(&asm.segments, k);
                    let on = line.pin.as_ref().is_some_and(|p| p.kind == PinKind::Segment && p.label == s.label && p.occurrence == occ);
                    if ui.selectable_label(on, format!("{}  ·  {}", s.label, clock(asm.segments_out.get(k).map_or(0.0, |o| o.start)))).clicked() {
                        cmd(app, "narration.pin", json!({"id": line.id, "segment": s.label, "occurrence": occ}));
                        ui.close();
                    }
                }
            });
            if line.pin.is_some() {
                ui.separator();
                if ui.button(tl!("Unpin (flow after the line before)")).clicked() {
                    cmd(app, "narration.pin", json!({"id": line.id}));
                    ui.close();
                }
            }
        });
    });
}

/// A line longer than its segment: how much, and the two ways to fit it.
fn overflow_row(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, line: &Line, c: &Clip, t: &Tokens) {
    let span = line.pin.as_ref().map_or_else(String::new, |p| p.label.clone());
    let _ = asm;
    egui::Frame::NONE.fill(t.error.gamma_multiply(0.08)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(8, 5)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{} {:.2} s {} {span}", tl!("Runs"), c.overflow, tl!("past the end of"))).size(11.0).color(t.error));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(tl!("Speed up line")).on_hover_text(tl!("Play the line faster, its pitch kept (at most 2×)")).clicked() {
                        cmd(app, "narration.fit", json!({"id": line.id, "how": "speed"}));
                    }
                    if ui
                        .small_button(tl!("Extend segment"))
                        .on_hover_text(tl!("Hold the segment's last frame until the line ends; what follows moves along"))
                        .clicked()
                    {
                        cmd(app, "narration.fit", json!({"id": line.id, "how": "extend"}));
                    }
                });
            });
        },
    );
}

/// The script's own voiceovers: read-only, marked as from the script.
fn script_lines(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let script: Vec<&Clip> = asm.clips.iter().filter(|c| c.track == Track::Narration && matches!(c.source, Source::Script(_))).collect();
    if script.is_empty() {
        return;
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("FROM THE SCRIPT")).font(theme::semibold(10.0)).color(t.text_dim));
        ui.label(RichText::new(tl!("· read-only; edit the sx.voiceover lines in the Script panel")).size(10.5).color(t.text_disabled));
    });
    ui.add_space(4.0);
    for c in script {
        let selected = app.narration.view.selected == Some(c.source);
        let scope = ui.scope_builder(egui::UiBuilder::new().id_salt(("narration-script", format!("{:?}", c.source))).sense(Sense::click()), |ui| {
            egui::Frame::NONE
                .fill(if selected { t.row_selected } else { Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin { left: 30, right: 10, top: 5, bottom: 5 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 96.0).max(60.0);
                        let (r, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
                        ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            ui.add(egui::Label::new(RichText::new(c.text.as_deref().unwrap_or(&c.label)).size(12.5).color(t.text)).truncate());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let on = super::clip_playing(app, c.source);
                            let tip = if on { tl!("Stop") } else { tl!("Play this line with the animation") };
                            if play_round(ui, ("script-play", format!("{:?}", c.source)), on, t.track_voice, t).on_hover_text(tip).clicked() {
                                super::toggle_clip(app, c.source);
                            }
                            ui.label(RichText::new(clock(c.start)).font(theme::mono(10.5)).color(t.text_dim));
                        });
                    });
                })
        });
        let rect = scope.inner.response.rect;
        crate::icons::paint(ui, "lock", Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(10.0, 10.0)), t.text_disabled);
        let resp = scope.response;
        if resp.on_hover_text(tl!("From the script: sx.voiceover. Phase 1 shows it read-only.")).clicked() {
            super::select(app, Some(c.source));
            app.narration.view.reveal = false;
        }
        if selected && app.narration.view.reveal {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            app.narration.view.reveal = false;
        }
    }
}

/// The row that adds a line: type, Enter adds it after the selected line (else at the end).
fn new_line(app: &mut SplinxApp, ui: &mut Ui, t: &Tokens) {
    let id = ui.id().with("narration-new");
    let mut text = app.narration.draft.clone();
    let frame = egui::Frame::NONE
        .fill(t.input)
        .stroke(Stroke::new(1.0, t.input_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 7));
    let r = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                crate::icons::paint(ui, "plus", Rect::from_center_size(ui.cursor().min + vec2(7.0, 9.0), vec2(12.0, 12.0)), t.text_dim);
                ui.add_space(18.0);
                ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .hint_text(tl!("Add a line: type what the narrator says, then Enter"))
                        .desired_width(ui.available_width())
                        .font(FontId::proportional(13.0)),
                )
            })
            .inner
        })
        .inner;
    app.narration.draft = text.clone();
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
        let after = match app.narration.view.selected {
            Some(Source::Line(id)) => json!(id),
            _ => json!(null),
        };
        let mut p = json!({"text": text.trim()});
        if !after.is_null() {
            p["after"] = after;
        }
        match super::run(app, "narration.add", p) {
            Ok(v) => {
                if let Some(id) = v.get("id").and_then(serde_json::Value::as_u64) {
                    super::select(app, Some(Source::Line(id)));
                }
                app.narration.draft.clear();
                r.request_focus();
            }
            Err(e) => app.status(e),
        }
    }
}
