//! Programmatic control of the running app (agents, tests, MCP).
//!
//! Methods (JSON-lines over the host's transport):
//! - `engine.execute {command, params}` / `ui.menu.invoke {command|id, params}`: run any command
//! - `engine.commands`: engine + UI commands with enablement
//! - `document.inspect`: document summary; `ui.inspect`: UI state
//! - `ui.menu.list`: flattened menu tree
//! - `ui.contextMenu.list`: the canvas context menu for the current selection, flattened
//! - `ui.tool.select {tool}`, `ui.tool.list`
//! - `ui.pointer {events:[{kind: down|drag|up|move|doubleclick, x, y, space?: "doc"|"screen"}], mods?}`:
//!   drive the active tool through the same path as the mouse
//! - `ui.key {key, shift?, alt?, cmd?, text?}` / `ui.text {text}`: synthetic keyboard input (a
//!   character key types its character unless `text` says otherwise)
//! - `ui.move {x, y}` / `ui.click {x, y, button?, count?, shift?…}` / `ui.drag {x, y, toX, toY, steps?}`:
//!   real egui pointer input in screen points (reaches every widget: panels, flyouts, dialogs)
//! - `ui.set {brightness?: system|light|dark, panel?, dockTab?, rulers?, outline?, …}`
//! - `ui.dialog.set {field, value}` / `ui.dialog.confirm` / `ui.dialog.cancel`
//! - `ui.resize {width, height}`, `ui.focus`, `ui.screenshot {path?}`
//! - `ui.render {path?, scale?}`: render the active artboard headlessly (PNG)
//! - `app.open {path}` (any readable format) / `app.save {path?, svg?: {…SVG options}}` / `app.quit`
//!   (`file.close`, `file.closeAll` and `app.quit` first open a `saveChanges` dialog for each
//!   modified document: `ui.dialog.confirm` saves, set `discard: true` then confirm to discard)
//! - `app.export {path?, format?, …document.export options}`: encoded by the engine, written through
//!   the host; the document keeps its path. No path → `{dataBase64, format, bytes}` (as headless)
//! - `batch {calls: [{method, params?}…], stopOnError?, doc?}`: many requests in one frame → `{results, completed}`
//!
//! Requests that finish within the request ([`DOC_METHODS`]) take `doc` in their params (a document id
//! or name): they act on that document instead of the active one, which stays active.

use std::sync::mpsc::Sender;

use serde_json::{Value, json};
use splinx_tools::{Mods, PointerEvent, PointerKind};

use crate::SplinxApp;
use crate::canvas::Xf;

pub type ControlResponse = Value;

pub struct ControlRequest {
    pub method: String,
    pub params: Value,
    pub reply: Sender<ControlResponse>,
}

impl ControlRequest {
    pub fn new(method: impl Into<String>, params: Value) -> (Self, std::sync::mpsc::Receiver<ControlResponse>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Self { method: method.into(), params, reply: tx }, rx)
    }
}

pub enum Outcome {
    Done(Value),
    Screenshot { path: Option<String> },
}

fn ok(v: Value) -> Outcome {
    Outcome::Done(json!({"ok": true, "result": v}))
}
pub(crate) fn err(e: impl std::fmt::Display) -> Outcome {
    Outcome::Done(json!({"ok": false, "error": e.to_string()}))
}
fn wrap(r: Result<Value, String>) -> Outcome {
    match r {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

pub fn all_commands(app: &SplinxApp) -> Value {
    let mut v: Vec<Value> = app.session.commands().into_iter().map(|c| serde_json::to_value(c).unwrap_or_default()).collect();
    for (id, label, sc, params) in crate::menus::UI_COMMANDS {
        v.push(json!({"id": id, "label": label, "shortcut": sc, "params": params, "enabled": crate::menus::enabled(app, id), "ui": true}));
    }
    Value::Array(v)
}

pub fn inspect(app: &SplinxApp, ctx: &egui::Context) -> Value {
    let r = ctx.content_rect();
    json!({
        "tool": app.session.tool_id(),
        "toolOptions": app.session.tool_options(),
        "ui": serde_json::to_value(&app.ui).unwrap_or_default(),
        "view": app.view().map(|v| serde_json::to_value(v).unwrap_or_default()),
        // Window › Split View: the mode, the active pane and each pane's view.
        "split": crate::split::status(app),
        "canvasRect": app.canvas_rect.map(|c| json!([c.left(), c.top(), c.width(), c.height()])),
        "window": [r.width(), r.height()],
        "documents": app.session.documents().iter().map(|d| json!({"doc": d.uid, "title": d.title(), "dirty": d.is_dirty()})).collect::<Vec<_>>(),
        "activeDocument": app.session.active_index(),
        "perf": {"frameMs": app.perf.frame_ms, "renderMs": app.perf.render_ms, "fps": app.perf.fps},
        "graphicsAdapter": app.graphics_adapter,
        // Saves and exports still being written in the background (Background Save / Export).
        "background": app.background.jobs.iter().map(|j| j.label.as_str()).collect::<Vec<_>>(),
        // The equation editor, Equation Settings' progress and typesetting under way.
        "equations": crate::equations::inspect(app),
    })
}

/// The text a plain keyboard types for `key` with `m` held: a letter (upper case with Shift), a digit
/// or a punctuation key's own character; nothing for named keys (Enter, arrows) or chords with
/// Command, Ctrl or Alt (they type no text), nor for Shift with a non-letter (layout dependent).
fn typed_text(key: egui::Key, m: egui::Modifiers) -> Option<String> {
    if m.command || m.ctrl || m.alt || m.mac_cmd {
        return None;
    }
    let mut chars = key.symbol_or_name().chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return None };
    if c.is_ascii_alphabetic() {
        Some(if m.shift { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() }.to_string())
    } else if c.is_ascii_graphic() && !m.shift {
        Some(c.to_string())
    } else {
        None
    }
}

fn key_from(name: &str) -> Option<egui::Key> {
    egui::Key::from_name(name).or(match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => Some(egui::Key::Enter),
        "esc" | "escape" => Some(egui::Key::Escape),
        "delete" => Some(egui::Key::Delete),
        "backspace" => Some(egui::Key::Backspace),
        "left" => Some(egui::Key::ArrowLeft),
        "right" => Some(egui::Key::ArrowRight),
        "up" => Some(egui::Key::ArrowUp),
        "down" => Some(egui::Key::ArrowDown),
        "space" => Some(egui::Key::Space),
        "tab" => Some(egui::Key::Tab),
        _ => None,
    })
}

/// Methods a request can aim at a document other than the active one with `doc` (they finish
/// within the request; the others act in later frames, on whatever is active then).
pub const DOC_METHODS: &[&str] =
    &["engine.execute", "ui.menu.invoke", "command", "engine.commands", "document.inspect", "ui.pointer", "ui.render", "app.save", "app.export"];

pub fn handle(app: &mut SplinxApp, ctx: &egui::Context, req: &ControlRequest) -> Outcome {
    if req.method != "batch" && req.params.get("doc").is_some_and(|d| !d.is_null()) {
        return targeted(app, ctx, req);
    }
    handle_active(app, ctx, req)
}

/// A request naming its document (`doc`): run it with that document active, then make the one
/// active before active again (`splinx_engine::target`).
fn targeted(app: &mut SplinxApp, ctx: &egui::Context, req: &ControlRequest) -> Outcome {
    if !DOC_METHODS.contains(&req.method.as_str()) {
        return err(format!(
            "`{}` can't target a document (`doc`): it acts in a later frame on the active document (switch with document.activate)",
            req.method
        ));
    }
    let mut params = req.params.clone();
    let Some(target) = splinx_engine::target::take_target(&mut params) else { return handle_active(app, ctx, req) };
    let entered = match app.session.enter_document(&target) {
        Ok(e) => e,
        Err(e) => return err(e),
    };
    let sub = ControlRequest { method: req.method.clone(), params, reply: req.reply.clone() };
    let out = handle_active(app, ctx, &sub);
    app.session.leave_document(entered);
    out
}

fn handle_active(app: &mut SplinxApp, ctx: &egui::Context, req: &ControlRequest) -> Outcome {
    let p = &req.params;
    let s = |k: &str| p.get(k).and_then(Value::as_str);
    // A running script's requests: the document it is about to change, as it was.
    crate::script_changes::before_request(app);
    // While a permission card waits for the user, synthetic keys and clicks are refused: nothing
    // driving the app (an agent's press_key, a script) can answer it in the user's place.
    #[cfg(not(target_arch = "wasm32"))]
    if matches!(req.method.as_str(), "ui.key" | "ui.text" | "ui.click" | "ui.drag") && crate::agent::permission::waiting(app) {
        return err("a permission request in the Agent panel is waiting for the user's answer");
    }
    match req.method.as_str() {
        "engine.execute" | "ui.menu.invoke" | "command" => {
            let Some(id) = s("command").or(s("id")) else { return err("missing `command`") };
            let params = p.get("params").cloned().unwrap_or(json!({}));
            let params = if params.is_null() { json!({}) } else { params };
            // Where a script drew it (checked before it runs; kept on the objects it makes).
            let source = match p.get("source").filter(|v| !v.is_null()) {
                Some(v) => match splinx_engine::cmd::source::parse_source(v, app.script.source_run()) {
                    Ok(src) => Some(src),
                    Err(e) => return err(e),
                },
                None => None,
            };
            let r = app.run(id, params);
            if let (Ok(created), Some(src)) = (&r, source) {
                app.session.tag_created(created, src);
            }
            wrap(r)
        }
        "engine.commands" => ok(all_commands(app)),
        "document.inspect" => wrap(app.run("document.inspect", json!({}))),
        "ui.inspect" => ok(inspect(app, ctx)),
        "ui.menu.list" => ok(serde_json::to_value(crate::menus::menu_entries(app)).unwrap_or_default()),
        "ui.contextMenu.list" => ok(serde_json::to_value(crate::menus::context_entries(app)).unwrap_or_default()),
        "ui.tool.select" => wrap(app.run("tool.select", json!({"tool": s("tool").unwrap_or("")}))),
        "ui.tool.list" => ok(serde_json::to_value(splinx_tools::TOOL_GROUPS).unwrap_or_default()),
        "ui.pointer" => {
            let Some(events) = p.get("events").and_then(Value::as_array) else { return err("missing `events`") };
            let base_mods: Mods = p.get("mods").and_then(|m| serde_json::from_value(m.clone()).ok()).unwrap_or_default();
            let view = app.view_info();
            let xf = app.canvas_rect.zip(app.view().copied()).map(|(rect, v)| Xf::new(rect, &v));
            for e in events {
                let kind = match e.get("kind").and_then(Value::as_str).unwrap_or("") {
                    "down" => PointerKind::Down,
                    "drag" => PointerKind::Drag,
                    "up" => PointerKind::Up,
                    "move" => PointerKind::Move,
                    "doubleclick" | "dblclick" => PointerKind::DoubleClick,
                    other => return err(format!("unknown pointer kind `{other}`")),
                };
                let x = e.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let y = e.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                let pos = if e.get("space").and_then(Value::as_str) == Some("screen") {
                    match xf {
                        Some(xf) => xf.to_doc(egui::pos2(x as f32, y as f32)),
                        None => return err("no canvas yet"),
                    }
                } else {
                    splinx_geom::Point::new(x, y)
                };
                let mods = e.get("mods").and_then(|m| serde_json::from_value(m.clone()).ok()).unwrap_or(base_mods);
                crate::canvas::dispatch(app, &PointerEvent { kind, pos, mods, pressure: PointerEvent::json_pressure(e) }, view);
                let hold = PointerEvent::json_hold(e);
                if hold > 0.0 {
                    let r = app.session.tool_tick(hold, view);
                    crate::canvas::apply_requests(app, r);
                }
            }
            ctx.request_repaint();
            wrap(app.run("document.inspect", json!({})).map(|d| json!({"selection": d["selection"], "tool": app.session.tool_id()})))
        }
        "ui.key" => {
            let Some(k) = s("key").and_then(key_from) else { return err("unknown or missing `key`") };
            let b = |n: &str| p.get(n).and_then(Value::as_bool).unwrap_or(false);
            let m = egui::Modifiers {
                alt: b("alt"),
                ctrl: b("ctrl"),
                shift: b("shift"),
                mac_cmd: b("cmd") && cfg!(target_os = "macos"),
                command: b("cmd"),
            };
            app.synthetic.push(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m });
            // Typed text comes with the press, so it shares the key's frame and modifiers. Without
            // `text`, a character key types what a keyboard would (`M` → "m", Shift+M → "M"), so
            // single-key tool shortcuts and text fields see it as they see a real key; `"text": ""`
            // sends the bare key.
            if let Some(t) = s("text").map(str::to_string).or_else(|| typed_text(k, m)).filter(|t| !t.is_empty()) {
                app.synthetic.push(egui::Event::Text(t));
            }
            app.synthetic.push(egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: m });
            ctx.request_repaint();
            ok(Value::Null)
        }
        "ui.drop" => {
            // files dragged in from another app: shown hovering at (x, y) with `hover`, else dropped there (on the
            // canvas, the agent panel or the tab bar, as a real drop)
            let paths: Vec<String> = p
                .get("paths")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            if paths.is_empty() {
                return err("pass `paths`: the files to drop");
            }
            let pos = p.get("x").and_then(Value::as_f64).zip(p.get("y").and_then(Value::as_f64)).map(|(x, y)| egui::pos2(x as f32, y as f32));
            if let Some(pos) = pos {
                app.synthetic.push(egui::Event::PointerMoved(pos));
            }
            ctx.request_repaint();
            if p.get("hover").and_then(Value::as_bool).unwrap_or(false) {
                app.synthetic_hover = paths.iter().map(std::path::PathBuf::from).collect();
                return ok(Value::Null);
            }
            app.synthetic_hover.clear();
            let target = app.drop_target(pos, p.get("shift").and_then(Value::as_bool).unwrap_or(false));
            let files = paths
                .into_iter()
                .map(|path| {
                    let name = splinx_engine::cmd::fileio::file_name(&path);
                    let bytes = if target == crate::place::DropTarget::Open { std::fs::read(&path).unwrap_or_default() } else { vec![] };
                    (name, Some(path), bytes)
                })
                .collect();
            crate::place::drop_files(app, files, target);
            ok(json!({"target": format!("{target:?}")}))
        }
        "ui.move" => {
            let pos = egui::pos2(p.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32, p.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32);
            app.synthetic.push(egui::Event::PointerMoved(pos));
            ctx.request_repaint();
            ok(Value::Null)
        }
        "ui.press" | "ui.release" => {
            // A held mouse button: press, then `ui.move` as often as wanted (each move is a frame
            // of a real drag), then release. Lets a client capture every frame of a drag.
            let f = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let pos = egui::pos2(f("x"), f("y"));
            let button = match s("button") {
                Some("right") | Some("secondary") => egui::PointerButton::Secondary,
                _ => egui::PointerButton::Primary,
            };
            let b = |n: &str| p.get(n).and_then(Value::as_bool).unwrap_or(false);
            let modifiers = egui::Modifiers {
                alt: b("alt"),
                ctrl: b("ctrl"),
                shift: b("shift"),
                mac_cmd: b("cmd") && cfg!(target_os = "macos"),
                command: b("cmd"),
            };
            if req.method == "ui.press" {
                app.synthetic.push(egui::Event::PointerMoved(pos));
            }
            app.synthetic.push(egui::Event::PointerButton { pos, button, pressed: req.method == "ui.press", modifiers });
            ctx.request_repaint();
            ok(Value::Null)
        }
        "ui.click" | "ui.drag" => {
            // Screen-space (egui points) pointer input through egui itself: reaches every widget.
            let f = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let button = match s("button") {
                Some("right") | Some("secondary") => egui::PointerButton::Secondary,
                _ => egui::PointerButton::Primary,
            };
            let b = |n: &str| p.get(n).and_then(Value::as_bool).unwrap_or(false);
            let modifiers = egui::Modifiers {
                alt: b("alt"),
                ctrl: b("ctrl"),
                shift: b("shift"),
                mac_cmd: b("cmd") && cfg!(target_os = "macos"),
                command: b("cmd"),
            };
            let a = egui::pos2(f("x"), f("y"));
            let end = if req.method == "ui.drag" { egui::pos2(f("toX"), f("toY")) } else { a };
            app.synthetic.push(egui::Event::PointerMoved(a));
            app.synthetic.push(egui::Event::PointerButton { pos: a, button, pressed: true, modifiers });
            if req.method == "ui.drag" {
                let steps = p.get("steps").and_then(Value::as_u64).unwrap_or(8).max(1);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    app.synthetic.push(egui::Event::PointerMoved(a + (end - a) * t));
                }
            }
            app.synthetic.push(egui::Event::PointerButton { pos: end, button, pressed: false, modifiers });
            let count = p.get("count").and_then(Value::as_u64).unwrap_or(1);
            for _ in 1..count {
                app.synthetic.push(egui::Event::PointerButton { pos: end, button, pressed: true, modifiers });
                app.synthetic.push(egui::Event::PointerButton { pos: end, button, pressed: false, modifiers });
            }
            ctx.request_repaint();
            ok(Value::Null)
        }
        "ui.text" => {
            app.synthetic.push(egui::Event::Text(s("text").unwrap_or("").to_string()));
            ctx.request_repaint();
            ok(Value::Null)
        }
        "ui.set" => {
            let mut r = Ok(Value::Null);
            if let Some(b) = s("brightness") {
                r = app.run("window.brightness", json!({"brightness": b}));
            }
            if let Some(pn) = s("panel") {
                r = app.run("window.panel", json!({"panel": pn}));
            }
            if let Some(st) = s("status") {
                app.ui.status = st.to_string();
            }
            for (k, flag) in [
                ("rulers", "view.rulers"),
                ("outline", "view.outline"),
                ("grid", "view.grid"),
                ("smartGuides", "view.smartGuides"),
                ("boundingBox", "view.boundingBox"),
            ] {
                if let Some(want) = p.get(k).and_then(Value::as_bool) {
                    let cur = match k {
                        "rulers" => app.ui.view.rulers,
                        "outline" => app.ui.view.outline,
                        "grid" => app.ui.view.grid,
                        "smartGuides" => app.ui.view.smart_guides,
                        _ => app.ui.view.bounding_box,
                    };
                    if cur != want {
                        r = app.run(flag, json!({}));
                    }
                }
            }
            if let Some(v) = p.get("controlBar").and_then(Value::as_bool) {
                app.ui.control_bar = v;
            }
            if p.get("closePanel").is_some() {
                app.ui.open_panel = None;
            }
            wrap(r)
        }
        "ui.dialog.set" => match app.ui.dialog.as_mut() {
            Some(d) => {
                let Some(f) = s("field") else { return err("missing `field`") };
                d.fields.insert(f.to_string(), p.get("value").cloned().unwrap_or(Value::Null));
                ok(serde_json::to_value(&*d).unwrap_or_default())
            }
            None => err("no dialog open"),
        },
        "ui.dialog.confirm" => wrap(crate::dialogs::confirm(app)),
        "ui.dialog.cancel" => {
            crate::dialogs::cancel(app);
            ok(Value::Null)
        }
        "ui.resize" => {
            let w = p.get("width").and_then(Value::as_f64).unwrap_or(1440.0) as f32;
            let h = p.get("height").and_then(Value::as_f64).unwrap_or(900.0) as f32;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
            ok(Value::Null)
        }
        "ui.focus" => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ok(Value::Null)
        }
        "ui.screenshot" => {
            if p.get("focus").and_then(Value::as_bool).unwrap_or(true) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint();
            Outcome::Screenshot { path: s("path").map(str::to_string) }
        }
        "ui.render" => {
            let Some(st) = app.session.active() else { return err("no document") };
            let doc = st.doc.clone();
            let Some(r) = doc.artboards.first().map(|a| a.rect) else { return err("no artboard") };
            let scale = p.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
            if let Err(e) = splinx_render::raster_size(r, scale) {
                return err(e);
            }
            let img = app.canvas.renderer.render_region(&doc, r, scale, true);
            let png = match img.to_png() {
                Ok(png) => png,
                Err(e) => return err(e),
            };
            match s("path") {
                Some(path) => match app.services.write.as_mut() {
                    Some(w) => wrap(w(path, &png).map(|_| json!({"path": path, "width": img.width, "height": img.height}))),
                    None => err("no writer"),
                },
                None => ok(json!({"width": img.width, "height": img.height, "pngBase64": splinx_format::base64_encode(&png)})),
            }
        }
        "app.open" => wrap(app.run("file.open", json!({"path": s("path")}))),
        "app.save" => wrap(app.run("file.save", if p.is_object() { p.clone() } else { json!({}) })),
        "app.export" => match s("path") {
            Some(path) => wrap(crate::io::export(app, s("format"), Some(path.to_string()), p)),
            // No save dialog for an agent: the bytes come back, as in headless mode.
            None => wrap(app.run("document.export", p.clone())),
        },
        "app.quit" => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ok(Value::Null)
        }
        "batch" => batch(app, ctx, req),
        other => err(format!("unknown method `{other}`")),
    }
}

/// Most calls one `batch` request may carry (a request line is at most 256 MiB).
pub const MAX_BATCH: usize = 100_000;

/// Methods a batch can't run: another batch, and those whose reply needs later frames or ends the app.
const NOT_IN_BATCH: &[&str] = &["batch", "ui.screenshot", "app.quit"];

/// `batch {calls: [{method, params?}…], stopOnError?: true, doc?, label?}` →
/// `{results: [reply…], completed, rolledBack?}` (the batch's `doc` targets every call that names
/// no document of its own).
///
/// Runs the calls in order within one frame: a script drawing a figure sends one request per frame
/// instead of one per shape, and the app answers it at once rather than a frame later each time.
/// Every reply is the same object a single request gets (`{ok, result}` or `{ok: false, error}`);
/// each call is guarded on its own, so a panic fails that call only. With `stopOnError` (the
/// default) the batch stops after the first failed call; `completed` counts the calls that ran.
///
/// The batch is one transaction ([`splinx_engine::Session::begin_transaction`]): what it changes
/// in each document is one undo step (`label`, default "Batch", or the command's name when only
/// one command edited), and its edits don't copy the document each time. A call refused before it
/// changed anything fails alone; one that failed while changing a document takes the whole batch
/// back and stops it (`rolledBack: true`), as `splinx_mcp::control_lines::batch` does.
fn batch(app: &mut SplinxApp, ctx: &egui::Context, req: &ControlRequest) -> Outcome {
    let Some(calls) = req.params.get("calls").and_then(Value::as_array) else { return err("missing `calls` (an array of {method, params})") };
    if calls.len() > MAX_BATCH {
        return err(format!("a batch holds at most {MAX_BATCH} calls (got {})", calls.len()));
    }
    let stop = req.params.get("stopOnError").and_then(Value::as_bool).unwrap_or(true);
    let doc = req.params.get("doc").filter(|d| !d.is_null());
    let label = req.params.get("label").and_then(Value::as_str).filter(|l| !l.is_empty()).unwrap_or("Batch");
    let opened = app.session.begin_transaction(label);
    let mut rolled_back = false;
    let mut results = Vec::with_capacity(calls.len());
    for call in calls {
        let reply = match call.get("method").and_then(Value::as_str) {
            None => json!({"ok": false, "error": "missing `method`"}),
            Some(m) if NOT_IN_BATCH.contains(&m) => json!({"ok": false, "error": format!("`{m}` can't run inside a batch")}),
            Some(m) => {
                let mut params = match call.get("params") {
                    Some(p) if !p.is_null() => p.clone(),
                    _ => json!({}),
                };
                splinx_engine::target::inherit_target(&mut params, doc);
                let sub = ControlRequest { method: m.to_string(), params, reply: req.reply.clone() };
                let outcome = splinx_engine::guard::catch_panic(|| handle(app, ctx, &sub))
                    .unwrap_or_else(|msg| err(format!("internal error: {msg} (please report this bug)")));
                match outcome {
                    Outcome::Done(v) => v,
                    Outcome::Screenshot { .. } => json!({"ok": false, "error": "screenshots can't run inside a batch"}),
                }
            }
        };
        let failed = reply.get("ok").and_then(Value::as_bool) != Some(true);
        results.push(reply);
        if opened && app.session.transaction_broken() {
            rolled_back = true;
            break;
        }
        if failed && stop {
            break;
        }
    }
    if opened {
        app.session.end_transaction();
    }
    let completed = results.len();
    let mut out = json!({"results": results, "completed": completed});
    if rolled_back {
        out["rolledBack"] = json!(true);
    }
    ok(out)
}

pub fn save_screenshot(app: &mut SplinxApp, image: &egui::ColorImage, path: Option<&str>) -> Value {
    let [w, h] = image.size;
    let Some(path) = path else {
        return json!({"ok": true, "result": {"width": w, "height": h}});
    };
    let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    let img = splinx_render::Rendered { width: w as u32, height: h as u32, pixels: rgba };
    let png = match img.to_png() {
        Ok(png) => png,
        Err(e) => return json!({"ok": false, "error": e}),
    };
    match app.services.write.as_mut() {
        Some(wr) => match wr(path, &png) {
            Ok(()) => json!({"ok": true, "result": {"path": path, "width": w, "height": h}}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        None => json!({"ok": false, "error": "no writer configured"}),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use splinx_engine::Session;

    use super::{ControlRequest, Outcome, handle};
    use crate::SplinxApp;

    fn send(app: &mut SplinxApp, method: &str, params: Value) -> Value {
        let (req, _rx) = ControlRequest::new(method, params);
        let Outcome::Done(r) = handle(app, &egui::Context::default(), &req) else { panic!("not done") };
        r
    }

    fn app() -> SplinxApp {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app
    }

    fn rect(x: f64) -> Value {
        json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": x, "y": 10, "width": 5, "height": 5}}})
    }

    fn objects(app: &SplinxApp) -> usize {
        app.session.active().unwrap().doc.layers[0].children().unwrap().len()
    }

    #[test]
    fn batch_runs_every_call_in_order() {
        let mut app = app();
        let r = send(&mut app, "batch", json!({"calls": [rect(0.0), rect(10.0), rect(20.0)]}));
        assert_eq!(r["ok"], true, "{r}");
        let results = r["result"]["results"].as_array().unwrap();
        assert_eq!(results.len(), 3);
        assert!(results.iter().all(|x| x["ok"] == true && x["result"]["id"].is_u64()), "{r}");
        assert_eq!(r["result"]["completed"], 3);
        assert_eq!(objects(&app), 3);
    }

    #[test]
    fn batch_stops_at_the_first_error_unless_asked_not_to() {
        let mut app = app();
        let bad = json!({"method": "engine.execute", "params": {"command": "no.such.command"}});
        let r = send(&mut app, "batch", json!({"calls": [rect(0.0), bad.clone(), rect(20.0)]}));
        assert_eq!(r["result"]["completed"], 2, "{r}");
        assert_eq!(r["result"]["results"][1]["ok"], false);
        assert_eq!(objects(&app), 1);
        let r = send(&mut app, "batch", json!({"calls": [rect(0.0), bad, rect(20.0)], "stopOnError": false}));
        assert_eq!(r["result"]["completed"], 3, "{r}");
        assert_eq!(objects(&app), 3);
    }

    #[test]
    fn batch_is_one_undo_step_and_rolls_back_a_call_failing_partway() {
        let mut app = app();
        let undo = |app: &SplinxApp| app.session.active().unwrap().history.undo.len();
        let depth = undo(&app);
        let r = send(&mut app, "batch", json!({"calls": [rect(0.0), rect(10.0), rect(20.0)]}));
        assert_eq!(r["result"]["completed"], 3, "{r}");
        assert_eq!((objects(&app), undo(&app)), (3, depth + 1));
        assert_eq!(app.session.active().unwrap().history.undo.last().unwrap().label, "Batch");
        let far =
            json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": 3.9e6, "y": 0, "width": 2e5, "height": 5}}});
        let r = send(&mut app, "batch", json!({"calls": [rect(30.0), far, rect(40.0)]}));
        assert_eq!(r["result"]["rolledBack"], true, "{r}");
        assert_eq!((objects(&app), undo(&app)), (3, depth + 1));
        send(&mut app, "engine.execute", json!({"command": "edit.undo"}));
        assert_eq!(objects(&app), 0);
    }

    #[test]
    fn batch_rejects_what_it_cannot_run() {
        let mut app = app();
        for m in ["batch", "ui.screenshot", "app.quit"] {
            let r = send(&mut app, "batch", json!({"calls": [{"method": m, "params": {}}]}));
            assert_eq!(r["result"]["results"][0]["ok"], false, "{m}: {r}");
        }
        let r = send(&mut app, "batch", json!({"calls": [{"params": {}}]}));
        assert_eq!(r["result"]["results"][0]["ok"], false);
        assert_eq!(send(&mut app, "batch", json!({}))["ok"], false);
        assert_eq!(send(&mut app, "batch", json!({"calls": "nope"}))["ok"], false);
    }

    #[test]
    fn batch_mixes_engine_commands_and_inspection() {
        let mut app = app();
        let r = send(&mut app, "batch", json!({"calls": [rect(0.0), {"method": "document.inspect"}, {"method": "engine.commands"}]}));
        assert_eq!(r["result"]["completed"], 3, "{r}");
        assert!(r["result"]["results"][2]["result"].as_array().is_some_and(|c| !c.is_empty()));
    }

    #[test]
    fn requests_target_a_document_by_id_or_name_and_leave_the_active_one_active() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        let a = app.run("file.new", json!({"name": "wave", "width": 200, "height": 200})).unwrap()["doc"].clone();
        app.run("file.new", json!({"name": "surface", "width": 100, "height": 100})).unwrap();
        let count = |app: &SplinxApp, i: usize| app.session.documents()[i].doc.layers[0].children().unwrap().len();
        // One request by id, a batch by name, one call of a batch by its own target.
        let r =
            send(&mut app, "engine.execute", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "doc": a}));
        assert_eq!(r["ok"], true, "{r}");
        let r = send(&mut app, "batch", json!({"doc": "wave", "calls": [rect(0.0), rect(10.0), {"method": "document.inspect"}]}));
        assert_eq!(r["result"]["completed"], 3, "{r}");
        assert_eq!(r["result"]["results"][2]["result"]["artboards"][0]["width"], 200.0, "{r}");
        let mut own = rect(20.0);
        own["params"]["doc"] = json!("surface");
        send(&mut app, "batch", json!({"doc": "wave", "calls": [own]}));
        assert_eq!((count(&app, 0), count(&app, 1)), (3, 1));
        assert_eq!(app.session.active_index(), Some(1), "the active document stays active");
        // Without a target: the active document, as before.
        send(&mut app, "batch", json!({"calls": [rect(0.0)]}));
        assert_eq!(count(&app, 1), 2);
        // ui.inspect names each document's id.
        let r = send(&mut app, "ui.inspect", json!({}));
        assert_eq!(r["result"]["documents"][0]["doc"], a, "{r}");
        // An unknown document, and methods that act in a later frame, are errors.
        let r = send(
            &mut app,
            "engine.execute",
            json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "doc": "nope"}),
        );
        assert!(r["error"].as_str().unwrap().contains("no open document called \"nope\""), "{r}");
        for m in ["ui.key", "ui.click", "ui.screenshot", "ui.dialog.confirm"] {
            let r = send(&mut app, m, json!({"doc": "wave", "key": "a"}));
            assert!(r["error"].as_str().unwrap().contains("can't target a document"), "{m}: {r}");
        }
        assert_eq!((count(&app, 0), count(&app, 1)), (3, 2));
    }

    #[test]
    fn create_requests_carry_their_script_line() {
        let mut app = app();
        let call = |line: u64| json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "source": {"line": line, "lines": [line, 40]}}});
        let r = send(&mut app, "batch", json!({"calls": [call(7), call(8)]}));
        let id = r["result"]["results"][0]["result"]["id"].clone();
        let of = send(&mut app, "engine.execute", json!({"command": "document.sourceOf", "params": {"id": id}}));
        assert_eq!((of["result"]["line"].clone(), of["result"]["lines"].clone()), (json!(7), json!([7, 40])), "{of}");
        // Not from the Script panel's run: run 0.
        assert_eq!(of["result"]["run"], 0);
        let r = send(&mut app, "engine.execute", json!({"command": "document.objectsOf", "params": {"line": 40}}));
        assert_eq!(r["result"]["count"], 2, "{r}");
        // A bad source is an error and creates nothing.
        let r = send(
            &mut app,
            "engine.execute",
            json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "source": {"line": 0}}),
        );
        assert_eq!(r["ok"], false, "{r}");
        let r = send(&mut app, "engine.execute", json!({"command": "document.objectsOf", "params": {"line": 40}}));
        assert_eq!(r["result"]["count"], 2, "{r}");
    }
}
