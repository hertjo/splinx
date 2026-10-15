//! Renderer throughput on a synthetic million-splat scene. Ignored by default (timing, not
//! correctness): `cargo test -p jonzier-splat --release --test perf -- --ignored --nocapture`.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

use jonzier_splat::{Camera, Splats, covariance, project, render::render_with_weights, vectorize_by};

/// `n` splats in a noisy shell-and-ground scene (a deterministic LCG, no fixtures).
fn scene(n: usize) -> Splats {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f32) / (1u64 << 31) as f32
    };
    let mut s = Splats::default();
    for _ in 0..n {
        let (u, v, w) = (rnd(), rnd(), rnd());
        let mean = [u * 10.0 - 5.0, v * 6.0 - 3.0, w * 10.0 - 5.0];
        let scale = [0.01 + 0.05 * rnd(), 0.01 + 0.05 * rnd(), 0.005 + 0.02 * rnd()];
        let q = [rnd() - 0.5, rnd() - 0.5, rnd() - 0.5, rnd() - 0.5];
        s.means.push(mean);
        s.covariances.push(covariance(scale, q));
        s.colours.push([u, v, w]);
        s.opacities.push(0.2 + 0.8 * rnd());
    }
    s
}

#[test]
#[ignore]
fn a_million_splats_at_1024_by_768() {
    let s = scene(1_000_000);
    let cam = Camera { azimuth: 30.0, elevation: 20.0, ..Camera::default() }.fit(&s.robust_bounds(0.01, 0.99).unwrap(), 1024.0 / 768.0, 1.05);
    let t = Instant::now();
    let img = jonzier_splat::render(&s, &cam, 1024, 768, None).unwrap();
    let render = t.elapsed();
    let v = cam.view(1024, 768);
    let t = Instant::now();
    let p = project(&s, &v);
    let proj = t.elapsed();
    let t = Instant::now();
    let (_, w) = render_with_weights(&p, &v, 1024, 768, None).unwrap();
    let scores: Vec<f64> = w.iter().map(|&x| x as f64).collect();
    let e = vectorize_by(&p, &scores, 2000);
    let vector = t.elapsed();
    let covered = img.rgba.as_chunks::<4>().0.iter().filter(|px| px[3] > 0).count();
    println!(
        "1M splats, 1024×768: render {render:?} (projection alone {proj:?}), weights + top-2000 vector {vector:?}; {} visible, {covered} px covered, {} ellipses",
        p.len(),
        e.len()
    );
    assert!(covered > 1024 * 768 / 4 && e.len() == 2000);
}
