//! Water frames as SVG: `cargo run -p splinx-sim --example water_frames -- shapes.json out_dir [frames]`,
//! where shapes.json is `[[[x, y], …], …]` (closed contours, even-odd).
#![allow(clippy::unwrap_used)]

use splinx_sim::{Fluid, SurfaceLight, water};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let contours: Vec<Vec<[f64; 2]>> = serde_json_lite(&std::fs::read_to_string(&a[1]).unwrap());
    let out = &a[2];
    let frames: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(90);
    let mut f = Fluid::from_region(&contours, 2.5, -5000.0, 5000.0, 800.0);
    f.gravity = 700.0;
    // the plate's ledge just under the letters: they slump onto it and pour off its ends
    // the plate's bottom edge: the water falls down its face, splashes there and pours off its ends
    f.shelf = Some((110.0, 790.0, 780.0));
    f.floor = 3000.0;
    f.tint([0.45, 0.72, 0.85]);
    eprintln!("{} particles", f.pos.len());
    let light = [SurfaceLight { dir: [-0.45, -0.55, 0.7], highlight: 0.6 }];
    for k in 0..frames {
        let mut s = String::from(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='100 100 700 700' width='700' height='700'><rect x='100' y='100' width='700' height='700' fill='#0c2a1f'/>",
        );
        for w in water(&f, &light) {
            let d: String = w
                .contours
                .iter()
                .map(|c| {
                    let mut p = format!("M{:.1} {:.1}", c[0][0], c[0][1]);
                    for q in &c[1..] {
                        p += &format!(" L{:.1} {:.1}", q[0], q[1]);
                    }
                    p + " Z"
                })
                .collect::<Vec<_>>()
                .join(" ");
            let c = w.rgb.map(|v| (v * 255.0) as u8);
            s += &format!("<path d='{d}' fill='rgb({},{},{})' fill-opacity='{:.2}' fill-rule='evenodd'/>", c[0], c[1], c[2], w.alpha);
        }
        s += "</svg>";
        std::fs::write(format!("{out}/w{k:03}.svg"), s).unwrap();
        f.step(1.0 / 30.0);
    }
}

/// Parse `[[[x, y], …], …]` (numbers only) without a JSON dependency.
fn serde_json_lite(s: &str) -> Vec<Vec<[f64; 2]>> {
    let mut out = vec![];
    for ring in s.split("]],") {
        let nums: Vec<f64> = ring
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e'))
            .filter(|t| !t.is_empty())
            .filter_map(|t| t.parse().ok())
            .collect();
        let pts: Vec<[f64; 2]> = nums.chunks(2).filter(|c| c.len() == 2).map(|c| [c[0], c[1]]).collect();
        if pts.len() >= 3 {
            out.push(pts);
        }
    }
    out
}
