//! Keyframe animation: a document's objects moving, turning, scaling, fading and changing colour over time, without a
//! script.
//!
//! An [`Animation`] is a timeline (its length, frame rate, whether it loops) and [`Track`]s: one object's one
//! property ([`Prop`]) with its [`Key`]s, each a time, a value and the [`Ease`] of the stretch that follows it. The
//! document as drawn is the animation's rest pose; [`Animation::frame`] gives the document at a time `t`:
//!
//! - **transform** tracks ([`Prop::X`], [`Prop::Y`], [`Prop::Rotation`], [`Prop::Scale`], [`Prop::ScaleX`],
//!   [`Prop::ScaleY`]) are offsets from the rest pose: the object is moved by (x, y) and turned and scaled about the
//!   centre of its rest bounds, its geometry transformed as Object → Transform would (strokes scale with it);
//! - **value** tracks set what they name: [`Prop::Opacity`] (0–1), [`Prop::Fill`] and [`Prop::Stroke`] (a solid
//!   colour), [`Prop::StrokeWidth`] (pt), or [`Prop::Effect`] (a number in a live effect's parameters, by JSON
//!   pointer: a 3D object's `/rotateY`, its fog's `/fog/smokeTime`), or [`Prop::Repeat`] (a number of a Repeat
//!   object: its copies, offset, spacing, step or fade, [`crate::RepeatSpec::param`]);
//! - **shape** tracks ([`Prop::Path`], [`Prop::MaskPath`]) key whole outlines, in document coordinates: a path's or
//!   compound path's own (a clip group's clipping path is a path like any other), or the path of an object's
//!   opacity mask. Between two keys the outline morphs ([`crate::shapekeys`], [`Track::morph`]); the transform
//!   tracks then move, turn and scale the morphed outline.
//!
//! Before its first key a track holds the first value, after its last the last. Between two keys the value moves from
//! one to the next along the first key's ease; colours move in OKLab, so they pass through no muddy greys. Only the
//! animated objects are copied (the rest of the document is shared), so a frame costs about what its objects do.
//!
//! A number track may also carry an **expression** ([`Track::expr`], the language of [`crate::expr`]): a formula
//! that computes the value from the time, the keyed value (`value`) and other properties. A track can have an
//! expression and no keys; its `value` is then the property as drawn. [`Animation::value`] gives a property's value
//! after keys and expression, as frames draw it.

use kurbo::{Affine, Point, Vec2};
use serde::{Deserialize, Serialize};
use splinx_color::{Color, Paint};

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::expr::{self, Program};
use crate::shapekeys;
use crate::{Document, NodeId};
use splinx_geom::{MorphOptions, PathData};

mod particles;
pub use particles::{MAX_PARTICLES, PARTICLES, Particle, particle_defaults};

/// How many expressions may read each other in a chain before the innermost falls back to its keyed value.
const MAX_EXPR_DEPTH: u32 = 16;

/// A document's keyframe animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animation {
    /// Its length in seconds.
    pub duration: f64,
    /// Frames per second (playback and export).
    pub fps: f64,
    /// It plays again from the start when it ends.
    pub looping: bool,
    pub tracks: Vec<Track>,
    /// Named moments on the timeline, in time order ([`Marker`]); expressions read them with `marker` and `since`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// Which objects follow which ([`Parent`]): a child moves, turns and scales with its parent's animation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<Parent>,
    /// Objects travelling along paths, live ([`crate::follow::Follow`]); how far is their [`Prop::Along`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub follows: Vec<crate::follow::Follow>,
    /// The work area: the stretch (from, to, in seconds) that plays, loops and exports by default; `None` is the
    /// whole timeline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_area: Option<[f64; 2]>,
    /// When objects exist ([`Span`]): outside its span an object is not drawn.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<Span>,
    /// How loud the document's sound is over time, per track ([`SoundLevels`]): `amp()` in expressions reads it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<SoundLevels>,
    /// The document camera ([`CameraRig`]): frames and exports show the page through it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraRig>,
    /// Timeline switches per object ([`Switches`]): solo, shy and a label colour.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub switches: Vec<Switches>,
    /// Shy objects' rows are left out of the Timeline.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_shy: bool,
    /// Track mattes ([`Matte`]): objects shown through another live object.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mattes: Vec<Matte>,
    /// Times tied to markers ([`Tie`]): keys and in and out points that move with a marker (a spoken word).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<Tie>,
}

/// A key or an in or out point tied to a marker: it sits `cue.offset` seconds after the `cue.n`-th marker called
/// `cue.marker` (a narration word made a marker matches in any case), and [`Animation::follow_markers`] moves it there
/// when markers move, so re-voicing the narration and making its word markers again retimes it. `t` is where it was
/// put last: a key or point no longer there was moved by hand, and the tie lets go of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    pub node: NodeId,
    pub what: Tied,
    pub t: f64,
    pub cue: crate::mix::Cue,
}

/// What a [`Tie`] moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tied {
    /// The object's in point ([`Span`]).
    In,
    /// Its out point.
    Out,
    /// Its key of this property at the tie's time.
    Key(Prop),
}

/// A track matte: `node` is shown through `matte`, another object that stays live and is animated on its own (keys,
/// expressions, effects); the matte itself is not drawn. By alpha, the matte's coverage is the object's opacity;
/// by luma, its brightness; inverted, the reverse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Matte {
    pub node: NodeId,
    pub matte: NodeId,
    pub mode: MatteMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatteMode {
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

impl MatteMode {
    pub const ALL: [MatteMode; 4] = [MatteMode::Alpha, MatteMode::AlphaInverted, MatteMode::Luma, MatteMode::LumaInverted];

    pub fn name(self) -> &'static str {
        match self {
            MatteMode::Alpha => "alpha",
            MatteMode::AlphaInverted => "alphaInverted",
            MatteMode::Luma => "luma",
            MatteMode::LumaInverted => "lumaInverted",
        }
    }

    pub fn parse(s: &str) -> Option<MatteMode> {
        MatteMode::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(s))
    }
}

/// An object's Timeline switches. **Solo**: while any object is soloed, the Timeline's canvas shows only the
/// soloed objects (a preview: rendered frames and exports show everything). **Shy**: its row is left out of the
/// Timeline while [`Animation::hide_shy`] is on. **Label**: a colour that marks its row and bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Switches {
    pub node: NodeId,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
}

impl Switches {
    fn is_plain(&self) -> bool {
        !self.solo && !self.shy && self.label.is_none()
    }
}

/// A row's label colour in the Timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

impl Label {
    pub const ALL: [Label; 8] = [Label::Red, Label::Orange, Label::Yellow, Label::Green, Label::Teal, Label::Blue, Label::Purple, Label::Pink];

    pub fn name(self) -> &'static str {
        match self {
            Label::Red => "red",
            Label::Orange => "orange",
            Label::Yellow => "yellow",
            Label::Green => "green",
            Label::Teal => "teal",
            Label::Blue => "blue",
            Label::Purple => "purple",
            Label::Pink => "pink",
        }
    }

    pub fn parse(s: &str) -> Option<Label> {
        Label::ALL.into_iter().find(|l| l.name().eq_ignore_ascii_case(s))
    }

    /// Its colour, sRGB.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Label::Red => [0xE0, 0x31, 0x31],
            Label::Orange => [0xE8, 0x59, 0x0C],
            Label::Yellow => [0xF0, 0xB4, 0x00],
            Label::Green => [0x2B, 0x8A, 0x3E],
            Label::Teal => [0x0C, 0x85, 0x99],
            Label::Blue => [0x3B, 0x5B, 0xDB],
            Label::Purple => [0x70, 0x48, 0xE8],
            Label::Pink => [0xD6, 0x33, 0x84],
        }
    }
}

/// The distance from the camera to the page at zoom 1, in points: an object this far behind the page moves half as
/// far as the page when the camera pans.
pub const FOCAL: f64 = 1000.0;

/// The document camera: a guide frame on the page (an object, keyed like any: `x`, `y` move it, `scale` 0.5
/// frames half as much, which zooms in twice, `rotation` turns it). Rendered frames show what the frame
/// covers, filling the artboard; objects with a depth move less (behind the page) or more (in front) as it moves,
/// and attached objects stay where they are drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraRig {
    /// The camera frame object.
    pub node: NodeId,
    /// The frame at rest (the artboard it was made for): x0, y0, x1, y1.
    pub rest: [f64; 4],
    /// Objects behind (positive, points) or in front of (negative) the page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depths: Vec<(NodeId, f64)>,
    /// Objects that ignore the camera (titles, captions).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<NodeId>,
}

impl CameraRig {
    /// `node`'s depth (0: on the page).
    pub fn depth(&self, node: NodeId) -> f64 {
        self.depths.iter().find(|(n, _)| *n == node).map_or(0.0, |d| d.1)
    }

    /// The page → frame map for an object `depth` behind the page, the camera's frame centred at `c` with zoom `z`
    /// and turn `turn` (degrees): a pinhole `FOCAL / z` from the page, the camera at rest showing every depth as
    /// drawn. `None` when the camera has reached or passed it.
    pub fn view(&self, c: Point, z: f64, turn: f64, depth: f64) -> Option<Affine> {
        let mid = Point::new((self.rest[0] + self.rest[2]) / 2.0, (self.rest[1] + self.rest[3]) / 2.0);
        let dist = FOCAL / z.max(1e-6) + depth;
        if dist.is_nan() || dist < FOCAL / 100.0 {
            return None;
        }
        let size = (FOCAL + depth) / dist;
        let pan = (c - mid) * (FOCAL / dist);
        Some(
            Affine::translate(mid.to_vec2())
                * Affine::rotate(-turn.to_radians())
                * Affine::translate(-pan)
                * Affine::scale(size)
                * Affine::translate(-mid.to_vec2()),
        )
    }
}

/// A sound's level over time, as `amp()` reads it: the RMS of each stretch of `1 / rate` seconds from 0 s, relative
/// to the loudest stretch, in steps of 1/255.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundLevels {
    /// `all` (the whole mix), `voice`, `sound`, `music`, or a name given to a sound file.
    pub track: String,
    /// Levels per second.
    pub rate: f64,
    pub levels: Vec<u8>,
    /// The loudest stretch's RMS (the level 255), in dBFS.
    #[serde(default)]
    pub peak_db: f64,
}

impl SoundLevels {
    /// The level (0–1) at `t`, between the stretches' centres; 0 outside the sound.
    pub fn at(&self, t: f64) -> f64 {
        let x = t * self.rate - 0.5;
        if self.levels.is_empty() || x < -0.5 || x > self.levels.len() as f64 - 0.5 {
            return 0.0;
        }
        let i = x.floor().max(0.0) as usize;
        let j = (i + 1).min(self.levels.len() - 1);
        let f = (x - i as f64).clamp(0.0, 1.0);
        (f64::from(self.levels[i]) * (1.0 - f) + f64::from(self.levels[j]) * f) / 255.0
    }

    /// The mean level over the `smooth` seconds before `t` (a smoother, slightly later curve); `at` when 0.
    pub fn smoothed(&self, t: f64, smooth: f64) -> f64 {
        if smooth <= 0.0 {
            return self.at(t);
        }
        let n = ((smooth * self.rate).ceil() as usize).clamp(1, 200);
        let step = smooth / n as f64;
        (0..=n).map(|k| self.at(t - k as f64 * step)).sum::<f64>() / (n + 1) as f64
    }

    /// The levels of `mono` samples at `sample_rate`, `rate` per second (0 when silent throughout).
    pub fn measure(track: &str, mono: &[f32], sample_rate: u32, rate: f64) -> SoundLevels {
        let per = ((f64::from(sample_rate) / rate).round() as usize).max(1);
        let rms: Vec<f64> =
            mono.chunks(per).map(|c| (c.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / c.len() as f64).sqrt()).collect();
        let peak = rms.iter().copied().fold(0.0, f64::max);
        let levels = rms.iter().map(|r| if peak > 0.0 { (r / peak * 255.0).round() as u8 } else { 0 }).collect();
        SoundLevels { track: track.into(), rate, levels, peak_db: if peak > 0.0 { 20.0 * peak.log10() } else { -200.0 } }
    }
}

/// The stretch of the timeline an object exists in: drawn from `start` (its in point) until `end` (its out point),
/// in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub node: NodeId,
    #[serde(rename = "in")]
    pub start: f64,
    #[serde(rename = "out")]
    pub end: f64,
}

impl Span {
    /// Is the object there at `t`: from its in point up to, not including, its out point.
    pub fn shows(&self, t: f64) -> bool {
        t >= self.start - 1e-9 && t < self.end - 1e-9
    }
}

/// A child that follows its parent: each frame, the parent's animated transform (from its rest pose, and its own
/// parent's, up the chain) is applied to the child after the child's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parent {
    pub child: NodeId,
    pub parent: NodeId,
}

/// How many parents a chain may have before the rest is ignored (a guard for files made elsewhere: circles are
/// refused when a parent is set).
const MAX_PARENT_DEPTH: usize = 64;

/// How many followed paths may move with other followed paths before the innermost is taken as drawn.
const MAX_FOLLOW_DEPTH: u32 = 8;

/// A named moment on the timeline: a beat ("intro", "drop") or, from the narration, a spoken word.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub t: f64,
    pub name: String,
    /// How long it lasts (seconds; 0: a moment).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duration: f64,
    /// Made from a word of the narration ([`Animation::markers`] keeps them apart from hand-made ones).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub word: bool,
    /// A word marker's place in the narration: its line's id and the word's index in the line (from 0, counting the
    /// words that make markers), so the word is found again when the narration is placed anew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<[u64; 2]>,
    /// How far a word marker was moved from where the narration places it (seconds): kept when the words are placed
    /// again, so a word moved by hand stays that far off its estimate after re-voicing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub shift: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            duration: 5.0,
            fps: 30.0,
            looping: false,
            tracks: vec![],
            markers: vec![],
            parents: vec![],
            follows: vec![],
            work_area: None,
            spans: vec![],
            levels: vec![],
            camera: None,
            switches: vec![],
            hide_shy: false,
            mattes: vec![],
            ties: vec![],
        }
    }
}

/// What a track animates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Prop {
    /// Moved right by this many points from the rest pose.
    X,
    /// Moved down by this many points.
    Y,
    /// Turned by this many degrees (counter-clockwise on the page) about its anchor (the centre of its rest bounds,
    /// moved by [`Prop::AnchorX`] and [`Prop::AnchorY`]).
    Rotation,
    /// Scaled by this factor (1: as drawn) about its rest centre.
    Scale,
    ScaleX,
    ScaleY,
    /// Its opacity, 0–1.
    Opacity,
    /// Its fill, a solid colour.
    Fill,
    /// Its stroke's colour.
    Stroke,
    /// Its stroke's width in points.
    StrokeWidth,
    /// Its depth in a 3D scene, points off the page ([`crate::Place3d`]).
    Z,
    /// Where its anchor is, the point it turns and scales about: points right of (and below) the centre of its rest
    /// bounds; the node's own anchor ([`crate::Node::anchor`]) without keys.
    AnchorX,
    AnchorY,
    /// How far along the path it follows it is, in percent of the path's length ([`crate::follow`]).
    Along,
    /// Its outline (a path's or compound path's), keyed as whole shapes that morph into each other.
    Path,
    /// The outline of its opacity mask's path.
    MaskPath,
    /// A text object's text: hold keys, each showing its text until the next (counters, changing labels).
    Text,
    /// A live equation's LaTeX source: each key is a step of a derivation, shown from its time on; before it the
    /// equation rewrites itself from the step before, glyph by glyph ([`crate::eqmorph::steps`]).
    Latex,
    /// How far its stroke's dashes are shifted along the path, points (marching ants, a flowing cable).
    DashOffset,
    /// One length of its stroke's dash pattern (dash, gap, dash, gap…), points.
    Dash {
        index: usize,
    },
    /// The direction of its fill's gradient, degrees (counter-clockwise from the right, as the Gradient panel).
    GradientAngle,
    /// Where one stop of its fill's gradient sits along it, percent.
    GradientStop {
        index: usize,
    },
    /// The colour of one stop of its fill's gradient.
    GradientColor {
        index: usize,
    },
    /// A colour in a live effect's parameters (`#rrggbb`), mixed in OKLab between keys.
    EffectColor {
        effect: String,
        param: String,
    },
    /// Where text on a path starts, percent of the path's length; for Objects on Path, the arc length (points) to
    /// the first object.
    PathStart,
    /// A number in a live effect's parameters: the last visible effect with this id, at this JSON pointer.
    Effect {
        effect: String,
        param: String,
    },
    /// A number of a Repeat object by name ([`crate::RepeatSpec::param`]): `offset`, `copies`, `instances`,
    /// `radius`, `dx`, `rotate`, `startOpacity`…
    Repeat {
        param: String,
    },
    /// A clip instance's named control ([`crate::clips::Control`]): a number, colour, text or checkbox the clip
    /// exposes, keyed per instance.
    Control {
        name: String,
    },
}

impl Prop {
    /// Is it one of the transform offsets?
    pub fn is_transform(&self) -> bool {
        matches!(self, Prop::X | Prop::Y | Prop::Rotation | Prop::Scale | Prop::ScaleX | Prop::ScaleY)
    }

    /// Its value when nothing animates it (the rest pose), for the transform offsets.
    pub fn rest(&self) -> f64 {
        match self {
            Prop::Scale | Prop::ScaleX | Prop::ScaleY => 1.0,
            _ => 0.0,
        }
    }

    /// Does it take colours?
    pub fn is_color(&self) -> bool {
        matches!(self, Prop::Fill | Prop::Stroke | Prop::GradientColor { .. } | Prop::EffectColor { .. })
    }

    /// Does it take outlines (shape keys)?
    pub fn is_shape(&self) -> bool {
        matches!(self, Prop::Path | Prop::MaskPath)
    }

    /// The property a name gives (`x`, `y`, `rotation`, `scale`, `scaleX`, `scaleY`, `opacity`, `fill`, `stroke`,
    /// `strokeWidth`, `z`, `along`, `path`, `maskPath`, `repeat:<name>`, or `effect:<effect id>:<JSON pointer>`).
    pub fn parse(s: &str) -> Option<Prop> {
        Some(match s {
            "x" => Prop::X,
            "y" => Prop::Y,
            "rotation" | "rotate" => Prop::Rotation,
            "scale" => Prop::Scale,
            "scaleX" => Prop::ScaleX,
            "scaleY" => Prop::ScaleY,
            "opacity" => Prop::Opacity,
            "fill" => Prop::Fill,
            "stroke" => Prop::Stroke,
            "strokeWidth" => Prop::StrokeWidth,
            "z" => Prop::Z,
            "anchorX" => Prop::AnchorX,
            "anchorY" => Prop::AnchorY,
            "path" | "shape" => Prop::Path,
            "maskPath" => Prop::MaskPath,
            "text" => Prop::Text,
            "latex" => Prop::Latex,
            "along" => Prop::Along,
            "dashOffset" => Prop::DashOffset,
            "gradientAngle" => Prop::GradientAngle,
            "pathStart" => Prop::PathStart,
            _ if s.starts_with("dash:") => Prop::Dash { index: s["dash:".len()..].parse().ok().filter(|i| *i < 16)? },
            _ if s.starts_with("gradientStop:") => Prop::GradientStop { index: s["gradientStop:".len()..].parse().ok().filter(|i| *i < 64)? },
            _ if s.starts_with("gradientColor:") => Prop::GradientColor { index: s["gradientColor:".len()..].parse().ok().filter(|i| *i < 64)? },
            _ if s.starts_with("effectColor:") => {
                let (effect, param) = s["effectColor:".len()..].split_once(':')?;
                let param = if param.starts_with('/') { param.to_string() } else { format!("/{}", param.replace('.', "/")) };
                Prop::EffectColor { effect: effect.to_string(), param }
            }
            _ if s.starts_with("repeat:") => Prop::Repeat { param: s["repeat:".len()..].to_string() },
            _ if s.starts_with("control:") => Prop::Control { name: s["control:".len()..].to_string() }.non_empty()?,
            _ => {
                let rest = s.strip_prefix("effect:")?;
                let (effect, param) = rest.split_once(':')?;
                let param = if param.starts_with('/') { param.to_string() } else { format!("/{}", param.replace('.', "/")) };
                Prop::Effect { effect: effect.to_string(), param }
            }
        })
    }

    /// Its name, as [`Prop::parse`] reads it.
    pub fn name(&self) -> String {
        match self {
            Prop::X => "x".into(),
            Prop::Y => "y".into(),
            Prop::Rotation => "rotation".into(),
            Prop::Scale => "scale".into(),
            Prop::ScaleX => "scaleX".into(),
            Prop::ScaleY => "scaleY".into(),
            Prop::Opacity => "opacity".into(),
            Prop::Fill => "fill".into(),
            Prop::Stroke => "stroke".into(),
            Prop::StrokeWidth => "strokeWidth".into(),
            Prop::Z => "z".into(),
            Prop::AnchorX => "anchorX".into(),
            Prop::AnchorY => "anchorY".into(),
            Prop::Along => "along".into(),
            Prop::Path => "path".into(),
            Prop::MaskPath => "maskPath".into(),
            Prop::Text => "text".into(),
            Prop::Latex => "latex".into(),
            Prop::DashOffset => "dashOffset".into(),
            Prop::Dash { index } => format!("dash:{index}"),
            Prop::GradientAngle => "gradientAngle".into(),
            Prop::GradientStop { index } => format!("gradientStop:{index}"),
            Prop::GradientColor { index } => format!("gradientColor:{index}"),
            Prop::EffectColor { effect, param } => format!("effectColor:{effect}:{param}"),
            Prop::PathStart => "pathStart".into(),
            Prop::Effect { effect, param } => format!("effect:{effect}:{param}"),
            Prop::Repeat { param } => format!("repeat:{param}"),
            Prop::Control { name } => format!("control:{name}"),
        }
    }

    fn non_empty(self) -> Option<Prop> {
        match &self {
            Prop::Control { name } if name.trim().is_empty() => None,
            _ => Some(self),
        }
    }
}

/// A key's value. Written untagged: a number, a colour (an object with a `model`) or an outline (an object with
/// `subpaths`), each read back as itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AnimValue {
    Number(f64),
    Color(Color),
    Path(PathData),
    /// A text object's text.
    Text(String),
}

impl AnimValue {
    pub fn number(&self) -> Option<f64> {
        match self {
            AnimValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn color(&self) -> Option<Color> {
        match self {
            AnimValue::Color(c) => Some(*c),
            _ => None,
        }
    }

    pub fn path(&self) -> Option<&PathData> {
        match self {
            AnimValue::Path(p) => Some(p),
            _ => None,
        }
    }
}

/// How a value moves from one key to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ease {
    /// At a constant speed.
    Linear,
    /// Starting and ending gently (a cubic ease in and out).
    #[default]
    Smooth,
    /// Starting gently, arriving at speed.
    In,
    /// Starting at speed, arriving gently.
    Out,
    /// Holding the first value until the next key, then jumping.
    Hold,
    /// A cubic Bézier from (0, 0) to (1, 1) through (x1, y1) and (x2, y2), as CSS's `cubic-bezier()`.
    Bezier([f64; 4]),
    /// Past the next value and back, arriving gently: `overshoot` 1.70158 goes about 10 % beyond it.
    Back(f64),
    /// A string plucked: swings round the next value, each swing smaller, `amplitude` (≥ 1) times the change at
    /// first, one swing every `period` of the stretch.
    Elastic { amplitude: f64, period: f64 },
    /// Dropped onto the next value: arrives at full speed and bounces three times, each bounce lower.
    Bounce,
    /// Starting slowly and arriving fast: exponential, the change doubling every tenth of the stretch.
    ExpoIn,
    /// Starting fast and arriving slowly: exponential, the remaining change halving every tenth of the stretch.
    ExpoOut,
    /// Exponential at both ends: [`Ease::ExpoIn`] for the first half, [`Ease::ExpoOut`] for the second.
    ExpoInOut,
    /// A damped spring released towards the next value: `stiffness` (ω² over the stretch taken as one second) and
    /// `damping`; low damping rings, high damping settles without overshooting.
    Spring { stiffness: f64, damping: f64 },
}

/// The overshoot of the built-in Back ease (about 10 % past the target).
pub const BACK: f64 = 1.70158;

/// The built-in Elastic and Spring eases' numbers.
pub const ELASTIC: (f64, f64) = (1.0, 0.3);
pub const SPRING: (f64, f64) = (100.0, 10.0);

impl Ease {
    /// How far along (0–1, may overshoot with a Bézier) the value is a share `x` of the way in time.
    pub fn at(self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Ease::Linear => x,
            Ease::Smooth => x * x * (3.0 - 2.0 * x),
            Ease::In => x * x * x,
            Ease::Out => 1.0 - (1.0 - x).powi(3),
            Ease::Hold => {
                if x < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
            Ease::Bezier([x1, y1, x2, y2]) => bezier(x, x1, y1, x2, y2),
            Ease::Back(c) => back(x, c),
            Ease::Elastic { amplitude, period } => elastic(x, amplitude, period),
            Ease::Bounce => bounce(x),
            Ease::ExpoIn => expo_in(x),
            Ease::ExpoOut => 1.0 - expo_in(1.0 - x),
            Ease::ExpoInOut => {
                if x < 0.5 {
                    expo_in(2.0 * x) / 2.0
                } else {
                    1.0 - expo_in(2.0 - 2.0 * x) / 2.0
                }
            }
            Ease::Spring { stiffness, damping } => spring(x, stiffness, damping),
        }
    }

    /// Does it pass the next value or come back (so the value leaves the range between two keys)?
    pub fn overshoots(self) -> bool {
        match self {
            Ease::Back(_) | Ease::Elastic { .. } => true,
            Ease::Spring { stiffness, damping } => damping < 2.0 * stiffness.max(0.0).sqrt(),
            Ease::Bezier([_, y1, _, y2]) => !(0.0..=1.0).contains(&y1) || !(0.0..=1.0).contains(&y2),
            _ => false,
        }
    }

    /// Its name, as [`Ease::parse`] reads it.
    pub fn name(self) -> String {
        let n = |v: f64| format!("{}", (v * 1e5).round() / 1e5);
        match self {
            Ease::Linear => "linear".into(),
            Ease::Smooth => "smooth".into(),
            Ease::In => "in".into(),
            Ease::Out => "out".into(),
            Ease::Hold => "hold".into(),
            Ease::Bezier([a, b, c, d]) => format!("cubic-bezier({a}, {b}, {c}, {d})"),
            Ease::Back(c) if (c - BACK).abs() < 1e-9 => "back".into(),
            Ease::Back(c) => format!("back({})", n(c)),
            Ease::Elastic { amplitude, period } if (amplitude, period) == ELASTIC => "elastic".into(),
            Ease::Elastic { amplitude, period } => format!("elastic({}, {})", n(amplitude), n(period)),
            Ease::Bounce => "bounce".into(),
            Ease::ExpoIn => "expoIn".into(),
            Ease::ExpoOut => "expoOut".into(),
            Ease::ExpoInOut => "expo".into(),
            Ease::Spring { stiffness, damping } if (stiffness, damping) == SPRING => "spring".into(),
            Ease::Spring { stiffness, damping } => format!("spring({}, {})", n(stiffness), n(damping)),
        }
    }

    /// The ease a name gives: `linear`, `smooth`, `in`, `out`, `hold`, `cubic-bezier(x1, y1, x2, y2)`, `back` or
    /// `back(overshoot)`, `elastic` or `elastic(amplitude, period)`, `bounce`, `expoIn`, `expoOut`, `expo` (in and out),
    /// `spring` or `spring(stiffness, damping)`.
    pub fn parse(s: &str) -> Option<Ease> {
        Some(match s.trim() {
            "linear" => Ease::Linear,
            "smooth" | "easeInOut" | "ease" => Ease::Smooth,
            "in" | "easeIn" => Ease::In,
            "out" | "easeOut" => Ease::Out,
            "hold" | "step" => Ease::Hold,
            "back" | "easeOutBack" => Ease::Back(BACK),
            "elastic" | "easeOutElastic" => Ease::Elastic { amplitude: ELASTIC.0, period: ELASTIC.1 },
            "bounce" | "easeOutBounce" => Ease::Bounce,
            "expoIn" | "easeInExpo" => Ease::ExpoIn,
            "expoOut" | "easeOutExpo" => Ease::ExpoOut,
            "expo" | "expoInOut" | "easeInOutExpo" => Ease::ExpoInOut,
            "spring" => Ease::Spring { stiffness: SPRING.0, damping: SPRING.1 },
            b if b.starts_with("back(") || b.starts_with("elastic(") || b.starts_with("spring(") => {
                let (name, inner) = b.split_once('(')?;
                let v: Vec<f64> = inner.strip_suffix(')')?.split(',').filter_map(|p| p.trim().parse().ok()).filter(|v: &f64| v.is_finite()).collect();
                match (name, &v[..]) {
                    ("back", &[c]) => Ease::Back(c.clamp(0.0, 10.0)),
                    ("elastic", &[a, p]) => Ease::Elastic { amplitude: a.clamp(1.0, 10.0), period: p.clamp(0.05, 2.0) },
                    ("spring", &[k, d]) => Ease::Spring { stiffness: k.clamp(1.0, 10_000.0), damping: d.clamp(0.0, 1000.0) },
                    _ => return None,
                }
            }
            b => {
                let inner = b.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
                let v: Vec<f64> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                if v.len() != 4 {
                    return None;
                }
                Ease::Bezier([v[0].clamp(0.0, 1.0), v[1], v[2].clamp(0.0, 1.0), v[3]])
            }
        })
    }
}

/// `cubic-bezier(x1, y1, x2, y2)` at time `x`: the curve's parameter found by Newton's method (bisection when it
/// stalls), its y returned.
fn bezier(x: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let coord = |t: f64, a: f64, b: f64| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let slope = |t: f64, a: f64, b: f64| 3.0 * a * (1.0 - t) * (1.0 - t) + 6.0 * (b - a) * t * (1.0 - t) + 3.0 * (1.0 - b) * t * t;
    let mut t = x;
    for _ in 0..8 {
        let err = coord(t, x1, x2) - x;
        if err.abs() < 1e-7 {
            return coord(t, y1, y2);
        }
        let d = slope(t, x1, x2);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - err / d).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    t = x;
    for _ in 0..40 {
        if coord(t, x1, x2) < x {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }
    coord(t, y1, y2)
}

/// Exponential in: $\frac{2^{10x} - 1}{2^{10} - 1}$, which doubles every tenth of the way and is exactly 0 at the
/// start and 1 at the end.
fn expo_in(x: f64) -> f64 {
    (2f64.powf(10.0 * x) - 1.0) / 1023.0
}

/// Back: $1 + (c + 1)(x - 1)^3 + c\,(x - 1)^2$, which starts at 0, passes 1 and settles on it with zero speed.
fn back(x: f64, c: f64) -> f64 {
    let u = x - 1.0;
    1.0 + (c + 1.0) * u * u * u + c * u * u
}

/// Elastic: $1 + a\,2^{-10x} \sin\bigl(2\pi (x - s)/p\bigr)$ with $s = \frac{p}{2\pi}\arcsin(1/a)$, the phase that starts
/// it at 0; its small remainder at $x = 1$ taken off linearly so it ends exactly on the next value.
fn elastic(x: f64, a: f64, p: f64) -> f64 {
    let a = a.max(1.0);
    let p = p.max(1e-3);
    let s = p / std::f64::consts::TAU * (1.0 / a).asin();
    let raw = |x: f64| 1.0 + a * 2f64.powf(-10.0 * x) * (std::f64::consts::TAU * (x - s) / p).sin();
    raw(x) - (raw(1.0) - 1.0) * x
}

/// Bounce: a ball dropped onto the value, three bounces each a quarter as high as the one before (the classic
/// piecewise parabolas, $7.5625\,x^2$ and its shifted copies).
fn bounce(x: f64) -> f64 {
    const N: f64 = 7.5625;
    const D: f64 = 2.75;
    if x < 1.0 / D {
        N * x * x
    } else if x < 2.0 / D {
        let x = x - 1.5 / D;
        N * x * x + 0.75
    } else if x < 2.5 / D {
        let x = x - 2.25 / D;
        N * x * x + 0.9375
    } else {
        let x = x - 2.625 / D;
        N * x * x + 0.984375
    }
}

/// A damped spring's step response with $\omega_0 = \sqrt{k}$ and $\zeta = c / (2\sqrt{k})$ over the stretch as one
/// second, its remainder at $x = 1$ taken off linearly so it ends exactly on the next value.
fn spring(x: f64, k: f64, c: f64) -> f64 {
    let raw = |x: f64| 1.0 - spring_offset(x, k, c);
    raw(x) - (raw(1.0) - 1.0) * x
}

/// How far a spring released at rest one unit from its target still is from it after `t` seconds (1 at 0).
pub fn spring_offset(t: f64, k: f64, c: f64) -> f64 {
    let w0 = k.max(1e-9).sqrt();
    let z = c.max(0.0) / (2.0 * w0);
    let t = t.max(0.0);
    if z < 1.0 {
        let wd = w0 * (1.0 - z * z).sqrt();
        (-z * w0 * t).exp() * ((wd * t).cos() + z * w0 / wd * (wd * t).sin())
    } else if (z - 1.0).abs() < 1e-9 {
        (-w0 * t).exp() * (1.0 + w0 * t)
    } else {
        // overdamped: two decaying exponentials
        let s = (z * z - 1.0).sqrt();
        let (r1, r2) = (-w0 * (z - s), -w0 * (z + s));
        (r2 * (r1 * t).exp() - r1 * (r2 * t).exp()) / (r2 - r1)
    }
}

/// One key: at time `t` (seconds) the property is `value`; `ease` shapes the way to the next key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub t: f64,
    pub value: AnimValue,
    #[serde(default)]
    pub ease: Ease,
    /// A position key's handles on its motion path, offsets from the key's point: in x, in y, out x, out y; `None`:
    /// auto, a smooth curve through the neighbouring keys ([`crate::motionpath`]). Kept on the x key (on the y key
    /// of an object with no x keys). Saved as `"auto"` or the four numbers; a key saved without it is a corner, so
    /// documents made before motion paths move along the straight lines they always did.
    #[serde(default = "corner", skip_serializing_if = "is_corner", with = "path_handles")]
    pub path: Option<[f64; 4]>,
    /// An equation step's options (a [`Prop::Latex`] key): how the equation rewrites itself into this key's source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Box<crate::eqmorph::steps::StepOptions>>,
}

/// The echo effect's id: copies of a moving object as it was a moment before, trailing behind it
/// ([`Animation::add_echoes`]). The effect draws nothing itself.
pub const ECHO: &str = "motion.echo";

/// An echo effect's numbers: (copies 0–32, interval in seconds, the nearest copy's opacity as a share of the
/// object's, each further copy's as a share of the one in front).
pub fn echo_params(p: &serde_json::Value) -> (u32, f64, f64, f64) {
    let num = |k: &str, d: f64| p.get(k).and_then(serde_json::Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d);
    (
        num("copies", 4.0).round().clamp(0.0, 32.0) as u32,
        num("interval", 0.06).clamp(0.001, 10.0),
        num("opacity", 50.0).clamp(0.0, 100.0) / 100.0,
        num("decay", 70.0).clamp(0.0, 100.0) / 100.0,
    )
}

/// The puppet effect's id (`distort.puppet` in the effects crate).
const PUPPET: &str = "distort.puppet";

/// Scale the moves (`dx`, `dy`) of the puppet pins on `n` and everything in it by `k`.
fn scale_pin_moves(n: &mut crate::Node, k: f64) {
    for e in n.appearance.effects.iter_mut().filter(|e| e.id == PUPPET) {
        for pin in e.params.get_mut("pins").and_then(serde_json::Value::as_array_mut).into_iter().flatten() {
            for key in ["dx", "dy"] {
                if let Some(v) = pin.get(key).and_then(serde_json::Value::as_f64).filter(|v| v.is_finite()) {
                    pin[key] = serde_json::json!(v * k);
                }
            }
        }
    }
    for c in n.children_mut().into_iter().flatten() {
        if c.appearance.effects.iter().any(|e| e.id == PUPPET) || c.children().is_some() {
            scale_pin_moves(std::sync::Arc::make_mut(c), k);
        }
    }
}

/// The node `id` inside `n` (itself or a descendant), to change.
fn node_in_mut(n: &mut crate::Node, id: NodeId) -> Option<&mut crate::Node> {
    if n.id == id {
        return Some(n);
    }
    for c in n.children_mut()? {
        let mut inside = false;
        c.walk(&mut |d| inside |= d.id == id);
        if inside {
            return node_in_mut(std::sync::Arc::make_mut(c), id);
        }
    }
    None
}

/// Onion-skin ghosts' colours: before the playhead and after it.
pub const ONION_PAST: [f32; 3] = [0.231, 0.357, 0.859];
pub const ONION_FUTURE: [f32; 3] = [0.169, 0.541, 0.243];

/// Onion skin: ghosts of the animated objects a few frames before and after the playhead
/// ([`Animation::add_onion`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Onion {
    /// How many ghosts before the playhead and after it (0–10 each).
    pub before: u32,
    pub after: u32,
    /// Frames between ghosts (1 or more).
    pub step: u32,
    /// Ghosts in the past and future colours; off, in their own colours.
    pub tint: bool,
    /// Fainter with distance from the playhead; off, every ghost at the nearest's opacity.
    pub fade: bool,
}

impl Default for Onion {
    fn default() -> Self {
        Self { before: 2, after: 2, step: 3, tint: true, fade: true }
    }
}

impl Onion {
    /// The nearest ghost's opacity, and the farthest's when fading.
    pub const NEAR: f64 = 0.5;
    pub const FAR: f64 = 0.15;

    /// The opacity of ghost `k` (1 nearest) of `reach` on its side.
    pub fn alpha(&self, k: u32, reach: u32) -> f64 {
        if !self.fade || reach <= 1 {
            return Self::NEAR;
        }
        let f = f64::from(k.saturating_sub(1)) / f64::from(reach - 1);
        Self::NEAR + (Self::FAR - Self::NEAR) * f
    }
}

/// Paint `n` and everything in it in `c` (its fills and strokes), when tinting.
fn tint(n: &mut crate::Node, c: Color, on: bool) {
    if !on {
        return;
    }
    for item in &mut n.appearance.items {
        match item {
            crate::appearance::AppearanceItem::Fill(f) if f.paint != Paint::None => f.paint = Paint::solid(c),
            crate::appearance::AppearanceItem::Stroke(s) if s.paint != Paint::None => s.paint = Paint::solid(c),
            _ => {}
        }
    }
    if let Some(ch) = n.children_mut() {
        for c2 in ch.iter_mut() {
            tint(std::sync::Arc::make_mut(c2), c, true);
        }
    }
}

/// A key with no handles: straight lines meet there (what a key saved before motion paths is).
pub const CORNER: Option<[f64; 4]> = Some([0.0; 4]);

fn corner() -> Option<[f64; 4]> {
    CORNER
}

fn is_corner(p: &Option<[f64; 4]>) -> bool {
    *p == CORNER
}

/// A key's handles as saved: `"auto"`, or `[in x, in y, out x, out y]`.
mod path_handles {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Word(String),
        Handles([f64; 4]),
    }

    pub fn serialize<S: Serializer>(p: &Option<[f64; 4]>, s: S) -> Result<S::Ok, S::Error> {
        match p {
            None => Saved::Word("auto".into()).serialize(s),
            Some(h) => Saved::Handles(*h).serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[f64; 4]>, D::Error> {
        Ok(match Saved::deserialize(d)? {
            Saved::Word(w) if w == "auto" => None,
            Saved::Word(w) => return Err(serde::de::Error::custom(format!("motion path handles `{w}`: \"auto\" or four numbers"))),
            Saved::Handles(h) => Some(h),
        })
    }
}

/// One object's one property over time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub node: NodeId,
    pub prop: Prop,
    /// In time order.
    pub keys: Vec<Key>,
    /// An expression computing the value from the keys, the time and other properties: a formula of [`crate::expr`]
    /// on a number track, a template ([`crate::textexpr`]) on text, a colour expression ([`crate::colorexpr`]) on a
    /// colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
    /// How a shape track's outlines are matched and blended (the defaults when none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph: Option<MorphOptions>,
}

impl Track {
    /// Set a key at `t` (replacing one within a frame of it), keeping the keys in order.
    pub fn set(&mut self, t: f64, value: AnimValue, ease: Option<Ease>) {
        const NEAR: f64 = 1e-4;
        match self.keys.iter_mut().find(|k| (k.t - t).abs() < NEAR) {
            Some(k) => {
                k.value = value;
                if let Some(e) = ease {
                    k.ease = e;
                }
            }
            None => {
                // new position keys are auto (a smooth path through them); other keys have no path
                let path = if matches!(self.prop, Prop::X | Prop::Y) { None } else { CORNER };
                self.keys.push(Key { t, value, ease: ease.unwrap_or_default(), path, step: None });
                self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
            }
        }
    }

    /// The value at time `t`.
    pub fn at(&self, t: f64) -> Option<AnimValue> {
        let first = self.keys.first()?;
        if t <= first.t {
            return Some(first.value.clone());
        }
        let i = self.keys.iter().rposition(|k| k.t <= t)?;
        let a = &self.keys[i];
        let Some(b) = self.keys.get(i + 1) else { return Some(a.value.clone()) };
        let span = (b.t - a.t).max(1e-9);
        let f = a.ease.at((t - a.t) / span);
        Some(match (&a.value, &b.value) {
            (AnimValue::Number(x), AnimValue::Number(y)) => AnimValue::Number(x + (y - x) * f),
            (AnimValue::Color(x), AnimValue::Color(y)) => AnimValue::Color(mix(x, y, f)),
            (AnimValue::Path(x), AnimValue::Path(y)) => AnimValue::Path(shapekeys::between(x, y, &self.morph.unwrap_or_default(), f)),
            // a key of the wrong kind holds
            _ => a.value.clone(),
        })
    }
}

/// `a` to `b` a share `f` of the way, in OKLab (straight lines there look even to the eye).
pub fn mix(a: &Color, b: &Color, f: f64) -> Color {
    let lab = |c: &Color| {
        let [r, g, bb] = c.to_rgb().map(f64::from);
        let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let (r, g, bb) = (lin(r), lin(g), lin(bb));
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * bb).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * bb).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * bb).cbrt();
        [
            0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
        ]
    };
    let (p, q) = (lab(a), lab(b));
    let [l, aa, bb] = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * f);
    let l_ = (l + 0.396_337_777_4 * aa + 0.215_803_757_3 * bb).powi(3);
    let m_ = (l - 0.105_561_345_8 * aa - 0.063_854_172_8 * bb).powi(3);
    let s_ = (l - 0.089_484_177_5 * aa - 1.291_485_548 * bb).powi(3);
    let gamma = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    let r = gamma(4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_);
    let g = gamma(-1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_);
    let b2 = gamma(-0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701 * s_);
    Color::rgb(r as f32, g as f32, b2 as f32)
}

/// How near a key must be to a time to be the key there (as [`Track::set`] finds it).
const KEY_NEAR: f64 = 1e-4;

/// Are `a` and `b` the same word whatever their case (any script: "Über" and "über")?
pub fn same_word(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

impl Animation {
    /// The track for `node`'s `prop`, made if missing.
    pub fn track_mut(&mut self, node: NodeId, prop: &Prop) -> &mut Track {
        let i = match self.tracks.iter().position(|t| t.node == node && t.prop == *prop) {
            Some(i) => i,
            None => {
                self.tracks.push(Track { node, prop: prop.clone(), keys: vec![], expr: None, morph: None });
                self.tracks.len() - 1
            }
        };
        &mut self.tracks[i]
    }

    /// The track for `node`'s `prop`, if it has one.
    pub fn track(&self, node: NodeId, prop: &Prop) -> Option<&Track> {
        self.tracks.iter().find(|t| t.node == node && t.prop == *prop)
    }

    /// The time `t` falls on in the animation (wrapped when it loops, else held at the ends).
    /// The stretch that plays and exports by default: the work area (kept inside the timeline), else 0 to the end.
    pub fn range(&self) -> (f64, f64) {
        match self.work_area {
            Some([a, b]) => {
                let a = a.clamp(0.0, self.duration);
                (a, b.clamp(a, self.duration))
            }
            None => (0.0, self.duration),
        }
    }

    pub fn time(&self, t: f64) -> f64 {
        let d = self.duration.max(1e-6);
        if self.looping { t.rem_euclid(d) } else { t.clamp(0.0, d) }
    }

    /// The `n`-th marker (from 1) called `name` in time order; word markers match whatever their case ("Agent" and
    /// "agent" are the same word, counted together).
    pub fn marker(&self, name: &str, n: u32) -> Option<&Marker> {
        let n = n.max(1) as usize;
        self.markers.iter().filter(|m| m.name == name || (m.word && same_word(&m.name, name))).nth(n - 1)
    }

    /// Where `cue` puts a time with the markers there are now: the marker's time plus the offset (never before 0), if
    /// the marker is there.
    pub fn cue_time(&self, cue: &crate::mix::Cue) -> Option<f64> {
        self.marker(&cue.marker, cue.n.max(1)).map(|m| (m.t + cue.offset).max(0.0))
    }

    /// Tie `what` of `node`, now at `t`, to `cue` (replacing a tie it had).
    pub fn tie(&mut self, node: NodeId, what: Tied, t: f64, cue: crate::mix::Cue) {
        self.ties.retain(|x| !(x.node == node && x.what == what && (matches!(what, Tied::In | Tied::Out) || (x.t - t).abs() < KEY_NEAR)));
        self.ties.push(Tie { node, what, t, cue });
    }

    /// Move every tied key and in or out point to where its marker is now ([`Tie`]); a tie whose key or point was
    /// moved by hand is dropped, one whose marker is gone keeps its time. The timeline grows to the last time. Returns
    /// whether anything moved.
    pub fn follow_markers(&mut self) -> bool {
        let mut moved = false;
        let ties = std::mem::take(&mut self.ties);
        let mut kept = Vec::with_capacity(ties.len());
        for mut tie in ties {
            let to = self.cue_time(&tie.cue);
            let here = match &tie.what {
                Tied::Key(prop) => {
                    let Some(track) = self.tracks.iter_mut().find(|tr| tr.node == tie.node && tr.prop == *prop) else { continue };
                    let Some(k) = track.keys.iter_mut().find(|k| (k.t - tie.t).abs() < KEY_NEAR) else { continue };
                    if let Some(to) = to.filter(|to| (to - tie.t).abs() > 1e-9) {
                        k.t = to;
                        track.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
                    }
                    true
                }
                Tied::In | Tied::Out => {
                    let Some(sp) = self.spans.iter_mut().find(|sp| sp.node == tie.node) else { continue };
                    let at = if tie.what == Tied::In { &mut sp.start } else { &mut sp.end };
                    if (*at - tie.t).abs() > 1e-6 {
                        continue;
                    }
                    if let Some(to) = to.filter(|to| (to - tie.t).abs() > 1e-9) {
                        *at = to;
                    }
                    true
                }
            };
            if here {
                if let Some(to) = to.filter(|to| (to - tie.t).abs() > 1e-9) {
                    tie.t = to;
                    moved = true;
                    self.duration = self.duration.max(to);
                }
                kept.push(tie);
            }
        }
        // an in point carried past its out point: the out point a frame after it
        let frame = 1.0 / self.fps.max(1.0);
        for sp in &mut self.spans {
            if sp.end <= sp.start {
                sp.end = sp.start + frame;
                self.duration = self.duration.max(sp.end);
            }
        }
        self.ties = kept;
        moved
    }

    /// The `n`-th marker (from 1) called exactly `name`, case and all, in time order (`since("Agent", 1, "case")`).
    pub fn marker_case(&self, name: &str, n: u32) -> Option<&Marker> {
        self.markers.iter().filter(|m| m.name == name).nth(n.max(1) as usize - 1)
    }

    /// Add `m`, or move the marker of that name (the first, among hand-made ones) to it; keeps the markers in time
    /// order.
    pub fn set_marker(&mut self, m: Marker) {
        match self.markers.iter_mut().find(|x| !x.word && x.name == m.name) {
            Some(x) => *x = m,
            None => self.markers.push(m),
        }
        self.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
    }

    /// The objects it animates, each once: those with tracks in the order their tracks first appear, then the
    /// children that follow a parent, then the objects that follow a path.
    pub fn nodes(&self) -> Vec<NodeId> {
        let mut out: Vec<NodeId> = vec![];
        for n in self
            .tracks
            .iter()
            .map(|t| t.node)
            .chain(self.parents.iter().map(|p| p.child))
            .chain(self.follows.iter().map(|f| f.node))
            .chain(self.spans.iter().map(|s| s.node))
        {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// Does anything change over time: keys or expressions, or objects that come and go?
    pub fn moves(&self) -> bool {
        !self.tracks.is_empty() || !self.spans.is_empty()
    }

    /// `node`'s span, if it has one (else it exists all the time).
    /// `node`'s Timeline switches (all off without an entry).
    pub fn switches(&self, node: NodeId) -> Switches {
        self.switches.iter().find(|s| s.node == node).cloned().unwrap_or(Switches { node, ..Default::default() })
    }

    /// Set an object's switches (an entry with every switch off is dropped).
    pub fn set_switches(&mut self, sw: Switches) {
        self.switches.retain(|s| s.node != sw.node);
        if !sw.is_plain() {
            self.switches.push(sw);
        }
    }

    /// `node`'s track matte, if it has one.
    pub fn matte(&self, node: NodeId) -> Option<&Matte> {
        self.mattes.iter().find(|m| m.node == node)
    }

    /// Show `node` through `matte` in `mode` (none: plainly again).
    pub fn set_matte(&mut self, node: NodeId, matte: Option<(NodeId, MatteMode)>) {
        self.mattes.retain(|m| m.node != node);
        if let Some((matte, mode)) = matte {
            self.mattes.push(Matte { node, matte, mode });
        }
    }

    /// Apply the track mattes to the frame `out`: each matted object gets an opacity mask that is its matte as the
    /// frame draws it (moved, keyed, with its effects), and every matte is hidden. Objects or mattes missing from
    /// the frame are left as they are.
    pub fn apply_mattes(&self, out: &mut Document) {
        if self.mattes.is_empty() {
            return;
        }
        let arts: Vec<(usize, std::sync::Arc<crate::Node>)> = self
            .mattes
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let n = out.node(m.matte)?;
                let mut art = n.clone();
                art.visible = true;
                art.mask = None;
                Some((i, std::sync::Arc::new(art)))
            })
            .collect();
        for (i, art) in arts {
            let m = &self.mattes[i];
            let alpha = matches!(m.mode, MatteMode::Alpha | MatteMode::AlphaInverted);
            let invert = matches!(m.mode, MatteMode::AlphaInverted | MatteMode::LumaInverted);
            if let Some(n) = out.node_mut(m.node) {
                n.mask = Some(Box::new(crate::OpacityMask { art, clip: true, invert, disabled: false, linked: false, alpha }));
            }
        }
        for m in &self.mattes {
            if let Some(n) = out.node_mut(m.matte) {
                n.visible = false;
            }
        }
    }

    /// The soloed objects.
    pub fn soloed(&self) -> Vec<NodeId> {
        self.switches.iter().filter(|s| s.solo).map(|s| s.node).collect()
    }

    /// `doc` as the Timeline previews it with objects soloed: every object that is neither soloed nor holds or lies
    /// inside a soloed one hidden. `false` (nothing changed) when none is soloed.
    pub fn solo_view(&self, doc: &mut Document) -> bool {
        let solo = self.soloed();
        if solo.is_empty() {
            return false;
        }
        fn holds(n: &crate::Node, solo: &[NodeId]) -> bool {
            solo.contains(&n.id) || n.children().into_iter().flatten().any(|c| holds(c, solo))
        }
        fn hide(children: &mut [std::sync::Arc<crate::Node>], solo: &[NodeId]) {
            for c in children.iter_mut() {
                if solo.contains(&c.id) || !c.visible {
                    continue;
                }
                if holds(c, solo) {
                    if let Some(kids) = std::sync::Arc::make_mut(c).children_mut() {
                        hide(kids, solo);
                    }
                } else {
                    std::sync::Arc::make_mut(c).visible = false;
                }
            }
        }
        for layer in doc.layers.iter_mut() {
            if let Some(kids) = std::sync::Arc::make_mut(layer).children_mut() {
                hide(kids, &solo);
            }
        }
        true
    }

    pub fn span(&self, node: NodeId) -> Option<&Span> {
        self.spans.iter().find(|s| s.node == node)
    }

    /// Give `node` the span `start`..`end` (none: always there).
    pub fn set_span(&mut self, node: NodeId, span: Option<(f64, f64)>) {
        self.spans.retain(|s| s.node != node);
        if let Some((start, end)) = span {
            self.spans.push(Span { node, start, end });
        }
    }

    /// The parent `child` follows, if any.
    pub fn parent(&self, child: NodeId) -> Option<NodeId> {
        self.parents.iter().find(|p| p.child == child).map(|p| p.parent)
    }

    /// Make `child` follow `parent` (none: follow nothing).
    pub fn set_parent(&mut self, child: NodeId, parent: Option<NodeId>) {
        self.parents.retain(|p| p.child != child);
        if let Some(parent) = parent {
            self.parents.push(Parent { child, parent });
        }
    }

    /// Would `child` following `parent` close a circle (the parent already follows the child, or is it)?
    pub fn parent_cycle(&self, child: NodeId, parent: NodeId) -> bool {
        let mut at = Some(parent);
        for _ in 0..=MAX_PARENT_DEPTH {
            match at {
                Some(n) if n == child => return true,
                Some(n) => at = self.parent(n),
                None => return false,
            }
        }
        true
    }

    /// Drop tracks of objects the document no longer has, tracks with neither keys nor an expression, and parents
    /// of objects that are gone.
    pub fn prune(&mut self, doc: &Document) {
        self.tracks.retain(|t| (!t.keys.is_empty() || t.expr.is_some()) && doc.node(t.node).is_some());
        self.parents.retain(|p| doc.node(p.child).is_some() && doc.node(p.parent).is_some());
        self.follows.retain(|f| doc.node(f.node).is_some() && doc.node(f.path).is_some());
    }

    /// The path `node` travels along, if it follows one.
    pub fn follow(&self, node: NodeId) -> Option<&crate::follow::Follow> {
        self.follows.iter().find(|f| f.node == node)
    }

    /// Make `node` travel along `path` (turning with it when `orient`), or along nothing.
    pub fn set_follow(&mut self, node: NodeId, path: Option<NodeId>, orient: bool) {
        self.follows.retain(|f| f.node != node);
        if let Some(path) = path {
            self.follows.push(crate::follow::Follow { node, path, orient });
        }
    }

    /// Does where `of` is drawn depend on `on` (through parents and followed paths, or by being it)? Following a
    /// path, or a parent, that depends on the object itself would close a circle.
    pub fn depends_on(&self, of: NodeId, on: NodeId) -> bool {
        let mut todo = vec![of];
        let mut seen: Vec<NodeId> = vec![];
        while let Some(n) = todo.pop() {
            if n == on {
                return true;
            }
            if seen.contains(&n) || seen.len() > 4 * MAX_PARENT_DEPTH {
                continue;
            }
            seen.push(n);
            todo.extend(self.parent(n));
            todo.extend(self.follow(n).map(|f| f.path));
        }
        false
    }

    /// The whole transform `node` has at `t`: its own ([`Animation::transform_at`]) followed by its parent's, up
    /// the chain.
    pub fn world_transform_at(&self, rest: &Document, node: NodeId, t: f64) -> Affine {
        self.world_with(&Evaluator::new(self, rest), rest, node, t)
    }

    fn world_with(&self, ev: &Evaluator, rest: &Document, node: NodeId, t: f64) -> Affine {
        let mut a = self.transform_with(ev, rest, node, t);
        let mut at = self.parent(node);
        for _ in 0..MAX_PARENT_DEPTH {
            let Some(p) = at else { break };
            a = self.transform_with(ev, rest, p, t) * a;
            at = self.parent(p);
        }
        a
    }

    /// A number property of `node` at `t` (its rest value without keys).
    pub fn number_at(&self, node: NodeId, prop: &Prop, t: f64) -> f64 {
        if let Some(p) = self.along_motion_path(node, prop, t) {
            return p;
        }
        self.track(node, prop).and_then(|tr| tr.at(t)).and_then(|v| v.number()).unwrap_or(prop.rest())
    }

    /// `node`'s x or y at `t` from its motion path, when its path bends ([`crate::motionpath`]).
    fn along_motion_path(&self, node: NodeId, prop: &Prop, t: f64) -> Option<f64> {
        if !matches!(prop, Prop::X | Prop::Y) {
            return None;
        }
        let p = self.path_position(node, t)?;
        Some(if *prop == Prop::X { p.x } else { p.y })
    }

    /// The transform `node` (as it is in `rest`) has at `t`: moved, then turned and scaled about its anchor (the
    /// centre of its rest bounds, moved by its anchor offset); the identity when its transform isn't animated.
    pub fn transform_at(&self, rest: &Document, node: NodeId, t: f64) -> Affine {
        self.transform_with(&Evaluator::new(self, rest), rest, node, t)
    }

    fn transform_with(&self, ev: &Evaluator, rest: &Document, node: NodeId, t: f64) -> Affine {
        let num = |p: Prop| ev.number(node, &p, t);
        let (dx, dy, rot, s, sx, sy) = (num(Prop::X), num(Prop::Y), num(Prop::Rotation), num(Prop::Scale), num(Prop::ScaleX), num(Prop::ScaleY));
        let follow = self.follow(node);
        if follow.is_none() && dx == 0.0 && dy == 0.0 && rot == 0.0 && s == 1.0 && sx == 1.0 && sy == 1.0 {
            return Affine::IDENTITY;
        }
        let Some(centre) = ev.node(node).and_then(|n| n.geometric_bounds()).map(|b| b.center().to_vec2()) else { return Affine::IDENTITY };
        // turned and scaled about its anchor (the centre unless moved)
        let c = centre + Vec2::new(num(Prop::AnchorX), num(Prop::AnchorY));
        // y points down: a positive angle turns counter-clockwise on the page
        let own = Affine::translate(Vec2::new(dx, dy))
            * Affine::translate(c)
            * Affine::rotate(-rot.to_radians())
            * Affine::scale_non_uniform(s * sx, s * sy)
            * Affine::translate(-c);
        match follow {
            Some(f) => self.along_path(ev, rest, f, c, t) * own,
            None => own,
        }
    }

    /// Where following `f` takes an object whose rest centre is `c`: to the point its [`Prop::Along`] share of the
    /// path's length, as the path is drawn at `t` (moved by its own animation); when it orients, turned so that its
    /// right (its x axis as drawn) faces the way the path goes there.
    fn along_path(&self, ev: &Evaluator, rest: &Document, f: &crate::follow::Follow, c: Vec2, t: f64) -> Affine {
        let Some(route) = ev.route(f.path) else { return Affine::IDENTITY };
        // the path's own motion moves the route; a guard against circles in files made elsewhere
        let depth = ev.follow_depth.get();
        let moved = if depth < MAX_FOLLOW_DEPTH {
            ev.follow_depth.set(depth + 1);
            let a = self.world_with(ev, rest, f.path, t);
            ev.follow_depth.set(depth);
            a
        } else {
            Affine::IDENTITY
        };
        let share = ev.number(f.node, &Prop::Along, t) / 100.0;
        let (p, dir) = route.at(share);
        let p = moved * p;
        if !f.orient {
            return Affine::translate(p.to_vec2() - c);
        }
        // the direction there and at the start, both as the moved path has them
        let heading = |a: f64| {
            let v = moved * kurbo::Point::new(a.cos(), -a.sin()) - moved * kurbo::Point::ZERO;
            (-v.y).atan2(v.x)
        };
        // its own right (its x axis as drawn) faces the way the path goes; whole turns kept from the unwrapped route
        let turn = dir + splinx_geom::normalize_deg((heading(dir) - dir).to_degrees()).to_radians();
        Affine::translate(p.to_vec2()) * Affine::rotate(-turn) * Affine::translate(-c)
    }

    /// `node`'s `prop` at `t` after its keys and its expression, in the document's units (opacity 0–1); what it is as
    /// drawn in `doc` when it has neither.
    pub fn value(&self, doc: &Document, node: NodeId, prop: &Prop, t: f64) -> Option<AnimValue> {
        if *prop == Prop::Text
            && let Some(s) = Evaluator::new(self, doc).text(node, t)
        {
            return Some(AnimValue::Text(s));
        }
        if prop.is_color()
            && let Some(c) = Evaluator::new(self, doc).color(node, prop, t)
        {
            return Some(AnimValue::Color(c));
        }
        if prop.is_color() || prop.is_shape() || *prop == Prop::Text || *prop == Prop::Latex {
            return self.track(node, prop).and_then(|tr| tr.at(t)).or_else(|| rest_value(doc, node, prop));
        }
        doc.node(node)?;
        Some(AnimValue::Number(Evaluator::new(self, doc).number(node, prop, t)))
    }

    /// Would setting `src` as `node`'s `prop` expression make expressions read each other in a circle? → the circle,
    /// as "x of 3 → y of 5 → x of 3".
    pub fn expression_cycle(&self, node: NodeId, prop: &Prop, program: &Program) -> Option<String> {
        let name = |n: NodeId, p: &Prop| format!("{} of {}", p.name(), n.0);
        let target = (node, prop.clone());
        let mut path = vec![target.clone()];
        let mut seen: Vec<(NodeId, Prop)> = vec![];
        fn refs_of(p: &Program, owner: NodeId) -> Vec<(NodeId, Prop)> {
            p.refs.iter().filter_map(|r| Some((r.node.map_or(owner, NodeId), Prop::parse(&r.prop)?))).collect()
        }
        fn walk(
            me: &Animation,
            at: Vec<(NodeId, Prop)>,
            target: &(NodeId, Prop),
            path: &mut Vec<(NodeId, Prop)>,
            seen: &mut Vec<(NodeId, Prop)>,
        ) -> bool {
            for r in at {
                path.push(r.clone());
                if r == *target {
                    return true;
                }
                if !seen.contains(&r) {
                    seen.push(r.clone());
                    let next = me.track(r.0, &r.1).and_then(|tr| tr.expr.as_deref()).and_then(|s| Program::compile(s).ok());
                    if let Some(p) = next
                        && walk(me, refs_of(&p, r.0), target, path, seen)
                    {
                        return true;
                    }
                }
                path.pop();
            }
            false
        }
        walk(self, refs_of(program, node), &target, &mut path, &mut seen)
            .then(|| path.iter().map(|(n, p)| name(*n, p)).collect::<Vec<_>>().join(" → "))
    }

    /// `doc` (the rest pose) at time `t` (seconds).
    pub fn frame(&self, doc: &Document, t: f64) -> Document {
        let mut out = doc.clone();
        out.animation = None;
        let ev = Evaluator::new(self, doc);
        let mut steps = vec![];
        // where each object is, found in one walk rather than one search per animated object
        let paths = index_paths(doc);
        for node in self.nodes() {
            let Some(path) = paths.get(&node) else { continue };
            let n = if node_at(&out, path) == Some(node) { node_at_mut(&mut out, path) } else { out.node_mut(node) };
            if let Some(n) = n
                && let Some(extras) = self.pose_node(&ev, doc, node, n, t)
            {
                steps.push((node, extras));
            }
        }
        // glyphs of equation steps on their way in or out: a group just above the equation
        for (node, extras) in steps {
            let Some(n) = out.node(node) else { continue };
            if !n.visible || extras.is_empty() {
                continue;
            }
            let a = self.world_with(&ev, doc, node, t);
            let kids: Vec<std::sync::Arc<crate::Node>> = extras
                .into_iter()
                .map(|r| {
                    let mut k = crate::Node::path(NodeId(0), PathData::from_bezpath(&(a * r.path)), n.appearance.clone());
                    k.opacity = (f64::from(n.opacity) * r.opacity) as f32;
                    k.equation = None;
                    // a cancel strike in a colour of its own
                    if let Some(c) = r.color {
                        let ch = |v: u32| ((v & 0xFF) as f32) / 255.0;
                        k.appearance.set_fill(Paint::solid(Color::rgb(ch(c >> 16), ch(c >> 8), ch(c))));
                    }
                    std::sync::Arc::new(k)
                })
                .collect();
            let Some((parent, at, _)) = out.position(node) else { continue };
            let mut g = crate::Node::group(NodeId(0), kids);
            g.name = Some("Equation step".into());
            let g = out.reid(&g);
            let _ = out.insert(parent, at + 1, g);
        }
        // outside its span an object is not there
        for sp in self.spans.iter().filter(|sp| !sp.shows(t)) {
            if let Some(n) = out.node_mut(sp.node) {
                n.visible = false;
            }
        }
        out
    }

    /// Pose `n` (object `node` of the rest pose `doc`, or a copy of it) as it is at `t`: its transform, outline,
    /// text, paint, opacity and effect numbers.
    fn pose_node(&self, ev: &Evaluator, doc: &Document, node: NodeId, n: &mut crate::Node, t: f64) -> Option<Vec<crate::eqmorph::pose::Run>> {
        let num = |p: Prop| ev.number(node, &p, t);
        let has = |p: Prop| ev.track(node, &p).is_some_and(|tr| !tr.keys.is_empty() || tr.expr.is_some());
        let a = self.world_with(ev, doc, node, t);
        let shape = |p: Prop| ev.track(node, &p).and_then(|tr| tr.at(t)).and_then(|v| if let AnimValue::Path(p) = v { Some(p) } else { None });
        let (outline, mask) = (shape(Prop::Path), shape(Prop::MaskPath));
        let text = ev
            .text(node, t)
            .or_else(|| ev.track(node, &Prop::Text).and_then(|tr| tr.at(t)).and_then(|v| if let AnimValue::Text(s) = v { Some(s) } else { None }));
        // the text a text key shows, in the style of the text's first character
        if let (Some(text), crate::NodeKind::Text(tx)) = (text, &mut n.kind)
            && tx.plain_text() != text
        {
            let style = tx.first_style();
            tx.runs = vec![crate::text::TextRun::new(text, style)];
        }
        // a repeat's numbers are in its rest units: set before the frame's transform scales them
        if let crate::NodeKind::Repeat(spec) = &mut n.kind {
            for tr in ev.tracks_of(node).iter().map(|&i| &self.tracks[i]).filter(|tr| !tr.keys.is_empty() || tr.expr.is_some()) {
                if let Prop::Repeat { param } = &tr.prop {
                    spec.set_param(param, ev.number(node, &tr.prop, t));
                }
            }
        }
        // an equation step: the outline (and source) it shows at t, glyphs on their way in or out apart
        let mut extras = None;
        // (the equation's colour at t: glyphs turning to or from a colour of their own pass through the colours between)
        let base = || {
            let c = ev.color(node, &Prop::Fill, t).or_else(|| n.appearance.fill_paint().color())?;
            let [r, g, b] = c.to_rgb().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
            Some((r << 16) | (g << 8) | b)
        };
        if let (Some(tr), Some(eq)) = (ev.track(node, &Prop::Latex).filter(|tr| !tr.keys.is_empty()), n.equation.as_deref())
            && let Some(lp) = crate::eqmorph::steps::latex_pose(tr, eq, t, base())
        {
            let mut subpaths = 0;
            if let crate::NodeKind::Path { path, .. } = &mut n.kind {
                *path = PathData::from_bezpath(&lp.outline);
                subpaths = path.subpaths.len();
            }
            if let Some(e) = n.equation.as_deref_mut() {
                e.latex = lp.latex;
                e.bx = lp.bx;
                // the glyphs the sources colour, in the posed outline (the rest's runs were read for the rest outline)
                (e.colours, e.subpaths) =
                    if lp.subpaths as usize == subpaths && !lp.colours.is_empty() { (lp.colours, lp.subpaths) } else { (vec![], 0) };
            }
            extras = Some(lp.extras);
        }
        // the outline first: the transform then moves, turns and scales it
        if let Some(p) = outline {
            shapekeys::set_shape(n, p);
        }
        if let Some(p) = mask {
            shapekeys::set_mask_shape(n, p);
        }
        if a != Affine::IDENTITY {
            n.transform(a, true);
        }
        if has(Prop::Opacity) {
            n.opacity = num(Prop::Opacity).clamp(0.0, 1.0) as f32;
        }
        for (prop, fill) in [(Prop::Fill, true), (Prop::Stroke, false)] {
            if let Some(c) = ev.color(node, &prop, t) {
                if fill {
                    if let Some(f) = n.appearance.fill_mut() {
                        f.paint = Paint::solid(c);
                    }
                } else if let Some(st) = n.appearance.stroke_mut() {
                    st.paint = Paint::solid(c);
                }
                // type is drawn in its characters' colours: a keyed or expressed colour paints every run
                if let crate::NodeKind::Text(tx) = &mut n.kind {
                    for run in &mut tx.runs {
                        if fill {
                            run.style.fill = Paint::solid(c);
                        } else if run.style.stroke != Paint::None {
                            run.style.stroke = Paint::solid(c);
                        }
                    }
                }
            }
        }
        apply_paint_props(self, ev, node, n, t);
        if has(Prop::StrokeWidth)
            && let Some(st) = n.appearance.stroke_mut()
        {
            st.width = num(Prop::StrokeWidth).max(0.0);
        }
        if has(Prop::Z) {
            let face = n.place3d.is_some_and(|p| p.face);
            n.place3d = Some(crate::Place3d { z: num(Prop::Z), face });
        }
        for tr in ev.tracks_of(node).iter().map(|&i| &self.tracks[i]) {
            let Prop::Effect { effect, param } = &tr.prop else { continue };
            if tr.keys.is_empty() && tr.expr.is_none() {
                continue;
            }
            let v = ev.number(node, &tr.prop, t);
            if let Some(e) = n.appearance.effects.iter_mut().rev().find(|e| e.visible && e.id == *effect) {
                set_pointer(&mut e.params, param, v);
            }
        }
        // a puppet pin's move is in points while its place is a share of the box: the frame's scale scales the move
        // with the art (keyed moves included, set above in rest points)
        if let Some(k) = crate::Scaling::factor(a) {
            scale_pin_moves(n, k);
        }
        extras
    }

    /// `out` (this animation's frame at `t` of `rest`) with the echoes of every animated object that has a visible
    /// [`ECHO`] effect: copies of it as it was `interval`, 2·`interval`, … seconds before, behind it, the nearest at
    /// `opacity` % of its own opacity and each further one `decay` % of the one in front ([`echo_params`]). A copy
    /// is left out before 0 s and where the object was outside its span. Copies take fresh ids after the document's,
    /// the same in every frame, so frames that repeat still share their nodes.
    pub fn add_echoes(&self, rest: &Document, out: &mut Document, t: f64) {
        let ev = Evaluator::new(self, rest);
        for node in self.nodes() {
            let Some(shown) = out.node(node).filter(|n| n.visible) else { continue };
            let Some(e) = shown.appearance.effects.iter().rev().find(|e| e.visible && e.id == ECHO) else { continue };
            let (copies, interval, first, decay) = echo_params(&e.params);
            let (Some(base), Some((parent, at, _))) = (rest.node(node), out.position(node)) else { continue };
            let mut placed = 0;
            for k in (1..=copies).rev() {
                let tk = t - interval * f64::from(k);
                if tk < -1e-9 || self.span(node).is_some_and(|sp| !sp.shows(tk)) {
                    continue;
                }
                let mut c = base.clone();
                self.pose_node(&ev, rest, node, &mut c, tk);
                // its animated parts too, as they were then
                for part in self.nodes() {
                    if part != node
                        && let Some(p) = node_in_mut(&mut c, part)
                    {
                        self.pose_node(&ev, rest, part, p, tk);
                    }
                }
                c.appearance.effects.retain(|e| e.id != ECHO);
                c.opacity = (f64::from(c.opacity) * first * decay.powi(k as i32 - 1)).clamp(0.0, 1.0) as f32;
                let c = out.reid(&c);
                // behind it, the nearest copy just under it
                if out.insert(parent, at + placed, c).is_ok() {
                    placed += 1;
                }
            }
        }
    }

    /// `out` (a frame of `rest` at `t`) with onion-skin ghosts ([`Onion`]): each animated object (outside other
    /// animated objects) as it is `step` frames, 2·`step`, … before `t` (up to `before` of them) and after it (up
    /// to `after`), under it, tinted [`ONION_PAST`] or [`ONION_FUTURE`] and fainter with distance. Ghosts outside
    /// the timeline or the object's span are left out. A view aid: frames and exports never have them.
    pub fn add_onion(&self, rest: &Document, out: &mut Document, t: f64, o: &Onion) {
        let ev = Evaluator::new(self, rest);
        let animated = self.nodes();
        let dt = f64::from(o.step.max(1)) / self.fps.max(1.0);
        for &node in &animated {
            // an animated part of an animated group is ghosted with the group
            let inside = rest.ancestry(node).is_some_and(|a| a.iter().any(|p| *p != node && animated.contains(p)));
            if inside || out.node(node).is_none_or(|n| !n.visible) {
                continue;
            }
            let (Some(base), Some((parent, at, _))) = (rest.node(node), out.position(node)) else { continue };
            let mut placed = 0;
            // the farthest first, so the nearer ghosts lie over them
            let mut offsets: Vec<(i64, u32)> = (1..=o.before).rev().map(|k| (-i64::from(k), o.before)).collect();
            offsets.extend((1..=o.after).rev().map(|k| (i64::from(k), o.after)));
            for (k, reach) in offsets {
                let tk = t + dt * k as f64;
                if tk < -1e-9 || tk > self.duration + 1e-9 || self.span(node).is_some_and(|sp| !sp.shows(tk)) {
                    continue;
                }
                let mut g = base.clone();
                self.pose_node(&ev, rest, node, &mut g, tk);
                for part in &animated {
                    if *part != node
                        && let Some(p) = node_in_mut(&mut g, *part)
                    {
                        self.pose_node(&ev, rest, *part, p, tk);
                    }
                }
                let [r, gr, b] = if k < 0 { ONION_PAST } else { ONION_FUTURE };
                tint(&mut g, Color::rgb(r, gr, b), o.tint);
                g.appearance.effects.retain(|e| e.id != ECHO);
                g.opacity = (f64::from(g.opacity) * o.alpha(k.unsigned_abs() as u32, reach)).clamp(0.0, 1.0) as f32;
                let g = out.reid(&g);
                if out.insert(parent, at + placed, g).is_ok() {
                    placed += 1;
                }
            }
        }
    }

    /// The camera at `t`: its frame's centre, zoom and turn (degrees), from the camera object's keys.
    pub fn camera_at(&self, rest: &Document, t: f64) -> Option<(Point, f64, f64)> {
        let rig = self.camera.as_ref()?;
        let num = |p: Prop| self.value(rest, rig.node, &p, t).and_then(|v| v.number()).unwrap_or(p.rest());
        let mid = Point::new((rig.rest[0] + rig.rest[2]) / 2.0, (rig.rest[1] + rig.rest[3]) / 2.0);
        let c = Point::new(mid.x + num(Prop::X), mid.y + num(Prop::Y));
        let scale = num(Prop::Scale) * num(Prop::ScaleX).max(1e-6).min(num(Prop::ScaleY).max(1e-6));
        Some((c, 1.0 / scale.abs().max(1e-3), num(Prop::Rotation)))
    }

    /// `posed` (this animation's frame at `t` of `rest`) as the document camera shows it: every object moved by the
    /// view for its depth, or its group's (attached ones left as drawn, ones the camera has passed hidden). Nothing
    /// changes without a camera.
    pub fn through_camera(&self, rest: &Document, posed: &mut Document, t: f64) {
        let Some(rig) = self.camera.as_ref() else { return };
        let Some((c, z, turn)) = self.camera_at(rest, t) else { return };
        let stage = rig.view(c, z, turn, 0.0);
        let special: Vec<NodeId> = rig.depths.iter().map(|d| d.0).chain(rig.attached.iter().copied()).chain([rig.node]).collect();
        // an object with its own depth (or attached) moves by its own view, whole; a group holding one is opened so
        // that each part moves by its own; everything else by the page's view
        fn holds(n: &crate::Node, special: &[NodeId]) -> bool {
            n.children().is_some_and(|c| c.iter().any(|k| special.contains(&k.id) || holds(k, special)))
        }
        fn place(
            n: &mut std::sync::Arc<crate::Node>,
            rig: &CameraRig,
            special: &[NodeId],
            stage: Option<Affine>,
            view: &dyn Fn(f64) -> Option<Affine>,
        ) {
            if n.id == rig.node {
                // the frame itself is what the view fills: not shown through it
                std::sync::Arc::make_mut(n).visible = false;
                return;
            }
            if rig.attached.contains(&n.id) {
                return;
            }
            let own = rig.depths.iter().find(|d| d.0 == n.id).map(|d| view(d.1));
            if own.is_none() && holds(n, special) {
                if let Some(children) = std::sync::Arc::make_mut(n).children_mut() {
                    for k in children.iter_mut() {
                        place(k, rig, special, stage, view);
                    }
                }
                return;
            }
            let node = std::sync::Arc::make_mut(n);
            match own.unwrap_or(stage) {
                Some(a) if a != Affine::IDENTITY => node.transform(a, true),
                Some(_) => {}
                None => node.visible = false,
            }
        }
        let view = |d: f64| rig.view(c, z, turn, d);
        for layer in &mut posed.layers {
            let layer = std::sync::Arc::make_mut(layer);
            let Some(children) = layer.children_mut() else { continue };
            for child in children.iter_mut() {
                place(child, rig, &special, stage, &view);
            }
        }
    }
}

impl Animation {
    /// Auto-key: `node` was edited at time `t` in the document posed there (`before` → `after`, both posed): set the
    /// keys that reproduce the edit: a move (of its oriented box's centre), a turn (of its bounding box's angle), a
    /// scale along its own axes, and new opacity, fill, stroke, stroke width and live-effect numbers. → how many keys.
    pub fn record(&mut self, before: &Document, after: &Document, node: NodeId, t: f64) -> usize {
        let (Some(b), Some(a)) = (before.node(node), after.node(node)) else { return 0 };
        let (Some(ob), Some(oa)) = (before.oriented_bounds(&[node], false), after.oriented_bounds(&[node], false)) else { return 0 };
        let mut n = 0;
        let mut set = |me: &mut Animation, p: Prop, v: AnimValue| {
            me.track_mut(node, &p).set(t, v, None);
            n += 1;
        };
        let (cb, ca) = (ob.to_doc() * ob.rect.center(), oa.to_doc() * oa.rect.center());
        let d = ca - cb;
        if d.x.abs() > 1e-6 {
            let x = self.number_at(node, &Prop::X, t) + d.x;
            set(self, Prop::X, AnimValue::Number(x));
        }
        if d.y.abs() > 1e-6 {
            let y = self.number_at(node, &Prop::Y, t) + d.y;
            set(self, Prop::Y, AnimValue::Number(y));
        }
        let turn = splinx_geom::normalize_deg(a.bbox_angle - b.bbox_angle);
        if turn.abs() > 1e-4 {
            let r = self.number_at(node, &Prop::Rotation, t) + turn;
            set(self, Prop::Rotation, AnimValue::Number(r));
        }
        let ratio = |new: f64, old: f64| if old.abs() > 1e-9 { new / old } else { 1.0 };
        let (rx, ry) = (ratio(oa.rect.width(), ob.rect.width()), ratio(oa.rect.height(), ob.rect.height()));
        if (rx - 1.0).abs() > 1e-4 || (ry - 1.0).abs() > 1e-4 {
            if (rx - ry).abs() < 1e-3 {
                let s = self.number_at(node, &Prop::Scale, t) * rx;
                set(self, Prop::Scale, AnimValue::Number(s));
            } else {
                let (sx, sy) = (self.number_at(node, &Prop::ScaleX, t) * rx, self.number_at(node, &Prop::ScaleY, t) * ry);
                set(self, Prop::ScaleX, AnimValue::Number(sx));
                set(self, Prop::ScaleY, AnimValue::Number(sy));
            }
        }
        if (a.opacity - b.opacity).abs() > 1e-4 {
            set(self, Prop::Opacity, AnimValue::Number(f64::from(a.opacity)));
        }
        let fill = |n: &crate::Node| n.appearance.fill().and_then(|f| f.paint.color());
        if let Some(c) = fill(a).filter(|c| Some(*c) != fill(b)) {
            set(self, Prop::Fill, AnimValue::Color(c));
        }
        let stroke = |n: &crate::Node| n.appearance.stroke().and_then(|s| s.paint.color());
        if let Some(c) = stroke(a).filter(|c| Some(*c) != stroke(b)) {
            set(self, Prop::Stroke, AnimValue::Color(c));
        }
        // a stroke that only scaled with the object isn't a new width
        if let (Some(wa), Some(wb)) = (a.appearance.stroke().map(|s| s.width), b.appearance.stroke().map(|s| s.width)) {
            let scaled = wb * (rx * ry).abs().sqrt();
            if (wa - scaled).abs() > 1e-4 && (wa - wb).abs() > 1e-4 {
                set(self, Prop::StrokeWidth, AnimValue::Number(wa));
            }
        }
        // retyped text becomes a text key (it holds until the next)
        if let (crate::NodeKind::Text(ta), crate::NodeKind::Text(tb)) = (&a.kind, &b.kind)
            && ta.plain_text() != tb.plain_text()
        {
            set(self, Prop::Text, AnimValue::Text(ta.plain_text()));
            for k in self.track_mut(node, &Prop::Text).keys.iter_mut() {
                k.ease = Ease::Hold;
            }
        }
        if let (crate::NodeKind::Repeat(ra), crate::NodeKind::Repeat(rb)) = (&a.kind, &b.kind)
            && std::mem::discriminant(&ra.kind) == std::mem::discriminant(&rb.kind)
        {
            for name in ra.kind.params().iter().chain(&["startOpacity", "endOpacity"]) {
                if let (Some(va), Some(vb)) = (ra.param(name), rb.param(name))
                    && (va - vb).abs() > 1e-9
                {
                    set(self, Prop::Repeat { param: (*name).to_string() }, AnimValue::Number(va));
                }
            }
        }
        for ea in a.appearance.effects.iter().filter(|e| e.visible) {
            let Some(eb) = b.appearance.effects.iter().find(|e| e.visible && e.id == ea.id) else { continue };
            for (path, v) in numbers(&ea.params) {
                if eb.params.pointer(&path).and_then(serde_json::Value::as_f64) != Some(v) {
                    set(self, Prop::Effect { effect: ea.id.clone(), param: path }, AnimValue::Number(v));
                }
            }
        }
        n
    }
}

impl Animation {
    /// Auto-key a reshape: `node`, shape-keyed, was edited at `t` in the document posed there (`after`, posed; `rest`
    /// the rest pose): key its new outline, taken back through its transform at `t` (the transform tracks keep
    /// applying on top of the outline). → how many keys (0 when it has no outline).
    pub fn record_shape(&mut self, rest: &Document, after: &Document, node: NodeId, t: f64) -> usize {
        let Some(mut p) = after.node(node).and_then(shapekeys::shape_of) else { return 0 };
        let a = self.world_transform_at(rest, node, t);
        if a != Affine::IDENTITY {
            p.transform(a.inverse());
        }
        self.track_mut(node, &Prop::Path).set(t, AnimValue::Path(p), None);
        1
    }
}

/// Each object's index path from the top-level layers ([`Document::index_path`]: the first object with an id).
fn index_paths(doc: &Document) -> HashMap<NodeId, Vec<usize>> {
    fn walk(nodes: &[std::sync::Arc<crate::Node>], path: &mut Vec<usize>, out: &mut HashMap<NodeId, Vec<usize>>) {
        for (i, n) in nodes.iter().enumerate() {
            path.push(i);
            out.entry(n.id).or_insert_with(|| path.clone());
            if let Some(ch) = n.children() {
                walk(ch, path, out);
            }
            path.pop();
        }
    }
    let mut out = HashMap::new();
    walk(&doc.layers, &mut vec![], &mut out);
    out
}

/// The id of the object at index `path` of `doc`.
fn node_at(doc: &Document, path: &[usize]) -> Option<NodeId> {
    let (first, rest) = path.split_first()?;
    let mut cur = doc.layers.get(*first)?;
    for &i in rest {
        cur = cur.children()?.get(i)?;
    }
    Some(cur.id)
}

/// The object at index `path` of `doc` for changing ([`Document::node_mut`]).
fn node_at_mut<'d>(doc: &'d mut Document, path: &[usize]) -> Option<&'d mut crate::Node> {
    let (first, rest) = path.split_first()?;
    let mut cur = doc.layers.get_mut(*first)?;
    for &i in rest {
        cur = std::sync::Arc::make_mut(cur).children_mut()?.get_mut(i)?;
    }
    Some(std::sync::Arc::make_mut(cur))
}

/// What `node`'s `prop` is as drawn in `doc`, without keys or expressions: the transform offsets at rest, its opacity
/// (0–1), fill, stroke, stroke width or live-effect parameter.
pub fn rest_value(doc: &Document, node: NodeId, prop: &Prop) -> Option<AnimValue> {
    rest_value_of(doc, doc.node(node)?, prop)
}

/// [`rest_value`] of object `n` of `doc`.
fn rest_value_of(doc: &Document, n: &crate::Node, prop: &Prop) -> Option<AnimValue> {
    Some(match prop {
        p if p.is_transform() => AnimValue::Number(p.rest()),
        Prop::Opacity => AnimValue::Number(f64::from(n.opacity)),
        Prop::Fill => AnimValue::Color(n.appearance.fill().and_then(|f| f.paint.color()).unwrap_or(Color::rgb(0.0, 0.0, 0.0))),
        Prop::Stroke => AnimValue::Color(n.appearance.stroke().and_then(|s| s.paint.color()).unwrap_or(Color::rgb(0.0, 0.0, 0.0))),
        Prop::StrokeWidth => AnimValue::Number(n.appearance.stroke().map_or(0.0, |s| s.width)),
        Prop::Z => AnimValue::Number(n.place3d.map_or(0.0, |p| p.z)),
        Prop::AnchorX => AnimValue::Number(n.anchor.map_or(0.0, |a| a[0])),
        Prop::AnchorY => AnimValue::Number(n.anchor.map_or(0.0, |a| a[1])),
        Prop::Path => AnimValue::Path(shapekeys::shape_of(n)?),
        Prop::MaskPath => AnimValue::Path(shapekeys::mask_shape_of(n)?),
        Prop::Text => match &n.kind {
            crate::NodeKind::Text(t) => AnimValue::Text(t.plain_text()),
            _ => return None,
        },
        Prop::Latex => AnimValue::Text(n.equation.as_ref()?.latex.clone()),
        Prop::Effect { effect, param } => {
            let e = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == *effect)?;
            AnimValue::Number(e.params.pointer(param).and_then(serde_json::Value::as_f64).unwrap_or(0.0))
        }
        Prop::Repeat { param } => match &n.kind {
            crate::NodeKind::Repeat(spec) => AnimValue::Number(spec.param(param)?),
            _ => return None,
        },
        // a clip instance's control: its own value, else the clip's default
        Prop::Control { name } => crate::clips::instance_value(doc, n, name)?,
        Prop::DashOffset => AnimValue::Number(n.appearance.stroke()?.dash.as_ref()?.offset),
        Prop::Dash { index } => AnimValue::Number(*n.appearance.stroke()?.dash.as_ref()?.pattern.get(*index)?),
        Prop::GradientAngle => {
            let g = fill_gradient(n)?;
            AnimValue::Number(g.geom.map_or(g.angle, |geom| geom.angle_deg()))
        }
        Prop::GradientStop { index } => AnimValue::Number(f64::from(fill_gradient(n)?.gradient.stops.get(*index)?.offset) * 100.0),
        Prop::GradientColor { index } => AnimValue::Color(fill_gradient(n)?.gradient.stops.get(*index)?.color),
        Prop::EffectColor { effect, param } => {
            let e = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == *effect)?;
            AnimValue::Color(Color::from_hex(e.params.pointer(param)?.as_str()?)?)
        }
        Prop::PathStart => match (&n.kind, &n.on_path) {
            (crate::NodeKind::Text(t), _) => match &t.kind {
                crate::text::TextKind::OnPath { start, .. } => AnimValue::Number(start * 100.0),
                _ => return None,
            },
            (_, Some(op)) => AnimValue::Number(op.start),
            _ => return None,
        },
        _ => return None,
    })
}

/// The gradient of `n`'s fill, when it is one.
fn fill_gradient(n: &crate::Node) -> Option<&splinx_color::GradientPaint> {
    match &n.appearance.fill()?.paint {
        Paint::Gradient(g) => Some(g),
        _ => None,
    }
}

/// Set the dash, gradient, effect-colour and path-start numbers and colours of `node` (in `n`) at `t`.
fn apply_paint_props(anim: &Animation, ev: &Evaluator, node: NodeId, n: &mut crate::Node, t: f64) {
    for tr in ev.tracks_of(node).iter().map(|&i| &anim.tracks[i]).filter(|tr| !tr.keys.is_empty() || tr.expr.is_some()) {
        let num = || ev.number(node, &tr.prop, t);
        let col = || ev.color(node, &tr.prop, t);
        match &tr.prop {
            Prop::DashOffset => {
                if let Some(d) = n.appearance.stroke_mut().and_then(|s| s.dash.as_mut()) {
                    d.offset = num();
                }
            }
            Prop::Dash { index } => {
                if let Some(v) = n.appearance.stroke_mut().and_then(|s| s.dash.as_mut()).and_then(|d| d.pattern.get_mut(*index)) {
                    *v = num().max(0.0);
                }
            }
            Prop::GradientAngle | Prop::GradientStop { .. } | Prop::GradientColor { .. } => {
                let Some(f) = n.appearance.fill_mut() else { continue };
                let Paint::Gradient(g) = &mut f.paint else { continue };
                match &tr.prop {
                    Prop::GradientAngle => {
                        let a = num();
                        match g.geom.as_mut() {
                            // turned about its middle (a linear gradient's) or its centre
                            Some(geom) => {
                                let pivot =
                                    if g.gradient.kind == splinx_color::GradientKind::Linear { geom.start.midpoint(geom.end) } else { geom.start };
                                let turn = Affine::rotate_about(-(a - geom.angle_deg()).to_radians(), pivot);
                                geom.start = turn * geom.start;
                                geom.end = turn * geom.end;
                                geom.focal = geom.focal.map(|p| turn * p);
                            }
                            None => g.angle = a,
                        }
                    }
                    Prop::GradientStop { index } => {
                        if let Some(st) = g.gradient.stops.get_mut(*index) {
                            st.offset = (num() / 100.0).clamp(0.0, 1.0) as f32;
                        }
                    }
                    Prop::GradientColor { index } => {
                        if let (Some(st), Some(c)) = (g.gradient.stops.get_mut(*index), col()) {
                            st.color = c;
                            st.swatch = None;
                        }
                    }
                    _ => {}
                }
            }
            Prop::EffectColor { effect, param } => {
                if let (Some(e), Some(c)) = (n.appearance.effects.iter_mut().rev().find(|e| e.visible && e.id == *effect), col()) {
                    set_pointer_value(&mut e.params, param, serde_json::json!(c.to_hex()));
                }
            }
            Prop::PathStart => {
                let v = num();
                if let crate::NodeKind::Text(tx) = &mut n.kind
                    && let crate::text::TextKind::OnPath { start, .. } = &mut tx.kind
                {
                    *start = (v / 100.0).clamp(0.0, 1.0);
                } else if let Some(op) = n.on_path.as_mut() {
                    op.start = v;
                    crate::onpath::place(n);
                }
            }
            _ => {}
        }
    }
}

/// A number property in the units expressions use: opacity in percent (0–100), as every command speaks it.
fn to_expr_units(prop: &Prop, v: f64) -> f64 {
    if *prop == Prop::Opacity { v * 100.0 } else { v }
}

fn from_expr_units(prop: &Prop, v: f64) -> f64 {
    if *prop == Prop::Opacity { v / 100.0 } else { v }
}

/// Evaluates number properties (keys, then expression) for one document, compiling each expression once.
struct Evaluator<'a> {
    anim: &'a Animation,
    doc: &'a Document,
    /// Per track: not yet compiled, or the program (none when it doesn't compile).
    programs: RefCell<Vec<Option<Option<Rc<Program>>>>>,
    /// Per colour track: not yet compiled, or its colour expression (none when it doesn't compile).
    colors: RefCell<Vec<Option<Option<Rc<crate::colorexpr::ColorExpr>>>>>,
    depth: Cell<u32>,
    /// How many followed paths deep the transform being worked out is.
    follow_depth: Cell<u32>,
    /// The followed paths measured so far.
    routes: RefCell<Vec<(NodeId, Option<Rc<crate::follow::Route>>)>>,
    /// The last motion-path point worked out: (object, time, its point when its path bends).
    spatial: Cell<Option<(NodeId, f64, Option<Point>)>>,
    /// Each object's tracks (indices into the animation's), gathered on first use: a frame looks a track up for every
    /// property of every animated object, and a long document has thousands of both.
    by_node: std::cell::OnceCell<HashMap<NodeId, Vec<usize>>>,
    /// The rest pose's objects by id (the first one with an id, as [`Document::node`] finds it), gathered on first use.
    nodes: std::cell::OnceCell<HashMap<NodeId, &'a crate::Node>>,
}

impl<'a> Evaluator<'a> {
    fn new(anim: &'a Animation, doc: &'a Document) -> Self {
        Self {
            anim,
            doc,
            programs: RefCell::new(vec![None; anim.tracks.len()]),
            colors: RefCell::new((0..anim.tracks.len()).map(|_| None).collect()),
            depth: Cell::new(0),
            follow_depth: Cell::new(0),
            routes: RefCell::new(vec![]),
            spatial: Cell::new(None),
            by_node: std::cell::OnceCell::new(),
            nodes: std::cell::OnceCell::new(),
        }
    }

    /// The indices of `node`'s tracks.
    fn tracks_of(&self, node: NodeId) -> &[usize] {
        let by = self.by_node.get_or_init(|| {
            let mut m: HashMap<NodeId, Vec<usize>> = HashMap::new();
            for (i, tr) in self.anim.tracks.iter().enumerate() {
                m.entry(tr.node).or_default().push(i);
            }
            m
        });
        by.get(&node).map_or(&[], Vec::as_slice)
    }

    /// The index of `node`'s `prop` track ([`Animation::track`]).
    fn track_index(&self, node: NodeId, prop: &Prop) -> Option<usize> {
        self.tracks_of(node).iter().copied().find(|&i| self.anim.tracks[i].prop == *prop)
    }

    /// `node`'s `prop` track ([`Animation::track`]).
    fn track(&self, node: NodeId, prop: &Prop) -> Option<&'a Track> {
        self.track_index(node, prop).map(|i| &self.anim.tracks[i])
    }

    /// Object `id` of the rest pose ([`Document::node`]).
    fn node(&self, id: NodeId) -> Option<&'a crate::Node> {
        fn gather<'a>(nodes: &'a [std::sync::Arc<crate::Node>], m: &mut HashMap<NodeId, &'a crate::Node>) {
            for n in nodes {
                m.entry(n.id).or_insert(n);
                if let Some(ch) = n.children() {
                    gather(ch, m);
                }
            }
        }
        let doc = self.doc;
        self.nodes
            .get_or_init(|| {
                let mut m = HashMap::new();
                gather(&doc.layers, &mut m);
                m
            })
            .get(&id)
            .copied()
    }

    /// [`rest_value`] through the index.
    fn rest(&self, node: NodeId, prop: &Prop) -> Option<AnimValue> {
        rest_value_of(self.doc, self.node(node)?, prop)
    }

    /// The path `path` measured for travel, once per evaluator however many objects follow it.
    fn route(&self, path: NodeId) -> Option<Rc<crate::follow::Route>> {
        if let Some((_, r)) = self.routes.borrow().iter().find(|(p, _)| *p == path) {
            return r.clone();
        }
        let r = match self.node(path).map(|n| &n.kind) {
            Some(crate::NodeKind::Path { path: data, .. }) => crate::follow::Route::new(data).map(Rc::new),
            _ => None,
        };
        self.routes.borrow_mut().push((path, r.clone()));
        r
    }

    /// The keyed value (or the value as drawn) at `t`, document units.
    fn keyed(&self, track: Option<&Track>, node: NodeId, prop: &Prop, t: f64) -> f64 {
        if matches!(prop, Prop::X | Prop::Y) && (self.track_index(node, &Prop::X).is_some() || self.track_index(node, &Prop::Y).is_some()) {
            // x and y of one moment come from one point on the path: worked out once for both
            let hit = self.spatial.get().filter(|(n, at, _)| *n == node && *at == t).map(|c| c.2);
            let p = hit.unwrap_or_else(|| {
                let p = self.anim.path_position(node, t);
                self.spatial.set(Some((node, t, p)));
                p
            });
            if let Some(p) = p {
                return if *prop == Prop::X { p.x } else { p.y };
            }
        }
        track.and_then(|tr| tr.at(t)).or_else(|| self.rest(node, prop)).and_then(|v| v.number()).unwrap_or(prop.rest())
    }

    fn program(&self, i: usize) -> Option<Rc<Program>> {
        let src = self.anim.tracks[i].expr.as_deref()?;
        let mut cache = self.programs.borrow_mut();
        cache[i].get_or_insert_with(|| Program::compile(src).ok().map(Rc::new)).clone()
    }

    /// `node`'s colour `prop` at `t`: its keys, then its colour expression ([`crate::colorexpr`]) when it has one that
    /// compiles (`value` in it being the keyed colour, or the colour as drawn); `None` with neither.
    fn color(&self, node: NodeId, prop: &Prop, t: f64) -> Option<Color> {
        let i = self.track_index(node, prop)?;
        let track = &self.anim.tracks[i];
        let keyed = track.at(t).and_then(|v| v.color());
        let Some(src) = track.expr.as_deref() else { return keyed };
        let value = keyed.or_else(|| self.rest(node, prop).and_then(|v| v.color())).unwrap_or(Color::rgb(0.0, 0.0, 0.0));
        let program = {
            let mut cache = self.colors.borrow_mut();
            cache[i].get_or_insert_with(|| crate::colorexpr::ColorExpr::compile(src).ok().map(Rc::new)).clone()
        };
        let Some(program) = program else { return Some(value) };
        if self.depth.get() >= MAX_EXPR_DEPTH {
            return Some(value);
        }
        self.depth.set(self.depth.get() + 1);
        let host = Reader { ev: self, node, prop, track: Some(track) };
        let m = expr::Moment { t, value: 0.0, fps: self.anim.fps, duration: self.anim.duration };
        let out = program.eval(&m, &host, value);
        self.depth.set(self.depth.get() - 1);
        Some(out.unwrap_or(value))
    }

    /// `node`'s text at `t` from its text expression ([`crate::textexpr`]), when it has one that compiles.
    fn text(&self, node: NodeId, t: f64) -> Option<String> {
        let i = self.track_index(node, &Prop::Text)?;
        let track = &self.anim.tracks[i];
        let template = crate::textexpr::Template::compile(track.expr.as_deref()?).ok()?;
        let keyed = track.at(t).or_else(|| self.rest(node, &Prop::Text));
        let value = match keyed {
            Some(AnimValue::Text(s)) => crate::textexpr::leading_number(&s),
            _ => 0.0,
        };
        if self.depth.get() >= MAX_EXPR_DEPTH {
            return None;
        }
        self.depth.set(self.depth.get() + 1);
        let host = Reader { ev: self, node, prop: &Prop::Text, track: Some(track) };
        let m = expr::Moment { t, value, fps: self.anim.fps, duration: self.anim.duration };
        let out = template.render(&mut |p| p.eval(&m, &host));
        self.depth.set(self.depth.get() - 1);
        Some(out)
    }

    /// `node`'s `prop` at `t`, document units.
    fn number(&self, node: NodeId, prop: &Prop, t: f64) -> f64 {
        let i = self.track_index(node, prop);
        let track = i.map(|i| &self.anim.tracks[i]);
        let keyed = self.keyed(track, node, prop, t);
        let Some(program) = i.and_then(|i| self.program(i)) else { return keyed };
        if self.depth.get() >= MAX_EXPR_DEPTH {
            return keyed;
        }
        self.depth.set(self.depth.get() + 1);
        let host = Reader { ev: self, node, prop, track };
        let m = expr::Moment { t, value: to_expr_units(prop, keyed), fps: self.anim.fps, duration: self.anim.duration };
        let out = program.eval(&m, &host);
        self.depth.set(self.depth.get() - 1);
        out.map_or(keyed, |v| from_expr_units(prop, v))
    }
}

/// What one property's expression reads.
struct Reader<'e, 'a> {
    ev: &'e Evaluator<'a>,
    node: NodeId,
    prop: &'e Prop,
    track: Option<&'a Track>,
}

impl expr::Host for Reader<'_, '_> {
    fn read(&self, r: &expr::Ref, t: f64) -> f64 {
        let node = r.node.map_or(self.node, NodeId);
        let Some(prop) = Prop::parse(&r.prop) else { return f64::NAN };
        if self.ev.node(node).is_none() {
            return f64::NAN;
        }
        to_expr_units(&prop, self.ev.number(node, &prop, t))
    }

    fn keyed(&self, t: f64) -> f64 {
        to_expr_units(self.prop, self.ev.keyed(self.track, self.node, self.prop, t))
    }

    fn key_span(&self) -> Option<(f64, f64)> {
        let keys = &self.track?.keys;
        Some((keys.first()?.t, keys.last()?.t))
    }

    fn marker(&self, name: &str, n: u32) -> Option<f64> {
        self.ev.anim.marker(name, n).map(|m| m.t)
    }

    fn marker_case(&self, name: &str, n: u32) -> Option<f64> {
        self.ev.anim.marker_case(name, n).map(|m| m.t)
    }

    fn amp(&self, track: &str, t: f64, smooth: f64) -> Option<f64> {
        self.ev.anim.levels.iter().find(|l| l.track == track).map(|l| l.smoothed(t, smooth))
    }

    fn seed(&self) -> u64 {
        let name = self.prop.name();
        expr::mix(&[self.node.0, name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))])
    }
}

/// The numbers in `v` (top level and one level down) by JSON pointer.
fn numbers(v: &serde_json::Value) -> Vec<(String, f64)> {
    let mut out = vec![];
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            if let Some(n) = x.as_f64() {
                out.push((format!("/{k}"), n));
            } else if let Some(inner) = x.as_object() {
                for (k2, x2) in inner {
                    if let Some(n) = x2.as_f64() {
                        out.push((format!("/{k}/{k2}"), n));
                    }
                }
            }
        }
    }
    out
}

/// Set the number at JSON pointer `ptr` in `v`, making objects on the way.
/// Set the value at JSON pointer `ptr` in `v` (made objects on the way).
fn set_pointer_value(v: &mut serde_json::Value, ptr: &str, x: serde_json::Value) {
    let mut cur = v;
    let parts: Vec<&str> = ptr.trim_start_matches('/').split('/').filter(|p| !p.is_empty()).collect();
    for (i, p) in parts.iter().enumerate() {
        // an item of a list (a puppet's pins): by its index
        if let Some(k) = cur.as_array().and_then(|a| p.parse::<usize>().ok().filter(|k| *k < a.len())) {
            let item = cur;
            if i + 1 == parts.len() {
                item[k] = x;
                return;
            }
            cur = &mut item[k];
            continue;
        }
        if !cur.is_object() {
            *cur = serde_json::json!({});
        }
        let Some(o) = cur.as_object_mut() else { return };
        if i + 1 == parts.len() {
            o.insert((*p).to_string(), x);
            return;
        }
        cur = o.entry((*p).to_string()).or_insert_with(|| serde_json::json!({}));
    }
}

fn set_pointer(v: &mut serde_json::Value, ptr: &str, x: f64) {
    let mut cur = v;
    let parts: Vec<&str> = ptr.trim_start_matches('/').split('/').filter(|p| !p.is_empty()).collect();
    for (i, p) in parts.iter().enumerate() {
        // an item of a list (a puppet's pins): by its index
        if let Some(k) = cur.as_array().and_then(|a| p.parse::<usize>().ok().filter(|k| *k < a.len())) {
            let item = cur;
            if i + 1 == parts.len() {
                item[k] = serde_json::json!(x);
                return;
            }
            cur = &mut item[k];
            continue;
        }
        if !cur.is_object() {
            *cur = serde_json::json!({});
        }
        let Some(o) = cur.as_object_mut() else { return };
        if i + 1 == parts.len() {
            o.insert((*p).to_string(), serde_json::json!(x));
            return;
        }
        cur = o.entry((*p).to_string()).or_insert_with(|| serde_json::json!({}));
    }
}

#[cfg(test)]
mod tests {
    /// An effect number inside a list (a puppet pin's offset) is set in place: the list stays a list.
    #[test]
    fn effect_pointers_reach_into_lists() {
        let mut v = serde_json::json!({"pins": [{"x": 0.1, "dx": 0.0}, {"x": 0.9, "dx": 0.0}]});
        super::set_pointer(&mut v, "/pins/1/dx", 12.0);
        assert_eq!(v, serde_json::json!({"pins": [{"x": 0.1, "dx": 0.0}, {"x": 0.9, "dx": 12.0}]}));
        super::set_pointer(&mut v, "/fog/time", 2.0);
        assert_eq!(v["fog"]["time"], 2.0);
    }

    /// Levels measured from samples: louder stretches higher, the loudest 1; read between stretch centres.
    #[test]
    fn sound_levels_are_relative_to_the_loudest_stretch() {
        // 0.1 s of silence, 0.1 s at half amplitude, 0.1 s at full, at 1 kHz sampling and 10 levels a second
        let mono: Vec<f32> = (0..300)
            .map(|i| {
                if i < 100 {
                    0.0
                } else if i < 200 {
                    0.5
                } else {
                    1.0
                }
            })
            .collect();
        let l = super::SoundLevels::measure("voice", &mono, 1000, 10.0);
        assert_eq!(l.levels, vec![0, 128, 255]);
        assert!((l.at(0.25) - 1.0).abs() < 1e-9 && (l.at(0.2) - (128.0 + 255.0) / 510.0).abs() < 1e-9);
        assert_eq!(l.at(-1.0), 0.0);
        assert!(l.smoothed(0.25, 0.1) < l.at(0.25), "averaged with the quieter stretch before");
    }

    /// The physical eases start at 0 and end exactly at 1; Back and Elastic pass 1, Bounce never does, a spring with
    /// little damping overshoots and a critically damped one doesn't; their names read back as themselves.
    #[test]
    fn physical_eases_end_on_the_value_and_overshoot_as_named() {
        use super::Ease;
        let all = [
            Ease::Back(super::BACK),
            Ease::Elastic { amplitude: 1.0, period: 0.3 },
            Ease::Bounce,
            Ease::Spring { stiffness: 100.0, damping: 10.0 },
            Ease::Spring { stiffness: 100.0, damping: 20.0 },
        ];
        for e in all {
            assert!(e.at(0.0).abs() < 1e-9 && (e.at(1.0) - 1.0).abs() < 1e-9, "{e:?}");
            let peak = (0..=1000).map(|k| e.at(f64::from(k) / 1000.0)).fold(f64::MIN, f64::max);
            assert_eq!(peak > 1.0 + 1e-6, e.overshoots(), "{e:?} peaks at {peak}");
            assert_eq!(Ease::parse(&e.name()), Some(e), "{}", e.name());
        }
        // Back's classic overshoot: about 10 %
        let back = (0..=1000).map(|k| Ease::Back(super::BACK).at(f64::from(k) / 1000.0)).fold(f64::MIN, f64::max);
        assert!((back - 1.1).abs() < 0.003, "{back}");
        // Bounce touches the value at each landing: 1/2.75, 2/2.75, 2.5/2.75
        for x in [1.0 / 2.75, 2.0 / 2.75, 2.5 / 2.75] {
            assert!((Ease::Bounce.at(x) - 1.0).abs() < 1e-9, "{x}");
        }
        assert_eq!(Ease::parse("spring(200, 5)"), Some(Ease::Spring { stiffness: 200.0, damping: 5.0 }));
        assert!(Ease::parse("spring(1)").is_none());
        // saved and read back
        let j = serde_json::to_string(&Ease::Elastic { amplitude: 1.5, period: 0.4 }).unwrap();
        assert_eq!(serde_json::from_str::<Ease>(&j).unwrap(), Ease::Elastic { amplitude: 1.5, period: 0.4 });
    }

    use super::*;
    use crate::{Appearance, Node};
    use splinx_geom::shapes;

    fn doc_with_square() -> (Document, NodeId) {
        let mut d = Document::new(200.0, 200.0);
        let layer = d.layers[0].id;
        let id = d.alloc_id();
        let look = Appearance::basic(Paint::solid(Color::rgb(1.0, 0.0, 0.0)), Paint::solid(Color::rgb(0.0, 0.0, 0.0)), 1.0);
        let square = Node::path(id, shapes::rectangle(kurbo::Rect::new(40.0, 40.0, 80.0, 80.0)), look);
        d.insert(Some(layer), usize::MAX, square).unwrap();
        (d, id)
    }

    #[test]
    fn eases_start_and_end_where_they_should() {
        for e in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Bezier([0.25, 0.1, 0.25, 1.0])] {
            assert!(e.at(0.0).abs() < 1e-6 && (e.at(1.0) - 1.0).abs() < 1e-6, "{e:?}");
        }
        assert_eq!(Ease::Hold.at(0.99), 0.0);
        assert!((Ease::Smooth.at(0.5) - 0.5).abs() < 1e-9);
        assert!(Ease::In.at(0.5) < 0.2 && Ease::Out.at(0.5) > 0.8);
        // CSS's `ease` is fast early: at a quarter of the time it is ~41 % of the way
        let e = Ease::parse("cubic-bezier(0.25, 0.1, 0.25, 1)").unwrap();
        assert!((e.at(0.25) - 0.4094).abs() < 2e-3, "{}", e.at(0.25));
    }

    #[test]
    fn a_track_holds_before_and_after_and_moves_between() {
        let mut tr = Track { node: NodeId(1), prop: Prop::X, keys: vec![], expr: None, morph: None };
        tr.set(2.0, AnimValue::Number(100.0), Some(Ease::Linear));
        tr.set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        assert_eq!(tr.keys[0].t, 0.0, "kept in time order");
        assert_eq!(tr.at(-1.0), Some(AnimValue::Number(0.0)));
        assert_eq!(tr.at(1.0), Some(AnimValue::Number(50.0)));
        assert_eq!(tr.at(5.0), Some(AnimValue::Number(100.0)));
        // a key at the same time replaces the old one
        tr.set(2.0, AnimValue::Number(80.0), None);
        assert_eq!(tr.keys.len(), 2);
        assert_eq!(tr.at(2.0), Some(AnimValue::Number(80.0)));
    }

    #[test]
    fn a_frame_moves_turns_and_fades_the_object_and_leaves_the_rest_pose() {
        let (doc, id) = doc_with_square();
        let mut a = Animation { duration: 2.0, ..Default::default() };
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::X).set(2.0, AnimValue::Number(100.0), None);
        a.track_mut(id, &Prop::Rotation).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::Rotation).set(2.0, AnimValue::Number(90.0), None);
        a.track_mut(id, &Prop::Opacity).set(2.0, AnimValue::Number(0.25), None);
        let f = a.frame(&doc, 1.0);
        let b = f.node(id).unwrap().geometric_bounds().unwrap();
        // moved 50 pt right; at 45 degrees the 40 pt square's box is 40·√2 wide, still centred on its moved centre
        assert!((b.center().x - 110.0).abs() < 1e-6 && (b.center().y - 60.0).abs() < 1e-6, "{b:?}");
        assert!((b.width() - 40.0 * 2f64.sqrt()).abs() < 1e-6, "{b:?}");
        assert_eq!(f.node(id).unwrap().opacity, 0.25);
        // the document itself is untouched
        assert_eq!(doc.node(id).unwrap().geometric_bounds().unwrap().center().x, 60.0);
    }

    #[test]
    fn colours_pass_through_oklab_and_effect_params_animate() {
        let (mut doc, id) = doc_with_square();
        let n = doc.node_mut(id).unwrap();
        n.appearance.effects.push(crate::Effect {
            id: "threeD.extrude".into(),
            visible: true,
            params: serde_json::json!({"rotateY": 0, "fog": {"smoke": "plume"}}),
        });
        let mut a = Animation::default();
        let (red, blue) = (Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 0.0, 1.0));
        a.track_mut(id, &Prop::Fill).set(0.0, AnimValue::Color(red), Some(Ease::Linear));
        a.track_mut(id, &Prop::Fill).set(1.0, AnimValue::Color(blue), None);
        let smoke = Prop::parse("effect:threeD.extrude:fog.smokeTime").unwrap();
        assert_eq!(smoke, Prop::Effect { effect: "threeD.extrude".into(), param: "/fog/smokeTime".into() });
        a.track_mut(id, &smoke).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &smoke).set(4.0, AnimValue::Number(8.0), None);
        let f = a.frame(&doc, 0.5);
        let n = f.node(id).unwrap();
        let mid = n.appearance.fill().unwrap().paint.color().unwrap().to_rgb();
        // OKLab's middle of red and blue is a clear purple, brighter than RGB's dark (0.5, 0, 0.5)
        assert!(mid[0] > 0.5 && mid[2] > 0.6 && mid[1] > 0.2 && mid[1] < 0.4, "{mid:?}");
        assert_eq!(n.appearance.effects[0].params["fog"]["smokeTime"], serde_json::json!(1.0));
        assert_eq!(n.appearance.effects[0].params["fog"]["smoke"], "plume");
    }

    #[test]
    fn an_edit_at_a_time_becomes_the_keys_that_reproduce_it() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(20.0), None);
        // posed at t = 1 (moved 20 right); the user then moves it 30 more, turns it 45° and scales it 2×
        let before = a.frame(&doc, 1.0);
        let mut after = before.clone();
        let c = after.node(id).unwrap().geometric_bounds().unwrap().center().to_vec2();
        let edit = Affine::translate(Vec2::new(30.0, -10.0))
            * Affine::translate(c)
            * Affine::rotate(-45f64.to_radians())
            * Affine::scale(2.0)
            * Affine::translate(-c);
        after.node_mut(id).unwrap().transform(edit, true);
        after.node_mut(id).unwrap().opacity = 0.5;
        let n = a.record(&before, &after, id, 1.0);
        assert_eq!(n, 5, "x, y, rotation, scale, opacity");
        assert!((a.number_at(id, &Prop::X, 1.0) - 50.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Y, 1.0) + 10.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Rotation, 1.0) - 45.0).abs() < 1e-6);
        assert!((a.number_at(id, &Prop::Scale, 1.0) - 2.0).abs() < 1e-6);
        assert_eq!(a.track(id, &Prop::StrokeWidth), None, "the stroke only scaled with it");
        // the frame at t = 1 is now where the user left it
        let f = a.frame(&doc, 1.0);
        let (got, want) = (f.node(id).unwrap().geometric_bounds().unwrap(), after.node(id).unwrap().geometric_bounds().unwrap());
        assert!((got.center() - want.center()).hypot() < 1e-6 && (got.width() - want.width()).abs() < 1e-6, "{got:?} vs {want:?}");
    }

    #[test]
    fn expressions_compute_values_from_time_keys_and_other_objects() {
        let (mut doc, id) = doc_with_square();
        let other = doc.alloc_id();
        let layer = doc.layers[0].id;
        let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
        doc.insert(Some(layer), usize::MAX, Node::path(other, shapes::rectangle(kurbo::Rect::new(0.0, 0.0, 10.0, 10.0)), look)).unwrap();
        let mut a = Animation { duration: 4.0, ..Default::default() };
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::X).set(2.0, AnimValue::Number(100.0), None);
        // y follows the other object's x at half the distance; x bobs around its keys; opacity reads in percent
        a.track_mut(other, &Prop::X).expr = Some("t * 10".into());
        a.track_mut(id, &Prop::Y).expr = Some(format!("prop({}, 'x') / 2", other.0));
        a.track_mut(id, &Prop::Opacity).expr = Some("linear(t, 0, 4, 100, 20)".into());
        a.track_mut(id, &Prop::Rotation).expr = Some("loop('cycle')".into());
        a.track_mut(id, &Prop::Rotation).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::Rotation).set(1.0, AnimValue::Number(90.0), None);
        assert_eq!(a.value(&doc, id, &Prop::X, 1.0), Some(AnimValue::Number(50.0)), "no expression: the keys");
        assert_eq!(a.value(&doc, id, &Prop::Y, 3.0), Some(AnimValue::Number(15.0)));
        assert_eq!(a.value(&doc, id, &Prop::Opacity, 2.0), Some(AnimValue::Number(0.6)));
        assert_eq!(a.value(&doc, id, &Prop::Rotation, 1.5), Some(AnimValue::Number(45.0)));
        let f = a.frame(&doc, 3.0);
        let b = f.node(id).unwrap().geometric_bounds().unwrap();
        assert!((b.center().y - 75.0).abs() < 1e-6, "moved down 15: {b:?}");
        assert!((f.node(other).unwrap().geometric_bounds().unwrap().center().x - 35.0).abs() < 1e-6);
        assert!((f.node(id).unwrap().opacity - 0.4).abs() < 1e-6);
        // a bad expression or a missing object keeps the keyed value
        a.track_mut(id, &Prop::X).expr = Some("prop(999, 'x') + 1".into());
        assert_eq!(a.value(&doc, id, &Prop::X, 1.0), Some(AnimValue::Number(50.0)));
        // a track with only an expression survives pruning; one with neither goes
        a.track_mut(other, &Prop::Scale);
        a.prune(&doc);
        assert!(a.track(other, &Prop::X).is_some() && a.track(other, &Prop::Scale).is_none());
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn expressions_reading_each_other_in_a_circle_are_found_and_cut_off() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        let p = Program::compile("prop('y') + 1").unwrap();
        assert_eq!(a.expression_cycle(id, &Prop::X, &p), None);
        a.track_mut(id, &Prop::X).expr = Some("prop('y') + 1".into());
        let q = Program::compile("prop('x') * 2").unwrap();
        let c = a.expression_cycle(id, &Prop::Y, &q).expect("y → x → y");
        assert_eq!(c, format!("y of {0} → x of {0} → y of {0}", id.0));
        assert!(a.expression_cycle(id, &Prop::X, &Program::compile("prop('x')").unwrap()).is_some(), "reads itself");
        // set anyway (an old file): evaluation stops at the depth limit and stays finite
        a.track_mut(id, &Prop::Y).expr = Some("prop('x') * 2".into());
        let v = a.value(&doc, id, &Prop::X, 0.0).unwrap().number().unwrap();
        assert!(v.is_finite());
    }

    /// Type is drawn in its characters' colours: a fill expression on a text object (alone, or with a text
    /// expression that retypes it) paints every run in the frame, as it does a shape's fill.
    #[test]
    fn a_text_s_colour_expression_paints_its_characters() {
        let mut doc = Document::new(200.0, 200.0);
        let layer = doc.layers[0].id;
        let id = doc.alloc_id();
        let cream = Color::from_hex("#F3EEE6").unwrap();
        let hot = Color::from_hex("#FF9C84").unwrap();
        let style = crate::text::CharStyle { fill: Paint::solid(cream), ..Default::default() };
        let mut tx = crate::text::TextObject::point(kurbo::Point::new(20.0, 40.0), "$0", style);
        tx.runs.push(crate::text::TextRun::new(" per month", tx.first_style()));
        doc.insert(Some(layer), usize::MAX, Node::new(id, crate::NodeKind::Text(Box::new(tx)))).unwrap();
        for with_text in [false, true] {
            let mut a = Animation::default();
            a.track_mut(id, &Prop::Fill).expr = Some("mix('#F3EEE6', '#FF9C84', linear(t, 0, 1, 0, 1))".into());
            if with_text {
                a.track_mut(id, &Prop::Text).expr = Some("${t * 1000:,.0f}".into());
            }
            let f = a.frame(&doc, 1.0);
            let crate::NodeKind::Text(drawn) = &f.node(id).unwrap().kind else { panic!("not text") };
            assert!(!drawn.runs.is_empty());
            for run in &drawn.runs {
                assert_eq!(run.style.fill.color().map(|c| c.to_hex()), Some(hot.to_hex()), "text expression {with_text}");
            }
        }
    }

    /// A colour track's expression: the fill turns from its keyed colour to orange on a marker, in OKLab; the stroke
    /// with an expression and no keys starts from the colour as drawn.
    #[test]
    fn colour_expressions_follow_markers_and_start_from_the_keyed_colour() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        a.set_marker(Marker { t: 1.0, name: "wrap".into(), ..Default::default() });
        let blue = Color::from_hex("#3B5BDB").unwrap();
        let orange = Color::from_hex("#E8590C").unwrap();
        a.track_mut(id, &Prop::Fill).set(0.0, AnimValue::Color(blue), None);
        a.track_mut(id, &Prop::Fill).expr = Some("mix(value, '#E8590C', linear(since('wrap'), 0, 0.5, 0, 1))".into());
        let fill = |a: &Animation, t: f64| a.value(&doc, id, &Prop::Fill, t).and_then(|v| v.color()).unwrap().to_hex();
        assert_eq!(fill(&a, 0.5), blue.to_hex());
        assert_eq!(fill(&a, 1.25), mix(&blue, &orange, 0.5).to_hex());
        assert_eq!(fill(&a, 2.0), orange.to_hex());
        // drawn so in the frame
        let f = a.frame(&doc, 2.0);
        let drawn = f.node(id).unwrap().appearance.fill().and_then(|f| f.paint.color()).unwrap();
        assert_eq!(drawn.to_hex(), orange.to_hex());
        // moving the marker retimes it
        a.set_marker(Marker { t: 3.0, name: "wrap".into(), ..Default::default() });
        assert_eq!(fill(&a, 2.0), blue.to_hex());
        // an expression that doesn't compile keeps the keyed colour
        a.track_mut(id, &Prop::Fill).expr = Some("mix(".into());
        assert_eq!(fill(&a, 2.0), blue.to_hex());
    }

    #[test]
    fn exponential_eases_start_and_end_exactly() {
        for e in [Ease::ExpoIn, Ease::ExpoOut, Ease::ExpoInOut] {
            assert_eq!((e.at(0.0), e.at(1.0)), (0.0, 1.0), "{e:?}");
            assert_eq!(Ease::parse(&e.name()), Some(e));
            assert!(!e.overshoots());
        }
        // in: a tenth of the way on, the change has doubled
        assert!((Ease::ExpoIn.at(0.9) + 1.0 / 1023.0 - 2.0 * (Ease::ExpoIn.at(0.8) + 1.0 / 1023.0)).abs() < 1e-12);
        assert!((Ease::ExpoOut.at(0.3) - (1.0 - Ease::ExpoIn.at(0.7))).abs() < 1e-12);
        assert!((Ease::ExpoInOut.at(0.5) - 0.5).abs() < 1e-12);
        assert_eq!(Ease::parse("easeInOutExpo"), Some(Ease::ExpoInOut));
    }

    #[test]
    fn tied_keys_and_points_follow_their_markers_until_moved_by_hand() {
        let (_, id) = doc_with_square();
        let mut a = Animation::default();
        a.set_marker(Marker { t: 1.0, name: "Agent".into(), word: true, ..Default::default() });
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(0.0), None);
        a.track_mut(id, &Prop::X).set(1.5, AnimValue::Number(10.0), None);
        a.set_span(id, Some((1.0, 4.0)));
        let cue = |offset| crate::mix::Cue { marker: "agent".into(), n: 1, offset };
        a.tie(id, Tied::Key(Prop::X), 1.5, cue(0.5));
        a.tie(id, Tied::In, 1.0, cue(0.0));
        // the word is said later after re-voicing
        a.markers[0].t = 6.0;
        assert!(a.follow_markers());
        assert_eq!(a.track(id, &Prop::X).unwrap().keys.iter().map(|k| k.t).collect::<Vec<_>>(), vec![0.0, 6.5]);
        let sp = a.span(id).unwrap();
        assert_eq!((sp.start, sp.end), (6.0, 6.0 + 1.0 / 30.0), "past the out point: the out point a frame after");
        assert_eq!(a.duration, 6.5);
        assert!(!a.follow_markers(), "nothing more to move");
        // a key moved by hand lets go; a marker that is gone keeps the time
        a.track_mut(id, &Prop::X).keys[1].t = 5.0;
        a.markers.clear();
        assert!(!a.follow_markers());
        assert_eq!(a.ties.len(), 1, "the in point's tie stays");
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn expressions_read_markers_and_follow_them_when_they_move() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        a.set_marker(Marker { t: 2.0, name: "drop".into(), word: false, ..Default::default() });
        a.set_marker(Marker { t: 1.0, name: "Agent".into(), word: true, ..Default::default() });
        a.set_marker(Marker { t: 3.0, name: "agent".into(), word: true, ..Default::default() });
        assert_eq!(a.markers.iter().map(|m| m.t).collect::<Vec<_>>(), vec![1.0, 2.0, 3.0], "in time order");
        a.track_mut(id, &Prop::Y).expr = Some("linear(since('drop'), 0, 1, 0, 100)".into());
        a.track_mut(id, &Prop::X).expr = Some("marker('agent', 2)".into());
        assert_eq!(a.value(&doc, id, &Prop::Y, 2.5), Some(AnimValue::Number(50.0)));
        assert_eq!(a.value(&doc, id, &Prop::X, 0.0), Some(AnimValue::Number(3.0)), "words match whatever their case");
        a.track_mut(id, &Prop::X).expr = Some("marker('agent', 1, 'case')".into());
        assert_eq!(a.value(&doc, id, &Prop::X, 0.0), Some(AnimValue::Number(3.0)), "\"case\": only the lower-case one");
        a.track_mut(id, &Prop::X).expr = Some("marker('Agent', 2, 'case')".into());
        assert_eq!(a.value(&doc, id, &Prop::X, 0.0), Some(AnimValue::Number(0.0)), "no second Agent: the keyed value stays");
        assert!(same_word("Über", "über") && !same_word("agent", "agents"));
        // moving the marker retimes the motion
        a.set_marker(Marker { t: 3.0, name: "drop".into(), word: false, ..Default::default() });
        assert_eq!(a.markers.len(), 3);
        assert_eq!(a.value(&doc, id, &Prop::Y, 2.5), Some(AnimValue::Number(0.0)));
        assert_eq!(a.value(&doc, id, &Prop::Y, 3.5), Some(AnimValue::Number(50.0)));
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn children_follow_their_parents_up_the_chain() {
        let (mut doc, sun) = doc_with_square();
        let layer = doc.layers[0].id;
        let add = |doc: &mut Document, x: f64| {
            let id = doc.alloc_id();
            let look = Appearance::basic(Paint::solid(Color::rgb(0.0, 0.0, 1.0)), Paint::None, 0.0);
            doc.insert(Some(layer), usize::MAX, Node::path(id, shapes::rectangle(kurbo::Rect::new(x - 5.0, 55.0, x + 5.0, 65.0)), look)).unwrap();
            id
        };
        // the sun (square, centre 60, 60) turns; the planet, 60 pt to its right, follows it; the moon follows the planet
        let planet = add(&mut doc, 120.0);
        let moon = add(&mut doc, 150.0);
        let mut a = Animation::default();
        a.track_mut(sun, &Prop::Rotation).expr = Some("90 * t".into());
        a.set_parent(planet, Some(sun));
        a.set_parent(moon, Some(planet));
        assert!(a.parent_cycle(sun, moon), "the sun can't follow the moon");
        assert!(a.parent_cycle(moon, moon), "nor itself");
        assert!(!a.parent_cycle(moon, sun));
        let centre = |f: &Document, id| f.node(id).unwrap().geometric_bounds().unwrap().center();
        let f = a.frame(&doc, 1.0);
        // a quarter turn counter-clockwise on the page about (60, 60): (120, 60) → (60, 0), (150, 60) → (60, -30)
        assert!((centre(&f, planet) - kurbo::Point::new(60.0, 0.0)).hypot() < 1e-6, "{:?}", centre(&f, planet));
        assert!((centre(&f, moon) - kurbo::Point::new(60.0, -30.0)).hypot() < 1e-6);
        // the moon turning on its own as well: its own transform first, then the planet's and the sun's
        a.track_mut(moon, &Prop::X).expr = Some("10".into());
        let f = a.frame(&doc, 1.0);
        assert!((centre(&f, moon) - kurbo::Point::new(60.0, -40.0)).hypot() < 1e-6);
        a.set_parent(planet, None);
        assert_eq!(a.parent(planet), None);
        assert_eq!(a.nodes(), vec![sun, moon], "the moon still follows (a planet that no longer moves)");
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn wiggle_is_the_same_on_every_evaluation_and_differs_per_object() {
        let (mut doc, id) = doc_with_square();
        let other = doc.alloc_id();
        let layer = doc.layers[0].id;
        doc.insert(Some(layer), usize::MAX, Node::path(other, shapes::rectangle(kurbo::Rect::new(0.0, 0.0, 10.0, 10.0)), Appearance::default()))
            .unwrap();
        let mut a = Animation::default();
        a.track_mut(id, &Prop::X).expr = Some("wiggle(2, 10)".into());
        a.track_mut(other, &Prop::X).expr = Some("wiggle(2, 10)".into());
        let x = |n: NodeId| a.value(&doc, n, &Prop::X, 1.37).unwrap().number().unwrap();
        assert_eq!(x(id), x(id));
        assert_ne!(x(id), x(other));
        assert!(x(id).abs() <= 10.0);
    }

    #[test]
    fn onion_ghosts_sit_under_the_object_before_and_after_in_their_colours() {
        let (doc, id) = doc_with_square();
        let mut a = Animation::default();
        a.track_mut(id, &Prop::X).set(0.0, AnimValue::Number(0.0), Some(Ease::Linear));
        a.track_mut(id, &Prop::X).set(1.0, AnimValue::Number(30.0), None);
        let o = Onion { before: 2, after: 1, step: 3, ..Onion::default() };
        let mut out = a.frame(&doc, 0.5);
        a.add_onion(&doc, &mut out, 0.5, &o);
        let kids = out.layers[0].children().unwrap();
        assert_eq!(kids.len(), 4, "two before, one after, the object last");
        assert_eq!(kids[3].id, id, "on top");
        // 3 frames at 30 fps = 0.1 s = 3 pt: the past ghosts 6 and 3 pt behind, the future one 3 pt ahead
        let x = |n: &crate::Node| n.geometric_bounds().unwrap().x0;
        let x0 = x(&kids[3]);
        let d: Vec<f64> = kids[..3].iter().map(|n| ((x(n) - x0) * 1e6).round() / 1e6).collect();
        assert_eq!(d, vec![-6.0, -3.0, 3.0]);
        assert!((kids[0].opacity - 0.15).abs() < 1e-6 && (kids[1].opacity - 0.5).abs() < 1e-6, "fainter with distance");
        let fill = |n: &crate::Node| n.appearance.fill_paint().color().map(|c| c.to_rgb_uncalibrated());
        assert_eq!(fill(&kids[0]), Some(ONION_PAST), "past colour");
        assert_eq!(fill(&kids[2]), Some(ONION_FUTURE), "future colour");
        // none outside the timeline
        let mut out = a.frame(&doc, 0.0);
        a.add_onion(&doc, &mut out, 0.0, &o);
        assert_eq!(out.layers[0].children().unwrap().len(), 2);
    }

    #[test]
    fn an_animated_scale_scales_puppet_pin_moves() {
        let (mut doc, id) = doc_with_square();
        let fx = crate::Effect {
            id: PUPPET.into(),
            params: serde_json::json!({"pins": [{"x": 0.5, "y": 0.0, "dx": 10.0, "dy": -4.0}, {"x": 0.5, "y": 1.0}]}),
            visible: true,
        };
        doc.node_mut(id).unwrap().appearance.effects.push(fx);
        let mut a = Animation::default();
        a.track_mut(id, &Prop::Scale).set(0.0, AnimValue::Number(1.0), None);
        a.track_mut(id, &Prop::Scale).set(1.0, AnimValue::Number(2.0), None);
        let pins = |a: &Animation, t: f64| a.frame(&doc, t).node(id).unwrap().appearance.effects[0].params["pins"].clone();
        assert_eq!(pins(&a, 0.0)[0]["dx"], 10.0);
        let end = pins(&a, 1.0);
        assert_eq!((end[0]["dx"].as_f64(), end[0]["dy"].as_f64()), (Some(20.0), Some(-8.0)), "twice the size, twice the move");
        assert_eq!(end[0]["x"], 0.5, "the place on the box is a share of it: unchanged");
        // a keyed move scales too
        a.track_mut(id, &Prop::Effect { effect: PUPPET.into(), param: "/pins/1/dx".into() }).set(1.0, AnimValue::Number(6.0), None);
        assert_eq!(pins(&a, 1.0)[1]["dx"].as_f64(), Some(12.0));
    }

    #[test]
    fn it_saves_and_loads_and_names_round_trip() {
        let (_, id) = doc_with_square();
        let mut a = Animation { looping: true, ..Default::default() };
        a.track_mut(id, &Prop::Scale).set(1.0, AnimValue::Number(2.0), Some(Ease::Bezier([0.4, 0.0, 0.2, 1.0])));
        a.track_mut(id, &Prop::Stroke).set(0.0, AnimValue::Color(Color::rgb(0.0, 0.5, 1.0)), None);
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        for p in ["x", "rotation", "scaleY", "strokeWidth", "effect:threeD.revolve:/rotateY"] {
            assert_eq!(Prop::parse(p).unwrap().name(), p);
        }
        assert!((a.time(7.5) - 2.5).abs() < 1e-9, "loops");
        assert_eq!(Animation::default().time(9.0), 5.0, "holds at the end");
    }

    #[test]
    fn shape_keys_round_trip_apart_from_numbers_and_colours() {
        let (_, id) = doc_with_square();
        let mut a = Animation::default();
        a.track_mut(id, &Prop::Path).set(0.0, AnimValue::Path(shapes::ellipse(kurbo::Rect::new(0.0, 0.0, 10.0, 10.0))), None);
        a.track_mut(id, &Prop::Path).morph = Some(splinx_geom::MorphOptions { linear: true, ..Default::default() });
        a.track_mut(id, &Prop::Opacity).set(0.0, AnimValue::Number(0.5), None);
        a.track_mut(id, &Prop::Fill).set(0.0, AnimValue::Color(Color::rgb(0.0, 0.5, 1.0)), None);
        let back: Animation = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        assert!(matches!(back.tracks[0].keys[0].value, AnimValue::Path(_)));
        assert!(matches!(back.tracks[2].keys[0].value, AnimValue::Color(_)));
        for p in ["path", "maskPath"] {
            assert_eq!(Prop::parse(p).unwrap().name(), p);
        }
    }

    #[test]
    fn a_shape_track_morphs_the_outline_and_the_transform_moves_it() {
        let (mut d, id) = doc_with_square();
        let circle = shapes::ellipse(kurbo::Rect::new(100.0, 40.0, 140.0, 80.0));
        let mut a = Animation::default();
        let tr = a.track_mut(id, &Prop::Path);
        tr.set(0.0, rest_value(&d, id, &Prop::Path).unwrap(), Some(Ease::Linear));
        tr.set(2.0, AnimValue::Path(circle.clone()), None);
        a.track_mut(id, &Prop::Y).set(0.0, AnimValue::Number(10.0), None);
        d.animation = Some(Box::new(a.clone()));
        let path = |doc: &Document| match &doc.node(id).unwrap().kind {
            crate::NodeKind::Path { path, .. } => path.clone(),
            _ => PathData::default(),
        };
        // half way: centred half way between the square (60, 60) and the circle (120, 60), moved down by y
        let mid = a.frame(&d, 1.0);
        let b = path(&mid).bounds().unwrap();
        assert!((b.center().x - 90.0).abs() < 0.5 && (b.center().y - 70.0).abs() < 0.5, "{b:?}");
        // at the end: the circle itself, moved by y
        let end = path(&a.frame(&d, 2.0));
        assert_eq!(end, circle.transformed(kurbo::Affine::translate((0.0, 10.0))));
        // the rest pose is untouched, and valueAt reports the in-between
        assert_eq!(path(&d), shapes::rectangle(kurbo::Rect::new(40.0, 40.0, 80.0, 80.0)));
        assert!(a.value(&d, id, &Prop::Path, 1.0).and_then(|v| v.path().map(|p| p.anchor_count())).unwrap() > 4);
    }

    #[test]
    fn clipping_paths_and_opacity_masks_animate_their_shapes() {
        let (mut d, id) = doc_with_square();
        let layer = d.layers[0].id;
        // a clip group: its clipping path is a path with keys like any other
        let clip_id = d.alloc_id();
        let mut clip = Node::path(clip_id, shapes::rectangle(kurbo::Rect::new(0.0, 0.0, 10.0, 10.0)), Appearance::default());
        if let crate::NodeKind::Path { clipping, .. } = &mut clip.kind {
            *clipping = true;
        }
        let gid = d.alloc_id();
        d.insert(Some(layer), usize::MAX, Node::new(gid, crate::NodeKind::Group { children: vec![std::sync::Arc::new(clip)], clip: true })).unwrap();
        // an opacity mask whose art is a group holding a path
        let mid_ = d.alloc_id();
        let gm = d.alloc_id();
        let mask_art = Node::new(
            gm,
            crate::NodeKind::Group {
                children: vec![std::sync::Arc::new(Node::path(
                    mid_,
                    shapes::rectangle(kurbo::Rect::new(40.0, 40.0, 60.0, 60.0)),
                    Appearance::default(),
                ))],
                clip: false,
            },
        );
        d.node_mut(id).unwrap().mask = Some(Box::new(crate::OpacityMask::new(mask_art, true)));
        let wide = shapes::rectangle(kurbo::Rect::new(0.0, 0.0, 200.0, 10.0));
        let mut a = Animation::default();
        a.track_mut(clip_id, &Prop::Path).set(1.0, AnimValue::Path(wide.clone()), None);
        a.track_mut(id, &Prop::MaskPath).set(0.0, rest_value(&d, id, &Prop::MaskPath).unwrap(), Some(Ease::Linear));
        a.track_mut(id, &Prop::MaskPath).set(1.0, AnimValue::Path(shapes::rectangle(kurbo::Rect::new(40.0, 40.0, 80.0, 80.0))), None);
        let f = a.frame(&d, 1.0);
        assert_eq!(f.node(gid).unwrap().geometric_bounds().unwrap().width(), 200.0, "the clip group is bounded by its moved clipping path");
        let art = &f.node(id).unwrap().mask.as_ref().unwrap().art;
        assert_eq!(art.geometric_bounds().unwrap(), kurbo::Rect::new(40.0, 40.0, 80.0, 80.0));
        assert!(rest_value(&d, gid, &Prop::MaskPath).is_none(), "no mask");
    }

    #[test]
    fn switches_round_trip_and_solo_hides_the_others() {
        use crate::animation::{Animation, Label, Switches};
        use crate::{Document, Node, NodeId};
        let mut doc = Document::new(200.0, 100.0);
        let layer = doc.layers[0].id;
        let ids: Vec<NodeId> = (0..3)
            .map(|k| {
                let id = doc.alloc_id();
                let r = kurbo::Rect::new(k as f64 * 50.0, 0.0, k as f64 * 50.0 + 20.0, 20.0);
                doc.insert(Some(layer), usize::MAX, Node::path(id, splinx_geom::shapes::rectangle(r), Default::default())).unwrap();
                id
            })
            .collect();
        let mut a = Animation::default();
        a.set_switches(Switches { node: ids[1], solo: true, label: Some(Label::Teal), ..Default::default() });
        a.set_switches(Switches { node: ids[2], shy: true, ..Default::default() });
        a.hide_shy = true;
        let back: Animation = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        assert_eq!(a.switches(ids[1]).label, Some(Label::Teal));
        assert!(a.switches(ids[0]) == Switches { node: ids[0], ..Default::default() });
        let mut shown = doc.clone();
        assert!(a.solo_view(&mut shown));
        let vis: Vec<bool> = ids.iter().map(|id| shown.node(*id).unwrap().visible).collect();
        assert_eq!(vis, vec![false, true, false]);
        // every switch off: the entry goes
        a.set_switches(Switches { node: ids[1], ..Default::default() });
        a.set_switches(Switches { node: ids[2], ..Default::default() });
        assert!(a.switches.is_empty());
        assert!(!a.solo_view(&mut doc.clone()));
        assert_eq!(Label::parse("Teal"), Some(Label::Teal));
    }
}
