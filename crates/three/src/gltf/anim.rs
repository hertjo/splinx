//! glTF animation samplers, evaluated as the specification defines them: STEP holds the previous key, LINEAR
//! interpolates (rotations by spherical interpolation), CUBICSPLINE is a cubic Hermite spline through the keys with
//! the file's in and out tangents (scaled by the interval's length; rotations normalised afterwards). Before the first
//! key and after the last, the end values hold.

use super::space::{quat_unit, slerp};

/// How a sampler interpolates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interpolation {
    #[default]
    Linear,
    Step,
    CubicSpline,
}

impl Interpolation {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "LINEAR" => Self::Linear,
            "STEP" => Self::Step,
            "CUBICSPLINE" => Self::CubicSpline,
            _ => return None,
        })
    }
}

/// What a channel animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Translation,
    Rotation,
    Scale,
    Weights,
}

impl Path {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "translation" => Self::Translation,
            "rotation" => Self::Rotation,
            "scale" => Self::Scale,
            "weights" => Self::Weights,
            _ => return None,
        })
    }
}

/// Key times (seconds, increasing) and values: `width` numbers per key (three such groups per key for CUBICSPLINE:
/// in-tangent, value, out-tangent).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sampler {
    pub times: Vec<f64>,
    pub values: Vec<f64>,
    pub width: usize,
    pub interpolation: Interpolation,
}

impl Sampler {
    /// Is it well formed (times finite and increasing, enough values)?
    pub fn valid(&self) -> bool {
        let per = if self.interpolation == Interpolation::CubicSpline { 3 } else { 1 };
        !self.times.is_empty()
            && self.width > 0
            && self.values.len() >= self.times.len() * self.width * per
            && self.times.iter().all(|t| t.is_finite())
            && self.times.windows(2).all(|w| w[0] <= w[1])
    }

    /// Key `k`'s numbers: `part` 0 in-tangent, 1 value, 2 out-tangent (only CUBICSPLINE has tangents).
    fn key(&self, k: usize, part: usize) -> Vec<f64> {
        let w = self.width;
        let at = if self.interpolation == Interpolation::CubicSpline { (k * 3 + part) * w } else { k * w };
        (0..w).map(|i| self.values.get(at + i).copied().unwrap_or(0.0)).collect()
    }

    /// The value at time `t`; `rotation`: the values are quaternions (interpolated on the sphere, normalised).
    pub fn at(&self, t: f64, rotation: bool) -> Vec<f64> {
        let n = self.times.len();
        let (Some(&first), Some(&last)) = (self.times.first(), self.times.last()) else { return vec![0.0; self.width] };
        let finish = |v: Vec<f64>| match v[..] {
            [x, y, z, w] if rotation => quat_unit([x, y, z, w]).to_vec(),
            _ => v,
        };
        if !t.is_finite() || t <= first || n == 1 {
            return finish(self.key(0, 1));
        }
        if t >= last {
            return finish(self.key(n - 1, 1));
        }
        // the interval [k, k + 1] holding t
        let k = self.times.partition_point(|x| *x <= t).saturating_sub(1).min(n - 2);
        let (t0, t1) = (self.times.get(k).copied().unwrap_or(first), self.times.get(k + 1).copied().unwrap_or(last));
        let dt = t1 - t0;
        if dt <= 0.0 {
            return finish(self.key(k + 1, 1));
        }
        let u = (t - t0) / dt;
        match self.interpolation {
            Interpolation::Step => finish(self.key(k, 1)),
            Interpolation::Linear => {
                let (a, b) = (self.key(k, 1), self.key(k + 1, 1));
                match (&a[..], &b[..]) {
                    ([ax, ay, az, aw], [bx, by, bz, bw]) if rotation => slerp([*ax, *ay, *az, *aw], [*bx, *by, *bz, *bw], u).to_vec(),
                    _ => a.iter().zip(&b).map(|(a, b)| a + (b - a) * u).collect(),
                }
            }
            Interpolation::CubicSpline => {
                let (p0, m0, p1, m1) = (self.key(k, 1), self.key(k, 2), self.key(k + 1, 1), self.key(k + 1, 0));
                let (u2, u3) = (u * u, u * u * u);
                let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                let h10 = u3 - 2.0 * u2 + u;
                let h01 = -2.0 * u3 + 3.0 * u2;
                let h11 = u3 - u2;
                let v = p0.iter().zip(&m0).zip(p1.iter().zip(&m1)).map(|((p0, m0), (p1, m1))| h00 * p0 + h10 * dt * m0 + h01 * p1 + h11 * dt * m1);
                finish(v.collect())
            }
        }
    }
}

/// One animated property of a node.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub node: usize,
    pub path: Path,
    pub sampler: usize,
}

/// A named clip: its channels and their samplers (each sampler valid).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Animation {
    pub name: String,
    pub channels: Vec<Channel>,
    pub samplers: Vec<Sampler>,
}

impl Animation {
    /// When the clip ends (its last key), seconds.
    pub fn duration(&self) -> f64 {
        self.samplers.iter().filter_map(|s| s.times.last().copied()).fold(0.0, f64::max)
    }

    /// The channels moving `node` (not its morph weights).
    pub fn moves(&self, node: usize) -> impl Iterator<Item = (&Channel, &Sampler)> {
        self.channels.iter().filter(move |c| c.node == node && c.path != Path::Weights).filter_map(|c| Some((c, self.samplers.get(c.sampler)?)))
    }

    /// The sampler of `node`'s morph weights, if the clip animates them.
    pub fn weights(&self, node: usize) -> Option<&Sampler> {
        self.channels.iter().find(|c| c.node == node && c.path == Path::Weights).and_then(|c| self.samplers.get(c.sampler))
    }

    /// Does the clip move `node`?
    pub fn animates(&self, node: usize) -> bool {
        self.moves(node).next().is_some()
    }
}
