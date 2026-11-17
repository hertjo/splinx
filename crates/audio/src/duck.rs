//! Ducking: the music turned down while the voice speaks, from the narration itself (a side-chain).
//!
//! The narration's level is read every 10 ms ([`activity`]). Where it rises above a threshold the voice is
//! speaking; pauses shorter than `hold` between words count as speech too, so the bed doesn't bob up between
//! words. The target gain is the duck's `depth` below the bed under speech, 0 dB elsewhere. That target moves
//! `lookahead` earlier (the bed starts down just before the first syllable, as a mixer's hand would) and is
//! followed by a one-pole in decibels: down with the `attack` time constant, back up with the slower `release`.

use std::sync::Arc;

use crate::Audio;
use crate::mix::Envelope;

/// How the bed ducks under the voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    /// dB under the bed's level while the voice speaks.
    pub depth: f32,
    /// Seconds to go down and to come back up (time constants).
    pub attack: f64,
    pub release: f64,
    /// Seconds before speech the bed starts down.
    pub lookahead: f64,
    /// Pauses shorter than this (s) are still speech.
    pub hold: f64,
    /// The voice's level that counts as speech (dBFS).
    pub threshold: f32,
}

impl Default for Duck {
    fn default() -> Self {
        Duck { depth: 8.0, attack: 0.08, release: 0.45, lookahead: 0.15, hold: 0.35, threshold: -45.0 }
    }
}

/// Control steps a second.
pub const RATE: u32 = 100;

/// A sound's level (dBFS RMS of both channels) every 10 ms.
pub fn activity(audio: &Audio) -> Vec<f32> {
    let step = (audio.rate / RATE).max(1) as usize;
    (0..audio.frames().div_ceil(step))
        .map(|k| {
            let (a, b) = (k * step, ((k + 1) * step).min(audio.frames()));
            let mut sq = 0.0f64;
            for i in a..b {
                let (l, r) = audio.frame(i);
                sq += 0.5 * f64::from(l * l + r * r);
            }
            crate::db(((sq / (b - a).max(1) as f64).sqrt()) as f32)
        })
        .collect()
}

/// Where speech is, as 10 ms steps from timeline frame 0 (`rate`: the program's): `spans` are clips of the
/// narration as (start frame, their [`activity`], their gain).
pub fn speech(spans: &[(i64, Arc<Vec<f32>>, f32)], rate: u32, steps: usize, d: &Duck) -> Vec<bool> {
    let per = i64::from((rate / RATE).max(1));
    let mut on = vec![false; steps];
    for (start, act, gain) in spans {
        let g = crate::db(*gain);
        let k0 = (*start).div_euclid(per);
        for (j, lvl) in act.iter().enumerate() {
            let k = k0 + j as i64;
            if k >= 0 && (k as usize) < steps && lvl + g > d.threshold {
                on[k as usize] = true;
            }
        }
    }
    // short pauses are speech
    let hold = (d.hold * f64::from(RATE)) as usize;
    let mut last: Option<usize> = None;
    for k in 0..steps {
        if on[k] {
            if let Some(l) = last
                && k - l <= hold
            {
                on[l..k].iter_mut().for_each(|v| *v = true);
            }
            last = Some(k);
        }
    }
    on
}

/// The bed's gain (dB) every 10 ms for speech `on`: the target moved `lookahead` earlier, followed by attack and
/// release.
pub fn gain_db(on: &[bool], d: &Duck) -> Vec<f32> {
    let ahead = (d.lookahead * f64::from(RATE)).round() as usize;
    let n = on.len();
    let target = |k: usize| if on.get(k + ahead).copied().unwrap_or(false) || on.get(k).copied().unwrap_or(false) { -d.depth } else { 0.0 };
    let coef = |tau: f64| (1.0 - (-1.0 / (tau.max(1e-3) * f64::from(RATE))).exp()) as f32;
    let (a, r) = (coef(d.attack), coef(d.release));
    let mut g = 0.0f32;
    (0..n)
        .map(|k| {
            let t = target(k);
            g += (t - g) * if t < g { a } else { r };
            g
        })
        .collect()
}

/// The bed's ducking as an envelope over `frames` frames at `rate`.
pub fn envelope(spans: &[(i64, Arc<Vec<f32>>, f32)], rate: u32, frames: u64, d: &Duck) -> Envelope {
    let steps = (frames as usize).div_ceil((rate / RATE).max(1) as usize) + 1;
    let db = gain_db(&speech(spans, rate, steps, d), d);
    Envelope { start: 0, step: (rate / RATE).max(1), gains: db.into_iter().map(crate::amplitude).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bed_ducks_just_before_speech_and_comes_back_after() {
        let d = Duck::default();
        // speech from 1.0 s to 2.0 s, a 0.2 s pause, then to 3.0 s; silence to 6 s
        let mut on = vec![false; 600];
        on[100..200].iter_mut().for_each(|v| *v = true);
        on[220..300].iter_mut().for_each(|v| *v = true);
        let spans: Vec<(i64, Arc<Vec<f32>>, f32)> = vec![(0, Arc::new(on.iter().map(|o| if *o { -20.0 } else { -80.0 }).collect()), 1.0)];
        let s = speech(&spans, 48_000, 600, &d);
        assert!(s[100..300].iter().all(|v| *v), "the short pause is held");
        let g = gain_db(&s, &d);
        // before the look-ahead: no change; at the first word: well down; through the words: at the depth
        assert!(g[80].abs() < 0.05);
        assert!(g[100] < -d.depth * 0.75, "{}", g[100]);
        assert!((g[250] + d.depth).abs() < 0.05);
        // after speech: back up with the release, a half-life of 0.45 s · ln 2
        assert!(g[310] < -d.depth * 0.7 && g[300 + 45] > -d.depth * 0.4 && g[300 + 45] < -d.depth * 0.3, "{}", g[345]);
        assert!(g[599].abs() < 0.05);
        // down faster than up
        let down = g.iter().position(|v| *v < -d.depth / 2.0).unwrap_or(0);
        let up = (300..600).find(|k| g[*k] > -d.depth / 2.0).unwrap_or(0);
        assert!((100 - down) < up - 300, "{down} {up}");
        // as an envelope on the program's frames
        let e = envelope(&spans, 48_000, 600 * 480, &d);
        assert!((crate::db(e.at(250 * 480)) + d.depth).abs() < 0.1);
        assert!((e.at(0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn activity_reads_the_level_every_10_ms() {
        let a = Audio::mono(48_000, (0..48_000).map(|i| if i < 24_000 { 0.5 } else { 0.0 }).collect());
        let act = activity(&a);
        assert_eq!(act.len(), 100);
        assert!((act[10] - crate::db(0.5)).abs() < 0.01 && act[90] < -100.0);
    }
}
