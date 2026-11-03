//! Environment lighting: the scene lit by a whole surrounding (a studio, a sunset, an overcast sky, a 360° photo),
//! as a latitude–longitude image of the light arriving from every direction. Glass and metal reflect it, matte
//! surfaces are lit by all of it, and a sun in it casts sharp shadows.
//!
//! Directions are in the viewer's frame (as the lights are: they turn with the camera), y down. A direction at polar
//! angle θ from straight up and azimuth φ (about the up axis, 0 towards the viewer) is the pixel at u = φ / 2π,
//! v = θ / π. The image is either built from a preset or read from a Radiance `.hdr` file.
//!
//! Light is found two ways (as for glowing solids): paths that leave the scene after a bounce pick it up, and
//! surfaces send shadow rays in directions drawn in proportion to the light from there (importance sampling: a
//! pixel is chosen by its brightness × sin θ, its area on the sphere), the two weighed by the power heuristic.

use crate::V3;

const PI: f64 = std::f64::consts::PI;

/// A surrounding's light: linear RGB radiance over a latitude–longitude image, and the tables to draw a direction
/// in proportion to it.
#[derive(Clone, Debug)]
pub struct Environment {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
    /// The running total of each row's weight (brightness × sin θ), and within each row of each pixel's.
    rows: Vec<f64>,
    cols: Vec<f64>,
    /// Turned about the up axis (radians), and scaled.
    pub rotate: f64,
    pub strength: f64,
}

/// A direction drawn from the environment: which way (viewer's frame), the light from there, and the density.
pub(crate) struct EnvSample {
    pub dir: V3,
    pub radiance: [f64; 3],
    pub pdf: f64,
}

fn lum(c: [f32; 3]) -> f64 {
    0.2126 * f64::from(c[0]) + 0.7152 * f64::from(c[1]) + 0.0722 * f64::from(c[2])
}

impl Environment {
    /// An environment from `w` × `h` linear RGB pixels (row by row from straight up).
    pub fn new(w: usize, h: usize, px: Vec<[f32; 3]>) -> Option<Environment> {
        if w < 2 || h < 2 || px.len() != w * h || px.iter().flatten().any(|v| !v.is_finite() || *v < 0.0) {
            return None;
        }
        let mut rows = Vec::with_capacity(h);
        let mut cols = Vec::with_capacity(w * h);
        let mut total = 0.0;
        for y in 0..h {
            let sin = (PI * (y as f64 + 0.5) / h as f64).sin();
            let mut run = 0.0;
            for x in 0..w {
                run += lum(px[y * w + x]) * sin + 1e-12;
                cols.push(run);
            }
            total += run;
            rows.push(total);
        }
        Some(Environment { w, h, px, rows, cols, rotate: 0.0, strength: 1.0 })
    }

    /// This environment turned by `rotate` (radians, about the up axis) and scaled by `strength`.
    pub fn turned(self, rotate: f64, strength: f64) -> Environment {
        Environment { rotate, strength, ..self }
    }

    /// The image and its sampling tables as they are (for the GPU): width, height, pixels, rows' and pixels' running totals.
    pub(crate) fn parts(&self) -> (usize, usize, &[[f32; 3]], &[f64], &[f64]) {
        (self.w, self.h, &self.px, &self.rows, &self.cols)
    }

    /// The direction (viewer's frame) of image point (u, v) ∈ [0, 1)².
    fn direction(&self, u: f64, v: f64) -> V3 {
        let theta = v * PI;
        let phi = u * 2.0 * PI - self.rotate;
        let (st, ct) = theta.sin_cos();
        // up is −y; azimuth 0 is towards the viewer (+z), turning towards +x
        [st * phi.sin(), -ct, st * phi.cos()]
    }

    /// The image point (u, v) of direction `d` (viewer's frame, unit).
    fn point(&self, d: V3) -> (f64, f64) {
        let theta = (-d[1]).clamp(-1.0, 1.0).acos();
        let phi = d[0].atan2(d[2]) + self.rotate;
        ((phi / (2.0 * PI)).rem_euclid(1.0), theta / PI)
    }

    fn pixel(&self, u: f64, v: f64) -> usize {
        let x = ((u * self.w as f64) as usize).min(self.w - 1);
        let y = ((v * self.h as f64) as usize).min(self.h - 1);
        y * self.w + x
    }

    /// The light arriving from direction `d` (viewer's frame, unit): linear RGB radiance.
    pub(crate) fn radiance(&self, d: V3) -> [f64; 3] {
        let (u, v) = self.point(d);
        self.px[self.pixel(u, v)].map(|c| f64::from(c) * self.strength)
    }

    fn total(&self) -> f64 {
        self.rows.last().copied().unwrap_or(0.0)
    }

    /// The density (per solid angle) of [`Self::sample`] drawing direction `d`.
    pub(crate) fn pdf(&self, d: V3) -> f64 {
        let (u, v) = self.point(d);
        let i = self.pixel(u, v);
        let row_start = if i.is_multiple_of(self.w) { 0.0 } else { self.cols[i - 1] };
        let weight = self.cols[i] - row_start;
        let sin = (v * PI).sin().max(1e-6);
        weight / self.total() * (self.w * self.h) as f64 / (2.0 * PI * PI * sin)
    }

    /// A direction drawn in proportion to the light from it (and to its area), by (`a`, `b`).
    pub(crate) fn sample(&self, a: f64, b: f64) -> Option<EnvSample> {
        let total = self.total();
        if total <= 0.0 {
            return None;
        }
        let y = self.rows.partition_point(|r| *r < a * total).min(self.h - 1);
        let row = &self.cols[y * self.w..(y + 1) * self.w];
        let row_total = row[self.w - 1];
        let x = row.partition_point(|c| *c < b * row_total).min(self.w - 1);
        // somewhere in the pixel (the numbers' leftovers, so the draw stays one pair)
        let lo_y = if y == 0 { 0.0 } else { self.rows[y - 1] };
        let fy = ((a * total - lo_y) / (self.rows[y] - lo_y).max(1e-300)).clamp(0.0, 1.0);
        let lo_x = if x == 0 { 0.0 } else { row[x - 1] };
        let fx = ((b * row_total - lo_x) / (row[x] - lo_x).max(1e-300)).clamp(0.0, 1.0);
        let (u, v) = ((x as f64 + fx) / self.w as f64, (y as f64 + fy) / self.h as f64);
        let dir = self.direction(u, v);
        Some(EnvSample { dir, radiance: self.radiance(dir), pdf: self.pdf(dir) })
    }

    /// The light it gives a surface facing `n` (viewer's frame, unit): ∫ L(ω) max(0, ω · n) dω over its pixels.
    pub(crate) fn irradiance(&self, n: V3) -> [f64; 3] {
        let mut sum = [0.0; 3];
        let d_omega = (2.0 * PI / self.w as f64) * (PI / self.h as f64);
        for y in 0..self.h {
            let v = (y as f64 + 0.5) / self.h as f64;
            let sin = (v * PI).sin();
            for x in 0..self.w {
                let d = self.direction((x as f64 + 0.5) / self.w as f64, v);
                let c = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
                if c > 0.0 {
                    let p = self.px[y * self.w + x];
                    for k in 0..3 {
                        sum[k] += f64::from(p[k]) * c * sin * d_omega;
                    }
                }
            }
        }
        sum.map(|v| v * self.strength)
    }

    /// The direction (viewer's frame) its light is strongest from: its sun, where it has one.
    pub fn brightest(&self) -> V3 {
        let i = (0..self.px.len()).max_by(|a, b| lum(self.px[*a]).total_cmp(&lum(self.px[*b]))).unwrap_or(0);
        let (x, y) = (i % self.w, i / self.w);
        self.direction((x as f64 + 0.5) / self.w as f64, (y as f64 + 0.5) / self.h as f64)
    }

    /// Its total light over the sphere (luminance × solid angle), to share photons between it and the lights.
    pub(crate) fn power(&self) -> f64 {
        self.total() / (self.w * self.h) as f64 * 2.0 * PI * PI * self.strength
    }

    /// One of the built-in surroundings: "studio", "sunset", "day", "overcast" or "night".
    pub fn preset(name: &str) -> Option<Environment> {
        let (w, h) = (1024usize, 512usize);
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0));
        // a round disc of angular radius `r` (degrees) centred at elevation `el`, azimuth `az`: 1 inside, soft edge
        let disc = |d: V3, el: f64, az: f64, r: f64| {
            let (el, az) = (el.to_radians(), az.to_radians());
            let c = [el.cos() * az.sin(), -el.sin(), el.cos() * az.cos()];
            let ang = (d[0] * c[0] + d[1] * c[1] + d[2] * c[2]).clamp(-1.0, 1.0).acos().to_degrees();
            ((r - ang) / (0.25 * r) + 0.5).clamp(0.0, 1.0)
        };
        let shade: Box<dyn Fn(V3) -> [f64; 3]> = match name {
            // a photo studio: a large softbox above to the front left, a tall strip to the right, a dim fill behind,
            // grey walls and a dark floor
            "studio" => Box::new(move |d| {
                let up = -d[1];
                let (az, el) = (d[0].atan2(d[2]).to_degrees(), up.clamp(-1.0, 1.0).asin().to_degrees());
                let panel = |a0: f64, a1: f64, e0: f64, e1: f64| {
                    let edge = |x: f64, lo: f64, hi: f64| ((x - lo).min(hi - x) / 3.0).clamp(0.0, 1.0);
                    edge(az, a0, a1) * edge(el, e0, e1)
                };
                let wall = if up >= 0.0 { mix([0.38; 3], [0.48; 3], up) } else { mix([0.38; 3], [0.08; 3], (-up).powf(0.5)) };
                let glow = 5.0 * panel(-80.0, -20.0, 20.0, 65.0) + 3.5 * panel(55.0, 72.0, -10.0, 50.0) + 1.2 * panel(150.0, 210.0, 10.0, 40.0);
                wall.map(|c| c + glow)
            }),
            // the sun low in the west behind the scene's left, an orange horizon fading to deep blue overhead
            "sunset" => Box::new(move |d| {
                let up = -d[1];
                let sky = if up >= 0.0 {
                    mix([1.6, 0.75, 0.32], [0.18, 0.28, 0.6], up.powf(0.45))
                } else {
                    mix([0.5, 0.3, 0.18], [0.06, 0.05, 0.05], (-up).powf(0.4))
                };
                let sun = disc(d, 6.0, -55.0, 1.6);
                let halo = disc(d, 6.0, -55.0, 14.0) * 0.6;
                [0, 1, 2].map(|k| sky[k] + sun * [900.0, 520.0, 240.0][k] + halo * [1.4, 0.7, 0.25][k])
            }),
            // a clear day: the sun high to the front left, a blue sky lighter at the horizon, a warm grey ground
            "day" => Box::new(move |d| {
                let up = -d[1];
                let sky = if up >= 0.0 {
                    mix([0.7, 0.78, 0.9], [0.18, 0.33, 0.72], up.powf(0.5))
                } else {
                    mix([0.55, 0.52, 0.48], [0.25, 0.23, 0.2], (-up).powf(0.5))
                };
                let sun = disc(d, 55.0, -35.0, 1.2);
                [0, 1, 2].map(|k| sky[k] + sun * [1200.0, 1150.0, 1060.0][k])
            }),
            // an overcast sky (the CIE standard): three times brighter overhead than at the horizon
            "overcast" => Box::new(move |d| {
                let up = -d[1];
                if up >= 0.0 {
                    let l = 1.15 * (1.0 + 2.0 * up) / 3.0;
                    [l * 0.98, l, l * 1.03]
                } else {
                    [0.22, 0.22, 0.21]
                }
            }),
            // night: a moon, a deep blue sky, a city's orange glow along the horizon
            "night" => Box::new(move |d| {
                let up = -d[1];
                let sky = if up >= 0.0 { mix([0.09, 0.07, 0.06], [0.01, 0.015, 0.04], up.powf(0.35)) } else { [0.01; 3] };
                let moon = disc(d, 35.0, 30.0, 1.4);
                let glow = if up >= 0.0 { (1.0 - up * 6.0).max(0.0) * 0.12 } else { 0.0 };
                [0, 1, 2].map(|k| sky[k] + moon * [40.0, 42.0, 46.0][k] + glow * [1.0, 0.55, 0.25][k])
            }),
            _ => return None,
        };
        let mut env = Environment { w, h, px: vec![], rows: vec![], cols: vec![], rotate: 0.0, strength: 1.0 };
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let d = env.direction((x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64);
                shade(d).map(|c| c as f32)
            })
            .collect();
        env = Environment::new(w, h, px)?;
        Some(env)
    }

    /// An environment read from a Radiance `.hdr` image (RGBE, flat or run-length encoded, top row first).
    pub fn from_hdr(bytes: &[u8]) -> Option<Environment> {
        // the header: lines up to an empty one, then the resolution "-Y h +X w"
        let mut i = 0;
        let line = |i: &mut usize| -> Option<String> {
            let start = *i;
            while *i < bytes.len() && bytes[*i] != b'\n' {
                *i += 1;
            }
            let s = String::from_utf8_lossy(bytes.get(start..*i)?).into_owned();
            *i += 1;
            Some(s)
        };
        let first = line(&mut i)?;
        if !first.starts_with("#?") {
            return None;
        }
        loop {
            let l = line(&mut i)?;
            if l.trim().is_empty() {
                break;
            }
            if l.starts_with("FORMAT=") && !l.contains("32-bit_rle_rgbe") {
                return None;
            }
        }
        let res = line(&mut i)?;
        let parts: Vec<&str> = res.split_whitespace().collect();
        if parts.len() != 4 || parts[0] != "-Y" || parts[2] != "+X" {
            return None;
        }
        let (h, w): (usize, usize) = (parts[1].parse().ok()?, parts[3].parse().ok()?);
        if w == 0 || h == 0 || w > 16384 || h > 8192 {
            return None;
        }
        let mut rgbe = vec![[0u8; 4]; w * h];
        for y in 0..h {
            let row = &mut rgbe[y * w..(y + 1) * w];
            let head = bytes.get(i..i + 4)?;
            if (8..32768).contains(&w) && head[0] == 2 && head[1] == 2 && head[2] & 0x80 == 0 {
                // the newer run-length encoding: each of the four channels in turn, runs and literals
                if (usize::from(head[2]) << 8 | usize::from(head[3])) != w {
                    return None;
                }
                i += 4;
                for ch in 0..4 {
                    let mut x = 0;
                    while x < w {
                        let n = usize::from(*bytes.get(i)?);
                        i += 1;
                        if n > 128 {
                            let v = *bytes.get(i)?;
                            i += 1;
                            for _ in 0..n - 128 {
                                row.get_mut(x)?[ch] = v;
                                x += 1;
                            }
                        } else {
                            for _ in 0..n {
                                row.get_mut(x)?[ch] = *bytes.get(i)?;
                                i += 1;
                                x += 1;
                            }
                        }
                    }
                }
            } else {
                for p in row.iter_mut() {
                    p.copy_from_slice(bytes.get(i..i + 4)?);
                    i += 4;
                }
            }
        }
        let px = rgbe
            .iter()
            .map(|p| {
                if p[3] == 0 {
                    [0.0; 3]
                } else {
                    let f = 2f32.powi(i32::from(p[3]) - 136);
                    [f32::from(p[0]) * f, f32::from(p[1]) * f, f32::from(p[2]) * f]
                }
            })
            .collect();
        Environment::new(w, h, px)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dot;

    #[test]
    fn directions_and_image_points_round_trip_and_up_is_up() {
        let e = Environment::preset("overcast").unwrap();
        for (u, v) in [(0.1, 0.2), (0.6, 0.7), (0.95, 0.4)] {
            let (u2, v2) = e.point(e.direction(u, v));
            assert!((u - u2).abs() < 1e-9 && (v - v2).abs() < 1e-9);
        }
        // the overcast sky is three times brighter straight up than at the horizon, the ground darker
        let at = |d: V3| e.radiance(d)[1];
        let (zenith, horizon, ground) = (at([0.0, -1.0, 0.0]), at([1.0, -0.001, 0.0]), at([0.0, 1.0, 0.0]));
        assert!((zenith / horizon - 3.0).abs() < 0.05 && ground < horizon, "{zenith} {horizon} {ground}");
    }

    #[test]
    fn drawn_directions_follow_the_light_and_their_density_integrates_to_one() {
        let e = Environment::preset("sunset").unwrap();
        // draws crowd towards the sun (6° up, 55° to the left): it gives about a quarter of this sky's light, from a
        // cone (5.7° round it) covering a quarter of a percent of the sphere
        let el = 6f64.to_radians();
        let az = (-55f64).to_radians();
        let sun = [el.cos() * az.sin(), -el.sin(), el.cos() * az.cos()];
        let n = 4000;
        let near = (0..n)
            .filter_map(|i| e.sample((f64::from(i) + 0.5) / f64::from(n), ((f64::from(i) * 0.618_034) % 1.0).abs()))
            .filter(|s| dot(s.dir, sun) > 0.995)
            .count();
        let cone = (1.0 - 0.995) / 2.0;
        assert!(near as f64 / f64::from(n) > 40.0 * cone, "{near} of {n} towards the sun");
        // ∫ pdf dω = 1 over the sphere (midpoint sums over θ, φ)
        let (nt, np) = (400, 800);
        let mut sum = 0.0;
        for t in 0..nt {
            let theta = PI * (f64::from(t) + 0.5) / f64::from(nt);
            for p in 0..np {
                let phi = 2.0 * PI * (f64::from(p) + 0.5) / f64::from(np);
                let d = [theta.sin() * phi.sin(), -theta.cos(), theta.sin() * phi.cos()];
                sum += e.pdf(d) * theta.sin() * (PI / f64::from(nt)) * (2.0 * PI / f64::from(np));
            }
        }
        assert!((sum - 1.0).abs() < 0.02, "∫ pdf = {sum:.4}");
    }

    #[test]
    fn a_radiance_hdr_file_reads_flat_and_run_length_encoded() {
        // a 8 × 2 image: the top row run-length encoded (all 2.0 grey), the bottom row flat (0.5 grey)
        let mut f = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 2 +X 8\n".to_vec();
        f.extend([2, 2, 0, 8]);
        for v in [128u8, 128, 128, 130] {
            f.extend([128 + 8, v]);
        }
        for _ in 0..8 {
            f.extend([128, 128, 128, 128]);
        }
        let e = Environment::from_hdr(&f).unwrap();
        assert_eq!((e.w, e.h), (8, 2));
        assert!((e.px[0][0] - 2.0).abs() < 1e-6 && (e.px[8][1] - 0.5).abs() < 1e-6, "{:?} {:?}", e.px[0], e.px[8]);
    }
}
