//! The mix: every clip of the timeline added at its place, sample-accurately, with each track's level.
//!
//! A [`Program`] is what plays: clips at the output's rate, each on a [`Track`] (narration, sound, music), placed by
//! the timeline frame where it starts. [`Program::render`] adds the clips that overlap a block of frames into a
//! stereo buffer; a clip's frame $j$ lands on timeline frame $\text{start} + j$ exactly, so a click put at 1.5 s is
//! heard at sample $1.5 \cdot f_s$ and nowhere else. Each track's gain (its level, 0 when muted, or when another
//! track is soloed) moves linearly across a block when it changes, so turning a level never clicks.

use std::sync::Arc;

use crate::Audio;

/// The audio tracks of the timeline (captions have no sound).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Track {
    Narration = 0,
    Sound = 1,
    Music = 2,
}

impl Track {
    pub const ALL: [Track; 3] = [Track::Narration, Track::Sound, Track::Music];

    pub fn index(self) -> usize {
        self as usize
    }

    /// `narration`, `sound`, `music`.
    pub fn id(self) -> &'static str {
        match self {
            Track::Narration => "narration",
            Track::Sound => "sound",
            Track::Music => "music",
        }
    }

    pub fn parse(s: &str) -> Option<Track> {
        Track::ALL.into_iter().find(|t| t.id().eq_ignore_ascii_case(s))
    }
}

/// A sound placed on the timeline.
#[derive(Clone, Debug)]
pub struct Clip {
    pub track: Track,
    /// At the program's rate.
    pub audio: Arc<Audio>,
    /// The timeline frame where it starts (before 0: it began before the timeline does).
    pub start: i64,
    /// The first frame of `audio` played (what `start` plays).
    pub offset: usize,
    /// Frames played.
    pub len: usize,
    /// Its own volume (1: as recorded).
    pub gain: f32,
}

impl Clip {
    /// The timeline frame after its last.
    pub fn end(&self) -> i64 {
        self.start.saturating_add(self.len as i64)
    }
}

/// What plays: the clips, in start order, at `rate` frames per second, `end` frames long.
#[derive(Clone, Debug, Default)]
pub struct Program {
    pub rate: u32,
    pub clips: Vec<Clip>,
    /// The timeline's length in frames (playback stops or loops there).
    pub end: u64,
}

/// Each track's gain: its level, or 0 when it is muted or another track is soloed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackMix {
    pub level: [f32; 3],
    pub mute: [bool; 3],
    pub solo: [bool; 3],
}

impl Default for TrackMix {
    fn default() -> Self {
        TrackMix { level: [1.0; 3], mute: [false; 3], solo: [false; 3] }
    }
}

impl TrackMix {
    /// The gain each track plays at.
    pub fn gains(&self) -> [f32; 3] {
        let soloing = self.solo.iter().any(|s| *s);
        let mut g = [0.0; 3];
        for (i, out) in g.iter_mut().enumerate() {
            let heard = if soloing { self.solo[i] } else { !self.mute[i] };
            let level = self.level[i];
            *out = if heard && level.is_finite() { level.clamp(0.0, 4.0) } else { 0.0 };
        }
        g
    }
}

impl Program {
    pub fn new(rate: u32, mut clips: Vec<Clip>, end: u64) -> Program {
        clips.retain(|c| c.len > 0 && c.gain.is_finite());
        clips.sort_by_key(|c| c.start);
        Program { rate, clips, end }
    }

    /// Seconds to frames at this program's rate.
    pub fn frames(&self, seconds: f64) -> i64 {
        if seconds.is_finite() { (seconds * f64::from(self.rate)).round() as i64 } else { 0 }
    }

    /// Add the mix of frames `at..at + n` into `out` (stereo, interleaved; `n = out.len() / 2`), each track's gain
    /// moving from `from[i]` at the block's first frame to `to[i]` at its last.
    pub fn render(&self, at: i64, out: &mut [f32], from: [f32; 3], to: [f32; 3]) {
        let n = out.len() / 2;
        if n == 0 {
            return;
        }
        let block_end = at.saturating_add(n as i64);
        let step = 1.0 / n as f32;
        for c in &self.clips {
            if c.start >= block_end {
                // clips are in start order: none later overlaps
                break;
            }
            let end = c.end();
            if end <= at {
                continue;
            }
            let t = c.track.index();
            let (g0, g1) = (from[t] * c.gain, to[t] * c.gain);
            if g0 == 0.0 && g1 == 0.0 {
                continue;
            }
            let lo = c.start.max(at);
            let hi = end.min(block_end);
            for frame in lo..hi {
                let i = (frame - at) as usize;
                let j = c.offset + (frame - c.start) as usize;
                let (l, r) = c.audio.frame(j);
                let g = g0 + (g1 - g0) * (i as f32 * step);
                if let Some(o) = out.get_mut(2 * i..2 * i + 2) {
                    o[0] += l * g;
                    o[1] += r * g;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(len: usize) -> Arc<Audio> {
        let mut v = vec![0.0; len];
        v[0] = 1.0;
        Arc::new(Audio::mono(48_000, v))
    }

    fn mix(p: &Program, at: i64, n: usize, g: [f32; 3]) -> Vec<f32> {
        let mut out = vec![0.0; 2 * n];
        p.render(at, &mut out, g, g);
        out
    }

    #[test]
    fn clips_land_on_their_exact_sample() {
        // a click on each track at 1.5 s, 2 s + 7 samples and 0.25 s
        let p = Program::new(
            48_000,
            vec![
                Clip { track: Track::Narration, audio: click(100), start: 72_000, offset: 0, len: 100, gain: 1.0 },
                Clip { track: Track::Sound, audio: click(100), start: 96_007, offset: 0, len: 100, gain: 0.5 },
                Clip { track: Track::Music, audio: click(100), start: 12_000, offset: 0, len: 100, gain: 1.0 },
            ],
            200_000,
        );
        // rendered in odd blocks, the clicks are where they belong, and nothing else is
        let mut all = vec![];
        let mut at = 0i64;
        while at < 110_000 {
            let n = 997.min((110_000 - at) as usize);
            all.extend(mix(&p, at, n, [1.0; 3]));
            at += n as i64;
        }
        let hits: Vec<(usize, f32)> = all.chunks(2).enumerate().filter(|(_, s)| s[0] != 0.0).map(|(i, s)| (i, s[0])).collect();
        assert_eq!(hits, vec![(12_000, 1.0), (72_000, 1.0), (96_007, 0.5)]);
    }

    #[test]
    fn offsets_and_lengths_trim_the_sound() {
        let ramp = Arc::new(Audio::mono(48_000, (0..10).map(|i| i as f32 / 10.0).collect()));
        let p = Program::new(48_000, vec![Clip { track: Track::Sound, audio: ramp, start: 5, offset: 3, len: 4, gain: 1.0 }], 100);
        let out = mix(&p, 0, 12, [1.0; 3]);
        let left: Vec<f32> = out.chunks(2).map(|s| s[0]).collect();
        assert_eq!(left, vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.3, 0.4, 0.5, 0.6, 0.0, 0.0, 0.0]);
        // a clip begun before the timeline
        let early = Program::new(48_000, vec![Clip { track: Track::Sound, audio: click(4), start: -2, offset: 0, len: 4, gain: 1.0 }], 10);
        assert!(mix(&early, 0, 4, [1.0; 3]).iter().all(|s| *s == 0.0), "its click was before 0");
    }

    #[test]
    fn levels_mute_and_solo() {
        let one = |t| Clip { track: t, audio: Arc::new(Audio::mono(48_000, vec![1.0; 8])), start: 0, offset: 0, len: 8, gain: 1.0 };
        let p = Program::new(48_000, Track::ALL.map(one).to_vec(), 8);
        let mut m = TrackMix { level: [0.5, 0.25, 1.0], ..Default::default() };
        assert_eq!(mix(&p, 0, 1, m.gains())[0], 1.75);
        m.mute[2] = true;
        assert_eq!(mix(&p, 0, 1, m.gains())[0], 0.75);
        m.solo[1] = true;
        assert_eq!(m.gains(), [0.0, 0.25, 0.0], "solo wins over everything else");
        m.solo[2] = true;
        assert_eq!(m.gains(), [0.0, 0.25, 1.0], "a soloed track plays even when muted");
        // a level change ramps across the block instead of jumping
        let mut out = vec![0.0; 16];
        p.render(0, &mut out, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let l: Vec<f32> = out.chunks(2).map(|s| s[0]).collect();
        assert!(l.windows(2).all(|w| w[1] > w[0]) && l[0] == 0.0, "{l:?}");
    }
}
