//! `feTurbulence`: Perlin noise exactly as the Filter Effects specification's reference code
//! computes it (lattice, gradients and seeded random generator), so a seed draws the same pattern
//! as other SVG renderers.

use splinx_effects::svg_filter::Turbulence;

const B_SIZE: usize = 0x100;
const B_MASK: i64 = 0xff;
const PERLIN_N: f64 = 4096.0;
const RAND_M: i64 = 2_147_483_647;
const RAND_A: i64 = 16_807;
const RAND_Q: i64 = 127_773;
const RAND_R: i64 = 2_836;

/// The lattice and gradients of one seed.
pub(crate) struct Noise {
    lattice: [usize; B_SIZE + B_SIZE + 2],
    gradient: Box<[[[f64; 2]; B_SIZE + B_SIZE + 2]; 4]>,
}

fn random(seed: i64) -> i64 {
    let r = RAND_A * (seed % RAND_Q) - RAND_R * (seed / RAND_Q);
    if r <= 0 { r + RAND_M } else { r }
}

/// Tile size in lattice cells, and where stitching wraps.
#[derive(Clone, Copy)]
struct Stitch {
    width: i64,
    height: i64,
    wrap_x: i64,
    wrap_y: i64,
}

impl Noise {
    pub(crate) fn new(seed: i32) -> Self {
        let mut seed = seed as i64;
        if seed <= 0 {
            seed = -(seed % (RAND_M - 1)) + 1;
        }
        if seed > RAND_M - 1 {
            seed = RAND_M - 1;
        }
        let mut lattice = [0usize; B_SIZE + B_SIZE + 2];
        let mut gradient = Box::new([[[0.0f64; 2]; B_SIZE + B_SIZE + 2]; 4]);
        for g in gradient.iter_mut() {
            for (i, cell) in g.iter_mut().take(B_SIZE).enumerate() {
                lattice[i] = i;
                for v in cell.iter_mut() {
                    seed = random(seed);
                    *v = ((seed % (B_SIZE as i64 * 2)) - B_SIZE as i64) as f64 / B_SIZE as f64;
                }
                let s = (cell[0] * cell[0] + cell[1] * cell[1]).sqrt();
                if s > 0.0 {
                    cell[0] /= s;
                    cell[1] /= s;
                }
            }
        }
        for i in (1..B_SIZE).rev() {
            seed = random(seed);
            let j = (seed % B_SIZE as i64) as usize;
            lattice.swap(i, j);
        }
        for i in 0..B_SIZE + 2 {
            lattice[B_SIZE + i] = lattice[i];
            for g in gradient.iter_mut() {
                g[B_SIZE + i] = g[i];
            }
        }
        Self { lattice, gradient }
    }

    fn noise2(&self, channel: usize, x: f64, y: f64, stitch: Option<Stitch>) -> f64 {
        let t = x + PERLIN_N;
        let (mut bx0, rx0) = ((t as i64) & B_MASK, t - (t as i64) as f64);
        let mut bx1 = (bx0 + 1) & B_MASK;
        let rx1 = rx0 - 1.0;
        let t = y + PERLIN_N;
        let (mut by0, ry0) = ((t as i64) & B_MASK, t - (t as i64) as f64);
        let mut by1 = (by0 + 1) & B_MASK;
        let ry1 = ry0 - 1.0;
        if let Some(s) = stitch {
            if bx0 >= s.wrap_x {
                bx0 -= s.width;
            }
            if bx1 >= s.wrap_x {
                bx1 -= s.width;
            }
            if by0 >= s.wrap_y {
                by0 -= s.height;
            }
            if by1 >= s.wrap_y {
                by1 -= s.height;
            }
        }
        let (bx0, bx1, by0, by1) = ((bx0 & B_MASK) as usize, (bx1 & B_MASK) as usize, (by0 & B_MASK) as usize, (by1 & B_MASK) as usize);
        let i = self.lattice[bx0];
        let j = self.lattice[bx1];
        let (b00, b10, b01, b11) = (self.lattice[i + by0], self.lattice[j + by0], self.lattice[i + by1], self.lattice[j + by1]);
        let curve = |t: f64| t * t * (3.0 - 2.0 * t);
        let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
        let (sx, sy) = (curve(rx0), curve(ry0));
        let g = &self.gradient[channel];
        let dot = |q: [f64; 2], x: f64, y: f64| x * q[0] + y * q[1];
        let a = lerp(sx, dot(g[b00], rx0, ry0), dot(g[b10], rx1, ry0));
        let b = lerp(sx, dot(g[b01], rx0, ry1), dot(g[b11], rx1, ry1));
        lerp(sy, a, b)
    }

    /// The four channels (unpremultiplied, 0..1) at user-space point (`x`, `y`); `tile`: the
    /// stitching tile (x, y, width, height) in user units.
    pub(crate) fn sample(&self, t: &Turbulence, x: f64, y: f64, tile: (f64, f64, f64, f64)) -> [f32; 4] {
        let (mut fx, mut fy) = t.base;
        let mut stitch = None;
        if t.stitch {
            let (tx, ty, tw, th) = tile;
            let snap = |f: f64, size: f64| {
                if f == 0.0 || size <= 0.0 {
                    return f;
                }
                let lo = (size * f).floor() / size;
                let hi = (size * f).ceil() / size;
                if lo > 0.0 && f / lo < hi / f { lo } else { hi }
            };
            fx = snap(fx, tw);
            fy = snap(fy, th);
            let width = (tw * fx + 0.5) as i64;
            let height = (th * fy + 0.5) as i64;
            stitch = Some(Stitch { width, height, wrap_x: (tx * fx + PERLIN_N) as i64 + width, wrap_y: (ty * fy + PERLIN_N) as i64 + height });
        }
        let mut out = [0.0f32; 4];
        for (ch, o) in out.iter_mut().enumerate() {
            let (mut vx, mut vy) = (x * fx, y * fy);
            let (mut sum, mut ratio) = (0.0, 1.0);
            let mut st = stitch;
            for _ in 0..t.octaves {
                let n = self.noise2(ch, vx, vy, st);
                sum += if t.fractal { n } else { n.abs() } / ratio;
                vx *= 2.0;
                vy *= 2.0;
                ratio *= 2.0;
                if let Some(s) = st.as_mut() {
                    s.width *= 2;
                    s.wrap_x = 2 * s.wrap_x - PERLIN_N as i64;
                    s.height *= 2;
                    s.wrap_y = 2 * s.wrap_y - PERLIN_N as i64;
                }
            }
            let v = if t.fractal { (sum + 1.0) / 2.0 } else { sum };
            *o = v.clamp(0.0, 1.0) as f32;
        }
        out
    }
}
