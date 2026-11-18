//! Gradients: definitions (swatch-able) and their placement on an object.

use std::borrow::Cow;

use kurbo::{Affine, Point, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::Color;
use crate::freeform::Freeform;

mod spread;
pub use spread::{MAX_SPREAD_RUNS, Padded, expand as expand_spread};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradientKind {
    #[default]
    Linear,
    Radial,
    /// Freeform gradients: colour points and lines (see [`crate::freeform`]).
    Freeform,
    /// Conic (angle) gradients: the stops sweep once around the centre (`start`), clockwise on the
    /// page from the vector, with a seam where the last stop meets the first. A negative `aspect`
    /// mirrors the sweep (see [`GradientGeom::conic_frame`]).
    Conic,
    /// Diamond gradients: the stops run from the centre (`start`) out to a square whose
    /// half-diagonal is the vector (a diamond when the vector is level), stretched across the
    /// vector by `aspect` (see [`GradientGeom::diamond_frame`]).
    Diamond,
}

impl GradientKind {
    /// Every kind, in the order the Gradient panel lists them.
    pub const ALL: [GradientKind; 5] =
        [GradientKind::Linear, GradientKind::Radial, GradientKind::Conic, GradientKind::Diamond, GradientKind::Freeform];
    /// Parse a kind name (`linear`, `radial`, `conic`, `diamond`, `freeform`; any case). `angle`
    /// and `conical` also name a conic gradient.
    pub fn parse(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("angle") || s.eq_ignore_ascii_case("conical") {
            return Some(GradientKind::Conic);
        }
        Self::ALL.into_iter().find(|k| k.label().eq_ignore_ascii_case(s))
    }
    pub fn label(self) -> &'static str {
        match self {
            GradientKind::Linear => "Linear",
            GradientKind::Radial => "Radial",
            GradientKind::Freeform => "Freeform",
            GradientKind::Conic => "Conic",
            GradientKind::Diamond => "Diamond",
        }
    }
    /// Is it placed by a centre (`start`) and an extent around it (radial, conic and diamond),
    /// rather than by a line?
    pub fn is_centered(self) -> bool {
        matches!(self, GradientKind::Radial | GradientKind::Conic | GradientKind::Diamond)
    }
}

/// How a gradient mixes the colours between its stops (the Gradient panel's Method).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GradientMethod {
    /// Mixed in display RGB, the stored sRGB numbers (what PDF and SVG gradients do).
    #[default]
    Classic,
    /// Mixed in OKLab, a perceptual colour space, so equal steps look equal: blue to yellow
    /// passes through a light grey-blue rather than a dull mid grey.
    Perceptual,
    /// Mixed around the hue wheel, clockwise as the Color panel's wheel draws it: the hue angle
    /// falls from each stop to the next (red, magenta, blue, cyan, green, yellow, red), while
    /// saturation and brightness change evenly ([`hue_mix`]).
    HueClockwise,
    /// Mixed around the hue wheel the other way: the hue angle rises from each stop to the next
    /// (red, yellow, green, cyan, blue, magenta, red).
    HueCounterclockwise,
}

impl GradientMethod {
    /// Every method, in the order the Gradient panel lists them.
    pub const ALL: [GradientMethod; 4] = [Self::Classic, Self::Perceptual, Self::HueClockwise, Self::HueCounterclockwise];
    /// Parse a method name (`classic`, `perceptual`, `hue-clockwise`, `hue-counterclockwise`; any
    /// case, the hyphen also a space, an underscore or left out). `rgb` names Classic and `oklab`
    /// Perceptual.
    pub fn parse(s: &str) -> Option<Self> {
        let name = s.trim().to_ascii_lowercase();
        match name.as_str() {
            "rgb" => return Some(Self::Classic),
            "oklab" => return Some(Self::Perceptual),
            _ => {}
        }
        Self::ALL.into_iter().find(|m| ["-", " ", "_", ""].iter().any(|sep| m.id().replace('-', sep) == name))
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Perceptual => "Perceptual",
            Self::HueClockwise => "Hue Clockwise",
            Self::HueCounterclockwise => "Hue Counterclockwise",
        }
    }
    /// The method's name in command params.
    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Perceptual => "perceptual",
            Self::HueClockwise => "hue-clockwise",
            Self::HueCounterclockwise => "hue-counterclockwise",
        }
    }
    pub fn is_classic(&self) -> bool {
        *self == Self::Classic
    }
    /// Does it mix around the hue wheel?
    pub fn is_hue(&self) -> bool {
        matches!(self, Self::HueClockwise | Self::HueCounterclockwise)
    }
    /// The method that mixes `b` to `a` through the colours this one mixes `a` to `b` through: a
    /// hue method turned the other way, Classic and Perceptual as they are.
    pub fn mirrored(self) -> Self {
        match self {
            Self::HueClockwise => Self::HueCounterclockwise,
            Self::HueCounterclockwise => Self::HueClockwise,
            m => m,
        }
    }
    /// `a` and `b` mixed at `t` (0..1), as display RGB.
    pub fn mix(self, a: &Color, b: &Color, t: f32) -> Color {
        match self {
            Self::Classic => Color::lerp(a, b, t),
            Self::Perceptual => {
                use crate::libraries::{oklab_to_srgb, to_oklab};
                let (p, q, t) = (to_oklab(a), to_oklab(b), f64::from(t));
                let [r, g, bl] = oklab_to_srgb(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t);
                let c = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) as f32 } else { 0.0 };
                Color::rgb(c(r), c(g), c(bl))
            }
            Self::HueClockwise => hue_mix(a, b, t, false),
            Self::HueCounterclockwise => hue_mix(a, b, t, true),
        }
    }
}

/// Below this brightness a colour is black for [`hue_mix`], and below this spread between its
/// largest and smallest RGB numbers it has no hue of its own: under half an 8-bit level.
const NO_HUE: f32 = 0.4 / 255.0;

/// Hue differences (degrees, scaled by the colours' RGB spread) smaller than this move no RGB
/// number by half a level: [`hue_mix`] counts such hues as one.
const SAME_HUE: f32 = 60.0 * 0.5 / 255.0;

/// `a` and `b` mixed at `t` (0..1) around the hue wheel, as display RGB: hue (degrees),
/// saturation and brightness each change evenly from `a`'s to `b`'s. The hue only rises
/// (`rising`) or only falls, the fixed-direction rules of CSS Color 4's hue interpolation; two
/// equal hues stay where they are. Hues that differ by less than half a colour level count as
/// equal and take the short way, so a colour and a tint or shade of it don't turn the whole wheel.
/// A grey (or black) has no hue and takes the other colour's; black takes its saturation too, so
/// it darkens that colour rather than greying it. Two greys mix as greys.
pub fn hue_mix(a: &Color, b: &Color, t: f32, rising: bool) -> Color {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let ([mut h0, mut s0, v0], [mut h1, mut s1, v1]) = (a.to_hsb(), b.to_hsb());
    let (black0, black1) = (v0 <= NO_HUE, v1 <= NO_HUE);
    let (spread0, spread1) = (s0 * v0, s1 * v1);
    if black0 && !black1 {
        s0 = s1;
    } else if black1 && !black0 {
        s1 = s0;
    }
    let (gray0, gray1) = (black0 || spread0 <= NO_HUE, black1 || spread1 <= NO_HUE);
    match (gray0, gray1) {
        (true, _) => h0 = h1,
        (false, true) => h1 = h0,
        (false, false) => {
            // The short way from the first hue to the second, -180..180.
            let short = (h1 - h0 + 180.0).rem_euclid(360.0) - 180.0;
            h1 = if short.abs() * spread0.min(spread1) <= SAME_HUE {
                h0 + short
            } else if rising {
                h0 + short.rem_euclid(360.0)
            } else {
                h0 + short.rem_euclid(360.0) - 360.0
            };
        }
    }
    let at = |p: f32, q: f32| p + (q - p) * t;
    let (h, s, v) = (at(h0, h1), at(s0, s1), at(v0, v1));
    if !(h.is_finite() && s.is_finite() && v.is_finite()) {
        return Color::rgb(0.0, 0.0, 0.0);
    }
    Color::from_hsb(h.rem_euclid(360.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
}

/// What a linear, radial, conic or diamond gradient paints past the ends of its stops (the
/// Gradient panel's Spread). With Repeat and Reflect the stops run [`Gradient::repeats`] times
/// along the vector (around the circle, for a conic) and keep going past both of its ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub enum GradientSpread {
    /// The end colours carry on past the ends.
    #[default]
    Pad,
    /// The stops start again at each end.
    Repeat,
    /// The stops run back the other way at each end, so every other run is mirrored.
    Reflect,
}

impl GradientSpread {
    /// Every spread, in the order the Gradient panel lists them.
    pub const ALL: [GradientSpread; 3] = [GradientSpread::Pad, GradientSpread::Repeat, GradientSpread::Reflect];
    /// Parse a spread name (`pad`, `repeat`, `reflect`; any case).
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(s.trim()))
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pad => "Pad",
            Self::Repeat => "Repeat",
            Self::Reflect => "Reflect",
        }
    }
    pub fn is_pad(&self) -> bool {
        *self == Self::Pad
    }
}

impl<'de> Deserialize<'de> for GradientSpread {
    /// A spread name; an unknown name or any other value reads as Pad.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Name(String),
            Other(serde::de::IgnoredAny),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Name(s) => Self::parse(&s).unwrap_or_default(),
            Raw::Other(_) => Self::Pad,
        })
    }
}

/// Most times a gradient's stops run along its vector ([`Gradient::repeats`]).
pub const MAX_REPEATS: u32 = 100;

fn one_repeat() -> u32 {
    1
}

fn is_one_repeat(n: &u32) -> bool {
    *n == 1
}

/// A file's repeat count: a number, rounded and kept within 1 to [`MAX_REPEATS`]; anything else
/// reads as 1.
fn lenient_repeats<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(f64),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::Number(n) if n.is_finite() => n.round().clamp(1.0, f64::from(MAX_REPEATS)) as u32,
        _ => 1,
    })
}

/// How far (display RGB, 0..1) the straight line between neighbouring expanded stops of a
/// gradient that isn't Classic may stray from its true mix: under half a colour level.
const CURVE_TOLERANCE: f32 = 0.4 / 255.0;
/// Most times each half of such a segment is halved to keep within [`CURVE_TOLERANCE`].
const CURVE_DEPTH: u32 = 10;

/// The mix positions (after `v0`, before `v1`) between which display RGB mixed linearly stays
/// within [`CURVE_TOLERANCE`] of `method`'s mix of `a` and `b`: the span halved where a straight
/// line strays, at most [`CURVE_DEPTH`] times, in order.
fn curve_steps(method: GradientMethod, a: &Color, b: &Color, (v0, v1): (f32, f32), depth: u32, out: &mut Vec<f32>) {
    let at = |v: f32| method.mix(a, b, v).to_rgb();
    let (c0, c1) = (at(v0), at(v1));
    let stray = [0.25, 0.5, 0.75]
        .into_iter()
        .flat_map(|u: f32| {
            let c = at(v0 + (v1 - v0) * u);
            (0..3).map(move |k| (c0[k] + (c1[k] - c0[k]) * u - c[k]).abs())
        })
        .fold(0.0, f32::max);
    if depth < CURVE_DEPTH && stray > CURVE_TOLERANCE {
        let m = (v0 + v1) / 2.0;
        curve_steps(method, a, b, (v0, m), depth + 1, out);
        out.push(m);
        curve_steps(method, a, b, (m, v1), depth + 1, out);
    }
}

/// The mix positions (`v`, 0..1) of the stops on the curve of a gradient mixed by `method` between
/// stops `a` and `b`, in order: [`curve_steps`] either side of the midpoint, and the midpoint.
fn curve_mixes(method: GradientMethod, a: &GradientStop, b: &GradientStop) -> Vec<f32> {
    let mut vs = Vec::new();
    curve_steps(method, &a.color, &b.color, (0.0, 0.5), 1, &mut vs);
    vs.push(0.5);
    curve_steps(method, &a.color, &b.color, (0.5, 1.0), 1, &mut vs);
    vs
}

/// The offset of mix position `v` between stops `a` and `b`, placed through `a`'s midpoint as
/// [`Gradient::sample`] maps it (`v` = ½ at the midpoint).
fn curve_offset(a: &GradientStop, b: &GradientStop, v: f32) -> f32 {
    let m = a.midpoint.clamp(0.01, 0.99);
    let u = if v == 0.5 {
        a.midpoint
    } else if v < 0.5 {
        2.0 * v * m
    } else {
        m + (v - 0.5) * 2.0 * (1.0 - m)
    };
    a.offset + (b.offset - a.offset) * u
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0..=1 along the gradient.
    pub offset: f32,
    pub color: Color,
    #[serde(default = "one")]
    pub opacity: f32,
    /// Midpoint to the next stop, 0.13..=0.87 (Illustrator's diamond), default 0.5.
    #[serde(default = "half")]
    pub midpoint: f32,
    /// The global or spot swatch this stop's colour is linked to (edits to the swatch recolour it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swatch: Option<String>,
    /// Tint of the linked swatch (0..1; 1 without a link), as on a solid paint.
    #[serde(default = "crate::full_tint", skip_serializing_if = "crate::is_full_tint")]
    pub tint: f32,
}

impl GradientStop {
    /// An opaque, unlinked stop of `color` at `offset` with a centred midpoint.
    pub fn new(offset: f32, color: Color) -> Self {
        Self { offset, color, opacity: 1.0, midpoint: 0.5, swatch: None, tint: 1.0 }
    }
    /// Give the stop `color`, linked to `link` (a global swatch and tint) or unlinked.
    pub fn set_color(&mut self, color: Color, link: Option<(String, f32)>) {
        self.color = color;
        (self.swatch, self.tint) = match link {
            Some((n, t)) => (Some(n), t),
            None => (None, 1.0),
        };
    }
}

fn one() -> f32 {
    1.0
}
fn half() -> f32 {
    0.5
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub kind: GradientKind,
    pub stops: Vec<GradientStop>,
    /// How the colours between the stops are mixed (Classic unless set; written only when not).
    #[serde(default, skip_serializing_if = "GradientMethod::is_classic")]
    pub method: GradientMethod,
    /// What it paints past the ends of its stops (Pad unless set; written only when not). A
    /// freeform gradient has no ends and ignores it.
    #[serde(default, skip_serializing_if = "GradientSpread::is_pad")]
    pub spread: GradientSpread,
    /// How many times the stops run along the vector with Repeat and Reflect, 1 to
    /// [`MAX_REPEATS`] (read it with [`Self::repeat_count`]); Pad ignores it. Written only when
    /// it is not 1.
    #[serde(default = "one_repeat", skip_serializing_if = "is_one_repeat", deserialize_with = "lenient_repeats")]
    pub repeats: u32,
}

impl Default for Gradient {
    /// The default white-to-black gradient.
    fn default() -> Self {
        Self::new(GradientKind::Linear, vec![GradientStop::new(0.0, Color::WHITE), GradientStop::new(1.0, Color::BLACK)])
    }
}

impl Gradient {
    /// A gradient of `kind` through `stops`, mixed in display RGB and padded past its ends.
    pub fn new(kind: GradientKind, stops: Vec<GradientStop>) -> Self {
        Self { kind, stops, method: GradientMethod::Classic, spread: GradientSpread::Pad, repeats: 1 }
    }
    /// [`Self::repeats`] kept within 1 to [`MAX_REPEATS`].
    pub fn repeat_count(&self) -> u32 {
        self.repeats.clamp(1, MAX_REPEATS)
    }
    /// Does it repeat or reflect its stops: a linear, radial, conic or diamond gradient whose
    /// spread is not Pad?
    pub fn is_spread(&self) -> bool {
        !self.spread.is_pad() && self.kind != GradientKind::Freeform
    }
    /// The spread and count as the gradient paints them: Pad and 1 when it pads (whatever count
    /// it keeps) or is freeform.
    pub fn painted_spread(&self) -> (GradientSpread, u32) {
        if self.is_spread() { (self.spread, self.repeat_count()) } else { (GradientSpread::Pad, 1) }
    }
    /// The position (0..1) along the stops that gradient parameter `t` ([`GradientGeom::param_at`])
    /// samples: `t` itself when it pads (the stops clamp it), else `t` × [`Self::repeat_count`]
    /// wrapped back into 0..1, every other run mirrored with Reflect.
    pub fn spread_param(&self, t: f64) -> f64 {
        self.spreader()(t)
    }
    /// [`Self::spread_param`] as a function that holds no borrow of the gradient.
    pub fn spreader(&self) -> impl Fn(f64) -> f64 + Copy + use<> {
        let (spread, n) = self.painted_spread();
        let n = f64::from(n);
        move |t: f64| {
            if !t.is_finite() {
                return t;
            }
            match spread {
                GradientSpread::Pad => t,
                GradientSpread::Repeat => (t * n).rem_euclid(1.0),
                GradientSpread::Reflect => {
                    let w = (t * n).rem_euclid(2.0);
                    if w > 1.0 { 2.0 - w } else { w }
                }
            }
        }
    }
    /// How many wedges a conic gradient is written as where `per_turn` would do for stops that run
    /// once around: that many for each time the stops run around, at most [`MAX_CONIC_WEDGES`].
    pub fn conic_wedge_count(&self, per_turn: usize) -> usize {
        per_turn.saturating_mul(self.painted_spread().1 as usize).clamp(1, MAX_CONIC_WEDGES)
    }
    /// Colour and opacity at `t` (honours midpoints and the method).
    pub fn sample(&self, t: f32) -> (Color, f32) {
        self.sample_with(t, |a, b, v| self.method.mix(a, b, v))
    }
    /// [`Gradient::sample`] with neighbouring stop colours mixed by `mix` (e.g. in their own colour
    /// model rather than display RGB).
    pub fn sample_with(&self, t: f32, mix: impl Fn(&Color, &Color, f32) -> Color) -> (Color, f32) {
        let stops = &self.stops;
        if stops.is_empty() {
            return (Color::BLACK, 1.0);
        }
        if t <= stops[0].offset {
            return (stops[0].color, stops[0].opacity);
        }
        for w in stops.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if t <= b.offset {
                let span = (b.offset - a.offset).max(1e-6);
                let u = (t - a.offset) / span;
                // Map through the midpoint: u=mid → 0.5.
                let m = a.midpoint.clamp(0.01, 0.99);
                let v = if u < m { 0.5 * u / m } else { 0.5 + 0.5 * (u - m) / (1.0 - m) };
                return (mix(&a.color, &b.color, v), a.opacity + (b.opacity - a.opacity) * v);
            }
        }
        match stops.last() {
            Some(l) => (l.color, l.opacity),
            None => (Color::BLACK, 1.0),
        }
    }
    /// Stops expanded so that midpoints are represented as explicit stops (for renderers without
    /// midpoints), and the segments of a gradient that isn't Classic as stops on its curve (for
    /// renderers that mix display RGB linearly; within half a colour level of it).
    pub fn expanded_stops(&self) -> Vec<(f32, Color, f32)> {
        self.expanded().map(|(t, c, o, _)| (t, c, o)).collect()
    }
    /// [`Self::expanded_stops`], each stop that stands for a midpoint with that midpoint (`None`
    /// on the gradient's own stops and the other stops on a curve).
    pub fn expanded(&self) -> impl Iterator<Item = (f32, Color, f32, Option<f32>)> + '_ {
        let classic = self.method.is_classic();
        self.stops.iter().enumerate().flat_map(move |(i, s)| {
            let next = self.stops.get(i + 1);
            let off_centre = (s.midpoint - 0.5).abs() > 1e-3;
            let mid = next.filter(|_| off_centre && classic).map(|n| {
                let t = s.offset + (n.offset - s.offset) * s.midpoint;
                let (c, o) = self.sample(t);
                (t, c, o, Some(s.midpoint))
            });
            // Perceptual and the hue methods: stops along the mix where a straight line would stray
            // from it, the midpoint (v = ½) among them, placed through the midpoint.
            let curve = next.filter(|_| !classic).map(|n| {
                curve_mixes(self.method, s, n).into_iter().map(move |v| {
                    let o = s.opacity + (n.opacity - s.opacity) * v;
                    (curve_offset(s, n, v), self.method.mix(&s.color, &n.color, v), o, (v == 0.5 && off_centre).then_some(s.midpoint))
                })
            });
            std::iter::once((s.offset, s.color, s.opacity, None)).chain(mid).chain(curve.into_iter().flatten())
        })
    }
    /// The gradient's colours as a Classic gradient: the stops of its curve
    /// ([`Self::expanded_stops`]) as stops of their own. They keep no swatch links or tints.
    pub fn as_classic_curve(&self) -> Gradient {
        let stops = self.expanded_stops().into_iter().map(|(t, color, opacity)| GradientStop { opacity, ..GradientStop::new(t, color) }).collect();
        Gradient { stops, method: GradientMethod::Classic, ..self.clone() }
    }
    /// The stops the other way round (offsets mirrored), and a hue method turned the other way, so
    /// red to blue through magenta reversed is blue to red through magenta. Midpoints stay with
    /// their stops (callers mirror them).
    pub fn reverse(&mut self) {
        self.method = self.method.mirrored();
        self.stops.reverse();
        for s in &mut self.stops {
            s.offset = 1.0 - s.offset;
        }
    }
    pub fn sort(&mut self) {
        self.stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    }
    /// The part of the gradient from `from` to `to` (0..1, either way round) as a linear gradient
    /// of its own running 0 → 1: the same colours (midpoints become stops, as in
    /// [`Self::expanded_stops`]). One colour throughout when `from == to`.
    pub fn span(&self, from: f32, to: f32) -> Gradient {
        if to < from {
            let mut g = self.span(to, from);
            g.reverse();
            return g;
        }
        let stop = |offset: f32, t: f32| {
            let (color, opacity) = self.sample(t);
            GradientStop { opacity, ..GradientStop::new(offset, color) }
        };
        let d = to - from;
        let mut stops = vec![stop(0.0, from)];
        if d > 1e-6 {
            stops.extend(
                self.expanded_stops()
                    .into_iter()
                    .filter(|(t, ..)| *t > from && *t < to)
                    .map(|(t, color, opacity)| GradientStop { opacity, ..GradientStop::new((t - from) / d, color) }),
            );
        }
        stops.push(stop(1.0, to));
        Gradient::new(GradientKind::Linear, stops)
    }
}

// ---------- stop editing (the Gradient panel, the annotator and agents share these) ----------

/// Fewest stops a gradient keeps: deleting a stop never goes below this.
pub const MIN_STOPS: usize = 2;

/// Put `s` among `stops` (sorted by offset, after stops at the same offset). Returns its index.
fn place_stop(stops: &mut Vec<GradientStop>, s: GradientStop) -> usize {
    let i = stops.iter().position(|o| o.offset > s.offset).unwrap_or(stops.len());
    stops.insert(i, s);
    i
}

/// Insert a stop at `offset`, coloured by sampling the gradient there. Returns the new stops and
/// the new stop's index.
pub fn insert_stop(g: &Gradient, offset: f32) -> (Vec<GradientStop>, usize) {
    let offset = offset.clamp(0.0, 1.0);
    let (color, opacity) = g.sample(offset);
    let mut stops = g.stops.clone();
    let i = place_stop(&mut stops, GradientStop { opacity, ..GradientStop::new(offset, color) });
    (stops, i)
}

/// Remove stop `i`; `None` when that would leave fewer than [`MIN_STOPS`].
pub fn remove_stop(stops: &[GradientStop], i: usize) -> Option<Vec<GradientStop>> {
    if stops.len() <= MIN_STOPS || i >= stops.len() {
        return None;
    }
    let mut v = stops.to_vec();
    v.remove(i);
    Some(v)
}

/// Move stop `i` to `offset`, keeping the list sorted. Returns the stops and the stop's new index.
pub fn move_stop(stops: &[GradientStop], i: usize, offset: f32) -> (Vec<GradientStop>, usize) {
    let mut v = stops.to_vec();
    if i >= v.len() {
        return (v, i);
    }
    let mut s = v.remove(i);
    s.offset = offset.clamp(0.0, 1.0);
    let ni = place_stop(&mut v, s);
    (v, ni)
}

/// Add a copy of stop `i` at `offset` (Alt-drag). Returns the stops and the copy's index.
pub fn duplicate_stop(stops: &[GradientStop], i: usize, offset: f32) -> (Vec<GradientStop>, usize) {
    let mut v = stops.to_vec();
    let Some(s) = v.get(i).cloned() else { return (v, i) };
    let ni = place_stop(&mut v, GradientStop { offset: offset.clamp(0.0, 1.0), ..s });
    (v, ni)
}

/// Swap the colours of stops `a` and `b` (Alt-dropping one stop on another), with their swatch
/// links and tints; offsets, opacities and midpoints stay. Out-of-range indices leave the stops
/// unchanged.
pub fn swap_stop_colors(stops: &[GradientStop], a: usize, b: usize) -> Vec<GradientStop> {
    let mut v = stops.to_vec();
    if a < v.len() && b < v.len() && a != b {
        let (lo, hi) = v.split_at_mut(a.max(b));
        let (x, y) = (&mut lo[a.min(b)], &mut hi[0]);
        std::mem::swap(&mut x.color, &mut y.color);
        std::mem::swap(&mut x.swatch, &mut y.swatch);
        std::mem::swap(&mut x.tint, &mut y.tint);
    }
    v
}

/// Set the midpoint between stop `i` and `i + 1` (clamped to the diamond's 13–87 %).
pub fn set_midpoint(stops: &[GradientStop], i: usize, m: f32) -> Vec<GradientStop> {
    let mut v = stops.to_vec();
    if let Some(s) = v.get_mut(i) {
        s.midpoint = m.clamp(0.13, 0.87);
    }
    v
}

/// Absolute position (0..1) of the midpoint diamond after stop `i`.
pub fn midpoint_pos(stops: &[GradientStop], i: usize) -> Option<f32> {
    let (a, b) = (stops.get(i)?, stops.get(i + 1)?);
    Some(a.offset + (b.offset - a.offset) * a.midpoint)
}

/// Inverse of [`midpoint_pos`]: the relative midpoint for an absolute position.
pub fn midpoint_from_pos(stops: &[GradientStop], i: usize, pos: f32) -> Option<f32> {
    let (a, b) = (stops.get(i)?, stops.get(i + 1)?);
    let span = (b.offset - a.offset).max(1e-6);
    Some(((pos - a.offset) / span).clamp(0.13, 0.87))
}

/// Where the gradient sits on an object, in document coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientGeom {
    pub start: Point,
    pub end: Point,
    /// Radial aspect ratio (height / width), 1 = circle.
    #[serde(default = "one64")]
    pub aspect: f64,
    /// A radial gradient's focal point, where its first stop sits (an off-centre radial), in the
    /// same space; inside the extent ellipse. None: the centre (`start`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focal: Option<Point>,
}

/// How far out a focal point may sit, as a fraction of the extent ellipse.
const FOCAL_MAX: f64 = 0.99;

/// Most wedges [`GradientGeom::conic_wedges`] draws a conic gradient as.
pub const MAX_CONIC_WEDGES: usize = 4096;

fn one64() -> f64 {
    1.0
}

impl GradientGeom {
    /// Default placement for a bounding box: linear spans the box through the centre at `angle_deg`,
    /// radial and conic are centred with radius = half the larger dimension and their vector at
    /// `angle_deg`, and diamond is centred with its vector at `angle_deg`, its square's edge running
    /// through the box's farthest corner.
    pub fn fit(kind: GradientKind, b: Rect, angle_deg: f64) -> Self {
        let c = b.center();
        let a = angle_deg.to_radians();
        let d = Vec2::new(a.cos(), -a.sin());
        match kind {
            GradientKind::Radial | GradientKind::Conic => Self { start: c, end: c + d * (b.width().max(b.height()) / 2.0), aspect: 1.0, focal: None },
            GradientKind::Diamond => {
                // The square through the box's farthest corner: the largest reach along the vector
                // plus across it, at one corner.
                let (w, h) = (b.width() / 2.0, b.height() / 2.0);
                let level = |x: f64, y: f64| (x * d.x + y * d.y).abs() + (y * d.x - x * d.y).abs();
                let half = level(w, h).max(level(w, -h));
                Self { start: c, end: c + d * half, aspect: 1.0, focal: None }
            }
            _ => {
                // Project the box corners onto the direction to cover the whole box.
                let half = (b.width() * d.x.abs() + b.height() * d.y.abs()) / 2.0;
                Self { start: c - d * half, end: c + d * half, aspect: 1.0, focal: None }
            }
        }
    }

    /// Map the placement through `a` so the gradient follows its object exactly.
    ///
    /// Linear (and freeform) gradients keep their isolines: the new vector is the normal to the
    /// mapped isolines, reaching the line the old end maps onto. Radial gradients map their ellipse
    /// (the radius along the vector, `aspect` × the radius across it); its principal axes give the
    /// new end (on the axis nearest the mapped vector) and aspect.
    ///
    /// Conic and diamond gradients keep their vector exactly (where a conic's sweep starts, a
    /// diamond's first corner) and take the mapped extent across it as their aspect; a mirror
    /// flips a conic's aspect negative, so its sweep turns the other way. Exact for moves,
    /// rotations, uniform scales and mirrors; the nearest such frame under a shear.
    pub fn transform(&mut self, a: Affine, kind: GradientKind) {
        // The focal point is a point like any other.
        self.focal = self.focal.map(|f| a * f);
        let [m0, m1, m2, m3, _, _] = a.as_coeffs();
        let lin = |v: Vec2| Vec2::new(m0 * v.x + m2 * v.y, m1 * v.x + m3 * v.y);
        let perp = |v: Vec2| Vec2::new(-v.y, v.x);
        let start = a * self.start;
        let u = self.end - self.start;
        let mirror = m0 * m3 - m1 * m2 < 0.0;
        if u.hypot2() < 1e-18 {
            self.start = start;
            self.end = start;
            if kind == GradientKind::Conic && mirror {
                self.aspect = -self.aspect;
            }
            return;
        }
        if matches!(kind, GradientKind::Conic | GradientKind::Diamond) {
            let (lu, lw) = (lin(u), lin(perp(u) * self.aspect));
            self.start = start;
            self.end = start + lu;
            let aspect = lw.dot(perp(lu)) / lu.hypot2();
            let ok = lu.hypot2() > 1e-18 && aspect.is_finite();
            self.aspect = match (kind, ok) {
                (_, false) => 1.0,
                (GradientKind::Diamond, true) => aspect.abs(),
                // A flat extent keeps its sign, so a mirror still turns the sweep the other way.
                (_, true) if aspect == 0.0 => 0.0f64.copysign(if self.aspect.is_sign_negative() != mirror { -1.0 } else { 1.0 }),
                (_, true) => aspect,
            };
            return;
        }
        if kind != GradientKind::Radial {
            let far = a * self.end;
            let nrm = perp(lin(perp(u)));
            self.start = start;
            self.end = if nrm.hypot2() > 1e-18 { start + nrm * ((far - start).dot(nrm) / nrm.hypot2()) } else { far };
            return;
        }
        let (lu, lw) = (lin(u), lin(perp(u) * self.aspect));
        // Eigen-decomposition of M·Mᵀ with M = [lu lw]: the mapped ellipse's axes and squared radii.
        let p = lu.x * lu.x + lw.x * lw.x;
        let q = lu.y * lu.y + lw.y * lw.y;
        let r = lu.x * lu.y + lw.x * lw.y;
        let disc = ((p - q).powi(2) + 4.0 * r * r).sqrt();
        let s1 = ((p + q + disc) / 2.0).max(0.0).sqrt();
        let s2 = ((p + q - disc) / 2.0).max(0.0).sqrt();
        let (axis, len, other) = if disc <= 1e-12 * (p + q) {
            // A circle: every direction is an axis, so keep the mapped vector's.
            (lu / lu.hypot().max(1e-300), s1, s2)
        } else {
            let th = 0.5 * (2.0 * r).atan2(p - q);
            let e1 = Vec2::new(th.cos(), th.sin());
            let e2 = perp(e1);
            if e1.dot(lu).abs() >= e2.dot(lu).abs() { (e1, s1, s2) } else { (e2, s2, s1) }
        };
        let axis = if axis.dot(lu) < 0.0 { -axis } else { axis };
        self.start = start;
        self.end = start + axis * len;
        self.aspect = if len > 1e-12 { other / len } else { 1.0 };
    }

    /// Move the placement from box `from` to box `to`: the start and end keep their position
    /// relative to the box (along a side `from` has no extent on, their offset from its centre).
    /// The aspect ratio is kept.
    pub fn rebase(&mut self, from: Rect, to: Rect) {
        self.start = rebase_point(self.start, from, to);
        self.end = rebase_point(self.end, from, to);
        self.focal = self.focal.map(|f| rebase_point(f, from, to));
    }

    /// The gradient parameter (0 at the start, 1 at the end) at document point `p`: the projection
    /// onto the vector for linear gradients, the elliptical radius (honouring `aspect`) for radial,
    /// measured from the focal point (each level is the ellipse scaled about the line from the
    /// focal point to the centre). For conic gradients it is the turn from the vector in
    /// [`Self::conic_frame`], clockwise on the page (counterclockwise when mirrored), in 0..=1. For
    /// diamond gradients it is the size of the square through `p` as a fraction of the one
    /// [`Self::diamond_frame`] gives (1 everywhere for a diamond without a frame).
    pub fn param_at(&self, kind: GradientKind, p: Point) -> f64 {
        if kind == GradientKind::Conic {
            let q = (self.conic_frame().inverse() * p).to_vec2();
            let t = q.y.atan2(q.x) / std::f64::consts::TAU;
            let t = if t < 0.0 { t + 1.0 } else { t };
            return if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        }
        if kind == GradientKind::Diamond {
            let Some(m) = self.diamond_frame() else { return 1.0 };
            let q = (m.inverse() * p).to_vec2();
            let t = q.x.abs() + q.y.abs();
            return if t.is_nan() { 1.0 } else { t };
        }
        let u = self.end - self.start;
        if u.hypot2() < 1e-18 {
            return 0.0;
        }
        if kind != GradientKind::Radial {
            return (p - self.start).dot(u) / u.hypot2();
        }
        let Some(to_unit) = self.unit_frame().map(|m| m.inverse()) else { return 0.0 };
        let q = (to_unit * p).to_vec2();
        let Some(f) = self.focal.map(|f| (to_unit * f).to_vec2()) else { return q.hypot() };
        // The level t through q: |q - f(1 - t)| = t, the root at t >= 0 (|f| < 1).
        let d = q - f;
        let a = f.hypot2() - 1.0;
        if a.abs() < 1e-12 {
            return q.hypot();
        }
        let b = d.dot(f);
        (-b - (b * b - a * d.hypot2()).max(0.0).sqrt()) / a
    }

    /// The map from the unit circle onto a radial's extent ellipse: (1, 0) to the end, (0, 1) to
    /// `aspect` × the radius across the vector. None when the ellipse is flat (no inverse).
    pub fn unit_frame(&self) -> Option<Affine> {
        let u = self.end - self.start;
        (u.hypot2() * self.aspect.abs() > 1e-18).then(|| Affine::new([u.x, u.y, -u.y * self.aspect, u.x * self.aspect, self.start.x, self.start.y]))
    }

    /// The frame a conic gradient sweeps in: its [`Self::unit_frame`], or, when the extent ellipse
    /// is flat or not finite, the unit circle about the start turning from the vector's direction
    /// (from the right when the vector has none), mirrored by a negative aspect. The canvas and
    /// every export draw a conic in this frame.
    pub fn conic_frame(&self) -> Affine {
        if let Some(m) = self.unit_frame().filter(|m| m.is_finite() && m.determinant().abs() > 1e-18) {
            return m;
        }
        if !self.start.is_finite() {
            return Affine::IDENTITY;
        }
        let u = self.end - self.start;
        let len = u.hypot();
        let d = if len.is_finite() && len > 1e-9 { u / len } else { Vec2::new(1.0, 0.0) };
        let s = if self.aspect.is_sign_negative() && !self.aspect.is_nan() { -1.0 } else { 1.0 };
        Affine::new([d.x, d.y, -d.y * s, d.x * s, self.start.x, self.start.y])
    }

    /// Is a conic's sweep mirrored (counterclockwise on the page)?
    pub fn is_mirrored(&self) -> bool {
        self.conic_frame().determinant() < 0.0
    }

    /// A conic gradient as `n` solid wedges around its centre (at most [`MAX_CONIC_WEDGES`]), for
    /// formats without conic gradients: each wedge's outline (the centre, then an arc that reaches
    /// past every corner of `b`) and the turn its colour is sampled at (its middle). With
    /// `overlap` (opaque stops) each wedge runs on to the seam and the next is drawn over it, so no
    /// hairline of what lies below shows between neighbours.
    pub fn conic_wedges(&self, b: Rect, n: usize, overlap: bool) -> Vec<(Vec<Point>, f64)> {
        let n = n.clamp(1, MAX_CONIC_WEDGES);
        let frame = self.conic_frame();
        let r = fan_radius(frame, b);
        (0..n)
            .map(|k| {
                let from = k as f64 / n as f64;
                let to = if overlap { 1.0 } else { (k + 1) as f64 / n as f64 };
                (fan(frame, r, from, to), (k as f64 + 0.5) / n as f64)
            })
            .collect()
    }

    /// The frame a diamond gradient is drawn in: its [`Self::unit_frame`], which maps the square
    /// with corners (±1, 0) and (0, ±1) onto the diamond (its first corner at the end of the
    /// vector). `None` when the square is flat or not finite: such a diamond has no inside, and
    /// every point takes its last stop.
    pub fn diamond_frame(&self) -> Option<Affine> {
        self.unit_frame().filter(|m| m.is_finite() && m.determinant().abs() > 1e-18)
    }

    /// A diamond gradient as four linear gradients, one for each quadrant of its
    /// [`Self::diamond_frame`], for formats without diamond gradients: each quadrant's outline (the
    /// centre, then an arc past every corner of `b`) and the linear placement that equals the
    /// diamond there, in drawing order. The first three run on past their last edge under the next
    /// (and the first back under the last), so no hairline shows between them; where they overlap
    /// translucent stops would add up, so the stops must be opaque. `None` without a frame.
    pub fn diamond_quadrants(&self, b: Rect) -> Option<[(Vec<Point>, GradientGeom); 4]> {
        let frame = self.diamond_frame()?;
        let r = fan_radius(frame, b);
        Some(std::array::from_fn(|k| {
            let first = k as f64 / 4.0;
            let (from, to) = match k {
                0 => (-0.125, 0.375),
                3 => (0.75, 1.0),
                _ => (first, first + 0.375),
            };
            // The quadrant's edge of the square, halfway along whose normal t is 1/2.
            let (sx, sy) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k];
            let mut geom = GradientGeom { start: Point::ORIGIN, end: Point::new(sx / 2.0, sy / 2.0), aspect: 1.0, focal: None };
            geom.transform(frame, GradientKind::Linear);
            (fan(frame, r, from, to), geom)
        }))
    }

    /// The placement whose level `t` is this one's level `k`·`t` (`k` > 0), for a linear, radial or
    /// diamond gradient: the vector `k` times as long from the same start, and for an off-centre
    /// radial the extent ellipse scaled `k` times about the focal point, which stays. A conic keeps
    /// its placement (its level is a turn).
    pub fn levels_scaled(&self, kind: GradientKind, k: f64) -> GradientGeom {
        if kind == GradientKind::Conic || !(k.is_finite() && k > 0.0) {
            return *self;
        }
        let u = self.end - self.start;
        let mut out = *self;
        if kind == GradientKind::Radial
            && let (Some(f), Some(frame)) = (self.focal, self.unit_frame())
        {
            // Level t of an off-centre radial is the extent ellipse scaled by t about the line from
            // the focal point to the centre: the new centre sits on that line, `k` times as far.
            let f = (frame.inverse() * f).to_vec2();
            out.start = frame * (f * (1.0 - k)).to_point();
        }
        out.end = out.start + u * k;
        out
    }

    /// The placement over which one run of the stops of a gradient that repeats `n` times along its
    /// vector lies ([`Self::levels_scaled`] by 1/`n`).
    pub fn period(&self, kind: GradientKind, n: u32) -> GradientGeom {
        self.levels_scaled(kind, 1.0 / f64::from(n.max(1)))
    }

    /// The map that squashes a radial gradient's circle (centre `start`, radius the vector's
    /// length) into its extent ellipse: by `aspect` across the vector, about the centre.
    pub fn radial_squash(&self) -> Affine {
        let angle = (self.end - self.start).atan2();
        let c = self.start.to_vec2();
        Affine::translate(c)
            * Affine::rotate(angle)
            * Affine::scale_non_uniform(1.0, self.aspect.max(1e-3))
            * Affine::rotate(-angle)
            * Affine::translate(-c)
    }

    /// Where a radial gradient's first stop sits: its focal point, else its centre.
    pub fn focal_point(&self) -> Point {
        self.focal.unwrap_or(self.start)
    }

    /// Set the focal point, pulled inside the extent ellipse; one on the centre (or a gradient
    /// with no extent) has none.
    pub fn set_focal(&mut self, f: Option<Point>) {
        self.focal = f.and_then(|f| {
            let m = self.unit_frame()?;
            let q = (m.inverse() * f).to_vec2();
            let r = q.hypot();
            (r > 1e-6).then(|| if r > FOCAL_MAX { m * (q * (FOCAL_MAX / r)).to_point() } else { f })
        });
    }

    /// After a change of the vector or aspect from `before`, put the focal point back where it
    /// was relative to the extent ellipse.
    pub fn keep_focal_from(&mut self, before: &GradientGeom) {
        let rel = before.focal.zip(before.unit_frame()).map(|(f, m)| m.inverse() * f);
        self.focal = None;
        if let (Some(q), Some(m)) = (rel, self.unit_frame()) {
            self.set_focal(Some(m * q));
        }
    }
    pub fn angle_deg(&self) -> f64 {
        let v = self.end - self.start;
        (-v.y).atan2(v.x).to_degrees()
    }
    pub fn length(&self) -> f64 {
        (self.end - self.start).hypot()
    }
}

/// Arc points of [`fan`] are at most this much of a turn apart.
const FAN_ARC: f64 = 1.0 / 32.0;

/// The radius of the unit circle of `frame` at which the chords of [`fan`]'s arcs stay outside
/// every corner of `b`.
fn fan_radius(frame: Affine, b: Rect) -> f64 {
    let to_unit = frame.inverse();
    let corners = [b.origin(), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)];
    let reach = corners.iter().map(|&c| (to_unit * c).to_vec2().hypot()).fold(0.0f64, f64::max).max(1e-6);
    let reach = if reach.is_finite() { reach * 1.01 } else { 1.0 };
    reach / (std::f64::consts::PI * FAN_ARC).cos()
}

/// The sector of `frame`'s unit circle, scaled to radius `r`, from turn `from` to turn `to`
/// (counted from the frame's x axis toward its y axis) as an outline: the centre, then points on
/// the arc at most [`FAN_ARC`] of a turn apart.
fn fan(frame: Affine, r: f64, from: f64, to: f64) -> Vec<Point> {
    let at = |turn: f64| {
        let a = turn * std::f64::consts::TAU;
        frame * Point::new(r * a.cos(), r * a.sin())
    };
    let steps = ((to - from) / FAN_ARC).ceil().max(1.0) as usize;
    let mut pts = Vec::with_capacity(steps + 2);
    pts.push(frame * Point::ORIGIN);
    pts.extend((0..=steps).map(|i| at(from + (to - from) * i as f64 / steps as f64)));
    pts
}

/// `p` moved from box `from` to box `to`, keeping its position relative to the box (along a side
/// `from` has no extent on, its offset from the centre).
fn rebase_point(p: Point, from: Rect, to: Rect) -> Point {
    let axis = |v: f64, a0: f64, a1: f64, b0: f64, b1: f64| {
        if (a1 - a0).abs() > 1e-12 { b0 + (v - a0) / (a1 - a0) * (b1 - b0) } else { v - (a0 + a1) / 2.0 + (b0 + b1) / 2.0 }
    };
    Point::new(axis(p.x, from.x0, from.x1, to.x0, to.x1), axis(p.y, from.y0, from.y1, to.y0, to.y1))
}

/// A gradient applied to a fill or stroke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientPaint {
    pub gradient: Gradient,
    /// None = fit to the object's bounds at `angle` each render (fresh gradients behave like this).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geom: Option<GradientGeom>,
    #[serde(default)]
    pub angle: f64,
    /// Name of the gradient swatch, if linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swatch: Option<String>,
    /// A freeform gradient's points, in the same space as `geom` (None: placed automatically on
    /// the object's box each render, coloured along the stops).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeform: Option<Freeform>,
}

impl GradientPaint {
    pub fn new(gradient: Gradient) -> Self {
        Self { gradient, geom: None, angle: 0.0, swatch: None, freeform: None }
    }
    /// The freeform gradient drawn on box `bounds`: its own points, else the automatic ones
    /// (fitted to the box: [`Freeform::auto`] without a shape to keep them inside).
    pub fn freeform_on(&self, bounds: Rect) -> Cow<'_, Freeform> {
        match &self.freeform {
            Some(f) if !f.points.is_empty() => Cow::Borrowed(f),
            f => Cow::Owned(Freeform {
                mode: f.as_ref().map_or_else(Default::default, |f| f.mode),
                ..Freeform::auto(bounds, &self.gradient, &|_| true)
            }),
        }
    }
    /// Does it carry its own freeform points (rather than placing them on each render)?
    pub fn has_freeform_points(&self) -> bool {
        self.freeform.as_ref().is_some_and(|f| !f.points.is_empty())
    }
    /// Give a freeform gradient without points its automatic ones on `bounds`, kept `inside` the
    /// shape (the Draw mode stays).
    pub fn seed_freeform(&mut self, bounds: Rect, inside: &dyn Fn(Point) -> bool) {
        if self.gradient.kind == GradientKind::Freeform && !self.has_freeform_points() {
            let mode = self.freeform.as_ref().map_or_else(Default::default, |f| f.mode);
            self.set_freeform(Freeform { mode, ..Freeform::auto(bounds, &self.gradient, inside) });
        }
    }
    /// Set the freeform points, with the stops following their colours (what swatch chips,
    /// exports without freeform shading and re-seeding on other art show).
    pub fn set_freeform(&mut self, f: Freeform) {
        self.gradient.stops = f.stops();
        self.freeform = Some(f);
    }
    pub fn resolve(&self, bounds: Rect) -> GradientGeom {
        self.geom.unwrap_or_else(|| GradientGeom::fit(self.gradient.kind, bounds, self.angle))
    }
    /// Is the gradient placed in its paint's space (its vector, and a freeform gradient's points),
    /// rather than fitted to the object's box on each render?
    pub fn is_placed(&self) -> bool {
        self.geom.is_some() && (self.gradient.kind != GradientKind::Freeform || self.has_freeform_points())
    }
    /// Fix an unplaced gradient (geom None) to its fit on `bounds`, so it can follow transforms
    /// that refitting wouldn't reproduce (rotation, shear, non-uniform scale, warps).
    /// Freeform gradients get their automatic points.
    pub fn pin(&mut self, bounds: Rect) {
        if self.geom.is_none() {
            self.geom = Some(self.resolve(bounds));
        }
        self.seed_freeform(bounds, &|_| true);
    }
    /// Move a placed gradient from box `from` to box `to` (see [`GradientGeom::rebase`]).
    pub fn rebase(&mut self, from: Rect, to: Rect) {
        if let Some(g) = &mut self.geom {
            g.rebase(from, to);
        }
        if let Some(f) = &mut self.freeform {
            f.map_points(|p| rebase_point(p, from, to));
        }
    }
    /// Map a placed gradient (and freeform points) through `a` (see [`GradientGeom::transform`]).
    pub fn transform(&mut self, a: Affine) {
        if let Some(g) = &mut self.geom {
            g.transform(a, self.gradient.kind);
        }
        if let Some(f) = &mut self.freeform {
            f.transform(a);
        }
    }
    /// A linear, radial, conic or diamond gradient placed on box `bounds` as a `cols` × `rows` grid
    /// of unpremultiplied RGBA8 pixels over `area`, row by row, each sampled at its centre (colours
    /// as `rgb` gives them, mixed as the renderer mixes them: [`Ramp`]), its spread applied.
    pub fn pixels(&self, bounds: Rect, area: Rect, cols: u16, rows: u16, rgb: &dyn Fn(&Color) -> [f32; 3]) -> impl Iterator<Item = [u8; 4]> + use<> {
        let ramp = Ramp::new(&self.gradient, rgb);
        let (kind, geom, spread) = (self.gradient.kind, self.resolve(bounds), self.gradient.spreader());
        let (cw, ch) = (area.width() / f64::from(cols.max(1)), area.height() / f64::from(rows.max(1)));
        let (x0, y0) = (area.x0, area.y0);
        (0..u32::from(rows)).flat_map(move |j| (0..u32::from(cols)).map(move |i| (i, j))).map(move |(i, j)| {
            let p = Point::new(x0 + (f64::from(i) + 0.5) * cw, y0 + (f64::from(j) + 0.5) * ch);
            let c = ramp.at(spread(geom.param_at(kind, p)) as f32);
            c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
    }
}

/// A gradient's colours ready to be sampled pixel by pixel: its expanded stops
/// ([`Gradient::expanded_stops`]) turned into display RGB once, with colour and opacity mixed
/// linearly between them, each on its own (as the renderer's vector gradients mix them).
pub struct Ramp {
    stops: Vec<(f32, [f32; 4])>,
    /// Are the stops in order (so a binary search finds `t`)?
    sorted: bool,
}

impl Ramp {
    pub fn new(g: &Gradient, rgb: &dyn Fn(&Color) -> [f32; 3]) -> Self {
        let stops = g
            .expanded()
            .map(|(t, c, o, _)| {
                let [r, gr, b] = rgb(&c);
                (t, [r, gr, b, o])
            })
            .collect::<Vec<_>>();
        let sorted = stops.windows(2).all(|w| w[0].0 <= w[1].0);
        Self { stops, sorted }
    }
    /// Unpremultiplied colour and opacity at `t`, padded past the ends (transparent black without
    /// stops).
    pub fn at(&self, t: f32) -> [f32; 4] {
        let Some(&(t0, first)) = self.stops.first() else { return [0.0; 4] };
        if t.partial_cmp(&t0) != Some(std::cmp::Ordering::Greater) {
            return first;
        }
        // Binary search for the first stop at or past `t` (the stops are in order for sorted
        // gradients; a file's unsorted ones fall back to a scan).
        let k =
            if self.sorted { self.stops.partition_point(|s| s.0 < t) } else { self.stops.iter().position(|s| t <= s.0).unwrap_or(self.stops.len()) };
        match (k.checked_sub(1).and_then(|i| self.stops.get(i)), self.stops.get(k)) {
            (Some(&(a, ca)), Some(&(b, cb))) => {
                let u = if b - a > 1e-9 { (t - a) / (b - a) } else { 1.0 };
                std::array::from_fn(|n| ca[n] + (cb[n] - ca[n]) * u)
            }
            _ => self.stops.last().map_or([0.0; 4], |s| s.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_endpoints_and_mid() {
        let g = Gradient::default();
        assert_eq!(g.sample(0.0).0.to_hex(), "#ffffff");
        assert_eq!(g.sample(1.0).0.to_hex(), "#000000");
        let mid = g.sample(0.5).0.to_rgb()[0];
        assert!((mid - 0.5).abs() < 1e-5);
    }

    #[test]
    fn midpoint_shifts() {
        let mut g = Gradient::default();
        g.stops[0].midpoint = 0.25;
        // At t = 0.25 we should be half way.
        assert!((g.sample(0.25).0.to_rgb()[0] - 0.5).abs() < 1e-5);
        assert_eq!(g.expanded_stops().len(), 3);
    }

    #[test]
    fn fit_linear_horizontal() {
        let g = GradientGeom::fit(GradientKind::Linear, Rect::new(0.0, 0.0, 100.0, 50.0), 0.0);
        assert_eq!(g.start, Point::new(0.0, 25.0));
        assert_eq!(g.end, Point::new(100.0, 25.0));
        assert!((g.angle_deg()).abs() < 1e-9);
        let v = GradientGeom::fit(GradientKind::Linear, Rect::new(0.0, 0.0, 100.0, 50.0), 90.0);
        assert!((v.angle_deg() - 90.0).abs() < 1e-9);
        assert!((v.length() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn reverse_stops() {
        let mut g = Gradient::default();
        g.reverse();
        assert_eq!(g.stops[0].color.to_hex(), "#000000");
        assert_eq!(g.stops[0].offset, 0.0);
    }

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-9
    }

    fn linear(start: (f64, f64), end: (f64, f64)) -> GradientGeom {
        GradientGeom { start: start.into(), end: end.into(), aspect: 1.0, focal: None }
    }

    #[test]
    fn rotate_90_gives_vertical_vector() {
        let mut g = linear((0.0, 0.0), (100.0, 0.0));
        g.transform(Affine::rotate(std::f64::consts::FRAC_PI_2), GradientKind::Linear);
        assert!(close(g.start, Point::ZERO) && close(g.end, Point::new(0.0, 100.0)), "{g:?}");
        assert!((g.angle_deg() + 90.0).abs() < 1e-9);
    }

    #[test]
    fn reflect_swaps_start_and_end() {
        let mut g = linear((0.0, 25.0), (100.0, 25.0));
        // Reflect across the vertical axis through x = 50.
        let flip = Affine::translate((50.0, 0.0)) * Affine::scale_non_uniform(-1.0, 1.0) * Affine::translate((-50.0, 0.0));
        g.transform(flip, GradientKind::Linear);
        assert!(close(g.start, Point::new(100.0, 25.0)) && close(g.end, Point::new(0.0, 25.0)), "{g:?}");
    }

    #[test]
    fn non_uniform_scale_turns_a_circle_into_an_ellipse() {
        let mut g = GradientGeom { start: Point::new(10.0, 10.0), end: Point::new(20.0, 10.0), aspect: 1.0, focal: None };
        g.transform(Affine::scale_non_uniform(2.0, 1.0), GradientKind::Radial);
        assert!(close(g.start, Point::new(20.0, 10.0)) && close(g.end, Point::new(40.0, 10.0)), "{g:?}");
        assert!((g.aspect - 0.5).abs() < 1e-9);
        // A vertical vector keeps its axis: the ellipse is twice as wide as the vector is long.
        let mut v = GradientGeom { start: Point::ZERO, end: Point::new(0.0, -10.0), aspect: 1.0, focal: None };
        v.transform(Affine::scale_non_uniform(2.0, 1.0), GradientKind::Radial);
        assert!(close(v.end, Point::new(0.0, -10.0)) && (v.aspect - 2.0).abs() < 1e-9, "{v:?}");
    }

    #[test]
    fn samples_follow_shear_and_rotation() {
        let shear = Affine::new([1.0, 0.3, 0.7, 1.2, 15.0, -4.0]) * Affine::rotate(0.4);
        for kind in [GradientKind::Linear, GradientKind::Radial] {
            let g = GradientGeom { start: Point::new(30.0, 40.0), end: Point::new(80.0, 55.0), aspect: 0.6, focal: None };
            let mut m = g;
            m.transform(shear, kind);
            for p in [Point::new(30.0, 40.0), Point::new(55.0, 70.0), Point::new(90.0, 10.0), Point::new(-20.0, 48.0)] {
                let (a, b) = (g.param_at(kind, p), m.param_at(kind, shear * p));
                assert!((a - b).abs() < 1e-9, "{kind:?} at {p:?}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn radial_fit_uses_the_angle_and_param_honours_aspect() {
        let b = Rect::new(0.0, 0.0, 100.0, 60.0);
        let g = GradientGeom::fit(GradientKind::Radial, b, 90.0);
        assert!(close(g.start, Point::new(50.0, 30.0)) && close(g.end, Point::new(50.0, -20.0)), "end above the centre: {g:?}");
        let e = GradientGeom { start: Point::ZERO, end: Point::new(10.0, 0.0), aspect: 0.5, focal: None };
        assert!((e.param_at(GradientKind::Radial, Point::new(0.0, 5.0)) - 1.0).abs() < 1e-12);
        assert!((e.param_at(GradientKind::Radial, Point::new(5.0, 0.0)) - 0.5).abs() < 1e-12);
        assert!((e.param_at(GradientKind::Linear, Point::new(5.0, 7.0)) - 0.5).abs() < 1e-12);
    }

    fn g3() -> Gradient {
        let mut g = Gradient::default();
        g.stops.insert(1, GradientStop::new(0.5, Color::rgb(1.0, 0.0, 0.0)));
        g
    }

    #[test]
    fn insert_samples_color_and_sorts() {
        let g = Gradient::default();
        let (stops, i) = insert_stop(&g, 0.25);
        assert_eq!(stops.len(), 3);
        assert_eq!(i, 1);
        let r = stops[1].color.to_rgb()[0];
        assert!((r - 0.75).abs() < 1e-4, "sampled {r}");
        let (stops, i) = insert_stop(&g, 2.0);
        assert_eq!(i, 2);
        assert_eq!(stops[2].offset, 1.0);
    }

    #[test]
    fn remove_keeps_two() {
        let g = g3();
        let v = remove_stop(&g.stops, 1).unwrap();
        assert_eq!(v.len(), 2);
        assert!(remove_stop(&v, 0).is_none());
        assert!(remove_stop(&g.stops, 9).is_none());
    }

    #[test]
    fn move_reorders_and_tracks_index() {
        let g = g3();
        let (v, i) = move_stop(&g.stops, 0, 0.8);
        assert_eq!(i, 1);
        assert_eq!(v[1].color.to_hex(), "#ffffff");
        assert!(v.windows(2).all(|w| w[0].offset <= w[1].offset));
        let (v, i) = move_stop(&g.stops, 1, -3.0);
        // Clamped to 0 and placed after the existing stop at 0.
        assert_eq!((i, v[i].offset, v[i].color.to_hex()), (1, 0.0, "#ff0000".to_string()));
    }

    #[test]
    fn duplicate_copies_the_stop_to_a_new_offset() {
        let g = g3();
        let (v, i) = duplicate_stop(&g.stops, 1, 0.9);
        assert_eq!((v.len(), i, v[i].offset, v[i].color.to_hex()), (4, 2, 0.9, "#ff0000".to_string()));
        assert_eq!(v[1], g.stops[1], "the original stays");
        assert_eq!(duplicate_stop(&g.stops, 7, 0.5).0, g.stops);
    }

    #[test]
    fn swap_exchanges_only_the_colours() {
        let mut g = g3();
        g.stops[0].opacity = 0.25;
        let v = swap_stop_colors(&g.stops, 0, 1);
        assert_eq!((v[0].color.to_hex(), v[1].color.to_hex()), ("#ff0000".to_string(), "#ffffff".to_string()));
        assert_eq!((v[0].offset, v[0].opacity, v[1].offset, v[1].opacity), (0.0, 0.25, 0.5, 1.0));
        assert_eq!(swap_stop_colors(&g.stops, 0, 9), g.stops);
    }

    #[test]
    fn midpoint_math() {
        let g = g3();
        assert_eq!(midpoint_pos(&g.stops, 0), Some(0.25));
        assert_eq!(midpoint_pos(&g.stops, 2), None);
        let m = midpoint_from_pos(&g.stops, 1, 0.6).unwrap();
        assert!((m - 0.2).abs() < 1e-5);
        assert_eq!(midpoint_from_pos(&g.stops, 1, 0.51).unwrap(), 0.13);
        let v = set_midpoint(&g.stops, 0, 0.99);
        assert_eq!(v[0].midpoint, 0.87);
    }

    #[test]
    fn rebase_keeps_relative_positions() {
        let mut g = GradientGeom { start: Point::new(110.0, 150.0), end: Point::new(190.0, 120.0), aspect: 0.5, focal: None };
        g.rebase(Rect::new(100.0, 100.0, 200.0, 200.0), Rect::new(500.0, 0.0, 700.0, 50.0));
        assert!(close(g.start, Point::new(520.0, 25.0)) && close(g.end, Point::new(680.0, 10.0)) && g.aspect == 0.5, "{g:?}");
        // A box without height (a horizontal line) keeps the offset from its centre line.
        let mut h = GradientGeom { start: Point::new(0.0, 12.0), end: Point::new(10.0, 10.0), aspect: 1.0, focal: None };
        h.rebase(Rect::new(0.0, 10.0, 10.0, 10.0), Rect::new(0.0, 0.0, 20.0, 40.0));
        assert!(close(h.start, Point::new(0.0, 22.0)) && close(h.end, Point::new(20.0, 20.0)), "{h:?}");
        // Unplaced paints have nothing to move.
        let mut p = GradientPaint::new(Gradient::default());
        p.rebase(Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(5.0, 5.0, 9.0, 9.0));
        assert_eq!(p.geom, None);
    }

    #[test]
    fn pin_fixes_the_fit_once() {
        let mut p = GradientPaint::new(Gradient::default());
        p.angle = 90.0;
        let b = Rect::new(0.0, 0.0, 100.0, 50.0);
        p.pin(b);
        assert_eq!(p.geom, Some(GradientGeom::fit(GradientKind::Linear, b, 90.0)));
        p.pin(Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(p.geom, Some(GradientGeom::fit(GradientKind::Linear, b, 90.0)));
    }

    /// A 100 pt circle at (200, 200) with its focal point 40 pt left of the centre.
    fn off_centre() -> GradientGeom {
        let mut g = GradientGeom { start: Point::new(200.0, 200.0), end: Point::new(300.0, 200.0), aspect: 1.0, focal: None };
        g.set_focal(Some(Point::new(160.0, 200.0)));
        g
    }

    #[test]
    fn focal_round_trips_through_serde_and_defaults_to_none() {
        let g = off_centre();
        let s = serde_json::to_string(&g).unwrap();
        assert!(s.contains("\"focal\""), "{s}");
        assert_eq!(serde_json::from_str::<GradientGeom>(&s).unwrap(), g);
        // Placements saved before focal points existed load centred, and centred ones write none.
        let old: GradientGeom = serde_json::from_str(r#"{"start":{"x":0.0,"y":0.0},"end":{"x":1.0,"y":0.0}}"#).unwrap();
        assert_eq!((old.focal, old.aspect), (None, 1.0));
        assert!(!serde_json::to_string(&old).unwrap().contains("focal"));
    }

    #[test]
    fn focal_follows_transforms_and_rebases() {
        let mut g = off_centre();
        let a = Affine::translate((10.0, -5.0)) * Affine::rotate(0.7) * Affine::scale_non_uniform(2.0, 0.5);
        let f = a * g.focal.unwrap();
        g.transform(a, GradientKind::Radial);
        assert!(close(g.focal.unwrap(), f), "{g:?}");
        // Still at the same parameter: the first stop.
        assert!(g.param_at(GradientKind::Radial, f).abs() < 1e-9);
        let mut h = off_centre();
        h.rebase(Rect::new(100.0, 100.0, 300.0, 300.0), Rect::new(0.0, 0.0, 100.0, 100.0));
        assert!(close(h.focal.unwrap(), Point::new(30.0, 50.0)) && close(h.start, Point::new(50.0, 50.0)), "{h:?}");
    }

    #[test]
    fn param_runs_from_the_focal_point_to_the_ellipse() {
        let g = off_centre();
        let t = |x: f64, y: f64| g.param_at(GradientKind::Radial, Point::new(x, y));
        assert!(t(160.0, 200.0).abs() < 1e-9);
        // The extent circle is the last stop all round.
        for a in [0.0f64, 1.0, 2.5, 4.0] {
            let p = Point::new(200.0 + 100.0 * a.cos(), 200.0 + 100.0 * a.sin());
            assert!((g.param_at(GradientKind::Radial, p) - 1.0).abs() < 1e-9, "{a}");
        }
        // The centre lies on the level-2/7 circle: centred 2/7 of the way back to the focal point
        // (0.4 of the radius off), with a radius of 2/7.
        assert!((t(200.0, 200.0) - 2.0 / 7.0).abs() < 1e-9, "{}", t(200.0, 200.0));
        assert!(t(180.0, 200.0) < t(220.0, 200.0), "nearer the focal side is earlier");
        assert_eq!(GradientGeom { focal: None, ..g }.param_at(GradientKind::Radial, Point::new(250.0, 200.0)), 0.5);
    }

    #[test]
    fn focal_is_kept_inside_the_ellipse_and_follows_its_reshaping() {
        let mut g = off_centre();
        g.set_focal(Some(Point::new(500.0, 200.0)));
        assert!(close(g.focal.unwrap(), Point::new(299.0, 200.0)), "pulled inside: {g:?}");
        g.set_focal(Some(Point::new(200.0, 200.0)));
        assert_eq!(g.focal, None, "on the centre: centred");
        // A new vector and aspect keep it in its place in the ellipse.
        let before = off_centre();
        let mut h = GradientGeom { start: Point::new(0.0, 0.0), end: Point::new(0.0, 50.0), aspect: 0.5, focal: None };
        h.keep_focal_from(&before);
        assert!(close(h.focal.unwrap(), Point::new(0.0, -20.0)), "{h:?}");
    }

    #[test]
    fn kinds_methods_and_spreads_parse() {
        assert_eq!(GradientKind::parse("CONIC"), Some(GradientKind::Conic));
        assert_eq!(GradientKind::parse("angle"), Some(GradientKind::Conic));
        assert_eq!(GradientKind::parse("diamond"), Some(GradientKind::Diamond));
        for m in GradientMethod::ALL {
            assert_eq!(GradientMethod::parse(m.id()), Some(m));
            assert_eq!(GradientMethod::parse(m.label()), Some(m));
        }
        assert_eq!(GradientMethod::parse("hue_counterclockwise"), Some(GradientMethod::HueCounterclockwise));
        assert_eq!(GradientMethod::parse("oklab"), Some(GradientMethod::Perceptual));
        assert_eq!(GradientMethod::parse("hue"), None);
        assert_eq!(GradientSpread::parse("Reflect"), Some(GradientSpread::Reflect));
    }

    #[test]
    fn options_round_trip_and_old_files_load_classic_padded() {
        let mut g = Gradient::new(GradientKind::Conic, Gradient::default().stops);
        g.method = GradientMethod::HueClockwise;
        g.spread = GradientSpread::Reflect;
        g.repeats = 4;
        let s = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Gradient>(&s).unwrap(), g);
        let plain = serde_json::to_string(&Gradient::default()).unwrap();
        assert!(!plain.contains("method") && !plain.contains("spread") && !plain.contains("repeats"), "{plain}");
        let odd: Gradient = serde_json::from_str(r#"{"kind":"Linear","stops":[],"spread":"Spiral","repeats":1e9}"#).unwrap();
        assert_eq!((odd.spread, odd.repeats), (GradientSpread::Pad, MAX_REPEATS));
    }

    fn hue(c: Color) -> f32 {
        c.to_hsb()[0]
    }

    #[test]
    fn hue_mixing_turns_the_wheel_the_chosen_way() {
        let (red, blue) = (Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 0.0, 1.0));
        // Clockwise (falling hue) from red at 0° to blue at 240° goes through magenta at 300°.
        assert!((hue(hue_mix(&red, &blue, 0.5, false)) - 300.0).abs() < 0.5);
        // Counterclockwise rises through yellow and green: 120° halfway.
        assert!((hue(hue_mix(&red, &blue, 0.5, true)) - 120.0).abs() < 0.5);
        // A grey takes the other colour's hue: it only changes in saturation.
        let g = hue_mix(&Color::rgb(0.5, 0.5, 0.5), &blue, 0.5, true);
        assert!((hue(g) - 240.0).abs() < 0.5, "{g:?}");
        // Black darkens the colour rather than greying it.
        let k = hue_mix(&Color::BLACK, &red, 0.5, false).to_rgb();
        assert!((k[0] - 0.5).abs() < 1e-3 && k[1] < 1e-3 && k[2] < 1e-3, "{k:?}");
        // The same hue never turns the wheel.
        let pink = hue_mix(&red, &Color::rgb(1.0, 0.5, 0.5), 0.5, true);
        assert!(hue(pink) < 1.0 || hue(pink) > 359.0, "{pink:?}");
    }

    #[test]
    fn a_hue_gradient_expands_to_stops_on_its_curve() {
        let mut g = Gradient::new(
            GradientKind::Linear,
            vec![GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)), GradientStop::new(1.0, Color::rgb(1.0, 0.0, 0.0))],
        );
        g.stops[1].color = Color::rgb(0.0, 0.0, 1.0);
        g.method = GradientMethod::HueCounterclockwise;
        let ex = g.expanded_stops();
        assert!(ex.len() > 4, "{}", ex.len());
        // Mixed linearly between the expanded stops, every sample stays within a level of the curve.
        for k in 0..=200 {
            let t = k as f32 / 200.0;
            let want = g.sample(t).0.to_rgb();
            let i = ex.iter().position(|s| s.0 >= t).unwrap().max(1);
            let (a, b) = (&ex[i - 1], &ex[i]);
            let u = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1.0 };
            let got = a.1.lerp(&b.1, u).to_rgb();
            assert!((0..3).all(|c| (want[c] - got[c]).abs() < 1.0 / 255.0), "t {t}: {want:?} vs {got:?}");
        }
        // Reversed, the hue runs the other way, so the colours are the same ones mirrored.
        let mut r = g.clone();
        r.reverse();
        assert_eq!(r.method, GradientMethod::HueClockwise);
        let (p, q) = (g.sample(0.3).0.to_rgb(), r.sample(0.7).0.to_rgb());
        assert!((0..3).all(|c| (p[c] - q[c]).abs() < 1e-4), "{p:?} {q:?}");
    }

    #[test]
    fn perceptual_mixing_is_brighter_than_rgb_between_blue_and_yellow() {
        let (b, y) = (Color::rgb(0.0, 0.0, 1.0), Color::rgb(1.0, 1.0, 0.0));
        let l = |c: Color| crate::libraries::to_oklab(&c)[0];
        let (rgb, ok) = (GradientMethod::Classic.mix(&b, &y, 0.5), GradientMethod::Perceptual.mix(&b, &y, 0.5));
        assert!(l(ok) > l(rgb) + 0.05, "{} {}", l(ok), l(rgb));
    }

    #[test]
    fn spread_repeats_and_reflects_the_parameter() {
        let mut g = Gradient::default();
        assert_eq!(g.spread_param(1.7), 1.7);
        g.spread = GradientSpread::Repeat;
        g.repeats = 2;
        assert!((g.spread_param(0.3) - 0.6).abs() < 1e-12 && (g.spread_param(0.8) - 0.6).abs() < 1e-12);
        g.spread = GradientSpread::Reflect;
        assert!((g.spread_param(0.8) - 0.4).abs() < 1e-12 && (g.spread_param(-0.1) - 0.2).abs() < 1e-12);
        g.kind = GradientKind::Freeform;
        assert_eq!(g.painted_spread(), (GradientSpread::Pad, 1));
    }

    #[test]
    fn conic_turns_clockwise_from_the_vector_and_mirrors() {
        let g = GradientGeom { start: Point::new(10.0, 10.0), end: Point::new(20.0, 10.0), aspect: 1.0, focal: None };
        let t = |g: &GradientGeom, x: f64, y: f64| g.param_at(GradientKind::Conic, Point::new(x, y));
        // y grows down the page: below the centre is a quarter turn clockwise.
        assert!((t(&g, 10.0, 20.0) - 0.25).abs() < 1e-12 && (t(&g, 0.0, 10.0) - 0.5).abs() < 1e-12);
        let mut m = g;
        m.transform(Affine::scale_non_uniform(1.0, -1.0), GradientKind::Conic);
        assert!(m.aspect < 0.0 && m.is_mirrored(), "{m:?}");
        // Mirrored, every point keeps its level.
        for (x, y) in [(13.0, 17.0), (2.0, 4.0), (19.0, 9.0)] {
            assert!((t(&g, x, y) - t(&m, x, -y)).abs() < 1e-9);
        }
        // Without extent it still sweeps from the vector's direction.
        let flat = GradientGeom { aspect: 0.0, ..g };
        assert!((t(&flat, 10.0, 30.0) - 0.25).abs() < 1e-12);
    }

    #[test]
    fn diamond_levels_are_squares_and_follow_transforms() {
        let g = GradientGeom { start: Point::new(0.0, 0.0), end: Point::new(10.0, 0.0), aspect: 1.0, focal: None };
        let t = |g: &GradientGeom, p: Point| g.param_at(GradientKind::Diamond, p);
        assert!((t(&g, Point::new(5.0, 5.0)) - 1.0).abs() < 1e-12 && (t(&g, Point::new(0.0, 5.0)) - 0.5).abs() < 1e-12);
        let a = Affine::translate((4.0, -3.0)) * Affine::rotate(0.6) * Affine::scale(2.0);
        let mut m = g;
        m.transform(a, GradientKind::Diamond);
        for p in [Point::new(3.0, 1.0), Point::new(-7.0, 2.0), Point::new(0.5, -9.0)] {
            assert!((t(&g, p) - t(&m, a * p)).abs() < 1e-9);
        }
        // The fit reaches the box's corners: every corner is on or inside the last level.
        let b = Rect::new(0.0, 0.0, 100.0, 40.0);
        let f = GradientGeom::fit(GradientKind::Diamond, b, 30.0);
        let worst = [Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 40.0), Point::new(0.0, 40.0)]
            .map(|p| t(&f, p))
            .into_iter()
            .fold(0.0, f64::max);
        assert!((worst - 1.0).abs() < 1e-9, "{worst}");
    }

    #[test]
    fn diamond_quadrants_equal_the_diamond() {
        let g = GradientGeom { start: Point::new(50.0, 40.0), end: Point::new(80.0, 50.0), aspect: 0.6, focal: None };
        let quads = g.diamond_quadrants(Rect::new(0.0, 0.0, 100.0, 80.0)).unwrap();
        for p in [Point::new(70.0, 47.0), Point::new(45.0, 60.0), Point::new(20.0, 30.0), Point::new(60.0, 10.0)] {
            // The quadrant a point lies in, by its angle in the diamond's frame.
            let q = (g.diamond_frame().unwrap().inverse() * p).to_vec2();
            let turn = (q.y.atan2(q.x) / std::f64::consts::TAU).rem_euclid(1.0);
            let k = (turn * 4.0) as usize;
            let lin = quads[k].1.param_at(GradientKind::Linear, p);
            assert!((lin - g.param_at(GradientKind::Diamond, p)).abs() < 1e-9, "{p:?} quadrant {k}");
        }
    }

    #[test]
    fn conic_wedges_cover_the_box() {
        let g = GradientGeom { start: Point::new(50.0, 50.0), end: Point::new(60.0, 50.0), aspect: 1.0, focal: None };
        let w = g.conic_wedges(Rect::new(0.0, 0.0, 100.0, 100.0), 8, false);
        assert_eq!(w.len(), 8);
        assert!((w[0].1 - 1.0 / 16.0).abs() < 1e-12);
        let far = w.iter().flat_map(|(pts, _)| pts.iter().skip(1)).map(|p| p.distance(g.start)).fold(f64::INFINITY, f64::min);
        assert!(far > 50.0 * 2f64.sqrt(), "{far}");
    }
}
