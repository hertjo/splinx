//! Gaussian splat scenes (3D Gaussian Splatting point clouds) for Splinx.
//!
//! - [`read`] loads a scene from the standard 3DGS PLY layout (binary or ASCII) or the compact
//!   32-byte `.splat` layout into [`Splats`]: means, 3D covariances `Σ = R S Sᵀ Rᵀ`, colours (SH
//!   degree 0), opacities (sigmoid of the stored logit) and every other scalar property as a named
//!   per-splat attribute (e.g. language feature channels).
//! - [`Camera`] is an orbit camera (perspective or orthographic); [`project`] projects the splats
//!   to screen-space ellipses with the EWA approximation `Σ' = J W Σ Wᵀ Jᵀ` (plus a 0.3 px
//!   low-pass), culled to the view.
//! - [`render`] composites them front to back in 16 × 16 px tiles (multithreaded on native) into
//!   RGBA8, optionally measuring each splat's visible contribution; [`vectorize_by`] picks the
//!   most important ones as 2D ellipses for vector art.
//! - [`colour`] recolours splats by an attribute (a colour map over a scalar channel, or a 3-channel
//!   PCA of a group of channels).
//!
//! The crate is untrusted-input safe: sizes and counts are capped, malformed files are errors, and
//! nothing panics. It has no workspace dependencies and builds for wasm32 (single-threaded there).

pub mod camera;
pub mod colour;
mod linalg;
pub mod ply;
pub mod project;
pub mod render;
pub mod sog;
pub mod splatfmt;
pub mod spz;
#[cfg(test)]
mod tests_formats;
pub mod vector;

use std::collections::BTreeMap;

pub use camera::Camera;
pub use colour::{ColourBy, ColourMap};
pub use project::{Projected, project};
pub use render::{Accelerator, Image, cpu_projected, footprint_colours, render, render_projected, render_with_weights, set_accelerator};
pub use vector::{Ellipse, fit_to_picture, vectorize, vectorize_by};

/// The most splats a scene may hold (untrusted input: allocation cap).
pub const MAX_SPLATS: usize = 20_000_000;
/// The most per-splat attributes kept.
pub const MAX_ATTRIBUTES: usize = 256;
/// The SH degree-0 basis constant `1 / (2 √π)`.
pub const SH_C0: f32 = 0.282_094_8;

/// Why a scene couldn't be read or used.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SplatError {
    #[error("not a Gaussian splat file: {0}")]
    Format(String),
    #[error("the file is truncated: {0}")]
    Truncated(String),
    #[error("too large: {0}")]
    TooLarge(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, SplatError>;

/// A Gaussian splat scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Splats {
    /// Centres (scene coordinates).
    pub means: Vec<[f32; 3]>,
    /// 3D covariances, upper triangle of the symmetric 3 × 3 matrix: `[xx, xy, xz, yy, yz, zz]`.
    pub covariances: Vec<[f32; 6]>,
    /// Display colours, 0..1 per channel (what 3DGS renders: degree-0 SH, `0.5 + C0 · f_dc`).
    pub colours: Vec<[f32; 3]>,
    /// Opacities, 0..1.
    pub opacities: Vec<f32>,
    /// Other per-splat scalars by property name (each as long as `means`).
    pub attributes: BTreeMap<String, Vec<f32>>,
}

/// An axis-aligned box in scene coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub fn centre(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| (self.min[i] + self.max[i]) * 0.5)
    }
    pub fn size(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| self.max[i] - self.min[i])
    }
    /// Half the diagonal.
    pub fn radius(&self) -> f32 {
        let s = self.size();
        (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt() * 0.5
    }
    pub fn contains(&self, p: [f32; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }
}

/// The file layouts [`read`] understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Ply,
    Splat,
    /// Niantic's `.spz` (Scaniverse).
    Spz,
    /// PlayCanvas's `.sog` (SuperSplat).
    Sog,
}

impl Layout {
    pub fn id(self) -> &'static str {
        match self {
            Layout::Ply => "ply",
            Layout::Splat => "splat",
            Layout::Spz => "spz",
            Layout::Sog => "sog",
        }
    }
}

/// Which layout `bytes` (named `name`) are in: PLY by its magic (the 3DGS layout or the compressed one), `.sog` by a
/// zip's, `.spz` by its own or gzip's (with the extension), else `.splat` by its extension or a whole number of
/// 32-byte records.
pub fn detect(name: &str, bytes: &[u8]) -> Option<Layout> {
    let ext = |e: &str| name.rsplit('.').next().is_some_and(|x| x.eq_ignore_ascii_case(e));
    if bytes.starts_with(b"ply") {
        return Some(Layout::Ply);
    }
    if sog::looks_like(bytes) {
        return Some(Layout::Sog);
    }
    if spz::looks_like(bytes) || (bytes.starts_with(&[0x1f, 0x8b]) && (ext("spz") || name.is_empty())) {
        return Some(Layout::Spz);
    }
    let splat_ext = name.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("splat"));
    (splat_ext || (!bytes.is_empty() && bytes.len().is_multiple_of(splatfmt::RECORD) && name.is_empty())).then_some(Layout::Splat)
}

/// Read a scene from a PLY or `.splat` file.
pub fn read(name: &str, bytes: &[u8]) -> Result<(Splats, Layout)> {
    match detect(name, bytes) {
        Some(Layout::Ply) => Ok((ply::read(bytes)?, Layout::Ply)),
        Some(Layout::Splat) => Ok((splatfmt::read(bytes)?, Layout::Splat)),
        Some(Layout::Spz) => Ok((spz::read(bytes)?, Layout::Spz)),
        Some(Layout::Sog) => Ok((sog::read(bytes)?, Layout::Sog)),
        None => Err(SplatError::Format("expected a 3D Gaussian Splatting file: .ply (also compressed), .splat, .spz or .sog".into())),
    }
}

/// The logistic function (opacities are stored as logits).
pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// `Σ = R S Sᵀ Rᵀ` for per-axis standard deviations `scale` and the rotation quaternion
/// `q = (w, x, y, z)` (normalized here; a zero quaternion is the identity).
pub fn covariance(scale: [f32; 3], q: [f32; 4]) -> [f32; 6] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let [w, x, y, z] = if n > 1e-12 && n.is_finite() { q.map(|c| c / n) } else { [1.0, 0.0, 0.0, 0.0] };
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ];
    // M = R S; Σ = M Mᵀ.
    let m = r.map(|row| [row[0] * scale[0], row[1] * scale[1], row[2] * scale[2]]);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    [dot(m[0], m[0]), dot(m[0], m[1]), dot(m[0], m[2]), dot(m[1], m[1]), dot(m[1], m[2]), dot(m[2], m[2])]
}

impl Splats {
    pub fn len(&self) -> usize {
        self.means.len()
    }
    pub fn is_empty(&self) -> bool {
        self.means.is_empty()
    }

    /// Every array has one entry per splat and every number is finite.
    pub fn validate(&self) -> Result<()> {
        let n = self.means.len();
        if self.covariances.len() != n || self.colours.len() != n || self.opacities.len() != n {
            return Err(SplatError::Invalid("per-splat arrays differ in length".into()));
        }
        if let Some((k, _)) = self.attributes.iter().find(|(_, v)| v.len() != n) {
            return Err(SplatError::Invalid(format!("attribute `{k}` has the wrong length")));
        }
        Ok(())
    }

    /// The box around every centre (`None` when empty).
    pub fn bounds(&self) -> Option<Bounds> {
        let mut it = self.means.iter();
        let first = *it.next()?;
        let mut b = Bounds { min: first, max: first };
        for p in it {
            for ((lo, hi), v) in b.min.iter_mut().zip(b.max.iter_mut()).zip(p) {
                *lo = lo.min(*v);
                *hi = hi.max(*v);
            }
        }
        Some(b)
    }

    /// The box holding the `lo`..`hi` quantile (0..1) of the centres along each axis, counting only
    /// splats at least 10% opaque (all when too few are): bounds that ignore stray outliers.
    pub fn robust_bounds(&self, lo: f32, hi: f32) -> Option<Bounds> {
        let pick =
            |min_opacity: f32| -> Vec<usize> { (0..self.len()).filter(|&i| self.opacities.get(i).is_some_and(|&o| o >= min_opacity)).collect() };
        let mut idx = pick(0.1);
        if idx.len() < 16 {
            idx = (0..self.len()).collect();
        }
        if idx.is_empty() {
            return None;
        }
        // At most ~200k samples: quantiles don't need more.
        let step = (idx.len() / 200_000).max(1);
        let sample: Vec<usize> = idx.into_iter().step_by(step).collect();
        let mut b = Bounds { min: [0.0; 3], max: [0.0; 3] };
        for axis in 0..3 {
            let mut v: Vec<f32> = sample.iter().filter_map(|&i| self.means.get(i).map(|p| p[axis])).collect();
            v.sort_unstable_by(f32::total_cmp);
            let q = |t: f32| v.get(((v.len().saturating_sub(1)) as f32 * t.clamp(0.0, 1.0)).round() as usize).copied().unwrap_or(0.0);
            b.min[axis] = q(lo);
            b.max[axis] = q(hi);
        }
        Some(b)
    }

    /// The splats at `keep` (indices out of range are skipped), in that order.
    pub fn select(&self, keep: &[usize]) -> Splats {
        let take = |v: &Vec<f32>| keep.iter().filter_map(|&i| v.get(i).copied()).collect::<Vec<f32>>();
        let keep: Vec<usize> = keep.iter().copied().filter(|&i| i < self.len()).collect();
        Splats {
            means: keep.iter().filter_map(|&i| self.means.get(i).copied()).collect(),
            covariances: keep.iter().filter_map(|&i| self.covariances.get(i).copied()).collect(),
            colours: keep.iter().filter_map(|&i| self.colours.get(i).copied()).collect(),
            opacities: take(&self.opacities),
            attributes: self.attributes.iter().map(|(k, v)| (k.clone(), take(v))).collect(),
        }
    }

    /// The splats whose centres lie in `b`.
    pub fn crop(&self, b: &Bounds) -> Splats {
        let keep: Vec<usize> = self.means.iter().enumerate().filter(|(_, p)| b.contains(**p)).map(|(i, _)| i).collect();
        self.select(&keep)
    }

    /// Every `n`-th splat (n ≥ 1), roughly `len / n` of them.
    pub fn subsample(&self, n: usize) -> Splats {
        let keep: Vec<usize> = (0..self.len()).step_by(n.max(1)).collect();
        self.select(&keep)
    }

    /// Attribute names in order.
    pub fn attribute_names(&self) -> Vec<String> {
        self.attributes.keys().cloned().collect()
    }
}

/// Build a scene from raw 3DGS parameters (`log_scale`, `rot` (w, x, y, z), `f_dc`, opacity
/// `logit`): the conversions the readers share. Non-finite values become harmless defaults.
pub(crate) fn push_gaussian(s: &mut Splats, mean: [f32; 3], scale: [f32; 3], rot: [f32; 4], colour: [f32; 3], opacity: f32) {
    let fin = |v: f32, d: f32| if v.is_finite() { v } else { d };
    let scale = scale.map(|v| fin(v, 0.0).clamp(0.0, 1e6));
    s.means.push(mean);
    s.covariances.push(covariance(scale, rot.map(|v| fin(v, 0.0))));
    s.colours.push(colour.map(|c| fin(c, 0.5).clamp(0.0, 1.0)));
    s.opacities.push(fin(opacity, 0.0).clamp(0.0, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covariance_of_a_rotated_anisotropic_gaussian() {
        // 90° about z: x and y swap.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let c = covariance([2.0, 1.0, 0.5], [h, 0.0, 0.0, h]);
        let want = [1.0, 0.0, 0.0, 4.0, 0.0, 0.25];
        for (a, b) in c.iter().zip(want) {
            assert!((a - b).abs() < 1e-5, "{c:?}");
        }
        // A zero quaternion is the identity.
        assert_eq!(covariance([1.0, 2.0, 3.0], [0.0; 4]), [1.0, 0.0, 0.0, 4.0, 0.0, 9.0]);
    }

    #[test]
    fn robust_bounds_ignore_outliers() {
        let mut s = Splats::default();
        for i in 0..1000 {
            push_gaussian(&mut s, [i as f32 / 1000.0, 0.0, 0.0], [0.1; 3], [1.0, 0.0, 0.0, 0.0], [0.5; 3], 1.0);
        }
        push_gaussian(&mut s, [1e6, 0.0, 0.0], [0.1; 3], [1.0, 0.0, 0.0, 0.0], [0.5; 3], 1.0);
        let b = s.robust_bounds(0.01, 0.99).unwrap();
        assert!(b.max[0] < 1.0 && b.min[0] > 0.0, "{b:?}");
        assert_eq!(s.bounds().unwrap().max[0], 1e6);
        assert_eq!(s.crop(&b).len(), 981);
        assert_eq!(s.subsample(10).len(), 101);
    }
}
