//! Real-time 3D: pointer drags on the canvas's own orbit and light handles, frame by frame in a headless window,
//! on a Klein bottle of 20,736 vertices. The timed run is ignored (it wants a release build and an idle machine):
//! `cargo test --release -p splinx-ui-egui --lib three_drag_times -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Event, PointerButton, Pos2, Rect, vec2};
use serde_json::{Value, json};
use splinx_doc::Document;
use splinx_engine::Session;

use crate::SplinxApp;

/// A Klein bottle of `n` × `m` vertices as a PLY file with vertex colours (216 × 96: 20,736 vertices, 41,472 faces).
fn klein(n: usize, m: usize) -> Vec<u8> {
    use std::fmt::Write;
    let tau = std::f64::consts::TAU;
    let mut s = String::new();
    let _ = write!(
        s,
        "ply\nformat ascii 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face {}\nproperty list uchar int vertex_indices\nend_header\n",
        n * m,
        2 * n * m
    );
    for i in 0..n {
        for j in 0..m {
            let (u, v) = (tau * i as f64 / n as f64, tau * j as f64 / m as f64);
            let r = 2.0 - u.cos();
            let a = r * v.cos();
            let half = i * 2 < n;
            let x = 3.0 * u.cos() * (1.0 + u.sin()) + if half { a * u.cos() } else { -a };
            let y = 8.0 * u.sin() + if half { a * u.sin() } else { 0.0 };
            let w = (0.5 + 0.06 * y).clamp(0.0, 1.0);
            let c = [(24.0, 78.0), (58.0, 210.0), (148.0, 206.0)].map(|(lo, hi)| (lo + w * (hi - lo)) as u8);
            let _ = writeln!(s, "{x:.5} {y:.5} {:.5} {} {} {}", r * v.sin(), c[0], c[1], c[2]);
        }
    }
    let at = |i: usize, j: usize| if i < n { i * m + j % m } else { (m / 2 + m - j % m) % m };
    for i in 0..n {
        for j in 0..m {
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
            let _ = writeln!(s, "3 {a} {b} {c}\n3 {b} {d} {c}");
        }
    }
    s.into_bytes()
}

/// A window on a document with the bottle, `insets` detail views of it, and the bottle selected.
struct Bench {
    app: SplinxApp,
    ctx: egui::Context,
    start: Instant,
    /// The documents drawn so far, by revision.
    docs: BTreeMap<u64, Arc<Document>>,
    bottle: u64,
    insets: usize,
    /// Bottles linked to it.
    followers: Vec<u64>,
    /// The last frame asked for another one soon.
    awake: bool,
}

const SCREEN: egui::Vec2 = vec2(1400.0, 900.0);

impl Bench {
    fn new(size: (usize, usize), params: Value, insets: usize) -> Self {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 900, "height": 640})).unwrap();
        let place =
            json!({"name": "Klein bottle.ply", "dataBase64": splinx_format::base64_encode(&klein(size.0, size.1)), "rect": [60, 60, 380, 520]});
        let bottle = app.run("file.place", place).unwrap()["ids"][0].as_u64().unwrap();
        let mut p = json!({"rotateX": 32, "rotateY": 19, "rotateZ": -10, "lightAngle": 130, "lightHeight": 45, "lights": "studio", "ambient": 48, "material": "metal", "roughness": 21});
        p.as_object_mut().unwrap().extend(params.as_object().unwrap().clone());
        app.run("effect.setParams", json!({"ids": [bottle], "index": 0, "params": p})).unwrap();
        for k in 0..insets {
            app.run("threeD.detail", json!({"source": bottle, "rect": [520, 40 + 195 * k, 180, 180], "zoom": 6})).unwrap();
        }
        app.run("select.set", json!({"ids": [bottle]})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut b = Self { app, ctx, start: Instant::now(), docs: BTreeMap::new(), bottle, insets, followers: vec![], awake: true };
        for _ in 0..12 {
            b.frame(vec![]);
            std::thread::sleep(Duration::from_millis(30));
        }
        b
    }

    /// `n` more bottles beside this one, smaller, that follow its rotation, lights and camera; this one selected again.
    fn link(&mut self, n: usize, size: (usize, usize), params: &Value) {
        let bytes = splinx_format::base64_encode(&klein(size.0, size.1));
        for k in 0..n {
            let place = json!({"name": "Follower.ply", "dataBase64": bytes, "rect": [470 + 140 * k, 200, 130, 180]});
            let id = self.app.run("file.place", place).unwrap()["ids"][0].as_u64().unwrap();
            self.app.run("effect.setParams", json!({"ids": [id], "index": 0, "params": params})).unwrap();
            self.app.run("threeD.link", json!({"ids": [id], "to": self.bottle})).unwrap();
            self.followers.push(id);
        }
        self.app.run("select.set", json!({"ids": [self.bottle]})).unwrap();
        // (a picture still being drawn may be of a state before they were all there)
        self.docs.clear();
        for _ in 0..12 {
            self.frame(vec![]);
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    /// One frame of the window with `events` → its time on the UI thread (ms).
    fn frame(&mut self, events: Vec<Event>) -> f64 {
        let t = Instant::now();
        let mut input = egui::RawInput {
            time: Some(self.start.elapsed().as_secs_f64()),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            // (egui assumes 2,048 px, narrower than this canvas)
            max_texture_side: Some(8192),
            ..Default::default()
        };
        // a retina screen, as the laptops have
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(2.0);
        self.app.raw_input_hook(&mut input);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        self.awake = out.viewport_output.values().any(|v| v.repaint_delay < Duration::from_secs(1));
        out.textures_delta.clear();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let st = self.app.session.active().unwrap();
        self.docs.insert(st.revision, st.doc.clone());
        ms
    }

    /// Where a handle is drawn: `three-d-light` or `three-d-orbit`.
    fn handle(&self, name: &str) -> Pos2 {
        self.ctx.memory(|m| m.area_rect(egui::Id::new(name))).expect("the handle is on the canvas").center()
    }

    /// The revision of the picture on the canvas. That picture is of one state of the document: every detail view in it
    /// is drawn from the very bottle drawn beside it.
    fn shown(&self) -> u64 {
        let r = self.app.canvas.key.as_ref().map_or(0, |k| k.revision);
        if let Some(d) = self.docs.get(&r) {
            let mut bottle = None;
            for l in &d.layers {
                bottle = bottle.or_else(|| l.children().unwrap().iter().find(|n| n.id.0 == self.bottle).cloned());
            }
            let bottle = bottle.expect("the bottle");
            let mut linked = 0;
            d.walk(|n| {
                if splinx_doc::three_link::source_of(n).is_some() {
                    assert!(Arc::ptr_eq(&n.linked.as_ref().unwrap().node, &bottle), "revision {r}: a detail of another state");
                    linked += 1;
                }
            });
            assert_eq!(linked, self.insets, "revision {r}");
            for id in &self.followers {
                let n = d.node(splinx_doc::NodeId(*id)).unwrap();
                for key in splinx_doc::three_link::link_of(n).unwrap().keys() {
                    let of = |n: &splinx_doc::Node| {
                        splinx_effects::merged_params(&n.appearance.effects[0].id, &n.appearance.effects[0].params)[key].clone()
                    };
                    assert_eq!(of(n), of(&bottle), "revision {r}: {key}");
                }
            }
        }
        r
    }

    fn param(&self, key: &str) -> f64 {
        let st = self.app.session.active().unwrap();
        st.doc.node(splinx_doc::NodeId(self.bottle)).unwrap().appearance.effects[0].params[key].as_f64().unwrap()
    }
}

/// What a drag measured.
struct Drag {
    ui: Vec<f64>,
    /// Time from one new picture to the next (ms).
    pictures: Vec<f64>,
    /// Time from a pointer move to the first picture showing it or a later one (ms).
    latency: Vec<f64>,
    /// Time from the release until nothing refines or renders any more (ms).
    settled: f64,
}

/// Drag handle `name` through `moves` pointer moves at 60 moves a second, as a 60 Hz screen delivers them.
fn drag(b: &mut Bench, name: &str, moves: usize) -> Drag {
    let tick = Duration::from_micros(16_667);
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let from = b.handle(name);
    b.frame(vec![Event::PointerMoved(from)]);
    b.frame(vec![button(from, true)]);
    let mut at = from;
    let mut d = Drag { ui: vec![], pictures: vec![], latency: vec![], settled: 0.0 };
    let mut waiting: Vec<(u64, Instant)> = vec![];
    let (mut last, mut last_at) = (b.shown(), None::<Instant>);
    let see = |b: &Bench, d: &mut Drag, waiting: &mut Vec<(u64, Instant)>, last: &mut u64, last_at: &mut Option<Instant>| {
        let r = b.shown();
        if r != *last {
            let now = Instant::now();
            if let Some(t) = last_at {
                d.pictures.push(now.duration_since(*t).as_secs_f64() * 1e3);
            }
            (*last, *last_at) = (r, Some(now));
            waiting.retain(|(rev, t)| {
                if *rev <= r {
                    d.latency.push(now.duration_since(*t).as_secs_f64() * 1e3);
                }
                *rev > r
            });
        }
    };
    let mut next = Instant::now();
    for k in 0..moves {
        let a = 0.05 * k as f32;
        at = if name == "three-d-light" {
            from + vec2(60.0 * a.sin(), 60.0 * (1.0 - a.cos()))
        } else {
            from + vec2(45.0 * a.sin(), 30.0 * (1.0 - a.cos()))
        };
        let t = Instant::now();
        let before = b.app.session.active().unwrap().revision;
        let ms = b.frame(vec![Event::PointerMoved(at)]);
        d.ui.push(ms);
        let now = b.app.session.active().unwrap().revision;
        if now != before {
            waiting.push((now, t));
        }
        see(b, &mut d, &mut waiting, &mut last, &mut last_at);
        next += tick;
        if let Some(left) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        } else {
            next = Instant::now();
        }
    }
    b.frame(vec![button(at, false)]);
    let released = Instant::now();
    let mut still = 0;
    while still < 6 && released.elapsed() < Duration::from_secs(60) {
        let refine = b.app.canvas.refine;
        b.frame(vec![]);
        see(b, &mut d, &mut waiting, &mut last, &mut last_at);
        let busy = b.app.canvas.refine != refine
            || b.shown() != b.app.session.active().unwrap().revision
            || b.app.canvas.worker.as_ref().is_some_and(|w| w.pending.is_some());
        still = if busy { 0 } else { still + 1 };
        if still == 1 {
            d.settled = released.elapsed().as_secs_f64() * 1e3;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    d
}

/// The page as exported (rendered to the end) to `$SX_SHOTS/<name>.png`, to look at.
fn shoot(b: &Bench, name: &str) {
    let Ok(dir) = std::env::var("SX_SHOTS") else { return };
    let doc = b.app.session.active().unwrap().doc.clone();
    let img = splinx_render::Renderer::new().render_region(&doc, doc.artboards[0].rect, 2.0, true);
    std::fs::write(format!("{dir}/{name}.png"), img.to_png().unwrap()).unwrap();
}

fn share(v: &[f64], q: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(((v.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(f64::NAN)
}

#[test]
fn a_pointer_drag_on_the_light_and_on_the_puck_moves_the_model() {
    let mut b = Bench::new((24, 12), json!({}), 0);
    let light = b.param("lightAngle");
    drag(&mut b, "three-d-light", 12);
    assert_ne!(b.param("lightAngle"), light, "the bulb was dragged");
    let turn = b.param("rotateY");
    drag(&mut b, "three-d-orbit", 12);
    assert_ne!(b.param("rotateY"), turn, "the puck was dragged");
}

/// Every picture shown during a drag holds the bottle and its detail views in one state, a drag is one undo step, and
/// once it is over nothing draws again.
#[test]
fn detail_views_follow_a_drag_picture_by_picture_and_rest_after_it() {
    for params in [json!({}), json!({"render": "raytraced", "samples": 4, "quality": "draft"})] {
        let mut b = Bench::new((24, 12), params, 2);
        let undo = |b: &Bench| b.app.session.active().unwrap().history.undo.len();
        for (handle, key) in [("three-d-light", "lightAngle"), ("three-d-orbit", "rotateY")] {
            let (steps, value) = (undo(&b), b.param(key));
            let d = drag(&mut b, handle, 20);
            // (how many depends on the machine: each one shown was checked, `Bench::shown`)
            assert!(!d.latency.is_empty(), "a picture while it is dragged");
            assert_ne!(b.param(key), value);
            assert_eq!(undo(&b), steps + 1);
        }
        let (shown, refine) = (b.shown(), b.app.canvas.refine);
        assert_eq!(shown, b.app.session.active().unwrap().revision, "the last state is the one shown");
        for _ in 0..10 {
            b.frame(vec![]);
        }
        assert_eq!((b.shown(), b.app.canvas.refine), (shown, refine), "nothing is drawn again");
        // (the window's own timers ask for frames now and then: a linked view adds none)
        let mut plain = Bench::new((24, 12), json!({}), 0);
        for _ in 0..10 {
            plain.frame(vec![]);
        }
        assert!(!b.awake || plain.awake, "no frame is asked for");
    }
}

/// Linked bottles turn and light with the one dragged, picture by picture; dragged themselves, they turn it too.
#[test]
fn linked_objects_follow_a_drag_picture_by_picture() {
    let mut b = Bench::new((24, 12), json!({}), 1);
    b.link(2, (24, 12), &json!({"material": "matte"}));
    let (light, turn) = (b.param("lightAngle"), b.param("rotateY"));
    let d = drag(&mut b, "three-d-light", 15);
    assert!(!d.latency.is_empty(), "a picture while it is dragged");
    drag(&mut b, "three-d-orbit", 15);
    assert!(b.param("lightAngle") != light && b.param("rotateY") != turn);
    // by a follower's own handle
    let (turn, follower) = (b.param("rotateY"), b.followers[0]);
    b.app.run("select.set", json!({"ids": [follower]})).unwrap();
    b.frame(vec![]);
    b.frame(vec![]);
    let steps = b.app.session.active().unwrap().history.undo.len();
    drag(&mut b, "three-d-orbit", 15);
    assert_ne!(b.param("rotateY"), turn, "the source turned with it");
    assert_eq!(b.app.session.active().unwrap().history.undo.len(), steps + 1);
}

/// The handle in the middle of a region looks at another part of the bottle.
#[test]
fn the_region_handle_is_dragged_over_the_source() {
    let mut b = Bench::new((24, 12), json!({}), 1);
    let detail = {
        let mut id = None;
        b.app.session.active().unwrap().doc.walk(|n| id = id.or(splinx_doc::three_link::source_of(n).map(|_| n.id)));
        id.unwrap()
    };
    let region = |b: &Bench| splinx_effects::detail_region(b.app.session.active().unwrap().doc.node(detail).unwrap()).unwrap();
    let was = region(&b);
    let at = b.ctx.memory(|m| m.area_rect(egui::Id::new(("detail-region", detail.0)))).expect("its handle, with the bottle selected").center();
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    b.frame(vec![Event::PointerMoved(at)]);
    b.frame(vec![button(at, true)]);
    for k in 1..=6 {
        b.frame(vec![Event::PointerMoved(at + vec2(0.0, -4.0 * k as f32))]);
    }
    b.frame(vec![button(at + vec2(0.0, -24.0), false)]);
    let now = region(&b);
    assert!(now.anchored && now.center.y < was.center.y - 5.0, "{:?} from {:?}", now.center, was.center);
}

#[test]
#[ignore = "a timed run: release build, idle machine"]
fn three_drag_times() {
    let insets: Vec<usize> = std::env::var("SX_INSETS").ok().map_or(vec![0, 1, 3], |v| v.split(',').filter_map(|n| n.parse().ok()).collect());
    let moves = 180;
    println!("| source | drag | views | UI frame med / p95 | picture interval med / p95 | move to picture med / p95 | settled |");
    println!("|---|---|---|---|---|---|---|");
    for (label, params) in [
        ("vector, 8,000 faces", json!({})),
        ("vector, 20,000 faces", json!({"detail": 20000})),
        ("ray traced, 41,472 faces", json!({"render": "raytraced", "samples": 80})),
    ] {
        if std::env::var("SX_ONLY").is_ok_and(|o| !label.contains(&o)) {
            continue;
        }
        for &n in &insets {
            // (SX_LINKED: that many linked bottles instead of detail views)
            let linked = std::env::var_os("SX_LINKED").is_some();
            let mut b = Bench::new((216, 96), params.clone(), if linked { 0 } else { n });
            if linked {
                b.link(n, (216, 96), &params);
            }
            for (name, handle) in [("light", "three-d-light"), ("rotate", "three-d-orbit")] {
                let d = drag(&mut b, handle, moves);
                shoot(&b, &format!("{}-{n}-{name}", label.split(',').next().unwrap_or_default().replace(' ', "-")));
                let pair = |v: &[f64]| format!("{:.1} / {:.1} ms", share(v, 0.5), share(v, 0.95));
                println!("| {label} | {name} | {n} | {} | {} | {} | {:.0} ms |", pair(&d.ui), pair(&d.pictures), pair(&d.latency), d.settled);
            }
        }
    }
}
