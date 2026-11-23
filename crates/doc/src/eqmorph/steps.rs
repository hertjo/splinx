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
//! need opacities of their own, are drawn by a group the frame adds just above it.

use serde::{Deserialize, Serialize};
use splinx_geom::{Affine, BezPath};

use super::Spanned;
use super::correspond::Hint;
use super::pose::{PoseOptions, Run, banded, pose};
use super::store::{self, PairKey};
use crate::animation::{AnimValue, Key, Track};
use crate::equation::{EqBox, Equation};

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
    /// Glyphs left over pair with copies of the same symbol.
    pub copies: bool,
    /// Morph glyph by glyph even between different statements.
    pub force: bool,
}

impl Default for StepOptions {
    fn default() -> Self {
        Self { duration: DURATION, hints: vec![], cancel: vec![], stagger: 0.2, arc: 1.0, copies: true, force: false }
    }
}

/// A step's transition length unless set, seconds.
pub const DURATION: f64 = 1.0;
/// Most steps (keys) on one equation.
pub const MAX_STEPS: usize = 256;

impl StepOptions {
    pub fn pair_key(&self) -> PairKey {
        PairKey { hints: self.hints.clone(), cancel: self.cancel.clone(), copies: self.copies, force: self.force }
    }

    pub fn pose_options(&self) -> PoseOptions {
        PoseOptions { stagger: self.stagger.clamp(0.0, 0.9), arc: if self.arc.is_finite() { self.arc.clamp(-4.0, 4.0) } else { 1.0 } }
    }
}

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
}

/// Where `s` (one step typeset) sits in the document for the equation `eq`: its anchor where the equation's is.
pub fn placement(eq: &Equation, s: &Spanned) -> Affine {
    eq.placement_for(eq.size, eq.anchor, eq.valign, s.bx)
}

/// The equation `eq` with step track `track` at `t`, if the sources it needs are typeset.
pub fn latex_pose(track: &Track, eq: &Equation, t: f64) -> Option<LatexPose> {
    let head = eq.preamble.as_str();
    match at(track, &eq.latex, t) {
        At::Hold(src) => {
            let s = store::get(head, src)?;
            Some(LatexPose { outline: placement(eq, &s) * s.path.clone(), extras: vec![], latex: src.to_string(), bx: s.bx })
        }
        At::Between { from, to, s, options } => {
            let a = store::get(head, from)?;
            let Some(b) = store::get(head, to) else {
                return Some(LatexPose { outline: placement(eq, &a) * a.path.clone(), extras: vec![], latex: from.to_string(), bx: a.bx });
            };
            let c = store::correspondence(&a, &b, &options.pair_key());
            let runs = banded(pose(&a, &b, &c, s, placement(eq, &a), placement(eq, &b), &options.pose_options()), 32);
            let mut outline = BezPath::new();
            let mut extras = vec![];
            for r in runs {
                if r.opacity >= 1.0 {
                    outline.extend(r.path.elements().iter().copied());
                } else {
                    extras.push(r);
                }
            }
            let (latex, bx) = if s < 0.5 { (from, a.bx) } else { (to, b.bx) };
            Some(LatexPose { outline, extras, latex: latex.to_string(), bx })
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
        // held: the step's own outlines, placed at the equation's anchor
        let f = a.frame(&d, 2.5);
        let eq = d.node(id).unwrap().equation.as_deref().unwrap().clone();
        let b = fake("2x = 7 - 3");
        assert_eq!(outline(&f), PathData::from_bezpath(&(placement(&eq, &b) * b.path.clone())).to_bezpath());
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
        assert!(latex_pose(tr, &eq2, 1.5).is_none(), "nothing typeset: the object stays as it is");
        assert!(latex_pose(tr, eq, 1.5).is_some());
        let mut t2 = tr.clone();
        t2.keys[1].value = AnimValue::Text("not typeset".into());
        let p = latex_pose(&t2, eq, 1.5).unwrap();
        assert_eq!(p.latex, "2x + 3 = 7", "the step before holds until the next is typeset");
        assert!(p.extras.is_empty());
        assert!(p.outline.bounding_box().width() > 0.0);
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
}
