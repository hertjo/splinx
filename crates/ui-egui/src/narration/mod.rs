//! Narration: the Narration panel (Window › Narration, a tab next to Script), the audio tracks under the canvas, and
//! the playback that makes the timeline heard.
//!
//! - [`assemble`]: everything on the timeline in output time (the panel's lines, the script's sounds, captions,
//!   segments stretched by holds);
//! - [`speech`]: the lines' sounds made in the background with the script's voices and speech cache;
//! - [`audio`]: decoding, the mix and the transport whose clock drives the frames;
//! - [`tracks`]: the multitrack view under the canvas (segments, narration, sound, music, captions);
//! - [`panel`]: the script-first Narration panel.
//!
//! The model lives in the document ([`splinx_doc::narration`]) and every edit is an engine command (`narration.*`),
//! so it is saved, undone and reachable from scripts and agents. The commands here are the app's own:
//! `narration.status` (each line's sound and place), `narration.generate`, `narration.select`, `narration.play`,
//! `narration.tracks`, `narration.view`, `narration.solo` and `narration.loop`.

pub mod assemble;
pub mod audio;
pub mod panel;
pub mod speech;
pub mod tracks;

#[cfg(test)]
pub(crate) mod tests;

use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_audio::mix::Track;
use splinx_doc::narration::Narration;

use crate::SplinxApp;
pub use assemble::{Assembly, Source, Status};

/// The tracks view's state (not saved with the document).
#[derive(Clone, Debug)]
pub struct View {
    /// The clip selected (also the Narration panel's line).
    pub selected: Option<Source>,
    /// Points per second of timeline, and the second at the left edge.
    pub zoom: f64,
    pub scroll: f64,
    /// Fit the whole timeline on the next frame.
    pub fit: bool,
    /// Snap drags to segment boundaries.
    pub snap: bool,
    /// The tracks are shown under the canvas.
    pub open: bool,
    /// Their height (points), and how far the lanes are scrolled down (points).
    pub height: f32,
    pub vscroll: f32,
    /// Narration, sound, music, captions folded to a thin lane.
    pub collapsed: [bool; 4],
    /// Soloed tracks (monitoring only).
    pub solo: [bool; 3],
    /// A loop range (output seconds) set on the ruler.
    pub loop_range: Option<(f64, f64)>,
    /// The panel scrolls the selected line into view.
    pub reveal: bool,
}

impl Default for View {
    fn default() -> Self {
        View {
            selected: None,
            zoom: 40.0,
            scroll: 0.0,
            fit: true,
            snap: true,
            open: true,
            height: tracks::DEFAULT_HEIGHT,
            vscroll: 0.0,
            collapsed: [false; 4],
            solo: [false; 3],
            loop_range: None,
            reveal: false,
        }
    }
}

/// The app's narration runtime.
#[derive(Default)]
pub struct Runtime {
    pub audio: audio::AudioState,
    pub speech: speech::Speech,
    /// This frame's timeline.
    pub asm: Arc<Assembly>,
    pub view: View,
    /// The tracks panel's interaction state.
    pub drag: Option<tracks::Drag>,
    /// The panel's edit buffers: (line, text being typed), the new line being typed.
    pub editing: Option<(u64, String)>,
    pub draft: String,
    /// A line held by its grip: (its id, the pointer's y).
    pub reorder: Option<(u64, f32)>,
    /// The clip played on its own (▶ on a line).
    pub playing_clip: Option<Source>,
    /// The voice sample to play once it is made.
    pub preview_want: Option<String>,
    /// A voice being previewed (desktop): its sound playing on its own.
    #[cfg(not(target_arch = "wasm32"))]
    pub preview: Option<splinx_voice::audio::Player>,
}

/// The made line's sound, its state and its length (seconds) for the layout.
fn line_state(app: &SplinxApp, n: &Narration, l: &splinx_doc::narration::Line) -> (Status, Option<String>, Option<f64>) {
    let key = n.signature(l);
    // a recording: made already
    let (st, path) = match &l.file {
        Some(f) => (Status::Made, Some(f.clone())),
        None => app.narration.speech.status(&key),
    };
    let len = path.as_ref().and_then(|p| match app.narration.audio.loads.get(&audio::Key::new(p, app.narration.audio.rate(), 1.0)) {
        Some(audio::Load::Ready(l)) => Some(l.seconds),
        _ => None,
    });
    (st, path, len)
}

/// Make the sounds of lines not made yet (in the background).
fn make_missing(app: &mut SplinxApp, force: bool, only: Option<&[u64]>) -> usize {
    let Some(n) = assemble::doc_uid(app).and_then(|u| app.session.documents().iter().find(|d| d.uid == u)).and_then(|d| d.doc.narration.clone())
    else {
        return 0;
    };
    let jobs: Vec<speech::Job> = n
        .lines
        .iter()
        .filter(|l| only.is_none_or(|o| o.contains(&l.id)))
        .filter(|l| !l.text.trim().is_empty() && l.file.is_none())
        .map(|l| {
            let voice = n.voice_of(l);
            speech::Job {
                key: n.signature(l),
                text: l.text.trim().to_string(),
                voice: (!voice.is_empty()).then(|| voice.to_string()),
                rate: n.rate_of(l),
            }
        })
        .collect();
    if jobs.iter().all(|j| app.narration.speech.made.contains_key(&j.key) || app.narration.speech.pending.contains(&j.key)) {
        return 0;
    }
    let py = python(app);
    app.narration.speech.request(jobs, py, force)
}

/// How the Script panel's Python runs (none: no scripts here).
pub(crate) fn python(app: &SplinxApp) -> Option<crate::script::PythonCommand> {
    let f = app.services.python_command.as_ref()?;
    let job = crate::script::job(app, 0);
    Some(f(&job))
}

/// Per frame: take made sounds and decoded audio, make what is missing, assemble the timeline, feed the mixer.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let mut changed = app.narration.speech.poll();
    changed |= app.narration.audio.poll_loads();
    make_missing(app, false, None);
    let asm = assemble::assemble(app, &|n, l| line_state(app, n, l));
    // a sound file gone from the cache: make it again
    let gone: Vec<String> = asm
        .clips
        .iter()
        .filter_map(|c| {
            let p = c.path.as_ref()?;
            let k = audio::Key::new(p, app.narration.audio.rate(), c.tempo);
            app.narration.audio.failure(&k).filter(|e| e.contains("No such file")).map(|_| p.clone())
        })
        .collect();
    if !gone.is_empty() {
        let keys: Vec<String> = app.narration.speech.made.iter().filter(|(_, p)| gone.contains(p)).map(|(k, _)| k.clone()).collect();
        for k in keys {
            app.narration.speech.forget(&k);
        }
        app.narration.audio.loads.retain(|k, _| !gone.contains(&k.path));
    }
    let active = !asm.clips.is_empty() || app.script.timeline.ready();
    if active {
        let open = app.services.open_audio.as_mut();
        app.narration.audio.ensure_output(open);
        app.narration.audio.update_program(&asm);
        if let Some(t) = &app.narration.audio.transport {
            let tracks = asm.narration.tracks;
            for (i, tr) in Track::ALL.iter().enumerate() {
                let lvl = tracks.get(tr.id()).unwrap_or_default();
                t.set_track(*tr, splinx_audio::amplitude(lvl.db as f32), lvl.mute, app.narration.view.solo[i]);
            }
        }
    }
    app.narration.asm = Arc::new(asm);
    app.narration.audio.pump(crate::now_ms());
    let loading = app.narration.audio.loads.values().any(|l| matches!(l, audio::Load::Loading));
    if changed || loading || app.narration.speech.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(if changed { 0 } else { 120 }));
    }
    play_preview(app);
}

/// A voice sample made: play it on its own (desktop).
fn play_preview(app: &mut SplinxApp) {
    let Some(key) = app.narration.preview_want.clone() else { return };
    let (st, path) = app.narration.speech.status(&key);
    match (st, path) {
        (Status::Made, Some(path)) => {
            app.narration.preview_want = None;
            #[cfg(not(target_arch = "wasm32"))]
            {
                let decoded = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| splinx_audio::decode::decode(&b));
                match decoded {
                    Ok(a) => {
                        let mono: Vec<f32> = (0..a.frames())
                            .map(|i| {
                                let (l, r) = a.frame(i);
                                0.5 * (l + r)
                            })
                            .collect();
                        match splinx_voice::audio::Player::start() {
                            Ok(p) => {
                                p.queue().push(&splinx_voice::Pcm { rate: a.rate, samples: mono });
                                app.narration.preview = Some(p);
                            }
                            Err(e) => app.status(e),
                        }
                    }
                    Err(e) => app.status(e),
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = path;
        }
        (Status::Failed(e), _) => {
            app.narration.preview_want = None;
            app.status(e);
        }
        _ => {}
    }
}

/// What playback shows this frame.
pub enum Drive {
    Frame(usize),
    Ended,
}

/// The script timeline's playback, driven by the audio clock: the frame to show, or that it ended. None: not
/// playing.
pub fn drive(app: &mut SplinxApp) -> Option<Drive> {
    let now = crate::now_ms();
    let tl = &app.script.timeline;
    if !tl.ready() || tl.recording {
        if app.narration.audio.driving {
            if let Some(t) = &app.narration.audio.transport {
                t.pause();
            }
            app.narration.audio.driving = false;
        }
        return None;
    }
    let asm = app.narration.asm.clone();
    let open = app.services.open_audio.as_mut();
    let t = app.narration.audio.ensure_output(open);
    t.set_speed(app.ui.script.timeline_speed);
    let range = if tl.looping { Some(app.narration.view.loop_range.unwrap_or((0.0, asm.length))) } else { None };
    t.set_loop(range);
    let playing = tl.playing;
    match (playing, app.narration.audio.driving) {
        (Some((since, from)), false) => {
            // from the frame playback started at, as far on as the time since then
            let speed = app.ui.script.timeline_speed.max(0.01);
            let mut at = asm.frame_time(tl, from) + ((now - since) / 1000.0).max(0.0) * speed;
            match range {
                Some((a, b)) if b > a && at >= b => at = a + (at - a).rem_euclid(b - a),
                Some((a, b)) if at < a || at > b => at = a,
                _ => {}
            }
            app.narration.audio.update_program(&asm);
            t.play_from(at);
            app.narration.audio.take_ended();
            app.narration.audio.driving = true;
        }
        (None, true) => {
            t.pause();
            app.narration.audio.driving = false;
            app.narration.audio.stop_at = None;
            return None;
        }
        (None, false) => return None,
        (Some(_), true) => {}
    }
    app.narration.audio.pump(now);
    if app.narration.audio.take_ended() || !t.playing() {
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = None;
        return Some(Drive::Ended);
    }
    let pos = t.position(now);
    if let Some(stop) = app.narration.audio.stop_at
        && pos >= stop
    {
        t.pause();
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = None;
        return Some(Drive::Ended);
    }
    Some(Drive::Frame(asm.frame_playing(tl, pos)))
}

/// The playhead (output seconds): the transport's while it plays, else the frame shown.
pub fn playhead(app: &SplinxApp) -> f64 {
    let tl = &app.script.timeline;
    if app.narration.audio.driving
        && let Some(t) = &app.narration.audio.transport
    {
        return t.position(crate::now_ms());
    }
    if tl.ready() {
        return app.narration.asm.frame_time(tl, tl.current);
    }
    app.narration.audio.transport.as_ref().map_or(0.0, |t| t.position(crate::now_ms()))
}

/// Move the playhead to output time `out`: the frame there is shown and, while dragging, a snippet of the sound
/// there plays.
pub fn seek(app: &mut SplinxApp, out: f64, scrub: bool) {
    let asm = app.narration.asm.clone();
    let out = out.clamp(0.0, asm.length.max(0.0));
    let tl = &app.script.timeline;
    if tl.ready() {
        let k = asm.frame_at(tl, out);
        crate::script_timeline::bring_forward(app);
        if let Err(e) = app.run("script.timeline.seek", json!({"frame": k + 1})) {
            app.status(e);
        }
    }
    let open = app.services.open_audio.as_mut();
    let t = app.narration.audio.ensure_output(open);
    if scrub {
        t.scrub(out);
    } else {
        t.seek(out);
    }
}

/// Play `source`'s clip on its own (from its start to its end, the animation with it).
pub fn play_clip(app: &mut SplinxApp, source: Source) -> Result<Value, String> {
    let asm = app.narration.asm.clone();
    let c = asm.clip(source).ok_or("no such clip")?;
    let (a, b) = (c.start, c.end);
    app.narration.playing_clip = Some(source);
    if app.script.timeline.ready() {
        let k = asm.frame_at(&app.script.timeline, a);
        crate::script_timeline::bring_forward(app);
        app.run("script.timeline.seek", json!({"frame": k + 1}))?;
        app.script.timeline.playing = Some((crate::now_ms(), k));
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = Some(b);
    } else {
        let open = app.services.open_audio.as_mut();
        let t = app.narration.audio.ensure_output(open);
        t.play_from(a);
    }
    Ok(json!({"from": a, "to": b}))
}

/// Is `source` the clip playing on its own now?
pub fn clip_playing(app: &SplinxApp, source: Source) -> bool {
    app.narration.playing_clip == Some(source) && app.script.timeline.playing.is_some() && app.narration.audio.stop_at.is_some()
}

/// ▶ on a line: play it on its own, or stop it when it is playing.
pub fn toggle_clip(app: &mut SplinxApp, source: Source) {
    let r = if clip_playing(app, source) {
        app.narration.playing_clip = None;
        app.run("script.timeline.play", json!({"on": false}))
    } else {
        play_clip(app, source)
    };
    if let Err(e) = r {
        app.status(e);
    }
}

/// Select a clip (and its line in the panel).
pub fn select(app: &mut SplinxApp, source: Option<Source>) {
    app.narration.view.selected = source;
    app.narration.view.reveal = true;
}

/// Run an engine `narration.*` command on the narration's document (the script timeline's).
pub fn run(app: &mut SplinxApp, id: &str, params: Value) -> Result<Value, String> {
    let uid = assemble::doc_uid(app);
    let entered = uid.and_then(|u| app.session.enter_document(&json!(u)).ok());
    let r = app.run(id, params);
    if let Some(e) = entered {
        app.session.leave_document(e);
    }
    r
}

/// Fill in what placing commands need from the timeline: `segments`, `scenes`, `lengths`.
pub fn inject(app: &SplinxApp, id: &str, params: &mut Value) {
    if !matches!(id, "narration.retime" | "narration.fit" | "narration.layout") {
        return;
    }
    let Some(p) = params.as_object_mut() else { return };
    let asm = &app.narration.asm;
    let span = |s: &splinx_doc::narration::Span| json!({"label": s.label, "start": s.start, "end": s.end});
    if !p.contains_key("segments") {
        p.insert("segments".into(), json!(asm.segments.iter().map(span).collect::<Vec<_>>()));
    }
    if !p.contains_key("scenes") {
        p.insert("scenes".into(), json!(asm.scenes.iter().map(span).collect::<Vec<_>>()));
    }
    if !p.contains_key("lengths") {
        let mut m = Map::new();
        for c in &asm.clips {
            if let (Source::Line(id), true) = (c.source, c.measured) {
                m.insert(id.to_string(), json!((c.end - c.start) * c.tempo));
            }
        }
        p.insert("lengths".into(), Value::Object(m));
    }
}

fn source_json(s: Source) -> Value {
    match s {
        Source::Line(id) => json!({"line": id}),
        Source::Script(i) => json!({"script": i + 1}),
    }
}

fn source_of(p: &Value) -> Option<Source> {
    match (p.get("line").or_else(|| p.get("id")).and_then(Value::as_u64), p.get("script").and_then(Value::as_u64)) {
        (Some(id), _) => Some(Source::Line(id)),
        (None, Some(i)) if i >= 1 => Some(Source::Script(i as usize - 1)),
        _ => None,
    }
}

/// `narration.status`.
pub fn status(app: &SplinxApp) -> Value {
    let asm = &app.narration.asm;
    let status_name = |s: &Status| match s {
        Status::Made => "made",
        Status::Making => "making",
        Status::Stale => "stale",
        Status::Failed(_) => "failed",
    };
    let clip = |c: &assemble::Clip| {
        let words = c.text.as_deref().map_or(0, |t| t.split_whitespace().count());
        let seconds = c.end - c.start;
        let voice = match c.source {
            Source::Line(id) => asm.narration.line(id).map(|l| asm.narration.voice_of(l).to_string()),
            Source::Script(_) => None,
        };
        json!({
            "words": words,
            "wpm": if words > 0 && seconds > 0.0 { json!((words as f64 * 60.0 / seconds * 10.0).round() / 10.0) } else { Value::Null },
            "voice": voice,
            "source": source_json(c.source),
            "track": c.track.id(),
            "label": c.label,
            "start": c.start,
            "end": c.end,
            "tempo": c.tempo,
            "status": status_name(&c.status),
            "error": if let Status::Failed(e) = &c.status { Some(e.clone()) } else { None },
            "measured": c.measured,
            "path": c.path,
            "pinned": c.pin.map(|(k, i)| json!({"kind": if k == splinx_doc::narration::PinKind::Segment { "segment" } else { "scene" }, "index": i + 1})),
            "overflow": c.overflow,
            "lost": c.lost,
            "fromScript": matches!(c.source, Source::Script(_)),
        })
    };
    json!({
        "doc": asm.doc,
        "length": asm.length,
        "animation": asm.anim_length,
        "held": asm.map.total(),
        "clips": asm.clips.iter().map(clip).collect::<Vec<_>>(),
        "captions": asm.cues.iter().map(|(q, s)| json!({"start": q.start, "end": q.end, "text": q.text, "source": source_json(*s)})).collect::<Vec<_>>(),
        "segments": asm.segments_out.iter().map(|s| json!({"label": s.label, "start": s.start, "end": s.end, "held": s.held})).collect::<Vec<_>>(),
        "playhead": playhead(app),
        "playing": app.narration.audio.driving,
        "selected": app.narration.view.selected.map(source_json),
        "making": app.narration.speech.pending.len(),
        "device": app.narration.audio.device,
        "speakers": app.narration.audio.has_device(),
        "tracksOpen": app.narration.view.open,
        "solo": Track::ALL.iter().filter(|t| app.narration.view.solo[t.index()]).map(|t| t.id()).collect::<Vec<_>>(),
        "loop": app.narration.view.loop_range.map(|(a, b)| json!([a, b])),
    })
}

/// The panel's narration for an export: its lines' sounds at their places (`sound`: for a format with sound), the
/// holds and the tracks' levels (none: no panel narration). Lines not made yet are an error: the export would leave
/// them out.
pub fn export_spec(app: &SplinxApp, sound: bool) -> Result<Option<Value>, String> {
    let asm = &app.narration.asm;
    let lines: Vec<&assemble::Clip> = asm.clips.iter().filter(|c| matches!(c.source, Source::Line(_))).collect();
    if lines.is_empty() && asm.narration.holds.is_empty() && asm.narration.tracks.is_default() {
        return Ok(None);
    }
    let lines: Vec<&assemble::Clip> = if sound { lines } else { Vec::new() };
    let missing = lines.iter().filter(|c| c.status != Status::Made).count();
    if missing > 0 {
        return Err(format!("{missing} narration line(s) aren't made yet: wait for them (Window › Narration) or delete them"));
    }
    let clips: Vec<Value> = lines
        .iter()
        .filter_map(|c| Some(json!({"path": c.path.as_ref()?, "start": c.start, "text": c.text, "volume": c.volume, "tempo": c.tempo})))
        .collect();
    Ok(Some(json!({
        "clips": clips,
        "holds": asm.narration.holds.iter().map(|h| json!({"segment": h.segment, "occurrence": h.occurrence, "seconds": h.seconds})).collect::<Vec<_>>(),
        "tracks": serde_json::to_value(asm.narration.tracks).unwrap_or(Value::Null),
    })))
}

/// The app's `narration.*` commands; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "narration.status" => Ok(status(app)),
        "narration.voices" => {
            app.narration.speech.list_system_voices();
            let neural: Vec<Value> = speech::KOKORO_VOICES.iter().map(|v| json!({"id": v, "description": speech::describe(v)})).collect();
            Ok(json!({
                "neural": neural,
                "system": app.narration.speech.system_voices,
                "listingSystem": app.narration.speech.system_voices.is_empty(),
                "default": "af_heart",
                "narrator": {"voice": app.narration.asm.narration.voice, "rate": app.narration.asm.narration.rate},
            }))
        }
        "narration.generate" => {
            let only: Option<Vec<u64>> = p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect());
            let n = make_missing(app, true, only.as_deref());
            Ok(json!({"queued": n, "making": app.narration.speech.pending.len()}))
        }
        "narration.select" => {
            let s = source_of(p);
            select(app, s);
            Ok(json!({"selected": s.map(source_json)}))
        }
        "narration.play" => match source_of(p) {
            Some(s) => play_clip(app, s),
            None => Err("line: a line's id, or script: a script sound's number (narration.status)".into()),
        },
        "narration.tracks" => {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.narration.view.open);
            app.narration.view.open = on;
            if on {
                app.narration.view.fit = true;
            }
            Ok(json!({"open": on}))
        }
        "narration.view" => {
            let v = &mut app.narration.view;
            if p.get("fit").and_then(Value::as_bool) == Some(true) {
                v.fit = true;
            }
            if let Some(z) = p.get("zoom").and_then(Value::as_f64).filter(|z| z.is_finite()) {
                v.zoom = z.clamp(tracks::MIN_ZOOM, tracks::MAX_ZOOM);
                v.fit = false;
            }
            if let Some(s) = p.get("scroll").and_then(Value::as_f64).filter(|s| s.is_finite()) {
                v.scroll = s.max(0.0);
                v.fit = false;
            }
            if let Some(s) = p.get("snap").and_then(Value::as_bool) {
                v.snap = s;
            }
            if let Some(h) = p.get("height").and_then(Value::as_f64).filter(|h| h.is_finite()) {
                v.height = (h as f32).clamp(tracks::MIN_HEIGHT, tracks::MAX_HEIGHT);
            }
            if let Some(c) = p.get("collapse").and_then(Value::as_object) {
                for (k, on) in c {
                    let i = match k.as_str() {
                        "narration" => 0,
                        "sound" => 1,
                        "music" => 2,
                        "captions" => 3,
                        _ => continue,
                    };
                    v.collapsed[i] = on.as_bool().unwrap_or(false);
                }
            }
            Ok(json!({"zoom": v.zoom, "scroll": v.scroll, "snap": v.snap, "height": v.height, "collapsed": v.collapsed}))
        }
        "narration.solo" => match p.get("track").and_then(Value::as_str).and_then(Track::parse) {
            Some(t) => {
                let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.narration.view.solo[t.index()]);
                app.narration.view.solo[t.index()] = on;
                Ok(json!({"track": t.id(), "solo": on}))
            }
            None => Err("track: narration, sound or music".into()),
        },
        "narration.loop" => {
            let range = match (p.get("from").and_then(Value::as_f64), p.get("to").and_then(Value::as_f64)) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() && b > a && a >= 0.0 => Some((a, b)),
                (None, None) => None,
                _ => return Some(Err("from and to: output seconds, from before to (neither: no loop range)".into())),
            };
            app.narration.view.loop_range = range;
            if range.is_some() {
                app.script.timeline.looping = true;
            }
            Ok(json!({"loop": range.map(|(a, b)| json!([a, b]))}))
        }
        _ => return None,
    })
}
