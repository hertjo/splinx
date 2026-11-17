//! Cleaning up a recorded take, without touching the file: the same steps run each time the take is loaded, from
//! the parameters kept with it ([`Clean`]).
//!
//! 1. **High-pass** (about 80 Hz, 12 dB an octave): rumble, handling noise and desk thumps lie below the voice.
//! 2. **Plosive softening**: a "p" or "b" puffs air into the microphone, a burst below 100 Hz far louder than the
//!    voice there; where the low band jumps well above its usual level it is turned down for that moment.
//! 3. **De-click**: a lone sample far off its neighbours (a mouth click, a digital tick) is replaced by the line
//!    through them.
//! 4. **Noise reduction** by spectral gating. The take's quietest half second is taken as the noise: its average
//!    power in each frequency band of a short-time Fourier transform (1024 samples, 75 % overlap). Each band of
//!    each moment is then turned down by how little it rises above that noise, as a Wiener-like gain
//!    $g = \max(g_{\min}, 1 - \alpha N_k / |X_k|^2)$, never below a floor (−6 to −24 dB by the strength). Noise
//!    reduction sounds "watery" when single bands flicker on and off; here the gain is smoothed across neighbouring
//!    bands and released slowly over time, so what is left of the noise stays steady and quiet.
//! 5. **Trim**: the silence before the first word and after the last is cut, keeping a margin, from a level
//!    threshold between the take's noise floor and its speech.

use crate::align::fft;

/// How a take is cleaned (each step on or off; all off: the take as recorded).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clean {
    pub highpass: bool,
    /// Its corner (Hz).
    pub highpass_hz: f64,
    pub plosives: bool,
    pub declick: bool,
    pub denoise: bool,
    /// 0 … 1: how far noise is turned down (a floor of −6 dB at 0, −24 dB at 1) and how hard.
    pub strength: f64,
    pub trim: bool,
    /// Seconds of the silence kept before the first word and after the last.
    pub margin: f64,
}

impl Default for Clean {
    fn default() -> Self {
        Clean { highpass: true, highpass_hz: 80.0, plosives: false, declick: false, denoise: false, strength: 0.5, trim: true, margin: 0.15 }
    }
}

impl Clean {
    /// Nothing to do.
    pub fn off() -> Clean {
        Clean { highpass: false, plosives: false, declick: false, denoise: false, trim: false, ..Clean::default() }
    }
}

/// A cleaned take: its samples and where it was trimmed (seconds of the original kept: from, to).
#[derive(Clone, Debug, PartialEq)]
pub struct Cleaned {
    pub samples: Vec<f32>,
    pub kept: (f64, f64),
}

/// Clean mono `x` at `rate` with `c`.
pub fn clean(x: &[f32], rate: u32, c: &Clean) -> Cleaned {
    let mut y = x.to_vec();
    if c.highpass {
        highpass(&mut y, rate, c.highpass_hz);
    }
    if c.plosives {
        soften_plosives(&mut y, rate);
    }
    if c.declick {
        declick(&mut y);
    }
    if c.denoise {
        y = denoise(&y, rate, c.strength);
    }
    let len = y.len() as f64 / f64::from(rate.max(1));
    let (a, b) = if c.trim { trim_range(&y, rate, c.margin) } else { (0.0, len) };
    let (i, j) = ((a * f64::from(rate)) as usize, ((b * f64::from(rate)) as usize).min(y.len()));
    Cleaned { samples: y[i.min(j)..j].to_vec(), kept: (a, b) }
}

/// A second-order Butterworth high-pass at `hz` (the cookbook's), in place.
pub fn highpass(x: &mut [f32], rate: u32, hz: f64) {
    let w = std::f64::consts::TAU * hz / f64::from(rate.max(1));
    let (s, c) = w.sin_cos();
    let alpha = s / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
    let a0 = 1.0 + alpha;
    let b = [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0];
    let a = [-2.0 * c / a0, (1.0 - alpha) / a0];
    let (mut z1, mut z2) = (0.0f64, 0.0f64);
    for v in x.iter_mut() {
        let xi = f64::from(*v);
        let y = b[0] * xi + z1;
        z1 = b[1] * xi - a[0] * y + z2;
        z2 = b[2] * xi - a[1] * y;
        *v = y as f32;
    }
}

/// A one-pole low-pass at `hz` of `x` (a copy).
fn lowpass(x: &[f32], rate: u32, hz: f64) -> Vec<f32> {
    let k = 1.0 - (-std::f64::consts::TAU * hz / f64::from(rate.max(1))).exp();
    let mut s = 0.0f64;
    // twice (forwards, backwards): no phase shift, 12 dB an octave
    let mut y: Vec<f32> = x
        .iter()
        .map(|v| {
            s += k * (f64::from(*v) - s);
            s as f32
        })
        .collect();
    s = 0.0;
    for v in y.iter_mut().rev() {
        s += k * (f64::from(*v) - s);
        *v = s as f32;
    }
    y
}

/// Each `win`-sample stretch's RMS.
fn frame_rms(x: &[f32], win: usize) -> Vec<f64> {
    x.chunks(win.max(1)).map(|c| (c.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / c.len() as f64).sqrt()).collect()
}

/// Turn down bursts of the band below 100 Hz that jump far above its usual level (plosives).
pub fn soften_plosives(x: &mut [f32], rate: u32) {
    let low = lowpass(x, rate, 100.0);
    let win = (rate as usize / 100).max(1);
    let lr = frame_rms(&low, win);
    let mut sorted: Vec<f64> = lr.iter().copied().filter(|v| *v > 1e-6).collect();
    if sorted.is_empty() {
        return;
    }
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[sorted.len() * 3 / 4];
    for (k, chunk) in x.chunks_mut(win).enumerate() {
        let r = lr[k];
        if r > 2.5 * usual {
            // down to the usual level over the frame
            let g = (usual / r) as f32;
            for (i, v) in chunk.iter_mut().enumerate() {
                let l = low[k * win + i];
                *v -= l * (1.0 - g);
            }
        }
    }
}

/// Replace samples far from both neighbours (a click) by the line through them.
pub fn declick(x: &mut [f32]) {
    if x.len() < 5 {
        return;
    }
    // the typical sample-to-sample change, over 1024-sample stretches
    for start in (0..x.len()).step_by(1024) {
        let end = (start + 1024).min(x.len());
        let mut d: Vec<f32> = (start.max(1)..end).map(|i| (x[i] - x[i - 1]).abs()).collect();
        if d.is_empty() {
            continue;
        }
        d.sort_by(f32::total_cmp);
        let typical = d[d.len() / 2].max(1e-5);
        for i in start.max(2)..end.min(x.len() - 2) {
            let guess = 0.5 * (x[i - 1] + x[i + 1]);
            let off = (x[i] - guess).abs();
            if off > 12.0 * typical && off > 3.0 * (x[i + 1] - x[i - 1]).abs() {
                x[i] = guess;
            }
        }
    }
}

/// The STFT's size and hop.
pub const FFT: usize = 1024;
pub const HOP: usize = 256;

/// Spectral gating with a noise profile from the quietest half second; `strength` 0 … 1.
pub fn denoise(x: &[f32], rate: u32, strength: f64) -> Vec<f32> {
    let n = x.len();
    if n < FFT * 2 {
        return x.to_vec();
    }
    let strength = strength.clamp(0.0, 1.0);
    // √Hann analysis and synthesis windows (their product sums to a constant at a quarter hop)
    let win: Vec<f32> = (0..FFT).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / FFT as f64).cos()).sqrt() as f32).collect();
    let frames = (n + FFT) / HOP;
    let at = |k: usize, i: usize| -> f32 {
        let j = (k * HOP + i) as isize - FFT as isize / 2;
        if j >= 0 && (j as usize) < n { x[j as usize] } else { 0.0 }
    };
    let bins = FFT / 2 + 1;
    // every frame's spectrum
    let mut spec: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(frames);
    for k in 0..frames {
        let mut re: Vec<f32> = (0..FFT).map(|i| at(k, i) * win[i]).collect();
        let mut im = vec![0.0f32; FFT];
        fft(&mut re, &mut im);
        spec.push((re, im));
    }
    // the noise: the quietest half second's frames
    let span = ((0.5 * f64::from(rate)) as usize / HOP).max(1).min(frames);
    let energy: Vec<f64> = spec.iter().map(|(re, im)| (0..bins).map(|b| f64::from(re[b] * re[b] + im[b] * im[b])).sum()).collect();
    let mut best = (f64::INFINITY, 0usize);
    let mut run: f64 = energy[..span].iter().sum();
    for s in 0..=frames - span {
        if s > 0 {
            run += energy[s + span - 1] - energy[s - 1];
        }
        // skip the zero padding at the very ends
        if s >= 2 && s + span + 2 <= frames && run < best.0 {
            best = (run, s);
        }
    }
    let s0 = best.1;
    let mut noise = vec![0.0f64; bins];
    for (re, im) in &spec[s0..s0 + span] {
        for b in 0..bins {
            noise[b] += f64::from(re[b] * re[b] + im[b] * im[b]) / span as f64;
        }
    }
    let over = 1.0 + 2.0 * strength;
    let floor = 10f64.powf(-(6.0 + 18.0 * strength) / 20.0);
    let release = 0.85f64;
    // the release starts from the first frame's own gain (not from 1: the room tone at the very start is gated too)
    let mut prev: Option<Vec<f64>> = None;
    let mut out = vec![0.0f32; n + FFT];
    for (k, (re, im)) in spec.iter_mut().enumerate() {
        let raw: Vec<f64> = (0..bins)
            .map(|b| {
                let p = f64::from(re[b] * re[b] + im[b] * im[b]).max(1e-20);
                (1.0 - over * noise[b] / p).max(floor)
            })
            .collect();
        // smoothed across ±2 bands, then released slowly over time (no flicker, no "water")
        let prev = prev.get_or_insert_with(|| {
            (0..bins)
                .map(|b| {
                    let lo = b.saturating_sub(2);
                    let hi = (b + 2).min(bins - 1);
                    raw[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64
                })
                .collect()
        });
        for b in 0..bins {
            let lo = b.saturating_sub(2);
            let hi = (b + 2).min(bins - 1);
            let g = raw[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
            let g = g.max(prev[b] * release).min(1.0);
            prev[b] = g;
            let gf = g as f32;
            re[b] *= gf;
            im[b] *= gf;
            if b > 0 && b < FFT / 2 {
                re[FFT - b] *= gf;
                im[FFT - b] *= gf;
            }
        }
        // inverse: conj, forward, conj, / n
        for v in im.iter_mut() {
            *v = -*v;
        }
        fft(re, im);
        for i in 0..FFT {
            let j = k * HOP + i;
            if let Some(o) = out.get_mut(j) {
                *o += re[i] / FFT as f32 * win[i];
            }
        }
    }
    // √Hann² at a quarter hop sums to 2: undo it, and drop the half frame of padding
    let norm = HOP as f32 * 2.0 / FFT as f32;
    (0..n).map(|i| out[i + FFT / 2] * norm).collect()
}

/// Where speech starts and ends in `x` (seconds), with `margin` kept around it: 10 ms frames above a threshold
/// between the noise floor and the speech level.
pub fn trim_range(x: &[f32], rate: u32, margin: f64) -> (f64, f64) {
    let win = (rate as usize / 100).max(1);
    let len = x.len() as f64 / f64::from(rate.max(1));
    let db: Vec<f64> = frame_rms(x, win).into_iter().map(|r| 20.0 * r.max(1e-9).log10()).collect();
    if db.is_empty() {
        return (0.0, len);
    }
    let mut s = db.clone();
    s.sort_by(f64::total_cmp);
    let (quiet, loud) = (s[s.len() / 10], s[s.len() * 95 / 100]);
    if loud - quiet < 10.0 {
        // no clear speech above the noise: keep it all
        return (0.0, len);
    }
    let thr = (quiet + 8.0).max(loud - 40.0).min(loud - 6.0);
    let first = db.iter().position(|d| *d > thr).unwrap_or(0);
    let last = db.iter().rposition(|d| *d > thr).unwrap_or(db.len() - 1);
    let t = |k: usize| k as f64 * win as f64 / f64::from(rate);
    ((t(first) - margin).max(0.0), (t(last + 1) + margin).min(len))
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: u32 = 48_000;

    /// Speech-like: voiced bursts (a 140 Hz tone with harmonics) with pauses, `secs` long, after `lead` of silence.
    fn speechy(secs: f64, lead: f64) -> Vec<f32> {
        let n = ((secs + 2.0 * lead) * f64::from(R)) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(R) - lead;
                if !(0.0..secs).contains(&t) {
                    return 0.0;
                }
                let syl = ((t * 4.0).fract() < 0.7) as i32 as f64 * (std::f64::consts::PI * (t * 4.0).fract() / 0.7).sin();
                let v: f64 = (1..8).map(|h| (std::f64::consts::TAU * 140.0 * h as f64 * t).sin() / h as f64).sum();
                (0.3 * syl * v) as f32
            })
            .collect()
    }

    fn noise(n: usize, amp: f32, seed: u64) -> Vec<f32> {
        let mut s = seed | 1;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                amp * ((s % 20_001) as f32 / 10_000.0 - 1.0)
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    }

    #[test]
    fn denoise_leaves_clean_speech_alone_and_quiets_the_noise() {
        // clean speech: the gate barely touches it (the difference 30 dB below the speech)
        let x = speechy(3.0, 0.6);
        let y = denoise(&x, R, 0.6);
        assert_eq!(x.len(), y.len());
        let diff: Vec<f32> = x.iter().zip(&y).map(|(a, b)| a - b).collect();
        let speech = rms(&x[(0.6 * 48_000.0) as usize..(3.6 * 48_000.0) as usize]);
        let err = rms(&diff[(0.6 * 48_000.0) as usize..(3.6 * 48_000.0) as usize]);
        assert!(20.0 * (err / speech).log10() < -30.0, "{}", 20.0 * (err / speech).log10());
        // a noisy take: the noise in the pauses drops by more than 10 dB, the speech stays within 1.5 dB
        let hiss = noise(x.len(), 0.01, 7);
        let noisy: Vec<f32> = x.iter().zip(&hiss).map(|(a, b)| a + b).collect();
        let y = denoise(&noisy, R, 0.6);
        let pause = |v: &[f32]| rms(&v[(0.05 * 48_000.0) as usize..(0.5 * 48_000.0) as usize]);
        assert!(20.0 * (pause(&y) / pause(&noisy)).log10() < -10.0, "{}", 20.0 * (pause(&y) / pause(&noisy)).log10());
        let mid = |v: &[f32]| rms(&v[(1.0 * 48_000.0) as usize..(3.0 * 48_000.0) as usize]);
        assert!((20.0 * (mid(&y) / mid(&noisy)).log10()).abs() < 1.5);
    }

    #[test]
    fn noise_reduction_then_trim_still_cuts_the_room_tone_at_the_start() {
        let mut x = speechy(2.0, 1.0);
        let hiss = noise(x.len(), 0.004, 11);
        x.iter_mut().zip(&hiss).for_each(|(a, b)| *a += b);
        let c = clean(&x, R, &Clean { denoise: true, ..Clean::default() });
        assert!(c.kept.0 > 0.7, "{:?}", c.kept);
    }

    #[test]
    fn trimming_keeps_the_speech_and_a_margin() {
        let mut x = speechy(2.0, 1.0);
        let hiss = noise(x.len(), 0.002, 3);
        x.iter_mut().zip(&hiss).for_each(|(a, b)| *a += b);
        let (a, b) = trim_range(&x, R, 0.15);
        assert!((a - 0.85).abs() < 0.03, "{a}");
        // the last syllable ends at 1.0 + 1.75 + 0.7/4 ≈ 2.925 s
        assert!((b - (1.0 + 1.925 + 0.15)).abs() < 0.05, "{b}");
        let c = clean(&x, R, &Clean { highpass: false, ..Clean::default() });
        assert!((c.samples.len() as f64 / 48_000.0 - (b - a)).abs() < 0.01);
        // nothing but noise: kept whole
        assert_eq!(trim_range(&hiss, R, 0.15), (0.0, hiss.len() as f64 / 48_000.0));
    }

    #[test]
    fn the_high_pass_takes_out_rumble_and_keeps_the_voice() {
        let tone = |f: f64| (0..48_000).map(|i| (std::f64::consts::TAU * f * i as f64 / 48_000.0).sin() as f32).collect::<Vec<_>>();
        let mut low = tone(30.0);
        highpass(&mut low, R, 80.0);
        assert!(rms(&low[24_000..]) < 0.15 * std::f64::consts::FRAC_1_SQRT_2);
        let mut voice = tone(300.0);
        highpass(&mut voice, R, 80.0);
        assert!((rms(&voice[24_000..]) / std::f64::consts::FRAC_1_SQRT_2 - 1.0).abs() < 0.05);
    }

    #[test]
    fn clicks_and_plosives_are_softened() {
        let mut x = speechy(1.0, 0.1);
        let i = 30_000;
        let before = x[i];
        x[i] += 0.8;
        declick(&mut x);
        assert!((x[i] - before).abs() < 0.05, "{} vs {before}", x[i]);
        // a 40 Hz thump in the middle of speech is turned down
        let mut y = speechy(2.0, 0.0);
        for k in 0..4800 {
            y[48_000 + k] += 0.9 * (std::f64::consts::TAU * 40.0 * k as f64 / 48_000.0).sin() as f32;
        }
        let thump = rms(&lowpass(&y[48_000..52_800], R, 150.0));
        soften_plosives(&mut y, R);
        assert!(rms(&lowpass(&y[48_000..52_800], R, 150.0)) < 0.5 * thump);
    }
}
