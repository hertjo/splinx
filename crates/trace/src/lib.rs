//! Splinx Image Trace: raster → vector.
//!
//! A clean-room tracer built from published ideas (region-merging segmentation, digital straight
//! line geometry, Schneider's least-squares Bézier fitting), not from any existing implementation:
//!
//! 0. **Background removal** (optional, `background`): an unevenly lit whiteboard, paper photo
//!    or scan is divided by its estimated background so the background becomes white; the
//!    palette is then built from the ink alone (`quantize::quantize_ink`).
//! 1. **Seed regions.** Color mode cuts the image into 4-connected regions of equal colour (7 bits
//!    per channel). Black and White and Grayscale first reduce the image to a palette (luminance
//!    threshold, or 1-D k-means over the luminance histogram) and use the palette index.
//!    Transparent pixels are left out.
//! 2. **Hierarchical clustering** (`cluster`): regions merge smallest first into their most
//!    similar neighbour. A region at least `noise` pixels large whose colour differs from its
//!    neighbour by more than the layer difference becomes a shape of its own, drawn on top of the
//!    region it merged into; smaller or similar regions are absorbed (speckle filter, flattening
//!    of shading noise). With a limited palette the shapes' colours are then snapped to `colors`
//!    k-means colours and shapes that match their parent are folded into it.
//! 3. **Layering.** *Stacked* (overlapping) shapes cover their whole merge subtree, so details sit
//!    on top of coarser shapes and curve fitting can't open gaps; *cutout* (abutting) shapes cover
//!    only their own pixels and share edges with their neighbours (`shared`: every boundary
//!    between two regions is fitted once, from junction to junction, and used by both shapes, so
//!    there are no gaps or overlaps).
//! 4. **Boundaries** (`contour`): pixel-crack loops per shape, outer loops clockwise, holes
//!    counter-clockwise (y down), so the result fills correctly with either fill rule.
//! 5. **Curves** (`fit`): staircase removal (run midpoints), corner detection by turning angle
//!    (`corners`), Schneider Bézier fitting within a tolerance set by `paths`, splicing of
//!    neighbouring curves, optional snapping of near-straight curves to lines.
//!
//! Work is bounded for untrusted input: images over [`MAX_TRACE_PIXELS`] are traced at reduced
//! resolution and at most [`MAX_SHAPES`] shapes are produced.
#![forbid(unsafe_code)]

mod background;
mod cluster;
mod contour;
mod fit;
mod mosaic;
mod quantize;
mod shared;
mod sharpen;

use serde::{Deserialize, Serialize};
use splinx_geom::PathData;

pub use contour::{Component, Loop, trace_mask};
pub use mosaic::mosaic;
pub use quantize::{Quantized, TRANSPARENT, denoise, quantize};

/// Errors decoding a raster.
#[derive(Debug, thiserror::Error)]
pub enum TraceError {
    #[error("could not decode image: {0}")]
    Decode(String),
    #[error("image is empty")]
    Empty,
}

/// An RGBA8 raster (row-major, top row first).
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Raster {
    /// A raster from RGBA bytes (`width * height * 4` of them).
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        assert_eq!(rgba.len(), width as usize * height as usize * 4, "rgba length must be width*height*4");
        Self { width, height, rgba }
    }
    /// A raster whose pixel `(x, y)` is `f(x, y)`.
    pub fn from_fn(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Self {
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&f(x, y));
            }
        }
        Self { width, height, rgba }
    }
    /// Decode PNG / JPEG / WebP / GIF bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, TraceError> {
        let img = image::load_from_memory(bytes).map_err(|e| TraceError::Decode(e.to_string()))?.to_rgba8();
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return Err(TraceError::Empty);
        }
        Ok(Self { width: w, height: h, rgba: img.into_raw() })
    }
    /// Encode as PNG.
    pub fn encode_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(img) = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone()) {
            let _ = img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png);
        }
        out
    }
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// Tracing mode (Illustrator's Mode popup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    #[serde(alias = "bw", alias = "blackWhite", alias = "Black and White")]
    BlackAndWhite,
    #[serde(alias = "gray", alias = "Grayscale")]
    Grayscale,
    #[serde(alias = "Color")]
    Color,
}

/// How colour layers relate (Advanced → Method).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    /// Cutout: each shape covers only its own colour's pixels; neighbours share their edge.
    #[default]
    #[serde(alias = "cutout")]
    Abutting,
    /// Stacked: every shape extends under the detail shapes drawn on top of it (no gaps).
    #[serde(alias = "stacked")]
    Overlapping,
}

/// Colour palette (Color mode).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Palette {
    /// At most `colors` colours.
    #[default]
    #[serde(alias = "automatic")]
    Limited,
    /// Every traced region keeps its own colour; `colors` only sets how finely shades split.
    #[serde(alias = "full", alias = "Full Tone")]
    FullTone,
}

/// Image Trace parameters (the Image Trace panel).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TraceParams {
    pub mode: Mode,
    /// Black and White: pixels darker than this (luminance 0–255) are black.
    pub threshold: u8,
    /// Palette size for Color, number of grays for Grayscale (2–256).
    pub colors: u32,
    /// Paths (fidelity) 0–100: higher follows the pixels more tightly.
    pub paths: f64,
    /// Corners 0–100: higher keeps more corners.
    pub corners: f64,
    /// Noise: areas smaller than this many pixels are ignored.
    pub noise: u32,
    #[serde(alias = "layering")]
    pub method: Method,
    /// Color mode: limit the palette to `colors` or keep every region's colour.
    pub palette: Palette,
    /// Color mode: colour difference (0–255) at which a region becomes a shape of its own
    /// (0 = from `colors`).
    pub layer_difference: f64,
    /// Drop white areas (no white background shape).
    pub ignore_white: bool,
    /// Replace nearly-straight curves with straight lines.
    pub snap_curves_to_lines: bool,
    /// Flatten an unevenly lit background (whiteboard or paper photo, scan) to white before
    /// tracing, so only the drawing is traced (with `ignoreWhite`).
    pub remove_background: bool,
}

impl Default for TraceParams {
    /// Illustrator's [Default]: black and white, threshold 128.
    fn default() -> Self {
        Self {
            mode: Mode::BlackAndWhite,
            threshold: 128,
            colors: 6,
            paths: 50.0,
            corners: 75.0,
            noise: 25,
            method: Method::Abutting,
            palette: Palette::Limited,
            layer_difference: 0.0,
            ignore_white: false,
            snap_curves_to_lines: false,
            remove_background: false,
        }
    }
}

impl TraceParams {
    /// Curve fitting tolerance (px from the de-staired boundary).
    fn fit_tolerance(&self) -> f64 {
        let f = (self.paths / 100.0).clamp(0.0, 1.0);
        0.45 + 1.6 * (1.0 - f)
    }
    /// Smoothing passes over each boundary before fitting.
    fn smooth_passes(&self) -> usize {
        let f = (self.paths / 100.0).clamp(0.0, 1.0);
        (6.0 + 10.0 * (1.0 - f)).round() as usize
    }
    /// Turn angle (degrees) at which the boundary keeps a corner.
    fn corner_angle(&self) -> f64 {
        let c = (self.corners / 100.0).clamp(0.0, 1.0);
        120.0 - 100.0 * c
    }
    /// Colour difference that separates layers (Color mode).
    fn layer_difference(&self) -> f64 {
        if self.layer_difference.is_finite() && self.layer_difference > 0.0 {
            return self.layer_difference.min(255.0);
        }
        let d = if self.palette == Palette::Limited { 160.0 } else { 280.0 } / self.colors.clamp(2, 256) as f64;
        // A limited palette is reached by snapping the shapes' colours, so the regions themselves
        // stay fine enough to follow the shading boundaries.
        let cap = if self.palette == Palette::Limited { 12.0 } else { 128.0 };
        d.clamp(1.0, cap)
    }
}

/// Built-in preset names in panel order (our own parameter sets).
pub const PRESET_NAMES: &[&str] = &[
    "Default",
    "High Fidelity Photo",
    "Low Fidelity Photo",
    "3 Colors",
    "6 Colors",
    "16 Colors",
    "Shades of Gray",
    "Black and White Logo",
    "Sketched Art",
    "Silhouettes",
    "Line Art",
    "Technical Drawing",
    "Logo",
    "Whiteboard and Scan",
];

/// A built-in preset by name (case-insensitive; `[Default]` is accepted).
pub fn preset(name: &str) -> Option<TraceParams> {
    let key = name.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    let d = TraceParams::default();
    let color = |colors: u32, paths: f64, corners: f64, noise: u32, method: Method| TraceParams {
        mode: Mode::Color,
        colors,
        paths,
        corners,
        noise,
        method,
        ..TraceParams::default()
    };
    let bw = |threshold: u8, paths: f64, corners: f64, noise: u32, snap: bool| TraceParams {
        mode: Mode::BlackAndWhite,
        threshold,
        paths,
        corners,
        noise,
        ignore_white: true,
        snap_curves_to_lines: snap,
        ..TraceParams::default()
    };
    Some(match key.as_str() {
        "default" => d,
        "high fidelity photo" => color(64, 90.0, 25.0, 4, Method::Overlapping),
        "low fidelity photo" => color(20, 60.0, 50.0, 12, Method::Overlapping),
        "3 colors" => color(3, 60.0, 60.0, 20, Method::Abutting),
        "6 colors" => color(6, 65.0, 60.0, 16, Method::Abutting),
        "16 colors" => color(16, 70.0, 55.0, 10, Method::Abutting),
        "shades of gray" => TraceParams { mode: Mode::Grayscale, colors: 8, paths: 60.0, corners: 50.0, noise: 10, method: Method::Overlapping, ..d },
        "black and white logo" => bw(128, 95.0, 80.0, 8, true),
        "sketched art" => bw(150, 50.0, 50.0, 100, false),
        "silhouettes" => bw(200, 40.0, 60.0, 30, false),
        "line art" => bw(128, 80.0, 70.0, 10, false),
        "technical drawing" => bw(128, 95.0, 90.0, 4, true),
        // Flat-colour artwork: tight curves, crisp corners, shapes sharing their edges.
        "logo" => color(8, 90.0, 75.0, 8, Method::Abutting),
        // A drawing photographed or scanned on a whiteboard or paper: the background flattened to
        // white and dropped, strokes kept in their ink colours.
        "whiteboard and scan" => TraceParams { remove_background: true, ignore_white: true, ..color(5, 70.0, 50.0, 8, Method::Abutting) },
        _ => return None,
    })
}

/// All built-in presets in panel order.
pub fn presets() -> Vec<(&'static str, TraceParams)> {
    PRESET_NAMES.iter().filter_map(|n| Some((*n, preset(n)?))).collect()
}

/// One traced shape: an outer contour plus its holes, filled with `color`.
#[derive(Clone, Debug, PartialEq)]
pub struct TracedPath {
    /// In pixel coordinates (x right, y down; the image spans `0..width × 0..height`).
    pub path: PathData,
    pub color: [u8; 3],
    /// Filled pixel count of the component the path came from.
    pub pixels: usize,
}

/// The traced result, bottom-most path first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TraceResult {
    pub paths: Vec<TracedPath>,
    /// Colours actually used.
    pub palette: Vec<[u8; 3]>,
}

impl TraceResult {
    pub fn anchor_count(&self) -> usize {
        self.paths.iter().map(|p| p.path.anchor_count()).sum()
    }
}

fn is_white(c: [u8; 3]) -> bool {
    c.iter().all(|&v| v >= 245)
}

/// Images with more pixels are traced at a reduced resolution (work and memory stay bounded for
/// untrusted input; the result is scaled back to the full size).
pub const MAX_TRACE_PIXELS: usize = 1 << 22;
/// At most this many traced shapes (the smallest regions are folded into their neighbours).
pub const MAX_SHAPES: usize = 20_000;

/// Box-filter `img` down by an integer `factor`.
fn downsample(img: &Raster, factor: u32) -> Raster {
    let f = factor.max(1);
    let (w, h) = (img.width.div_ceil(f), img.height.div_ceil(f));
    Raster::from_fn(w, h, |x, y| {
        let mut s = [0u32; 4];
        let mut n = 0u32;
        for yy in y * f..((y + 1) * f).min(img.height) {
            for xx in x * f..((x + 1) * f).min(img.width) {
                let p = img.pixel(xx, yy);
                for (a, v) in s.iter_mut().zip(p) {
                    *a += v as u32;
                }
                n += 1;
            }
        }
        let n = n.max(1);
        s.map(|v| (v / n) as u8)
    })
}

/// Trace `img` with `params`.
pub fn trace(img: &Raster, params: &TraceParams) -> TraceResult {
    trace_capped(img, params, MAX_TRACE_PIXELS)
}

fn trace_capped(img: &Raster, params: &TraceParams, max_pixels: usize) -> TraceResult {
    let (w, h) = (img.width as usize, img.height as usize);
    if w == 0 || h == 0 || img.rgba.len() != w * h * 4 {
        return TraceResult::default();
    }
    if w * h > max_pixels.max(1) {
        let factor = ((w * h) as f64 / max_pixels.max(1) as f64).sqrt().ceil().max(2.0) as u32;
        let mut res = trace_capped(&downsample(img, factor), params, max_pixels);
        let xf = splinx_geom::Affine::scale(factor as f64);
        for p in &mut res.paths {
            p.path = p.path.transformed(xf);
            p.pixels = p.pixels.saturating_mul((factor * factor) as usize);
        }
        return res;
    }
    let mut layers = segment(img, params);
    let speckle = params.noise.max(1) as usize;
    let stacked = params.method == Method::Overlapping;
    if !stacked {
        shared::absorb_small(&mut layers.owner, w, h, speckle);
        for l in &mut layers.layers {
            l.visible = 0;
        }
        for &o in &layers.owner {
            if let Some(l) = layers.layers.get_mut(o as usize) {
                l.visible += 1;
            }
        }
    }
    let opts = fit::FitOptions {
        tol: params.fit_tolerance(),
        corner_angle: params.corner_angle(),
        snap_lines: params.snap_curves_to_lines,
        smooth: params.smooth_passes(),
    };
    let jobs: Vec<usize> = (0..layers.layers.len())
        .filter(|&i| {
            let l = &layers.layers[i];
            !(params.ignore_white && is_white(l.color)) && !(l.parent.is_none() && l.area < speckle) && (stacked || l.visible > 0)
        })
        .collect();
    let shapes = if stacked {
        par_map(&jobs, |&i| trace_layer(&layers, i, w, speckle, &opts))
    } else {
        let boxed: Vec<(usize, [u32; 4])> = jobs.iter().filter_map(|&i| Some((i, layers.layers.get(i)?.bbox))).collect();
        shared::trace_cutout(&layers.owner, w, h, &boxed, &opts)
    };
    let mut out = TraceResult::default();
    for (&i, paths) in jobs.iter().zip(shapes) {
        let color = layers.layers[i].color;
        if !paths.is_empty() && !out.palette.contains(&color) {
            out.palette.push(color);
        }
        for (path, pixels) in paths {
            out.paths.push(TracedPath { path, color, pixels });
        }
    }
    out
}

/// Map `f` over `items`, on all cores where threads exist (results in order).
pub(crate) fn par_map<T: Sync, R: Send + Default>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
        if threads > 1 && items.len() > 1 {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let mut out: Vec<R> = std::iter::repeat_with(R::default).take(items.len()).collect();
            std::thread::scope(|s| {
                let handles: Vec<_> = (0..threads)
                    .map(|_| {
                        s.spawn(|| {
                            let mut v = Vec::new();
                            loop {
                                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(it) = items.get(i) else { break };
                                v.push((i, f(it)));
                            }
                            v
                        })
                    })
                    .collect();
                for h in handles {
                    // A worker that panicked (a bug) leaves its items empty rather than failing all.
                    if let Ok(v) = h.join() {
                        for (i, r) in v {
                            if let Some(slot) = out.get_mut(i) {
                                *slot = r;
                            }
                        }
                    }
                }
            });
            return out;
        }
    }
    items.iter().map(f).collect()
}

/// Cluster the image into layers according to the mode.
fn segment(img: &Raster, params: &TraceParams) -> cluster::Layers {
    let flat;
    let img = if params.remove_background {
        flat = background::remove(img);
        &flat
    } else {
        img
    };
    let (w, h) = (img.width as usize, img.height as usize);
    let speckle = params.noise.max(1) as usize;
    let px = |i: usize| -> [u8; 4] {
        let s = img.rgba.get(i * 4..i * 4 + 4).unwrap_or(&[0, 0, 0, 0]);
        [s[0], s[1], s[2], s[3]]
    };
    match params.mode {
        // Drawings on a flattened background: palette first (thin strokes stay whole instead of
        // being merged away pixel by pixel into the background), then regions as in the palette
        // modes.
        Mode::Color if !params.remove_background => {
            let shift = 1;
            let opaque: Vec<bool> = (0..w * h).map(|i| px(i)[3] >= 128).collect();
            let rgb: Vec<[u8; 3]> = (0..w * h)
                .map(|i| {
                    let p = px(i);
                    [p[0], p[1], p[2]]
                })
                .collect();
            let rgb = sharpen::sharpen(&rgb, &opaque, w, h, (4.0 * params.layer_difference()).max(30.0));
            let key: Vec<u32> = rgb
                .iter()
                .zip(&opaque)
                .map(
                    |(p, &o)| if o { ((p[0] >> shift) as u32) << 16 | ((p[1] >> shift) as u32) << 8 | (p[2] >> shift) as u32 } else { cluster::NONE },
                )
                .collect();
            let opts = cluster::ClusterOptions { speckle, layer_difference: params.layer_difference(), exact_colors: false, max_layers: MAX_SHAPES };
            let mut layers = cluster::cluster(&key, w, h, |i| rgb.get(i).copied().unwrap_or([0; 3]), &opts);
            if params.palette == Palette::Limited {
                limit_palette(&mut layers, params.colors.clamp(2, 256) as usize);
            }
            layers
        }
        Mode::Color | Mode::BlackAndWhite | Mode::Grayscale => {
            let q = if params.mode == Mode::Color { quantize::quantize_ink(img, params.colors) } else { quantize(img, params) };
            let key: Vec<u32> = q.labels.iter().map(|&l| if l == TRANSPARENT { cluster::NONE } else { l as u32 }).collect();
            let opts = cluster::ClusterOptions { speckle, layer_difference: 0.0, exact_colors: true, max_layers: MAX_SHAPES };
            let pal = q.palette;
            cluster::cluster(&key, w, h, |i| q.labels.get(i).and_then(|&l| pal.get(l as usize)).copied().unwrap_or([0; 3]), &opts)
        }
    }
}

/// Snap layer colours to a palette of at most `k` colours (k-means over the layers' colours,
/// weighted by their visible area) and fold layers that end up like their parent.
fn limit_palette(layers: &mut cluster::Layers, k: usize) {
    let mut distinct: Vec<[u8; 3]> = layers.layers.iter().map(|l| l.color).collect();
    distinct.sort_unstable();
    distinct.dedup();
    if distinct.len() <= k {
        return;
    }
    let used: Vec<(usize, [f64; 3], f64)> =
        layers.layers.iter().enumerate().map(|(i, l)| (i, l.color.map(|v| v as f64), (l.visible.max(1) as f64).sqrt())).collect();
    let centers = quantize::kmeans_rgb(&used, k);
    let colors: Vec<[u8; 3]> = layers
        .layers
        .iter()
        .map(|l| {
            let c = centers.get(quantize::nearest_rgb(&centers, l.color.map(|v| v as f64))).copied().unwrap_or([0.0; 3]);
            c.map(|v| v.round().clamp(0.0, 255.0) as u8)
        })
        .collect();
    layers.recolor(&colors);
}

/// Stacked shape of layer `i`: the union of its whole subtree. Returns the path and its pixel
/// count (none if empty).
fn trace_layer(layers: &cluster::Layers, i: usize, w: usize, speckle: usize, opts: &fit::FitOptions) -> Vec<(PathData, usize)> {
    let Some(l) = layers.layers.get(i) else { return Vec::new() };
    let end = layers.end.get(i).copied().unwrap_or(i + 1);
    let [x0, y0, x1, y1] = l.bbox.map(|v| v as usize);
    if x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    let (bw, bh) = (x1 - x0, y1 - y0);
    let mut mask = vec![false; bw * bh];
    for y in 0..bh {
        let row = (y0 + y) * w + x0;
        let (Some(src), Some(dst)) = (layers.owner.get(row..row + bw), mask.get_mut(y * bw..(y + 1) * bw)) else { continue };
        for (m, &o) in dst.iter_mut().zip(src) {
            *m = o != cluster::NONE && (o as usize) >= i && (o as usize) < end;
        }
    }
    let off = splinx_geom::Vec2::new(x0 as f64, y0 as f64);
    let shift = |mut sp: splinx_geom::SubPath| {
        for a in &mut sp.anchors {
            a.p += off;
            a.h_in += off;
            a.h_out += off;
        }
        sp
    };
    let mut merged: Vec<splinx_geom::SubPath> = Vec::new();
    let mut total = 0;
    for comp in trace_mask(&mask, bw, bh) {
        let Some(outer) = fit::fit_loop(&comp.outer, opts) else { continue };
        merged.push(shift(outer));
        for hole in &comp.holes {
            if (hole.area2.unsigned_abs() as usize) / 2 < speckle {
                continue;
            }
            if let Some(sp) = fit::fit_loop(hole, opts) {
                merged.push(shift(sp));
            }
        }
        total += comp.pixels;
    }
    if merged.is_empty() { Vec::new() } else { vec![(PathData::new(merged), total)] }
}

#[cfg(test)]
mod tests;
