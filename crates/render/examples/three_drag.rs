//! What a 3D object costs a frame while it is relit and turned, without a window: a Klein bottle of 20,736 vertices with
//! 0, 1 and 3 detail views of it, drawn as the canvas draws it (progressively, at a retina laptop's size).
//!
//! `cargo run --release -p splinx-render --example three_drag [vector|traced] [views]`. The drag itself, through the window's own
//! handles, is timed by `three_drag_times` in `crates/ui-egui`.

use std::time::Instant;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::{Appearance, Document, Effect, Node, NodeId, three_link};
use splinx_geom::{Affine, Rect, shapes};
use splinx_render::{RenderOptions, Renderer, effects};

fn klein(n: usize, m: usize) -> String {
    let tau = std::f64::consts::TAU;
    let mut s = String::new();
    for i in 0..n {
        for j in 0..m {
            let (u, v) = (tau * i as f64 / n as f64, tau * j as f64 / m as f64);
            let r = 2.0 - u.cos();
            let half = i * 2 < n;
            let x = 3.0 * u.cos() * (1.0 + u.sin()) + if half { r * v.cos() * u.cos() } else { -r * v.cos() };
            let y = 8.0 * u.sin() + if half { r * v.cos() * u.sin() } else { 0.0 };
            s += &format!("v {x:.5} {y:.5} {:.5}\n", r * v.sin());
        }
    }
    let at = |i: usize, j: usize| 1 + if i < n { i * m + j % m } else { (m / 2 + m - j % m) % m };
    for i in 0..n {
        for j in 0..m {
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
            s += &format!("f {a} {b} {c}\nf {b} {d} {c}\n");
        }
    }
    s
}

fn main() -> Result<(), String> {
    let only = std::env::args().nth(1);
    let count: Option<u64> = std::env::args().nth(2).and_then(|n| n.parse().ok());
    effects::register_model("klein", klein(216, 96).as_bytes())?;
    println!("{:<28} {:>5} {:<7} {:>10} {:>10}", "source", "views", "drag", "median", "95th");
    for (label, params) in [
        ("vector, 8,000 faces", json!({})),
        ("vector, 20,000 faces", json!({"detail": 20000})),
        ("traced, 41,472 faces", json!({"render": "raytraced", "samples": 80})),
    ] {
        if only.as_ref().is_some_and(|o| !label.starts_with(o.as_str())) {
            continue;
        }
        for views in [0u64, 1, 3] {
            if count.is_some_and(|c| c != views) {
                continue;
            }
            let mut d = Document::new(900.0, 640.0);
            let layer = d.layers.first().map(|l| l.id);
            let look = Appearance::basic(Paint::solid(Color::rgb(0.2, 0.5, 0.7)), Paint::None, 0.0);
            let mut bottle = Node::path(NodeId(1000), shapes::rectangle(Rect::new(60.0, 60.0, 440.0, 580.0)), look);
            let mut p = json!({"key": "klein", "rotateX": 32, "rotateY": 19, "rotateZ": -10, "lights": "studio", "ambient": 48, "material": "metal", "roughness": 21});
            if let (Some(p), Value::Object(more)) = (p.as_object_mut(), params.clone()) {
                p.extend(more);
            }
            bottle.appearance.effects.push(Effect { id: effects::THREE_D_MODEL.into(), params: p, visible: true });
            let at = effects::surface_near_middle(&bottle).ok_or("no surface")?;
            let region = effects::region_at(&bottle, at, true).ok_or("no region")?;
            d.insert(layer, usize::MAX, bottle).map_err(|e| e.to_string())?;
            for k in 0..views {
                let y = 40.0 + 195.0 * k as f64;
                let frame = Appearance::basic(Paint::solid(Color::WHITE), Paint::solid(Color::BLACK), 1.5);
                let mut n = Node::path(NodeId(2000 + k), shapes::rectangle(Rect::new(520.0, y, 700.0, y + 180.0)), frame);
                let mut p = region.clone();
                (p["source"], p["zoom"]) = (json!(1000), json!(6));
                n.appearance.effects.push(Effect { id: effects::THREE_D_DETAIL.into(), params: p, visible: true });
                d.insert(layer, usize::MAX, n).map_err(|e| e.to_string())?;
            }
            let mut r = Renderer::new();
            let opts = RenderOptions { progressive: true, ..Default::default() };
            let view = Affine::translate((150.0, 90.0)) * Affine::scale(2.4);
            for (drag, key) in [("light", "lightAngle"), ("rotate", "rotateY")] {
                let mut ms = vec![];
                for k in 0..60 {
                    if let Some(n) = d.node_mut(NodeId(1000))
                        && let Some(e) = n.appearance.effects.first_mut()
                    {
                        e.params[key] = json!(20.0 + f64::from(k));
                    }
                    let t = Instant::now();
                    three_link::refresh(&mut d);
                    r.render(&d, 2400, 1700, view, &opts);
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
                ms.sort_by(f64::total_cmp);
                let at = |q: f64| ms.get((q * 59.0) as usize).copied().unwrap_or(0.0);
                println!("{label:<28} {views:>5} {drag:<7} {:>7.1} ms {:>7.1} ms", at(0.5), at(0.95));
            }
        }
    }
    Ok(())
}
