//! Script timeline: scrubbing through an animation script's frames in the Script panel.
//!
//! In live mode an animation (`sx.Anim`, `clients/python/splinx/anim.py`) draws each of its
//! frames into the app's document named after it and, after each one, asks the panel to keep it:
//! `script.timeline.begin {name, frames, fps, duration, loop}` before the first frame, then
//! `script.timeline.frame {frame, clear?}` after drawing frame `frame` (1-based), which keeps that
//! document's layers (shared `Arc`s: no copy of the art) and, with `clear`, empties the document
//! (newer packages instead send `script.timeline.clear` at the start of the next frame's batch, so the
//! canvas goes straight from one frame to the next and never shows the empty page in between; `begin`
//! answers `clears: true` when the app has it)
//! for the next frame, and `script.timeline.end` after the last.
//!
//! A recording is bound to the document it began in: frames keep that document's layers whichever
//! tab is active (the client names it with `doc` on every request of the recording), so switching
//! tabs or another script opening a document doesn't disturb it; the recording goes on in the
//! background. Closing the document stops the recording, saying so. Playing or scrubbing from the
//! strip brings the document to the front.
//!
//! The panel then shows a Timeline strip above the output: play / pause, loop, a scrubber over
//! the frames and the frame counter. Showing a frame puts its kept layers back into the document
//! (no undo step; a document without unsaved changes stays so), so scrubbing is instant: no re-run.
//! Playing steps through the frames at the animation's frame rate, wrapping when it loops. A
//! re-run (an edit, a parameter) records the frames again and shows the frame shown before; a
//! clean run that records no animation removes the strip. `script.timeline.seek {frame? | t?}`,
//! `script.timeline.play {on?}` and `script.timeline.loop {on?}` drive it from the control
//! channel; `script.status` has `timeline`.
//!
//! A sequence (`sx.Sequence`, `clients/python/splinx/transitions.py`) also sends its segments
//! with `script.timeline.begin {segments: [{label, start, end}]}` (seconds): its plays and waits.
//! The strip then shows them as labelled spans under the scrubber; clicking one shows the frame
//! where it starts (`script.timeline.seek {segment}`, 1-based).
//!
//! Slides (`sx.slide`) come with it too: `script.timeline.begin {slides: [{label, start, end, loop}]}`
//! (seconds; older packages send none). The strip marks where each one ends; Present mode
//! ([`crate::present`]) plays them one at a time, full screen; `script.timeline.seek {slide}`
//! (1-based) shows a slide's last frame.
//!
//! Sounds come with it too: `script.timeline.begin {sounds: [{path, start, end, volume, offset, text, kind}]}`
//! (seconds; `kind` is `voice` for `sx.voiceover`, `sound` for `sx.sound`, `music` for `Anim(audio=…)`). The app
//! plays them with the frames ([`crate::narration`]): the audio is then the clock playback follows.
//!
//! A quick preview (`sx.quick()`, `$SPLINX_QUICK`) sends `script.timeline.begin {quick: {stride,
//! scale, full_frames}}`: the strip marks it with a "quick preview" badge (its tooltip says what was
//! left out) until a full recording replaces it.

use std::sync::Arc;

use egui::{CornerRadius, Rect, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};
use splinx_doc::Node;

use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// Frames a timeline holds at most: three minutes at 30 fps (90 s at 60). Frames share what stays the same from
/// one to the next ([`share_unchanged`]), so an explainer's frame holds little more than what moves.
pub const MAX_FRAMES: usize = 5400;
/// The strip's height.
pub const HEIGHT: f32 = 58.0;
/// The longest name kept.
const MAX_NAME: usize = 200;
/// Segments kept at most, and the longest label.
pub const MAX_SEGMENTS: usize = 500;
const MAX_LABEL: usize = 80;
/// The band of segment spans under the scrubber.
const SEGMENTS_H: f32 = 18.0;

/// A slide of an animation (`sx.slide`): it plays from `start` to `end` (seconds) on a click and
/// then holds its last frame, or plays its span over and over while held (`looping`).
#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    pub label: String,
    pub start: f64,
    pub end: f64,
    pub looping: bool,
}

/// A slide in frames (0-based): where it starts and the frame it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideSpan {
    pub start: usize,
    pub hold: usize,
    pub looping: bool,
}

/// A sound the script placed (`sx.voiceover`, `sx.sound`, `Anim(audio=…)`), in the animation's seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptSound {
    pub path: String,
    pub start: f64,
    pub end: f64,
    pub volume: f64,
    /// Seconds into the file it starts at.
    pub offset: f64,
    /// What a voiceover says.
    pub text: Option<String>,
    pub track: splinx_audio::mix::Track,
    /// When a voiceover's words are spoken (seconds into its file), when the script knows.
    pub words: Option<std::sync::Arc<crate::narration::speech::Words>>,
    /// The line of the script that made it (1-based), and the voice and rate it was given.
    pub line: Option<u32>,
    pub voice: Option<String>,
    pub rate: Option<f64>,
}

/// Sounds kept at most.
pub const MAX_SOUNDS: usize = 2000;

/// A labelled span of an animation (a play or a wait of a sequence), in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub label: String,
    pub start: f64,
    pub end: f64,
    /// The line of the script that made it (1-based), when known.
    pub line: Option<u32>,
}

/// The animation the last run recorded.
///
/// A re-run of the same animation (an edit, a parameter) records into [`Timeline::next`] while this
/// one stays: the strip, playback and scrubbing keep working on the frames recorded before, and the
/// document keeps showing the frame shown. When the new recording is complete it takes over at the
/// same moment; a run that stops before then leaves the old one.
/// A quick preview's settings (`script.timeline.begin {quick}`): every `stride`-th frame of
/// `full_frames` recorded, rasters at `scale` of their resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quick {
    pub stride: u32,
    pub scale: f64,
    pub full_frames: Option<usize>,
}

/// A frame's artboard finishes, by artboard.
pub type Looks = Vec<Option<Box<splinx_doc::Finish>>>;

/// Keep `boards`' finishes as frame `k`'s (0-based).
fn keep_looks(looks: &mut Vec<Looks>, k: usize, boards: &[splinx_doc::Artboard]) {
    if looks.len() <= k {
        looks.resize(k + 1, Vec::new());
    }
    looks[k] = boards.iter().map(|a| a.finish.clone()).collect();
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    /// The document the frames were drawn into (its uid); none: no animation.
    pub doc: Option<u64>,
    pub name: String,
    pub fps: f64,
    pub duration: f64,
    /// The animation loops (`sx.Anim(loop=True)`): its frames' times run over [0, 1), not [0, 1].
    pub cyclic: bool,
    /// Playback wraps around at the end (the Loop button; starts as `cyclic`).
    pub looping: bool,
    /// Each frame's layers (none: not recorded yet).
    pub frames: Vec<Option<Vec<Arc<Node>>>>,
    /// Each frame's artboard finishes ([`splinx_doc::Finish`], by artboard), so an animated grade,
    /// bloom or grain plays back too; frames past its end have none recorded.
    pub looks: Vec<Looks>,
    /// The frame shown (0-based).
    pub current: usize,
    /// Playing: since when (ms) and from which frame.
    pub playing: Option<(f64, usize)>,
    /// A run is drawing the frames now.
    pub recording: bool,
    /// The run under way recorded an animation.
    reported: bool,
    /// The animation's segments, in time order (none: a plain animation).
    pub segments: Vec<Segment>,
    /// Its slides, in time order (none: no slides marked).
    pub slides: Vec<Slide>,
    /// The sounds the script placed, in time order.
    pub sounds: Vec<ScriptSound>,
    /// Recorded as a quick preview (none: a full recording).
    pub quick: Option<Quick>,
    /// A re-recording under way while this recording stays shown.
    pub next: Option<Box<Timeline>>,
    /// While re-recording: the layers last put into the document (a frame shown); what a frame of
    /// the new recording draws is what the document holds beyond them.
    base: Option<Vec<Arc<Node>>>,
    /// Why the last recording stopped before its end (its document was closed).
    stopped: Option<&'static str>,
    /// The layout check's report the package sent with the end of the recording
    /// (`script.timeline.end {check}`): `{issues: [{message, frames}], clean}`.
    pub check: Option<Value>,
}

impl Timeline {
    /// Frames declared.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Frames recorded.
    pub fn recorded(&self) -> usize {
        self.frames.iter().filter(|f| f.is_some()).count()
    }

    /// The animation's time `t` (0..1) of frame `k` (0-based), as `sx.Anim.t` computes it.
    pub fn t(&self, k: usize) -> f64 {
        let n = self.len();
        if self.cyclic || n < 2 { k as f64 / n.max(1) as f64 } else { k as f64 / (n - 1) as f64 }
    }

    /// The frame shown at time `t` (0..1).
    pub fn frame_at(&self, t: f64) -> usize {
        let n = self.len();
        if n == 0 || !t.is_finite() {
            return 0;
        }
        let k = if self.cyclic { t * n as f64 } else { t * (n.saturating_sub(1)) as f64 };
        (k.round().max(0.0) as usize).min(n - 1)
    }

    /// The frame where segment `i` (0-based) starts.
    pub fn segment_frame(&self, i: usize) -> Option<usize> {
        let s = self.segments.get(i)?;
        if self.duration.is_nan() || self.duration <= 0.0 {
            return Some(0);
        }
        // The first frame at or after the segment's start.
        let n = self.len();
        let k = (0..n).find(|&k| self.t(k) * self.duration >= s.start - 1e-9).unwrap_or(n.saturating_sub(1));
        Some(k)
    }

    /// The segment frame `k` (0-based) lies in.
    pub fn segment_at(&self, k: usize) -> Option<usize> {
        let sec = self.t(k) * self.duration;
        let last = self.segments.len().checked_sub(1)?;
        self.segments.iter().position(|s| s.start - 1e-9 <= sec && sec < s.end - 1e-9).or_else(|| {
            // The very end belongs to the last segment.
            self.segments.get(last).filter(|s| sec >= s.end - 1e-9 && sec <= s.end + 1e-9).map(|_| last)
        })
    }

    /// The slides in frames; an animation without slides is one slide, the whole of it.
    pub fn deck(&self) -> Vec<SlideSpan> {
        let n = self.len();
        if n == 0 {
            return Vec::new();
        }
        if self.slides.is_empty() || self.duration.is_nan() || self.duration <= 0.0 {
            return vec![SlideSpan { start: 0, hold: n - 1, looping: false }];
        }
        self.slides
            .iter()
            .map(|s| {
                let start = self.frame_at(s.start / self.duration);
                let hold = self.frame_at(s.end / self.duration).max(start);
                SlideSpan { start, hold, looping: s.looping }
            })
            .collect()
    }

    /// The slide frame `k` (0-based) belongs to: the first whose span holds it (a frame where one
    /// slide ends and the next starts is the first's: the one it holds).
    pub fn slide_at(&self, k: usize) -> Option<usize> {
        if self.slides.is_empty() {
            return None;
        }
        let deck = self.deck();
        deck.iter().position(|s| s.start <= k && k <= s.hold).or_else(|| deck.iter().rposition(|s| s.start <= k))
    }

    /// Show the timeline (frames recorded, not recording).
    pub fn ready(&self) -> bool {
        self.doc.is_some() && !self.recording && self.recorded() > 0
    }

    /// The frame `playing` shows at `now` (ms) at `speed` × real time, and whether playback ended
    /// (no loop). Faster than the frame rate it skips frames to keep time; slower, it holds them.
    pub fn play_frame(&self, now: f64, speed: f64) -> Option<(usize, bool)> {
        let (_, from) = self.playing?;
        let n = self.len();
        if n == 0 || !(self.fps.is_finite() && self.fps > 0.0) {
            return None;
        }
        let steps = (self.position(now, speed)? - from as f64).floor();
        let steps = if steps.is_finite() { steps.min(1.0e9) as usize } else { 0 };
        let k = from + steps;
        if self.looping {
            Some((k % n, false))
        } else if k >= n - 1 {
            Some((n - 1, true))
        } else {
            Some((k, false))
        }
    }
}

impl Timeline {
    /// Where playback is at `now` (ms): the frame as a fractional count from where it started (not
    /// wrapped).
    fn position(&self, now: f64, speed: f64) -> Option<f64> {
        let (since, from) = self.playing?;
        let speed = if speed.is_finite() && speed > 0.0 { speed } else { 1.0 };
        let p = from as f64 + ((now - since).max(0.0) / 1000.0) * self.fps * speed;
        p.is_finite().then_some(p)
    }

    /// The speed changes from `old` to `new` at `now`: playback goes on from the same moment (the
    /// frame shown and the part of it already shown), only faster or slower from there.
    pub fn change_speed(&mut self, now: f64, old: f64, new: f64) {
        let Some(p) = self.position(now, old) else { return };
        let n = self.len().max(1);
        let whole = p.floor();
        let frac = p - whole;
        let k = if (0.0..1.0e9).contains(&whole) { whole as usize } else { 0 };
        let k = if self.looping { k % n } else { k.min(n - 1) };
        let rate = self.fps * if new.is_finite() && new > 0.0 { new } else { 1.0 };
        self.playing = Some((now - frac * 1000.0 / rate, k));
    }
}

/// Playback speeds the strip's menu offers.
pub const SPEEDS: [f64; 7] = [0.1, 0.25, 0.5, 1.0, 1.5, 2.0, 4.0];
/// The range `script.timeline.speed` takes.
pub const MIN_SPEED: f64 = 0.05;
pub const MAX_SPEED: f64 = 8.0;

/// `0.25×`, `1×`, `1.5×`.
pub fn speed_label(s: f64) -> String {
    format!("{}\u{00d7}", (s * 1000.0).round() / 1000.0)
}

/// Set the playback speed (validated), going on from the moment shown.
pub fn set_speed(app: &mut SplinxApp, speed: f64) -> Result<f64, String> {
    if !(speed.is_finite() && (MIN_SPEED..=MAX_SPEED).contains(&speed)) {
        return Err(format!("speed must be from {MIN_SPEED} to {MAX_SPEED} (1: real time)"));
    }
    let old = app.ui.script.timeline_speed;
    if app.script.timeline.playing.is_some() {
        app.script.timeline.change_speed(crate::now_ms(), old, speed);
    }
    app.ui.script.timeline_speed = speed;
    Ok(speed)
}

/// A run starts.
pub fn run_started(app: &mut SplinxApp) {
    app.script.timeline.reported = false;
}

/// The run ended: recording stops; a clean run that recorded nothing has no timeline. Returns
/// whether this run recorded an animation.
pub fn run_ended(app: &mut SplinxApp, code: Option<i32>) -> bool {
    let tl = &mut app.script.timeline;
    let reported = tl.reported;
    if tl.recording || tl.next.is_some() {
        finish(app);
    }
    let tl = &mut app.script.timeline;
    if code == Some(0) && !reported {
        *tl = Timeline::default();
    }
    reported
}

/// Recording is over: show the frame the timeline showed before (or the last one drawn). A
/// re-recording takes over when it got every frame, at the moment shown; else the old one stays.
fn finish(app: &mut SplinxApp) {
    forget_frame_history(app);
    let tl = &mut app.script.timeline;
    if let Some(mut next) = tl.next.take() {
        tl.base = None;
        if next.recorded() == next.len() && !next.is_empty() {
            next.recording = false;
            next.current = next.frame_at(tl.t(tl.current));
            next.looping = tl.looping;
            next.playing = tl.playing.map(|_| (crate::now_ms(), next.current));
            next.reported = tl.reported;
            *tl = *next;
        }
        let k = tl.current;
        // The document shows the frame (the new recording's, or the old one again).
        let _ = show_frame(app, k);
        return;
    }
    tl.recording = false;
    let n = tl.len();
    if n == 0 {
        return;
    }
    tl.current = tl.current.min(n - 1);
    let k = nearest(tl, tl.current);
    if let Some(k) = k {
        let _ = show_frame(app, k);
    }
}

/// The recorded frame nearest before `k` (else after it).
fn nearest(tl: &Timeline, k: usize) -> Option<usize> {
    (0..=k.min(tl.len().saturating_sub(1)))
        .rev()
        .find(|&i| tl.frames.get(i).is_some_and(Option::is_some))
        .or_else(|| (k..tl.len()).find(|&i| tl.frames.get(i).is_some_and(Option::is_some)))
}

/// Put frame `k`'s layers into the animation's document.
pub fn show_frame(app: &mut SplinxApp, k: usize) -> Result<usize, String> {
    let tl = &app.script.timeline;
    let uid = tl.doc.ok_or("no animation: run a script that draws an sx.Anim")?;
    let k = nearest(tl, k).ok_or("no frame recorded yet")?;
    let layers = tl.frames.get(k).cloned().flatten().ok_or("no frame recorded yet")?;
    let look = tl.looks.get(k).cloned();
    let Some(st) = app.session.document_mut(uid) else {
        app.script.timeline = Timeline::default();
        return Err("the animation's document is closed".into());
    };
    // The frame's finish passes, when they differ from the artboards' now.
    if let Some(look) = look.filter(|l| l.len() == st.doc.artboards.len())
        && st.doc.artboards.iter().zip(&look).any(|(a, f)| &a.finish != f)
    {
        let clean = !st.is_dirty();
        for (a, f) in Arc::make_mut(&mut st.doc).artboards.iter_mut().zip(look) {
            a.finish = f;
        }
        st.revision += 1;
        if clean {
            st.mark_saved();
        }
    }
    let same = st.doc.layers.len() == layers.len() && st.doc.layers.iter().zip(&layers).all(|(a, b)| Arc::ptr_eq(a, b));
    if !same {
        let clean = !st.is_dirty();
        // While re-recording, the run may be part way through drawing its next frame (between two
        // requests): what it drew so far stays, over the frame now shown, and so does its selection.
        let drawn = tl.next.as_ref().and(tl.base.as_ref()).map(|base| beyond(&st.doc.layers, base));
        let keep = drawn.as_ref().is_some_and(|d| st.selection.objects.iter().all(|&id| holds(d, id)));
        Arc::make_mut(&mut st.doc).layers = match &drawn {
            Some(d) => over(&layers, d),
            None => layers,
        };
        if !keep {
            // The selection names objects of the frame shown before.
            st.selection = Default::default();
        }
        st.revision += 1;
        if clean {
            st.mark_saved();
        }
    }
    let tl = &mut app.script.timeline;
    tl.current = k;
    if tl.next.is_some() {
        tl.base = tl.frames.get(k).cloned().flatten();
    }
    Ok(k)
}

/// `layers` with `drawn`'s objects (see [`beyond`]) added on top, layer by layer.
fn over(layers: &[Arc<Node>], drawn: &[Arc<Node>]) -> Vec<Arc<Node>> {
    use splinx_doc::NodeKind;
    let mut out: Vec<Arc<Node>> = layers.to_vec();
    for (i, d) in drawn.iter().enumerate() {
        let new = d.children().map_or(&[][..], Vec::as_slice);
        match out.get_mut(i) {
            Some(layer) if !new.is_empty() => {
                if let NodeKind::Layer { children, .. } = &mut Arc::make_mut(layer).kind {
                    children.extend(new.iter().cloned());
                }
            }
            Some(_) => {}
            None => out.push(d.clone()),
        }
    }
    out
}

/// `id` is one of the objects in `layers` (at any depth).
fn holds(layers: &[Arc<Node>], id: splinx_doc::NodeId) -> bool {
    layers.iter().any(|n| n.id == id || n.children().is_some_and(|c| holds(c, id)))
}

fn num(p: &Value, key: &str) -> Option<f64> {
    p.get(key).and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `script.timeline.*`; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "script.timeline.begin" => begin(app, p),
        "script.timeline.frame" => frame(app, p),
        "script.timeline.clear" => {
            // a first recording's document only: a rerecording draws over the frame shown and takes its new
            // objects back out after each frame itself
            let tl = &app.script.timeline;
            if tl.recording && tl.next.is_none() {
                in_recording_doc(app, |app| {
                    if app.run("select.all", json!({})).is_ok() {
                        let _ = app.run("edit.clear", json!({}));
                    }
                });
            }
            Ok(json!({}))
        }
        "script.timeline.end" => {
            let check = p.get("check").filter(|c| c.is_object()).cloned();
            let tl = &mut app.script.timeline;
            match tl.next.as_mut() {
                Some(next) => next.check = check,
                None if tl.recording => tl.check = check,
                None => {}
            }
            if app.script.timeline.recording || app.script.timeline.next.is_some() {
                finish(app);
            }
            Ok(json!({"frames": app.script.timeline.recorded()}))
        }
        "script.timeline.seek" => seek(app, p),
        "script.timeline.play" => {
            let tl = &mut app.script.timeline;
            if !tl.ready() {
                return Some(Err("no animation to play: run a script that draws an sx.Anim".into()));
            }
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(tl.playing.is_none());
            tl.playing = None;
            if on {
                // At the end of a timeline that doesn't loop: from the start again.
                let from = if !tl.looping && tl.current + 1 >= tl.len() { 0 } else { tl.current };
                tl.playing = Some((crate::now_ms(), from));
            }
            Ok(json!({"playing": on}))
        }
        "script.timeline.speed" => match num(p, "speed") {
            Some(s) => set_speed(app, s).map(|s| json!({"speed": s})),
            None => Err(format!("speed must be a number from {MIN_SPEED} to {MAX_SPEED} (1: real time)")),
        },
        "script.timeline.loop" => {
            let tl = &mut app.script.timeline;
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!tl.looping);
            if tl.looping != on {
                tl.looping = on;
                // Keep playing from the frame shown.
                if tl.playing.is_some() {
                    tl.playing = Some((crate::now_ms(), tl.current));
                }
            }
            Ok(json!({"loop": on}))
        }
        _ => return None,
    })
}

fn begin(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let n = p.get("frames").and_then(Value::as_u64).ok_or("frames must be a whole number")?;
    let n = usize::try_from(n).ok().filter(|n| (1..=MAX_FRAMES).contains(n)).ok_or_else(|| format!("frames must be 1 to {MAX_FRAMES}"))?;
    let fps = num(p, "fps").unwrap_or(30.0);
    if !(fps > 0.0 && fps <= 240.0) {
        return Err("fps must be above 0 and at most 240".into());
    }
    let duration = num(p, "duration").unwrap_or(n as f64 / fps);
    if !(duration > 0.0 && duration <= 86_400.0) {
        return Err("duration must be above 0 seconds and at most a day".into());
    }
    let uid = app.session.active().map(|s| s.uid).ok_or("no document to record the frames of")?;
    let name: String = p.get("name").and_then(Value::as_str).unwrap_or("").chars().take(MAX_NAME).collect();
    let looping = p.get("loop").and_then(Value::as_bool).unwrap_or(true);
    let segments = parse_segments(p.get("segments"), duration)?;
    let slides = parse_slides(p.get("slides"), duration)?;
    let sounds = parse_sounds(p.get("sounds"));
    let quick = parse_quick(p.get("quick"));
    // The same animation, recorded before: it stays shown while the new one records.
    let cur = &app.script.timeline;
    if cur.doc == Some(uid) && cur.name == name && cur.ready() {
        let next = Timeline {
            doc: Some(uid),
            name,
            fps,
            duration,
            cyclic: looping,
            looping,
            frames: vec![None; n],
            recording: true,
            reported: true,
            segments,
            slides,
            sounds,
            quick,
            ..Default::default()
        };
        let tl = &mut app.script.timeline;
        tl.next = Some(Box::new(next));
        tl.reported = true;
        let k = tl.current;
        // The document shows the frame shown (whatever the run left in it), which is the base the
        // new frames are drawn over.
        if let Some(st) = app.session.document_mut(uid) {
            Arc::make_mut(&mut st.doc).layers = Vec::new();
        }
        let _ = show_frame(app, k);
        return Ok(json!({"frames": n, "rerecording": true, "clears": true}));
    }
    let old = std::mem::take(&mut app.script.timeline);
    // The same animation again: the frame shown (at the same moment), and playing on.
    let again = old.doc == Some(uid) && old.name == name && !old.is_empty();
    let mut tl = Timeline {
        doc: Some(uid),
        name,
        fps,
        duration,
        cyclic: looping,
        looping,
        frames: vec![None; n],
        recording: true,
        reported: true,
        segments,
        slides,
        sounds,
        quick,
        ..Default::default()
    };
    if again {
        tl.current = tl.frame_at(old.t(old.current));
        tl.looping = old.looping;
        if old.playing.is_some() {
            tl.playing = Some((crate::now_ms(), tl.current));
        }
    }
    app.script.timeline = tl;
    Ok(json!({"frames": n, "clears": true}))
}

/// `quick: {stride, scale, full_frames}`: a quick preview (anything else, or none: a full recording;
/// a missing or odd setting takes the package's default).
fn parse_quick(v: Option<&Value>) -> Option<Quick> {
    let q = v.filter(|v| v.is_object())?;
    let stride = q.get("stride").and_then(Value::as_u64).filter(|s| (1..=1000).contains(s)).unwrap_or(3) as u32;
    let scale = num(q, "scale").filter(|s| *s > 0.0 && *s <= 1.0).unwrap_or(0.5);
    let full_frames = q.get("full_frames").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
    Some(Quick { stride, scale, full_frames })
}

/// What a quick preview's badge says on hover.
pub fn quick_tip(q: &Quick, frames: usize) -> String {
    let full = q.full_frames.unwrap_or(frames.saturating_mul(q.stride as usize));
    crate::i18n::fmt(
        tl!("Quick preview: {frames} of {full} frames (every {stride}), rasters at {scale}%. Run once without quick for the full animation."),
        &[
            ("frames", &frames.to_string()),
            ("full", &full.to_string()),
            ("stride", &q.stride.to_string()),
            ("scale", &format!("{:.0}", q.scale * 100.0)),
        ],
    )
}

/// `segments: [{label, start, end}]` (seconds): kept in time order, clamped to the animation;
/// empty or reversed spans are left out.
fn parse_segments(v: Option<&Value>, duration: f64) -> Result<Vec<Segment>, String> {
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(Vec::new()) };
    let list = v.as_array().ok_or("segments must be a list of {label, start, end}")?;
    if list.len() > MAX_SEGMENTS {
        return Err(format!("at most {MAX_SEGMENTS} segments"));
    }
    let mut out = Vec::new();
    for s in list {
        let start = num(s, "start").ok_or("each segment needs start and end in seconds")?;
        let end = num(s, "end").ok_or("each segment needs start and end in seconds")?;
        let (start, end) = (start.clamp(0.0, duration), end.clamp(0.0, duration));
        if end <= start {
            continue;
        }
        let label: String = s.get("label").and_then(Value::as_str).unwrap_or("").chars().take(MAX_LABEL).collect();
        let line = s.get("line").and_then(Value::as_u64).filter(|l| *l > 0 && *l < 1_000_000).map(|l| l as u32);
        out.push(Segment { label, start, end, line });
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(out)
}

/// `sounds: [{path, start, end, volume, offset, text, kind}]` (seconds): what can be read of them, in time order
/// (a sound without a path or a time is left out).
fn parse_sounds(v: Option<&Value>) -> Vec<ScriptSound> {
    let Some(list) = v.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<ScriptSound> = list
        .iter()
        .take(MAX_SOUNDS)
        .filter_map(|s| {
            let path = s.get("path").and_then(Value::as_str).filter(|p| !p.is_empty() && p.len() < 4096)?.to_string();
            let start = num(s, "start").filter(|x| *x >= 0.0)?;
            let end = num(s, "end").filter(|e| *e >= start)?;
            let track = match s.get("kind").and_then(Value::as_str) {
                Some("voice") => splinx_audio::mix::Track::Narration,
                Some("music") => splinx_audio::mix::Track::Music,
                _ => splinx_audio::mix::Track::Sound,
            };
            let text = s.get("text").and_then(Value::as_str).map(|t| t.chars().take(2000).collect::<String>()).filter(|t| !t.trim().is_empty());
            Some(ScriptSound {
                path,
                start,
                end,
                volume: num(s, "volume").filter(|v| (0.0..=16.0).contains(v)).unwrap_or(1.0),
                offset: num(s, "offset").filter(|o| *o >= 0.0).unwrap_or(0.0),
                words: s
                    .get("words")
                    .and_then(crate::narration::speech::Words::parse)
                    .filter(|w| text.as_deref().is_some_and(|t| w.fits(t)))
                    .map(std::sync::Arc::new),
                line: s.get("line").and_then(Value::as_u64).filter(|l| *l > 0 && *l < 1_000_000).map(|l| l as u32),
                voice: s.get("voice").and_then(Value::as_str).map(|v| v.chars().take(100).collect()),
                rate: num(s, "rate").filter(|r| (40.0..=500.0).contains(r)),
                text,
                track,
            })
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// `slides: [{label, start, end, loop?}]` (seconds): kept in time order, clamped to the animation;
/// empty spans are left out (the extra keys the package sends, frames, are worked out here again).
fn parse_slides(v: Option<&Value>, duration: f64) -> Result<Vec<Slide>, String> {
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(Vec::new()) };
    let list = v.as_array().ok_or("slides must be a list of {label, start, end, loop?}")?;
    if list.len() > MAX_SEGMENTS {
        return Err(format!("at most {MAX_SEGMENTS} slides"));
    }
    let mut out = Vec::new();
    for s in list {
        let start = num(s, "start").ok_or("each slide needs start and end in seconds")?;
        let end = num(s, "end").ok_or("each slide needs start and end in seconds")?;
        let (start, end) = (start.clamp(0.0, duration), end.clamp(0.0, duration));
        if end < start {
            continue;
        }
        let label: String = s.get("label").and_then(Value::as_str).unwrap_or("").chars().take(MAX_LABEL).collect();
        let looping = s.get("loop").and_then(Value::as_bool).unwrap_or(false);
        out.push(Slide { label, start, end, looping });
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(out)
}

fn frame(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let k = p.get("frame").and_then(Value::as_u64).ok_or("frame must be a whole number from 1")?;
    if app.script.timeline.next.is_some() {
        return frame_next(app, k);
    }
    let tl = &app.script.timeline;
    if !tl.recording {
        return Err(tl.stopped.unwrap_or("no animation is being recorded (script.timeline.begin first)").into());
    }
    let k = usize::try_from(k).ok().filter(|k| (1..=tl.len()).contains(k)).ok_or_else(|| format!("frame must be 1 to {}", tl.len()))?;
    // The recording's own document, whichever is active (the user may have switched tabs).
    let (layers, boards) = {
        let d = &recording_doc(app)?.doc;
        (d.layers.clone(), d.artboards.clone())
    };
    keep_looks(&mut app.script.timeline.looks, k - 1, &boards);
    // Simulations (melting water) are run now, frame by frame as recorded, so playing the frames back draws
    // what was computed here instead of simulating again (which can't keep up in real time).
    layers.iter().for_each(|l| splinx_effects::bake_three_d(l));
    let frames = &mut app.script.timeline.frames;
    let layers = share_unchanged(layers, k.checked_sub(2).and_then(|j| frames.get(j)).and_then(Option::as_ref));
    if let Some(slot) = frames.get_mut(k - 1) {
        *slot = Some(layers);
    }
    if p.get("clear").and_then(Value::as_bool).unwrap_or(false) {
        // Empty the document for the next frame (nothing to select on an empty frame: fine).
        in_recording_doc(app, |app| {
            if app.run("select.all", json!({})).is_ok() {
                let _ = app.run("edit.clear", json!({}));
            }
        });
    }
    forget_frame_history(app);
    Ok(json!({"frame": k, "recorded": app.script.timeline.recorded()}))
}

/// Drop the recording document's undo steps: each frame drawn into it (and emptied again) is one, and stepping
/// back through frames isn't an edit to undo, while every step holds a whole frame (500 of them, a few hundred MB
/// on a long animation).
fn forget_frame_history(app: &mut SplinxApp) {
    if let Some(uid) = app.script.timeline.doc
        && let Some(st) = app.session.document_mut(uid)
    {
        st.history.undo.clear();
        st.history.redo.clear();
    }
}

/// Why a recording stops when its document is closed.
pub const CLOSED: &str = "recording stopped: the animation's document was closed";

/// The document the recording draws into (bound at `script.timeline.begin`). Closed: the
/// recording stops (nothing is kept) and this says so.
fn recording_doc(app: &mut SplinxApp) -> Result<&splinx_engine::DocState, String> {
    let uid = app.script.timeline.doc;
    match uid.and_then(|uid| app.session.documents().iter().position(|d| d.uid == uid)) {
        Some(i) => app.session.documents().get(i).ok_or_else(|| CLOSED.to_string()),
        None => {
            app.script.timeline = Timeline { stopped: Some(CLOSED), ..Default::default() };
            Err(CLOSED.into())
        }
    }
}

/// Run `f` with the recording's document active for the moment (as a request naming it with
/// `doc` runs), then make the document active before active again.
fn in_recording_doc(app: &mut SplinxApp, f: impl FnOnce(&mut SplinxApp)) {
    let Some(uid) = app.script.timeline.doc else { return };
    let Ok(entered) = app.session.enter_document(&json!(uid)) else { return };
    f(app);
    app.session.leave_document(entered);
}

/// Per frame: a recording whose document was closed stops, saying why; a finished one goes.
fn check_recording(app: &mut SplinxApp) {
    let tl = &app.script.timeline;
    let Some(uid) = tl.doc else { return };
    if app.session.documents().iter().any(|d| d.uid == uid) {
        return;
    }
    let recording = tl.recording || tl.next.is_some();
    let _ = recording_doc(app);
    if recording {
        app.status(CLOSED);
    }
}

/// The strip was used (play, scrub, a segment): the animation's document comes to the front, so
/// what it shows can be seen.
pub(crate) fn bring_forward(app: &mut SplinxApp) {
    let Some(uid) = app.script.timeline.doc else { return };
    if app.session.active().is_some_and(|d| d.uid == uid) {
        return;
    }
    if let Some(i) = app.session.documents().iter().position(|d| d.uid == uid) {
        let _ = app.run("document.activate", json!({"index": i}));
    }
}

/// A frame of a re-recording: what the document holds beyond the frame shown is kept as frame
/// `k` of the new recording, and the document goes back to showing the old frame.
fn frame_next(app: &mut SplinxApp, k: u64) -> Result<Value, String> {
    let tl = &app.script.timeline;
    let Some(next) = tl.next.as_ref() else { return Err("no animation is being recorded".into()) };
    let k = usize::try_from(k).ok().filter(|k| (1..=next.len()).contains(k)).ok_or_else(|| format!("frame must be 1 to {}", next.len()))?;
    let uid = tl.doc;
    let base = tl.base.clone().unwrap_or_default();
    let moment = tl.t(tl.current);
    // The recording's own document, whichever is active.
    let (drawn, boards) = {
        let d = &recording_doc(app)?.doc;
        (beyond(&d.layers, &base), d.artboards.clone())
    };
    drawn.iter().for_each(|l| splinx_effects::bake_three_d(l));
    let (recorded, shown) = {
        let Some(next) = app.script.timeline.next.as_mut() else { return Err("no animation is being recorded".into()) };
        let drawn = share_unchanged(drawn.clone(), k.checked_sub(2).and_then(|j| next.frames.get(j)).and_then(Option::as_ref));
        if let Some(slot) = next.frames.get_mut(k - 1) {
            *slot = Some(drawn);
        }
        keep_looks(&mut next.looks, k - 1, &boards);
        // The new frame of the moment shown: shown at once (playback and scrubbing still show the
        // old frames until the new recording is complete).
        (next.recorded(), next.frame_at(moment) + 1 == k)
    };
    let base = if shown {
        app.script.timeline.base = Some(drawn.clone());
        drawn
    } else {
        base
    };
    // The document shows the frame again (no command, no undo step; a clean document stays so).
    if let Some(uid) = uid
        && let Some(st) = app.session.document_mut(uid)
    {
        let clean = !st.is_dirty();
        Arc::make_mut(&mut st.doc).layers = base;
        st.selection = Default::default();
        st.revision += 1;
        if clean {
            st.mark_saved();
        }
    }
    forget_frame_history(app);
    Ok(json!({"frame": k, "recorded": recorded}))
}

/// How far ahead in the frame before an object is looked for (an object added or removed early in a frame shifts
/// the rest by a place or two).
const SHARE_WINDOW: usize = 4;

/// The frame's `layers` with each object that is the same as one at about its place in the frame before (`prev`;
/// all but its ids, which every frame draws anew) replaced by that one, so the frames share it: an explainer's
/// title, equations, axes and notes are then held once, not once a frame. 3D art is left alone (its water is
/// simulated per frame).
fn share_unchanged(layers: Vec<Arc<Node>>, prev: Option<&Vec<Arc<Node>>>) -> Vec<Arc<Node>> {
    let Some(prev) = prev else { return layers };
    layers
        .into_iter()
        .enumerate()
        .map(|(i, mut layer)| {
            let Some(old) = prev.get(i).and_then(|p| p.children()) else { return layer };
            let Some(children) = Arc::make_mut(&mut layer).children_mut() else { return layer };
            let mut at = 0;
            for c in children.iter_mut() {
                if let Some(j) = (at..(at + SHARE_WINDOW).min(old.len())).find(|&j| same_drawing(c, &old[j])) {
                    *c = old[j].clone();
                    at = j + 1;
                }
            }
            layer
        })
        .collect()
}

/// Whether `a` and `b` draw the same: equal in everything but their ids and their members' ids. Never for 3D art.
fn same_drawing(a: &Node, b: &Node) -> bool {
    if std::ptr::eq(a, b) {
        return true;
    }
    if splinx_effects::has_three_d(a) || splinx_effects::has_three_d(b) {
        return false;
    }
    match (a.children(), b.children()) {
        (Some(ac), Some(bc)) => {
            if ac.len() != bc.len() || !ac.iter().zip(bc).all(|(x, y)| same_drawing(x, y)) {
                return false;
            }
            // the members matched: the rest of the two, without them
            let (mut x, mut y) = (a.clone(), b.clone());
            y.id = x.id;
            x.children_mut().map(Vec::clear);
            y.children_mut().map(Vec::clear);
            x == y
        }
        (None, None) => {
            let mut y = b.clone();
            y.id = a.id;
            *a == y
        }
        _ => false,
    }
}

/// The layers with the objects of `base` left out (objects are shared `Arc`s: a layer drawn into
/// holds the base's objects and the new ones).
fn beyond(layers: &[Arc<Node>], base: &[Arc<Node>]) -> Vec<Arc<Node>> {
    use splinx_doc::NodeKind;
    layers
        .iter()
        .enumerate()
        .map(|(i, layer)| {
            let Some(b) = base.get(i) else { return layer.clone() };
            if Arc::ptr_eq(layer, b) {
                // Untouched: nothing new in it.
                let mut empty = (**layer).clone();
                if let NodeKind::Layer { children, .. } = &mut empty.kind {
                    children.clear();
                }
                return Arc::new(empty);
            }
            let old: Vec<&Arc<Node>> = match &b.kind {
                NodeKind::Layer { children, .. } => children.iter().collect(),
                _ => Vec::new(),
            };
            let mut node = (**layer).clone();
            if let NodeKind::Layer { children, .. } = &mut node.kind {
                children.retain(|c| !old.iter().any(|o| Arc::ptr_eq(o, c)));
            }
            Arc::new(node)
        })
        .collect()
}

fn seek(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let tl = &app.script.timeline;
    if !tl.ready() {
        return Err("no animation to scrub: run a script that draws an sx.Anim".into());
    }
    let k = if let Some(f) = p.get("frame").and_then(Value::as_u64) {
        usize::try_from(f).ok().filter(|f| (1..=tl.len()).contains(f)).ok_or_else(|| format!("frame must be 1 to {}", tl.len()))? - 1
    } else if let Some(t) = num(p, "t") {
        tl.frame_at(t.clamp(0.0, 1.0))
    } else if let Some(i) = p.get("segment").and_then(Value::as_u64) {
        let n = tl.segments.len();
        let i = usize::try_from(i)
            .ok()
            .filter(|i| (1..=n).contains(i))
            .ok_or_else(|| if n == 0 { "this animation has no segments".to_string() } else { format!("segment must be 1 to {n}") })?;
        tl.segment_frame(i - 1).unwrap_or(0)
    } else if let Some(i) = p.get("slide").and_then(Value::as_u64) {
        let deck = tl.deck();
        let n = deck.len();
        let i = usize::try_from(i).ok().filter(|i| (1..=n).contains(i)).ok_or_else(|| format!("slide must be 1 to {n}"))?;
        if crate::present::active(app) {
            crate::present::go(app, i - 1, crate::present::How::Hold);
            let k = app.script.timeline.current;
            return Ok(json!({"frame": k + 1, "t": app.script.timeline.t(k), "slide": i}));
        }
        deck.get(i - 1).map_or(0, |s| s.hold)
    } else {
        return Err("give frame (1-based), t (0..1), segment (1-based) or slide (1-based)".into());
    };
    app.script.timeline.playing = None;
    let k = show_frame(app, k)?;
    let slide = app.script.timeline.slide_at(k).map(|i| i + 1);
    Ok(json!({"frame": k + 1, "t": app.script.timeline.t(k), "slide": slide}))
}

/// `script.status`'s `timeline` (null: none).
pub fn status(app: &SplinxApp) -> Value {
    let tl = &app.script.timeline;
    if tl.doc.is_none() {
        return Value::Null;
    }
    json!({
        "name": tl.name,
        "frames": tl.len(),
        "recorded": tl.recorded(),
        "recording": tl.recording || tl.next.is_some(),
        "rerecording": tl.next.as_ref().map(|n| json!({"recorded": n.recorded(), "frames": n.len()})),
        "frame": tl.current + 1,
        "t": tl.t(tl.current),
        "seconds": tl.t(tl.current) * tl.duration,
        "fps": tl.fps,
        "duration": tl.duration,
        "loop": tl.looping,
        "cyclic": tl.cyclic,
        "playing": tl.playing.is_some(),
        "speed": app.ui.script.timeline_speed,
        "segments": tl.segments.iter().map(|s| json!({"label": s.label, "start": s.start, "end": s.end})).collect::<Vec<_>>(),
        "segment": tl.segment_at(tl.current).map(|i| i + 1),
        "slides": tl.slides.iter().zip(tl.deck()).map(|(s, f)| json!({
            "label": s.label, "start": s.start, "end": s.end, "loop": s.looping,
            "startFrame": f.start + 1, "holdFrame": f.hold + 1,
        })).collect::<Vec<_>>(),
        "slide": crate::present::slide(app).or_else(|| tl.slide_at(tl.current)).map(|i| i + 1),
        "presenting": crate::present::status(app),
        "quick": tl.quick.map(|q| json!({"stride": q.stride, "scale": q.scale, "full_frames": q.full_frames})),
    })
}

/// Per frame: playback.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    check_recording(app);
    let tl = &app.script.timeline;
    if tl.recording || !tl.ready() {
        return;
    }
    // the play clock the Timeline uses (unless the Timeline is playing too and keeps it): the frame shown is the one
    // due when it reaches the screen, a lead ahead of the sound heard or the wall clock
    if app.script.timeline.playing.is_some() && !app.timeline.playing() {
        app.timeline.clock.tick(crate::now_ms());
    }
    // the audio clock drives playback: the frame being heard is the frame shown
    match crate::narration::drive(app) {
        Some(crate::narration::Drive::Frame(k)) => {
            if k != app.script.timeline.current {
                let _ = show_frame(app, k);
            }
            ctx.request_repaint();
            return;
        }
        Some(crate::narration::Drive::Ended) => {
            app.script.timeline.playing = None;
            return;
        }
        None => {}
    }
    let tl = &app.script.timeline;
    let speed = app.ui.script.timeline_speed;
    let lead = app.timeline.clock.lead() * 1000.0;
    let Some((k, ended)) = tl.play_frame(crate::now_ms() + lead, speed) else { return };
    if k != tl.current && show_frame(app, k).is_err() {
        return;
    }
    if ended {
        app.script.timeline.playing = None;
    } else {
        // The next frame's time (frames skipped past 120 a second, held longer when slow).
        let rate = (app.script.timeline.fps * if speed > 0.0 { speed } else { 1.0 }).clamp(0.1, 120.0);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(1.0 / rate));
    }
}

// ---------------------------------------------------------------- the strip

/// The strip's height (none: no animation).
pub fn height(app: &SplinxApp) -> f32 {
    let tl = &app.script.timeline;
    if tl.doc.is_none() || tl.is_empty() {
        return 0.0;
    }
    if tl.segments.is_empty() { HEIGHT } else { HEIGHT + SEGMENTS_H }
}

/// The "quick preview" badge with its left edge at `left`, centred on its y.
fn quick_badge(ui: &mut Ui, left: egui::Pos2, q: &Quick, frames: usize, t: &Tokens) {
    let font = egui::FontId::proportional(10.5);
    let galley = ui.painter().layout_no_wrap(tl!("quick preview").to_string(), font, t.accent);
    let r = Rect::from_min_size(egui::pos2(left.x, left.y - 8.0), vec2(galley.size().x + 12.0, 16.0));
    ui.painter().rect_filled(r, CornerRadius::same(8), t.accent.gamma_multiply(0.16));
    ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, t.accent.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    ui.painter().galley(egui::pos2(r.left() + 6.0, r.center().y - galley.size().y / 2.0), galley, t.accent);
    ui.interact(r, ui.id().with("script-timeline-quick"), Sense::hover()).on_hover_text(quick_tip(q, frames));
}

/// The Timeline strip in `rect`.
pub fn show(app: &mut SplinxApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    if rect.height() < 4.0 {
        return;
    }
    ui.painter().rect_filled(rect, 0.0, t.panel);
    ui.painter().line_segment([rect.left_top() + vec2(0.0, 0.5), rect.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
    let ready = app.script.timeline.ready();
    let tl = app.script.timeline.clone();
    // Top row: the title, the frame counter and time.
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), 24.0));
    let title = ui.painter().text(
        egui::pos2(top.left() + 12.0, top.center().y),
        egui::Align2::LEFT_CENTER,
        tl!("Script playback"),
        theme::semibold(12.0),
        t.text_strong,
    );
    let name = ui.painter().text(
        egui::pos2(title.right() + 6.0, top.center().y),
        egui::Align2::LEFT_CENTER,
        &tl.name,
        egui::FontId::proportional(11.5),
        t.text_dim,
    );
    if let Some(q) = &tl.quick {
        quick_badge(ui, egui::pos2(name.right() + 8.0, top.center().y), q, tl.len(), &t);
    }
    let counter =
        if tl.recording { format!("{} {} / {}", tl!("Recording"), tl.recorded(), tl.len()) } else { format!("{} / {}", tl.current + 1, tl.len()) };
    // A re-recording under way: its progress next to the name, the strip otherwise as it was.
    if let Some(next) = &tl.next {
        ui.painter().text(
            egui::pos2(top.center().x, top.center().y),
            egui::Align2::CENTER_CENTER,
            format!("{} {} / {}", tl!("Recording"), next.recorded(), next.len()),
            theme::mono(11.0),
            t.text_dim,
        );
    }
    let time = format!("{:.2} s", tl.t(tl.current) * tl.duration);
    let tg = ui.painter().text(egui::pos2(top.right() - 12.0, top.center().y), egui::Align2::RIGHT_CENTER, time, theme::mono(11.5), t.text_dim);
    ui.painter().text(egui::pos2(tg.left() - 12.0, top.center().y), egui::Align2::RIGHT_CENTER, counter, theme::mono(11.5), t.text_strong);
    // Bottom row: play / pause, loop, the scrubber.
    let band = if tl.segments.is_empty() { 0.0 } else { SEGMENTS_H };
    let row = Rect::from_min_max(egui::pos2(rect.left(), top.bottom()), egui::pos2(rect.right(), rect.bottom() - 4.0 - band));
    let play = Rect::from_center_size(egui::pos2(row.left() + 22.0, row.center().y), vec2(24.0, 22.0));
    let pr = ui.interact(play, ui.id().with("script-timeline-play"), if ready { Sense::click() } else { Sense::hover() });
    button_bg(ui, play, pr.hovered() && ready, &t);
    let fg = if ready { t.text_strong } else { t.text_disabled };
    if tl.playing.is_some() {
        for dx in [-3.0, 3.0] {
            ui.painter().rect_filled(Rect::from_center_size(play.center() + vec2(dx, 0.0), vec2(3.0, 10.0)), 1.0, fg);
        }
    } else {
        let c = play.center();
        ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -5.5), c + vec2(5.5, 0.0), c + vec2(-3.5, 5.5)], fg, Stroke::NONE));
    }
    let play_tip = if tl.playing.is_some() { tl!("Pause") } else { tl!("Play") };
    let play_clicked = pr.on_hover_text(play_tip).clicked();
    if play_clicked {
        bring_forward(app);
    }
    if play_clicked && let Err(e) = app.run("script.timeline.play", json!({})) {
        app.status(e);
    }
    let lp = Rect::from_center_size(egui::pos2(play.right() + 18.0, row.center().y), vec2(24.0, 22.0));
    let lr = ui.interact(lp, ui.id().with("script-timeline-loop"), Sense::click());
    button_bg(ui, lp, lr.hovered(), &t);
    if tl.looping {
        ui.painter().rect_stroke(lp, CornerRadius::same(5), Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    crate::icons::paint(ui, "rotate-cw", Rect::from_center_size(lp.center(), vec2(13.0, 13.0)), if tl.looping { t.accent } else { t.text_dim });
    if lr.on_hover_text(tl!("Loop")).clicked()
        && let Err(e) = app.run("script.timeline.loop", json!({}))
    {
        app.status(e);
    }
    // The playback speed: a compact menu.
    let sp = Rect::from_min_size(egui::pos2(lp.right() + 6.0, row.center().y - 11.0), vec2(44.0, 22.0));
    let sr = ui.interact(sp, ui.id().with("script-timeline-speed"), Sense::click());
    button_bg(ui, sp, sr.hovered(), &t);
    let speed = app.ui.script.timeline_speed;
    let off = (speed - 1.0).abs() > 1e-9;
    ui.painter().text(sp.center(), egui::Align2::CENTER_CENTER, speed_label(speed), theme::mono(11.0), if off { t.accent } else { t.text_dim });
    let sr = sr.on_hover_text(tl!("Playback speed"));
    let mut pick = None;
    egui::Popup::menu(&sr).show(|ui| {
        for s in SPEEDS {
            if ui.selectable_label((s - speed).abs() < 1e-9, speed_label(s)).clicked() {
                pick = Some(s);
            }
        }
    });
    if let Some(s) = pick
        && let Err(e) = app.run("script.timeline.speed", json!({"speed": s}))
    {
        app.status(e);
    }
    // Export…: the animation as a file (a progress readout while one runs; a click there cancels it).
    let exporting = app.script.export.job.as_ref().map(|j| (j.frames, j.total));
    let ex_w = if exporting.is_some() { 96.0 } else { 70.0 };
    let ex = Rect::from_min_size(egui::pos2(row.right() - 12.0 - ex_w, row.center().y - 11.0), vec2(ex_w, 22.0));
    let can_export = ready && app.services.run_script.is_some();
    let er = ui.interact(ex, ui.id().with("script-timeline-export"), if can_export || exporting.is_some() { Sense::click() } else { Sense::hover() });
    button_bg(ui, ex, er.hovered() && (can_export || exporting.is_some()), &t);
    let (label, tip) = match exporting {
        Some((k, n)) if n > 0 => (format!("{} {}%", tl!("Export"), k * 100 / n), tl!("Exporting: click to cancel")),
        Some(_) => (tl!("Exporting…").to_string(), tl!("Exporting: click to cancel")),
        None => (tl!("Export…").to_string(), tl!("Export the animation: MP4 1080p or 4K, GIF, WebP, PNG frames")),
    };
    let color = if exporting.is_some() {
        t.accent
    } else if can_export {
        t.text_strong
    } else {
        t.text_disabled
    };
    ui.painter().text(ex.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.5), color);
    if er.on_hover_text(tip).clicked() {
        let id = if exporting.is_some() { "script.export.cancel" } else { "script.export.dialog" };
        if let Err(e) = app.run(id, json!({})) {
            app.status(e);
        }
    }
    let area = Rect::from_min_max(egui::pos2(sp.right() + 10.0, row.top()), egui::pos2(ex.left() - 10.0, row.bottom()));
    if area.width() < 30.0 || tl.is_empty() {
        return;
    }
    let mut k = tl.current;
    let mut changed = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.add_enabled_ui(ready, |ui| {
            ui.spacing_mut().slider_width = area.width().max(30.0);
            let s = egui::Slider::new(&mut k, 0..=tl.len() - 1).show_value(false).clamping(egui::SliderClamping::Always);
            changed = ui.add(s).on_hover_text(tl!("Drag to scrub through the frames")).changed();
        });
    });
    if changed {
        bring_forward(app);
    }
    if changed && let Err(e) = app.run("script.timeline.seek", json!({"frame": k + 1})) {
        app.status(e);
    }
    slide_ticks(app, ui, area, &tl, ready, &t);
    if band > 0.0 {
        let spans = Rect::from_min_max(egui::pos2(area.left(), row.bottom()), egui::pos2(area.right(), rect.bottom() - 4.0));
        segments(app, ui, spans, &tl, ready, &t);
    }
}

/// A tick over the scrubber where each slide ends (the frame it holds); clicking one shows it.
fn slide_ticks(app: &mut SplinxApp, ui: &mut Ui, area: Rect, tl: &Timeline, ready: bool, t: &Tokens) {
    let n = tl.len();
    if tl.slides.is_empty() || n < 2 {
        return;
    }
    let inset = ui.spacing().interact_size.y / 2.5;
    let (x0, x1) = (area.left() + inset, area.right() - inset);
    let current = crate::present::slide(app).or_else(|| tl.slide_at(tl.current));
    let mut jump = None;
    for (i, (s, f)) in tl.slides.iter().zip(tl.deck()).enumerate() {
        let x = x0 + (x1 - x0) * f.hold as f32 / (n - 1) as f32;
        let r = Rect::from_center_size(egui::pos2(x, area.top() + 4.0), vec2(7.0, 8.0));
        let resp = ui.interact(r, ui.id().with(("script-timeline-slide", i)), if ready { Sense::click() } else { Sense::hover() });
        let color = if current == Some(i) || resp.hovered() { t.accent } else { t.text_dim };
        let tip = egui::pos2(x, area.top() + 7.0);
        ui.painter().add(egui::Shape::convex_polygon(vec![tip + vec2(-3.0, -5.0), tip + vec2(3.0, -5.0), tip], color, Stroke::NONE));
        let label = if s.label.is_empty() { format!("{} {}", tl!("Slide"), i + 1) } else { format!("{} {}: {}", tl!("Slide"), i + 1, s.label) };
        let tip_text = format!("{label}{}", if s.looping { format!(" ({})", tl!("loops")) } else { String::new() });
        if resp.on_hover_text(tip_text).clicked() {
            jump = Some(i);
        }
    }
    if jump.is_some() {
        bring_forward(app);
    }
    if let Some(i) = jump
        && let Err(e) = app.run("script.timeline.seek", json!({"slide": i + 1}))
    {
        app.status(e);
    }
}

/// The segment spans under the scrubber, lined up with it; clicking one shows where it starts.
fn segments(app: &mut SplinxApp, ui: &mut Ui, band: Rect, tl: &Timeline, ready: bool, t: &Tokens) {
    let n = tl.len();
    if n == 0 || band.height() < 6.0 || tl.duration.is_nan() || tl.duration <= 0.0 {
        return;
    }
    // The slider's handle travels between its ends inset by the handle's radius.
    let inset = ui.spacing().interact_size.y / 2.5;
    let (x0, x1) = (band.left() + inset, band.right() - inset);
    let span_x = |sec: f64| {
        let k = tl.frame_at((sec / tl.duration).clamp(0.0, 1.0));
        let f = if n > 1 { k as f32 / (n - 1) as f32 } else { 0.0 };
        x0 + (x1 - x0) * f
    };
    let current = tl.segment_at(tl.current);
    let mut jump = None;
    for (i, s) in tl.segments.iter().enumerate() {
        let (a, b) = (span_x(s.start), span_x(s.end));
        let r = Rect::from_min_max(egui::pos2(a, band.top() + 2.0), egui::pos2(b.max(a + 2.0), band.bottom()));
        let resp = ui.interact(r, ui.id().with(("script-timeline-segment", i)), if ready { Sense::click() } else { Sense::hover() });
        let fill = if resp.hovered() && ready {
            t.hover
        } else if i % 2 == 0 {
            t.panel_darker
        } else {
            t.panel
        };
        ui.painter().rect_filled(r.shrink2(vec2(0.5, 0.0)), CornerRadius::same(3), fill);
        let stroke = if current == Some(i) { Stroke::new(1.0, t.accent) } else { Stroke::new(1.0, t.button_border) };
        ui.painter().rect_stroke(r.shrink2(vec2(0.5, 0.0)), CornerRadius::same(3), stroke, egui::StrokeKind::Inside);
        if r.width() > 14.0 {
            let color = if current == Some(i) { t.text_strong } else { t.text_dim };
            let galley = crate::widgets::elided(ui.painter(), &s.label, egui::FontId::proportional(10.5), color, r.width() - 8.0);
            let pos = egui::pos2(r.left() + 4.0, r.center().y - galley.size().y / 2.0);
            ui.painter().galley(pos, galley, color);
        }
        let tip = format!("{} · {:.2}–{:.2} s", s.label, s.start, s.end);
        if resp.on_hover_text(tip).clicked() {
            jump = Some(i);
        }
    }
    if jump.is_some() {
        bring_forward(app);
    }
    if let Some(i) = jump
        && let Err(e) = app.run("script.timeline.seek", json!({"segment": i + 1}))
    {
        app.status(e);
    }
}

fn button_bg(ui: &Ui, rect: Rect, hovered: bool, t: &Tokens) {
    ui.painter().rect_filled(rect, CornerRadius::same(5), if hovered { t.hover } else { t.button });
    ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tl(n: usize, looping: bool) -> Timeline {
        Timeline { doc: Some(1), fps: 10.0, duration: n as f64 / 10.0, cyclic: looping, looping, frames: vec![Some(vec![]); n], ..Default::default() }
    }

    /// The strip's texts, drawn headless.
    fn strip_texts(app: &mut SplinxApp) -> Vec<String> {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 120.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            show(app, ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, HEIGHT)));
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_quick_preview_shows_a_badge_until_a_full_recording() {
        let mut app = app();
        let quick = json!({"stride": 3, "scale": 0.5, "full_frames": 9});
        app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "quick": quick})).unwrap();
        for k in 1..=3 {
            app.run("script.timeline.frame", json!({"frame": k, "clear": k < 3})).unwrap();
        }
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(app.script.timeline.quick, Some(Quick { stride: 3, scale: 0.5, full_frames: Some(9) }));
        assert!(strip_texts(&mut app).iter().any(|t| t == "quick preview"));
        let st = status(&app);
        assert_eq!(st["quick"]["stride"], 3);
        assert_eq!(
            quick_tip(&app.script.timeline.quick.unwrap(), 3),
            "Quick preview: 3 of 9 frames (every 3), rasters at 50%. Run once without quick for the full animation."
        );
        // Odd settings take the defaults; the full run that follows has no badge.
        assert_eq!(parse_quick(Some(&json!({"stride": 0, "scale": 7}))), Some(Quick { stride: 3, scale: 0.5, full_frames: None }));
        assert_eq!(parse_quick(Some(&json!(true))), None);
        app.run("script.timeline.begin", json!({"name": "w", "frames": 9, "fps": 10})).unwrap();
        for k in 1..=9 {
            app.run("script.timeline.frame", json!({"frame": k, "clear": k < 9})).unwrap();
        }
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(app.script.timeline.quick, None);
        assert!(!strip_texts(&mut app).iter().any(|t| t == "quick preview"));
        assert!(status(&app)["quick"].is_null());
    }

    #[test]
    fn frame_times_match_the_python_anim() {
        let a = tl(4, true);
        assert_eq!((a.t(0), a.t(3)), (0.0, 0.75), "a loop never reaches t = 1");
        let b = tl(5, false);
        assert_eq!((b.t(0), b.t(4)), (0.0, 1.0));
        for k in 0..4 {
            assert_eq!(a.frame_at(a.t(k)), k);
        }
        assert_eq!(b.frame_at(2.0), 4, "clamped");
        assert_eq!(b.frame_at(f64::NAN), 0);
    }

    #[test]
    fn segments_are_parsed_clamped_and_found() {
        let v = json!([
            {"label": "wait", "start": 1.0, "end": 1.5},
            {"label": "morph", "start": 0.0, "end": 1.0},
            {"label": "empty", "start": 1.2, "end": 1.2},
            {"label": "past the end", "start": 1.5, "end": 9.0},
        ]);
        let segs = parse_segments(Some(&v), 2.0).unwrap();
        assert_eq!(segs.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["morph", "wait", "past the end"]);
        assert_eq!(segs[2].end, 2.0, "clamped to the animation");
        assert!(parse_segments(Some(&json!("no")), 2.0).is_err());
        assert!(parse_segments(Some(&json!([{"label": "x"}])), 2.0).is_err());
        assert!(parse_segments(None, 2.0).unwrap().is_empty());
        let mut a = tl(21, false); // t = k / 20
        a.duration = 2.0;
        a.segments = segs;
        assert_eq!(a.segment_frame(0), Some(0));
        assert_eq!(a.segment_frame(1), Some(10));
        assert_eq!(a.segment_frame(2), Some(15));
        assert_eq!(a.segment_frame(3), None);
        assert_eq!(a.segment_at(0), Some(0));
        assert_eq!(a.segment_at(9), Some(0));
        assert_eq!(a.segment_at(10), Some(1));
        assert_eq!(a.segment_at(20), Some(2), "the last frame belongs to the last segment");
    }

    fn app() -> SplinxApp {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 100, "height": 100})).unwrap();
        app
    }

    fn objects(app: &SplinxApp) -> usize {
        app.session.active().unwrap().doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum()
    }

    /// Records frames drawing `counts[k]` rectangles each, as `sx.Anim.preview` does.
    fn record(app: &mut SplinxApp, counts: &[usize], segments: Value) -> Value {
        let begun =
            app.run("script.timeline.begin", json!({"name": "w", "frames": counts.len(), "fps": 10, "loop": false, "segments": segments})).unwrap();
        for (k, &n) in counts.iter().enumerate() {
            for i in 0..n {
                app.run("shape.rectangle", json!({"x": 2 + 10 * i, "y": 10, "width": 5, "height": 5})).unwrap();
            }
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k + 1 < counts.len()})).unwrap();
        }
        begun
    }

    fn frame_counts(app: &SplinxApp) -> Vec<usize> {
        app.script.timeline.frames.iter().map(|f| f.as_ref().map_or(0, |l| l.iter().map(|l| l.children().map_or(0, |c| c.len())).sum())).collect()
    }

    /// A segment label longer than its span ends in "…" inside the span; a short one shows whole.
    #[test]
    fn long_segment_labels_end_in_an_ellipsis() {
        let mut app = app();
        let long = "Transform the parabola into its vertex form";
        record(&mut app, &[1; 10], json!([{"label": long, "start": 0.0, "end": 0.3}, {"label": "Hold", "start": 0.3, "end": 1.0}]));
        app.run("script.timeline.end", json!({})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 160.0));
        let h = height(&app);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            show(&mut app, ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, h)));
        });
        out.textures_delta.clear();
        let labels: Vec<(String, bool, f32)> = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.elided, t.galley.size().x)),
                _ => None,
            })
            .collect();
        let hold = labels.iter().find(|l| l.0 == "Hold").expect("the short label");
        assert!(!hold.1);
        let cut = labels.iter().find(|l| l.0 == long).expect("the long label");
        // 30% of a 600-point strip, less the margins
        assert!(cut.1 && cut.2 < 0.3 * 600.0, "{cut:?}");
    }

    #[test]
    fn frames_share_what_stays_the_same() {
        // a title and a group of glyph-like paths that stay put, then a dot that moves (and one more object in the
        // middle of frame 3, which shifts the rest by a place)
        let mut app = app();
        app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false})).unwrap();
        for k in 0..3 {
            app.run("shape.rectangle", json!({"x": 5, "y": 5, "width": 40, "height": 8})).unwrap();
            if k == 2 {
                app.run("shape.ellipse", json!({"x": 70, "y": 5, "width": 4, "height": 4})).unwrap();
            }
            let a = app.run("shape.rectangle", json!({"x": 5, "y": 20, "width": 3, "height": 6})).unwrap()["id"].as_u64().unwrap();
            let b = app.run("shape.rectangle", json!({"x": 10, "y": 20, "width": 3, "height": 6})).unwrap()["id"].as_u64().unwrap();
            app.run("select.set", json!({"ids": [a, b]})).unwrap();
            app.run("object.group", json!({})).unwrap();
            app.run("shape.ellipse", json!({"x": 10 + 20 * k, "y": 60, "width": 6, "height": 6})).unwrap();
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k < 2})).unwrap();
        }
        let f: Vec<Vec<Arc<Node>>> = app.script.timeline.frames.iter().map(|f| f.as_ref().unwrap()[0].children().unwrap().clone()).collect();
        assert_eq!(f.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 3, 4]);
        // the title and the group are frame 1's own objects in every frame; the moving dot is drawn anew
        for k in 1..3 {
            let off = usize::from(k == 2);
            assert!(Arc::ptr_eq(&f[k][0], &f[0][0]), "title in frame {}", k + 1);
            assert!(Arc::ptr_eq(&f[k][1 + off], &f[0][1]), "group in frame {}", k + 1);
            assert!(!Arc::ptr_eq(&f[k][2 + off], &f[k - 1][2]), "the dot moved in frame {}", k + 1);
        }
        assert!(!Arc::ptr_eq(&f[2][1], &f[1][1]), "the new object isn't shared");
        // the frames still draw what was drawn: same_drawing compares all but the ids
        let geometry = |n: &Node| serde_json::to_value(&n.kind).unwrap();
        assert_eq!(geometry(&f[2][2]), geometry(&f[0][1]));
    }

    #[test]
    fn recording_leaves_no_undo_steps_behind() {
        let mut app = app();
        record(&mut app, &[2, 3, 1, 2], Value::Null);
        app.run("script.timeline.end", json!({})).unwrap();
        let st = app.session.active().unwrap();
        assert!(st.history.undo.is_empty() && st.history.redo.is_empty(), "{} undo steps", st.history.undo.len());
        // the frames are all there all the same
        assert_eq!(frame_counts(&app), vec![2, 3, 1, 2]);
    }

    #[test]
    fn a_rerun_keeps_the_last_recording_until_the_new_one_is_complete() {
        let mut app = app();
        let segs = json!([{"label": "a", "start": 0.0, "end": 0.1}, {"label": "b", "start": 0.1, "end": 0.2}]);
        let first = record(&mut app, &[1, 2, 3], segs.clone());
        assert!(first.get("rerecording").is_none());
        app.run("script.timeline.end", json!({})).unwrap();
        app.run("script.timeline.seek", json!({"frame": 2})).unwrap();
        assert_eq!(objects(&app), 2);
        let h = height(&app);

        // A parameter changed: the script runs again and records anew.
        run_started(&mut app);
        let r = app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false, "segments": segs})).unwrap();
        assert_eq!(r["rerecording"], true);
        let st = status(&app);
        assert!(!st.is_null() && st["recording"] == true && st["rerecording"]["recorded"] == 0, "{st}");
        assert_eq!(st["segments"].as_array().map(Vec::len), Some(2), "segment spans stay");
        assert_eq!(height(&app), h, "the strip keeps its place");
        assert_eq!(objects(&app), 2, "the document shows the frame shown");
        app.run("script.timeline.seek", json!({"frame": 3})).expect("scrubbing works while recording");
        assert_eq!(objects(&app), 3);
        app.run("script.timeline.seek", json!({"frame": 2})).unwrap();
        app.run("script.timeline.play", json!({"on": false})).expect("so does playback");

        // New frames: 4, 5, 6 rectangles, drawn over what the document shows.
        for (k, n) in [4usize, 5, 6].into_iter().enumerate() {
            for i in 0..n {
                app.run("shape.rectangle", json!({"x": 2 + 10 * i, "y": 50, "width": 5, "height": 5})).unwrap();
            }
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k < 2})).unwrap();
            let shown = if k == 0 { 2 } else { 5 };
            assert_eq!(objects(&app), shown, "the old frame, until the new one of the moment shown arrives (frame {})", k + 1);
            assert!(status(&app)["frames"] == 3 && app.script.timeline.ready(), "the old recording stays usable");
        }
        assert_eq!(frame_counts(&app), [1, 2, 3], "the old recording until the new one is complete");
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(frame_counts(&app), [4, 5, 6], "then it takes over");
        assert_eq!(app.script.timeline.current, 1, "at the same moment");
        assert_eq!(objects(&app), 5);
        assert!(status(&app)["rerecording"].is_null());

        // A run stopped half way: the recording before it stays.
        run_started(&mut app);
        app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false})).unwrap();
        app.run("shape.rectangle", json!({"x": 2, "y": 80, "width": 5, "height": 5})).unwrap();
        app.run("script.timeline.frame", json!({"frame": 1, "clear": true})).unwrap();
        run_ended(&mut app, None);
        assert_eq!(frame_counts(&app), [4, 5, 6]);
        assert_eq!(objects(&app), 5);
        assert_eq!(app.script.timeline.segments.len(), 2);
    }

    #[test]
    fn playback_wraps_when_looping_and_stops_otherwise() {
        let mut a = tl(4, true);
        a.playing = Some((0.0, 2));
        assert_eq!(a.play_frame(0.0, 1.0), Some((2, false)));
        assert_eq!(a.play_frame(150.0, 1.0), Some((3, false)));
        assert_eq!(a.play_frame(250.0, 1.0), Some((0, false)), "wraps");
        a.looping = false;
        assert_eq!(a.play_frame(250.0, 1.0), Some((3, true)), "holds the last frame");
        a.playing = None;
        assert_eq!(a.play_frame(250.0, 1.0), None);
    }

    /// A fake clock: frames at each speed, the loop wrapping, the end holding.
    #[test]
    fn playback_keeps_time_at_every_speed() {
        let mut a = tl(10, true); // 10 fps: a frame every 100 ms at 1×
        a.playing = Some((0.0, 0));
        assert_eq!(a.play_frame(1000.0, 4.0), Some((0, false)), "40 frames: four times round");
        assert_eq!(a.play_frame(250.0, 4.0), Some((0, false)), "10 frames in 250 ms: once round");
        assert_eq!(a.play_frame(260.0, 4.0), Some((0, false)));
        assert_eq!(a.play_frame(275.0, 4.0), Some((1, false)), "frames skipped to keep time");
        assert_eq!(a.play_frame(399.0, 0.25), Some((0, false)), "held four times as long");
        assert_eq!(a.play_frame(400.0, 0.25), Some((1, false)));
        assert_eq!(a.play_frame(3900.0, 0.25), Some((9, false)));
        assert_eq!(a.play_frame(4000.0, 0.25), Some((0, false)), "wraps at a quarter speed too");
        a.looping = false;
        assert_eq!(a.play_frame(1000.0, 2.0), Some((9, true)), "holds the last frame");
    }

    #[test]
    fn changing_speed_goes_on_from_the_same_moment() {
        let mut a = tl(10, true);
        a.playing = Some((0.0, 0));
        // 1× for 350 ms: frame 3 and half of it shown; then 2×.
        a.change_speed(350.0, 1.0, 2.0);
        assert_eq!(a.play_frame(350.0, 2.0), Some((3, false)), "no jump");
        assert_eq!(a.play_frame(374.0, 2.0), Some((3, false)));
        assert_eq!(a.play_frame(376.0, 2.0), Some((4, false)), "the rest of frame 3 at double speed");
        // Past the end while looping: the position wraps.
        a.change_speed(1000.0, 2.0, 0.5);
        assert_eq!(a.play_frame(1000.0, 0.5), Some((6, false)), "3.5 + 6.5 × 2 / 2 = frame 16 → 6");
        a.playing = None;
        a.change_speed(0.0, 1.0, 2.0);
        assert_eq!(a.playing, None, "not playing: nothing to rebase");
    }

    #[test]
    fn the_speed_command_is_checked_and_reported() {
        let mut app = app();
        record(&mut app, &[1, 2, 3, 4], json!(null));
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(app.run("script.timeline.speed", json!({"speed": 4})).unwrap(), json!({"speed": 4.0}));
        assert_eq!(status(&app)["speed"], 4.0);
        for bad in [json!({"speed": 0}), json!({"speed": 9}), json!({"speed": -1}), json!({"speed": "fast"}), json!({})] {
            assert!(app.run("script.timeline.speed", bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(app.ui.script.timeline_speed, 4.0, "a refused speed changes nothing");
        // Playing fast, scrubbing and segment jumps still work; play again goes on at the speed.
        app.run("script.timeline.play", json!({"on": true})).unwrap();
        app.run("script.timeline.speed", json!({"speed": 0.25})).unwrap();
        assert!(app.script.timeline.playing.is_some(), "still playing");
        app.run("script.timeline.seek", json!({"frame": 3})).unwrap();
        assert_eq!(app.script.timeline.current, 2);
        assert_eq!(speed_label(0.25), "0.25\u{00d7}");
        assert_eq!(speed_label(1.0), "1\u{00d7}");
    }

    fn png_base64(w: u32, h: u32) -> String {
        let mut out = vec![];
        image::RgbaImage::from_pixel(w, h, image::Rgba([200, 0, 90, 255]))
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        splinx_format::base64_encode(&out)
    }

    /// The bounds of the image of frame `k` (0-based) of the recording.
    fn image_in(app: &SplinxApp, k: usize) -> Option<splinx_geom::Rect> {
        fn find(nodes: &[Arc<Node>]) -> Option<splinx_geom::Rect> {
            nodes.iter().find_map(|n| match &n.kind {
                splinx_doc::NodeKind::Image(_) => n.geometric_bounds(),
                _ => n.children().and_then(|c| find(c)),
            })
        }
        find(app.script.timeline.frames.get(k)?.as_ref()?)
    }

    #[test]
    fn playback_during_a_rerecording_keeps_what_the_run_is_drawing() {
        // A script placing an image re-records while the timeline plays: frames are shown between
        // its requests, which used to drop what the frame had drawn so far and its selection
        // ("object.setBounds: nothing selected").
        let mut app = app();
        record(&mut app, &[1, 2, 3], json!(null));
        app.run("script.timeline.end", json!({})).unwrap();
        app.run("script.timeline.play", json!({"on": true})).unwrap();
        run_started(&mut app);
        app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false})).unwrap();
        let png = png_base64(4, 4);
        for k in 0..3 {
            app.run("shape.rectangle", json!({"x": 2, "y": 50, "width": 5, "height": 5})).unwrap();
            show_frame(&mut app, (k + 1) % 3).unwrap();
            // As sx.image places it: one request, no selection needed.
            let r =
                app.run("file.place", json!({"name": "a.png", "dataBase64": png, "rect": [10.0 + k as f64, 20, 30, 10], "stretch": true})).unwrap();
            show_frame(&mut app, (k + 2) % 3).unwrap();
            // As scripts placing an image did before: select it, then size the selection.
            let id = r["ids"][0].clone();
            app.run("select.set", json!({"ids": [id]})).unwrap();
            show_frame(&mut app, k).unwrap();
            app.run("object.setBounds", json!({"x": 10.0 + k as f64, "y": 20, "width": 30, "height": 10, "proportional": false, "reference": 0}))
                .expect("the run's selection survives a frame shown");
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k < 2})).unwrap();
        }
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(frame_counts(&app), [2, 2, 2], "each new frame holds its rectangle and its image, nothing of the old frames");
        for k in 0..3 {
            let b = image_in(&app, k).expect("the image is recorded");
            assert!((b.x0 - (10.0 + k as f64)).abs() < 1e-6 && (b.width() - 30.0).abs() < 1e-6 && (b.height() - 10.0).abs() < 1e-6, "{b:?}");
        }
        // Scrubbing shows each frame with its image.
        for k in 1..=3 {
            app.run("script.timeline.seek", json!({"frame": k})).unwrap();
            assert_eq!(objects(&app), 2);
        }
    }

    #[test]
    fn a_rerecording_during_fast_playback_takes_over_playing() {
        let mut app = app();
        record(&mut app, &[1, 2, 3], json!(null));
        app.run("script.timeline.end", json!({})).unwrap();
        app.run("script.timeline.speed", json!({"speed": 4})).unwrap();
        app.run("script.timeline.play", json!({"on": true})).unwrap();
        run_started(&mut app);
        app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false})).unwrap();
        for (k, n) in [4usize, 5, 6].iter().enumerate() {
            for i in 0..*n {
                app.run("shape.rectangle", json!({"x": i, "y": 0, "width": 5, "height": 5})).unwrap();
            }
            app.run("script.timeline.frame", json!({"frame": k + 1, "clear": k < 2})).unwrap();
        }
        run_ended(&mut app, Some(0));
        assert_eq!(frame_counts(&app), [4, 5, 6]);
        assert!(app.script.timeline.playing.is_some(), "still playing, at the same speed");
        assert_eq!(status(&app)["speed"], 4.0);
    }

    /// One control request, as a script sends it.
    fn send(app: &mut SplinxApp, method: &str, params: Value) -> Value {
        let (req, _rx) = crate::control::ControlRequest::new(method, params);
        let crate::control::Outcome::Done(r) = crate::control::handle(app, &egui::Context::default(), &req) else { panic!("not done") };
        r
    }

    fn exec(app: &mut SplinxApp, command: &str, params: Value, doc: Option<u64>) -> Value {
        send(app, "engine.execute", json!({"command": command, "params": params, "doc": doc}))
    }

    fn objects_in(app: &SplinxApp, uid: u64) -> usize {
        let d = app.session.documents().iter().find(|d| d.uid == uid).unwrap();
        d.doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum()
    }

    fn activate(app: &mut SplinxApp, uid: u64) {
        let i = app.session.documents().iter().position(|d| d.uid == uid).unwrap();
        app.run("document.activate", json!({"index": i})).unwrap();
    }

    #[test]
    fn a_recording_stays_in_its_document_when_the_active_one_changes() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let anim = app.run("file.new", json!({"name": "w", "width": 100, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        let other = app.run("file.new", json!({"name": "other", "width": 100, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        activate(&mut app, anim);
        let n = 6;
        let r = exec(&mut app, "script.timeline.begin", json!({"name": "w", "frames": n, "fps": 10, "loop": false}), Some(anim));
        assert_eq!(r["ok"], true, "{r}");
        for k in 1..=n {
            // The user clicks the other tab (and back, and away again) while the frames are drawn.
            activate(&mut app, if k % 2 == 0 { other } else { anim });
            for i in 0..k {
                let r = exec(&mut app, "shape.rectangle", json!({"x": 2 + 10 * i, "y": 10, "width": 5, "height": 5}), Some(anim));
                assert_eq!(r["ok"], true, "{r}");
            }
            // The last frame comes untargeted (an older client): it still keeps the animation's document.
            let doc = (k < n).then_some(anim);
            let r = exec(&mut app, "script.timeline.frame", json!({"frame": k, "clear": k < n}), doc);
            assert_eq!(r["ok"], true, "frame {k}: {r}");
        }
        assert_eq!(app.session.active().unwrap().uid, other, "the tab the user chose stays active");
        assert_eq!(objects_in(&app, other), 0, "nothing was drawn into the other document");
        assert_eq!(exec(&mut app, "script.timeline.end", json!({}), Some(anim))["ok"], true);
        assert_eq!(frame_counts(&app), (1..=n).collect::<Vec<_>>(), "every frame, from the animation's document");
        assert_eq!(app.script.timeline.doc, Some(anim));
        assert!(app.script.timeline.ready());
        // Scrubbing shows the animation's frames in its document, never in the active one.
        app.run("script.timeline.seek", json!({"frame": 3})).unwrap();
        assert_eq!((objects_in(&app, anim), objects_in(&app, other)), (3, 0));
        // The strip brings the animation's document to the front.
        bring_forward(&mut app);
        assert_eq!(app.session.active().unwrap().uid, anim);
    }

    #[test]
    fn closing_the_document_mid_recording_stops_cleanly() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let anim = app.run("file.new", json!({"name": "w", "width": 100, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        app.run("file.new", json!({"name": "other", "width": 100, "height": 100})).unwrap();
        exec(&mut app, "script.timeline.begin", json!({"name": "w", "frames": 5, "fps": 10}), Some(anim));
        exec(&mut app, "shape.rectangle", json!({"x": 2, "y": 10, "width": 5, "height": 5}), Some(anim));
        assert_eq!(exec(&mut app, "script.timeline.frame", json!({"frame": 1, "clear": true}), Some(anim))["ok"], true);
        // The user closes the animation's tab.
        exec(&mut app, "document.markSaved", json!({}), Some(anim));
        let i = app.session.documents().iter().position(|d| d.uid == anim).unwrap();
        app.run("file.close", json!({"index": i})).unwrap();
        assert!(app.session.documents().iter().all(|d| d.uid != anim), "closed");
        // The next frame (untargeted: a targeted one fails before it, naming no open document).
        let r = exec(&mut app, "script.timeline.frame", json!({"frame": 2, "clear": true}), None);
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("document was closed"), "{r}");
        assert!(status(&app).is_null(), "no timeline left");
        assert_eq!(height(&app), 0.0);
        let r = exec(&mut app, "script.timeline.frame", json!({"frame": 3}), None);
        assert!(r["error"].as_str().unwrap().contains("document was closed"), "it keeps saying why: {r}");
        assert_eq!(exec(&mut app, "script.timeline.end", json!({}), None)["ok"], true);
        run_ended(&mut app, Some(1));
        assert!(app.script.timeline.doc.is_none());

        // Closed between two frames, the panel notices by itself.
        let anim = app.run("file.new", json!({"name": "w2", "width": 100, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        exec(&mut app, "script.timeline.begin", json!({"name": "w2", "frames": 5, "fps": 10}), Some(anim));
        exec(&mut app, "document.markSaved", json!({}), Some(anim));
        let i = app.session.documents().iter().position(|d| d.uid == anim).unwrap();
        app.run("file.close", json!({"index": i})).unwrap();
        poll(&mut app, &egui::Context::default());
        assert!(!app.script.timeline.recording && app.script.timeline.doc.is_none());

        // A finished recording whose document is closed goes too.
        let anim = app.run("file.new", json!({"name": "w3", "width": 100, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        exec(&mut app, "script.timeline.begin", json!({"name": "w3", "frames": 1, "fps": 10}), Some(anim));
        exec(&mut app, "script.timeline.frame", json!({"frame": 1}), Some(anim));
        exec(&mut app, "script.timeline.end", json!({}), Some(anim));
        assert!(app.script.timeline.ready());
        exec(&mut app, "document.markSaved", json!({}), Some(anim));
        let i = app.session.documents().iter().position(|d| d.uid == anim).unwrap();
        app.run("file.close", json!({"index": i})).unwrap();
        poll(&mut app, &egui::Context::default());
        assert!(status(&app).is_null());
    }

    #[test]
    fn clearing_at_the_start_of_each_frame_never_leaves_the_page_empty() {
        let mut app = app();
        let r = app.run("script.timeline.begin", json!({"name": "w", "frames": 3, "fps": 10, "loop": false})).unwrap();
        assert_eq!(r["clears"], true);
        // clearing an empty page is fine
        app.run("script.timeline.clear", json!({})).unwrap();
        for k in 1..=3u32 {
            // one batch per frame: clear what the last frame left, draw, keep
            app.run("script.timeline.clear", json!({})).unwrap();
            app.run("shape.rectangle", json!({"x": 10 * k, "y": 10, "width": 5, "height": 5})).unwrap();
            app.run("script.timeline.frame", json!({"frame": k})).unwrap();
            // between batches the page shows the frame just drawn, not an empty page
            assert_eq!(objects(&app), 1);
        }
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(frame_counts(&app), [1, 1, 1]);
        // nothing is recording: a no-op
        app.run("script.timeline.clear", json!({})).unwrap();
        assert!(objects(&app) >= 1);
    }
}
