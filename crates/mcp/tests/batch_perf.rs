//! Timing of `batch` requests on the headless backend: one batch creating many paths into a
//! document that already holds some, and a live animation frame (clear the previous frame's
//! paths, draw as many new ones). Ignored by default (timings, not checks); run them with
//!
//! ```sh
//! cargo test --release -p splinx-mcp --test batch_perf -- --ignored --nocapture
//! ```
//!
//! `clients/python/benchmarks/batch_bench.py` measures the same cases end to end, through
//! `splinx-cli serve --stdio` and the Python client.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use splinx_mcp::Headless;
use splinx_mcp::control_lines::reply;

/// A small closed four-anchor path on a grid, filled, as a figure script sends it.
fn path(i: usize) -> Value {
    let (x, y) = ((i % 100) as f64 * 9.0 + 4.0, (i / 100 % 100) as f64 * 9.0 + 4.0);
    let r = 3.0 + (i % 7) as f64 * 0.2;
    let d = format!("M{:.2} {y:.2} L{x:.2} {:.2} L{:.2} {y:.2} L{x:.2} {:.2} Z", x - r, y - r, x + r, y + r);
    json!({"method": "engine.execute", "params": {"command": "path.create", "params": {
        "d": d, "closed": true, "appearance": {"fill": "#2F6690", "stroke": null}}}})
}

fn batch(h: &mut Headless, calls: Vec<Value>) -> Vec<Value> {
    let r = reply(h, "batch", json!({ "calls": calls }));
    assert_eq!(r["ok"], true, "{r}");
    let results = r["result"]["results"].as_array().unwrap().clone();
    assert!(results.iter().all(|x| x["ok"] == true), "a call failed");
    results
}

fn ids(results: &[Value]) -> Vec<Value> {
    results.iter().filter_map(|r| r["result"].get("id").cloned()).collect()
}

/// A headless engine with one document holding `base` paths.
fn engine(base: usize) -> Headless {
    let mut h = Headless::new();
    let r = reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"width": 900, "height": 900}}));
    assert_eq!(r["ok"], true, "{r}");
    for start in (0..base).step_by(2000) {
        batch(&mut h, (start..base.min(start + 2000)).map(path).collect());
    }
    h
}

fn bulk(n: usize, base: usize) -> Duration {
    let mut h = engine(base);
    let calls = (base..base + n).map(path).collect();
    let t = Instant::now();
    batch(&mut h, calls);
    t.elapsed()
}

/// The median time of `frames` animation frames of `size` paths over `base` paths.
fn frame(size: usize, base: usize, frames: usize) -> Duration {
    let mut h = engine(base);
    let mut prev = ids(&batch(&mut h, (base..base + size).map(path).collect()));
    let mut times = vec![];
    for k in 0..frames {
        let mut calls = vec![
            json!({"method": "engine.execute", "params": {"command": "select.set", "params": {"ids": prev}}}),
            json!({"method": "engine.execute", "params": {"command": "edit.clear", "params": {}}}),
        ];
        calls.extend((0..size).map(|i| path(base + i + k)));
        let t = Instant::now();
        let r = batch(&mut h, calls);
        times.push(t.elapsed());
        prev = ids(&r[2..]);
    }
    times.sort();
    times[times.len() / 2]
}

#[test]
#[ignore = "timing; run with --ignored --nocapture"]
fn batch_timings() {
    let base = 2000;
    println!("{:<44} {:>9} {:>9}", "case", "seconds", "µs/call");
    for n in [1000, 4000, 8000] {
        let t = bulk(n, base);
        println!("{:<44} {:>9.3} {:>9.1}", format!("bulk {n} paths (+{base} in doc)"), t.as_secs_f64(), t.as_secs_f64() / n as f64 * 1e6);
    }
    let (size, base) = (1000, 4000);
    let t = frame(size, base, 5);
    println!(
        "{:<44} {:>9.3} {:>9.1}",
        format!("frame: clear + {size} paths (+{base} in doc)"),
        t.as_secs_f64(),
        t.as_secs_f64() / (size + 2) as f64 * 1e6
    );
}
