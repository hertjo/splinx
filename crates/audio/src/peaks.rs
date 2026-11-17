//! Waveform peaks at every zoom: a pyramid of min/max/RMS summaries computed once per sound.
//!
//! Level 0 cuts the sound into buckets of [`BASE`] frames and keeps each bucket's lowest and highest sample and the
//! mean of its squared samples (over both channels). Each next level merges pairs of buckets of the level below, so
//! level $k$ has buckets of $B \cdot 2^k$ frames and the pyramid holds about twice as many buckets as level 0: for
//! ten minutes at 48 kHz, 9 000 buckets per minute at level 0 and 1.1 MB in all.
//!
//! A pixel column of a waveform covers $s$ frames ($s$ = frames per pixel at the zoom shown). [`Peaks::column`] reads
//! the level whose buckets are the largest not wider than $s$, so a column merges two or three buckets whatever the
//! zoom; zoomed in past [`BASE`] frames a pixel, it reads the samples themselves. Drawing a waveform therefore costs
//! time in proportion to the pixels drawn, not to the length of the sound.

use crate::Audio;

/// Frames per bucket at level 0.
pub const BASE: usize = 32;

/// One bucket's summary: the lowest and highest sample and the mean square (RMS²) over its frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bucket {
    pub min: f32,
    pub max: f32,
    /// Mean of the squared samples.
    pub sq: f32,
}

impl Bucket {
    pub const EMPTY: Bucket = Bucket { min: 0.0, max: 0.0, sq: 0.0 };

    /// Root mean square.
    pub fn rms(&self) -> f32 {
        self.sq.max(0.0).sqrt()
    }

    /// The largest absolute sample.
    pub fn peak(&self) -> f32 {
        self.max.abs().max(self.min.abs())
    }

    fn merge(a: Bucket, b: Bucket, wa: f32, wb: f32) -> Bucket {
        let w = (wa + wb).max(f32::MIN_POSITIVE);
        Bucket { min: a.min.min(b.min), max: a.max.max(b.max), sq: (a.sq * wa + b.sq * wb) / w }
    }
}

/// The pyramid of a sound's buckets.
#[derive(Clone, Debug, Default)]
pub struct Peaks {
    /// Frames of the sound.
    pub frames: usize,
    /// `levels[k]` has buckets of `BASE << k` frames.
    pub levels: Vec<Vec<Bucket>>,
}

impl Peaks {
    /// Summarise `audio`.
    pub fn new(audio: &Audio) -> Peaks {
        let frames = audio.frames();
        let mut base = Vec::with_capacity(frames.div_ceil(BASE));
        let ch = audio.channels.len().max(1) as f32;
        let mut i = 0;
        while i < frames {
            let end = (i + BASE).min(frames);
            let (mut lo, mut hi, mut sq) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
            for c in &audio.channels {
                for &s in c.get(i..end).unwrap_or_default() {
                    lo = lo.min(s);
                    hi = hi.max(s);
                    sq += s * s;
                }
            }
            let n = ((end - i) as f32 * ch).max(1.0);
            base.push(Bucket { min: if lo.is_finite() { lo } else { 0.0 }, max: if hi.is_finite() { hi } else { 0.0 }, sq: sq / n });
            i = end;
        }
        let mut levels = vec![base];
        while levels.last().is_some_and(|l| l.len() > 1) {
            let Some(prev) = levels.last() else { break };
            let next: Vec<Bucket> = prev
                .chunks(2)
                .map(|p| match p {
                    [a, b] => Bucket::merge(*a, *b, 1.0, 1.0),
                    [a] => *a,
                    _ => Bucket::EMPTY,
                })
                .collect();
            levels.push(next);
        }
        Peaks { frames, levels }
    }

    /// The sound's peak (largest absolute sample), from the pyramid's top level (one bucket: no scan).
    pub fn peak(&self) -> f32 {
        self.levels.last().and_then(|l| l.first()).map_or(0.0, Bucket::peak)
    }

    /// Buckets held in all levels.
    pub fn buckets(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }

    /// The summary of frames `from..to` (fractional frames; clamped to the sound), read from the coarsest level
    /// fine enough, or from the samples of `audio` when the span is shorter than a bucket.
    pub fn column(&self, audio: &Audio, from: f64, to: f64) -> Bucket {
        let n = self.frames as f64;
        let (a, b) = (from.clamp(0.0, n), to.clamp(0.0, n));
        if b.partial_cmp(&a) != Some(std::cmp::Ordering::Greater) {
            return Bucket::EMPTY;
        }
        let span = b - a;
        if span < BASE as f64 {
            // zoomed in: the samples themselves (at most BASE frames a column)
            let (i0, i1) = (a.floor() as usize, (b.ceil() as usize).max(a.floor() as usize + 1).min(self.frames));
            let (mut lo, mut hi, mut sq, mut k) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32, 0.0f32);
            for c in &audio.channels {
                for &s in c.get(i0..i1).unwrap_or_default() {
                    lo = lo.min(s);
                    hi = hi.max(s);
                    sq += s * s;
                    k += 1.0;
                }
            }
            if k == 0.0 {
                return Bucket::EMPTY;
            }
            return Bucket { min: lo, max: hi, sq: sq / k };
        }
        // the coarsest level whose buckets are no wider than the span
        let level = ((span / BASE as f64).log2().floor().max(0.0) as usize).min(self.levels.len().saturating_sub(1));
        let size = (BASE << level) as f64;
        let Some(buckets) = self.levels.get(level) else { return Bucket::EMPTY };
        let i0 = (a / size).floor() as usize;
        let i1 = ((b / size).ceil() as usize).max(i0 + 1).min(buckets.len());
        let mut out: Option<Bucket> = None;
        for bk in buckets.get(i0..i1).unwrap_or_default() {
            out = Some(match out {
                Some(o) => Bucket::merge(o, *bk, 1.0, 1.0),
                None => *bk,
            });
        }
        out.unwrap_or(Bucket::EMPTY)
    }

    /// `n` columns of `per` frames each from frame `start`, appended to `out`.
    pub fn columns(&self, audio: &Audio, start: f64, per: f64, n: usize, out: &mut Vec<Bucket>) {
        out.reserve(n);
        for k in 0..n {
            let a = start + k as f64 * per;
            out.push(self.column(audio, a, a + per));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, seed: u64) -> Vec<f32> {
        let mut x = seed;
        (0..n)
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let r = (x % 20_000) as f32 / 10_000.0 - 1.0;
                r * (0.2 + 0.8 * ((i as f32 / 5000.0).sin().abs()))
            })
            .collect()
    }

    fn brute(audio: &Audio, a: usize, b: usize) -> (f32, f32, f32) {
        let (mut lo, mut hi, mut sq, mut k) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f64, 0usize);
        for c in &audio.channels {
            for &s in &c[a..b] {
                lo = lo.min(s);
                hi = hi.max(s);
                sq += f64::from(s * s);
                k += 1;
            }
        }
        (lo, hi, (sq / k as f64) as f32)
    }

    #[test]
    fn the_pyramid_halves_each_level() {
        let a = Audio::stereo(48_000, noise(100_000, 3), noise(100_000, 9));
        let p = Peaks::new(&a);
        assert_eq!(p.levels[0].len(), 100_000usize.div_ceil(BASE));
        for w in p.levels.windows(2) {
            assert_eq!(w[1].len(), w[0].len().div_ceil(2));
        }
        assert_eq!(p.levels.last().unwrap().len(), 1);
        assert!(p.buckets() < 2 * p.levels[0].len() + p.levels.len());
        let (lo, hi, _) = brute(&a, 0, 100_000);
        assert_eq!((p.levels.last().unwrap()[0].min, p.levels.last().unwrap()[0].max), (lo, hi));
        assert_eq!(p.peak(), lo.abs().max(hi.abs()));
    }

    #[test]
    fn aligned_columns_are_exact_and_others_never_miss_a_peak() {
        let a = Audio::stereo(48_000, noise(65_536, 1), noise(65_536, 2));
        let p = Peaks::new(&a);
        // aligned: exactly the samples' min, max and mean square, at every zoom
        for per in [32usize, 64, 256, 1024, 4096] {
            for k in 0..(65_536 / per).min(40) {
                let c = p.column(&a, (k * per) as f64, ((k + 1) * per) as f64);
                let (lo, hi, sq) = brute(&a, k * per, (k + 1) * per);
                assert_eq!((c.min, c.max), (lo, hi), "per {per}, column {k}");
                assert!((c.sq - sq).abs() < 1e-4 * sq.max(1e-3), "per {per}: {} vs {sq}", c.sq);
            }
        }
        // anywhere: the column covers its frames (its peaks are at least the true ones)
        for (from, per) in [(17.3, 50.0), (999.0, 333.3), (12.5, 7.0), (40_000.7, 2_500.2)] {
            let c = p.column(&a, from, from + per);
            let (lo, hi, _) = brute(&a, from.floor() as usize, ((from + per).ceil() as usize).min(65_536));
            assert!(c.min <= lo && c.max >= hi, "{from} + {per}");
        }
        // outside the sound: silence
        assert_eq!(p.column(&a, 70_000.0, 80_000.0), Bucket::EMPTY);
        assert_eq!(p.column(&a, 5.0, 5.0), Bucket::EMPTY);
    }

    /// Ten minutes of narration drawn across 2 000 pixel columns at four zooms: a few milliseconds each
    /// (the time a frame of the app can spend; `cargo test --release -- --nocapture` prints them).
    #[test]
    fn a_ten_minute_waveform_draws_fast_at_any_zoom() {
        let rate = 48_000usize;
        let a = Audio::mono(rate as u32, noise(rate * 600, 7));
        let t0 = std::time::Instant::now();
        let p = Peaks::new(&a);
        let build = t0.elapsed();
        let mut out = Vec::new();
        for spp in [24_000.0, 1_200.0, 48.0, 4.0] {
            out.clear();
            let t = std::time::Instant::now();
            p.columns(&a, 1_000_000.0, spp, 2_000, &mut out);
            let took = t.elapsed();
            eprintln!("peaks: 2000 columns at {spp} frames/px in {took:?} (pyramid built in {build:?}, {} buckets)", p.buckets());
            assert!(took.as_millis() < 200, "{took:?}");
            assert_eq!(out.len(), 2_000);
        }
    }
}
