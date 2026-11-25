//! What a solid is made of ([`Material`]): how light reflects from it and how much shows through.
//!
//! - **Plastic** (the default): the colour lit by the lights, with a white highlight.
//! - **Matte**: the same without the highlight.
//! - **Metal**: its surroundings (a soft studio sky above, a dark floor below) and a sharp highlight reflected in
//!   its colour, whitening towards grazing angles.
//! - **Glass**: nearly clear, tinted by the colour; it reflects more and becomes opaque at grazing
//!   angles (Fresnel, Schlick's approximation), shows its surroundings and a sharp highlight, and
//!   its far side shows through.
//! - **Jelly**: coloured and translucent; light wraps round it (a soft, subsurface look) with a
//!   wide, gentle sheen.
//!
//! [`shade_material`] gives a colour and an opacity per point; [`Material::transparent`] tells
//! the drawing to keep the faces turned away (seen through the front).

use crate::{Lighting, V3, dot, unit};

/// The kinds of material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaterialKind {
    #[default]
    Plastic,
    Matte,
    Metal,
    Glass,
    /// Still water: nearly clear and lightly tinted, mirror-like at grazing angles, with a sharp glint.
    Water,
    Jelly,
}

impl MaterialKind {
    /// Parse a name (`plastic`, `matte`, `metal`, `glass`, `jelly`; any case).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "plastic" => Self::Plastic,
            "matte" => Self::Matte,
            "metal" => Self::Metal,
            "glass" => Self::Glass,
            "water" => Self::Water,
            "jelly" => Self::Jelly,
            _ => return None,
        })
    }
}

/// A material: its kind, how opaque its body is (0–1; glass about 0.15, jelly about 0.7; ignored by the opaque kinds)
/// and, when set, how rough its surface is (0 a mirror-smooth polish, 1 fully rough: frosted glass, brushed or satin
/// metal, matt plastic; unset, plastic and metal take their gloss from the lighting's highlight and glass, water and
/// jelly are smooth), and how much of the light that enters it scatters inside before it leaves (`subsurface`,
/// 0–1, plastic and matte: wax, jade, marble, skin, milk), light going about `scatter` points in it, and how
/// brightly it glows in its own colour (`emission`: 0 none, 1 as bright as white paper in full light; a glowing
/// solid lights the scene round it: neon, lamps, screens), and how much a see-through one splits white light into
/// its colours (`dispersion`, 0–1: 0 none, 0.2 about crown glass, 1 a diamond's fire), and its surface's fine
/// [`Detail`](crate::Detail) (brushed, hammered, wood, grain), if any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub kind: MaterialKind,
    pub opacity: f64,
    pub roughness: Option<f64>,
    pub subsurface: f64,
    pub scatter: f64,
    pub emission: f64,
    pub dispersion: f64,
    pub detail: Option<crate::Detail>,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            kind: MaterialKind::Plastic,
            opacity: 1.0,
            roughness: None,
            subsurface: 0.0,
            scatter: 10.0,
            emission: 0.0,
            dispersion: 0.0,
            detail: None,
        }
    }
}

impl Material {
    /// The kind with its usual opacity.
    pub fn of(kind: MaterialKind) -> Self {
        let opacity = match kind {
            MaterialKind::Glass => 0.14,
            MaterialKind::Water => 0.22,
            MaterialKind::Jelly => 0.72,
            _ => 1.0,
        };
        Material { kind, opacity, roughness: None, subsurface: 0.0, scatter: 10.0, emission: 0.0, dispersion: 0.0, detail: None }
    }

    /// Does it split light into colours (a see-through material with dispersion)?
    pub fn dispersive(&self) -> bool {
        self.transparent() && self.dispersion.is_finite() && self.dispersion > 0.0
    }

    /// Its refractive index for colour channel `channel` (0 red, 1 green, 2 blue; None: all together, as green),
    /// or None for an opaque material. Dispersion follows Cauchy's law n(λ) = n + B (1/λ² − 1/λ₀²) at the channels'
    /// wavelengths (650, 550, 450 nm), B set so blue's index is 0.06 × dispersion above red's.
    pub fn ior(&self, channel: Option<usize>) -> Option<f64> {
        let n = match self.kind {
            MaterialKind::Glass => 1.5,
            MaterialKind::Water => 1.333,
            MaterialKind::Jelly => 1.38,
            _ => return None,
        };
        let inv2 = |nm: f64| 1.0 / (nm * 1e-3 * nm * 1e-3);
        let b = 0.06 * self.dispersion.clamp(0.0, 1.0) / (inv2(450.0) - inv2(650.0));
        let shift = match channel {
            Some(0) if self.dispersive() => b * (inv2(650.0) - inv2(550.0)),
            Some(2) if self.dispersive() => b * (inv2(450.0) - inv2(550.0)),
            _ => 0.0,
        };
        Some(n + shift)
    }

    /// How brightly it glows (0: not at all).
    pub fn glow(&self) -> f64 {
        if self.emission.is_finite() { self.emission.clamp(0.0, 1000.0) } else { 0.0 }
    }

    /// How much of the light entering scatters inside (0–1), for the kinds that can (plastic and matte).
    pub fn translucent(&self) -> f64 {
        if matches!(self.kind, MaterialKind::Plastic | MaterialKind::Matte) && self.subsurface.is_finite() {
            self.subsurface.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The surface's roughness, if set (0–1).
    pub fn rough(&self) -> Option<f64> {
        self.roughness.filter(|r| r.is_finite()).map(|r| r.clamp(0.0, 1.0))
    }
    /// Does the far side show through?
    pub fn transparent(&self) -> bool {
        matches!(self.kind, MaterialKind::Glass | MaterialKind::Jelly | MaterialKind::Water)
    }

    /// Does the drawn solid show what is behind it: a see-through material, or an opaque one faded below full
    /// opacity (its far faces then show through the near ones, as on a see-through material)?
    pub fn see_through(&self) -> bool {
        self.transparent() || self.faded() < 1.0
    }

    /// The opacity an opaque kind (plastic, matte, metal) is drawn at: `opacity`, 1 when unset or not finite.
    fn faded(&self) -> f64 {
        if self.transparent() || !self.opacity.is_finite() { 1.0 } else { self.opacity.clamp(0.0, 1.0) }
    }
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The surroundings a shiny surface reflects in direction `r` (y down): a soft bright sky above
/// fading to a dark floor below, with a light horizon band.
fn environment(r: V3) -> [f64; 3] {
    let up = -r[1]; // y points down
    let sky = [0.92, 0.95, 1.0];
    let horizon = [0.78, 0.8, 0.84];
    let floor = [0.12, 0.13, 0.15];
    if up >= 0.0 { mix(horizon, sky, up.powf(0.6)) } else { mix(horizon, floor, (-up).powf(0.5)) }
}

/// The colour (RGB, 0–1) and opacity (0–1) of a surface made of `material`, of colour `base`, with
/// normal `n`, seen from `view` (both unit, on the viewer's side).
pub fn shade_material(base: [f64; 3], n: V3, view: V3, lighting: &Lighting, material: &Material) -> ([f64; 3], f64) {
    let base = [clamp01(base[0]), clamp01(base[1]), clamp01(base[2])];
    let amb = clamp01(lighting.ambient);
    let ndv = dot(n, view).clamp(0.0, 1.0);
    // the reflected view direction and Schlick's Fresnel term
    let r = {
        let k = 2.0 * dot(n, view);
        [k * n[0] - view[0], k * n[1] - view[1], k * n[2] - view[2]]
    };
    let fresnel = |f0: f64| f0 + (1.0 - f0) * (1.0 - ndv).powi(5);
    // diffuse (optionally wrapped round the terminator) and a Blinn–Phong highlight of a set sharpness
    let lit = |wrap: f64, shininess: Option<f64>, strength: f64| -> ([f64; 3], [f64; 3]) {
        let (mut d, mut s) = ([0.0; 3], [0.0; 3]);
        for l in &lighting.lights {
            let Some(dir) = unit(l.dir) else { continue };
            let ndl = ((dot(n, dir) + wrap) / (1.0 + wrap)).max(0.0);
            let size = clamp01(l.highlight_size);
            let shin = shininess.unwrap_or(4.0 + (1.0 - size).powi(2) * 400.0 + (1.0 - size) * 40.0);
            let h = unit([dir[0] + view[0], dir[1] + view[1], dir[2] + view[2]]).unwrap_or(view);
            let sp = if dot(n, dir) > -wrap { strength * clamp01(l.highlight) * dot(n, h).max(0.0).powf(shin) } else { 0.0 };
            for k in 0..3 {
                let c = clamp01(l.color[k]);
                d[k] += clamp01(l.intensity) * ndl * c;
                s[k] += sp * c;
            }
        }
        (d, s)
    };
    // a glowing surface: its own colour, unshaded, brighter towards white the stronger it glows
    let glow = material.glow();
    let out = |c: [f64; 3]| {
        let c = if glow > 0.0 {
            let e = glow.min(1.0);
            let hot = ((glow - 1.0) * 0.25).clamp(0.0, 0.6);
            [0, 1, 2].map(|k| c[k] * (1.0 - e) + (base[k] + (1.0 - base[k]) * hot) * e)
        } else {
            c
        };
        [clamp01(c[0]), clamp01(c[1]), clamp01(c[2])]
    };
    // a set roughness r: the highlight as broad as a microfacet lobe of α = r² (Blinn–Phong's exponent 2/α² − 2) and
    // as much dimmer as it is broader; reflections of the surroundings blur towards their average
    let rough = material.rough();
    let shine = |smooth: f64| -> (Option<f64>, f64) {
        match rough {
            None => (Some(smooth), 1.0),
            Some(r) => {
                let a2 = (r * r).max(0.03).powi(2);
                let n = (2.0 / a2 - 2.0).clamp(2.0, smooth.max(2.0));
                (Some(n), ((n + 8.0) / (smooth + 8.0)).sqrt().clamp(0.12, 1.0))
            }
        }
    };
    let blur = |env: [f64; 3]| match rough {
        None => env,
        Some(r) => mix(env, [0.62, 0.64, 0.68], (r * 1.4).min(1.0)),
    };
    let environment = |r: V3| blur(environment(r));
    // frosted glass and water: light scattered at the rough surface hides more of what is behind (milky)
    let frosted = |a: f64| match rough {
        Some(r) => clamp01(a + (1.0 - a) * 0.6 * r.sqrt()),
        None => a,
    };
    match material.kind {
        MaterialKind::Plastic | MaterialKind::Matte => {
            let strength = if material.kind == MaterialKind::Matte { 0.0 } else { 1.0 };
            let (shin, k) = match rough {
                Some(_) => shine(400.0),
                None => (None, 1.0),
            };
            // a translucent body: light wraps round the terminator, and the side turned away glows in a deeper
            // shade of the colour, the light that scattered through from the lit side
            let w = material.translucent();
            let (d, s) = lit(0.6 * w, shin, strength * k);
            let deep = base.map(|b| b * b.sqrt());
            (
                out([0usize, 1, 2].map(|k| base[k] * (amb + (1.0 - amb) * d[k].min(1.0)) + w * 0.3 * deep[k] * (1.0 - d[k].min(1.0)) + s[k])),
                material.faded(),
            )
        }
        MaterialKind::Metal => {
            let (shin, k) = shine(120.0);
            let (d, s) = lit(0.0, shin, 1.2 * k);
            let env = environment(r);
            // a metal reflects its surroundings in its own colour: its reflectance is its colour at normal incidence,
            // rising to white at grazing angles (Schlick), worked out in linear light and encoded again, so brass
            // shows warm golds over dark browns instead of a pale beige under grey reflections; its highlight too
            let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            let enc = |c: f64| {
                let c = clamp01(c);
                if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
            };
            let edge = (1.0 - ndv).powi(5);
            (
                out([0usize, 1, 2].map(|k| {
                    let f = lin(base[k]) + (1.0 - lin(base[k])) * edge;
                    enc(lin(env[k]) * f * (0.55 + 0.45 * d[k].min(1.0)) + s[k] * f)
                })),
                material.faded(),
            )
        }
        MaterialKind::Water => {
            let (shin, k) = shine(260.0);
            let (d, s) = lit(0.0, shin, 1.5 * k);
            let env = environment(r);
            let f = fresnel(0.02);
            // the body: the tint deepening with the light that passes through; the surface: the sky, mostly
            // at grazing angles, and a sharp glint
            let body = [0usize, 1, 2].map(|k| base[k] * (0.45 + 0.35 * d[k].min(1.0)));
            let c = [0usize, 1, 2].map(|k| body[k] * (1.0 - f) + env[k] * f * 1.1 + s[k]);
            let a = clamp01(material.opacity + (1.0 - material.opacity) * (0.9 * f) + s.iter().fold(0.0f64, |m, v| m.max(*v)));
            (out(c), frosted(a))
        }
        MaterialKind::Glass => {
            let (shin, k) = shine(300.0);
            let (d, s) = lit(0.0, shin, 1.6 * k);
            let env = environment(r);
            let f = fresnel(0.04);
            // the body: the tint, faintly lit; the surface: the surroundings, mostly at grazing angles
            let body = [0usize, 1, 2].map(|k| base[k] * (0.55 + 0.45 * d[k].min(1.0)));
            let c = [0usize, 1, 2].map(|k| body[k] * (1.0 - f) + env[k] * f + s[k]);
            let a = clamp01(material.opacity + (1.0 - material.opacity) * (0.85 * f) + s.iter().fold(0.0f64, |m, v| m.max(*v)));
            (out(c), frosted(a))
        }
        MaterialKind::Jelly => {
            let (d, s_broad) = lit(0.7, Some(18.0), 0.35);
            let (_, s_sharp) = lit(0.0, Some(220.0), 1.3);
            let env = environment(r);
            let f = fresnel(0.04);
            // light scattered inside: the body glows in its colour even away from the light, brightest
            // where it is thin (at grazing angles, near the rim), with a broad sheen and a sharp glint
            let thin = (1.0 - ndv).powf(1.5);
            let glow = [0usize, 1, 2].map(|k| (base[k] * 1.25).min(1.0));
            let c =
                [0usize, 1, 2].map(|k| base[k] * (0.22 + 0.55 * d[k].min(1.0)) + glow[k] * 0.45 * thin + env[k] * 0.3 * f + s_broad[k] + s_sharp[k]);
            let peak = s_sharp.iter().chain(s_broad.iter()).fold(0.0f64, |m, v| m.max(*v));
            let a = clamp01(material.opacity + (1.0 - material.opacity) * (0.6 * thin + f) + 0.6 * peak);
            (out(c), a)
        }
    }
}
