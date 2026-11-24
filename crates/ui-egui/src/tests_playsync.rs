//! How far the picture is from the sound while the Timeline plays a document: the whole app in an offscreen window
//! (no GPU), the sound on a stand-in sound card running on the wall clock. After each frame, the time the picture on
//! the canvas was posed for is compared with the time heard while it was up. Ignored (opens a document, runs for seconds):
//! `SX_PLAYSYNC_DOC=doc.splinx cargo test -p splinx-ui-egui --release --lib playsync -- --ignored --nocapture`
//! (`SX_PLAYSYNC_FROM` seconds into the timeline, default 0; `SX_PLAYSYNC_SECONDS`, default 15; `SX_PLAYSYNC_LEAD=0`
//! poses the time heard, without the lead).

use std::collections::BTreeMap;

use serde_json::json;
use splinx_engine::Session;

use crate::SplinxApp;

fn env(k: &str, d: f64) -> f64 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// A sound card on its own thread: a block of 10 ms on the wall clock, heard 20 ms after it is made (the virtual
/// output instead advances only when the app asks, which a slow frame would hold back).
#[allow(clippy::type_complexity)]
fn speakers() -> Result<(splinx_audio::transport::Transport, Box<dyn std::any::Any>, String), String> {
    let rate = 48_000u32;
    let (t, mut r) = splinx_audio::transport::Transport::new(rate);
    r.set_latency(u64::from(rate) / 50);
    std::thread::spawn(move || {
        let block = rate as usize / 100;
        let mut buf = vec![0.0f32; 2 * block];
        let start = std::time::Instant::now();
        let mut made = 0usize;
        loop {
            let due = (start.elapsed().as_secs_f64() * f64::from(rate)) as usize;
            while made + block <= due {
                r.render(&mut buf, 2, crate::now_ms());
                made += block;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    Ok((t, Box::new(()), "test speakers".into()))
}

#[test]
#[ignore]
fn playsync() {
    let Ok(path) = std::env::var("SX_PLAYSYNC_DOC") else { return };
    let (from, seconds) = (env("SX_PLAYSYNC_FROM", 0.0), env("SX_PLAYSYNC_SECONDS", 15.0));
    let services = crate::Services {
        read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))),
        open_audio: Some(Box::new(speakers)),
        ..Default::default()
    };
    let mut app = SplinxApp::new(Session::new(), services);
    app.run("file.open", json!({"path": path})).unwrap();
    app.run("timeline.show", json!({"on": true})).unwrap();
    app.timeline.clock.off = std::env::var("SX_PLAYSYNC_LEAD").as_deref() == Ok("0");
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_pixels_per_point(2.0).build_ui_state(
        |ui, app: &mut SplinxApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h.state_mut().run("timeline.seek", json!({"t": from})).unwrap();
    // let the canvas draw the first frame and the sounds load
    let warm = crate::now_ms();
    crate::narration::tests::settle(h.state_mut());
    while crate::now_ms() - warm < 3000.0 {
        h.step();
    }
    h.state_mut().run("timeline.play", json!({"on": true})).unwrap();
    let audio = h.state().narration.audio.keyframes;
    let start = crate::now_ms();
    // tick → the time it posed; then after each frame: (wall, heard, the picture's time)
    let mut posed: BTreeMap<u64, f64> = BTreeMap::new();
    let mut rows: Vec<(f64, f64, f64)> = vec![];
    let mut ticks = 0;
    while crate::now_ms() - start < seconds * 1000.0 && h.state().timeline.playing() {
        h.step();
        ticks += 1;
        let app = h.state_mut();
        posed.insert(app.timeline.clock.tick_ms.to_bits(), app.timeline.t);
        let now = crate::now_ms();
        let heard = match crate::timeline_sound::position(app, now) {
            Some(t) => t,
            None => from + (now - start) / 1000.0,
        };
        if let Some(t) = posed.get(&app.timeline.clock.on_screen.to_bits()) {
            rows.push((now, heard, *t));
        }
        if let Ok(f) = std::env::var("SX_PLAYSYNC_TRACE") {
            use std::io::Write;
            let mut o = std::fs::OpenOptions::new().create(true).append(true).open(f).unwrap();
            writeln!(
                o,
                "{:.1} {:.4} {:.4} {:.4} {:.1}",
                now - start,
                heard,
                app.timeline.t,
                rows.last().map_or(f64::NAN, |r| r.2),
                app.timeline.clock.lead() * 1000.0
            )
            .unwrap();
        }
    }
    let app = h.state();
    let (lat, int) = app.timeline.clock.measured();
    // the picture a frame finds on screen went up when the frame before ended and stayed while this one ran: its error
    // is against the sound heard over that stretch (the mean of its ends), weighted by how long it lasted
    let mut errs: Vec<(f64, f64)> = rows.windows(2).map(|w| ((w[1].2 - (w[0].1 + w[1].1) / 2.0) * 1000.0, w[1].0 - w[0].0)).collect();
    let total: f64 = errs.iter().map(|e| e.1).sum();
    let mean = errs.iter().map(|e| e.0 * e.1).sum::<f64>() / total.max(1e-9);
    let mean_abs = errs.iter().map(|e| e.0.abs() * e.1).sum::<f64>() / total.max(1e-9);
    errs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let quantile = |q: f64| {
        let mut acc = 0.0;
        errs.iter()
            .find(|e| {
                acc += e.1;
                acc >= q * total
            })
            .map_or(f64::NAN, |e| e.0)
    };
    let pictures = rows.windows(2).filter(|w| w[0].2 != w[1].2).count();
    println!(
        "playsync: audio clock {audio}, lead {}: {ticks} frames, {pictures} pictures in {:.1} s; picture − heard ms: mean {mean:.0}, |mean| {mean_abs:.0}, p10 {:.0}, median {:.0}, p90 {:.0}; measured latency {lat:.0} ms, between pictures {int:.0} ms, lead {:.0} ms",
        if app.timeline.clock.off { "off" } else { "on" },
        total / 1000.0,
        quantile(0.1),
        quantile(0.5),
        quantile(0.9),
        app.timeline.clock.lead() * 1000.0,
    );
}
