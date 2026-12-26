//! The GPU against the CPU on one scene: time per sample per pixel, and both pictures as PPM files.
//! `cargo run --release -p splinx-gpu --example bench -- [out dir]`

use std::time::Instant;

use splinx_three::trace::{Film, Region, TraceLights, TraceOptions, TraceScene, TraceSolid, TraceView, render};
use splinx_three::{Camera, Lighting, Material, MaterialKind, Mesh, extrude, revolve};

fn ball(r: f64, at: [f64; 3]) -> Mesh {
    let pts: Vec<[f64; 2]> = (0..=48)
        .map(|k| {
            let a = std::f64::consts::PI * (f64::from(k) / 48.0 - 0.5);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    let mut m = revolve(&pts, false, 0.0, 360.0, 96);
    m.smooth(60.0);
    let c = m.center();
    m.translate([at[0] - c[0], at[1] - c[1], at[2] - c[2]]);
    m
}

fn ppm(path: &std::path::Path, film: &Film) -> std::io::Result<()> {
    let px = film.rgba8_straight();
    let mut out = format!("P6 {} {} 255\n", film.region.w, film.region.h).into_bytes();
    for p in px.chunks(4) {
        // over a white page
        let a = u32::from(p[3]);
        out.extend((0..3).map(|k| ((u32::from(p[k]) * a + 255 * (255 - a)) / 255) as u8));
    }
    std::fs::write(path, out)
}

fn main() -> std::io::Result<()> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let mut floor = extrude(&[vec![[-300.0, -300.0], [300.0, -300.0], [300.0, 300.0], [-300.0, 300.0]]], 4.0, true);
    floor.translate([0.0, 0.0, -24.0]);
    let mut glow = Material::of(MaterialKind::Matte);
    glow.emission = 6.0;
    let mut frosted = Material::of(MaterialKind::Glass);
    frosted.roughness = Some(0.35);
    let opaque = std::env::var_os("OPAQUE").is_some();
    let solid = |mesh: splinx_three::Mesh, color, material: Material| {
        let material = if opaque && material.transparent() { Material::default() } else { material };
        TraceSolid { mesh: mesh.into(), color, material, maps: vec![], image: None, surface: None }
    };
    let scene = TraceScene::new(&[
        solid(floor, [0.85, 0.85, 0.82], Material::of(MaterialKind::Matte)),
        solid(ball(18.0, [-45.0, 0.0, 0.0]), [0.9, 0.3, 0.2], Material::default()),
        solid(ball(18.0, [0.0, 0.0, 0.0]), [0.95, 0.8, 0.5], Material::of(MaterialKind::Metal)),
        solid(ball(18.0, [45.0, 0.0, 0.0]), [0.7, 0.9, 1.0], Material::of(MaterialKind::Glass)),
        solid(ball(14.0, [-20.0, 45.0, -4.0]), [0.75, 0.95, 0.8], frosted),
        solid(ball(7.0, [25.0, 45.0, 12.0]), [1.0, 0.75, 0.45], glow),
    ]);
    let camera = Camera { x: 28.0, y: -30.0, z: 0.0, perspective: 35.0 };
    let view = TraceView::new(&camera, [0.0, 15.0, 0.0], 220.0);
    let mut lights = TraceLights::new(&Lighting::default(), &view);
    lights.softboxes = true;
    let options = TraceOptions::default();
    let region = Region { x0: -110.0, y0: -75.0, px: 0.25, w: 880, h: 560 };
    println!("{} triangles, {} × {} px", scene.len(), region.w, region.h);

    let mut cpu = Film::new(region);
    let t = Instant::now();
    render(&scene, &view, &lights, &options, &mut cpu, 4);
    let cpu_s = t.elapsed().as_secs_f64() / 4.0;
    println!("CPU: {:.1} ms per sample per pixel", cpu_s * 1e3);
    ppm(&dir.join("cpu.ppm"), &cpu)?;

    let Some(gpu) = splinx_gpu::tracer() else {
        println!("no GPU");
        return Ok(());
    };
    let g = gpu.upload(&scene, &lights, &options).ok_or_else(|| std::io::Error::other("the GPU doesn't take this scene"))?;
    let mut film = Film::new(region);
    gpu.render(&g, &view, &lights, &options, &mut film, 1); // warm up (pipeline, buffers)
    let mut film = Film::new(region);
    let t = Instant::now();
    let mut samples = 0;
    while samples < 256 {
        gpu.render(&g, &view, &lights, &options, &mut film, 16);
        samples += 16;
    }
    let gpu_s = t.elapsed().as_secs_f64() / f64::from(samples);
    println!("GPU ({}): {:.2} ms per sample per pixel: {:.0}× the CPU", gpu.name, gpu_s * 1e3, cpu_s / gpu_s);
    ppm(&dir.join("gpu.ppm"), &film)?;
    let mut cpu_same = Film::new(region);
    let t = Instant::now();
    render(&scene, &view, &lights, &options, &mut cpu_same, 16);
    println!("(the CPU's 16 samples took {:.1} s; the GPU's 256 took {:.2} s)", t.elapsed().as_secs_f64(), gpu_s * 256.0);
    ppm(&dir.join("cpu16.ppm"), &cpu_same)?;
    Ok(())
}
