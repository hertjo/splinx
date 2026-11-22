//! What the timeline holds, in output time: the narration panel's lines placed by [`splinx_doc::narration::layout`],
//! the script's own voiceovers, sounds and music moved past the holds, the caption cues of every spoken line, and the
//! animation's segments and scenes stretched by the holds. Built once a frame; the tracks, the panel and the mixer
//! all read the same [`Assembly`].

use std::sync::Arc;

use splinx_audio::mix::Track;
use splinx_doc::captions::{self, Cue, Word};
use splinx_doc::narration::{self, Narration, PinKind, Span, TimeMap};

use super::speech::Words;

use crate::SplinxApp;
use crate::script_timeline::Timeline;

/// Where a clip comes from: a line of the Narration panel (its id) or a sound of the script (its index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Line(u64),
    Script(usize),
    /// A sound effect placed from the panel (its id).
    Effect(u64),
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
    /// When its words are spoken (seconds into its file), when known.
    pub words: Option<Arc<Words>>,
    /// Anchored on a word: the word's index, and whether the word was edited away.
    pub anchor: Option<(usize, bool)>,
    /// Seconds it fades in and out over (equal-power; the music bed's crossfades and its fade at the end).
    pub fade_in: f64,
    pub fade_out: f64,
    /// A repeat of the music bed, looped to fill the video.
    pub looped: bool,
    /// A take's clean-up (its sound is cleaned when loaded) and the seconds trimmed off its head.
    pub clean: Option<splinx_doc::mix::Clean>,
    pub trim: f64,
    /// Its volume envelope (seconds from its start, dB).
    pub volume_env: Vec<splinx_doc::mix::Point>,
    /// Its own level (dB, effects).
    pub db: f64,
}

impl Clip {
    /// Output seconds of `t` seconds into the clip's file.
    pub fn out(&self, t: f64) -> f64 {
        self.start + (t - self.offset - self.trim) / self.tempo.max(1e-3)
    }

    /// The key its sound is loaded by at `rate`.
    pub fn key(&self, rate: u32) -> Option<super::audio::Key> {
        Some(super::audio::Key::cleaned(self.path.as_ref()?, rate, self.tempo, self.clean.as_ref()))
    }

    /// Its words in output seconds (none: not known, or they don't match its text).
    pub fn timed_words(&self) -> Option<Vec<Word>> {
        let w = self.words.as_ref()?;
        if !self.text.as_deref().is_some_and(|t| w.fits(t)) {
            return None;
        }
        Some(w.list.iter().map(|x| Word { text: x.text.clone(), start: self.out(x.start), end: self.out(x.end) }).collect())
    }

    /// The word spoken at output time `t` (its index), if any; between two words, none.
    pub fn word_at(&self, t: f64) -> Option<usize> {
        let w = self.words.as_ref()?;
        if t < self.start || t > self.end {
            return None;
        }
        let ft = self.offset + self.trim + (t - self.start) * self.tempo;
        let i = w.list.partition_point(|x| x.start <= ft);
        let k = i.checked_sub(1)?;
        // through the word, and the short pause after it
        (ft <= w.list[k].end + 0.12).then_some(k)
    }
}

/// A chapter on the timeline: its id when named in the panel (none: a scene), its start and title.
#[derive(Clone, Debug, PartialEq)]
pub struct ChapterOut {
    pub id: Option<u64>,
    pub t: f64,
    pub title: String,
    /// A scene's chapter: which occurrence of its label it is.
    pub occurrence: u32,
}

/// A caption cue on the timeline: whose it is, its index among that line's cues, edited by hand or flowed.
#[derive(Clone, Debug)]
pub struct CueOut {
    pub cue: Cue,
    pub source: Source,
    pub index: usize,
    pub edited: bool,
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
    /// The caption cues, in time order.
    pub cues: Vec<CueOut>,
    /// The video's chapters (output seconds): the named ones (with their ids), else the scenes.
    pub chapters: Vec<ChapterOut>,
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

    /// The cues of a line (output seconds).
    pub fn cues_of(&self, s: Source) -> Vec<Cue> {
        self.cues.iter().filter(|c| c.source == s).map(|c| c.cue.clone()).collect()
    }

    /// The cue shown at output time `t`.
    pub fn cue_at(&self, t: f64) -> Option<&CueOut> {
        self.cues.iter().find(|c| c.cue.start <= t && t < c.cue.end)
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

/// A line's sound: its state, its file, its length (seconds, before its tempo), its words' timing, the seconds its
/// take's clean-up trimmed off the head.
pub type LineState = (Status, Option<String>, Option<f64>, Option<Arc<Words>>, f64);

/// Build the timeline's assembly. `length` gives a made line's length (seconds of its sound, before its tempo) and
/// `status` its sound's state; `path` its sound file.
pub fn assemble(app: &SplinxApp, status: &dyn Fn(&Narration, &narration::Line) -> LineState) -> Assembly {
    let uid = doc_uid(app);
    let doc = uid.and_then(|u| app.session.documents().iter().find(|d| d.uid == u));
    let narration: Narration = doc.and_then(|d| d.doc.narration.as_deref().cloned()).unwrap_or_default();
    // effects tied to markers start where their markers are now
    let markers = doc.and_then(|d| d.doc.animation.clone());
    let tl = &app.script.timeline;
    let has_tl = tl.doc.is_some() && tl.doc == uid && !tl.is_empty();
    let (segments, scenes) = if has_tl { spans(tl) } else { (Vec::new(), Vec::new()) };
    let states: Vec<LineState> = narration.lines.iter().map(|l| status(&narration, l)).collect();
    let length = |l: &narration::Line| narration.index(l.id).and_then(|i| states.get(i)).and_then(|s| s.2);
    let word_at = |l: &narration::Line, i: usize| {
        let w = narration.index(l.id).and_then(|k| states.get(k)).and_then(|s| s.3.as_ref())?;
        w.fits(&l.text).then(|| w.list.get(i).map(|x| x.start)).flatten()
    };
    let (map, placed) = narration::layout_with(&narration, &segments, &scenes, &length, &word_at);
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
                words: s.words.clone(),
                anchor: None,
                fade_in: 0.0,
                fade_out: 0.0,
                looped: false,
                clean: None,
                trim: 0.0,
                volume_env: Vec::new(),
                db: 0.0,
            });
        }
    }
    // the panel's lines
    for (l, p) in narration.lines.iter().zip(&placed) {
        let (st, path, _, words, trim) = narration.index(l.id).and_then(|i| states.get(i)).cloned().unwrap_or((Status::Stale, None, None, None, 0.0));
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
            words,
            anchor: l.pin.as_ref().and_then(|pin| pin.word.as_ref()).map(|w| (w.index, w.lost)),
            fade_in: l.fade_in,
            fade_out: l.fade_out,
            looped: false,
            clean: l.active_take().map(|t| t.clean),
            trim,
            volume_env: l.volume.clone(),
            db: 0.0,
        });
    }
    // the panel's sound effects
    for e in &narration.effects {
        let start = e.start_in(markers.as_deref());
        let len = effect_seconds(&e.sound, &|p| match app.narration.audio.loads.get(&super::audio::Key::new(p, app.narration.audio.rate(), 1.0)) {
            Some(super::audio::Load::Ready(l)) => Some(l.seconds),
            _ => None,
        });
        clips.push(Clip {
            source: Source::Effect(e.id),
            track: if e.track == splinx_doc::mix::SoundTrack::Music { Track::Music } else { Track::Sound },
            label: e.label.clone(),
            text: None,
            path: Some(e.sound.clone()),
            start,
            end: start + len,
            offset: 0.0,
            volume: splinx_audio::amplitude(e.db as f32),
            tempo: 1.0,
            status: Status::Made,
            measured: true,
            pin: None,
            overflow: 0.0,
            lost: false,
            words: None,
            anchor: None,
            fade_in: e.fade_in,
            fade_out: e.fade_out,
            looped: false,
            clean: None,
            trim: 0.0,
            volume_env: e.volume.clone(),
            db: e.db,
        });
    }
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    let cues = caption_cues(&narration, &clips);
    let out_span = |s: &Span| {
        let (a, b) = (map.out_start(s.start), map.out_start(s.end));
        SpanOut { label: s.label.clone(), start: a, end: b.max(a), held: (b - map.out_end(s.end)).max(0.0) }
    };
    let segments_out = segments.iter().map(out_span).collect();
    let scenes_out: Vec<SpanOut> = scenes.iter().map(out_span).collect();
    // a keyframe animation with sounds on the Music track: the bed runs through the animation
    let keyed_music = !has_tl && clips.iter().any(|c| c.track == Track::Music);
    let anim_length = if has_tl {
        tl.duration
    } else if keyed_music {
        markers.as_deref().map_or(0.0, |a| a.range().1)
    } else {
        0.0
    };
    let clip_end = clips.iter().map(|c| c.end).fold(0.0, f64::max);
    let length = if has_tl { anim_length + map.total() } else { clip_end.max(anim_length) };
    if has_tl || keyed_music {
        bed(&mut clips, &narration.music, anim_length, length);
    }
    let chapters = if narration.chapters.is_empty() {
        scenes_out
            .iter()
            .enumerate()
            .map(|(i, s)| ChapterOut { id: None, t: s.start, title: s.label.clone(), occurrence: narration::occurrence_of(&scenes, i) })
            .collect()
    } else {
        // a chapter tied to a scene starts exactly where that scene does (its time otherwise)
        let mut v: Vec<ChapterOut> = narration
            .chapters
            .iter()
            .map(|c| {
                let t = c
                    .scene
                    .as_deref()
                    .and_then(|label| {
                        let mut k = 0;
                        scenes.iter().position(|s| {
                            if s.label == label {
                                k += 1;
                                k == c.occurrence.max(1)
                            } else {
                                false
                            }
                        })
                    })
                    .and_then(|i| scenes_out.get(i))
                    .map_or(c.t, |s| s.start);
                ChapterOut { id: Some(c.id), t, title: c.title.clone(), occurrence: c.occurrence.max(1) }
            })
            .collect();
        v.sort_by(|a, b| a.t.total_cmp(&b.t));
        v
    };
    Assembly {
        doc: uid,
        chapters,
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

/// An effect's length (seconds): a built-in's from the library, a file's once measured (`file_len`), else 1 s.
pub fn effect_seconds(sound: &str, file_len: &dyn Fn(&str) -> Option<f64>) -> f64 {
    if let Some(id) = sound.strip_prefix("builtin:") {
        return splinx_audio::sfx::seconds(id).unwrap_or(1.0);
    }
    file_len(sound).unwrap_or(1.0)
}

/// The music bed through the holds: when the video (holds included, `length` seconds) runs past the bed, the bed is
/// looped with an equal-power crossfade of `music.crossfade` seconds (or, not looping, simply ends); a bed still
/// playing at the video's end fades out over `music.fade_out` seconds and stops there. Only a bed is looped: the
/// last music clip, at least [`BED_MIN`] long, that lasted to within a second of the animation's end (`anim_length`,
/// before the holds) — a short sting is left alone.
pub fn bed(clips: &mut Vec<Clip>, music: &narration::Music, anim_length: f64, length: f64) {
    let last = clips.iter().enumerate().filter(|(_, c)| c.track == Track::Music).max_by(|a, b| a.1.end.total_cmp(&b.1.end)).map(|(i, _)| i);
    if let Some(i) = last
        && music.r#loop
        && clips[i].end < length - 0.05
        && clips[i].end >= anim_length - 1.0
        && clips[i].end - clips[i].start >= BED_MIN
    {
        let c = clips[i].clone();
        let len = c.end - c.start;
        let cf = music.crossfade.min(len / 3.0).max(0.0);
        if len - cf > 0.5 {
            clips[i].fade_out = cf;
            let mut start = c.end - cf;
            let mut n = 0;
            while start < length && n < 200 {
                clips.push(Clip { start, end: start + len, fade_in: cf, fade_out: cf, looped: true, ..c.clone() });
                start += len - cf;
                n += 1;
            }
            if let Some(l) = clips.last_mut() {
                l.fade_out = 0.0;
            }
        }
    }
    for c in clips.iter_mut().filter(|c| c.track == Track::Music) {
        if c.end > length + 1e-6 && c.start < length {
            c.end = length;
            c.fade_out = music.fade_out.min(c.end - c.start).max(0.0);
        }
    }
    clips.retain(|c| !(c.looped && c.start >= length));
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
}

/// The shortest music clip looped as a bed (seconds).
pub const BED_MIN: f64 = 8.0;

/// The captions of the spoken clips: each line's hand-edited cues where it has them (moved with the line), else
/// flowed from its text and word timing ([`captions::flow`]); in time order.
pub fn caption_cues(n: &Narration, clips: &[Clip]) -> Vec<CueOut> {
    let mut out = Vec::new();
    for c in clips.iter().filter(|c| c.track == Track::Narration) {
        let Some(t) = &c.text else { continue };
        let (line, script) = match c.source {
            Source::Line(id) => (Some(id), None),
            Source::Script(_) => (None, Some(t.as_str())),
            Source::Effect(_) => continue,
        };
        let (cues, edited) = match n.captions.edits(line, script) {
            Some(e) => {
                let shift = |x: f64| x + c.start;
                let cues = e
                    .cues
                    .iter()
                    .map(|q| Cue {
                        start: shift(q.start),
                        end: shift(q.end),
                        text: q.text.clone(),
                        words: q.words.iter().map(|w| Word { text: w.text.clone(), start: shift(w.start), end: shift(w.end) }).collect(),
                    })
                    .collect();
                (cues, true)
            }
            None => (captions::flow(t, c.start, c.end, c.timed_words().as_deref(), captions::MAX_LINE), false),
        };
        out.extend(cues.into_iter().enumerate().map(|(index, cue)| CueOut { cue, source: c.source, index, edited }));
    }
    out.sort_by(|a, b| a.cue.start.total_cmp(&b.cue.start));
    out
}

/// The assembly shared for this frame.
pub type Shared = Arc<Assembly>;
