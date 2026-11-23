//! The in-between of an equation step: every glyph where it is a share `s` of the way from the first equation to
//! the second ([`pose`]), as outlines with opacities.
//!
//! - A glyph that **moves** keeps its outline: it travels on an arc from its place in the first equation to its
//!   place in the second and is resized on the way (exact at both ends).
//! - A glyph that **morphs** (`+` into `−`, a slash into a fraction bar) blends its outline into the other one
//!   ([`splinx_geom::morph`]) while it travels.
//! - A **copy** (split) leaves its source at full strength; a glyph **merging** into another fades as it arrives.
//! - Glyphs that leave fade out where they are; glyphs that arrive fade in where they will be.
//! - A **replacement** (two different statements) lifts the old one away while the new one rises in.
//!
//! Each glyph has its own window inside the step (`stagger`): glyphs to the left of the second equation start
//! first, so a rewrite reads left to right.

use std::sync::Arc;

use splinx_geom::{Affine, BezPath, MorphOptions, PathData, Point, Rect, Shape, Vec2};

use super::Spanned;
use super::correspond::{Correspondence, Motion, Pair};

/// How a step plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseOptions {
    /// 0–0.9: the share of the step over which glyph starts are spread (0: all together).
    pub stagger: f64,
    /// Arcs are multiplied by this (0: straight lines).
    pub arc: f64,
}

impl Default for PoseOptions {
    fn default() -> Self {
        Self { stagger: 0.2, arc: 1.0 }
    }
}

/// One piece of a posed frame: an outline in document space and its opacity (0–1).
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub path: BezPath,
    pub opacity: f64,
}

/// Smooth start and end (C¹).
pub fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The point a share `s` of the way from `a` to `b`: a straight line, or an arc turning `deg` degrees.
pub fn arc_point(a: Point, b: Point, s: f64, deg: f64) -> Point {
    let deg = deg.clamp(-359.0, 359.0);
    if deg.abs() < 1e-6 || a.distance(b) < 1e-9 {
        return a.lerp(b, s);
    }
    let th = deg.to_radians();
    let v = b - a;
    let mid = a.midpoint(b);
    // y down: a positive angle turns clockwise on screen, over the top when moving right
    let o = mid + Vec2::new(-v.y, v.x) / (2.0 * (th / 2.0).tan());
    let r = a - o;
    let (c, sn) = ((th * s).cos(), (th * s).sin());
    o + Vec2::new(c * r.x - sn * r.y, sn * r.x + c * r.y)
}

/// The share of its own window a glyph is at when the step is at `s`.
fn local(s: f64, order: f64, stagger: f64) -> f64 {
    let st = stagger.clamp(0.0, 0.9);
    let start = order.clamp(0.0, 1.0) * st;
    smooth((s - start) / (1.0 - st))
}

/// Glyph `g` of `e` placed by `xf`: its outline and box in document space.
fn placed(e: &Spanned, g: u32, xf: Affine) -> Option<(BezPath, Rect)> {
    let gl = e.glyphs.get(g as usize)?;
    let p = xf * gl.outline(&e.path);
    let b = p.bounding_box();
    Some((p, b))
}

/// The size of a box (its larger side, never zero).
fn size(r: Rect) -> f64 {
    r.width().max(r.height()).max(1e-9)
}

/// `path` (with box `from`) moved and scaled so its box's centre is `c` and its size `k` times its own.
fn moved(path: &BezPath, from: Rect, c: Point, k: f64) -> BezPath {
    let o = from.center();
    Affine::translate(c.to_vec2()) * Affine::scale(k) * Affine::translate(-o.to_vec2()) * path.clone()
}

/// A morph of two outlines about their centres (cached by the shape-key cache).
fn morph_of(pa: &BezPath, ba: Rect, pb: &BezPath, bb: Rect) -> Arc<splinx_geom::Morph> {
    let a = PathData::from_bezpath(&(Affine::translate(-ba.center().to_vec2()) * pa.clone()));
    let b = PathData::from_bezpath(&(Affine::translate(-bb.center().to_vec2()) * pb.clone()));
    crate::shapekeys::morph(&a, &b, &MorphOptions { linear: true, ..Default::default() })
}

/// The two ends of a step, placed in the document, and how it plays.
struct Ends<'a> {
    a: &'a Spanned,
    b: &'a Spanned,
    xa: Affine,
    xb: Affine,
    o: &'a PoseOptions,
}

/// One pair at step share `s`: its runs.
fn pair_at(e: &Ends, p: &Pair, s: f64, out: &mut Vec<Run>) {
    let Ends { a, b, xa, xb, o } = *e;
    let u = local(s, p.order, o.stagger);
    let ga = p.a.and_then(|g| placed(a, g, xa));
    let gb = p.b.and_then(|g| placed(b, g, xb));
    match (p.motion, ga, gb) {
        (Motion::FadeOut | Motion::Cancel, Some((pa, _)), _) => {
            let k = 1.0 - (u / 0.6).clamp(0.0, 1.0);
            if k > 0.0 {
                out.push(Run { path: pa, opacity: k });
            }
        }
        (Motion::FadeIn, _, Some((pb, _))) => {
            let k = ((u - 0.4) / 0.6).clamp(0.0, 1.0);
            if k > 0.0 {
                out.push(Run { path: pb, opacity: k });
            }
        }
        (Motion::Move | Motion::Split | Motion::Merge, Some((pa, ba)), Some((pb, bb))) => {
            let c = arc_point(ba.center(), bb.center(), u, p.arc * o.arc);
            let ratio = size(bb) / size(ba);
            let k = 1.0 + (ratio - 1.0) * u;
            // a split copy is the new glyph from the start (the same symbol): drawn from b's outline
            let path = if p.motion == Motion::Split { moved(&pb, bb, c, k / ratio) } else { moved(&pa, ba, c, k) };
            let opacity = if p.motion == Motion::Merge { 1.0 - ((u - 0.5) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
            if opacity > 0.0 {
                out.push(Run { path, opacity });
            }
        }
        (Motion::Morph, Some((pa, ba)), Some((pb, bb))) => {
            let c = arc_point(ba.center(), bb.center(), u, p.arc * o.arc);
            let rule = |e: &Spanned, g: Option<u32>| g.and_then(|g| e.glyphs.get(g as usize)).is_some_and(|x| x.kind == super::GlyphKind::Rule);
            if rule(a, p.a) || rule(b, p.b) {
                // a slash and a bar (simple outlines): one outline becomes the other
                let m = morph_of(&pa, ba, &pb, bb);
                out.push(Run { path: Affine::translate(c.to_vec2()) * m.at(u).to_bezpath(), opacity: 1.0 });
            } else {
                // two glyphs (+ and −, > and <): their outlines cross-fade as one travels; an outline morph between
                // letters goes through shapes that are neither
                let k = 1.0 + (size(bb) / size(ba) - 1.0) * u;
                let fade_out = 1.0 - ((u - 0.25) / 0.4).clamp(0.0, 1.0);
                let fade_in = ((u - 0.35) / 0.4).clamp(0.0, 1.0);
                if fade_out > 0.0 {
                    out.push(Run { path: moved(&pa, ba, c, k), opacity: fade_out });
                }
                if fade_in > 0.0 {
                    out.push(Run { path: moved(&pb, bb, c, k * size(ba) / size(bb)), opacity: fade_in });
                }
            }
        }
        _ => {}
    }
}

/// The step from `a` to `b` at share `s` (0: `a`, 1: `b`), each equation placed in the document by its affine.
pub fn pose(a: &Spanned, b: &Spanned, c: &Correspondence, s: f64, xa: Affine, xb: Affine, o: &PoseOptions) -> Vec<Run> {
    let mut out = Vec::with_capacity(c.pairs.len());
    if c.replace {
        // the old statement lifts away and fades; the new one rises into place
        let k = smooth(s);
        let lift = 0.35 * EM_DOC * xa.determinant().abs().sqrt();
        for g in 0..a.glyphs.len() as u32 {
            if let Some((p, _)) = placed(a, g, xa) {
                let op = 1.0 - (k / 0.6).clamp(0.0, 1.0);
                if op > 0.0 {
                    out.push(Run { path: Affine::translate((0.0, -lift * k)) * p, opacity: op });
                }
            }
        }
        for g in 0..b.glyphs.len() as u32 {
            if let Some((p, _)) = placed(b, g, xb) {
                let op = ((k - 0.4) / 0.6).clamp(0.0, 1.0);
                if op > 0.0 {
                    out.push(Run { path: Affine::translate((0.0, lift * (1.0 - k))) * p, opacity: op });
                }
            }
        }
        return out;
    }
    // leaving glyphs under the rest
    let e = Ends { a, b, xa, xb, o };
    for p in c.pairs.iter().filter(|p| matches!(p.motion, Motion::FadeOut | Motion::Cancel | Motion::Merge)) {
        pair_at(&e, p, s, &mut out);
    }
    for p in c.pairs.iter().filter(|p| !matches!(p.motion, Motion::FadeOut | Motion::Cancel | Motion::Merge)) {
        pair_at(&e, p, s, &mut out);
    }
    out
}

/// An em in typeset space.
const EM_DOC: f64 = 10.0;

/// Runs with about the same opacity merged into one path each (`bands` steps of opacity): what a frame draws.
pub fn banded(runs: Vec<Run>, bands: u32) -> Vec<Run> {
    let bands = bands.max(1);
    let mut by: Vec<(u32, BezPath)> = vec![];
    for r in runs {
        let q = (r.opacity.clamp(0.0, 1.0) * f64::from(bands)).round() as u32;
        if q == 0 {
            continue;
        }
        match by.iter_mut().find(|(k, _)| *k == q) {
            Some((_, p)) => p.extend(r.path.elements().iter().copied()),
            None => by.push((q, r.path)),
        }
    }
    by.sort_by_key(|(k, _)| *k);
    by.into_iter().map(|(k, path)| Run { path, opacity: f64::from(k) / f64::from(bands) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcs_pass_over_moving_right_and_under_moving_left() {
        let (a, b) = (Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        let m = arc_point(a, b, 0.5, 90.0);
        assert!((m.x - 5.0).abs() < 1e-9 && m.y < -1.0, "{m:?}: up (y down) going right");
        let m = arc_point(b, a, 0.5, 90.0);
        assert!(m.y > 1.0, "{m:?}: down going left, so two glyphs swapping pass each other");
        assert!(arc_point(a, b, 0.0, 90.0).distance(a) < 1e-9 && arc_point(a, b, 1.0, 90.0).distance(b) < 1e-9);
        assert_eq!(arc_point(a, b, 0.25, 0.0), Point::new(2.5, 0.0));
    }

    #[test]
    fn bands_merge_runs_of_the_same_opacity() {
        let sq = |x: f64| {
            let mut p = BezPath::new();
            p.move_to((x, 0.0));
            p.line_to((x + 1.0, 0.0));
            p.line_to((x + 1.0, 1.0));
            p.close_path();
            p
        };
        let runs = vec![
            Run { path: sq(0.0), opacity: 1.0 },
            Run { path: sq(2.0), opacity: 0.99 },
            Run { path: sq(4.0), opacity: 0.5 },
            Run { path: sq(6.0), opacity: 0.001 },
        ];
        let b = banded(runs, 32);
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].opacity, 1.0);
        assert_eq!(b[1].path.elements().len(), 8);
    }
}
