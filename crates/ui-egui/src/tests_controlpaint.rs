//! Control requests (an agent's MCP tools, scripts) show at once: the app asks for another pass
//! after handling them, and a document they make or change comes out from under Home.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;

use serde_json::{Value, json};

use crate::control::ControlRequest;
use crate::{SplinxApp, canvas};

/// An app taking control requests from a channel, and a context counting repaint requests.
fn app_with_channel() -> (SplinxApp, std::sync::mpsc::Sender<ControlRequest>, egui::Context, Arc<AtomicUsize>) {
    let (tx, rx) = channel();
    let app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default()).with_control(rx);
    let ctx = egui::Context::default();
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&asked);
    ctx.set_request_repaint_callback(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    (app, tx, ctx, asked)
}

/// Queue one request as the control server does; its reply arrives once the app drains it.
fn send(tx: &std::sync::mpsc::Sender<ControlRequest>, method: &str, params: Value) -> std::sync::mpsc::Receiver<Value> {
    let (req, rx) = ControlRequest::new(method, params);
    tx.send(req).unwrap();
    rx
}

/// Draw one canvas frame; whether it drew the document (else the Home screen).
fn shows_document(app: &mut SplinxApp) -> bool {
    app.canvas_rect = None;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| canvas::show(app, ui));
    out.textures_delta.clear();
    app.canvas_rect.is_some()
}

#[test]
fn handled_requests_ask_for_another_pass() {
    let (mut app, tx, ctx, asked) = app_with_channel();
    // Nothing queued: no pass is asked for.
    app.drain_control(&ctx);
    let idle = asked.load(Ordering::SeqCst);
    let new = send(&tx, "engine.execute", json!({"command": "file.new", "params": {}}));
    let rect = send(&tx, "engine.execute", json!({"command": "shape.rectangle", "params": {"x": 10, "y": 10, "width": 50, "height": 40}}));
    app.drain_control(&ctx);
    assert_eq!(new.try_recv().unwrap()["ok"], true);
    assert_eq!(rect.try_recv().unwrap()["ok"], true);
    assert!(asked.load(Ordering::SeqCst) > idle, "a repaint is requested after the requests ran");
}

#[test]
fn a_document_the_agent_makes_is_the_active_visible_tab() {
    let (mut app, tx, ctx, _) = app_with_channel();
    app.run("file.new", json!({})).unwrap();
    // The user is looking at Home over their document.
    app.run("app.home", json!({})).unwrap();
    assert!(!shows_document(&mut app));
    let r = send(&tx, "engine.execute", json!({"command": "file.new", "params": {"width": 600, "height": 600}}));
    app.drain_control(&ctx);
    let made = r.try_recv().unwrap();
    assert_eq!(made["ok"], true, "{made}");
    let uid = made["result"]["doc"].as_u64().unwrap();
    assert_eq!(app.session.active().map(|d| d.uid), Some(uid), "the new document is active");
    assert!(app.ui.home.is_none(), "Home gives way to it");
    assert!(shows_document(&mut app), "the canvas shows it");
    assert!(app.view().is_some_and(|v| v.fitted), "fitted to the window when it first shows");
}

#[test]
fn a_change_to_the_shown_document_leaves_home() {
    let (mut app, tx, ctx, _) = app_with_channel();
    app.run("file.new", json!({})).unwrap();
    app.run("app.home", json!({})).unwrap();
    // Reading changes nothing: Home stays.
    let r = send(&tx, "document.inspect", json!({}));
    app.drain_control(&ctx);
    assert_eq!(r.try_recv().unwrap()["ok"], true);
    assert!(app.ui.home.is_some());
    let r = send(&tx, "engine.execute", json!({"command": "shape.ellipse", "params": {"x": 10, "y": 10, "width": 50, "height": 40}}));
    app.drain_control(&ctx);
    assert_eq!(r.try_recv().unwrap()["ok"], true);
    assert!(app.ui.home.is_none(), "the drawing shows");
    assert!(shows_document(&mut app));
}
