//! A small library of sound effects, synthesised (no recordings, no licences): a whoosh, a soft impact, a chime, a
//! riser, a click and a tick, each a few lines of signal processing at any sample rate. They are made quiet and
//! short on purpose, to sit under narration.

use crate::Audio;

/// The effects: (id, label, what it is for).
pub const LIBRARY: &[(&str, &str, &str)] = &[
    ("whoosh", "Whoosh", "a transition: something sweeps across"),
    ("impact", "Soft impact", "a title or a result lands"),
    ("chime", "Chime", "a step is done, a point is made"),
    ("riser", "Riser", "tension before a reveal"),
    ("click", "Click", "a button, a switch, a count"),
    ("tick", "Tick", "a clock, steps in a sequence"),
];

/// An effect's length in seconds (without making it).
pub fn seconds(id: &str) -> Option<f64> {
    Some(match id {
        "whoosh" => 0.9,
        "impact" => 1.2,
        "chime" => 2.2,
        "riser" => 2.5,
        "click" => 0.06,
        "tick" => 0.05,
        _ => return None,
    })
}

/// A small, repeatable noise source.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 2_000_001) as f64 / 1_000_000.0 - 1.0
    }
}

/// A state-variable band-pass: (low, band) after one step at cutoff `f` (Hz) and damping `q` (0.1 … 2).
fn svf(state: &mut (f64, f64), x: f64, f: f64, q: f64, rate: f64) -> f64 {
    let k = 2.0 * (std::f64::consts::PI * (f / rate).min(0.24)).sin();
    state.0 += k * state.1;
    let high = x - state.0 - q * state.1;
    state.1 += k * high;
    state.1
}

/// Effect `id` at `rate` (stereo), or none for an unknown id.
pub fn make(id: &str, rate: u32) -> Option<Audio> {
    let r = f64::from(rate.max(8000));
    let tau = std::f64::consts::TAU;
    let n = |s: f64| (s * r) as usize;
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let (mut l, mut rr) = (Vec::new(), Vec::new());
    match id {
        "whoosh" => {
            // band-passed noise sweeping up then down, panned left to right
            let len = n(0.9);
            let mut s = (0.0, 0.0);
            for i in 0..len {
                let t = i as f64 / len as f64;
                let env = (std::f64::consts::PI * t).sin().powf(1.6);
                let f = 300.0 + 2600.0 * (std::f64::consts::PI * t).sin().powi(2);
                let v = svf(&mut s, noise.next(), f, 0.6, r) * env * 0.5;
                l.push((v * (1.0 - 0.6 * t)) as f32);
                rr.push((v * (0.4 + 0.6 * t)) as f32);
            }
        }
        "impact" => {
            // a low sine falling in pitch, with a short soft noise thud
            let len = n(1.2);
            let mut s = (0.0, 0.0);
            let mut phase = 0.0;
            for i in 0..len {
                let t = i as f64 / r;
                let f = 55.0 + 60.0 * (-t * 18.0).exp();
                phase += tau * f / r;
                let body = phase.sin() * (-t * 4.0).exp() * (t / 0.004).min(1.0);
                let thud = svf(&mut s, noise.next(), 400.0, 1.2, r) * (-t * 30.0).exp();
                let v = (0.55 * body + 0.25 * thud) as f32;
                l.push(v);
                rr.push(v);
            }
        }
        "chime" => {
            // a bell-like chord: inharmonic partials with their own decays
            let len = n(2.2);
            let parts = [(880.0, 1.0, 2.2), (1318.5, 0.5, 2.8), (1760.0, 0.35, 3.6), (2637.0, 0.18, 5.0), (3520.0, 0.08, 7.0)];
            for i in 0..len {
                let t = i as f64 / r;
                let v: f64 = parts.iter().map(|(f, a, d)| a * (tau * f * t).sin() * (-t * d).exp()).sum::<f64>() * (t / 0.002).min(1.0) * 0.22;
                l.push(v as f32);
                rr.push((v * 0.92) as f32);
            }
        }
        "riser" => {
            // noise and a tone rising together, swelling to the end, then cut with a short fade
            let len = n(2.5);
            let mut s = (0.0, 0.0);
            let mut phase = 0.0;
            for i in 0..len {
                let t = i as f64 / len as f64;
                let env = t.powf(2.2) * ((1.0 - t) / 0.02).min(1.0);
                let f = 200.0 * 8f64.powf(t);
                phase += tau * f / r;
                let v = (svf(&mut s, noise.next(), f * 2.0, 0.8, r) * 0.6 + phase.sin() * 0.25) * env * 0.5;
                l.push(v as f32);
                rr.push(v as f32);
            }
        }
        "click" => {
            let len = n(0.06);
            let mut s = (0.0, 0.0);
            for i in 0..len {
                let t = i as f64 / r;
                let v = (svf(&mut s, noise.next(), 3500.0, 0.4, r) * (-t * 300.0).exp() * 0.6 + (tau * 1800.0 * t).sin() * (-t * 200.0).exp() * 0.3)
                    as f32;
                l.push(v);
                rr.push(v);
            }
        }
        "tick" => {
            let len = n(0.05);
            for i in 0..len {
                let t = i as f64 / r;
                let v = ((tau * 2400.0 * t).sin() * (-t * 260.0).exp() * 0.35) as f32;
                l.push(v);
                rr.push(v);
            }
        }
        _ => return None,
    }
    Some(Audio::stereo(rate, l, rr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_made_short_and_below_full_scale() {
        for (id, _, _) in LIBRARY {
            let a = make(id, 48_000).unwrap_or_default();
            assert!(a.seconds() > 0.03 && a.seconds() < 3.0, "{id}");
            assert!((seconds(id).unwrap_or(0.0) - a.seconds()).abs() < 1e-3, "{id}");
            let peak = a.channels.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak < 0.9, "{id}: {peak}");
            // the same every time
            assert_eq!(make(id, 48_000), Some(a));
        }
        assert!(make("kazoo", 48_000).is_none());
    }
}
