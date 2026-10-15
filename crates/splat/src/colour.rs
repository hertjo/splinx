//! Recolouring splats by their attributes.
//!
//! - [`ColourBy::Attribute`]: one scalar channel through a colour map, over a range (default: the
//!   channel's 1st–99th percentile), e.g. a language-similarity score.
//! - [`ColourBy::Pca`]: the first three principal components of a group of channels (all
//!   attributes whose names start with a prefix, e.g. `f_lang_`) as red, green and blue, each
//!   stretched over its 1st–99th percentile: similar features get similar colours, the usual way to
//!   show high-dimensional feature fields.

use crate::{Result, SplatError, Splats};

/// The most channels a PCA takes.
pub const MAX_PCA_CHANNELS: usize = 256;

/// A colour map: evenly spaced RGB stops (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct ColourMap {
    pub stops: Vec<[f32; 3]>,
}

impl Default for ColourMap {
    /// Viridis (perceptually uniform, colour-blind friendly), sampled at nine stops.
    fn default() -> Self {
        let hex = [0x440154, 0x472d7b, 0x3b528b, 0x2c728e, 0x21918c, 0x28ae80, 0x5ec962, 0xaddc30, 0xfde725];
        Self { stops: hex.iter().map(|&h| rgb(h)).collect() }
    }
}

fn rgb(h: u32) -> [f32; 3] {
    [(h >> 16) & 0xff, (h >> 8) & 0xff, h & 0xff].map(|c| c as f32 / 255.0)
}

impl ColourMap {
    /// The colour at `t` (0..1, clamped).
    pub fn at(&self, t: f32) -> [f32; 3] {
        let n = self.stops.len();
        if n == 0 {
            return [t.clamp(0.0, 1.0); 3];
        }
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let x = t * (n - 1) as f32;
        let i = (x.floor() as usize).min(n - 1);
        let f = x - i as f32;
        let a = self.stops.get(i).copied().unwrap_or_default();
        let b = self.stops.get(i + 1).copied().unwrap_or(a);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)
    }
}

/// How splats are coloured.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum ColourBy {
    /// Their own colours.
    #[default]
    Rgb,
    Attribute {
        name: String,
        map: ColourMap,
        range: Option<(f32, f32)>,
    },
    Pca {
        prefix: String,
    },
}

/// The `lo` and `hi` quantiles of `v` (over a sample of at most ~200k values).
pub fn quantiles(v: &[f32], lo: f32, hi: f32) -> Option<(f32, f32)> {
    let step = (v.len() / 200_000).max(1);
    let mut s: Vec<f32> = v.iter().step_by(step).copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return None;
    }
    s.sort_unstable_by(f32::total_cmp);
    let q = |t: f32| s.get(((s.len() - 1) as f32 * t.clamp(0.0, 1.0)).round() as usize).copied();
    Some((q(lo)?, q(hi)?))
}

fn normalize(v: f32, (lo, hi): (f32, f32)) -> f32 {
    if hi - lo > 1e-12 { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 }
}

/// The attributes named `prefix` + a number, ordered by the number (then other names with the
/// prefix, alphabetically).
pub fn channel_group(s: &Splats, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = s.attributes.keys().filter(|k| k.starts_with(prefix)).cloned().collect();
    names.sort_by_key(|k| (k.get(prefix.len()..).and_then(|r| r.parse::<u64>().ok()).unwrap_or(u64::MAX), k.clone()));
    names
}

impl ColourBy {
    /// Replace `s`'s colours.
    pub fn apply(&self, s: &mut Splats) -> Result<()> {
        match self {
            ColourBy::Rgb => Ok(()),
            ColourBy::Attribute { name, map, range } => {
                let v = s.attributes.get(name).ok_or_else(|| missing(s, name))?;
                let r = match range {
                    Some(r) => *r,
                    None => quantiles(v, 0.01, 0.99).unwrap_or((0.0, 1.0)),
                };
                s.colours = v.iter().map(|&x| map.at(normalize(x, r))).collect();
                Ok(())
            }
            ColourBy::Pca { prefix } => {
                let names = channel_group(s, prefix);
                if names.is_empty() {
                    return Err(SplatError::Invalid(format!("no attributes start with `{prefix}` (attributes: {})", s.attribute_names().join(", "))));
                }
                let cols: Vec<&Vec<f32>> = names.iter().take(MAX_PCA_CHANNELS).filter_map(|n| s.attributes.get(n)).collect();
                let comps = pca3(&cols, &s.opacities);
                let n = s.len();
                let proj: Vec<[f32; 3]> = (0..n)
                    .map(|i| {
                        let row: Vec<f32> = cols.iter().map(|c| c.get(i).copied().unwrap_or(0.0)).collect();
                        comps.project(&row)
                    })
                    .collect();
                let ranges: Vec<(f32, f32)> =
                    (0..3).map(|k| quantiles(&proj.iter().map(|p| p[k]).collect::<Vec<_>>(), 0.01, 0.99).unwrap_or((0.0, 1.0))).collect();
                let range = |k: usize| ranges.get(k).copied().unwrap_or((0.0, 1.0));
                s.colours = proj.iter().map(|p| [normalize(p[0], range(0)), normalize(p[1], range(1)), normalize(p[2], range(2))]).collect();
                Ok(())
            }
        }
    }
}

fn missing(s: &Splats, name: &str) -> SplatError {
    let names = s.attribute_names();
    SplatError::Invalid(if names.is_empty() {
        format!("no attribute `{name}`: the scene has no attributes")
    } else {
        format!("no attribute `{name}` (attributes: {})", names.join(", "))
    })
}

/// A mean and up to three principal directions.
pub struct Components {
    pub mean: Vec<f64>,
    pub axes: Vec<Vec<f64>>,
}

impl Components {
    pub fn project(&self, row: &[f32]) -> [f32; 3] {
        let mut out = [0.0f32; 3];
        for (o, axis) in out.iter_mut().zip(&self.axes) {
            *o = row.iter().zip(&self.mean).zip(axis).map(|((&x, &m), &a)| (x as f64 - m) * a).sum::<f64>() as f32;
        }
        out
    }
}

/// The first three principal components of the columns `cols` (one value per splat each), over
/// splats at least 10% opaque (all, when too few are), sampled to at most ~200k rows. Power
/// iteration with deflation; each axis's sign makes its largest loading positive.
pub fn pca3(cols: &[&Vec<f32>], opacities: &[f32]) -> Components {
    let d = cols.len();
    let n = cols.first().map_or(0, |c| c.len());
    let mut rows: Vec<usize> = (0..n).filter(|&i| opacities.get(i).is_none_or(|&o| o >= 0.1)).collect();
    if rows.len() < 16 {
        rows = (0..n).collect();
    }
    let step = (rows.len() / 200_000).max(1);
    let rows: Vec<usize> = rows.into_iter().step_by(step).collect();
    let val = |c: usize, i: usize| cols.get(c).and_then(|col| col.get(i)).map_or(0.0, |&v| if v.is_finite() { v as f64 } else { 0.0 });
    let m = rows.len().max(1) as f64;
    let mean: Vec<f64> = (0..d).map(|c| rows.iter().map(|&i| val(c, i)).sum::<f64>() / m).collect();
    let mut cov = vec![vec![0.0f64; d]; d];
    let mut x = vec![0.0f64; d];
    for &i in &rows {
        for (c, xc) in x.iter_mut().enumerate() {
            *xc = val(c, i) - mean.get(c).copied().unwrap_or(0.0);
        }
        for (a, row) in cov.iter_mut().enumerate() {
            let xa = x.get(a).copied().unwrap_or(0.0);
            for (b, cell) in row.iter_mut().enumerate() {
                *cell += xa * x.get(b).copied().unwrap_or(0.0);
            }
        }
    }
    let mut axes = Vec::new();
    for k in 0..3.min(d) {
        // Deterministic start: a different unit-ish vector per component.
        let mut v: Vec<f64> = (0..d).map(|i| 1.0 + ((i * 7 + k * 13) % 11) as f64 * 0.1).collect();
        for _ in 0..200 {
            let mut w: Vec<f64> = cov.iter().map(|row| row.iter().zip(&v).map(|(a, b)| a * b).sum()).collect();
            // Deflate: remove the axes found so far.
            for a in &axes {
                let p: f64 = w.iter().zip(a).map(|(x, y): (&f64, &f64)| x * y).sum();
                for (wi, ai) in w.iter_mut().zip(a) {
                    *wi -= p * ai;
                }
            }
            let norm = w.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm.is_nan() || norm <= 1e-300 || !norm.is_finite() {
                break;
            }
            v = w.into_iter().map(|x| x / norm).collect();
        }
        let big = v.iter().copied().fold(0.0f64, |acc, x| if x.abs() > acc.abs() { x } else { acc });
        if big < 0.0 {
            v.iter_mut().for_each(|x| *x = -*x);
        }
        axes.push(v);
    }
    Components { mean, axes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_map_ends_and_middle() {
        let m = ColourMap { stops: vec![[0.0, 0.0, 0.0], [1.0, 0.5, 0.0]] };
        assert_eq!(m.at(-1.0), [0.0; 3]);
        assert_eq!(m.at(0.5), [0.5, 0.25, 0.0]);
        assert_eq!(m.at(2.0), [1.0, 0.5, 0.0]);
        assert_eq!(ColourMap::default().at(0.0), rgb(0x440154));
    }

    #[test]
    fn pca_finds_the_dominant_direction() {
        // Points along (1, 1, 0) with a little noise on z.
        let n = 500;
        let a: Vec<f32> = (0..n).map(|i| i as f32).collect();
        let b = a.clone();
        let c: Vec<f32> = (0..n).map(|i| ((i * 37) % 5) as f32 * 0.01).collect();
        let comps = pca3(&[&a, &b, &c], &[]);
        let ax = &comps.axes[0];
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!((ax[0] - h).abs() < 1e-6 && (ax[1] - h).abs() < 1e-6 && ax[2].abs() < 1e-6, "{ax:?}");
        // The second axis is orthogonal to it.
        let dot: f64 = comps.axes[0].iter().zip(&comps.axes[1]).map(|(x, y)| x * y).sum();
        assert!(dot.abs() < 1e-6);
    }
}
