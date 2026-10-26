//! The lights of a [`Lighting`] for the ray tracer: each light a distant disc (the sun) of a small angular size,
//! so shadows have soft edges, and the ambient light a sky all round: bright above, a lighter horizon, a dark
//! floor below, the surroundings the vector drawing's shiny materials reflect.

use super::view::TraceView;
use super::{linear, scale, to_world};
use crate::{Lighting, V3, dot, unit};

/// The angular radius of a light, in degrees: its shadows' softness.
const SUN_RADIUS: f64 = 3.5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sun {
    /// Towards the light, in the scene's space (unit).
    pub dir: V3,
    /// The light it gives a surface facing it (linear RGB; a white surface facing it shows this, π-normalised).
    pub irradiance: [f64; 3],
    pub cos_max: f64,
}

/// The lights, ready to trace.
#[derive(Clone, Debug)]
pub struct TraceLights {
    pub(crate) suns: Vec<Sun>,
    pub(crate) ambient: f64,
    /// The highlight's strength (0–1) and the surface's roughness (GGX α) the key light's highlight asks for.
    pub(crate) gloss: (f64, f64),
    view: TraceView,
}

impl TraceLights {
    /// `lighting` (its directions fixed to the viewer) as seen through `view`.
    pub fn new(lighting: &Lighting, view: &TraceView) -> TraceLights {
        let amb = if lighting.ambient.is_finite() { lighting.ambient.clamp(0.0, 1.0) } else { 0.5 };
        let suns = lighting
            .lights
            .iter()
            .filter_map(|l| {
                let dir = unit(view.view_to_scene(unit(l.dir)?))?;
                let k = (1.0 - amb) * if l.intensity.is_finite() { l.intensity.clamp(0.0, 4.0) } else { 0.0 };
                Some(Sun { dir, irradiance: scale(linear(l.color), k * std::f64::consts::PI), cos_max: SUN_RADIUS.to_radians().cos() })
            })
            .collect();
        let gloss = lighting.lights.first().map_or((0.0, 0.5), |l| {
            let size = if l.highlight_size.is_finite() { l.highlight_size.clamp(0.0, 1.0) } else { 0.9 };
            // the vector drawing's highlight sharpness (a Blinn–Phong exponent) as a GGX roughness
            let shininess = 4.0 + (1.0 - size).powi(2) * 400.0 + (1.0 - size) * 40.0;
            (if l.highlight.is_finite() { l.highlight.clamp(0.0, 1.0) } else { 0.6 }, (2.0 / (shininess + 2.0)).sqrt())
        });
        TraceLights { suns, ambient: amb, gloss, view: *view }
    }

    /// The sky's light arriving from direction `d` (in the scene's space).
    pub(crate) fn sky(&self, d: V3) -> [f64; 3] {
        let up = -self.view.scene_to_view(d)[1]; // y points down
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
        let (sky, horizon, floor) = ([1.0, 1.0, 1.0], [0.86, 0.87, 0.9], [0.32, 0.32, 0.34]);
        let c = if up >= 0.0 { mix(horizon, sky, up.powf(0.6)) } else { mix(horizon, floor, (-up).powf(0.5)) };
        scale(c, self.ambient)
    }

    /// A direction towards `sun`, spread over its disc by the sample (`u`, `v`).
    pub(crate) fn toward(sun: &Sun, u: f64, v: f64) -> V3 {
        let cos = 1.0 - u * (1.0 - sun.cos_max);
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        let phi = 2.0 * std::f64::consts::PI * v;
        let d = to_world([sin * phi.cos(), sin * phi.sin(), cos], sun.dir);
        if dot(d, sun.dir) > 0.0 { d } else { sun.dir }
    }
}
