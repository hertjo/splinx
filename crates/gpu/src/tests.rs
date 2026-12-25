use std::sync::Arc;

use splinx_three::trace::{Environment, Film, Region, TraceLights, TraceOptions, TraceScene, TraceSolid, TraceView, render};
use splinx_three::{Camera, Lighting, Material, MaterialKind, Mesh, extrude, revolve};

use super::tracer;

fn ball(r: f64, at: [f64; 3]) -> Mesh {
    let mut m = revolve(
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
    let c = m.center();
    m.translate([at[0] - c[0], at[1] - c[1], at[2] - c[2]]);
    m
}

fn solid(mesh: Mesh, color: [f64; 3], material: Material) -> TraceSolid {
    TraceSolid { mesh: mesh.into(), color, material, maps: vec![], image: None, surface: None }
}

/// A floor, and on it a plastic, a metal, a glass and a frosted ball, and a glowing one.
fn scene() -> TraceScene {
    let mut floor = extrude(&[vec![[-200.0, -200.0], [200.0, -200.0], [200.0, 200.0], [-200.0, 200.0]]], 4.0, true);
    floor.translate([0.0, 0.0, -24.0]);
    let mut glow = Material::of(MaterialKind::Matte);
    glow.emission = 4.0;
    let mut frosted = Material::of(MaterialKind::Glass);
    frosted.roughness = Some(0.4);
    TraceScene::new(&[
        solid(floor, [0.85, 0.85, 0.82], Material::of(MaterialKind::Matte)),
        solid(ball(18.0, [-45.0, 0.0, 0.0]), [0.9, 0.3, 0.2], Material::default()),
        solid(ball(18.0, [0.0, 0.0, 0.0]), [0.95, 0.8, 0.5], Material::of(MaterialKind::Metal)),
        solid(ball(18.0, [45.0, 0.0, 0.0]), [0.7, 0.9, 1.0], Material::of(MaterialKind::Glass)),
        solid(ball(12.0, [0.0, 45.0, 0.0]), [0.8, 0.95, 0.8], frosted),
        solid(ball(6.0, [-30.0, 40.0, 20.0]), [1.0, 0.8, 0.5], glow),
    ])
}

/// The same picture on the GPU and the CPU: their averages per channel and pixel by pixel agree within the noise.
fn compare(view: &TraceView, lights: &TraceLights, what: &str) {
    compare_with(view, lights, &TraceOptions::default(), what);
}

fn compare_with(view: &TraceView, lights: &TraceLights, options: &TraceOptions, what: &str) {
    let Some(t) = tracer() else {
        eprintln!("no GPU here: {what} not compared");
        return;
    };
    let scene = scene();
    let options = options.clone();
    let region = Region { x0: -90.0, y0: -60.0, px: 3.0, w: 60, h: 40 };
    let mut cpu = Film::new(region);
    cpu.denoise = false;
    render(&scene, view, lights, &options, &mut cpu, 384);
    let g = t.upload(&scene, lights, &options).expect("the GPU takes this scene");
    let mut gpu = Film::new(region);
    gpu.denoise = false;
    for _ in 0..12 {
        assert!(t.render(&g, view, lights, &options, &mut gpu, 128), "{what}: the GPU rendered");
    }
    let (a, b) = (cpu.rgba8(), gpu.rgba8());
    let mean = |px: &[u8], k: usize| px.chunks(4).map(|p| f64::from(p[k])).sum::<f64>() / (px.len() / 4) as f64;
    for k in 0..4 {
        let (ma, mb) = (mean(&a, k), mean(&b, k));
        assert!((ma - mb).abs() < 2.5, "{what}: channel {k} averages {ma:.2} (CPU) and {mb:.2} (GPU)");
    }
    let diff = a.iter().zip(&b).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.len() as f64;
    eprintln!(
        "{what} on {}: means {:?} / {:?}, pixel difference {diff:.2}",
        t.name,
        (0..4).map(|k| mean(&a, k) as i32).collect::<Vec<_>>(),
        (0..4).map(|k| mean(&b, k) as i32).collect::<Vec<_>>()
    );
    assert!(diff < 6.0, "{what}: pixels differ by {diff:.2} on average");
}

#[test]
fn the_gpu_renders_what_the_cpu_renders() {
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    compare(&view, &lights, "the lighting's lights and the sky");
}

#[test]
fn the_gpu_renders_an_environment_as_the_cpu_does() {
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    let mut lights = TraceLights::new(&Lighting { ambient: 0.0, lights: vec![] }, &view);
    lights.environment = Some(Arc::new(Environment::preset("studio").expect("a preset")));
    compare(&view, &lights, "the studio environment");
}

#[test]
fn the_gpu_blurs_through_a_lens_as_the_cpu_does() {
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let mut view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    view.aperture = 12.0;
    view.blades = 6;
    let mut lights = TraceLights::new(&Lighting::default(), &view);
    lights.softboxes = true;
    compare(&view, &lights, "a lens and softboxes");
}

#[test]
fn the_gpu_renders_fog_and_light_shafts_as_the_cpu_does() {
    // haze round the balls: the lights' and the glowing ball's light scattered in it (light shafts, a glow)
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let fog = splinx_three::trace::Fog {
        sigma_t: 0.006,
        albedo: [0.9, 0.92, 0.95],
        g: 0.3,
        lo: [-150.0, -150.0, -24.0],
        hi: [150.0, 150.0, 80.0],
        smoke: None,
    };
    compare_with(&view, &lights, &TraceOptions { fog: Some(fog), ..Default::default() }, "fog");
}

#[test]
fn the_gpu_renders_smoke_as_the_cpu_does() {
    // a plume of smoke rising among the balls, and wisps: the density varies, marched on both
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    for shape in [splinx_three::trace::SmokeShape::Plume, splinx_three::trace::SmokeShape::Wisps] {
        let fog = splinx_three::trace::Fog {
            sigma_t: 0.03,
            albedo: [0.92, 0.92, 0.94],
            g: 0.2,
            lo: [-120.0, -120.0, -24.0],
            hi: [120.0, 120.0, 90.0],
            smoke: Some(splinx_three::trace::Smoke { shape, scale: 0.3, detail: 4, cover: 0.6, time: 1.5 }),
        };
        compare_with(&view, &lights, &TraceOptions { fog: Some(fog), ..Default::default() }, &format!("smoke {shape:?}"));
    }
}

#[test]
fn scenes_the_gpu_cant_render_go_to_the_cpu() {
    let Some(t) = tracer() else { return };
    let scene = scene();
    let camera = Camera::default();
    let view = TraceView::new(&camera, [0.0; 3], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let catcher = TraceOptions {
        catcher: Some(splinx_three::trace::Catcher { point: [0.0, 0.0, -24.0], normal: [0.0, 0.0, 1.0], darkness: 0.5, environment: 0.0 }),
        ..Default::default()
    };
    assert!(t.upload(&scene, &lights, &catcher).is_none());
    assert!(t.upload(&scene, &lights, &TraceOptions::default()).is_some());
}

#[test]
fn the_accelerator_keeps_a_scene_while_the_view_turns_and_refuses_what_needs_the_cpu() {
    use splinx_three::trace::Accelerator;
    if tracer().is_none() {
        return;
    }
    let accel = super::Accel::new();
    let scene = Arc::new(scene());
    let region = Region { x0: -40.0, y0: -30.0, px: 4.0, w: 20, h: 15 };
    for x in [10.0, 25.0, 40.0] {
        // the camera turns: the lights turn with it, the scene's arrays stay on the GPU
        let view = TraceView::new(&Camera { x, y: -30.0, z: 0.0, perspective: 35.0 }, [0.0, 10.0, 0.0], 200.0);
        let lights = TraceLights::new(&Lighting::default(), &view);
        let mut film = Film::new(region);
        assert!(accel.render(&scene, &view, &lights, &TraceOptions::default(), &mut film, 4));
        assert_eq!(film.samples, 4);
        assert!(film.rgba8().chunks(4).any(|p| p[3] == 255));
    }
    assert_eq!(accel.kept.lock().map(|k| k.len()).unwrap_or(0), 1, "uploaded once");
    let view = TraceView::new(&Camera::default(), [0.0; 3], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let catcher = TraceOptions {
        catcher: Some(splinx_three::trace::Catcher { point: [0.0, 0.0, -24.0], normal: [0.0, 0.0, 1.0], darkness: 0.5, environment: 0.0 }),
        ..Default::default()
    };
    let mut film = Film::new(region);
    assert!(!accel.render(&scene, &view, &lights, &catcher, &mut film, 4), "a shadow catcher: the CPU's");
    assert_eq!(film.samples, 0);
    drop(scene);
    // a scene gone is let go of
    let other = Arc::new(super::tests::scene());
    let mut film = Film::new(region);
    assert!(accel.render(&other, &view, &lights, &TraceOptions::default(), &mut film, 1));
    assert_eq!(accel.kept.lock().map(|k| k.len()).unwrap_or(0), 1);
}

#[test]
fn the_software_walk_and_the_ray_tracing_hardware_render_alike() {
    let (Some(hw), Some(sw)) = (super::Tracer::with(true), super::Tracer::with(false)) else { return };
    if !hw.hardware {
        return;
    }
    assert!(!sw.hardware);
    let camera = Camera { x: 25.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 10.0, 0.0], 200.0);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let region = Region { x0: -90.0, y0: -60.0, px: 3.0, w: 60, h: 40 };
    let scene = scene();
    let picture = |t: &super::Tracer| {
        let g = t.upload(&scene, &lights, &TraceOptions::default()).expect("takes the scene");
        let mut film = Film::new(region);
        film.denoise = false;
        assert!(t.render(&g, &view, &lights, &TraceOptions::default(), &mut film, 512));
        film.rgba8()
    };
    let (a, b) = (picture(&hw), picture(&sw));
    let diff = a.iter().zip(&b).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.len() as f64;
    assert!(diff < 2.0, "hardware and software differ by {diff:.2} a pixel");
}

#[test]
fn the_gpu_composites_splats_as_the_cpu_does() {
    let Some(t) = tracer() else { return };
    // a few hundred overlapping splats of all sizes, colours and opacities, some elongated and turned
    let mut s = splinx_splat::Splats::default();
    let mut h = 0x9e37_79b9_7f4a_7c15u64;
    let mut r = || {
        h ^= h << 13;
        h ^= h >> 7;
        h ^= h << 17;
        (h % 10_000) as f32 / 10_000.0
    };
    for _ in 0..600 {
        s.means.push([r() * 4.0 - 2.0, r() * 3.0 - 1.5, r() * 4.0 - 2.0]);
        let q = [r() - 0.5, r() - 0.5, r() - 0.5, r() - 0.5];
        s.covariances.push(splinx_splat::covariance([0.02 + 0.2 * r(), 0.02 + 0.1 * r(), 0.02 + 0.05 * r()], q));
        s.colours.push([r(), r(), r()]);
        s.opacities.push(0.2 + 0.8 * r());
    }
    let cam = splinx_splat::Camera { distance: 6.0, azimuth: 20.0, elevation: 10.0, ..splinx_splat::Camera::default() };
    let (w, hgt) = (320, 200);
    let view = cam.view(w, hgt);
    let projected = splinx_splat::project(&s, &view);
    for bg in [None, Some([0.95, 0.94, 0.9])] {
        let cpu = splinx_splat::cpu_projected(&projected, &view, w, hgt, bg).expect("CPU render");
        let gpu = super::splat::composite(t, &projected, w, hgt, bg).expect("GPU render");
        assert_eq!((gpu.width, gpu.height), (w, hgt));
        let diff = cpu.rgba.iter().zip(&gpu.rgba).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / cpu.rgba.len() as f64;
        let worst = cpu.rgba.iter().zip(&gpu.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        let covered = cpu.rgba.chunks(4).filter(|p| p[3] > 128).count();
        eprintln!("splats, background {bg:?}: {covered} pixels covered of {}, average difference {diff:.3}, worst {worst}", w * hgt);
        assert!(covered * 8 > (w * hgt) as usize, "the splats cover the picture ({covered})");
        assert!(diff < 0.6 && worst < 24, "background {bg:?}: average difference {diff:.3}, worst {worst}");
    }
}
