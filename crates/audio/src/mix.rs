//! The mix: every clip of the timeline added at its place, sample-accurately, with each track's level.
//!
//! A [`Program`] is what plays: clips at the output's rate, each on a [`Track`] (narration, sound, music), placed by
//! the timeline frame where it starts. [`Program::render`] adds the clips that overlap a block of frames into a
//! stereo buffer; a clip's frame $j$ lands on timeline frame $\text{start} + j$ exactly, so a click put at 1.5 s is
//! heard at sample $1.5 \cdot f_s$ and nowhere else. Each track's gain (its level, 0 when muted, or when another
//! track is soloed) moves linearly across a block when it changes, so turning a level never clicks.
//!
//! A clip may fade in and out over its first and last frames on an equal-power curve, $\sin(\tfrac{\pi}{2} u)$:
//! two copies of a music bed overlapping by a crossfade, one fading out while the other fades in, keep the bed's
//! loudness through the seam ($\sin^2 + \cos^2 = 1$), and the bed fades out at the video's end.
//!
//! Gains that move over time are [`Envelope`]s, sampled curves read with linear interpolation: a clip's own volume
//! envelope (points drawn on it), and one per track over the whole timeline (the music's, its ducking under the
//! voice and the points drawn on its lane, multiplied). The program's `master` gain scales everything (the loudness
//! target), so what plays is what the export writes.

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
    /// Frames it fades in over from its start, and out over to its end (equal-power).
    pub fade_in: usize,
    pub fade_out: usize,
    /// Its volume envelope, in frames from its start (none: flat).
    pub volume: Option<Arc<Envelope>>,
}

/// A gain curve: `gains[k]` at frame `start + k * step`, straight lines between, held flat before and after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Envelope {
    pub start: i64,
    pub step: u32,
    pub gains: Vec<f32>,
}

impl Envelope {
    /// Its gain at `frame`.
    #[inline]
    pub fn at(&self, frame: i64) -> f32 {
        let n = self.gains.len();
        if n == 0 {
            return 1.0;
        }
        let x = (frame - self.start) as f64 / f64::from(self.step.max(1));
        if x <= 0.0 {
            return self.gains[0];
        }
        let k = x as usize;
        if k + 1 >= n {
            return self.gains[n - 1];
        }
        let t = (x - k as f64) as f32;
        self.gains[k] + (self.gains[k + 1] - self.gains[k]) * t
    }

    /// From points `(frame, decibels)` in time order, sampled every `step` frames over `start .. end`, the decibels
    /// joined by straight lines (a fade drawn as a line in dB sounds even).
    pub fn from_points(points: &[(i64, f32)], start: i64, end: i64, step: u32) -> Envelope {
        let step = step.max(1);
        let n = ((end - start).max(0) as u64 / u64::from(step)) as usize + 2;
        let db_at = |f: i64| -> f32 {
            match points {
                [] => 0.0,
                [p] => p.1,
                _ => {
                    if f <= points[0].0 {
                        return points[0].1;
                    }
                    let i = points.partition_point(|p| p.0 <= f);
                    if i >= points.len() {
                        return points[points.len() - 1].1;
                    }
                    let (a, b) = (points[i - 1], points[i]);
                    let t = (f - a.0) as f32 / (b.0 - a.0).max(1) as f32;
                    a.1 + (b.1 - a.1) * t
                }
            }
        };
        Envelope { start, step, gains: (0..n).map(|k| crate::amplitude(db_at(start + (k as i64) * i64::from(step)))).collect() }
    }

    /// This envelope times `other` (both sampled on this one's grid).
    pub fn times(&self, other: &Envelope) -> Envelope {
        Envelope {
            start: self.start,
            step: self.step,
            gains: self.gains.iter().enumerate().map(|(k, g)| g * other.at(self.start + k as i64 * i64::from(self.step))).collect(),
        }
    }
}

impl Clip {
    /// A clip without fades.
    pub fn new(track: Track, audio: Arc<Audio>, start: i64, offset: usize, len: usize, gain: f32) -> Clip {
        Clip { track, audio, start, offset, len, gain, fade_in: 0, fade_out: 0, volume: None }
    }

    /// Its fade envelope at its frame `j` (0 … len).
    pub fn envelope(&self, j: usize) -> f32 {
        let mut e = 1.0f32;
        if j < self.fade_in {
            e *= (std::f32::consts::FRAC_PI_2 * j as f32 / self.fade_in as f32).sin();
        }
        let left = self.len.saturating_sub(j + 1);
        if left < self.fade_out {
            e *= (std::f32::consts::FRAC_PI_2 * left as f32 / self.fade_out as f32).sin();
        }
        e
    }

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
    /// Each track's gain over the timeline (narration, sound, music; none: flat).
    pub tracks: [Option<Arc<Envelope>>; 3],
    /// The gain of everything (the loudness target's).
    pub master: f32,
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
        Program { rate, clips, end, tracks: [None, None, None], master: 1.0 }
    }

    /// An empty program at `rate`.
    pub fn empty(rate: u32) -> Program {
        Program::new(rate, Vec::new(), 0)
    }

    /// Render frames `from .. from + n` of each track on its own (stereo interleaved, each at its gain in `gains`
    /// — the track's level, 0 when muted — and the master applied): the stems, which add up to the mix.
    pub fn stems(&self, from: i64, n: usize, gains: [f32; 3]) -> [Vec<f32>; 3] {
        let mut out = [vec![0.0; 2 * n], vec![0.0; 2 * n], vec![0.0; 2 * n]];
        for (t, o) in out.iter_mut().enumerate() {
            let mut g = [0.0f32; 3];
            g[t] = gains[t];
            for (k, chunk) in o.chunks_mut(2 * 4096).enumerate() {
                self.render(from + (k * 4096) as i64, chunk, g, g);
            }
        }
        out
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
            let fades = c.fade_in > 0 || c.fade_out > 0;
            let track_env = self.tracks[t].as_deref();
            for frame in lo..hi {
                let i = (frame - at) as usize;
                let k = (frame - c.start) as usize;
                let j = c.offset + k;
                let (l, r) = c.audio.frame(j);
                let mut g = (g0 + (g1 - g0) * (i as f32 * step)) * self.master;
                if fades {
                    g *= c.envelope(k);
                }
                if let Some(v) = &c.volume {
                    g *= v.at(k as i64);
                }
                if let Some(e) = track_env {
                    g *= e.at(frame);
                }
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
                Clip::new(Track::Narration, click(100), 72_000, 0, 100, 1.0),
                Clip::new(Track::Sound, click(100), 96_007, 0, 100, 0.5),
                Clip::new(Track::Music, click(100), 12_000, 0, 100, 1.0),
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
        let p = Program::new(48_000, vec![Clip::new(Track::Sound, ramp, 5, 3, 4, 1.0)], 100);
        let out = mix(&p, 0, 12, [1.0; 3]);
        let left: Vec<f32> = out.chunks(2).map(|s| s[0]).collect();
        assert_eq!(left, vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.3, 0.4, 0.5, 0.6, 0.0, 0.0, 0.0]);
        // a clip begun before the timeline
        let early = Program::new(48_000, vec![Clip::new(Track::Sound, click(4), -2, 0, 4, 1.0)], 10);
        assert!(mix(&early, 0, 4, [1.0; 3]).iter().all(|s| *s == 0.0), "its click was before 0");
    }

    #[test]
    fn levels_mute_and_solo() {
        let one = |t| Clip::new(t, Arc::new(Audio::mono(48_000, vec![1.0; 8])), 0, 0, 8, 1.0);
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

    #[test]
    fn a_crossfade_keeps_the_loudness_through_the_seam() {
        // two copies of a steady tone overlapping by 100 frames, one fading out while the other fades in
        let tone = Arc::new(Audio::mono(48_000, vec![0.5; 400]));
        let a = Clip { fade_out: 100, ..Clip::new(Track::Music, tone.clone(), 0, 0, 400, 1.0) };
        let b = Clip { fade_in: 100, ..Clip::new(Track::Music, tone, 300, 0, 400, 1.0) };
        assert_eq!(a.envelope(0), 1.0);
        assert!(a.envelope(399).abs() < 1e-6 && b.envelope(0).abs() < 1e-6);
        let p = Program::new(48_000, vec![a.clone(), b.clone()], 700);
        let out = mix(&p, 0, 700, [1.0; 3]);
        // power is kept: e_a² + e_b² = 1 at every frame of the seam
        for f in 300..400 {
            let (ea, eb) = (a.envelope(f), b.envelope(f - 300));
            assert!((ea * ea + eb * eb - 1.0).abs() < 0.02, "frame {f}: {ea} {eb}");
            assert!(out[2 * f] > 0.45 && out[2 * f] < 0.75, "frame {f}: {}", out[2 * f]);
        }
    }

    #[test]
    fn envelopes_shape_the_gain_and_stems_add_up_to_the_mix() {
        // a −12 dB dip drawn from frame 100 to 200 and back by 300
        let e = Envelope::from_points(&[(100, 0.0), (200, -12.0), (300, 0.0)], 0, 400, 10);
        assert!((e.at(0) - 1.0).abs() < 1e-6 && (e.at(200) - crate::amplitude(-12.0)).abs() < 1e-4);
        assert!((e.at(150) - crate::amplitude(-6.0)).abs() < 1e-3, "{}", e.at(150));
        assert_eq!(e.at(10_000), 1.0);
        let flat = Arc::new(Audio::mono(48_000, vec![0.5; 400]));
        let mut c = Clip::new(Track::Music, flat.clone(), 0, 0, 400, 1.0);
        c.volume = Some(Arc::new(e.clone()));
        let mut p = Program::new(48_000, vec![c, Clip::new(Track::Narration, flat, 0, 0, 400, 1.0)], 400);
        p.tracks[2] = Some(Arc::new(Envelope::from_points(&[(0, -6.0)], 0, 400, 10)));
        p.master = 0.5;
        let out = mix(&p, 0, 400, [1.0; 3]);
        let music = 0.5 * crate::amplitude(-6.0) * crate::amplitude(-12.0) * 0.5;
        assert!((out[400] - (music + 0.25)).abs() < 1e-3, "{}", out[400]);
        let stems = p.stems(0, 400, [1.0; 3]);
        for i in 0..800 {
            let sum = stems[0][i] + stems[1][i] + stems[2][i];
            assert!((sum - out[i]).abs() < 1e-6);
        }
    }
}
