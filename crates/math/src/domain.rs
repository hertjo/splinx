//! Domain colouring: every point coloured by the phase of f(z), the modulus shown as contour rings, as
//! `splinx.math.domain.colorize` paints it (so native pictures match the Python figures).
//!
//! - The phase φ = arg f picks the colour on a cyclic loop: the Splinx loop (sky, lilac, violet, deep, walked at an
//!   even speed in OKLab), a perceptual hue circle (constant lightness and chroma in OKLCh) or the classic HSV hue
//!   circle (red at φ = 0).
//! - The modulus as rings |f| = b^k darkened toward the background (`lines`), a sawtooth brightening from one level to
//!   the next (`shade`), or nothing. Lines are a constant width in pt: the distance to the nearest level is divided by
//!   |∇ ln|f||, taken from neighbouring pixels, and where levels crowd closer than about 3 pt (near a zero or a pole)
//!   they fade out instead of turning into a smudge. Phase lines arg f = 2πk/n use the same gradient (Cauchy–Riemann:
//!   |∇ arg f| = |∇ ln|f||).
//! - Zeros and poles can be marked: a ring round each zero, a cross on each pole ([`crate::zeros_poles`]).
//!
//! Pixels are computed on a grid one pixel wider all round than asked, so a region rendered in tiles shows no seams.

use std::sync::OnceLock;

use crate::complex::C;
use crate::expr::Program;
use crate::zeros::{Root, zeros_poles};

/// The phase loop's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Palette {
    /// Sky, lilac, violet, deep (the maths theme), mixed in OKLab at an even speed.
    Splinx,
    /// A hue circle at constant OKLCh lightness and chroma: equal steps of phase look equally different.
    Perceptual,
    /// The HSV hue circle, red at φ = 0.
    Classic,
}

/// How the modulus is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modulus {
    Lines,
    Shade,
    None,
}

/// How a domain colouring looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub palette: Palette,
    pub modulus: Modulus,
    /// Ratio between neighbouring modulus levels (> 1).
    pub base: f64,
    /// Phase lines per turn (0: none).
    pub phase_lines: u32,
    /// Line width, pt.
    pub line_width: f64,
    /// How dark lines are, 0–1.
    pub strength: f64,
    /// Brightness of the phase colours.
    pub brightness: f64,
    /// Lines darken toward it; non-finite values show it.
    pub background: [u8; 3],
    /// Mark zeros (rings) and poles (crosses).
    pub marks: bool,
    /// The marks' colour.
    pub mark_colour: [u8; 3],
}

impl Default for Look {
    fn default() -> Self {
        Look {
            palette: Palette::Splinx,
            modulus: Modulus::Lines,
            base: 2.0,
            phase_lines: 0,
            line_width: 1.1,
            strength: 0.55,
            brightness: 0.92,
            background: [0x08, 0x07, 0x2A],
            marks: false,
            mark_colour: [0xFF, 0xFF, 0xFF],
        }
    }
}

/// A domain colouring: functions in sequence with a `step` between them (step 1.5 is halfway from the second
/// to the third, value by value), and the look.
#[derive(Clone, Debug)]
pub struct Domain {
    /// The functions and their parameter values.
    pub functions: Vec<(Program, Vec<C>)>,
    pub step: f64,
    pub look: Look,
}

/// The pixels to colour: column 0's centre is at data `x0 + du/2`, row 0's (the top) at `y1 − du/2`, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x0: f64,
    pub y1: f64,
    /// Data units per pixel.
    pub du: f64,
    pub w: u32,
    pub h: u32,
    /// Pixels per pt (line widths and marks are in pt).
    pub ppt: f64,
}

/// The most pixels one view may have.
pub const MAX_PIXELS: u64 = 40_000_000;

impl View {
    /// The data window `[x0, y0, x1, y1]` the pixels cover.
    pub fn window(&self) -> [f64; 4] {
        let (w, h) = (f64::from(self.w) * self.du, f64::from(self.h) * self.du);
        [self.x0, self.y1 - h, self.x0 + w, self.y1]
    }

    /// The centre of pixel (i, j), allowing one pixel outside on each side (i, j from −1).
    pub fn at(&self, i: i64, j: i64) -> C {
        C { re: self.x0 + (i as f64 + 0.5) * self.du, im: self.y1 - (j as f64 + 0.5) * self.du }
    }

    fn ok(&self) -> bool {
        self.w > 0
            && self.h > 0
            && u64::from(self.w) * u64::from(self.h) <= MAX_PIXELS
            && self.du.is_finite()
            && self.du > 0.0
            && self.x0.is_finite()
            && self.y1.is_finite()
            && self.ppt.is_finite()
            && self.ppt > 0.0
    }
}

/// How many threads colouring uses: `RAYON_NUM_THREADS` when set to a positive number, else one fewer than the
/// cores; one on the web.
pub fn worker_threads() -> usize {
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::env::var("RAYON_NUM_THREADS").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n > 0).unwrap_or(cores.saturating_sub(1).max(1))
}

/// Run `f(first_row, rows)` over `rows` split in bands across the worker threads.
fn bands<T: Send>(out: &mut [T], row_len: usize, f: &(dyn Fn(usize, &mut [T]) + Sync)) {
    let rows = out.len().checked_div(row_len).unwrap_or(0);
    let threads = worker_threads().min(rows.max(1));
    if threads <= 1 || rows < 16 {
        f(0, out);
        return;
    }
    let per = rows.div_ceil(threads);
    std::thread::scope(|s| {
        for (k, chunk) in out.chunks_mut(per * row_len).enumerate() {
            s.spawn(move || f(k * per, chunk));
        }
    });
}

impl Domain {
    /// A domain colouring of one function.
    pub fn of(program: Program, params: Vec<C>, look: Look) -> Domain {
        Domain { functions: vec![(program, params)], step: 0.0, look }
    }

    /// The step split into the function before and the share of the next (clamped to the sequence).
    fn stage(&self) -> (usize, f64) {
        let last = self.functions.len().saturating_sub(1);
        let s = if self.step.is_finite() { self.step.clamp(0.0, last as f64) } else { 0.0 };
        let k = (s.floor() as usize).min(last.saturating_sub(1));
        if last == 0 { (0, 0.0) } else { (k, s - k as f64) }
    }

    /// The value at z: the function of the step, or the blend of its two neighbours.
    pub fn value_with(&self, z: C, scratch: &mut Vec<C>) -> C {
        let (k, s) = self.stage();
        let eval = |k: usize, scratch: &mut Vec<C>| self.functions.get(k).map_or(C::ZERO, |(p, v)| p.eval_with(z, v, scratch));
        if s <= 0.0 {
            return eval(k, scratch);
        }
        if s >= 1.0 {
            return eval(k + 1, scratch);
        }
        let (a, b) = (eval(k, scratch), eval(k + 1, scratch));
        a * (1.0 - s) + b * s
    }

    /// The values at the pixels of `v` and one pixel round them: `(w + 2) × (h + 2)`, row by row from the top.
    pub fn values(&self, v: &View) -> Vec<C> {
        let row = v.w as usize + 2;
        let mut out = vec![C::ZERO; row * (v.h as usize + 2)];
        bands(&mut out, row, &|first, chunk: &mut [C]| {
            let mut scratch = Vec::with_capacity(64);
            for (r, line) in chunk.chunks_mut(row).enumerate() {
                let j = (first + r) as i64 - 1;
                for (i, px) in line.iter_mut().enumerate() {
                    *px = self.value_with(v.at(i as i64 - 1, j), &mut scratch);
                }
            }
        });
        out
    }

    /// The zeros and poles in view (when marks are on).
    pub fn marks(&self, v: &View) -> Vec<Root> {
        if !self.look.marks || !v.ok() {
            return vec![];
        }
        let f = |z: C| self.value_with(z, &mut Vec::with_capacity(16));
        // cells of about 12 px, at most 96 across
        let cells = ((v.w.max(v.h) / 12).clamp(8, 96)) as usize;
        let win = v.window();
        // a margin of a mark's size, so a mark half in view shows
        let m = 8.0 / v.ppt * v.du;
        zeros_poles(&f, [win[0] - m, win[1] - m, win[2] + m, win[3] + m], cells)
    }

    /// The colouring of `v` as straight RGBA8, rows from the top (None: an empty or too large view).
    pub fn render(&self, v: &View) -> Option<Vec<u8>> {
        if !v.ok() {
            return None;
        }
        let vals = self.values(v);
        let mut rgba = colour(&self.look, &vals, v);
        draw_marks(&mut rgba, v, &self.marks(v), &self.look);
        Some(rgba)
    }
}

// ------------------------------------------------------------------ colours

fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn lin_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// sRGB (0–1) to OKLab.
pub fn oklab(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(srgb_to_lin);
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

/// OKLab to sRGB (0–1, clipped).
pub fn from_oklab(lab: [f64; 3]) -> [f64; 3] {
    let [l, a, b] = lab;
    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
        -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701 * s3,
    ]
    .map(lin_to_srgb)
}

fn hex(c: u32) -> [f64; 3] {
    [((c >> 16) & 0xFF) as f64 / 255.0, ((c >> 8) & 0xFF) as f64 / 255.0, (c & 0xFF) as f64 / 255.0]
}

/// Entries in a phase table.
pub const LUT: usize = 256;

fn build_lut(p: Palette) -> Vec<[u8; 3]> {
    let round = |rgb: [f64; 3]| rgb.map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8);
    match p {
        Palette::Splinx => {
            // sky, lilac, violet, deep and back to sky, at an even speed in OKLab (as phase_lut)
            let stops: Vec<[f64; 3]> = [0x1E_AA_F3, 0xC9_C6_FF, 0x6B_67_EE, 0x1B_3F_8F].into_iter().map(|c| oklab(hex(c))).collect();
            let mut at = vec![0.0];
            for k in 0..stops.len() {
                let (a, b) = (stops[k], stops[(k + 1) % stops.len()]);
                let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                at.push(at[k] + d);
            }
            let total = at[stops.len()];
            (0..LUT)
                .map(|n| {
                    let s = n as f64 / LUT as f64 * total;
                    let k = (0..stops.len()).rfind(|&k| at[k] <= s).unwrap_or(0);
                    let (a, b) = (stops[k], stops[(k + 1) % stops.len()]);
                    let span = at[k + 1] - at[k];
                    let t = if span > 0.0 { (s - at[k]) / span } else { 0.0 };
                    round(from_oklab([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]))
                })
                .collect()
        }
        Palette::Perceptual => (0..LUT)
            .map(|n| {
                // OKLCh L 0.72, C 0.125, hue from 30° (orange-red at φ = 0) counter-clockwise; in sRGB's gamut
                let h = (30.0 + 360.0 * n as f64 / LUT as f64).to_radians();
                round(from_oklab([0.72, 0.125 * h.cos(), 0.125 * h.sin()]))
            })
            .collect(),
        Palette::Classic => (0..LUT)
            .map(|n| {
                let h = 6.0 * n as f64 / LUT as f64;
                let x = 1.0 - ((h % 2.0) - 1.0).abs();
                let rgb = match h as u32 {
                    0 => [1.0, x, 0.0],
                    1 => [x, 1.0, 0.0],
                    2 => [0.0, 1.0, x],
                    3 => [0.0, x, 1.0],
                    4 => [x, 0.0, 1.0],
                    _ => [1.0, 0.0, x],
                };
                round(rgb)
            })
            .collect(),
    }
}

/// The phase table of a palette: entry ⌊256 φ/2π⌋ for φ mod 2π.
pub fn lut(p: Palette) -> &'static [[u8; 3]] {
    static TABLES: [OnceLock<Vec<[u8; 3]>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let k = match p {
        Palette::Splinx => 0,
        Palette::Perceptual => 1,
        Palette::Classic => 2,
    };
    TABLES[k].get_or_init(|| build_lut(p))
}

/// How much of a pixel a level line covers (as `domain._coverage`): `d` the distance to the nearest level in levels,
/// `gl` levels per pixel, `width` pt at `ppt` pixels per pt, faded where levels come closer than about 3 pt.
pub fn coverage(d: f64, gl: f64, width: f64, ppt: f64) -> f64 {
    let gl = gl.max(1e-12);
    let px = d / gl;
    let cov = (0.5 * width * ppt + 0.5 - px).clamp(0.0, 1.0);
    let spacing = 1.0 / gl / ppt;
    let fade = ((spacing - 2.5) / 3.0).clamp(0.0, 1.0);
    cov * fade
}

/// The colour of one pixel from its value `w`, ln|f| at it `l` and |∇ ln|f|| per pixel `g`.
pub fn pixel(look: &Look, table: &[[u8; 3]], w: C, l: f64, g: f64, ppt: f64) -> [u8; 3] {
    let bg = look.background.map(f64::from);
    if !w.is_finite() {
        return look.background;
    }
    let ph = w.arg();
    let ph = if ph.is_finite() { ph } else { 0.0 };
    let k = ((ph.rem_euclid(std::f64::consts::TAU) * (LUT as f64 / std::f64::consts::TAU)) as usize).min(LUT - 1);
    let c = table.get(k).copied().unwrap_or([0, 0, 0]);
    let mut rgb = c.map(|v| f64::from(v) * look.brightness);
    let lines = look.modulus == Modulus::Lines;
    if lines || look.phase_lines > 0 {
        let mut dark: f64 = 0.0;
        if lines && look.base > 1.0 {
            let lb = look.base.ln();
            let q = l / lb;
            dark = dark.max(coverage((q - q.round()).abs(), g / lb, look.line_width, ppt));
        }
        if look.phase_lines > 0 {
            let n = f64::from(look.phase_lines) / std::f64::consts::TAU;
            let q = ph * n;
            dark = dark.max(coverage((q - q.round()).abs(), g * n, look.line_width, ppt));
        }
        let a = look.strength.clamp(0.0, 1.0) * dark;
        for (c, b) in rgb.iter_mut().zip(bg) {
            *c = *c * (1.0 - a) + b * a;
        }
    } else if look.modulus == Modulus::Shade && look.base > 1.0 {
        let q = l / look.base.ln();
        let fr = q - q.floor();
        for c in rgb.iter_mut() {
            *c *= 0.72 + 0.28 * fr;
        }
    }
    rgb.map(|c| (c + 0.5).clamp(0.0, 255.0) as u8)
}

/// Colour the pixels of `v` from their values `vals` (`(w + 2) × (h + 2)`, see [`Domain::values`]): straight RGBA8.
pub fn colour(look: &Look, vals: &[C], v: &View) -> Vec<u8> {
    let (w, h) = (v.w as usize, v.h as usize);
    let row = w + 2;
    let table = lut(look.palette);
    let ln_abs = |i: usize, j: usize| {
        let l = vals.get(j * row + i).map_or(0.0, |z| z.abs().ln());
        if l.is_finite() { l } else { 0.0 }
    };
    let mut out = vec![0u8; w * h * 4];
    bands(&mut out, w * 4, &|first, chunk: &mut [u8]| {
        for (r, line) in chunk.chunks_mut(w * 4).enumerate() {
            let j = first + r + 1;
            for (i, px) in line.chunks_mut(4).enumerate() {
                let i = i + 1;
                let z = vals.get(j * row + i).copied().unwrap_or_default();
                let l = ln_abs(i, j);
                let gx = 0.5 * (ln_abs(i + 1, j) - ln_abs(i - 1, j));
                let gy = 0.5 * (ln_abs(i, j + 1) - ln_abs(i, j - 1));
                let c = pixel(look, table, z, l, gx.hypot(gy), v.ppt);
                px.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    });
    out
}

/// Draw the marks of `roots` into `rgba` (the pixels of `v`): a ring round each zero (two for a double one, …),
/// a cross on each pole, in the mark colour with a thin dark edge.
pub fn draw_marks(rgba: &mut [u8], v: &View, roots: &[Root], look: &Look) {
    if roots.is_empty() || !v.ok() {
        return;
    }
    let (w, h) = (i64::from(v.w), i64::from(v.h));
    let pt = v.ppt;
    let (r0, width, arm) = (4.5 * pt, 1.6 * pt, 5.0 * pt);
    for root in roots {
        // the root in pixels (fractional, from the top left corner)
        let px = (root.at.re - v.x0) / v.du;
        let py = (v.y1 - root.at.im) / v.du;
        if !(px.is_finite() && py.is_finite()) {
            continue;
        }
        let rings = root.order.unsigned_abs().clamp(1, 3) as f64;
        let reach = if root.order > 0 { r0 + (rings - 1.0) * 3.0 * pt + width } else { arm + width } + 2.0;
        let (i0, i1) = (((px - reach).floor() as i64).max(0), ((px + reach).ceil() as i64).min(w - 1));
        let (j0, j1) = (((py - reach).floor() as i64).max(0), ((py + reach).ceil() as i64).min(h - 1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (dx, dy) = (i as f64 + 0.5 - px, j as f64 + 0.5 - py);
                // distance to the mark's centre line, pixels
                let dist = if root.order > 0 {
                    let r = dx.hypot(dy);
                    (0..rings as u32).map(|k| (r - (r0 + f64::from(k) * 3.0 * pt)).abs()).fold(f64::INFINITY, f64::min)
                } else {
                    let along = |ux: f64, uy: f64| {
                        let t = (dx * ux + dy * uy).clamp(-arm, arm);
                        (dx - t * ux).hypot(dy - t * uy)
                    };
                    let s = std::f64::consts::FRAC_1_SQRT_2;
                    along(s, s).min(along(s, -s))
                };
                let core = (0.5 * width + 0.5 - dist).clamp(0.0, 1.0);
                let edge = (0.5 * width + 0.8 * pt + 0.5 - dist).clamp(0.0, 1.0);
                if edge <= 0.0 {
                    continue;
                }
                let k = ((j * w + i) * 4) as usize;
                let Some(px) = rgba.get_mut(k..k + 3) else { continue };
                for (c, (m, b)) in px.iter_mut().zip(look.mark_colour.iter().zip(look.background.iter())) {
                    let under = f64::from(*c) * (1.0 - edge) + f64::from(*b) * edge;
                    *c = (under * (1.0 - core) + f64::from(*m) * core + 0.5).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Somewhere faster to colour: the GPU (the `splinx-gpu` crate), registered once by the app. The canvas asks it
/// first; exports colour on the CPU ([`Domain::render`]), bit for bit the same on every machine.
pub trait Accelerator: Send + Sync {
    /// The colouring of `v` as straight RGBA8 (marks drawn), or None when it can't (then the CPU colours).
    fn render(&self, d: &Domain, v: &View) -> Option<Vec<u8>>;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::c;

    fn domain(src: &str, look: Look) -> Domain {
        Domain::of(Program::compile(src).unwrap(), vec![], look)
    }

    /// The 64 × 48 view of [−2, 2] × [−1.5, 1.5] at 2 pixels per pt.
    const VIEW: View = View { x0: -2.0, y1: 1.5, du: 4.0 / 64.0, w: 64, h: 48, ppt: 2.0 };

    fn at(rgba: &[u8], i: usize, j: usize) -> [u8; 3] {
        let k = (j * 64 + i) * 4;
        [rgba[k], rgba[k + 1], rgba[k + 2]]
    }

    #[track_caller]
    fn near(a: [u8; 3], b: [u8; 3]) {
        assert!(a.iter().zip(b).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= 1), "{a:?} vs {b:?}");
    }

    #[test]
    fn the_phase_loop_matches_python() {
        // splinx.math.theme.phase_lut(256) at 0, 64, 128, 192, 255
        let t = lut(Palette::Splinx);
        for (k, want) in [(0, [30, 170, 243]), (64, [178, 178, 252]), (128, [96, 97, 224]), (192, [29, 85, 164]), (255, [30, 169, 242])] {
            near(t[k], want);
        }
        // the other loops are cyclic too, and differ
        for p in [Palette::Perceptual, Palette::Classic] {
            let t = lut(p);
            assert!(t[0].iter().zip(t[255]).all(|(a, b)| (i32::from(*a) - i32::from(b)).abs() < 12));
            assert_ne!(t[0], t[128]);
        }
        assert_eq!(lut(Palette::Classic)[0], [255, 0, 0]);
    }

    #[test]
    fn colours_match_python_colorize() {
        // splinx.math.domain.colorize of (z²−1)/(z²+1) on the same pixels (modulus lines, ppt 2), sampled
        let want: [(usize, usize, [u8; 3]); 20] = [
            (51, 44, [18, 67, 119]),
            (6, 1, [28, 133, 202]),
            (12, 4, [17, 59, 110]),
            (15, 45, [131, 171, 230]),
            (12, 44, [69, 90, 138]),
            (50, 14, [155, 169, 223]),
            (54, 7, [125, 170, 229]),
            (37, 15, [122, 123, 225]),
            (21, 31, [143, 144, 229]),
            (27, 27, [79, 77, 177]),
            (39, 12, [147, 148, 230]),
            (30, 22, [44, 44, 115]),
            (17, 9, [22, 75, 136]),
            (43, 22, [106, 105, 221]),
            (29, 24, [71, 71, 169]),
            (25, 18, [57, 71, 164]),
            (27, 28, [85, 83, 185]),
            (46, 10, [148, 147, 195]),
            (47, 28, [27, 79, 152]),
            (54, 31, [21, 85, 143]),
        ];
        let rgba = domain("(z^2 - 1)/(z^2 + 1)", Look::default()).render(&VIEW).unwrap();
        for (i, j, c) in want {
            near(at(&rgba, i, j), c);
        }
        // phase lines (6 a turn) with shade asked for: lines win, as in Python
        let look = Look { modulus: Modulus::Shade, phase_lines: 6, ..Look::default() };
        let rgba = domain("(z^2 - 1)/(z^2 + 1)", look).render(&VIEW).unwrap();
        for (i, j, c) in
            [(51, 44, [28, 124, 193]), (50, 14, [92, 100, 145]), (21, 31, [117, 117, 193]), (30, 22, [64, 65, 157]), (17, 9, [17, 49, 101])]
        {
            near(at(&rgba, i, j), c);
        }
    }

    #[test]
    fn poles_and_cuts_stay_clean() {
        // a pole right on a pixel centre shows the background; its neighbours are coloured, with no lines smeared
        let v = View { x0: -1.0, y1: 1.0, du: 2.0 / 41.0, w: 41, h: 41, ppt: 1.0 };
        let look = Look::default();
        let rgba = domain("1/z", look.clone()).render(&v).unwrap();
        let px = |i: usize, j: usize| {
            let k = (j * 41 + i) * 4;
            [rgba[k], rgba[k + 1], rgba[k + 2]]
        };
        assert_eq!(px(20, 20), look.background);
        // round the pole, levels crowd, so the lines fade out: pure phase colours there
        let t = lut(Palette::Splinx);
        let plain = |w: C| {
            t[((w.arg().rem_euclid(std::f64::consts::TAU) * 256.0 / std::f64::consts::TAU) as usize).min(255)]
                .map(|c| (f64::from(c) * 0.92 + 0.5) as u8)
        };
        near(px(21, 20), plain(C::ONE / v.at(21, 20)));
        // log z across its cut: every pixel finite, the modulus rings continuous (no dark seam along the cut)
        let rgba = domain("log(z)", look.clone()).render(&v).unwrap();
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
        let dark = |i: usize, j: usize| {
            let k = (j * 41 + i) * 4;
            u32::from(rgba[k]) + u32::from(rgba[k + 1]) + u32::from(rgba[k + 2])
        };
        let seam: u32 = (2..15).map(|i| dark(i, 20)).sum::<u32>() / 13;
        let off: u32 = (2..15).map(|i| dark(i, 14)).sum::<u32>() / 13;
        assert!(seam + 60 > off, "a seam along the cut: {seam} vs {off}");
    }

    #[test]
    fn marks_ring_zeros_and_cross_poles() {
        let look = Look { marks: true, modulus: Modulus::None, ..Look::default() };
        let d = domain("(z - 1) / (z + 1)", look);
        let v = View { x0: -2.0, y1: 1.0, du: 4.0 / 80.0, w: 80, h: 40, ppt: 2.0 };
        let roots = d.marks(&v);
        assert_eq!(roots.len(), 2);
        let rgba = d.render(&v).unwrap();
        let white = |i: usize, j: usize| {
            let k = (j * 80 + i) * 4;
            rgba[k] > 240 && rgba[k + 1] > 240 && rgba[k + 2] > 240
        };
        // the zero at 1 (pixel 60, 20): ring 4.5 pt = 9 px out, centre untouched
        assert!(white(60 + 9, 20) && white(60, 20 - 9) && !white(60, 20));
        // the pole at −1 (pixel 20, 20): its cross covers the centre and the diagonals
        assert!(white(20, 20) && white(20 + 5, 20 + 5) && !white(20 + 9, 20));
    }

    #[test]
    fn steps_blend_functions_and_tiles_join() {
        let mut d = domain("z", Look::default());
        d.functions.push((Program::compile("z^2").unwrap(), vec![]));
        d.step = 0.5;
        let z = c(0.3, 0.7);
        let got = d.value_with(z, &mut vec![]);
        assert!((got - (z * 0.5 + z * z * 0.5)).abs() < 1e-15);
        d.step = 7.0;
        assert_eq!(d.value_with(z, &mut vec![]), z * z);
        // a view rendered whole is the same as its two halves
        let whole = d.render(&VIEW).unwrap();
        let left = d.render(&View { w: 32, ..VIEW }).unwrap();
        let right = d.render(&View { x0: VIEW.x0 + 32.0 * VIEW.du, w: 32, ..VIEW }).unwrap();
        for j in 0..48 {
            assert_eq!(&whole[j * 256..j * 256 + 128], &left[j * 128..(j + 1) * 128]);
            assert_eq!(&whole[j * 256 + 128..(j + 1) * 256], &right[j * 128..(j + 1) * 128]);
        }
        // and the same every time (threads or not)
        assert_eq!(whole, d.render(&VIEW).unwrap());
        assert!(d.render(&View { w: 0, ..VIEW }).is_none());
    }

    /// ms per frame on the CPU (run with `--ignored --nocapture`, release; RAYON_NUM_THREADS caps the threads).
    #[test]
    #[ignore]
    fn bench_cpu() {
        for (w, h) in [(960u32, 540u32), (1920, 1080)] {
            for src in ["(z^2 - 1)/(z^2 + 1)", "exp(z) * sin(z) + 1/z", "gamma(z)", "zeta(z)"] {
                let d = domain(src, Look::default());
                let v = View { x0: -4.0, y1: 2.25, du: 8.0 / f64::from(w), w, h, ppt: 1.0 };
                let _ = d.render(&v);
                let t = std::time::Instant::now();
                let n = 3;
                for _ in 0..n {
                    let _ = d.render(&v);
                }
                println!("{w}x{h} {src:24} {:7.1} ms ({} threads)", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n), worker_threads());
            }
        }
    }
}
