//! Raster (painted) effects: descriptions for the renderer.

use serde_json::Value;
use splinx_doc::Effect;
use splinx_doc::color::{BlendMode, Color};

use splinx_geom::Rect;

use crate::merged_params;
use crate::svg_filter::{SVG_FILTER, SvgFilterFx};
use crate::util::*;

/// A painted effect, in document units. `blur` is Illustrator's blur distance; the renderer uses
/// a Gaussian with σ = blur / 2 (so the visible spread is about 1.5 × blur).
#[derive(Clone, Debug, PartialEq)]
pub enum RasterFx {
    DropShadow {
        mode: BlendMode,
        opacity: f32,
        dx: f64,
        dy: f64,
        blur: f64,
        color: Color,
    },
    OuterGlow {
        mode: BlendMode,
        opacity: f32,
        blur: f64,
        color: Color,
    },
    InnerGlow {
        mode: BlendMode,
        opacity: f32,
        blur: f64,
        color: Color,
        center: bool,
    },
    /// Soften the object's edges inward over `radius`.
    Feather {
        radius: f64,
    },
    /// Blur the whole object (σ = radius / 2).
    GaussianBlur {
        radius: f64,
    },
    /// Blur the whole object by a radius that changes across the page (depth of field along a
    /// member reaching through depth).
    DepthBlur(RadiusField),
    /// An SVG filter run on the object's pixels (see [`crate::svg_filter`]).
    SvgFilter(Box<SvgFilterFx>),
}

/// The id of the blur whose radius changes across the page ([`RasterFx::DepthBlur`]). A 3D scene
/// gives it to a member reaching through depth; its parameters are a [`RadiusField`]'s.
pub const DEPTH_BLUR: &str = "blur.depth";

/// A blur radius (pt) that changes linearly across the page and is clamped to the range it takes
/// over the object: $r(q) = \min(\max(\lvert \rho + g \cdot (q - c)\rvert, r_0), r_1)$ with the
/// radius $\rho$ at the point $c$ (`at`), its slope $g$ (pt of radius per pt) and the range
/// `min`..`max`. The absolute value lets the radius fall to 0 at the focus and grow on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusField {
    pub at: [f64; 2],
    pub slope: [f64; 2],
    pub radius: f64,
    pub min: f64,
    pub max: f64,
}

impl RadiusField {
    /// The field of `blur.depth` parameters `p`.
    pub fn of(p: &Value) -> RadiusField {
        let pair = |k: &str| {
            let a = p.get(k).and_then(Value::as_array);
            let f = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            [f(0), f(1)]
        };
        let max = num(p, "max", 0.0).clamp(0.0, 1000.0);
        RadiusField { at: pair("at"), slope: pair("slope"), radius: num(p, "radius", 0.0), min: num(p, "min", 0.0).clamp(0.0, max), max }
    }

    /// The parameters of `blur.depth` for this field.
    pub fn params(&self) -> Value {
        serde_json::json!({ "at": self.at, "slope": self.slope, "radius": self.radius, "min": self.min, "max": self.max })
    }

    /// The signed radius at `q` before the absolute value and the clamp: linear in `q`.
    pub fn signed(&self, q: [f64; 2]) -> f64 {
        self.radius + self.slope[0] * (q[0] - self.at[0]) + self.slope[1] * (q[1] - self.at[1])
    }

    /// The radius at `q`.
    pub fn at(&self, q: [f64; 2]) -> f64 {
        let r = self.signed(q).abs();
        if r.is_finite() { r.clamp(self.min, self.max) } else { self.max }
    }

    /// The field carried along when the page moves by `a`, radii as they are (a scene's lens):
    /// the point moves with the page and the slope by the inverse transpose of `a`'s linear part
    /// (divided by the scale for a uniform one), so each piece of art keeps its radius.
    pub fn moved(&self, a: kurbo::Affine) -> RadiusField {
        let p = a * kurbo::Point::new(self.at[0], self.at[1]);
        // the slope is a covector: it maps by the inverse transpose of the linear part
        let inv = a.inverse().as_coeffs();
        let g = [self.slope[0] * inv[0] + self.slope[1] * inv[1], self.slope[0] * inv[2] + self.slope[1] * inv[3]];
        RadiusField { at: [p.x, p.y], slope: g, ..*self }
    }
}

impl RasterFx {
    /// Painted below the object (shadows, outer glows)?
    pub fn is_below(&self) -> bool {
        matches!(self, RasterFx::DropShadow { .. } | RasterFx::OuterGlow { .. })
    }
    /// How far this effect reaches beyond the geometry.
    pub fn outset(&self) -> f64 {
        match self {
            RasterFx::DropShadow { dx, dy, blur, .. } => dx.abs().max(dy.abs()) + 1.5 * blur,
            RasterFx::OuterGlow { blur, .. } => 1.5 * blur,
            RasterFx::InnerGlow { .. } | RasterFx::Feather { .. } => 0.0,
            RasterFx::GaussianBlur { radius } => 1.5 * radius,
            RasterFx::DepthBlur(f) => 1.5 * f.max,
            // Its region depends on the object's box: see [`Self::outset_around`].
            RasterFx::SvgFilter(f) => f.reach(Rect::ZERO).unwrap_or(0.0),
        }
    }

    /// How far this effect reaches beyond `bounds`, the object's box (an SVG filter draws over
    /// its whole region, which is measured against the box).
    pub fn outset_around(&self, bounds: Rect) -> f64 {
        match self {
            RasterFx::SvgFilter(f) => {
                let r = f.region(bounds);
                [bounds.x0 - r.x0, bounds.y0 - r.y0, r.x1 - bounds.x1, r.y1 - bounds.y1].into_iter().fold(0.0, f64::max)
            }
            fx => fx.outset(),
        }
    }
}

/// The most blur levels a blur whose radius changes is mixed from.
pub const MAX_BLUR_LEVELS: usize = 8;

/// The Gaussian σ of the levels a blur whose σ runs from `lo` to `hi` is mixed from: about 1 apart (a pixel in the
/// renderer, a point in SVG), closer together towards the sharp end where a step shows most, at most
/// [`MAX_BLUR_LEVELS`]; one level when σ hardly changes.
pub fn blur_levels(lo: f64, hi: f64) -> Vec<f64> {
    let span = hi - lo;
    if span.is_nan() || span <= 1e-3 {
        return vec![lo.max(0.0)];
    }
    let n = (span.ceil() as usize + 1).clamp(2, MAX_BLUR_LEVELS);
    (0..n).map(|k| lo + span * (k as f64 / (n - 1) as f64).powf(1.5)).collect()
}

/// The weight of level `k` of `levels` ([`blur_levels`]) where the blur's σ is `s`: a hat rising from the level below
/// and falling to the level above (a linear B-spline), so the weights at any σ sum to 1 ($\sum_i w_i = 1$), σ held
/// to the levels' range.
pub fn level_weight(levels: &[f64], k: usize, s: f64) -> f64 {
    let s = s.clamp(levels[0], levels[levels.len() - 1]);
    let here = levels[k];
    if k > 0 && s < here {
        let below = levels[k - 1];
        return if s <= below { 0.0 } else { (s - below) / (here - below) };
    }
    if k + 1 < levels.len() && s > here {
        let above = levels[k + 1];
        return if s >= above { 0.0 } else { (above - s) / (above - here) };
    }
    1.0
}

/// Parse a blend mode name (`"multiply"`, `"Screen"`, `"color-burn"`…).
pub fn blend_mode(s: &str) -> BlendMode {
    let key: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    BlendMode::ALL.iter().copied().find(|m| format!("{m:?}").to_ascii_lowercase() == key).unwrap_or(BlendMode::Normal)
}

/// An effect's `color` parameter (`"#rrggbb"`, `[r, g, b]` 0..1 or a colour object).
pub(crate) fn color_param(p: &Value, default: Color) -> Color {
    match p.get("color") {
        Some(Value::String(s)) => Color::from_hex(s).unwrap_or(default),
        Some(Value::Array(a)) if a.len() >= 3 => {
            let f = |i: usize| a[i].as_f64().unwrap_or(0.0) as f32;
            Color::rgb(f(0), f(1), f(2))
        }
        Some(v @ Value::Object(_)) => serde_json::from_value(v.clone()).unwrap_or(default),
        _ => default,
    }
}

fn opacity(p: &Value) -> f32 {
    (num(p, "opacity", 75.0) / 100.0).clamp(0.0, 1.0) as f32
}

/// The visible raster effects of `effects`, in stack order.
pub fn raster_effects(effects: &[Effect]) -> Vec<RasterFx> {
    effects
        .iter()
        .filter(|e| e.visible)
        .filter_map(|e| {
            let p = merged_params(&e.id, &e.params);
            let blur = num(&p, "blur", 5.0).clamp(0.0, 1000.0);
            Some(match e.id.as_str() {
                "stylize.dropShadow" => RasterFx::DropShadow {
                    mode: blend_mode(text(&p, "mode", "multiply")),
                    opacity: opacity(&p),
                    dx: num(&p, "x", 7.0).clamp(-1e4, 1e4),
                    dy: num(&p, "y", 7.0).clamp(-1e4, 1e4),
                    blur,
                    color: color_param(&p, Color::BLACK),
                },
                "stylize.outerGlow" => RasterFx::OuterGlow {
                    mode: blend_mode(text(&p, "mode", "screen")),
                    opacity: opacity(&p),
                    blur,
                    color: color_param(&p, Color::rgb(1.0, 1.0, 0.0)),
                },
                "stylize.innerGlow" => RasterFx::InnerGlow {
                    mode: blend_mode(text(&p, "mode", "screen")),
                    opacity: opacity(&p),
                    blur,
                    color: color_param(&p, Color::WHITE),
                    center: text(&p, "source", "edge").eq_ignore_ascii_case("center"),
                },
                "stylize.feather" => RasterFx::Feather { radius: num(&p, "radius", 5.0).clamp(0.0, 1000.0) },
                "blur.gaussian" => RasterFx::GaussianBlur { radius: num(&p, "radius", 5.0).clamp(0.0, 1000.0) },
                DEPTH_BLUR => RasterFx::DepthBlur(RadiusField::of(&p)),
                SVG_FILTER => RasterFx::SvgFilter(Box::new(SvgFilterFx::of(&p)?)),
                _ => return None,
            })
        })
        .collect()
}

/// How far the visible raster effects of `effects` paint beyond the (effected) geometry, in
/// document units. Geometry effects are accounted for by evaluating them.
pub fn outset(effects: &[Effect]) -> f64 {
    raster_effects(effects).iter().map(RasterFx::outset).fold(0.0, f64::max)
}

/// [`outset`] for an object whose box is `bounds`: SVG filters reach to the edges of their regions.
pub fn outset_around(effects: &[Effect], bounds: Rect) -> f64 {
    raster_effects(effects).iter().map(|f| f.outset_around(bounds)).fold(0.0, f64::max)
}
