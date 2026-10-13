//! The Script panel: a Python code editor for the figure-drawing package (`clients/python`) that
//! runs the script against this app, so the figure appears in place.
//!
//! The desktop host runs scripts ([`crate::Services::run_script`]): it starts `python3` with
//! `JONZIER_PORT` set to the app's control port (started on demand, localhost only) and
//! `JONZIER_LIVE=1`, which makes the package draw into a document of the app named after the
//! figure, replacing its contents on every run. Output streams back line by line; references to
//! the script in it (tracebacks, drawing errors, layout reports, see [`crate::script_output`])
//! are links that put the editor on that line, and the gutter marks them.
//!
//! Commands (`UI_COMMANDS`): `script.new`, `script.open`, `script.save`, `script.run`,
//! `script.stop`, `script.live`, `script.goto`, `script.setText`, `script.clearOutput`,
//! `script.status`.

use std::ops::Range;
use std::sync::mpsc::Receiver;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, Ui, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::code_editor::{self, Marker};
use crate::script_output;
use crate::state::DockTab;
use crate::theme::{self, Tokens};
use crate::{ControlRequest, JonzierApp, icons, widgets};

/// The script a first Script panel shows: a short figure to run and change.
pub const STARTER: &str = r##""""A damped oscillation, drawn into this window.

Change something and press Run (Cmd+Enter): the figure updates in place.
"""
import numpy as np
from jonzier import draw as jz


def draw():
    t = np.linspace(0, 4 * np.pi, 400)
    envelope = np.exp(-t / 8)
    P = jz.Plot(42, 28, 250, 128, (0, 4 * np.pi), (-1.2, 1.2))
    ticks = ["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"]
    P.frame(xt=list(zip(np.arange(5) * np.pi, ticks)), yt="auto", xl="$t$", yl="$u$")
    P.area(t, -envelope, envelope, "#B9C3F7", 35)
    P.line(t, envelope * np.cos(2 * t), "#3B5BDB", 1.4)
    P.line(t, envelope, "#1B2A4A", 0.7, dash=[2.5, 2])
    P.text(r"$u = e^{-t/8}\cos 2t$", 2.3 * np.pi, 0.95, 7.5, "#3B5BDB")


jz.single("oscillation", 320, 190, draw)
"##;

/// What New starts from.
pub const BLANK: &str = "import numpy as np\nfrom jonzier import draw as jz\n\n\ndef draw():\n    pass\n\n\njz.single(\"figure\", 320, 200, draw)\n";

/// Seconds Live waits after the last keystroke before it runs the script.
pub const LIVE_DELAY_MS: f64 = 800.0;
/// Output lines kept (the oldest go first).
const MAX_LINES: usize = 5000;
/// Characters kept of one output line.
const MAX_LINE_CHARS: usize = 2000;
/// Height of the panel's toolbar and of the output's header.
const BAR: f32 = 36.0;
const HEADER: f32 = 28.0;

/// The script in the panel, saved with the UI preferences so it survives restarts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptState {
    pub text: String,
    /// The file it was opened from or saved to.
    pub path: Option<String>,
    /// Edited since it was opened or saved.
    pub dirty: bool,
    /// Run on save and when typing pauses (`script.live`).
    pub live: bool,
    /// The output console's height (points) and whether it is open.
    pub output_height: f32,
    pub output_open: bool,
}

impl Default for ScriptState {
    fn default() -> Self {
        Self { text: STARTER.to_string(), path: None, dirty: false, live: false, output_height: 170.0, output_open: true }
    }
}

impl ScriptState {
    /// The file name the panel shows.
    pub fn name(&self) -> String {
        self.path.as_deref().map_or_else(|| "untitled.py".to_string(), jonzier_engine::cmd::fileio::file_name)
    }
}

/// A script to run ([`crate::Services::run_script`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptJob {
    /// The editor's text.
    pub text: String,
    /// The file the script was opened from or saved to (its folder is the working directory).
    pub path: Option<String>,
    /// The file holds `text` (run it as it is; otherwise the host runs a copy of `text`).
    pub saved: bool,
    /// The app's control port (`JONZIER_PORT`).
    pub port: u16,
    /// Preferences: the Python to run (`scriptPython`) and the package folder (`scriptPythonPath`).
    pub python: String,
    pub python_path: String,
}

/// A line of output or the end of a run.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptEvent {
    Stdout(String),
    Stderr(String),
    /// The process ended (its exit code; none when a signal ended it).
    Exit(Option<i32>),
}

/// A running script: its events and a way to stop it.
pub struct ScriptRun {
    /// The file Python runs (the script's own, or the copy the host wrote).
    pub path: String,
    pub events: Receiver<ScriptEvent>,
    /// Kill the process.
    pub stop: Box<dyn FnMut()>,
}

/// Starts a script (the desktop host).
pub type RunScriptFn = Box<dyn FnMut(&ScriptJob) -> Result<ScriptRun, String>>;
/// Starts the control server on a free localhost port: the port and the requests it receives.
pub type StartControlFn = Box<dyn FnMut() -> Result<(u16, Receiver<ControlRequest>), String>>;

/// Where the last run is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    /// Started at (ms, [`crate::now_ms`]).
    Running(f64),
    /// Ended after `secs` with this exit code.
    Done {
        secs: f64,
        code: Option<i32>,
    },
    Stopped,
    /// Couldn't start.
    Failed(String),
}

/// One line of output, with the script lines it refers to (byte span in `text` → 1-based line).
#[derive(Clone, Debug, PartialEq)]
pub struct OutputLine {
    pub text: String,
    pub stderr: bool,
    pub refs: Vec<(Range<usize>, usize)>,
}

/// New or Open waiting for the user to discard unsaved changes.
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    New,
    Open(Option<String>),
}

/// The Script panel's state that isn't saved: the running script and its output.
#[derive(Default)]
pub struct Runtime {
    run: Option<ScriptRun>,
    /// The file the last run ran (references to it are references to the editor's text).
    pub ran: Option<String>,
    pub output: Vec<OutputLine>,
    pub status: Status,
    /// Put the editor on this line next frame (and give it the keyboard).
    pub goto: Option<(usize, bool)>,
    /// The temporary copy the last run ran and the script's name, shown for it in the output.
    alias: Option<(String, String)>,
    /// When the text last changed (Live runs after a pause).
    pub edited_at: Option<f64>,
    /// The editor had the keyboard last frame (⌘S saves the script, ⌘↩ runs it).
    pub focused: bool,
    pub confirm: Option<Confirm>,
    /// The cursor's line and column.
    pub cursor: (usize, usize),
}

impl Runtime {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    fn push(&mut self, text: &str, stderr: bool) {
        let mut text: String = text.chars().take(MAX_LINE_CHARS).collect();
        text.retain(|c| c != '\r');
        if let Some((copy, name)) = &self.alias
            && !copy.is_empty()
        {
            text = text.replace(copy.as_str(), name);
        }
        let refs = match &self.ran {
            Some(script) => {
                script_output::refs(&text).into_iter().filter(|r| script_output::is_script(&r.file, script)).map(|r| (r.span, r.line)).collect()
            }
            None => vec![],
        };
        self.output.push(OutputLine { text, stderr, refs });
        if self.output.len() > MAX_LINES {
            let extra = self.output.len() - MAX_LINES;
            self.output.drain(..extra);
        }
    }

    /// The gutter marks: the last script line an error names (the line that failed) and every
    /// line the standard output names (layout reports), as warnings.
    pub fn markers(&self) -> Vec<Marker> {
        let mut out: Vec<Marker> = vec![];
        let failed = matches!(self.status, Status::Done { code: Some(c), .. } if c != 0) || matches!(self.status, Status::Done { code: None, .. });
        if failed && let Some(line) = self.output.iter().filter(|l| l.stderr).flat_map(|l| l.refs.iter()).map(|r| r.1).next_back() {
            out.push(Marker { line, error: true });
        }
        for l in self.output.iter().filter(|l| !l.stderr) {
            for (_, line) in &l.refs {
                if !out.iter().any(|m| m.line == *line) {
                    out.push(Marker { line: *line, error: false });
                }
            }
        }
        out
    }

    fn stop(&mut self) {
        if let Some(mut run) = self.run.take() {
            (run.stop)();
            self.status = Status::Stopped;
        }
    }
}

impl Drop for Runtime {
    /// A script never outlives the app.
    fn drop(&mut self) {
        if let Some(run) = self.run.as_mut() {
            (run.stop)();
        }
    }
}

/// Whether the Script panel is on screen (its tab in the dock, or popped out of the collapsed one).
pub fn panel_shown(app: &JonzierApp) -> bool {
    app.ui.dock
        && app.ui.screen_mode < 3
        && ((!app.ui.dock_collapsed && app.ui.dock_tab == DockTab::Script) || app.ui.open_panel.as_deref() == Some("script"))
}

/// ⌘↩ runs the script only where the script is: its panel is showing or the editor has focus.
pub fn shortcut_active(app: &JonzierApp) -> bool {
    app.script.focused || panel_shown(app)
}

/// Whether Script commands are enabled (menus, the native menu bar's shortcuts).
pub fn enabled(app: &JonzierApp, id: &str) -> Option<bool> {
    Some(match id {
        "script.run" => app.services.run_script.is_some() && shortcut_active(app),
        "script.stop" => app.script.running(),
        "script.clearOutput" => !app.script.output.is_empty(),
        _ if id.starts_with("script.") => true,
        _ => return None,
    })
}

/// Show the Script panel.
fn show_panel(app: &mut JonzierApp) {
    if !panel_shown(app) {
        // An error here is only a bad panel name, which this isn't.
        let _ = app.run("window.panel", json!({"panel": "script"}));
    }
}

/// Run a `script.*` command; `None` for other ids.
pub fn command(app: &mut JonzierApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let discard = p.get("discard").and_then(Value::as_bool).unwrap_or(false);
    let path = p.get("path").and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty());
    Some(match id {
        "script.new" => {
            if app.ui.script.dirty && !discard {
                return Some(ask(app, Confirm::New));
            }
            app.script.confirm = None;
            app.ui.script = ScriptState { text: BLANK.to_string(), live: app.ui.script.live, ..app.ui.script.clone() };
            app.ui.script.path = None;
            app.ui.script.dirty = false;
            app.script.output.clear();
            app.script.status = Status::Idle;
            app.script.goto = Some((1, false));
            show_panel(app);
            Ok(json!({"name": app.ui.script.name()}))
        }
        "script.open" => {
            if app.ui.script.dirty && !discard {
                return Some(ask(app, Confirm::Open(path)));
            }
            app.script.confirm = None;
            open(app, path)
        }
        "script.save" => save(app, path),
        "script.run" => run(app),
        "script.stop" => {
            let was = app.script.running();
            app.script.stop();
            Ok(json!({"stopped": was}))
        }
        "script.live" => match p.get("on") {
            None | Some(Value::Null) => {
                app.ui.script.live = !app.ui.script.live;
                Ok(json!(app.ui.script.live))
            }
            Some(Value::Bool(b)) => {
                app.ui.script.live = *b;
                Ok(json!(b))
            }
            Some(_) => Err("on must be true or false".into()),
        },
        "script.goto" => match p.get("line").and_then(Value::as_u64) {
            Some(n) if n >= 1 => {
                let lines = app.ui.script.text.split('\n').count();
                let line = (n as usize).min(lines);
                app.script.goto = Some((line, true));
                show_panel(app);
                Ok(json!({"line": line}))
            }
            _ => Err("line must be a line number (1 or more)".into()),
        },
        "script.setText" => match p.get("text").and_then(Value::as_str) {
            Some(text) => {
                set_text(app, text.to_string());
                Ok(json!({"lines": app.ui.script.text.split('\n').count()}))
            }
            None => Err("text must be a string".into()),
        },
        "script.clearOutput" => {
            app.script.output.clear();
            Ok(Value::Null)
        }
        "script.status" => Ok(status_json(app)),
        _ => return None,
    })
}

/// Unsaved changes: the panel asks before New or Open replaces them.
fn ask(app: &mut JonzierApp, what: Confirm) -> Result<Value, String> {
    app.script.confirm = Some(what);
    show_panel(app);
    Ok(json!({"confirm": format!("{} has unsaved changes: run again with discard: true, or save first", app.ui.script.name())}))
}

/// Replace the editor's text (an edit: Live runs it after the pause).
pub fn set_text(app: &mut JonzierApp, text: String) {
    if text != app.ui.script.text {
        app.ui.script.text = text;
        app.ui.script.dirty = true;
        app.script.edited_at = Some(crate::now_ms());
    }
}

fn open(app: &mut JonzierApp, path: Option<String>) -> Result<Value, String> {
    let path = match path {
        Some(p) => p,
        None => {
            let folder = app.ui.script.path.as_deref().and_then(|p| std::path::Path::new(p).parent()).map(|p| p.to_string_lossy().to_string());
            let pick = crate::FilePick { folder, filters: vec![("Python", &["py"])], ..Default::default() };
            let Some(pick_open) = app.services.pick_open.as_mut() else { return Err("no file dialog here: pass a path".into()) };
            match pick_open(&pick) {
                Some(p) => p,
                None => return Ok(Value::Null),
            }
        }
    };
    let Some(read) = app.services.read.as_ref() else { return Err("can't read files here".into()) };
    let bytes = read(&path)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{path} isn't UTF-8 text"))?;
    app.script.stop();
    app.ui.script.text = text.replace("\r\n", "\n");
    app.ui.script.path = Some(path.clone());
    app.ui.script.dirty = false;
    app.script.output.clear();
    app.script.status = Status::Idle;
    app.script.edited_at = None;
    app.script.goto = Some((1, false));
    show_panel(app);
    Ok(json!({"path": path, "lines": app.ui.script.text.split('\n').count()}))
}

fn save(app: &mut JonzierApp, path: Option<String>) -> Result<Value, String> {
    let path = match path.or_else(|| app.ui.script.path.clone()) {
        Some(p) => p,
        None => {
            let pick = crate::FilePick { name: "figure.py".into(), filters: vec![("Python", &["py"])], ..Default::default() };
            let Some(pick_save) = app.services.pick_save.as_mut() else { return Err("no file dialog here: pass a path".into()) };
            match pick_save(&pick) {
                Some(p) => p,
                None => return Ok(Value::Null),
            }
        }
    };
    let Some(write) = app.services.write.as_mut() else { return Err("can't write files here".into()) };
    write(&path, app.ui.script.text.as_bytes())?;
    app.ui.script.path = Some(path.clone());
    app.ui.script.dirty = false;
    app.script.edited_at = None;
    app.status(format!("Saved {}", app.ui.script.name()));
    if app.ui.script.live {
        // Live: saving runs it; a failure to start is in the output.
        let _ = run(app);
    }
    Ok(json!({"path": path}))
}

/// Run the editor's script against this app.
pub fn run(app: &mut JonzierApp) -> Result<Value, String> {
    app.script.edited_at = None;
    if app.services.run_script.is_none() {
        let msg = tl!("Scripts run in the desktop app.").to_string();
        app.script.status = Status::Failed(msg.clone());
        return Err(msg);
    }
    let port = match ensure_control(app) {
        Ok(p) => p,
        Err(e) => {
            app.script.status = Status::Failed(e.clone());
            return Err(e);
        }
    };
    app.script.stop();
    let s = &app.ui.script;
    let job = ScriptJob {
        text: s.text.clone(),
        path: s.path.clone(),
        saved: s.path.is_some() && !s.dirty,
        port,
        python: app.session.prefs.script_python.clone(),
        python_path: app.session.prefs.script_python_path.clone(),
    };
    let Some(start) = app.services.run_script.as_mut() else { return Err("no script runner".into()) };
    match start(&job) {
        Ok(run) => {
            app.script.output.clear();
            // A copy in the temporary folder reads as the script's own name in the output.
            app.script.alias = (job.path.as_deref() != Some(run.path.as_str())).then(|| (run.path.clone(), app.ui.script.name()));
            app.script.ran = Some(run.path.clone());
            app.script.status = Status::Running(crate::now_ms());
            let path = run.path.clone();
            app.script.run = Some(run);
            Ok(json!({"running": true, "path": path, "port": port}))
        }
        Err(e) => {
            app.script.status = Status::Failed(e.clone());
            Err(e)
        }
    }
}

/// The control port scripts connect to: the one the app listens on, else a server started now on
/// a free localhost port.
fn ensure_control(app: &mut JonzierApp) -> Result<u16, String> {
    if let Some(port) = app.control_port {
        return Ok(port);
    }
    let Some(start) = app.services.start_control.as_mut() else { return Err("this app can't listen for scripts".into()) };
    let (port, rx) = start()?;
    app.control_port = Some(port);
    app.set_control(rx);
    Ok(port)
}

fn status_json(app: &JonzierApp) -> Value {
    let rt = &app.script;
    let (state, secs, code, error) = match &rt.status {
        Status::Idle => ("idle", None, None, None),
        Status::Running(since) => ("running", Some((crate::now_ms() - since) / 1000.0), None, None),
        Status::Done { secs, code } => (if *code == Some(0) { "finished" } else { "failed" }, Some(*secs), *code, None),
        Status::Stopped => ("stopped", None, None, None),
        Status::Failed(e) => ("failed", None, None, Some(e.clone())),
    };
    json!({
        "state": state,
        "seconds": secs,
        "exitCode": code,
        "error": error,
        "path": app.ui.script.path,
        "ran": rt.ran,
        "dirty": app.ui.script.dirty,
        "live": app.ui.script.live,
        "port": app.control_port,
        "output": rt.output.iter().map(|l| json!({"text": l.text, "stderr": l.stderr, "lines": l.refs.iter().map(|r| r.1).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "markers": rt.markers().iter().map(|m| json!({"line": m.line, "error": m.error})).collect::<Vec<_>>(),
    })
}

/// Per frame: take the running script's output, and run a Live script once typing pauses.
pub fn poll(app: &mut JonzierApp, ctx: &egui::Context) {
    if let Some(run) = app.script.run.as_ref() {
        let mut events = vec![];
        while let Ok(e) = run.events.try_recv() {
            events.push(e);
            if events.len() > 10_000 {
                break;
            }
        }
        for e in events {
            match e {
                ScriptEvent::Stdout(l) => app.script.push(&l, false),
                ScriptEvent::Stderr(l) => app.script.push(&l, true),
                ScriptEvent::Exit(code) => {
                    let secs = match app.script.status {
                        Status::Running(since) => (crate::now_ms() - since) / 1000.0,
                        _ => 0.0,
                    };
                    app.script.run = None;
                    app.script.status = Status::Done { secs, code };
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    if app.ui.script.live
        && app.script.confirm.is_none()
        && let Some(at) = app.script.edited_at
    {
        let wait = at + LIVE_DELAY_MS - crate::now_ms();
        if wait <= 0.0 {
            // A failure to start shows in the panel.
            let _ = run(app);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(wait as u64 + 1));
        }
    }
}

// ---------------------------------------------------------------- the panel

/// The Script panel: toolbar, editor and output.
pub fn show(app: &mut JonzierApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    if full.height() < 40.0 || full.width() < 40.0 {
        return;
    }
    let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
    toolbar(app, ui, bar);
    let mut top = bar.bottom();
    if app.script.confirm.is_some() {
        let strip = Rect::from_min_size(egui::pos2(full.left(), top), vec2(full.width(), 34.0));
        confirm_strip(app, ui, strip);
        top = strip.bottom();
    }
    let rest = Rect::from_min_max(egui::pos2(full.left(), top), full.max);
    let max_output = (rest.height() - 80.0).max(HEADER);
    let output_h = if app.ui.script.output_open { app.ui.script.output_height.clamp(HEADER + 40.0, max_output.max(HEADER + 40.0)) } else { HEADER };
    let output_h = output_h.min(rest.height() - 40.0).max(HEADER.min(rest.height()));
    let editor = Rect::from_min_max(rest.min, egui::pos2(rest.right(), rest.bottom() - output_h));
    let output = Rect::from_min_max(egui::pos2(rest.left(), editor.bottom()), rest.max);
    let markers = app.script.markers();
    let goto = app.script.goto.take();
    let mut text = std::mem::take(&mut app.ui.script.text);
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(editor).id_salt("script-editor"), |ui| {
            ui.set_clip_rect(editor.intersect(ui.clip_rect()));
            code_editor::show(ui, "script", &mut text, &markers, goto)
        })
        .inner;
    app.ui.script.text = text;
    app.script.focused = r.focused;
    app.script.cursor = r.cursor;
    if r.changed {
        app.ui.script.dirty = true;
        app.script.edited_at = Some(crate::now_ms());
    }
    if r.save {
        crate::menus::invoke(app, "script.save", json!({}));
    }
    if r.run {
        crate::menus::invoke(app, "script.run", json!({}));
    }
    output_console(app, ui, output);
    ui.painter().line_segment([bar.left_bottom() - vec2(0.0, 0.5), bar.right_bottom() - vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
    ui.allocate_rect(full, Sense::hover());
}

/// A text button of the toolbar (`label` already translated).
fn bar_button(ui: &mut Ui, rect: Rect, label: &str, icon: Option<&str>, primary: bool, enabled: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let resp = ui.interact(rect, ui.id().with(("script-bar", label)), if enabled { Sense::click() } else { Sense::hover() });
    let (fill, fg) = if primary {
        (
            if !enabled {
                t.button
            } else if resp.hovered() {
                t.accent
            } else {
                t.accent_strong
            },
            if enabled { Color32::WHITE } else { t.text_disabled },
        )
    } else {
        (if resp.hovered() && enabled { t.hover } else { t.button }, if enabled { t.text_strong } else { t.text_disabled })
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    if !primary {
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
    }
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(12.0), fg);
    let icon_w = if icon.is_some() { 14.0 } else { 0.0 };
    let x = rect.center().x - (galley.size().x + icon_w) / 2.0;
    match icon {
        Some("play") => {
            let c = egui::pos2(x + 4.5, rect.center().y);
            let tri = vec![c + vec2(-3.5, -4.5), c + vec2(5.0, 0.0), c + vec2(-3.5, 4.5)];
            ui.painter().add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
        }
        Some("stop") => {
            let c = egui::pos2(x + 4.5, rect.center().y);
            ui.painter().rect_filled(Rect::from_center_size(c, vec2(8.0, 8.0)), CornerRadius::same(1), if enabled { t.error } else { fg });
        }
        _ => {}
    }
    ui.painter().galley(egui::pos2(x + icon_w, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp
}

fn toolbar(app: &mut JonzierApp, ui: &mut Ui, bar: Rect) {
    let t = Tokens::get(ui.ctx());
    ui.painter().rect_filled(bar, 0.0, t.panel);
    let mid = bar.center().y;
    // Right to left: Run (or Stop), Live, then the file buttons.
    let can_run = app.services.run_script.is_some();
    let run_w = 70.0;
    let run_rect = Rect::from_center_size(egui::pos2(bar.right() - 10.0 - run_w / 2.0, mid), vec2(run_w, 24.0));
    if app.script.running() {
        if bar_button(ui, run_rect, tl!("Stop"), Some("stop"), false, true).on_hover_text(tl!("Stop the script")).clicked() {
            crate::menus::invoke(app, "script.stop", json!({}));
        }
    } else {
        let tip = if can_run {
            format!("{} ({})", tl!("Run the script"), crate::menus::pretty_shortcut("Cmd+Enter"))
        } else {
            tl!("Scripts run in the desktop app.").to_string()
        };
        if bar_button(ui, run_rect, tl!("Run"), Some("play"), true, can_run).on_hover_text(tip).clicked() {
            crate::menus::invoke(app, "script.run", json!({}));
        }
    }
    // Live: a pill with a dot that lights up.
    let live = app.ui.script.live;
    let live_w = 54.0;
    let live_rect = Rect::from_center_size(egui::pos2(run_rect.left() - 8.0 - live_w / 2.0, mid), vec2(live_w, 24.0));
    let resp = ui.interact(live_rect, ui.id().with("script-live"), Sense::click());
    let fill = if live {
        t.tool_active
    } else if resp.hovered() {
        t.hover
    } else {
        t.button
    };
    ui.painter().rect_filled(live_rect, CornerRadius::same(12), fill);
    ui.painter().rect_stroke(
        live_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, if live { t.accent } else { t.button_border }),
        egui::StrokeKind::Inside,
    );
    let dot = egui::pos2(live_rect.left() + 13.0, mid);
    if live {
        ui.painter().circle_filled(dot, 3.5, t.accent);
    } else {
        ui.painter().circle_stroke(dot, 3.0, Stroke::new(1.2, t.text_dim));
    }
    ui.painter().text(
        egui::pos2(dot.x + 8.0, mid),
        egui::Align2::LEFT_CENTER,
        tl!("Live"),
        theme::semibold(12.0),
        if live { t.text_strong } else { t.text },
    );
    if resp.on_hover_text(tl!("Run on save and when typing pauses")).clicked() {
        crate::menus::invoke(app, "script.live", json!({}));
    }
    // New, Open, Save.
    let mut x = live_rect.left() - 10.0;
    for (icon, tip, id) in
        [("save", "Save Script", "script.save"), ("folder-open", "Open Script…", "script.open"), ("file-plus", "New Script", "script.new")]
    {
        let r = Rect::from_center_size(egui::pos2(x - 13.0, mid), vec2(26.0, 26.0));
        let resp = ui.interact(r, ui.id().with(("script-file", id)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(6), t.hover);
        }
        icons::paint(ui, icon, r.shrink(6.0), if resp.hovered() { t.text_strong } else { t.icon });
        let shortcut = if id == "script.save" { format!(" ({})", crate::menus::pretty_shortcut("Cmd+S")) } else { String::new() };
        if resp.on_hover_text(format!("{}{shortcut}", tl!(tip))).clicked() {
            crate::menus::invoke(app, id, json!({}));
        }
        x = r.left() - 2.0;
    }
    // The file name, with a dot while it has unsaved changes.
    let name_right = x - 8.0;
    let name_rect = Rect::from_min_max(egui::pos2(bar.left() + 12.0, bar.top()), egui::pos2(name_right.max(bar.left() + 12.0), bar.bottom()));
    let painter = ui.painter().with_clip_rect(name_rect);
    icons::paint(ui, "jz-fx", Rect::from_center_size(egui::pos2(name_rect.left() + 7.0, mid), vec2(14.0, 14.0)), t.text_dim);
    let galley = painter.layout_no_wrap(app.ui.script.name(), theme::semibold(12.5), t.text_strong);
    let gx = name_rect.left() + 20.0;
    let gw = galley.size().x;
    painter.galley(egui::pos2(gx, mid - galley.size().y / 2.0), galley, t.text_strong);
    if app.ui.script.dirty {
        painter.circle_filled(egui::pos2(gx + gw + 8.0, mid), 3.5, t.accent);
    }
    let hover = ui.interact(name_rect, ui.id().with("script-name"), Sense::hover());
    let tip = match (&app.ui.script.path, app.ui.script.dirty) {
        (Some(p), true) => format!("{p} — {}", tl!("unsaved changes")),
        (Some(p), false) => p.clone(),
        (None, _) => tl!("Not saved yet").to_string(),
    };
    hover.on_hover_text(tip);
}

fn confirm_strip(app: &mut JonzierApp, ui: &mut Ui, strip: Rect) {
    let t = Tokens::get(ui.ctx());
    ui.painter().rect_filled(strip, 0.0, t.warning.gamma_multiply(if t.dark { 0.18 } else { 0.12 }));
    let msg = crate::i18n::fmt(tl!("{name} has unsaved changes."), &[("name", &app.ui.script.name())]);
    ui.painter().with_clip_rect(strip).text(
        strip.left_center() + vec2(12.0, 0.0),
        egui::Align2::LEFT_CENTER,
        msg,
        egui::FontId::proportional(12.5),
        t.text_strong,
    );
    let cancel = Rect::from_center_size(egui::pos2(strip.right() - 44.0, strip.center().y), vec2(70.0, 22.0));
    let discard = Rect::from_center_size(egui::pos2(cancel.left() - 44.0, strip.center().y), vec2(78.0, 22.0));
    if bar_button(ui, discard, tl!("Discard"), None, false, true).clicked() {
        let what = app.script.confirm.take();
        let r = match what {
            Some(Confirm::New) => app.run("script.new", json!({"discard": true})),
            Some(Confirm::Open(path)) => app.run("script.open", json!({"discard": true, "path": path})),
            None => Ok(Value::Null),
        };
        if let Err(e) = r {
            app.status(e);
        }
    }
    if bar_button(ui, cancel, tl!("Cancel"), None, false, true).clicked() {
        app.script.confirm = None;
    }
}

/// The status line's text and colour.
fn status_text(app: &JonzierApp, t: &Tokens) -> (String, Color32) {
    match &app.script.status {
        Status::Idle => (String::new(), t.text_dim),
        Status::Running(since) => (format!("{} {:.1} s", tl!("Running…"), (crate::now_ms() - since) / 1000.0), t.accent),
        Status::Done { secs, code: Some(0) } => (crate::i18n::fmt(tl!("Finished in {secs} s"), &[("secs", &format!("{secs:.1}"))]), t.text_dim),
        Status::Done { code: Some(c), .. } => (crate::i18n::fmt(tl!("Failed (exit code {code})"), &[("code", &c.to_string())]), t.error),
        Status::Done { code: None, .. } => (tl!("Ended by a signal").to_string(), t.error),
        Status::Stopped => (tl!("Stopped").to_string(), t.text_dim),
        Status::Failed(e) => (e.clone(), t.error),
    }
}

fn output_console(app: &mut JonzierApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    if rect.height() < 4.0 {
        return;
    }
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER.min(rect.height())));
    ui.painter().rect_filled(rect, 0.0, t.panel);
    ui.painter().line_segment([header.left_top() + vec2(0.0, 0.5), header.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
    // Drag the top edge to resize the console.
    if app.ui.script.output_open {
        let grip = Rect::from_center_size(header.center_top(), vec2(header.width(), 8.0));
        let g = ui.interact(grip, ui.id().with("script-output-grip"), Sense::drag());
        if g.hovered() || g.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if g.dragged() {
            let h = (app.ui.script.output_height - g.drag_delta().y).clamp(HEADER + 40.0, 2000.0);
            app.ui.script.output_height = h;
        }
    }
    // Header: ▾ Output, the status, Clear.
    let toggle = Rect::from_min_size(header.min, vec2(110.0, header.height()));
    let tr = ui.interact(toggle, ui.id().with("script-output-toggle"), Sense::click());
    let chevron = if app.ui.script.output_open { "chevron-down" } else { "chevron-right" };
    icons::paint(
        ui,
        chevron,
        Rect::from_center_size(egui::pos2(header.left() + 16.0, header.center().y), vec2(13.0, 13.0)),
        if tr.hovered() { t.text_strong } else { t.text_dim },
    );
    ui.painter().text(
        egui::pos2(header.left() + 28.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        tl!("Output"),
        theme::semibold(12.0),
        t.text_strong,
    );
    if tr.on_hover_text(tl!("Show or hide the output")).clicked() {
        app.ui.script.output_open = !app.ui.script.output_open;
    }
    let clear = Rect::from_center_size(egui::pos2(header.right() - 18.0, header.center().y), vec2(22.0, 22.0));
    let has_output = !app.script.output.is_empty();
    let cr = ui.interact(clear, ui.id().with("script-output-clear"), if has_output { Sense::click() } else { Sense::hover() });
    if cr.hovered() && has_output {
        ui.painter().rect_filled(clear, CornerRadius::same(5), t.hover);
    }
    icons::paint(ui, "trash-2", clear.shrink(5.0), if has_output { t.icon } else { t.text_disabled });
    if cr.on_hover_text(tl!("Clear Output")).clicked() {
        app.script.output.clear();
    }
    let (status, color) = status_text(app, &t);
    if !status.is_empty() {
        let area = Rect::from_min_max(egui::pos2(toggle.right(), header.top()), egui::pos2(clear.left() - 6.0, header.bottom()));
        if app.script.running() {
            let c = egui::pos2(
                area.right() - ui.painter().layout_no_wrap(status.clone(), egui::FontId::proportional(12.0), color).size().x - 12.0,
                area.center().y,
            );
            spinner(ui, c, color);
        }
        ui.painter().with_clip_rect(area).text(area.right_center(), egui::Align2::RIGHT_CENTER, status, egui::FontId::proportional(12.0), color);
    }
    if !app.ui.script.output_open || rect.height() <= HEADER + 4.0 {
        return;
    }
    let body = Rect::from_min_max(egui::pos2(rect.left(), header.bottom()), rect.max);
    ui.painter().rect_filled(body, 0.0, t.code_bg);
    ui.painter().line_segment([body.left_top() + vec2(0.0, 0.5), body.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
    let mut goto = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(0.0, 1.0))).id_salt("script-output"), |ui| {
        ui.set_clip_rect(body.intersect(ui.clip_rect()));
        egui::ScrollArea::both().id_salt("script-output-scroll").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 12, top: 6, bottom: 8 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if app.script.output.is_empty() {
                    let hint = if app.services.run_script.is_none() {
                        tl!("Scripts run in the desktop app.").to_string()
                    } else {
                        crate::i18n::fmt(
                            tl!("Run the script ({shortcut}): what it prints shows here."),
                            &[("shortcut", &crate::menus::pretty_shortcut("Cmd+Enter"))],
                        )
                    };
                    ui.label(egui::RichText::new(hint).font(theme::mono(11.5)).color(t.text_dim));
                }
                for (i, line) in app.script.output.iter().enumerate() {
                    if let Some(l) = output_line(ui, i, line, &t) {
                        goto = Some(l);
                    }
                }
            });
        });
    });
    if let Some(l) = goto {
        app.script.goto = Some((l, true));
    }
}

/// Whether an output line is the message of an exception (`NameError: name 'x' is not defined`).
fn is_exception(line: &str) -> bool {
    let head = line.split(':').next().unwrap_or("");
    !line.starts_with(' ')
        && line.contains(':')
        && (head.ends_with("Error") || head.ends_with("Exception") || head.ends_with("Interrupt"))
        && !head.contains(' ')
}

/// One output line, its references to the script as links. Returns the line a click asks for.
fn output_line(ui: &mut Ui, i: usize, line: &OutputLine, t: &Tokens) -> Option<usize> {
    let font = theme::mono(11.5);
    let base = if line.stderr && is_exception(&line.text) {
        t.error
    } else if line.stderr {
        t.text_dim
    } else {
        t.text
    };
    let mut job = egui::text::LayoutJob::default();
    let mut at = 0;
    let fmt = |color: Color32, link: bool| egui::text::TextFormat {
        font_id: font.clone(),
        color,
        underline: if link { Stroke::new(1.0, color) } else { Stroke::NONE },
        ..Default::default()
    };
    let text = if line.text.is_empty() { " " } else { line.text.as_str() };
    for (span, _) in &line.refs {
        if span.start < at || span.end > text.len() {
            continue;
        }
        job.append(text.get(at..span.start).unwrap_or(""), 0.0, fmt(base, false));
        job.append(text.get(span.clone()).unwrap_or(""), 0.0, fmt(t.accent, true));
        at = span.end;
    }
    job.append(text.get(at..).unwrap_or(""), 0.0, fmt(base, false));
    job.wrap.max_width = f32::INFINITY;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    let mut clicked = None;
    for (k, (span, target)) in line.refs.iter().enumerate() {
        let (Some(a), Some(b)) = (text.get(..span.start), text.get(..span.end)) else { continue };
        let (ca, cb) = (a.chars().count(), b.chars().count());
        let ra = galley.pos_from_cursor(egui::text::CCursor::new(ca));
        let rb = galley.pos_from_cursor(egui::text::CCursor::new(cb));
        let link = Rect::from_min_max(ra.min, egui::pos2(rb.max.x, ra.max.y)).translate(rect.min.to_vec2());
        let resp = ui.interact(link, ui.id().with(("script-ref", i, k)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.on_hover_text(crate::i18n::fmt(tl!("Go to line {line}"), &[("line", &target.to_string())])).clicked() {
            clicked = Some(*target);
        }
    }
    ui.painter().galley(rect.min, galley, base);
    clicked
}

/// A small turning arc (the script is running).
fn spinner(ui: &Ui, center: egui::Pos2, color: Color32) {
    let time = ui.input(|i| i.time);
    let start = (time * 5.0) % std::f64::consts::TAU;
    let points: Vec<egui::Pos2> = (0..=16)
        .map(|k| {
            let a = start + f64::from(k) / 16.0 * 4.5;
            center + 5.0 * vec2(a.cos() as f32, a.sin() as f32)
        })
        .collect();
    ui.painter().add(egui::Shape::line(points, Stroke::new(1.6, color)));
    ui.ctx().request_repaint();
}

/// The Script panel's ≡ menu.
pub fn menu(app: &mut JonzierApp, ui: &mut Ui) {
    let running = app.script.running();
    let items: [(&str, &str, bool, bool); 7] = [
        ("New Script", "script.new", true, false),
        ("Open Script…", "script.open", app.services.pick_open.is_some(), false),
        ("Save Script", "script.save", true, false),
        ("Run Script", "script.run", app.services.run_script.is_some() && !running, false),
        ("Stop Script", "script.stop", running, false),
        ("Live Run", "script.live", true, app.ui.script.live),
        ("Clear Output", "script.clearOutput", !app.script.output.is_empty(), false),
    ];
    for (label, id, enabled, checked) in items {
        if widgets::menu_item(ui, label, enabled, checked) {
            crate::menus::invoke(app, id, json!({}));
            ui.close();
        }
    }
    ui.separator();
    if widgets::menu_item_name(ui, tl!("Script Preferences…"), true, false) {
        crate::prefs_dialog::open(app, Some("Performance & Storage"));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};

    use jonzier_engine::Session;
    use serde_json::json;

    use super::*;
    use crate::Services;

    /// An app whose script runner records the jobs and hands the test the event sender.
    type Jobs = Arc<Mutex<Vec<ScriptJob>>>;
    type EventSender = Arc<Mutex<Option<std::sync::mpsc::Sender<ScriptEvent>>>>;

    fn app_with_runner() -> (JonzierApp, Jobs, EventSender) {
        let jobs = Arc::new(Mutex::new(vec![]));
        let sender = Arc::new(Mutex::new(None));
        let (j, s) = (jobs.clone(), sender.clone());
        let services = Services {
            run_script: Some(Box::new(move |job: &ScriptJob| {
                j.lock().unwrap().push(job.clone());
                let (tx, rx) = channel();
                *s.lock().unwrap() = Some(tx);
                Ok(ScriptRun { path: job.path.clone().unwrap_or_else(|| "/tmp/jz-run/untitled.py".into()), events: rx, stop: Box::new(|| {}) })
            })),
            start_control: Some(Box::new(|| {
                let (_tx, rx) = channel();
                Ok((54321, rx))
            })),
            ..Default::default()
        };
        (JonzierApp::new(Session::new(), services), jobs, sender)
    }

    #[test]
    fn running_starts_the_control_server_once_and_streams_output() {
        let (mut app, jobs, sender) = app_with_runner();
        assert_eq!(app.control_port, None);
        let r = app.run("script.run", json!({})).unwrap();
        assert_eq!(r["port"], 54321);
        assert_eq!(app.control_port, Some(54321), "the port is remembered");
        {
            let jobs = jobs.lock().unwrap();
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0].port, 54321);
            assert_eq!(jobs[0].python, "python3");
            assert_eq!(jobs[0].text, STARTER);
            assert!(!jobs[0].saved, "an unsaved script runs from a copy");
        }
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Stdout("wrote oscillation (0.4s)".into())).unwrap();
        tx.send(ScriptEvent::Stderr("Traceback (most recent call last):".into())).unwrap();
        tx.send(ScriptEvent::Stderr("  File \"/tmp/jz-run/untitled.py\", line 7, in <module>".into())).unwrap();
        tx.send(ScriptEvent::Stderr("NameError: name 'x' is not defined".into())).unwrap();
        tx.send(ScriptEvent::Exit(Some(1))).unwrap();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        assert!(!app.script.running());
        assert!(matches!(app.script.status, Status::Done { code: Some(1), .. }));
        assert_eq!(app.script.output.len(), 4);
        assert_eq!(app.script.output[2].refs.iter().map(|r| r.1).collect::<Vec<_>>(), [7]);
        assert_eq!(app.script.markers(), [Marker { line: 7, error: true }]);
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!((st["state"].as_str(), st["exitCode"].as_i64()), (Some("failed"), Some(1)));
        // A second run reuses the server.
        app.run("script.run", json!({})).unwrap();
        assert_eq!(jobs.lock().unwrap().len(), 2);
        assert_eq!(jobs.lock().unwrap()[1].port, 54321);
        assert!(app.script.output.is_empty(), "a run starts with a clear console");
        app.run("script.stop", json!({})).unwrap();
        assert_eq!(app.script.status, Status::Stopped);
    }

    #[test]
    fn without_a_runner_scripts_run_in_the_desktop_app() {
        let mut app = JonzierApp::new(Session::new(), Services::default());
        let e = app.run("script.run", json!({})).unwrap_err();
        assert!(e.contains("desktop app"), "{e}");
        assert!(!crate::menus::enabled(&app, "script.run"));
    }

    #[test]
    fn open_save_new_and_unsaved_changes() {
        let dir = std::env::temp_dir().join(format!("jz-script-cmds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("fig.py");
        std::fs::write(&file, "print('hi')\r\n").unwrap();
        let mut app = JonzierApp::new(
            Session::new(),
            Services {
                read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))),
                write: Some(Box::new(|p: &str, b: &[u8]| std::fs::write(p, b).map_err(|e| e.to_string()))),
                ..Default::default()
            },
        );
        let path = file.to_string_lossy().to_string();
        app.run("script.open", json!({"path": path})).unwrap();
        assert_eq!(app.ui.script.text, "print('hi')\n");
        assert_eq!((app.ui.script.name().as_str(), app.ui.script.dirty), ("fig.py", false));
        assert!(panel_shown(&app), "opening a script shows its panel");
        app.run("script.setText", json!({"text": "print('changed')\n"})).unwrap();
        assert!(app.ui.script.dirty);
        // New asks first, then discards.
        let r = app.run("script.new", json!({})).unwrap();
        assert!(r["confirm"].is_string() && app.script.confirm == Some(Confirm::New));
        assert_eq!(app.ui.script.text, "print('changed')\n");
        app.run("script.save", json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "print('changed')\n");
        assert!(!app.ui.script.dirty);
        app.run("script.new", json!({})).unwrap();
        assert_eq!((app.ui.script.text.as_str(), app.ui.script.path.as_deref()), (BLANK, None));
        assert!(app.run("script.open", json!({"path": dir.join("missing.py").to_string_lossy()})).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn live_goto_and_bad_params() {
        let mut app = JonzierApp::new(Session::new(), Services::default());
        assert_eq!(app.run("script.live", json!({})).unwrap(), json!(true));
        assert_eq!(crate::menus::checked(&app, "script.live", &json!({})), Some(true));
        assert_eq!(app.run("script.live", json!({"on": false})).unwrap(), json!(false));
        assert!(app.run("script.live", json!({"on": "yes"})).is_err());
        assert_eq!(app.run("script.goto", json!({"line": 3})).unwrap()["line"], 3);
        assert_eq!(app.script.goto, Some((3, true)));
        assert!(panel_shown(&app));
        // Past the end: the last line.
        let last = STARTER.split('\n').count();
        assert_eq!(app.run("script.goto", json!({"line": 10_000})).unwrap()["line"], last);
        assert!(app.run("script.goto", json!({"line": 0})).is_err());
        assert!(app.run("script.goto", json!({})).is_err());
        assert!(app.run("script.setText", json!({"text": 5})).is_err());
    }

    #[test]
    fn live_runs_after_typing_pauses() {
        let (mut app, jobs, _) = app_with_runner();
        app.run("script.live", json!({"on": true})).unwrap();
        app.run("script.setText", json!({"text": "print(1)\n"})).unwrap();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        assert!(jobs.lock().unwrap().is_empty(), "not while typing");
        app.script.edited_at = Some(crate::now_ms() - LIVE_DELAY_MS - 1.0);
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 1, "after the pause");
        assert_eq!(jobs.lock().unwrap()[0].text, "print(1)\n");
    }

    #[test]
    fn the_script_state_survives_a_restart() {
        let mut app = JonzierApp::new(Session::new(), Services::default());
        app.run("script.setText", json!({"text": "x = 1\n"})).unwrap();
        app.run("script.live", json!({"on": true})).unwrap();
        app.ui.script.output_height = 222.0;
        let saved: crate::UiState = serde_json::from_slice(&serde_json::to_vec(&app.ui).unwrap()).unwrap();
        let saved = saved.sanitized();
        assert_eq!((saved.script.text.as_str(), saved.script.live, saved.script.output_height), ("x = 1\n", true, 222.0));
        // Older preferences get the starter script.
        let old: crate::UiState = serde_json::from_str("{}").unwrap();
        assert_eq!(old.script.text, STARTER);
    }

    /// The texts a frame painted.
    fn painted_texts(out: &egui::FullOutput) -> Vec<String> {
        fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = vec![];
        for c in &out.shapes {
            walk(&c.shape, &mut texts);
        }
        texts
    }

    fn frame(app: &mut JonzierApp, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> egui::FullOutput {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0));
        let input = egui::RawInput { time: Some(time), events, screen_rect: Some(screen), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| crate::dock::show(app, ui));
        out.textures_delta.clear();
        out
    }

    #[test]
    fn the_script_tab_shows_the_editor_with_line_numbers() {
        let mut app = JonzierApp::new(Session::new(), Services::default());
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        assert_eq!(app.ui.dock_tab, DockTab::Script);
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        let mut out = frame(&mut app, &ctx, 0.0, vec![]);
        for k in 1..4 {
            out = frame(&mut app, &ctx, f64::from(k) * 0.1, vec![]);
        }
        let texts = painted_texts(&out);
        assert!(texts.iter().any(|t| t.contains("def draw():") && t.contains("jz.single(")), "the code is shown");
        let lines = STARTER.split('\n').count();
        for n in 1..=lines.min(20) {
            assert!(texts.iter().any(|t| *t == n.to_string()), "line number {n} in {texts:?}");
        }
        for label in ["untitled.py", "Run", "Live", "Output"] {
            assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
        }
        // The hint in the console: scripts need the desktop app here (no runner).
        assert!(texts.iter().any(|t| t.contains("desktop app")), "{texts:?}");
    }

    #[test]
    fn editing_keys_reach_the_text() {
        let mut app = JonzierApp::new(Session::new(), Services::default());
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        app.run("script.setText", json!({"text": "def f():"})).unwrap();
        app.ui.script.dirty = false;
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, true);
        frame(&mut app, &ctx, 0.0, vec![]);
        // The cursor at the end of the line (script.goto focuses the editor).
        app.run("script.goto", json!({"line": 1})).unwrap();
        frame(&mut app, &ctx, 0.1, vec![]);
        let id = ctx.memory(|m| m.focused()).expect("the editor has the keyboard");
        let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(8))));
        st.store(&ctx, id);
        let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        frame(&mut app, &ctx, 0.2, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert_eq!(app.ui.script.text, "def f():\n    ", "Enter opens the block");
        assert!(app.ui.script.dirty);
        frame(&mut app, &ctx, 0.3, vec![egui::Event::Text("pass".into())]);
        frame(&mut app, &ctx, 0.4, vec![key(egui::Key::Slash, egui::Modifiers::COMMAND)]);
        assert_eq!(app.ui.script.text, "def f():\n    # pass");
        frame(&mut app, &ctx, 0.5, vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)]);
        assert_eq!(app.ui.script.text, "def f():\n# pass");
        // Tab at a cursor: spaces to the next stop of four.
        frame(&mut app, &ctx, 0.6, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
        assert_eq!(app.ui.script.text, "def f():\n# pass  ");
        // ⌘↩ runs (no runner here: the panel says where scripts run).
        frame(&mut app, &ctx, 0.7, vec![key(egui::Key::Enter, egui::Modifiers::COMMAND)]);
        assert!(matches!(&app.script.status, Status::Failed(e) if e.contains("desktop app")), "{:?}", app.script.status);
        assert!(app.script.focused);
    }

    #[test]
    fn exception_lines_are_recognised() {
        assert!(is_exception("NameError: name 'x' is not defined"));
        assert!(is_exception("jonzier.client.JonzierError: shape.x failed at a.py:3: bad"));
        assert!(!is_exception("  File \"a.py\", line 3"));
        assert!(!is_exception("wrote fig (0.1s)"));
    }
}
