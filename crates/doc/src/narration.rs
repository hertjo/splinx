//! A document's narration script: the lines a voice reads over an explainer, where each plays, and the holds that
//! stretch the animation to fit them.
//!
//! A [`Narration`] is a list of [`Line`]s (beats), each with its text and, optionally, its own voice, speaking rate,
//! a pause after it and a tempo (a line sped up to fit its segment). A line is placed on the timeline in one of three
//! ways:
//!
//! - **pinned** to a segment or a scene of the animation ([`Pin`]): it starts where that span starts (plus an
//!   offset) and moves with it;
//! - **placed** at a moment of the animation ([`At`]);
//! - otherwise it **flows**: it starts after the line before it ends, plus that line's pause.
//!
//! **Holds** ([`Hold`]) hold a segment's last frame for some seconds after it, so the animation waits for the
//! narration. They are how narration drives timing in the app: the recorded frames stay as the script drew them, and
//! the timeline's output time runs past each hold. [`TimeMap`] converts between the animation's time and the output's
//! (the video's) time; everything after a hold moves with it (a ripple). Exports insert the same holds into the
//! sequence as waits.
//!
//! [`layout`] places every line, given the animation's segments and scenes and each line's length; [`cues`] cuts a
//! line into caption cues the way the Python package does.

use serde::{Deserialize, Serialize};

/// The narration script of a document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Narration {
    /// The narrator's voice (none: the best installed, the neural `af_heart`, else the system's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// The narrator's rate, in words a minute (none: the voice's own).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    /// (Older documents' `file` recordings come back as takes.)
    #[serde(deserialize_with = "lines_with_takes")]
    pub lines: Vec<Line>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Hold>,
    /// The tracks' levels and mutes (exports use them too).
    #[serde(skip_serializing_if = "Tracks::is_default")]
    pub tracks: Tracks,
    /// The captions' style and the cues edited by hand ([`crate::captions`]).
    #[serde(skip_serializing_if = "crate::captions::Captions::is_default")]
    pub captions: crate::captions::Captions,
    /// How words are said: respellings, phoneme spellings and rules, tried before the global list ([`Respelling`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lexicon: Vec<Respelling>,
    /// The music bed against the narrated length.
    #[serde(skip_serializing_if = "Music::is_default")]
    pub music: Music,
    /// Ducking, loudness and the music lane's envelope ([`crate::mix::Mix`]).
    #[serde(skip_serializing_if = "crate::mix::Mix::is_default")]
    pub mix: crate::mix::Mix,
    /// Sound effects placed on the Sound track.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::mix::Effect>,
    /// The video's chapters, named in the panel (none: the animation's scenes are the chapters).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<crate::mix::Chapter>,
    /// The id the next line gets.
    pub next_id: u64,
}

/// One line (a beat) of narration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Line {
    pub id: u64,
    pub text: String,
    /// Its own voice and rate (none: the narrator's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    /// Silence after it before a flowing line (seconds).
    pub pause: f64,
    /// Played this many times as fast, its pitch kept (1: as spoken; "speed up line" sets it).
    pub tempo: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<At>,
    /// A recording of the line from before takes (read from older documents, then kept as a take; never written).
    #[serde(skip_serializing)]
    pub file: Option<String>,
    /// Recorded takes; `take` is the one heard (none: the voice, or `file`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<crate::mix::Take>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take: Option<u64>,
    /// Its volume envelope (seconds from its start) and fades (seconds).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub volume: Vec<crate::mix::Point>,
    #[serde(skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub fade_out: f64,
}

/// The id a migrated recording's take gets: past any id the document's counter hands out.
pub const MIGRATED_TAKE: u64 = 1 << 40;

/// Lines as read, an older document's `file` recording turned into the line's take (as recorded: no clean-up).
fn lines_with_takes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Line>, D::Error> {
    let mut lines = Vec::<Line>::deserialize(d)?;
    for l in &mut lines {
        l.migrate_file();
    }
    Ok(lines)
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Line {
    /// A `file` recording becomes the line's heard take (as recorded, no clean-up), `file` cleared.
    pub fn migrate_file(&mut self) {
        let Some(f) = self.file.take() else { return };
        let id = MIGRATED_TAKE + self.id;
        let name = std::path::Path::new(&f).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Recording".into());
        match self.takes.iter_mut().find(|t| t.id == id) {
            Some(t) => {
                t.file = f;
                t.name = name;
            }
            None => self.takes.push(crate::mix::Take { id, name, file: f, clean: crate::mix::Clean::off() }),
        }
        self.take = Some(id);
    }

    /// The take heard, if any.
    pub fn active_take(&self) -> Option<&crate::mix::Take> {
        self.take.and_then(|id| self.takes.iter().find(|t| t.id == id))
    }

    /// The sound file heard instead of a voice: the active take's, else `file`.
    pub fn sound_file(&self) -> Option<&str> {
        self.active_take().map(|t| t.file.as_str()).or(self.file.as_deref())
    }
}

impl Default for Line {
    fn default() -> Self {
        Line {
            id: 0,
            text: String::new(),
            voice: None,
            rate: None,
            pause: DEFAULT_PAUSE,
            tempo: 1.0,
            pin: None,
            at: None,
            file: None,
            takes: Vec::new(),
            take: None,
            volume: Vec::new(),
            fade_in: 0.0,
            fade_out: 0.0,
        }
    }
}

/// The pause after a new line (seconds).
pub const DEFAULT_PAUSE: f64 = 0.4;
/// The fastest a line may be sped up.
pub const MAX_TEMPO: f64 = 2.0;
/// The longest line kept (characters).
pub const MAX_TEXT: usize = 2000;
/// Lines kept at most.
pub const MAX_LINES: usize = 2000;
/// The longest hold (seconds).
pub const MAX_HOLD: f64 = 3600.0;

/// What a line is pinned to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PinKind {
    /// A segment (a play or a wait of the sequence).
    #[default]
    Segment,
    /// A scene (a slide).
    Scene,
}

/// A word a line is anchored on: the `index`-th written word (0-based), which read `text` when it was set; `lost`
/// when an edit changed or removed that word.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WordAnchor {
    pub index: usize,
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
}

/// How a written word or phrase is said (`kind`: `word`, `regex` or `latex`; `spoken` a respelling, `ipa` a phoneme
/// spelling for the neural voice; `case`: match case). An entry learned from a recording keeps `source:
/// "recording"`, the sound `file` and how long the word lasts in it (`seconds`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Respelling {
    pub written: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoken: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipa: Option<String>,
    #[serde(skip_serializing_if = "is_word")]
    pub kind: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub case: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}

fn is_word(k: &String) -> bool {
    k.is_empty() || k == "word"
}

/// The music bed when the narrated video is longer than it (holds): looped with a crossfade, or played once; either
/// way faded out at the video's end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Music {
    /// Loop the bed (with a crossfade) when it is shorter than the video.
    pub r#loop: bool,
    /// The crossfade between loops and the fade-out at the end (seconds).
    pub crossfade: f64,
    pub fade_out: f64,
}

impl Default for Music {
    fn default() -> Self {
        Music { r#loop: true, crossfade: 2.0, fade_out: 3.0 }
    }
}

impl Music {
    pub fn is_default(&self) -> bool {
        *self == Music::default()
    }
}

/// The words of a text (as split on whitespace) with punctuation and case dropped, for matching.
pub fn word_keys(text: &str) -> Vec<String> {
    text.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()).collect()
}

/// An anchor after `old` was edited into `new`: the same word found again (by a longest common subsequence of the two
/// texts' words), or the anchor marked lost when that word itself changed or went.
pub fn rebase_anchor(old: &str, new: &str, a: &WordAnchor) -> WordAnchor {
    let (x, y) = (word_keys(old), word_keys(new));
    let (n, m) = (x.len(), y.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if x[i] == y[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if x[i] == y[j] {
            if i == a.index {
                let text = new.split_whitespace().nth(j).unwrap_or("").to_string();
                return WordAnchor { index: j, text, lost: false };
            }
            i += 1;
            j += 1;
        } else if l[i + 1][j] >= l[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    WordAnchor { lost: true, ..a.clone() }
}

/// A line plays during a segment or a scene: from its start, plus `offset` seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pin {
    pub kind: PinKind,
    /// The span's label and which of the spans with that label (1: the first).
    pub label: String,
    pub occurrence: u32,
    pub offset: f64,
    /// Anchored on a word: the line is placed so that this word is spoken as the span starts (plus `offset`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<WordAnchor>,
}

impl Default for Pin {
    fn default() -> Self {
        Pin { kind: PinKind::Segment, label: String::new(), occurrence: 1, offset: 0.0, word: None }
    }
}

/// A line placed at a moment: `t` seconds into the animation, plus `extra` seconds into a hold there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct At {
    pub t: f64,
    pub extra: f64,
}

/// A segment's last frame held for `seconds` after it (the segment with an empty label and occurrence 0: the
/// animation's first frame, before everything).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hold {
    pub segment: String,
    pub occurrence: u32,
    pub seconds: f64,
}

impl Default for Hold {
    fn default() -> Self {
        Hold { segment: String::new(), occurrence: 1, seconds: 0.0 }
    }
}

/// One audio track's level and mute.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackLevel {
    /// Gain in decibels (0: as recorded).
    pub db: f64,
    pub mute: bool,
}

impl Default for TrackLevel {
    fn default() -> Self {
        TrackLevel { db: 0.0, mute: false }
    }
}

/// The narration, sound and music tracks' levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracks {
    pub narration: TrackLevel,
    pub sound: TrackLevel,
    pub music: TrackLevel,
}

impl Tracks {
    pub fn is_default(&self) -> bool {
        *self == Tracks::default()
    }

    /// `narration`, `sound` or `music`.
    pub fn get_mut(&mut self, track: &str) -> Option<&mut TrackLevel> {
        match track {
            "narration" => Some(&mut self.narration),
            "sound" => Some(&mut self.sound),
            "music" => Some(&mut self.music),
            _ => None,
        }
    }

    pub fn get(&self, track: &str) -> Option<TrackLevel> {
        match track {
            "narration" => Some(self.narration),
            "sound" => Some(self.sound),
            "music" => Some(self.music),
            _ => None,
        }
    }
}

impl Narration {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.holds.iter().all(|h| h.seconds <= 0.0)
            && self.tracks.is_default()
            && self.captions.is_default()
            && self.lexicon.is_empty()
            && self.music.is_default()
            && self.mix.is_default()
            && self.effects.is_empty()
            && self.chapters.is_empty()
    }

    pub fn line(&self, id: u64) -> Option<&Line> {
        self.lines.iter().find(|l| l.id == id)
    }

    pub fn line_mut(&mut self, id: u64) -> Option<&mut Line> {
        self.lines.iter_mut().find(|l| l.id == id)
    }

    pub fn index(&self, id: u64) -> Option<usize> {
        self.lines.iter().position(|l| l.id == id)
    }

    /// A new id.
    pub fn alloc(&mut self) -> u64 {
        let used = self.lines.iter().map(|l| l.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(used + 1).max(1);
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// The voice `line` is read in (its own, else the narrator's; empty: the default).
    pub fn voice_of<'a>(&'a self, line: &'a Line) -> &'a str {
        line.voice.as_deref().or(self.voice.as_deref()).unwrap_or("")
    }

    /// The rate `line` is read at (none: the voice's own).
    pub fn rate_of(&self, line: &Line) -> Option<f64> {
        line.rate.or(self.rate)
    }

    /// What a line's sound is made from: its text, voice and rate. A clip made for another signature is stale.
    pub fn signature(&self, line: &Line) -> String {
        if let Some(f) = line.sound_file() {
            return format!("file|{f}");
        }
        let rate = self.rate_of(line).map(|r| format!("{r}")).unwrap_or_default();
        format!("{}|{}|{}", self.voice_of(line), rate, line.text.trim())
    }

    /// The seconds held after the span `label` (occurrence `occurrence`).
    pub fn hold(&self, label: &str, occurrence: u32) -> f64 {
        self.holds.iter().filter(|h| h.segment == label && h.occurrence == occurrence).map(|h| h.seconds).sum()
    }

    /// Set the hold after a segment (0 removes it).
    pub fn set_hold(&mut self, label: &str, occurrence: u32, seconds: f64) {
        let seconds = if seconds.is_finite() { seconds.clamp(0.0, MAX_HOLD) } else { 0.0 };
        self.holds.retain(|h| !(h.segment == label && h.occurrence == occurrence));
        if seconds > 1e-9 {
            self.holds.push(Hold { segment: label.to_string(), occurrence, seconds });
        }
    }
}

/// A span of the animation (a segment or a scene) in the animation's seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub label: String,
    pub start: f64,
    pub end: f64,
}

/// The `occurrence`-th (1-based) span labelled `label`.
pub fn find_span(spans: &[Span], label: &str, occurrence: u32) -> Option<usize> {
    spans.iter().enumerate().filter(|(_, s)| s.label == label).nth(occurrence.max(1) as usize - 1).map(|(i, _)| i)
}

/// Which occurrence of its label span `i` is (1-based).
pub fn occurrence_of(spans: &[Span], i: usize) -> u32 {
    let Some(s) = spans.get(i) else { return 1 };
    spans.iter().take(i + 1).filter(|x| x.label == s.label).count() as u32
}

/// The holds of a narration on a timeline: the animation's time and the output's (the video's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimeMap {
    /// (animation seconds, seconds held), in time order.
    pub holds: Vec<(f64, f64)>,
}

impl TimeMap {
    /// The holds of `n` at the ends of `segments` (holds naming a segment that isn't there are left out).
    pub fn new(n: &Narration, segments: &[Span]) -> TimeMap {
        let mut holds: Vec<(f64, f64)> = n
            .holds
            .iter()
            .filter(|h| h.seconds > 0.0 && h.seconds.is_finite())
            .filter_map(|h| {
                if h.segment.is_empty() && h.occurrence == 0 {
                    return Some((0.0, h.seconds));
                }
                find_span(segments, &h.segment, h.occurrence).and_then(|i| segments.get(i)).map(|s| (s.end, h.seconds))
            })
            .collect();
        holds.sort_by(|a, b| a.0.total_cmp(&b.0));
        TimeMap { holds }
    }

    /// Seconds held in all.
    pub fn total(&self) -> f64 {
        // folded from +0.0: an empty f64 sum is −0.0, which JSON shows as "-0.0"
        self.holds.iter().fold(0.0, |a, h| a + h.1)
    }

    /// The output time where animation time `t` starts (after the holds at `t`).
    pub fn out_start(&self, t: f64) -> f64 {
        t + self.holds.iter().filter(|h| h.0 <= t + 1e-9).map(|h| h.1).sum::<f64>()
    }

    /// The output time where animation time `t` ends (before the holds at `t`).
    pub fn out_end(&self, t: f64) -> f64 {
        t + self.holds.iter().filter(|h| h.0 < t - 1e-9).map(|h| h.1).sum::<f64>()
    }

    /// The animation time shown at output time `out` (a held frame inside a hold).
    pub fn anim(&self, out: f64) -> f64 {
        self.anim_at(out).t
    }

    /// The animation time at output time `out`, and how far into a hold there it is.
    pub fn anim_at(&self, out: f64) -> At {
        let mut shift = 0.0;
        for &(at, held) in &self.holds {
            if out < at + shift {
                break;
            }
            if out < at + shift + held {
                return At { t: at, extra: out - (at + shift) };
            }
            shift += held;
        }
        At { t: (out - shift).max(0.0), extra: 0.0 }
    }

    /// The output time of a placed moment.
    pub fn out_of(&self, at: At) -> f64 {
        self.out_start(at.t) - self.holds.iter().filter(|h| (h.0 - at.t).abs() <= 1e-9).map(|h| h.1).sum::<f64>() + at.extra
    }
}

/// A line placed on the timeline (output seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: u64,
    pub start: f64,
    pub end: f64,
    /// Its length is known (its sound made); otherwise estimated from its words.
    pub measured: bool,
    /// The span it is pinned to: its index and where it starts and ends (output seconds, its hold included).
    pub span: Option<(usize, f64, f64)>,
    /// How far it runs past the end of its span (0: it fits).
    pub overflow: f64,
    /// Pinned to a span the animation doesn't have (it flows instead).
    pub lost: bool,
    /// Anchored on a word whose timing is known: the word placed on the span's start.
    pub anchored: bool,
}

/// A line's length estimated from its words (what the timeline shows until its sound is made).
pub fn estimate(text: &str, rate: Option<f64>) -> f64 {
    let words = text.split_whitespace().count().max(1) as f64;
    let wpm = rate.filter(|r| r.is_finite() && *r >= 40.0).unwrap_or(165.0);
    words * 60.0 / wpm + 0.3
}

/// Place every line of `n` on a timeline with these `segments` and `scenes` (animation seconds); `length` gives a
/// line's measured length in seconds (as spoken, before its tempo), none when its sound isn't made yet.
pub fn layout(n: &Narration, segments: &[Span], scenes: &[Span], length: &dyn Fn(&Line) -> Option<f64>) -> (TimeMap, Vec<Placed>) {
    layout_with(n, segments, scenes, length, &|_, _| None)
}

/// [`layout`], with `word_at` giving when a line's `i`-th written word starts in its sound (seconds, before its
/// tempo): a line anchored on a word is placed so that the word is spoken as its span starts.
pub fn layout_with(
    n: &Narration,
    segments: &[Span],
    scenes: &[Span],
    length: &dyn Fn(&Line) -> Option<f64>,
    word_at: &dyn Fn(&Line, usize) -> Option<f64>,
) -> (TimeMap, Vec<Placed>) {
    let map = TimeMap::new(n, segments);
    let mut out: Vec<Placed> = Vec::with_capacity(n.lines.len());
    let mut flow = 0.0f64;
    for line in &n.lines {
        let measured = length(line);
        let tempo = if line.tempo.is_finite() && line.tempo > 0.0 { line.tempo.clamp(0.25, 4.0) } else { 1.0 };
        let dur = measured.unwrap_or_else(|| estimate(&line.text, n.rate_of(line))) / tempo;
        let mut lost = false;
        let mut anchored = false;
        let pinned = line.pin.as_ref().and_then(|p| {
            let spans = if p.kind == PinKind::Segment { segments } else { scenes };
            let found = find_span(spans, &p.label, p.occurrence).and_then(|i| spans.get(i).map(|s| (i, s)));
            lost = found.is_none();
            found.map(|(i, s)| {
                let a = map.out_start(s.start);
                // the span's end, the hold after it included
                let b = map.out_start(s.end).max(a);
                // a word anchor: the line starts that much earlier, so the word lands on the span's start
                let lead = p.word.as_ref().filter(|w| !w.lost).and_then(|w| word_at(line, w.index)).map(|t| t / tempo);
                anchored = lead.is_some();
                (i, a, b, a + p.offset - lead.unwrap_or(0.0))
            })
        });
        let (start, span) = match (pinned, line.at) {
            (Some((i, a, b, s)), _) => (s, Some((i, a, b))),
            (None, Some(at)) => (map.out_of(at).max(0.0), None),
            (None, None) => (flow, None),
        };
        let end = start + dur;
        let overflow = span.map_or(0.0, |(_, _, b)| (end - b).max(0.0));
        out.push(Placed {
            id: line.id,
            start,
            end,
            measured: measured.is_some(),
            span,
            overflow: if overflow > 1e-3 { overflow } else { 0.0 },
            lost,
            anchored,
        });
        flow = end + if line.pause.is_finite() { line.pause.max(0.0) } else { 0.0 };
    }
    (map, out)
}

/// A caption cue: text spoken from `start` to `end` (seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// A caption line's length (characters), as subtitles are usually set.
pub const CAPTION_LINE: usize = 42;

/// `text` spoken from `start` to `end` as cues of at most two lines of [`CAPTION_LINE`] characters, each timed by
/// its share of the characters: as few cues as fit, of about equal length (the Python package's `_cues`).
pub fn cues(text: &str, start: f64, end: f64) -> Vec<Cue> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let greedy = greedy_lines(&words, CAPTION_LINE);
    let mut chunks: Vec<String> = greedy.chunks(2).map(|c| c.join("\n")).collect();
    for k in greedy.len().div_ceil(2)..=greedy.len() {
        let cand: Vec<String> = even_groups(&words, k).iter().map(|g| two_lines(g)).collect();
        if cand.iter().all(|c| c.split('\n').all(|l| l.chars().count() <= CAPTION_LINE)) {
            chunks = cand;
            break;
        }
    }
    let total: usize = chunks.iter().map(|c| c.chars().count()).sum::<usize>().max(1);
    let mut t = start;
    chunks
        .into_iter()
        .map(|c| {
            let d = (end - start) * c.chars().count() as f64 / total as f64;
            let cue = Cue { start: t, end: t + d, text: c };
            t += d;
            cue
        })
        .collect()
}

fn greedy_lines(words: &[&str], width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for w in words {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > width {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(w);
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn even_groups<'a>(words: &[&'a str], k: usize) -> Vec<Vec<&'a str>> {
    let k = k.clamp(1, words.len().max(1));
    let total: usize = words.iter().map(|w| w.chars().count() + 1).sum();
    let mut groups: Vec<Vec<&str>> = Vec::new();
    let mut cur = Vec::new();
    let mut done = 0usize;
    for (i, w) in words.iter().enumerate() {
        cur.push(*w);
        done += w.chars().count() + 1;
        let left_words = words.len() - i - 1;
        let left_groups = k - groups.len() - 1;
        if left_groups > 0 && (done as f64 >= total as f64 * (groups.len() + 1) as f64 / k as f64 || left_words == left_groups) {
            groups.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        groups.push(cur);
    }
    groups
}

fn two_lines(words: &[&str]) -> String {
    let one = words.join(" ");
    if one.chars().count() <= CAPTION_LINE || words.len() < 2 {
        return one;
    }
    let len = |ws: &[&str]| ws.join(" ").chars().count() as isize;
    let cut = (1..words.len()).min_by_key(|&i| (len(&words[..i]) - len(&words[i..])).abs()).unwrap_or(1);
    format!("{}\n{}", words[..cut].join(" "), words[cut..].join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(label: &str, start: f64, end: f64) -> Span {
        Span { label: label.into(), start, end }
    }

    fn line(id: u64, text: &str) -> Line {
        Line { id, text: text.into(), ..Default::default() }
    }

    #[test]
    fn holds_stretch_output_time_and_everything_after_moves() {
        let segs = vec![span("a", 0.0, 2.0), span("b", 2.0, 5.0), span("a", 5.0, 6.0)];
        let mut n = Narration::default();
        n.set_hold("b", 1, 1.5);
        n.set_hold("", 0, 0.5);
        let m = TimeMap::new(&n, &segs);
        assert_eq!(m.holds, vec![(0.0, 0.5), (5.0, 1.5)]);
        assert_eq!(m.total(), 2.0);
        // the first frame is held half a second; "b" ends at 5.5 out, then its last frame holds to 7
        assert_eq!((m.out_start(0.0), m.out_end(0.0)), (0.5, 0.0));
        assert_eq!((m.out_end(5.0), m.out_start(5.0)), (5.5, 7.0));
        assert_eq!(m.out_start(5.5), 7.5, "after the hold everything is 2 s later");
        // and back: inside a hold the frame stays
        assert_eq!(m.anim(0.25), 0.0);
        assert_eq!(m.anim(3.0), 2.5);
        assert_eq!(m.anim(6.0), 5.0);
        assert_eq!(m.anim_at(6.0), At { t: 5.0, extra: 0.5 });
        assert_eq!(m.anim(7.25), 5.25);
        for out in [0.0, 0.3, 1.0, 5.4, 5.6, 6.9, 7.1, 9.0] {
            assert!((m.out_of(m.anim_at(out)) - out).abs() < 1e-9, "{out}");
        }
        // a hold naming a segment the animation doesn't have is left out
        n.set_hold("gone", 1, 3.0);
        assert_eq!(TimeMap::new(&n, &segs).total(), 2.0);
        n.set_hold("gone", 1, 0.0);
        assert!(!n.holds.iter().any(|h| h.segment == "gone"));
    }

    #[test]
    fn lines_flow_pin_and_overflow() {
        let segs = vec![span("intro", 0.0, 3.0), span("spread", 3.0, 6.0), span("end", 6.0, 8.0)];
        let mut n = Narration { lines: vec![line(1, "one"), line(2, "two"), line(3, "three"), line(4, "four")], ..Default::default() };
        n.lines[1].pause = 1.0;
        n.lines[2].pin = Some(Pin { label: "spread".into(), occurrence: 1, offset: 0.5, ..Default::default() });
        n.lines[3].at = Some(At { t: 7.0, extra: 0.0 });
        let lens = |l: &Line| Some([0.0, 2.0, 1.5, 4.0, 1.0][l.id as usize]);
        let (_, p) = layout(&n, &segs, &[], &lens);
        assert_eq!((p[0].start, p[0].end), (0.0, 2.0));
        assert_eq!((p[1].start, p[1].end), (2.4, 3.9), "after the line before and its pause");
        assert_eq!((p[2].start, p[2].end), (3.5, 7.5), "pinned: the segment's start plus the offset");
        assert_eq!(p[2].span, Some((1, 3.0, 6.0)));
        assert!((p[2].overflow - 1.5).abs() < 1e-9, "it runs 1.5 s past spread");
        assert_eq!(p[3].start, 7.0);
        // extend the segment: hold its last frame 1.5 s, and the next segment and the placed line move along
        n.set_hold("spread", 1, p[2].overflow);
        let (m, p) = layout(&n, &segs, &[], &lens);
        assert_eq!(p[2].overflow, 0.0);
        assert_eq!(p[2].span, Some((1, 3.0, 7.5)));
        assert_eq!(p[3].start, 8.5, "rippled");
        assert_eq!(m.out_start(6.0), 7.5);
        // or speed the line up: 4 s in 2.5 s
        n.set_hold("spread", 1, 0.0);
        n.lines[2].tempo = 4.0 / 2.5;
        let (_, p) = layout(&n, &segs, &[], &lens);
        assert!(p[2].overflow == 0.0 && (p[2].end - 6.0).abs() < 1e-9);
        // a pin to a segment that isn't there: the line flows, marked lost
        n.lines[2].pin = Some(Pin { label: "nope".into(), ..Default::default() });
        let (_, p) = layout(&n, &segs, &[], &lens);
        assert!(p[2].lost && p[2].start == 4.9);
        // unmeasured lines take an estimate from their words
        let (_, p) = layout(&n, &segs, &[], &|_| None);
        assert!(!p[0].measured && p[0].end > 0.3);
    }

    #[test]
    fn signatures_follow_text_voice_and_rate() {
        let mut n = Narration { voice: Some("af_heart".into()), rate: Some(150.0), ..Default::default() };
        let mut l = line(1, " Hello there. ");
        assert_eq!(n.signature(&l), "af_heart|150|Hello there.");
        l.voice = Some("bm_george".into());
        assert_eq!(n.signature(&l), "bm_george|150|Hello there.");
        n.rate = None;
        assert_eq!(n.signature(&l), "bm_george||Hello there.");
        assert_eq!(n.alloc(), 1);
        n.lines.push(line(7, "x"));
        assert_eq!(n.alloc(), 8, "past every id in use");
    }

    #[test]
    fn cues_match_the_python_package() {
        // the same cuts as splinx.anim.export._cues
        let c = cues("Any one of them might decay in the next instant, or hold on for thousands of years.", 1.0, 5.0);
        let texts: Vec<&str> = c.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Any one of them might\ndecay in the next instant,", "or hold on for thousands of years."]);
        assert!((c[0].end - 3.341463414634146).abs() < 1e-12, "timed by characters, as in Python");
        let long = "Because each nucleus has a fixed chance, the rate of decay is proportional to how many are left.";
        let c = cues(long, 0.0, 6.0);
        let texts: Vec<&str> = c.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Because each nucleus has\na fixed chance, the rate", "of decay is proportional\nto how many are left."]);
        assert!(c.iter().all(|c| c.text.split('\n').all(|l| l.chars().count() <= CAPTION_LINE)));
        assert!((c[0].start, c[1].end) == (0.0, 6.0) && (c[0].end - c[1].start).abs() < 1e-12);
        assert!(cues("   ", 0.0, 1.0).is_empty());
        assert_eq!(cues("Short.", 2.0, 3.0), vec![Cue { start: 2.0, end: 3.0, text: "Short.".into() }]);
    }

    #[test]
    fn a_word_anchor_puts_the_word_on_the_span_start_and_survives_other_edits() {
        let segs = vec![span("intro", 0.0, 3.0), span("curve", 3.0, 6.0)];
        let mut n = Narration { lines: vec![line(1, "Then the curve appears on lambda.")], ..Default::default() };
        let anchor = WordAnchor { index: 5, text: "lambda.".into(), lost: false };
        n.lines[0].pin = Some(Pin { label: "curve".into(), word: Some(anchor.clone()), ..Default::default() });
        // "lambda." is spoken 1.2 s into the line: the line starts 1.2 s before the segment
        let at = |_: &Line, i: usize| [0.0, 0.2, 0.4, 0.7, 1.0, 1.2].get(i).copied();
        let (_, p) = layout_with(&n, &segs, &[], &|_| Some(2.0), &at);
        assert!((p[0].start - 1.8).abs() < 1e-9 && p[0].anchored, "{:?}", p[0]);
        // other words edited: the anchor follows its word
        let moved = rebase_anchor("Then the curve appears on lambda.", "And now the steep curve appears on lambda.", &anchor);
        assert_eq!((moved.index, moved.text.as_str(), moved.lost), (7, "lambda.", false));
        // the word itself changed: kept where it was, marked lost (the line is then placed by its pin alone)
        let gone = rebase_anchor("Then the curve appears on lambda.", "Then the curve appears on mu.", &anchor);
        assert!(gone.lost);
        n.lines[0].pin.as_mut().unwrap().word = Some(gone);
        let (_, p) = layout_with(&n, &segs, &[], &|_| Some(2.0), &at);
        assert!(p[0].start == 3.0 && !p[0].anchored);
    }

    #[test]
    fn it_round_trips_through_json() {
        let mut n = Narration { voice: Some("af_heart".into()), ..Default::default() };
        n.lines.push(Line {
            id: 3,
            text: "Hi".into(),
            pin: Some(Pin { kind: PinKind::Scene, label: "s".into(), occurrence: 2, offset: 0.1, word: None }),
            ..Default::default()
        });
        n.set_hold("x", 1, 2.0);
        n.tracks.music.db = -12.0;
        let j = serde_json::to_value(&n).unwrap();
        assert_eq!(j["lines"][0]["pin"]["kind"], "scene");
        let back: Narration = serde_json::from_value(j).unwrap();
        assert_eq!(back, n);
        // an older or partial file still loads
        let partial: Narration = serde_json::from_value(serde_json::json!({"lines": [{"text": "x"}]})).unwrap();
        assert_eq!(partial.lines[0].tempo, 1.0);
        assert_eq!(partial.lines[0].pause, DEFAULT_PAUSE);
    }

    #[test]
    fn an_older_documents_recording_comes_back_as_a_take() {
        let old = r#"{"lines": [{"id": 3, "text": "Hi.", "file": "takes/hi.wav"}], "nextId": 4}"#;
        let n: Narration = serde_json::from_str(old).unwrap_or_default();
        let l = &n.lines[0];
        assert!(l.file.is_none());
        assert_eq!(l.sound_file(), Some("takes/hi.wav"));
        assert_eq!((l.takes.len(), l.take), (1, Some(MIGRATED_TAKE + 3)));
        assert_eq!(l.takes[0].clean, crate::mix::Clean::off(), "as recorded");
        // written back without `file`, and read again unchanged
        let s = serde_json::to_string(&n).unwrap_or_default();
        assert!(!s.contains("\"file\":\"takes/hi.wav\",\"takes\"") && !s.contains("\"file\":null"));
        let again: Narration = serde_json::from_str(&s).unwrap_or_default();
        assert_eq!(again, n);
    }
}
