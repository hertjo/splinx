//! Present mode (View › Present, F5): an animation script's slides, full screen.
//!
//! The animation the Script panel recorded ([`crate::script_timeline`]) is shown alone: the window
//! goes full screen with the panels, rulers and tool bars hidden, and the canvas fits the
//! artboard on black. Each slide (`sx.slide`; an animation without slides is one) plays on → /
//! Space / PageDown / Enter / a click and then holds its last frame; a slide marked `loop` plays
//! its span over and over while it is shown. A slide still playing finishes at once on the next
//! press. ← / PageUp / Backspace jump back to the previous slide's last frame at once, Home to the
//! start of the first slide (waiting for a press), End to the last slide's end; digits then Enter
//! go to that slide; B (or .) blanks the screen; Esc or F5 leave. Presenter remotes send
//! PageUp / PageDown, so they work as they are.
//!
//! A slide plays with its sound: the narration, sounds and music of its span (the holds included) come from the
//! speakers and their clock drives the frames, as in the timeline; going on, back or blank stops it. A looping slide
//! plays silent.
//!
//! The control channel: `script.present {on?, slide?, step?}` and `script.timeline.seek {slide}`;
//! `script.status` has the slide shown (`timeline.slide`) and `timeline.presenting`.

use egui::{Color32, Key, Rect};
use serde_json::{Value, json};

use crate::SplinxApp;
use crate::script_timeline::{self, SlideSpan};

/// Where a slide shows when it is gone to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// From its start, playing.
    Play,
    /// At its last frame (a looping slide plays on).
    Hold,
    /// At its first frame, waiting for a press.
    Ready,
}

/// What the slide shown is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Ready,
    /// Playing since `since` (ms) from frame `from`.
    Playing {
        since: f64,
        from: usize,
    },
    Held,
}

/// The presentation under way.
#[derive(Clone, Debug)]
pub struct Present {
    /// The slide shown (0-based).
    pub slide: usize,
    pub phase: Phase,
    /// The screen is blanked (B).
    pub blank: bool,
    /// Digits typed so far (then Enter goes to that slide).
    pub typed: String,
    /// The screen mode and full-screen state to go back to.
    screen_mode: u8,
    was_fullscreen: bool,
    /// The window's full-screen state to set next frame (commands have no context).
    fullscreen: Option<bool>,
}

pub fn active(app: &SplinxApp) -> bool {
    app.script.present.is_some()
}

/// The slide shown (0-based) while presenting.
pub fn slide(app: &SplinxApp) -> Option<usize> {
    app.script.present.as_ref().map(|p| p.slide)
}

/// `script.status`'s `timeline.presenting` (null: not presenting).
pub fn status(app: &SplinxApp) -> Value {
    let Some(p) = &app.script.present else { return Value::Null };
    let phase = match p.phase {
        Phase::Ready => "ready",
        Phase::Playing { .. } => "playing",
        Phase::Held => "held",
    };
    json!({"slide": p.slide + 1, "slides": app.script.timeline.deck().len(), "phase": phase, "blank": p.blank})
}

/// Start presenting (at slide `at`, held; default: the first, playing).
pub fn start(app: &mut SplinxApp, at: Option<usize>) -> Result<(), String> {
    if !app.script.timeline.ready() {
        return Err("nothing to present: run an animation script (sx.Anim, with sx.slide marks for slides)".into());
    }
    script_timeline::bring_forward(app);
    app.script.timeline.playing = None;
    if app.script.present.is_none() {
        app.script.present = Some(Present {
            slide: 0,
            phase: Phase::Held,
            blank: false,
            typed: String::new(),
            screen_mode: app.ui.screen_mode,
            was_fullscreen: false,
            fullscreen: Some(true),
        });
        app.ui.screen_mode = 3;
    }
    match at {
        Some(i) => go(app, i, How::Hold),
        None => go(app, 0, How::Play),
    }
    Ok(())
}

/// Leave Present mode: the screen as it was.
pub fn stop(app: &mut SplinxApp) {
    silence(app);
    let Some(p) = app.script.present.take() else { return };
    app.ui.screen_mode = p.screen_mode;
    if !p.was_fullscreen {
        app.pending_fullscreen = Some(false);
    }
    // Fit the artboard in the window again with the panels back.
    if let Some(v) = app.view_mut() {
        v.fitted = false;
    }
}

/// Go to slide `i` (0-based, clamped).
pub fn go(app: &mut SplinxApp, i: usize, how: How) {
    let deck = app.script.timeline.deck();
    let Some(last) = deck.len().checked_sub(1) else { return };
    let i = i.min(last);
    let Some(s) = deck.get(i).copied() else { return };
    let Some(p) = app.script.present.as_mut() else { return };
    p.slide = i;
    let k = match how {
        How::Ready => {
            p.phase = Phase::Ready;
            s.start
        }
        How::Hold if !s.looping => {
            p.phase = Phase::Held;
            s.hold
        }
        _ => {
            p.phase = Phase::Playing { since: crate::now_ms(), from: s.start };
            s.start
        }
    };
    let _ = script_timeline::show_frame(app, k);
}

/// The next press: play the slide waiting, finish the one playing, or play the next.
pub fn next(app: &mut SplinxApp) {
    let deck = app.script.timeline.deck();
    let Some(p) = app.script.present.as_ref() else { return };
    let (i, phase) = (p.slide, p.phase);
    let looping = deck.get(i).is_some_and(|s| s.looping);
    match phase {
        Phase::Ready => go(app, i, How::Play),
        Phase::Playing { .. } if !looping => go(app, i, How::Hold),
        _ if i + 1 < deck.len() => go(app, i + 1, How::Play),
        _ => {}
    }
}

/// Back: the slide before, at its end (the first slide: its start, waiting).
pub fn back(app: &mut SplinxApp) {
    let Some(i) = slide(app) else { return };
    if i > 0 { go(app, i - 1, How::Hold) } else { go(app, 0, How::Ready) }
}

/// The frame a slide playing since `since` from `from` shows at `now`, and whether it has ended.
pub fn play_frame(s: SlideSpan, fps: f64, since: f64, from: usize, now: f64) -> (usize, bool) {
    let steps = ((now - since).max(0.0) / 1000.0 * fps).floor();
    let steps = if steps.is_finite() { steps.min(1.0e9) as usize } else { 0 };
    let k = from.saturating_add(steps);
    if k < s.hold {
        return (k, false);
    }
    if s.looping && s.hold > s.start {
        // Round the span again: start … hold − 1, then start (the hold frame is the start's twin).
        return (s.start + (k - s.start) % (s.hold - s.start), false);
    }
    (s.hold, true)
}

/// Per frame: the window's full-screen state, and the slide playing.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    if let Some(on) = app.pending_fullscreen.take() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }
    let Some(p) = app.script.present.as_mut() else { return };
    if let Some(on) = p.fullscreen.take() {
        p.was_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if on && !p.was_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }
    let tl = &app.script.timeline;
    if !tl.doc.is_some_and(|uid| app.session.documents().iter().any(|d| d.uid == uid)) {
        // The animation's document closed: nothing left to present.
        stop(app);
        return;
    }
    if !tl.ready() {
        return;
    }
    let Some(p) = app.script.present.as_ref() else { return };
    let (slide, blank) = (p.slide, p.blank);
    let playing = match p.phase {
        Phase::Playing { since, from } => Some((since, from)),
        _ => None,
    };
    // a slide gone from (on, back) or blanked: its sound stops
    if app.narration.present_sound.is_some() && (blank || app.narration.present_sound.map(|(s, _)| s) != playing.map(|(s, _)| s)) {
        silence(app);
    }
    let Some((since, from)) = playing else { return };
    let Some(s) = app.script.timeline.deck().get(slide).copied() else { return };
    let heard = if blank { None } else { sounding(app, s, since, from) };
    let (k, ended) = heard.unwrap_or_else(|| play_frame(s, app.script.timeline.fps, since, from, crate::now_ms()));
    let tl = &app.script.timeline;
    if k != tl.current {
        let _ = script_timeline::show_frame(app, k);
    }
    if ended {
        silence(app);
        if let Some(p) = app.script.present.as_mut() {
            p.phase = Phase::Held;
        }
    } else {
        let rate = app.script.timeline.fps.clamp(0.1, 120.0);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(1.0 / rate));
    }
}

/// A slide playing with sound (not looping, something to hear, speakers there): the frame its sound's clock is at
/// and whether the slide (to its last frame, its holds included) ended. Started on its first call for a slide.
fn sounding(app: &mut SplinxApp, s: SlideSpan, since: f64, from: usize) -> Option<(usize, bool)> {
    if s.looping || app.narration.asm.clips.is_empty() || app.services.open_audio.is_none() {
        return None;
    }
    let asm = app.narration.asm.clone();
    let tl = &app.script.timeline;
    // from the frame shown (a slide unblanked goes on where it was)
    let (a, b) = (asm.frame_time(tl, tl.current.clamp(from.min(s.hold), s.hold)), asm.frame_time(tl, s.hold));
    let now = crate::now_ms();
    if app.narration.present_sound.map(|(x, _)| x) != Some(since) {
        let open = app.services.open_audio.as_mut();
        let t = app.narration.audio.ensure_output(open);
        if !app.narration.audio.has_device() {
            return None;
        }
        t.set_loop(None);
        t.set_speed(1.0);
        app.narration.audio.update_program(&asm);
        t.play_from(a);
        app.narration.present_sound = Some((since, b));
    }
    app.narration.audio.pump(now);
    let t = app.narration.audio.transport.as_ref()?;
    let pos = t.position(now);
    if pos >= b - 1e-3 || !t.playing() {
        return Some((s.hold, true));
    }
    Some((asm.frame_playing(tl, pos).clamp(from.min(s.hold), s.hold), false))
}

/// Stop a slide's sound.
fn silence(app: &mut SplinxApp) {
    if app.narration.present_sound.take().is_some()
        && let Some(t) = &app.narration.audio.transport
    {
        t.pause();
    }
}

/// The keys while presenting: every key is the presentation's (true: presenting).
pub fn handle_keys(app: &mut SplinxApp, ctx: &egui::Context) -> bool {
    if !active(app) {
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
    // Nothing else sees them (no tool or shortcut fires behind the presentation).
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    for (key, m) in keys {
        if m.command || m.ctrl || m.alt {
            continue;
        }
        key_press(app, key);
        if !active(app) {
            break;
        }
    }
    true
}

/// One key pressed while presenting.
pub fn key_press(app: &mut SplinxApp, key: Key) {
    let Some(p) = app.script.present.as_mut() else { return };
    if let Some(d) = digit(key) {
        if p.typed.len() < 4 {
            p.typed.push(char::from(b'0' + d));
        }
        return;
    }
    if !p.typed.is_empty() {
        match key {
            Key::Enter => {
                let n: usize = p.typed.parse().unwrap_or(0);
                p.typed.clear();
                if n > 0 {
                    go(app, n - 1, How::Hold);
                }
                return;
            }
            Key::Backspace => {
                p.typed.pop();
                return;
            }
            Key::Escape => {
                p.typed.clear();
                return;
            }
            _ => p.typed.clear(),
        }
    }
    match key {
        Key::ArrowRight | Key::ArrowDown | Key::Space | Key::PageDown | Key::Enter | Key::N => next(app),
        Key::ArrowLeft | Key::ArrowUp | Key::PageUp | Key::Backspace | Key::P => back(app),
        Key::Home => go(app, 0, How::Ready),
        Key::End => go(app, usize::MAX, How::Hold),
        Key::B | Key::Period => {
            if let Some(p) = app.script.present.as_mut() {
                p.blank = !p.blank;
            }
        }
        Key::Escape | Key::F5 => stop(app),
        _ => {}
    }
}

fn digit(k: Key) -> Option<u8> {
    const DIGITS: [Key; 10] = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
    DIGITS.iter().position(|d| *d == k).map(|i| i as u8)
}

/// Fit the artboard to `rect` with no margin (the canvas while presenting).
pub fn fit(app: &mut SplinxApp, rect: Rect) {
    let Some(target) = app.session.active().and_then(|st| st.doc.artboards.first().map(|a| a.rect)) else { return };
    let Some(v) = app.view_mut() else { return };
    v.center = target.center();
    v.rotation = 0.0;
    let zx = f64::from(rect.width()) / target.width().max(1.0);
    let zy = f64::from(rect.height()) / target.height().max(1.0);
    v.zoom = zx.min(zy).clamp(0.0313, 640.0);
    v.fitted = false;
}

/// Over the slide: the screen blanked, the digits typed so far.
pub fn paint_over(app: &SplinxApp, ui: &egui::Ui, rect: Rect) {
    let Some(p) = &app.script.present else { return };
    let painter = ui.painter_at(rect);
    if p.blank {
        painter.rect_filled(rect, 0.0, Color32::BLACK);
    }
    if !p.typed.is_empty() {
        let text = format!("{} {}", tl!("Slide"), p.typed);
        let pos = egui::pos2(rect.right() - 20.0, rect.top() + 20.0);
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(22.0), Color32::from_gray(235));
        let r = Rect::from_min_size(pos - egui::vec2(galley.size().x, 0.0), galley.size()).expand(8.0);
        painter.rect_filled(r, 6.0, Color32::from_black_alpha(170));
        painter.galley(r.min + egui::vec2(8.0, 8.0), galley, Color32::from_gray(235));
    }
}

/// `script.present {on?, slide?, step?}`.
pub fn command(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let at = match p.get("slide") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = app.script.timeline.deck().len();
            let i = v.as_u64().and_then(|i| usize::try_from(i).ok()).filter(|i| (1..=n.max(1)).contains(i));
            Some(i.ok_or_else(|| format!("slide must be 1 to {}", n.max(1)))? - 1)
        }
    };
    let step = p.get("step").and_then(Value::as_str);
    let on = p.get("on").and_then(Value::as_bool).unwrap_or(if step.is_some() || at.is_some() { true } else { !active(app) });
    if !on {
        stop(app);
        return Ok(json!({"presenting": false}));
    }
    if !active(app) || at.is_some() {
        start(app, at)?;
    }
    match step {
        None => {}
        Some("next") => next(app),
        Some("back") => back(app),
        Some("first") => go(app, 0, How::Ready),
        Some("last") => go(app, usize::MAX, How::Hold),
        Some("blank") => {
            if let Some(p) = app.script.present.as_mut() {
                p.blank = !p.blank;
            }
        }
        Some(s) => return Err(format!("step must be next, back, first, last or blank, not {s:?}")),
    }
    Ok(json!({"presenting": true, "status": status(app)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> SplinxApp {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 100, "height": 50})).unwrap();
        app
    }

    /// Records `n` frames at 10 fps (frame k draws k + 1 rectangles), with `slides`.
    fn record(app: &mut SplinxApp, n: usize, slides: Value) {
        let duration = (n - 1) as f64 / 10.0;
        app.run("script.timeline.begin", json!({"name": "talk", "frames": n, "fps": 10, "duration": duration, "loop": false, "slides": slides}))
            .unwrap();
        for k in 0..n {
            for i in 0..=k {
                app.run("shape.rectangle", json!({"x": i, "y": 10, "width": 1, "height": 5})).unwrap();
            }
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k + 1 < n})).unwrap();
        }
        app.run("script.timeline.end", json!({})).unwrap();
    }

    /// 21 frames over 2 s: three slides ending at 0.5 s, 1.5 s (looping from 0.5 s) and 2 s.
    fn talk() -> SplinxApp {
        let mut app = app();
        record(
            &mut app,
            21,
            json!([
                {"label": "one", "start": 0.0, "end": 0.5},
                {"label": "idle", "start": 0.5, "end": 1.5, "loop": true},
                {"label": "three", "start": 1.5, "end": 2.0},
            ]),
        );
        app
    }

    fn shown(app: &SplinxApp) -> usize {
        app.script.timeline.current
    }

    fn phase(app: &SplinxApp) -> Phase {
        app.script.present.as_ref().unwrap().phase
    }

    /// Pretend the slide has been playing for `ms`, then poll.
    fn after(app: &mut SplinxApp, ms: f64) {
        if let Some(Present { phase: Phase::Playing { since, .. }, .. }) = app.script.present.as_mut() {
            *since -= ms;
        }
        poll(app, &egui::Context::default());
    }

    /// One headless frame delivering `keys` to the app's key handling.
    fn press(app: &mut SplinxApp, keys: &[Key]) {
        let ctx = egui::Context::default();
        let events = keys
            .iter()
            .flat_map(|&key| {
                [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() })
            })
            .collect();
        ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| crate::shortcuts::handle(app, ui.ctx())).textures_delta.clear();
    }

    #[test]
    fn slides_come_with_the_timeline_in_frames() {
        let app = talk();
        let tl = &app.script.timeline;
        assert_eq!(tl.slides.len(), 3);
        let deck: Vec<(usize, usize, bool)> = tl.deck().iter().map(|s| (s.start, s.hold, s.looping)).collect();
        assert_eq!(deck, [(0, 5, false), (5, 15, true), (15, 20, false)]);
        assert_eq!((tl.slide_at(0), tl.slide_at(5), tl.slide_at(6), tl.slide_at(20)), (Some(0), Some(0), Some(1), Some(2)));
        let st = crate::script_timeline::status(&app);
        assert_eq!(st["slides"][1]["holdFrame"], 16);
        assert_eq!(st["slides"][1]["loop"], true);
        assert!(st["presenting"].is_null());
    }

    #[test]
    fn without_slides_the_animation_is_one() {
        let mut app = app();
        record(&mut app, 5, Value::Null);
        assert!(app.script.timeline.slides.is_empty());
        assert_eq!(app.script.timeline.deck(), [SlideSpan { start: 0, hold: 4, looping: false }]);
        assert!(crate::script_timeline::status(&app)["slide"].is_null());
        app.run("script.present", json!({})).unwrap();
        after(&mut app, 10_000.0);
        assert_eq!((shown(&app), phase(&app)), (4, Phase::Held));
    }

    #[test]
    fn bad_slides_are_refused() {
        let mut app = app();
        let r = app.run("script.timeline.begin", json!({"name": "x", "frames": 3, "slides": "no"}));
        assert!(r.is_err());
        let r = app.run("script.timeline.begin", json!({"name": "x", "frames": 3, "slides": [{"label": "x"}]}));
        assert!(r.is_err());
    }

    #[test]
    fn present_plays_each_slide_and_holds_its_end() {
        let mut app = talk();
        assert!(app.run("script.present", json!({})).is_ok());
        assert_eq!(app.ui.screen_mode, 3, "panels hidden");
        assert_eq!((slide(&app), shown(&app)), (Some(0), 0));
        assert!(matches!(phase(&app), Phase::Playing { .. }));
        after(&mut app, 200.0);
        assert_eq!(shown(&app), 2, "plays at the frame rate");
        after(&mut app, 10_000.0);
        assert_eq!((shown(&app), phase(&app)), (5, Phase::Held), "holds the slide's last frame");
        press(&mut app, &[Key::ArrowRight]);
        assert_eq!((slide(&app), shown(&app)), (Some(1), 5));
        // A looping slide goes round its span while held.
        after(&mut app, 1_200.0);
        assert_eq!(shown(&app), 7, "5 + 12 frames, round a 10-frame span");
        assert!(matches!(phase(&app), Phase::Playing { .. }));
        press(&mut app, &[Key::PageDown]);
        assert_eq!(slide(&app), Some(2), "a looping slide moves on at once");
        // A press while a slide plays finishes it.
        press(&mut app, &[Key::Space]);
        assert_eq!((shown(&app), phase(&app)), (20, Phase::Held));
        press(&mut app, &[Key::ArrowRight]);
        assert_eq!((slide(&app), shown(&app)), (Some(2), 20), "the end stays");
    }

    #[test]
    fn back_home_end_and_numbers_jump_at_once() {
        let mut app = talk();
        app.run("script.present", json!({"slide": 3})).unwrap();
        assert_eq!((slide(&app), shown(&app), phase(&app)), (Some(2), 20, Phase::Held));
        press(&mut app, &[Key::PageUp]);
        assert_eq!(slide(&app), Some(1));
        assert!(matches!(phase(&app), Phase::Playing { .. }), "a looping slide plays on when gone back to");
        press(&mut app, &[Key::ArrowLeft]);
        assert_eq!((slide(&app), shown(&app), phase(&app)), (Some(0), 5, Phase::Held));
        press(&mut app, &[Key::ArrowLeft]);
        assert_eq!((slide(&app), shown(&app), phase(&app)), (Some(0), 0, Phase::Ready), "the first slide's start, waiting");
        press(&mut app, &[Key::End]);
        assert_eq!((slide(&app), shown(&app)), (Some(2), 20));
        press(&mut app, &[Key::Home]);
        assert_eq!((slide(&app), shown(&app), phase(&app)), (Some(0), 0, Phase::Ready));
        press(&mut app, &[Key::Num3, Key::Enter]);
        assert_eq!((slide(&app), shown(&app)), (Some(2), 20), "3 then Enter: slide 3");
        press(&mut app, &[Key::Num1]);
        assert_eq!(app.script.present.as_ref().unwrap().typed, "1");
        press(&mut app, &[Key::Escape]);
        assert!(active(&app), "Esc clears the digits first");
        press(&mut app, &[Key::Num9, Key::Enter]);
        assert_eq!(slide(&app), Some(2), "past the last: the last");
    }

    #[test]
    fn blank_and_leaving() {
        let mut app = talk();
        app.ui.screen_mode = 1;
        app.run("script.present", json!({"slide": 1})).unwrap();
        press(&mut app, &[Key::B]);
        assert!(app.script.present.as_ref().unwrap().blank);
        assert_eq!(crate::script_timeline::status(&app)["presenting"]["blank"], true);
        press(&mut app, &[Key::B]);
        assert!(!app.script.present.as_ref().unwrap().blank);
        let objects = app.session.active().unwrap().doc.layers.len();
        press(&mut app, &[Key::Delete, Key::V]);
        assert_eq!(app.session.active().unwrap().doc.layers.len(), objects);
        assert_eq!(app.session.tool_id(), "selection", "no tool shortcut behind the presentation");
        press(&mut app, &[Key::Escape]);
        assert!(!active(&app));
        assert_eq!(app.ui.screen_mode, 1, "the screen mode as it was");
        assert_eq!(app.pending_fullscreen, Some(false));
        app.run("script.present", json!({})).unwrap();
        press(&mut app, &[Key::F5]);
        assert!(!active(&app), "F5 leaves too");
    }

    /// The full-screen screen modes put the window in full screen; Normal takes it out again.
    #[test]
    fn full_screen_modes_make_the_window_full_screen() {
        let mut app = app();
        app.run("view.screenMode", json!({"mode": 1})).unwrap();
        assert_eq!(app.pending_fullscreen.take(), Some(true), "Full Screen Mode with Menu Bar");
        app.run("view.screenMode", json!({"mode": 2})).unwrap();
        assert_eq!(app.pending_fullscreen.take(), None, "already full screen");
        app.run("view.screenMode", json!({})).unwrap();
        assert_eq!((app.ui.screen_mode, app.pending_fullscreen.take()), (0, Some(false)), "cycling back to Normal");
        app.run("view.screenMode", json!({})).unwrap();
        assert_eq!(app.pending_fullscreen, Some(true), "F cycles into full screen too");
    }

    #[test]
    fn the_control_channel_drives_it() {
        let mut app = talk();
        let r = app.run("script.timeline.seek", json!({"slide": 2})).unwrap();
        assert_eq!((r["frame"].as_u64(), r["slide"].as_u64()), (Some(16), Some(2)), "outside Present: the slide's last frame");
        let st = crate::script_timeline::status(&app);
        assert_eq!(st["slide"], 2);
        assert!(app.run("script.timeline.seek", json!({"slide": 4})).is_err());
        app.run("script.present", json!({"step": "next"})).unwrap();
        assert!(active(&app));
        let st = crate::script_timeline::status(&app);
        assert_eq!(st["presenting"]["phase"], "held", "started playing, then finished by the step");
        app.run("script.present", json!({"step": "next"})).unwrap();
        assert_eq!(crate::script_timeline::status(&app)["presenting"]["slide"], 2);
        app.run("script.timeline.seek", json!({"slide": 3})).unwrap();
        assert_eq!((slide(&app), shown(&app)), (Some(2), 20), "seek while presenting moves the presentation");
        app.run("script.present", json!({"step": "back"})).unwrap();
        assert_eq!(crate::script_timeline::status(&app)["slide"], 2);
        assert!(app.run("script.present", json!({"step": "sideways"})).is_err());
        assert!(app.run("script.present", json!({"slide": 9})).is_err());
        app.run("script.present", json!({"on": false})).unwrap();
        assert!(!active(&app));
    }

    #[test]
    fn nothing_to_present_without_an_animation() {
        let mut app = app();
        assert!(app.run("script.present", json!({})).is_err());
        assert!(!active(&app));
    }

    #[test]
    fn closing_the_document_ends_the_presentation() {
        let mut app = talk();
        app.run("script.present", json!({})).unwrap();
        app.run("document.markSaved", json!({})).unwrap();
        app.run("file.close", json!({})).unwrap();
        assert!(app.session.documents().is_empty(), "closed");
        poll(&mut app, &egui::Context::default());
        assert!(!active(&app));
    }

    #[test]
    fn a_looping_span_wraps_and_a_plain_one_ends() {
        let s = SlideSpan { start: 5, hold: 15, looping: true };
        assert_eq!(play_frame(s, 10.0, 0.0, 5, 950.0), (14, false));
        assert_eq!(play_frame(s, 10.0, 0.0, 5, 1000.0), (5, false));
        let s = SlideSpan { looping: false, ..s };
        assert_eq!(play_frame(s, 10.0, 0.0, 5, 1000.0), (15, true));
        assert_eq!(play_frame(s, 10.0, 0.0, 5, f64::INFINITY), (5, false), "an odd clock shows the start");
    }

    #[test]
    fn the_canvas_presents_full_window_on_black() {
        let mut app = talk();
        app.run("script.present", json!({"slide": 1})).unwrap();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 450.0));
        let ctx = egui::Context::default();
        let frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| crate::canvas::show(app, ui));
            out.textures_delta.clear();
            out.shapes
        };
        let shapes = frame(&mut app, vec![]);
        let v = app.view().unwrap();
        assert!((v.zoom - 8.0).abs() < 1e-6, "the 100 × 50 artboard fills the window: {}", v.zoom);
        let black = shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == Color32::BLACK && r.rect.width() >= 799.0));
        assert!(black, "on black");
        // A click plays on, a right click goes back.
        let at = egui::pos2(400.0, 225.0);
        let click = |button| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: Default::default() },
                egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: Default::default() },
            ]
        };
        frame(&mut app, click(egui::PointerButton::Primary));
        assert_eq!(slide(&app), Some(1));
        frame(&mut app, click(egui::PointerButton::Secondary));
        assert_eq!((slide(&app), shown(&app)), (Some(0), 5));
        assert_eq!(app.session.active().unwrap().selection.objects.len(), 0, "clicks never select");
    }
}
