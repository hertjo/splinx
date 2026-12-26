//! `cargo run --release -p splinx-three --example trace_demo -- OUT.rgba [model.obj]`: a ray-traced test scene
//! (a model standing on a plate, beside a revolved vase) written as raw RGBA (premultiplied) with a small header
//! line `w h samples ms\n` first.
// Example (dev tool): unwrapping is fine here (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;

use splinx_three::trace::{Film, Region, TraceLights, TraceOptions, TraceScene, TraceSolid, TraceView, render};
use splinx_three::{Camera, Lighting, Material, Model, extrude, revolve};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "/tmp/trace.rgba".into());
    let samples: u32 = std::env::var("SPP").ok().and_then(|v| v.parse().ok()).unwrap_or(64);
    let mut solids = vec![];
    // a plate: a thin slab lying flat (y is down: its top at y = 300)
    let mut plate = extrude(&[vec![[0.0, 300.0], [600.0, 300.0], [600.0, 316.0], [0.0, 316.0]]], 320.0, true);
    plate.translate([0.0, 0.0, 160.0]);
    plate.smooth(40.0);
    solids.push(TraceSolid { mesh: plate.into(), color: [0.86, 0.87, 0.9], material: Material::default(), maps: vec![], image: None, surface: None });
    if let Some(path) = args.get(2) {
        let mut m = Model::parse(&std::fs::read(path).unwrap()).unwrap();
        m.simplify(8000);
        let (lo, hi) = m.bounds().unwrap();
        let s = 220.0 / (hi[1] - lo[1]);
        let mut mesh = m.mesh(s, [180.0, 300.0 - 110.0, 0.0]);
        mesh.smooth(40.0);
        solids.push(TraceSolid {
            mesh: mesh.into(),
            color: [0.85, 0.42, 0.32],
            material: Material::default(),
            maps: vec![],
            image: None,
            surface: None,
        });
    }
    // a vase: an open profile turned about its left edge (x = 0 of the profile, here x = 430)
    let profile: Vec<[f64; 2]> = [(0.0, 300.0), (60.0, 300.0), (70.0, 260.0), (40.0, 180.0), (22.0, 140.0), (26.0, 110.0), (0.0, 110.0)]
        .iter()
        .map(|(x, y)| [430.0 + x, *y])
        .collect();
    let mut vase = revolve(&profile, false, 430.0, 360.0, 64);
    vase.smooth(40.0);
    let kind = |name: &str| splinx_three::MaterialKind::parse(&std::env::var(name).unwrap_or_default());
    solids.push(TraceSolid {
        mesh: vase.into(),
        color: [0.55, 0.75, 0.95],
        material: Material::of(kind("VASE").unwrap_or(splinx_three::MaterialKind::Glass)),
        maps: vec![],
        image: None,
        surface: None,
    });
    // a ball: a half circle turned about its flat side
    let ball: Vec<[f64; 2]> = (0..=32)
        .map(|k| {
            let a = std::f64::consts::PI * (f64::from(k) / 32.0 - 0.5);
            [560.0 + 34.0 * a.cos(), 266.0 + 34.0 * a.sin()]
        })
        .collect();
    let mut ball = revolve(&ball, false, 560.0, 360.0, 48);
    ball.translate([0.0, 0.0, 80.0]);
    ball.smooth(60.0);
    solids.push(TraceSolid {
        mesh: ball.into(),
        color: [0.95, 0.75, 0.35],
        material: Material::of(kind("BALL").unwrap_or(splinx_three::MaterialKind::Metal)),
        maps: vec![],
        image: None,
        surface: None,
    });
    let scene = TraceScene::new(&solids);

    let camera = Camera { x: -16.0, y: 24.0, z: 0.0, perspective: 0.0 };
    let (center, size) = {
        let all = splinx_three::Mesh {
            faces: solids.iter().flat_map(|s| s.mesh.faces.clone()).collect(),
            closed: true,
            vertex_normals: vec![],
            vertex_colors: vec![],
            concave: false,
        };
        (all.center(), all.size())
    };
    let pr = camera.projector(center, size);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for s in &solids {
        for p in s.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
            let (q, _) = pr.project(*p);
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
    }
    let pad = 0.06 * (hi[0] - lo[0]);
    let w = 960u32;
    let px = (hi[0] - lo[0] + 2.0 * pad) / f64::from(w);
    let h = ((hi[1] - lo[1] + 2.0 * pad) / px).ceil() as u32;
    let region = Region { x0: lo[0] - pad, y0: lo[1] - pad, px, w, h };
    let view = TraceView::new(&camera, center, size);
    let lights = TraceLights::new(&Lighting::default(), &view);
    let mut film = Film::new(region);
    film.denoise = std::env::var("DENOISE").map_or(true, |v| v != "0");
    let t = std::time::Instant::now();
    render(&scene, &view, &lights, &TraceOptions::default(), &mut film, samples);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("{} triangles, {w}×{h} px, {samples} spp: {ms:.0} ms", scene.len());
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "{w} {h} {samples} {ms:.0}").unwrap();
    f.write_all(&film.rgba8()).unwrap();
}
