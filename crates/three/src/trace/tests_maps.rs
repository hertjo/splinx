//! Material maps on traced surfaces: normal maps in the tangent frame, occlusion of the light from all round.

use std::sync::Arc;

use super::*;
use crate::gltf::Wrap;
use crate::mesh::{Face, Island, Part};
use crate::{Lighting, Material, MaterialKind, Mesh, UV_SPAN, V3, dot};

/// A 1 × 1 data image of `rgb` (0–1).
fn texel(rgb: [f64; 3]) -> SurfaceImage {
    let px = [rgb[0], rgb[1], rgb[2], 1.0].map(|v| (v * 255.0).round() as u8);
    SurfaceImage { width: 1, height: 1, texels: Arc::new(vec![px]), srgb: false, span: UV_SPAN, wrap: [Wrap::Repeat; 2], transform: None }
}

/// A square `size` points across in the plane z = 0, facing the viewer (+z), as two triangles; its texture
/// coordinates run with x and y (v down the image, as the scene's y runs down the page), or against x (`mirror`).
fn square(size: f64, mirror: bool) -> Mesh {
    let p = [[0.0, 0.0, 0.0], [size, 0.0, 0.0], [size, size, 0.0], [0.0, size, 0.0]];
    let uv = |q: V3| [if mirror { (size - q[0]) / size } else { q[0] / size } * UV_SPAN, q[1] / size * UV_SPAN];
    let tri = |a: usize, b: usize, c: usize| Face {
        contours: vec![vec![p[a], p[b], p[c]]],
        normal: [0.0, 0.0, 1.0],
        part: Part::Side,
        uv: vec![vec![uv(p[a]), uv(p[b]), uv(p[c])]],
        island: Island::Surface,
    };
    Mesh { faces: vec![tri(0, 1, 2), tri(0, 2, 3)], closed: false, ..Default::default() }
}

fn solid(mesh: Mesh, surface: Option<SurfaceMaps>) -> TraceSolid {
    TraceSolid {
        mesh: mesh.into(),
        color: [1.0; 3],
        material: Material::of(MaterialKind::Matte),
        maps: vec![],
        image: None,
        surface: surface.map(Arc::new),
    }
}

/// The shading normal where a ray straight down the view (−z) meets `scene` at (x, y).
fn normal_at(scene: &TraceScene, x: f64, y: f64) -> V3 {
    let ray = Ray { o: [x, y, 100.0], d: [0.0, 0.0, -1.0] };
    scene.hit(&ray, 1e-9, 1e9).expect("hits the square").1.ns
}

fn normal_map(rgb: [f64; 3]) -> SurfaceMaps {
    SurfaceMaps { normal: Some(texel(rgb)), normal_scale: 1.0, ..Default::default() }
}

/// A normal map's x tilts the normal along the texture's u, its y towards the image's top; a texture laid mirrored
/// (u running against x) tilts it the other way; a flat map (0.5, 0.5, 1) leaves it alone.
#[test]
fn a_normal_map_tilts_the_normal_in_the_surfaces_tangent_frame() {
    let flat = TraceScene::new(&[solid(square(100.0, false), Some(normal_map([0.5, 0.5, 1.0])))]);
    let n = normal_at(&flat, 30.0, 60.0);
    assert!(n[2] > 0.9999 - 1e-4, "a flat map (8-bit: 128 / 255): {n:?}");
    // x = 0.8 → tangent-space (0.6, 0, 0.8) after normalising: along +u, which runs along +x
    let right = TraceScene::new(&[solid(square(100.0, false), Some(normal_map([0.8, 0.5, 0.9])))]);
    for (x, y) in [(30.0, 60.0), (70.0, 20.0)] {
        let n = normal_at(&right, x, y);
        assert!(n[0] > 0.5 && n[1].abs() < 0.01 && n[2] > 0.5, "tilted along +x at ({x}, {y}): {n:?}");
    }
    // y = 0.8: towards the image's top, which is up the page (−y)
    let up = TraceScene::new(&[solid(square(100.0, false), Some(normal_map([0.5, 0.8, 0.9])))]);
    let n = normal_at(&up, 30.0, 60.0);
    assert!(n[1] < -0.5 && n[0].abs() < 0.01, "tilted up the page: {n:?}");
    // mirrored texture coordinates: +u runs along −x, so the same map tilts the normal to −x (the image's top is
    // still up the page)
    let mirrored = TraceScene::new(&[solid(square(100.0, true), Some(normal_map([0.8, 0.8, 0.9])))]);
    let n = normal_at(&mirrored, 30.0, 60.0);
    assert!(n[0] < -0.3 && n[1] < -0.3, "mirrored: {n:?}");
    // the scale multiplies x and y
    let mut gentle = normal_map([0.8, 0.5, 0.9]);
    gentle.normal_scale = 0.25;
    let n = normal_at(&TraceScene::new(&[solid(square(100.0, false), Some(gentle))]), 30.0, 60.0);
    let strong = normal_at(&right, 30.0, 60.0);
    assert!(n[0] > 0.0 && n[0] < strong[0] / 2.0, "scaled down: {n:?} vs {strong:?}");
}

/// The tangents are built per corner as MikkTSpace builds them: on a smooth curved surface, every corner's tangent is
/// square to its normal, and the corners meeting at a vertex share one tangent (no seam between triangles).
#[test]
fn tangents_are_square_to_the_normals_and_shared_across_triangles() {
    // three quarters of a cylinder, smooth, its texture's u running round it (no seam where u starts again)
    let mut mesh = crate::revolve(&[[40.0, 0.0], [40.0, 60.0], [40.0, 120.0]], false, 0.0, 270.0, 18);
    for f in &mut mesh.faces {
        let c = &f.contours[0];
        f.uv = vec![c.iter().map(|p| [p[0].atan2(p[2]).rem_euclid(std::f64::consts::TAU) * 80.0, p[1] * 4.0]).collect()];
    }
    mesh.smooth(40.0);
    let scene = TraceScene::new(&[solid(mesh, Some(normal_map([0.5, 0.5, 1.0])))]);
    assert_eq!(scene.tangents.len(), scene.tris.len());
    // each corner: its normal, texture point and tangent (on this cylinder a texture point is one place)
    let corners: Vec<(V3, [f64; 2], [f32; 4])> =
        scene.tris.iter().zip(&scene.tangents).flat_map(|(t, f)| (0..3).map(move |k| (t.normals[k], t.uv[k], f[k]))).collect();
    let mut shared = 0;
    for (i, (n, uv, f)) in corners.iter().enumerate() {
        let t = [f64::from(f[0]), f64::from(f[1]), f64::from(f[2])];
        assert!((dot(t, t) - 1.0).abs() < 1e-4 && dot(t, *n).abs() < 1e-4, "tangent {t:?} at normal {n:?}");
        for (m, uv2, g) in &corners[..i] {
            if uv2 == uv && dot(*m, *n) > 1.0 - 1e-9 {
                assert!((0..4).all(|j| (g[j] - f[j]).abs() < 1e-5), "two tangents at one vertex: {g:?} {f:?}");
                shared += 1;
            }
        }
    }
    assert!(shared > 50, "vertices are shared: {shared}");
}

/// An occlusion map dims the light from all round (the sky), and leaves a light's direct light alone.
#[test]
fn occlusion_dims_the_sky_but_not_the_lights() {
    let render_with = |lighting: &Lighting, occlusion: f64, strength: f64| -> f64 {
        let maps = SurfaceMaps { occlusion: Some(texel([occlusion, 1.0, 1.0])), occlusion_strength: strength, ..Default::default() };
        let scene = TraceScene::new(&[solid(square(2000.0, false), Some(maps))]);
        let camera = crate::Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
        let view = TraceView::new(&camera, [1000.0, 1000.0, 0.0], 10.0);
        let lights = TraceLights::new(lighting, &view);
        let mut film = Film::new(Region { x0: 998.0, y0: 998.0, px: 1.0, w: 4, h: 4 });
        render(&scene, &view, &lights, &TraceOptions { bounces: 1, ..Default::default() }, &mut film, 64);
        let n = film.samples as f64;
        film.sum.iter().map(|s| f64::from(s.light[1]) / n).sum::<f64>() / film.sum.len() as f64
    };
    let sky = Lighting { ambient: 1.0, lights: vec![] };
    let open = render_with(&sky, 1.0, 1.0);
    assert!(open > 0.3, "the sky lights it: {open}");
    let closed = render_with(&sky, 0.0, 1.0);
    assert!(closed < 1e-6, "fully occluded, no sky: {closed}");
    let half = render_with(&sky, 0.0, 0.5);
    assert!((half / open - 0.5).abs() < 0.02, "strength 0.5 takes half: {half} of {open}");
    // a light from the front, no sky
    let lit = Lighting { ambient: 0.0, ..Lighting::default() };
    let (a, b) = (render_with(&lit, 1.0, 1.0), render_with(&lit, 0.0, 1.0));
    assert!(a > 0.1 && (a - b).abs() < 1e-9, "a light's own light isn't occluded: {a} vs {b}");
}

/// A 2 × 1 image, clamped at its edges: `left` on the left half, `right` on the right (`srgb`: a colour image).
fn halves(left: [f64; 3], right: [f64; 3], srgb: bool) -> SurfaceImage {
    let px = |c: [f64; 3]| [c[0], c[1], c[2], 1.0].map(|v| (v * 255.0).round() as u8);
    SurfaceImage { width: 2, height: 1, texels: Arc::new(vec![px(left), px(right)]), srgb, span: UV_SPAN, wrap: [Wrap::Clamp; 2], transform: None }
}

/// The mean light (linear RGB) of a 4 × 4 pixel patch at (x, y) of a 100-point square seen straight on.
fn patch(solid: TraceSolid, lighting: &Lighting, (x, y): (f64, f64), samples: u32) -> [f64; 3] {
    let scene = TraceScene::new(&[solid]);
    let camera = crate::Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [50.0, 50.0, 0.0], 100.0);
    let lights = TraceLights::new(lighting, &view);
    let mut film = Film::new(Region { x0: x - 2.0, y0: y - 2.0, px: 1.0, w: 4, h: 4 });
    render(&scene, &view, &lights, &TraceOptions { bounces: 2, ..Default::default() }, &mut film, samples);
    let n = f64::from(film.samples) * film.sum.len() as f64;
    [0, 1, 2].map(|k| film.sum.iter().map(|s| f64::from(s.light[k])).sum::<f64>() / n)
}

/// A metallic-roughness map makes a red plastic member metal where its blue is 1: there the sky's reflection takes
/// the red colour (no white coat), and its green roughness sets the gloss per texel.
#[test]
fn a_metallic_roughness_map_switches_metal_per_texel() {
    let maps = SurfaceMaps {
        metal_rough: Some(halves([0.0, 0.5, 1.0], [0.0, 0.5, 0.0], false)),
        metallic: 1.0,
        roughness: 1.0,
        roughness_mean: 0.5,
        ..Default::default()
    };
    let solid = TraceSolid {
        mesh: square(100.0, false).into(),
        color: [0.9, 0.05, 0.05],
        material: Material { roughness: Some(0.5), ..Material::of(MaterialKind::Plastic) },
        maps: vec![],
        image: None,
        surface: Some(Arc::new(maps)),
    };
    let sky = Lighting { ambient: 1.0, lights: vec![] };
    let metal = patch(solid.clone(), &sky, (10.0, 50.0), 64);
    let plastic = patch(solid, &sky, (90.0, 50.0), 64);
    assert!(metal[0] > 0.2 && metal[1] < metal[0] / 20.0, "metal reflects in its own colour: {metal:?}");
    assert!(plastic[1] > 3.0 * metal[1], "plastic's coat reflects white: {plastic:?} vs metal {metal:?}");
    // roughness: the member's (0.5) times the texel's over the map's mean
    let m = SurfaceMaps {
        metal_rough: Some(halves([0.0, 0.25, 1.0], [0.0, 1.0, 0.0], false)),
        metallic: 0.5,
        roughness: 1.0,
        roughness_mean: 0.5,
        ..Default::default()
    };
    let (a, r) = m.metal_rough_at([0.0, 0.0], 0.4).unwrap();
    assert!((a - 0.5).abs() < 1e-9 && (r - 0.4 * (64.0 / 255.0) / 0.5).abs() < 1e-6, "{a} {r}");
    let (_, r) = m.metal_rough_at([UV_SPAN, 0.0], 0.8).unwrap();
    assert_eq!(r, 1.0, "clamped");
}

/// An emissive map lights the member where its colour is, and the light it sends onto another surface comes from
/// there too.
#[test]
fn an_emissive_map_glows_per_texel() {
    let maps = SurfaceMaps { emissive: Some(halves([1.0; 3], [0.0; 3], true)), emissive_mean: [0.5; 3], ..Default::default() };
    let solid = TraceSolid {
        mesh: square(100.0, false).into(),
        color: [1.0; 3],
        material: Material { emission: 1.0, ..Material::of(MaterialKind::Matte) },
        maps: vec![],
        image: None,
        surface: Some(Arc::new(maps)),
    };
    let dark = Lighting { ambient: 0.0, lights: vec![] };
    let lit = patch(solid.clone(), &dark, (10.0, 50.0), 8);
    let off = patch(solid.clone(), &dark, (90.0, 50.0), 8);
    // the member's emission (1) over the mean (0.5) where the map is white: twice as bright as without a map
    assert!(lit[1] > 1.5 && off[1] < 1e-6, "{lit:?} {off:?}");
    // its glowing triangles, sampled as lights, give the light of the map at the point drawn
    let scene = TraceScene::new(&[solid]);
    let mut seen = (0, 0);
    for k in 0..400 {
        let u = (f64::from(k) + 0.5) / 400.0;
        let q = scene.emitters.sample(&scene.solids, u, (u * 7.31).fract(), (u * 3.77).fract()).unwrap();
        let bright = q.radiance[0] > 1.0;
        assert_eq!(bright, q.p[0] < 50.0, "at {:?}: {:?}", q.p, q.radiance);
        if bright { seen.0 += 1 } else { seen.1 += 1 }
    }
    assert!(seen.0 > 100 && seen.1 > 100, "{seen:?}");
}
