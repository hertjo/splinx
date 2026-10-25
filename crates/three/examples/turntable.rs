//! Writes a turntable of three solids as JSON frames of shaded faces (for a preview script):
//! `cargo run -p splinx-three --example turntable -- out.json [frames]`.
#![allow(clippy::unwrap_used)]

use std::f64::consts::TAU;
use std::fmt::Write;

use splinx_three::{Camera, Lighting, P2, draw, extrude, revolve};

fn circle(cx: f64, cy: f64, r: f64, n: usize) -> Vec<P2> {
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64 * TAU;
            [cx + r * t.cos(), cy + r * t.sin()]
        })
        .collect()
}

fn star(cx: f64, cy: f64, r0: f64, r1: f64, k: usize) -> Vec<P2> {
    (0..2 * k)
        .map(|i| {
            let t = i as f64 / (2 * k) as f64 * TAU - TAU / 4.0;
            let r = if i % 2 == 0 { r0 } else { r1 };
            [cx + r * t.cos(), cy + r * t.sin()]
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "turntable.json".into());
    let frames: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(120);
    // a star with a round hole, extruded; a vase, revolved; a ring (a circle swept round an axis beside it)
    let star_mesh = extrude(&[star(120.0, 150.0, 70.0, 32.0, 5), circle(120.0, 150.0, 16.0, 48).into_iter().rev().collect()], 40.0, true);
    let vase: Vec<P2> = (0..=40)
        .map(|i| {
            let y = 80.0 + i as f64 * 3.0;
            let u = i as f64 / 40.0;
            [300.0 + 22.0 + 26.0 * (u * 5.5).sin().abs() * (1.0 - 0.4 * u) + 10.0 * u, y]
        })
        .collect();
    let vase_mesh = revolve(&vase, false, 300.0, 360.0, 48);
    let ring_mesh = revolve(&circle(505.0, 150.0, 18.0, 32), true, 470.0, 360.0, 64);
    let solids = [(star_mesh, [0.42, 0.40, 0.93]), (vase_mesh, [0.37, 0.83, 0.97]), (ring_mesh, [0.12, 0.10, 0.75])];
    let lighting = Lighting::default();
    let mut s = String::from("{\"frames\":[");
    for k in 0..frames {
        let a = k as f64 / frames as f64 * 360.0;
        if k > 0 {
            s.push(',');
        }
        s.push('[');
        let mut first = true;
        for (mesh, base) in &solids {
            let cam = Camera { x: -20.0, y: a, z: 0.0, perspective: 0.0 };
            for f in draw(mesh, &cam, &lighting, *base) {
                if !first {
                    s.push(',');
                }
                first = false;
                let rings: Vec<String> = f
                    .contours
                    .iter()
                    .map(|c| {
                        let pts: Vec<String> = c.iter().map(|p| format!("[{:.2},{:.2}]", p[0], p[1])).collect();
                        format!("[{}]", pts.join(","))
                    })
                    .collect();
                write!(s, "{{\"c\":[{}],\"rgb\":[{:.4},{:.4},{:.4}]}}", rings.join(","), f.rgb[0], f.rgb[1], f.rgb[2]).unwrap();
            }
        }
        s.push(']');
    }
    s.push_str("]}");
    std::fs::write(&out, s).unwrap();
    println!("wrote {out} ({frames} frames)");
}
