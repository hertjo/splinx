//! The narration's sound as a mix: recorded takes and how each is cleaned up, gain envelopes and fades, sound
//! effects, the music's ducking under the voice, and the loudness everything is brought to.
//!
//! Nothing here touches a sound file: a take's clean-up ([`Clean`]) is a list of steps run when it is loaded,
//! envelopes are points read by the mixer, and the loudness target is a gain applied as the mix plays and is
//! exported. Times of a clip's own points are seconds from its start; the music lane's points and effects' starts
//! are output seconds (the video's, holds included).

use serde::{Deserialize, Serialize};

/// A recorded take of a line: a sound file (relative to the document's folder when the document is saved), its
/// name, and how it is cleaned up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Take {
    pub id: u64,
    pub name: String,
    pub file: String,
    pub clean: Clean,
}

/// How a take is cleaned up (the steps of `splinx_audio::clean`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Clean {
    pub highpass: bool,
    pub highpass_hz: f64,
    pub plosives: bool,
    pub declick: bool,
    pub denoise: bool,
    /// 0 … 1.
    pub strength: f64,
    pub trim: bool,
    /// Seconds of silence kept around the speech when trimming.
    pub margin: f64,
}

impl Default for Clean {
    fn default() -> Self {
        Clean { highpass: true, highpass_hz: 80.0, plosives: false, declick: false, denoise: false, strength: 0.5, trim: true, margin: 0.15 }
    }
}

impl Clean {
    /// Every step off: the take as recorded.
    pub fn off() -> Clean {
        Clean { highpass: false, plosives: false, declick: false, denoise: false, trim: false, ..Clean::default() }
    }

    /// A short tag of the settings (part of the cleaned sound's cache key).
    pub fn tag(&self) -> String {
        format!(
            "{}{:.0}{}{}{}{:.2}{}{:.3}",
            u8::from(self.highpass),
            self.highpass_hz,
            u8::from(self.plosives),
            u8::from(self.declick),
            u8::from(self.denoise),
            self.strength,
            u8::from(self.trim),
            self.margin
        )
    }
}

/// A point of a gain envelope: at `t` seconds, `db` decibels (0: unchanged).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub t: f64,
    pub db: f64,
}

/// A sound effect placed on the Sound track: a built-in (`builtin:whoosh`) or a file, at an output time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Effect {
    pub id: u64,
    pub sound: String,
    pub label: String,
    pub start: f64,
    /// Its level (dB).
    pub db: f64,
    /// Its volume envelope (seconds from its start) and fades.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub volume: Vec<Point>,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Tied to a marker (or a word of the narration made a marker): it starts `offset` seconds after the marker,
    /// wherever the marker is, so moving the marker or re-voicing the narration moves the sound too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<Cue>,
    /// The track it plays on: the Sound track, or the Music track (ducked under the voice, looped as the bed).
    #[serde(skip_serializing_if = "SoundTrack::is_sound")]
    pub track: SoundTrack,
}

/// The track a placed sound plays on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundTrack {
    #[default]
    Sound,
    Music,
}

impl SoundTrack {
    pub fn is_sound(&self) -> bool {
        *self == SoundTrack::Sound
    }

    /// `sound` or `music`.
    pub fn parse(s: &str) -> Option<SoundTrack> {
        match s {
            "sound" => Some(SoundTrack::Sound),
            "music" => Some(SoundTrack::Music),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SoundTrack::Sound => "sound",
            SoundTrack::Music => "music",
        }
    }
}

/// Where a sound effect is tied: the `n`-th marker called `marker` (1: the first), `offset` seconds after it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cue {
    pub marker: String,
    pub n: u32,
    pub offset: f64,
}

impl Effect {
    /// When it starts with the markers of `anim`: its marker's time plus its offset when it is tied to one that
    /// exists, else where it was placed (`start`, also where a tied effect stays when its marker is gone).
    pub fn start_in(&self, anim: Option<&crate::animation::Animation>) -> f64 {
        match (&self.cue, anim) {
            (Some(c), Some(a)) => a.marker(&c.marker, c.n.max(1)).map_or(self.start, |m| (m.t + c.offset).max(0.0)),
            _ => self.start,
        }
    }
}

/// A chapter of the video: its start (output seconds) and title.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub id: u64,
    /// Its start (output seconds), when it isn't tied to a scene.
    pub t: f64,
    pub title: String,
    /// The scene it starts with (its label and occurrence): the chapter follows it, starting exactly where the scene
    /// starts in the video (holds included), however the timing changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    #[serde(skip_serializing_if = "is_one")]
    pub occurrence: u32,
}

fn is_one(v: &u32) -> bool {
    *v <= 1
}

/// The music ducked under the voice.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Duck {
    pub on: bool,
    /// dB under the bed while the voice speaks.
    pub depth: f64,
    /// Seconds down, back up, and how early it starts down.
    pub attack: f64,
    pub release: f64,
    pub lookahead: f64,
}

impl Default for Duck {
    fn default() -> Self {
        Duck { on: true, depth: 8.0, attack: 0.08, release: 0.45, lookahead: 0.15 }
    }
}

/// The loudness targets for exports.
pub const TARGETS: &[(f64, &str)] = &[(-16.0, "Web and streaming"), (-14.0, "Loud streaming"), (-23.0, "Broadcast (EBU R128)")];

/// The mix's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mix {
    /// Bring every voice clip to the same speech loudness first.
    pub normalize: bool,
    /// That loudness (LUFS).
    pub speech: f64,
    /// The whole mix's integrated loudness (LUFS) and true-peak ceiling (dBTP).
    pub target: f64,
    pub ceiling: f64,
    pub duck: Duck,
    /// Points drawn on the Music lane (output seconds), on top of the ducking.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub music: Vec<Point>,
}

impl Default for Mix {
    fn default() -> Self {
        Mix { normalize: true, speech: -18.0, target: -16.0, ceiling: -1.0, duck: Duck::default(), music: Vec::new() }
    }
}

impl Mix {
    pub fn is_default(&self) -> bool {
        *self == Mix::default()
    }
}

/// Points in time order, at most `max`, times and levels clamped to sane ranges.
pub fn tidy(points: &mut Vec<Point>, max: usize) {
    points.retain(|p| p.t.is_finite() && p.db.is_finite());
    for p in points.iter_mut() {
        p.t = p.t.max(0.0);
        p.db = p.db.clamp(-60.0, 12.0);
    }
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    points.dedup_by(|a, b| (a.t - b.t).abs() < 1e-4);
    points.truncate(max);
}
