//! Equation steps on the timeline: a [`crate::animation::Prop::Latex`] track holds one LaTeX source per key, and
//! between two keys the equation rewrites itself from one into the next.
//!
//! A key is a step: its source shows from its time on. Its [`StepOptions`] say how the equation gets there: the
//! transition lasts `duration` seconds and ends at the key's time, shaped by the key's ease. Before the first key's
//! transition the equation shows its own source.
//!
//! A frame inside a transition looks both sources up in the [`super::store`] (the engine typesets them), pairs
//! their glyphs ([`super::correspond`], once per pair) and poses them ([`super::pose`]). The pose is transient:
//! the document keeps one equation object, whose outline the frame replaces; glyphs on their way in or out, which
//! need opacities of their own, are drawn by a group the frame adds just above it. Glyphs the sources colour keep
//! their colours: the pose says which subpaths of the outline are in which colour ([`LatexPose::colours`]).

use serde::{Deserialize, Serialize};
use splinx_geom::{Affine, BezPath};

use super::Spanned;
use super::correspond::Hint;
use super::pose::{PoseOptions, Run, banded, pose};
use super::store::{self, PairKey};
use crate::animation::{AnimValue, Key, Track};
use crate::equation::{EqBox, EqColour, Equation};

/// How a step plays (stored on its key).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StepOptions {
    /// Seconds of transition before the key's time (0: a cut).
    pub duration: f64,
    /// Parts that become each other (`{a: text of the source before, b: text of this one}`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<Hint>,
    /// Parts of the source before to strike out (besides its `\cancel{…}`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cancel: Vec<String>,
    /// 0–0.9: how much of the step glyph starts are spread over, left to right.
    pub stagger: f64,
    /// Arcs are multiplied by this (0: straight).
    pub arc: f64,
    /// Glyphs left over pair with copies of the same symbol (off by default: they fade).
    pub copies: bool,
    /// Morph glyph by glyph even between different statements.
    pub force: bool,
    /// Where the step goes: rewrite the equation where it stands, continue on the line below, or replace it.
    pub mode: StepMode,
    /// Keep the first relation (`=`, `<`) where it was, so a derivation lines up on it.
    pub align: bool,
    /// The colour of cancel strikes (`#rrggbb`; none: the equation's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike_color: Option<String>,
    /// The step's transition starts on a narration word or marker (its key is tied there, `duration` later): a new
    /// duration keeps the start where it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_word: bool,
    /// Glyphs keep the colour they had in the step before when this step's source leaves them in the equation's
    /// colour: a term coloured once keeps its colour as it moves through the steps that keep colours.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_colours: bool,
}

/// Where a step goes ([`StepOptions::mode`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepMode {
    /// The equation rewrites itself where it stands.
    #[default]
    Rewrite,
    /// The new step is built on the line below, from copies of the glyphs above, which stay.
    Below,
    /// The old statement lifts away and the new one rises in (no glyph pairs).
    Replace,
}

impl StepMode {
    pub const ALL: [(StepMode, &'static str); 3] = [(StepMode::Rewrite, "rewrite"), (StepMode::Below, "below"), (StepMode::Replace, "replace")];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(s)).map(|(m, _)| *m)
    }
    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|(m, _)| *m == self).map_or("rewrite", |(_, n)| n)
    }
}

impl Default for StepOptions {
    fn default() -> Self {
        Self {
            duration: DURATION,
            hints: vec![],
            cancel: vec![],
            stagger: 0.2,
            arc: 1.0,
            copies: false,
            force: false,
            mode: StepMode::Rewrite,
            align: true,
            strike_color: None,
            on_word: false,
            keep_colours: false,
        }
    }
}

/// A step's transition length unless set, seconds.
pub const DURATION: f64 = 1.0;
/// Most steps (keys) on one equation.
pub const MAX_STEPS: usize = 256;

impl StepOptions {
    pub fn pair_key(&self) -> PairKey {
        PairKey {
            hints: self.hints.clone(),
            cancel: self.cancel.clone(),
            copies: self.copies,
            force: self.force,
            replace: self.mode == StepMode::Replace,
        }
    }

    pub fn pose_options(&self) -> PoseOptions {
        PoseOptions {
            stagger: self.stagger.clamp(0.0, 0.9),
            arc: if self.arc.is_finite() { self.arc.clamp(-4.0, 4.0) } else { 1.0 },
            strike: self.strike_color.as_deref().and_then(hex),
            base: None,
        }
    }
}

/// `#rrggbb` → `0xRRGGBB`.
pub fn hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten()
}

impl StepOptions {}

/// The source a key shows.
pub fn key_latex(k: &Key) -> Option<&str> {
    match &k.value {
        AnimValue::Text(s) => Some(s),
        _ => None,
    }
}

/// Where a step track is at `t`: holding a source, or between two.
#[derive(Clone, Debug, PartialEq)]
pub enum At<'a> {
    Hold(&'a str),
    /// From one source to the next, `s` of the way (eased), with the arriving key's options.
    Between {
        from: &'a str,
        to: &'a str,
        s: f64,
        options: StepOptions,
    },
}

/// Where `track` (keys on an equation whose own source is `rest`) is at `t`.
pub fn at<'a>(track: &'a Track, rest: &'a str, t: f64) -> At<'a> {
    let keys = &track.keys;
    let i = keys.iter().rposition(|k| k.t <= t);
    let from = i.and_then(|i| keys.get(i)).and_then(key_latex).unwrap_or(rest);
    let next = i.map_or(0, |i| i + 1);
    let Some(k) = keys.get(next) else { return At::Hold(from) };
    let Some(to) = key_latex(k) else { return At::Hold(from) };
    let options = k.step.as_deref().cloned().unwrap_or_default();
    // the transition fits between the keys
    let room = i.and_then(|i| keys.get(i)).map_or(f64::INFINITY, |p| k.t - p.t);
    let d = options.duration.max(0.0).min(room);
    if d <= 1e-9 || d.is_nan() || t < k.t - d || from == to {
        return At::Hold(from);
    }
    let s = k.ease.at(((t - (k.t - d)) / d).clamp(0.0, 1.0));
    At::Between { from, to, s, options }
}

/// A posed equation: the outline the object shows (glyphs at full strength) and the runs drawn above it (glyphs
/// fading, strikes), in the document's rest space, with the source and box it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LatexPose {
    pub outline: BezPath,
    pub extras: Vec<Run>,
    pub latex: String,
    pub bx: EqBox,
    /// The outline's subpaths in colours of their own (as [`Equation::colours`]) and how many subpaths it has.
    pub colours: Vec<EqColour>,
    pub subpaths: u32,
}

/// An outline built piece by piece, with the colour of each piece (none: the equation's).
#[derive(Default)]
struct Painted {
    outline: BezPath,
    /// (subpaths, `0xRRGGBB` or 0 for the equation's colour) per piece, in order
    pieces: Vec<(u32, u32)>,
}

impl Painted {
    fn add(&mut self, path: &BezPath, color: Option<u32>) {
        self.pieces.push((super::subpath_count(path.elements()), color.unwrap_or(0)));
        self.outline.extend(path.elements().iter().copied());
    }

    /// A typeset line placed by `xf`, each glyph in its colour.
    fn line(&mut self, l: &Line) {
        let s = &l.s;
        let els = s.path.elements();
        if s.glyphs.iter().all(|g| g.fill == 0) {
            self.pieces.push((super::subpath_count(els), 0));
        } else {
            let mut at = 0usize;
            for g in &s.glyphs {
                let (a, b) = ((g.elems.start as usize).clamp(at, els.len()), (g.elems.end as usize).clamp(at, els.len()));
                // anything between glyphs is drawn in the equation's colour
                if a > at {
                    self.pieces.push((super::subpath_count(&els[at..a]), 0));
                }
                self.pieces.push((super::subpath_count(&els[a..b]), g.fill));
                at = b;
            }
            if at < els.len() {
                self.pieces.push((super::subpath_count(&els[at..]), 0));
            }
        }
        self.outline.extend(l.outline().elements().iter().copied());
    }

    fn pose(self, extras: Vec<Run>, latex: String, bx: EqBox) -> LatexPose {
        let subpaths = self.pieces.iter().map(|p| u64::from(p.0)).sum::<u64>();
        let colours = crate::equation::colour_runs(self.pieces);
        let subpaths = if colours.is_empty() { 0 } else { u32::try_from(subpaths).unwrap_or(u32::MAX) };
        LatexPose { outline: self.outline, extras, latex, bx, colours, subpaths }
    }
}

/// Where `s` (one step typeset) sits in the document for the equation `eq`: its anchor where the equation's is.
pub fn placement(eq: &Equation, s: &Spanned) -> Affine {
    eq.placement_for(eq.size, eq.anchor, eq.valign, s.bx)
}

/// One line of a derivation: a typeset step and where it is.
#[derive(Clone, Debug)]
struct Line {
    s: std::sync::Arc<Spanned>,
    xf: Affine,
}

impl Line {
    /// The centre of its first relation on the line, in the document.
    fn rel_x(&self) -> Option<f64> {
        let g = (0..self.s.glyphs.len()).find(|g| self.s.atom(*g).is_some_and(|at| at.role == super::parse::Role::Rel && at.depth == 0))?;
        Some(self.xf.transform_rect_bbox(self.s.glyphs[g].bbox).center().x)
    }

    fn rect(&self) -> splinx_geom::Rect {
        self.xf.transform_rect_bbox(splinx_geom::Rect::new(0.0, 0.0, self.s.bx.width, self.s.bx.height))
    }

    fn outline(&self) -> BezPath {
        self.xf * self.s.path.clone()
    }
}

/// The line `next` (typeset) goes to after `cur` with options `o`: rewritten in place with its first relation where
/// `cur` has it, or on the line below.
fn advance(eq: &Equation, cur: &Line, next: std::sync::Arc<Spanned>, o: &StepOptions) -> Line {
    let base = placement(eq, &next);
    let mut line = Line { s: next, xf: base };
    // how far the current line sits from where its own source would (an earlier alignment)
    let (cb, cx) = (placement(eq, &cur.s).as_coeffs(), cur.xf.as_coeffs());
    let (ox, oy) = (cx[4] - cb[4], cx[5] - cb[5]);
    let dx = match (o.align, cur.rel_x(), line.rel_x()) {
        (true, Some(x0), Some(x1)) => x0 - x1,
        _ if o.mode == StepMode::Below => cur.rect().x0 - line.rect().x0,
        _ => ox,
    };
    // one line further down, a quarter of the size apart
    let dy = if o.mode == StepMode::Below { cur.rect().y1 - line.rect().y0 + 0.25 * eq.shown_size() } else { oy };
    line.xf = Affine::translate((dx, dy)) * base;
    line
}

/// `next` (the step after `cur`) with the colours `cur`'s glyphs carry into it, when the step keeps colours
/// ([`StepOptions::keep_colours`]): a glyph `next`'s source leaves in the equation's colour takes the colour of the
/// glyph it comes from (moving, morphing or copied). Its own colour wins.
fn carry_colours(cur: &std::sync::Arc<Spanned>, next: std::sync::Arc<Spanned>, o: &StepOptions) -> std::sync::Arc<Spanned> {
    if !o.keep_colours || cur.glyphs.iter().all(|g| g.fill == 0) {
        return next;
    }
    let c = store::correspondence(cur, &next, &o.pair_key());
    let mut fills: Vec<u32> = next.glyphs.iter().map(|g| g.fill).collect();
    let mut changed = false;
    for p in &c.pairs {
        use super::correspond::Motion;
        if !matches!(p.motion, Motion::Move | Motion::Morph | Motion::Split) {
            continue;
        }
        let (Some(i), Some(j)) = (p.a, p.b) else { continue };
        let (Some(from), Some(to)) = (cur.glyphs.get(i as usize), fills.get_mut(j as usize)) else { continue };
        if *to == 0 && from.fill != 0 {
            *to = from.fill;
            changed = true;
        }
    }
    if changed { store::recoloured(&next, &fills) } else { next }
}

/// The derivation up to key `upto` (none: before the first key): the lines kept above (steps that continued below
/// them) and the current one. None when the first source isn't typeset; a later source that isn't stops there.
fn chain(track: &Track, eq: &Equation, upto: Option<usize>) -> Option<(Vec<Line>, Line)> {
    let head = eq.preamble.as_str();
    let rest = store::get(head, &eq.latex)?;
    let mut cur = Line { xf: placement(eq, &rest), s: rest };
    let mut kept = vec![];
    let Some(upto) = upto else { return Some((kept, cur)) };
    for k in track.keys.iter().take(upto + 1) {
        let Some(src) = key_latex(k) else { continue };
        if src == cur.s.latex.as_str() && k.step.as_deref().is_none_or(|o| o.mode != StepMode::Below) {
            continue;
        }
        let Some(next) = store::get(head, src) else { break };
        let o = k.step.as_deref().cloned().unwrap_or_default();
        let next = carry_colours(&cur.s, next, &o);
        let line = advance(eq, &cur, next, &o);
        if o.mode == StepMode::Below {
            kept.push(cur);
        }
        cur = line;
    }
    Some((kept, cur))
}

/// The equation `eq` with step track `track` at `t`, if the sources it needs are typeset. `base` is the equation's
/// colour (`0xRRGGBB`) at `t`, which glyphs changing colour between it and one of their own pass through.
pub fn latex_pose(track: &Track, eq: &Equation, t: f64, base: Option<u32>) -> Option<LatexPose> {
    let keys = &track.keys;
    let i = keys.iter().rposition(|k| k.t <= t);
    let (kept, cur) = chain(track, eq, i)?;
    let mut out = Painted::default();
    for l in &kept {
        out.line(l);
    }
    let hold = |mut out: Painted, cur: &Line| {
        out.line(cur);
        Some(out.pose(vec![], cur.s.latex.clone(), cur.s.bx))
    };
    let rest_src = eq.latex.as_str();
    match at(track, rest_src, t) {
        At::Hold(_) => hold(out, &cur),
        At::Between { to, s, options, .. } => {
            let Some(next) = store::get(&eq.preamble, to) else { return hold(out, &cur) };
            let next = carry_colours(&cur.s, next, &options);
            let line = advance(eq, &cur, next, &options);
            let (a, b) = (&cur.s, &line.s);
            let c = store::correspondence(a, b, &options.pair_key());
            let below = options.mode == StepMode::Below;
            let po = PoseOptions { base, ..options.pose_options() };
            let runs = if below {
                // the line above stays; copies of its glyphs come down to build the new one
                out.line(&cur);
                let mut c2 = (*c).clone();
                c2.pairs.retain(|p| {
                    !matches!(p.motion, super::correspond::Motion::FadeOut | super::correspond::Motion::Cancel | super::correspond::Motion::Merge)
                });
                pose(a, b, &c2, s, cur.xf, line.xf, &po)
            } else {
                pose(a, b, &c, s, cur.xf, line.xf, &po)
            };
            let mut extras = vec![];
            for r in banded(runs, 32) {
                if r.opacity >= 1.0 {
                    out.add(&r.path, r.color);
                } else {
                    extras.push(r);
                }
            }
            let (latex, bx) = if s < 0.5 { (a.latex.clone(), a.bx) } else { (b.latex.clone(), b.bx) };
            Some(out.pose(extras, latex, bx))
        }
    }
}

/// One frame of a step track as [`super::pose::Piece`]s, for exporters that key motion rather than draw frames
/// ([`step_frame`]): which stretch of the derivation it is in, the pieces, and what they are drawn from.
pub struct StepFrame {
    /// The key held (or, while `moving`, the key the step goes to).
    pub key: usize,
    pub moving: bool,
    /// The equation's colour (`0xRRGGBB`): pieces without a colour of their own are drawn in it.
    pub ink: u32,
    pub pieces: Vec<super::pose::Piece>,
    /// Lines kept above (steps that continued below them), as outlines in their colours.
    pub kept: Vec<(BezPath, u32)>,
    a: std::sync::Arc<Spanned>,
    xa: Affine,
    b: Option<(std::sync::Arc<Spanned>, Affine, std::sync::Arc<super::correspond::Correspondence>)>,
}

impl StepFrame {
    /// The lines kept above alone (no pieces).
    pub fn kept_only(f: &StepFrame) -> StepFrame {
        StepFrame { key: f.key, moving: false, ink: f.ink, pieces: vec![], kept: f.kept.clone(), a: f.a.clone(), xa: f.xa, b: None }
    }

    /// A piece's outline in the document's rest space (none: a glyph or pair that isn't there).
    pub fn run(&self, p: &super::pose::Piece) -> Option<Run> {
        let empty = super::correspond::Correspondence::default();
        let (b, xb, c) = match &self.b {
            Some((b, xb, c)) => (b.as_ref(), *xb, c.as_ref()),
            None => (self.a.as_ref(), self.xa, &empty),
        };
        super::pose::run_of(&self.a, b, c, self.xa, xb, p)
    }
}

/// The equation `eq` with step track `track` at `t` as pieces (see [`StepFrame`]); none when a source it needs isn't
/// typeset. `base` is the equation's colour at `t`.
pub fn step_frame(track: &Track, eq: &Equation, t: f64, base: Option<u32>) -> Option<StepFrame> {
    use super::pose::{Drawn, Piece};
    let keys = &track.keys;
    let i = keys.iter().rposition(|k| k.t <= t);
    let (kept_lines, cur) = chain(track, eq, i)?;
    let ink = base.unwrap_or(0);
    let mut kept = vec![];
    for l in &kept_lines {
        for gl in &l.s.glyphs {
            kept.push((l.xf * gl.outline(&l.s.path), if gl.fill == 0 { ink } else { gl.fill }));
        }
    }
    let hold = |cur: &Line, kept: Vec<(BezPath, u32)>| {
        let pieces = (0..cur.s.glyphs.len())
            .map(|g| Piece {
                shape: Drawn::Glyph { b: false, g: g as u32 },
                xf: Affine::IDENTITY,
                opacity: 1.0,
                pair: Some(g as u32),
                color: cur.s.glyphs.get(g).map(|x| x.fill).filter(|f| *f != 0),
            })
            .collect();
        Some(StepFrame { key: i.unwrap_or(0), moving: false, ink, pieces, kept, a: cur.s.clone(), xa: cur.xf, b: None })
    };
    match at(track, eq.latex.as_str(), t) {
        At::Hold(_) => hold(&cur, kept),
        At::Between { to, s, options, .. } => {
            let Some(next) = store::get(&eq.preamble, to) else { return hold(&cur, kept) };
            let next = carry_colours(&cur.s, next, &options);
            let line = advance(eq, &cur, next, &options);
            let mut c = store::correspondence(&cur.s, &line.s, &options.pair_key());
            let po = PoseOptions { base, ..options.pose_options() };
            if options.mode == StepMode::Below {
                // the line above stays; copies of its glyphs come down to build the new one
                for gl in &cur.s.glyphs {
                    kept.push((cur.xf * gl.outline(&cur.s.path), if gl.fill == 0 { ink } else { gl.fill }));
                }
                let mut c2 = (*c).clone();
                c2.pairs.retain(|p| {
                    !matches!(p.motion, super::correspond::Motion::FadeOut | super::correspond::Motion::Cancel | super::correspond::Motion::Merge)
                });
                c = std::sync::Arc::new(c2);
            }
            let pieces = super::pose::pieces(&cur.s, &line.s, &c, s, cur.xf, line.xf, &po);
            Some(StepFrame {
                key: i.map_or(0, |i| i + 1),
                moving: true,
                ink,
                pieces,
                kept,
                a: cur.s.clone(),
                xa: cur.xf,
                b: Some((line.s.clone(), line.xf, c)),
            })
        }
    }
}

/// Every source a step track shows (its keys' and the equation's own), for typesetting ahead.
pub fn sources<'a>(track: &'a Track, rest: &'a str) -> Vec<&'a str> {
    let mut out: Vec<&str> = std::iter::once(rest).chain(track.keys.iter().filter_map(key_latex)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{Animation, Ease, Prop};
    use crate::eqmorph::correspond::tests::fake;
    use crate::equation::{EqAnchor, EqVAlign};
    use crate::{Appearance, Document, Node, NodeKind};
    use splinx_color::Paint;
    use splinx_geom::{PathData, Shape};
    use std::sync::Arc;

    /// A document with one equation (preamble `head`, so tests don't share store entries) whose steps go
    /// `2x + 3 = 7` → (1 s, at 2 s) `2x = 7 - 3` → (at 4 s) `2x = 4`, every source in the store.
    fn doc(head: &str) -> (Document, crate::NodeId) {
        let sources = ["2x + 3 = 7", "2x = 7 - 3", "2x = 4"];
        for s in sources {
            store::put(head, Arc::new(fake(s)));
        }
        let mut d = Document::new(400.0, 200.0);
        let id = d.alloc_id();
        let eq = Equation {
            latex: sources[0].into(),
            size: 20.0,
            anchor: EqAnchor::Left,
            valign: EqVAlign::Baseline,
            preamble: head.into(),
            bx: fake(sources[0]).bx,
            xf: Affine::translate((50.0, 100.0)),
            colours: vec![],
            subpaths: 0,
        };
        let path = PathData::from_bezpath(&(placement(&eq, &fake(sources[0])) * fake(sources[0]).path));
        let mut n = Node::path(id, path, Appearance::basic(Paint::solid(splinx_color::Color::BLACK), Paint::None, 0.0));
        n.equation = Some(Box::new(eq));
        let layer = d.default_layer();
        d.insert(layer, usize::MAX, n).unwrap();
        let mut a = Animation::default();
        let tr = a.track_mut(id, &Prop::Latex);
        tr.set(0.0, AnimValue::Text(sources[0].into()), None);
        tr.set(2.0, AnimValue::Text(sources[1].into()), Some(Ease::Linear));
        tr.set(4.0, AnimValue::Text(sources[2].into()), None);
        a.duration = 5.0;
        d.animation = Some(Box::new(a));
        (d, id)
    }

    #[test]
    fn a_step_holds_then_rewrites_before_its_key() {
        let (d, id) = doc("steps-hold");
        let tr = d.animation.as_ref().unwrap().track(id, &Prop::Latex).unwrap();
        assert_eq!(at(tr, "rest", 0.5), At::Hold("2x + 3 = 7"));
        assert_eq!(at(tr, "rest", 0.99), At::Hold("2x + 3 = 7"), "the transition is the second before the key");
        match at(tr, "rest", 1.5) {
            At::Between { from, to, s, .. } => {
                assert_eq!((from, to), ("2x + 3 = 7", "2x = 7 - 3"));
                assert!((s - 0.5).abs() < 1e-9, "linear: {s}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(at(tr, "rest", 2.0), At::Hold("2x = 7 - 3"));
        assert_eq!(at(tr, "rest", 9.0), At::Hold("2x = 4"));
    }

    #[test]
    fn frames_pose_the_steps_and_are_the_same_every_time() {
        let (d, id) = doc("steps-frames");
        let a = d.animation.as_deref().unwrap();
        let outline = |f: &Document| match &f.node(id).unwrap().kind {
            NodeKind::Path { path, .. } => path.to_bezpath(),
            _ => panic!(),
        };
        let f = a.frame(&d, 2.5);
        let eq = d.node(id).unwrap().equation.as_deref().unwrap().clone();
        let b = fake("2x = 7 - 3");
        // held: the step's own outlines, placed so its = stays where the = of the step before was (the fake sets a
        // glyph per atom 5 pt apart at 10 pt: = moves from the fifth place to the third, 2 × 10 pt at size 20)
        let aligned = Affine::translate((20.0, 0.0)) * placement(&eq, &b);
        assert_eq!(outline(&f), PathData::from_bezpath(&(aligned * b.path.clone())).to_bezpath());
        assert_eq!(f.node(id).unwrap().equation.as_ref().unwrap().latex, "2x = 7 - 3");
        // mid-way: glyphs between their places; no group while nothing fades
        let mid = a.frame(&d, 1.5);
        assert_ne!(outline(&mid), outline(&a.frame(&d, 0.5)));
        assert_eq!(outline(&mid), outline(&a.frame(&d, 1.5)), "a frame is a function of time");
        // 7 - 3 → 4: the 7, - and 3 fade out and the 4 in, drawn by a group just above the equation
        let fading = a.frame(&d, 3.6);
        let kids = fading.children(fading.default_layer()).unwrap();
        assert_eq!(kids.len(), 2, "the equation and its step group");
        assert_eq!(kids[1].name.as_deref(), Some("Equation step"));
        let runs = kids[1].children().unwrap();
        assert!(!runs.is_empty() && runs.iter().all(|k| k.opacity < 1.0 && k.equation.is_none()));
        // the rest pose is untouched
        assert_eq!(d.node(id).unwrap().equation.as_ref().unwrap().latex, "2x + 3 = 7");
    }

    #[test]
    fn missing_sources_hold_what_can_be_shown() {
        let (d, id) = doc("steps-missing");
        let a = d.animation.as_deref().unwrap();
        let tr = a.track(id, &Prop::Latex).unwrap();
        let eq = d.node(id).unwrap().equation.as_deref().unwrap();
        let mut eq2 = eq.clone();
        eq2.preamble = "steps-nothing-typeset".into();
        assert!(latex_pose(tr, &eq2, 1.5, None).is_none(), "nothing typeset: the object stays as it is");
        assert!(latex_pose(tr, eq, 1.5, None).is_some());
        let mut t2 = tr.clone();
        t2.keys[1].value = AnimValue::Text("not typeset".into());
        let p = latex_pose(&t2, eq, 1.5, None).unwrap();
        assert_eq!(p.latex, "2x + 3 = 7", "the step before holds until the next is typeset");
        assert!(p.extras.is_empty());
        assert!(p.outline.bounding_box().width() > 0.0);
    }

    /// Glyphs the sources colour keep their colour through the steps: held (also the step that is the equation's own
    /// source), on the way, and in the frame the renderer draws.
    #[test]
    fn coloured_glyphs_keep_their_colour() {
        let head = "steps-colour";
        let (mut d, id) = doc(head);
        let tint = |src: &str| {
            let mut s = fake(src);
            for g in 0..s.glyphs.len() {
                if s.atom(g).is_some_and(|at| s.text(at) == "3") {
                    s.glyphs[g].fill = 0xE8590C;
                }
            }
            Arc::new(s)
        };
        for src in ["2x + 3 = 7", "2x = 7 - 3"] {
            store::put(head, tint(src));
        }
        if let Some(n) = d.node_mut(id) {
            n.appearance = Appearance::basic(Paint::solid(splinx_color::Color::rgb8(0x16, 0x14, 0x3C)), Paint::None, 0.0);
        }
        let a = d.animation.as_deref().unwrap();
        let tr = a.track(id, &Prop::Latex).unwrap();
        let eq = d.node(id).unwrap().equation.as_deref().unwrap().clone();
        for t in [0.0, 0.5, 1.5, 2.5] {
            let lp = latex_pose(tr, &eq, t, Some(0x16143C)).unwrap();
            assert_eq!(lp.subpaths, super::super::subpath_count(lp.outline.elements()), "at {t}");
            assert!(lp.colours.iter().any(|c| c.rgb == 0xE8590C), "at {t}: {:?}", lp.colours);
            // the frame draws them: the equation in its fill with the coloured runs on top
            let f = a.frame(&d, t);
            let n = f.node(id).unwrap();
            assert_eq!(n.equation.as_ref().unwrap().colours, lp.colours, "at {t}");
            let parts = crate::equation::coloured_parts(n).expect("drawn in parts");
            assert!(parts.children().unwrap().len() >= 2, "at {t}");
        }
        // without colours: nothing stored, one path
        let plain = latex_pose(tr, &eq, 4.5, None).unwrap();
        assert!(plain.colours.is_empty() && plain.subpaths == 0);
    }

    /// A glyph coloured in one step keeps its colour through the steps that keep colours, though their sources leave
    /// it in the equation's colour; a step that doesn't keep them lets it go.
    #[test]
    fn steps_that_keep_colours_carry_a_colour_on() {
        let head = "steps-keep-colours";
        let (mut d, id) = doc(head);
        let mut first = fake("2x + 3 = 7");
        for g in 0..first.glyphs.len() {
            if first.atom(g).is_some_and(|at| first.text(at) == "x") {
                first.glyphs[g].fill = 0xE8590C;
            }
        }
        store::put(head, Arc::new(first));
        let eq = d.node(id).unwrap().equation.as_deref().unwrap().clone();
        let orange = |tr: &Track, t: f64| latex_pose(tr, &eq, t, None).unwrap().colours.iter().any(|c| c.rgb == 0xE8590C);
        let tr = d.animation.as_deref().unwrap().track(id, &Prop::Latex).unwrap().clone();
        assert!(orange(&tr, 0.5), "the first step colours x");
        assert!(!orange(&tr, 2.5), "the next source leaves x in the equation's colour");
        // keep colours on both later steps: x stays orange, held and on the way
        let a = d.animation.as_deref_mut().unwrap();
        let tr = a.track_mut(id, &Prop::Latex);
        for k in tr.keys.iter_mut().skip(1) {
            let mut o = k.step.as_deref().cloned().unwrap_or_default();
            o.keep_colours = true;
            k.step = Some(Box::new(o));
        }
        let tr = tr.clone();
        for t in [1.5, 2.5, 3.5, 4.5] {
            assert!(orange(&tr, t), "at {t}");
        }
        // the copy with the carried colours is made once
        let x = store::get(head, "2x = 4").unwrap();
        let fills: Vec<u32> = x.glyphs.iter().map(|g| g.fill).collect();
        assert!(Arc::ptr_eq(&store::recoloured(&x, &fills), &store::recoloured(&x, &fills)));
        // the last step lets go: from 4 s x is the equation's colour again
        let mut t2 = tr.clone();
        t2.keys[2].step.as_mut().unwrap().keep_colours = false;
        assert!(orange(&t2, 2.5) && !orange(&t2, 4.5));
    }

    #[test]
    fn step_options_round_trip_and_stay_out_of_files_by_default() {
        let o = StepOptions { duration: 0.5, cancel: vec!["3".into()], ..Default::default() };
        let v = serde_json::to_value(&o).unwrap();
        assert_eq!(serde_json::from_value::<StepOptions>(v.clone()).unwrap(), o);
        assert!(v.get("hints").is_none());
        let (d, _) = doc("steps-serde");
        let json = serde_json::to_string(d.animation.as_ref().unwrap()).unwrap();
        assert!(!json.contains("\"step\""), "{json}");
        assert!(json.contains("\"latex\""));
    }

    #[test]
    fn below_keeps_the_line_above_and_replace_lifts_it_away() {
        let (mut d, id) = doc("steps-below");
        {
            let tr = d.animation.as_mut().unwrap().track_mut(id, &Prop::Latex);
            tr.keys[1].step = Some(Box::new(StepOptions { mode: StepMode::Below, ..Default::default() }));
        }
        let a = d.animation.as_deref().unwrap();
        let tr = a.track(id, &Prop::Latex).unwrap();
        let eq = d.node(id).unwrap().equation.as_deref().unwrap().clone();
        let held = latex_pose(tr, &eq, 2.5, None).unwrap();
        let one = latex_pose(tr, &eq, 0.5, None).unwrap();
        let (h1, h2) = (one.outline.bounding_box().height(), held.outline.bounding_box().height());
        assert!(h2 > 1.8 * h1, "two lines: {h1} → {h2}");
        // the next step rewrites the lower line; the upper one stays
        let later = latex_pose(tr, &eq, 4.5, None).unwrap();
        assert!((later.outline.bounding_box().y0 - held.outline.bounding_box().y0).abs() < 1e-9);
        // replace: no glyph pairs, the old line lifts away
        let o = StepOptions { mode: StepMode::Replace, ..Default::default() };
        let c = store::correspondence(&Arc::new(fake("2x + 3 = 7")), &Arc::new(fake("2x = 7 - 3")), &o.pair_key());
        assert!(c.replace);
    }

    #[test]
    fn a_cancel_strikes_then_the_rest_closes_up() {
        use crate::eqmorph::correspond::{MatchOptions, correspond};
        use crate::eqmorph::pose::{PoseOptions, pose};
        let (a, b) = (fake("\\frac{\\cancel{3}x}{\\cancel{3}} = 5"), fake("x = 5"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let o = PoseOptions { strike: Some(0xE8590C), ..Default::default() };
        let x = Affine::IDENTITY;
        let strikes = |s: f64| pose(&a, &b, &c, s, x, x, &o).into_iter().filter(|r| r.color == Some(0xE8590C)).collect::<Vec<_>>();
        assert!(strikes(0.0).is_empty(), "nothing drawn yet");
        assert_eq!(strikes(0.2).len(), 2, "one strike per \\cancel");
        let (w1, w2) = (strikes(0.15)[0].path.bounding_box().width(), strikes(0.3)[0].path.bounding_box().width());
        assert!(w2 > w1, "drawing on: {w1} → {w2}");
        assert!(strikes(0.7).is_empty(), "gone with the struck parts");
        // the rest holds still while the strike draws, then closes up
        let xpos = |s: f64| {
            let r = pose(&a, &b, &c, s, x, x, &o);
            let i = c.pairs.iter().position(|p| p.a.and_then(|g| a.atom(g as usize)).is_some_and(|at| a.text(at) == "x")).unwrap() as u32;
            r.iter().find(|r| r.pair == Some(i)).unwrap().path.bounding_box().x0
        };
        assert_eq!(xpos(0.0), xpos(0.5));
        assert_ne!(xpos(0.5), xpos(0.9));
    }

    #[test]
    fn terms_crossing_the_equals_sign_lift_clear_and_the_line_makes_room_first() {
        use crate::eqmorph::correspond::{MatchOptions, correspond};
        use crate::eqmorph::pose::{PoseOptions, aligned, collisions, pose};
        let (a, b) = (fake("2x + 3 = 7"), fake("2x = 7 - 3"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let three = c.pairs.iter().position(|p| p.transposed && p.a.and_then(|g| a.atom(g as usize)).is_some_and(|at| a.text(at) == "3")).unwrap();
        assert!(c.pairs[three].travel);
        let (xa, xb) = aligned(&a, &b);
        let o = PoseOptions::default();
        let y_of =
            |s: f64, i: usize| pose(&a, &b, &c, s, xa, xb, &o).into_iter().find(|r| r.pair == Some(i as u32)).unwrap().path.bounding_box().center().y;
        let base = y_of(0.0, three);
        assert!(base - y_of(0.5, three) > 1.2 * 10.0, "over the line by more than an em at the top");
        let seven = c.pairs.iter().position(|p| p.a.and_then(|g| a.atom(g as usize)).is_some_and(|at| a.text(at) == "7")).unwrap();
        let x7 = |s: f64| pose(&a, &b, &c, s, xa, xb, &o).into_iter().find(|r| r.pair == Some(seven as u32)).unwrap().path.bounding_box().x0;
        assert!((x7(0.85) - x7(1.0)).abs() < 1e-9, "the 7 has made room before the 3 lands");
        assert!(collisions(&a, &b, &c, xa, xb, &o, 30).is_empty());
    }
}
