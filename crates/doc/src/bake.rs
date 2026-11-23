//! Baking: a property's value sampled over time and written back as few linear keys as stay within a tolerance.
//!
//! An expression, a dense run of keys or a value timeline sampled from a script becomes editable keys this way.
//! The samples are reduced by the Ramer–Douglas–Peucker scheme in the (time, value) plane, measuring the error
//! vertically (in the property's own units, at the sample's own time), since that is what linear keys reproduce:
//! a run of samples is replaced by its end points when every sample in between lies within the tolerance of the
//! straight line joining them, and split at the worst sample otherwise. The kept samples are a subset of the
//! given ones, so the result passes exactly through them, and every sample lies within the tolerance of the keys.

use crate::animation::Prop;

/// The default tolerance for `prop`, in its stored units: 0.25 pt for positions, depths and widths, 0.25° for
/// rotations, 0.5 % for scales, opacity and how far along a path; 0.25 for any other number.
pub fn default_tolerance(prop: &Prop) -> f64 {
    match prop {
        Prop::X | Prop::Y | Prop::Z | Prop::StrokeWidth => 0.25,
        Prop::Rotation => 0.25,
        Prop::Scale | Prop::ScaleX | Prop::ScaleY | Prop::Opacity => 0.005,
        Prop::Along => 0.5,
        _ => 0.25,
    }
}

/// The indices of the samples `(t, v)` (in time order) to keep as linear keys so that every sample lies within
/// `tol` of them; always the first and the last.
pub fn reduce(samples: &[(f64, f64)], tol: f64) -> Vec<usize> {
    let n = samples.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let tol = tol.max(0.0);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (ta, va) = samples[a];
        let (tb, vb) = samples[b];
        let span = tb - ta;
        let mut worst = (0.0f64, a);
        for (i, &(t, v)) in samples.iter().enumerate().take(b).skip(a + 1) {
            let line = if span > 0.0 { va + (vb - va) * (t - ta) / span } else { va };
            let e = (v - line).abs();
            if e > worst.0 {
                worst = (e, i);
            }
        }
        if worst.0 > tol {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

/// The largest vertical distance of `samples` from the linear keys at `kept` (indices into `samples`).
pub fn max_error(samples: &[(f64, f64)], kept: &[usize]) -> f64 {
    let mut worst = 0.0f64;
    for w in kept.windows(2) {
        let ((ta, va), (tb, vb)) = (samples[w[0]], samples[w[1]]);
        for &(t, v) in &samples[w[0]..=w[1]] {
            let line = if tb > ta { va + (vb - va) * (t - ta) / (tb - ta) } else { va };
            worst = worst.max((v - line).abs());
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_run_keeps_its_ends_and_a_curve_stays_within_the_tolerance() {
        let line: Vec<(f64, f64)> = (0..=60).map(|k| (k as f64 / 30.0, 3.0 * k as f64)).collect();
        assert_eq!(reduce(&line, 0.25), vec![0, 60]);
        let sine: Vec<(f64, f64)> = (0..=300)
            .map(|k| {
                let t = k as f64 / 30.0;
                (t, 40.0 * (std::f64::consts::TAU * t / 4.0).sin())
            })
            .collect();
        let kept = reduce(&sine, 0.25);
        assert!(kept.len() < 100 && kept.len() > 8, "{} of 301", kept.len());
        assert!(max_error(&sine, &kept) <= 0.25 + 1e-12);
        assert_eq!((kept[0], *kept.last().unwrap()), (0, 300));
        // a zero tolerance keeps every bend
        let zig: Vec<(f64, f64)> = (0..10).map(|k| (k as f64, (k % 2) as f64)).collect();
        assert_eq!(reduce(&zig, 0.0).len(), 10);
        assert_eq!(reduce(&zig[..1], 0.1), vec![0]);
    }

    #[test]
    fn tolerances_follow_the_units() {
        assert_eq!(default_tolerance(&Prop::X), 0.25);
        assert_eq!(default_tolerance(&Prop::Rotation), 0.25);
        assert_eq!(default_tolerance(&Prop::Opacity), 0.005);
        assert_eq!(default_tolerance(&Prop::Scale), 0.005);
    }
}
