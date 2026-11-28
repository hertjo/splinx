//! Equation steps as Lottie vectors ([`splinx_doc::eqmorph::steps`]), not frame by frame.
//!
//! A derivation is cut into stretches: a step held, or one step becoming the next. A held step is one shape layer
//! with the step's outlines (one group per colour), shown for its frames. In a transition every glyph of the pose is
//! a shape layer of its own: its outline as it sits at its end of the step, and its motion as keyed position, scale
//! and opacity (the affine the pose puts it under, sampled at every frame and fitted to keys like any other motion).
//! A slash becoming a fraction bar is one layer whose path is keyed (the morph has the same vertices at every
//! share); a cancel strike is a stroke with a trim path (`tm`) whose end is keyed as it draws on. Colours that change
//! on the way are keyed fills.

use serde_json::{Value, json};
use splinx_doc::Node;
use splinx_doc::animation::Prop;
use splinx_doc::eqmorph::pose::{Drawn, Piece};
use splinx_doc::eqmorph::steps::{StepFrame, step_frame};
use splinx_geom::{Affine, BezPath, PathData, Point};

use super::keys::{property, r3};
use super::{Comp, TOL_PCT, TOL_PT, TOL_RGB, decompose, only_frames, shape_layer};

/// What a layer of a transition follows from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Follow {
    /// A glyph of the first (`b`: the second) equation.
    Glyph { b: bool, g: u32 },
    /// A pair's outline morphing.
    Morph { pair: u32 },
    /// The strike of the cancel group whose first glyph is this.
    Strike { n: u32 },
}

/// One frame of a followed layer: the piece there, if it is drawn.
type Track = Vec<Option<Piece>>;

/// A colour `0xRRGGBB` as Lottie's 0–1 RGBA.
fn rgba(c: u32) -> Vec<f64> {
    let [_, r, g, b] = c.to_be_bytes();
    vec![f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0, 1.0]
}

/// Lottie path values (one per subpath) of `p`, in stage coordinates.
fn paths(p: &BezPath, origin: splinx_geom::Vec2) -> Vec<Value> {
    let d = PathData::from_bezpath(p);
    (0..d.subpaths.len()).map(|i| super::shapes::path_value(&d, origin, i)).collect()
}

/// A filled outline as shape items: one `sh` per subpath and a fill (`c`: a colour property).
fn filled(p: &BezPath, origin: splinx_geom::Vec2, c: Value) -> Vec<Value> {
    let mut items: Vec<Value> = paths(p, origin).into_iter().map(|v| json!({"ty": "sh", "nm": "Outline", "ks": {"a": 0, "k": v}})).collect();
    items.push(json!({"ty": "fl", "nm": "Fill", "c": c, "o": {"a": 0, "k": 100}, "r": 1}));
    items
}

impl Comp<'_> {
    /// Does `n` show equation steps (a step track with keys)?
    pub(super) fn has_steps(&self, n: &Node) -> bool {
        n.equation.is_some() && self.anim.track(n.id, &Prop::Latex).is_some_and(|tr| tr.keys.len() > 1)
    }

    /// The equation `n`'s steps as vector layers (see the module docs), parented to `owner`'s null. False when its
    /// sources aren't typeset (the caller writes it frame by frame then).
    pub(super) fn equation_steps(&mut self, n: &Node, owner: Option<splinx_doc::NodeId>) -> bool {
        let (Some(eq), Some(tr)) = (n.equation.as_deref(), self.anim.track(n.id, &Prop::Latex).cloned()) else { return false };
        let ink = |c: &Comp, t: f64| -> u32 {
            let col = c.anim.value(c.doc, n.id, &Prop::Fill, t).and_then(|v| v.color()).or_else(|| n.appearance.fill_paint().color());
            col.map_or(0, |c| {
                let [r, g, b] = c.to_rgb().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
                (r << 16) | (g << 8) | b
            })
        };
        let frames: Vec<Option<StepFrame>> = self.times.iter().map(|t| step_frame(&tr, eq, *t, Some(ink(self, *t)))).collect();
        if frames.iter().any(Option::is_none) {
            return false;
        }
        let frames: Vec<StepFrame> = frames.into_iter().flatten().collect();
        // stretches of frames in the same state
        let mut stretches: Vec<(usize, usize)> = vec![];
        for (f, fr) in frames.iter().enumerate() {
            match stretches.last_mut() {
                Some((_, end)) if frames[*end].key == fr.key && frames[*end].moving == fr.moving => *end = f,
                _ => stretches.push((f, f)),
            }
        }
        let parent = owner.and_then(|o| self.nulls.get(&o).copied());
        for (a, b) in stretches {
            let first = &frames[a];
            if first.moving {
                self.transition(n, &frames, a, b, parent);
            } else {
                self.hold(n, first, a, b, parent);
            }
        }
        self.summary.keyed += 1;
        true
    }

    /// A held step (and lines kept above it): one layer, a group per colour, shown from frame `a` to `b`.
    fn hold(&mut self, n: &Node, fr: &StepFrame, a: usize, b: usize, parent: Option<i64>) {
        let mut by_colour: Vec<(u32, BezPath)> = vec![];
        for (path, c) in &fr.kept {
            match by_colour.iter_mut().find(|(k, _)| k == c) {
                Some((_, all)) => all.extend(path.elements().iter().copied()),
                None => by_colour.push((*c, path.clone())),
            }
        }
        for p in &fr.pieces {
            let Some(r) = fr.run(p) else { continue };
            let c = p.color.unwrap_or(fr.ink);
            match by_colour.iter_mut().find(|(k, _)| *k == c) {
                Some((_, path)) => path.extend(r.path.elements().iter().copied()),
                None => by_colour.push((c, r.path)),
            }
        }
        let items: Vec<Value> = by_colour
            .into_iter()
            .map(|(c, p)| {
                let mut it = filled(&p, self.origin, json!({"a": 0, "k": rgba(c).iter().map(|v| r3(*v)).collect::<Vec<_>>()}));
                it.push(json!({"ty": "tr", "p": {"a": 0, "k": [0, 0]}, "a": {"a": 0, "k": [0, 0]}, "s": {"a": 0, "k": [100, 100]}, "r": {"a": 0, "k": 0}, "o": {"a": 0, "k": 100}}));
                json!({"ty": "gr", "nm": "Glyphs", "it": it})
            })
            .collect();
        if items.is_empty() {
            return;
        }
        let ind = self.ind();
        let mut layer = shape_layer(ind, &format!("{} step {}", super::name_of(n), fr.key), items, json!({"a": 0, "k": 100}), self.last_frame());
        only_frames(&mut layer, a, b);
        if let Some(p) = parent {
            layer["parent"] = json!(p);
        }
        self.push(layer, Some(n.id));
    }

    /// A transition from frame `a` to `b`: a layer per glyph (or morph, or strike) it draws, its motion keyed.
    fn transition(&mut self, n: &Node, frames: &[StepFrame], a: usize, b: usize, parent: Option<i64>) {
        let span = b - a + 1;
        let mut follows: Vec<(Follow, Track)> = vec![];
        for (k, fr) in frames[a..=b].iter().enumerate() {
            for p in &fr.pieces {
                let f = match p.shape {
                    Drawn::Glyph { b, g } => Follow::Glyph { b, g },
                    Drawn::Morph { pair, .. } => Follow::Morph { pair },
                    Drawn::Strike { .. } => {
                        // strikes are told apart by their place (one per cancel group)
                        let n = follows.iter().filter(|(f, t)| matches!(f, Follow::Strike { .. }) && t[k].is_some()).count() as u32;
                        Follow::Strike { n }
                    }
                };
                let i = match follows.iter().position(|(x, _)| *x == f) {
                    Some(i) => i,
                    None => {
                        follows.push((f, vec![None; span]));
                        follows.len() - 1
                    }
                };
                follows[i].1[k] = Some(*p);
            }
        }
        let fr0 = &frames[a];
        // lines kept above (steps built below them) stay put through the transition
        if !fr0.kept.is_empty() {
            let still = StepFrame::kept_only(fr0);
            self.hold(n, &still, a, b, parent);
        }
        let to_stage = Affine::translate(-self.origin);
        let from_stage = Affine::translate(self.origin);
        for (f, track) in follows {
            let Some(any) = track.iter().flatten().next().copied() else { continue };
            // the affine of each frame (the last one where it isn't drawn), as position and scale about the origin
            let mut last = any.xf;
            let (mut pos, mut scl, mut opa, mut col) = (vec![], vec![], vec![], vec![]);
            // glyphs and strikes are drawn in stage coordinates, a morph's outline about the origin
            let centred = matches!(f, Follow::Morph { .. });
            for p in &track {
                let xf = p.map_or(last, |p| p.xf);
                last = xf;
                let stage = if centred { to_stage * xf } else { to_stage * xf * from_stage };
                let (pp, _, s) = decompose(stage, Point::ZERO);
                pos.push(pp.to_vec());
                scl.push(s.to_vec());
                opa.push(vec![p.map_or(0.0, |p| p.opacity * 100.0)]);
                col.push(rgba(p.and_then(|p| p.color).or(any.color).unwrap_or(fr0.ink)));
            }
            // keys count frames from the composition's start: before and after the stretch the ends hold
            let total = self.times.len();
            let pad = |v: Vec<Vec<f64>>| -> Vec<Vec<f64>> {
                let (Some(f), Some(l)) = (v.first().cloned(), v.last().cloned()) else { return v };
                let mut out = vec![f; a];
                out.extend(v);
                out.resize(total.max(out.len()), l);
                out
            };
            // outside its stretch a layer is not drawn (players differ on whether the out point's frame shows)
            let opa: Vec<Vec<f64>> =
                (0..total).map(|f| if f < a || f > b { vec![0.0] } else { opa.get(f - a).cloned().unwrap_or_default() }).collect();
            let (pos, scl, col) = (pad(pos), pad(scl), pad(col));
            let colour = property(&col, TOL_RGB, &self.eases, false);
            let items = match f {
                Follow::Glyph { .. } => {
                    let Some(r) = fr0.run(&Piece { xf: Affine::IDENTITY, ..any }).or_else(|| frames[b].run(&Piece { xf: Affine::IDENTITY, ..any }))
                    else {
                        continue;
                    };
                    filled(&r.path, self.origin, colour)
                }
                Follow::Morph { .. } => {
                    // the outline at every frame (the same vertices throughout), centred: its place is the transform
                    let shapes: Vec<Vec<Value>> = track
                        .iter()
                        .enumerate()
                        .map(|(k, p)| {
                            let p = p.unwrap_or(any);
                            let r = frames[a + k].run(&Piece { xf: Affine::IDENTITY, ..p });
                            r.map(|r| paths(&r.path, splinx_geom::Vec2::ZERO)).unwrap_or_default()
                        })
                        .collect();
                    let subpaths = shapes.first().map_or(0, Vec::len);
                    if subpaths == 0 || shapes.iter().any(|s| s.len() != subpaths) {
                        continue;
                    }
                    let mut items: Vec<Value> = (0..subpaths)
                        .map(|i| {
                            let keys: Vec<Value> = shapes
                                .iter()
                                .enumerate()
                                // linear to the next key, with its end value too for players that read `e`
                                .map(|(k, s)| match shapes.get(k + 1) {
                                    Some(next) => json!({
                                        "t": a + k, "s": [s[i].clone()], "e": [next[i].clone()],
                                        "o": {"x": [0.0], "y": [0.0]}, "i": {"x": [1.0], "y": [1.0]},
                                    }),
                                    None => json!({"t": a + k, "s": [s[i].clone()]}),
                                })
                                .collect();
                            json!({"ty": "sh", "nm": "Morph", "ks": {"a": 1, "k": keys}})
                        })
                        .collect();
                    items.push(json!({"ty": "fl", "nm": "Fill", "c": colour, "o": {"a": 0, "k": 100}, "r": 1}));
                    items
                }
                Follow::Strike { .. } => {
                    let Drawn::Strike { p0, p1, w, .. } = any.shape else { continue };
                    let draw: Vec<Vec<f64>> = pad(track
                        .iter()
                        .map(|p| match p.map(|p| p.shape) {
                            Some(Drawn::Strike { draw, .. }) => vec![draw * 100.0],
                            _ => vec![100.0],
                        })
                        .collect());
                    let (q0, q1) = (p0 - self.origin, p1 - self.origin);
                    vec![
                        json!({"ty": "sh", "nm": "Strike", "ks": {"a": 0, "k": {"c": false, "v": [[r3(q0.x), r3(q0.y)], [r3(q1.x), r3(q1.y)]], "i": [[0, 0], [0, 0]], "o": [[0, 0], [0, 0]]}}}),
                        json!({"ty": "tm", "nm": "Draw on", "s": {"a": 0, "k": 0}, "e": property(&draw, TOL_PCT, &self.eases, true), "o": {"a": 0, "k": 0}, "m": 1}),
                        json!({"ty": "st", "nm": "Stroke", "c": colour, "o": {"a": 0, "k": 100}, "w": {"a": 0, "k": r3(w)}, "lc": 2, "lj": 2}),
                    ]
                }
            };
            let ind = self.ind();
            let name = match f {
                Follow::Glyph { b: false, g } => format!("{} glyph {g}", super::name_of(n)),
                Follow::Glyph { b: true, g } => format!("{} new glyph {g}", super::name_of(n)),
                Follow::Morph { pair } => format!("{} morph {pair}", super::name_of(n)),
                Follow::Strike { n: k } => format!("{} strike {k}", super::name_of(n)),
            };
            let mut layer = shape_layer(ind, &name, items, json!({"a": 0, "k": 100}), self.last_frame());
            layer["ip"] = json!(a);
            layer["op"] = json!(b + 1);
            layer["ks"]["p"] = property(&pos, TOL_PT, &self.eases, false);
            layer["ks"]["s"] = property(&scl, TOL_PCT, &self.eases, false);
            layer["ks"]["o"] = property(&opa, TOL_PCT, &self.eases, true);
            if let Some(p) = parent {
                layer["parent"] = json!(p);
            }
            self.push(layer, Some(n.id));
        }
    }
}
