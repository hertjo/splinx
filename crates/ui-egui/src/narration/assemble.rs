//! What the timeline holds, in output time: the narration panel's lines placed by [`splinx_doc::narration::layout`],
//! the script's own voiceovers, sounds and music moved past the holds, the caption cues of every spoken line, and the
//! animation's segments and scenes stretched by the holds. Built once a frame; the tracks, the panel and the mixer
//! all read the same [`Assembly`].

use std::sync::Arc;

use splinx_audio::mix::Track;
use splinx_doc::narration::{self, Cue, Narration, PinKind, Span, TimeMap};

use crate::SplinxApp;
use crate::script_timeline::Timeline;

/// Where a clip comes from: a line of the Narration panel (its id) or a sound of the script (its index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Line(u64),
    Script(usize),
}

/// A line's sound.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Made for the line as it reads now.
    Made,
    /// Being made (or waiting to be).
    Making,
    /// Not made for the line as it reads now.
    Stale,
    /// Making it failed.
    Failed(String),
}

/// A clip on a track (output seconds).
#[derive(Clone, Debug)]
pub struct Clip {
    pub source: Source,
    pub track: Track,
    /// What the clip shows: a line's text, a sound's file name.
    pub label: String,
    /// What it says (voiceovers and lines).
    pub text: Option<String>,
    /// Its sound file (none until a line's is made).
    pub path: Option<String>,
    pub start: f64,
    pub end: f64,
    /// Seconds into the file it starts at.
    pub offset: f64,
    pub volume: f32,
    pub tempo: f64,
    /// Lines: the state of its sound.
    pub status: Status,
    /// Its length is that of its sound (not an estimate from its words).
    pub measured: bool,
    /// Pinned: the span (segment or scene) and its index.
    pub pin: Option<(PinKind, usize)>,
    /// How far it runs past its span's end.
    pub overflow: f64,
    /// Pinned to a span the animation doesn't have.
    pub lost: bool,
}

/// A segment or scene in output time, with the hold after it.
#[derive(Clone, Debug, PartialEq)]
pub struct SpanOut {
    pub label: String,
    pub start: f64,
    pub end: f64,
    /// Seconds of the end that are a hold (its last frame held).
    pub held: f64,
}

/// Everything on the timeline.
#[derive(Clone, Debug, Default)]
pub struct Assembly {
    /// The document the narration belongs to.
    pub doc: Option<u64>,
    pub narration: Narration,
    pub map: TimeMap,
    pub clips: Vec<Clip>,
    pub cues: Vec<(Cue, Source)>,
    /// The animation's segments and scenes (animation seconds) and the same in output time.
    pub segments: Vec<Span>,
    pub scenes: Vec<Span>,
    pub segments_out: Vec<SpanOut>,
    pub scenes_out: Vec<SpanOut>,
    /// The animation's length and the output's (holds included), seconds.
    pub anim_length: f64,
    pub length: f64,
    pub fps: f64,
}

impl Assembly {
    pub fn clip(&self, s: Source) -> Option<&Clip> {
        self.clips.iter().find(|c| c.source == s)
    }

    /// Clips on a track, in start order.
    pub fn on(&self, track: Track) -> impl Iterator<Item = &Clip> {
        self.clips.iter().filter(move |c| c.track == track)
    }

    /// The output time of frame `k` (0-based) of `tl`.
    pub fn frame_time(&self, tl: &Timeline, k: usize) -> f64 {
        self.map.out_start(tl.t(k) * tl.duration)
    }

    /// The frame of `tl` shown at output time `out`.
    pub fn frame_at(&self, tl: &Timeline, out: f64) -> usize {
        if tl.duration <= 0.0 {
            return 0;
        }
        tl.frame_at(self.map.anim(out) / tl.duration)
    }

    /// The frame of `tl` heard at output time `out` while playing: the frame whose interval holds that moment
    /// (frame $k$ shows from its time until the next frame's).
    pub fn frame_playing(&self, tl: &Timeline, out: f64) -> usize {
        let n = tl.len();
        if n == 0 || tl.duration <= 0.0 || !out.is_finite() {
            return 0;
        }
        let u = (self.map.anim(out) / tl.duration).clamp(0.0, 1.0);
        let k = if tl.cyclic { u * n as f64 } else { u * (n - 1) as f64 };
        ((k + 1e-6).floor().max(0.0) as usize).min(n - 1)
    }

    /// Lines of the panel and of the script that speak, in time order (the Narration panel's list).
    pub fn spoken(&self) -> Vec<&Clip> {
        let mut v: Vec<&Clip> = self.clips.iter().filter(|c| c.track == Track::Narration).collect();
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        v
    }
}

/// The document the narration is kept in: the script timeline's, else the active one.
pub fn doc_uid(app: &SplinxApp) -> Option<u64> {
    app.script.timeline.doc.filter(|uid| app.session.documents().iter().any(|d| d.uid == *uid)).or_else(|| app.session.active().map(|d| d.uid))
}

/// The timeline's segments and scenes as spans.
pub fn spans(tl: &Timeline) -> (Vec<Span>, Vec<Span>) {
    let segs = tl.segments.iter().map(|s| Span { label: s.label.clone(), start: s.start, end: s.end }).collect();
    let scenes = tl.slides.iter().map(|s| Span { label: s.label.clone(), start: s.start, end: s.end }).collect();
    (segs, scenes)
}

/// The file name of a path, without its folder or extension.
fn stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

/// A line's sound: its state, its file, its length (seconds, before its tempo).
pub type LineState = (Status, Option<String>, Option<f64>);

/// Build the timeline's assembly. `length` gives a made line's length (seconds of its sound, before its tempo) and
/// `status` its sound's state; `path` its sound file.
pub fn assemble(app: &SplinxApp, status: &dyn Fn(&Narration, &narration::Line) -> LineState) -> Assembly {
    let uid = doc_uid(app);
    let narration: Narration =
        uid.and_then(|u| app.session.documents().iter().find(|d| d.uid == u)).and_then(|d| d.doc.narration.as_deref().cloned()).unwrap_or_default();
    let tl = &app.script.timeline;
    let has_tl = tl.doc.is_some() && tl.doc == uid && !tl.is_empty();
    let (segments, scenes) = if has_tl { spans(tl) } else { (Vec::new(), Vec::new()) };
    let states: Vec<LineState> = narration.lines.iter().map(|l| status(&narration, l)).collect();
    let length = |l: &narration::Line| narration.index(l.id).and_then(|i| states.get(i)).and_then(|s| s.2);
    let (map, placed) = narration::layout(&narration, &segments, &scenes, &length);
    let mut clips = Vec::new();
    // the script's sounds, past the holds
    if has_tl {
        for (i, s) in tl.sounds.iter().enumerate() {
            let start = map.out_start(s.start);
            let label = match (&s.text, s.track) {
                (Some(t), _) => t.clone(),
                (None, _) => stem(&s.path),
            };
            clips.push(Clip {
                source: Source::Script(i),
                track: s.track,
                label,
                text: s.text.clone(),
                path: Some(s.path.clone()),
                start,
                end: start + (s.end - s.start),
                offset: s.offset,
                volume: s.volume as f32,
                tempo: 1.0,
                status: Status::Made,
                measured: true,
                pin: None,
                overflow: 0.0,
                lost: false,
            });
        }
    }
    // the panel's lines
    for (l, p) in narration.lines.iter().zip(&placed) {
        let (st, path, _) = narration.index(l.id).and_then(|i| states.get(i)).cloned().unwrap_or((Status::Stale, None, None));
        clips.push(Clip {
            source: Source::Line(l.id),
            track: Track::Narration,
            label: l.text.clone(),
            text: Some(l.text.clone()),
            path,
            start: p.start,
            end: p.end,
            offset: 0.0,
            volume: 1.0,
            tempo: l.tempo,
            status: st,
            measured: p.measured,
            pin: l.pin.as_ref().and_then(|pin| p.span.map(|(i, _, _)| (pin.kind, i))),
            overflow: p.overflow,
            lost: p.lost,
        });
    }
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut cues = Vec::new();
    for c in clips.iter().filter(|c| c.track == Track::Narration) {
        if let Some(t) = &c.text {
            cues.extend(narration::cues(t, c.start, c.end).into_iter().map(|q| (q, c.source)));
        }
    }
    let out_span = |s: &Span| {
        let (a, b) = (map.out_start(s.start), map.out_start(s.end));
        SpanOut { label: s.label.clone(), start: a, end: b.max(a), held: (b - map.out_end(s.end)).max(0.0) }
    };
    let segments_out = segments.iter().map(out_span).collect();
    let scenes_out = scenes.iter().map(out_span).collect();
    let anim_length = if has_tl { tl.duration } else { 0.0 };
    let clip_end = clips.iter().map(|c| c.end).fold(0.0, f64::max);
    let length = if has_tl { anim_length + map.total() } else { clip_end };
    Assembly {
        doc: uid,
        narration,
        map,
        clips,
        cues,
        segments,
        scenes,
        segments_out,
        scenes_out,
        anim_length,
        length,
        fps: if has_tl { tl.fps } else { 30.0 },
    }
}

/// The assembly shared for this frame.
pub type Shared = Arc<Assembly>;
