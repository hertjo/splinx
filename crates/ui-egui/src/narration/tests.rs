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
        let k = super::key_of(app, &n, l);
        app.narration.speech.insert(&k, path);
    }
    settle(app);
}

/// Decode every sound the timeline plays now (on this thread), then assemble again.
pub(crate) fn settle(app: &mut SplinxApp) {
    for _ in 0..3 {
        tick(app);
        let rate = app.narration.audio.rate();
        let keys: Vec<audio::Key> = app.narration.asm.clips.iter().filter_map(|c| c.key(rate)).collect();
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
    // the clock stands still: the output plays only the frames taken below, however slow the machine
    let now = 1.0e12;
    crate::set_test_clock(now);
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
    // started from frame 1 (index 0), nothing played yet: no time added
    let at0 = t.position(now);
    assert_eq!(at0, app.narration.asm.frame_time(&app.script.timeline, 0));
    // 1.21 s of sound played: animation time 1.21 → frame 35 (90 frames over 3 s, the last at 3 s: one every 3/89 s)
    // (the position: where the last block began, plus the time since; a block of no frames marks the moment)
    let now = now + 10_000.0;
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
    assert!(crate::narration::export_spec(&app, true, "track").is_err(), "an export would leave the lines out");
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
    let spec = crate::narration::export_spec(&app, true, "track").unwrap().unwrap();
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
    // heard as recorded: no clean-up (the default, as for narration.take.add, high-passes and trims)
    let clean = json!({"highpass": false, "trim": false});
    let id = app.run("narration.add", json!({"text": "My own take.", "file": rec, "clean": clean})).unwrap()["id"].as_u64().unwrap();
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    assert_eq!((c.status, c.path.as_deref()), (Status::Made, Some(rec.as_str())), "no voice needed");
    assert!((c.end - c.start - 1.25).abs() < 1e-3, "timed by the recording");
    // no voice: only its words are looked for (by alignment, which needs Python: none here)
    assert!(app.narration.speech.made.is_empty() && app.narration.speech.failed.keys().all(|k| k.starts_with("align|")));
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
fn script_voiceovers_show_in_the_panel_as_synced_lines() {
    let s = Sounds::new();
    let vo = s.speech("vo.wav", 0.9, 4);
    let sounds = json!([{"path": vo, "start": 0.2, "end": 1.1, "volume": 1.0, "offset": 0.0, "text": "Every one of these points is a nucleus.", "kind": "voice"}]);
    let mut app = app_with(60, 30.0, segs(), sounds);
    settle(&mut app);
    let st = app.run("narration.status", json!({})).unwrap();
    assert_eq!(st["clips"][0]["fromScript"], true);
    assert_eq!(st["captions"][0]["text"], "Every one of these points is a nucleus.");
    let harness = harness(app, 520.0, 600.0, panel::show);
    harness.get_by_label("IN THE SCRIPT");
    // its text in an editable field (edits are written into the script's call)
    assert!(harness.query_all_by_value("Every one of these points is a nucleus.").next().is_some());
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
    let sig = super::key_of(&app, &app.narration.asm.narration, &app.narration.asm.narration.lines[0]);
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
    for state in ["script", "panel", "overflow", "words", "mix", "record"] {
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
    if state == "words" {
        // a pronunciation first: the lines' sounds are known by it
        app.run("narration.lexicon.add", json!({"written": "nucleus", "spoken": "NEW klee us"})).unwrap();
    }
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
                let key = super::key_of(&app, &n, &l);
                app.narration.speech.insert(&key, p);
                if state == "words" {
                    // stand-in word timing over the take's length
                    let secs = splinx_audio::decode::decode(&std::fs::read(p).unwrap()).map(|a| a.frames() as f64 / f64::from(a.rate)).unwrap_or(3.0);
                    app.narration.speech.words.insert(key, spread_words(&l.text, secs));
                }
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
                let k = super::key_of(&app, &n, &l);
                app.narration.speech.insert(&k, p);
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
    if state == "words" {
        // a word cue, a pronunciation, a hand-split caption, word highlight; zoomed in on the first line
        let first = app.narration.asm.narration.lines[0].id;
        run(&mut app, "narration.anchor", json!({"id": first, "word": "counter"})).unwrap();
        run(&mut app, "narration.caption.style", json!({"highlight": "word"})).unwrap();
        settle(&mut app);
        run(&mut app, "narration.caption.split", json!({"line": first, "cue": 0, "at": 4})).unwrap();
        settle(&mut app);
        select(&mut app, Some(Source::Line(first)));
        let c = app.narration.asm.clip(Source::Line(first)).cloned().unwrap();
        seek(&mut app, c.start + 1.1, false);
        app.narration.view.fit = false;
        app.narration.view.zoom = 150.0;
        app.narration.view.scroll = (c.start - 0.3).max(0.0);
    }
    if state == "mix" || state == "record" {
        // a recorded take (a copy of a line's sound with noise and room either side), two effects, a point drawn on
        // the music, the selected line's envelope
        let first = app.narration.asm.narration.lines[0].id;
        let src = app.narration.asm.clip(Source::Line(first)).and_then(|c| c.path.clone());
        if let Some(src) = src {
            let a = splinx_audio::decode::decode(&std::fs::read(&src).unwrap()).unwrap();
            let mut x: Vec<f32> = vec![0.0; 24_000];
            x.extend((0..a.frames()).map(|i| a.frame(i).0));
            x.extend(vec![0.0f32; 24_000]);
            let mut seed = 7u64;
            for v in x.iter_mut() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *v += 0.004 * ((seed % 2001) as f32 / 1000.0 - 1.0);
            }
            let take = std::env::temp_dir().join("splinx-preview-take.wav");
            std::fs::write(&take, splinx_audio::decode::wav_f32(&splinx_audio::Audio::mono(a.rate, x))).unwrap();
            run(&mut app, "narration.take.add", json!({"id": first, "file": take.to_string_lossy(), "clean": {"denoise": true}})).unwrap();
            run(&mut app, "narration.take.add", json!({"id": first, "file": take.to_string_lossy(), "name": "Slower", "activate": false})).unwrap();
        }
        let c = app.narration.asm.clip(Source::Line(first)).cloned().unwrap();
        run(&mut app, "narration.effect.add", json!({"sound": "builtin:whoosh", "start": (c.start - 0.9).max(0.0)})).unwrap();
        run(&mut app, "narration.effect.add", json!({"sound": "builtin:chime", "start": c.end + 0.3})).unwrap();
        run(&mut app, "narration.envelope", json!({"target": "music", "points": [[c.start - 2.0, 0.0], [c.start + 1.0, -4.0]]})).unwrap();
        run(&mut app, "narration.envelope", json!({"target": {"line": first}, "points": [[0.3, 0.0], [1.2, -3.0]], "fadeIn": 0.15})).unwrap();
        settle(&mut app);
        app.narration.audio.update_program(&app.narration.asm.clone());
        // the mix measured (in the background), its master gain applied
        let t0 = std::time::Instant::now();
        while !app.narration.audio.poll_loudness() && t0.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        app.narration.audio.update_program(&app.narration.asm.clone());
        select(&mut app, Some(Source::Line(first)));
        app.narration.view.fit = false;
        app.narration.view.zoom = 40.0;
        app.narration.view.scroll = (c.start - 3.0).max(0.0);
        app.narration.view.show = Some("mix".into());
        if state == "record" {
            let mic = record::Virtual::new(48_000);
            mic.push(&(0..4800).map(|i| 0.18 * (i as f32 * 0.07).sin()).collect::<Vec<_>>());
            let m = mic.clone();
            app.narration.record.open = Some(Box::new(move |_| Ok(Box::new(m.clone()) as Box<dyn record::Input>)));
            app.narration.record.no_count_in = true;
            record::start(&mut app, first).unwrap();
            if let Some(r) = app.narration.record.recording.as_mut() {
                r.phase = record::Phase::Recording { from: 0, since: crate::now_ms() - 4200.0 };
                r.levels = (0..120).map(|k| 0.1 + 0.08 * (k as f32 * 0.3).sin().abs()).collect();
            }
        }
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

/// Words for `text` spread over `seconds` by their characters (a stand-in for a voice's word timing).
fn spread_words(text: &str, seconds: f64) -> std::sync::Arc<speech::Words> {
    let ws: Vec<&str> = text.split_whitespace().collect();
    let total: usize = ws.iter().map(|w| w.chars().count() + 1).sum();
    let mut acc = 0usize;
    let list = ws
        .iter()
        .map(|w| {
            let a = seconds * acc as f64 / total as f64;
            acc += w.chars().count() + 1;
            splinx_doc::captions::Word { text: (*w).to_string(), start: a, end: seconds * (acc - 1) as f64 / total as f64 }
        })
        .collect::<Vec<_>>();
    std::sync::Arc::new(speech::Words { spoken: vec![None; list.len()], list })
}

/// A panel line made with `path`, its words spread over `seconds`.
fn made_line(app: &mut SplinxApp, id: u64, path: &str, seconds: f64) {
    let n = app.narration.asm.narration.clone();
    let l = n.line(id).unwrap().clone();
    let k = super::key_of(app, &n, &l);
    app.narration.speech.insert(&k, path);
    app.narration.speech.words.insert(k, spread_words(&l.text, seconds));
    settle(app);
}

#[test]
fn a_line_anchored_on_a_word_says_it_as_its_segment_starts() {
    let s = Sounds::new();
    let take = s.speech("take.wav", 2.0, 3);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let text = "Watch the curve bend as lambda grows.";
    let id = app.run("narration.add", json!({"text": text, "pin": {"segment": "spread"}})).unwrap()["id"].as_u64().unwrap();
    tick(&mut app);
    made_line(&mut app, id, &take, 2.0);
    // the word timing in output seconds, for agents
    let w = app.run("narration.words", json!({"line": id})).unwrap();
    assert_eq!(w["timed"], true);
    assert_eq!(w["words"][5]["text"], "lambda");
    let lambda = w["words"][5]["start"].as_f64().unwrap();
    // anchored on "lambda": the line moves so lambda is said as "spread" starts (1 s)
    run(&mut app, "narration.anchor", json!({"id": id, "word": "lambda"})).unwrap();
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    let at = c.timed_words().unwrap()[5].start;
    assert!((at - 1.0).abs() < 1e-6, "lambda at {at} (was {lambda})");
    assert_eq!(c.anchor, Some((5, false)));
    let st = status(&app);
    let clip = st["clips"].as_array().unwrap().iter().find(|c| c["source"]["line"] == id).unwrap().clone();
    assert_eq!(clip["anchor"]["text"], "lambda");
    // editing another word keeps the anchor; replacing the word marks it lost
    run(&mut app, "narration.edit", json!({"id": id, "text": "Now watch the curve bend as lambda grows."})).unwrap();
    tick(&mut app);
    assert_eq!(app.narration.asm.clip(Source::Line(id)).unwrap().anchor, Some((6, false)));
    run(&mut app, "narration.edit", json!({"id": id, "text": "Now watch the curve bend as mu grows."})).unwrap();
    tick(&mut app);
    assert_eq!(app.narration.asm.clip(Source::Line(id)).unwrap().anchor.map(|a| a.1), Some(true));
    // zoomed in, the clip draws its words (and the panel its word strip) without trouble
    app.narration.view.fit = false;
    app.narration.view.zoom = 240.0;
    app.narration.view.scroll = 0.6;
    select(&mut app, Some(Source::Line(id)));
    with_tracks(app, 900.0, 320.0, |h| h.run_steps(2));
}

#[test]
fn captions_flow_from_word_timing_and_are_edited_on_the_lane() {
    let s = Sounds::new();
    let take = s.speech("take.wav", 6.0, 5);
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let text = "Each point drifts towards the origin and gets a random kick, until only a Gaussian is left over at the end.";
    let id = app.run("narration.add", json!({"text": text})).unwrap()["id"].as_u64().unwrap();
    tick(&mut app);
    made_line(&mut app, id, &take, 6.0);
    let cues = app.narration.asm.cues_of(Source::Line(id));
    assert!(cues.len() >= 2, "{cues:?}");
    assert!(cues.iter().all(|c| c.text.split('\n').all(|l| l.chars().count() <= splinx_doc::captions::MAX_LINE)));
    let joined: Vec<String> = cues.iter().map(|c| c.text.replace('\n', " ")).collect();
    assert_eq!(joined.join(" "), text, "every word, in order");
    assert!(joined[0].starts_with("Each point drifts"));
    // word timing: a cue starts on its first word
    let words = app.narration.asm.clip(Source::Line(id)).unwrap().timed_words().unwrap();
    assert!((cues[1].start - words[cues[0].text.split_whitespace().count()].start).abs() < 1e-9);
    // split the first cue before its third word, by hand: kept and marked edited
    run(&mut app, "narration.caption.split", json!({"line": id, "cue": 0, "at": 3})).unwrap();
    tick(&mut app);
    let now = app.narration.asm.cues_of(Source::Line(id));
    assert_eq!(now.len(), cues.len() + 1);
    assert_eq!(now[0].text, "Each point");
    assert!(app.narration.asm.cues.iter().all(|q| q.edited));
    // edit a cue's text and its end
    run(&mut app, "narration.caption.edit", json!({"line": id, "cue": 0, "text": "Every point", "end": now[0].end - 0.05})).unwrap();
    tick(&mut app);
    assert_eq!(app.narration.asm.cues_of(Source::Line(id))[0].text, "Every point");
    // the edits move with the line
    let before = app.narration.asm.cues_of(Source::Line(id))[0].start;
    run(&mut app, "narration.retime", json!({"id": id, "start": 0.5})).unwrap();
    tick(&mut app);
    assert!((app.narration.asm.cues_of(Source::Line(id))[0].start - before - 0.5).abs() < 1e-6);
    // merge back, then re-flow drops the edits
    run(&mut app, "narration.caption.merge", json!({"line": id, "cue": 0})).unwrap();
    tick(&mut app);
    assert!(app.narration.asm.cues_of(Source::Line(id))[0].text.replace('\n', " ").starts_with("Every point drifts"));
    run(&mut app, "narration.caption.reflow", json!({"line": id})).unwrap();
    tick(&mut app);
    assert!(app.narration.asm.cues.iter().all(|q| !q.edited));
    // exported at their exact times: SubRip, WebVTT with word timestamps
    let srt = app.run("narration.caption.export", json!({"format": "srt"})).unwrap();
    let first = &app.narration.asm.cues[0].cue;
    let ms = |s: f64| (s * 1000.0).round() as u64;
    let stamp = format!("00:00:{:02},{:03} --> ", ms(first.start) / 1000, ms(first.start) % 1000);
    assert!(srt["text"].as_str().unwrap().contains(&stamp), "{}", srt["text"]);
    let vtt = app.run("narration.caption.export", json!({"format": "vtt", "words": true})).unwrap();
    let v = vtt["text"].as_str().unwrap();
    assert!(v.starts_with("WEBVTT") && v.contains("<00:00:"), "{v}");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.srt").to_string_lossy().into_owned();
    app.run("narration.caption.export", json!({"path": path})).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), srt["text"].as_str().unwrap(), "the format follows the path");
    // a cue read too fast is flagged
    run(&mut app, "narration.caption.style", json!({"maxCps": 8})).unwrap();
    tick(&mut app);
    assert!(status(&app)["captions"].as_array().unwrap().iter().any(|c| c["tooFast"] == true));
    // the lane and the panel draw (edges, marks, the style controls)
    select(&mut app, Some(Source::Line(id)));
    with_tracks(app, 900.0, 320.0, |h| h.run_steps(2));
}

#[test]
fn pronunciations_go_into_the_sound_key_and_the_job() {
    let mut app = app_with(30, 30.0, segs(), json!([]));
    let id = app.run("narration.add", json!({"text": "DDPM learns to denoise."})).unwrap()["id"].as_u64().unwrap();
    tick(&mut app);
    let n = app.narration.asm.narration.clone();
    let before = super::key_of(&app, &n, n.line(id).unwrap());
    run(&mut app, "narration.lexicon.add", json!({"written": "DDPM", "spoken": "D D P M"})).unwrap();
    tick(&mut app);
    let n = app.narration.asm.narration.clone();
    let after = super::key_of(&app, &n, n.line(id).unwrap());
    assert_ne!(before, after, "a pronunciation makes the line again");
    // without Python the job fails, under the new key: it was asked for with the entry
    assert!(app.narration.speech.failed.contains_key(&after));
    let list = app.run("narration.lexicon.list", json!({})).unwrap();
    assert_eq!(list["lexicon"][0]["spoken"], "D D P M");
    assert!(super::script_lexicon(&app).is_some_and(|l| l.contains("D D P M")), "script runs read through it too");
    assert!(app.run("narration.lexicon.test", json!({})).is_err());
    // the panel's Pronunciation section lists it, with its uses
    let mut h = harness(app, 460.0, 900.0, panel::show);
    h.run_steps(2);
    h.get_by_label_contains("D D P M");
}

#[test]
fn the_music_bed_loops_through_the_holds_and_fades_at_the_end() {
    let s = Sounds::new();
    let pad = s.pad("bed.wav", 10.0);
    let sounds = json!([{"path": pad, "start": 0.0, "end": 10.0, "volume": 1.0, "offset": 0.0, "kind": "music"}]);
    let mut app = app_with(300, 30.0, json!([{"label": "all", "start": 0.0, "end": 10.0}]), sounds);
    settle(&mut app);
    assert_eq!(app.narration.asm.on(splinx_audio::mix::Track::Music).count(), 1, "no hold: the bed as it is");
    run(&mut app, "narration.hold", json!({"segment": "all", "seconds": 12.0})).unwrap();
    settle(&mut app);
    let asm = app.narration.asm.clone();
    let bed: Vec<_> = asm.on(splinx_audio::mix::Track::Music).cloned().collect();
    assert!(bed.len() >= 3, "{:?}", bed.iter().map(|c| (c.start, c.end)).collect::<Vec<_>>());
    assert!(bed[1].looped && bed[1].fade_in == 2.0 && bed[0].fade_out == 2.0);
    assert!((bed[1].start - 8.0).abs() < 1e-9, "overlapping by the crossfade");
    let last = bed.last().unwrap();
    assert!((last.end - asm.length).abs() < 1e-9 && last.fade_out == 3.0, "cut and faded at the end");
    // played once instead
    run(&mut app, "narration.music", json!({"loop": false})).unwrap();
    settle(&mut app);
    assert_eq!(app.narration.asm.on(splinx_audio::mix::Track::Music).count(), 1);
    // the export carries the bed's settings and the captions' mode
    let spec = crate::narration::export_spec(&app, true, "burn").unwrap().unwrap();
    assert_eq!(spec["music"]["loop"], false);
    assert_eq!(spec["captions"]["mode"], "burn");
}

/// An app whose microphone is a virtual input (no hardware), and the input to "speak" into.
fn with_virtual_mic(app: &mut SplinxApp) -> record::Virtual {
    let mic = record::Virtual::new(44_100);
    let m = mic.clone();
    app.narration.record.open = Some(Box::new(move |_| Ok(Box::new(m.clone()) as Box<dyn record::Input>)));
    mic
}

/// A spoken-like burst: `secs` of a harmonic tone with syllables, at `rate`.
fn voice(rate: u32, secs: f64) -> Vec<f32> {
    (0..(secs * f64::from(rate)) as usize)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let syl = (std::f64::consts::PI * (t * 4.0).fract()).sin();
            ((1..6).map(|h| (std::f64::consts::TAU * 150.0 * h as f64 * t).sin() / h as f64).sum::<f64>() * 0.25 * syl) as f32
        })
        .collect()
}

#[test]
fn a_take_is_recorded_kept_as_a_float_wav_and_heard() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(90, 30.0, segs(), json!([]));
    // a saved document: takes go next to it, referenced relatively
    let doc = dir.path().join("talk.splx").to_string_lossy().into_owned();
    app.session.active_mut().unwrap().path = Some(doc);
    let id = app.run("narration.add", json!({"text": "Recorded by hand."})).unwrap()["id"].as_u64().unwrap();
    tick(&mut app);
    let mic = with_virtual_mic(&mut app);
    // count-in first: nothing recorded yet
    app.run("narration.record.start", json!({"id": id})).unwrap();
    assert_eq!(app.run("narration.record.status", json!({})).unwrap()["recording"]["phase"], "countIn");
    // the teleprompter shows (count-in, then recording) without trouble
    {
        let a = std::mem::replace(&mut app, SplinxApp::new(splinx_engine::Session::new(), Default::default()));
        let mut h = harness(a, 1100.0, 760.0, |app, ui| record::show(app, ui.ctx()));
        h.run_steps(2);
        h.get_by_label("Stop and keep");
        app = h.into_state();
    }
    mic.push(&vec![0.01; 4410]); // heard during the count-in: dropped
    if let Some(r) = app.narration.record.recording.as_mut() {
        r.phase = record::Phase::Recording { from: r.input.len(), since: crate::now_ms() };
    }
    mic.push(&voice(44_100, 1.5));
    let r = app.run("narration.record.stop", json!({})).unwrap();
    assert!((r["seconds"].as_f64().unwrap() - 1.5).abs() < 0.01, "{r}");
    // written in the background, then added as the line's take
    let t0 = std::time::Instant::now();
    while app.narration.asm.narration.line(id).unwrap().takes.is_empty() && t0.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        tick(&mut app);
    }
    let l = app.narration.asm.narration.line(id).unwrap().clone();
    let take = l.active_take().unwrap().clone();
    assert!(take.file.starts_with("talk takes/line-") && take.file.ends_with(".wav"), "{}", take.file);
    let path = resolve(&app, &take.file);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(u16::from_le_bytes([bytes[20], bytes[21]]), 3, "IEEE float");
    let a = splinx_audio::decode::decode(&bytes).unwrap();
    assert_eq!((a.rate, a.channels.len()), (48_000, 1));
    assert!((a.seconds() - 1.5).abs() < 0.01);
    // heard instead of the voice: made, from the take's file
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    assert_eq!((c.status, c.path.as_deref()), (Status::Made, Some(path.as_str())));
    // a second take, then A/B back to the first and to the voice
    let second = app.run("narration.take.add", json!({"id": id, "file": take.file, "name": "Second"})).unwrap()["take"].as_u64().unwrap();
    tick(&mut app);
    assert_eq!(app.narration.asm.narration.line(id).unwrap().take, Some(second));
    run(&mut app, "narration.take.activate", json!({"id": id, "take": null})).unwrap();
    tick(&mut app);
    assert_ne!(app.narration.asm.clip(Source::Line(id)).unwrap().status, Status::Made, "the voice: made again");
    // too short a take is not kept; discarding keeps nothing
    app.run("narration.record.start", json!({"id": id, "countIn": false})).unwrap();
    mic.push(&vec![0.1; 1000]);
    assert!(app.run("narration.record.stop", json!({})).is_err());
    app.run("narration.record.start", json!({"id": id})).unwrap();
    assert_eq!(app.run("narration.record.stop", json!({"keep": false})).unwrap()["kept"], false);
}

#[test]
fn a_refused_microphone_says_where_to_allow_it() {
    let mut app = app_with(30, 30.0, segs(), json!([]));
    let id = app.run("narration.add", json!({"text": "Hello."})).unwrap()["id"].as_u64().unwrap();
    let mic = with_virtual_mic(&mut app);
    app.run("narration.record.start", json!({"id": id, "countIn": false})).unwrap();
    mic.push(&vec![0.0; 44_100 * 2]);
    if let Some(r) = app.narration.record.recording.as_mut() {
        r.phase = record::Phase::Recording { from: 0, since: crate::now_ms() - 1600.0 };
    }
    tick(&mut app);
    assert!(app.narration.record.recording.is_none());
    assert!(app.narration.record.error.as_deref().is_some_and(|e| e.contains("microphone")));
}

#[test]
fn takes_are_cleaned_when_loaded_and_switch_in_the_panel() {
    let s = Sounds::new();
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let id = app.run("narration.add", json!({"text": "A clean take."})).unwrap()["id"].as_u64().unwrap();
    // a take with a second of silence each side
    let mut x = vec![0.0f32; 48_000];
    x.extend(voice(48_000, 1.0));
    x.extend(vec![0.0f32; 48_000]);
    let path = s.0.path().join("take.wav").to_string_lossy().into_owned();
    std::fs::write(&path, splinx_audio::decode::wav_f32(&splinx_audio::Audio::mono(48_000, x))).unwrap();
    app.run("narration.take.add", json!({"id": id, "file": path})).unwrap();
    settle(&mut app);
    // trimmed to the speech and its margin (0.15 s each side)
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    assert!((c.end - c.start - 1.3).abs() < 0.05, "{}", c.end - c.start);
    assert!((c.trim - 0.85).abs() < 0.05, "{}", c.trim);
    // trimming off: the whole file
    run(&mut app, "narration.clean", json!({"id": id, "trim": false})).unwrap();
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Line(id)).unwrap().clone();
    assert!((c.end - c.start - 3.0).abs() < 0.05);
    // the panel shows Record, the voice and the take; the line's chips draw
    select(&mut app, Some(Source::Line(id)));
    let mut h = harness(app, 520.0, 900.0, panel::show);
    h.run_steps(2);
    h.get_by_label("Take 1");
    h.get_by_label("Neural voice");
}

#[test]
fn the_music_ducks_under_the_voice_and_envelopes_shape_it() {
    let s = Sounds::new();
    let pad = s.pad("bed.wav", 6.0);
    let sounds = json!([{"path": pad, "start": 0.0, "end": 6.0, "volume": 1.0, "offset": 0.0, "kind": "music"}]);
    let mut app = app_with(180, 30.0, json!([{"label": "all", "start": 0.0, "end": 6.0}]), sounds);
    let take = s.0.path().join("v.wav").to_string_lossy().into_owned();
    let mut x = vec![0.0f32; 48_000];
    x.extend(voice(48_000, 2.0));
    std::fs::write(&take, splinx_audio::decode::wav_f32(&splinx_audio::Audio::mono(48_000, x))).unwrap();
    let id = app.run("narration.add", json!({"text": "Under the music.", "pin": {"segment": "all"}})).unwrap()["id"].as_u64().unwrap();
    app.run("narration.take.add", json!({"id": id, "file": take, "clean": {"trim": false}})).unwrap();
    settle(&mut app);
    app.narration.audio.update_program(&app.narration.asm.clone());
    let duck = app.narration.audio.duck.clone().expect("the bed ducks");
    let db = |s: f64| splinx_audio::db(duck.at((s * 48_000.0) as i64));
    // before the voice: the bed as it is; under it: the depth (8 dB); a look-ahead before it starts
    assert!(db(0.5).abs() < 0.1, "{}", db(0.5));
    assert!((db(2.0) + 8.0).abs() < 0.2, "{}", db(2.0));
    assert!(db(0.97) < -1.0, "starts down just before the first syllable: {}", db(0.97));
    assert!(db(5.5) > -1.0, "back up after: {}", db(5.5));
    // a point drawn on the Music lane multiplies in
    run(&mut app, "narration.envelope", json!({"target": "music", "points": [[0, -6], [6, -6]]})).unwrap();
    settle(&mut app);
    app.narration.audio.update_program(&app.narration.asm.clone());
    let duck = app.narration.audio.duck.clone().unwrap();
    assert!((splinx_audio::db(duck.at(48_000 * 2)) + 14.0).abs() < 0.3);
    // ducking off: only the drawn points
    run(&mut app, "narration.mix", json!({"duck": {"on": false}})).unwrap();
    settle(&mut app);
    app.narration.audio.update_program(&app.narration.asm.clone());
    let duck = app.narration.audio.duck.clone().unwrap();
    assert!((splinx_audio::db(duck.at(48_000 * 2)) + 6.0).abs() < 0.1);
    // stems add up to the mix, are aligned and of equal length
    let p = render::program(&app).unwrap();
    let st = render::stems(&p, [1.0; 3]);
    assert!(st.iter().all(|x| x.len() == st[0].len()) && st[0].len() == 2 * p.end as usize);
    let mut sum = vec![0.0f32; st[0].len()];
    p.render(0, &mut sum[..], [1.0; 3], [1.0; 3]);
    let worst = (0..sum.len()).map(|i| (st[0][i] + st[1][i] + st[2][i] - sum[i]).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-5, "{worst}");
    // and the mix's loudness is measured and brought to the target
    let l = audio::measure_program(&p, [1.0; 3]);
    assert!(l.integrated.is_finite());
    // the Music lane with its envelope and a selected clip's envelope and fades draw
    run(&mut app, "narration.envelope", json!({"target": {"line": id}, "points": [[0.5, -3]], "fadeIn": 0.2})).unwrap();
    select(&mut app, Some(Source::Line(id)));
    app.narration.view.fit = true;
    with_tracks(app, 900.0, 360.0, |h| h.run_steps(2));
}

#[test]
fn effects_are_placed_at_the_playhead_moved_and_removed() {
    let mut app = app_with(90, 30.0, segs(), json!([]));
    let lib = app.run("narration.effects", json!({})).unwrap();
    assert_eq!(lib["builtin"].as_array().unwrap().len(), 6);
    let fx = run(&mut app, "narration.effect.add", json!({"sound": "builtin:chime", "start": 1.25})).unwrap()["id"].as_u64().unwrap();
    settle(&mut app);
    let c = app.narration.asm.clip(Source::Effect(fx)).unwrap().clone();
    assert_eq!((c.track, c.start, c.status.clone()), (splinx_audio::mix::Track::Sound, 1.25, Status::Made));
    assert!((c.end - c.start - 2.2).abs() < 1e-6);
    // decoded from the library, heard
    assert!(matches!(app.narration.audio.loads.get(&c.key(app.narration.audio.rate()).unwrap()), Some(audio::Load::Ready(_))));
    run(&mut app, "narration.effect.edit", json!({"id": fx, "start": 2.0, "db": -6})).unwrap();
    tick(&mut app);
    let c = app.narration.asm.clip(Source::Effect(fx)).unwrap().clone();
    assert!((c.start - 2.0).abs() < 1e-9 && (c.volume - splinx_audio::amplitude(-6.0)).abs() < 1e-6);
    run(&mut app, "narration.effect.remove", json!({"id": fx})).unwrap();
    tick(&mut app);
    assert!(app.narration.asm.clip(Source::Effect(fx)).is_none());
}

#[test]
fn chapters_come_from_the_scenes_until_named_and_show_on_the_ruler() {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
    app.run("file.new", json!({"name": "explainer", "width": 320, "height": 180})).unwrap();
    app.run(
        "script.timeline.begin",
        json!({"name": "explainer", "frames": 90, "fps": 30.0, "duration": 3.0, "loop": false, "segments": segs(),
               "slides": [{"label": "Opening", "start": 0.0, "end": 1.5}, {"label": "The result", "start": 1.5, "end": 3.0}]}),
    )
    .unwrap();
    for k in 1..=90 {
        app.run("script.timeline.clear", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": k as f64, "y": 10, "width": 5, "height": 5})).unwrap();
        app.run("script.timeline.frame", json!({"frame": k})).unwrap();
    }
    app.run("script.timeline.end", json!({})).unwrap();
    tick(&mut app);
    let ch = app.run("narration.chapters", json!({})).unwrap();
    assert_eq!(ch["from"], "scenes");
    assert_eq!(ch["chapters"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Opening", "The result"]);
    // named chapters replace them; the export carries them with the captions' language
    run(&mut app, "narration.chapter.add", json!({"t": 0.0, "title": "Start"})).unwrap();
    let id = run(&mut app, "narration.chapter.add", json!({"t": 2.0, "title": "End"})).unwrap()["id"].as_u64().unwrap();
    run(&mut app, "narration.chapter.edit", json!({"id": id, "t": 2.5})).unwrap();
    run(&mut app, "narration.caption.style", json!({"language": "de"})).unwrap();
    app.run("narration.add", json!({"text": "Hello."})).unwrap();
    tick(&mut app);
    let ch = app.run("narration.chapters", json!({})).unwrap();
    assert_eq!((ch["from"].as_str(), ch["chapters"][1]["start"].as_f64()), (Some("named"), Some(2.5)));
    let spec = crate::narration::export_spec(&app, false, "track").unwrap().unwrap();
    assert_eq!(spec["chapters"][1], json!({"start": 2.5, "title": "End"}));
    assert_eq!(spec["captions"]["language"], "de");
    // the ruler shows them as flags
    app.narration.view.fit = true;
    with_tracks(app, 900.0, 320.0, |h| {
        h.run_steps(2);
        h.get_by_label("Chapter End");
        h.get_by_label("Chapter Start");
    });
}

#[test]
fn script_voiceovers_are_edited_from_the_panel_into_their_call() {
    let s = Sounds::new();
    let vo = s.speech("vo.wav", 1.0, 2);
    let src = "from splinx import draw as sx\n\nsx.play(a, label=\"intro\")\nwith sx.voiceover(text=\"A first line.\", rate=180) as d:\n    sx.wait(d)\nsx.play(b, label=\"spread\")\n";
    let sounds = json!([{"path": vo, "start": 0.2, "end": 1.2, "volume": 1.0, "offset": 0.0, "kind": "voice", "text": "A first line.", "line": 4, "rate": 180}]);
    let segments = json!([{"label": "intro", "start": 0.0, "end": 1.0, "line": 3}, {"label": "spread", "start": 1.0, "end": 2.0, "line": 6}, {"label": "end", "start": 2.0, "end": 3.0}]);
    let mut app = app_with(90, 30.0, segments, sounds);
    app.ui.script.text = src.to_string();
    app.script.ran_text = Some(src.to_string());
    settle(&mut app);
    // the text and the voice, written into that call only
    let r = app.run("narration.script.edit", json!({"script": 1, "text": "A better first line.", "voice": "af_sky"})).unwrap();
    assert_eq!(r["line"], 4);
    assert_eq!(app.ui.script.text, src.replace("text=\"A first line.\", rate=180)", "text=\"A better first line.\", rate=180, voice=\"af_sky\")"));
    assert!(app.ui.script.dirty);
    // a second edit to the same call still lands
    app.run("narration.script.edit", json!({"script": 1, "rate": 165})).unwrap();
    assert!(app.ui.script.text.contains("rate=165, voice=\"af_sky\")"));
    // the script edited there by hand since: refused, nothing written
    app.ui.script.text = app.ui.script.text.replace("A better first line.", "Typed in the editor.");
    let before = app.ui.script.text.clone();
    assert!(app.run("narration.script.edit", json!({"script": 1, "text": "From the panel."})).unwrap_err().contains("changed"));
    assert_eq!(app.ui.script.text, before);
    // the panel shows the line as synced, with its call's line
    select(&mut app, Some(Source::Script(0)));
    let mut h = harness(app, 520.0, 700.0, panel::show);
    h.run_steps(2);
    h.get_by_label("script line 4");
}

#[test]
fn a_panel_line_moves_into_the_script_at_its_segment() {
    let src = "from splinx import draw as sx\n\nsx.play(a, label=\"intro\")\nsx.play(b, label=\"spread\")\n";
    let segments = json!([{"label": "intro", "start": 0.0, "end": 1.0, "line": 3}, {"label": "spread", "start": 1.0, "end": 2.0, "line": 4}, {"label": "end", "start": 2.0, "end": 3.0}]);
    let mut app = app_with(90, 30.0, segments, json!([]));
    app.ui.script.text = src.to_string();
    app.script.ran_text = Some(src.to_string());
    let id = app.run("narration.add", json!({"text": "Now it spreads.", "voice": "af_sky", "pin": {"segment": "spread"}})).unwrap()["id"]
        .as_u64()
        .unwrap();
    tick(&mut app);
    app.run("narration.script.move", json!({"id": id})).unwrap();
    assert_eq!(
        app.ui.script.text,
        "from splinx import draw as sx\n\nsx.play(a, label=\"intro\")\nwith sx.voiceover(text=\"Now it spreads.\", voice=\"af_sky\"):\n    sx.play(b, label=\"spread\")\n"
    );
    tick(&mut app);
    assert!(app.narration.asm.narration.line(id).is_none(), "out of the panel");
    // further edits wait for a run (the run's lines no longer match the text)
    assert!(app.script.ran_text.is_none());
}

#[test]
fn the_plan_gives_each_segments_room_and_the_review_finds_what_sounds_amateur() {
    let s = Sounds::new();
    let mut app = app_with(90, 30.0, segs(), json!([]));
    tick(&mut app);
    let p = app.run("narration.plan", json!({"wpm": 180})).unwrap();
    let segs = p["segments"].as_array().unwrap();
    assert_eq!(segs.len(), 3);
    assert_eq!(segs[0]["words"], 3.0, "1 s at 180 wpm");
    // two lines on the same segment, one long: overflow and two voices at once
    let a = app
        .run("narration.add", json!({"text": "This first line runs much longer than its little segment.", "pin": {"segment": "intro"}}))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let b = app
        .run("narration.add", json!({"text": "And this one starts at the same time.", "voice": "af_sky", "pin": {"segment": "intro"}}))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    tick(&mut app);
    for id in [a, b] {
        made_line(&mut app, id, &s.speech(&format!("{id}.wav"), 2.5, id), 2.5);
    }
    let r = app.run("narration.review", json!({})).unwrap();
    let kinds: Vec<&str> = r["issues"].as_array().unwrap().iter().filter_map(|i| i["kind"].as_str()).collect();
    assert_eq!(r["ok"], false);
    assert!(kinds.contains(&"overflow") && kinds.contains(&"overlap"), "{kinds:?}");
    assert!(r["issues"].as_array().unwrap().iter().all(|i| i["fix"].as_str().is_some_and(|f| !f.is_empty())));
}

#[test]
fn a_run_into_a_new_document_takes_the_narration_along() {
    let mut app = app_with(30, 30.0, segs(), json!([]));
    app.run("narration.add", json!({"text": "Kept across runs.", "pin": {"segment": "spread"}})).unwrap();
    tick(&mut app);
    // the last run's document saved: the next run records into a new one of the same name
    let first = app.script.timeline.doc;
    app.session.active_mut().unwrap().path = Some("/tmp/saved.splx".into());
    app.run("file.new", json!({"name": "explainer", "width": 320, "height": 180})).unwrap();
    app.run(
        "script.timeline.begin",
        json!({"name": "explainer", "frames": 2, "fps": 30.0, "duration": 2.0 / 30.0, "loop": false, "segments": segs()}),
    )
    .unwrap();
    for k in 1..=2 {
        app.run("script.timeline.clear", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": k as f64, "y": 10, "width": 5, "height": 5})).unwrap();
        app.run("script.timeline.frame", json!({"frame": k})).unwrap();
    }
    app.run("script.timeline.end", json!({})).unwrap();
    assert_ne!(app.script.timeline.doc, first);
    tick(&mut app);
    tick(&mut app);
    assert_eq!(app.narration.asm.narration.lines.len(), 1, "the line came along");
    assert_eq!(app.narration.asm.narration.lines[0].text, "Kept across runs.");
}

#[test]
fn chapters_tied_to_scenes_start_exactly_with_them_and_follow_holds() {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
    app.run("file.new", json!({"name": "explainer", "width": 320, "height": 180})).unwrap();
    app.run(
        "script.timeline.begin",
        json!({"name": "explainer", "frames": 90, "fps": 30.0, "duration": 3.0, "loop": false, "segments": segs(),
               "slides": [{"label": "Opening", "start": 0.0, "end": 1.5}, {"label": "The result", "start": 1.5, "end": 3.0}]}),
    )
    .unwrap();
    for k in 1..=90 {
        app.run("script.timeline.clear", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": k as f64, "y": 10, "width": 5, "height": 5})).unwrap();
        app.run("script.timeline.frame", json!({"frame": k})).unwrap();
    }
    app.run("script.timeline.end", json!({})).unwrap();
    tick(&mut app);
    let scene = |app: &SplinxApp, i: usize| app.narration.asm.scenes_out[i].start;
    // the default chapters are the scenes' exact starts
    let ch = app.run("narration.chapters", json!({})).unwrap();
    assert_eq!(ch["chapters"][1]["start"].as_f64(), Some(scene(&app, 1)));
    // a named chapter tied to a scene: the scene's start, also after a hold before it moves the scene
    run(&mut app, "narration.chapter.add", json!({"scene": "Opening", "title": "Introduction"})).unwrap();
    let id = run(&mut app, "narration.chapter.add", json!({"scene": "The result", "title": "What it means"})).unwrap()["id"].as_u64().unwrap();
    run(&mut app, "narration.hold", json!({"segment": "intro", "seconds": 0.36})).unwrap();
    tick(&mut app);
    let ch = app.run("narration.chapters", json!({})).unwrap();
    assert_eq!(ch["chapters"][1]["title"], "What it means");
    assert_eq!(ch["chapters"][1]["start"].as_f64(), Some(scene(&app, 1)), "exactly with its scene");
    assert!((scene(&app, 1) - 1.86).abs() < 1e-6, "the hold moved the scene: {}", scene(&app, 1));
    let spec = crate::narration::export_spec(&app, false, "track").unwrap().unwrap();
    assert_eq!(spec["chapters"][1]["start"].as_f64(), Some(scene(&app, 1)));
    // moved by hand, it stays where it was put
    run(&mut app, "narration.chapter.edit", json!({"id": id, "t": 2.5})).unwrap();
    tick(&mut app);
    assert_eq!(app.run("narration.chapters", json!({})).unwrap()["chapters"][1]["start"].as_f64(), Some(2.5));
    assert!(run(&mut app, "narration.chapter.add", json!({"scene": 2})).is_err(), "a scene by number is refused");
}

/// What a stub recogniser was asked: the takes and the written word, each time.
type Asked = std::sync::Arc<std::sync::Mutex<Vec<(Vec<String>, String)>>>;

/// A recogniser that answers like `splinx.anim.phonemes.recognise` (and reads respellings), and remembers what it
/// was asked: the takes and the written word.
fn stub_recogniser(app: &mut SplinxApp) -> Asked {
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let a = asked.clone();
    app.narration.learn.recognise = Some(std::sync::Arc::new(move |q: &serde_json::Value| {
        if let Some(r) = q["respell"].as_str() {
            return Ok(json!({"ipa": if r == "lah muh" { "lˈɑː mˈʌ" } else { "" }}));
        }
        let paths: Vec<String> = q["paths"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().to_string()).collect();
        a.lock().unwrap().push((paths.clone(), q["written"].as_str().unwrap().to_string()));
        if let Some(p) = paths.iter().find(|p| !std::path::Path::new(p).is_file()) {
            return Err(format!("no file {p}"));
        }
        Ok(json!({"ipa": "lˈɑːmə", "heard": "lɑːmɛ", "default": "ˈɛl lˌæ mˈɑː", "seconds": 0.48, "phonemes": [],
                  "choices": [{"ipa": "lˈɑːmə", "source": "default", "fit": -1.5}, {"ipa": "lˈɑːmɛ", "source": "heard", "fit": 0.0},
                              {"ipa": "ˈɛl lˌæ mˈɑː", "source": "default", "fit": -14.0}]}))
    }));
    asked
}

/// Tick until the word being learned is reviewed (the recogniser runs on its own thread).
fn until_reviewed(app: &mut SplinxApp) {
    let t0 = std::time::Instant::now();
    while app.run("narration.lexicon.review", json!({})).unwrap()["stage"] == "recognising" && t0.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        tick(app);
    }
}

#[test]
fn a_word_is_learned_from_a_recording_reviewed_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(30, 30.0, segs(), json!([]));
    let doc = dir.path().join("talk.splx").to_string_lossy().into_owned();
    app.session.active_mut().unwrap().path = Some(doc);
    tick(&mut app);
    let mic = with_virtual_mic(&mut app);
    let asked = stub_recogniser(&mut app);
    assert!(app.run("narration.lexicon.record", json!({})).is_err(), "needs the written word");
    assert_eq!(app.run("narration.lexicon.record", json!({"written": "LLaMA"})).unwrap()["recording"], "LLaMA");
    assert!(app.run("narration.lexicon.record", json!({"written": "GPT"})).is_err(), "one word at a time");
    assert_eq!(app.run("narration.lexicon.review", json!({})).unwrap()["stage"], "recording");
    // the Record card shows while listening
    {
        let a = std::mem::replace(&mut app, SplinxApp::new(splinx_engine::Session::new(), Default::default()));
        let mut h = harness(a, 520.0, 900.0, panel::show);
        h.run_steps(2);
        h.get_by_label_contains("Say “LLaMA”");
        app = h.into_state();
    }
    mic.push(&voice(44_100, 0.6));
    let r = app.run("narration.lexicon.stop", json!({})).unwrap();
    assert!((r["seconds"].as_f64().unwrap() - 0.6).abs() < 0.01, "{r}");
    until_reviewed(&mut app);
    let st = app.run("narration.lexicon.review", json!({})).unwrap();
    assert_eq!((st["stage"].as_str(), st["ipa"].as_str(), st["default"].as_str()), (Some("review"), Some("lˈɑːmə"), Some("ˈɛl lˌæ mˈɑː")));
    let file = st["file"].as_str().unwrap().to_string();
    assert!(file.starts_with("talk takes/pronounce-llama-") && file.ends_with(".wav"), "{file}");
    let (paths, written) = asked.lock().unwrap()[0].clone();
    assert_eq!((paths.len(), written.as_str()), (1, "LLaMA"));
    let path = paths[0].clone();
    let a = splinx_audio::decode::decode(&std::fs::read(&path).unwrap()).unwrap();
    assert!((a.seconds() - 0.6).abs() < 0.01, "the recording is written as a WAV");
    // the review card: the readings to choose from, each to hear, the phonemes to edit, a respelling, Keep
    assert_eq!(st["choices"].as_array().unwrap().len(), 3);
    assert_eq!((st["choices"][1]["ipa"].as_str(), st["choices"][1]["source"].as_str()), (Some("lˈɑːmɛ"), Some("heard")));
    {
        let a = std::mem::replace(&mut app, SplinxApp::new(splinx_engine::Session::new(), Default::default()));
        let mut h = harness(a, 520.0, 900.0, panel::show);
        h.run_steps(2);
        h.get_by_label("Keep");
        h.get_by_label("Say it again");
        h.get_by_label("Beta");
        h.get_by_label_contains("/ˈɛl lˌæ mˈɑː/");
        h.get_by_label_contains("◉ /lˈɑːmə/");
        // a choice picked by ear
        h.get_by_label_contains("○ /lˈɑːmɛ/").click();
        h.run_steps(2);
        assert_eq!(h.state().narration.learn.learn.as_ref().unwrap().ipa, "lˈɑːmɛ");
        app = h.into_state();
    }
    assert_eq!(app.run("narration.lexicon.review", json!({"choose": 0})).unwrap()["ipa"], "lˈɑːmə");
    assert!(app.run("narration.lexicon.review", json!({"choose": 7})).is_err());
    assert!(app.run("narration.lexicon.review", json!({"play": "voice", "choice": 9})).is_err());
    // typed the way it sounds: its phonemes become the first choice, chosen
    app.run("narration.lexicon.review", json!({"respell": "lah muh"})).unwrap();
    let t0 = std::time::Instant::now();
    while app.run("narration.lexicon.review", json!({})).unwrap()["respelling"] == true && t0.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        tick(&mut app);
    }
    let st = app.run("narration.lexicon.review", json!({})).unwrap();
    assert_eq!((st["ipa"].as_str(), st["choices"][0]["source"].as_str(), st["respell"].as_str()), (Some("lˈɑː mˈʌ"), Some("typed"), Some("lah muh")));
    assert!(app.run("narration.lexicon.review", json!({"respell": " "})).is_err());
    // said again: a second take, judged with the first
    assert_eq!(app.run("narration.lexicon.record", json!({"written": "LLaMA", "again": true})).unwrap()["take"], 2);
    mic.push(&voice(44_100, 0.5));
    app.run("narration.lexicon.stop", json!({})).unwrap();
    until_reviewed(&mut app);
    let (paths, _) = asked.lock().unwrap()[1].clone();
    assert_eq!(paths.len(), 2, "the new take and the first");
    assert_eq!(paths[1], path);
    let st = app.run("narration.lexicon.review", json!({})).unwrap();
    assert_eq!((st["takes"].as_u64(), st["ipa"].as_str()), (Some(2), Some("lˈɑːmə")));
    let file = st["file"].as_str().unwrap().to_string();
    assert!(file.starts_with("talk takes/pronounce-llama-"), "the newest take is kept: {file}");
    // edited, then kept: an entry from a recording, saved with the document
    app.run("narration.lexicon.review", json!({"ipa": "lˈɑːmɐ"})).unwrap();
    app.run("narration.lexicon.keep", json!({})).unwrap();
    tick(&mut app);
    let list = app.run("narration.lexicon.list", json!({})).unwrap();
    let e = &list["lexicon"][0];
    assert_eq!((e["written"].as_str(), e["ipa"].as_str(), e["source"].as_str()), (Some("LLaMA"), Some("lˈɑːmɐ"), Some("recording")));
    assert_eq!((e["file"].as_str(), e["seconds"].as_f64()), (Some(file.as_str()), Some(0.48)));
    assert_eq!(app.run("narration.lexicon.review", json!({})).unwrap()["stage"], "idle");
    assert!(app.run("narration.lexicon.keep", json!({})).is_err(), "nothing left to keep");
}

#[test]
fn a_word_recording_stops_after_the_word_and_takes_sound_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(30, 30.0, segs(), json!([]));
    app.session.active_mut().unwrap().path = Some(dir.path().join("talk.splx").to_string_lossy().into_owned());
    tick(&mut app);
    let mic = with_virtual_mic(&mut app);
    stub_recogniser(&mut app);
    app.run("narration.lexicon.record", json!({"written": "LLaMA"})).unwrap();
    mic.push(&voice(44_100, 0.5));
    tick(&mut app);
    // the word was heard a while ago; now quiet: it stops by itself and is recognised
    if let Some(pronounce::Learn { stage: pronounce::Stage::Recording { spoke, .. }, .. }) = app.narration.learn.learn.as_mut() {
        *spoke = Some(crate::now_ms() - pronounce::TAIL_MS - 100.0);
    }
    mic.push(&vec![0.0; 4410]);
    tick(&mut app);
    until_reviewed(&mut app);
    let st = app.run("narration.lexicon.review", json!({})).unwrap();
    assert_eq!(st["stage"], "review", "{st}");
    let path = app.narration.learn.learn.as_ref().unwrap().path.clone();
    assert_eq!(app.run("narration.lexicon.discard", json!({})).unwrap()["discarded"], true);
    // silence only: nothing kept, and it says so
    app.run("narration.lexicon.record", json!({"written": "GPT"})).unwrap();
    mic.push(&vec![0.001; 44_100]);
    assert!(app.run("narration.lexicon.stop", json!({})).is_err());
    assert!(app.narration.learn.error.as_deref().is_some_and(|e| e.contains("Nothing was heard")));
    // an existing sound file is recognised directly
    assert!(app.run("narration.lexicon.record", json!({"written": "LLaMA", "path": "/no/such/file.wav"})).is_err());
    assert_eq!(app.run("narration.lexicon.record", json!({"written": "LLaMA", "path": path})).unwrap()["recognising"], "LLaMA");
    until_reviewed(&mut app);
    assert_eq!(app.run("narration.lexicon.review", json!({})).unwrap()["file"].as_str(), Some(path.as_str()));
    assert!(app.run("narration.lexicon.review", json!({"play": "loud"})).is_err());
    // without a recogniser (no Python): an error, nothing left half done
    app.run("narration.lexicon.discard", json!({})).unwrap();
    app.narration.learn.recognise = None;
    assert!(app.run("narration.lexicon.record", json!({"written": "LLaMA", "path": path})).is_err());
    assert_eq!(app.run("narration.lexicon.review", json!({})).unwrap()["stage"], "idle");
}

#[test]
fn a_changed_python_preference_counts_for_the_voice_at_once() {
    let mut app = app_with(30, 30.0, segs(), json!([]));
    // the host's rule: the interpreter found, else the preference
    app.services.python_command = Some(Box::new(|job: &crate::script::ScriptJob| crate::script::PythonCommand {
        program: match &job.interpreter {
            Some(crate::script::Interpreter::Python(p) | crate::script::Interpreter::Uv(p)) => p.clone(),
            None => job.python.clone(),
        },
        args: if matches!(job.interpreter, Some(crate::script::Interpreter::Uv(_))) {
            ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"].map(String::from).to_vec()
        } else {
            vec![]
        },
        env: vec![],
    }));
    // found for "uv" at launch
    app.session.prefs.script_python = "uv".into();
    app.script.python_for = Some("uv".into());
    app.script.python = Some(crate::script::PythonInfo {
        interpreter: crate::script::Interpreter::Uv("/opt/homebrew/bin/uv".into()),
        label: "uv".into(),
        ready: true,
        source: "preference".into(),
        uv: Some("/opt/homebrew/bin/uv".into()),
    });
    let py = super::voice_python(&mut app).unwrap();
    assert_eq!(py.program, "/opt/homebrew/bin/uv");
    assert!(py.args.iter().any(|a| a.starts_with("kokoro-onnx")), "uv adds the voice's package: {:?}", py.args);
    // the preference changes (Preferences, or prefs.set from an agent): the old uv is not used any more
    app.session.prefs.script_python = "/opt/venv/bin/python3".into();
    let py = super::voice_python(&mut app).unwrap();
    assert_eq!((py.program.as_str(), py.args.len()), ("/opt/venv/bin/python3", 0));
}

/// A keyed square with a chime at 1 s on its narration (no script timeline): the tracks drive the Timeline.
fn keyed_app(keys: bool) -> SplinxApp {
    let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
    app.run("shape.rectangle", json!({"x": 40, "y": 40, "width": 40, "height": 40})).unwrap();
    if keys {
        app.run("anim.setKey", json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        app.run("anim.setKey", json!({"prop": "x", "t": 4, "value": 100})).unwrap();
        app.run("anim.settings", json!({"duration": 4})).unwrap();
    }
    super::run(&mut app, "narration.effect.add", json!({"sound": "builtin:chime", "start": 1.0})).unwrap();
    settle(&mut app);
    app.narration.view.open = true;
    app
}

/// The time readout's text (its clock and "frame k / N").
fn readout(h: &egui_kittest::Harness<'_, SplinxApp>) -> String {
    use egui_kittest::kittest::NodeT;
    let n = h.get_by_label_contains(" frame ");
    n.value().or_else(|| n.accesskit_node().label()).unwrap_or_default()
}

#[test]
fn the_tracks_play_button_plays_a_keyframe_animation_and_the_ruler_seeks_it() {
    // the clock stands still: only the sound taken below moves the playhead
    let now = 1.0e12;
    crate::set_test_clock(now);
    let app = keyed_app(true);
    assert_eq!(plays(&app), Plays::Keys);
    with_tracks(app, 1000.0, 300.0, |h| {
        // the readout counts the animation's frames, the tracks run to its end
        assert!(readout(h).ends_with("frame 1 / 120"), "{}", readout(h));
        h.get_by_label("Play").click();
        h.run_steps(1);
        assert!(h.state().timeline.playing(), "▶ starts the Timeline");
        assert!(is_playing(h.state()));
        // the sound plays half a second: the playhead follows it
        let app = h.state_mut();
        let now = now + 60_000.0;
        app.narration.audio.take(24_000, now).unwrap();
        app.narration.audio.take(0, now).unwrap();
        crate::timeline_sound::position(app, now);
        crate::timeline::tick(app, &egui::Context::default());
        let t = app.timeline.t;
        assert!(t > 0.3 && (playhead(app) - t).abs() < 1e-9, "{t}");
        h.run_steps(1);
        let shown = readout(h);
        assert!(!shown.ends_with("frame 1 / 120") && shown.starts_with("0:00."), "{shown}");
        // ▶ again pauses
        h.get_all_by_label("Pause").next().unwrap().click();
        h.run_steps(1);
        assert!(!h.state().timeline.playing() && !h.state().narration.audio.keyframes);
        // a click on the ruler moves the Timeline's playhead
        let v = h.state().narration.view.clone();
        let x = 200.0 + ((2.5 - v.scroll) * v.zoom) as f32;
        h.state_mut().narration.view.snap = false;
        let y = 38.0 + 30.0;
        for (pressed, steps) in [(true, 1), (false, 2)] {
            h.event(egui::Event::PointerMoved(pos2(x, y)));
            h.event(egui::Event::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(steps);
        }
        let t = h.state().timeline.t;
        assert!((t - 2.5).abs() < 0.05 && h.state().timeline.open, "{t}");
        let want = format!("{} frame {} / 120", tracks::clock(t), (t * 30.0).floor() as u64 + 1);
        assert_eq!(readout(h), want);
    });
}

#[test]
fn with_nothing_to_play_the_tracks_play_button_is_disabled() {
    let app = keyed_app(false);
    assert_eq!(plays(&app), Plays::Nothing);
    with_tracks(app, 1000.0, 300.0, |h| {
        use egui_kittest::kittest::NodeT;
        let play = h.get_by_label("Play");
        assert!(play.accesskit_node().is_disabled(), "shown disabled");
        play.click();
        h.run_steps(1);
        assert!(!h.state().timeline.playing() && !is_playing(h.state()));
    });
}
