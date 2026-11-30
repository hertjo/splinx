//! The Narration panel (Window › Narration, a tab next to Script): the narration as a script of lines.
//!
//! At the top the narrator: the document's default voice and rate. Below, the lines in order, each a card with its
//! text (edited in place; Enter keeps the edit, Shift+Enter starts a new line of text), its sound's state (made, being
//! made, stale), its voice, rate and pause, what it is pinned to, its length and a ▶ that plays it with the animation.
//! A line running past its segment says so and offers "Extend segment" or "Speed up line". Drag a card by its grip to
//! reorder. Lines a script placed with `sx.voiceover` follow, read-only and marked "from the script".
//!
//! A selected (or playing) line shows its words: the word being spoken is lit, a respelled word is underlined, and a
//! click on a word cues the line's segment on it ("the curve appears on *lambda*"), plays it, or adds a
//! pronunciation for it. Below the lines, Captions sets how cues look (display mode, placement, word highlight,
//! font, size, plate, position, reading-speed limit) and Pronunciation lists the respellings (this document's and
//! the global ones), each with a test-speak button.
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
            ui.add_space(14.0);
            captions_section(app, ui, &asm, &t);
            ui.add_space(8.0);
            pronunciation_section(app, ui, &asm, &t);
            ui.add_space(8.0);
            mix_section(app, ui, &asm, &t);
            ui.add_space(8.0);
            effects_section(app, ui, &t);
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
    });
    pick
}

/// Import a sound file as a take of line `id` (heard at once).
fn import_take(app: &mut SplinxApp, id: u64) {
    let pick = crate::FilePick { filters: vec![("Sound", &["wav", "aif", "aiff", "mp3", "m4a", "flac"])], ..Default::default() };
    if let Some(path) = app.services.pick_open.as_mut().and_then(|f| f(&pick)) {
        let name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned());
        cmd(app, "narration.take.add", json!({"id": id, "file": path, "name": name}));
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
            if let Some(v) = voice_menu(app, ui, "narrator-voice", n.voice.as_deref(), tl!("Best installed (af_heart)"), 170.0) {
                cmd(app, "narration.narrator", json!({"voice": v}));
            }
            #[cfg(not(target_arch = "wasm32"))]
            let busy = app.narration.preview_want.is_some() || app.narration.preview.is_some();
            #[cfg(target_arch = "wasm32")]
            let busy = app.narration.preview_want.is_some();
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
    let py = super::voice_python(app);
    app.narration.speech.request(vec![speech::Job::speak(key, text, voice, None, serde_json::Value::Null)], py, true);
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
                if selected || clip.is_some_and(|c| super::clip_playing(app, c.source)) {
                    word_strip(app, ui, asm, line, clip, t);
                    ui.add_space(4.0);
                }
                meta_row(app, ui, asm, line, clip, t);
                if selected || !line.takes.is_empty() {
                    ui.add_space(4.0);
                    let neural = speech::is_neural(asm.narration.voice_of(line)) || asm.narration.voice_of(line).is_empty();
                    takes_row(app, ui, line, neural, t);
                }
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
    card.context_menu(|ui| {
        let can = app.script.ran_text.is_some() && !asm.segments.is_empty();
        let r = ui.add_enabled(can, egui::Button::new(tl!("Move into the script")));
        let r = r.on_hover_text(tl!("Write it as a sx.voiceover block around its segment's statement, and take it out of the panel"));
        let r = r.on_disabled_hover_text(tl!("Run an animation script first: the line goes to one of its segments"));
        if r.clicked() {
            match super::script_move(app, &json!({"id": line.id})) {
                Ok(_) => app.status(tl!("The line is in the script now: run it to hear it")),
                Err(e) => app.status(e),
            }
            ui.close();
        }
    });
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
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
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
        if let Some(v) = voice_menu(app, ui, ("line-voice", line.id), line.voice.as_deref(), &def, 132.0) {
            cmd(app, "narration.edit", json!({"id": line.id, "voice": v}));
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

/// The line's takes: Record, the neural voice and each take as a chip (the one heard filled); ▶ on a chip makes it
/// the one heard and plays the line (A/B); its menu renames, cleans up or deletes it.
fn takes_row(app: &mut SplinxApp, ui: &mut Ui, line: &Line, neural: bool, t: &Tokens) {
    let rec = Color32::from_rgb(214, 88, 88);
    let mut act: Option<(&'static str, Option<u64>)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        // Record: a calm pill with a dot
        let label = tl!("Record");
        let g = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(11.5), t.text_strong);
        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 22.0), Sense::click());
        let busy = app.narration.record.recording.is_some();
        ui.painter().rect_filled(r, CornerRadius::same(11), if resp.hovered() { rec.gamma_multiply(0.22) } else { rec.gamma_multiply(0.12) });
        ui.painter().rect_stroke(r, CornerRadius::same(11), Stroke::new(1.0, rec.gamma_multiply(0.55)), StrokeKind::Inside);
        ui.painter().circle_filled(pos2(r.left() + 12.0, r.center().y), 4.5, rec);
        ui.painter().galley(pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g, t.text_strong);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Record")));
        let resp = resp.on_hover_text(tl!("Record a take of this line from the microphone (with a teleprompter and a count-in)"));
        if resp.clicked() && !busy {
            act = Some(("record", None));
        }
        // the voice, then each take
        let chip_for = |ui: &mut Ui, id: Option<u64>, name: &str, act: &mut Option<(&'static str, Option<u64>)>| {
            let on = line.take == id;
            let tint = if on { t.track_voice } else { t.text_dim };
            let g = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(11.0), if on { t.text_strong } else { t.text });
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 22.0), Sense::click());
            let p = ui.painter();
            p.rect_filled(
                r,
                CornerRadius::same(11),
                if on {
                    t.track_voice.gamma_multiply(0.18)
                } else if resp.hovered() {
                    t.hover
                } else {
                    t.input
                },
            );
            p.rect_stroke(r, CornerRadius::same(11), Stroke::new(1.0, tint.gamma_multiply(if on { 0.9 } else { 0.4 })), StrokeKind::Inside);
            // ▶ at the left
            let c = pos2(r.left() + 12.0, r.center().y);
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.0, -4.5), c + vec2(5.0, 0.0), c + vec2(-3.0, 4.5)], tint, Stroke::NONE));
            p.galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, t.text);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, name));
            let tip =
                if id.is_none() { tl!("Use the voice and play the line") } else { tl!("Use this take and play the line; right-click for more") };
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                *act = Some(("use", id));
            }
            resp
        };
        let imp = chip(ui, ("take-import", line.id), tl!("Import…"), t.text_dim, t).on_hover_text(tl!("Add a sound file as a take of this line"));
        if imp.clicked() {
            act = Some(("import", None));
        }
        let _ = chip_for(ui, None, if neural { tl!("Neural voice") } else { tl!("System voice") }, &mut act);
        for tk in &line.takes {
            let resp = chip_for(ui, Some(tk.id), &tk.name, &mut act);
            resp.context_menu(|ui| {
                ui.set_min_width(230.0);
                let mut name = tk.name.clone();
                ui.horizontal(|ui| {
                    ui.label(tl!("Name"));
                    let r = ui.text_edit_singleline(&mut name);
                    if r.lost_focus() && name.trim() != tk.name && !name.trim().is_empty() {
                        cmd(app, "narration.take.rename", json!({"id": line.id, "take": tk.id, "name": name.trim()}));
                    }
                });
                ui.separator();
                ui.label(RichText::new(tl!("Clean up")).size(10.5).strong());
                let c = tk.clean;
                let set = |app: &mut SplinxApp, k: &str, v: serde_json::Value| {
                    let mut p = json!({"id": line.id, "take": tk.id});
                    p[k] = v;
                    cmd(app, "narration.clean", p);
                };
                let mut b = c.trim;
                if ui.checkbox(&mut b, tl!("Trim the silence before and after")).changed() {
                    set(app, "trim", json!(b));
                }
                let mut b = c.denoise;
                if ui.checkbox(&mut b, tl!("Reduce noise")).changed() {
                    set(app, "denoise", json!(b));
                }
                ui.add_enabled_ui(c.denoise, |ui| {
                    let mut v = c.strength;
                    let r = ui.add(egui::Slider::new(&mut v, 0.0..=1.0).text(tl!("strength")));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        set(app, "strength", json!((v * 100.0).round() / 100.0));
                    }
                });
                let mut b = c.highpass;
                if ui.checkbox(&mut b, tl!("Cut rumble (high-pass 80 Hz)")).changed() {
                    set(app, "highpass", json!(b));
                }
                let mut b = c.plosives;
                if ui.checkbox(&mut b, tl!("Soften plosives (p, b)")).changed() {
                    set(app, "plosives", json!(b));
                }
                let mut b = c.declick;
                if ui.checkbox(&mut b, tl!("Remove clicks")).changed() {
                    set(app, "declick", json!(b));
                }
                ui.label(RichText::new(tl!("The recording itself is never changed.")).size(10.5).color(t.text_dim));
                ui.separator();
                if ui.button(tl!("Delete take")).on_hover_text(tl!("Forget this take (its file stays in the takes folder)")).clicked() {
                    cmd(app, "narration.take.remove", json!({"id": line.id, "take": tk.id}));
                    ui.close();
                }
            });
        }
    });
    if let Some(e) = app.narration.record.error.clone().filter(|_| app.narration.view.selected == Some(Source::Line(line.id))) {
        ui.label(RichText::new(e).size(11.0).color(t.error));
    }
    match act {
        Some(("import", _)) => import_take(app, line.id),
        Some(("record", _)) => {
            if let Err(e) = super::record::start(app, line.id) {
                app.status(e);
            }
        }
        Some(("use", id)) => {
            if line.take != id {
                cmd(app, "narration.take.activate", json!({"id": line.id, "take": id}));
            }
            // heard once the new sound is in place
            app.narration.play_after = Some(line.id);
        }
        _ => {}
    }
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

/// The script's `sx.voiceover` lines, synced: their text, voice and rate edited here are written into the script's
/// call (the Script panel's text; run it to hear the change), with the call's line shown and a clear note when the
/// script changed since it ran.
fn script_lines(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let script: Vec<&Clip> = asm.clips.iter().filter(|c| c.track == Track::Narration && matches!(c.source, Source::Script(_))).collect();
    if script.is_empty() {
        return;
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("IN THE SCRIPT")).font(theme::semibold(10.0)).color(t.text_dim));
        ui.label(RichText::new(tl!("· sx.voiceover lines: edits here are written into the script")).size(10.5).color(t.text_disabled));
    });
    ui.add_space(4.0);
    for c in script {
        let Source::Script(k) = c.source else { continue };
        let snd = app.script.timeline.sounds.get(k).cloned();
        let pending = app.narration.pending.get(&k).cloned().unwrap_or_default();
        let selected = app.narration.view.selected == Some(c.source);
        let shown_text = pending.get("text").and_then(serde_json::Value::as_str).map(str::to_string).or_else(|| c.text.clone()).unwrap_or_default();
        let scope = ui.scope_builder(egui::UiBuilder::new().id_salt(("narration-script", k)).sense(Sense::click()), |ui| {
            egui::Frame::NONE
                .fill(if selected { t.row_selected } else { t.panel })
                .stroke(Stroke::new(1.0, if selected { t.track_voice.gamma_multiply(0.7) } else { t.divider }))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin { left: 30, right: 10, top: 8, bottom: 8 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let editing = app.narration.script_editing.as_ref().filter(|(i, _)| *i == k).map(|(_, s)| s.clone());
                    let mut text = editing.clone().unwrap_or_else(|| shown_text.clone());
                    let r = ui
                        .horizontal_top(|ui| {
                            let w = ui.available_width() - 104.0;
                            let r = ui.add(
                                egui::TextEdit::multiline(&mut text)
                                    .id(ui.id().with(("script-text", k)))
                                    .frame(egui::Frame::NONE)
                                    .desired_rows(1)
                                    .desired_width(w.max(80.0))
                                    .font(FontId::proportional(13.5))
                                    .text_color(t.text_strong)
                                    .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                let on = super::clip_playing(app, c.source);
                                if play_round(ui, ("script-play", k), on, t.track_voice, t)
                                    .on_hover_text(if on { tl!("Stop") } else { tl!("Play this line with the animation") })
                                    .clicked()
                                {
                                    super::toggle_clip(app, c.source);
                                }
                                ui.label(
                                    RichText::new(format!("{}\n{:.1} s", clock(c.start), c.end - c.start)).font(theme::mono(10.5)).color(t.text_dim),
                                );
                            });
                            r
                        })
                        .inner;
                    if r.changed() || (r.has_focus() && editing.is_none()) {
                        app.narration.script_editing = Some((k, text.clone()));
                    }
                    let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                    if enter {
                        r.surrender_focus();
                    }
                    if (r.lost_focus() || enter)
                        && app.narration.script_editing.as_ref().is_some_and(|(i, _)| *i == k)
                        && let Some((_, s)) = app.narration.script_editing.take()
                    {
                        let s = s.trim().to_string();
                        if !s.is_empty() && s != shown_text {
                            script_write(app, k, json!({"text": s}));
                        }
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let voice = pending
                            .get("voice")
                            .map(|v| v.as_str().map(str::to_string))
                            .unwrap_or_else(|| snd.as_ref().and_then(|s| s.voice.clone()));
                        let def = format!("{} ({})", tl!("Narrator"), asm.narration.voice.as_deref().unwrap_or("af_heart"));
                        if let Some(v) = voice_menu(app, ui, ("script-voice", k), voice.as_deref(), &def, 132.0) {
                            script_write(app, k, json!({"voice": v}));
                        }
                        let rate = pending.get("rate").map(serde_json::Value::as_f64).unwrap_or_else(|| snd.as_ref().and_then(|s| s.rate));
                        let rr = chip(
                            ui,
                            ("script-rate", k),
                            &rate.map_or_else(|| tl!("rate").to_string(), |r| format!("{r:.0} wpm")),
                            if rate.is_some() { t.text } else { t.text_dim },
                            t,
                        )
                        .on_hover_text(tl!("Speaking rate (words a minute), written into the call"));
                        egui::Popup::menu(&rr).show(|ui| {
                            let mut v = rate.unwrap_or(165.0);
                            ui.horizontal(|ui| {
                                ui.label(tl!("Rate"));
                                let r = ui.add(egui::DragValue::new(&mut v).range(80.0..=300.0).speed(1.0).suffix(" wpm"));
                                if r.drag_stopped() || r.lost_focus() {
                                    script_write(app, k, json!({"rate": v.round()}));
                                }
                            });
                            if ui.button(tl!("No rate (the narrator's)")).clicked() {
                                script_write(app, k, json!({"rate": null}));
                                ui.close();
                            }
                        });
                        if let Some(line) = snd.as_ref().and_then(|s| s.line) {
                            let lr = chip(ui, ("script-line", k), &format!("{} {line}", tl!("script line")), t.accent, t)
                                .on_hover_text(tl!("Show the call in the Script panel"));
                            if lr.clicked() {
                                app.script.goto = Some((line as usize, false));
                                let _ = app.run("window.panel", json!({"panel": "script"}));
                            }
                        }
                        if !pending.is_empty() {
                            ui.label(RichText::new(tl!("written into the script · run it to hear")).size(11.0).color(t.warning));
                            if ui.small_button(tl!("Run")).clicked() {
                                let _ = app.run("script.run", json!({}));
                            }
                        }
                    });
                    if let Some(e) = app.narration.script_error.as_ref().filter(|(i, _)| *i == k).map(|(_, e)| e.clone()) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(e).size(11.0).color(t.error));
                            if ui.small_button(tl!("Run the script")).clicked() {
                                app.narration.script_error = None;
                                let _ = app.run("script.run", json!({}));
                            }
                        });
                    }
                })
        });
        let rect = scope.inner.response.rect;
        crate::icons::paint(ui, "dt-type", Rect::from_center_size(pos2(rect.left() + 15.0, rect.top() + 17.0), vec2(11.0, 11.0)), t.text_dim);
        if scope.response.clicked() {
            super::select(app, Some(c.source));
            app.narration.view.reveal = false;
        }
        if selected && app.narration.view.reveal {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            app.narration.view.reveal = false;
        }
        ui.add_space(6.0);
    }
}

/// Write a script line's field into the script; a conflict shows on its card.
fn script_write(app: &mut SplinxApp, k: usize, mut p: serde_json::Value) {
    p["script"] = json!(k + 1);
    match super::script_edit(app, &p) {
        Ok(_) => app.narration.script_error = None,
        Err(e) => app.narration.script_error = Some((k, e)),
    }
}

/// The core of a written word (its punctuation aside).
fn core(w: &str) -> &str {
    w.trim_matches(|c: char| ".,;:!?…\"'“”‘’()".contains(c))
}

/// A line's words: the one being spoken lit, respelled ones underlined, the anchor word marked; a click offers to cue
/// the segment on the word, hear it, or add a pronunciation for it.
fn word_strip(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, line: &Line, clip: Option<&Clip>, t: &Tokens) {
    let words: Vec<&str> = line.text.split_whitespace().collect();
    let timed = clip.and_then(|c| c.words.clone()).filter(|w| w.fits(&line.text));
    let out_words = clip.and_then(Clip::timed_words);
    let current = if app.narration.audio.driving { clip.and_then(|c| c.word_at(super::playhead(app))) } else { None };
    let anchor = clip.and_then(|c| c.anchor);
    let entries: Vec<splinx_doc::narration::Respelling> = asm.narration.lexicon.iter().chain(&app.narration.lexicon.entries).cloned().collect();
    let mut act: Option<(&'static str, usize)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 2.0);
        for (i, w) in words.iter().enumerate() {
            let said = timed.as_ref().and_then(|tw| tw.spoken.get(i).cloned().flatten()).filter(|s| s != w);
            let entry = entries.iter().find(|e| super::lexicon::applies(e, w));
            let respelled = said.is_some() || entry.is_some();
            let lit = current == Some(i);
            let anchored = anchor.is_some_and(|(k, _)| k == i);
            let lost = anchor.is_some_and(|(k, l)| k == i && l);
            let color = if lit {
                t.text_strong
            } else if anchored {
                if lost { t.error } else { t.accent }
            } else {
                t.text
            };
            let g = ui.painter().layout_no_wrap(
                (*w).to_string(),
                if lit || anchored { theme::semibold(11.5) } else { FontId::proportional(11.5) },
                color,
            );
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 19.0), Sense::click());
            let p = ui.painter();
            if lit {
                p.rect_filled(r, CornerRadius::same(4), t.accent.gamma_multiply(0.24));
            } else if resp.hovered() {
                p.rect_filled(r, CornerRadius::same(4), t.hover);
            }
            if anchored {
                p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.2, color), StrokeKind::Inside);
            }
            p.galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, color);
            if respelled {
                // a dotted underline: read differently from how it is written
                let y = r.bottom() - 2.5;
                let mut x = r.left() + 4.0;
                while x < r.right() - 4.0 {
                    p.circle_filled(pos2(x, y), 0.8, t.track_voice);
                    x += 3.0;
                }
            }
            let mut tip = String::new();
            if let Some(ow) = out_words.as_ref().and_then(|o| o.get(i)) {
                tip.push_str(&format!("{} {}", tl!("Spoken at"), clock(ow.start)));
            }
            match (&said, entry) {
                (Some(sp), _) => tip.push_str(&format!("\n{} “{sp}”", tl!("Read as"))),
                (None, Some(e)) => tip.push_str(&format!("\n{} “{}”", tl!("Read as"), e.spoken.as_deref().or(e.ipa.as_deref()).unwrap_or(""))),
                _ => {}
            }
            if anchored {
                tip.push_str(&format!(
                    "\n{}",
                    if lost { tl!("Its cue word was edited away: pick a word again") } else { tl!("The segment starts on this word") }
                ));
            }
            tip.push_str(&format!("\n{}", tl!("Click: cue on this word, hear it, or say how it is read")));
            let resp = resp.on_hover_text(tip.trim_start().to_string());
            egui::Popup::menu(&resp).show(|ui| {
                ui.set_min_width(210.0);
                let span = match &line.pin {
                    Some(p) => format!("“{}”", p.label),
                    None => tl!("the segment here").to_string(),
                };
                if ui
                    .button(format!("{} {span} {} “{}”", tl!("Start"), tl!("on"), core(w)))
                    .on_hover_text(tl!("Place the line so this word is spoken as the segment starts"))
                    .clicked()
                {
                    act = Some(("anchor", i));
                    ui.close();
                }
                if anchored && ui.button(tl!("Remove the word cue")).clicked() {
                    act = Some(("unanchor", i));
                    ui.close();
                }
                ui.separator();
                if ui.button(format!("{} “{}”", tl!("Hear"), core(w))).clicked() {
                    act = Some(("hear", i));
                    ui.close();
                }
                if ui.button(tl!("Pronunciation…")).on_hover_text(tl!("Say how this word is read (captions keep it as written)")).clicked() {
                    act = Some(("pronounce", i));
                    ui.close();
                }
            });
        }
    });
    let Some((what, i)) = act else { return };
    let word = words.get(i).map(|w| core(w).to_string()).unwrap_or_default();
    match what {
        "anchor" => {
            let mut p = json!({"id": line.id, "word": i});
            if line.pin.is_none() {
                // the segment the word is spoken in now (else the line's start)
                let at = out_words.as_ref().and_then(|o| o.get(i)).map(|w| w.start).or(clip.map(|c| c.start)).unwrap_or(0.0);
                match asm.segments_out.iter().position(|s| s.start <= at + 1e-6 && at < s.end).or_else(|| (!asm.segments_out.is_empty()).then_some(0))
                {
                    Some(k) => {
                        p["segment"] = json!(asm.segments[k].label);
                        p["spanOccurrence"] = json!(splinx_doc::narration::occurrence_of(&asm.segments, k));
                    }
                    None => {
                        app.status(tl!("Run an animation script with a sequence to cue lines on its segments."));
                        return;
                    }
                }
            }
            cmd(app, "narration.anchor", p);
        }
        "unanchor" => cmd(app, "narration.anchor", json!({"id": line.id, "word": null})),
        "hear" => {
            let voice = line.voice.clone();
            super::test_speak(app, &word, voice);
        }
        _ => {
            let d = &mut app.narration.lex_draft;
            d.written = word;
            d.spoken.clear();
            d.focus = true;
        }
    }
}

/// A section's title: small capitals and a rule.
fn section_title(ui: &mut Ui, title: &str, note: &str, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(theme::semibold(10.0)).color(t.text_dim));
        if !note.is_empty() {
            ui.label(RichText::new(note).size(10.5).color(t.text_disabled));
        }
    });
    ui.add_space(4.0);
}

/// Captions: how cues come and go, where they sit, word highlight, the type and plate, and the reading-speed limit.
fn captions_section(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    use splinx_doc::captions::{Highlight, Mode, Placement};
    let st = asm.narration.captions.style.clone();
    let cues = &asm.cues;
    let fast = cues.iter().filter(|q| q.cue.cps() > st.max_cps).count();
    let edited = cues.iter().filter(|q| q.edited).count();
    let mut note = format!("· {} {}", cues.len(), if cues.len() == 1 { tl!("cue") } else { tl!("cues") });
    if edited > 0 {
        note.push_str(&format!(", {edited} {}", tl!("edited")));
    }
    let top = ui.cursor().min;
    section_title(ui, tl!("CAPTIONS"), &note, t);
    if app.narration.view.show.as_deref() == Some("captions") {
        app.narration.view.show = None;
        ui.scroll_to_rect(Rect::from_min_size(top, vec2(10.0, 300.0)), Some(egui::Align::TOP));
    }
    egui::Frame::NONE.fill(t.panel_darker).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let set = |app: &mut SplinxApp, p: serde_json::Value| cmd(app, "narration.caption.style", p);
        egui::Grid::new("narration-caption-style").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
            ui.label(RichText::new(tl!("Display")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                for m in [Mode::PopOn, Mode::RollUp, Mode::PaintOn] {
                    let tip = match m {
                        Mode::PopOn => tl!("Each cue appears whole and is replaced by the next"),
                        Mode::RollUp => tl!("Lines scroll up as the words arrive (two in view)"),
                        Mode::PaintOn => tl!("Words appear one by one as they are spoken"),
                    };
                    if ui.selectable_label(st.mode == m, RichText::new(m.label()).size(11.5)).on_hover_text(tip).clicked() && st.mode != m {
                        set(app, json!({"mode": m.id()}));
                    }
                }
            });
            ui.end_row();
            ui.label(RichText::new(tl!("Position")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                for pl in [Placement::LowerThird, Placement::Subtitle] {
                    let tip = match pl {
                        Placement::LowerThird => tl!("Left-aligned in the lower third, as a presenter's caption"),
                        Placement::Subtitle => tl!("Centred at the bottom, as subtitles"),
                    };
                    if ui.selectable_label(st.placement == pl, RichText::new(pl.label()).size(11.5)).on_hover_text(tip).clicked()
                        && st.placement != pl
                    {
                        set(app, json!({"placement": pl.id()}));
                    }
                }
                let mut y = st.position;
                let r = ui
                    .add(egui::Slider::new(&mut y, 0.05..=0.98).show_value(false))
                    .on_hover_text(tl!("How far down the frame (share of its height)"));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    set(app, json!({"position": (y * 100.0).round() / 100.0}));
                }
            });
            ui.end_row();
            ui.label(RichText::new(tl!("Word highlight")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut on = st.highlight == Highlight::Word;
                let ok = st.mode == Mode::PopOn;
                let r = ui.add_enabled(ok, egui::Checkbox::new(&mut on, RichText::new(tl!("Light the word being spoken")).size(11.5)));
                let r = if ok { r } else { r.on_disabled_hover_text(tl!("Word highlight is for pop-on captions")) };
                if r.changed() {
                    set(app, json!({"highlight": if on { "word" } else { "none" }}));
                }
                color_button(app, ui, "highlightColor", &st.highlight_color, tl!("Highlight colour"));
            });
            ui.end_row();
            ui.label(RichText::new(tl!("Type")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut font = st.font.clone().unwrap_or_default();
                let r = ui.add(egui::TextEdit::singleline(&mut font).hint_text("Inter").desired_width(90.0).id(ui.id().with("caption-font")));
                if r.lost_focus() && font.trim() != st.font.clone().unwrap_or_default() {
                    let f = font.trim();
                    set(app, json!({"font": if f.is_empty() { json!(null) } else { json!(f) }}));
                }
                let mut size = st.size * 100.0;
                let r = ui
                    .add(egui::DragValue::new(&mut size).range(1.5..=12.0).speed(0.05).suffix(" %").max_decimals(1))
                    .on_hover_text(tl!("Text size: share of the frame's height"));
                if r.drag_stopped() || r.lost_focus() {
                    set(app, json!({"size": (size / 100.0 * 1000.0).round() / 1000.0}));
                }
                color_button(app, ui, "color", &st.color, tl!("Text colour"));
            });
            ui.end_row();
            ui.label(RichText::new(tl!("Plate")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut plate = st.plate;
                if ui.checkbox(&mut plate, RichText::new(tl!("A plate behind the text")).size(11.5)).changed() {
                    set(app, json!({"plate": plate}));
                }
                color_button(app, ui, "plateColor", &st.plate_color, tl!("Plate colour"));
            });
            ui.end_row();
            ui.label(RichText::new(tl!("Reading speed")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut cps = st.max_cps;
                let r = ui
                    .add(egui::DragValue::new(&mut cps).range(8.0..=30.0).speed(0.1).suffix(" cps").max_decimals(0))
                    .on_hover_text(tl!("The most characters a second a cue may ask a viewer to read"));
                if r.drag_stopped() || r.lost_focus() {
                    set(app, json!({"maxCps": cps.round()}));
                }
                if fast > 0 {
                    ui.label(
                        RichText::new(format!("{fast} {}", if fast == 1 { tl!("cue too fast") } else { tl!("cues too fast") }))
                            .size(11.0)
                            .color(t.warning),
                    )
                    .on_hover_text(tl!("Shown amber on the Captions track: lengthen them, split them, or slow the line"));
                } else if !cues.is_empty() {
                    ui.label(RichText::new(tl!("every cue reads comfortably")).size(11.0).color(t.text_dim));
                }
            });
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(edited > 0, egui::Button::new(RichText::new(tl!("Re-flow all")).size(11.5)))
                .on_hover_text(tl!("Drop every hand edit: the cues flow from the lines again"))
                .clicked()
            {
                cmd(app, "narration.caption.reflow", json!({}));
            }
            for (label, fmt, words) in [("SRT…", "srt", false), ("WebVTT…", "vtt", false), (tl!("WebVTT with word timing…"), "vtt", true)] {
                if ui
                    .add_enabled(!cues.is_empty(), egui::Button::new(RichText::new(label).size(11.5)))
                    .on_hover_text(tl!("Save the captions as a subtitle file at their exact times"))
                    .clicked()
                {
                    let name =
                        format!("{}.{fmt}", app.script.timeline.name.trim().to_string().chars().filter(|c| !"/\\:".contains(*c)).collect::<String>());
                    let pick = crate::FilePick {
                        name: if name.len() > 4 { name } else { format!("captions.{fmt}") },
                        filters: vec![(if fmt == "srt" { "SubRip" } else { "WebVTT" }, if fmt == "srt" { &["srt"] } else { &["vtt"] })],
                        ..Default::default()
                    };
                    if let Some(path) = app.services.pick_save.as_mut().and_then(|f| f(&pick)) {
                        match app.run("narration.caption.export", json!({"path": path, "format": fmt, "words": words})) {
                            Ok(_) => app.status(format!("{} {path}", tl!("Saved captions to"))),
                            Err(e) => app.status(e),
                        }
                    }
                }
            }
        });
    });
}

/// A colour swatch that opens a picker; the colour is kept when the picker closes.
fn color_button(app: &mut SplinxApp, ui: &mut Ui, key: &str, hex: &str, tip: &str) {
    let mut c = splinx_color::Color::from_hex(hex)
        .map(|c| {
            let [r, g, b, _] = c.to_rgba8(1.0);
            Color32::from_rgb(r, g, b)
        })
        .unwrap_or(Color32::WHITE);
    let r = egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).on_hover_text(tip);
    if r.changed() {
        let v = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
        cmd(app, "narration.caption.style", json!({key: v}));
    }
}

/// Pronunciation: the respellings in force (this document's first, then the global ones), each with a button that
/// reads it aloud; a row to add one.
fn pronunciation_section(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    app.narration.lexicon.ensure();
    let doc = asm.narration.lexicon.clone();
    let global = app.narration.lexicon.entries.clone();
    let top = ui.cursor().min;
    section_title(ui, tl!("PRONUNCIATION"), tl!("· how words are read; captions keep them as written"), t);
    if app.narration.view.show.as_deref() == Some("pronunciation") {
        app.narration.view.show = None;
        ui.scroll_to_rect(Rect::from_min_size(top, vec2(10.0, 200.0)), Some(egui::Align::TOP));
    }
    egui::Frame::NONE.fill(t.panel_darker).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut remove: Option<(String, bool)> = None;
        let mut hear: Option<String> = None;
        let count = |e: &splinx_doc::narration::Respelling| {
            asm.narration.lines.iter().map(|l| l.text.split_whitespace().filter(|w| super::lexicon::applies(e, w)).count()).sum::<usize>()
        };
        if doc.is_empty() && global.is_empty() {
            ui.label(RichText::new(tl!("Maths is read aloud already (ᾱ as “alpha bar”, x² as “x squared”). Add a word the voice gets wrong: DDPM → “D D P M”.")).size(11.0).color(t.text_dim));
        }
        for (e, is_global) in doc.iter().map(|e| (e, false)).chain(global.iter().map(|e| (e, true))) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&e.written).font(theme::mono(11.5)).color(t.text_strong));
                ui.label(RichText::new("→").size(11.0).color(t.text_dim));
                if let Some(said) = &e.spoken {
                    ui.label(RichText::new(format!("“{said}”")).size(11.5).color(t.text));
                }
                if let Some(ipa) = &e.ipa {
                    ui.label(RichText::new(format!("/{ipa}/")).size(10.5).color(t.text_dim)).on_hover_text(tl!("Phonemes for the neural voice"));
                }
                if e.source.as_deref() == Some("recording") {
                    ui.label(RichText::new(tl!("recorded")).size(10.0).color(t.text_dim))
                        .on_hover_text(e.file.clone().unwrap_or_default());
                }
                if !e.kind.is_empty() && e.kind != "word" {
                    ui.label(RichText::new(&e.kind).size(10.0).color(t.text_dim));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text(tl!("Remove")).clicked() {
                        remove = Some((e.written.clone(), is_global));
                    }
                    let busy = app.narration.preview_want.is_some();
                    if play_round(ui, ("lex-hear", &e.written, is_global), busy, t.track_voice, t).on_hover_text(tl!("Hear it")).clicked() {
                        hear = Some(e.written.clone());
                    }
                    let n = count(e);
                    let scope = if is_global { tl!("all documents") } else { tl!("this document") };
                    ui.label(RichText::new(format!("{scope} · {n} {}", if n == 1 { tl!("use") } else { tl!("uses") })).size(10.0).color(t.text_dim))
                        .on_hover_text(tl!("Words in the lines it changes (underlined in a selected line)"));
                });
            });
        }
        if let Some((w, g)) = remove {
            let p = json!({"written": w, "scope": if g { "global" } else { "document" }});
            if let Err(e) = super::run(app, "narration.lexicon.remove", p) {
                app.status(e);
            }
        }
        if let Some(w) = hear {
            super::test_speak(app, &w, None);
        }
        ui.add_space(4.0);
        // a new entry
        let focus = std::mem::take(&mut app.narration.lex_draft.focus);
        ui.horizontal(|ui| {
            let d = &mut app.narration.lex_draft;
            let wr = ui.add(egui::TextEdit::singleline(&mut d.written).hint_text(tl!("written")).desired_width(80.0).font(theme::mono(11.5)));
            if focus {
                ui.scroll_to_rect(wr.rect, Some(egui::Align::Center));
            }
            ui.label(RichText::new("→").size(11.0).color(t.text_dim));
            let sr = ui.add(egui::TextEdit::singleline(&mut d.spoken).hint_text(tl!("how it is said")).desired_width(110.0));
            if focus {
                sr.request_focus();
            }
            egui::ComboBox::from_id_salt("lex-kind").width(64.0).selected_text(RichText::new(&d.kind).size(11.0)).show_ui(ui, |ui| {
                for k in ["word", "regex", "latex"] {
                    ui.selectable_value(&mut d.kind, k.to_string(), k);
                }
            });
            ui.checkbox(&mut d.global, RichText::new(tl!("all documents")).size(11.0)).on_hover_text(tl!("Keep it for every document (else this one only)"));
            let ready = !d.written.trim().is_empty() && !d.spoken.trim().is_empty();
            let enter = sr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(ready, egui::Button::new(RichText::new(tl!("Add")).size(11.5))).clicked() || (enter && ready) {
                let p = json!({"written": d.written.trim(), "spoken": d.spoken.trim(), "kind": d.kind, "scope": if d.global { "global" } else { "document" }});
                let written = d.written.trim().to_string();
                match super::run(app, "narration.lexicon.add", p) {
                    Ok(_) => {
                        app.narration.lex_draft.written.clear();
                        app.narration.lex_draft.spoken.clear();
                        super::test_speak(app, &written, None);
                    }
                    Err(e) => app.status(e),
                }
            }
            let d = &app.narration.lex_draft;
            let can_record = !d.written.trim().is_empty() && app.narration.learn.learn.is_none() && d.kind == "word";
            let rec = egui::Button::new(RichText::new(format!("● {}", tl!("Record"))).size(11.5));
            if ui
                .add_enabled(can_record, rec)
                .on_hover_text(tl!("Say the word: its phonemes are learned from your voice, for every neural voice"))
                .on_disabled_hover_text(tl!("Type the word as written first"))
                .clicked()
            {
                let p = json!({"written": d.written.trim(), "scope": if d.global { "global" } else { "document" }});
                if let Err(e) = super::run(app, "narration.lexicon.record", p) {
                    app.status(e);
                }
            }
            beta_pill(ui, t);
        });
        learn_card(app, ui, t);
    });
}

/// A small "Beta" pill: learning a word from a recording is still being improved.
fn beta_pill(ui: &mut Ui, t: &Tokens) {
    egui::Frame::NONE
        .fill(t.accent.gamma_multiply(0.14))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| ui.label(RichText::new(tl!("Beta")).size(9.5).strong().color(t.accent)))
        .response
        .on_hover_text(tl!(
            "Beta: the readings offered can be off, above all with a headset microphone; pick by ear, say it again or type how it sounds"
        ));
}

/// The word being learned from a recording: the level while listening, a spinner while recognising, then the
/// readings to choose from (each to hear), the phonemes (editable), a respelling box, the recording to compare and
/// another take.
fn learn_card(app: &mut SplinxApp, ui: &mut Ui, t: &Tokens) {
    use super::pronounce::Stage;
    if let Some(e) = app.narration.learn.error.clone().filter(|_| app.narration.learn.learn.is_none()) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(e).size(11.0).color(t.warning));
            if ui.small_button("×").on_hover_text(tl!("Dismiss")).clicked() {
                app.narration.learn.error = None;
            }
        });
    }
    let Some(l) = app.narration.learn.learn.as_ref() else { return };
    let written = l.written.clone();
    /// The stage, copied out so the card can change the learning.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    enum View {
        Listening(f32),
        Recognising,
        Review(Option<String>, f64, Vec<super::pronounce::Choice>, usize, bool),
    }
    let view = match &l.stage {
        Stage::Recording { levels, .. } => View::Listening(levels.last().copied().unwrap_or(0.0)),
        #[cfg(not(target_arch = "wasm32"))]
        Stage::Recognising { .. } => View::Recognising,
        Stage::Review(h) => View::Review(h.default.clone(), h.seconds, h.choices.clone(), l.takes.len() + 1, {
            #[cfg(not(target_arch = "wasm32"))]
            {
                l.respelling.is_some()
            }
            #[cfg(target_arch = "wasm32")]
            false
        }),
    };
    let mut act: Option<(&str, serde_json::Value)> = None;
    ui.add_space(6.0);
    egui::Frame::NONE.fill(t.panel).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        match view {
            View::Listening(level) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").size(12.0).color(Color32::from_rgb(226, 86, 86)));
                    ui.label(RichText::new(format!("{} “{written}”", tl!("Say"))).size(12.0).color(t.text_strong));
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 8.0), Sense::hover());
                    let x = r.left() + r.width() * ((splinx_audio::db(level) + 60.0) / 60.0).clamp(0.0, 1.0);
                    ui.painter().rect_filled(r, CornerRadius::same(4), t.text_dim.gamma_multiply(0.15));
                    ui.painter().rect_filled(Rect::from_min_max(r.min, pos2(x, r.bottom())), CornerRadius::same(4), t.track_voice);
                    if ui.button(RichText::new(tl!("Stop")).size(11.5)).on_hover_text(tl!("It stops by itself after the word")).clicked() {
                        act = Some(("narration.lexicon.stop", json!({})));
                    }
                    if ui.small_button("×").on_hover_text(tl!("Discard")).clicked() {
                        act = Some(("narration.lexicon.discard", json!({})));
                    }
                });
            }
            View::Recognising => {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    spinner(ui, r.center(), 6.0, t.text_dim);
                    ui.label(RichText::new(format!("{} “{written}”…", tl!("Listening to"))).size(11.5).color(t.text));
                    ui.label(RichText::new(tl!("(the first time, the recogniser downloads once, 318 MB)")).size(10.5).color(t.text_dim));
                });
            }
            View::Review(default, seconds, choices, takes, respelling) => {
                let current = app.narration.learn.learn.as_ref().map(|l| l.ipa.clone()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&written).font(theme::mono(11.5)).color(t.text_strong));
                    ui.label(RichText::new(tl!("sounds like")).size(11.0).color(t.text_dim));
                    if seconds > 0.0 {
                        ui.label(RichText::new(format!("· {seconds:.2} s")).size(10.5).color(t.text_dim));
                    }
                    if takes > 1 {
                        ui.label(RichText::new(format!("· {takes} {}", tl!("takes"))).size(10.5).color(t.text_dim));
                    }
                });
                // the readings to choose from, the best first: pick by ear
                for (i, c) in choices.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let on = c.ipa == current;
                        // the proportional face has the IPA letters and stress marks the mono one lacks
                        let text = RichText::new(format!("{} /{}/", if on { "◉" } else { "○" }, c.ipa))
                            .font(FontId::proportional(12.5))
                            .color(if on { t.text_strong } else { t.text });
                        if ui.selectable_label(on, text).on_hover_text(tl!("Use this reading")).clicked() {
                            act = Some(("narration.lexicon.review", json!({"choose": i})));
                        }
                        ui.label(RichText::new(tl!(c.label())).size(10.5).color(t.text_dim));
                        if ui.small_button("▶").on_hover_text(tl!("Hear the voice say it this way")).clicked() {
                            act = Some(("narration.lexicon.review", json!({"play": "voice", "choice": i})));
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tl!("Phonemes")).size(10.5).color(t.text_dim));
                    let mut ipa = current.clone();
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut ipa).desired_width(150.0).font(FontId::proportional(12.5)))
                        .on_hover_text(tl!("The phonemes to keep; edit them if a sound is off"));
                    if edit.changed()
                        && let Some(l) = app.narration.learn.learn.as_mut()
                    {
                        l.ipa = ipa;
                    }
                    if ui.small_button("▶").on_hover_text(tl!("The narrator's voice with these phonemes")).clicked() {
                        act = Some(("narration.lexicon.review", json!({"play": "voice"})));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tl!("Type how it sounds")).size(10.5).color(t.text_dim));
                    let mut text = app.narration.learn.learn.as_ref().map(|l| l.respell.clone()).unwrap_or_default();
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut text).desired_width(110.0).hint_text("sequel").font(FontId::proportional(12.0)))
                        .on_hover_text(tl!("Spell it the way it sounds, in ordinary words; Enter turns it into phonemes"));
                    if edit.changed()
                        && let Some(l) = app.narration.learn.learn.as_mut()
                    {
                        l.respell = text.clone();
                    }
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if respelling {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        spinner(ui, r.center(), 5.0, t.text_dim);
                    } else if (ui.add_enabled(!text.trim().is_empty(), egui::Button::new(RichText::new(tl!("Use")).size(11.0))).clicked() || enter)
                        && !text.trim().is_empty()
                    {
                        act = Some(("narration.lexicon.review", json!({"respell": text})));
                    }
                });
                if let Some(d) = default.filter(|d| !choices.iter().any(|c| &c.ipa == d)) {
                    ui.label(RichText::new(format!("{} /{d}/", tl!("the voice by default:"))).size(10.5).color(t.text_dim));
                }
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(format!("▶ {}", tl!("Recording"))).size(11.5)).on_hover_text(tl!("Your recording")).clicked() {
                        act = Some(("narration.lexicon.review", json!({"play": "recording"})));
                    }
                    if ui
                        .button(RichText::new(tl!("Say it again")).size(11.5))
                        .on_hover_text(tl!("Record another take; the readings are ranked on all takes together"))
                        .clicked()
                    {
                        let scope = if app.narration.learn.learn.as_ref().is_some_and(|l| l.global) { "global" } else { "document" };
                        act = Some(("narration.lexicon.record", json!({"written": written, "scope": scope, "again": true})));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text(tl!("Discard")).clicked() {
                            act = Some(("narration.lexicon.discard", json!({})));
                        }
                        if ui.button(RichText::new(tl!("Keep")).size(11.5).strong()).on_hover_text(tl!("Add it to the pronunciations")).clicked() {
                            act = Some(("narration.lexicon.keep", json!({})));
                        }
                    });
                });
            }
        }
    });
    if let Some((id, p)) = act {
        match super::run(app, id, p) {
            Ok(_) if id == "narration.lexicon.keep" => app.narration.lex_draft.written.clear(),
            Ok(_) => {}
            Err(e) => app.status(e),
        }
    }
}

/// Mix: the microphone, the music ducked under the voice, voice clips evened out, and the loudness target.
fn mix_section(app: &mut SplinxApp, ui: &mut Ui, asm: &Assembly, t: &Tokens) {
    let m = asm.narration.mix.clone();
    let top = ui.cursor().min;
    let note = match app.narration.audio.mix_loudness.filter(|l| l.integrated.is_finite()) {
        Some(l) => format!("· {} {} LUFS", tl!("mix at"), super::tracks::lufs_text(l.integrated + app.narration.audio.master_db)),
        None => String::new(),
    };
    section_title(ui, tl!("MIX AND LOUDNESS"), &note, t);
    if app.narration.view.show.as_deref() == Some("mix") {
        app.narration.view.show = None;
        ui.scroll_to_rect(Rect::from_min_size(top, vec2(10.0, 300.0)), Some(egui::Align::TOP));
    }
    let set = |app: &mut SplinxApp, p: serde_json::Value| cmd(app, "narration.mix", p);
    egui::Frame::NONE.fill(t.panel_darker).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("narration-mix").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
            // the microphone
            ui.label(RichText::new(tl!("Microphone")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let (all, default) = super::record::inputs(app);
                let shown = app
                    .narration
                    .record
                    .device
                    .clone()
                    .or_else(|| default.clone().map(|d| format!("{} ({d})", tl!("Default"))))
                    .unwrap_or_else(|| tl!("Default").to_string());
                egui::ComboBox::from_id_salt("narration-input").width(190.0).selected_text(RichText::new(shown).size(11.5)).show_ui(ui, |ui| {
                    if ui.selectable_label(app.narration.record.device.is_none(), tl!("Default")).clicked() {
                        app.narration.record.device = None;
                    }
                    for name in &all {
                        if ui.selectable_label(app.narration.record.device.as_deref() == Some(name.as_str()), name).clicked() {
                            app.narration.record.device = Some(name.clone());
                        }
                    }
                });
                let mut count = !app.narration.record.no_count_in;
                if ui.checkbox(&mut count, RichText::new(tl!("Count in")).size(11.5)).on_hover_text(tl!("3, 2, 1 before recording starts")).changed()
                {
                    app.narration.record.no_count_in = !count;
                }
            });
            ui.end_row();
            // ducking
            ui.label(RichText::new(tl!("Ducking")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut on = m.duck.on;
                if ui.checkbox(&mut on, RichText::new(tl!("Lower the music under the voice")).size(11.5)).changed() {
                    set(app, json!({"duck": {"on": on}}));
                }
            });
            ui.end_row();
            ui.label("");
            ui.add_enabled_ui(m.duck.on, |ui| {
                ui.horizontal(|ui| {
                    let mut d = m.duck.depth;
                    let r = ui
                        .add(egui::DragValue::new(&mut d).range(0.0..=30.0).speed(0.2).prefix("−").suffix(" dB").max_decimals(1))
                        .on_hover_text(tl!("How far the music goes down while the voice speaks"));
                    if r.drag_stopped() || r.lost_focus() {
                        set(app, json!({"duck": {"depth": d}}));
                    }
                    let mut a = m.duck.attack * 1000.0;
                    let r = ui
                        .add(egui::DragValue::new(&mut a).range(0.0..=2000.0).speed(2.0).suffix(" ms").prefix(format!("{} ", tl!("down"))))
                        .on_hover_text(tl!("Attack: how fast it goes down"));
                    if r.drag_stopped() || r.lost_focus() {
                        set(app, json!({"duck": {"attack": a / 1000.0}}));
                    }
                    let mut rl = m.duck.release * 1000.0;
                    let r = ui
                        .add(egui::DragValue::new(&mut rl).range(0.0..=5000.0).speed(5.0).suffix(" ms").prefix(format!("{} ", tl!("up"))))
                        .on_hover_text(tl!("Release: how slowly it comes back"));
                    if r.drag_stopped() || r.lost_focus() {
                        set(app, json!({"duck": {"release": rl / 1000.0}}));
                    }
                    let mut la = m.duck.lookahead * 1000.0;
                    let r = ui
                        .add(egui::DragValue::new(&mut la).range(0.0..=1000.0).speed(2.0).suffix(" ms").prefix(format!("{} ", tl!("ahead"))))
                        .on_hover_text(tl!("Look-ahead: it starts down this long before the voice"));
                    if r.drag_stopped() || r.lost_focus() {
                        set(app, json!({"duck": {"lookahead": la / 1000.0}}));
                    }
                });
            });
            ui.end_row();
            // the voice evened out
            ui.label(RichText::new(tl!("Voice")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let mut on = m.normalize;
                if ui
                    .checkbox(&mut on, RichText::new(tl!("Even out every line at")).size(11.5))
                    .on_hover_text(tl!("Bring each voice clip to the same loudness, so takes and voices match"))
                    .changed()
                {
                    set(app, json!({"normalize": on}));
                }
                let mut v = m.speech;
                let r = ui.add_enabled(m.normalize, egui::DragValue::new(&mut v).range(-40.0..=-6.0).speed(0.1).suffix(" LUFS").max_decimals(1));
                if r.drag_stopped() || r.lost_focus() {
                    set(app, json!({"speech": v}));
                }
            });
            ui.end_row();
            // the loudness target
            ui.label(RichText::new(tl!("Loudness")).size(11.5).color(t.text_dim));
            ui.horizontal(|ui| {
                let label = |v: f64| {
                    splinx_doc::mix::TARGETS
                        .iter()
                        .find(|x| (x.0 - v).abs() < 1e-6)
                        .map_or_else(|| format!("{v:.0} LUFS"), |x| format!("{:.0} LUFS · {}", x.0, x.1))
                };
                egui::ComboBox::from_id_salt("narration-target").width(220.0).selected_text(RichText::new(label(m.target)).size(11.5)).show_ui(
                    ui,
                    |ui| {
                        for (v, _) in splinx_doc::mix::TARGETS {
                            if ui.selectable_label((m.target - v).abs() < 1e-6, label(*v)).clicked() {
                                set(app, json!({"target": v}));
                            }
                        }
                    },
                );
                ui.label(RichText::new(format!("{} {:.0} dBTP", tl!("peaks under"), m.ceiling)).size(11.0).color(t.text_dim))
                    .on_hover_text(tl!("Exports keep the true peak under this ceiling"));
            });
            ui.end_row();
            ui.label("");
            ui.horizontal(|ui| match app.narration.audio.mix_loudness {
                Some(l) => {
                    let tp = l.true_peak + app.narration.audio.master_db;
                    ui.label(
                        RichText::new(format!(
                            "{} {} LUFS · {} {:.1} dBTP · {} {:+.1} dB",
                            tl!("Mix"),
                            super::tracks::lufs_text(l.integrated + app.narration.audio.master_db),
                            tl!("true peak"),
                            tp,
                            tl!("gain"),
                            app.narration.audio.master_db
                        ))
                        .font(theme::mono(10.5))
                        .color(t.text_dim),
                    );
                }
                None if app.narration.audio.measuring() => {
                    ui.label(RichText::new(tl!("Measuring the mix…")).size(11.0).color(t.text_dim));
                }
                None => {}
            });
            ui.end_row();
        });
        ui.add_space(4.0);
        if ui
            .button(RichText::new(tl!("Export stems…")).size(11.5))
            .on_hover_text(tl!("Voice, effects, music and the mix as separate WAV files, aligned and of equal length"))
            .clicked()
        {
            let pick = crate::FilePick { name: "stems".into(), ..Default::default() };
            if let Some(path) = app.services.pick_save.as_mut().and_then(|f| f(&pick)) {
                if let Err(e) = super::render::write_stems(app, &path) {
                    app.status(e);
                } else {
                    app.status(format!("{} {path}", tl!("Writing stems to")));
                }
            }
        }
    });
}

/// Sound effects: the built-in library (placed at the playhead) and the user's own files.
fn effects_section(app: &mut SplinxApp, ui: &mut Ui, t: &Tokens) {
    section_title(ui, tl!("SOUND EFFECTS"), tl!("· placed at the playhead on the Sound track"), t);
    egui::Frame::NONE.fill(t.panel_darker).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut add: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (id, label, what) in splinx_audio::sfx::LIBRARY {
                let r = chip(ui, ("sfx", *id), label, t.track_sound, t)
                    .on_hover_text(format!("{what} · {:.1} s", splinx_audio::sfx::seconds(id).unwrap_or(0.0)));
                if r.clicked() {
                    add = Some(format!("builtin:{id}"));
                }
            }
            if chip(ui, "sfx-file", tl!("Your own file…"), t.text_dim, t).clicked() {
                let pick = crate::FilePick { filters: vec![("Sound", &["wav", "aif", "aiff", "mp3", "m4a", "flac"])], ..Default::default() };
                add = app.services.pick_open.as_mut().and_then(|f| f(&pick));
            }
        });
        if let Some(sound) = add {
            let at = (super::playhead(app) * 1000.0).round() / 1000.0;
            match super::run(app, "narration.effect.add", json!({"sound": sound, "start": at})) {
                Ok(v) => {
                    if let Some(id) = v.get("id").and_then(serde_json::Value::as_u64) {
                        super::select(app, Some(Source::Effect(id)));
                    }
                }
                Err(e) => app.status(e),
            }
        }
    });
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
