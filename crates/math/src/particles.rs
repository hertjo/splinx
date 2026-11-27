//! Particles carried by a field: thousands of dots or comets following x' = f(x, t), seeded so every frame is a
//! function of the time alone and reproduces exactly.
//!
//! **Births.** With a `life`, particle i is born again every `life` time units, offset by a seeded fraction of a
//! life, at a seeded place in the spawn region; at time τ it is `age = τ − birth` old. With no life (0) every
//! particle is born at `t0` and lives on. **Steps.** A particle moves by RK4 steps of `dt` from its birth; its
//! points at birth + k·dt are always the same numbers, and its place at τ is one last partial step from the
//! latest of them. **Trails** are its points over the last `trail` time units.
//!
//! Playing forward reuses the previous frame's steps (a cache per set of settings): the next frame only takes the
//! steps between them, and the numbers are the ones it would get from the birth. Going back starts again from the
//! birth, or (no life) from the nearest checkpoint before. So a frame never depends on which frames came before it.
//!
//! [`render`] draws a frame's comets as anti-aliased tapering strokes with integer sums per pixel, so the pixels
//! do not depend on the order things are drawn in (or the number of threads). The GPU ([`Accelerator`]) does the
//! same in single precision for the canvas; exports use the CPU.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::domain::{View, worker_threads};
use crate::field::Field;
use crate::ode::rk4_step;

/// The most particles.
pub const MAX_PARTICLES: usize = 100_000;
/// The most trail points per particle.
pub const MAX_TRAIL: usize = 512;
/// The most steps one particle takes in one frame from its birth (no life: from the start).
pub const MAX_STEPS: usize = 2_000_000;

/// Where particles are born.
#[derive(Clone, Debug, PartialEq)]
pub enum Seeding {
    /// Anywhere in the region, uniformly.
    Region,
    /// On a jittered grid over the region (as near to `count` cells as the region's shape allows).
    Grid,
    /// In a ball (a disc in the plane) of this radius about this centre.
    Ball { centre: [f64; 3], radius: f64 },
    /// At these points in turn, each spread by `spread`.
    Points { points: Vec<[f64; 3]>, spread: f64 },
}

/// A swarm's settings.
#[derive(Clone, Debug)]
pub struct Swarm {
    pub field: Field,
    /// Spawn region [x0, y0, x1, y1] (and, in space, z from `z_range`).
    pub region: [f64; 4],
    pub z_range: [f64; 2],
    pub count: usize,
    /// Time units between births (0: born once at `t0`, living on).
    pub life: f64,
    /// Time units of trail.
    pub trail: f64,
    pub dt: f64,
    pub seed: u64,
    pub t0: f64,
    pub seeding: Seeding,
}

/// One frame of a swarm: per particle its trail (oldest first, the head last), its speed at the head and how far
/// through its life it is (0–1; no life: 0.5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub pts: Vec<[f64; 3]>,
    /// Trail i is `pts[starts[i]..starts[i + 1]]`.
    pub starts: Vec<u32>,
    pub speed: Vec<f64>,
    pub age: Vec<f64>,
}

impl Frame {
    /// Trail `i`.
    pub fn trail(&self, i: usize) -> &[[f64; 3]] {
        let a = self.starts.get(i).copied().unwrap_or(0) as usize;
        let b = self.starts.get(i + 1).copied().map_or(self.pts.len(), |b| b as usize);
        &self.pts[a.min(b)..b]
    }

    /// The number of particles.
    pub fn len(&self) -> usize {
        self.starts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }
}

/// splitmix64.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number in [0, 1) from the seed, the particle, its life and a salt.
pub fn unit(seed: u64, i: u64, life: i64, salt: u64) -> f64 {
    let h = mix(seed ^ mix(i.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ mix((life as u64).wrapping_add(salt.wrapping_mul(0x9E37)))));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

impl Swarm {
    /// Time and count clamped to what is allowed.
    fn count(&self) -> usize {
        self.count.min(MAX_PARTICLES)
    }

    fn dt(&self) -> f64 {
        if self.dt.is_finite() && self.dt > 0.0 { self.dt } else { 0.01 }
    }

    fn trail_len(&self) -> usize {
        if self.trail.is_finite() && self.trail > 0.0 { ((self.trail / self.dt()).ceil() as usize + 1).min(MAX_TRAIL) } else { 1 }
    }

    /// Particle i's birth time and life number at time `tau` (no life: t0 and 0).
    pub fn birth(&self, i: usize, tau: f64) -> (f64, i64) {
        if !(self.life.is_finite() && self.life > 0.0) {
            return (self.t0, 0);
        }
        let off = unit(self.seed, i as u64, -1, 1) * self.life;
        let k = ((tau - self.t0 + off) / self.life).floor();
        (self.t0 + k * self.life - off, k as i64)
    }

    /// Where particle i starts its life k.
    pub fn start(&self, i: usize, k: i64) -> [f64; 3] {
        let u = |salt| unit(self.seed, i as u64, k, salt);
        let [x0, y0, x1, y1] = self.region;
        let z = self.z_range[0] + (self.z_range[1] - self.z_range[0]) * u(4);
        match &self.seeding {
            Seeding::Region => [x0 + (x1 - x0) * u(2), y0 + (y1 - y0) * u(3), z],
            Seeding::Grid => {
                let (w, h) = ((x1 - x0).max(1e-300), (y1 - y0).max(1e-300));
                let nx = ((self.count() as f64 * w / h).sqrt().round() as usize).max(1);
                let ny = self.count().div_ceil(nx).max(1);
                let (ci, cj) = (i % nx, (i / nx) % ny);
                [x0 + w * (ci as f64 + u(2)) / nx as f64, y0 + h * (cj as f64 + u(3)) / ny as f64, z]
            }
            Seeding::Ball { centre, radius } => {
                // a uniform point in the unit ball (disc when the field is in the plane)
                let three = self.field.dim == 3;
                let (a, b) = (u(2) * std::f64::consts::TAU, 2.0 * u(3) - 1.0);
                let r = if three { u(5).cbrt() } else { u(5).sqrt() };
                let s = (1.0 - b * b).max(0.0).sqrt();
                let d = if three { [s * a.cos(), s * a.sin(), b] } else { [a.cos(), a.sin(), 0.0] };
                [centre[0] + radius * r * d[0], centre[1] + radius * r * d[1], centre[2] + radius * r * d[2]]
            }
            Seeding::Points { points, spread } => {
                let p = points.get(i % points.len().max(1)).copied().unwrap_or([0.0; 3]);
                let (a, r) = (u(2) * std::f64::consts::TAU, spread * u(3).sqrt());
                [p[0] + r * a.cos(), p[1] + r * a.sin(), p[2] + if self.field.dim == 3 { spread * (2.0 * u(4) - 1.0) } else { 0.0 }]
            }
        }
    }

    /// The settings as a key (all but the time).
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{:?}", self.field.program()).hash(&mut h);
        self.field.params().iter().map(|v| v.to_bits()).collect::<Vec<_>>().hash(&mut h);
        self.region.map(f64::to_bits).hash(&mut h);
        self.z_range.map(f64::to_bits).hash(&mut h);
        (self.count, self.seed).hash(&mut h);
        [self.life, self.trail, self.dt, self.t0].map(f64::to_bits).hash(&mut h);
        format!("{:?}", self.seeding).hash(&mut h);
        h.finish()
    }

    /// The frame at time `tau` (computed from the cache of these settings when it helps).
    pub fn frame(&self, tau: f64) -> Frame {
        if !tau.is_finite() || self.count() == 0 {
            return Frame::default();
        }
        let key = self.key();
        let state = cache().lock().ok().and_then(|mut c| c.remove(&key)).filter(|s| s.particles.len() == self.count());
        let mut state = state.unwrap_or_else(|| State::new(self.count(), self.trail_len()));
        let frame = self.advance(&mut state, tau);
        if let Ok(mut c) = cache().lock() {
            if c.len() >= KEEP {
                c.clear();
            }
            c.insert(key, state);
        }
        frame
    }

    /// The frame at `tau` from nothing (what [`Swarm::frame`] gives, without the cache).
    pub fn frame_fresh(&self, tau: f64) -> Frame {
        if !tau.is_finite() || self.count() == 0 {
            return Frame::default();
        }
        self.advance(&mut State::new(self.count(), self.trail_len()), tau)
    }

    fn advance(&self, state: &mut State, tau: f64) -> Frame {
        let n = self.count();
        let threads = worker_threads().min(n.div_ceil(256)).max(1);
        let per = n.div_ceil(threads);
        let mut parts: Vec<Frame> = Vec::with_capacity(threads);
        let work = |first: usize, chunk: &mut [Particle]| -> Frame {
            let mut out = Frame::default();
            let mut scratch = Vec::with_capacity(64);
            for (j, p) in chunk.iter_mut().enumerate() {
                self.one(first + j, p, tau, &mut scratch, &mut out);
            }
            out
        };
        if threads <= 1 {
            parts.push(work(0, &mut state.particles));
        } else {
            std::thread::scope(|s| {
                let hs: Vec<_> = state.particles.chunks_mut(per).enumerate().map(|(k, c)| s.spawn(move || work(k * per, c))).collect();
                for h in hs {
                    parts.push(h.join().unwrap_or_default());
                }
            });
        }
        let mut out = Frame::default();
        for p in parts {
            let base = out.pts.len() as u32;
            out.starts.extend(p.starts.iter().map(|s| s + base));
            out.pts.extend(p.pts);
            out.speed.extend(p.speed);
            out.age.extend(p.age);
        }
        out
    }

    fn one(&self, i: usize, p: &mut Particle, tau: f64, scratch: &mut Vec<f64>, out: &mut Frame) {
        let dt = self.dt();
        let (birth, k) = self.birth(i, tau);
        let mut f = |x: [f64; 3], t: f64| self.field.at(x, t, scratch);
        let age = tau - birth;
        // whole steps from the birth up to tau
        let want = ((age / dt).floor().max(0.0) as usize).min(MAX_STEPS);
        if p.life != k || p.steps > want || p.dead {
            p.reset(k, self.start(i, k));
        }
        while p.steps < want && !p.dead {
            let t = birth + p.steps as f64 * dt;
            let x = rk4_step(&mut f, p.at, t, dt);
            if !x.iter().all(|v| v.is_finite()) {
                p.dead = true;
                break;
            }
            p.at = x;
            p.steps += 1;
            p.push(x);
        }
        if p.dead {
            return;
        }
        // the head: one partial step from the latest point
        let rest = age - p.steps as f64 * dt;
        let head = if !p.dead && rest > 0.0 && rest < dt { rk4_step(&mut f, p.at, birth + p.steps as f64 * dt, rest) } else { p.at };
        if !head.iter().all(|v| v.is_finite()) {
            return;
        }
        out.starts.push(out.pts.len() as u32);
        let keep = ((self.trail.max(0.0) / dt + 1e-9).floor() as usize).min(p.ring.len().saturating_sub(1));
        let have = p.count.min(p.ring.len());
        let take = keep.min(have.saturating_sub(1));
        for j in (0..take).rev() {
            out.pts.push(p.ring[(p.head + p.ring.len() - 1 - j - 1 + p.ring.len()) % p.ring.len()]);
        }
        out.pts.push(p.at);
        if head != p.at {
            out.pts.push(head);
        }
        let v = f(head, tau);
        out.speed.push((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
        out.age.push(if self.life > 0.0 { (age / self.life).clamp(0.0, 1.0) } else { 0.5 });
    }
}

/// A particle's state between frames.
#[derive(Clone, Debug)]
struct Particle {
    life: i64,
    steps: usize,
    at: [f64; 3],
    dead: bool,
    /// The latest points (a ring; `head` is the next slot).
    ring: Vec<[f64; 3]>,
    head: usize,
    count: usize,
}

impl Particle {
    fn reset(&mut self, life: i64, at: [f64; 3]) {
        self.life = life;
        self.steps = 0;
        self.at = at;
        self.dead = false;
        self.head = 0;
        self.count = 0;
        self.push(at);
    }

    fn push(&mut self, x: [f64; 3]) {
        if self.ring.is_empty() {
            return;
        }
        self.ring[self.head] = x;
        self.head = (self.head + 1) % self.ring.len();
        self.count += 1;
    }
}

struct State {
    particles: Vec<Particle>,
}

impl State {
    fn new(n: usize, trail: usize) -> State {
        let p = Particle { life: i64::MIN, steps: 0, at: [0.0; 3], dead: false, ring: vec![[0.0; 3]; trail.max(1)], head: 0, count: 0 };
        State { particles: vec![p; n] }
    }
}

/// Swarm states kept.
const KEEP: usize = 8;

fn cache() -> &'static Mutex<HashMap<u64, State>> {
    static C: OnceLock<Mutex<HashMap<u64, State>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

// ------------------------------------------------------------------ drawing

/// How particles add up where they overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Coverage adds up to opaque; colours mix by coverage.
    Normal,
    /// Colours add up (a glow on a dark background).
    Add,
}

/// How a frame is drawn.
#[derive(Clone, Debug)]
pub struct Look {
    /// Head radius, pt.
    pub size: f64,
    /// Trail width at the head, pt (the tail narrows to a third).
    pub width: f64,
    pub opacity: f64,
    /// 256 colours by speed (or one colour repeated).
    pub palette: Vec<[u8; 3]>,
    /// Speed at the palette's end (0: the same colour for all).
    pub speed_max: f64,
    pub blend: Blend,
    /// Fade in and out over the first and last tenth of a life.
    pub fade: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { size: 1.6, width: 1.4, opacity: 1.0, palette: ramp(&SPLINX_RAMP), speed_max: 0.0, blend: Blend::Normal, fade: true }
    }
}

/// The Splinx ramp from slow to fast: deep violet, violet, lilac, sky, near white.
pub const SPLINX_RAMP: [[u8; 3]; 5] = [[0x3B, 0x39, 0x90], [0x6B, 0x67, 0xEE], [0x9C, 0x9A, 0xE8], [0x1E, 0xAA, 0xF3], [0xBD, 0xEB, 0xFF]];

/// 256 colours along stops.
pub fn ramp(stops: &[[u8; 3]]) -> Vec<[u8; 3]> {
    if stops.is_empty() {
        return vec![[255, 255, 255]; 256];
    }
    (0..256)
        .map(|i| {
            let u = i as f64 / 255.0 * (stops.len() - 1) as f64;
            let k = (u.floor() as usize).min(stops.len().saturating_sub(2));
            let f = if stops.len() == 1 { 0.0 } else { u - k as f64 };
            let (a, b) = (stops[k], stops[(k + 1).min(stops.len() - 1)]);
            [0, 1, 2].map(|c| (f64::from(a[c]) * (1.0 - f) + f64::from(b[c]) * f).round().clamp(0.0, 255.0) as u8)
        })
        .collect()
}

/// The longest a segment's box may be, in pixels (longer ones are left out, on the GPU too).
pub const MAX_SEGMENT: f64 = 512.0;

/// Fixed-point units of coverage in the sums.
pub const UNIT: f64 = 1024.0;

/// One segment to draw, in pixels: ends, radii, opacities, colour.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub ra: f64,
    pub rb: f64,
    pub oa: f64,
    pub ob: f64,
    pub rgb: [u8; 3],
    /// A round end at b (the head); otherwise the segment covers only its own slab, so joints don't double up.
    pub cap: bool,
}

/// The segments of a frame of a plane swarm over view `v`.
pub fn segments(frame: &Frame, v: &View, look: &Look) -> Vec<Seg> {
    let px = |q: [f64; 3]| [(q[0] - v.x0) / v.du, (v.y1 - q[1]) / v.du];
    let mut out = Vec::with_capacity(frame.pts.len() + frame.len());
    let head_r = (look.size * v.ppt).max(0.0);
    let width = (look.width * 0.5 * v.ppt).max(0.0);
    let op = look.opacity.clamp(0.0, 1.0);
    for i in 0..frame.len() {
        let t = frame.trail(i);
        if t.is_empty() {
            continue;
        }
        let u = if look.speed_max > 0.0 { (frame.speed.get(i).copied().unwrap_or(0.0) / look.speed_max).clamp(0.0, 1.0) } else { 1.0 };
        let rgb = look.palette.get((u * 255.0).round() as usize).copied().unwrap_or([255, 255, 255]);
        let age = frame.age.get(i).copied().unwrap_or(0.5);
        let env = if look.fade { (age / 0.1).min((1.0 - age) / 0.1).clamp(0.0, 1.0) } else { 1.0 };
        let o = op * env;
        if o <= 0.0 {
            continue;
        }
        let n = t.len();
        if n >= 2 && width > 0.0 {
            for k in 0..n - 1 {
                // tail (k = 0) thin and faint, the head full
                let (fa, fb) = (k as f64 / (n - 1) as f64, (k + 1) as f64 / (n - 1) as f64);
                out.push(Seg {
                    a: px(t[k]),
                    b: px(t[k + 1]),
                    ra: width * (0.33 + 0.67 * fa),
                    rb: width * (0.33 + 0.67 * fb),
                    oa: o * fa,
                    ob: o * fb,
                    rgb,
                    cap: false,
                });
            }
        }
        if head_r > 0.0 {
            let h = px(t[n - 1]);
            out.push(Seg { a: h, b: h, ra: head_r, rb: head_r, oa: o, ob: o, rgb, cap: true });
        }
    }
    out
}

/// A segment's coverage at pixel centre p and the opacity there, or None.
#[inline]
pub fn cover(s: &Seg, p: [f64; 2]) -> Option<f64> {
    let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
    let len2 = dx * dx + dy * dy;
    let (u, d) = if len2 <= 1e-12 {
        (1.0, ((p[0] - s.b[0]).powi(2) + (p[1] - s.b[1]).powi(2)).sqrt())
    } else {
        let u = ((p[0] - s.a[0]) * dx + (p[1] - s.a[1]) * dy) / len2;
        if !s.cap && !(0.0..1.0).contains(&u) {
            return None;
        }
        let uc = u.clamp(0.0, 1.0);
        let (qx, qy) = (s.a[0] + uc * dx, s.a[1] + uc * dy);
        (uc, ((p[0] - qx).powi(2) + (p[1] - qy).powi(2)).sqrt())
    };
    let r = s.ra + (s.rb - s.ra) * u;
    // thin lines keep their brightness: a radius under half a pixel draws a pixel-wide line, fainter
    let (r, thin) = if r < 0.5 { (0.5, r * 2.0) } else { (r, 1.0) };
    let c = (r + 0.5 - d).clamp(0.0, 1.0) * thin;
    if c <= 0.0 {
        return None;
    }
    Some(c * (s.oa + (s.ob - s.oa) * u))
}

/// Sums per pixel (alpha, r, g, b in units of [`UNIT`]) into premultiplied RGBA8.
pub fn resolve(sums: &[[u32; 4]], blend: Blend) -> Vec<u8> {
    let mut out = vec![0u8; sums.len() * 4];
    for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(sums) {
        let a = f64::from(s[0]) / UNIT;
        if a <= 0.0 {
            continue;
        }
        let rgb = [s[1], s[2], s[3]].map(|c| f64::from(c) / UNIT / 255.0);
        let (alpha, col) = match blend {
            Blend::Normal => {
                let alpha = a.min(1.0);
                (alpha, rgb.map(|c| c / a * alpha))
            }
            Blend::Add => {
                let col = rgb.map(|c| c.min(1.0));
                (col.iter().fold(a.min(1.0), |m, c| m.max(*c)), col)
            }
        };
        o[0] = (col[0] * 255.0).round().clamp(0.0, 255.0) as u8;
        o[1] = (col[1] * 255.0).round().clamp(0.0, 255.0) as u8;
        o[2] = (col[2] * 255.0).round().clamp(0.0, 255.0) as u8;
        o[3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        // premultiplied: no channel above alpha
        for c in 0..3 {
            o[c] = o[c].min(o[3]);
        }
    }
    out
}

/// A frame of a plane swarm drawn over view `v` as premultiplied RGBA8, rows from the top (None: a bad view).
pub fn render(frame: &Frame, v: &View, look: &Look) -> Option<Vec<u8>> {
    if v.w == 0 || v.h == 0 || u64::from(v.w) * u64::from(v.h) > crate::domain::MAX_PIXELS || !(v.du > 0.0 && v.du.is_finite()) {
        return None;
    }
    let segs = segments(frame, v, look);
    let (w, h) = (v.w as usize, v.h as usize);
    let mut sums = vec![[0u32; 4]; w * h];
    let threads = worker_threads().min(h.div_ceil(32)).max(1);
    let rows = h.div_ceil(threads);
    let paint = |y0: usize, band: &mut [[u32; 4]]| {
        let y1 = y0 + band.len() / w;
        for s in &segs {
            let r = s.ra.max(s.rb).max(0.5) + 1.0;
            // a segment longer than this (a particle thrown far in one step, near a singularity) is left out
            if !((s.b[0] - s.a[0]).abs() + 2.0 * r <= MAX_SEGMENT && (s.b[1] - s.a[1]).abs() + 2.0 * r <= MAX_SEGMENT) {
                continue;
            }
            let (lx, hx) = (s.a[0].min(s.b[0]) - r, s.a[0].max(s.b[0]) + r);
            let (ly, hy) = (s.a[1].min(s.b[1]) - r, s.a[1].max(s.b[1]) + r);
            if !(lx.is_finite() && hx.is_finite() && ly.is_finite() && hy.is_finite())
                || hx < 0.0
                || hy < y0 as f64
                || lx >= w as f64
                || ly >= y1 as f64
            {
                continue;
            }
            let (i0, i1) = (lx.floor().max(0.0) as usize, (hx.ceil() as usize).min(w));
            let (j0, j1) = ((ly.floor().max(y0 as f64)) as usize, (hy.ceil() as usize).min(y1));
            for j in j0..j1 {
                for i in i0..i1 {
                    if let Some(c) = cover(s, [i as f64 + 0.5, j as f64 + 0.5]) {
                        let a = (c * UNIT).round() as u32;
                        if a == 0 {
                            continue;
                        }
                        let px = &mut band[(j - y0) * w + i];
                        px[0] = px[0].saturating_add(a);
                        for k in 0..3 {
                            px[k + 1] = px[k + 1].saturating_add(a * u32::from(s.rgb[k]));
                        }
                    }
                }
            }
        }
    };
    if threads <= 1 {
        paint(0, &mut sums);
    } else {
        std::thread::scope(|sc| {
            for (k, band) in sums.chunks_mut(rows * w).enumerate() {
                let paint = &paint;
                sc.spawn(move || paint(k * rows, band));
            }
        });
    }
    Some(resolve(&sums, look.blend))
}

/// A typical speed of the field over a window at time `t`: the 90th percentile on a 32 × 32 grid (what the
/// palette's end means by default).
pub fn typical_speed(field: &Field, window: [f64; 4], t: f64) -> f64 {
    let mut s = vec![];
    let mut v: Vec<f64> = (0..32 * 32)
        .map(|k| {
            let (i, j) = ((k % 32) as f64 + 0.5, (k / 32) as f64 + 0.5);
            let q = field.at([window[0] + (window[2] - window[0]) * i / 32.0, window[1] + (window[3] - window[1]) * j / 32.0, 0.0], t, &mut s);
            (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt()
        })
        .filter(|x| x.is_finite())
        .collect();
    if v.is_empty() {
        return 1.0;
    }
    v.sort_by(f64::total_cmp);
    v[(v.len() - 1) * 9 / 10].max(1e-12)
}

/// Somewhere faster to move and draw particles: the GPU, registered once by the app. The canvas asks it first;
/// exports draw on the CPU ([`render`] of [`Swarm::frame`]), the same pixels on every machine.
pub trait Accelerator: Send + Sync {
    /// The swarm at time `tau` drawn over `v` as premultiplied RGBA8, or None when it can't (then the CPU draws).
    fn render(&self, swarm: &Swarm, tau: f64, v: &View, look: &Look) -> Option<Vec<u8>>;
}

static ACCELERATOR: OnceLock<Box<dyn Accelerator>> = OnceLock::new();

/// Register the accelerator (once; later calls are ignored).
pub fn set_accelerator(a: Box<dyn Accelerator>) {
    let _ = ACCELERATOR.set(a);
}

/// The registered accelerator, if any.
pub fn accelerator() -> Option<&'static dyn Accelerator> {
    ACCELERATOR.get().map(|a| a.as_ref())
}

/// A swarm shared by the effect and the renderer.
pub type Shared = Arc<Swarm>;

#[cfg(test)]
mod tests {
    use super::*;

    fn swarm(life: f64) -> Swarm {
        Swarm {
            field: crate::field::preset("vortex").and_then(|p| p.field()).unwrap(),
            region: [-3.0, -2.0, 3.0, 2.0],
            z_range: [0.0, 0.0],
            count: 600,
            life,
            trail: 0.3,
            dt: 0.02,
            seed: 7,
            t0: 0.0,
            seeding: Seeding::Region,
        }
    }

    #[test]
    fn frames_depend_on_the_time_alone() {
        for life in [2.0, 0.0] {
            let s = swarm(life);
            let fresh = s.frame_fresh(3.37);
            assert_eq!(fresh.len(), 600);
            // forwards through many frames, then the frame again: the same numbers
            for k in 0..40 {
                let _ = s.frame(2.5 + k as f64 / 30.0);
            }
            assert_eq!(s.frame(3.37), fresh, "life {life}");
            // backwards too
            let _ = s.frame(5.0);
            assert_eq!(s.frame(3.37), fresh);
            // a different seed moves them
            let other = Swarm { seed: 8, ..s.clone() };
            assert_ne!(other.frame_fresh(3.37), fresh);
        }
    }

    #[test]
    fn particles_follow_the_field_and_trails_are_recent() {
        let s = Swarm { life: 0.0, count: 1, seeding: Seeding::Points { points: vec![[1.0, 0.0, 0.0]], spread: 0.0 }, ..swarm(0.0) };
        let f = s.frame_fresh(1.0);
        // the same as plain RK4 from the start
        let mut sc = vec![];
        let tr = crate::ode::rk4(&mut |x, t| s.field.at(x, t, &mut sc), [1.0, 0.0, 0.0], 0.0, 0.02, 50);
        let head = *f.trail(0).last().unwrap();
        let want = *tr.x.last().unwrap();
        assert!((head[0] - want[0]).abs() < 1e-12 && (head[1] - want[1]).abs() < 1e-12, "{head:?} vs {want:?}");
        // a trail of 0.3 time units at steps of 0.02: 16 points, oldest first
        assert_eq!(f.trail(0).len(), 16);
        assert_eq!(f.trail(0)[0], tr.x[35]);
        // lives restart in the region
        let s = swarm(1.0);
        for k in 0..10 {
            let f = s.frame_fresh(k as f64 * 0.37);
            for i in 0..f.len() {
                assert!(f.age[i] >= 0.0 && f.age[i] <= 1.0);
            }
        }
        // a field that blows up loses the particle, not the frame
        let blow = Swarm { field: Field::compile("[x^3*100, 0]", 2).unwrap(), life: 0.0, ..swarm(0.0) };
        assert!(blow.frame_fresh(5.0).len() < 600);
    }

    #[test]
    fn drawing_is_the_same_on_any_number_of_threads() {
        let s = swarm(2.0);
        let f = s.frame_fresh(1.5);
        let v = View { x0: -3.0, y1: 2.0, du: 6.0 / 320.0, w: 320, h: 214, ppt: 1.0 };
        let look = Look { speed_max: typical_speed(&s.field, s.region, 1.5), ..Look::default() };
        let a = render(&f, &v, &look).unwrap();
        // the sums are integers, so drawing in the opposite order on one thread gives the same pixels
        let segs = segments(&f, &v, &look);
        let mut sums = vec![[0u32; 4]; 320 * 214];
        for s in segs.iter().rev() {
            for j in 0..214 {
                for i in 0..320 {
                    if let Some(c) = cover(s, [i as f64 + 0.5, j as f64 + 0.5]) {
                        let a = (c * UNIT).round() as u32;
                        if a == 0 {
                            continue;
                        }
                        let p = &mut sums[j * 320 + i];
                        p[0] += a;
                        for k in 0..3 {
                            p[k + 1] += a * u32::from(s.rgb[k]);
                        }
                    }
                }
            }
        }
        assert_eq!(a, resolve(&sums, look.blend));
        let lit = a.chunks(4).filter(|p| p[3] > 0).count();
        assert!(lit > 3000, "{lit} pixels drawn");
        // premultiplied
        assert!(a.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        assert!(render(&f, &View { w: 0, ..v }, &look).is_none());
    }

    /// Particles per frame (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_particles() {
        for (n, trail) in [(10_000usize, 0.4), (50_000, 0.4), (10_000, 0.0)] {
            let s = Swarm { count: n, trail, life: 3.0, dt: 0.01, ..swarm(3.0) };
            let v = View { x0: -3.2, y1: 1.8, du: 6.4 / 1920.0, w: 1920, h: 1080, ppt: 4.0 };
            let look = Look { speed_max: typical_speed(&s.field, s.region, 0.0), ..Look::default() };
            let t = std::time::Instant::now();
            let fresh = s.frame_fresh(10.0);
            let t_fresh = t.elapsed();
            let _ = s.frame(10.0);
            let t = std::time::Instant::now();
            let mut f = Frame::default();
            for k in 1..=30 {
                f = s.frame(10.0 + k as f64 / 60.0);
            }
            let t_step = t.elapsed() / 30;
            let t = std::time::Instant::now();
            let img = render(&f, &v, &look).unwrap();
            let t_draw = t.elapsed();
            println!(
                "{n:6} particles, trail {trail}: from birth {t_fresh:?}, next frame {t_step:?}, draw 1920×1080 {t_draw:?} ({} pts, {} threads, {})",
                fresh.pts.len(),
                worker_threads(),
                img.len()
            );
        }
    }
}
