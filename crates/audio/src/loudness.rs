//! Loudness as people hear it, to ITU-R BS.1770-4 and EBU R128: K-weighting, gated integration, momentary and
//! short-term loudness, and true peak.
//!
//! **K-weighting.** Each channel goes through two biquads: a high shelf of about +4 dB above 1.5 kHz (the head's
//! effect on sound reaching the ear) and a high-pass at 38 Hz (the ear's insensitivity to the lowest notes). The
//! mean square of the filtered signal over a window, summed over the channels, is the loudness
//! $L = -0.691 + 10 \log_{10} \sum_c z_c$ in LUFS (LKFS); a 1 kHz sine at −23 dBFS on both channels of a stereo
//! programme reads −23 LUFS.
//!
//! **Windows.** Momentary loudness is over the last 400 ms, short-term over the last 3 s, both updated every 100 ms.
//! **Integrated** loudness is over the whole programme, from 400 ms blocks overlapping by 75 %, gated twice: blocks
//! below −70 LUFS (silence) are dropped, then those more than 10 LU below the mean of the rest (pauses, room tone),
//! so a narration with long silences reads as loud as its speech.
//!
//! **True peak** is the peak of the signal between its samples: 4× oversampled through a windowed-sinc filter, in
//! dBTP. A sine whose samples miss its crests reads up to 3 dB louder in true peak than in sample peak, and that is
//! what a converter or a lossy encoder later clips.

use crate::Audio;

/// A biquad's coefficients (b0, b1, b2, a1, a2) and its state, run in f64.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// Its gain at frequency `f` for sample rate `rate` (magnitude, linear).
    fn gain(&self, f: f64, rate: f64) -> f64 {
        let w = std::f64::consts::TAU * f / rate;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let num = (self.b[0] + self.b[1] * c1 + self.b[2] * c2, -(self.b[1] * s1 + self.b[2] * s2));
        let den = (1.0 + self.a[0] * c1 + self.a[1] * c2, -(self.a[0] * s1 + self.a[1] * s2));
        ((num.0 * num.0 + num.1 * num.1) / (den.0 * den.0 + den.1 * den.1)).sqrt()
    }
}

/// The two K-weighting stages for sample rate `rate` (BS.1770's filters, designed for any rate).
fn k_filters(rate: f64) -> [Biquad; 2] {
    // stage 1: the high shelf
    let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        z: [0.0; 2],
    };
    // stage 2: the high-pass
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let hp = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: [0.0; 2] };
    [shelf, hp]
}

/// The K-weighting filter's gain in dB at `f` Hz, for sample rate `rate` (for drawing its response).
pub fn k_weighting_db(f: f64, rate: u32) -> f64 {
    let [a, b] = k_filters(f64::from(rate));
    20.0 * (a.gain(f, f64::from(rate)) * b.gain(f, f64::from(rate))).log10()
}

/// LUFS of a mean square (summed over channels).
pub fn lufs(power: f64) -> f64 {
    if power > 0.0 { -0.691 + 10.0 * power.log10() } else { f64::NEG_INFINITY }
}

/// The absolute gate (LUFS) and the relative one (LU below the mean of the blocks above the absolute gate).
pub const ABSOLUTE_GATE: f64 = -70.0;
pub const RELATIVE_GATE: f64 = -10.0;

/// Integrated loudness of 400 ms blocks' powers: gated at −70 LUFS, then 10 LU below their mean (two passes, no
/// allocation: it runs on the audio thread too).
pub fn gated(blocks: &[f64]) -> f64 {
    let abs = 10f64.powf((ABSOLUTE_GATE + 0.691) / 10.0);
    let (mut sum, mut n) = (0.0, 0usize);
    for p in blocks.iter().filter(|p| **p > abs) {
        sum += p;
        n += 1;
    }
    if n == 0 {
        return f64::NEG_INFINITY;
    }
    let rel = sum / n as f64 * 10f64.powf(RELATIVE_GATE / 10.0);
    let (mut sum, mut n) = (0.0, 0usize);
    for p in blocks.iter().filter(|p| **p > abs && **p > rel) {
        sum += p;
        n += 1;
    }
    if n == 0 { f64::NEG_INFINITY } else { lufs(sum / n as f64) }
}

/// A running loudness meter: feed it frames; it keeps momentary, short-term and integrated loudness.
#[derive(Clone, Debug)]
pub struct Meter {
    rate: u32,
    filters: Vec<[Biquad; 2]>,
    /// Frames per 100 ms step, frames into the current step, and the step's sum of squares per channel.
    step: usize,
    filled: usize,
    acc: f64,
    /// The last 30 steps' power (3 s), newest last.
    steps: std::collections::VecDeque<f64>,
    /// Every 400 ms block's power so far (for the integrated loudness).
    pub blocks: Vec<f64>,
}

impl Meter {
    /// A meter for `channels` channels at `rate`.
    pub fn new(rate: u32, channels: usize) -> Meter {
        let rate = rate.max(1);
        Meter {
            rate,
            filters: (0..channels.max(1)).map(|_| k_filters(f64::from(rate))).collect(),
            step: (rate as usize / 10).max(1),
            filled: 0,
            acc: 0.0,
            steps: std::collections::VecDeque::with_capacity(31),
            // ten minutes of blocks reserved: the audio thread rarely grows it
            blocks: Vec::with_capacity(6000),
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Start again (the filters' state and the history cleared).
    pub fn reset(&mut self) {
        *self = Meter::new(self.rate, self.filters.len());
    }

    /// Add one frame (one sample per channel).
    #[inline]
    pub fn push(&mut self, frame: &[f32]) {
        for (f, x) in self.filters.iter_mut().zip(frame) {
            let s = f[0].run(f64::from(*x));
            let y = f[1].run(s);
            self.acc += y * y;
        }
        self.filled += 1;
        if self.filled == self.step {
            let p = self.acc / self.step as f64;
            self.acc = 0.0;
            self.filled = 0;
            if self.steps.len() == 30 {
                self.steps.pop_front();
            }
            self.steps.push_back(p);
            if self.steps.len() >= 4 {
                let n = self.steps.len();
                self.blocks.push(self.steps.range(n - 4..).sum::<f64>() / 4.0);
            }
        }
    }

    /// Add interleaved frames.
    pub fn push_interleaved(&mut self, samples: &[f32]) {
        let c = self.filters.len();
        for f in samples.chunks_exact(c) {
            self.push(f);
        }
    }

    /// Momentary loudness (the last 400 ms), LUFS.
    pub fn momentary(&self) -> f64 {
        let n = self.steps.len();
        if n < 4 {
            return f64::NEG_INFINITY;
        }
        lufs(self.steps.range(n - 4..).sum::<f64>() / 4.0)
    }

    /// Short-term loudness (the last 3 s), LUFS.
    pub fn short_term(&self) -> f64 {
        if self.steps.len() < 30 {
            return f64::NEG_INFINITY;
        }
        lufs(self.steps.iter().sum::<f64>() / 30.0)
    }

    /// Integrated loudness so far, LUFS.
    pub fn integrated(&self) -> f64 {
        gated(&self.blocks)
    }
}

/// A sound's loudness: integrated (LUFS), the loudest momentary and short-term values, and its true peak (dBTP).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    pub integrated: f64,
    pub momentary_max: f64,
    pub short_term_max: f64,
    pub true_peak: f64,
}

/// Measure `audio` (a mono sound counts as one channel, as BS.1770 says).
pub fn measure(audio: &Audio) -> Loudness {
    let mut m = Meter::new(audio.rate, audio.channels.len());
    let (mut mmax, mut smax) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut frame = vec![0.0f32; audio.channels.len()];
    for i in 0..audio.frames() {
        for (c, ch) in audio.channels.iter().enumerate() {
            frame[c] = ch[i];
        }
        m.push(&frame);
        if m.filled == 0 {
            mmax = mmax.max(m.momentary());
            smax = smax.max(m.short_term());
        }
    }
    let tp = audio.channels.iter().map(|c| true_peak(c)).fold(0.0f64, f64::max);
    Loudness { integrated: m.integrated(), momentary_max: mmax, short_term_max: smax, true_peak: 20.0 * tp.max(1e-9).log10() }
}

/// Phases of the 4× oversampling filter, taps per phase.
const OS: usize = 4;
const TAPS: usize = 12;

/// The oversampling filter: a Kaiser-like (Blackman) windowed sinc cut at the original Nyquist, in `OS` phases.
fn oversampler() -> Vec<[f64; TAPS]> {
    let n = OS * TAPS;
    let mut h = vec![0.0f64; n];
    let centre = (n as f64 - 1.0) / 2.0;
    for (i, v) in h.iter_mut().enumerate() {
        let x = (i as f64 - centre) / OS as f64;
        let sinc = if x.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
        let w = 0.42 - 0.5 * (std::f64::consts::TAU * i as f64 / (n as f64 - 1.0)).cos()
            + 0.08 * (2.0 * std::f64::consts::TAU * i as f64 / (n as f64 - 1.0)).cos();
        *v = sinc * w;
    }
    (0..OS)
        .map(|p| {
            let mut taps = [0.0f64; TAPS];
            let mut sum = 0.0;
            for (k, t) in taps.iter_mut().enumerate() {
                *t = h[k * OS + p];
                sum += *t;
            }
            // each phase passes a constant unchanged
            for t in taps.iter_mut() {
                *t /= sum;
            }
            taps
        })
        .collect()
}

/// The true peak of one channel (linear amplitude): the largest of the samples and of their 4× oversampled values.
pub fn true_peak(x: &[f32]) -> f64 {
    let phases = oversampler();
    let mut peak = x.iter().fold(0.0f64, |m, v| m.max(f64::from(v.abs())));
    for i in 0..x.len() {
        for ph in &phases {
            let mut acc = 0.0;
            for (k, t) in ph.iter().enumerate() {
                let j = i as isize + k as isize - (TAPS as isize / 2);
                if j >= 0 && (j as usize) < x.len() {
                    acc += t * f64::from(x[j as usize]);
                }
            }
            peak = peak.max(acc.abs());
        }
    }
    peak
}

/// The gain (dB) that brings a programme of integrated loudness `integrated` to `target` LUFS (0 for silence).
pub fn gain_to(integrated: f64, target: f64) -> f64 {
    if integrated.is_finite() { target - integrated } else { 0.0 }
}

/// Keep interleaved stereo `x` under `ceiling` dBTP with a look-ahead limiter: the gain is lowered 5 ms before a peak
/// that would cross it (the sample peak kept 0.5 dB lower still, for the peaks between samples) and recovers over
/// 80 ms. Returns the deepest gain reduction (dB, ≤ 0; 0: nothing touched).
pub fn limit(x: &mut [f32], rate: u32, ceiling: f64) -> f64 {
    let lim = 10f64.powf((ceiling - 0.5) / 20.0) as f32;
    let n = x.len() / 2;
    let ahead = (0.005 * f64::from(rate)) as usize;
    // the gain each frame needs, then the smallest over the look-ahead window
    let need: Vec<f32> = (0..n).map(|i| (lim / x[2 * i].abs().max(x[2 * i + 1].abs()).max(1e-9)).min(1.0)).collect();
    if need.iter().all(|g| *g >= 1.0) {
        return 0.0;
    }
    let rel = (1.0 - (-1.0 / (0.08 * f64::from(rate))).exp()) as f32;
    let mut window: std::collections::VecDeque<(usize, f32)> = std::collections::VecDeque::new();
    let mut g = 1.0f32;
    let mut deepest = 1.0f32;
    for i in 0..n {
        // the minimum of need[i ..= i + ahead] (a monotonic queue)
        let j = i + ahead;
        if j < n {
            while window.back().is_some_and(|b| b.1 >= need[j]) {
                window.pop_back();
            }
            window.push_back((j, need[j]));
        }
        while window.front().is_some_and(|f| f.0 < i) {
            window.pop_front();
        }
        let want = window.front().map_or(1.0, |f| f.1).min(need[i]);
        // down at once (the look-ahead gave it time), back up slowly
        g = if want < g { want } else { g + (want - g) * rel };
        deepest = deepest.min(g);
        x[2 * i] *= g;
        x[2 * i + 1] *= g;
    }
    20.0 * f64::from(deepest).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stereo 1 kHz sine at `dbfs` for `secs` seconds (EBU Tech 3341's test tone) at 48 kHz.
    fn tone(dbfs: f64, secs: f64) -> Vec<f32> {
        let a = 10f64.powf(dbfs / 20.0);
        (0..(secs * 48_000.0) as usize).map(|i| (a * (std::f64::consts::TAU * 1000.0 * i as f64 / 48_000.0).sin()) as f32).collect()
    }

    fn stereo(parts: &[(f64, f64)]) -> Audio {
        let s: Vec<f32> = parts.iter().flat_map(|(d, t)| tone(*d, *t)).collect();
        Audio::stereo(48_000, s.clone(), s)
    }

    #[test]
    fn the_ebu_tech_3341_test_signals_read_true() {
        // case 1: stereo 1 kHz at −23 dBFS reads −23.0 LUFS (±0.1); case 2: at −33 dBFS, −33.0
        let l = measure(&stereo(&[(-23.0, 20.0)]));
        assert!((l.integrated + 23.0).abs() < 0.1, "{l:?}");
        assert!((l.momentary_max + 23.0).abs() < 0.1 && (l.short_term_max + 23.0).abs() < 0.1, "{l:?}");
        let l = measure(&stereo(&[(-33.0, 20.0)]));
        assert!((l.integrated + 33.0).abs() < 0.1, "{l:?}");
        // case 3: −36 / −23 / −36 dBFS for 10 / 60 / 10 s: the relative gate drops the quiet parts → −23.0
        let l = measure(&stereo(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)]));
        assert!((l.integrated + 23.0).abs() < 0.1, "{l:?}");
        // case 4: −72 / −36 / −23 / −36 / −72 dBFS, 10 / 10 / 60 / 10 / 10 s: the absolute gate too → −23.0
        let l = measure(&stereo(&[(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)]));
        assert!((l.integrated + 23.0).abs() < 0.1, "{l:?}");
        // silence has no loudness
        assert!(measure(&Audio::mono(48_000, vec![0.0; 48_000])).integrated.is_infinite());
    }

    #[test]
    fn k_weighting_lifts_the_highs_and_cuts_the_lows() {
        assert!(k_weighting_db(1000.0, 48_000).abs() < 0.8);
        assert!((k_weighting_db(10_000.0, 48_000) - 4.0).abs() < 0.3);
        assert!(k_weighting_db(20.0, 48_000) < -10.0);
        // the same curve at another rate
        assert!((k_weighting_db(4000.0, 44_100) - k_weighting_db(4000.0, 48_000)).abs() < 0.05);
    }

    #[test]
    fn true_peak_finds_the_crest_between_samples() {
        // a 12 kHz sine at fs/4, sampled 45° off its crests: samples reach 0.707, the wave 1.0
        let x: Vec<f32> = (0..4800).map(|i| (std::f64::consts::FRAC_PI_2 * i as f64 + std::f64::consts::FRAC_PI_4).sin() as f32).collect();
        let sample = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((f64::from(sample) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-3);
        let tp = true_peak(&x);
        assert!(tp > 0.95 && tp < 1.05, "{tp}");
    }

    #[test]
    fn the_limiter_keeps_the_true_peak_under_the_ceiling() {
        // speech-like bursts at a high level: brought to −16 LUFS they would peak above −1 dBTP
        let mut x: Vec<f32> = (0..96_000)
            .flat_map(|i| {
                let t = i as f64 / 48_000.0;
                let v = (0.9 * (std::f64::consts::TAU * 220.0 * t).sin() * ((t * 3.0).fract() < 0.1) as i32 as f64
                    + 0.1 * (std::f64::consts::TAU * 330.0 * t).sin()) as f32;
                [v, v]
            })
            .collect();
        let r = limit(&mut x, 48_000, -1.0);
        assert!(r < -0.5, "{r}");
        let left: Vec<f32> = x.iter().step_by(2).copied().collect();
        assert!(20.0 * true_peak(&left).log10() <= -1.0 + 0.05);
        // quiet audio is left alone
        let mut q = vec![0.1f32; 2000];
        assert_eq!(limit(&mut q, 48_000, -1.0), 0.0);
        assert!(q.iter().all(|v| *v == 0.1));
        assert_eq!(gain_to(-20.0, -16.0), 4.0);
    }
}
