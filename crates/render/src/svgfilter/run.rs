//! The filter primitive interpreter: runs a [`Filter`]'s primitives on premultiplied RGBA pixels,
//! as Filter Effects Module Level 1 describes them (<https://www.w3.org/TR/filter-effects-1/>).
//!
//! Every image covers the same pixel grid (the part of the filter region being drawn). Each
//! primitive reads its inputs converted to its colour space (sRGB or linear RGB), computes, and
//! its result is cut to its subregion. A result is dropped after its last use, so a long chain
//! holds only the images still needed.

use splinx_effects::svg_filter::{BlendOp, CompositeOp, Convolve, Edge, Filter, Input, Kind, Len, Light, Lighting, Primitive, Transfer};
use splinx_geom::Rect;

use super::noise::Noise;

/// A premultiplied RGBA image, 0..1 per channel, in sRGB or linear RGB.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 4]>,
    pub linear: bool,
}

impl Img {
    pub(crate) fn new(w: usize, h: usize, linear: bool) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h], linear }
    }

    /// This image in linear RGB (`linear`) or sRGB.
    fn into_space(mut self, linear: bool) -> Self {
        if self.linear == linear {
            return self;
        }
        let lut = if linear { &luts().to_linear } else { &luts().to_srgb };
        for p in &mut self.px {
            let a = p[3];
            if a <= 0.0 {
                continue;
            }
            for c in &mut p[..3] {
                *c = lookup(lut, *c / a) * a;
            }
        }
        self.linear = linear;
        self
    }

    /// Transparent outside `r` (pixel coordinates).
    fn clip(&mut self, r: PxRect) {
        let (x0, y0, x1, y1) = r.ints(self.w, self.h);
        if (x0, y0, x1, y1) == (0, 0, self.w, self.h) {
            return;
        }
        for y in 0..self.h {
            let row = &mut self.px[y * self.w..(y + 1) * self.w];
            if y < y0 || y >= y1 {
                row.fill([0.0; 4]);
            } else {
                row[..x0.min(self.w)].fill([0.0; 4]);
                row[x1.max(x0).min(self.w)..].fill([0.0; 4]);
            }
        }
    }

    fn at(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h { [0.0; 4] } else { self.px[y as usize * self.w + x as usize] }
    }

    /// Bilinear sample at pixel coordinates (`x`, `y`) (pixel centres at +0.5), with `edge` past
    /// the borders.
    fn sample(&self, x: f64, y: f64, edge: Edge) -> [f32; 4] {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
        let get = |x: f64, y: f64| -> [f32; 4] {
            let (w, h) = (self.w as isize, self.h as isize);
            let (mut xi, mut yi) = (x as isize, y as isize);
            match edge {
                Edge::None => return self.at(xi, yi),
                Edge::Duplicate => {
                    xi = xi.clamp(0, w - 1);
                    yi = yi.clamp(0, h - 1);
                }
                Edge::Wrap => {
                    xi = xi.rem_euclid(w);
                    yi = yi.rem_euclid(h);
                }
            }
            self.px[yi as usize * self.w + xi as usize]
        };
        if tx == 0.0 && ty == 0.0 {
            return get(x0, y0);
        }
        let (a, b, c, d) = (get(x0, y0), get(x0 + 1.0, y0), get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * tx;
            let bottom = c[i] + (d[i] - c[i]) * tx;
            top + (bottom - top) * ty
        })
    }
}

/// sRGB ↔ linear lookup tables (4096 steps, linearly interpolated).
struct Luts {
    to_linear: Vec<f32>,
    to_srgb: Vec<f32>,
}

const LUT_STEPS: usize = 4096;

fn luts() -> &'static Luts {
    static L: std::sync::OnceLock<Luts> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let f = |g: fn(f64) -> f64| (0..=LUT_STEPS).map(|i| g(i as f64 / LUT_STEPS as f64) as f32).collect();
        Luts {
            to_linear: f(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }),
            to_srgb: f(|c| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }),
        }
    })
}

fn lookup(lut: &[f32], c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0) * LUT_STEPS as f32;
    let i = (x as usize).min(LUT_STEPS - 1);
    lut[i] + (lut[i + 1] - lut[i]) * (x - i as f32)
}

/// An sRGB colour 0..1 in linear RGB (`linear`) or as it is.
fn in_space(c: [f32; 3], linear: bool) -> [f32; 3] {
    if linear { c.map(|v| lookup(&luts().to_linear, v)) } else { c }
}

/// A rectangle in pixel coordinates of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PxRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl PxRect {
    /// The pixels whose centres lie inside, clamped to a `w` × `h` grid: x0, y0, x1, y1 (end
    /// exclusive).
    fn ints(&self, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let c = |v: f64, max: usize| v.round().clamp(0.0, max as f64) as usize;
        (c(self.x0, w), c(self.y0, h), c(self.x1, w), c(self.y1, h))
    }

    fn union(self, o: PxRect) -> PxRect {
        PxRect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
}

/// How the pixel grid lies in the filter's user space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Space {
    /// Pixels per user unit.
    pub ppu: f64,
    /// The user-space point at the grid's top-left corner.
    pub corner: (f64, f64),
    /// The object's box in user space.
    pub bbox: Rect,
    /// The filter region in user space.
    pub region: Rect,
}

impl Space {
    fn px_x(&self, ux: f64) -> f64 {
        (ux - self.corner.0) * self.ppu
    }
    fn px_y(&self, uy: f64) -> f64 {
        (uy - self.corner.1) * self.ppu
    }
    fn user_of(&self, x: f64, y: f64) -> (f64, f64) {
        (self.corner.0 + x / self.ppu, self.corner.1 + y / self.ppu)
    }
    fn px_rect(&self, r: Rect) -> PxRect {
        PxRect { x0: self.px_x(r.x0), y0: self.px_y(r.y0), x1: self.px_x(r.x1), y1: self.px_y(r.y1) }
    }
}

/// Lengths of primitive units in pixels: x and y.
#[derive(Clone, Copy)]
struct Units {
    kx: f64,
    ky: f64,
}

/// Run `filter` on `source` (the object drawn on the grid, premultiplied sRGB) → the filter's
/// result on the same grid, premultiplied sRGB, cut to the filter region.
pub(crate) fn run(filter: &Filter, source: Img, space: &Space) -> Img {
    let (w, h) = (source.w, source.h);
    let units = if filter.box_units {
        Units { kx: space.bbox.width() * space.ppu, ky: space.bbox.height() * space.ppu }
    } else {
        Units { kx: space.ppu, ky: space.ppu }
    };
    let region = space.px_rect(space.region);
    let prims = &filter.primitives;
    // The last primitive that reads each result: it may take the image instead of copying it.
    let mut last_use = vec![usize::MAX; prims.len()];
    for (i, p) in prims.iter().enumerate() {
        for inp in &p.inputs {
            if let Input::Result(k) = inp {
                last_use[*k] = i;
            }
        }
    }
    let mut results: Vec<Option<Img>> = vec![None; prims.len()];
    let mut subregions: Vec<PxRect> = Vec::with_capacity(prims.len());
    let source_alpha = {
        let mut a = Img::new(w, h, false);
        for (o, s) in a.px.iter_mut().zip(&source.px) {
            o[3] = s[3];
        }
        a
    };
    let mut linear_source: Option<Img> = None;
    for (i, p) in prims.iter().enumerate() {
        let sub = subregion(p, &subregions, region, space);
        let mut get = |inp: Input, linear: bool| -> Img {
            match inp {
                Input::SourceGraphic if linear => linear_source.get_or_insert_with(|| source.clone().into_space(true)).clone(),
                Input::SourceGraphic => source.clone(),
                Input::SourceAlpha => Img { linear, ..source_alpha.clone() },
                Input::Transparent => Img::new(w, h, linear),
                Input::Result(k) => {
                    // The last primitive to read a result takes it, unless it reads it more than once.
                    let once = p.inputs.iter().filter(|x| **x == Input::Result(k)).count() == 1;
                    let img = if last_use[k] == i && once { results[k].take() } else { results[k].clone() };
                    img.unwrap_or_else(|| Img::new(w, h, linear)).into_space(linear)
                }
            }
        };
        // `feTile` repeats its input's subregion.
        let tile_from = match p.inputs.first() {
            Some(Input::Result(k)) => subregions.get(*k).copied().unwrap_or(region),
            _ => region,
        };
        let mut out = primitive(p, &mut get, (w, h), units, space, (sub, tile_from));
        out.clip(sub);
        subregions.push(sub);
        results[i] = Some(out);
    }
    let mut out = results.pop().flatten().unwrap_or_else(|| Img::new(w, h, false)).into_space(false);
    out.clip(region);
    out
}

/// The primitive's subregion in pixels: its x, y, width and height where given, the union of its
/// inputs' subregions (the filter region for the standard inputs, or with no inputs) otherwise.
fn subregion(p: &Primitive, earlier: &[PxRect], region: PxRect, space: &Space) -> PxRect {
    let mut d: Option<PxRect> = None;
    for inp in &p.inputs {
        let r = match inp {
            Input::Result(k) => earlier.get(*k).copied().unwrap_or(region),
            _ => region,
        };
        d = Some(d.map_or(r, |d| d.union(r)));
    }
    let d = match (&p.kind, d) {
        // A tile fills the filter region.
        (Kind::Tile, _) | (_, None) => region,
        (_, Some(d)) => d,
    };
    let b = space.bbox;
    // A position (`from` the box's corner) or a length, in user units.
    let user = |l: Len, from: f64, size: f64| match l {
        Len::User(v) => v,
        Len::Box(k) => from + k * size,
    };
    let [x, y, wd, ht] = p.subregion;
    let mut r = d;
    if let Some(x) = x {
        let ux = user(x, b.x0, b.width());
        let shift = space.px_x(ux) - r.x0;
        r.x0 += shift;
        if wd.is_none() {
            r.x1 += shift;
        }
    }
    if let Some(y) = y {
        let uy = user(y, b.y0, b.height());
        let shift = space.px_y(uy) - r.y0;
        r.y0 += shift;
        if ht.is_none() {
            r.y1 += shift;
        }
    }
    if let Some(wd) = wd {
        r.x1 = r.x0 + user(wd, 0.0, b.width()).max(0.0) * space.ppu;
    }
    if let Some(ht) = ht {
        r.y1 = r.y0 + user(ht, 0.0, b.height()).max(0.0) * space.ppu;
    }
    r
}

fn unpremul(p: [f32; 4]) -> [f32; 4] {
    if p[3] <= 0.0 { [0.0; 4] } else { [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]] }
}

fn premul(c: [f32; 4]) -> [f32; 4] {
    let a = c[3].clamp(0.0, 1.0);
    [c[0].clamp(0.0, 1.0) * a, c[1].clamp(0.0, 1.0) * a, c[2].clamp(0.0, 1.0) * a, a]
}

fn primitive(
    p: &Primitive,
    get: &mut dyn FnMut(Input, bool) -> Img,
    (w, h): (usize, usize),
    u: Units,
    space: &Space,
    (sub, tile_from): (PxRect, PxRect),
) -> Img {
    let lin = p.linear;
    let first = |get: &mut dyn FnMut(Input, bool) -> Img| p.inputs.first().map_or_else(|| Img::new(w, h, lin), |i| get(*i, lin));
    match &p.kind {
        Kind::Blend(op) => {
            let top = first(get);
            let bottom = p.inputs.get(1).map_or_else(|| Img::new(w, h, lin), |i| get(*i, lin));
            blend(top, &bottom, *op)
        }
        Kind::ColorMatrix(m) => {
            let mut img = first(get);
            for px in &mut img.px {
                let c = unpremul(*px);
                let row = |r: usize| m[r * 5] * c[0] + m[r * 5 + 1] * c[1] + m[r * 5 + 2] * c[2] + m[r * 5 + 3] * c[3] + m[r * 5 + 4];
                *px = premul([row(0), row(1), row(2), row(3)]);
            }
            img
        }
        Kind::ComponentTransfer(f) => {
            let mut img = first(get);
            if f.iter().all(|t| *t == Transfer::Identity) {
                return img;
            }
            // Each function as a table over 0..1 (exact at its 1024 steps, linear between).
            let tables: Vec<Vec<f32>> = f.iter().map(|t| (0..=1024).map(|i| t.apply(i as f32 / 1024.0)).collect()).collect();
            let alpha_changes = f[3] != Transfer::Identity;
            for px in &mut img.px {
                if px[3] <= 0.0 && !alpha_changes {
                    continue;
                }
                let c = unpremul(*px);
                *px = premul(std::array::from_fn(|k| if f[k] == Transfer::Identity { c[k] } else { lookup_table(&tables[k], c[k]) }));
            }
            img
        }
        Kind::Composite(op) => {
            let a = first(get);
            let b = p.inputs.get(1).map_or_else(|| Img::new(w, h, lin), |i| get(*i, lin));
            composite(a, &b, *op)
        }
        Kind::ConvolveMatrix(c) => convolve(&first(get), c, space.ppu),
        Kind::DisplacementMap { scale, x, y } => {
            // `in` keeps its colour space; the map is read in the primitive's.
            let src = p.inputs.first().map_or_else(|| Img::new(w, h, lin), |i| get(*i, lin));
            let map = p.inputs.get(1).map_or_else(|| Img::new(w, h, lin), |i| get(*i, lin));
            let (sx, sy) = (scale * u.kx, scale * u.ky);
            let mut out = Img::new(w, h, src.linear);
            for j in 0..h {
                for i in 0..w {
                    let m = unpremul(map.px[j * w + i]);
                    let x = i as f64 + sx * (m[*x] as f64 - 0.5);
                    let y = j as f64 + sy * (m[*y] as f64 - 0.5);
                    out.px[j * w + i] = src.at(x.round() as isize, y.round() as isize);
                }
            }
            out
        }
        Kind::DropShadow { dx, dy, sx, sy, color } => {
            let src = first(get);
            let mut shadow = Img::new(w, h, lin);
            let c = in_space([color[0], color[1], color[2]], lin);
            for (o, s) in shadow.px.iter_mut().zip(&src.px) {
                let a = s[3] * color[3];
                *o = [c[0] * a, c[1] * a, c[2] * a, a];
            }
            let shadow = offset(gaussian_blur(shadow, sx * u.kx, sy * u.ky), dx * u.kx, dy * u.ky);
            over(src, &shadow)
        }
        Kind::Flood(color) => {
            let c = in_space([color[0], color[1], color[2]], lin);
            let a = color[3];
            Img { w, h, px: vec![[c[0] * a, c[1] * a, c[2] * a, a]; w * h], linear: lin }
        }
        Kind::GaussianBlur { sx, sy } => gaussian_blur(first(get), sx * u.kx, sy * u.ky),
        Kind::Image => Img::new(w, h, lin),
        Kind::Merge => {
            let mut out = Img::new(w, h, lin);
            for inp in &p.inputs {
                let layer = get(*inp, lin);
                out = over(layer, &out);
            }
            out
        }
        Kind::Morphology { dilate, rx, ry } => {
            let img = first(get);
            let (rx, ry) = ((rx * u.kx).round() as usize, (ry * u.ky).round() as usize);
            if rx == 0 && ry == 0 {
                return img;
            }
            morphology(img, rx, ry, *dilate)
        }
        Kind::Offset { dx, dy } => offset(first(get), dx * u.kx, dy * u.ky),
        // The input's subregion is the tile; the filter region is filled with it.
        Kind::Tile => {
            let src = first(get);
            let (x0, y0, x1, y1) = tile_from.ints(w, h);
            tile(&src, (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1)))
        }
        Kind::Turbulence(t) => {
            let noise = Noise::new(t.seed);
            let user_sub = Rect::new(
                space.user_of(sub.x0, sub.y0).0,
                space.user_of(sub.x0, sub.y0).1,
                space.user_of(sub.x1, sub.y1).0,
                space.user_of(sub.x1, sub.y1).1,
            );
            let tile = (user_sub.x0, user_sub.y0, user_sub.width(), user_sub.height());
            let mut img = Img::new(w, h, lin);
            let (x0, y0, x1, y1) = sub.ints(w, h);
            par_rows(&mut img.px, w, y0, y1, &|j, row| {
                for (i, px) in row.iter_mut().enumerate().take(x1).skip(x0) {
                    let (ux, uy) = space.user_of(i as f64 + 0.5, j as f64 + 0.5);
                    // Box units: the noise runs on the box's fractions.
                    *px = premul(noise.sample(t, ux, uy, tile));
                }
            });
            img
        }
        Kind::Lighting(l) => lighting(&first(get), l, space, lin),
    }
}

/// `src` repeated: the tile is the pixels x0..x1 × y0..y1.
fn tile(src: &Img, tile: Option<(usize, usize, usize, usize)>) -> Img {
    let mut out = Img::new(src.w, src.h, src.linear);
    let Some((x0, y0, x1, y1)) = tile else { return out };
    let (tw, th) = ((x1 - x0) as isize, (y1 - y0) as isize);
    for j in 0..src.h {
        let sy = y0 as isize + (j as isize - y0 as isize).rem_euclid(th);
        for i in 0..src.w {
            let sx = x0 as isize + (i as isize - x0 as isize).rem_euclid(tw);
            out.px[j * src.w + i] = src.px[sy as usize * src.w + sx as usize];
        }
    }
    out
}

fn lookup_table(t: &[f32], c: f32) -> f32 {
    let n = (t.len() - 1) as f32;
    let x = c.clamp(0.0, 1.0) * n;
    let i = (x as usize).min(t.len() - 2);
    t[i] + (t[i + 1] - t[i]) * (x - i as f32)
}

/// `top` over `bottom`, premultiplied.
fn over(mut top: Img, bottom: &Img) -> Img {
    for (t, b) in top.px.iter_mut().zip(&bottom.px) {
        let k = 1.0 - t[3];
        for c in 0..4 {
            t[c] += b[c] * k;
        }
    }
    top
}

fn composite(mut a: Img, b: &Img, op: CompositeOp) -> Img {
    for (p, q) in a.px.iter_mut().zip(&b.px) {
        let (aa, ab) = (p[3], q[3]);
        *p = match op {
            CompositeOp::Over => std::array::from_fn(|c| p[c] + q[c] * (1.0 - aa)),
            CompositeOp::In => p.map(|v| v * ab),
            CompositeOp::Out => p.map(|v| v * (1.0 - ab)),
            CompositeOp::Atop => std::array::from_fn(|c| p[c] * ab + q[c] * (1.0 - aa)),
            CompositeOp::Xor => std::array::from_fn(|c| p[c] * (1.0 - ab) + q[c] * (1.0 - aa)),
            CompositeOp::Lighter => std::array::from_fn(|c| (p[c] + q[c]).min(1.0)),
            CompositeOp::Arithmetic([k1, k2, k3, k4]) => {
                let mut r: [f32; 4] = std::array::from_fn(|c| (k1 * p[c] * q[c] + k2 * p[c] + k3 * q[c] + k4).clamp(0.0, 1.0));
                for c in 0..3 {
                    r[c] = r[c].min(r[3]);
                }
                r
            }
        };
    }
    a
}

/// The separable blend functions, on unpremultiplied values (backdrop `b`, source `s`).
fn blend_channel(op: BlendOp, b: f32, s: f32) -> f32 {
    match op {
        BlendOp::Multiply => b * s,
        BlendOp::Screen => b + s - b * s,
        BlendOp::Overlay => blend_channel(BlendOp::HardLight, s, b),
        BlendOp::Darken => b.min(s),
        BlendOp::Lighten => b.max(s),
        BlendOp::ColorDodge => {
            if b == 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else {
                (b / (1.0 - s)).min(1.0)
            }
        }
        BlendOp::ColorBurn => {
            if b >= 1.0 {
                1.0
            } else if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - b) / s).min(1.0)
            }
        }
        BlendOp::HardLight => {
            if s <= 0.5 {
                b * 2.0 * s
            } else {
                let s2 = 2.0 * s - 1.0;
                b + s2 - b * s2
            }
        }
        BlendOp::SoftLight => {
            if s <= 0.5 {
                b - (1.0 - 2.0 * s) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
                b + (2.0 * s - 1.0) * (d - b)
            }
        }
        BlendOp::Difference => (b - s).abs(),
        BlendOp::Exclusion => b + s - 2.0 * b * s,
        _ => s,
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (mut idx, mut out) = ([0usize, 1, 2], [0.0f32; 3]);
    idx.sort_by(|a, b| c[*a].total_cmp(&c[*b]));
    let (lo, mid, hi) = (idx[0], idx[1], idx[2]);
    if c[hi] > c[lo] {
        out[mid] = (c[mid] - c[lo]) * s / (c[hi] - c[lo]);
        out[hi] = s;
    }
    out
}

/// `top` (`in`) blended onto `bottom` (`in2`) with `op`.
fn blend(mut top: Img, bottom: &Img, op: BlendOp) -> Img {
    for (t, b) in top.px.iter_mut().zip(&bottom.px) {
        let (as_, ab) = (t[3], b[3]);
        let ar = as_ + ab - as_ * ab;
        if op == BlendOp::Normal || ab <= 0.0 || as_ <= 0.0 {
            *t = std::array::from_fn(|c| t[c] + b[c] * (1.0 - as_));
            continue;
        }
        let cs = [t[0] / as_, t[1] / as_, t[2] / as_];
        let cb = [b[0] / ab, b[1] / ab, b[2] / ab];
        let mixed = match op {
            BlendOp::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
            BlendOp::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
            BlendOp::Color => set_lum(cs, lum(cb)),
            BlendOp::Luminosity => set_lum(cb, lum(cs)),
            _ => std::array::from_fn(|c| blend_channel(op, cb[c], cs[c])),
        };
        let mut r = [0.0f32; 4];
        for c in 0..3 {
            r[c] = (1.0 - ab) * t[c] + (1.0 - as_) * b[c] + as_ * ab * mixed[c].clamp(0.0, 1.0);
        }
        r[3] = ar;
        *t = r;
    }
    top
}

/// `img` moved by (`dx`, `dy`) pixels: whole pixels exactly, fractions by linear interpolation.
fn offset(img: Img, dx: f64, dy: f64) -> Img {
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return img;
    }
    let mut out = Img::new(img.w, img.h, img.linear);
    let whole = (dx - dx.round()).abs() < 1e-3 && (dy - dy.round()).abs() < 1e-3;
    let (ix, iy) = (dx.round() as isize, dy.round() as isize);
    for j in 0..img.h {
        for i in 0..img.w {
            out.px[j * img.w + i] =
                if whole { img.at(i as isize - ix, j as isize - iy) } else { img.sample(i as f64 + 0.5 - dx, j as f64 + 0.5 - dy, Edge::None) };
        }
    }
    out
}

/// Box radii approximating a Gaussian of `sigma` with three box blurs.
fn boxes(sigma: f64) -> [usize; 3] {
    let n = 3.0;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f64 - 4.0 * n * wl as f64 - 3.0 * n) / (-4.0 * wl as f64 - 4.0)).round() as i64;
    let r = |i: i64| (((if i < m { wl } else { wu }) - 1) / 2).max(0) as usize;
    [r(0), r(1), r(2)]
}

/// One box blur of radius `r` along a line of `n` pixels starting at `start`, `stride` apart
/// (transparent past the ends).
fn box_line(px: &mut [[f32; 4]], tmp: &mut Vec<[f32; 4]>, start: usize, n: usize, stride: usize, r: usize) {
    tmp.clear();
    tmp.extend((0..n).map(|k| px[start + k * stride]));
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut acc = [0.0f32; 4];
    for v in tmp.iter().take(r.min(n)) {
        for c in 0..4 {
            acc[c] += v[c];
        }
    }
    for k in 0..n {
        if k + r < n {
            for c in 0..4 {
                acc[c] += tmp[k + r][c];
            }
        }
        px[start + k * stride] = acc.map(|v| (v * norm).max(0.0));
        if k >= r {
            for c in 0..4 {
                acc[c] -= tmp[k - r][c];
            }
        }
    }
}

/// One exact Gaussian pass of `sigma` along a line (small deviations, where boxes are coarse).
fn gauss_line(px: &mut [[f32; 4]], tmp: &mut Vec<[f32; 4]>, start: usize, n: usize, stride: usize, kernel: &[f32]) {
    tmp.clear();
    tmp.extend((0..n).map(|k| px[start + k * stride]));
    let r = kernel.len() / 2;
    for k in 0..n {
        let mut acc = [0.0f32; 4];
        for (t, w) in kernel.iter().enumerate() {
            let i = k as isize + t as isize - r as isize;
            if i >= 0 && (i as usize) < n {
                let v = tmp[i as usize];
                for c in 0..4 {
                    acc[c] += v[c] * w;
                }
            }
        }
        px[start + k * stride] = acc;
    }
}

/// Blur along x by `sx` pixels and along y by `sy` (standard deviations).
pub(crate) fn gaussian_blur(mut img: Img, sx: f64, sy: f64) -> Img {
    let (w, h) = (img.w, img.h);
    let mut tmp = Vec::with_capacity(w.max(h));
    for (sigma, along_x) in [(sx, true), (sy, false)] {
        if sigma < 0.05 {
            continue;
        }
        let (lines, n, stride, step) = if along_x { (h, w, 1, w) } else { (w, h, w, 1) };
        if sigma < 2.0 {
            let r = (3.0 * sigma).ceil() as usize;
            let mut kernel: Vec<f32> = (0..=2 * r).map(|i| (-((i as f64 - r as f64).powi(2)) / (2.0 * sigma * sigma)).exp() as f32).collect();
            let sum: f32 = kernel.iter().sum();
            kernel.iter_mut().for_each(|k| *k /= sum);
            for l in 0..lines {
                gauss_line(&mut img.px, &mut tmp, l * step, n, stride, &kernel);
            }
        } else {
            for r in boxes(sigma) {
                for l in 0..lines {
                    box_line(&mut img.px, &mut tmp, l * step, n, stride, r);
                }
            }
        }
    }
    img
}

/// Erode or dilate one line by window radius `r` (van Herk / Gil-Werman: three passes whatever
/// the radius), transparent past the ends.
fn morph_line(
    px: &mut [[f32; 4]],
    line: &mut Vec<[f32; 4]>,
    g: &mut Vec<[f32; 4]>,
    hh: &mut Vec<[f32; 4]>,
    (start, n, stride): (usize, usize, usize),
    r: usize,
    dilate: bool,
) {
    let k = 2 * r + 1;
    let pick = |a: f32, b: f32| if dilate { a.max(b) } else { a.min(b) };
    // Padded by r transparent pixels on each side, and up to a whole block.
    let len = (n + 2 * r).div_ceil(k) * k;
    line.clear();
    line.resize(len, [0.0; 4]);
    for i in 0..n {
        line[r + i] = px[start + i * stride];
    }
    g.clear();
    g.resize(len, [0.0; 4]);
    hh.clear();
    hh.resize(len, [0.0; 4]);
    for b in (0..len).step_by(k) {
        g[b] = line[b];
        for i in b + 1..b + k {
            g[i] = std::array::from_fn(|c| pick(g[i - 1][c], line[i][c]));
        }
        hh[b + k - 1] = line[b + k - 1];
        for i in (b..b + k - 1).rev() {
            hh[i] = std::array::from_fn(|c| pick(hh[i + 1][c], line[i][c]));
        }
    }
    for i in 0..n {
        // The window [i, i + 2r] of the padded line.
        let (a, b) = (hh[i], g[i + 2 * r]);
        px[start + i * stride] = std::array::from_fn(|c| pick(a[c], b[c]));
    }
}

fn morphology(mut img: Img, rx: usize, ry: usize, dilate: bool) -> Img {
    let (w, h) = (img.w, img.h);
    let (mut line, mut g, mut hh) = (vec![], vec![], vec![]);
    if rx > 0 {
        for j in 0..h {
            morph_line(&mut img.px, &mut line, &mut g, &mut hh, (j * w, w, 1), rx.min(w), dilate);
        }
    }
    if ry > 0 {
        for i in 0..w {
            morph_line(&mut img.px, &mut line, &mut g, &mut hh, (i, h, w), ry.min(h), dilate);
        }
    }
    img
}

fn convolve(src: &Img, c: &Convolve, ppu: f64) -> Img {
    let (w, h) = (src.w, src.h);
    let (cols, rows) = c.order;
    let (sx, sy) = (c.unit.0 * ppu, c.unit.1 * ppu);
    let mut out = Img::new(w, h, src.linear);
    let unpremultiplied = c.preserve_alpha;
    let src_c = if unpremultiplied { Img { px: src.px.iter().map(|p| unpremul(*p)).collect(), ..src.clone() } } else { src.clone() };
    par_rows(&mut out.px, w, 0, h, &|j, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let mut acc = [0.0f32; 4];
            for ky in 0..rows {
                for kx in 0..cols {
                    let x = i as f64 + 0.5 + (kx as f64 - c.target.0 as f64) * sx;
                    let y = j as f64 + 0.5 + (ky as f64 - c.target.1 as f64) * sy;
                    let v = src_c.sample(x, y, c.edge);
                    let k = c.kernel[(rows - 1 - ky) * cols + (cols - 1 - kx)];
                    for ch in 0..4 {
                        acc[ch] += v[ch] * k;
                    }
                }
            }
            let a0 = src.px[j * w + i][3];
            *o = if unpremultiplied {
                premul([acc[0] / c.divisor + c.bias, acc[1] / c.divisor + c.bias, acc[2] / c.divisor + c.bias, a0])
            } else {
                let a = (acc[3] / c.divisor + c.bias).clamp(0.0, 1.0);
                let mut r = [0.0f32; 4];
                for ch in 0..3 {
                    r[ch] = (acc[ch] / c.divisor + c.bias * a).clamp(0.0, a);
                }
                r[3] = a;
                r
            };
        }
    });
    out
}

/// `feDiffuseLighting` / `feSpecularLighting` on `src`'s alpha as a height field.
fn lighting(src: &Img, l: &Lighting, space: &Space, linear: bool) -> Img {
    let (w, h) = (src.w, src.h);
    let (sx, sy) = (l.unit.0 * space.ppu, l.unit.1 * space.ppu);
    let color = in_space(l.color, linear);
    let height = |x: f64, y: f64| src.sample(x, y, Edge::Duplicate)[3] as f64;
    // Light positions are in user units.
    let light = l.light;
    let mut out = Img::new(w, h, linear);
    par_rows(&mut out.px, w, 0, h, &|j, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
            let a = |dx: f64, dy: f64| height(x + dx * sx, y + dy * sy);
            // Sobel over the kernel unit grid.
            let gx = (a(1.0, -1.0) + 2.0 * a(1.0, 0.0) + a(1.0, 1.0)) - (a(-1.0, -1.0) + 2.0 * a(-1.0, 0.0) + a(-1.0, 1.0));
            let gy = (a(-1.0, 1.0) + 2.0 * a(0.0, 1.0) + a(1.0, 1.0)) - (a(-1.0, -1.0) + 2.0 * a(0.0, -1.0) + a(1.0, -1.0));
            let n = [-l.surface_scale * gx / 4.0, -l.surface_scale * gy / 4.0, 1.0];
            let nl = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
            let n = [n[0] / nl, n[1] / nl, n[2] / nl];
            let (ux, uy) = space.user_of(x, y);
            let z = l.surface_scale * a(0.0, 0.0);
            let (lv, intensity) = match light {
                Light::Distant { azimuth, elevation } => {
                    let (az, el) = (azimuth.to_radians(), elevation.to_radians());
                    ([az.cos() * el.cos(), az.sin() * el.cos(), el.sin()], 1.0)
                }
                Light::Point { x: lx, y: ly, z: lz } => (normalize([lx - ux, ly - uy, lz - z]), 1.0),
                Light::Spot { x: lx, y: ly, z: lz, at, exponent, cone } => {
                    let lv = normalize([lx - ux, ly - uy, lz - z]);
                    let s = normalize([at.0 - lx, at.1 - ly, at.2 - lz]);
                    let minus_ls = -(lv[0] * s[0] + lv[1] * s[1] + lv[2] * s[2]);
                    let inside = cone.is_none_or(|c| minus_ls >= c.to_radians().cos());
                    (lv, if inside && minus_ls > 0.0 { minus_ls.powf(exponent) } else { 0.0 })
                }
            };
            let lc = color.map(|c| c * intensity as f32);
            *o = if l.specular {
                let hv = normalize([lv[0], lv[1], lv[2] + 1.0]);
                let nh = (n[0] * hv[0] + n[1] * hv[1] + n[2] * hv[2]).max(0.0);
                let k = (l.constant * nh.powf(l.exponent)) as f32;
                let c = lc.map(|v| (v * k).clamp(0.0, 1.0));
                [c[0], c[1], c[2], c[0].max(c[1]).max(c[2])]
            } else {
                let nl = (n[0] * lv[0] + n[1] * lv[1] + n[2] * lv[2]).max(0.0);
                let k = (l.constant * nl) as f32;
                let c = lc.map(|v| (v * k).clamp(0.0, 1.0));
                [c[0], c[1], c[2], 1.0]
            };
        }
    });
    out
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n > 0.0 { v.map(|c| c / n) } else { v }
}

/// Run `f(row index, row)` over rows `y0..y1` of `px` (rows `w` wide), on several threads where
/// there are any.
fn par_rows(px: &mut [[f32; 4]], w: usize, y0: usize, y1: usize, f: &(dyn Fn(usize, &mut [[f32; 4]]) + Sync)) {
    if w == 0 || y1 <= y0 {
        return;
    }
    let rows = &mut px[y0 * w..y1 * w];
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let n = y1 - y0;
        if threads > 1 && n * w >= 32_768 {
            let per = n.div_ceil(threads);
            std::thread::scope(|s| {
                for (k, chunk) in rows.chunks_mut(per * w).enumerate() {
                    s.spawn(move || {
                        for (r, row) in chunk.chunks_mut(w).enumerate() {
                            f(y0 + k * per + r, row);
                        }
                    });
                }
            });
            return;
        }
    }
    for (r, row) in rows.chunks_mut(w).enumerate() {
        f(y0 + r, row);
    }
}
