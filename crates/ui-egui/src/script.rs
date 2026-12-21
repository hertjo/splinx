//! The Script panel: a Python code editor for the figure-drawing package (`clients/python`) that
//! runs the script against this app, so the figure appears in place.
//!
//! The desktop host runs scripts ([`crate::Services::run_script`]): it starts `python3` with
//! `SPLINX_PORT` set to the app's control port (started on demand, localhost only) and
//! `SPLINX_LIVE=1`, which makes the package draw into a document of the app named after the
//! figure, replacing its contents on every run. Output streams back line by line; references to
//! the script in it (tracebacks, drawing errors, layout reports, see [`crate::script_output`])
//! are links that put the editor on that line, and the gutter marks them.
//!
//! Commands (`UI_COMMANDS`): `script.new`, `script.open`, `script.save`, `script.run`,
//! `script.stop`, `script.live`, `script.goto`, `script.setText`, `script.clearOutput`,
//! `script.status`, `script.showChanges`, `script.compare` (what a run changed:
//! [`crate::script_changes`]).

use std::ops::Range;
use std::sync::mpsc::Receiver;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, Ui, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::code_editor::{self, Marker};
use crate::script_output;
use crate::script_privacy;
use crate::state::DockTab;
use crate::theme::{self, Tokens};
use crate::{ControlRequest, SplinxApp, icons, widgets};

/// The script a first Script panel shows: a short figure to run and change.
pub const STARTER: &str = r##""""A damped oscillation, drawn into this window.

Change something and press Run (Cmd+Enter): the figure updates in place.
"""
import numpy as np
from splinx import draw as sx


def draw():
    t = np.linspace(0, 4 * np.pi, 400)
    envelope = np.exp(-t / 8)
    P = sx.Plot(42, 28, 250, 128, (0, 4 * np.pi), (-1.2, 1.2))
    ticks = ["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"]
    P.frame(xt=list(zip(np.arange(5) * np.pi, ticks)), yt="auto", xl="$t$", yl="$u$")
    P.area(t, -envelope, envelope, "#B9C3F7", 35)
    P.line(t, envelope * np.cos(2 * t), "#3B5BDB", 1.4)
    P.line(t, envelope, "#1B2A4A", 0.7, dash=[2.5, 2])
    P.text(r"$u = e^{-t/8}\cos 2t$", 2.3 * np.pi, 0.95, 7.5, "#3B5BDB")


sx.single("oscillation", 320, 190, draw)
"##;

/// What New starts from.
pub const BLANK: &str = "import numpy as np\nfrom splinx import draw as sx\n\n\ndef draw():\n    pass\n\n\nsx.single(\"figure\", 320, 200, draw)\n";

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
    /// Keep the canvas's highlights of what the last run changed until the next run
    /// (`script.showChanges`) instead of fading them out.
    pub show_changes: bool,
    /// The values the Parameters strip set, per script ([`crate::script_params::script_key`]):
    /// passed to its runs in `SPLINX_PARAMS`.
    pub params: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Value>>,
    /// The Parameters strip is open.
    pub params_open: bool,
    /// The Timeline strip's playback speed (1: real time).
    pub timeline_speed: f64,
    /// The editor wraps long lines (`script.wrap`); off, they run on and the editor scrolls sideways.
    pub wrap: bool,
}

impl Default for ScriptState {
    fn default() -> Self {
        Self {
            text: STARTER.to_string(),
            path: None,
            dirty: false,
            live: false,
            output_height: 170.0,
            output_open: true,
            show_changes: false,
            params: Default::default(),
            params_open: true,
            timeline_speed: 1.0,
            wrap: false,
        }
    }
}

impl ScriptState {
    /// The file name the panel shows.
    pub fn name(&self) -> String {
        self.path.as_deref().map_or_else(|| "untitled.py".to_string(), splinx_engine::cmd::fileio::file_name)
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
    /// The app's control port (`SPLINX_PORT`).
    pub port: u16,
    /// Preferences: the Python to run (`scriptPython`) and the package folder (`scriptPythonPath`).
    pub python: String,
    pub python_path: String,
    /// The interpreter found for `python` ([`crate::Services::find_python`]); none: the host
    /// decides from `python` alone.
    pub interpreter: Option<Interpreter>,
    /// The Parameters strip's values as a JSON object (`SPLINX_PARAMS`); none: nothing set.
    pub params: Option<String>,
    /// Export mode ([`crate::script_export`]): the export as JSON (`SPLINX_EXPORT`); the script then
    /// runs headless (no `SPLINX_PORT` / `SPLINX_LIVE`).
    pub export: Option<String>,
    /// Quick preview for this run only (`SPLINX_QUICK`, e.g. `1`): every few frames recorded, rasters
    /// at reduced resolution; none: as the app's environment says.
    pub quick: Option<String>,
    /// The pronunciations in force (`SPLINX_LEXICON`, a JSON list: the document's, then the global ones), so
    /// `sx.voiceover` reads words as the Narration panel does; none: no entries.
    pub lexicon: Option<String>,
}

/// What runs a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Interpreter {
    /// This Python (a path, or a command name on the PATH).
    Python(String),
    /// uv (this program) runs it with numpy and Pillow it provides itself
    /// (`uv run --no-project --with numpy --with pillow python …`).
    Uv(String),
}

/// The Python the Script panel runs scripts with, as the host found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PythonInfo {
    pub interpreter: Interpreter,
    /// What the panel calls it: `~/.cache/splinx-venv`, `/opt/homebrew/bin/python3`, `uv`.
    pub label: String,
    /// numpy and Pillow import with it (uv provides them).
    pub ready: bool,
    /// Why this one: `$SPLINX_PYTHON`, `preference`, `virtualenv`, `auto`, `fallback`.
    pub source: String,
    /// uv, when it is installed (the panel offers to run scripts with it).
    pub uv: Option<String>,
}

impl PythonInfo {
    /// `~/.cache/splinx-venv (numpy ✓)`.
    pub fn describe(&self) -> String {
        match &self.interpreter {
            Interpreter::Uv(_) => format!("{} ({})", self.label, tl!("numpy and Pillow on demand")),
            Interpreter::Python(_) => format!("{} (numpy {})", self.label, if self.ready { "✓" } else { "✗" }),
        }
    }

    /// The command that installs `package` for this Python (none for uv, which has no
    /// environment of its own to install into).
    pub fn install_command(&self, package: &str) -> Option<String> {
        match &self.interpreter {
            Interpreter::Python(p) => Some(format!("{} -m pip install {package}", script_output::shell_word(p))),
            Interpreter::Uv(_) => None,
        }
    }
}

/// Whether the `scriptPython` preference asks the host to find a Python (empty, or `python3`, the
/// default of earlier versions).
pub fn python_is_auto(pref: &str) -> bool {
    matches!(pref.trim(), "" | "python3")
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
/// Finds the Python for a `scriptPython` preference off the UI thread (the desktop host): the
/// answer arrives on the receiver.
pub type FindPythonFn = Box<dyn FnMut(&str) -> Receiver<PythonInfo>>;
/// How the host runs Python code the way it runs scripts ([`crate::Services::python_command`]):
/// the program, the arguments before the code (`uv run … python` in uv mode) and the environment
/// it adds (the package on `PYTHONPATH`, the extended `PATH`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PythonCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Says how a script's Python runs (the desktop host).
pub type PythonCommandFn = Box<dyn Fn(&ScriptJob) -> PythonCommand>;
/// Starts the control server on a free localhost port: the port and the requests it receives.
pub type StartControlFn = Box<dyn FnMut() -> Result<(u16, Receiver<ControlRequest>), String>>;

/// Where the last run is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    /// Run asked for while the Python to run it with is still being looked for.
    FindingPython,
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
    CloseTab,
    Open(Option<String>),
    /// File › Scripts › Other Script…: open the file, then run it.
    RunFile(Option<String>),
}

/// The Script panel's state that isn't saved: the running script and its output.
#[derive(Default)]
pub struct Runtime {
    run: Option<ScriptRun>,
    /// The file the last run ran (references to it are references to the editor's text).
    pub ran: Option<String>,
    /// The text the last run ran (the Narration panel writes into a voiceover's call only while it still reads so).
    pub ran_text: Option<String>,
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
    /// The Python scripts run with, found for the preference `python_for` (cached until it changes).
    pub python: Option<PythonInfo>,
    pub python_for: Option<String>,
    /// The search under way ([`crate::Services::find_python`]).
    finding: Option<Receiver<PythonInfo>>,
    /// Run as soon as the search ends.
    run_when_found: bool,
    /// The next run is a quick preview (`script.run {quick: true}`): its `SPLINX_QUICK`.
    quick_next: Option<String>,
    /// The module the last run couldn't import (the output shows how to install it), and the
    /// Python that run used.
    pub missing: Option<script_output::MissingModule>,
    pub ran_with: Option<PythonInfo>,
    /// The protected folder macOS privacy kept the last run out of (the output says how to allow
    /// it, [`crate::script_privacy`]), and the one a failed `import splinx` most likely means.
    pub privacy: Option<&'static str>,
    privacy_suspect: Option<&'static str>,
    /// What the last run changed, for the canvas ([`crate::script_changes`]).
    pub changes: crate::script_changes::Changes,
    /// The parameters the script declared, and when the controls run it next ([`crate::script_params`]).
    pub params: crate::script_params::Params,
    /// The animation the last run recorded, for the timeline ([`crate::script_timeline`]).
    pub timeline: crate::script_timeline::Timeline,
    /// Runs started so far: the objects a run draws keep its number with their source line
    /// (`splinx_doc::Node::source`), so the panel only links the last run's objects to its lines.
    pub runs: u64,
    /// The editor's link to the selected object's line ([`crate::script_source`]).
    pub source: crate::script_source::SourceLinks,
    /// Exports of the timeline's animation ([`crate::script_export`]).
    pub export: crate::script_export::ExportState,
    /// Present mode: the timeline's slides full screen ([`crate::present`]).
    pub present: Option<crate::present::Present>,
}

impl Runtime {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// The run objects created now are drawn by: the running script's, 0 for requests from
    /// elsewhere (a script started outside the panel).
    pub fn source_run(&self) -> u64 {
        if self.running() { self.runs } else { 0 }
    }

    fn push(&mut self, text: &str, stderr: bool) {
        let mut text: String = text.chars().take(MAX_LINE_CHARS).collect();
        text.retain(|c| c != '\r');
        if let Some((copy, name)) = &self.alias
            && !copy.is_empty()
        {
            text = text.replace(copy.as_str(), name);
        }
        if stderr && let Some(m) = script_output::missing_module(&text) {
            if m.module.split('.').next() == Some("splinx") && self.privacy.is_none() {
                self.privacy = self.privacy_suspect;
            }
            self.missing = Some(m);
        }
        if PRIVACY_CHECKS && self.privacy.is_none() {
            self.privacy = script_privacy::from_output(&text, &script_privacy::home());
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
        if std::mem::take(&mut self.run_when_found) {
            self.status = Status::Stopped;
        }
    }

    /// A run waits for the Python search to end.
    pub fn waiting(&self) -> bool {
        self.run_when_found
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
pub fn panel_shown(app: &SplinxApp) -> bool {
    app.ui.dock
        && app.ui.screen_mode < 3
        && ((!app.ui.dock_collapsed && app.ui.dock_tab == DockTab::Script) || app.ui.open_panel.as_deref() == Some("script"))
}

/// ⌘↩ runs the script only where the script is: its panel is showing or the editor has focus.
pub fn shortcut_active(app: &SplinxApp) -> bool {
    // ⌘↩ in the Agent panel's input sends the message instead.
    #[cfg(not(target_arch = "wasm32"))]
    if app.agent.focused {
        return false;
    }
    app.script.focused || panel_shown(app)
}

/// Whether Script commands are enabled (menus, the native menu bar's shortcuts).
pub fn enabled(app: &SplinxApp, id: &str) -> Option<bool> {
    Some(match id {
        "script.switch" | "script.closeTab" => app.ui.script_partner.is_some() && crate::script_tabs::available(app),
        "script.run" => app.services.run_script.is_some() && shortcut_active(app),
        "script.runFile" => app.services.run_script.is_some(),
        "script.stop" => app.script.running() || app.script.waiting(),
        "script.clearOutput" => !app.script.output.is_empty(),
        "script.compare" => app.script.changes.result.is_some(),
        "script.sourceOf" => crate::script_source::can_show(app),
        "script.export" | "script.export.dialog" => app.services.run_script.is_some() && app.script.timeline.doc.is_some(),
        "script.export.cancel" => app.script.export.job.is_some(),
        _ if id.starts_with("script.") => true,
        _ => return None,
    })
}

/// Show the Script panel.
fn show_panel(app: &mut SplinxApp) {
    if !panel_shown(app) {
        // An error here is only a bad panel name, which this isn't.
        let _ = app.run("window.panel", json!({"panel": "script"}));
    }
}

/// Run a `script.*` command; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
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
            app.script_tabs.doc = None;
            // A new script starts from its own defaults.
            app.ui.script.params.remove(&crate::script_params::script_key(&app.ui.script));
            app.script.params.declared.clear();
            app.script.timeline = Default::default();
            app.ui.script.dirty = false;
            app.script.output.clear();
            app.script.status = Status::Idle;
            app.script.goto = Some((1, false));
            show_panel(app);
            Ok(json!({"name": app.ui.script.name()}))
        }
        "script.tabs" => Ok(crate::script_tabs::status(app)),
        "script.switch" => {
            let Some(index) = p.get("index").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok()) else {
                return Some(Err("Pass a script tab index".into()));
            };
            crate::script_tabs::switch(app, index)
        }
        "script.open" if p.get("tab").and_then(Value::as_bool) == Some(true) => {
            let path = match pick_path(app, path) {
                Ok(Some(p)) => p,
                Ok(None) => return Some(Ok(Value::Null)),
                Err(e) => return Some(Err(e)),
            };
            let opened = crate::script_tabs::open(app, path);
            if opened.is_ok() {
                show_panel(app);
            }
            opened
        }
        "script.closeTab" => {
            if app.ui.script_partner.is_none() {
                return Some(Err("There is only one script tab".into()));
            }
            if app.ui.script.dirty && !discard {
                return Some(ask(app, Confirm::CloseTab));
            }
            app.script.confirm = None;
            crate::script_tabs::close(app)
        }
        "script.open" => {
            if app.ui.script.dirty && !discard {
                return Some(ask(app, Confirm::Open(path)));
            }
            app.script.confirm = None;
            open(app, path)
        }
        "script.runFile" => {
            if app.ui.script.dirty && !discard {
                return Some(ask(app, Confirm::RunFile(path)));
            }
            app.script.confirm = None;
            match open(app, path) {
                // the file dialog was cancelled: nothing opened, nothing runs
                Ok(Value::Null) => Ok(Value::Null),
                Ok(opened) => run(app).map(|ran| {
                    let mut out = opened;
                    if let (Some(o), Value::Object(r)) = (out.as_object_mut(), ran) {
                        o.extend(r);
                    }
                    out
                }),
                Err(e) => Err(e),
            }
        }
        "script.save" => save(app, path),
        "script.run" => {
            app.script.quick_next = match p.get("quick") {
                None | Some(Value::Null | Value::Bool(false)) => None,
                Some(Value::Bool(true)) => Some("1".into()),
                Some(v) => return Some(Err(format!("script.run: quick must be true or false, not {v}"))),
            };
            run(app)
        }
        "script.stop" => {
            let was = app.script.running() || app.script.waiting();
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
        "script.wrap" => match p.get("on") {
            None | Some(Value::Null) => {
                app.ui.script.wrap = !app.ui.script.wrap;
                Ok(json!(app.ui.script.wrap))
            }
            Some(Value::Bool(b)) => {
                app.ui.script.wrap = *b;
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
        "script.text" => {
            let s = &app.ui.script;
            Ok(json!({"text": s.text, "name": s.name(), "path": s.path, "dirty": s.dirty, "live": s.live, "lines": s.text.split('\n').count()}))
        }
        "script.python" => python_command_json(app),
        "script.sourceOf" => crate::script_source::command(app, p),
        "script.objectsOf" => crate::script_source::objects_command(app, p),
        "script.showChanges" | "script.compare" => return crate::script_changes::command(app, id, p),
        "script.params" | "script.param.set" | "script.param.reset" => return crate::script_params::command(app, id, p),
        "script.timeline.begin"
        | "script.timeline.frame"
        | "script.timeline.clear"
        | "script.timeline.end"
        | "script.timeline.seek"
        | "script.timeline.play"
        | "script.timeline.loop"
        | "script.timeline.speed" => return crate::script_timeline::command(app, id, p),
        "script.present" => crate::present::command(app, p),
        "script.timeline.sheet" => crate::script_review::sheet(app, p),
        "script.timeline.review" => crate::script_review::review(app, p),
        "script.export" | "script.export.status" | "script.export.cancel" | "script.export.dialog" => {
            return crate::script_export::command(app, id, p);
        }
        _ => return None,
    })
}

/// Unsaved changes: the panel asks before New or Open replaces them.
fn ask(app: &mut SplinxApp, what: Confirm) -> Result<Value, String> {
    app.script.confirm = Some(what);
    show_panel(app);
    Ok(json!({"confirm": format!("{} has unsaved changes: run again with discard: true, or save first", app.ui.script.name())}))
}

/// Replace the editor's text (an edit: Live runs it after the pause).
pub fn set_text(app: &mut SplinxApp, text: String) {
    if text != app.ui.script.text {
        app.ui.script.text = text;
        app.ui.script.dirty = true;
        app.script.edited_at = Some(crate::now_ms());
    }
}

fn pick_path(app: &mut SplinxApp, path: Option<String>) -> Result<Option<String>, String> {
    if let Some(path) = path {
        return Ok(Some(path));
    }
    let folder = app.ui.script.path.as_deref().and_then(|p| std::path::Path::new(p).parent()).map(|p| p.to_string_lossy().to_string());
    let pick = crate::FilePick { folder, filters: vec![("Python", &["py"])], ..Default::default() };
    let Some(pick_open) = app.services.pick_open.as_mut() else { return Err("no file dialog here: pass a path".into()) };
    Ok(pick_open(&pick))
}

pub(crate) fn read_text(app: &SplinxApp, path: &str) -> Result<String, String> {
    let Some(read) = app.services.read.as_ref() else { return Err("can't read files here".into()) };
    let bytes = read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{path} isn't UTF-8 text"))?;
    Ok(text.replace("\r\n", "\n"))
}

fn open(app: &mut SplinxApp, path: Option<String>) -> Result<Value, String> {
    let Some(path) = pick_path(app, path)? else { return Ok(Value::Null) };
    if crate::script_tabs::is_partner(app, &path) {
        return crate::script_tabs::switch(app, 1 - crate::script_tabs::active(app));
    }
    let text = read_text(app, &path)?;
    app.script.stop();
    app.script_tabs.doc = None;
    app.ui.script.text = text;
    app.ui.script.path = Some(path.clone());
    app.ui.script.dirty = false;
    app.script.output.clear();
    app.script.status = Status::Idle;
    app.script.edited_at = None;
    app.script.goto = Some((1, false));
    app.script.params.declared.clear();
    app.script.timeline = Default::default();
    show_panel(app);
    Ok(json!({"path": path, "lines": app.ui.script.text.split('\n').count()}))
}

fn save(app: &mut SplinxApp, path: Option<String>) -> Result<Value, String> {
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
    if crate::script_tabs::is_partner(app, &path) {
        return Err("That file is open in the other script tab.".into());
    }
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
pub fn run(app: &mut SplinxApp) -> Result<Value, String> {
    start(app, false)
}

/// Run it for the Parameters strip's new values (no outlines of what changed).
pub fn run_quiet(app: &mut SplinxApp) -> Result<Value, String> {
    start(app, true)
}

fn start(app: &mut SplinxApp, quiet: bool) -> Result<Value, String> {
    app.script.edited_at = None;
    // A quick preview is for the run asked for only (kept while the Python is looked for).
    let quick = app.script.quick_next.take();
    if app.services.run_script.is_none() {
        let msg = tl!("Scripts run in the desktop app.").to_string();
        app.script.status = Status::Failed(msg.clone());
        return Err(msg);
    }
    // The Python to run it with: a search under way (or due, the preference changed) ends first.
    if python_search_due(app) {
        start_python_search(app);
    }
    if app.script.finding.is_some() {
        app.script.stop();
        app.script.run_when_found = true;
        app.script.quick_next = quick;
        app.script.status = Status::FindingPython;
        return Ok(json!({"running": false, "findingPython": true}));
    }
    let port = match ensure_control(app) {
        Ok(p) => p,
        Err(e) => {
            app.script.status = Status::Failed(e.clone());
            return Err(e);
        }
    };
    app.script.stop();
    let mut job = job(app, port);
    job.quick = quick;
    let Some(start) = app.services.run_script.as_mut() else { return Err("no script runner".into()) };
    match start(&job) {
        Ok(run) => {
            app.script.runs += 1;
            app.script.output.clear();
            app.script.missing = None;
            (app.script.privacy, app.script.privacy_suspect) = privacy_precheck(&job);
            app.script.ran_with = app.script.python.clone();
            app.script.changes.start();
            // A copy in the temporary folder reads as the script's own name in the output.
            app.script.alias = (job.path.as_deref() != Some(run.path.as_str())).then(|| (run.path.clone(), app.ui.script.name()));
            app.script.ran = Some(run.path.clone());
            app.script.ran_text = Some(job.text.clone());
            app.script.status = Status::Running(crate::now_ms());
            crate::script_params::run_started(app, quiet);
            crate::script_timeline::run_started(app);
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

/// macOS guards the Desktop, Documents and Downloads folders per app ([`crate::script_privacy`]).
const PRIVACY_CHECKS: bool = cfg!(target_os = "macos");

/// Before a run: a protected folder the script or its package folder can't be read in, and the
/// protected folder the script, the package folder or the app lies in (what a failed
/// `import splinx` most likely means).
fn privacy_precheck(job: &ScriptJob) -> (Option<&'static str>, Option<&'static str>) {
    if !PRIVACY_CHECKS {
        return (None, None);
    }
    let home = script_privacy::home();
    let exe = std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let paths = [job.path.as_deref().unwrap_or(""), job.python_path.as_str()];
    let blocked = script_privacy::unreadable(paths, &home, script_privacy::probe);
    let suspect = paths.iter().chain([&exe.as_str()]).find_map(|p| script_privacy::protected_folder(p, &home));
    (blocked, suspect)
}

/// The editor's script as the host runs it, against control port `port`.
pub(crate) fn job(app: &SplinxApp, port: u16) -> ScriptJob {
    let s = &app.ui.script;
    ScriptJob {
        text: s.text.clone(),
        path: s.path.clone(),
        saved: s.path.is_some() && !s.dirty,
        port,
        python: app.session.prefs.script_python.clone(),
        python_path: app.session.prefs.script_python_path.clone(),
        interpreter: app.script.python.as_ref().map(|p| p.interpreter.clone()),
        params: crate::script_params::env_json(app),
        export: None,
        quick: None,
        lexicon: crate::narration::script_lexicon(app),
    }
}

/// `script.python`: how this app's scripts run Python, for tools that run Python code of their own
/// the same way (the agent's API help).
fn python_command_json(app: &mut SplinxApp) -> Result<Value, String> {
    if python_search_due(app) {
        start_python_search(app);
    }
    let job = job(app, app.control_port.unwrap_or(0));
    let Some(command) = app.services.python_command.as_ref() else { return Err(tl!("Scripts run in the desktop app.").to_string()) };
    let c = command(&job);
    let env: serde_json::Map<String, Value> = c.env.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
    Ok(json!({
        "program": c.program,
        "args": c.args,
        "env": env,
        "python": app.script.python.as_ref().map(PythonInfo::describe),
        "findingPython": app.script.finding.is_some(),
    }))
}

/// Whether the Python for the current `scriptPython` preference still has to be looked for.
/// Whether the Python found is the one for the current `scriptPython` preference (found, and not being looked for
/// again).
pub(crate) fn python_is_current(app: &SplinxApp) -> bool {
    app.script.finding.is_none() && app.script.python_for.as_deref() == Some(app.session.prefs.script_python.as_str())
}

pub(crate) fn python_search_due(app: &SplinxApp) -> bool {
    app.services.find_python.is_some()
        && app.script.finding.is_none()
        && app.script.python_for.as_deref() != Some(app.session.prefs.script_python.as_str())
}

/// Look for the Python for the current preference (the host answers off the UI thread).
pub(crate) fn start_python_search(app: &mut SplinxApp) {
    let pref = app.session.prefs.script_python.clone();
    if let Some(find) = app.services.find_python.as_mut() {
        app.script.finding = Some(find(&pref));
        app.script.python_for = Some(pref);
    }
}

/// The control port scripts connect to: the one the app listens on, else a server started now on
/// a free localhost port.
pub(crate) fn ensure_control(app: &mut SplinxApp) -> Result<u16, String> {
    if let Some(port) = app.control_port {
        return Ok(port);
    }
    let Some(start) = app.services.start_control.as_mut() else { return Err("this app can't listen for scripts".into()) };
    let (port, rx) = start()?;
    app.control_port = Some(port);
    app.set_control(rx);
    Ok(port)
}

fn status_json(app: &SplinxApp) -> Value {
    let rt = &app.script;
    let (state, secs, code, error) = match &rt.status {
        Status::Idle => ("idle", None, None, None),
        Status::FindingPython => ("findingPython", None, None, None),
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
        "export": crate::script_export::status(app, None),
        "markers": rt.markers().iter().map(|m| json!({"line": m.line, "error": m.error})).collect::<Vec<_>>(),
        "python": rt.python.as_ref().map(|p| {
            let (kind, program) = match &p.interpreter {
                Interpreter::Python(x) => ("python", x),
                Interpreter::Uv(x) => ("uv", x),
            };
            json!({"kind": kind, "program": program, "label": p.label, "ready": p.ready, "source": p.source, "uv": p.uv})
        }),
        "findingPython": rt.finding.is_some(),
        "changes": crate::script_changes::status(app),
        "showChanges": app.ui.script.show_changes,
        "comparing": rt.changes.comparing(),
        "params": crate::script_params::status(app),
        "timeline": crate::script_timeline::status(app),
        "missingModule": rt.missing.as_ref().map(|m| json!({
            "module": m.module,
            "package": m.package,
            "command": rt.ran_with.as_ref().and_then(|p| p.install_command(&m.package)),
        })),
    })
}

/// Per frame: look for the Python to run scripts with (once, again when the preference changes),
/// take the running script's output, and run a Live script once typing pauses.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    crate::script_export::poll(app, ctx);
    let prefs_open = app.ui.dialog.as_ref().is_some_and(|d| d.kind == "preferences");
    if python_search_due(app) && (panel_shown(app) || prefs_open || app.script.run_when_found) {
        start_python_search(app);
    }
    if let Some(rx) = app.script.finding.as_ref() {
        let found = match rx.try_recv() {
            Ok(info) => Some(Some(info)),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            // The search gave up: the host's own default runs scripts.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
        };
        match found {
            Some(info) => {
                app.script.python = info;
                app.script.finding = None;
                if std::mem::take(&mut app.script.run_when_found) {
                    app.script.status = Status::Idle;
                    // A failure to start shows in the panel.
                    let _ = run(app);
                }
            }
            None => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        }
    }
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
                    crate::script_params::run_ended(app, code, secs);
                    // An animation's frames redraw the whole figure: no outlines of what changed.
                    let animated = crate::script_timeline::run_ended(app, code);
                    // A deck animation's script: its frames in the deck again ([`crate::deck`]).
                    crate::deck::edit::script_ended(app, code);
                    if code == Some(0) {
                        app.script_tabs.doc = app.script.timeline.doc.or_else(|| app.session.active().map(|doc| doc.uid));
                    }
                    if !app.script.params.quiet_run && !animated {
                        crate::script_changes::run_ended(app);
                    }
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
    crate::script_params::poll(app, ctx);
    crate::narration::poll(app, ctx);
    crate::script_timeline::poll(app, ctx);
    crate::video::poll(app, ctx);
    crate::present::poll(app, ctx);
    crate::script_source::poll(app);
    crate::script_tabs::follow(app);
}

// ---------------------------------------------------------------- the panel

/// The Script panel: toolbar, editor and output.
pub fn show(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let full = ui.available_rect_before_wrap();
    if full.height() < 40.0 || full.width() < 40.0 {
        return;
    }
    let full = crate::script_tabs::show(app, ui, full);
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
    // The Parameters strip sits on the output; at most ~40 % of what the editor would get.
    // The Timeline strip (an animation script) under it.
    let timeline_h = crate::script_timeline::height(app).min(((rest.height() - output_h) * 0.3).floor().max(0.0));
    let params_h = crate::script_params::height(app, ((rest.height() - output_h - timeline_h) * 0.4).floor());
    let editor = Rect::from_min_max(rest.min, egui::pos2(rest.right(), rest.bottom() - output_h - params_h - timeline_h));
    let params = Rect::from_min_max(egui::pos2(rest.left(), editor.bottom()), egui::pos2(rest.right(), editor.bottom() + params_h));
    let timeline = Rect::from_min_max(egui::pos2(rest.left(), params.bottom()), egui::pos2(rest.right(), params.bottom() + timeline_h));
    let output = Rect::from_min_max(egui::pos2(rest.left(), timeline.bottom()), rest.max);
    let markers = app.script.markers();
    let goto = app.script.goto.take();
    let editor_key = if crate::script_tabs::active(app) == 0 { "script-editor" } else { "script-editor-second" };
    let mut text = std::mem::take(&mut app.ui.script.text);
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(editor).id_salt(editor_key), |ui| {
            ui.set_clip_rect(editor.intersect(ui.clip_rect()));
            let decor = code_editor::Decor {
                linked: &app.script.source.linked,
                reveal: app.script.source.reveal.take(),
                counts: app.script.source.counts.as_ref().map(|c| &c.1),
                latex: false,
                note: None,
                wrap: app.ui.script.wrap,
            };
            code_editor::show(ui, "script", &mut text, &markers, goto, &decor)
        })
        .inner;
    app.ui.script.text = text;
    app.script.focused = r.focused;
    app.script.cursor = r.cursor;
    app.script.source.hovered = r.hovered_line;
    app.script.source.cursor = r.focused.then_some(r.cursor.0);
    if let Some(line) = r.count_clicked {
        crate::script_source::select_line(app, line);
    }
    if crate::script_source::after_panel(app) {
        ui.ctx().request_repaint();
    }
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
    if params_h > 0.0 {
        crate::script_params::show(app, ui, params);
    }
    if timeline_h > 0.0 {
        crate::script_timeline::show(app, ui, timeline);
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

fn toolbar(app: &mut SplinxApp, ui: &mut Ui, bar: Rect) {
    let t = Tokens::get(ui.ctx());
    ui.painter().rect_filled(bar, 0.0, t.panel);
    let mid = bar.center().y;
    // Right to left: Run (or Stop), Live, then the file buttons.
    let can_run = app.services.run_script.is_some();
    let run_w = 70.0;
    let run_rect = Rect::from_center_size(egui::pos2(bar.right() - 10.0 - run_w / 2.0, mid), vec2(run_w, 24.0));
    if app.script.running() || app.script.waiting() {
        if bar_button(ui, run_rect, tl!("Stop"), Some("stop"), false, true).on_hover_text(tl!("Stop the script")).clicked() {
            crate::menus::invoke(app, "script.stop", json!({}));
        }
    } else {
        let tip = if can_run {
            let python = match (&app.script.python, app.script.finding.is_some()) {
                (_, true) => format!("\n{}", tl!("Looking for Python…")),
                (Some(p), false) => format!("\n{} {}", tl!("Python:"), p.describe()),
                (None, false) => String::new(),
            };
            format!("{} ({}){python}", tl!("Run the script"), crate::menus::pretty_shortcut("Cmd+Enter"))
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
    // Changes: a pill like Live; its dots are the canvas's three highlight colours.
    let keep = app.ui.script.show_changes;
    let changes_w = 88.0;
    let changes_rect = Rect::from_center_size(egui::pos2(live_rect.left() - 6.0 - changes_w / 2.0, mid), vec2(changes_w, 24.0));
    let resp = ui.interact(changes_rect, ui.id().with("script-changes"), Sense::click());
    let fill = if keep {
        t.tool_active
    } else if resp.hovered() {
        t.hover
    } else {
        t.button
    };
    ui.painter().rect_filled(changes_rect, CornerRadius::same(12), fill);
    ui.painter().rect_stroke(
        changes_rect,
        CornerRadius::same(12),
        Stroke::new(1.0, if keep { t.accent } else { t.button_border }),
        egui::StrokeKind::Inside,
    );
    for (k, c) in [t.diff_added, t.diff_changed, t.diff_removed].into_iter().enumerate() {
        let p = egui::pos2(changes_rect.left() + 10.0 + k as f32 * 5.5, mid);
        if keep {
            ui.painter().circle_filled(p, 2.6, c);
        } else {
            ui.painter().circle_stroke(p, 2.2, Stroke::new(1.1, c));
        }
    }
    ui.painter().text(
        egui::pos2(changes_rect.left() + 29.0, mid),
        egui::Align2::LEFT_CENTER,
        tl!("Changes"),
        theme::semibold(12.0),
        if keep { t.text_strong } else { t.text },
    );
    if resp.on_hover_text(tl!("Keep what the last run changed outlined on the canvas until the next run")).clicked() {
        crate::menus::invoke(app, "script.showChanges", json!({}));
    }
    // Previous: hold to see the art as it was before the last run.
    let has = app.script.changes.result.is_some();
    let prev = Rect::from_center_size(egui::pos2(changes_rect.left() - 4.0 - 13.0, mid), vec2(26.0, 26.0));
    let resp = ui.interact(prev, ui.id().with("script-previous"), if has { Sense::click_and_drag() } else { Sense::hover() });
    let held = has && resp.is_pointer_button_down_on();
    if held != app.script.changes.held {
        app.script.changes.held = held;
        ui.ctx().request_repaint();
    }
    let on = held || (has && app.script.changes.compare);
    if on {
        ui.painter().rect_filled(prev, CornerRadius::same(6), t.tool_active);
    } else if resp.hovered() && has {
        ui.painter().rect_filled(prev, CornerRadius::same(6), t.hover);
    }
    icons::paint(
        ui,
        "history",
        prev.shrink(6.0),
        if !has {
            t.text_disabled
        } else if on || resp.hovered() {
            t.text_strong
        } else {
            t.icon
        },
    );
    resp.on_hover_text(if has { tl!("Hold to see the previous run") } else { tl!("Run the script twice to compare runs") });
    // New, Open, Save.
    let mut x = prev.left() - 8.0;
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
    icons::paint(ui, "sx-fx", Rect::from_center_size(egui::pos2(name_rect.left() + 7.0, mid), vec2(14.0, 14.0)), t.text_dim);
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

fn confirm_strip(app: &mut SplinxApp, ui: &mut Ui, strip: Rect) {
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
            Some(Confirm::CloseTab) => app.run("script.closeTab", json!({"discard": true})),
            Some(Confirm::New) => app.run("script.new", json!({"discard": true})),
            Some(Confirm::Open(path)) => app.run("script.open", json!({"discard": true, "path": path})),
            Some(Confirm::RunFile(path)) => app.run("script.runFile", json!({"discard": true, "path": path})),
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
fn status_text(app: &SplinxApp, t: &Tokens) -> (String, Color32) {
    match &app.script.status {
        Status::Idle => (app.script.python.as_ref().map(|p| format!("{} {}", tl!("Python:"), p.describe())).unwrap_or_default(), t.text_dim),
        Status::FindingPython => (tl!("Looking for Python…").to_string(), t.accent),
        Status::Running(since) => (format!("{} {:.1} s", tl!("Running…"), (crate::now_ms() - since) / 1000.0), t.accent),
        Status::Done { secs, code: Some(0) } => (crate::i18n::fmt(tl!("Finished in {secs} s"), &[("secs", &format!("{secs:.1}"))]), t.text_dim),
        Status::Done { code: Some(c), .. } => (crate::i18n::fmt(tl!("Failed (exit code {code})"), &[("code", &c.to_string())]), t.error),
        Status::Done { code: None, .. } => (tl!("Ended by a signal").to_string(), t.error),
        Status::Stopped => (tl!("Stopped").to_string(), t.text_dim),
        Status::Failed(e) => (e.clone(), t.error),
    }
}

fn output_console(app: &mut SplinxApp, ui: &mut Ui, rect: Rect) {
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
    let summary = matches!(app.script.status, Status::Done { .. }).then(|| app.script.changes.result.as_ref()).flatten();
    if let Some(r) = summary {
        // The run's time, then what it changed, the counts in the canvas's colours.
        let area = Rect::from_min_max(egui::pos2(toggle.right(), header.top()), egui::pos2(clear.left() - 6.0, header.bottom()));
        let font = egui::FontId::proportional(12.0);
        let fmt = |c: Color32| egui::text::TextFormat { font_id: font.clone(), color: c, ..Default::default() };
        let mut job = egui::text::LayoutJob::default();
        let secs = match app.script.status {
            Status::Done { secs, .. } => secs,
            _ => 0.0,
        };
        job.append(&format!("{secs:.1} s · "), 0.0, fmt(color));
        if r.changed + r.added + r.removed == 0 {
            job.append(tl!("No visual changes"), 0.0, fmt(t.text_dim));
        } else {
            for (k, (text, kind)) in r.parts().into_iter().enumerate() {
                if k > 0 {
                    job.append(" · ", 0.0, fmt(t.text_dim));
                }
                job.append(&text, 0.0, fmt(kind.map_or(t.text_dim, |k| crate::script_changes::color(&t, k))));
            }
        }
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let pos = egui::pos2(area.right() - galley.size().x, area.center().y - galley.size().y / 2.0);
        ui.painter().with_clip_rect(area).galley(pos, galley, t.text_dim);
    } else if !status.is_empty() {
        let area = Rect::from_min_max(egui::pos2(toggle.right(), header.top()), egui::pos2(clear.left() - 6.0, header.bottom()));
        if app.script.running() || app.script.waiting() {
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
    let mut hint = None;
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
                if let Some(folder) = app.script.privacy.filter(|_| !app.script.running()) {
                    ui.add_space(8.0);
                    hint = privacy_hint(ui, folder, &t);
                } else if let Some(m) = app.script.missing.as_ref().filter(|_| !app.script.running()) {
                    ui.add_space(8.0);
                    hint = missing_hint(ui, &missing_note(m, app.script.ran_with.as_ref(), &app.session.prefs.script_python), &t);
                }
            });
        });
    });
    if let Some(l) = goto {
        app.script.goto = Some((l, true));
    }
    match hint {
        Some(HintAction::Copy(cmd)) => {
            ui.ctx().copy_text(cmd);
            app.status(tl!("Copied the install command"));
        }
        Some(HintAction::UseUv) => {
            // Future runs too: the preference says uv.
            if let Err(e) = app.run("prefs.set", json!({"key": "scriptPython", "value": "uv"})) {
                app.status(e);
            } else {
                crate::prefs_dialog::snapshot(app);
                crate::menus::invoke(app, "script.run", json!({}));
            }
        }
        Some(HintAction::Choose(key)) => crate::menus::invoke(app, "edit.preferences", json!({"focus": key})),
        Some(HintAction::Open(url)) => app.open_url(url),
        None => {}
    }
}

/// A button of the missing-module note.
#[derive(Clone, Debug, PartialEq)]
enum HintAction {
    Copy(String),
    UseUv,
    /// Open Preferences at this preference.
    Choose(&'static str),
    /// Open this URL (a System Settings pane).
    Open(&'static str),
}

/// What the note under a failed import says and offers.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingNote {
    pub text: String,
    /// The install command (copied, never run).
    pub command: Option<String>,
    /// Offer to run scripts with uv (installed, and not what runs them already).
    pub uv: bool,
    /// The preference "Choose…" opens Preferences at, and the button's label.
    pub choose: (&'static str, &'static str),
}

/// The note for module `m` missing in `python` (`pref`: the `scriptPython` preference, for when
/// the Python wasn't looked for).
pub fn missing_note(m: &script_output::MissingModule, python: Option<&PythonInfo>, pref: &str) -> MissingNote {
    if m.module.split('.').next() == Some("splinx") {
        return MissingNote {
            text: crate::i18n::fmt(
                tl!("Python can't find the {module} package. Set the folder holding it in Preferences › Script Panel › Python Package Folder."),
                &[("module", "splinx")],
            ),
            command: None,
            uv: false,
            choose: ("scriptPythonPath", "Choose Folder…"),
        };
    }
    let uv_available = python.is_some_and(|p| p.uv.is_some());
    let fallback;
    let python = match python {
        Some(p) => p,
        None => {
            let program = if python_is_auto(pref) { "python3".to_string() } else { pref.trim().to_string() };
            fallback =
                PythonInfo { interpreter: Interpreter::Python(program.clone()), label: program, ready: false, source: String::new(), uv: None };
            &fallback
        }
    };
    if let Interpreter::Uv(_) = python.interpreter {
        return MissingNote {
            text: crate::i18n::fmt(
                tl!(
                    "The module {module} isn't one uv adds here (it adds numpy and Pillow). Choose a Python that has it in Preferences › Script Panel."
                ),
                &[("module", &m.module)],
            ),
            command: None,
            uv: false,
            choose: ("scriptPython", "Choose Python…"),
        };
    }
    let command = python.install_command(&m.package);
    let text = crate::i18n::fmt(
        tl!(
            "The module {module} isn't installed for {python}. Install it with `{command}` — or choose another Python in Preferences › Script Panel."
        ),
        &[("module", &m.module), ("python", &python.label), ("command", command.as_deref().unwrap_or(""))],
    );
    MissingNote { text, command, uv: uv_available, choose: ("scriptPython", "Choose Python…") }
}

/// The note under the output after a failed import: what is missing, how to install it, and
/// buttons. Returns the button clicked.
fn missing_hint(ui: &mut Ui, note: &MissingNote, t: &Tokens) -> Option<HintAction> {
    let mut action = None;
    egui::Frame::NONE
        .fill(t.accent.gamma_multiply(if t.dark { 0.16 } else { 0.08 }))
        .stroke(Stroke::new(1.0, t.accent.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 8 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui, "info", icon, t.accent);
                ui.vertical(|ui| {
                    // The command in code type, the rest as prose.
                    let mut job = egui::text::LayoutJob::default();
                    let prose = egui::text::TextFormat { font_id: egui::FontId::proportional(12.5), color: t.text_strong, ..Default::default() };
                    let code =
                        egui::text::TextFormat { font_id: theme::mono(11.5), color: t.text_strong, background: t.code_bg, ..Default::default() };
                    for (k, part) in note.text.split('`').enumerate() {
                        job.append(part, 0.0, if k % 2 == 1 { code.clone() } else { prose.clone() });
                    }
                    job.wrap.max_width = ui.available_width();
                    ui.label(job);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if let Some(cmd) = &note.command
                            && note_button(ui, tl!("Copy command"), true).on_hover_text(cmd.as_str()).clicked()
                        {
                            action = Some(HintAction::Copy(cmd.clone()));
                        }
                        if note.uv
                            && note_button(ui, tl!("Use uv"), false)
                                .on_hover_text(tl!("Run scripts with uv from now on: it provides numpy and Pillow itself"))
                                .clicked()
                        {
                            action = Some(HintAction::UseUv);
                        }
                        if note_button(ui, tl!(note.choose.1), false).clicked() {
                            action = Some(HintAction::Choose(note.choose.0));
                        }
                    });
                });
            });
        });
    action
}

/// The privacy note's text for protected folder `folder` ("Desktop", …).
pub fn privacy_text(folder: &str) -> String {
    crate::i18n::fmt(
        tl!(
            "macOS privacy settings keep Splinx out of your {folder} folder, so the script couldn't read its files there. To allow it, open System Settings › Privacy & Security › Files and Folders (or Full Disk Access), turn on Splinx, then restart Splinx."
        ),
        &[("folder", folder)],
    )
}

/// The note under the output after macOS privacy blocked the run: what happened, how to allow
/// it, and buttons that open the System Settings panes. Returns the button clicked.
fn privacy_hint(ui: &mut Ui, folder: &str, t: &Tokens) -> Option<HintAction> {
    let mut action = None;
    egui::Frame::NONE
        .fill(t.accent.gamma_multiply(if t.dark { 0.16 } else { 0.08 }))
        .stroke(Stroke::new(1.0, t.accent.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 8 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui, "info", icon, t.accent);
                ui.vertical(|ui| {
                    let mut job = egui::text::LayoutJob::single_section(
                        privacy_text(folder),
                        egui::text::TextFormat { font_id: egui::FontId::proportional(12.5), color: t.text_strong, ..Default::default() },
                    );
                    job.wrap.max_width = ui.available_width();
                    ui.label(job);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if note_button(ui, tl!("Open Files and Folders"), true).clicked() {
                            action = Some(HintAction::Open(script_privacy::FILES_AND_FOLDERS_URL));
                        }
                        if note_button(ui, tl!("Full Disk Access"), false).clicked() {
                            action = Some(HintAction::Open(script_privacy::FULL_DISK_ACCESS_URL));
                        }
                    });
                });
            });
        });
    action
}

/// A compact button of the missing-module note.
fn note_button(ui: &mut Ui, label: &str, primary: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let fg = if primary { Color32::WHITE } else { t.text_strong };
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(12.0), fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 22.0), Sense::click());
    let fill = match (primary, resp.hovered()) {
        (true, true) => t.accent,
        (true, false) => t.accent_strong,
        (false, true) => t.hover,
        (false, false) => t.button,
    };
    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    if !primary {
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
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
pub fn menu(app: &mut SplinxApp, ui: &mut Ui) {
    let running = app.script.running() || app.script.waiting();
    let has_params = app.ui.script.params.get(&crate::script_params::script_key(&app.ui.script)).is_some_and(|m| !m.is_empty());
    let paired = app.ui.script_partner.is_some();
    let tab_item = if paired { "Close Script Tab" } else { "Open in Second Tab…" };
    let tab_enabled = crate::script_tabs::available(app) && (paired || app.services.pick_open.is_some());
    if widgets::menu_item(ui, tab_item, tab_enabled, false) {
        if paired {
            crate::menus::invoke(app, "script.closeTab", json!({}));
        } else {
            crate::menus::invoke(app, "script.open", json!({"tab":true}));
        }
        ui.close();
    }
    let items: [(&str, &str, bool, bool); 11] = [
        ("New Script", "script.new", true, false),
        ("Open Script…", "script.open", app.services.pick_open.is_some(), false),
        ("Save Script", "script.save", true, false),
        ("Run Script", "script.run", app.services.run_script.is_some() && !running, false),
        ("Stop Script", "script.stop", running, false),
        ("Live Run", "script.live", true, app.ui.script.live),
        ("Wrap Long Lines", "script.wrap", true, app.ui.script.wrap),
        ("Show Changes", "script.showChanges", true, app.ui.script.show_changes),
        ("Compare with Previous Run", "script.compare", app.script.changes.result.is_some(), app.script.changes.compare),
        ("Clear Output", "script.clearOutput", !app.script.output.is_empty(), false),
        ("Reset Script Parameters", "script.param.reset", has_params, false),
    ];
    for (label, id, enabled, checked) in items {
        if widgets::menu_item(ui, label, enabled, checked) {
            crate::menus::invoke(app, id, json!({}));
            ui.close();
        }
    }
    ui.separator();
    if widgets::menu_item_name(ui, tl!("Script Preferences…"), true, false) {
        crate::menus::invoke(app, "edit.preferences", json!({"focus": "scriptPython"}));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};

    use serde_json::json;
    use splinx_engine::Session;

    use super::*;
    use crate::Services;

    /// An app whose script runner records the jobs and hands the test the event sender.
    type Jobs = Arc<Mutex<Vec<ScriptJob>>>;
    type EventSender = Arc<Mutex<Option<std::sync::mpsc::Sender<ScriptEvent>>>>;

    fn app_with_runner() -> (SplinxApp, Jobs, EventSender) {
        let jobs = Arc::new(Mutex::new(vec![]));
        let sender = Arc::new(Mutex::new(None));
        let (j, s) = (jobs.clone(), sender.clone());
        let services = Services {
            run_script: Some(Box::new(move |job: &ScriptJob| {
                j.lock().unwrap().push(job.clone());
                let (tx, rx) = channel();
                *s.lock().unwrap() = Some(tx);
                Ok(ScriptRun { path: job.path.clone().unwrap_or_else(|| "/tmp/sx-run/untitled.py".into()), events: rx, stop: Box::new(|| {}) })
            })),
            start_control: Some(Box::new(|| {
                let (_tx, rx) = channel();
                Ok((54321, rx))
            })),
            ..Default::default()
        };
        (SplinxApp::new(Session::new(), services), jobs, sender)
    }

    #[test]
    fn other_script_opens_a_file_and_runs_it_asking_first_over_unsaved_changes() {
        let dir = splinx_testkit::temp_dir("script-runfile");
        let file = dir.join("other.py");
        std::fs::write(&file, "import splinx\nprint('other')\n").unwrap();
        let path = file.to_string_lossy().to_string();
        let (mut app, jobs, _sender) = app_with_runner();
        app.services.read = Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string())));
        // in the File › Scripts menu, with its shortcut
        let entry = crate::menus::menu_entries(&app).into_iter().find(|e| e.label == "Other Script…").expect("menu item");
        assert_eq!((entry.path.as_slice(), entry.command.as_deref()), (&["File".to_string(), "Scripts".to_string()][..], Some("script.runFile")));
        assert!(entry.enabled && !entry.shortcut.is_empty());
        // unsaved changes: it asks, and nothing runs
        app.run("script.setText", json!({"text": "print('mine')\n"})).unwrap();
        let r = app.run("script.runFile", json!({"path": path})).unwrap();
        assert!(r["confirm"].is_string() && app.script.confirm == Some(Confirm::RunFile(Some(path.clone()))));
        assert!(jobs.lock().unwrap().is_empty());
        // discarded: the file is in the panel and runs
        let r = app.run("script.runFile", json!({"path": path, "discard": true})).unwrap();
        assert_eq!((r["path"].as_str(), r["lines"].as_u64(), r["port"].as_u64()), (Some(path.as_str()), Some(3), Some(54321)));
        assert_eq!(app.ui.script.path.as_deref(), Some(path.as_str()));
        assert!(panel_shown(&app));
        {
            let jobs = jobs.lock().unwrap();
            assert_eq!((jobs.len(), jobs[0].text.as_str()), (1, "import splinx\nprint('other')\n"));
        }
        // a missing file runs nothing
        assert!(app.run("script.runFile", json!({"path": dir.join("missing.py").to_string_lossy()})).is_err());
        assert_eq!(jobs.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_quick_run_is_for_that_run_only() {
        let (mut app, jobs, _sender) = app_with_runner();
        app.run("script.run", json!({"quick": true})).unwrap();
        app.run("script.run", json!({})).unwrap();
        app.run("script.run", json!({"quick": false})).unwrap();
        let quick: Vec<Option<String>> = jobs.lock().unwrap().iter().map(|j| j.quick.clone()).collect();
        assert_eq!(quick, [Some("1".to_string()), None, None]);
        assert!(app.run("script.run", json!({"quick": "yes"})).is_err());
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
            assert_eq!(jobs[0].python, "", "Auto");
            assert_eq!(jobs[0].text, STARTER);
            assert!(!jobs[0].saved, "an unsaved script runs from a copy");
        }
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Stdout("wrote oscillation (0.4s)".into())).unwrap();
        tx.send(ScriptEvent::Stderr("Traceback (most recent call last):".into())).unwrap();
        tx.send(ScriptEvent::Stderr("  File \"/tmp/sx-run/untitled.py\", line 7, in <module>".into())).unwrap();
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
        let mut app = SplinxApp::new(Session::new(), Services::default());
        let e = app.run("script.run", json!({})).unwrap_err();
        assert!(e.contains("desktop app"), "{e}");
        assert!(!crate::menus::enabled(&app, "script.run"));
    }

    #[test]
    fn open_save_new_and_unsaved_changes() {
        let dir = splinx_testkit::temp_dir("script-cmds");
        let file = dir.join("fig.py");
        std::fs::write(&file, "print('hi')\r\n").unwrap();
        let mut app = SplinxApp::new(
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
        let mut app = SplinxApp::new(Session::new(), Services::default());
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
        let mut app = SplinxApp::new(Session::new(), Services::default());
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

    fn frame(app: &mut SplinxApp, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> egui::FullOutput {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0));
        let input = egui::RawInput { time: Some(time), events, screen_rect: Some(screen), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| crate::dock::show(app, ui));
        out.textures_delta.clear();
        out
    }

    #[test]
    fn the_script_tab_shows_the_editor_with_line_numbers() {
        let mut app = SplinxApp::new(Session::new(), Services::default());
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
        assert!(texts.iter().any(|t| t.contains("def draw():") && t.contains("sx.single(")), "the code is shown");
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
        let mut app = SplinxApp::new(Session::new(), Services::default());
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

    /// A Python search the test answers: the preferences it was asked for, and the sender.
    type Searches = Arc<Mutex<Vec<(String, std::sync::mpsc::Sender<PythonInfo>)>>>;

    fn with_finder(app: &mut SplinxApp) -> Searches {
        let searches: Searches = Arc::new(Mutex::new(vec![]));
        let s = searches.clone();
        app.services.find_python = Some(Box::new(move |pref: &str| {
            let (tx, rx) = channel();
            s.lock().unwrap().push((pref.to_string(), tx));
            rx
        }));
        searches
    }

    fn venv(uv: bool) -> PythonInfo {
        PythonInfo {
            interpreter: Interpreter::Python("/Users/me/.cache/splinx-venv/bin/python3".into()),
            label: "~/.cache/splinx-venv".into(),
            ready: true,
            source: "auto".into(),
            uv: uv.then(|| "/opt/homebrew/bin/uv".to_string()),
        }
    }

    #[test]
    fn a_run_waits_for_the_python_search_and_uses_what_it_found() {
        let (mut app, jobs, _) = app_with_runner();
        let searches = with_finder(&mut app);
        let ctx = egui::Context::default();
        // Nothing looks for Python while nothing needs it.
        poll(&mut app, &ctx);
        assert!(searches.lock().unwrap().is_empty());
        let r = app.run("script.run", json!({})).unwrap();
        assert_eq!(r["findingPython"], true);
        assert_eq!(app.script.status, Status::FindingPython);
        assert!(jobs.lock().unwrap().is_empty(), "not before the search ends");
        assert!(crate::menus::enabled(&app, "script.stop"), "a waiting run can be stopped");
        assert_eq!(app.run("script.status", json!({})).unwrap()["state"], "findingPython");
        let tx = searches.lock().unwrap()[0].1.clone();
        assert_eq!(searches.lock().unwrap()[0].0, "", "Auto");
        tx.send(venv(false)).unwrap();
        poll(&mut app, &ctx);
        {
            let jobs = jobs.lock().unwrap();
            assert_eq!(jobs.len(), 1, "the run starts when the Python is known");
            assert_eq!(jobs[0].interpreter, Some(Interpreter::Python("/Users/me/.cache/splinx-venv/bin/python3".into())));
        }
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!((st["python"]["label"].as_str(), st["python"]["ready"].as_bool()), (Some("~/.cache/splinx-venv"), Some(true)));
        // Cached: the next run doesn't look again.
        app.run("script.run", json!({})).unwrap();
        assert_eq!(searches.lock().unwrap().len(), 1);
        assert_eq!(jobs.lock().unwrap().len(), 2);
        // A new preference: looked for again.
        app.run("prefs.set", json!({"key": "scriptPython", "value": "uv"})).unwrap();
        app.run("script.run", json!({})).unwrap();
        assert_eq!(searches.lock().unwrap().len(), 2);
        assert_eq!(searches.lock().unwrap()[1].0, "uv");
        // A search that gives up: the run goes ahead with the host's default.
        searches.lock().unwrap().clear();
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 3);
        assert_eq!(jobs.lock().unwrap()[2].interpreter, None);
    }

    #[test]
    fn stop_cancels_a_waiting_run() {
        let (mut app, jobs, _) = app_with_runner();
        let searches = with_finder(&mut app);
        app.run("script.run", json!({})).unwrap();
        assert_eq!(app.run("script.stop", json!({})).unwrap()["stopped"], true);
        assert_eq!(app.script.status, Status::Stopped);
        let tx = searches.lock().unwrap()[0].1.clone();
        tx.send(venv(false)).unwrap();
        poll(&mut app, &egui::Context::default());
        assert!(jobs.lock().unwrap().is_empty(), "stopped: it doesn't start later");
        assert!(app.script.python.is_some(), "the Python found is kept");
    }

    #[test]
    fn a_missing_module_says_how_to_install_it() {
        let (mut app, _, sender) = app_with_runner();
        app.script.python = Some(venv(true));
        app.script.python_for = Some(String::new());
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        app.run("script.run", json!({})).unwrap();
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Stderr("Traceback (most recent call last):".into())).unwrap();
        tx.send(ScriptEvent::Stderr("ModuleNotFoundError: No module named 'PIL'".into())).unwrap();
        tx.send(ScriptEvent::Exit(Some(1))).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        poll(&mut app, &ctx);
        let m = app.script.missing.clone().unwrap();
        assert_eq!((m.module.as_str(), m.package.as_str()), ("PIL", "pillow"));
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!(st["missingModule"]["command"], "/Users/me/.cache/splinx-venv/bin/python3 -m pip install pillow");
        let note = missing_note(&m, app.script.ran_with.as_ref(), "");
        assert!(note.text.contains("isn't installed for ~/.cache/splinx-venv"), "{}", note.text);
        assert!(note.uv && note.choose.0 == "scriptPython");
        // The note shows under the output, with its buttons.
        let mut out = frame(&mut app, &ctx, 0.0, vec![]);
        for k in 1..4 {
            out = frame(&mut app, &ctx, f64::from(k) * 0.1, vec![]);
        }
        let texts = painted_texts(&out);
        assert!(texts.iter().any(|t| t.contains("The module PIL isn't installed") && t.contains("-m pip install pillow")), "{texts:?}");
        for label in ["Copy command", "Use uv", "Choose Python…"] {
            assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
        }
        // A new run starts without it.
        app.run("script.run", json!({})).unwrap();
        assert!(app.script.missing.is_none());
        assert!(app.run("script.status", json!({})).unwrap()["missingModule"].is_null());
    }

    #[test]
    fn a_privacy_block_says_how_to_allow_it() {
        let (mut app, _, sender) = app_with_runner();
        let opened = Arc::new(Mutex::new(vec![]));
        let o = opened.clone();
        app.services.open_url = Some(Box::new(move |u: &str| o.lock().unwrap().push(u.to_string())));
        app.script.python = Some(venv(true));
        app.script.python_for = Some(String::new());
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        app.run("script.run", json!({})).unwrap();
        let tx = sender.lock().unwrap().clone().unwrap();
        let home = script_privacy::home();
        tx.send(ScriptEvent::Stderr(format!("PermissionError: [Errno 1] Operation not permitted: '{home}/Desktop/splinx/clients/python'"))).unwrap();
        tx.send(ScriptEvent::Exit(Some(1))).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        poll(&mut app, &ctx);
        if !PRIVACY_CHECKS || home.is_empty() {
            assert_eq!(app.script.privacy, None, "only macOS guards these folders");
            return;
        }
        assert_eq!(app.script.privacy, Some("Desktop"));
        let mut out = frame(&mut app, &ctx, 0.0, vec![]);
        for k in 1..4 {
            out = frame(&mut app, &ctx, f64::from(k) * 0.1, vec![]);
        }
        let texts = painted_texts(&out);
        assert!(texts.iter().any(|t| t.contains("out of your Desktop folder") && t.contains("restart Splinx")), "{texts:?}");
        for label in ["Open Files and Folders", "Full Disk Access"] {
            assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
        }
        // A new run starts without it.
        app.run("script.run", json!({})).unwrap();
        assert!(app.script.privacy.is_none());
    }

    #[test]
    fn a_failed_splinx_import_in_a_protected_folder_is_a_privacy_block() {
        let mut rt = Runtime::default();
        rt.privacy_suspect = Some("Desktop");
        rt.push("ModuleNotFoundError: No module named 'numpy'", true);
        assert_eq!(rt.privacy, None, "another module: install it");
        rt.push("ModuleNotFoundError: No module named 'splinx'", true);
        assert_eq!(rt.privacy, Some("Desktop"));
        // Not in a protected folder: the package folder note as before.
        let mut rt = Runtime::default();
        rt.push("ModuleNotFoundError: No module named 'splinx'", true);
        assert_eq!(rt.privacy, None);
        assert!(rt.missing.is_some());
        assert!(privacy_text("Documents").contains("Documents folder"));
    }

    #[test]
    fn missing_notes_fit_the_python() {
        let m = |module: &str| script_output::missing_module(&format!("ModuleNotFoundError: No module named '{module}'")).unwrap();
        // uv mode: nothing to pip install into, choose a Python instead.
        let uv = PythonInfo {
            interpreter: Interpreter::Uv("/opt/homebrew/bin/uv".into()),
            label: "uv".into(),
            ready: true,
            source: "preference".into(),
            uv: Some("/opt/homebrew/bin/uv".into()),
        };
        let n = missing_note(&m("scipy"), Some(&uv), "uv");
        assert!(n.command.is_none() && !n.uv && n.text.contains("scipy"), "{n:?}");
        // The package itself: its folder preference.
        let n = missing_note(&m("splinx"), Some(&venv(true)), "");
        assert_eq!(n.choose, ("scriptPythonPath", "Choose Folder…"));
        // Not looked for (no finder): the preference's Python, by name.
        let n = missing_note(&m("cv2"), None, "");
        assert_eq!(n.command.as_deref(), Some("python3 -m pip install opencv-python"));
        assert!(!n.uv);
        let n = missing_note(&m("numpy"), None, "/My Pythons/python3");
        let quote = if cfg!(windows) { '"' } else { '\'' };
        assert!(n.command.unwrap().starts_with(quote), "a path with a space is quoted");
    }

    #[test]
    fn choose_python_opens_preferences_at_the_interpreter() {
        let mut app = SplinxApp::new(Session::new(), Services::default());
        app.run("edit.preferences", json!({"focus": "scriptPython"})).unwrap();
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!(d.fields["__category"], "Performance & Storage");
        assert_eq!(d.fields["__focus"], "scriptPython");
        assert!(app.run("edit.preferences", json!({"focus": "noSuchPref"})).is_err());
        // The field shows Auto (empty) and takes the keyboard.
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        app.script.python = Some(venv(false));
        app.script.python_for = Some(String::new());
        let mut texts = vec![];
        for k in 0..3 {
            let input = egui::RawInput {
                time: Some(f64::from(k) * 0.1),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| crate::prefs_dialog::show(&mut app, ui.ctx()));
            out.textures_delta.clear();
            texts = painted_texts(&out);
        }
        assert!(texts.iter().any(|t| t == "Auto"), "the placeholder: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("~/.cache/splinx-venv (numpy ✓)")), "what Auto found: {texts:?}");
        assert!(ctx.memory(|m| m.focused()).is_some(), "the field has the keyboard");
        assert!(!app.ui.dialog.as_ref().unwrap().fields.contains_key("__focus"), "once");
    }

    fn declare(app: &mut SplinxApp) {
        let report = json!({"params": [
            {"name": "waves", "kind": "int", "value": 3, "default": 3, "min": 1, "max": 12},
            {"name": "damping", "kind": "number", "value": 0.12, "default": 0.12, "min": 0.0, "max": 0.5},
            {"name": "grid", "kind": "bool", "value": true, "default": true},
            {"name": "curve", "kind": "choice", "options": ["sin", "cos"], "value": "sin", "default": "sin"},
            {"name": "ink", "kind": "color", "value": "#3b5bdb", "default": "#3b5bdb"},
        ]});
        assert_eq!(app.run("script.params", report).unwrap()["count"], 5);
    }

    #[test]
    fn the_parameters_strip_shows_what_the_script_declared() {
        let (mut app, _, _) = app_with_runner();
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        app.run("script.run", json!({})).unwrap();
        declare(&mut app);
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        let mut out = frame(&mut app, &ctx, 0.0, vec![]);
        for k in 1..4 {
            out = frame(&mut app, &ctx, f64::from(k) * 0.1, vec![]);
        }
        let texts = painted_texts(&out);
        for label in ["Parameters", "5", "waves", "damping", "grid", "curve", "ink", "Reset", "sin", "#3b5bdb"] {
            assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
        }
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!(st["params"].as_array().unwrap().len(), 5);
        assert_eq!(st["params"][0]["kind"], "int");
        // Collapsed: only its header.
        app.ui.script.params_open = false;
        let out = frame(&mut app, &ctx, 0.5, vec![]);
        let texts = painted_texts(&out);
        assert!(texts.iter().any(|t| t == "Parameters") && !texts.iter().any(|t| t == "damping"), "{texts:?}");
    }

    #[test]
    fn setting_a_value_runs_the_script_again_with_it() {
        let (mut app, jobs, sender) = app_with_runner();
        app.ui.script.path = Some("/figs/wave.py".into());
        assert!(app.run("script.param.set", json!({"name": "waves", "value": 5})).unwrap_err().contains("run it first"));
        app.run("script.run", json!({})).unwrap();
        assert_eq!(jobs.lock().unwrap()[0].params, None, "nothing set yet");
        declare(&mut app);
        let tx = sender.lock().unwrap().clone().unwrap();
        tx.send(ScriptEvent::Exit(Some(0))).unwrap();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        assert_eq!(app.script.params.declared.len(), 5, "kept after the run");
        let r = app.run("script.param.set", json!({"name": "waves", "value": 7.6})).unwrap();
        assert_eq!(r["value"], 8, "rounded");
        assert!(app.run("script.param.set", json!({"name": "curve", "value": "tan"})).is_err());
        assert!(app.run("script.param.set", json!({"name": "nope", "value": 1})).is_err());
        app.run("script.param.set", json!({"name": "ink", "value": "#F00"})).unwrap();
        poll(&mut app, &ctx);
        {
            let jobs = jobs.lock().unwrap();
            assert_eq!(jobs.len(), 2, "the values run the script");
            let env: Value = serde_json::from_str(jobs[1].params.as_deref().unwrap()).unwrap();
            assert_eq!(env, json!({"ink": "#ff0000", "waves": 8}));
        }
        assert!(app.script.params.quiet_run, "a controls' run");
        // Values coming quicker than ten a second: the next run waits, then takes the latest.
        app.run("script.param.set", json!({"name": "waves", "value": 9})).unwrap();
        app.run("script.param.set", json!({"name": "waves", "value": 10})).unwrap();
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 2, "too soon");
        app.script.params.throttle.last_start = Some(crate::now_ms() - 150.0);
        // The first run was quick: the one under way is let finish…
        assert!(app.script.params.throttle.expected_ms.unwrap() <= crate::script_params::QUICK_RUN_MS);
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 2, "a quick run under way finishes first");
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        poll(&mut app, &ctx);
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 3, "then the latest values run");
        let env: Value = serde_json::from_str(jobs.lock().unwrap()[2].params.as_deref().unwrap()).unwrap();
        assert_eq!(env["waves"], 10, "the latest value");
        declare(&mut app); // what the script reports on every run
        // …while a slow script's run is cancelled for new values.
        app.script.params.throttle.expected_ms = Some(3000.0);
        app.run("script.param.set", json!({"name": "waves", "value": 11})).unwrap();
        app.script.params.throttle.last_start = Some(crate::now_ms() - 150.0);
        poll(&mut app, &ctx);
        assert_eq!(jobs.lock().unwrap().len(), 4, "cancelled and started again");
        assert!(matches!(app.script.status, Status::Running(_)));
        // The same value again: nothing to run.
        assert_eq!(app.run("script.param.set", json!({"name": "waves", "value": 11})).unwrap()["rerun"], false);
        // Kept per script, across a restart.
        let saved: crate::UiState = serde_json::from_slice(&serde_json::to_vec(&app.ui).unwrap()).unwrap();
        let saved = saved.sanitized();
        assert_eq!(saved.script.params["/figs/wave.py"]["waves"], 11);
        // Another script has its own (none).
        app.ui.script.path = Some("/figs/other.py".into());
        assert_eq!(crate::script_params::env_json(&app), None);
        app.ui.script.path = Some("/figs/wave.py".into());
        // Reset: the defaults again, and a run.
        app.script.params.throttle = Default::default();
        assert_eq!(app.run("script.param.reset", json!({"name": "ink"})).unwrap()["reset"], 1);
        assert_eq!(app.run("script.param.reset", json!({})).unwrap()["reset"], 1);
        assert!(!app.ui.script.params.contains_key("/figs/wave.py"));
        assert!(app.script.params.throttle.pending);
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!(st["params"][0]["value"], 3, "the default shows");
    }

    /// What an animation script does in live mode: three frames, a dot moving right.
    fn record_animation(app: &mut SplinxApp) {
        if app.session.active().is_some() {
            // Live mode redraws the figure's document (emptied first).
            app.run("select.all", json!({})).unwrap();
            app.run("edit.clear", json!({})).unwrap();
        } else {
            app.run("file.new", json!({"name": "dot", "width": 200, "height": 100, "units": "Points"})).unwrap();
        }
        app.run("script.timeline.begin", json!({"name": "dot", "frames": 3, "fps": 3, "duration": 1, "loop": true})).unwrap();
        for k in 1..=3u32 {
            let x = 10.0 + 50.0 * f64::from(k - 1);
            app.run("shape.rectangle", json!({"x": x, "y": 10, "width": 10, "height": 10})).unwrap();
            app.run("script.timeline.frame", json!({"frame": k, "clear": k < 3})).unwrap();
        }
    }

    /// The left edge of each object the active document holds.
    fn lefts(app: &SplinxApp) -> Vec<f64> {
        use splinx_geom::Shape as _;
        let st = app.session.active().unwrap();
        crate::script_diff::objects(&st.doc.layers).iter().map(|i| crate::canvas::node_outline(&i.node).bounding_box().x0.round()).collect()
    }

    #[test]
    fn the_timeline_scrubs_through_the_recorded_frames_without_a_rerun() {
        let (mut app, jobs, sender) = app_with_runner();
        assert!(app.run("script.timeline.seek", json!({"frame": 1})).is_err(), "nothing recorded");
        app.run("script.run", json!({})).unwrap();
        record_animation(&mut app);
        assert_eq!(lefts(&app), [110.0], "the last frame drawn");
        assert!(app.run("script.timeline.frame", json!({"frame": 4})).is_err());
        app.run("script.timeline.end", json!({})).unwrap();
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        assert!(app.script.changes.result.is_none(), "no outlines for an animation");
        let st = app.run("script.status", json!({})).unwrap();
        assert_eq!(st["timeline"]["frames"], 3);
        assert_eq!(st["timeline"]["recorded"], 3);
        // Scrubbing: the frame's art, at once; no run, no unsaved changes.
        let clean = !app.session.active().unwrap().is_dirty();
        let r = app.run("script.timeline.seek", json!({"frame": 1})).unwrap();
        assert_eq!((r["frame"].clone(), r["t"].clone()), (json!(1), json!(0.0)));
        assert_eq!(lefts(&app), [10.0]);
        assert_eq!(app.run("script.timeline.seek", json!({"t": 0.4})).unwrap()["frame"], 2);
        assert_eq!(lefts(&app), [60.0]);
        assert_eq!(jobs.lock().unwrap().len(), 1, "no re-run");
        assert_eq!(!app.session.active().unwrap().is_dirty(), clean);
        assert!(app.run("script.timeline.seek", json!({"frame": 9})).is_err());
        // Playing steps at the frame rate and wraps.
        assert_eq!(app.run("script.timeline.play", json!({})).unwrap()["playing"], true);
        app.script.timeline.playing = Some((crate::now_ms() - 700.0, 1));
        poll(&mut app, &ctx);
        assert_eq!(lefts(&app), [10.0], "frame 2 + 2.1 frames: wrapped to frame 1");
        assert_eq!(app.run("script.timeline.play", json!({})).unwrap()["playing"], false);
        assert_eq!(app.run("script.timeline.loop", json!({})).unwrap()["loop"], false);
        app.run("script.timeline.seek", json!({"frame": 2})).unwrap();
        // A re-run records again and shows the frame shown before.
        app.run("script.run", json!({})).unwrap();
        record_animation(&mut app);
        app.run("script.timeline.end", json!({})).unwrap();
        assert_eq!(app.script.timeline.current, 1);
        assert_eq!(lefts(&app), [60.0]);
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        poll(&mut app, &ctx);
        // A clean run that draws no animation: no timeline.
        app.run("script.run", json!({})).unwrap();
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        poll(&mut app, &ctx);
        assert!(app.run("script.status", json!({})).unwrap()["timeline"].is_null());
    }

    #[test]
    fn the_timeline_strip_shows_the_frame_counter() {
        let (mut app, _, sender) = app_with_runner();
        app.run("window.panel", json!({"panel": "script"})).unwrap();
        app.run("script.run", json!({})).unwrap();
        record_animation(&mut app);
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false);
        poll(&mut app, &ctx);
        app.run("script.timeline.seek", json!({"frame": 2})).unwrap();
        let mut out = frame(&mut app, &ctx, 0.0, vec![]);
        for k in 1..4 {
            out = frame(&mut app, &ctx, f64::from(k) * 0.1, vec![]);
        }
        let texts = painted_texts(&out);
        for label in ["Script playback", "dot", "2 / 3", "0.33 s"] {
            assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
        }
    }

    #[test]
    fn bad_timeline_requests_say_why() {
        let (mut app, _, _) = app_with_runner();
        assert!(app.run("script.timeline.begin", json!({"frames": 3})).unwrap_err().contains("document"));
        app.run("file.new", json!({"name": "a", "width": 10, "height": 10, "units": "Points"})).unwrap();
        for bad in [
            json!({}),
            json!({"frames": 0}),
            json!({"frames": crate::script_timeline::MAX_FRAMES + 1}),
            json!({"frames": 3, "fps": -1}),
            json!({"frames": 3, "duration": 0}),
        ] {
            assert!(app.run("script.timeline.begin", bad.clone()).is_err(), "{bad}");
        }
        assert!(app.run("script.timeline.frame", json!({"frame": 1})).is_err(), "not recording");
        assert!(app.run("script.timeline.play", json!({})).is_err(), "nothing to play");
    }

    #[test]
    fn a_clean_run_that_declares_nothing_clears_the_strip() {
        let (mut app, _, sender) = app_with_runner();
        app.run("script.run", json!({})).unwrap();
        declare(&mut app);
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        // A failed run keeps them (the script may declare them after the line that failed).
        app.run("script.run", json!({})).unwrap();
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(1))).unwrap();
        poll(&mut app, &ctx);
        assert_eq!(app.script.params.declared.len(), 5);
        app.run("script.run", json!({})).unwrap();
        sender.lock().unwrap().clone().unwrap().send(ScriptEvent::Exit(Some(0))).unwrap();
        poll(&mut app, &ctx);
        assert!(app.script.params.declared.is_empty());
    }

    #[test]
    fn exception_lines_are_recognised() {
        assert!(is_exception("NameError: name 'x' is not defined"));
        assert!(is_exception("splinx.client.SplinxError: shape.x failed at a.py:3: bad"));
        assert!(!is_exception("  File \"a.py\", line 3"));
        assert!(!is_exception("wrote fig (0.1s)"));
    }
}
