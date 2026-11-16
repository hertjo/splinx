//! Changing a sound's sample rate: cubic (Catmull-Rom) interpolation between the four samples around each new one.
//!
//! Every clip is resampled once, when it is loaded, to the output's rate, so the mixer only adds samples. Cubic
//! interpolation keeps speech and music clean where linear interpolation dulls the highs and adds a faint buzz.

/// `samples` at `from` per second, at `to` per second.
pub fn cubic(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 || samples.is_empty() {
        return samples.to_vec();
    }
    let n = (samples.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    let step = f64::from(from) / f64::from(to);
    let last = samples.len() as isize - 1;
    let at = |i: isize| samples.get(i.clamp(0, last) as usize).copied().unwrap_or(0.0);
    (0..n)
        .map(|i| {
            let x = i as f64 * step;
            let k = x.floor() as isize;
            let t = (x - k as f64) as f32;
            let (p0, p1, p2, p3) = (at(k - 1), at(k), at(k + 1), at(k + 2));
            // Catmull-Rom through p1 and p2
            let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
            let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let c = -0.5 * p0 + 0.5 * p2;
            ((a * t + b) * t + c) * t + p1
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sine_survives_resampling() {
        // 440 Hz at 22 050 Hz, resampled to 48 000 Hz: still 440 Hz, within a hair of the true wave
        let (from, to, f) = (22_050u32, 48_000u32, 440.0f64);
        let x: Vec<f32> = (0..22_050).map(|i| (std::f64::consts::TAU * f * i as f64 / f64::from(from)).sin() as f32).collect();
        let y = cubic(&x, from, to);
        assert_eq!(y.len(), 48_000);
        let worst =
            (100..y.len() - 100).map(|i| (y[i] as f64 - (std::f64::consts::TAU * f * i as f64 / f64::from(to)).sin()).abs()).fold(0.0, f64::max);
        assert!(worst < 2e-3, "{worst}");
        assert_eq!(cubic(&x, 48_000, 48_000), x);
        assert!(cubic(&[], 1, 2).is_empty());
    }
}
