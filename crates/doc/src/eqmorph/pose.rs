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
//!
//! Colours are the glyphs' own ([`super::Glyph::fill`]: what the source colours, black for the equation's colour): a
//! glyph that stays turns from its colour in the first equation to its colour in the second as it goes (in OKLab);
//! glyphs that leave or arrive keep theirs.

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
    /// The colour of cancel strikes (`0xRRGGBB`; none: the equation's).
    pub strike: Option<u32>,
    /// The equation's colour (`0xRRGGBB`), which glyphs the source leaves black are drawn in: a glyph turning from it
    /// into a colour of its own goes through the colours between. None: it changes colour half way.
    pub base: Option<u32>,
}

impl Default for PoseOptions {
    fn default() -> Self {
        Self { stagger: 0.2, arc: 1.0, strike: None, base: None }
    }
}

/// The colour glyph `g` of `s` is drawn in: its own, or none for the equation's (black on the page).
pub fn glyph_colour(s: &Spanned, g: Option<u32>) -> Option<u32> {
    g.and_then(|g| s.glyphs.get(g as usize)).map(|x| x.fill).filter(|f| *f != 0)
}

/// The colour a share `u` of the way from colour `a` to colour `b` (none: the equation's, `base`), mixed in OKLab.
pub fn mix_colour(a: Option<u32>, b: Option<u32>, u: f64, base: Option<u32>) -> Option<u32> {
    if a == b || u <= 0.0 {
        return a;
    }
    if u >= 1.0 {
        return b;
    }
    let (Some(x), Some(y)) = (a.or(base), b.or(base)) else { return if u < 0.5 { a } else { b } };
    let c = |v: u32| {
        let [_, r, g, b] = v.to_be_bytes();
        splinx_color::Color::rgb8(r, g, b)
    };
    let m = splinx_color::GradientMethod::Perceptual.mix(&c(x), &c(y), u as f32).to_rgb();
    let [r, g, b] = m.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
    Some((r << 16) | (g << 8) | b)
}

/// One piece of a posed frame: an outline in document space, its opacity (0–1), the pair it belongs to and its colour
/// (a glyph's own, a strike's).
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub path: BezPath,
    pub opacity: f64,
    /// Its pair in the correspondence (none: a strike).
    pub pair: Option<u32>,
    /// `0xRRGGBB` instead of the equation's colour (none: the equation's).
    pub color: Option<u32>,
}

/// What a [`Piece`] draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// Glyph `g` of the first equation (`b`: of the second), as placed in the document at its end of the step.
    Glyph { b: bool, g: u32 },
    /// Pair `pair`'s outline morphing from its glyph in the first equation into its glyph in the second, `u` of the way,
    /// centred on the origin ([`morph_of`]).
    Morph { pair: u32, u: f64 },
    /// A cancel strike: a stroke `w` wide from `p0` towards `p1`, drawn on to `draw` of its length.
    Strike { p0: Point, p1: Point, w: f64, draw: f64 },
}

/// One piece of a posed frame before it becomes outlines: a shape, the affine that puts it where it is in the frame
/// (glyphs: from where the step's end places them), its opacity, its pair and colour. Exporters that key motion
/// (Lottie) follow pieces from frame to frame; frames turn them into [`Run`]s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub shape: Drawn,
    pub xf: Affine,
    pub opacity: f64,
    pub pair: Option<u32>,
    pub color: Option<u32>,
}

impl Piece {
    fn glyph(b: bool, g: u32, xf: Affine, opacity: f64, pair: usize, color: Option<u32>) -> Self {
        Self { shape: Drawn::Glyph { b, g }, xf, opacity, pair: u32::try_from(pair).ok(), color }
    }
}

/// The phases of a step with cancels: the strike draws on, then the struck parts go, then the rest closes up.
pub const STRIKE: f64 = 0.35;
pub const STRUCK: f64 = 0.65;
/// The rest starts closing up a little before the struck parts are quite gone.
const CLOSE: f64 = 0.6;
/// Glyphs that stay on the line finish this share of the way through a step with a term crossing a relation, so
/// the gap is ready before the term lands.
const MAKE_ROOM: f64 = 0.8;
/// ... and start once the travelling glyphs have lifted off.
const ROOM_FROM: f64 = 0.3;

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

/// Where pair `p`'s glyph is at its share `u`: on its arc, or for a glyph that travels, lifted `lift` (document units)
/// clear of the line: it rises first, glides across and lands, over the line or under it as its arc says.
fn travel_point(p: &Pair, a: Point, b: Point, u: f64, arc_scale: f64, lift: f64) -> Point {
    if !p.travel || arc_scale.abs() < 1e-9 {
        return arc_point(a, b, u, p.arc * arc_scale);
    }
    let across = smooth((u - 0.12) / 0.76);
    let up = (std::f64::consts::PI * u.clamp(0.0, 1.0)).sin().max(0.0).sqrt();
    // a positive arc passes over going right and under going left
    let over = (p.arc >= 0.0) == (b.x >= a.x);
    let dy = lift * p.lift.clamp(0.5, 3.0) * arc_scale.abs().min(2.0) * up * if over { -1.0 } else { 1.0 };
    Point::new(a.x + (b.x - a.x) * across, a.y + (b.y - a.y) * across + dy)
}

/// The share of its own window a glyph is at when the step is at `s`: the window `[w0, w1]` of the step, with
/// starts spread over `stagger` of it by `order`.
fn local(s: f64, order: f64, stagger: f64, w0: f64, w1: f64) -> f64 {
    let st = stagger.clamp(0.0, 0.9);
    let span = (w1 - w0).max(1e-9);
    let v = (s - w0) / span;
    let start = order.clamp(0.0, 1.0) * st;
    smooth((v - start) / (1.0 - st))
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

/// The affine that moves and scales a shape with box `from` so its box's centre is `c` and its size `k` times its own.
fn moved(from: Rect, c: Point, k: f64) -> Affine {
    let o = from.center();
    Affine::translate(c.to_vec2()) * Affine::scale(k) * Affine::translate(-o.to_vec2())
}

/// A morph of two outlines about their centres (cached by the shape-key cache).
pub fn morph_of(pa: &BezPath, ba: Rect, pb: &BezPath, bb: Rect) -> Arc<splinx_geom::Morph> {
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
    /// How high travelling glyphs pass, in document units.
    lift: f64,
}

/// The point a glyph travels by: its box's centre, or for a glyph that changes size between a script and the line,
/// the middle of its bottom edge (it grows and shrinks on its baseline).
fn anchor(r: Rect, script: bool) -> Point {
    if script { Point::new(r.center().x, r.y1) } else { r.center() }
}

/// The affine that moves and scales a shape with box `from` so its anchor is at `c`, `k` times its own size.
fn moved_by(from: Rect, script: bool, c: Point, k: f64) -> Affine {
    let o = anchor(from, script);
    Affine::translate(c.to_vec2()) * Affine::scale(k) * Affine::translate(-o.to_vec2())
}

/// One pair at its own share `u` of the way: its pieces.
fn pair_at(e: &Ends, i: usize, p: &Pair, u: f64, out: &mut Vec<Piece>) {
    let Ends { a, b, xa, xb, o, .. } = *e;
    let ga = p.a.and_then(|g| placed(a, g, xa).map(|(_, r)| (g, r)));
    let gb = p.b.and_then(|g| placed(b, g, xb).map(|(_, r)| (g, r)));
    let place = |s: &Spanned, g: Option<u32>| g.and_then(|g| s.atom(g as usize)).map(|at| at.place);
    let script = place(a, p.a).is_some_and(|x| x.is_script()) != place(b, p.b).is_some_and(|x| x.is_script());
    // its colour on the way (a glyph that leaves or arrives keeps its own)
    let (ca, cb) = (glyph_colour(a, p.a), glyph_colour(b, p.b));
    let colour = mix_colour(ca, cb, u, o.base);
    match (p.motion, ga, gb) {
        (Motion::FadeOut, Some((g, _)), _) => {
            let k = 1.0 - u;
            if k > 0.0 {
                out.push(Piece::glyph(false, g, Affine::IDENTITY, k, i, ca));
            }
        }
        (Motion::FadeIn, _, Some((g, _))) => {
            if u > 0.0 {
                out.push(Piece::glyph(true, g, Affine::IDENTITY, u, i, cb));
            }
        }
        (Motion::Move | Motion::Split | Motion::Merge, Some((ia, ba)), Some((ib, bb))) => {
            let c = travel_point(p, anchor(ba, script), anchor(bb, script), u, o.arc, e.lift);
            let ratio = size(bb) / size(ba);
            let k = 1.0 + (ratio - 1.0) * u;
            let opacity = if p.motion == Motion::Merge { 1.0 - ((u - 0.5) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
            if opacity > 0.0 {
                // a split copy is the new glyph from the start (the same symbol): drawn from b's outline
                out.push(if p.motion == Motion::Split {
                    Piece::glyph(true, ib, moved_by(bb, script, c, k / ratio), opacity, i, colour)
                } else {
                    Piece::glyph(false, ia, moved_by(ba, script, c, k), opacity, i, colour)
                });
            }
        }
        (Motion::Morph, Some((ia, ba)), Some((ib, bb))) => {
            let c = travel_point(p, ba.center(), bb.center(), u, o.arc, e.lift);
            let rule = |e: &Spanned, g: Option<u32>| g.and_then(|g| e.glyphs.get(g as usize)).is_some_and(|x| x.kind == super::GlyphKind::Rule);
            if rule(a, p.a) || rule(b, p.b) {
                // a slash and a bar (simple outlines): one outline becomes the other
                let pair = u32::try_from(i).unwrap_or(u32::MAX);
                out.push(Piece {
                    shape: Drawn::Morph { pair, u },
                    xf: Affine::translate(c.to_vec2()),
                    opacity: 1.0,
                    pair: Some(pair),
                    color: colour,
                });
            } else {
                // two glyphs (+ and −, > and <): their outlines cross-fade at the top of the way; an outline morph
                // between letters goes through shapes that are neither
                let k = 1.0 + (size(bb) / size(ba) - 1.0) * u;
                let fade_out = 1.0 - ((u - 0.35) / 0.2).clamp(0.0, 1.0);
                let fade_in = ((u - 0.45) / 0.2).clamp(0.0, 1.0);
                if fade_out > 0.0 {
                    out.push(Piece::glyph(false, ia, moved(ba, c, k), fade_out, i, colour));
                }
                if fade_in > 0.0 {
                    out.push(Piece::glyph(true, ib, moved(bb, c, k * size(ba) / size(bb)), fade_in, i, colour));
                }
            }
        }
        _ => {}
    }
}

/// A stroke from `p` to `q`, `w` wide, as a filled outline with round ends.
fn stroke(p: Point, q: Point, w: f64) -> BezPath {
    let d = q - p;
    let len = d.hypot().max(1e-9);
    let n = Vec2::new(-d.y, d.x) / len * (w / 2.0);
    let t = d / len * (w / 2.0);
    // a K of 0.5523 makes quarter circles of the ends
    let k = 0.5523;
    let mut b = BezPath::new();
    b.move_to(p + n);
    b.line_to(q + n);
    b.curve_to(q + n + t * k, q + t + n * k, q + t);
    b.curve_to(q + t - n * k, q - n + t * k, q - n);
    b.line_to(p - n);
    b.curve_to(p - n - t * k, p - t - n * k, p - t);
    b.curve_to(p - t + n * k, p + n - t * k, p + n);
    b.close_path();
    b
}

/// The step from `a` to `b` at share `s` (0: `a`, 1: `b`), each equation placed in the document by its affine.
pub fn pose(a: &Spanned, b: &Spanned, c: &Correspondence, s: f64, xa: Affine, xb: Affine, o: &PoseOptions) -> Vec<Run> {
    pieces(a, b, c, s, xa, xb, o).iter().filter_map(|p| run_of(a, b, c, xa, xb, p)).collect()
}

/// A piece's outline in the frame (none: a glyph or pair that isn't there).
pub fn run_of(a: &Spanned, b: &Spanned, c: &Correspondence, xa: Affine, xb: Affine, p: &Piece) -> Option<Run> {
    let path = match p.shape {
        Drawn::Glyph { b: false, g } => placed(a, g, xa)?.0,
        Drawn::Glyph { b: true, g } => placed(b, g, xb)?.0,
        Drawn::Morph { pair, u } => {
            let q = c.pairs.get(pair as usize)?;
            let ((pa, ba), (pb, bb)) = (placed(a, q.a?, xa)?, placed(b, q.b?, xb)?);
            morph_of(&pa, ba, &pb, bb).at(u).to_bezpath()
        }
        Drawn::Strike { p0, p1, w, draw } => stroke(p0, p0.lerp(p1, draw), w),
    };
    Some(Run { path: p.xf * path, opacity: p.opacity, pair: p.pair, color: p.color })
}

/// The pieces of the step from `a` to `b` at share `s` (what [`pose`] draws, before it is turned into outlines).
pub fn pieces(a: &Spanned, b: &Spanned, c: &Correspondence, s: f64, xa: Affine, xb: Affine, o: &PoseOptions) -> Vec<Piece> {
    let mut out = Vec::with_capacity(c.pairs.len());
    if c.replace {
        // the old statement lifts away and fades; the new one rises into place
        let k = smooth(s);
        let lift = 0.35 * EM_DOC * xa.determinant().abs().sqrt();
        for g in 0..a.glyphs.len() as u32 {
            let op = 1.0 - (k / 0.6).clamp(0.0, 1.0);
            if op > 0.0 {
                let xf = Affine::translate((0.0, -lift * k));
                out.push(Piece { shape: Drawn::Glyph { b: false, g }, xf, opacity: op, pair: None, color: glyph_colour(a, Some(g)) });
            }
        }
        for g in 0..b.glyphs.len() as u32 {
            let op = ((k - 0.4) / 0.6).clamp(0.0, 1.0);
            if op > 0.0 {
                let xf = Affine::translate((0.0, lift * (1.0 - k)));
                out.push(Piece { shape: Drawn::Glyph { b: true, g }, xf, opacity: op, pair: None, color: glyph_colour(b, Some(g)) });
            }
        }
        return out;
    }
    let lift = super::correspond::CLEAR * EM_DOC * xa.determinant().abs().sqrt();
    let e = Ends { a, b, xa, xb, o, lift };
    // with cancels: strike, let the struck parts go, then close up
    let cancels = c.pairs.iter().any(|p| p.motion == Motion::Cancel);
    let rest = if cancels { ((s - CLOSE) / (1.0 - CLOSE)).clamp(0.0, 1.0) } else { s };
    if cancels {
        strikes(&e, c, s, &mut out);
    }
    // a term crossing a relation travels the whole step; what stays on the line makes room first
    let crossing = c.pairs.iter().any(|p| p.travel);
    let window = |p: &Pair| -> (f64, f64) {
        match p.motion {
            Motion::FadeOut => (0.0, 0.55),
            Motion::FadeIn => (0.45, 1.0),
            _ if p.travel => (0.0, 1.0),
            _ if crossing => (ROOM_FROM, MAKE_ROOM),
            _ => (0.0, 1.0),
        }
    };
    let leaving = |p: &Pair| matches!(p.motion, Motion::FadeOut | Motion::Merge);
    // leaving glyphs under the rest
    for (i, p) in c.pairs.iter().enumerate().filter(|(_, p)| leaving(p)) {
        let (w0, w1) = window(p);
        pair_at(&e, i, p, local(rest, p.order, o.stagger, w0, w1), &mut out);
    }
    for (i, p) in c.pairs.iter().enumerate().filter(|(_, p)| !leaving(p) && p.motion != Motion::Cancel) {
        let (w0, w1) = window(p);
        let stagger = if p.travel { 0.0 } else { o.stagger };
        pair_at(&e, i, p, local(rest, p.order, stagger, w0, w1), &mut out);
    }
    out
}

/// Cancelled glyphs: each `\\cancel{…}` is struck by a rising diagonal that draws on, then the glyphs and the strike
/// shrink a little and fade.
fn strikes(e: &Ends, c: &Correspondence, s: f64, out: &mut Vec<Piece>) {
    let mut groups: Vec<u16> = c.pairs.iter().filter(|p| p.motion == Motion::Cancel).filter_map(|p| p.group).collect();
    groups.sort_unstable();
    groups.dedup();
    let draw = smooth(s / STRIKE);
    let gone = smooth((s - STRIKE) / (STRUCK - STRIKE));
    let opacity = 1.0 - gone;
    if opacity <= 0.0 {
        return;
    }
    let k = 1.0 - 0.25 * gone;
    for g in groups {
        let members: Vec<(usize, &Pair)> = c.pairs.iter().enumerate().filter(|(_, p)| p.motion == Motion::Cancel && p.group == Some(g)).collect();
        let placed_all: Vec<(usize, u32, Rect)> =
            members.iter().filter_map(|(i, p)| placed(e.a, p.a?, e.xa).map(|(_, ba)| (*i, p.a.unwrap_or(0), ba))).collect();
        let Some(bx) = placed_all.iter().map(|(_, _, r)| *r).reduce(|x, y| x.union(y)) else { continue };
        let centre = bx.center();
        let shrink = Affine::translate(centre.to_vec2()) * Affine::scale(k) * Affine::translate(-centre.to_vec2());
        for (i, g, _) in &placed_all {
            let colour = glyph_colour(e.a, c.pairs.get(*i).and_then(|p| p.a));
            out.push(Piece::glyph(false, *g, shrink, opacity, *i, colour));
        }
        if draw > 0.0 {
            // from below left to above right, a little beyond the glyphs
            let h = bx.height().max(bx.width() * 0.6);
            let pad = 0.18 * h;
            let p0 = Point::new(bx.x0 - pad * 0.6, bx.y1 + pad * 0.4);
            let p1 = Point::new(bx.x1 + pad * 0.6, bx.y0 - pad * 0.4);
            let w = (0.1 * h).max(0.6);
            out.push(Piece { shape: Drawn::Strike { p0, p1, w, draw }, xf: shrink, opacity, pair: None, color: e.o.strike });
        }
    }
}

/// Where to put `a` and `b` (typeset) to look at a step: baselines on y = 0, `b` moved sideways so its first relation is
/// where `a`'s is (as steps align them), or both left-aligned when either has none.
pub fn aligned(a: &Spanned, b: &Spanned) -> (Affine, Affine) {
    let dx = super::correspond::rel_shift(a, b);
    (Affine::translate((0.0, -a.bx.baseline)), Affine::translate((dx, -b.bx.baseline)))
}

/// The term a glyph belongs to (its sign included), if any.
fn term_of(s: &Spanned, g: u32) -> Option<u32> {
    let i = (*s.atom_of.get(g as usize)?)?;
    let at = s.parsed.atoms.get(i as usize)?;
    at.term.or_else(|| s.parsed.terms.iter().position(|t| t.sign_atom == Some(i)).map(|k| k as u32))
}

/// Glyphs that collide in the in-betweens: at each of `samples` shares of the step, two solid glyphs (opacity over
/// 0.95) of different terms (a relation is a term of its own) whose boxes overlap by more than a tenth of their size
/// → `(share, pair, pair)`. A step with none reads cleanly: nothing passes through anything else.
pub fn collisions(a: &Spanned, b: &Spanned, c: &Correspondence, xa: Affine, xb: Affine, o: &PoseOptions, samples: usize) -> Vec<(f64, u32, u32)> {
    // a copy flies out of its source: the two start together
    let source = |i: u32| -> u32 {
        match c.pairs.get(i as usize) {
            Some(p) if p.motion == Motion::Split => c.pairs.iter().position(|q| q.motion != Motion::Split && q.a == p.a).map_or(i, |k| k as u32),
            _ => i,
        }
    };
    let group = |i: u32| -> u64 {
        let i = source(i);
        let Some(p) = c.pairs.get(i as usize) else { return u64::MAX };
        match p.b.and_then(|g| term_of(b, g)).or_else(|| p.a.and_then(|g| term_of(a, g))) {
            Some(t) => u64::from(t),
            None => (1 << 40) + u64::from(i),
        }
    };
    let mut out = vec![];
    for k in 1..samples {
        let s = k as f64 / samples as f64;
        let boxes: Vec<(u32, Rect)> = pose(a, b, c, s, xa, xb, o)
            .into_iter()
            .filter(|r| r.opacity > 0.95)
            .filter_map(|r| {
                let bb = r.path.bounding_box();
                let inset = 0.1 * bb.width().min(bb.height());
                Some((r.pair?, bb.inset(-inset)))
            })
            .collect();
        for (x, (i, bi)) in boxes.iter().enumerate() {
            for (j, bj) in boxes.iter().skip(x + 1) {
                if i != j && group(*i) != group(*j) && bi.intersect(*bj).area() > 0.0 {
                    out.push((s, *i, *j));
                }
            }
        }
    }
    out
}

/// An em in typeset space.
const EM_DOC: f64 = 10.0;

/// Runs with about the same opacity merged into one path each (`bands` steps of opacity): what a frame draws.
pub fn banded(runs: Vec<Run>, bands: u32) -> Vec<Run> {
    let bands = bands.max(1);
    let mut by: Vec<((u32, Option<u32>), BezPath)> = vec![];
    for r in runs {
        let q = (r.opacity.clamp(0.0, 1.0) * f64::from(bands)).round() as u32;
        if q == 0 {
            continue;
        }
        match by.iter_mut().find(|(k, _)| *k == (q, r.color)) {
            Some((_, p)) => p.extend(r.path.elements().iter().copied()),
            None => by.push(((q, r.color), r.path)),
        }
    }
    by.sort_by_key(|(k, _)| *k);
    by.into_iter().map(|((k, color), path)| Run { path, opacity: f64::from(k) / f64::from(bands), pair: None, color }).collect()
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
    fn colours_mix_in_oklab_and_keep_their_ends() {
        let (orange, blue) = (Some(0xE8590C), Some(0x1971C2));
        assert_eq!(mix_colour(orange, blue, 0.0, None), orange);
        assert_eq!(mix_colour(orange, blue, 1.0, None), blue);
        assert_eq!(mix_colour(orange, orange, 0.5, None), orange);
        assert_eq!(mix_colour(None, None, 0.5, Some(0xFF0000)), None, "the equation's colour stays the equation's");
        // red to blue through OKLab's clear purple, not RGB's dark one
        let m = mix_colour(Some(0xFF0000), Some(0x0000FF), 0.5, None).unwrap();
        let (r, g, b) = (m >> 16, (m >> 8) & 0xFF, m & 0xFF);
        assert!(r > 127 && b > 150 && g > 50 && g < 105, "{m:06X}");
        // to and from the equation's colour
        let ink = Some(0x16143C);
        let m = mix_colour(None, orange, 0.5, ink).unwrap();
        assert!(m != 0x16143C && m != 0xE8590C, "{m:06X}");
        assert_eq!(mix_colour(orange, None, 0.25, None), orange, "no equation colour known: it changes half way");
        assert_eq!(mix_colour(orange, None, 0.75, None), None);
    }

    /// A glyph that stays turns from its colour in one step to its colour in the next; glyphs that leave or arrive
    /// keep theirs.
    #[test]
    fn glyphs_keep_their_colours_on_the_way() {
        use crate::eqmorph::correspond::tests::fake;
        use crate::eqmorph::correspond::{MatchOptions, correspond};
        let tint = |mut s: Spanned, text: &str, rgb: u32| {
            for g in 0..s.glyphs.len() {
                if s.atom(g).is_some_and(|at| s.text(at) == text) {
                    s.glyphs[g].fill = rgb;
                }
            }
            s
        };
        let (a, b) = (tint(fake("2x = 7 - 3"), "x", 0xE8590C), tint(tint(fake("2x = 4"), "x", 0x1971C2), "4", 0x2F9E44));
        let a = tint(a, "7", 0x7048E8);
        let c = correspond(&a, &b, &MatchOptions::default());
        let o = PoseOptions { base: Some(0x16143C), ..Default::default() };
        let pair = |sa: &str, sb: &str| {
            c.pairs
                .iter()
                .position(|p| {
                    p.a.and_then(|g| a.atom(g as usize)).map(|at| a.text(at)).unwrap_or("") == sa
                        && p.b.and_then(|g| b.atom(g as usize)).map(|at| b.text(at)).unwrap_or("") == sb
                })
                .unwrap() as u32
        };
        let colour =
            |s: f64, i: u32| pose(&a, &b, &c, s, Affine::IDENTITY, Affine::IDENTITY, &o).into_iter().find(|r| r.pair == Some(i)).map(|r| r.color);
        let x = pair("x", "x");
        assert_eq!(colour(0.0, x), Some(Some(0xE8590C)));
        assert_eq!(colour(1.0, x), Some(Some(0x1971C2)));
        let mid = colour(0.5, x).unwrap().unwrap();
        assert!(mid != 0xE8590C && mid != 0x1971C2, "between: {mid:06X}");
        // the 2 stays in the equation's colour all the way
        assert_eq!(colour(0.5, pair("2", "2")), Some(None));
        // the 7 fades out in its colour, the 4 fades in in its own
        assert_eq!(colour(0.3, pair("7", "")), Some(Some(0x7048E8)));
        assert_eq!(colour(0.8, pair("", "4")), Some(Some(0x2F9E44)));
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
            Run { path: sq(0.0), opacity: 1.0, pair: None, color: None },
            Run { path: sq(2.0), opacity: 0.99, pair: None, color: None },
            Run { path: sq(4.0), opacity: 0.5, pair: None, color: None },
            Run { path: sq(6.0), opacity: 0.001, pair: None, color: None },
        ];
        let b = banded(runs, 32);
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].opacity, 1.0);
        assert_eq!(b[1].path.elements().len(), 8);
    }
}
