//! A model file's numbers: `cargo run -p splinx-three --release --example model_stats -- model.obj [faces]`:
//! read, simplify, unwrap (smart), with times, chart count and angle distortion.
#![allow(clippy::unwrap_used)]

use splinx_three::{Island, Model, Unwrap};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap();
    let budget: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(8000);
    let t = Instant::now();
    let mut m = Model::parse(&bytes).unwrap();
    println!("read: {} vertices, {} triangles in {:.0} ms", m.positions.len(), m.triangles.len(), t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    m.simplify(budget);
    println!("simplified to {} triangles in {:.0} ms", m.triangles.len(), t.elapsed().as_secs_f64() * 1e3);
    let mut mesh = m.mesh(300.0, [0.0; 3]);
    let t = Instant::now();
    mesh.unwrap(Unwrap::Smart);
    println!("smart unwrap in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    // angle distortion: each triangle in its own plane against its UVs
    let (mut err, mut n, mut a3, mut a2, mut worst) = (0.0, 0.0, 0.0, 0.0, 0.0f64);
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let ang = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        let (u, v) = ([q[0] - p[0], q[1] - p[1]], [r[0] - p[0], r[1] - p[1]]);
        ((u[0] * v[0] + u[1] * v[1]) / ((u[0] * u[0] + u[1] * u[1]).sqrt() * (v[0] * v[0] + v[1] * v[1]).sqrt()).max(1e-30)).clamp(-1.0, 1.0).acos()
    };
    for f in &mesh.faces {
        let (c, t) = (&f.contours[0], &f.uv[0]);
        let (e1, e2) = (sub(c[1], c[0]), sub(c[2], c[0]));
        let l = dot(e1, e1).sqrt();
        let x = [e1[0] / l, e1[1] / l, e1[2] / l];
        let nn = splinx_three::newell(c);
        let y0 = [nn[1] * e1[2] - nn[2] * e1[1], nn[2] * e1[0] - nn[0] * e1[2], nn[0] * e1[1] - nn[1] * e1[0]];
        let ly = dot(y0, y0).sqrt();
        let y = [y0[0] / ly, y0[1] / ly, y0[2] / ly];
        let flat = [[0.0, 0.0], [dot(e1, x), dot(e1, y)], [dot(e2, x), dot(e2, y)]];
        for k in 0..3 {
            let (i, j, m) = (k, (k + 1) % 3, (k + 2) % 3);
            let d = (ang(flat[i], flat[j], flat[m]) - ang(t[i], t[j], t[m])).abs();
            if d.is_finite() {
                err += d;
                n += 1.0;
                worst = worst.max(d);
            }
        }
        a3 += dot(nn, nn).sqrt() / 2.0;
        a2 += ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.0;
    }
    println!("angle distortion: mean {:.2}°, worst {:.1}°; UV area / surface area {:.3}", (err / n).to_degrees(), worst.to_degrees(), a2 / a3);
    let (lo, hi) = mesh.island_bounds(Some(Island::Surface)).unwrap();
    println!("UV layout {:.0} × {:.0} pt", hi[0] - lo[0], hi[1] - lo[1]);
}
