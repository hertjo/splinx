use super::bvh::{Bvh, brute_force};
use super::*;
use crate::{Camera, Lighting, Material, Mesh, extrude};
use proptest::prelude::*;

fn cube(at: [f64; 2], size: f64) -> Mesh {
    let mut m = extrude(&[vec![at, [at[0] + size, at[1]], [at[0] + size, at[1] + size], [at[0], at[1] + size]]], size, true);
    m.smooth(40.0);
    m
}

proptest! {
    #[test]
    fn the_bvh_finds_what_brute_force_finds(seed in 0u64..400, ox in -2.0f64..2.0, oy in -2.0f64..2.0, dx in -1.0f64..1.0, dy in -1.0f64..1.0) {
        // a cloud of random triangles
        let mut h = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut r = || { h ^= h << 13; h ^= h >> 7; h ^= h << 17; (h % 10_000) as f64 / 5000.0 - 1.0 };
        let tris: Vec<[crate::V3; 3]> = (0..200).map(|_| {
            let c = [r() * 3.0, r() * 3.0, r() * 3.0];
            [0, 1, 2].map(|_| [c[0] + r() * 0.4, c[1] + r() * 0.4, c[2] + r() * 0.4])
        }).collect();
        let bvh = Bvh::build(&tris);
        let d = crate::unit([dx, dy, -1.0]).unwrap();
        let ray = Ray { o: [ox, oy, 5.0], d };
        let (a, b) = (bvh.closest(&ray, 1e-9, 1e9), brute_force(&tris, &ray, 1e-9, 1e9));
        prop_assert_eq!(a.map(|h| h.tri), b.map(|h| h.tri));
        if let (Some(a), Some(b)) = (a, b) { prop_assert!((a.t - b.t).abs() < 1e-9); }
        prop_assert_eq!(bvh.occluded(&ray, 1e-9, 1e9), b.is_some());
    }
}

#[test]
fn a_rays_hit_is_where_the_vector_drawing_puts_the_point() {
    let m = cube([0.0, 0.0], 100.0);
    for camera in [Camera::default(), Camera { x: 20.0, y: -50.0, z: 10.0, perspective: 40.0 }] {
        let (c, s) = (m.center(), m.size());
        let view = TraceView::new(&camera, c, s);
        let pr = camera.projector(c, s);
        let scene = TraceScene::new(&[TraceSolid {
            mesh: m.clone().into(),
            color: [1.0; 3],
            material: Material::default(),
            maps: vec![],
            image: None,
            surface: None,
        }]);
        // the front cap's centre and a corner region point: the ray through its projection meets it
        for p in [[50.0, 50.0, 0.0], [20.0, 70.0, 0.0]] {
            let (q, _) = pr.project(p);
            let ray = view.ray(q[0], q[1]);
            let (t, hit) = scene.hit(&ray, 1e-9, 1e9).expect("hits the cube");
            let d = (0..3).map(|k| (hit.p[k] - p[k]).powi(2)).sum::<f64>().sqrt();
            assert!(d < 1e-6, "{camera:?}: hit {:?}, expected {p:?} (t {t})", hit.p);
        }
    }
}

#[test]
fn rendering_is_the_same_whatever_the_threads_and_in_steps() {
    let scene = TraceScene::new(&[TraceSolid {
        mesh: cube([0.0, 0.0], 50.0).into(),
        color: [0.8, 0.3, 0.2],
        material: Material::default(),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    let camera = Camera::default();
    let view = TraceView::new(&camera, [25.0, 25.0, -25.0], 90.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let region = Region { x0: -20.0, y0: -20.0, px: 2.0, w: 48, h: 40 };
    let run = |threads: usize, steps: &[u32]| {
        let mut film = Film::new(region);
        for &k in steps {
            render(&scene, &view, &lights, &TraceOptions { threads, ..Default::default() }, &mut film, k);
        }
        film.rgba8()
    };
    let one = run(1, &[8]);
    assert_eq!(one, run(4, &[8]), "threads don't change the pixels");
    assert_eq!(one, run(3, &[3, 5]), "nor does rendering in steps");
    // something was drawn, and the background stayed clear
    assert!(one.chunks(4).any(|p| p[3] == 255) && one.chunks(4).any(|p| p[3] == 0));
}

#[test]
fn a_white_matte_surface_under_the_sky_alone_shows_the_sky() {
    // no lights, a white matte plane facing the viewer, ambient 1: what it reflects is (at most) the sky's light
    let plane = extrude(&[vec![[-1000.0, -1000.0], [1000.0, -1000.0], [1000.0, 1000.0], [-1000.0, 1000.0]]], 1.0, true);
    let scene = TraceScene::new(&[TraceSolid {
        mesh: plane.into(),
        color: [1.0; 3],
        material: Material::of(crate::MaterialKind::Matte),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0; 3], 10.0);
    let lights = TraceLights::new(&Lighting { ambient: 1.0, lights: vec![] }, &view);
    let mut film = Film::new(Region { x0: -2.0, y0: -2.0, px: 1.0, w: 4, h: 4 });
    render(&scene, &view, &lights, &TraceOptions { bounces: 1, ..Default::default() }, &mut film, 256);
    let n = film.samples as f32;
    for s in &film.sum {
        let c = s.light[0] / n;
        // facing the viewer, half the sky above and half below the horizon: between the floor and the sky's light
        assert!(c > 0.3 && c <= 1.0 + 1e-3, "{c}");
    }
}

#[test]
fn clear_glass_shows_the_page_behind_and_coloured_glass_tints_its_shadow() {
    let slab = |color: [f64; 3]| TraceSolid {
        mesh: cube([0.0, 0.0], 40.0).into(),
        color,
        material: Material::of(crate::MaterialKind::Glass),
        maps: vec![],
        image: None,
        surface: None,
    };
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [20.0, 20.0, -20.0], 70.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let mut film = Film::new(Region { x0: 15.0, y0: 15.0, px: 1.0, w: 10, h: 10 });
    render(&TraceScene::new(&[slab([1.0; 3])]), &view, &lights, &TraceOptions::default(), &mut film, 64);
    let a = film.sum.iter().map(|s| s.light[3]).sum::<f32>() / (film.sum.len() as f32 * film.samples as f32);
    // seen straight on, clear glass reflects about 8 % (two surfaces) and lets the rest of the page through
    assert!(a < 0.2, "coverage {a}");
    // a shadow ray through red glass keeps red and loses the rest
    let scene = TraceScene::new(&[slab([0.9, 0.1, 0.1])]);
    let pass = scene.transmittance(&Ray { o: [20.0, 20.0, 50.0], d: [0.0, 0.0, -1.0] }, 1e-9, 1e9);
    assert!(pass[0] > 2.0 * pass[1] && pass[1] < 0.5 && pass[0] > 0.2, "{pass:?}");
}

#[test]
fn map_art_paints_into_a_texture_and_reads_back_where_it_was_drawn() {
    use super::texture::Texture;
    use crate::{MapArt, MapShape};
    // a 100 × 100 red square with a 40 × 40 hole, half opaque blue over its right half
    let square = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
    let hole = vec![[30.0, 30.0], [70.0, 30.0], [70.0, 70.0], [30.0, 70.0]];
    let right = vec![[50.0, 0.0], [100.0, 0.0], [100.0, 100.0], [50.0, 100.0]];
    let map = MapArt {
        island: None,
        shapes: vec![
            MapShape { contours: vec![square, hole], rgb: [1.0, 0.0, 0.0], alpha: 1.0 },
            MapShape { contours: vec![right], rgb: [0.0, 0.0, 1.0], alpha: 0.5 },
        ],
        shade: true,
    };
    let t = Texture::paint(&map).expect("painted");
    let at = |x: f64, y: f64| t.sample([x, y]);
    assert!((at(10.0, 10.0)[0] - 1.0).abs() < 1e-3 && at(10.0, 10.0)[3] > 0.999, "red, opaque");
    assert!(at(40.0, 50.0)[3] < 1e-3, "the hole is clear (even-odd)");
    let mixed = at(80.0, 10.0);
    assert!((mixed[3] - 1.0).abs() < 1e-3 && (mixed[0] - 0.5).abs() < 1e-2 && (mixed[2] - 0.5).abs() < 1e-2, "{mixed:?}");
    assert!((at(60.0, 50.0)[3] - 0.5).abs() < 1e-2, "blue alone over the hole");
    assert_eq!(at(-50.0, 10.0), [0.0; 4], "nothing outside");
    // an edge through the middle of a texel covers it by half (anti-aliased)
    let edge = at(30.0, 50.0)[3];
    assert!(edge > 0.4 && edge < 0.9, "{edge}");
}

#[test]
fn denoising_a_few_samples_comes_closer_to_the_converged_render() {
    let mut ball = crate::revolve(
        &(0..=24)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 24.0 - 0.5);
                [30.0 * a.cos(), 30.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        32,
    );
    ball.smooth(60.0);
    let scene = TraceScene::new(&[
        TraceSolid {
            mesh: cube([-60.0, 10.0], 40.0).into(),
            color: [0.8, 0.3, 0.2],
            material: Material::default(),
            maps: vec![],
            image: None,
            surface: None,
        },
        TraceSolid { mesh: ball.into(), color: [0.3, 0.5, 0.9], material: Material::default(), maps: vec![], image: None, surface: None },
    ]);
    let camera = Camera::default();
    let view = TraceView::new(&camera, [0.0, 20.0, -20.0], 140.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let region = Region { x0: -80.0, y0: -40.0, px: 2.0, w: 80, h: 50 };
    let run = |spp: u32, denoise: bool| {
        let mut film = Film::new(region);
        film.denoise = denoise;
        render(&scene, &view, &lights, &TraceOptions::default(), &mut film, spp);
        film.averaged()
    };
    let reference = run(256, false);
    let err = |img: &[[f32; 4]]| -> f64 {
        img.iter().zip(&reference).map(|(a, b)| (0..3).map(|k| f64::from(a[k] - b[k]).powi(2)).sum::<f64>()).sum::<f64>().sqrt()
    };
    let (raw, smooth) = (err(&run(4, false)), err(&run(4, true)));
    assert!(smooth < 0.7 * raw, "denoised error {smooth:.3} vs raw {raw:.3}");
}

#[test]
fn denoising_a_few_samples_takes_out_the_fireflies() {
    // glass and metal before a matte wall in the studio: at a sample or two, paths that find a softbox through the
    // glass or a bounce paint pixels far brighter than they should be
    let ball = |r: f64, at: [f64; 3]| {
        let mut m = crate::revolve(
            &(0..=24)
                .map(|k| {
                    let a = std::f64::consts::PI * (f64::from(k) / 24.0 - 0.5);
                    [r * a.cos(), r * a.sin()]
                })
                .collect::<Vec<_>>(),
            false,
            0.0,
            360.0,
            48,
        );
        m.smooth(60.0);
        let c = m.center();
        m.translate([at[0] - c[0], at[1] - c[1], at[2] - c[2]]);
        m
    };
    let wall = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
    let mut glass = Material::of(crate::MaterialKind::Glass);
    glass.opacity = 0.06;
    let scene = TraceScene::new(&[
        TraceSolid {
            mesh: wall.into(),
            color: [0.9; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        },
        TraceSolid { mesh: ball(30.0, [0.0, 0.0, 40.0]).into(), color: [0.95, 0.97, 1.0], material: glass, maps: vec![], image: None, surface: None },
        TraceSolid {
            mesh: ball(15.0, [50.0, 0.0, 20.0]).into(),
            color: [0.9, 0.7, 0.3],
            material: Material::of(crate::MaterialKind::Metal),
            maps: vec![],
            image: None,
            surface: None,
        },
    ]);
    let camera = Camera { x: -13.0, y: -4.0, z: 0.0, perspective: 22.0 };
    let view = TraceView::new(&camera, [0.0, 0.0, 20.0], 200.0);
    let mut lights = TraceLights::new(&Lighting { ambient: 0.38, lights: vec![] }, &view);
    lights.environment = Some(std::sync::Arc::new(Environment::preset("studio").unwrap()));
    let region = Region { x0: -90.0, y0: -60.0, px: 1.0, w: 180, h: 120 };
    let run = |spp: u32, denoise: bool| {
        let mut film = Film::new(region);
        film.denoise = denoise;
        render(&scene, &view, &lights, &TraceOptions::default(), &mut film, spp);
        film.rgba8()
    };
    let reference = run(256, false);
    // pixels clearly brighter than they should be (the three channels together 90 levels above)
    let bright = |px: &[u8]| {
        px.chunks(4)
            .zip(reference.chunks(4))
            .filter(|(a, b)| u32::from(a[0]) + u32::from(a[1]) + u32::from(a[2]) > u32::from(b[0]) + u32::from(b[1]) + u32::from(b[2]) + 90)
            .count()
    };
    let pixels = reference.len() / 4;
    let (raw, smooth) = (bright(&run(1, false)), bright(&run(1, true)));
    assert!(raw * 10 > pixels, "the studio does make fireflies at one sample ({raw} of {pixels})");
    // without taking the fireflies out, the denoiser keeps about one pixel in ten of them
    assert!(smooth * 33 < pixels, "{smooth} fireflies left of {pixels} pixels ({raw} before denoising)");
    // converged, the picture is as it was
    let converged = run(256, true);
    let diff = converged.iter().zip(&reference).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / reference.len() as f64;
    assert!(diff < 1.5, "a converged render moved by {diff:.2} a channel");
}

#[test]
fn a_glass_ball_focuses_light_into_a_bright_caustic_on_the_floor() {
    use super::photons::PhotonMap;
    // a glass ball above a matte floor, lit from straight in front (the light comes along +z towards −z)
    let ball = {
        let mut m = crate::revolve(
            &(0..=32)
                .map(|k| {
                    let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                    [20.0 * a.cos(), 20.0 * a.sin()]
                })
                .collect::<Vec<_>>(),
            false,
            0.0,
            360.0,
            48,
        );
        m.smooth(60.0);
        m
    };
    let floor = extrude(&[vec![[-200.0, -200.0], [200.0, -200.0], [200.0, 200.0], [-200.0, 200.0]]], 2.0, true);
    let mut floor = floor;
    // a glass ball of radius 20 focuses parallel light about 30 from its centre (f = nR / 2(n − 1)); a revolved
    // solid stands behind the art plane, so its centre is where its bounds say
    let cz = ball.center()[2];
    floor.translate([0.0, 0.0, cz - 30.0]);
    let scene = TraceScene::new(&[
        TraceSolid {
            mesh: ball.into(),
            color: [1.0; 3],
            material: Material::of(crate::MaterialKind::Glass),
            maps: vec![],
            image: None,
            surface: None,
        },
        TraceSolid {
            mesh: floor.into(),
            color: [0.8; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        },
    ]);
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0; 3], 200.0);
    let lighting = Lighting { ambient: 0.2, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
    let lights = TraceLights::new(&lighting, &view);
    let map = PhotonMap::build(&scene, &lights, 200_000, 0).expect("photons");
    assert!(map.len() > 1000, "{}", map.len());
    let n = [0.0, 0.0, 1.0];
    let top = cz - 30.0;
    // under the ball's centre the lens focuses: far brighter than the unfocused light a sun gives (and than the
    // floor beside the ball, which gets no caustic photons at all)
    let focus = map.irradiance([0.0, 0.0, top], n)[1];
    let beside = map.irradiance([45.0, 0.0, top], n)[1];
    let sun = lights.suns[0].irradiance[1];
    assert!(focus > 2.0 * sun && beside < 0.05 * sun, "focus {focus:.3}, beside {beside:.3}, sun {sun:.3}");
    // the same photons every time
    let again = PhotonMap::build(&scene, &lights, 200_000, 0).unwrap();
    assert_eq!(again.irradiance([0.0, 0.0, top], n), map.irradiance([0.0, 0.0, top], n));
}

#[test]
fn a_ray_along_an_axis_on_a_boxs_face_still_hits() {
    // the ball's equator lies in y = 0, where a ray straight down the z axis at y = 0 runs along box faces
    let m = crate::revolve(
        &(0..=32)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                [20.0 * a.cos(), 20.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        48,
    );
    let scene =
        TraceScene::new(&[TraceSolid { mesh: m.into(), color: [1.0; 3], material: Material::default(), maps: vec![], image: None, surface: None }]);
    for o in [[5.0, 0.0, 60.0], [0.0, 0.0, 60.0], [0.0, 7.0, 60.0]] {
        assert!(scene.hit(&Ray { o, d: [0.0, 0.0, -1.0] }, 1e-6, 1e9).is_some(), "{o:?}");
    }
}

mod roughness {
    use super::bsdf::Bsdf;
    use super::sampler::Sampler;
    use crate::{Material, MaterialKind, dot};

    /// Samples of a rough interface at normal incidence (n = +z, the view straight down it): (wi, weight) of each.
    fn samples(eta: f64, alpha: f64, n: u32) -> Vec<([f64; 3], f64)> {
        (0..n)
            .filter_map(|i| {
                let s = Sampler::new(i, 0, 0, 3);
                let (c, _) = s.pair(0);
                let (u, v) = s.pair(1);
                Bsdf::sample_rough_interface([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], eta, alpha, c, u, v).map(|x| (x.wi, x.weight[0]))
            })
            .collect()
    }

    #[test]
    fn a_rough_interface_between_equal_indices_lets_the_light_through_unbent() {
        // no change of index: no reflection, every direction straight on, and (nearly) all the light kept
        let got = samples(1.0, 0.3, 4000);
        assert!(got.iter().all(|(wi, _)| wi[2] < -0.999_999));
        let mean = got.iter().map(|(_, w)| w).sum::<f64>() / 4000.0;
        assert!(mean > 0.9 && mean < 1.01, "kept {mean:.3}");
    }

    #[test]
    fn a_nearly_smooth_rough_interface_is_the_smooth_one_and_more_roughness_spreads_the_light() {
        let wo = crate::unit([0.3, 0.0, 1.0]).unwrap();
        let n = [0.0, 0.0, 1.0];
        let smooth = Bsdf::sample_interface(n, wo, 1.0 / 1.5, 0.9).unwrap().wi;
        let nearly = Bsdf::sample_rough_interface(n, wo, 1.0 / 1.5, 1e-4, 0.9, 0.3, 0.7).unwrap().wi;
        assert!(dot(smooth, nearly) > 0.999_999, "{smooth:?} {nearly:?}");
        // into glass at normal incidence: about 4 % reflected, the rest refracted round straight down, the spread
        // (the mean angle off straight down) growing with the roughness
        let spread = |alpha: f64| {
            let got = samples(1.0 / 1.5, alpha, 4000);
            let through: Vec<_> = got.iter().filter(|(wi, _)| wi[2] < 0.0).collect();
            let reflected = (got.len() - through.len()) as f64 / got.len() as f64;
            (reflected, through.iter().map(|(wi, _)| (-wi[2]).clamp(-1.0, 1.0).acos()).sum::<f64>() / through.len() as f64)
        };
        let (r1, s1) = spread(0.05);
        let (r2, s2) = spread(0.4);
        assert!(r1 > 0.02 && r1 < 0.07 && r2 < 0.12, "reflected {r1:.3} {r2:.3}");
        assert!(s1 < 0.05 && s2 > 3.0 * s1, "spread {s1:.3} {s2:.3} rad");
    }

    #[test]
    fn roughness_sets_the_gloss_of_metal_and_plastic_and_frosts_glass() {
        let with = |kind: MaterialKind, r: Option<f64>| Bsdf::new(&Material { roughness: r, ..Material::of(kind) }, [0.8; 3], (0.5, 0.3));
        // unset: the lighting's gloss, smooth glass
        assert!((with(MaterialKind::Plastic, None).alpha - 0.3).abs() < 1e-12);
        assert_eq!(with(MaterialKind::Glass, None).frost, 0.0);
        // set: α = r²
        assert!((with(MaterialKind::Metal, Some(0.5)).alpha - 0.25).abs() < 1e-12);
        assert!((with(MaterialKind::Plastic, Some(0.2)).alpha - 0.04).abs() < 1e-12);
        assert!((with(MaterialKind::Glass, Some(0.6)).frost - 0.36).abs() < 1e-12);
        // matte stays fully diffuse
        assert_eq!(with(MaterialKind::Matte, Some(0.1)).alpha, 1.0);
    }
}

#[test]
fn rough_plastic_in_the_vector_drawing_has_a_broader_dimmer_highlight() {
    use crate::{MaterialKind, shade_material};
    let light = Lighting::default();
    let dir = crate::unit(light.lights[0].dir).unwrap();
    let view = [0.0, 0.0, 1.0];
    // the normal halfway between the light and the eye: the highlight's peak, and a normal a little off it
    let peak = crate::unit([dir[0] + view[0], dir[1] + view[1], dir[2] + view[2]]).unwrap();
    let off = crate::unit([peak[0] + 0.25, peak[1], peak[2]]).unwrap();
    let lum = |c: [f64; 3]| c[0] + c[1] + c[2];
    let look = |r: Option<f64>, n: [f64; 3]| {
        lum(shade_material([0.2, 0.2, 0.25], n, view, &light, &Material { roughness: r, ..Material::of(MaterialKind::Plastic) }).0)
    };
    let (sharp_peak, sharp_off) = (look(Some(0.1), peak), look(Some(0.1), off));
    let (rough_peak, rough_off) = (look(Some(0.7), peak), look(Some(0.7), off));
    assert!(rough_peak < sharp_peak, "dimmer at the peak: {rough_peak:.3} vs {sharp_peak:.3}");
    assert!(rough_peak - rough_off < sharp_peak - sharp_off, "broader: it falls off less away from the peak");
}

mod subsurface_walk {
    use super::sampler::Sampler;
    use super::subsurface::walk;
    use super::*;
    use crate::{Material, extrude};

    /// A slab `w` wide and `h` thick (its top at y = 0, y down: the body below), and the surface where light from
    /// straight above enters its top's middle.
    fn slab(w: f64, h: f64) -> (TraceScene, scene::Surface) {
        let mesh = extrude(&[vec![[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, h], [-w / 2.0, h]]], w, true);
        let scene = TraceScene::new(&[TraceSolid {
            mesh: mesh.into(),
            color: [1.0; 3],
            material: Material::default(),
            maps: vec![],
            image: None,
            surface: None,
        }]);
        let (lo, hi) = scene.bounds;
        let z = (lo[2] + hi[2]) / 2.0;
        let (_, entry) = scene.hit(&Ray { o: [0.0, -100.0, z], d: [0.0, 1.0, 0.0] }, 1e-6, 1e9).unwrap();
        (scene, entry)
    }

    /// Walks from the slab's top: (mean weight per channel leaving through the top, share of weight leaving through
    /// the bottom, mean distance from the entry where they leave the top).
    fn walks(w: f64, h: f64, color: [f64; 3], d: f64) -> ([f64; 3], f64, f64) {
        let (scene, entry) = slab(w, h);
        let n = 4000;
        let (mut top, mut bottom, mut dist, mut count) = ([0.0; 3], 0.0, 0.0, 0.0f64);
        for i in 0..n {
            let s = Sampler::new(i, 0, 0, 11);
            let mut dim = 0;
            let Some(out) = walk(&scene, &entry, color, d, &s, &mut dim, 1e-6) else { continue };
            if out.exit.p[1] < 1e-3 {
                top = [0, 1, 2].map(|k| top[k] + out.weight[k]);
                dist += (out.exit.p[0].powi(2) + (out.exit.p[2] - entry.p[2]).powi(2)).sqrt();
                count += 1.0;
            } else if out.exit.p[1] > h - 1e-3 {
                bottom += out.weight[1];
            }
        }
        (top.map(|v| v / f64::from(n)), bottom / f64::from(n), dist / count.max(1.0))
    }

    #[test]
    fn a_thick_translucent_body_gives_back_about_its_colour_near_where_light_went_in() {
        for a in [0.8, 0.5] {
            let (top, bottom, dist) = walks(2000.0, 2000.0, [a; 3], 10.0);
            assert!((top[0] - a).abs() < 0.05, "colour {a}: gave back {:.3}", top[0]);
            assert!(bottom < 1e-3, "nothing through 200 scatter distances: {bottom}");
            assert!(dist > 2.0 && dist < 60.0, "left {dist:.1} pt from the entry (scatter distance 10)");
        }
    }

    #[test]
    fn a_thin_translucent_slab_lets_light_through_and_a_red_body_glows_red() {
        let (_, thin, _) = walks(2000.0, 10.0, [0.8; 3], 10.0);
        let (_, thick, _) = walks(2000.0, 80.0, [0.8; 3], 10.0);
        assert!(thin > 0.2 && thick < 0.5 * thin, "through: thin {thin:.3}, thick {thick:.3}");
        let (top, _, _) = walks(2000.0, 2000.0, [0.8, 0.2, 0.15], 10.0);
        assert!(top[0] > 2.5 * top[1] && top[0] > 2.5 * top[2], "{top:?}");
    }
}

#[test]
fn a_glowing_ball_lights_the_floor_as_much_as_a_sphere_of_its_brightness_should() {
    // a white ball of radius 10 glowing with radiance 20 above a white matte floor, no other light at all
    let mut ball = crate::revolve(
        &(0..=48)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 48.0 - 0.5);
                [10.0 * a.cos(), 10.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        96,
    );
    ball.smooth(60.0);
    let cz = ball.center()[2];
    let mut floor = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
    floor.translate([0.0, 0.0, cz - 40.0]);
    let glow = Material { emission: 20.0, ..Material::of(crate::MaterialKind::Matte) };
    let scene = TraceScene::new(&[
        TraceSolid { mesh: ball.into(), color: [1.0; 3], material: glow, maps: vec![], image: None, surface: None },
        TraceSolid {
            mesh: floor.into(),
            color: [1.0; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        },
    ]);
    // where the floor's top is, and so the ball's height above it
    let top = scene.hit(&Ray { o: [30.0, 0.0, 1e4], d: [0.0, 0.0, -1.0] }, 1e-6, 1e9).unwrap().1.p[2];
    let h = cz - top;
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0; 3], 200.0);
    let lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
    let options = TraceOptions { bounces: 1, ..Default::default() };
    // the floor 30 to the side: a sphere of radiance L, radius r, its centre D away at θ from the floor's normal,
    // gives E = π L (r/D)² cos θ, so the white floor shows L (r/D)² cos θ
    let d = (30.0f64 * 30.0 + h * h).sqrt();
    let expect = 20.0 * (10.0 / d).powi(2) * (h / d);
    let mut film = Film::new(Region { x0: 29.5, y0: -0.5, px: 1.0, w: 1, h: 1 });
    film.denoise = false;
    render(&scene, &view, &lights, &options, &mut film, 512);
    let got = f64::from(film.sum[0].light[1]) / f64::from(film.samples);
    assert!((got - expect).abs() < 0.03 * expect, "floor {got:.4}, expected {expect:.4}");
    // and the ball itself shows its glow
    let mut film = Film::new(Region { x0: -0.5, y0: -0.5, px: 1.0, w: 1, h: 1 });
    film.denoise = false;
    render(&scene, &view, &lights, &options, &mut film, 16);
    let seen = f64::from(film.sum[0].light[1]) / f64::from(film.samples);
    assert!(seen > 19.0, "the glowing ball shows {seen:.2}");
}

#[test]
fn a_glowing_surface_in_the_vector_drawing_keeps_its_colour_facing_away_from_the_light() {
    use crate::{MaterialKind, shade_material};
    let light = Lighting::default();
    let dir = crate::unit(light.lights[0].dir).unwrap();
    let away = [-dir[0], -dir[1], -dir[2]];
    let base = [0.9, 0.4, 0.1];
    let plain = shade_material(base, away, [0.0, 0.0, 1.0], &light, &Material::of(MaterialKind::Plastic)).0;
    let lit = shade_material(base, away, [0.0, 0.0, 1.0], &light, &Material { emission: 1.0, ..Material::of(MaterialKind::Plastic) }).0;
    assert!(plain[0] < 0.8 * base[0], "unlit side is darker: {plain:?}");
    assert!((0..3).all(|k| (lit[k] - base[k]).abs() < 1e-9), "glowing shows its colour: {lit:?}");
}

#[test]
fn dispersive_glass_bends_blue_more_than_red() {
    let plain = Material::of(crate::MaterialKind::Glass);
    assert_eq!([0, 1, 2].map(|c| plain.ior(Some(c))), [Some(1.5); 3]);
    let fire = Material { dispersion: 1.0, ..plain };
    let [r, g, b] = [0, 1, 2].map(|c| fire.ior(Some(c)).unwrap());
    assert!(r < g && g < b && (g - 1.5).abs() < 1e-12 && (b - r - 0.06).abs() < 1e-12, "{r} {g} {b}");
    assert_eq!(Material { dispersion: 1.0, ..Material::default() }.ior(Some(2)), None);
}

#[test]
fn a_dispersive_glass_ball_focuses_blue_nearer_than_red() {
    use super::photons::PhotonMap;
    let ball = {
        let mut m = crate::revolve(
            &(0..=48)
                .map(|k| {
                    let a = std::f64::consts::PI * (f64::from(k) / 48.0 - 0.5);
                    [40.0 * a.cos(), 40.0 * a.sin()]
                })
                .collect::<Vec<_>>(),
            false,
            0.0,
            360.0,
            96,
        );
        m.smooth(60.0);
        m
    };
    let cz = ball.center()[2];
    let glass = Material { dispersion: 1.0, ..Material::of(crate::MaterialKind::Glass) };
    // blue's paraxial focus is about 57 behind the centre, red's about 62: the floor at each, and the balance of blue
    // to red in the light focused under the ball
    let balance = |depth: f64| {
        let mut floor = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
        floor.translate([0.0, 0.0, cz - depth]);
        let scene = TraceScene::new(&[
            TraceSolid { mesh: ball.clone().into(), color: [1.0; 3], material: glass, maps: vec![], image: None, surface: None },
            TraceSolid {
                mesh: floor.into(),
                color: [0.8; 3],
                material: Material::of(crate::MaterialKind::Matte),
                maps: vec![],
                image: None,
                surface: None,
            },
        ]);
        let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
        let view = TraceView::new(&camera, [0.0; 3], 300.0);
        let lighting = Lighting { ambient: 0.2, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
        let lights = TraceLights::new(&lighting, &view);
        let map = PhotonMap::build(&scene, &lights, 600_000, 0).expect("photons");
        let e = map.irradiance([0.0, 0.0, cz - depth], [0.0, 0.0, 1.0]);
        e[2] / e[0]
    };
    let (near, far) = (balance(57.0), balance(63.0));
    assert!(near > 1.15 * far, "blue / red at blue's focus {near:.3}, at red's {far:.3}");
}

#[test]
fn colour_grains_smooth_away_but_brightness_and_colour_edges_stay() {
    use super::film::Px;
    // a 40 × 20 film at 512 samples: a grey surface whose pixels each came out red, green or blue (as paths split at
    // dispersive glass leave them), the right half a different, orange surface
    let (w, h) = (40usize, 20usize);
    let mut film = Film::new(Region { x0: 0.0, y0: 0.0, px: 1.0, w: w as u32, h: h as u32 });
    film.samples = 512;
    let n = 512.0f32;
    let mut seed = 1u64;
    for y in 0..h {
        for x in 0..w {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let orange = x >= w / 2;
            let albedo = if orange { [0.9, 0.5, 0.1] } else { [0.6, 0.6, 0.6] };
            let base = if orange { [0.9f32, 0.5, 0.1] } else { [0.5f32; 3] };
            // a grain: one channel tripled, the others gone, then mostly averaged (a third of a grain per pixel)
            let c = (seed >> 33) as usize % 3;
            let light = [0, 1, 2].map(|k| base[k] * (0.7 + if k == c { 0.9 } else { 0.0 }));
            film.sum[y * w + x] = Px {
                light: [light[0] * n, light[1] * n, light[2] * n, n],
                albedo: albedo.map(|v| v * n),
                normal: [0.0, 0.0, n],
                depth: 10.0 * n,
                hits: n,
            };
        }
    }
    let raw: Vec<[f32; 4]> = film.sum.iter().map(|p| p.light.map(|v| v / n)).collect();
    let out = film.averaged();
    let lum = |c: &[f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let chroma_spread = |img: &[[f32; 4]]| {
        let left: Vec<f32> = (0..h).flat_map(|y| (2..w / 2 - 2).map(move |x| y * w + x)).map(|i| img[i][0] - img[i][2]).collect();
        let m = left.iter().sum::<f32>() / left.len() as f32;
        (left.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / left.len() as f32).sqrt()
    };
    let (before, after) = (chroma_spread(&raw), chroma_spread(&out));
    assert!(after < 0.33 * before, "colour noise {before:.3} → {after:.3}");
    // every pixel's brightness as it was, and the orange half still orange right up to the edge
    assert!(raw.iter().zip(&out).all(|(a, b)| (lum(a) - lum(b)).abs() < 1e-4));
    let edge = out[10 * w + w / 2];
    assert!(edge[0] > edge[2] + 0.4, "orange at the edge: {edge:?}");
}

#[test]
fn dispersive_glass_over_a_plain_wall_leaves_no_colour_grain() {
    // a dispersive glass ball in front of a white wall, lit from the front; pixels through the ball, at only 16
    // samples and undenoised, come out close to neutral (a random colour per path left them red, green or blue)
    let mut ball = crate::revolve(
        &(0..=32)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                [30.0 * a.cos(), 30.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        64,
    );
    ball.smooth(60.0);
    let cz = ball.center()[2];
    let mut wall = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
    wall.translate([0.0, 0.0, cz - 120.0]);
    let glass = Material { dispersion: 1.0, ..Material::of(crate::MaterialKind::Glass) };
    let scene = TraceScene::new(&[
        TraceSolid { mesh: ball.into(), color: [1.0; 3], material: glass, maps: vec![], image: None, surface: None },
        TraceSolid {
            mesh: wall.into(),
            color: [0.9; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        },
    ]);
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 30.0 };
    let view = TraceView::new(&camera, [0.0, 0.0, cz], 200.0);
    let lighting = Lighting { ambient: 0.3, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
    let lights = TraceLights::new(&lighting, &view);
    let options = TraceOptions { bounces: 4, ..Default::default() };
    // pixels across the ball's edge, where light meets it steeply and the colours part
    let mut film = Film::new(Region { x0: 14.0, y0: -8.0, px: 2.0, w: 8, h: 8 });
    film.denoise = false;
    render(&scene, &view, &lights, &options, &mut film, 16);
    let n = f64::from(film.samples);
    let worst = film
        .sum
        .iter()
        .map(|p| {
            let c = [0, 1, 2].map(|k| f64::from(p.light[k]) / n);
            let lum = (c[0] + c[1] + c[2]) / 3.0;
            c.iter().map(|v| (v - lum).abs()).fold(0.0, f64::max) / lum.max(1e-6)
        })
        .fold(0.0, f64::max);
    // the true rainbow fringe at the very rim tints a pixel by up to about a sixth; a colour chosen at random per path
    // left pixels four fifths off grey
    assert!(worst < 0.35, "a pixel's colour strays {:.0} % from grey", worst * 100.0);
}

#[test]
fn a_white_wall_under_an_environment_shows_the_light_it_gathers_from_all_round() {
    // a white matte wall facing the viewer, lit by nothing but the sunset surrounding (its low sun included)
    let wall = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
    let scene = TraceScene::new(&[TraceSolid {
        mesh: wall.into(),
        color: [1.0; 3],
        material: Material::of(crate::MaterialKind::Matte),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0; 3], 200.0);
    let mut lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
    let env = std::sync::Arc::new(Environment::preset("sunset").unwrap());
    lights.environment = Some(env.clone());
    // what it should show: (1/π) ∫ L(ω) max(0, ω · n) dω over the sphere, n towards the viewer
    let n = view.scene_to_view([0.0, 0.0, 1.0]);
    let (nt, np) = (600, 1200);
    let mut e = 0.0;
    for t in 0..nt {
        let theta = std::f64::consts::PI * (f64::from(t) + 0.5) / f64::from(nt);
        for p in 0..np {
            let phi = 2.0 * std::f64::consts::PI * (f64::from(p) + 0.5) / f64::from(np);
            let d = [theta.sin() * phi.sin(), -theta.cos(), theta.sin() * phi.cos()];
            let c = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
            if c > 0.0 {
                e += env.radiance(d)[1] * c * theta.sin() * (std::f64::consts::PI / f64::from(nt)) * (2.0 * std::f64::consts::PI / f64::from(np));
            }
        }
    }
    let expect = e / std::f64::consts::PI;
    let options = TraceOptions { bounces: 1, ..Default::default() };
    let mut film = Film::new(Region { x0: -0.5, y0: -0.5, px: 1.0, w: 1, h: 1 });
    film.denoise = false;
    render(&scene, &view, &lights, &options, &mut film, 1024);
    let got = f64::from(film.sum[0].light[1]) / f64::from(film.samples);
    assert!((got - expect).abs() < 0.04 * expect, "wall {got:.4}, expected {expect:.4}");
}

#[test]
fn a_lens_keeps_the_focal_plane_sharp_and_spreads_what_lies_off_it() {
    // through a lens blurring by 10, focused 20 in front of the centre: rays for one art-plane point, through
    // different points of the lens, meet on the focal plane and part elsewhere, the more the farther from it
    for camera in [Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 }, Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 40.0 }] {
        let mut view = TraceView::new(&camera, [0.0; 3], 100.0);
        view.aperture = 10.0;
        view.focus = 20.0;
        let at_depth = |r: &Ray, z: f64| {
            let t = (z - r.o[2]) / r.d[2];
            [r.o[0] + r.d[0] * t, r.o[1] + r.d[1] * t]
        };
        let rays: Vec<Ray> =
            (0..16).map(|k| view.ray_through_lens(12.0, -7.0, ((f64::from(k) + 0.5) / 16.0, (f64::from(k) * 0.618) % 1.0))).collect();
        let spread = |z: f64| {
            // the widest two rays apart there
            let pts: Vec<[f64; 2]> = rays.iter().map(|r| at_depth(r, z)).collect();
            pts.iter().flat_map(|p| pts.iter().map(move |q| (p[0] - q[0]).hypot(p[1] - q[1]))).fold(0.0, f64::max)
        };
        assert!(spread(20.0) < 1e-9, "sharp on the focal plane: {}", spread(20.0));
        assert!(spread(0.0) > 0.5 && spread(-40.0) > 2.0 * spread(0.0), "{} {}", spread(0.0), spread(-40.0));
        // a point one scene size (100) off the focal plane spreads over about the aperture (a disc 10 across; the 16
        // rays reach most of it)
        assert!((6.0..=10.5).contains(&spread(20.0 - 100.0)), "{}", spread(20.0 - 100.0));
        // without an aperture every ray is the pinhole's
        view.aperture = 0.0;
        let a = view.ray_through_lens(12.0, -7.0, (0.9, 0.3));
        let b = view.ray(12.0, -7.0);
        assert!((0..3).all(|k| (a.o[k] - b.o[k]).abs() < 1e-12 && (a.d[k] - b.d[k]).abs() < 1e-12));
    }
}

#[test]
fn lens_points_spread_evenly_and_apart_from_the_pixel_jitter() {
    use super::sampler::Sampler;
    // 64 samples of one pixel: the lens points fill most of the 8 × 8 cells of the square (random points fill about
    // 41, give or take 2.5), and don't line up with the pixel jitter
    let s = |i: u32| Sampler::new(5, 9, i, 3);
    let mut cells = std::collections::HashSet::new();
    let (mut sx, mut sy, mut sxy) = (0.0, 0.0, 0.0);
    for i in 0..64 {
        let (u, v) = s(i).halton(7);
        cells.insert(((u * 8.0) as u32, (v * 8.0) as u32));
        let (jx, _) = s(i).pair(0);
        sx += u - 0.5;
        sy += jx - 0.5;
        sxy += (u - 0.5) * (jx - 0.5);
    }
    assert!(cells.len() >= 48, "{} of 64 cells", cells.len());
    let corr = (sxy / 64.0 - sx * sy / 4096.0) / (1.0 / 12.0);
    assert!(corr.abs() < 0.35, "lens and jitter correlate {corr:.2}");
}

#[test]
fn a_bladed_aperture_fills_its_polygon_evenly() {
    // six blades: every point inside the hexagon inscribed in the unit circle, spread over all six of its triangles
    let mut sectors = [0u32; 6];
    for i in 0..600 {
        let (u, v) = ((f64::from(i) + 0.5) / 600.0, (f64::from(i) * 0.618_034) % 1.0);
        let (x, y) = super::view::lens_point_for_test(6, u, v);
        let a = y.atan2(x).rem_euclid(2.0 * std::f64::consts::PI);
        let k = ((a / (std::f64::consts::PI / 3.0)) as usize).min(5);
        // inside the hexagon: its apothem cos 30° along the sector's middle
        let mid = (k as f64 + 0.5) * std::f64::consts::PI / 3.0;
        assert!(x * mid.cos() + y * mid.sin() <= (std::f64::consts::PI / 6.0).cos() + 1e-9, "({x}, {y}) outside");
        sectors[k] += 1;
    }
    assert!(sectors.iter().all(|n| (85..=115).contains(n)), "{sectors:?}");
}

mod fog_render {
    use super::*;

    /// A wall of colour `c` facing the viewer, lit only by a light straight from the front, seen through `fog` (or
    /// none): the light of the pixel at its middle.
    fn wall_through(c: f64, fog: Option<Fog>) -> f64 {
        let wall = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
        let scene = TraceScene::new(&[TraceSolid {
            mesh: wall.into(),
            color: [c; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        }]);
        let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
        let view = TraceView::new(&camera, [0.0; 3], 200.0);
        let lighting = Lighting { ambient: 0.0, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
        let lights = TraceLights::new(&lighting, &view);
        let options = TraceOptions { bounces: 2, fog, ..Default::default() };
        let mut film = Film::new(Region { x0: -0.5, y0: -0.5, px: 1.0, w: 1, h: 1 });
        film.denoise = false;
        render(&scene, &view, &lights, &options, &mut film, 2048);
        f64::from(film.sum[0].light[1]) / f64::from(film.samples)
    }

    /// A slab of fog 100 thick in front of the wall (its front at z = 2: the box from z = 10 to 110).
    fn slab(sigma_t: f64, albedo: f64) -> Fog {
        Fog { sigma_t, albedo: [albedo; 3], g: 0.0, lo: [-1000.0, -1000.0, 10.0], hi: [1000.0, 1000.0, 110.0], smoke: None }
    }

    #[test]
    fn absorbing_fog_dims_the_light_both_ways_by_beer_lambert() {
        // light goes through the slab to the wall and back to the eye: e^{−2 σ 100}
        let clear = wall_through(1.0, None);
        let fogged = wall_through(1.0, Some(slab(0.005, 0.0)));
        let expect = clear * (-2.0f64 * 0.005 * 100.0).exp();
        assert!((fogged - expect).abs() < 0.03 * expect, "fogged {fogged:.4}, expected {expect:.4} (clear {clear:.4})");
    }

    #[test]
    fn scattering_fog_makes_the_light_in_the_air_visible() {
        // a black wall shows nothing by itself; through lit haze it shows the light the fog scatters back
        assert!(wall_through(0.0, None) < 1e-9);
        let haze = wall_through(0.0, Some(slab(0.005, 0.9)));
        assert!(haze > 0.05, "{haze}");
    }
}

#[test]
fn a_lamp_in_fog_glows_as_much_as_single_scattering_says() {
    // a small glowing ball (radius 2, radiance 400) in fog, a black wall behind; the ray of one pixel passes 10 to the
    // side of the ball and ends on the wall: its light is the lamp's, scattered once towards the eye along the way,
    // ∫ σs e^{−σt s} p(θ) Le π r₀² / r² e^{−σt r} ds
    let mut ball = crate::revolve(
        &(0..=24)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 24.0 - 0.5);
                [2.0 * a.cos(), 2.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        48,
    );
    ball.smooth(60.0);
    let c = ball.center();
    let mut wall = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 2.0, true);
    wall.translate([0.0, 0.0, c[2] - 100.0]);
    let glow = Material { emission: 400.0, ..Material::of(crate::MaterialKind::Matte) };
    let scene = TraceScene::new(&[
        TraceSolid { mesh: ball.into(), color: [1.0; 3], material: glow, maps: vec![], image: None, surface: None },
        TraceSolid {
            mesh: wall.into(),
            color: [0.0; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        },
    ]);
    let wall_z = scene.hit(&Ray { o: [0.0, 50.0, 1e4], d: [0.0, 0.0, -1.0] }, 1e-6, 1e9).unwrap().1.p[2];
    let fog = Fog { sigma_t: 0.004, albedo: [0.9; 3], g: 0.4, lo: [-300.0, -300.0, wall_z], hi: [300.0, 300.0, c[2] + 150.0], smoke: None };
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, c, 200.0);
    let lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
    let options = TraceOptions { bounces: 0, fog: Some(fog), ..Default::default() };
    let mut film = Film::new(Region { x0: c[0] - 0.05, y0: c[1] + 9.95, px: 0.1, w: 1, h: 1 });
    film.denoise = false;
    render(&scene, &view, &lights, &options, &mut film, 4096);
    let got = f64::from(film.sum[0].light[1]) / f64::from(film.samples);
    // the integral, along the ray from where it enters the fog to the wall (z falling), the ball 10 off it
    let (z0, z1) = (c[2] + 150.0, wall_z);
    let n = 200_000;
    let mut expect = 0.0;
    for i in 0..n {
        let z = z0 + (z1 - z0) * (f64::from(i) + 0.5) / f64::from(n);
        let s = z0 - z;
        let to = [0.0, -10.0, c[2] - z];
        let r = (to[1] * to[1] + to[2] * to[2]).sqrt();
        let cos = -to[2] / r; // the ray goes along −z: cos θ = (towards the ball) · (−z)
        let irradiance = 400.0 * std::f64::consts::PI * 4.0 / (r * r) * (-0.004 * r).exp();
        expect += 0.9 * 0.004 * (-0.004 * s).exp() * fog.phase(cos) * irradiance * (z0 - z1) / f64::from(n);
    }
    assert!((got - expect).abs() < 0.06 * expect, "glow {got:.4}, expected {expect:.4}");
}

mod environment_light {
    use super::*;

    fn ball(r: f64) -> Mesh {
        let mut m = crate::revolve(
            &(0..=32)
                .map(|k| {
                    let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                    [r * a.cos(), r * a.sin()]
                })
                .collect::<Vec<_>>(),
            false,
            0.0,
            360.0,
            64,
        );
        m.smooth(60.0);
        m
    }

    /// An environment of a dim sky with one small bright disc straight towards the viewer (+z), 3° across.
    fn sun_ahead() -> std::sync::Arc<Environment> {
        let (w, h) = (512usize, 256usize);
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let (theta, phi) = (std::f64::consts::PI * (y as f64 + 0.5) / h as f64, 2.0 * std::f64::consts::PI * (x as f64 + 0.5) / w as f64);
                let d = [theta.sin() * phi.sin(), -theta.cos(), theta.sin() * phi.cos()];
                if d[2] > (1.5f64).to_radians().cos() { [3000.0f32; 3] } else { [0.05; 3] }
            })
            .collect();
        std::sync::Arc::new(Environment::new(w, h, px).unwrap())
    }

    #[test]
    fn an_environments_sun_focuses_through_glass_into_a_caustic() {
        use super::super::photons::PhotonMap;
        let b = ball(20.0);
        let cz = b.center()[2];
        let mut floor = extrude(&[vec![[-200.0, -200.0], [200.0, -200.0], [200.0, 200.0], [-200.0, 200.0]]], 2.0, true);
        floor.translate([0.0, 0.0, cz - 30.0]);
        let scene = TraceScene::new(&[
            TraceSolid {
                mesh: b.into(),
                color: [1.0; 3],
                material: Material::of(crate::MaterialKind::Glass),
                maps: vec![],
                image: None,
                surface: None,
            },
            TraceSolid {
                mesh: floor.into(),
                color: [0.8; 3],
                material: Material::of(crate::MaterialKind::Matte),
                maps: vec![],
                image: None,
                surface: None,
            },
        ]);
        let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
        let view = TraceView::new(&camera, [0.0; 3], 200.0);
        // no lights of its own: the environment alone
        let mut lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
        lights.environment = Some(sun_ahead());
        let map = PhotonMap::build(&scene, &lights, 200_000, 0).expect("photons from the environment");
        let n = [0.0, 0.0, 1.0];
        let (focus, beside) = (map.irradiance([0.0, 0.0, cz - 30.0], n)[1], map.irradiance([45.0, 0.0, cz - 30.0], n)[1]);
        // the disc's light on a surface facing it, unfocused
        let direct = lights.environment_irradiance(n);
        assert!(focus > 2.0 * direct && beside < 0.05 * direct, "focus {focus:.2}, beside {beside:.2}, direct {direct:.2}");
    }

    #[test]
    fn the_page_catches_an_environments_shadow() {
        // a ball above the page lit only by an even sky: the page under it is shaded, far from it not
        let b = ball(20.0);
        let c = b.center();
        let scene = TraceScene::new(&[TraceSolid {
            mesh: b.into(),
            color: [0.8; 3],
            material: Material::of(crate::MaterialKind::Matte),
            maps: vec![],
            image: None,
            surface: None,
        }]);
        let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
        let view = TraceView::new(&camera, c, 200.0);
        let mut lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
        lights.environment = Some(std::sync::Arc::new(Environment::new(64, 32, vec![[1.0; 3]; 64 * 32]).unwrap()));
        let normal = [0.0, 0.0, 1.0];
        let catcher = Catcher { point: [c[0], c[1], c[2] - 22.0], normal, darkness: 1.0, environment: lights.environment_irradiance(normal) };
        let options = TraceOptions { bounces: 0, catcher: Some(catcher), ..Default::default() };
        let shade_at = |x: f64| {
            let mut film = Film::new(Region { x0: x - 0.5, y0: c[1] - 0.5, px: 1.0, w: 1, h: 1 });
            film.denoise = false;
            render(&scene, &view, &lights, &options, &mut film, 1024);
            f64::from(film.sum[0].light[3]) / f64::from(film.samples)
        };
        // just outside the ball's outline (it hides a good part of the sky there, two points above the page) and far
        // off
        let (under, far) = (shade_at(c[0] + 24.5), shade_at(c[0] + 150.0));
        assert!(under > 0.05 && far < 0.02, "beside the ball {under:.3}, far {far:.3}");
    }
}

#[test]
fn glass_focuses_light_onto_the_page_itself() {
    use super::photons::PhotonMap;
    // a glass ball before the page, no floor: lit from straight in front, its focus (about 30 behind its centre)
    // falls on the page, which catches the photons
    let mut b = crate::revolve(
        &(0..=32)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                [20.0 * a.cos(), 20.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        48,
    );
    b.smooth(60.0);
    let cz = b.center()[2];
    let scene = TraceScene::new(&[TraceSolid {
        mesh: b.into(),
        color: [1.0; 3],
        material: Material::of(crate::MaterialKind::Glass),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0; 3], 200.0);
    let lighting = Lighting { ambient: 0.2, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
    let lights = TraceLights::new(&lighting, &view);
    let page = ([0.0, 0.0, cz - 30.0], [0.0, 0.0, 1.0]);
    let map = PhotonMap::build_in(&scene, &lights, None, Some(page), 200_000, 0).expect("photons on the page");
    let n = [0.0, 0.0, 1.0];
    let (focus, beside) = (map.irradiance([0.0, 0.0, cz - 30.0], n)[1], map.irradiance([45.0, 0.0, cz - 30.0], n)[1]);
    let sun = lights.suns[0].irradiance[1];
    assert!(focus > 2.0 * sun && beside < 0.05 * sun, "focus {focus:.3}, beside {beside:.3}, sun {sun:.3}");
}

#[test]
fn dispersive_glass_lets_the_page_through_like_plain_glass() {
    // a glass ball alone over the page, seen through its middle and off it: the page shows through about as much
    // with dispersion as without (each colour's path once counted as covering the page: the ball came out white)
    let mut ball = crate::revolve(
        &(0..=32)
            .map(|k| {
                let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
                [30.0 * a.cos(), 30.0 * a.sin()]
            })
            .collect::<Vec<_>>(),
        false,
        0.0,
        360.0,
        64,
    );
    ball.smooth(60.0);
    let cz = ball.center()[2];
    let camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let view = TraceView::new(&camera, [0.0, 0.0, cz], 100.0);
    let lights = TraceLights::new(&Lighting { ambient: 0.3, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] }, &view);
    let coverage = |dispersion: f64| {
        let glass = Material { dispersion, ..Material::of(crate::MaterialKind::Glass) };
        let scene =
            TraceScene::new(&[TraceSolid { mesh: ball.clone().into(), color: [1.0; 3], material: glass, maps: vec![], image: None, surface: None }]);
        let mut film = Film::new(Region { x0: -20.0, y0: -4.0, px: 4.0, w: 10, h: 2 });
        film.denoise = false;
        render(&scene, &view, &lights, &TraceOptions { bounces: 4, ..Default::default() }, &mut film, 32);
        let n = f64::from(film.samples);
        film.sum.iter().map(|p| f64::from(p.light[3]) / n).sum::<f64>() / film.sum.len() as f64
    };
    let (plain, fire) = (coverage(0.0), coverage(0.6));
    assert!(plain < 0.5, "plain glass mostly lets the page through: {plain:.2}");
    assert!((fire - plain).abs() < 0.15, "dispersive {fire:.2} against plain {plain:.2}");
}

#[test]
fn a_models_vertex_colours_colour_where_the_ray_hits() {
    // a square of two triangles facing the viewer: red on the left edge, blue on the right
    let obj = "v 0 0 0 1 0 0\nv 100 0 0 0 0 1\nv 100 100 0 0 0 1\nv 0 100 0 1 0 0\nf 1 2 3\nf 1 3 4\n";
    let model = crate::Model::parse(obj.as_bytes()).unwrap();
    let mesh = model.mesh(1.0, [50.0, 50.0, 0.0]);
    assert_eq!(mesh.vertex_colors.len(), mesh.faces.len());
    let camera = Camera::default();
    let (c, s) = (mesh.center(), mesh.size());
    let (view, pr) = (TraceView::new(&camera, c, s), camera.projector(c, s));
    let scene = TraceScene::new(&[TraceSolid {
        mesh: mesh.clone().into(),
        color: [0.5; 3],
        material: Material::default(),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    let at = |x: f64| {
        let (q, _) = pr.project([x, 50.0, 0.0]);
        scene.hit(&view.ray(q[0], q[1]), 1e-9, 1e9).expect("hits the square").1.rgb.expect("coloured")
    };
    let (left, mid, right) = (at(2.0), at(50.0), at(98.0));
    assert!(left[0] > 0.9 && left[2] < 0.05, "red at the left: {left:?}");
    assert!(right[2] > 0.9 && right[0] < 0.05, "blue at the right: {right:?}");
    assert!((mid[0] - mid[2]).abs() < 0.05 && mid[0] > 0.1, "blended in the middle: {mid:?}");
    // without colours the solid's own colour is used
    let plain = TraceScene::new(&[TraceSolid {
        mesh: crate::Model::parse(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap().mesh(1.0, [0.0; 3]).into(),
        color: [0.5; 3],
        material: Material::default(),
        maps: vec![],
        image: None,
        surface: None,
    }]);
    assert!(plain.tris.iter().all(|t| t.rgb.is_none()));
}
