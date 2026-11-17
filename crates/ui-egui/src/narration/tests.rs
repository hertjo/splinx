//! Narration in the app: the timeline's sounds placed past the holds and heard sample-accurately, the audio clock
//! driving the frames, the panel and the tracks in step (selection, overflow), and the export's narration.

use std::path::{Path, PathBuf};

use egui::{Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use splinx_audio::Audio;

use super::assemble::{Source, Status};
use super::*;
use crate::SplinxApp;

/// A folder of sound files for one test, removed when it ends.
pub(crate) struct Sounds(pub tempfile::TempDir);

impl Sounds {
    pub fn new() -> Sounds {
        Sounds(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// A click (one full-scale sample) `at` seconds into `len` seconds of silence, at 48 kHz.
    pub fn click(&self, name: &str, at: f64, len: f64) -> String {
        let mut v = vec![0.0f32; (len * 48_000.0) as usize];
        v[(at * 48_000.0).round() as usize] = 1.0;
        self.write(name, &Audio::mono(48_000, v))
    }

    /// Something like speech: syllables of shaped noise, `seconds` long, at 24 kHz (the neural voice's rate).
    pub fn speech(&self, name: &str, seconds: f64, seed: u64) -> String {
        let rate = 24_000.0;
        let n = (seconds * rate) as usize;
        let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let v: Vec<f32> = (0..n)
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let t = i as f64 / rate;
                let noise = (x % 20_000) as f64 / 10_000.0 - 1.0;
                let syll = (t * 4.3 + seed as f64).sin().abs().powf(1.6);
                let word = 0.55 + 0.45 * (t * 0.9 + seed as f64 * 0.7).sin();
                let edge = (t / 0.04).min(1.0) * ((seconds - t) / 0.08).clamp(0.0, 1.0);
                (noise * syll * word * edge * 0.6 + (std::f64::consts::TAU * 180.0 * t).sin() * syll * 0.15) as f32
            })
            .collect();
        self.write(name, &Audio::mono(24_000, v))
    }

    /// A soft pad: a chord, `seconds` long, stereo.
    pub fn pad(&self, name: &str, seconds: f64) -> String {
        let rate = 48_000.0;
        let n = (seconds * rate) as usize;
        let (l, r): (Vec<f32>, Vec<f32>) = (0..n)
            .map(|i| {
                let t = i as f64 / rate;
                let env = (t / 2.0).min(1.0) * ((seconds - t) / 2.0).clamp(0.0, 1.0) * (0.75 + 0.25 * (t * 0.4).sin());
                let s = |d: f64| [110.0, 138.6, 164.8, 220.0].iter().map(|f| (std::f64::consts::TAU * f * d * t).sin()).sum::<f64>() * 0.12 * env;
                (s(0.998) as f32, s(1.002) as f32)
            })
            .unzip();
        self.write(name, &Audio::stereo(48_000, l, r))
    }

    fn write(&self, name: &str, a: &Audio) -> String {
        let p = self.path(name);
        std::fs::write(&p, splinx_audio::decode::wav16(a)).unwrap();
        p.to_string_lossy().into_owned()
    }
}

/// An app with a recorded animation: `n` frames at `fps`, these segments and sounds.
pub(crate) fn app_with(n: usize, fps: f64, segments: Value, sounds: Value) -> SplinxApp {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
    app.run("file.new", json!({"name": "explainer", "width": 320, "height": 180})).unwrap();
    app.run(
        "script.timeline.begin",
        json!({"name": "explainer", "frames": n, "fps": fps, "duration": n as f64 / fps, "loop": false, "segments": segments, "sounds": sounds}),
    )
    .unwrap();
    for k in 1..=n {
        app.run("script.timeline.clear", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": k as f64, "y": 10, "width": 5, "height": 5})).unwrap();
        app.run("script.timeline.frame", json!({"frame": k})).unwrap();
    }
    app.run("script.timeline.end", json!({})).unwrap();
    app
}

/// One frame of the app's narration logic (no window).
pub(crate) fn tick(app: &mut SplinxApp) {
    poll(app, &egui::Context::default());
}

/// Mark every panel line's sound as made with `path`, decode what plays, and assemble.
fn made(app: &mut SplinxApp, path: &str) {
    let uid = assemble::doc_uid(app).unwrap();
    let n = app.session.documents().iter().find(|d| d.uid == uid).unwrap().doc.narration.clone().unwrap();
    for l in &n.lines {
        app.narration.speech.insert(&n.signature(l), path);
    }
    settle(app);
}

/// Decode every sound the timeline plays now (on this thread), then assemble again.
pub(crate) fn settle(app: &mut SplinxApp) {
    for _ in 0..3 {
        tick(app);
        let rate = app.narration.audio.rate();
        let keys: Vec<audio::Key> =
            app.narration.asm.clips.iter().filter_map(|c| c.path.as_ref().map(|p| audio::Key::new(p, rate, c.tempo))).collect();
        for k in keys {
            if !matches!(app.narration.audio.loads.get(&k), Some(audio::Load::Ready(_))) {
                app.narration.audio.load_now(&k);
            }
        }
    }
    tick(app);
}

fn segs() -> Value {
    json!([{"label": "intro", "start": 0.0, "end": 1.0}, {"label": "spread", "start": 1.0, "end": 2.0}, {"label": "end", "start": 2.0, "end": 3.0}])
}

#[test]
fn script_sounds_are_heard_on_their_sample_past_the_holds() {
    let s = Sounds::new();
    let click = s.click("click.wav", 0.0, 0.2);
    let sounds = json!([{"path": click, "start": 1.5, "end": 1.7, "volume": 1.0, "offset": 0.0, "kind": "sound"}]);
    let mut app = app_with(90, 30.0, segs(), sounds);
    settle(&mut app);
    let c = app.narration.asm.clips.iter().find(|c| c.track == splinx_audio::mix::Track::Sound).unwrap().clone();
    assert_eq!((c.start, c.source), (1.5, Source::Script(0)));
    // hold intro's last frame 0.25 s: the click moves 0.25 s later, to the sample
    app.run("narration.hold", json!({"segment": "intro", "seconds": 0.25})).unwrap();
    settle(&mut app);
    let asm = app.narration.asm.clone();
    assert_eq!(asm.length, 3.25);
    assert_eq!(asm.clips[0].start, 1.75);
    let t = app.narration.audio.transport.clone().unwrap();
    assert!(!app.narration.audio.has_device(), "tests play on a virtual output");
    t.play_from(0.0);
    let out = app.narration.audio.take(48_000 * 2, 0.0).unwrap();
    let hits: Vec<usize> = out.chunks(2).enumerate().filter(|(_, f)| f[0] > 0.5).map(|(i, _)| i).collect();
    assert_eq!(hits, vec![84_000], "1.75 s × 48 000");
}

#[test]
fn the_audio_clock_drives_the_frame_shown() {
    let s = Sounds::new();
    let bed = s.pad("bed.wav", 3.0);
    let mut app = app_with(90, 30.0, segs(), json!([{"path": bed, "start": 0.0, "end": 3.0, "volume": 1.0, "offset": 0.0, "kind": "music"}]));
    app.run("narration.hold", json!({"segment": "spread", "seconds": 0.5})).unwrap();
    settle(&mut app);
    app.run("script.timeline.seek", json!({"frame": 1})).unwrap();
    app.run("script.timeline.play", json!({"on": true})).unwrap();
    assert!(matches!(drive(&mut app), Some(Drive::Frame(_))));
    assert!(app.narration.audio.driving);
    let t = app.narration.audio.transport.clone().unwrap();
    // 1.21 s of sound played: animation time 1.21 → frame 35 (90 frames over 3 s, the last at 3 s: one every 3/89 s) (the position: where the last block began, plus the
    // time since; a block of no frames marks the moment)
    let now = crate::now_ms() + 10_000.0;
    // where the last block began (a moment before it was made: no time since added)
    let at0 = t.position(0.0);
    app.narration.audio.take(58_080 - (at0 * 48_000.0).round() as usize, now).unwrap();
    app.narration.audio.take(0, now).unwrap();
    let at = t.position(now);
    assert!((at - 1.21).abs() < 1e-3, "{at}");
    assert_eq!(app.narration.asm.frame_playing(&app.script.timeline, at), 35);
    // inside the hold after spread (2.0 to 2.5 s out) the frame holds at spread's end
    app.narration.audio.take(48_000, now + 1.0).unwrap();
    app.narration.audio.take(0, now + 1.0).unwrap();
    let at = t.position(now + 1.0);
    assert!((2.0..2.5).contains(&at), "{at}");
    let held = app.narration.asm.frame_playing(&app.script.timeline, at);
    assert_eq!(held, app.narration.asm.frame_playing(&app.script.timeline, 2.0), "the frame holds");
    // played to the end: playback stops, the script timeline too
    app.narration.audio.take(96_000, now + 2.0).unwrap();
    crate::script_timeline::poll(&mut app, &egui::Context::default());
    assert!(app.script.timeline.playing.is_none() && !app.narration.audio.driving);
}

#[test]
fn panel_lines_are_placed_made_and_exported() {
    let s = Sounds::new();
    let line = s.speech("line.wav", 1.6, 1);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let a = app.run("narration.add", json!({"text": "The cloud spreads.", "pin": {"segment": "spread"}})).unwrap()["id"].as_u64().unwrap();
    let b = app.run("narration.add", json!({"text": "And then it ends."})).unwrap()["id"].as_u64().unwrap();
    // without Python nothing is made: each line says why
    tick(&mut app);
    let st = app.run("narration.status", json!({})).unwrap();
    assert_eq!(st["clips"][0]["status"], "failed", "{st}");
    assert!(crate::narration::export_spec(&app, true).is_err(), "an export would leave the lines out");
    made(&mut app, &line);
    let st = app.run("narration.status", json!({})).unwrap();
    let clip = |id: u64| st["clips"].as_array().unwrap().iter().find(|c| c["source"]["line"] == id).unwrap().clone();
    assert_eq!(clip(a)["start"], 1.0, "pinned: spread's start");
    assert!((clip(a)["end"].as_f64().unwrap() - 2.6).abs() < 1e-3, "measured from its sound");
    assert!((clip(a)["overflow"].as_f64().unwrap() - 0.6).abs() < 1e-3);
    assert_eq!(clip(b)["start"].as_f64().unwrap(), 3.0, "flows after the line before and its pause");
    assert_eq!(st["captions"].as_array().unwrap().len(), 2);
    // what an agent checks pacing with: words, words a minute, the voice
    assert_eq!(clip(a)["words"], 3);
    assert!((clip(a)["wpm"].as_f64().unwrap() - 112.5).abs() < 0.2, "3 words in 1.6 s");
    let voices = app.run("narration.voices", json!({})).unwrap();
    assert!(voices["neural"].as_array().unwrap().iter().any(|v| v["id"] == "af_heart" && v["description"] == "American English, female"));
    // fit by extending: the hold is filled in from the timeline by the app (segments and lengths)
    app.run("narration.fit", json!({"id": a, "how": "extend"})).unwrap();
    settle(&mut app);
    let st = app.run("narration.status", json!({})).unwrap();
    assert!(st["clips"].as_array().unwrap().iter().all(|c| c["overflow"] == 0.0));
    assert!((st["held"].as_f64().unwrap() - 0.6).abs() < 2e-3);
    let spec = crate::narration::export_spec(&app, true).unwrap().unwrap();
    assert_eq!(spec["clips"][0]["start"], 1.0);
    assert_eq!(spec["clips"][0]["text"], "The cloud spreads.");
    assert_eq!(spec["holds"][0]["segment"], "spread");
    // the export's environment carries it
    let e = crate::script_export::spec_from(&app, &json!({"path": "/tmp/x.mp4"})).unwrap();
    let env: Value = serde_json::from_str(&e.env()).unwrap();
    assert_eq!(env["narration"]["clips"].as_array().unwrap().len(), 2);
    // a GIF keeps the holds but carries no sound
    let g = crate::script_export::spec_from(&app, &json!({"format": "gif", "path": "/tmp/x.gif"})).unwrap();
    let env: Value = serde_json::from_str(&g.env()).unwrap();
    assert!(env["narration"]["clips"].as_array().unwrap().is_empty() && env["narration"]["holds"].as_array().unwrap().len() == 1);
}

/// A kittest harness drawing `draw` (`w` × `h`), the app's fonts installed first.
fn harness<'a>(app: SplinxApp, w: f32, h: f32, draw: fn(&mut SplinxApp, &mut egui::Ui)) -> egui_kittest::Harness<'a, SplinxApp> {
    let mut fonts = false;
    let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            if !fonts {
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            draw(app, ui);
        },
        app,
    );
    harness.run_steps(3);
    harness
}

fn draw_tracks(app: &mut SplinxApp, ui: &mut egui::Ui) {
    let r = ui.max_rect();
    tracks::body(app, ui, r);
}

/// Draw the tracks (`w` × `h`) with a kittest harness and run `f` on it.
fn with_tracks(app: SplinxApp, w: f32, h: f32, f: impl FnOnce(&mut egui_kittest::Harness<'_, SplinxApp>)) {
    let mut h = harness(app, w, h, draw_tracks);
    f(&mut h);
}

#[test]
fn a_recording_plays_instead_of_the_voice() {
    let s = Sounds::new();
    let rec = s.speech("my-take.wav", 1.25, 5);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let id = app.run("narration.add", json!({"text": "My own take.", "file": rec})).unwrap()["id"].as_u64().unwrap();
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    assert_eq!((c.status, c.path.as_deref()), (Status::Made, Some(rec.as_str())), "no voice needed");
    assert!((c.end - c.start - 1.25).abs() < 1e-3, "timed by the recording");
    assert!(app.narration.speech.pending.is_empty() && app.narration.speech.failed.is_empty());
    app.run("narration.edit", json!({"id": id, "file": null})).unwrap();
    settle(&mut app);
    assert_ne!(app.narration.asm.clip(Source::Line(id)).unwrap().status, Status::Made, "read by the voice again");
}

#[test]
fn clicking_a_clip_selects_its_line_and_the_panel_shows_it() {
    let s = Sounds::new();
    let line = s.speech("line.wav", 0.8, 2);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let a = app.run("narration.add", json!({"text": "First line here."})).unwrap()["id"].as_u64().unwrap();
    let b = app.run("narration.add", json!({"text": "Second line here.", "pin": {"segment": "end"}})).unwrap()["id"].as_u64().unwrap();
    made(&mut app, &line);
    let (w, h) = (1000.0, 300.0);
    with_tracks(app, w, h, |harness| {
        let v = harness.state().narration.view.clone();
        let c = harness.state().narration.asm.clip(Source::Line(b)).unwrap().clone();
        // the fit put the whole timeline in view
        assert!(v.zoom > 100.0 && v.scroll == 0.0, "{v:?}");
        let x = 200.0 + ((c.start + 0.2 - v.scroll) * v.zoom) as f32;
        let y = 38.0 + 26.0 + 40.0 + 30.0;
        harness.state_mut().narration.view.selected = None;
        let ev = |p| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE };
        harness.event(egui::Event::PointerMoved(pos2(x, y)));
        harness.run_steps(1);
        harness.event(ev(pos2(x, y)));
        harness.run_steps(1);
        harness.event(egui::Event::PointerButton {
            pos: pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(2);
        assert_eq!(harness.state().narration.view.selected, Some(Source::Line(b)), "the clip under the pointer");
        assert!(harness.state().narration.view.reveal, "the panel scrolls to it");
    });
    // and from the panel side: a command selects, the status says so
    let mut app = app_with(30, 30.0, segs(), json!([]));
    app.run("narration.add", json!({"text": "Only line."})).unwrap();
    app.run("narration.select", json!({"line": a})).unwrap();
    assert_eq!(app.run("narration.status", json!({})).unwrap()["selected"], json!({"line": a}));
}

#[test]
fn a_short_panel_scrolls_its_lanes_and_shift_pans() {
    let s = Sounds::new();
    let line = s.speech("line.wav", 0.8, 6);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    app.run("narration.add", json!({"text": "A line."})).unwrap();
    made(&mut app, &line);
    // 180 points: the bar and the ruler, and room for barely two lanes
    with_tracks(app, 1000.0, 180.0, |h| {
        let wheel = |h: &mut egui_kittest::Harness<'_, SplinxApp>, delta: egui::Vec2, modifiers: egui::Modifiers| {
            h.event(egui::Event::PointerMoved(pos2(600.0, 150.0)));
            h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, modifiers, phase: egui::TouchPhase::Move });
            h.run_steps(4);
        };
        assert_eq!(h.state().narration.view.vscroll, 0.0);
        wheel(h, vec2(0.0, -400.0), egui::Modifiers::NONE);
        let v = h.state().narration.view.vscroll;
        assert!(v > 50.0, "scrolled down to the lower lanes: {v}");
        h.state_mut().narration.view.zoom = 400.0;
        h.state_mut().narration.view.scroll = 0.0;
        wheel(h, vec2(0.0, -200.0), egui::Modifiers::SHIFT);
        assert!(h.state().narration.view.scroll > 0.0, "Shift + wheel pans in time");
        assert_eq!(h.state().narration.view.vscroll, v, "and leaves the lanes where they were");
    });
}

#[test]
fn a_line_longer_than_its_segment_shows_the_overflow_and_its_fixes() {
    let s = Sounds::new();
    let line = s.speech("long.wav", 1.7, 3);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    app.run("narration.add", json!({"text": "This line is much too long for spread.", "pin": {"segment": "spread"}})).unwrap();
    made(&mut app, &line);
    assert!(app.narration.asm.clips[0].overflow > 0.6);
    // the tracks: a marker at the segment's end
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 300.0))), ..Default::default() };
    ctx.run_ui(input(), |_| {}).textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| {
        tracks::body(&mut app, ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 300.0)));
    });
    out.textures_delta.clear();
    let texts: Vec<(String, f32)> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos.x)),
            _ => None,
        })
        .collect();
    let v = app.narration.view.clone();
    let end_x = 200.0 + ((2.0 - v.scroll) * v.zoom) as f32;
    assert!(texts.iter().any(|(t, x)| t == "!" && (x - end_x).abs() < 8.0), "{texts:?}");
    // the panel: the line says how far it runs over, with both fixes
    app.ui.status.clear();
    let mut harness = harness(app, 520.0, 700.0, panel::show);
    harness.get_by_label("Extend segment");
    harness.get_by_label("Speed up line");
    harness.get_by_label("Extend segment").click();
    harness.run_steps(2);
    let app = harness.state_mut();
    settle(app);
    assert_eq!(app.ui.status, "", "the fit ran");
    assert_eq!(app.narration.asm.clips[0].overflow, 0.0);
    assert!(app.narration.asm.segments_out[1].held > 0.6, "spread holds its last frame until the line ends");
}

#[test]
fn script_voiceovers_show_read_only_in_the_panel() {
    let s = Sounds::new();
    let vo = s.speech("vo.wav", 0.9, 4);
    let sounds = json!([{"path": vo, "start": 0.2, "end": 1.1, "volume": 1.0, "offset": 0.0, "text": "Every one of these points is a nucleus.", "kind": "voice"}]);
    let mut app = app_with(60, 30.0, segs(), sounds);
    settle(&mut app);
    let st = app.run("narration.status", json!({})).unwrap();
    assert_eq!(st["clips"][0]["fromScript"], true);
    assert_eq!(st["captions"][0]["text"], "Every one of these points is a nucleus.");
    let harness = harness(app, 520.0, 600.0, panel::show);
    harness.get_by_label("FROM THE SCRIPT");
    harness.get_by_label("Every one of these points is a nucleus.");
    assert_eq!(harness.state().narration.asm.clips[0].status, Status::Made);
}

#[test]
fn reordering_and_editing_through_the_app_are_undoable() {
    let mut app = app_with(30, 30.0, segs(), json!([]));
    let a = run(&mut app, "narration.add", json!({"text": "One."})).unwrap()["id"].as_u64().unwrap();
    let b = run(&mut app, "narration.add", json!({"text": "Two."})).unwrap()["id"].as_u64().unwrap();
    run(&mut app, "narration.move", json!({"id": b, "to": 0})).unwrap();
    tick(&mut app);
    let order: Vec<u64> = app.narration.asm.narration.lines.iter().map(|l| l.id).collect();
    assert_eq!(order, [b, a]);
    app.run("edit.undo", json!({})).unwrap();
    tick(&mut app);
    let order: Vec<u64> = app.narration.asm.narration.lines.iter().map(|l| l.id).collect();
    assert_eq!(order, [a, b]);
    // a new text: a new signature, so its old sound no longer counts
    let sig = app.narration.asm.narration.signature(&app.narration.asm.narration.lines[0]);
    app.narration.speech.insert(&sig, "/nonexistent.wav");
    tick(&mut app);
    assert_eq!(app.narration.asm.clip(Source::Line(a)).unwrap().status, Status::Made);
    run(&mut app, "narration.edit", json!({"id": a, "text": "One, changed."})).unwrap();
    tick(&mut app);
    assert_ne!(app.narration.asm.clip(Source::Line(a)).unwrap().status, Status::Made, "stale, and made again");
    app.run("edit.undo", json!({})).unwrap();
    tick(&mut app);
    assert_eq!(app.narration.asm.clip(Source::Line(a)).unwrap().status, Status::Made, "undo: the old sound counts again");
}

/// Pictures of the whole window with the Narration panel and the tracks, for looking at (the window may be locked):
/// `SPLINX_PREVIEW_DIR=dir SPLINX_NARRATION_FIXTURE=fixture.json cargo test -p splinx-ui-egui --lib narration::tests::previews
/// -- --ignored` writes `narration-<state>-<theme>.png`. The fixture is a narrated script's timeline as
/// `/tmp/narr/fixture.py` writes it (segments, slides, sounds with their files, stills of its frames).
#[test]
#[ignore = "writes preview images; needs a GPU adapter"]
fn previews() {
    let Ok(out) = std::env::var("SPLINX_PREVIEW_DIR") else { return };
    let Ok(fx) = std::env::var("SPLINX_NARRATION_FIXTURE") else { return };
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(&fx).unwrap()).unwrap();
    let only = std::env::var("SPLINX_PREVIEW_ONLY").ok();
    for state in ["script", "panel", "overflow"] {
        if only.as_deref().is_some_and(|o| o != state) {
            continue;
        }
        for dark in [false, true] {
            let app = preview_app(&fx, state, dark);
            let mut harness = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).with_pixels_per_point(2.0).wgpu().build_ui_state(
                |ui, app: &mut SplinxApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            harness.run_steps(6);
            let theme = if dark { "dark" } else { "light" };
            harness.render().unwrap().save(format!("{out}/narration-{state}-{theme}.png")).unwrap();
        }
    }
}

/// The preview's app: the fixture's animation recorded (a still a scene), its sounds, the Narration panel open.
pub(crate) fn preview_app(fx: &Value, state: &str, dark: bool) -> SplinxApp {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
    let b = if dark { crate::theme::Brightness::Dark } else { crate::theme::Brightness::Light };
    app.session.prefs.ui_brightness = b.id().into();
    app.ui.brightness = b;
    let (w, h) = (fx["W"].as_f64().unwrap(), fx["H"].as_f64().unwrap());
    let name = fx["name"].as_str().unwrap();
    app.run("file.new", json!({"name": name, "width": w, "height": h})).unwrap();
    let duration = fx["duration"].as_f64().unwrap();
    let stills: Vec<String> = fx["stills"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
    let fps = 3.0;
    let n = (duration * fps).round() as usize;
    app.run(
        "script.timeline.begin",
        json!({"name": name, "frames": n, "fps": fps, "duration": duration, "loop": false, "segments": fx["segments"], "slides": fx["slides"], "sounds": fx["sounds"]}),
    )
    .unwrap();
    let images: Vec<String> = stills.iter().map(|p| splinx_format::base64_encode(&std::fs::read(p).unwrap())).collect();
    for k in 1..=n {
        app.run("script.timeline.clear", json!({})).unwrap();
        let i = ((k - 1) * images.len() / n.max(1)).min(images.len().saturating_sub(1));
        if let Some(img) = images.get(i) {
            app.run("file.place", json!({"name": "frame.png", "dataBase64": img, "rect": [0.0, 0.0, w, h], "stretch": true})).unwrap();
        }
        app.run("script.timeline.frame", json!({"frame": k})).unwrap();
    }
    app.run("script.timeline.end", json!({})).unwrap();
    app.run("select.none", json!({})).unwrap();
    app.run("document.markSaved", json!({})).unwrap();
    app.run("window.panel", json!({"panel": "narration"})).unwrap();
    let speech: Vec<String> =
        fx["sounds"].as_array().unwrap().iter().filter(|s| s["kind"] == "voice").filter_map(|s| s["path"].as_str().map(str::to_string)).collect();
    if state != "script" {
        // lines of the panel, pinned to segments of the sequence, made with the script's own voice files
        let lines = [
            ("Watch the counter: it falls by half every few seconds.", "decays begin"),
            ("Each flash is one nucleus decaying.", "title hold"),
            ("The stack's edge traces the same curve every time.", "the curve"),
        ];
        for (k, (text, seg)) in lines.iter().enumerate() {
            let id = app.run("narration.add", json!({"text": text, "pin": {"segment": seg}})).unwrap()["id"].as_u64().unwrap();
            let n = app.session.active().unwrap().doc.narration.clone().unwrap();
            let l = n.line(id).unwrap().clone();
            if let Some(p) = speech.get(3 + k * 5) {
                app.narration.speech.insert(&n.signature(&l), p);
            }
        }
        if state == "overflow" {
            let id = app
                .run("narration.add", json!({"text": "Put it on a log scale, and the curve straightens into a line.", "pin": {"segment": "slope"}}))
                .unwrap()["id"]
                .as_u64()
                .unwrap();
            let n = app.session.active().unwrap().doc.narration.clone().unwrap();
            let l = n.line(id).unwrap().clone();
            if let Some(p) = speech.get(14) {
                app.narration.speech.insert(&n.signature(&l), p);
            }
        }
    }
    settle(&mut app);
    // select a line and show the frame of its start
    let pick = match state {
        "script" => app
            .narration
            .asm
            .clips
            .iter()
            .find(|c| matches!(c.source, Source::Script(_)) && c.track == splinx_audio::mix::Track::Narration)
            .map(|c| c.source),
        "overflow" => app.narration.asm.clips.iter().find(|c| c.overflow > 0.0).map(|c| c.source),
        _ => app.narration.asm.clips.iter().find(|c| matches!(c.source, Source::Line(_))).map(|c| c.source),
    };
    select(&mut app, pick);
    if let Some(c) = pick.and_then(|s| app.narration.asm.clip(s)).cloned() {
        seek(&mut app, c.start + 0.4, false);
    }
    if state == "script" {
        // panned: clips run under the track headers, which must stay clear
        app.narration.view.fit = false;
        app.narration.view.zoom = 30.0;
        app.narration.view.scroll = 4.2;
    }
    let _ = Path::new("");
    app
}
