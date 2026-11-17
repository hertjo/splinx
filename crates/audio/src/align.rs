//! Forced alignment: when each word of a known text is spoken in a recording.
//!
//! The neural voice reports its word timing exactly. For the system's voices and for recordings, this finds the
//! words from the sound alone, knowing the text: a light method that runs anywhere, offline, in milliseconds.
//!
//! 1. **Loudness.** The sound is cut into 10 ms frames and each frame's level taken in decibels. The noise floor is a
//!    low percentile of the levels; a frame is speech when it is well above it.
//! 2. **Expected lengths.** Each word is expected to last in proportion to its syllables (vowel groups) and letters,
//!    plus a pause after a comma or a full stop. These shares, scaled to the speech's length, give each word an
//!    expected number of frames $e_i$ (69 ms a letter, 40 ms between words, 100–130 ms after a comma or a full stop:
//!    fitted to the neural voice's exact timing).
//! 3. **Boundaries by dynamic programming.** The word boundaries $b_1 < \dots < b_{K-1}$ minimise
//!    $$\sum_i \lambda \left(\ln \frac{b_{i+1} - b_i}{e_i}\right)^2 + \sum_i \mu\, q(b_i),$$
//!    where $q(f) \in [0, 1]$ is how loud the sound is around frame $f$: a boundary falls in a quiet place, near
//!    where the word's expected length puts it.
//! 4. **Trimming.** Each word starts at its first frame of speech and ends after its last, so pauses belong to no
//!    word.
//!
//! This finds words next to pauses well but places words that run together only by their expected shares.
//!
//! **With a reference** ([`align_to_reference`]) it is far better: the same text read by the neural voice, whose word
//! timing is exact, is matched to the recording frame by frame. Both are turned into log-mel spectra (24 bands,
//! 10 ms frames, each band's mean removed so voice and microphone matter less), and dynamic time warping finds the
//! path through the two that pairs similar frames at the least total distance, never going back in time. Each word
//! boundary of the reference is carried along the path into the recording.

use crate::Audio;

/// A word's start and end, in seconds from the start of the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: f64,
    pub end: f64,
}

/// The weights of length and quietness in the boundaries' cost.
const LAMBDA: f64 = 2.5;
const MU: f64 = 2.0;

/// Frames per second of the loudness curve.
pub const FPS: f64 = 100.0;

/// Syllables of a written word: its vowel groups (at least one); digits count as a syllable and a half each.
pub fn syllables(word: &str) -> f64 {
    let mut n = 0.0f64;
    let mut in_vowel = false;
    let lower = word.to_lowercase();
    for c in lower.chars() {
        if c.is_ascii_digit() {
            n += 1.5;
            in_vowel = false;
            continue;
        }
        let v = "aeiouyáéíóúàèìòùäëïöüâêîôû".contains(c);
        if v && !in_vowel {
            n += 1.0;
        }
        in_vowel = v;
    }
    // a silent final e ("time", "phase")
    if lower.ends_with('e') && n > 1.0 && !lower.ends_with("le") {
        n -= 1.0;
    }
    n.max(1.0)
}

/// A word's expected length and the pause expected after it, in seconds at a neutral pace (fitted to the neural
/// voice's exact timing over 600 words of narration: 69 ms a letter, 40 ms between words, more after a comma or a
/// full stop).
pub fn weight(word: &str) -> (f64, f64) {
    let letters = word.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    let digits = word.chars().filter(|c| c.is_ascii_digit()).count() as f64;
    let w = 0.03 + 0.069 * letters + 0.12 * digits;
    let pause = match word.chars().last() {
        Some('.' | '?' | '!') => 0.13,
        Some(',' | ';' | ':') => 0.10,
        Some('—' | '–') => 0.08,
        _ => 0.04,
    };
    (w, pause)
}

/// The level of each 10 ms frame, in decibels.
pub fn levels(audio: &Audio) -> Vec<f32> {
    let hop = (f64::from(audio.rate) / FPS).max(1.0) as usize;
    let n = audio.frames() / hop;
    (0..n)
        .map(|k| {
            let (a, b) = (k * hop, ((k + 2) * hop).min(audio.frames()));
            let mut sq = 0.0f32;
            for i in a..b {
                let (l, r) = audio.frame(i);
                let m = 0.5 * (l + r);
                sq += m * m;
            }
            crate::db((sq / (b - a).max(1) as f32).sqrt())
        })
        .collect()
}

/// Align `words` (as written, punctuation included) to the speech in `audio`.
pub fn align(audio: &Audio, words: &[&str]) -> Vec<Span> {
    let lv = levels(audio);
    align_levels(&lv, words)
}

/// [`align`] on a loudness curve of 10 ms frames.
pub fn align_levels(lv: &[f32], words: &[&str]) -> Vec<Span> {
    let k = words.len();
    let n = lv.len();
    if k == 0 {
        return Vec::new();
    }
    if n < 2 {
        return vec![Span { start: 0.0, end: 0.0 }; k];
    }
    let mut sorted: Vec<f32> = lv.to_vec();
    sorted.sort_by(f32::total_cmp);
    let pct = |p: f64| sorted[((p * (n - 1) as f64) as usize).min(n - 1)];
    let (floor, top) = (pct(0.08), pct(0.95));
    let range = (top - floor).max(6.0);
    let threshold = floor + 0.3 * range;
    let speech: Vec<bool> = lv.iter().map(|l| *l > threshold).collect();
    let first = speech.iter().position(|s| *s).unwrap_or(0);
    let last = speech.iter().rposition(|s| *s).map_or(n - 1, |l| l + 1);
    // how loud around each frame (0 quiet … 1 loud), over 50 ms: a pause between words is longer than the dip
    // between two syllables
    let q: Vec<f64> = (0..=n)
        .map(|f| {
            let (a, b) = (f.saturating_sub(2), (f + 3).min(n));
            let m = lv[a..b].iter().map(|l| f64::from((l - floor) / range)).sum::<f64>() / (b - a).max(1) as f64;
            m.clamp(0.0, 1.0)
        })
        .collect();
    let units: Vec<(f64, f64)> = words.iter().map(|w| weight(w)).collect();
    let total: f64 = units.iter().enumerate().map(|(i, (w, p))| w + if i + 1 < k { *p } else { 0.0 }).sum::<f64>().max(1e-9);
    let span = (last - first).max(k) as f64;
    let expect: Vec<f64> = units.iter().enumerate().map(|(i, (w, p))| ((w + if i + 1 < k { *p } else { 0.0 }) / total * span).max(2.0)).collect();
    // dynamic programming over the boundary frames, each kept near its expected place
    let (lambda, mu) = (LAMBDA, MU);
    let mut cum = vec![first as f64];
    for e in &expect {
        cum.push(cum.last().copied().unwrap_or(0.0) + e);
    }
    let slack = (0.35 * span).max(25.0);
    let win = |i: usize| -> (usize, usize) {
        let c = cum[i];
        (((c - slack).max(first as f64)) as usize, ((c + slack).min(last as f64)) as usize)
    };
    let mut cost: Vec<Vec<f64>> = Vec::with_capacity(k + 1);
    let mut from: Vec<Vec<usize>> = Vec::with_capacity(k + 1);
    cost.push(vec![0.0]);
    from.push(vec![first]);
    let mut frames: Vec<Vec<usize>> = vec![vec![first]];
    for i in 1..=k {
        let (a, b) = if i == k { (last, last) } else { win(i) };
        let fs: Vec<usize> = (a..=b.max(a)).collect();
        let mut c = vec![f64::INFINITY; fs.len()];
        let mut fr = vec![0usize; fs.len()];
        let prev = &frames[i - 1];
        for (j, &f) in fs.iter().enumerate() {
            let boundary = if i == k { 0.0 } else { mu * q[f] };
            for (pj, &g) in prev.iter().enumerate() {
                if f <= g {
                    continue;
                }
                let len = (f - g) as f64;
                let d = (len / expect[i - 1]).ln();
                let total = cost[i - 1][pj] + lambda * d * d + boundary;
                if total < c[j] {
                    c[j] = total;
                    fr[j] = pj;
                }
            }
        }
        cost.push(c);
        from.push(fr);
        frames.push(fs);
    }
    // back to the boundaries
    let mut bounds = vec![last; k + 1];
    let mut j = 0usize;
    for i in (1..=k).rev() {
        bounds[i] = frames[i].get(j).copied().unwrap_or(last);
        j = from[i].get(j).copied().unwrap_or(0);
    }
    bounds[0] = first;
    // each word from its first frame of speech to its last
    (0..k)
        .map(|i| {
            let (a, b) = (bounds[i], bounds[i + 1].max(bounds[i] + 1).min(n));
            let s = (a..b).find(|f| speech[*f]).unwrap_or(a);
            let e = (a..b).rev().find(|f| speech[*f]).map_or(b, |f| f + 1);
            Span { start: s as f64 / FPS, end: (e.max(s + 1)) as f64 / FPS }
        })
        .collect()
}

/// A radix-2 FFT, in place (`re`, `im` of a power-of-two length).
pub(crate) fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Bands of the log-mel spectrum.
pub const MELS: usize = 24;

/// Log-mel spectra of `audio`, one per 10 ms frame, each band's mean over the sound removed.
pub fn mel_frames(audio: &Audio) -> Vec<[f32; MELS]> {
    let rate = audio.rate.max(8000) as f32;
    let hop = (rate / FPS as f32) as usize;
    let size = if rate > 32_000.0 { 1024 } else { 512 };
    let n = audio.frames() / hop.max(1);
    let mel = |f: f32| 2595.0 * (1.0 + f / 700.0).log10();
    let (lo, hi) = (mel(80.0), mel(7600.0f32.min(rate / 2.0)));
    let edges: Vec<f32> = (0..MELS + 2).map(|i| 700.0 * (10f32.powf((lo + (hi - lo) * i as f32 / (MELS + 1) as f32) / 2595.0) - 1.0)).collect();
    let bin = |f: f32| f * size as f32 / rate;
    let window: Vec<f32> = (0..size).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos()).collect();
    let mut out = Vec::with_capacity(n);
    let (mut re, mut im) = (vec![0.0f32; size], vec![0.0f32; size]);
    for k in 0..n {
        let start = (k * hop) as isize - (size / 2) as isize + hop as isize / 2;
        for i in 0..size {
            let j = start + i as isize;
            let (l, r) = if j < 0 { (0.0, 0.0) } else { audio.frame(j as usize) };
            re[i] = 0.5 * (l + r) * window[i];
            im[i] = 0.0;
        }
        fft(&mut re, &mut im);
        let mut bands = [0.0f32; MELS];
        for (m, band) in bands.iter_mut().enumerate() {
            let (a, c, b) = (bin(edges[m]), bin(edges[m + 1]), bin(edges[m + 2]));
            let mut e = 0.0;
            for f in (a.floor() as usize)..=(b.ceil() as usize).min(size / 2) {
                let x = f as f32;
                let w = if x < c { (x - a) / (c - a).max(1e-6) } else { (b - x) / (b - c).max(1e-6) };
                if w > 0.0 {
                    e += w * (re[f] * re[f] + im[f] * im[f]);
                }
            }
            *band = (e + 1e-8).ln();
        }
        out.push(bands);
    }
    // each band's mean removed (cepstral mean normalisation, in the mel domain)
    if !out.is_empty() {
        for m in 0..MELS {
            let mean = out.iter().map(|f| f[m]).sum::<f32>() / out.len() as f32;
            out.iter_mut().for_each(|f| f[m] -= mean);
        }
    }
    out
}

/// Dynamic time warping: for each frame of `a`, the frame of `b` the cheapest monotonic path pairs it with.
pub fn dtw(a: &[[f32; MELS]], b: &[[f32; MELS]]) -> Vec<usize> {
    let (n, m) = (a.len(), b.len());
    if n == 0 || m == 0 {
        return vec![0; n];
    }
    let dist = |i: usize, j: usize| -> f32 { a[i].iter().zip(&b[j]).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt() };
    // a band around the diagonal keeps it linear in the length (wide enough for a pace off by half)
    let band = ((n.max(m) as f32) * 0.35) as usize + 30;
    let inf = f32::INFINITY;
    let mut cost = vec![inf; n * m];
    let mut step = vec![0u8; n * m];
    for i in 0..n {
        let centre = i * m / n;
        let (lo, hi) = (centre.saturating_sub(band), (centre + band).min(m - 1));
        for j in lo..=hi {
            let d = dist(i, j);
            let (c, s) = if i == 0 && j == 0 {
                (d, 0)
            } else {
                let diag = if i > 0 && j > 0 { cost[(i - 1) * m + j - 1] } else { inf };
                let up = if i > 0 { cost[(i - 1) * m + j] } else { inf };
                let left = if j > 0 { cost[i * m + j - 1] } else { inf };
                if diag <= up && diag <= left {
                    (diag + d, 0)
                } else if up <= left {
                    (up + d * 1.2, 1)
                } else {
                    (left + d * 1.2, 2)
                }
            };
            cost[i * m + j] = c;
            step[i * m + j] = s;
        }
    }
    let mut map = vec![0usize; n];
    let (mut i, mut j) = (n - 1, m - 1);
    loop {
        map[i] = map[i].max(j);
        if i == 0 && j == 0 {
            break;
        }
        match step[i * m + j] {
            0 if i > 0 && j > 0 => {
                i -= 1;
                j -= 1;
            }
            1 if i > 0 => i -= 1,
            _ if j > 0 => j -= 1,
            _ => i -= 1,
        }
        if i == 0 && j == 0 {
            map[0] = 0;
            break;
        }
    }
    map
}

/// Align a recording to a `reference` reading of the same words whose spans are known: each reference boundary is
/// carried into the recording along the dynamic time warping path of their log-mel spectra.
pub fn align_to_reference(audio: &Audio, reference: &Audio, reference_words: &[Span]) -> Vec<Span> {
    let (a, b) = (mel_frames(reference), mel_frames(audio));
    if a.is_empty() || b.is_empty() {
        return reference_words.to_vec();
    }
    let map = dtw(&a, &b);
    let at = |t: f64| -> f64 {
        let f = ((t * FPS).round() as usize).min(map.len() - 1);
        map[f] as f64 / FPS
    };
    reference_words.iter().map(|w| Span { start: at(w.start), end: at(w.end).max(at(w.start) + 0.01) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic speech: each word a run of syllables (a voiced buzz with an envelope), quiet gaps after punctuation,
    /// short dips between words; returns the sound and each word's true span.
    pub(crate) fn speechlike(words: &[&str], seed: u64) -> (Audio, Vec<Span>) {
        let rate = 16_000.0;
        let mut x = seed.wrapping_add(7);
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % 10_000) as f64 / 10_000.0
        };
        let mut out: Vec<f32> = vec![0.0; 4000];
        let mut spans = Vec::new();
        for w in words {
            let start = out.len() as f64 / rate;
            for _ in 0..syllables(w) as usize {
                let d = 0.13 + 0.08 * rnd();
                let n = (d * rate) as usize;
                for i in 0..n {
                    let t = i as f64 / rate;
                    let env = (std::f64::consts::PI * t / d).sin().powf(0.6);
                    let f0 = 110.0 + 30.0 * rnd();
                    let v = (std::f64::consts::TAU * f0 * t).sin() * 0.5 + (rnd() - 0.5) * 0.25;
                    out.push((v * env * 0.6) as f32);
                }
            }
            spans.push(Span { start, end: out.len() as f64 / rate });
            let gap = match w.chars().last() {
                Some('.') => 0.35,
                Some(',') => 0.18,
                _ => 0.02 + 0.05 * rnd(),
            };
            let g = (gap * rate) as usize;
            out.extend((0..g).map(|_| ((rnd() - 0.5) * 0.004) as f32));
        }
        out.extend(std::iter::repeat_n(0.0, 3000));
        (Audio::mono(16_000, out), spans)
    }

    #[test]
    fn syllables_and_weights_read_the_words() {
        assert_eq!(syllables("lambda"), 2.0);
        assert_eq!(syllables("time"), 1.0);
        assert_eq!(syllables("diffusion"), 3.0);
        assert_eq!(syllables("5730"), 6.0);
        assert!(weight("there,").1 > weight("there").1 && weight("there.").1 > weight("there,").1);
    }

    #[test]
    fn words_are_found_within_tens_of_milliseconds() {
        let text = "So what does the forward process actually do, to these points? It drifts towards the origin, and gets a random kick.";
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut errs = Vec::new();
        for seed in 0..6 {
            let (a, truth) = speechlike(&words, seed);
            let got = align(&a, &words);
            assert_eq!(got.len(), words.len());
            for (g, t) in got.iter().zip(&truth) {
                errs.push((g.start - t.start).abs());
            }
            assert!(got.windows(2).all(|w| w[0].start <= w[1].start && w[0].end <= w[1].start + 1e-9), "in order, apart");
        }
        let mean = errs.iter().sum::<f64>() / errs.len() as f64;
        let p90 = {
            let mut e = errs.clone();
            e.sort_by(f64::total_cmp);
            e[(e.len() * 9) / 10]
        };
        eprintln!("align: mean start error {:.0} ms, 90th percentile {:.0} ms over {} words", mean * 1000.0, p90 * 1000.0, errs.len());
        assert!(mean < 0.06, "mean {mean}");
    }

    #[test]
    fn a_reference_reading_carries_its_word_times_across() {
        // the same words, the recording 30 % slower with longer gaps: the reference's spans land on the recording's
        let words: Vec<&str> = "the curve appears on lambda, and then it flattens out.".split_whitespace().collect();
        let (reference, rspans) = speechlike(&words, 3);
        let slow: Vec<f32> = crate::resample::cubic(&reference.channels[0], 10_000, 13_000);
        let rec = Audio::mono(16_000, slow);
        let truth: Vec<Span> = rspans.iter().map(|s| Span { start: s.start * 1.3, end: s.end * 1.3 }).collect();
        let got = align_to_reference(&rec, &reference, &rspans);
        let mean = got.iter().zip(&truth).map(|(g, t)| (g.start - t.start).abs()).sum::<f64>() / truth.len() as f64;
        assert!(mean < 0.03, "mean start error {mean}");
    }

    #[test]
    fn silence_and_nothing_to_align_are_handled() {
        assert!(align(&Audio::mono(16_000, vec![0.0; 8000]), &[]).is_empty());
        let s = align(&Audio::mono(16_000, vec![0.0; 8000]), &["a", "b"]);
        assert_eq!(s.len(), 2);
        assert!(align(&Audio::mono(16_000, vec![]), &["a"]).len() == 1);
    }
}
