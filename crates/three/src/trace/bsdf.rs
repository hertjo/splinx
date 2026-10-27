//! How surfaces scatter light: a diffuse base under a glossy coat (plastic; matte has no coat), a glossy
//! conductor (metal), both with the GGX microfacet distribution, and smooth dielectrics (glass, water, jelly)
//! that reflect and refract by Fresnel's equations, or, given a roughness, rough dielectrics (frosted glass) that
//! reflect and refract off GGX microfacets (Walter et al. 2007). A dielectric's colour tints the light passing
//! through its body (absorption, applied by the integrator along the path inside).

use super::{add, neg, scale, to_world};
use crate::{Material, MaterialKind, V3, dot, unit};

const PI: f64 = std::f64::consts::PI;

/// A sampled direction: `weight` is the BSDF × cosine ÷ pdf (what the path's throughput is multiplied by).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sample {
    pub wi: V3,
    pub weight: [f64; 3],
}

/// The surface at a hit: its material and colour (linear) and the gloss the lighting asks for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bsdf {
    pub kind: MaterialKind,
    pub base: [f64; 3],
    /// The coat's strength (plastic) and GGX roughness α.
    pub coat: f64,
    pub alpha: f64,
    /// A see-through material's surface roughness α (0: smooth).
    pub frost: f64,
}

impl Bsdf {
    /// Where light from `wo` refracts to through a smooth interface with normal `n` (on `wo`'s side), `eta` as for
    /// [`Self::sample_interface`]; None at total internal reflection.
    pub fn refracted(n: V3, wo: V3, eta: f64) -> Option<V3> {
        let cos_i = dot(n, wo).clamp(0.0, 1.0);
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        if sin2_t >= 1.0 {
            return None;
        }
        unit(add(scale(neg(wo), eta), scale(n, eta * cos_i - (1.0 - sin2_t).sqrt())))
    }

    /// Reflect or refract at a smooth interface with normal `n` (on the side `wo` is), `eta` the ratio of the
    /// refractive indices (the side `wo` is on over the far side); `s` chooses between the two by the Fresnel
    /// reflectance.
    pub fn sample_interface(n: V3, wo: V3, eta: f64, s: f64) -> Option<Sample> {
        let cos_i = dot(n, wo).clamp(0.0, 1.0);
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        let reflect = add(neg(wo), scale(n, 2.0 * cos_i));
        if sin2_t >= 1.0 {
            // total internal reflection
            return Some(Sample { wi: reflect, weight: [1.0; 3] });
        }
        let cos_t = (1.0 - sin2_t).sqrt();
        // Fresnel for unpolarised light
        let rs = (eta * cos_i - cos_t) / (eta * cos_i + cos_t);
        let rp = (cos_i - eta * cos_t) / (cos_i + eta * cos_t);
        let f = 0.5 * (rs * rs + rp * rp);
        if s < f {
            return Some(Sample { wi: reflect, weight: [1.0; 3] });
        }
        let wi = add(scale(neg(wo), eta), scale(n, eta * cos_i - cos_t));
        unit(wi).map(|wi| Sample { wi, weight: [1.0; 3] })
    }

    /// The surface of `material` in colour `base`; `gloss` is the lighting's (coat strength, α), used where the
    /// material sets no roughness. A set roughness r gives α = r² (as artists judge roughness).
    pub fn new(material: &Material, base: [f64; 3], gloss: (f64, f64)) -> Bsdf {
        let rough = material.rough().map(|r| (r * r).max(0.002));
        let (coat, alpha) = match material.kind {
            MaterialKind::Matte => (0.0, 1.0),
            MaterialKind::Metal => (1.0, rough.unwrap_or((gloss.1 * 0.35).max(0.04))),
            _ => (if rough.is_some() { gloss.0.max(0.6) } else { gloss.0 }, rough.unwrap_or(gloss.1.max(0.02))),
        };
        let frost = if material.transparent() { rough.filter(|a| *a > 0.002).unwrap_or(0.0) } else { 0.0 };
        Bsdf { kind: material.kind, base, coat, alpha, frost }
    }

    /// Reflect or refract at a rough interface (GGX microfacets of roughness `alpha`), the shading normal `n` on the
    /// side `wo` is, `eta` as for [`Self::sample_interface`]. A microfacet normal m is drawn among those `wo` sees,
    /// in proportion to how much of each it sees (GGX's distribution of visible normals, Heitz 2018); the view
    /// reflects or refracts about m, chosen by its Fresnel reflectance; then the BSDF × cosine ÷ pdf leaves only
    /// Smith's masking of the way out, G₁(wi) ≤ 1 (Walter et al. 2007; Heitz 2014). `s` chooses the lobe, (`u`, `v`)
    /// the microfacet.
    pub fn sample_rough_interface(n: V3, wo: V3, eta: f64, alpha: f64, s: f64, u: f64, v: f64) -> Option<Sample> {
        // A way out that would go back into the surface (a facet past the critical angle, reflecting under the
        // others) is where light bounces again among the microfacets before it leaves: drawn again rather than
        // lost, so a strongly frosted body keeps its light (an approximation of their multiple scattering).
        const R: [f64; 3] = [0.618_033_988_75, 0.754_877_666_25, 0.569_840_290_99];
        (0..8).find_map(|k| {
            let k = f64::from(k);
            Self::rough_once(n, wo, eta, alpha, (s + k * R[0]).fract(), (u + k * R[1]).fract(), (v + k * R[2]).fract())
        })
    }

    fn rough_once(n: V3, wo: V3, eta: f64, alpha: f64, s: f64, u: f64, v: f64) -> Option<Sample> {
        let a2 = alpha * alpha;
        let m = visible_normal(n, wo, alpha, u, v)?;
        let cos_i = dot(wo, m);
        if cos_i <= 0.0 {
            return None;
        }
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        let reflect = add(neg(wo), scale(m, 2.0 * cos_i));
        let f = if sin2_t >= 1.0 {
            1.0
        } else {
            let cos_t = (1.0 - sin2_t).sqrt();
            let rs = (eta * cos_i - cos_t) / (eta * cos_i + cos_t);
            let rp = (cos_i - eta * cos_t) / (cos_i + eta * cos_t);
            0.5 * (rs * rs + rp * rp)
        };
        let wi = if s < f {
            // reflected: it must leave on wo's side
            if dot(reflect, n) <= 0.0 {
                return None;
            }
            reflect
        } else {
            let cos_t = (1.0 - sin2_t).sqrt();
            let t = unit(add(scale(neg(wo), eta), scale(m, eta * cos_i - cos_t)))?;
            // refracted: it must go through
            if dot(t, n) >= 0.0 {
                return None;
            }
            t
        };
        let c = dot(wi, n).abs().clamp(1e-6, 1.0);
        let g1 = 2.0 * c / (c + (a2 + (1.0 - a2) * c * c).sqrt());
        Some(Sample { wi, weight: [g1; 3] })
    }

    fn metal(&self) -> bool {
        self.kind == MaterialKind::Metal
    }

    /// The coat's (or metal's) reflectance at the angle between `wo` and the microfacet `h`.
    fn fresnel(&self, cos: f64) -> [f64; 3] {
        let f0 = if self.metal() { self.base } else { [0.04; 3] };
        let k = (1.0 - cos.clamp(0.0, 1.0)).powi(5);
        f0.map(|f| f + (1.0 - f) * k)
    }

    /// GGX: the microfacet normal distribution and Smith's masking (uncorrelated) at normal `n`.
    fn ggx(&self, n: V3, wo: V3, wi: V3, h: V3) -> f64 {
        let a2 = self.alpha * self.alpha;
        let nh = dot(n, h).max(0.0);
        let d = a2 / (PI * (nh * nh * (a2 - 1.0) + 1.0).powi(2)).max(1e-300);
        let g1 = |c: f64| {
            let c = c.clamp(1e-6, 1.0);
            2.0 * c / (c + (a2 + (1.0 - a2) * c * c).sqrt())
        };
        d * g1(dot(n, wo)) * g1(dot(n, wi))
    }

    /// The BSDF × cosine for light from `wi` leaving towards `wo`, at shading normal `n`.
    pub fn eval(&self, n: V3, wo: V3, wi: V3) -> [f64; 3] {
        let (no, ni) = (dot(n, wo), dot(n, wi));
        if no <= 0.0 || ni <= 0.0 {
            return [0.0; 3];
        }
        let Some(h) = unit(add(wo, wi)) else { return [0.0; 3] };
        let f = self.fresnel(dot(wo, h));
        let spec = self.ggx(n, wo, wi, h) / (4.0 * no * ni).max(1e-12);
        if self.metal() {
            return f.map(|f| f * spec * ni);
        }
        let diffuse = self.base.map(|b| b / PI);
        [0, 1, 2].map(|k| (diffuse[k] * (1.0 - self.coat * f[k]) + self.coat * f[k] * spec) * ni)
    }

    /// The coat's part of [`Self::eval`] alone (plastic's glint over a body whose light comes from inside it).
    pub fn eval_coat(&self, n: V3, wo: V3, wi: V3) -> [f64; 3] {
        let (no, ni) = (dot(n, wo), dot(n, wi));
        if no <= 0.0 || ni <= 0.0 || self.metal() {
            return [0.0; 3];
        }
        let Some(h) = unit(add(wo, wi)) else { return [0.0; 3] };
        let spec = self.ggx(n, wo, wi, h) / (4.0 * no * ni).max(1e-12);
        self.fresnel(dot(wo, h)).map(|f| self.coat * f * spec * ni)
    }

    /// The probability density of [`Self::sample`] choosing `wi`.
    pub fn pdf(&self, n: V3, wo: V3, wi: V3) -> f64 {
        let ni = dot(n, wi);
        if ni <= 0.0 || dot(n, wo) <= 0.0 {
            return 0.0;
        }
        let spec_pdf = unit(add(wo, wi)).map_or(0.0, |h| {
            let a2 = self.alpha * self.alpha;
            let nh = dot(n, h).max(0.0);
            let d = a2 / (PI * (nh * nh * (a2 - 1.0) + 1.0).powi(2)).max(1e-300);
            d * nh / (4.0 * dot(wo, h).abs()).max(1e-12)
        });
        let p = self.specular_chance();
        p * spec_pdf + (1.0 - p) * ni / PI
    }

    fn specular_chance(&self) -> f64 {
        if self.metal() { 1.0 } else { (self.coat * 0.5).clamp(0.0, 0.9) }
    }

    /// A direction to follow from `wo`, chosen by the pair (`u`, `v`) and the lobe chooser `s`.
    pub fn sample(&self, n: V3, wo: V3, s: f64, u: f64, v: f64) -> Option<Sample> {
        if dot(n, wo) <= 0.0 {
            return None;
        }
        let wi = if s < self.specular_chance() {
            // a microfacet normal from GGX's distribution, and the view reflected about it
            let a2 = self.alpha * self.alpha;
            let cos = ((1.0 - u) / (1.0 + (a2 - 1.0) * u)).max(0.0).sqrt();
            let sin = (1.0 - cos * cos).max(0.0).sqrt();
            let phi = 2.0 * PI * v;
            let h = to_world([sin * phi.cos(), sin * phi.sin(), cos], n);
            add(neg(wo), scale(h, 2.0 * dot(wo, h)))
        } else {
            // cosine-weighted over the hemisphere
            let r = u.sqrt();
            let phi = 2.0 * PI * v;
            to_world([r * phi.cos(), r * phi.sin(), (1.0 - u).max(0.0).sqrt()], n)
        };
        let pdf = self.pdf(n, wo, wi);
        if pdf <= 1e-12 {
            return None;
        }
        let f = self.eval(n, wo, wi);
        Some(Sample { wi, weight: scale(f, 1.0 / pdf) })
    }
}

/// A microfacet normal of GGX roughness `alpha` round `n`, drawn among those seen from `wo` in proportion to their
/// visible area, by (`u`, `v`) (Heitz 2018: the view stretched to roughness 1, where the visible normals are a
/// hemisphere's projection, sampled there and stretched back).
fn visible_normal(n: V3, wo: V3, alpha: f64, u: f64, v: f64) -> Option<V3> {
    let (t, b) = super::basis(n);
    let ve = [dot(wo, t), dot(wo, b), dot(wo, n)];
    if ve[2] <= 0.0 {
        return None;
    }
    let vh = unit([alpha * ve[0], alpha * ve[1], ve[2]])?;
    let len2 = vh[0] * vh[0] + vh[1] * vh[1];
    let t1 = if len2 > 1e-12 { scale([-vh[1], vh[0], 0.0], 1.0 / len2.sqrt()) } else { [1.0, 0.0, 0.0] };
    let t2 = [vh[1] * t1[2] - vh[2] * t1[1], vh[2] * t1[0] - vh[0] * t1[2], vh[0] * t1[1] - vh[1] * t1[0]];
    let r = u.sqrt();
    let phi = 2.0 * PI * v;
    let (p1, p2) = (r * phi.cos(), r * phi.sin());
    let k = 0.5 * (1.0 + vh[2]);
    let p2 = (1.0 - k) * (1.0 - p1 * p1).max(0.0).sqrt() + k * p2;
    let up = (1.0 - p1 * p1 - p2 * p2).max(0.0).sqrt();
    let nh = add(add(scale(t1, p1), scale(t2, p2)), scale(vh, up));
    let local = unit([alpha * nh[0], alpha * nh[1], nh[2].max(1e-6)])?;
    Some(to_world(local, n))
}
