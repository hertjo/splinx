//! Script parameters: the Script panel's Parameters strip.
//!
//! A script declares values with `sx.slider(name, lo, hi, default, step)`, `sx.checkbox(name,
//! default)`, `sx.param(name, default, lo, hi, step)` or `sx.color(name, hex)`
//! (`clients/python/splinx/params.py`). Run from the panel (live mode) it reports them with the
//! UI command `script.params {params: [{name, kind, value, default, min?, max?, step?,
//! options?, label?}…]}` ([`parse_report`]: untrusted input, capped and validated), and the panel
//! shows one control per parameter above the output: sliders for `number` and `int`, a switch for
//! `bool`, a dropdown for `choice`, a colour well for `color`.
//!
//! Moving a control sets the value (`script.param.set {name, value}`), keeps it per script with
//! the UI preferences ([`crate::script::ScriptState::params`]) and runs the script again with the
//! values in `SPLINX_PARAMS` (a JSON object). Re-runs are throttled ([`Throttle`]): at most one
//! start per [`MIN_INTERVAL_MS`], always with the latest values; a run under way is cancelled for
//! the new values unless the script is quick (its last run took at most [`QUICK_RUN_MS`]), which
//! is let finish so every step shows. Reset (`script.param.reset {name?}`) forgets the values.
//! Slider re-runs don't outline what changed on the canvas (it would flash at every step).

use std::collections::BTreeMap;

use egui::{CornerRadius, Rect, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons};

/// Parameters one report holds at most, and the longest name, label and option list kept.
pub const MAX_PARAMS: usize = 64;
pub const MAX_NAME: usize = 64;
const MAX_LABEL: usize = 120;
pub const MAX_OPTIONS: usize = 100;
const MAX_OPTION: usize = 200;
/// Scripts whose values are kept, and values per script.
pub const MAX_SCRIPTS: usize = 64;
/// The shortest time between two runs started by the controls (~10 runs a second).
pub const MIN_INTERVAL_MS: f64 = 100.0;
/// A script whose last run took at most this long is let finish before the next values run.
pub const QUICK_RUN_MS: f64 = 500.0;
/// Height of the strip's header and of one row.
const HEADER: f32 = 28.0;
const ROW: f32 = 28.0;

/// What kind of control a parameter gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Int,
    Bool,
    Choice,
    Color,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "number" => Self::Number,
            "int" => Self::Int,
            "bool" => Self::Bool,
            "choice" => Self::Choice,
            "color" => Self::Color,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Int => "int",
            Self::Bool => "bool",
            Self::Choice => "choice",
            Self::Color => "color",
        }
    }
}

/// One declared parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub name: String,
    pub label: Option<String>,
    pub kind: Kind,
    /// The script's default, and the value its run used.
    pub default: Value,
    pub value: Value,
    /// Sliders: the range and step (none: continuous).
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
    /// Dropdowns: the options.
    pub options: Vec<String>,
}

impl Spec {
    /// `v` as a value of this parameter (clamped into a slider's range, rounded for `int`, a
    /// colour as `#rrggbb`), or none when it can't be one.
    pub fn coerce(&self, v: &Value) -> Option<Value> {
        match self.kind {
            Kind::Bool => v.as_bool().map(Value::Bool),
            Kind::Number | Kind::Int => {
                let x = v.as_f64().filter(|x| x.is_finite())?;
                let x = x.clamp(self.min, self.max);
                if self.kind == Kind::Int {
                    // Finite and inside an i64-safe range (checked by the parser).
                    Some(json!(x.round() as i64))
                } else {
                    serde_json::Number::from_f64(x).map(Value::Number)
                }
            }
            Kind::Choice => v.as_str().filter(|s| self.options.iter().any(|o| o == s)).map(|s| Value::String(s.to_string())),
            Kind::Color => v.as_str().and_then(normalize_color).map(Value::String),
        }
    }

    /// The report entry for this parameter (what [`parse_report`] reads back).
    pub fn to_json(&self) -> Value {
        let mut o = json!({"name": self.name, "kind": self.kind.name(), "default": self.default, "value": self.value});
        if let Some(l) = &self.label {
            o["label"] = json!(l);
        }
        if matches!(self.kind, Kind::Number | Kind::Int) {
            o["min"] = json!(self.min);
            o["max"] = json!(self.max);
            if let Some(s) = self.step {
                o["step"] = json!(s);
            }
        }
        if self.kind == Kind::Choice {
            o["options"] = json!(self.options);
        }
        o
    }

    /// What the panel shows: the label, else the name.
    pub fn title(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// `#rgb` / `#rrggbb` (any case) as `#rrggbb`.
pub fn normalize_color(s: &str) -> Option<String> {
    let hex = s.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let hex = hex.to_ascii_lowercase();
    match hex.len() {
        6 => Some(format!("#{hex}")),
        3 => Some(format!("#{}", hex.chars().flat_map(|c| [c, c]).collect::<String>())),
        _ => None,
    }
}

/// `#rrggbb` as RGB.
pub fn rgb(s: &str) -> Option<[u8; 3]> {
    let n = normalize_color(s)?;
    let v = u32::from_str_radix(n.get(1..)?, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn text(v: Option<&Value>, max: usize) -> Option<String> {
    v.and_then(Value::as_str).map(|s| s.chars().take(max).collect())
}

/// The parameters of a `script.params` report (`{params: […]}`). Untrusted: every entry is checked
/// (a bad one fails the report with the reason), names are unique, sizes are capped.
pub fn parse_report(p: &Value) -> Result<Vec<Spec>, String> {
    let list = p.get("params").and_then(Value::as_array).ok_or("params must be an array of {name, kind, value, …}")?;
    if list.len() > MAX_PARAMS {
        return Err(format!("a script declares at most {MAX_PARAMS} parameters (got {})", list.len()));
    }
    let mut out: Vec<Spec> = Vec::with_capacity(list.len());
    for (i, e) in list.iter().enumerate() {
        let spec = parse_one(e).map_err(|err| format!("params[{i}]: {err}"))?;
        if out.iter().any(|s| s.name == spec.name) {
            return Err(format!("params[{i}]: the name {:?} is declared twice", spec.name));
        }
        out.push(spec);
    }
    Ok(out)
}

/// Sliders keep to numbers an `f64` and an `i64` both hold exactly.
const MAX_ABS: f64 = 9.0e15;

fn parse_one(e: &Value) -> Result<Spec, String> {
    let name = e.get("name").and_then(Value::as_str).ok_or("name must be a string")?;
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(format!("a name has 1 to {MAX_NAME} characters, no control characters"));
    }
    let kind = e.get("kind").and_then(Value::as_str).and_then(Kind::parse).ok_or("kind must be number, int, bool, choice or color")?;
    let label = text(e.get("label"), MAX_LABEL).filter(|l| !l.trim().is_empty());
    let mut spec =
        Spec { name: name.to_string(), label, kind, default: Value::Null, value: Value::Null, min: 0.0, max: 1.0, step: None, options: vec![] };
    match kind {
        Kind::Number | Kind::Int => {
            let num = |k: &str| e.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() <= MAX_ABS);
            let (Some(min), Some(max)) = (num("min"), num("max")) else { return Err("a slider needs finite min and max".into()) };
            if max <= min {
                return Err("a slider needs min < max".into());
            }
            spec.min = min;
            spec.max = max;
            spec.step = match e.get("step") {
                None | Some(Value::Null) => None,
                Some(_) => Some(num("step").filter(|s| *s > 0.0).ok_or("step must be a positive number")?),
            };
            if kind == Kind::Int {
                spec.min = min.ceil();
                spec.max = max.floor();
                if spec.max <= spec.min {
                    return Err("an int slider needs two whole numbers in its range".into());
                }
                spec.step = Some(spec.step.unwrap_or(1.0).round().max(1.0));
            }
        }
        Kind::Choice => {
            let opts = e.get("options").and_then(Value::as_array).ok_or("a choice needs options (an array of strings)")?;
            if opts.is_empty() || opts.len() > MAX_OPTIONS {
                return Err(format!("a choice has 1 to {MAX_OPTIONS} options"));
            }
            for o in opts {
                let o = text(Some(o), MAX_OPTION).ok_or("options must be strings")?;
                if !spec.options.contains(&o) {
                    spec.options.push(o);
                }
            }
        }
        Kind::Bool | Kind::Color => {}
    }
    let fallback = match kind {
        Kind::Number | Kind::Int => json!(spec.min),
        Kind::Bool => json!(false),
        Kind::Choice => json!(spec.options.first().cloned().unwrap_or_default()),
        Kind::Color => json!("#000000"),
    };
    let fallback = spec.coerce(&fallback).unwrap_or(Value::Null);
    spec.default = e.get("default").and_then(|v| spec.coerce(v)).ok_or("default doesn't fit the parameter")?;
    spec.value = e.get("value").and_then(|v| spec.coerce(v)).unwrap_or_else(|| if spec.default.is_null() { fallback } else { spec.default.clone() });
    Ok(spec)
}

/// When the controls' next run starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Throttle {
    /// New values wait for a run.
    pub pending: bool,
    /// When the controls last started a run ([`crate::now_ms`]).
    pub last_start: Option<f64>,
    /// How long the script's last finished run took (ms).
    pub expected_ms: Option<f64>,
}

/// What [`Throttle::step`] asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Nothing to run.
    Idle,
    /// Look again in this many ms.
    Wait(f64),
    /// Start a run (nothing runs).
    Start,
    /// Stop the run under way and start one with the new values.
    Restart,
}

impl Throttle {
    /// The next step at `now`; `running`: since when a run is under way.
    pub fn step(&self, now: f64, running: Option<f64>) -> Step {
        if !self.pending {
            return Step::Idle;
        }
        if let Some(last) = self.last_start {
            let wait = last + MIN_INTERVAL_MS - now;
            if wait > 0.0 {
                return Step::Wait(wait);
            }
        }
        let Some(since) = running else { return Step::Start };
        match self.expected_ms {
            // A quick script: let it finish (unless it takes far longer than it did).
            Some(e) if e <= QUICK_RUN_MS && now - since < (2.0 * e).max(QUICK_RUN_MS) => Step::Wait(20.0),
            _ => Step::Restart,
        }
    }
}

/// The Script panel's parameters (not saved: the values are, in [`crate::script::ScriptState`]).
#[derive(Clone, Debug, Default)]
pub struct Params {
    /// What the script declared (its last report).
    pub declared: Vec<Spec>,
    /// The run under way reported its parameters.
    pub reported: bool,
    pub throttle: Throttle,
    /// The run under way was started by the controls.
    pub quiet_run: bool,
}

/// The key a script's values are kept under: its file, else `untitled.py`.
pub fn script_key(state: &crate::script::ScriptState) -> String {
    state.path.clone().unwrap_or_else(|| "untitled.py".to_string())
}

/// The values set for the panel's script.
fn values(app: &SplinxApp) -> Option<&BTreeMap<String, Value>> {
    app.ui.script.params.get(&script_key(&app.ui.script))
}

/// What a parameter's control shows: the value set for it, else its default.
pub fn current(app: &SplinxApp, spec: &Spec) -> Value {
    values(app).and_then(|m| m.get(&spec.name)).and_then(|v| spec.coerce(v)).unwrap_or_else(|| spec.default.clone())
}

/// `SPLINX_PARAMS` for the next run: the values set for this script (none: nothing set).
pub fn env_json(app: &SplinxApp) -> Option<String> {
    values(app).filter(|m| !m.is_empty()).map(|m| Value::Object(m.clone().into_iter().collect()).to_string())
}

/// A run starts.
pub fn run_started(app: &mut SplinxApp, quiet: bool) {
    let p = &mut app.script.params;
    p.reported = false;
    p.quiet_run = quiet;
    if quiet {
        p.throttle.pending = false;
        p.throttle.last_start = Some(crate::now_ms());
    }
}

/// The run ended (exit code, seconds): a clean run that declared nothing has no parameters.
pub fn run_ended(app: &mut SplinxApp, code: Option<i32>, secs: f64) {
    let p = &mut app.script.params;
    if code == Some(0) {
        p.throttle.expected_ms = Some(secs * 1000.0);
        if !p.reported {
            p.declared.clear();
        }
    }
}

/// Run `script.params`, `script.param.set`, `script.param.reset`; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "script.params" => parse_report(p).map(|specs| {
            let n = specs.len();
            app.script.params.declared = specs;
            app.script.params.reported = true;
            json!({"count": n})
        }),
        "script.param.set" => set(app, p),
        "script.param.reset" => reset(app, p.get("name").and_then(Value::as_str)),
        _ => return None,
    })
}

fn set(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let name = p.get("name").and_then(Value::as_str).ok_or("name must be a string")?;
    let value = p.get("value").ok_or("value is missing")?;
    let spec = app.script.params.declared.iter().find(|s| s.name == name).ok_or_else(|| {
        if app.script.params.declared.is_empty() {
            format!("the script declares no parameter {name:?} (run it first: sx.param declares them)")
        } else {
            format!("the script declares no parameter {name:?}")
        }
    })?;
    let v = spec.coerce(value).ok_or_else(|| format!("{value} isn't a value of the {} parameter {name:?}", spec.kind.name()))?;
    let key = script_key(&app.ui.script);
    let store = &mut app.ui.script.params;
    if !store.contains_key(&key) && store.len() >= MAX_SCRIPTS {
        // Forget the values of another script (the map is ordered by key: any one will do).
        if let Some(old) = store.keys().find(|k| **k != key).cloned() {
            store.remove(&old);
        }
    }
    let changed = store.get(&key).and_then(|m| m.get(name)) != Some(&v);
    store.entry(key).or_default().insert(name.to_string(), v.clone());
    if changed {
        app.script.params.throttle.pending = true;
    }
    Ok(json!({"name": name, "value": v, "rerun": changed}))
}

fn reset(app: &mut SplinxApp, name: Option<&str>) -> Result<Value, String> {
    let key = script_key(&app.ui.script);
    let n = match (name, app.ui.script.params.get_mut(&key)) {
        (Some(name), Some(m)) => usize::from(m.remove(name).is_some()),
        (None, Some(m)) => std::mem::take(m).len(),
        (_, None) => 0,
    };
    if app.ui.script.params.get(&key).is_some_and(BTreeMap::is_empty) {
        app.ui.script.params.remove(&key);
    }
    if n > 0 && !app.script.params.declared.is_empty() {
        app.script.params.throttle.pending = true;
    }
    Ok(json!({"reset": n}))
}

/// `script.status`'s `params`: each declared parameter with the value its control shows.
pub fn status(app: &SplinxApp) -> Value {
    Value::Array(
        app.script
            .params
            .declared
            .iter()
            .map(|s| {
                let mut o = s.to_json();
                o["value"] = current(app, s);
                o
            })
            .collect(),
    )
}

/// Keep the saved values within bounds (preferences from disk).
pub fn sanitize(store: &mut BTreeMap<String, BTreeMap<String, Value>>) {
    while store.len() > MAX_SCRIPTS {
        let Some(k) = store.keys().next().cloned() else { break };
        store.remove(&k);
    }
    for m in store.values_mut() {
        m.retain(|k, v| k.chars().count() <= MAX_NAME && matches!(v, Value::Bool(_) | Value::Number(_) | Value::String(_)));
        while m.len() > MAX_PARAMS {
            let Some(k) = m.keys().next_back().cloned() else { break };
            m.remove(&k);
        }
    }
    store.retain(|_, m| !m.is_empty());
}

/// Per frame (from [`crate::script::poll`]): start the controls' run when it is due.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let running = match app.script.status {
        crate::script::Status::Running(since) if app.script.running() => Some(since),
        _ => None,
    };
    match app.script.params.throttle.step(crate::now_ms(), running) {
        Step::Idle => {}
        Step::Wait(ms) => ctx.request_repaint_after(std::time::Duration::from_millis(ms.clamp(1.0, 1000.0) as u64)),
        Step::Start | Step::Restart => {
            // `run` stops a run under way first; a failure to start shows in the panel.
            let _ = crate::script::run_quiet(app);
        }
    }
}

// ---------------------------------------------------------------- the strip

/// The strip's height for `rows` parameters (none: no strip), at most `max`.
pub fn height(app: &SplinxApp, max: f32) -> f32 {
    let n = app.script.params.declared.len();
    if n == 0 {
        return 0.0;
    }
    let h = if app.ui.script.params_open { HEADER + n as f32 * ROW + 8.0 } else { HEADER };
    h.min(max.max(HEADER))
}

/// The Parameters strip in `rect`.
pub fn show(app: &mut SplinxApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    if rect.height() < 4.0 {
        return;
    }
    ui.painter().rect_filled(rect, 0.0, t.panel);
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER.min(rect.height())));
    ui.painter().line_segment([header.left_top() + vec2(0.0, 0.5), header.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, t.divider));
    let toggle = Rect::from_min_size(header.min, vec2(150.0, header.height()));
    let tr = ui.interact(toggle, ui.id().with("script-params-toggle"), Sense::click());
    let chevron = if app.ui.script.params_open { "chevron-down" } else { "chevron-right" };
    icons::paint(
        ui,
        chevron,
        Rect::from_center_size(egui::pos2(header.left() + 16.0, header.center().y), vec2(13.0, 13.0)),
        if tr.hovered() { t.text_strong } else { t.text_dim },
    );
    let title = ui.painter().text(
        egui::pos2(header.left() + 28.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        tl!("Parameters"),
        theme::semibold(12.0),
        t.text_strong,
    );
    ui.painter().text(
        egui::pos2(title.right() + 6.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        app.script.params.declared.len().to_string(),
        egui::FontId::proportional(11.5),
        t.text_dim,
    );
    if tr.on_hover_text(tl!("Show or hide the parameters")).clicked() {
        app.ui.script.params_open = !app.ui.script.params_open;
    }
    // Reset: back to the script's defaults.
    let has_values = values(app).is_some_and(|m| !m.is_empty());
    let galley = ui.painter().layout_no_wrap(tl!("Reset").to_string(), theme::semibold(11.5), t.text_strong);
    let reset = Rect::from_center_size(
        egui::pos2(header.right() - 12.0 - (galley.size().x + 16.0) / 2.0, header.center().y),
        vec2(galley.size().x + 16.0, 20.0),
    );
    let rr = ui.interact(reset, ui.id().with("script-params-reset"), if has_values { Sense::click() } else { Sense::hover() });
    ui.painter().rect_filled(reset, CornerRadius::same(5), if rr.hovered() && has_values { t.hover } else { t.button });
    ui.painter().rect_stroke(reset, CornerRadius::same(5), Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
    ui.painter().galley(reset.center() - galley.size() / 2.0, galley, if has_values { t.text_strong } else { t.text_disabled });
    if rr.on_hover_text(tl!("Back to the script's defaults")).clicked()
        && let Err(e) = app.run("script.param.reset", json!({}))
    {
        app.status(e);
    }
    if !app.ui.script.params_open || rect.height() <= HEADER + 4.0 {
        return;
    }
    let body = Rect::from_min_max(egui::pos2(rect.left(), header.bottom()), rect.max);
    let specs = app.script.params.declared.clone();
    let mut changes: Vec<(String, Value)> = vec![];
    ui.scope_builder(egui::UiBuilder::new().max_rect(body).id_salt("script-params"), |ui| {
        ui.set_clip_rect(body.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("script-params-scroll").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 6 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for spec in &specs {
                    let cur = current(app, spec);
                    if let Some(v) = row(ui, spec, &cur, &t) {
                        changes.push((spec.name.clone(), v));
                    }
                }
            });
        });
    });
    for (name, value) in changes {
        if let Err(e) = app.run("script.param.set", json!({"name": name, "value": value})) {
            app.status(e);
        }
    }
}

/// One parameter: its name, then its control. Returns a new value.
fn row(ui: &mut Ui, spec: &Spec, cur: &Value, t: &Tokens) -> Option<Value> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let label_w = (rect.width() * 0.32).clamp(70.0, 150.0);
    let label = Rect::from_min_size(rect.min, vec2(label_w - 8.0, rect.height()));
    let galley = ui.painter().layout_no_wrap(spec.title().to_string(), egui::FontId::proportional(12.0), t.text);
    ui.painter().with_clip_rect(label).galley(egui::pos2(label.left(), label.center().y - galley.size().y / 2.0), galley, t.text);
    let hover = ui.interact(label, ui.id().with(("script-param-label", &spec.name)), Sense::hover());
    if spec.label.is_some() {
        hover.on_hover_text(&spec.name);
    }
    let area = Rect::from_min_max(egui::pos2(rect.left() + label_w, rect.top()), rect.max);
    let mut out = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| match spec.kind {
        Kind::Number | Kind::Int => {
            let mut x = cur.as_f64().unwrap_or(spec.min);
            ui.spacing_mut().slider_width = (area.width() - 64.0).max(40.0);
            let mut s = egui::Slider::new(&mut x, spec.min..=spec.max).clamping(egui::SliderClamping::Always);
            if let Some(step) = spec.step {
                s = s.step_by(step);
            }
            if spec.kind == Kind::Int {
                s = s.integer();
            } else {
                s = s.max_decimals(4);
            }
            if ui.add(s).changed() {
                out = spec.coerce(&json!(x));
            }
        }
        Kind::Bool => {
            let on = cur.as_bool().unwrap_or(false);
            if switch(ui, on, t).clicked() {
                out = Some(Value::Bool(!on));
            }
        }
        Kind::Choice => {
            let sel = cur.as_str().unwrap_or("").to_string();
            egui::ComboBox::from_id_salt(("script-param", &spec.name)).selected_text(&sel).width((area.width() - 4.0).min(220.0)).show_ui(ui, |ui| {
                for o in &spec.options {
                    if ui.selectable_label(*o == sel, o).clicked() && *o != sel {
                        out = Some(Value::String(o.clone()));
                    }
                }
            });
        }
        Kind::Color => {
            let hex = cur.as_str().unwrap_or("#000000");
            let mut c = rgb(hex).unwrap_or([0, 0, 0]);
            if egui::color_picker::color_edit_button_srgb(ui, &mut c).changed() {
                out = Some(Value::String(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])));
            }
            ui.label(egui::RichText::new(hex).font(theme::mono(11.5)).color(t.text_dim));
        }
    });
    out
}

/// A small on/off switch.
fn switch(ui: &mut Ui, on: bool, t: &Tokens) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 16.0), Sense::click());
    let fill = if on { t.accent } else { t.button };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, if on { t.accent } else { t.button_border }), egui::StrokeKind::Inside);
    let x = if on { rect.right() - 8.0 } else { rect.left() + 8.0 };
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 5.5, if on { t.panel } else { t.text_dim });
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Value {
        json!({"params": [
            {"name": "n", "kind": "int", "value": 3, "default": 3, "min": 1, "max": 12, "step": 1},
            {"name": "damping", "kind": "number", "value": 0.12, "default": 0.12, "min": 0.0, "max": 0.5},
            {"name": "grid", "kind": "bool", "value": true, "default": true},
            {"name": "curve", "kind": "choice", "options": ["sin", "cos"], "value": "cos", "default": "sin"},
            {"name": "ink", "kind": "color", "value": "#3B5BDB", "default": "#3b5bdb", "label": "Ink colour"},
        ]})
    }

    #[test]
    fn a_report_parses_into_controls() {
        let specs = parse_report(&report()).unwrap();
        assert_eq!(specs.iter().map(|s| s.kind).collect::<Vec<_>>(), [Kind::Int, Kind::Number, Kind::Bool, Kind::Choice, Kind::Color]);
        assert_eq!((specs[0].min, specs[0].max, specs[0].step), (1.0, 12.0, Some(1.0)));
        assert_eq!(specs[3].value, json!("cos"));
        assert_eq!(specs[4].value, json!("#3b5bdb"), "normalized");
        assert_eq!(specs[4].title(), "Ink colour");
        // Round trip.
        let again = parse_report(&json!({"params": specs.iter().map(Spec::to_json).collect::<Vec<_>>()})).unwrap();
        assert_eq!(again, specs);
    }

    #[test]
    fn bad_reports_say_why() {
        for (bad, why) in [
            (json!({}), "array"),
            (json!({"params": [{"kind": "int"}]}), "name"),
            (json!({"params": [{"name": "a", "kind": "slider", "default": 1}]}), "kind"),
            (json!({"params": [{"name": "a", "kind": "number", "min": 2, "max": 1, "default": 1}]}), "min < max"),
            (json!({"params": [{"name": "a", "kind": "number", "min": 0, "max": 1, "default": "x"}]}), "default"),
            (json!({"params": [{"name": "a", "kind": "choice", "options": [], "default": "x"}]}), "options"),
            (json!({"params": [{"name": "a", "kind": "bool", "default": true}, {"name": "a", "kind": "bool", "default": true}]}), "twice"),
            (json!({"params": [{"name": "a", "kind": "number", "min": 0, "max": 1, "step": -1, "default": 0}]}), "step"),
        ] {
            let e = parse_report(&bad).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
        let many: Vec<Value> = (0..=MAX_PARAMS).map(|i| json!({"name": format!("p{i}"), "kind": "bool", "default": true})).collect();
        assert!(parse_report(&json!({ "params": many })).is_err());
    }

    #[test]
    fn values_are_coerced_into_the_parameter() {
        let specs = parse_report(&report()).unwrap();
        assert_eq!(specs[0].coerce(&json!(7.6)), Some(json!(8)));
        assert_eq!(specs[0].coerce(&json!(100)), Some(json!(12)), "clamped");
        assert_eq!(specs[1].coerce(&json!(-3.0)), Some(json!(0.0)));
        assert_eq!(specs[1].coerce(&json!("0.3")), None);
        assert_eq!(specs[2].coerce(&json!(1)), None);
        assert_eq!(specs[3].coerce(&json!("tan")), None);
        assert_eq!(specs[4].coerce(&json!("#ABC")), Some(json!("#aabbcc")));
        assert_eq!(specs[4].coerce(&json!("blue")), None);
        assert_eq!(rgb("#3b5bdb"), Some([0x3b, 0x5b, 0xdb]));
    }

    #[test]
    fn the_throttle_keeps_to_ten_runs_a_second_and_cancels_slow_runs() {
        let mut th = Throttle::default();
        assert_eq!(th.step(0.0, None), Step::Idle);
        th.pending = true;
        assert_eq!(th.step(0.0, None), Step::Start, "the first value runs at once");
        th.last_start = Some(0.0);
        assert_eq!(th.step(40.0, None), Step::Wait(60.0), "too soon after the last start");
        assert_eq!(th.step(100.0, None), Step::Start);
        // A slow script (or one not timed yet): the run under way is cancelled.
        assert_eq!(th.step(150.0, Some(0.0)), Step::Restart);
        th.expected_ms = Some(2000.0);
        assert_eq!(th.step(150.0, Some(0.0)), Step::Restart);
        // A quick one is let finish, unless it hangs.
        th.expected_ms = Some(200.0);
        assert_eq!(th.step(150.0, Some(0.0)), Step::Wait(20.0));
        assert_eq!(th.step(800.0, Some(0.0)), Step::Restart);
    }

    #[test]
    fn saved_values_are_kept_within_bounds() {
        let mut store: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
        for i in 0..(MAX_SCRIPTS + 5) {
            store.insert(format!("/s{i:03}.py"), BTreeMap::from([("a".to_string(), json!(1)), ("b".to_string(), json!({"x": 1}))]));
        }
        store.insert("/empty.py".into(), BTreeMap::new());
        sanitize(&mut store);
        assert!(store.len() <= MAX_SCRIPTS);
        assert!(store.values().all(|m| m.len() == 1 && m.contains_key("a")), "objects dropped");
    }

    /// JSON shaped like a report: objects with the report's keys, any values.
    fn arb_json() -> impl proptest::strategy::Strategy<Value = Value> {
        use proptest::prelude::*;
        let words = [
            "name", "kind", "min", "max", "step", "default", "value", "options", "label", "params", "number", "int", "bool", "choice", "color",
            "#abc", "#3b5bdb",
        ];
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<f64>().prop_map(|f| json!(f)),
            any::<i64>().prop_map(|i| json!(i)),
            "\\PC{0,12}".prop_map(Value::String),
            proptest::sample::select(words.to_vec()).prop_map(|w| json!(w)),
        ];
        leaf.prop_recursive(4, 64, 8, move |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
                proptest::collection::btree_map(proptest::sample::select(words.to_vec()).prop_map(str::to_string), inner, 0..8)
                    .prop_map(|m| Value::Object(m.into_iter().collect())),
            ]
        })
    }

    proptest::proptest! {
        /// Any JSON in a report: never a panic; what parses is within the caps, and its values fit.
        #[test]
        fn arbitrary_reports_never_panic(v in arb_json()) {
            let _ = parse_report(&v);
            let _ = parse_report(&json!({"params": [v.clone()]}));
            if let Ok(specs) = parse_report(&json!({"params": v})) {
                proptest::prop_assert!(specs.len() <= MAX_PARAMS);
                for s in &specs {
                    proptest::prop_assert!(s.coerce(&s.value).as_ref() == Some(&s.value));
                    proptest::prop_assert!(s.min < s.max && s.min.is_finite() && s.max.is_finite());
                }
            }
        }

        /// Well-formed reports round-trip and every value a control can send fits.
        #[test]
        fn reports_round_trip(
            name in "[a-z_][a-z0-9_]{0,20}",
            lo in -1.0e6f64..1.0e6,
            span in 0.001f64..1.0e6,
            x in proptest::num::f64::ANY,
            kind in 0usize..5,
            opts in proptest::collection::vec("\\PC{1,12}", 1..6),
        ) {
            let e = match kind {
                0 => json!({"name": name, "kind": "number", "min": lo, "max": lo + span, "default": lo}),
                1 => json!({"name": name, "kind": "int", "min": lo.floor(), "max": lo.floor() + span.ceil() + 1.0, "default": lo.floor()}),
                2 => json!({"name": name, "kind": "bool", "default": x > 0.0}),
                3 => json!({"name": name, "kind": "choice", "options": opts, "default": opts[0]}),
                _ => json!({"name": name, "kind": "color", "default": "#123abc"}),
            };
            let specs = parse_report(&json!({"params": [e]})).unwrap();
            let again = parse_report(&json!({"params": specs.iter().map(Spec::to_json).collect::<Vec<_>>()})).unwrap();
            proptest::prop_assert_eq!(&again, &specs);
            let s = &specs[0];
            if let Some(v) = s.coerce(&json!(x)) {
                proptest::prop_assert_eq!(s.coerce(&v), Some(v.clone()));
                if let Some(f) = v.as_f64() {
                    proptest::prop_assert!(f >= s.min && f <= s.max);
                }
            }
        }
    }
}
