//! Gaussian splats composited on the CPU and the GPU: a million random splats at 2000 × 1200 px.
//! `cargo run --release -p splinx-gpu --example splat_bench`

use std::time::Instant;

fn main() {
    let mut s = splinx_splat::Splats::default();
    let mut h = 0x9e37_79b9_7f4a_7c15u64;
    let mut r = || {
        h ^= h << 13;
        h ^= h >> 7;
        h ^= h << 17;
        (h % 1_000_000) as f32 / 1_000_000.0
    };
    for _ in 0..1_000_000 {
        s.means.push([r() * 4.0 - 2.0, r() * 3.0 - 1.5, r() * 4.0 - 2.0]);
        let q = [r() - 0.5, r() - 0.5, r() - 0.5, r() - 0.5];
        s.covariances.push(splinx_splat::covariance([0.005 + 0.03 * r(), 0.005 + 0.02 * r(), 0.005 + 0.01 * r()], q));
        s.colours.push([r(), r(), r()]);
        s.opacities.push(0.2 + 0.8 * r());
    }
    let cam = splinx_splat::Camera { distance: 6.0, azimuth: 20.0, elevation: 10.0, ..splinx_splat::Camera::default() };
    let (w, hgt) = (2000, 1200);
    let view = cam.view(w, hgt);
    let projected = splinx_splat::project(&s, &view);
    let t0 = Instant::now();
    let cpu = splinx_splat::cpu_projected(&projected, &view, w, hgt, None);
    let cpu_s = t0.elapsed().as_secs_f64();
    let Some(t) = splinx_gpu::tracer() else {
        println!("no GPU");
        return;
    };
    let _ = splinx_gpu::splat::composite(t, &projected, w, hgt, None); // warm up
    let t0 = Instant::now();
    let mut order: Vec<&splinx_splat::Projected> = projected.iter().collect();
    order.sort_unstable_by(|a, b| a.depth.total_cmp(&b.depth));
    println!("(sorting them alone: {:.0} ms)", t0.elapsed().as_secs_f64() * 1e3);
    let t0 = Instant::now();
    let gpu = splinx_gpu::splat::composite(t, &projected, w, hgt, None);
    let gpu_s = t0.elapsed().as_secs_f64();
    let diff = match (&cpu, &gpu) {
        (Ok(a), Some(b)) => a.rgba.iter().zip(&b.rgba).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.rgba.len() as f64,
        _ => f64::NAN,
    };
    println!(
        "{} splats in view, {w} × {hgt} px: CPU {:.0} ms, GPU {:.0} ms ({:.0}×); average difference {diff:.3}",
        projected.len(),
        cpu_s * 1e3,
        gpu_s * 1e3,
        cpu_s / gpu_s
    );
}
