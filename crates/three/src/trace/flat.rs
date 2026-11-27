//! A scene, its view and its lights as flat arrays of single-precision numbers, laid out as a GPU path tracer reads
//! them (the `splinx-gpu` crate's kernel follows [`super::render`] step by step over these). Plain data: no GPU here.
//!
//! The GPU renders what most scenes use: solids of every opaque material, glass, water and jelly (smooth or frosted,
//! nested by priority, absorbing), vertex colours, the lights' suns, the sky and softboxes or an environment, glowing
//! solids, the lens, and fog. A scene that needs more (caustics, dispersion, translucency, surface detail, maps, a
//! shadow catcher) gives None here and renders on the CPU as before.

use super::bsdf::Bsdf;
use super::integrator::TraceOptions;
use super::light::TraceLights;
use super::media::priority;
use super::scene::TraceScene;
use super::view::TraceView;
use crate::MaterialKind;

/// Everything the GPU kernel reads. Each array holds at least one element (GPUs can't bind empty buffers); the
/// counts in [`Params`] say how many are real.
#[derive(Clone, Debug)]
pub struct Flat {
    /// The bounding volume hierarchy's inner nodes, each with both children's boxes (a GPU reads one 64-byte record
    /// per step): per child its box's low corner (f32 bits) and a reference, its high corner and a count. A child with
    /// count 0 is the inner node at that index; with count > 0, the leaf of that many triangles from it.
    pub nodes: Vec<[u32; 16]>,
    /// Triangles in leaf order: first corner, input index (bits), first edge, 0, second edge, 0.
    pub tris: Vec<[f32; 12]>,
    /// Per input triangle: three corner normals (each followed by: solid, has colours, 0), the geometric normal and
    /// a 0, and three corner colours (linear) each followed by a 0.
    pub shade: Vec<[f32; 28]>,
    /// Per solid: base colour, kind, absorption, coat, emitted light, α, frost, index, priority, see-through.
    pub looks: Vec<[f32; 16]>,
    /// Glowing triangles: corner, solid, corner, running total, corner, 0.
    pub emitters: Vec<[f32; 12]>,
    /// Suns: direction, cos of its radius, irradiance, 0.
    pub suns: Vec<[f32; 8]>,
    /// The environment's pixels (linear RGB, 0) and its rows' and pixels' running totals.
    pub env_px: Vec<[f32; 4]>,
    pub env_rows: Vec<f32>,
    pub env_cols: Vec<f32>,
    pub params: Params,
}

/// The numbers that aren't arrays, as the kernel's uniform block (16-byte rows).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Params {
    /// The camera's turn (rows; w unused), its centre (w: eye distance, below 0 orthographic).
    pub m: [[f32; 4]; 3],
    pub center: [f32; 4],
    /// x0, y0, pixel size, how far in front an orthographic ray starts.
    pub region: [f32; 4],
    /// aperture, focus, blades, ambient.
    pub lens: [f32; 4],
    /// ray offset, far, emitters' total, environment's total.
    pub scene: [f32; 4],
    /// environment width, height, turn, strength.
    pub env: [f32; 4],
    /// film width, height, first sample, samples this pass.
    pub dims: [u32; 4],
    /// bounces, seed, flags (1 eye, 2 softboxes, 4 environment, 8 something see-through), suns.
    pub flags: [u32; 4],
    /// emitters, nodes, 0, 0.
    pub counts: [u32; 4],
    /// The fog: σₜ, g, smoke shape, smoke cover; its albedo, smoke scale; its box's low corner, smoke detail; its high
    /// corner, smoke time (flags bit 16 says there is fog; shape 0: uniform).
    pub fog: [[f32; 4]; 4],
}

impl Params {
    /// The block as bytes, for the uniform buffer.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(160);
        for r in &self.m {
            r.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        for r in [self.center, self.region, self.lens, self.scene, self.env] {
            r.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        for r in [self.dims, self.flags, self.counts] {
            r.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        for r in &self.fog {
            r.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        out
    }
}

/// Can the GPU render this scene with these options as the CPU would?
pub fn supported(scene: &TraceScene, options: &TraceOptions) -> bool {
    options.catcher.is_none()
        && options.caustics.is_none()
        && !scene.is_empty()
        && scene.solids.iter().all(|l| {
            l.textures.is_empty()
                && l.image.is_none()
                && l.surface.is_none()
                && l.material.detail.is_none()
                && !l.material.dispersive()
                && l.material.translucent() <= 0.0
        })
}

/// The scene's arrays (they don't change as the view turns: built once per scene and lights).
pub fn flatten(scene: &TraceScene, lights: &TraceLights, options: &TraceOptions) -> Option<Flat> {
    if !supported(scene, options) {
        return None;
    }
    let (packed, tris) = scene.bvh.flat();
    let nodes = wide(&packed);
    let v3 = |v: [f64; 3]| v.map(|c| c as f32);
    let shade = scene
        .tris
        .iter()
        .map(|t| {
            let mut s = [0.0f32; 28];
            for (k, n) in t.normals.iter().enumerate() {
                s[4 * k..4 * k + 3].copy_from_slice(&v3(*n));
            }
            s[3] = f32::from_bits(t.solid);
            s[7] = f32::from_bits(u32::from(t.rgb.is_some()));
            s[12..15].copy_from_slice(&v3(t.geometric));
            if let Some(c) = t.rgb {
                for (k, rgb) in c.iter().enumerate() {
                    s[16 + 4 * k..19 + 4 * k].copy_from_slice(rgb);
                }
            }
            s
        })
        .collect();
    let looks = scene
        .solids
        .iter()
        .map(|l| {
            let b = Bsdf::new(&l.material, l.base, lights.gloss);
            let kind = match l.material.kind {
                MaterialKind::Plastic => 0u32,
                MaterialKind::Matte => 1,
                MaterialKind::Metal => 2,
                MaterialKind::Glass => 3,
                MaterialKind::Water => 4,
                MaterialKind::Jelly => 5,
            };
            let e = l.emit();
            let (base, absorb) = (v3(l.base), v3(l.absorb));
            [
                base[0],
                base[1],
                base[2],
                f32::from_bits(kind),
                absorb[0],
                absorb[1],
                absorb[2],
                b.coat as f32,
                e[0] as f32,
                e[1] as f32,
                e[2] as f32,
                b.alpha as f32,
                b.frost as f32,
                l.material.ior(None).unwrap_or(1.0) as f32,
                f32::from_bits(u32::from(priority(&l.material))),
                f32::from_bits(u32::from(l.material.transparent())),
            ]
        })
        .collect();
    let (etris, cdf) = scene.emitters.parts();
    let mut emitters: Vec<[f32; 12]> = etris
        .iter()
        .zip(cdf)
        .map(|((c, solid), run)| {
            let (a, b, d) = (v3(c[0]), v3(c[1]), v3(c[2]));
            [a[0], a[1], a[2], f32::from_bits(*solid), b[0], b[1], b[2], *run as f32, d[0], d[1], d[2], 0.0]
        })
        .collect();
    let emit_total = cdf.last().copied().unwrap_or(0.0) as f32;
    let n_emitters = emitters.len() as u32;
    if emitters.is_empty() {
        emitters.push([0.0; 12]);
    }
    let (suns, n_suns) = self::suns(lights);
    let (mut env_px, mut env_rows, mut env_cols, mut env) = (vec![[0.0f32; 4]], vec![0.0f32], vec![0.0f32], [0.0f32; 4]);
    let mut env_total = 0.0f32;
    if let Some(e) = &lights.environment {
        let (w, h, px, rows, cols) = e.parts();
        env_px = px.iter().map(|c| [c[0], c[1], c[2], 0.0]).collect();
        env_rows = rows.iter().map(|v| *v as f32).collect();
        env_cols = cols.iter().map(|v| *v as f32).collect();
        env_total = rows.last().copied().unwrap_or(0.0) as f32;
        env = [w as f32, h as f32, e.rotate as f32, e.strength as f32];
    }
    let (lo, hi) = scene.bounds;
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max).max(1e-9);
    // single precision: offsets off a surface a good deal larger than the CPU's (1e-7 of the scene) so rays leave it
    let eps = (extent * 2e-5) as f32;
    let any_see_through = scene.solids.iter().any(|l| l.material.transparent());
    let flags = 4 * u32::from(lights.environment.is_some()) + 2 * u32::from(lights.softboxes) + 8 * u32::from(any_see_through);
    let params = Params {
        scene: [eps, (1e3 * extent) as f32, emit_total, env_total],
        env,
        flags: [options.bounces, (options.seed ^ (options.seed >> 32)) as u32, flags, n_suns],
        counts: [n_emitters, nodes.len() as u32, 0, 0],
        lens: [0.0, 0.0, 0.0, lights.ambient as f32],
        ..Params::default()
    };
    Some(Flat { nodes, tris, shade, looks, emitters, suns, env_px, env_rows, env_cols, params })
}

/// The nodes (box low corner, first, box high corner, count; an inner node's left child next, its right at `first`)
/// with both children's boxes in each inner node. A root that is a leaf gets a node of its own with an empty other side.
fn wide(packed: &[[u32; 8]]) -> Vec<[u32; 16]> {
    let Some(root) = packed.first() else { return vec![[0; 16]] };
    // inner nodes in their order, and each one's index among them
    let mut index = vec![0u32; packed.len()];
    let mut k = 0;
    for (i, n) in packed.iter().enumerate() {
        if n[7] == 0 {
            index[i] = k;
            k += 1;
        }
    }
    let child = |c: usize| -> [u32; 8] {
        let n = packed[c];
        let (r, count) = if n[7] > 0 { (n[3], n[7]) } else { (index[c], 0) };
        [n[0], n[1], n[2], r, n[4], n[5], n[6], count]
    };
    let empty = [
        f32::INFINITY.to_bits(),
        f32::INFINITY.to_bits(),
        f32::INFINITY.to_bits(),
        0,
        f32::NEG_INFINITY.to_bits(),
        f32::NEG_INFINITY.to_bits(),
        f32::NEG_INFINITY.to_bits(),
        1,
    ];
    if root[7] > 0 {
        let mut one = [0u32; 16];
        one[..8].copy_from_slice(&child(0));
        one[8..].copy_from_slice(&empty);
        return vec![one];
    }
    packed
        .iter()
        .enumerate()
        .filter(|(_, n)| n[7] == 0)
        .map(|(i, n)| {
            let mut w = [0u32; 16];
            w[..8].copy_from_slice(&child(i + 1));
            w[8..].copy_from_slice(&child(n[3] as usize));
            w
        })
        .collect()
}

/// The lighting's highlight (strength, roughness), which the materials' arrays are made with.
pub fn gloss(lights: &TraceLights) -> [f64; 2] {
    [lights.gloss.0, lights.gloss.1]
}

/// The lights' suns (at least one entry; the count apart): they turn with the view, so they go with each pass.
pub fn suns(lights: &TraceLights) -> (Vec<[f32; 8]>, u32) {
    let mut suns: Vec<[f32; 8]> = lights
        .suns
        .iter()
        .map(|s| {
            let (d, e) = (s.dir.map(|c| c as f32), s.irradiance.map(|c| c as f32));
            [d[0], d[1], d[2], s.cos_max as f32, e[0], e[1], e[2], 0.0]
        })
        .collect();
    let n = suns.len() as u32;
    if suns.is_empty() {
        suns.push([0.0; 8]);
    }
    (suns, n)
}

/// `params` for rendering `view` lit by `lights` with `options` (its fog) into a film of `region`, from sample `first`,
/// `samples` of them this pass (the scene's arrays, the environment's image among them, as [`flatten`] made them).
pub fn pass_params(
    base: &Params,
    view: &TraceView,
    lights: &TraceLights,
    options: &TraceOptions,
    region: &super::Region,
    first: u32,
    samples: u32,
) -> Params {
    let mut p = view_params(base, view, region, first, samples);
    p.flags[2] &= !16;
    if let Some(f) = &options.fog
        && f.sigma_t.is_finite()
        && f.sigma_t > 0.0
    {
        p.flags[2] |= 16;
        let v = |a: [f64; 3]| [a[0] as f32, a[1] as f32, a[2] as f32, 0.0];
        p.fog = [[f.sigma_t as f32, f.g as f32, 0.0, 0.0], v(f.albedo), v(f.lo), v(f.hi)];
        // smoke in the rows' spare slots: shape (0 none, 1 wisps, 2 plume, 3 layers), cover; scale; detail; time
        if let Some(sm) = f.smoke {
            use super::SmokeShape;
            p.fog[0][2] = match sm.shape {
                SmokeShape::Wisps => 1.0,
                SmokeShape::Plume => 2.0,
                SmokeShape::Layers => 3.0,
            };
            p.fog[0][3] = sm.cover as f32;
            p.fog[1][3] = sm.scale as f32;
            p.fog[2][3] = sm.detail as f32;
            p.fog[3][3] = sm.time as f32;
        }
    }
    p.lens[3] = lights.ambient as f32;
    p.flags[2] = (p.flags[2] & !2) | (2 * u32::from(lights.softboxes));
    p.flags[3] = lights.suns.len() as u32;
    if let Some(e) = &lights.environment {
        p.env[2] = e.rotate as f32;
        p.env[3] = e.strength as f32;
    }
    p
}

/// `params` for rendering `view` into a film of `region`, from sample `first`, `samples` of them this pass.
pub fn view_params(base: &Params, view: &TraceView, region: &super::Region, first: u32, samples: u32) -> Params {
    let (center, m, eye, front) = view.parts();
    let mut p = *base;
    p.m = m.map(|r| [r[0] as f32, r[1] as f32, r[2] as f32, 0.0]);
    p.center = [center[0] as f32, center[1] as f32, center[2] as f32, eye.map_or(-1.0, |e| e as f32)];
    p.region = [region.x0 as f32, region.y0 as f32, region.px as f32, front as f32];
    p.lens = [view.aperture as f32, view.focus as f32, view.blades as f32, base.lens[3]];
    p.dims = [region.w, region.h, first, samples];
    p.flags[2] = (base.flags[2] & !1) | u32::from(eye.is_some());
    p
}
