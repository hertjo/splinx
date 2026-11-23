//! The audio tracks under the canvas: the animation's scenes and segments, then the Narration, Sound, Music and
//! Captions lanes on one time axis, with a ruler in seconds and frames, a playhead across them all, and a level meter.
//!
//! Each clip is a rounded block in its track's colour with its waveform drawn from the peaks pyramid
//! ([`splinx_audio::peaks`]) one physical pixel column at a time: the peak envelope mirrored about the lane's middle
//! and the RMS inside it, each as high as $(|a| / P)^{0.6}$ of the lane with $P$ the clip's own peak
//! ([`wave_height`]), so syllables, stresses and pauses show. Pinned lines show a connector to their
//! segment; a line longer than its segment shows the overflow hatched with a marker that offers "Extend segment" or
//! "Speed up line".
//!
//! Click or drag the ruler to move the playhead (a short snippet plays while dragging); Shift-drag it to set a loop
//! range, double-click it to clear the range. Drag a line of the Narration panel to retime it (Alt: slip it within
//! its segment); a pinned line drags its segment along. Cmd/Ctrl + scroll zooms around the pointer, scrolling pans.
//!
//! Zoomed in, a spoken clip shows its words as faint ticks (and, with room, their labels) where each is said; the
//! word being spoken is lit while playing, and a line anchored on a word marks it. The Captions lane shows each cue
//! with its reading speed (amber when over the limit) and a mark when edited by hand: drag a cue's edges to retime
//! it, double-click to edit its text, right-click to split it at a word, merge it with the next or re-flow the line.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};
use splinx_audio::mix::Track;
use splinx_doc::narration::PinKind;

use super::assemble::{Assembly, Clip, Source, Status};
use super::audio::Key;
use crate::SplinxApp;
use crate::theme::{self, Tokens};

pub const DEFAULT_HEIGHT: f32 = 300.0;
pub const MIN_HEIGHT: f32 = 120.0;
pub const MAX_HEIGHT: f32 = 640.0;
/// Points per second.
pub const MIN_ZOOM: f64 = 0.5;
pub const MAX_ZOOM: f64 = 4000.0;
const HEAD_W: f32 = 200.0;
const BAR_H: f32 = 38.0;
/// The ruler: time labels above, chapter flags below them, ticks at the bottom.
const RULER_H: f32 = 36.0;
const SPANS_H: f32 = 40.0;
/// Narration, sound, music, captions.
const LANE_H: [f32; 4] = [68.0, 46.0, 46.0, 36.0];
/// Edge handles of a cue (points).
const EDGE: f32 = 5.0;
const FOLDED_H: f32 = 20.0;
/// Snapping reach (points).
const SNAP: f32 = 8.0;

/// A drag under way.
#[derive(Clone, Debug)]
pub enum Drag {
    /// A line (or a sound effect) being moved: grabbed `grab` seconds after its start, now starting at `start`.
    Clip { id: u64, grab: f64, start: f64, slip: bool, snapped: Option<f64>, effect: bool },
    /// A point of a gain envelope (`target` as narration.envelope takes it), now at `t` (its own seconds) and `db`.
    Env { target: String, index: usize, t: f64, db: f64 },
    /// A named chapter being moved, now at `t`.
    Chapter { id: u64, t: f64 },
    /// A clip's fade handle (`end`: the fade out), now `secs` long.
    Fade { target: String, end: bool, secs: f64 },
    /// The playhead.
    Scrub,
    /// A loop range from `from`.
    Loop { from: f64 },
    /// A caption cue's edge: the line's cue `index`, its start (or `end`), now at `t`.
    CueEdge { source: Source, index: usize, end: bool, t: f64 },
}

/// A track's colour.
pub fn color(t: &Tokens, track: Track) -> Color32 {
    match track {
        Track::Narration => t.track_voice,
        Track::Sound => t.track_sound,
        Track::Music => t.track_music,
    }
}

/// Is the tracks view shown?
pub fn visible(app: &SplinxApp) -> bool {
    app.narration.view.open && (app.script.timeline.ready() || !app.narration.asm.clips.is_empty())
}

/// `0:12.40` (or `1:02:03.00`).
pub fn clock(s: f64) -> String {
    let s = if s.is_finite() { s.max(0.0) } else { 0.0 };
    let cs = (s * 100.0).round() as u64;
    let (h, m, sec, c) = (cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100);
    if h > 0 { format!("{h}:{m:02}:{sec:02}.{c:02}") } else { format!("{m}:{sec:02}.{c:02}") }
}

/// The ruler's step (seconds between labels) for `zoom` points a second: labels at least ~70 points apart.
fn ruler_step(zoom: f64) -> (f64, f64) {
    const STEPS: [f64; 13] = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
    let major = STEPS.iter().copied().find(|s| s * zoom >= 70.0).unwrap_or(600.0);
    let minor = match major {
        m if m <= 0.2 => m / 2.0,
        m if (m - 0.5).abs() < 1e-9 => 0.1,
        m if (m - 15.0).abs() < 1e-9 => 5.0,
        m if (m - 30.0).abs() < 1e-9 => 10.0,
        m => m / 5.0,
    };
    (major, minor)
}

/// A waveform's height for amplitude `a` of a clip whose peak is `peak`: $h = (|a| / P)^{0.6}$ (0 … 1). Relative
/// to the clip's own peak, so a quiet take fills its lane too; the power below 1 lifts quiet parts without the
/// flattening of a decibel scale, so syllables, stresses and pauses keep their shapes.
pub fn wave_height(a: f32, peak: f32) -> f32 {
    if peak <= 0.0 || !a.is_finite() {
        return 0.0;
    }
    (a.abs() / peak).clamp(0.0, 1.0).powf(0.6)
}

/// The decibel scale the level meter reads on: 0 at −54 dB, 1 at full scale.
fn level(a: f32) -> f32 {
    ((splinx_audio::db(a) + 54.0) / 54.0).clamp(0.0, 1.0)
}

/// Lay out and draw the tracks under the canvas.
pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    if !visible(app) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let h = app.narration.view.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
    let panel = egui::Panel::bottom("narration-tracks")
        .resizable(true)
        .default_size(h)
        .size_range(MIN_HEIGHT..=MAX_HEIGHT)
        .frame(egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            body(app, ui, rect);
            ui.allocate_rect(rect, Sense::hover());
        });
    app.narration.view.height = panel.response.rect.height();
}

/// The whole view in `rect` (also what the headless tests draw).
pub fn body(app: &mut SplinxApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    // Delete (or Backspace) removes a selected sound effect
    if let Some(Source::Effect(id)) = app.narration.view.selected
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
    {
        app.narration.view.selected = None;
        if let Err(e) = super::run(app, "narration.effect.remove", json!({"id": id})) {
            app.status(e);
        }
    }
    let mut asm = app.narration.asm.clone();
    // a keyframe animation longer than its sounds: the tracks run to its end
    let length = super::length(app);
    if asm.length < length {
        std::sync::Arc::make_mut(&mut asm).length = length;
    }
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), BAR_H));
    let lanes_x = rect.left() + HEAD_W;
    let area = Rect::from_min_max(pos2(lanes_x, bar.bottom()), rect.max);
    if app.narration.view.fit && area.width() > 40.0 {
        let len = asm.length.max(1.0);
        app.narration.view.zoom = ((f64::from(area.width()) - 24.0) / len).clamp(MIN_ZOOM, MAX_ZOOM);
        app.narration.view.scroll = 0.0;
        app.narration.view.fit = false;
    }
    header_bar(app, ui, bar, &asm, &t);
    // the left column of headers, the lanes on the right
    let heads = Rect::from_min_max(pos2(rect.left(), bar.bottom()), pos2(lanes_x, rect.bottom()));
    ui.painter().rect_filled(heads, 0.0, t.panel_darker);
    ui.painter().line_segment([pos2(lanes_x - 0.5, bar.bottom()), pos2(lanes_x - 0.5, rect.bottom())], Stroke::new(1.0, t.divider));
    ui.painter().line_segment([pos2(rect.left(), bar.bottom() - 0.5), pos2(rect.right(), bar.bottom() - 0.5)], Stroke::new(1.0, t.divider));
    let ruler = Rect::from_min_max(pos2(lanes_x, bar.bottom()), pos2(rect.right(), bar.bottom() + RULER_H));
    // under the ruler the spans and lanes scroll vertically when the panel is shorter than they are
    let region = Rect::from_min_max(pos2(rect.left(), ruler.bottom()), rect.max);
    let heights: Vec<f32> = (0..4).map(|i| if app.narration.view.collapsed[i] { FOLDED_H } else { LANE_H[i] }).collect();
    let total = SPANS_H + heights.iter().sum::<f32>();
    let vmax = (total - region.height()).max(0.0);
    app.narration.view.vscroll = app.narration.view.vscroll.clamp(0.0, vmax);
    let mut y = ruler.bottom() - app.narration.view.vscroll;
    let spans = Rect::from_min_max(pos2(lanes_x, y), pos2(rect.right(), y + SPANS_H));
    y = spans.bottom();
    let mut lanes = [Rect::NOTHING; 4];
    for (i, lane) in lanes.iter_mut().enumerate() {
        *lane = Rect::from_min_max(pos2(lanes_x, y), pos2(rect.right(), y + heights[i]));
        y += heights[i];
    }
    let content = Rect::from_min_max(pos2(lanes_x, ruler.top()), pos2(rect.right(), rect.bottom()));
    navigate(app, ui, Rect::from_min_max(pos2(rect.left(), ruler.top()), rect.max), lanes_x, vmax, &asm);
    let v = app.narration.view.clone();
    // the scrolled part draws and senses only inside its region
    let outer_clip = ui.clip_rect();
    ui.set_clip_rect(region.intersect(outer_clip));
    let x_of = |s: f64| lanes_x + ((s - v.scroll) * v.zoom) as f32;
    // alternate lane backgrounds, hairlines between lanes
    let painter = ui.painter().with_clip_rect(Rect::from_min_max(pos2(lanes_x, region.top()), region.max).intersect(outer_clip));
    for (i, lane) in lanes.iter().enumerate() {
        if lane.height() <= 0.0 {
            continue;
        }
        let fill = if i % 2 == 0 { t.panel } else { blend(t.panel, t.panel_darker, 0.45) };
        painter.rect_filled(*lane, 0.0, fill);
        painter.line_segment([pos2(rect.left(), lane.bottom() - 0.5), pos2(rect.right(), lane.bottom() - 0.5)], Stroke::new(1.0, t.divider));
    }
    painter.line_segment([pos2(rect.left(), spans.bottom() - 0.5), pos2(rect.right(), spans.bottom() - 0.5)], Stroke::new(1.0, t.divider));
    // past the end: shaded
    let end_x = x_of(asm.length);
    if end_x < content.right() {
        painter.rect_filled(Rect::from_min_max(pos2(end_x.max(content.left()), spans.top()), content.max), 0.0, t.panel_darker.gamma_multiply(0.6));
    }
    // the loop range across the lanes
    if let Some((a, b)) = v.loop_range.filter(|_| app.script.timeline.looping) {
        let r = Rect::from_min_max(pos2(x_of(a), ruler.top()), pos2(x_of(b), content.bottom()));
        painter.rect_filled(r, 0.0, t.accent.gamma_multiply(0.06));
    }
    scene_lines(ui, &painter, &asm, spans, content, &x_of, &t);
    spans_lane(app, ui, spans, &asm, &t);
    for (i, track) in Track::ALL.iter().enumerate() {
        clips_lane(app, ui, lanes[i], *track, &asm, i, &t);
    }
    captions_lane(app, ui, lanes[3], &asm, &t);
    if !v.collapsed[0] {
        pins(ui, &painter, &asm, spans, lanes[0], &x_of, &t);
    }
    // track headers
    head(app, ui, Rect::from_min_max(pos2(rect.left(), spans.top()), pos2(lanes_x, spans.bottom())), Some(4), &asm, &t);
    for (i, lane) in lanes.iter().enumerate() {
        if lane.height() > 0.0 {
            head(app, ui, Rect::from_min_max(pos2(rect.left(), lane.top()), pos2(lanes_x, lane.bottom())), Some(i), &asm, &t);
        }
    }
    // a scrollbar when the lanes don't fit
    if vmax > 0.0 {
        let track = Rect::from_min_max(pos2(region.right() - 7.0, region.top() + 2.0), pos2(region.right() - 2.0, region.bottom() - 2.0));
        let h = (track.height() * region.height() / total).max(24.0);
        let top = track.top() + (track.height() - h) * (app.narration.view.vscroll / vmax);
        let thumb = Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), h));
        let resp = ui.interact(track.expand2(vec2(3.0, 0.0)), ui.id().with("tracks-vscroll"), Sense::drag());
        if resp.dragged() {
            let dy = resp.drag_delta().y;
            app.narration.view.vscroll = (app.narration.view.vscroll + dy * total / region.height()).clamp(0.0, vmax);
        }
        let c = if resp.hovered() || resp.dragged() { t.text_dim } else { t.text_disabled };
        ui.painter().rect_filled(thumb, CornerRadius::same(3), c.gamma_multiply(0.8));
    }
    ui.set_clip_rect(outer_clip);
    // the ruler and its corner stay put
    ruler_lane(app, ui, ruler, &asm, &t);
    head(app, ui, Rect::from_min_max(pos2(rect.left(), ruler.top()), pos2(lanes_x, ruler.bottom())), None, &asm, &t);
    // the playhead over everything
    let ph = super::playhead(app);
    let x = x_of(ph);
    if (content.left() - 1.0..=content.right() + 1.0).contains(&x) {
        painter.line_segment([pos2(x, ruler.top() + 6.0), pos2(x, content.bottom())], Stroke::new(1.5, t.accent));
        let tip = pos2(x, ruler.top() + 6.0);
        let head = vec![tip + vec2(-5.5, -6.0), tip + vec2(5.5, -6.0), tip + vec2(5.5, 3.0), tip + vec2(0.0, 8.0), tip + vec2(-5.5, 3.0)];
        ui.painter().with_clip_rect(content.expand2(vec2(6.0, 0.0))).add(Shape::convex_polygon(head, t.accent, Stroke::NONE));
    }
    // follow the playhead while playing
    if app.narration.audio.driving || super::is_playing(app) {
        let w = f64::from(content.width()) / v.zoom;
        if ph > v.scroll + w * 0.96 || ph < v.scroll {
            app.narration.view.scroll = (ph - w * 0.04).max(0.0);
        }
        ui.ctx().request_repaint();
    }
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Over the tracks: Cmd/Ctrl + scroll (or a pinch) zooms about the pointer, Shift + scroll (or a sideways swipe)
/// pans in time, scrolling moves the lanes up and down when they don't all fit (else it pans).
fn navigate(app: &mut SplinxApp, ui: &Ui, area: Rect, lanes_x: f32, vmax: f32, asm: &Assembly) {
    let Some(p) = ui.ctx().pointer_hover_pos().filter(|p| area.contains(*p)) else { return };
    let content = Rect::from_min_max(pos2(lanes_x, area.top()), area.max);
    let (scroll, zoom, cmd) = ui.ctx().input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.command));
    let v = &mut app.narration.view;
    let at = v.scroll + f64::from(p.x - content.left()) / v.zoom;
    let factor = if (zoom - 1.0).abs() > 1e-4 {
        f64::from(zoom)
    } else if cmd && scroll.y.abs() > 0.0 {
        (f64::from(scroll.y) * 0.01).exp()
    } else {
        1.0
    };
    if (factor - 1.0).abs() > 1e-6 {
        v.zoom = (v.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        v.scroll = (at - f64::from(p.x - content.left()) / v.zoom).max(0.0);
        return;
    }
    let shift = ui.ctx().input(|i| i.modifiers.shift);
    let vertical = scroll.y.abs() > scroll.x.abs() && !shift;
    if vertical && vmax > 0.0 && !cmd {
        v.vscroll = (v.vscroll - scroll.y).clamp(0.0, vmax);
        return;
    }
    let dx = if scroll.x.abs() > scroll.y.abs() { scroll.x } else { -scroll.y };
    if dx.abs() > 0.0 && !cmd {
        let max = (asm.length - f64::from(content.width()) / v.zoom * 0.5).max(0.0);
        v.scroll = (v.scroll - f64::from(dx) / v.zoom).clamp(0.0, max.max(v.scroll));
    }
}

/// The bar along the top: transport, time, snapping, zoom and the level meter.
fn header_bar(app: &mut SplinxApp, ui: &mut Ui, bar: Rect, asm: &Assembly, t: &Tokens) {
    let p = ui.painter().clone();
    p.rect_filled(bar, 0.0, t.panel);
    let cy = bar.center().y;
    // play / pause: a round button; it drives the script timeline when it has frames, else the document's keyframe
    // animation, and shows disabled when there is neither
    let play = Rect::from_center_size(pos2(bar.left() + 24.0, cy), vec2(26.0, 26.0));
    let plays = super::plays(app);
    let ready = plays != super::Plays::Nothing;
    let pr = ui.interact(play, ui.id().with("tracks-play"), if ready { Sense::click() } else { Sense::hover() });
    let playing = super::is_playing(app);
    let label = if playing { tl!("Pause") } else { tl!("Play") };
    pr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, label));
    let fill = if !ready {
        t.text_disabled.gamma_multiply(0.45)
    } else if pr.hovered() {
        t.accent
    } else {
        t.accent_strong
    };
    p.circle_filled(play.center(), 13.0, fill);
    let glyph = if ready { Color32::WHITE } else { t.text_disabled };
    let c = play.center();
    if playing {
        for dx in [-2.6, 2.6] {
            p.rect_filled(Rect::from_center_size(c + vec2(dx, 0.0), vec2(2.8, 10.0)), 1.0, glyph);
        }
    } else {
        p.add(Shape::convex_polygon(vec![c + vec2(-3.0, -5.5), c + vec2(5.5, 0.0), c + vec2(-3.0, 5.5)], glyph, Stroke::NONE));
    }
    let tip = if ready {
        label
    } else if app.script.timeline.recording {
        tl!("Nothing to play while the script timeline records")
    } else {
        tl!("Nothing to play: run a script with a timeline, or set keys on the Timeline")
    };
    if pr.on_hover_text(tip).clicked()
        && let Err(e) = super::toggle_play(app)
    {
        app.status(e);
    }
    // loop: the script timeline's (with its range), or the keyframe animation's own Loop
    let lp = Rect::from_center_size(pos2(play.right() + 18.0, cy), vec2(24.0, 22.0));
    let lr = ui.interact(lp, ui.id().with("tracks-loop"), if ready { Sense::click() } else { Sense::hover() });
    let anim_loop = app.session.active().and_then(|s| s.doc.animation.as_deref()).is_some_and(|a| a.looping);
    let looping = if plays == super::Plays::Keys { anim_loop } else { app.script.timeline.looping };
    if ready && (lr.hovered() || looping) {
        p.rect_filled(lp, CornerRadius::same(5), if looping { t.accent.gamma_multiply(0.14) } else { t.hover });
    }
    let icon = if !ready {
        t.text_disabled
    } else if looping {
        t.accent
    } else {
        t.text_dim
    };
    crate::icons::paint(ui, "rotate-cw", Rect::from_center_size(lp.center(), vec2(13.0, 13.0)), icon);
    let tip = match plays {
        super::Plays::Keys => tl!("Loop the animation"),
        super::Plays::Nothing => tl!("Nothing to play"),
        super::Plays::Script if app.narration.view.loop_range.is_some() => tl!("Loop the range (Shift-drag the ruler to set it)"),
        super::Plays::Script => tl!("Loop (Shift-drag the ruler for a range)"),
    };
    if lr.on_hover_text(tip).clicked() {
        match plays {
            super::Plays::Keys => crate::menus::invoke(app, "anim.settings", json!({"loop": !anim_loop})),
            super::Plays::Script => {
                let _ = app.run("script.timeline.loop", json!({}));
            }
            super::Plays::Nothing => {}
        }
    }
    // time: big clock, frame under it
    let ph = super::playhead(app);
    let tx = lp.right() + 14.0;
    let g = p.text(pos2(tx, cy - 1.0), Align2::LEFT_CENTER, clock(ph), theme::mono(15.0), t.text_strong);
    let fps = super::fps(app).max(1.0);
    let total = (asm.length * fps).round() as u64;
    let frame = ((ph * fps).floor() as u64 + 1).min(total.max(1));
    let readout = format!("{} {} {frame} / {total}", clock(ph), tl!("frame"));
    ui.interact(g, ui.id().with("tracks-time"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &readout));
    // what the controls on the right leave free: secondary readouts only where they fit
    let free = bar.right() - 372.0;
    let fg = p.layout_no_wrap(format!("{} {frame} / {total}", tl!("frame")), theme::mono(11.0), t.text_dim);
    let mut left_end = g.right();
    if g.right() + 10.0 + fg.size().x < free {
        left_end = g.right() + 10.0 + fg.size().x;
        p.galley(pos2(g.right() + 10.0, cy - fg.size().y / 2.0), fg, t.text_dim);
    }
    let speed = app.ui.script.timeline_speed;
    if plays == super::Plays::Script && (speed - 1.0).abs() > 1e-9 {
        let heard = (splinx_audio::transport::AUDIBLE_SPEEDS.0..=splinx_audio::transport::AUDIBLE_SPEEDS.1).contains(&speed);
        let label = format!("{}{}", crate::script_timeline::speed_label(speed), if heard { "" } else { " · muted" });
        let sg = p.layout_no_wrap(label, theme::mono(11.0), t.accent);
        if left_end + 14.0 + sg.size().x < free {
            let w = sg.size().x;
            p.galley(pos2(left_end + 14.0, cy - sg.size().y / 2.0), sg, t.accent);
            left_end += 14.0 + w;
        }
    }
    // right side: meter, then zoom and snap to its left
    let meter = Rect::from_min_size(pos2(bar.right() - 160.0, cy - 9.0), vec2(124.0, 18.0));
    meter_widget(app, ui, meter, t);
    let close = Rect::from_center_size(pos2(bar.right() - 18.0, cy), vec2(20.0, 20.0));
    let cr = ui.interact(close, ui.id().with("tracks-close"), Sense::click());
    if cr.hovered() {
        p.rect_filled(close, CornerRadius::same(5), t.hover);
    }
    crate::icons::paint(ui, "chevron-down", close.shrink(3.0), if cr.hovered() { t.text } else { t.text_dim });
    if cr.on_hover_text(tl!("Hide the tracks")).clicked() {
        app.narration.view.open = false;
    }
    let fit = Rect::from_center_size(pos2(meter.left() - 26.0, cy), vec2(24.0, 22.0));
    let fr = ui.interact(fit, ui.id().with("tracks-fit"), Sense::click());
    if fr.hovered() {
        p.rect_filled(fit, CornerRadius::same(5), t.hover);
    }
    crate::icons::paint(ui, "dt-fit-width", Rect::from_center_size(fit.center(), vec2(15.0, 15.0)), if fr.hovered() { t.text } else { t.text_dim });
    if fr.on_hover_text(tl!("Fit the whole timeline")).clicked() {
        app.narration.view.fit = true;
    }
    // zoom: − slider +
    let zr = Rect::from_min_max(pos2(fit.left() - 132.0, cy - 10.0), pos2(fit.left() - 8.0, cy + 10.0));
    zoom_slider(app, ui, zr, t);
    let snap = Rect::from_center_size(pos2(zr.left() - 20.0, cy), vec2(24.0, 22.0));
    let sr = ui.interact(snap, ui.id().with("tracks-snap"), Sense::click());
    let on = app.narration.view.snap;
    if on || sr.hovered() {
        p.rect_filled(snap, CornerRadius::same(5), if on { t.accent.gamma_multiply(0.14) } else { t.hover });
    }
    crate::icons::paint(ui, "dt-snap", Rect::from_center_size(snap.center(), vec2(15.0, 15.0)), if on { t.accent } else { t.text_dim });
    if sr.on_hover_text(if on { tl!("Snapping to segments: on") } else { tl!("Snapping to segments: off") }).clicked() {
        app.narration.view.snap = !on;
    }
    // loudness: while playing, momentary / short-term / integrated of what plays; stopped, the whole mix's
    let x_right = snap.left() - 14.0;
    if app.narration.speech.pending.is_empty() {
        loudness_readout(app, ui, &p, pos2(x_right, cy), left_end + 14.0, asm, t);
    }
    // making lines: a quiet note
    let making = app.narration.speech.pending.len();
    if making > 0 {
        let x = snap.left() - 16.0;
        let mg = p.layout_no_wrap(format!("{} {making}", tl!("Making narration")), egui::FontId::proportional(11.5), t.text_dim);
        if x - mg.size().x - 20.0 > left_end + 12.0 {
            let left = x - mg.size().x;
            p.galley(pos2(left, cy - mg.size().y / 2.0), mg, t.text_dim);
            spinner(ui, pos2(left - 10.0, cy), 4.5, t.accent);
        }
    }
}

/// LUFS as shown ("−16.1", or "–" for silence).
pub fn lufs_text(v: f64) -> String {
    if v.is_finite() && v > -70.0 { format!("{v:.1}") } else { "–".into() }
}

/// The loudness readout, right-aligned at `at`, only where it fits right of `min_x`.
#[allow(clippy::too_many_arguments)]
fn loudness_readout(app: &SplinxApp, ui: &Ui, p: &egui::Painter, at: Pos2, min_x: f32, asm: &Assembly, t: &Tokens) {
    let target = asm.narration.mix.target;
    let playing = app.narration.audio.driving;
    let (main, small, tip) = match (&app.narration.audio.transport, playing) {
        (Some(tr), true) => {
            let [m, st, i] = tr.loudness();
            (
                format!("{} LUFS", lufs_text(f64::from(st))),
                format!("M {}  I {}", lufs_text(f64::from(m)), lufs_text(f64::from(i))),
                tl!("Loudness of what plays: short-term (3 s), momentary (400 ms) and integrated since play started, EBU R128"),
            )
        }
        _ => match app.narration.audio.mix_loudness.filter(|l| l.integrated.is_finite()) {
            Some(l) => {
                let at_target = l.integrated + app.narration.audio.master_db;
                (
                    format!("{} LUFS", lufs_text(at_target)),
                    format!("{} {}  TP {:.1}", tl!("target"), lufs_text(target), l.true_peak + app.narration.audio.master_db),
                    tl!("The whole mix's integrated loudness (EBU R128) as heard and exported, brought to its target; TP: true peak in dBTP"),
                )
            }
            None => return,
        },
    };
    let gm = p.layout_no_wrap(main, theme::mono(12.5), t.text_strong);
    // a true peak over the ceiling (heard as it plays; exports limit it): amber
    let over = app.narration.audio.mix_loudness.is_some_and(|l| l.true_peak + app.narration.audio.master_db > asm.narration.mix.ceiling) && !playing;
    let small_color = if over { t.warning } else { t.text_dim };
    let gs = p.layout_no_wrap(small, theme::mono(10.0), small_color);
    let w = gm.size().x + 8.0 + gs.size().x;
    if at.x - w < min_x {
        return;
    }
    let x0 = at.x - w;
    let r = Rect::from_min_max(pos2(x0 - 6.0, at.y - 11.0), pos2(at.x + 4.0, at.y + 11.0));
    p.galley(pos2(x0, at.y - gm.size().y / 2.0), gm.clone(), t.text_strong);
    p.galley(pos2(x0 + gm.size().x + 8.0, at.y - gs.size().y / 2.0), gs, small_color);
    let tip = if over {
        format!("{tip}\n{}", tl!("Its peaks go over the ceiling: exports and stems pass them through a limiter"))
    } else {
        tip.to_string()
    };
    ui.interact(r, ui.id().with("tracks-lufs"), Sense::hover()).on_hover_text(tip);
}

/// The `target` of narration.envelope for a clip (as JSON text).
fn env_target(s: Source) -> Option<String> {
    match s {
        Source::Line(id) => Some(format!("{{\"line\":{id}}}")),
        Source::Effect(id) => Some(format!("{{\"effect\":{id}}}")),
        Source::Script(_) => None,
    }
}

/// Decibels shown across an envelope's height: +6 at the top, −30 at the bottom.
const ENV_TOP: f64 = 6.0;
const ENV_BOTTOM: f64 = -30.0;

/// A gain envelope over `r`, whose left edge is output second `origin` (a lane: the scroll; a clip: its start, its
/// points being seconds from it). `curve` (output seconds → dB), when given, is the gain actually applied (the music's ducking
/// times its points), drawn as a line with the reduction shaded; the points are handles: drag to move, Alt-click
/// to add, right-click to remove.
#[allow(clippy::too_many_arguments)]
fn envelope_overlay(
    app: &mut SplinxApp,
    ui: &mut Ui,
    r: Rect,
    origin: f64,
    target: &str,
    points: &[splinx_doc::mix::Point],
    curve: Option<&dyn Fn(f64) -> f64>,
    tint: Color32,
    t: &Tokens,
) {
    let v = app.narration.view.clone();
    let lane_origin = |x: f32| origin + f64::from(x - r.left()) / v.zoom;
    let x_of = |s: f64| r.left() + ((s - origin) * v.zoom) as f32;
    let y_of = |db: f64| r.top() + ((ENV_TOP - db.clamp(ENV_BOTTOM, ENV_TOP)) / (ENV_TOP - ENV_BOTTOM)) as f32 * r.height();
    let db_of = |y: f32| ENV_TOP - f64::from((y - r.top()) / r.height().max(1.0)) * (ENV_TOP - ENV_BOTTOM);
    let clip = r.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    let strong = if t.dark { tint } else { tint.gamma_multiply(0.95) };
    // the points as drawn (one dragged at its new place)
    let mut pts: Vec<splinx_doc::mix::Point> = points.to_vec();
    if let Some(Drag::Env { target: tg, index, t: pt, db }) = &app.narration.drag
        && tg == target
        && let Some(q) = pts.get_mut(*index)
    {
        *q = splinx_doc::mix::Point { t: *pt, db: *db };
    }
    let zero = y_of(0.0);
    match curve {
        Some(f) => {
            // the applied gain, every 3 points across what is shown
            let (a, b) = (clip.left().max(r.left()), clip.right().min(r.right()));
            let mut line = Vec::new();
            let mut x = a;
            while x <= b {
                let db = f(lane_origin(x));
                line.push(pos2(x, y_of(db)));
                x += 3.0;
            }
            for w in line.windows(2) {
                if w[0].y > zero + 0.5 || w[1].y > zero + 0.5 {
                    let quad = vec![pos2(w[0].x, zero), pos2(w[1].x, zero), w[1], w[0]];
                    p.add(Shape::convex_polygon(quad, t.text_strong.gamma_multiply(0.10), Stroke::NONE));
                }
            }
            // a dark (light) line over the waveform, so it reads over the clip's own colour
            p.add(Shape::line(line.clone(), Stroke::new(3.0, t.panel.gamma_multiply(0.85))));
            p.add(Shape::line(line, Stroke::new(1.6, t.text_strong)));
        }
        None => {
            // a clip's own points, held flat before the first and after the last
            let mut line = vec![pos2(r.left(), y_of(pts.first().map_or(0.0, |q| q.db)))];
            line.extend(pts.iter().map(|q| pos2(x_of(origin + q.t), y_of(q.db))));
            line.push(pos2(r.right(), y_of(pts.last().map_or(0.0, |q| q.db))));
            p.add(Shape::line(line, Stroke::new(1.4, strong)));
        }
    }
    // 0 dB, faintly
    p.line_segment([pos2(r.left(), zero), pos2(r.right(), zero)], Stroke::new(1.0, strong.gamma_multiply(0.18)));
    let mut commit: Option<Vec<splinx_doc::mix::Point>> = None;
    let abs = |q: &splinx_doc::mix::Point| if curve.is_some() { q.t } else { origin + q.t };
    for (i, q) in pts.iter().enumerate() {
        let c = pos2(x_of(abs(q)), y_of(q.db));
        if !clip.expand(4.0).contains(c) {
            continue;
        }
        let h = ui.interact(Rect::from_center_size(c, vec2(12.0, 12.0)), ui.id().with(("env-pt", target, i)), Sense::click_and_drag());
        let hot = h.hovered() || h.dragged();
        p.circle(c, if hot { 5.0 } else { 4.0 }, t.panel, Stroke::new(1.8, strong));
        if hot {
            p.text(c + vec2(8.0, -8.0), Align2::LEFT_BOTTOM, format!("{:+.1} dB", q.db), theme::mono(10.0), t.text_strong);
        }
        if h.dragged()
            && let Some(pt) = h.interact_pointer_pos()
        {
            let tt = if curve.is_some() { lane_origin(pt.x) } else { lane_origin(pt.x) - origin };
            app.narration.drag = Some(Drag::Env {
                target: target.to_string(),
                index: i,
                t: (tt.max(0.0) * 1000.0).round() / 1000.0,
                db: (db_of(pt.y) * 10.0).round() / 10.0,
            });
        }
        if h.drag_stopped() {
            app.narration.drag = None;
            commit = Some(pts.clone());
        }
        if h.secondary_clicked() {
            let mut rest = points.to_vec();
            rest.remove(i.min(rest.len().saturating_sub(1)));
            commit = Some(rest);
        }
        let _ = h.on_hover_text(tl!("Drag to move; right-click to remove"));
    }
    // Alt-click adds a point
    let alt = ui.input(|i| i.modifiers.alt);
    if alt
        && ui.input(|i| i.pointer.primary_clicked())
        && let Some(pt) = ui.input(|i| i.pointer.interact_pos())
        && r.contains(pt)
        && clip.contains(pt)
    {
        let tt = if curve.is_some() { lane_origin(pt.x) } else { lane_origin(pt.x) - origin };
        let mut more = points.to_vec();
        more.push(splinx_doc::mix::Point { t: (tt.max(0.0) * 1000.0).round() / 1000.0, db: (db_of(pt.y) * 10.0).round() / 10.0 });
        commit = Some(more);
    }
    if let Some(list) = commit {
        let target: serde_json::Value = serde_json::from_str(target).unwrap_or(serde_json::Value::Null);
        let pts: Vec<serde_json::Value> = list.iter().map(|q| json!([q.t, q.db])).collect();
        if let Err(e) = super::run(app, "narration.envelope", json!({"target": target, "points": pts})) {
            app.status(e);
        }
    }
}

/// A selected clip's fade handles: small squares at its top corners, dragged inwards to fade in or out.
#[allow(clippy::too_many_arguments)]
fn fade_handles(app: &mut SplinxApp, ui: &mut Ui, cr: Rect, target: &str, fade_in: f64, fade_out: f64, len: f64, tint: Color32, t: &Tokens) {
    let z = app.narration.view.zoom;
    let clip = cr.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip.expand(6.0));
    let mut commit: Option<(bool, f64)> = None;
    for end in [false, true] {
        let mut secs = if end { fade_out } else { fade_in };
        if let Some(Drag::Fade { target: tg, end: e, secs: s }) = &app.narration.drag
            && tg == target
            && *e == end
        {
            secs = *s;
        }
        let x = if end { cr.right() - (secs * z) as f32 } else { cr.left() + (secs * z) as f32 };
        let c = pos2(x, cr.top() + 4.0);
        let h = ui.interact(Rect::from_center_size(c, vec2(12.0, 12.0)), ui.id().with(("fade", target, end)), Sense::drag());
        let hot = h.hovered() || h.dragged();
        p.rect_filled(
            Rect::from_center_size(c, vec2(if hot { 9.0 } else { 7.0 }, if hot { 9.0 } else { 7.0 })),
            1.5,
            if hot { t.text_strong } else { tint },
        );
        if secs > 0.0 {
            let (a, b) =
                if end { (pos2(x, cr.top() + 4.0), pos2(cr.right(), cr.bottom())) } else { (pos2(cr.left(), cr.bottom()), pos2(x, cr.top() + 4.0)) };
            p.line_segment([a, b], Stroke::new(1.2, tint));
        }
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if h.dragged()
            && let Some(pt) = h.interact_pointer_pos()
        {
            let s = if end { f64::from(cr.right() - pt.x) / z } else { f64::from(pt.x - cr.left()) / z };
            app.narration.drag = Some(Drag::Fade { target: target.to_string(), end, secs: (s.clamp(0.0, len * 0.5) * 100.0).round() / 100.0 });
        }
        if h.drag_stopped() {
            app.narration.drag = None;
            commit = Some((end, secs));
        }
        let _ = h.on_hover_text(if end { tl!("Fade out: drag") } else { tl!("Fade in: drag") });
    }
    if let Some((end, secs)) = commit {
        let target: serde_json::Value = serde_json::from_str(target).unwrap_or(serde_json::Value::Null);
        let key = if end { "fadeOut" } else { "fadeIn" };
        if let Err(e) = super::run(app, "narration.envelope", json!({"target": target, key: secs})) {
            app.status(e);
        }
    }
}

/// A small spinning arc.
pub fn spinner(ui: &Ui, c: Pos2, r: f32, color: Color32) {
    let time = ui.ctx().input(|i| i.time) as f32;
    let a0 = time * 5.0;
    let pts: Vec<Pos2> = (0..=16).map(|k| a0 + k as f32 / 16.0 * 4.2).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
    ui.painter().add(Shape::line(pts, Stroke::new(1.5, color)));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// The zoom: a slider on a logarithmic scale between − and +.
fn zoom_slider(app: &mut SplinxApp, ui: &mut Ui, r: Rect, t: &Tokens) {
    let p = ui.painter();
    let (lo, hi) = (MIN_ZOOM.ln(), MAX_ZOOM.ln());
    let track = Rect::from_min_max(pos2(r.left() + 14.0, r.center().y - 1.0), pos2(r.right() - 14.0, r.center().y + 1.0));
    p.text(pos2(r.left() + 4.0, r.center().y), Align2::CENTER_CENTER, "−", FontId::proportional(13.0), t.text_dim);
    p.text(pos2(r.right() - 4.0, r.center().y), Align2::CENTER_CENTER, "+", FontId::proportional(13.0), t.text_dim);
    p.rect_filled(track, CornerRadius::same(1), t.button_border);
    let u = ((app.narration.view.zoom.ln() - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
    let kx = track.left() + track.width() * u;
    let resp = ui.interact(
        Rect::from_min_max(pos2(track.left() - 6.0, r.top()), pos2(track.right() + 6.0, r.bottom())),
        ui.id().with("tracks-zoom"),
        Sense::click_and_drag(),
    );
    p.rect_filled(Rect::from_min_max(track.min, pos2(kx, track.max.y)), CornerRadius::same(1), t.text_dim);
    p.circle_filled(pos2(kx, track.center().y), if resp.hovered() || resp.dragged() { 5.5 } else { 4.5 }, t.text_strong);
    if (resp.dragged() || resp.clicked())
        && let Some(pt) = resp.interact_pointer_pos()
    {
        let u = f64::from(((pt.x - track.left()) / track.width()).clamp(0.0, 1.0));
        let v = &mut app.narration.view;
        let mid = v.scroll + f64::from(r.width()) * 0.5 / v.zoom;
        v.zoom = (lo + u * (hi - lo)).exp();
        v.scroll = (mid - f64::from(r.width()) * 0.5 / v.zoom).max(0.0);
    }
    resp.on_hover_text(format!("{}: {:.0} pt/s", tl!("Zoom"), app.narration.view.zoom));
}

/// The level meter: left and right, RMS solid, peak lighter beyond it, a peak-hold tick; −54 to 0 dB.
fn meter_widget(app: &mut SplinxApp, ui: &Ui, r: Rect, t: &Tokens) {
    let (m, hold) = app.narration.audio.read_meter(crate::now_ms());
    let p = ui.painter();
    for (c, held) in hold.iter().enumerate() {
        let row = Rect::from_min_size(pos2(r.left(), r.top() + 2.0 + c as f32 * 7.0), vec2(r.width(), 4.0));
        p.rect_filled(row, CornerRadius::same(2), t.button_border.gamma_multiply(0.7));
        let x = |a: f32| row.left() + row.width() * level(a);
        let tint = |a: f32| {
            let db = splinx_audio::db(a);
            if db > -1.0 {
                t.error
            } else if db > -6.0 {
                t.warning
            } else {
                t.track_music
            }
        };
        if m.peak[c] > 0.0 {
            p.rect_filled(Rect::from_min_max(row.min, pos2(x(m.peak[c]), row.max.y)), CornerRadius::same(2), tint(m.peak[c]).gamma_multiply(0.45));
            p.rect_filled(Rect::from_min_max(row.min, pos2(x(m.rms[c]), row.max.y)), CornerRadius::same(2), tint(m.rms[c]));
        }
        if *held > 1e-4 {
            let hx = x(*held);
            p.line_segment([pos2(hx, row.top() - 0.5), pos2(hx, row.bottom() + 0.5)], Stroke::new(1.5, tint(*held)));
        }
    }
    // the scale: −48, −24, −12, −6, 0
    for db in [-48.0f32, -24.0, -12.0, -6.0, 0.0] {
        let x = r.left() + r.width() * ((db + 54.0) / 54.0);
        p.line_segment([pos2(x, r.bottom() - 2.0), pos2(x, r.bottom())], Stroke::new(1.0, t.text_disabled));
    }
    let resp = ui.interact(r, ui.id().with("tracks-meter"), Sense::hover());
    let db = |a: f32| if a > 1e-5 { format!("{:.1} dB", splinx_audio::db(a)) } else { "−∞".into() };
    resp.on_hover_text(format!(
        "{}\nL  {} {} · {} {}\nR  {} {} · {} {}",
        tl!("Level (peak and RMS)"),
        tl!("peak"),
        db(m.peak[0]),
        tl!("RMS"),
        db(m.rms[0]),
        tl!("peak"),
        db(m.peak[1]),
        tl!("RMS"),
        db(m.rms[1])
    ));
    if app.narration.audio.driving {
        ui.ctx().request_repaint();
    }
}

/// A track's header: its colour, name, mute and solo, level, and fold. `lane`: 0–3 the tracks, 4 the spans, none
/// the ruler's corner.
fn head(app: &mut SplinxApp, ui: &mut Ui, r: Rect, lane: Option<usize>, asm: &Assembly, t: &Tokens) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.line_segment([pos2(r.left(), r.bottom() - 0.5), pos2(r.right(), r.bottom() - 0.5)], Stroke::new(1.0, t.divider));
    let Some(i) = lane else {
        p.text(pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, tl!("TRACKS"), theme::semibold(10.0), t.text_dim);
        return;
    };
    if i == 4 {
        p.text(pos2(r.left() + 14.0, r.top() + 13.0), Align2::LEFT_CENTER, tl!("Scenes"), FontId::proportional(11.0), t.text_dim);
        p.text(pos2(r.left() + 14.0, r.bottom() - 13.0), Align2::LEFT_CENTER, tl!("Segments"), theme::semibold(12.0), t.text_strong);
        let held = asm.map.total();
        if held > 0.0 {
            p.text(
                pos2(r.right() - 10.0, r.bottom() - 13.0),
                Align2::RIGHT_CENTER,
                format!("+{held:.1} s {}", tl!("held")),
                FontId::proportional(10.5),
                t.text_dim,
            );
        }
        return;
    }
    let (name, tint, count) = match i {
        0 => (tl!("Narration"), t.track_voice, asm.on(Track::Narration).count()),
        1 => (tl!("Sound"), t.track_sound, asm.on(Track::Sound).count()),
        2 => (tl!("Music"), t.track_music, asm.on(Track::Music).count()),
        _ => (tl!("Captions"), t.track_caption, asm.cues.len()),
    };
    let folded = app.narration.view.collapsed[i];
    p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 5.0), vec2(3.0, r.height() - 10.0)), CornerRadius::same(2), tint);
    // fold
    let fold = Rect::from_center_size(pos2(r.left() + 22.0, r.top() + if folded { r.height() / 2.0 } else { 15.0 }), vec2(16.0, 16.0));
    let fr = ui.interact(fold, ui.id().with(("tracks-fold", i)), Sense::click());
    crate::icons::paint(ui, if folded { "chevron-right" } else { "chevron-down" }, fold.shrink(2.5), if fr.hovered() { t.text } else { t.text_dim });
    if fr.on_hover_text(if folded { tl!("Expand") } else { tl!("Collapse") }).clicked() {
        app.narration.view.collapsed[i] = !folded;
    }
    let ny = if folded { r.center().y } else { r.top() + 15.0 };
    let g = p.text(pos2(r.left() + 34.0, ny), Align2::LEFT_CENTER, name, theme::semibold(12.0), t.text_strong);
    let unit = if i == 3 { tl!("cues") } else { tl!("clips") };
    p.text(pos2(g.right() + 6.0, ny), Align2::LEFT_CENTER, format!("{count} {unit}"), FontId::proportional(10.5), t.text_dim);
    if i == 3 {
        // the captions come from the spoken lines: a hint on hover, no second row to cut off
        ui.interact(r, ui.id().with("tracks-captions-head"), Sense::hover())
            .on_hover_text(tl!("Captions from every spoken line, read-only: edit the lines to change them"));
        return;
    }
    let track = Track::ALL[i];
    let lvl = asm.narration.tracks.get(track.id()).unwrap_or_default();
    // mute and solo pills, at the right of the name row
    let solo_on = app.narration.view.solo[i];
    let pills = [("M", lvl.mute, tl!("Mute (exports leave it out)")), ("S", solo_on, tl!("Solo (only while listening)"))];
    for (k, (label, on, tip)) in pills.iter().enumerate() {
        let pr = Rect::from_center_size(pos2(r.right() - 40.0 + k as f32 * 22.0, ny), vec2(19.0, 16.0));
        let resp = ui.interact(pr, ui.id().with(("tracks-pill", i, k)), Sense::click());
        let active = if k == 0 { t.warning } else { t.accent };
        let (fill, fg) = if *on {
            (active, Color32::WHITE)
        } else if resp.hovered() {
            (t.hover, t.text)
        } else {
            (Color32::TRANSPARENT, t.text_dim)
        };
        p.rect_filled(pr, CornerRadius::same(4), fill);
        if !*on {
            p.rect_stroke(pr, CornerRadius::same(4), Stroke::new(1.0, t.button_border), StrokeKind::Inside);
        }
        p.text(pr.center(), Align2::CENTER_CENTER, *label, theme::semibold(10.0), fg);
        if resp.on_hover_text(*tip).clicked() {
            if k == 0 {
                let r = super::run(app, "narration.track", json!({"track": track.id(), "mute": !lvl.mute}));
                if let Err(e) = r {
                    app.status(e);
                }
            } else {
                app.narration.view.solo[i] = !solo_on;
            }
        }
    }
    if folded {
        return;
    }
    // the level: a thin slider in dB (−36…+6), double-click resets to 0 dB
    let sr = Rect::from_min_max(pos2(r.left() + 34.0, ny + 13.0), pos2(r.right() - 52.0, ny + 25.0));
    let track_r = Rect::from_min_max(pos2(sr.left(), sr.center().y - 1.0), pos2(sr.right(), sr.center().y + 1.0));
    let to_u = |db: f64| ((db + 36.0) / 42.0).clamp(0.0, 1.0) as f32;
    let u = to_u(lvl.db);
    let zero = track_r.left() + track_r.width() * to_u(0.0);
    p.rect_filled(track_r, CornerRadius::same(1), t.button_border);
    p.rect_filled(
        Rect::from_min_max(track_r.min, pos2(track_r.left() + track_r.width() * u, track_r.max.y)),
        CornerRadius::same(1),
        tint.gamma_multiply(0.8),
    );
    p.line_segment([pos2(zero, track_r.top() - 3.0), pos2(zero, track_r.bottom() + 3.0)], Stroke::new(1.0, t.text_disabled));
    let resp = ui.interact(sr, ui.id().with(("tracks-level", i)), Sense::click_and_drag());
    let kx = track_r.left() + track_r.width() * u;
    p.circle_filled(pos2(kx, track_r.center().y), if resp.hovered() || resp.dragged() { 5.0 } else { 4.0 }, t.text_strong);
    p.text(pos2(r.right() - 10.0, sr.center().y), Align2::RIGHT_CENTER, format!("{:+.0} dB", lvl.db), theme::mono(10.0), t.text_dim);
    if resp.double_clicked() {
        let _ = super::run(app, "narration.track", json!({"track": track.id(), "db": 0.0}));
    } else if let (true, Some(pt)) = (resp.drag_stopped() || resp.clicked(), resp.interact_pointer_pos()) {
        let db = ((f64::from((pt.x - track_r.left()) / track_r.width())).clamp(0.0, 1.0) * 42.0 - 36.0).round();
        if let Err(e) = super::run(app, "narration.track", json!({"track": track.id(), "db": db})) {
            app.status(e);
        }
    }
    resp.on_hover_text(tl!("Level (double-click: 0 dB)"));
}

/// Faint lines where scenes begin, across every lane.
fn scene_lines(_ui: &Ui, p: &egui::Painter, asm: &Assembly, spans: Rect, content: Rect, x_of: &dyn Fn(f64) -> f32, t: &Tokens) {
    for s in asm.scenes_out.iter().skip(1) {
        let x = x_of(s.start);
        if (content.left()..=content.right()).contains(&x) {
            p.line_segment([pos2(x, spans.top()), pos2(x, content.bottom())], Stroke::new(1.0, t.divider));
        }
    }
}

/// The ruler: seconds labelled, finer ticks between, frames when zoomed in far enough.
fn ruler_lane(app: &mut SplinxApp, ui: &mut Ui, r: Rect, asm: &Assembly, t: &Tokens) {
    let v = app.narration.view.clone();
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, t.panel);
    let (major, minor) = ruler_step(v.zoom);
    let x_of = |s: f64| r.left() + ((s - v.scroll) * v.zoom) as f32;
    let visible = f64::from(r.width()) / v.zoom;
    let first = (v.scroll / minor).floor() as i64;
    let last = ((v.scroll + visible) / minor).ceil() as i64;
    for k in first.max(0)..=last {
        let s = k as f64 * minor;
        let x = x_of(s);
        let is_major = ((s / major).round() * major - s).abs() < minor * 0.01;
        let h = if is_major { 8.0 } else { 4.0 };
        p.line_segment([pos2(x, r.bottom() - h), pos2(x, r.bottom())], Stroke::new(1.0, if is_major { t.ruler_tick } else { t.text_disabled }));
        if is_major {
            let label = if major < 1.0 { format!("{s:.1}") } else { clock(s).trim_end_matches(".00").to_string() };
            p.text(pos2(x + 4.0, r.top() + 9.0), Align2::LEFT_CENTER, label, theme::mono(10.0), t.text_dim);
        }
    }
    // frames, when each is at least 6 points wide
    let fps = asm.fps.max(1.0);
    if v.zoom / fps >= 6.0 {
        let f0 = (v.scroll * fps).floor() as i64;
        let f1 = ((v.scroll + visible) * fps).ceil() as i64;
        for f in f0.max(0)..=f1 {
            let x = x_of(f as f64 / fps);
            p.line_segment([pos2(x, r.bottom() - 3.0), pos2(x, r.bottom())], Stroke::new(1.0, t.text_disabled.gamma_multiply(0.7)));
            if v.zoom / fps >= 26.0 && f % 5 == 0 {
                p.text(pos2(x + 2.0, r.bottom() - 9.0), Align2::LEFT_CENTER, format!("{}", f + 1), theme::mono(8.5), t.text_disabled);
            }
        }
    }
    // the loop range
    if let Some((a, b)) = v.loop_range {
        let lr = Rect::from_min_max(pos2(x_of(a), r.top() + 2.0), pos2(x_of(b), r.top() + 6.0));
        p.rect_filled(lr, CornerRadius::same(2), if app.script.timeline.looping { t.accent } else { t.text_disabled });
    }
    p.line_segment([pos2(r.left(), r.bottom() - 0.5), pos2(r.right(), r.bottom() - 0.5)], Stroke::new(1.0, t.divider));
    if chapter_markers(app, ui, r, asm, t) {
        return;
    }
    // click / drag: the playhead (a snippet plays as it moves); Shift-drag: a loop range
    let resp = ui.interact(r, ui.id().with("tracks-ruler"), Sense::click_and_drag());
    let at = |pt: Pos2| (v.scroll + f64::from(pt.x - r.left()) / v.zoom).clamp(0.0, asm.length.max(0.0));
    let shift = ui.input(|i| i.modifiers.shift);
    if resp.double_clicked() {
        app.narration.view.loop_range = None;
        return;
    }
    if resp.drag_started()
        && let Some(pt) = resp.interact_pointer_pos()
    {
        // a loop range is the script timeline's (a keyframe animation loops its work area)
        let range = shift && super::plays(app) == super::Plays::Script;
        app.narration.drag = Some(if range { Drag::Loop { from: at(pt) } } else { Drag::Scrub });
        super::pause(app);
    }
    if let Some(pt) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let s = snap_time(app, asm, at(pt), r);
        match app.narration.drag.clone() {
            Some(Drag::Loop { from }) => {
                let (a, b) = if s < from { (s, from) } else { (from, s) };
                if b - a > 0.05 {
                    app.narration.view.loop_range = Some((a, b));
                    app.script.timeline.looping = true;
                }
            }
            _ => super::seek(app, s, resp.dragged()),
        }
    }
    if resp.drag_stopped() {
        app.narration.drag = None;
    }
    resp.on_hover_text(tl!("Click or drag to move the playhead; Shift-drag sets a loop range, double-click clears it"));
}

/// The chapters on the ruler: a small flag with its title at each start (named ones solid, scenes outlined). Drag a
/// named one to move it; right-click a flag to rename or delete it, the ruler to add one. True when a flag has the
/// pointer (the ruler then leaves it alone).
fn chapter_markers(app: &mut SplinxApp, ui: &mut Ui, r: Rect, asm: &Assembly, t: &Tokens) -> bool {
    let v = app.narration.view.clone();
    let x_of = |s: f64| r.left() + ((s - v.scroll) * v.zoom) as f32;
    let clip = r.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    let tint = t.track_caption;
    let mut took = false;
    let mut act: Option<(&'static str, Option<u64>, f64, String)> = None;
    for (i, c) in asm.chapters.iter().enumerate() {
        let mut at = c.t;
        if let Some(Drag::Chapter { id, t: tt }) = &app.narration.drag
            && Some(*id) == c.id
        {
            at = *tt;
        }
        let x = x_of(at);
        if x < r.left() - 120.0 || x > r.right() {
            continue;
        }
        let named = c.id.is_some();
        // below the time labels, above the ticks
        let top = r.top() + 16.0;
        let flag = vec![pos2(x, top), pos2(x + 9.0, top + 4.0), pos2(x, top + 8.0)];
        if named {
            p.add(Shape::convex_polygon(flag, tint, Stroke::NONE));
        } else {
            p.add(Shape::closed_line(flag, Stroke::new(1.0, tint.gamma_multiply(0.8))));
        }
        p.line_segment([pos2(x, top), pos2(x, r.bottom())], Stroke::new(1.0, tint.gamma_multiply(if named { 0.9 } else { 0.5 })));
        let next = asm.chapters.get(i + 1).map_or(f32::INFINITY, |n| x_of(n.t));
        let color = if named { t.text } else { t.text_dim };
        let g = p.layout_no_wrap(c.title.clone(), egui::FontId::proportional(10.0), color);
        if x + 12.0 + g.size().x < next - 4.0 {
            p.galley(pos2(x + 12.0, top - 2.0), g, color);
        }
        let hit = Rect::from_min_max(pos2(x - 4.0, top), pos2(x + 11.0, top + 10.0));
        let h = ui.interact(hit, ui.id().with(("chapter", i)), if named { Sense::click_and_drag() } else { Sense::click() });
        h.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Chapter {}", c.title)));
        let tip = if named {
            tl!("Chapter: drag to move it, right-click to rename or delete it")
        } else {
            tl!("Chapter from the scene: right-click to name it (chapters named here replace the scenes)")
        };
        let h = h.on_hover_text(format!("{}\n{} · {}", c.title, clock(at), tip));
        if h.hovered() || h.dragged() {
            took = true;
        }
        if let Some(id) = c.id {
            if h.dragged()
                && let Some(pt) = h.interact_pointer_pos()
            {
                let tt = (v.scroll + f64::from(pt.x - r.left()) / v.zoom).clamp(0.0, asm.length.max(0.0));
                app.narration.drag = Some(Drag::Chapter { id, t: (tt * 100.0).round() / 100.0 });
            }
            if h.drag_stopped()
                && let Some(Drag::Chapter { t: tt, .. }) = app.narration.drag.take()
            {
                act = Some(("move", Some(id), tt, String::new()));
            }
        }
        h.context_menu(|ui| {
            let mut title = c.title.clone();
            ui.horizontal(|ui| {
                ui.label(tl!("Title"));
                let r = ui.text_edit_singleline(&mut title);
                if r.lost_focus() && title.trim() != c.title && !title.trim().is_empty() {
                    act = Some(("rename", c.id, c.t, title.trim().to_string()));
                }
            });
            if named && ui.button(tl!("Delete chapter")).clicked() {
                act = Some(("delete", c.id, 0.0, String::new()));
                ui.close();
            }
        });
    }
    // right-click the ruler: add a chapter there
    if !took
        && let Some(pt) = ui.input(|i| i.pointer.interact_pos()).filter(|pt| r.contains(*pt))
        && ui.input(|i| i.pointer.secondary_clicked())
    {
        app.narration.chapter_menu = Some((v.scroll + f64::from(pt.x - r.left()) / v.zoom).max(0.0));
    }
    if let Some(tt) = app.narration.chapter_menu {
        let mut open = true;
        egui::Area::new(ui.id().with("chapter-add")).order(egui::Order::Foreground).fixed_pos(pos2(x_of(tt), r.bottom())).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                if ui.button(format!("{} {}", tl!("Add a chapter at"), clock(tt))).clicked() {
                    act = Some(("add", None, tt, String::new()));
                    open = false;
                }
                if ui.button(tl!("Cancel")).clicked() {
                    open = false;
                }
            });
        });
        if !open {
            app.narration.chapter_menu = None;
        }
    }
    let Some((what, id, tt, title)) = act else { return took };
    // the first named chapter: the scenes become named chapters first, so naming one keeps the others
    let mut id = id;
    if asm.narration.chapters.is_empty() {
        for c in &asm.chapters {
            // from a scene: tied to it, so it keeps starting exactly where the scene does
            let made = super::run(app, "narration.chapter.add", json!({"scene": c.title, "occurrence": c.occurrence, "title": c.title}));
            if id.is_none() && (c.t - tt).abs() < 1e-9 && what != "add" {
                id = made.ok().and_then(|v| v.get("id").and_then(serde_json::Value::as_u64));
            }
        }
    }
    let r = match (what, id) {
        ("add", _) => super::run(app, "narration.chapter.add", json!({"t": (tt * 100.0).round() / 100.0, "title": tl!("Chapter")})),
        ("move", Some(id)) => super::run(app, "narration.chapter.edit", json!({"id": id, "t": tt})),
        ("rename", Some(id)) => super::run(app, "narration.chapter.edit", json!({"id": id, "title": title})),
        ("delete", Some(id)) => super::run(app, "narration.chapter.remove", json!({"id": id})),
        _ => Ok(json!(null)),
    };
    if let Err(e) = r {
        app.status(e);
    }
    took
}

/// The time `s` snapped to a segment boundary (or the playhead) within reach, when snapping is on.
fn snap_time(app: &SplinxApp, asm: &Assembly, s: f64, r: Rect) -> f64 {
    snap_near(app, asm, s, r).unwrap_or(s)
}

fn snap_near(app: &SplinxApp, asm: &Assembly, s: f64, _r: Rect) -> Option<f64> {
    if !app.narration.view.snap {
        return None;
    }
    let reach = f64::from(SNAP) / app.narration.view.zoom;
    asm.segments_out
        .iter()
        .flat_map(|g| [g.start, g.end])
        .chain(asm.scenes_out.iter().map(|g| g.start))
        .filter(|b| (b - s).abs() <= reach)
        .min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs()))
}

/// Scenes (a thin strip) over the segments (labelled spans), the held part of each hatched.
fn spans_lane(app: &mut SplinxApp, ui: &mut Ui, r: Rect, asm: &Assembly, t: &Tokens) {
    let v = app.narration.view.clone();
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let x_of = |s: f64| r.left() + ((s - v.scroll) * v.zoom) as f32;
    let scenes = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 15.0));
    for (i, s) in asm.scenes_out.iter().enumerate() {
        let (a, b) = (x_of(s.start), x_of(s.end));
        if b < r.left() || a > r.right() {
            continue;
        }
        let sr = Rect::from_min_max(pos2(a, scenes.top() + 3.0), pos2(b, scenes.bottom()));
        p.line_segment([pos2(a + 0.5, sr.top()), pos2(a + 0.5, sr.bottom())], Stroke::new(1.0, t.ruler_tick));
        let label = format!("{}  {}", i + 1, s.label.to_uppercase());
        p.with_clip_rect(sr.shrink2(vec2(3.0, 0.0)).intersect(r)).text(
            pos2(a + 6.0, sr.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::semibold(9.0),
            t.text_dim,
        );
    }
    let segs = Rect::from_min_max(pos2(r.left(), scenes.bottom() + 2.0), pos2(r.right(), r.bottom() - 4.0));
    let selected_span =
        app.narration.view.selected.and_then(|s| asm.clip(s)).and_then(|c| c.pin).filter(|(k, _)| *k == PinKind::Segment).map(|(_, i)| i);
    let current = app.script.timeline.segment_at(app.script.timeline.current);
    let mut jump = None;
    for (i, s) in asm.segments_out.iter().enumerate() {
        let (a, b) = (x_of(s.start), x_of(s.end));
        if b < r.left() - 2.0 || a > r.right() + 2.0 {
            continue;
        }
        let sr = Rect::from_min_max(pos2(a + 0.5, segs.top()), pos2((b - 0.5).max(a + 1.5), segs.bottom()));
        let resp = ui.interact(sr.intersect(r), ui.id().with(("tracks-seg", i)), Sense::click());
        let base = if i % 2 == 0 { t.button } else { t.panel_darker };
        let fill = if resp.hovered() { t.hover } else { base };
        p.rect_filled(sr, CornerRadius::same(4), fill);
        if s.held > 0.0 {
            // the hold: hatched
            let hx = x_of(s.end - s.held).max(sr.left());
            let hr = Rect::from_min_max(pos2(hx, sr.top()), sr.max);
            hatch(&p.with_clip_rect(hr.intersect(r)), hr, t.text_dim.gamma_multiply(0.45), 5.0);
            p.line_segment([pos2(hx, sr.top() + 2.0), pos2(hx, sr.bottom() - 2.0)], Stroke::new(1.0, t.text_dim.gamma_multiply(0.6)));
        }
        let pinned = selected_span == Some(i);
        let stroke = if pinned {
            Stroke::new(1.5, t.track_voice)
        } else if current == Some(i) {
            Stroke::new(1.0, t.accent.gamma_multiply(0.7))
        } else {
            Stroke::new(1.0, t.button_border)
        };
        p.rect_stroke(sr, CornerRadius::same(4), stroke, StrokeKind::Inside);
        if sr.width() > 34.0 {
            let color = if current == Some(i) || pinned { t.text_strong } else { t.text };
            // Cut with "…" when the span is narrower than the label (the tooltip has it whole).
            let galley = crate::widgets::elided(&p, &s.label, FontId::proportional(11.0), color, sr.width() - 12.0);
            p.with_clip_rect(sr.intersect(r)).galley(pos2(sr.left() + 6.0, sr.center().y - galley.size().y / 2.0), galley, color);
        }
        let hold = if s.held > 0.0 { format!("\n{} {:.2} s", tl!("held"), s.held) } else { String::new() };
        if resp.on_hover_text(format!("{} · {} – {}{hold}", s.label, clock(s.start), clock(s.end))).clicked() {
            jump = Some(s.start);
        }
    }
    if let Some(s) = jump {
        super::seek(app, s, false);
    }
}

/// Diagonal lines across `r`.
fn hatch(p: &egui::Painter, r: Rect, color: Color32, gap: f32) {
    let h = r.height();
    let mut x = r.left() - h;
    while x < r.right() {
        p.line_segment([pos2(x, r.bottom()), pos2(x + h, r.top())], Stroke::new(1.0, color));
        x += gap;
    }
}

/// The connectors from pinned lines up to the start of their segment.
fn pins(ui: &Ui, p: &egui::Painter, asm: &Assembly, spans: Rect, lane: Rect, x_of: &dyn Fn(f64) -> f32, t: &Tokens) {
    let _ = ui;
    for c in asm.on(Track::Narration) {
        let Some((kind, i)) = c.pin else { continue };
        let span = if kind == PinKind::Segment { asm.segments_out.get(i) } else { asm.scenes_out.get(i) };
        let Some(s) = span else { continue };
        let (sx, cx) = (x_of(s.start), x_of(c.start));
        let top = if kind == PinKind::Segment { spans.bottom() - 4.0 } else { spans.top() + 15.0 };
        let y = lane.top() + 4.0;
        let col = t.track_voice.gamma_multiply(0.75);
        p.circle_filled(pos2(sx, top), 2.5, col);
        let elbow = spans.bottom() + 1.5;
        p.line_segment([pos2(sx, top), pos2(sx, elbow)], Stroke::new(1.0, col));
        p.line_segment([pos2(sx, elbow), pos2(cx, elbow)], Stroke::new(1.0, col));
        p.line_segment([pos2(cx, elbow), pos2(cx, y)], Stroke::new(1.0, col));
    }
}

/// A lane of clips.
fn clips_lane(app: &mut SplinxApp, ui: &mut Ui, r: Rect, track: Track, asm: &Assembly, lane: usize, t: &Tokens) {
    if r.height() <= 0.0 {
        return;
    }
    let v = app.narration.view.clone();
    let folded = v.collapsed[lane];
    let x_of = |s: f64| r.left() + ((s - v.scroll) * v.zoom) as f32;
    let tint = color(t, track);
    let clip_rect = r.intersect(ui.clip_rect());
    // the empty lane: a click deselects
    let bg = ui.interact(r, ui.id().with(("tracks-lane", lane)), Sense::click());
    if bg.clicked() {
        super::select(app, None);
    }
    let mut action: Option<(Source, &'static str)> = None;
    let mut fit: Option<(u64, &'static str)> = None;
    for c in asm.on(track) {
        let dragging = matches!(&app.narration.drag, Some(Drag::Clip { id, effect, .. }) if (if *effect { Source::Effect(*id) } else { Source::Line(*id) }) == c.source);
        let start = match (&app.narration.drag, dragging) {
            (Some(Drag::Clip { start, .. }), true) => *start,
            _ => c.start,
        };
        let (a, b) = (x_of(start), x_of(start + (c.end - c.start)));
        if b < r.left() - 2.0 || a > r.right() + 2.0 {
            continue;
        }
        let cr = Rect::from_min_max(pos2(a, r.top() + 4.0), pos2(b.max(a + 3.0), r.bottom() - 4.0));
        let id = ui.id().with(("tracks-clip", lane, format!("{:?}", c.source)));
        let editable = matches!(c.source, Source::Line(_) | Source::Effect(_));
        let resp = ui.interact(cr.intersect(r), id, if editable { Sense::click_and_drag() } else { Sense::click() });
        let selected = v.selected == Some(c.source);
        draw_clip(app, ui, &clip_rect, cr, c, tint, selected, resp.hovered() || dragging, folded, t);
        // overflow: hatched past the span's end, with a marker offering the two ways out
        if c.overflow > 0.0 && !folded {
            let ex = x_of(start + (c.end - c.start) - c.overflow);
            let or = Rect::from_min_max(pos2(ex, cr.top()), cr.max);
            hatch(&ui.painter().with_clip_rect(or.intersect(clip_rect)), or, t.error.gamma_multiply(0.55), 4.0);
            let p = ui.painter().with_clip_rect(clip_rect);
            p.line_segment([pos2(ex, r.top() + 1.0), pos2(ex, r.bottom() - 1.0)], Stroke::new(1.5, t.error));
            let mark = Rect::from_center_size(pos2(ex, cr.top() + 1.0), vec2(14.0, 14.0));
            p.circle_filled(mark.center(), 7.0, t.error);
            p.text(mark.center(), Align2::CENTER_CENTER, "!", theme::semibold(10.0), Color32::WHITE);
            let mr = ui.interact(mark.expand(2.0), ui.id().with(("tracks-overflow", format!("{:?}", c.source))), Sense::click());
            let mr =
                mr.on_hover_text(format!("{} {:.2} s {}", tl!("This line runs"), c.overflow, tl!("past the end of its segment. Click to fit it.")));
            if let Source::Line(lid) = c.source {
                egui::Popup::menu(&mr).show(|ui| {
                    if ui.button(tl!("Extend segment")).on_hover_text(tl!("Hold the segment's last frame until the line ends")).clicked() {
                        fit = Some((lid, "extend"));
                    }
                    if ui.button(tl!("Speed up line")).on_hover_text(tl!("Play the line faster (pitch kept, at most 2×)")).clicked() {
                        fit = Some((lid, "speed"));
                    }
                });
            }
        }
        let tip = clip_tip(c, asm);
        let resp = resp.on_hover_text(tip);
        if resp.clicked() {
            super::select(app, Some(c.source));
        }
        if resp.double_clicked() {
            action = Some((c.source, "play"));
        }
        if editable {
            dragging_clip(app, ui, &resp, c, r, asm);
        } else if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
        }
        resp.context_menu(|ui| {
            if ui.button(tl!("Play")).clicked() {
                action = Some((c.source, "play"));
                ui.close();
            }
            if let Source::Line(lid) = c.source {
                if c.overflow > 0.0 {
                    if ui.button(tl!("Extend segment")).clicked() {
                        fit = Some((lid, "extend"));
                        ui.close();
                    }
                    if ui.button(tl!("Speed up line")).clicked() {
                        fit = Some((lid, "speed"));
                        ui.close();
                    }
                }
                if c.pin.is_some() {
                    if ui.button(tl!("Unpin")).clicked() {
                        action = Some((c.source, "unpin"));
                        ui.close();
                    }
                } else if ui.button(tl!("Pin to the segment here")).clicked() {
                    action = Some((c.source, "pin"));
                    ui.close();
                }
                ui.separator();
                if ui.button(tl!("Delete line")).clicked() {
                    action = Some((c.source, "delete"));
                    ui.close();
                }
            } else if let Source::Effect(eid) = c.source {
                if ui.button(tl!("Delete effect")).clicked() {
                    if let Err(e) = super::run(app, "narration.effect.remove", json!({"id": eid})) {
                        app.status(e);
                    }
                    ui.close();
                }
            } else {
                ui.label(egui::RichText::new(tl!("From the script: edit it there")).color(t.text_dim));
            }
        });
        // a selected clip's volume envelope and fades
        if selected
            && !folded
            && let Some(target) = env_target(c.source)
        {
            let (pts, fi, fo) = match c.source {
                Source::Line(id) => asm.narration.line(id).map(|l| (l.volume.clone(), l.fade_in, l.fade_out)).unwrap_or_default(),
                Source::Effect(id) => {
                    asm.narration.effects.iter().find(|e| e.id == id).map(|e| (e.volume.clone(), e.fade_in, e.fade_out)).unwrap_or_default()
                }
                Source::Script(_) => Default::default(),
            };
            envelope_overlay(app, ui, cr, start, &target, &pts, None, tint, t);
            fade_handles(app, ui, cr, &target, fi, fo, c.end - c.start, tint, t);
        }
    }
    // the Music lane: its ducking under the voice times the points drawn on it
    if track == Track::Music && !folded && asm.on(Track::Music).next().is_some() {
        let duck = app.narration.audio.duck.clone();
        let rate = f64::from(app.narration.audio.rate());
        let curve = move |s: f64| duck.as_ref().map_or(0.0, |e| f64::from(splinx_audio::db(e.at((s * rate) as i64))));
        let lane = Rect::from_min_max(pos2(r.left(), r.top() + 4.0), pos2(r.right(), r.bottom() - 4.0));
        let pts = asm.narration.mix.music.clone();
        envelope_overlay(app, ui, lane, v.scroll, "\"music\"", &pts, Some(&curve), tint, t);
    }
    if let Some((id, how)) = fit
        && let Err(e) = super::run(app, "narration.fit", json!({"id": id, "how": how}))
    {
        app.status(e);
    }
    if let Some((s, what)) = action {
        let r = match (what, s) {
            ("play", _) => super::play_clip(app, s),
            ("delete", Source::Line(id)) => super::run(app, "narration.remove", json!({"ids": [id]})),
            ("unpin", Source::Line(id)) => super::run(app, "narration.pin", json!({"id": id})),
            ("pin", Source::Line(id)) => pin_here(app, id),
            _ => Ok(json!(null)),
        };
        if let Err(e) = r {
            app.status(e);
        }
    }
}

/// Pin a line to the segment its start lies in (keeping its place).
pub fn pin_here(app: &mut SplinxApp, id: u64) -> Result<serde_json::Value, String> {
    let asm = app.narration.asm.clone();
    let c = asm.clip(Source::Line(id)).ok_or("no such line")?;
    let i = asm.segments_out.iter().position(|s| s.start <= c.start + 1e-6 && c.start < s.end).ok_or("no segment there")?;
    let occ = splinx_doc::narration::occurrence_of(&asm.segments, i);
    let label = asm.segments.get(i).map(|s| s.label.clone()).unwrap_or_default();
    let offset = c.start - asm.segments_out.get(i).map_or(0.0, |s| s.start);
    super::run(app, "narration.pin", json!({"id": id, "segment": label, "occurrence": occ, "offset": (offset * 1000.0).round() / 1000.0}))
}

fn clip_tip(c: &Clip, asm: &Assembly) -> String {
    let mut s = c.text.clone().unwrap_or_else(|| c.label.clone());
    s.push_str(&format!("\n{} – {} · {:.2} s", clock(c.start), clock(c.end), c.end - c.start));
    match c.source {
        Source::Script(_) => s.push_str(&format!("\n{}", tl!("From the script (read-only)"))),
        Source::Effect(_) => s.push_str(&format!("\n{}", tl!("Sound effect: drag to move it, Delete removes it"))),
        Source::Line(id) => {
            if let Some(l) = asm.narration.line(id) {
                let voice = asm.narration.voice_of(l);
                s.push_str(&format!("\n{} {}", tl!("Voice:"), if voice.is_empty() { tl!("default") } else { voice }));
            }
            match &c.status {
                Status::Making => s.push_str(&format!("\n{}", tl!("Making its sound…"))),
                Status::Stale => s.push_str(&format!("\n{}", tl!("Not made yet"))),
                Status::Failed(e) => s.push_str(&format!("\n{} {e}", tl!("Couldn't make it:"))),
                Status::Made => {}
            }
            if (c.tempo - 1.0).abs() > 1e-6 {
                s.push_str(&format!("\n{} {:.2}×", tl!("Sped up"), c.tempo));
            }
            if c.lost {
                s.push_str(&format!("\n{}", tl!("Its segment isn't in the animation any more: it flows")));
            }
        }
    }
    s
}

/// Moving a line: drag it to a new place (snapped to segment boundaries), drop it to retime it (one undo step).
fn dragging_clip(app: &mut SplinxApp, ui: &Ui, resp: &egui::Response, c: &Clip, lane: Rect, asm: &Assembly) {
    let (id, effect) = match c.source {
        Source::Line(id) => (id, false),
        Source::Effect(id) => (id, true),
        Source::Script(_) => return,
    };
    let v = app.narration.view.clone();
    let at = |pt: Pos2| v.scroll + f64::from(pt.x - lane.left()) / v.zoom;
    if resp.drag_started()
        && let Some(pt) = resp.interact_pointer_pos()
    {
        app.narration.drag = Some(Drag::Clip { id, grab: at(pt) - c.start, start: c.start, slip: false, snapped: None, effect });
        super::select(app, Some(c.source));
    }
    if resp.dragged()
        && let (Some(pt), Some(Drag::Clip { grab, .. })) = (resp.interact_pointer_pos(), app.narration.drag.clone())
    {
        let raw = (at(pt) - grab).max(0.0);
        let len = c.end - c.start;
        // snap the start, else the end, to a boundary within reach
        let snapped = snap_near(app, asm, raw, lane).or_else(|| snap_near(app, asm, raw + len, lane).map(|e| e - len));
        let start = snapped.unwrap_or(raw).max(0.0);
        let slip = ui.input(|i| i.modifiers.alt);
        app.narration.drag = Some(Drag::Clip { id, grab, start, slip, snapped, effect });
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        // where it would land
        let x = lane.left() + ((start - v.scroll) * v.zoom) as f32;
        let p = ui.painter();
        p.text(pos2(x + 4.0, lane.bottom() - 2.0), Align2::LEFT_BOTTOM, clock(start), theme::mono(10.0), Tokens::get(ui.ctx()).accent);
        if let Some(sx) = snapped {
            let x = lane.left() + ((sx - v.scroll) * v.zoom) as f32;
            p.line_segment([pos2(x, lane.top()), pos2(x, lane.bottom())], Stroke::new(1.0, Tokens::get(ui.ctx()).smart_guide));
        }
    }
    if resp.drag_stopped()
        && let Some(Drag::Clip { start, slip, .. }) = app.narration.drag.take()
        && (start - c.start).abs() > 1e-4
    {
        let r = if effect {
            super::run(app, "narration.effect.edit", json!({"id": id, "start": (start * 1000.0).round() / 1000.0}))
        } else {
            super::run(app, "narration.retime", json!({"id": id, "start": start, "slip": slip}))
        };
        if let Err(e) = r {
            app.status(e);
        }
    }
}

/// A clip: a rounded block in its track's colour, its label, its waveform.
#[allow(clippy::too_many_arguments)]
fn draw_clip(app: &mut SplinxApp, ui: &mut Ui, clip: &Rect, r: Rect, c: &Clip, tint: Color32, selected: bool, hot: bool, folded: bool, t: &Tokens) {
    let p = ui.painter().with_clip_rect(*clip);
    let made = c.status == Status::Made;
    let a = if t.dark { 0.20 } else { 0.11 } + if selected { 0.10 } else { 0.0 } + if hot { 0.05 } else { 0.0 };
    let rounding = CornerRadius::same(5);
    p.rect_filled(r, rounding, tint.gamma_multiply(a));
    if made {
        p.rect_stroke(
            r,
            rounding,
            Stroke::new(if selected { 1.6 } else { 1.0 }, tint.gamma_multiply(if selected { 1.0 } else { 0.5 })),
            StrokeKind::Inside,
        );
    } else {
        dashed_rect(&p, r.shrink(0.5), Stroke::new(1.0, if matches!(c.status, Status::Failed(_)) { t.error } else { tint.gamma_multiply(0.7) }));
    }
    if folded {
        return;
    }
    let label_h = if r.height() > 40.0 { 15.0 } else { 0.0 };
    let wave = Rect::from_min_max(pos2(r.left() + 1.0, r.top() + label_h + 2.0), pos2(r.right() - 1.0, r.bottom() - 3.0));
    if made && let Some(path) = &c.path {
        let key = Key::cleaned(path, app.narration.audio.rate(), c.tempo, c.clean.as_ref());
        if let Some(l) = app.narration.audio.load(&key) {
            waveform(ui, &p, clip, wave, r, c, &l, tint, app.narration.view.zoom, t);
        }
    } else if c.status == Status::Making {
        // a quiet sweep while the sound is made
        let time = ui.ctx().input(|i| i.time) as f32;
        let w = (r.width() * 0.3).max(20.0);
        let x = r.left() + (time * 0.6).fract() * (r.width() + w) - w;
        let band = Rect::from_min_max(pos2(x.max(r.left()), wave.center().y - 1.0), pos2((x + w).min(r.right()), wave.center().y + 1.0));
        p.rect_filled(band, CornerRadius::same(1), tint.gamma_multiply(0.6));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else {
        p.line_segment([pos2(r.left() + 4.0, wave.center().y), pos2(r.right() - 4.0, wave.center().y)], Stroke::new(1.0, tint.gamma_multiply(0.35)));
    }
    words_layer(app, ui, &p, r, wave, c, tint, t);
    // the bed's fades: a ramp over the fade in and the fade out
    let z = app.narration.view.zoom as f32;
    let ramp = Stroke::new(1.2, tint.gamma_multiply(0.9));
    if c.fade_in > 0.0 {
        p.line_segment([r.left_bottom(), pos2(r.left() + c.fade_in as f32 * z, r.top())], ramp);
    }
    if c.fade_out > 0.0 {
        p.line_segment([pos2(r.right() - c.fade_out as f32 * z, r.top()), r.right_bottom()], ramp);
    }
    if label_h > 0.0 && r.width() > 34.0 {
        let mut x = r.left() + 6.0;
        let cy = r.top() + 9.0;
        let lr = Rect::from_min_max(pos2(r.left() + 4.0, r.top()), pos2(r.right() - 4.0, r.top() + label_h + 2.0));
        let lp = p.with_clip_rect(lr.intersect(*clip));
        // the icons too stay inside the clip's visible part of the lane (never over the track headers)
        let mut icons = ui.new_child(egui::UiBuilder::new().max_rect(lr));
        icons.set_clip_rect(lr.intersect(*clip));
        if matches!(c.source, Source::Script(_)) {
            crate::icons::paint(&icons, "lock", Rect::from_center_size(pos2(x + 4.0, cy), vec2(9.0, 9.0)), t.text_dim);
            x += 12.0;
        }
        if c.pin.is_some() {
            crate::icons::paint(&icons, "pin", Rect::from_center_size(pos2(x + 4.0, cy), vec2(10.0, 10.0)), tint);
            x += 12.0;
        }
        // anchored on a word: "on lambda" (struck through in red when the word was edited away)
        if let Some((i, lost)) = c.anchor
            && let Some(w) = c.text.as_deref().and_then(|tx| tx.split_whitespace().nth(i))
        {
            let word = w.trim_matches(|ch: char| !ch.is_alphanumeric());
            let chip = format!("{} {word}", tl!("on"));
            let color = if lost { t.error } else { t.accent };
            let g = lp.layout_no_wrap(chip, theme::semibold(10.0), color);
            let cr = Rect::from_min_size(pos2(x, cy - 7.0), vec2(g.size().x + 10.0, 14.0));
            lp.rect_filled(cr, CornerRadius::same(7), color.gamma_multiply(0.16));
            lp.galley(pos2(cr.left() + 5.0, cy - g.size().y / 2.0), g, color);
            if lost {
                lp.line_segment([pos2(cr.left() + 4.0, cy), pos2(cr.right() - 4.0, cy)], Stroke::new(1.0, color));
            }
            x = cr.right() + 5.0;
        }
        let text = if c.looped { format!("{} · {}", tl!("looped"), c.label) } else { c.label.replace('\n', " ") };
        let color = if selected { t.text_strong } else { t.text };
        let galley = lp.layout_no_wrap(text, FontId::proportional(11.0), color);
        lp.galley(pos2(x, cy - galley.size().y / 2.0), galley, color);
    }
}

/// Below this many points a second words are not drawn (they would be a blur).
const WORD_TICKS_ZOOM: f64 = 45.0;

/// A spoken clip's words: a faint tick where each starts and, with room, its label; the word being spoken lit while
/// playing; the anchor word marked. Only the words in view are drawn.
#[allow(clippy::too_many_arguments)]
fn words_layer(app: &SplinxApp, ui: &Ui, p: &egui::Painter, r: Rect, wave: Rect, c: &Clip, tint: Color32, t: &Tokens) {
    let zoom = app.narration.view.zoom;
    let Some(words) = c.words.as_ref().filter(|w| c.text.as_deref().is_some_and(|tx| w.fits(tx))) else { return };
    let x_at = |file_t: f64| r.left() + ((c.out(file_t) - c.start) * zoom) as f32;
    let playing = app.narration.audio.driving;
    let now = if playing { super::playhead(app) } else { f64::NAN };
    let current = if playing { c.word_at(now) } else { None };
    if zoom < WORD_TICKS_ZOOM && current.is_none() && c.anchor.is_none() {
        return;
    }
    let view = p.clip_rect();
    // the words in view: binary search from the left edge
    let left_t = c.offset + f64::from(view.left() - r.left()) / zoom * c.tempo;
    let first = words.list.partition_point(|w| w.end < left_t);
    let font = FontId::proportional(9.5);
    let show = zoom >= WORD_TICKS_ZOOM;
    let mut last_label = f32::NEG_INFINITY;
    for (i, w) in words.list.iter().enumerate().skip(first) {
        let (a, b) = (x_at(w.start), x_at(w.end));
        if a > view.right() {
            break;
        }
        let lit = current == Some(i);
        let anchored = c.anchor.is_some_and(|(k, _)| k == i);
        if lit {
            let hr = Rect::from_min_max(pos2(a, wave.top()), pos2(b.max(a + 2.0), wave.bottom()));
            p.rect_filled(hr, CornerRadius::same(3), t.accent.gamma_multiply(if t.dark { 0.32 } else { 0.22 }));
        }
        if show || anchored {
            let color = if anchored { t.accent } else { tint.gamma_multiply(if t.dark { 0.45 } else { 0.38 }) };
            p.line_segment([pos2(a, wave.top()), pos2(a, wave.bottom())], Stroke::new(if anchored { 1.5 } else { 1.0 }, color));
            if anchored {
                let d = pos2(a, wave.top());
                p.add(Shape::convex_polygon(
                    vec![d + vec2(0.0, -3.5), d + vec2(3.5, 0.0), d + vec2(0.0, 3.5), d + vec2(-3.5, 0.0)],
                    t.accent,
                    Stroke::NONE,
                ));
            }
        }
        if (show || lit) && a > last_label {
            let next = words.list.get(i + 1).map_or(f32::INFINITY, |n| x_at(n.start));
            let color = if lit {
                t.text_strong
            } else if anchored {
                t.accent
            } else {
                t.text_dim
            };
            let g = p.layout_no_wrap(w.text.clone(), if lit { theme::semibold(9.5) } else { font.clone() }, color);
            if a + 3.0 + g.size().x <= next - 2.0 || lit {
                let y = wave.bottom() - g.size().y - 1.0;
                if lit {
                    let bg = Rect::from_min_size(pos2(a + 1.0, y - 1.0), g.size() + vec2(4.0, 2.0));
                    p.rect_filled(bg, CornerRadius::same(3), t.panel.gamma_multiply(0.9));
                }
                last_label = a + 3.0 + g.size().x;
                p.galley(pos2(a + 3.0, y), g, color);
            }
        }
    }
    if current.is_some() {
        ui.ctx().request_repaint();
    }
}

/// A dashed outline (a line not made yet).
fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for w in pts.windows(2) {
        p.extend(Shape::dashed_line(&[w[0], w[1]], stroke, 4.0, 3.0));
    }
}

/// The waveform of `c` in `wave`, one physical pixel column at a time: the peak envelope mirrored about the middle
/// (lighter) and the RMS inside it (stronger), heights by [`wave_height`] against the clip's peak.
#[allow(clippy::too_many_arguments)]
pub(crate) fn waveform(
    ui: &Ui,
    p: &egui::Painter,
    clip: &Rect,
    wave: Rect,
    r: Rect,
    c: &Clip,
    l: &super::audio::Loaded,
    tint: Color32,
    zoom: f64,
    t: &Tokens,
) {
    let ppp = ui.ctx().pixels_per_point();
    let col = 1.0 / ppp;
    let visible = wave.intersect(*clip);
    if visible.width() <= 0.0 || visible.height() <= 2.0 {
        return;
    }
    let rate = f64::from(l.audio.rate);
    // the sound's frame at the clip's left edge
    let offset = c.offset / c.tempo.max(0.25) * rate;
    let per = f64::from(col) / zoom * rate;
    // snap columns to the pixel grid
    let x0 = ((visible.left() * ppp).floor() / ppp).max(r.left());
    let n = ((visible.right() - x0) / col).ceil().max(0.0) as usize;
    let mid = wave.center().y;
    let half = wave.height() * 0.44;
    let (outer, inner) =
        if t.dark { (tint.gamma_multiply(0.34), tint.gamma_multiply(0.78)) } else { (tint.gamma_multiply(0.3), tint.gamma_multiply(0.78)) };
    // heights relative to the clip's own peak (the pyramid's top bucket)
    let top = l.peaks.peak();
    let mut mesh = egui::Mesh::default();
    let mut buckets = Vec::with_capacity(n);
    let start = offset + f64::from(x0 - r.left()) / zoom * rate;
    l.peaks.columns(&l.audio, start, per, n, &mut buckets);
    for (k, b) in buckets.iter().enumerate() {
        if b.max <= b.min && b.sq <= 0.0 {
            continue;
        }
        let x = x0 + k as f32 * col;
        let ph = (wave_height(b.peak(), top) * half).max(0.5 / ppp);
        let rh = wave_height(b.rms(), top) * half;
        mesh.add_colored_rect(Rect::from_min_max(pos2(x, mid - ph), pos2(x + col, mid + ph)), outer);
        if rh > 0.0 {
            mesh.add_colored_rect(Rect::from_min_max(pos2(x, mid - rh), pos2(x + col, mid + rh)), inner);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The captions lane: each cue a calm block with its text, its reading speed checked (amber when too fast), a mark
/// when edited by hand; its edges drag, a double-click edits its text, its menu splits, merges and re-flows.
fn captions_lane(app: &mut SplinxApp, ui: &mut Ui, r: Rect, asm: &Assembly, t: &Tokens) {
    if r.height() <= 0.0 {
        return;
    }
    let v = app.narration.view.clone();
    let x_of = |s: f64| r.left() + ((s - v.scroll) * v.zoom) as f32;
    let t_of = |x: f32| v.scroll + f64::from(x - r.left()) / v.zoom;
    let clip = r.intersect(ui.clip_rect());
    let p = ui.painter().with_clip_rect(clip);
    let folded = v.collapsed[3];
    let max_cps = asm.narration.captions.style.max_cps;
    let playing_at = if app.narration.audio.driving { Some(super::playhead(app)) } else { None };
    let mut act: Option<(&'static str, Source, usize, Value)> = None;
    for (k, q) in asm.cues.iter().enumerate() {
        // a dragged edge shows where it would land
        let (mut qa, mut qb) = (q.cue.start, q.cue.end);
        if let Some(Drag::CueEdge { source, index, end, t: at }) = &app.narration.drag
            && *source == q.source
            && *index == q.index
        {
            if *end {
                qb = *at;
            } else {
                qa = *at;
            }
        }
        let (a, b) = (x_of(qa), x_of(qb));
        if b < r.left() || a > r.right() {
            continue;
        }
        let cr = Rect::from_min_max(pos2(a + 1.0, r.top() + 4.0), pos2((b - 1.0).max(a + 2.0), r.bottom() - 4.0));
        let selected = v.selected == Some(q.source);
        let cps = q.cue.chars() as f64 / (qb - qa).max(1e-3);
        let fast = cps > max_cps;
        let live = playing_at.is_some_and(|ph| qa <= ph && ph < qb);
        let edge = if fast { t.warning } else { t.track_caption };
        p.rect_filled(
            cr,
            CornerRadius::same(4),
            t.track_caption.gamma_multiply(if selected || live {
                0.28
            } else if t.dark {
                0.16
            } else {
                0.10
            }),
        );
        p.rect_stroke(
            cr,
            CornerRadius::same(4),
            Stroke::new(if fast { 1.4 } else { 1.0 }, edge.gamma_multiply(if selected || fast { 0.95 } else { 0.35 })),
            StrokeKind::Inside,
        );
        if q.edited {
            // edited by hand: a small folded corner
            let c0 = cr.right_top();
            p.add(Shape::convex_polygon(vec![c0 + vec2(-7.0, 0.0), c0, c0 + vec2(0.0, 7.0)], t.track_caption.gamma_multiply(0.9), Stroke::NONE));
        }
        let editing = matches!(&app.narration.cue_edit, Some((s, i, _)) if *s == q.source && *i == q.index);
        if editing {
            let mut done: Option<bool> = None;
            if let Some((_, _, buf)) = app.narration.cue_edit.as_mut() {
                let er = Rect::from_min_max(pos2(cr.left(), cr.top()), pos2(cr.right().max(cr.left() + 220.0), cr.bottom()));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(er));
                let te = child.add(
                    egui::TextEdit::singleline(buf)
                        .font(FontId::proportional(11.0))
                        .desired_width(er.width() - 4.0)
                        .id(ui.id().with("tracks-cue-edit")),
                );
                if !te.has_focus() && !te.lost_focus() {
                    te.request_focus();
                }
                if te.lost_focus() {
                    done = Some(ui.input(|i| !i.key_pressed(egui::Key::Escape)));
                }
            }
            if let Some(commit) = done
                && let Some((s, i, text)) = app.narration.cue_edit.take()
                && commit
                && text.trim() != q.cue.text.replace('\n', " ")
            {
                act = Some(("edit", s, i, json!({"text": text})));
            }
            continue;
        }
        if !folded && cr.width() > 34.0 {
            let text = q.cue.text.replace('\n', " / ");
            let galley = p.layout_no_wrap(text, FontId::proportional(10.5), t.text);
            let tp = p.with_clip_rect(cr.shrink2(vec2(5.0, 0.0)).intersect(clip));
            tp.galley(pos2(cr.left() + 6.0, cr.top() + 3.0), galley, t.text);
            // its reading speed, under the text
            if cr.width() > 60.0 {
                let label = format!("{cps:.0} {}", tl!("cps"));
                tp.text(
                    pos2(cr.left() + 6.0, cr.bottom() - 2.0),
                    Align2::LEFT_BOTTOM,
                    label,
                    theme::mono(8.5),
                    if fast { t.warning } else { t.text_dim },
                );
            }
        }
        let resp = ui.interact(cr.intersect(r), ui.id().with(("tracks-cue", k)), Sense::click());
        let fast_note =
            if fast { format!("\n{} {cps:.1} {} {max_cps:.0})", tl!("Too fast to read:"), tl!("characters a second (limit")) } else { String::new() };
        let tip = format!(
            "{}\n{} – {} · {cps:.1} {}{fast_note}{}\n{}",
            q.cue.text,
            clock(qa),
            clock(qb),
            tl!("characters a second"),
            if q.edited { format!("\n{}", tl!("Edited by hand")) } else { String::new() },
            tl!("Drag its edges to retime it; double-click to edit its text"),
        );
        let resp = resp.on_hover_text(tip);
        if resp.clicked() {
            super::select(app, Some(q.source));
        }
        if resp.double_clicked() {
            app.narration.cue_edit = Some((q.source, q.index, q.cue.text.replace('\n', " ")));
        }
        let at_x = resp.interact_pointer_pos().map(|p| p.x);
        resp.context_menu(|ui| {
            if ui.button(tl!("Edit text")).clicked() {
                app.narration.cue_edit = Some((q.source, q.index, q.cue.text.replace('\n', " ")));
                ui.close();
            }
            let n = q.cue.text.split_whitespace().count();
            if n > 1 {
                // split before the word under the pointer (by its time), else in the middle
                let at = at_x
                    .map(t_of)
                    .map(|tt| {
                        if q.cue.words.len() == n {
                            q.cue.words.partition_point(|w| w.start < tt)
                        } else {
                            ((tt - q.cue.start) / (q.cue.end - q.cue.start).max(1e-3) * n as f64).round() as usize
                        }
                    })
                    .unwrap_or(n / 2)
                    .clamp(1, n - 1);
                let word = q.cue.text.split_whitespace().nth(at).unwrap_or("");
                if ui.button(format!("{} “{word}”", tl!("Split before"))).clicked() {
                    act = Some(("split", q.source, q.index, json!({"at": at + 1})));
                    ui.close();
                }
            }
            let has_next = asm.cues.iter().any(|o| o.source == q.source && o.index == q.index + 1);
            if ui.add_enabled(has_next, egui::Button::new(tl!("Merge with next"))).clicked() {
                act = Some(("merge", q.source, q.index, json!({})));
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(q.edited, egui::Button::new(tl!("Re-flow this line's captions")))
                .on_hover_text(tl!("Drop the hand edits: the cues flow from the line again"))
                .clicked()
            {
                act = Some(("reflow", q.source, q.index, json!({})));
                ui.close();
            }
        });
        // the edges: drag to retime the cue
        if !folded {
            for end in [false, true] {
                let x = if end { cr.right() } else { cr.left() };
                let hr = Rect::from_min_max(pos2(x - EDGE, cr.top()), pos2(x + EDGE, cr.bottom())).intersect(r);
                let h = ui.interact(hr, ui.id().with(("tracks-cue-edge", k, end)), Sense::drag());
                if h.hovered() || h.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    p.line_segment([pos2(x, cr.top() + 3.0), pos2(x, cr.bottom() - 3.0)], Stroke::new(2.0, t.track_caption));
                }
                if h.dragged()
                    && let Some(pt) = h.interact_pointer_pos()
                {
                    let raw = t_of(pt.x);
                    let snapped = snap_word(&q.cue, raw, v.zoom).unwrap_or(raw);
                    app.narration.drag = Some(Drag::CueEdge { source: q.source, index: q.index, end, t: snapped });
                }
                if h.drag_stopped()
                    && let Some(Drag::CueEdge { t: at, .. }) = app.narration.drag.take()
                {
                    act = Some(("edit", q.source, q.index, if end { json!({"end": at}) } else { json!({"start": at}) }));
                }
            }
        }
    }
    if let Some((what, src, index, mut extra)) = act {
        let id = match what {
            "split" => "narration.caption.split",
            "merge" => "narration.caption.merge",
            "reflow" => "narration.caption.reflow",
            _ => "narration.caption.edit",
        };
        if let (Some(o), Value::Object(m)) = (extra.as_object_mut(), super::source_json(src)) {
            o.extend(m);
            if what != "reflow" {
                o.insert("cue".into(), json!(index));
            }
        }
        if let Err(e) = super::run(app, id, extra) {
            app.status(e);
        }
    }
}

/// A cue edge dragged near a word's start or end snaps to it (within a few points).
fn snap_word(q: &splinx_doc::captions::Cue, t: f64, zoom: f64) -> Option<f64> {
    let reach = f64::from(SNAP) / zoom;
    q.words.iter().flat_map(|w| [w.start, w.end]).filter(|x| (x - t).abs() < reach).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ruler_steps_with_the_zoom_and_clocks_read_well() {
        assert_eq!(ruler_step(40.0), (2.0, 0.4));
        assert_eq!(ruler_step(700.0), (0.1, 0.05));
        assert_eq!(ruler_step(2.0), (60.0, 12.0));
        assert_eq!(clock(72.4), "1:12.40");
        assert_eq!(clock(3725.0), "1:02:05.00");
        assert_eq!(clock(f64::NAN), "0:00.00");
        assert!(level(1.0) == 1.0 && level(0.0) == 0.0 && (level(0.5) - 0.888).abs() < 0.01);
    }

    #[test]
    fn waveforms_are_drawn_relative_to_the_clips_peak() {
        // the peak fills the lane, whatever the take's loudness
        assert_eq!(wave_height(0.25, 0.25), 1.0);
        assert_eq!(wave_height(-0.8, 0.8), 1.0);
        // (a / P)^0.6: half the peak is 0.66 of the height, a tenth 0.25: syllables and pauses stay distinct
        assert!((wave_height(0.5, 1.0) - 0.5f32.powf(0.6)).abs() < 1e-6);
        assert!((wave_height(0.1, 1.0) - 0.251).abs() < 1e-3);
        // where the dB scale squeezed a 20 dB swing into 0.37 of the height, this keeps 0.75
        let db_swing = level(1.0) - level(0.1);
        let swing = wave_height(1.0, 1.0) - wave_height(0.1, 1.0);
        assert!(swing > db_swing * 1.9, "{swing} vs {db_swing}");
        assert_eq!((wave_height(0.0, 1.0), wave_height(0.3, 0.0), wave_height(f32::NAN, 1.0)), (0.0, 0.0, 0.0));
    }
}
