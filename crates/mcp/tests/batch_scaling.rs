//! Batches stay one undo step and cost about the same per call whatever the document holds
//! (a regression guard for the transactional batch and the newest-first lookups). Timings are
//! compared with each other (best of three, same process), not with fixed budgets, apart from a
//! very generous ceiling.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use splinx_mcp::Headless;
use splinx_mcp::control_lines::reply;

fn path(i: usize) -> Value {
    let (x, y) = ((i % 100) as f64 * 9.0 + 4.0, (i / 100 % 100) as f64 * 9.0 + 4.0);
    let d = format!("M{:.1} {y:.1} L{x:.1} {:.1} L{:.1} {y:.1} Z", x - 3.0, y - 3.0, x + 3.0);
    json!({"method": "engine.execute", "params": {"command": "path.create", "params": {
        "d": d, "closed": true, "appearance": {"fill": "#2F6690", "stroke": null}}}})
}

fn batch(h: &mut Headless, calls: Vec<Value>) -> Vec<Value> {
    let r = reply(h, "batch", json!({ "calls": calls }));
    let results = r["result"]["results"].as_array().unwrap_or_else(|| panic!("{r}")).clone();
    assert!(results.iter().all(|x| x["ok"] == true), "a call failed");
    results
}

fn engine(base: usize) -> Headless {
    let mut h = Headless::new();
    reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"width": 900, "height": 900}}));
    if base > 0 {
        batch(&mut h, (0..base).map(path).collect());
    }
    h
}

fn undo_depth(h: &Headless) -> usize {
    h.session.active().unwrap().history.undo.len()
}

/// The best of three times one batch of `n` paths takes over `base` paths already drawn.
fn best_bulk(n: usize, base: usize) -> Duration {
    (0..3)
        .map(|_| {
            let mut h = engine(base);
            let calls = (base..base + n).map(path).collect();
            let depth = undo_depth(&h);
            let t = Instant::now();
            batch(&mut h, calls);
            let took = t.elapsed();
            assert_eq!(undo_depth(&h), depth + 1, "a batch is one undo step");
            took
        })
        .min()
        .unwrap()
}

#[test]
fn a_batch_costs_the_same_per_call_in_a_full_document() {
    let n = 2000;
    let empty = best_bulk(n, 0);
    let full = best_bulk(n, 8000);
    // Before batches were transactions, 2k paths over 8k cost about 6× what they cost over
    // nothing (each edit copied and scanned the layer); now it is about the same.
    assert!(full < empty * 3 + Duration::from_millis(50), "2k paths: {empty:?} into an empty document, {full:?} over 8k paths");
    assert!(full < Duration::from_secs(20), "{full:?}");
}

#[test]
fn an_animation_frame_is_one_undo_step_and_doesnt_grow_with_the_document() {
    let frame = |base: usize| -> Duration {
        let mut h = engine(base);
        let size = 500;
        let mut prev: Vec<Value> = batch(&mut h, (0..size).map(|i| path(base + i)).collect()).iter().map(|r| r["result"]["id"].clone()).collect();
        let mut best = Duration::MAX;
        for k in 0..3 {
            let mut calls = vec![
                json!({"method": "engine.execute", "params": {"command": "select.set", "params": {"ids": prev}}}),
                json!({"method": "engine.execute", "params": {"command": "edit.clear", "params": {}}}),
            ];
            calls.extend((0..size).map(|i| path(base + i + k)));
            let depth = undo_depth(&h);
            let t = Instant::now();
            let r = batch(&mut h, calls);
            best = best.min(t.elapsed());
            assert_eq!(undo_depth(&h), depth + 1, "a frame is one undo step");
            prev = r[2..].iter().map(|r| r["result"]["id"].clone()).collect();
            let objects = h.session.active().unwrap().doc.layers[0].children().unwrap().len();
            assert_eq!(objects, base + size, "the frame replaced the last one");
        }
        best
    };
    let small = frame(0);
    let large = frame(8000);
    assert!(large < small * 3 + Duration::from_millis(50), "a 500-path frame: {small:?} alone, {large:?} over 8k paths");
}
