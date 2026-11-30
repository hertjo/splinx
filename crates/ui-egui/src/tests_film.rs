//! Filming the documentation's clips: a scene (JSON) sets a document up with commands, then moves the pointer to
//! controls found by their label, clicks, types and waits, frame by frame in an offscreen window. Each frame is
//! written as a PNG with the pointer's position and what was pressed (`timeline.json`); `docs-site/scripts/film.py`
//! draws the pointer, click ripples and key chips over them and encodes the clip. Ignored (renders on the GPU,
//! writes files): `SX_SCENES=docs-site/scenes SX_FILM_OUT=/tmp/film cargo test -p splinx-ui-egui --lib film_scenes
//! -- --ignored` (`SX_SCENE=name` films one).
//!
//! A scene: `{"size": [w, h], "fps": 30, "setup": [[command, params], …], "steps": [step, …]}` where a step is
//! `{"move": target}` (glide there), `{"click": target}` (`"with": "Alt"`: modifiers held, shown as a key chip), `{"doubleClick": target}`, `{"rightClick": target}` (a context menu), `{"drag": [target, target, …]}` (button held through every
//! point: a stroke as drawn by hand; a `{"key": name}` among them is pressed while the button is held), where a target is a label, `[x, y]` on screen, `{"at": label, "dx", "dy"}` (that far from a control) or
//! `{"doc": [x, y]}` (a point of the document, where the canvas shows it),
//! `{"type": "text"}`, `{"key": "Cmd+Z"}`, `{"scroll": [dx, dy]}` (the wheel, in points; `[dx, dy, "Cmd"]` with modifiers held), `{"run": [command, params]}`,
//! `{"wait": seconds}`, `{"speak": true}` (the scene's `"mic"`, a WAV file in the scenes' folder, played into a virtual microphone in
//! real time from here on). `"realtime": true` runs the app's clock at the film's frame rate (double clicks need it). `"typeset": true` typesets equations (and step sources) in the setup as it goes, so a scene needs no precomputed outlines. `"python": true` lets the app run the package's Python (`$SX_FILM_PYTHON`, else
//! `python3`, with `clients/python` on its path), for scenes that speak, recognise or run scripts. `"pick": [path, …]`
//! answers the app's open and place dialogs in turn (File › Place…, Open Script…), and `"clipboard": path` is the text
//! another app copied, so ⌘V pastes it (paths relative to the scenes' folder). With `"python": true` the Script panel
//! runs too: a loopback control server and a runner stand in for the desktop host's. A label is matched
//! exactly first, then as the start of a control's label; `"Label#2"` takes the second match.
//!
//! Frames are 2 px a point, so a scene may be up to 4,096 points a side (1920 × 1080 is fine); `file.open` (in the setup
//! or a `run` step) reads files from disk.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use splinx_engine::Session;

use crate::SplinxApp;

struct Film {
    frames: Vec<Value>,
    dir: String,
    pointer: Pos2,
    down: bool,
    key: Option<String>,
    fps: f64,
    /// A recording played into the virtual microphone: the input, the samples, how far it has played.
    feed: Option<(crate::narration::record::Virtual, Vec<f32>, usize)>,
    feeding: bool,
}

/// The wgpu renderer without the test harness's own pointer: the harness paints a small triangle at the hover
/// position on every render, which showed in the clips as a second pointer under the one film.py draws.
struct NoCursor(egui_kittest::wgpu::WgpuTestRenderer);

/// The system clipboard as another app left it: the scene's `"clipboard"` text, and whatever the app copies after.
struct Clipboard(Vec<splinx_engine::cmd::clipboard::Flavour>);

impl crate::SystemClipboard for Clipboard {
    fn write(&mut self, flavours: &[splinx_engine::cmd::clipboard::Flavour]) -> Result<(), String> {
        self.0 = flavours.to_vec();
        Ok(())
    }
    fn holds_ours(&mut self) -> bool {
        false
    }
    fn read(&mut self, mimes: &[&'static str]) -> Option<splinx_engine::cmd::clipboard::Flavour> {
        mimes.iter().find_map(|m| self.0.iter().find(|f| f.mime == *m).cloned())
    }
    fn has(&mut self, mimes: &[&'static str]) -> bool {
        self.read(mimes).is_some()
    }
}

/// The desktop host's script services for a filmed app: the loopback control server scripts talk to (JSON lines, one
/// request and one reply per line) and a runner that starts the script with `$SX_FILM_PYTHON` and streams its output.
mod host {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::mpsc::channel;

    use serde_json::{Value, json};

    use crate::{ControlRequest, ScriptEvent, ScriptJob, ScriptRun};

    pub fn start_control(ctx: egui::Context) -> Result<(u16, std::sync::mpsc::Receiver<ControlRequest>), String> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let (tx, rx) = channel::<ControlRequest>();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tx, ctx) = (tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let Ok(read) = stream.try_clone() else { return };
                    let mut out = stream;
                    for line in BufReader::new(read).lines() {
                        let Ok(line) = line else { return };
                        let Ok(req) = serde_json::from_str::<Value>(&line) else { return };
                        let method = req["method"].as_str().unwrap_or_default().to_string();
                        let (r, reply) = ControlRequest::new(method, req.get("params").cloned().unwrap_or(json!({})));
                        if tx.send(r).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                        let mut answer = reply.recv().unwrap_or_else(|_| json!({"ok": false, "error": "the app is gone"}));
                        if let Some(o) = answer.as_object_mut() {
                            o.insert("id".into(), req.get("id").cloned().unwrap_or(Value::Null));
                        }
                        if writeln!(out, "{answer}").and_then(|()| out.flush()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Ok((port, rx))
    }

    pub fn run(job: &ScriptJob) -> Result<ScriptRun, String> {
        let dir = std::env::temp_dir().join(format!("sx-film-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = match (&job.path, job.saved) {
            (Some(p), true) => std::path::PathBuf::from(p),
            _ => {
                let p = dir.join("script.py");
                std::fs::write(&p, &job.text).map_err(|e| e.to_string())?;
                p
            }
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut cmd = std::process::Command::new(std::env::var("SX_FILM_PYTHON").unwrap_or_else(|_| "python3".into()));
        cmd.arg(&path)
            .current_dir(&dir)
            .env("PYTHONPATH", root.join("clients/python"))
            .env("PYTHONUNBUFFERED", "1")
            .env("SPLINX_TMP", dir.join("tmp"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        match &job.export {
            Some(spec) => cmd.env("SPLINX_EXPORT", spec).env_remove("SPLINX_LIVE").env_remove("SPLINX_PORT"),
            None => cmd.env("SPLINX_PORT", job.port.to_string()).env("SPLINX_LIVE", "1").env_remove("SPLINX_EXPORT"),
        };
        if let Some(q) = &job.quick {
            cmd.env("SPLINX_QUICK", q);
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let (tx, rx) = channel();
        let mut readers = vec![];
        if let Some(o) = child.stdout.take() {
            let tx = tx.clone();
            readers.push(std::thread::spawn(move || {
                BufReader::new(o).lines().map_while(Result::ok).for_each(|l| drop(tx.send(ScriptEvent::Stdout(l))))
            }));
        }
        if let Some(e) = child.stderr.take() {
            let tx = tx.clone();
            readers.push(std::thread::spawn(move || {
                BufReader::new(e).lines().map_while(Result::ok).for_each(|l| drop(tx.send(ScriptEvent::Stderr(l))))
            }));
        }
        let child = std::sync::Arc::new(std::sync::Mutex::new(child));
        let waiting = child.clone();
        std::thread::spawn(move || {
            let code = loop {
                match waiting.lock().map(|mut c| c.try_wait()) {
                    Ok(Ok(Some(s))) => break s.code(),
                    Ok(Ok(None)) => std::thread::sleep(std::time::Duration::from_millis(25)),
                    _ => break None,
                }
            };
            readers.into_iter().for_each(|r| drop(r.join()));
            let _ = tx.send(ScriptEvent::Exit(code));
        });
        let stop = move || {
            if let Ok(mut c) = child.lock() {
                let _ = c.kill();
            }
        };
        Ok(ScriptRun { path: path.to_string_lossy().into_owned(), events: rx, stop: Box::new(stop) })
    }
}

/// A path in a scene: relative to the scenes' folder.
fn scene_path(p: &str) -> std::path::PathBuf {
    std::path::Path::new(&std::env::var("SX_SCENES").unwrap_or_default()).join(p)
}

impl egui_kittest::TestRenderer for NoCursor {
    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        self.0.handle_delta(delta);
    }

    fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<image::RgbaImage, String> {
        let mut output = output.clone();
        // the harness pushes its pointer last: a white triangle with a black hairline, its first corner at the pointer
        let hover = ctx.input(|i| i.pointer.hover_pos());
        if let (Some(last), Some(p)) = (output.shapes.last(), hover)
            && let egui::Shape::Path(path) = &last.shape
            && path.points.len() == 3
            && path.points[0] == p
            && path.fill == egui::Color32::WHITE
        {
            output.shapes.pop();
        }
        self.0.render(ctx, &output)
    }
}

type H<'a> = egui_kittest::Harness<'a, SplinxApp>;

impl Film {
    /// Run one frame and write it with the pointer's state.
    fn frame(&mut self, h: &mut H) {
        if self.feeding
            && let Some((mic, samples, at)) = self.feed.as_mut()
        {
            let n = (f64::from(mic.rate) / self.fps) as usize;
            let end = (*at + n).min(samples.len());
            mic.push(&samples[*at..end]);
            // after the recording, silence (a microphone keeps giving samples)
            mic.push(&vec![0.0; n - (end - *at)]);
            *at = end;
        }
        h.step();
        let n = self.frames.len();
        if let Ok(img) = h.render() {
            img.save(format!("{}/frame-{n:05}.png", self.dir)).unwrap();
        }
        self.frames.push(json!({"x": self.pointer.x, "y": self.pointer.y, "down": self.down, "key": self.key}));
    }

    fn hold(&mut self, h: &mut H, seconds: f64) {
        for _ in 0..((seconds * self.fps).round() as usize).max(1) {
            self.frame(h);
        }
    }

    /// Glide the pointer to `to` (ease in and out, about 0.45 s, longer for far targets).
    fn glide(&mut self, h: &mut H, to: Pos2) {
        let from = self.pointer;
        let d = (to - from).length();
        let n = ((0.25 + d as f64 / 1800.0) * self.fps).round().max(2.0) as usize;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let e = t * t * (3.0 - 2.0 * t);
            self.pointer = from + (to - from) * e;
            h.event(Event::PointerMoved(self.pointer));
            self.frame(h);
        }
    }

    /// Move to `to` at a drawing hand's pace (about 600 pt/s), a frame at a time, without easing.
    fn stroke_to(&mut self, h: &mut H, to: Pos2) {
        let from = self.pointer;
        let n = (((to - from).length() as f64 / 600.0) * self.fps).ceil().max(1.0) as usize;
        for i in 1..=n {
            self.pointer = from + (to - from) * (i as f32 / n as f32);
            h.event(Event::PointerMoved(self.pointer));
            self.frame(h);
        }
    }

    fn press(&mut self, h: &mut H, pressed: bool) {
        self.down = pressed;
        h.event(Event::PointerButton { pos: self.pointer, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        self.frame(h);
    }
}

/// Where a control is: its centre, found by label (exact, else the start of the label; `Label#n` the n-th).
fn locate(h: &H, target: &Value) -> Pos2 {
    // a point of the document: where the canvas shows it now
    if let Some(d) = target.get("doc").and_then(Value::as_array) {
        let app = h.state();
        let (rect, view) = (app.canvas_rect.expect("the canvas is laid out"), app.view().expect("a document is open"));
        let p = splinx_geom::Point::new(d[0].as_f64().unwrap(), d[1].as_f64().unwrap());
        return crate::canvas::Xf::new(rect, view).to_screen(p);
    }
    if let Some(a) = target.as_array() {
        return pos2(a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32);
    }
    // beside a control: {"at": label, "dx": points, "dy": points}
    if let Some(at) = target.get("at") {
        let num = |k: &str| target.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        return locate(h, at) + egui::vec2(num("dx"), num("dy"));
    }
    let s = target.as_str().expect("a label or [x, y]");
    let (label, nth) = match s.rsplit_once('#') {
        Some((l, n)) if n.parse::<usize>().is_ok() => (l, n.parse::<usize>().unwrap().max(1) - 1),
        _ => (s, 0),
    };
    // what the app draws as text (custom controls carry no accessibility label), with where
    fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut drawn = vec![];
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut drawn));
    let found: Vec<Pos2> = [
        h.query_all_by_label(label).map(|n| n.rect().center()).collect::<Vec<_>>(),
        drawn.iter().filter(|(t, _)| t.trim() == label).map(|(_, r)| r.center()).collect(),
        h.query_all_by_label_contains(label).map(|n| n.rect().center()).collect(),
        drawn.iter().filter(|(t, _)| t.contains(label)).map(|(_, r)| r.center()).collect(),
    ]
    .into_iter()
    .find(|v| !v.is_empty())
    .unwrap_or_default();
    *found.get(nth).unwrap_or_else(|| panic!("nothing labelled or reading {label:?} (match {})", nth + 1))
}

/// Modifiers held through a click (`"Alt"`, `"Shift+Alt"`), and their chip.
fn modifiers(s: &str) -> (Modifiers, String) {
    let mut m = Modifiers::NONE;
    let mut shown = String::new();
    for part in s.split('+') {
        let (add, sign) = match part {
            "Cmd" => (Modifiers::COMMAND | Modifiers::MAC_CMD, '⌘'),
            "Shift" => (Modifiers::SHIFT, '⇧'),
            "Alt" => (Modifiers::ALT, '⌥'),
            "Ctrl" => (Modifiers::CTRL, '⌃'),
            other => panic!("unknown modifier {other:?} in {s:?}"),
        };
        m |= add;
        shown.push(sign);
    }
    (m, shown)
}

fn chord(s: &str) -> (Modifiers, Key, String) {
    let mut m = Modifiers::NONE;
    let mut shown = String::new();
    let mut key = None;
    for part in s.split('+') {
        match part {
            "Cmd" => {
                m.mac_cmd = true;
                m.command = true;
                shown.push('⌘');
            }
            "Shift" => {
                m.shift = true;
                shown.push('⇧');
            }
            "Alt" => {
                m.alt = true;
                shown.push('⌥');
            }
            "Ctrl" => {
                m.ctrl = true;
                shown.push('⌃');
            }
            k => {
                key = Key::from_name(k);
                shown.push_str(match k {
                    "Enter" => "↩",
                    "Escape" => "esc",
                    "Backspace" | "Delete" => "⌫",
                    "Tab" => "⇥",
                    other => other,
                });
            }
        }
    }
    (m, key.unwrap_or_else(|| panic!("unknown key in {s:?}")), shown)
}

/// The largest texture a filmed scene's frames may hold (wgpu's guaranteed 2D limit).
const MAX_TEXTURE_SIDE: usize = 8192;

fn film(scene: &Value, dir: &str, dark: bool) {
    std::fs::create_dir_all(dir).unwrap();
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let _ = std::fs::remove_file(f.path());
    }
    let size =
        scene["size"].as_array().map_or(egui::vec2(1000.0, 640.0), |a| egui::vec2(a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32));
    // files open from disk (file.open in a scene's setup or steps)
    let mut services = crate::Services { read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))), ..Default::default() };
    // the open and place dialogs answered in turn ("pick"), the clipboard another app filled ("clipboard")
    if let Some(picks) = scene["pick"].as_array() {
        let mut picks: std::collections::VecDeque<String> =
            picks.iter().filter_map(Value::as_str).map(|p| scene_path(p).to_string_lossy().into_owned()).collect();
        services.pick_open = Some(Box::new(move |_| picks.pop_front()));
    }
    let clipboard_text = scene["clipboard"].as_str().map(|p| std::fs::read_to_string(scene_path(p)).unwrap_or_else(|e| panic!("clipboard {p}: {e}")));
    if let Some(p) = scene["clipboard"].as_str() {
        let text = std::fs::read(scene_path(p)).unwrap_or_else(|e| panic!("clipboard {p}: {e}"));
        let flavour = splinx_engine::cmd::clipboard::Flavour { mime: splinx_engine::cmd::clipboard::TEXT, data: text };
        services.system_clipboard = Some(Box::new(Clipboard(vec![flavour])));
    }
    let mut app = SplinxApp::new(Session::new(), services);
    // the pointer is scripted: the app paints no cursor of its own (film.py draws one steady pointer; two would
    // flicker as the app's changed shape from frame to frame)
    app.pointer_synthetic = true;
    app.filming = true;
    if scene["python"].as_bool() == Some(true) {
        app.services.run_script = Some(Box::new(host::run));
        app.services.start_control = Some(Box::new(|| host::start_control(egui::Context::default())));
        let program = std::env::var("SX_FILM_PYTHON").unwrap_or_else(|_| "python3".into());
        let pkg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../clients/python").to_string_lossy().into_owned();
        app.services.python_command = Some(Box::new(move |_| crate::script::PythonCommand {
            program: program.clone(),
            args: vec![],
            env: vec![("PYTHONPATH".into(), pkg.clone()), ("SPLINX_PHONEME_THREADS".into(), "2".into())],
        }));
    }
    let feed = scene["mic"].as_str().map(|name| {
        // relative to the scenes' folder
        let path = std::path::Path::new(&std::env::var("SX_SCENES").unwrap_or_default()).join(name);
        let a = splinx_audio::decode::decode(&std::fs::read(&path).unwrap_or_else(|e| panic!("mic {name}: {e}"))).unwrap();
        let samples: Vec<f32> = (0..a.frames()).map(|i| a.frame(i).0).collect();
        let mic = crate::narration::record::Virtual::new(a.rate);
        let m = mic.clone();
        app.narration.record.open = Some(Box::new(move |_| Ok(Box::new(m.clone()) as Box<dyn crate::narration::record::Input>)));
        (mic, samples, 0)
    });
    // "typeset": true: the setup typesets what it needs first (equations and their steps, without outlines given)
    let blocking = app.session.tex_blocking;
    app.session.tex_blocking = scene["typeset"] == json!(true) || blocking;
    for step in scene["setup"].as_array().into_iter().flatten() {
        app.run(step[0].as_str().unwrap(), step.get(1).cloned().unwrap_or(json!({}))).unwrap_or_else(|e| panic!("setup {step}: {e}"));
    }
    app.session.tex_blocking = blocking;
    let mut styled = false;
    let mut builder = egui_kittest::Harness::builder().with_size(size).with_pixels_per_point(2.0);
    // "realtime": true: the app's clock moves one film frame a step, so a double click is as quick as filmed
    if scene["realtime"] == json!(true) {
        builder = builder.with_step_dt((1.0 / scene["fps"].as_f64().unwrap_or(30.0)) as f32);
    }
    let mut h = builder.renderer(NoCursor(egui_kittest::wgpu::WgpuTestRenderer::new())).build_ui_state(
        move |ui, app: &mut SplinxApp| {
            let ctx = ui.ctx().clone();
            if !styled {
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                styled = true;
                return;
            }
            crate::theme::apply(&ctx, dark);
            // a steady text caret: blinking, it flickers at the clip's frame rate
            ctx.all_styles_mut(|s| s.visuals.text_cursor.blink = false);
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    // at 2 px a point a 1920 × 1080 scene's canvas is over 3,000 px wide: past egui's default 2,048 px texture limit
    // its picture isn't drawn. The renderer takes far larger textures.
    h.input_mut().max_texture_side = Some(MAX_TEXTURE_SIDE);
    h.run_steps(10);
    let start =
        scene["start"].as_array().map_or(pos2(size.x * 0.62, size.y * 0.55), |a| pos2(a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32));
    let mut f = Film {
        frames: vec![],
        dir: dir.to_string(),
        pointer: start,
        down: false,
        key: None,
        fps: scene["fps"].as_f64().unwrap_or(30.0),
        feed,
        feeding: false,
    };
    h.event(Event::PointerMoved(start));
    f.hold(&mut h, 0.4);
    for step in scene["steps"].as_array().into_iter().flatten() {
        if let Some(t) = step.get("move") {
            let to = locate(&h, t);
            f.glide(&mut h, to);
        } else if let Some(t) = step.get("click") {
            let to = locate(&h, t);
            f.glide(&mut h, to);
            let held = step.get("with").and_then(Value::as_str).map(modifiers);
            if let Some((m, shown)) = &held {
                h.event(Event::ModifiersChanged(*m));
                f.key = Some(shown.clone());
                f.hold(&mut h, 0.2);
            }
            f.press(&mut h, true);
            f.hold(&mut h, 0.06);
            f.press(&mut h, false);
            f.hold(&mut h, 0.25);
            if held.is_some() {
                h.event(Event::ModifiersChanged(Modifiers::NONE));
                f.key = None;
            }
        } else if let Some(t) = step.get("rightClick") {
            let to = locate(&h, t);
            f.glide(&mut h, to);
            for pressed in [true, false] {
                h.event(Event::PointerButton { pos: f.pointer, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
                f.frame(&mut h);
            }
            f.hold(&mut h, 0.3);
        } else if let Some(t) = step.get("doubleClick") {
            let to = locate(&h, t);
            f.glide(&mut h, to);
            for _ in 0..2 {
                f.press(&mut h, true);
                f.hold(&mut h, 0.03);
                f.press(&mut h, false);
                f.hold(&mut h, 0.05);
            }
            f.hold(&mut h, 0.25);
        } else if let Some(d) = step.get("drag").and_then(Value::as_array) {
            // through every point given, button held: a straight drag, or a stroke drawn as a hand would
            // a point may be {"key": "ArrowUp"}: a key pressed while the button is held (a grid's rows as it is drawn)
            let first = locate(&h, &d[0]);
            f.glide(&mut h, first);
            f.press(&mut h, true);
            for t in &d[1..] {
                if let Some(k) = t.get("key").and_then(Value::as_str) {
                    let (m, key, shown) = chord(k);
                    f.key = Some(shown);
                    h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
                    f.frame(&mut h);
                    h.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
                    f.hold(&mut h, 0.15);
                    f.key = None;
                    continue;
                }
                let p = locate(&h, t);
                f.stroke_to(&mut h, p);
            }
            f.press(&mut h, false);
        } else if let Some(text) = step.get("type").and_then(Value::as_str) {
            for c in text.chars() {
                h.event(Event::Text(c.to_string()));
                f.hold(&mut h, 0.06);
            }
        } else if let Some(k) = step.get("key").and_then(Value::as_str) {
            let (m, key, shown) = chord(k);
            f.key = Some(shown);
            // ⌘V pastes the clipboard's text, as the windowing layer turns it into a paste event
            let pasted = (m.command && key == Key::V).then(|| clipboard_text.clone()).flatten();
            match pasted {
                Some(text) => h.event(Event::Paste(text)),
                None => h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }),
            }
            f.frame(&mut h);
            h.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
            f.hold(&mut h, 0.6);
            f.key = None;
        } else if step.get("speak").and_then(Value::as_bool) == Some(true) {
            f.feeding = true;
        } else if let Some(r) = step.get("run") {
            h.state_mut().run(r[0].as_str().unwrap(), r.get(1).cloned().unwrap_or(json!({}))).unwrap_or_else(|e| panic!("run {r}: {e}"));
            f.frame(&mut h);
        } else if let Some(d) = step.get("scroll").and_then(Value::as_array) {
            // the wheel over where the pointer is (a long menu, a panel), in points, over a few frames; a third
            // element holds modifiers ("Cmd": zoom), shown as a key chip
            let delta = egui::vec2(d[0].as_f64().unwrap_or(0.0) as f32, d[1].as_f64().unwrap_or(0.0) as f32);
            let (modifiers, shown) = d.get(2).and_then(Value::as_str).map_or((Modifiers::NONE, None), |m| {
                let (m, _, shown) = chord(&format!("{m}+A"));
                (m, Some(shown.trim_end_matches('A').to_string() + " scroll"))
            });
            f.key = shown;
            for _ in 0..6 {
                h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: delta / 6.0, phase: egui::TouchPhase::Move, modifiers });
                f.frame(&mut h);
            }
            if f.key.is_some() {
                f.hold(&mut h, 0.4);
                f.key = None;
            }
        } else if let Some(w) = step.get("wait").and_then(Value::as_f64) {
            f.hold(&mut h, w);
        } else {
            panic!("unknown step {step}");
        }
    }
    f.hold(&mut h, 0.8);
    let timeline = json!({"fps": f.fps, "scale": 2.0, "size": [size.x, size.y], "frames": f.frames});
    std::fs::write(format!("{dir}/timeline.json"), timeline.to_string()).unwrap();
}

#[test]
#[ignore]
fn film_scenes() {
    let scenes = std::env::var("SX_SCENES").expect("SX_SCENES: the folder of scene .json files");
    let out = std::env::var("SX_FILM_OUT").unwrap_or_else(|_| "/tmp/sx-film".into());
    let only = std::env::var("SX_SCENE").ok();
    for e in std::fs::read_dir(&scenes).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let scene: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        for (theme, dark) in [("light", false), ("dark", true)] {
            // a thread of its own: caches of textures (gallery thumbnails) are per thread and per window
            let (scene, dir) = (scene.clone(), format!("{out}/{name}/{theme}"));
            std::thread::spawn(move || film(&scene, &dir, dark)).join().unwrap();
        }
    }
}
