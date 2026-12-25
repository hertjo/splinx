//! The smooth faces of vector 3D solids on the canvas, drawn as triangles into one picture.
//!
//! A solid is thousands of small paths, each with colours blended across it. Painted one by one, every face samples a
//! grid of its colours and goes through the path renderer: tens of milliseconds a frame, too slow to turn a solid by
//! hand. Here a run of such faces, in paint order, is drawn in one go: 16 samples a pixel, front to back, so a pixel
//! that is covered costs nothing more, and rows shared among threads. A sample on the edge two faces share belongs to
//! exactly one of them, so faces meet without a seam. Exports and stills keep the paths ([`crate::RenderOptions::progressive`]
//! is the canvas alone).

use std::sync::Arc;

use splinx_color::Paint;
use splinx_doc::{AppearanceItem, Node, NodeKind};
use splinx_geom::{Affine, Point, Rect};
use vello_cpu::color::PremulRgba8;
use vello_cpu::{Pixmap, RenderContext};

use crate::ink::Ink;
use crate::{Frame, Renderer};

/// A run of fewer smooth faces than this is painted as paths.
pub(crate) const FEWEST: usize = 8;

/// Samples a pixel.
const SAMPLES: usize = 16;
const FULL: u16 = u16::MAX;

/// The samples' places in the pixel: sixteen different columns and rows (the Hammersley points), so an edge close to
/// upright or level still takes sixteen steps from one pixel to the next.
const PLACES: [(f64, f64); SAMPLES] = {
    let mut p = [(0.0, 0.0); SAMPLES];
    let mut k = 0;
    while k < SAMPLES {
        let r = (k & 1) << 3 | (k & 2) << 1 | (k & 4) >> 1 | (k & 8) >> 3;
        p[k] = ((k as f64 + 0.5) / 16.0, (r as f64 + 0.5) / 16.0);
        k += 1;
    }
    p
};

/// A triangle in pixels with a colour at each corner (0–1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tri {
    pub at: [Point; 3],
    pub rgb: [[f32; 3]; 3],
}

/// One side of a triangle as a line function, the same numbers for both triangles that share the side.
#[derive(Clone, Copy)]
struct Side {
    a: f64,
    b: f64,
    c: f64,
    /// Which sign is inside, and whether samples exactly on the line are.
    flip: bool,
    /// Its values at the samples, from the pixel's corner; their least and greatest.
    at: [f64; SAMPLES],
    lo: f64,
    hi: f64,
}

impl Side {
    fn new(p: Point, q: Point, inside: Point) -> Side {
        // the ends in one order whichever triangle asks, so both compute the same values
        let (p, q) = if (p.x, p.y) <= (q.x, q.y) { (p, q) } else { (q, p) };
        let (a, b) = (p.y - q.y, q.x - p.x);
        let c = -(a * p.x + b * p.y);
        let flip = a * inside.x + b * inside.y + c < 0.0;
        let at = PLACES.map(|(x, y)| a * x + b * y);
        let (lo, hi) = at.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        Side { a, b, c, flip, at, lo, hi }
    }

    /// The samples of the pixel whose corner has value `v` that lie inside.
    fn mask(&self, v: f64) -> u16 {
        let (all, none) = if self.flip { (v + self.hi < 0.0, v + self.lo >= 0.0) } else { (v + self.lo >= 0.0, v + self.hi < 0.0) };
        if all {
            return FULL;
        }
        if none {
            return 0;
        }
        let mut m = 0u16;
        for (k, d) in self.at.iter().enumerate() {
            m |= u16::from((v + d >= 0.0) != self.flip) << k;
        }
        m
    }
}

/// A triangle ready to draw.
struct Ready {
    sides: [Side; 3],
    x: (usize, usize),
    y: (usize, usize),
    /// Its colour as value + step across + step down, from pixel (0, 0)'s centre, and its least and greatest.
    rgb: [[f32; 3]; 3],
    bounds: [(f32, f32); 3],
}

fn ready(t: &Tri, w: usize, h: usize) -> Option<Ready> {
    let [a, b, c] = t.at;
    if !t.at.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
        return None;
    }
    let area = (b - a).cross(c - a);
    if area.abs() < 1e-9 {
        return None;
    }
    let span = |lo: f64, hi: f64, n: usize| (hi > 0.0 && lo < n as f64).then(|| (lo.max(0.0) as usize, (hi.ceil() as usize).min(n)));
    let x = span(a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x), w)?;
    let y = span(a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y), h)?;
    let mid = Point::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
    let mut rgb = [[0.0f32; 3]; 3];
    let mut bounds = [(0.0f32, 1.0f32); 3];
    for k in 0..3 {
        let [ca, cb, cc] = t.rgb.map(|c| f64::from(c[k]));
        let dx = ((cb - ca) * (c.y - a.y) - (cc - ca) * (b.y - a.y)) / area;
        let dy = ((cc - ca) * (b.x - a.x) - (cb - ca) * (c.x - a.x)) / area;
        rgb[k] = [(ca + dx * (0.5 - a.x) + dy * (0.5 - a.y)) as f32, dx as f32, dy as f32];
        bounds[k] = (ca.min(cb).min(cc) as f32, ca.max(cb).max(cc) as f32);
    }
    Some(Ready { sides: [Side::new(a, b, mid), Side::new(b, c, mid), Side::new(c, a, mid)], x, y, rgb, bounds })
}

/// What a pixel holds so far: the samples taken and the sum of their colours.
#[derive(Clone, Copy, Default)]
struct Px {
    rgb: [f32; 3],
    mask: u16,
}

/// Triangles, the farthest first (paint order), as a `w` × `h` picture.
pub(crate) fn draw(tris: &[Tri], w: usize, h: usize, threads: usize) -> Pixmap {
    // nearest first
    let ready: Vec<Ready> = tris.iter().rev().filter_map(|t| ready(t, w, h)).collect();
    let mut out = vec![PremulRgba8 { r: 0, g: 0, b: 0, a: 0 }; w * h];
    // (more bands than threads: a solid rarely fills its box evenly)
    let rows = h.div_ceil((threads * 4).max(1)).max(8);
    let band = |r0: usize, out: &mut [PremulRgba8]| {
        let r1 = r0 + out.len() / w.max(1);
        let mut px = vec![Px::default(); out.len()];
        for t in &ready {
            for y in t.y.0.max(r0)..t.y.1.min(r1) {
                let Some(row) = px.get_mut((y - r0) * w..(y - r0 + 1) * w) else { continue };
                let base = t.sides.map(|s| s.b * y as f64 + s.c);
                // the pixels of this row each side can reach
                let (mut x0, mut x1) = (t.x.0 as f64, t.x.1 as f64);
                for (s, v) in t.sides.iter().zip(base) {
                    // inside is a x + v + (lo..hi) on the side's sign: x beyond where the farthest sample crosses
                    let (a, v) = if s.flip { (-s.a, -v - s.lo) } else { (s.a, v + s.hi) };
                    if a > 1e-12 {
                        x0 = x0.max((-v / a).floor());
                    } else if a < -1e-12 {
                        x1 = x1.min((-v / a).ceil() + 1.0);
                    }
                }
                let (x0, x1) = (x0.max(0.0) as usize, (x1.max(0.0) as usize).min(t.x.1));
                // and those that lie inside all three sides, whole: no sample of them needs a look
                let (mut i0, mut i1) = (x0 as f64, x1 as f64);
                for (s, v) in t.sides.iter().zip(base) {
                    let (a, v) = if s.flip { (-s.a, -v - s.hi) } else { (s.a, v + s.lo) };
                    if a > 1e-12 {
                        i0 = i0.max((-v / a).floor() + 1.0);
                    } else if a < -1e-12 {
                        i1 = i1.min((-v / a).ceil());
                    } else if v <= 0.0 {
                        i1 = 0.0;
                    }
                }
                let (i0, i1) = ((i0.max(0.0) as usize).min(x1), i1.max(0.0) as usize);
                let Some(cells) = row.get_mut(x0..x1.max(x0)) else { continue };
                for (i, p) in cells.iter_mut().enumerate() {
                    if p.mask == FULL {
                        continue;
                    }
                    let x = (x0 + i) as f64;
                    let mut m = !p.mask;
                    if x0 + i < i0 || x0 + i >= i1 {
                        for (s, v) in t.sides.iter().zip(base) {
                            m &= s.mask(s.a * x + v);
                            if m == 0 {
                                break;
                            }
                        }
                    }
                    if m == 0 {
                        continue;
                    }
                    let n = m.count_ones() as f32;
                    for k in 0..3 {
                        let [c, dx, dy] = t.rgb[k];
                        // (an edge pixel's centre can lie outside the triangle: no colour beyond its corners')
                        p.rgb[k] += n * (c + dx * x as f32 + dy * y as f32).clamp(t.bounds[k].0, t.bounds[k].1);
                    }
                    p.mask |= m;
                }
            }
        }
        let q = |v: f32| (v * (255.0 / SAMPLES as f32) + 0.5).clamp(0.0, 255.0) as u8;
        for (o, p) in out.iter_mut().zip(&px) {
            if p.mask != 0 {
                *o = PremulRgba8 { r: q(p.rgb[0]), g: q(p.rgb[1]), b: q(p.rgb[2]), a: q(p.mask.count_ones() as f32) };
            }
        }
    };
    let bands = out.chunks_mut((rows * w).max(1)).enumerate();
    if threads <= 1 || h <= rows {
        bands.for_each(|(i, b)| band(i * rows, b));
    } else {
        let queue = std::sync::Mutex::new(bands);
        std::thread::scope(|s| {
            for _ in 0..threads.min(64) {
                s.spawn(|| {
                    loop {
                        let next = queue.lock().ok().and_then(|mut q| q.next());
                        let Some((i, b)) = next else { break };
                        band(i * rows, b);
                    }
                });
            }
        });
    }
    Pixmap::from_parts(out, w as u16, h as u16)
}

/// The triangles that paint `n` through `view`, when `n` is an opaque face of a solid: a closed convex outline filled
/// with colours blended over its own corners, or one colour, with a hairline or edges round it or without. Appends them
/// to `out` → whether the fill is a blend (`None`: not a face, nothing appended).
fn face(n: &Node, view: Affine, ink: Ink, out: &mut Vec<Tri>) -> Option<bool> {
    let NodeKind::Path { path, guide: false, clipping: false, .. } = &n.kind else { return None };
    let [ring] = path.subpaths.as_slice() else { return None };
    let count = ring.anchors.len();
    if !ring.closed
        || !(3..=8).contains(&count)
        || !n.visible
        || n.mask.is_some()
        || !n.has_default_transparency()
        || !n.appearance.effects.is_empty()
    {
        return None;
    }
    let (fill, stroke) = match n.appearance.items.as_slice() {
        [AppearanceItem::Fill(f)] => (f, None),
        [AppearanceItem::Fill(f), AppearanceItem::Stroke(s)] => (f, Some(s)),
        _ => return None,
    };
    if !fill.visible || fill.opacity < 1.0 || fill.blend != Default::default() || !fill.effects.is_empty() {
        return None;
    }
    let mut at = [Point::ZERO; 8];
    for (p, a) in at.iter_mut().zip(&ring.anchors) {
        if a.has_in() || a.has_out() {
            return None;
        }
        *p = view * a.p;
    }
    let at = at.get(..count)?;
    let mut rgb = [[0.0f32; 3]; 8];
    let blended = match &fill.paint {
        Paint::Gradient(g) => {
            let f = g.freeform.as_ref()?;
            // colours at the outline's own corners, as a fan
            if f.points.len() != count || f.triangles.len() != count - 2 || !f.lines.is_empty() || f.points.iter().any(|p| p.opacity < 1.0) {
                return None;
            }
            for (c, p) in rgb.iter_mut().zip(&f.points) {
                *c = ink.rgb(&p.color);
            }
            true
        }
        p => {
            let c = ink.rgb(&p.color()?);
            rgb = [c; 8];
            false
        }
    };
    // convex: every turn the same way
    let turn = |k: usize| (at[(k + 1) % count] - at[k]).cross(at[(k + 2) % count] - at[(k + 1) % count]);
    if count > 3 && !((0..count).all(|k| turn(k) >= -1e-9) || (0..count).all(|k| turn(k) <= 1e-9)) {
        return None;
    }
    let edge = match stroke {
        // the hairline of the face's own colours only closes seams, and there are none here
        Some(s) if s.visible && matches!(s.paint, Paint::Gradient(_)) => None,
        Some(s) if s.visible => {
            let plain = s.opacity >= 1.0 && s.blend == Default::default() && s.effects.is_empty() && s.dash.is_none() && s.brush.is_none();
            let c = s.paint.color().filter(|_| plain)?;
            let c = ink.rgb(&c);
            (blended || c != rgb[0]).then(|| (0.5 * s.width * view.determinant().abs().sqrt(), c))
        }
        _ => None,
    };
    for k in 1..count - 1 {
        out.push(Tri { at: [at[0], at[k], at[k + 1]], rgb: [rgb[0], rgb[k], rgb[k + 1]] });
    }
    if let Some((r, c)) = edge {
        for k in 0..count {
            let (p, q) = (at[k], at[(k + 1) % count]);
            let d = q - p;
            let len = d.hypot();
            if len > 1e-9 {
                let n = splinx_geom::Vec2::new(-d.y, d.x) * (r / len);
                out.push(Tri { at: [p + n, q + n, q - n], rgb: [c; 3] });
                out.push(Tri { at: [p + n, q - n, p - n], rgb: [c; 3] });
            }
            // a round join: six sides are round enough at a line's width, twelve at a thick one's
            let sides = if r < 2.0 { 6 } else { 12 };
            let on = |i: usize| p + splinx_geom::Vec2::from_angle(std::f64::consts::TAU * i as f64 / sides as f64) * r;
            for i in 1..sides - 1 {
                out.push(Tri { at: [on(0), on(i), on(i + 1)], rgb: [c; 3] });
            }
        }
    }
    Some(blended)
}

impl Renderer {
    /// Draw the run of faces `children` starts with as one picture → how many children it drew, or how
    /// many to draw as paths instead (too few smooth faces to be worth it).
    pub(crate) fn draw_faces(&mut self, ctx: &mut RenderContext, f: &Frame, children: &[Arc<Node>]) -> Result<usize, usize> {
        // (a look at the first few tells a solid from ordinary art)
        let smooth = |n: &Arc<Node>| matches!(n.appearance.items.first(), Some(AppearanceItem::Fill(f)) if matches!(&f.paint, Paint::Gradient(g) if g.freeform.is_some()));
        if children.len() < FEWEST || !children.iter().take(FEWEST).any(smooth) {
            return Err(1);
        }
        let mut tris = vec![];
        let (mut count, mut blended) = (0, 0);
        for n in children {
            if f.opts.hidden.contains(&n.id) {
                break;
            }
            match face(n, f.view, f.ink, &mut tris) {
                Some(b) => {
                    count += 1;
                    blended += usize::from(b);
                }
                None => break,
            }
        }
        if blended < FEWEST {
            return Err(count.max(1));
        }
        self.paint_triangles(ctx, f, tris);
        self.stats.drawn += count;
        Ok(count)
    }

    /// Draw a solid's faces (in document units, in paint order).
    pub(crate) fn draw_triangles(&mut self, ctx: &mut RenderContext, f: &Frame, faces: &[splinx_three::FaceTriangle]) {
        // (display colours as they are; ink planes through their conversion)
        let ink = |c: [f32; 3]| if f.ink == Ink::Display { c } else { f.ink.rgb(&splinx_color::Color::rgb(c[0], c[1], c[2])) };
        let at = |q: [f64; 2]| f.view * Point::new(q[0], q[1]);
        self.paint_triangles(ctx, f, faces.iter().map(|t| Tri { at: t.at.map(at), rgb: t.rgb.map(ink) }).collect());
    }

    /// Draw triangles given in pixels, in paint order.
    fn paint_triangles(&mut self, ctx: &mut RenderContext, f: &Frame, mut tris: Vec<Tri>) {
        let pts = tris.iter().flat_map(|t| t.at);
        let (lo, hi) = pts.fold((Point::new(f64::MAX, f64::MAX), Point::new(f64::MIN, f64::MIN)), |(lo, hi), p| {
            (Point::new(lo.x.min(p.x), lo.y.min(p.y)), Point::new(hi.x.max(p.x), hi.y.max(p.y)))
        });
        let seen = f.view.transform_rect_bbox(f.visible).intersect(Rect::new(0.0, 0.0, f64::from(ctx.width()), f64::from(ctx.height())));
        let r = Rect::new(lo.x.floor(), lo.y.floor(), hi.x.ceil(), hi.y.ceil()).intersect(seen);
        let r = Rect::new(r.x0.floor(), r.y0.floor(), r.x1.ceil(), r.y1.ceil());
        if r.width() < 1.0 || r.height() < 1.0 {
            return;
        }
        for p in tris.iter_mut().flat_map(|t| &mut t.at) {
            *p -= r.origin().to_vec2();
        }
        let threads = if self.threads == 0 { 1 } else { splinx_three::worker_threads() };
        let pm = draw(&tris, r.width() as usize, r.height() as usize, threads);
        crate::group::draw_pixmap(ctx, Arc::new(pm), (r.x0, r.y0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(at: [(f64, f64); 3], c: [f32; 3]) -> Tri {
        Tri { at: at.map(|(x, y)| Point::new(x, y)), rgb: [c; 3] }
    }

    #[test]
    fn faces_that_share_an_edge_cover_every_pixel_of_it_once() {
        // a fan of triangles over a square, their common corner off the pixel grid
        let c = (31.3, 28.7);
        let ring = [(4.0, 4.0), (40.0, 4.0), (60.0, 4.0), (60.0, 33.0), (60.0, 60.0), (17.0, 60.0), (4.0, 60.0), (4.0, 21.0)];
        let fan: Vec<Tri> = (0..8).map(|k| tri([c, ring[k], ring[(k + 1) % 8]], [1.0, 0.5, 0.0])).collect();
        let pm = draw(&fan, 64, 64, 1);
        for y in 0..64 {
            for x in 0..64 {
                let p = pm.data()[y * 64 + x];
                let inside = (4..60).contains(&x) && (4..60).contains(&y);
                assert_eq!((p.r, p.a), if inside { (255, 255) } else { (0, 0) }, "{x} {y}");
            }
        }
    }

    #[test]
    fn the_last_painted_is_on_top_and_an_edge_covers_its_share() {
        let far = tri([(0.0, 0.0), (20.0, 0.0), (0.0, 20.0)], [1.0, 0.0, 0.0]);
        let near = tri([(0.0, 0.0), (10.5, 0.0), (0.0, 10.5)], [0.0, 0.0, 1.0]);
        let pm = draw(&[far, near], 20, 20, 1);
        assert_eq!((pm.data()[0].r, pm.data()[0].b), (0, 255));
        assert_eq!((pm.data()[12].r, pm.data()[12].b), (255, 0));
        // a half-covered pixel
        let half = draw(&[tri([(0.0, 0.0), (0.5, 0.0), (0.5, 40.0)], [1.0; 3]), tri([(0.0, 0.0), (0.5, 40.0), (0.0, 40.0)], [1.0; 3])], 4, 4, 1);
        assert_eq!(half.data()[4].a, 128);
        // colours blend from corner to corner
        let mut t = tri([(0.0, 0.0), (32.0, 0.0), (0.0, 32.0)], [0.0; 3]);
        t.rgb[1] = [1.0; 3];
        let pm = draw(&[t], 32, 32, 1);
        let at = |x: usize| f64::from(pm.data()[x].r);
        assert!((at(16) - 255.0 * 16.5 / 32.0).abs() < 1.0, "{}", at(16));
    }

    #[test]
    fn threads_do_not_change_the_picture_and_bad_points_are_left_out() {
        let mut list: Vec<Tri> = (0..60)
            .map(|k| {
                let a = f64::from(k) * 0.7;
                tri([(20.0 + 30.0 * a.cos(), 60.0), (3.0 + f64::from(k), 90.0 * a.sin().abs()), (70.0, 10.0 + a)], [k as f32 / 60.0, 0.3, 0.8])
            })
            .collect();
        list.push(tri([(f64::NAN, 0.0), (1.0, 1.0), (5.0, 0.0)], [1.0; 3]));
        list.push(tri([(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)], [1.0; 3]));
        let one = draw(&list, 80, 95, 1);
        for threads in [2, 7] {
            assert_eq!(draw(&list, 80, 95, threads).data(), one.data());
        }
    }
}
