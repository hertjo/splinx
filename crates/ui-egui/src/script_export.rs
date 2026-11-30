//! Exporting the Script panel's animation (the Timeline strip's Export…, File › Export Animation…,
//! `script.export`, the `timeline_export` MCP tool) without anyone editing the script.
//!
//! The panel's current script runs again in the background with `SPLINX_EXPORT` holding the export
//! (`{format, width, fps, bg, path, name}`) and without the live-mode variables: the Python
//! package's `Anim.preview()` then renders the export of the animation named `name` (the one the
//! timeline shows) at full frame rate and resolution with its parallel workers, instead of drawing
//! frames into the app, and the script's own `mp4()`/`gif()`/… calls write nothing. It reports on
//! stdout (`@@splinx-export {"total": n}`, `{"frame": k}`, `{"done": {path, size, frames, …}}`);
//! the status bar shows the progress, Cancel stops the process. The UI never waits for it.

use egui::{Align2, RichText, Ui, vec2};
use serde_json::{Value, json};

use crate::SplinxApp;
use crate::script::{ScriptEvent, ScriptRun};
use crate::theme::Tokens;

/// The prefix of the package's progress lines.
pub const PREFIX: &str = "@@splinx-export ";
/// Error lines kept from an export's stderr.
const MAX_ERRORS: usize = 30;

/// A file format the export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Mp4,
    Gif,
    Webp,
    Frames,
    /// ProRes 4444 QuickTime with an alpha channel (for video editors).
    Mov,
    /// VP9 WebM with an alpha channel (for browsers).
    Webm,
}

impl Format {
    pub const ALL: [Format; 6] = [Format::Mp4, Format::Gif, Format::Webp, Format::Frames, Format::Mov, Format::Webm];

    pub fn id(self) -> &'static str {
        match self {
            Format::Mp4 => "mp4",
            Format::Gif => "gif",
            Format::Webp => "webp",
            Format::Frames => "frames",
            Format::Mov => "mov",
            Format::Webm => "webm",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id().eq_ignore_ascii_case(id.trim()) || (id.trim().eq_ignore_ascii_case("png") && *f == Format::Frames))
    }

    /// The file's extension (none: a folder of PNG files).
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Format::Mp4 => Some("mp4"),
            Format::Gif => Some("gif"),
            Format::Webp => Some("webp"),
            Format::Frames => None,
            Format::Mov => Some("mov"),
            Format::Webm => Some("webm"),
        }
    }

    /// It keeps transparency.
    pub fn transparent(self) -> bool {
        matches!(self, Format::Webp | Format::Frames | Format::Mov | Format::Webm)
    }

    /// It carries sound (and captions): the narration is mixed into it.
    pub fn has_sound(self) -> bool {
        matches!(self, Format::Mp4 | Format::Mov | Format::Webm)
    }

    /// A format made for transparency: its background is transparent unless asked otherwise.
    pub fn alpha_video(self) -> bool {
        matches!(self, Format::Mov | Format::Webm)
    }
}

/// A choice of the Export dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub format: Format,
    /// Pixels wide (none: the animation's own size, 1 px per pt).
    pub width: Option<u32>,
}

pub const PRESETS: [Preset; 7] = [
    Preset { id: "mp4-1080p", label: "MP4 · 1080p", format: Format::Mp4, width: Some(1920) },
    Preset { id: "mp4-4k", label: "MP4 · 4K (3840 × 2160)", format: Format::Mp4, width: Some(3840) },
    Preset { id: "gif", label: "GIF", format: Format::Gif, width: None },
    Preset { id: "webp", label: "WebP · 1080p", format: Format::Webp, width: Some(1920) },
    Preset { id: "frames", label: "PNG frames · 1080p", format: Format::Frames, width: Some(1920) },
    Preset { id: "mov", label: "ProRes 4444 with alpha · 1080p", format: Format::Mov, width: Some(1920) },
    Preset { id: "webm", label: "WebM with alpha · 1080p", format: Format::Webm, width: Some(1920) },
];

/// What goes under the art.
#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    /// The artboard's white.
    Document,
    /// None, where the format keeps transparency (WebP, PNG frames, ProRes 4444, WebM).
    Transparent,
    /// A colour, `#rrggbb`.
    Color(String),
}

impl Background {
    pub fn id(&self) -> String {
        match self {
            Background::Document => "document".into(),
            Background::Transparent => "transparent".into(),
            Background::Color(c) => c.clone(),
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        match s {
            "" | "document" => Ok(Background::Document),
            "transparent" | "none" => Ok(Background::Transparent),
            c if c.len() == 7 && c.starts_with('#') && c.chars().skip(1).all(|ch| ch.is_ascii_hexdigit()) => {
                Ok(Background::Color(c.to_ascii_lowercase()))
            }
            other => Err(format!("bg must be document, transparent or #rrggbb, not {other:?}")),
        }
    }
}

/// One export to make.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpec {
    pub format: Format,
    pub width: Option<u32>,
    pub fps: f64,
    pub bg: Background,
    pub path: String,
    /// The animation (the timeline's).
    pub name: String,
    /// The Narration panel's lines, holds and track levels ([`crate::narration::export_spec`]); none: no panel
    /// narration.
    pub narration: Option<Value>,
}

impl ExportSpec {
    /// The value of `SPLINX_EXPORT`.
    pub fn env(&self) -> String {
        let mut v = json!({"format": self.format.id(), "fps": self.fps, "bg": self.bg.id(), "path": self.path, "name": self.name});
        if let Some(w) = self.width {
            v["width"] = json!(w);
        }
        if let Some(n) = &self.narration {
            v["narration"] = n.clone();
        }
        v.to_string()
    }
}

/// `~/Desktop` (else the home folder, else the working folder).
pub(crate) fn desktop() -> String {
    match std::env::var("HOME").ok().filter(|h| !h.is_empty()) {
        Some(home) => {
            let d = std::path::Path::new(&home).join("Desktop");
            if d.is_dir() { d.to_string_lossy().into_owned() } else { home }
        }
        None => ".".into(),
    }
}

/// Where an export of `name` goes by default: `~/Desktop/<name>.<ext>` (`<name>-frames` for PNG frames).
pub fn default_path(name: &str, format: Format) -> String {
    let safe: String = name.chars().map(|c| if c == '/' || c == '\\' || c == ':' { '-' } else { c }).collect();
    let file = match format.extension() {
        Some(ext) => format!("{safe}.{ext}"),
        None => format!("{safe}-frames"),
    };
    std::path::Path::new(&desktop()).join(file).to_string_lossy().into_owned()
}

/// `path` with `~` expanded and the format's extension when it has none.
fn normalize_path(path: &str, format: Format) -> String {
    let mut p = path.trim().to_string();
    if let Some(rest) = p.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        p = format!("{home}/{rest}");
    }
    if let Some(ext) = format.extension()
        && std::path::Path::new(&p).extension().is_none()
    {
        p = format!("{p}.{ext}");
    }
    p
}

/// The export `p` asks for (`{format?, preset?, width?, fps?, bg?, path?}`) of the timeline's animation.
pub fn spec_from(app: &SplinxApp, p: &Value) -> Result<ExportSpec, String> {
    let tl = &app.script.timeline;
    if tl.doc.is_none() || tl.name.is_empty() {
        return Err("No animation to export: run an animation script in the Script panel first (its timeline names the animation)".into());
    }
    let preset = match p.get("preset").and_then(Value::as_str) {
        None => None,
        Some(id) => {
            let id = id.trim().to_ascii_lowercase();
            let found = PRESETS.iter().find(|x| x.id == id).copied().or(match id.as_str() {
                "1080p" | "hd" => Some(Preset { id: "1080p", label: "1080p", format: Format::Mp4, width: Some(1920) }),
                "4k" | "uhd" => Some(Preset { id: "4k", label: "4K", format: Format::Mp4, width: Some(3840) }),
                _ => None,
            });
            Some(found.ok_or_else(|| format!("preset must be 1080p, 4k or one of {}", PRESETS.map(|x| x.id).join(", ")))?)
        }
    };
    let format = match p.get("format").and_then(Value::as_str) {
        Some(f) => Format::from_id(f).ok_or("format must be mp4, gif, webp, frames, mov or webm")?,
        None => preset.map_or(Format::Mp4, |x| x.format),
    };
    let width = match p.get("width") {
        None | Some(Value::Null) => preset.and_then(|x| x.width).or(if format == Format::Gif { None } else { Some(1920) }),
        Some(v) => Some(v.as_u64().filter(|w| (16..=8192).contains(w)).ok_or("width must be 16 to 8192 pixels")? as u32),
    };
    let fps = match p.get("fps") {
        None | Some(Value::Null) => {
            if tl.fps.is_finite() && tl.fps > 0.0 {
                tl.fps.round().clamp(1.0, 240.0)
            } else {
                30.0
            }
        }
        Some(v) => v.as_f64().filter(|f| f.is_finite() && (1.0..=240.0).contains(f)).ok_or("fps must be 1 to 240")?,
    };
    let bg = match p.get("bg").and_then(Value::as_str) {
        Some(b) => Background::parse(b)?,
        None if format.alpha_video() => Background::Transparent,
        None => Background::Document,
    };
    if bg == Background::Transparent && !format.transparent() {
        return Err(format!("{} has no transparency: use bg document or a colour (WebP, PNG frames, mov and webm keep it)", format.id()));
    }
    let path = match p.get("path").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
        Some(path) => normalize_path(path, format),
        None => default_path(&tl.name, format),
    };
    // the panel's narration is mixed in with the script's own sounds and captions
    // (formats without sound keep the holds: the animation waits for the narration all the same)
    let captions = match p.get("captions").and_then(Value::as_str) {
        None => "track",
        Some(c @ ("track" | "burn" | "none")) => c,
        Some(c) => return Err(format!("captions: track (a subtitle track), burn (drawn on the frames) or none, not {c:?}")),
    };
    let narration = crate::narration::export_spec(app, format.has_sound(), captions)?;
    Ok(ExportSpec { format, width, fps, bg, path, name: tl.name.clone(), narration })
}

/// An export under way.
pub struct Job {
    pub id: u64,
    run: ScriptRun,
    pub spec: ExportSpec,
    pub total: usize,
    pub frames: usize,
    pub started: f64,
    done: Option<Value>,
    errors: Vec<String>,
}

/// The Export dialog's fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub preset: usize,
    pub fps: f64,
    /// `document`, `transparent` or `custom`.
    pub bg: &'static str,
    pub color: String,
    pub path: String,
    /// The captions: `track` (a subtitle track), `burn` (drawn on the frames) or `none`.
    pub captions: &'static str,
    pub error: Option<String>,
}

/// The exports' state in the app.
#[derive(Default)]
pub struct ExportState {
    pub job: Option<Job>,
    /// The last export's outcome (`script.export.status`).
    pub last: Option<Value>,
    pub dialog: Option<Dialog>,
    next_id: u64,
}

/// Start `spec` → `{id, path}`.
pub fn start(app: &mut SplinxApp, spec: ExportSpec) -> Result<Value, String> {
    if app.script.export.job.is_some() {
        return Err("An export is running: wait for it or cancel it (script.export.cancel)".into());
    }
    if let Some(dir) = std::path::Path::new(&spec.path).parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        return Err(format!("The folder {} doesn't exist", dir.display()));
    }
    let mut job = crate::script::job(app, 0);
    job.export = Some(spec.env());
    let Some(run_script) = app.services.run_script.as_mut() else { return Err(tl!("Scripts run in the desktop app.").to_string()) };
    let run = run_script(&job)?;
    let state = &mut app.script.export;
    state.next_id += 1;
    let id = state.next_id;
    let path = spec.path.clone();
    state.job = Some(Job { id, run, spec, total: 0, frames: 0, started: crate::now_ms(), done: None, errors: vec![] });
    app.ui.status = format!("{} {}…", tl!("Exporting"), file_name(&path));
    Ok(json!({"id": id, "path": path, "state": "running"}))
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Stop the export under way. Returns whether one was.
pub fn cancel(app: &mut SplinxApp) -> bool {
    let Some(mut job) = app.script.export.job.take() else { return false };
    (job.run.stop)();
    let secs = (crate::now_ms() - job.started) / 1000.0;
    app.script.export.last =
        Some(json!({"id": job.id, "state": "cancelled", "path": job.spec.path, "frames": job.frames, "total": job.total, "seconds": secs}));
    app.ui.status = tl!("Export cancelled").to_string();
    true
}

/// Take the export's output (once a frame).
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(job) = app.script.export.job.as_mut() else { return };
    let mut exit = None;
    let mut changed = false;
    while let Ok(e) = job.run.events.try_recv() {
        match e {
            ScriptEvent::Stdout(line) => {
                let Some(rest) = line.trim_end().strip_prefix(PREFIX) else { continue };
                let Ok(v) = serde_json::from_str::<Value>(rest) else { continue };
                if let Some(n) = v.get("total").and_then(Value::as_u64) {
                    job.total = n as usize;
                }
                if v.get("frame").is_some() {
                    job.frames += 1;
                    changed = true;
                }
                if let Some(d) = v.get("done") {
                    job.done = Some(d.clone());
                }
            }
            ScriptEvent::Stderr(line) => {
                if !line.trim().is_empty() {
                    job.errors.push(line.chars().take(500).collect());
                    let extra = job.errors.len().saturating_sub(MAX_ERRORS);
                    job.errors.drain(..extra);
                }
            }
            ScriptEvent::Exit(code) => exit = Some(code),
        }
    }
    if changed {
        let label = file_name(&job.spec.path);
        app.ui.status = if job.total > 0 {
            format!("{} {label} · {} / {} {}", tl!("Exporting"), job.frames.min(job.total), job.total, tl!("frames"))
        } else {
            format!("{} {label}…", tl!("Exporting"))
        };
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
    let Some(code) = exit else { return };
    let Some(job) = app.script.export.job.take() else { return };
    let secs = (crate::now_ms() - job.started) / 1000.0;
    let outcome = match (&job.done, code) {
        (Some(done), Some(0)) => {
            let mut v = done.clone();
            v["id"] = json!(job.id);
            v["state"] = json!("done");
            v["seconds"] = json!((secs * 10.0).round() / 10.0);
            app.ui.status = format!("{} {} ({:.1} s)", tl!("Exported"), file_name(&job.spec.path), secs);
            v
        }
        _ => {
            let error = if job.done.is_none() && code == Some(0) {
                format!(
                    "The script ran without exporting: no animation named {:?} reached preview() (run it in the Script panel and check its timeline)",
                    job.spec.name
                )
            } else {
                job.errors.iter().rev().find(|l| !l.starts_with(' ')).or(job.errors.last()).cloned().unwrap_or_else(|| format!("exit code {code:?}"))
            };
            app.ui.status = format!("{} {}", tl!("Export failed:"), error);
            json!({"id": job.id, "state": "failed", "path": job.spec.path, "error": error, "log": job.errors, "seconds": secs})
        }
    };
    app.script.export.last = Some(outcome);
}

/// `script.export.status {id?}`: the export under way or the last one.
pub fn status(app: &SplinxApp, id: Option<u64>) -> Value {
    if let Some(job) = &app.script.export.job
        && id.is_none_or(|i| i == job.id)
    {
        return json!({
            "id": job.id,
            "state": "running",
            "path": job.spec.path,
            "format": job.spec.format.id(),
            "frames": job.frames,
            "total": job.total,
            "seconds": (crate::now_ms() - job.started) / 1000.0,
        });
    }
    match &app.script.export.last {
        Some(v) if id.is_none_or(|i| v["id"].as_u64() == Some(i)) => v.clone(),
        _ => json!({"state": "idle"}),
    }
}

/// `script.export*` commands; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "script.export" => spec_from(app, p).and_then(|spec| start(app, spec)),
        "script.export.status" => Ok(status(app, p.get("id").and_then(Value::as_u64))),
        "script.export.cancel" => Ok(json!({"cancelled": cancel(app)})),
        "script.export.dialog" => open_dialog(app).map(|_| json!({"open": true})),
        _ => return None,
    })
}

/// Open the Export dialog for the timeline's animation.
pub fn open_dialog(app: &mut SplinxApp) -> Result<(), String> {
    let spec = spec_from(app, &json!({}))?;
    app.script.export.dialog = Some(Dialog {
        preset: 0,
        fps: spec.fps,
        bg: "document",
        color: "#ffffff".into(),
        path: default_path(&spec.name, Format::Mp4),
        captions: "track",
        error: None,
    });
    Ok(())
}

/// The dialog's request as `script.export` parameters.
fn dialog_params(d: &Dialog) -> Value {
    let preset = PRESETS.get(d.preset).copied().unwrap_or(PRESETS[0]);
    let bg = match d.bg {
        "custom" => d.color.clone(),
        other => other.to_string(),
    };
    json!({"preset": preset.id, "fps": d.fps, "bg": bg, "path": d.path, "captions": d.captions})
}

/// The Export dialog (a small window), when open.
pub fn show_dialog(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(mut d) = app.script.export.dialog.clone() else { return };
    let t = Tokens::get(ctx);
    let name = app.script.timeline.name.clone();
    let mut open = true;
    let mut go = false;
    let mut close = false;
    egui::Window::new(tl!("Export Animation"))
        .id(egui::Id::new("script-export-dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(380.0)
        .show(ctx, |ui: &mut Ui| {
            ui.label(RichText::new(&name).size(12.0).color(t.text_dim));
            ui.add_space(6.0);
            egui::Grid::new("script-export-grid").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                ui.label(tl!("Format"));
                let before = d.preset;
                egui::ComboBox::from_id_salt("script-export-preset")
                    .selected_text(tl!(PRESETS.get(d.preset).map_or("", |x| x.label)))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for (i, x) in PRESETS.iter().enumerate() {
                            ui.selectable_value(&mut d.preset, i, tl!(x.label));
                        }
                    });
                let format = PRESETS.get(d.preset).map_or(Format::Mp4, |x| x.format);
                if d.preset != before {
                    // The file follows the format.
                    let old = PRESETS.get(before).map_or(Format::Mp4, |x| x.format);
                    if d.path == default_path(&name, old) {
                        d.path = default_path(&name, format);
                    }
                    if d.bg == "transparent" && !format.transparent() {
                        d.bg = "document";
                    }
                    if format.alpha_video() && d.bg == "document" {
                        d.bg = "transparent"; // what ProRes 4444 and WebM with alpha are for
                    }
                }
                ui.end_row();
                ui.label(tl!("Frame rate"));
                ui.add(egui::DragValue::new(&mut d.fps).range(1.0..=240.0).speed(0.5).suffix(" fps"));
                ui.end_row();
                ui.label(tl!("Background"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.bg, "document", tl!("Document"));
                    ui.add_enabled_ui(format.transparent(), |ui| {
                        ui.radio_value(&mut d.bg, "transparent", tl!("Transparent"))
                            .on_disabled_hover_text(tl!("WebP, PNG frames, ProRes 4444 and WebM keep transparency"));
                    });
                    ui.radio_value(&mut d.bg, "custom", tl!("Colour"));
                    if d.bg == "custom" {
                        ui.add(egui::TextEdit::singleline(&mut d.color).desired_width(70.0).font(crate::theme::mono(12.0)));
                    }
                });
                ui.end_row();
                if !app.narration.asm.cues.is_empty() {
                    ui.label(tl!("Captions"));
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(format.has_sound(), |ui| {
                            ui.radio_value(&mut d.captions, "track", tl!("Subtitle track"))
                                .on_hover_text(tl!("Closed captions: a track viewers turn on or off"))
                                .on_disabled_hover_text(tl!("MP4, MOV and WebM carry a subtitle track"));
                        });
                        ui.radio_value(&mut d.captions, "burn", tl!("Burnt in"))
                            .on_hover_text(tl!("Open captions: drawn on the frames in the caption style"));
                        ui.radio_value(&mut d.captions, "none", tl!("None"));
                    });
                    ui.end_row();
                }
                ui.label(tl!("Save to"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.path).desired_width(220.0));
                    if ui.button(tl!("Choose…")).clicked()
                        && let Some(pick) = app.services.pick_save.as_mut()
                    {
                        let file = file_name(&d.path);
                        let folder = std::path::Path::new(&d.path).parent().map(|p| p.to_string_lossy().into_owned());
                        if let Some(p) = pick(&crate::FilePick { name: file, folder, filters: vec![] }) {
                            d.path = p;
                        }
                    }
                });
                ui.end_row();
            });
            if let Some(e) = &d.error {
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(e).size(11.5).color(t.error)).wrap());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new(tl!("Export")).strong())).clicked() {
                        go = true;
                    }
                    if ui.button(tl!("Cancel")).clicked() {
                        close = true;
                    }
                });
            });
        });
    if go {
        match app.run("script.export", dialog_params(&d)) {
            Ok(_) => close = true,
            Err(e) => d.error = Some(e),
        }
    }
    app.script.export.dialog = if close || !open { None } else { Some(d) };
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::script::ScriptJob;

    type Jobs = Arc<Mutex<Vec<ScriptJob>>>;

    /// An app whose scripts "run" in a fake runner: the test plays the process's output.
    fn app() -> (SplinxApp, Jobs, Arc<Mutex<Option<Sender<ScriptEvent>>>>) {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let jobs: Jobs = Arc::default();
        let tx: Arc<Mutex<Option<Sender<ScriptEvent>>>> = Arc::default();
        let (j, t) = (jobs.clone(), tx.clone());
        app.services.run_script = Some(Box::new(move |job: &ScriptJob| {
            j.lock().unwrap().push(job.clone());
            let (s, events) = std::sync::mpsc::channel();
            *t.lock().unwrap() = Some(s);
            Ok(ScriptRun { path: "/tmp/x.py".into(), events, stop: Box::new(|| {}) })
        }));
        (app, jobs, tx)
    }

    fn with_timeline(app: &mut SplinxApp) {
        app.script.timeline.doc = Some(1);
        app.script.timeline.name = "wave".into();
        app.script.timeline.fps = 24.0;
    }

    #[test]
    fn specs_follow_presets_and_defaults() {
        let (mut app, _, _) = app();
        assert!(spec_from(&app, &json!({})).unwrap_err().contains("run an animation script"));
        with_timeline(&mut app);
        let s = spec_from(&app, &json!({})).unwrap();
        assert_eq!((s.format, s.width, s.fps, s.bg.clone()), (Format::Mp4, Some(1920), 24.0, Background::Document));
        assert!(std::path::Path::new(&s.path).ends_with("wave.mp4"), "{}", s.path);
        let s = spec_from(&app, &json!({"preset": "4k", "fps": 60, "path": "/tmp/out"})).unwrap();
        assert_eq!((s.format, s.width, s.fps, s.path.as_str()), (Format::Mp4, Some(3840), 60.0, "/tmp/out.mp4"));
        let s = spec_from(&app, &json!({"format": "webp", "bg": "transparent"})).unwrap();
        assert_eq!(s.bg, Background::Transparent);
        let s = spec_from(&app, &json!({"format": "mov"})).unwrap();
        assert_eq!((s.format, s.bg.clone(), s.width), (Format::Mov, Background::Transparent, Some(1920)), "alpha video: transparent");
        assert!(std::path::Path::new(&s.path).ends_with("wave.mov"), "{}", s.path);
        let s = spec_from(&app, &json!({"preset": "webm", "bg": "document", "path": "/tmp/clip"})).unwrap();
        assert_eq!((s.format, s.bg.clone(), s.path.as_str()), (Format::Webm, Background::Document, "/tmp/clip.webm"));
        let env: Value = serde_json::from_str(&spec_from(&app, &json!({"preset": "mov"})).unwrap().env()).unwrap();
        assert_eq!((env["format"].as_str(), env["bg"].as_str()), (Some("mov"), Some("transparent")));
        let s = spec_from(&app, &json!({"preset": "frames", "bg": "#FF0000"})).unwrap();
        assert!(std::path::Path::new(&s.path).ends_with("wave-frames") && s.bg == Background::Color("#ff0000".into()));
        assert_eq!(spec_from(&app, &json!({"format": "gif"})).unwrap().width, None, "a GIF keeps the animation's size");
        for bad in [
            json!({"format": "avi"}),
            json!({"preset": "8k"}),
            json!({"fps": 0}),
            json!({"width": 3}),
            json!({"bg": "red"}),
            json!({"format": "mp4", "bg": "transparent"}),
        ] {
            assert!(spec_from(&app, &bad).is_err(), "{bad}");
        }
        let env: Value = serde_json::from_str(&spec_from(&app, &json!({"preset": "4k"})).unwrap().env()).unwrap();
        assert_eq!(env["width"], 3840);
        assert_eq!((env["format"].as_str(), env["name"].as_str(), env["bg"].as_str()), (Some("mp4"), Some("wave"), Some("document")));
    }

    #[test]
    fn the_export_runs_the_script_in_export_mode_and_reports_its_progress() {
        let (mut app, jobs, tx) = app();
        with_timeline(&mut app);
        app.ui.script.text = "import splinx\n".into();
        let ctx = egui::Context::default();
        // a folder that exists on every system
        let out = |name: &str| std::env::temp_dir().join(name).to_string_lossy().into_owned();
        let v = app.run("script.export", json!({"preset": "4k", "path": out("wave.mp4")})).unwrap();
        assert_eq!(v["state"], "running");
        let job = jobs.lock().unwrap()[0].clone();
        assert_eq!(job.text, "import splinx\n", "the panel's current script, unedited");
        let env: Value = serde_json::from_str(job.export.as_deref().unwrap()).unwrap();
        assert_eq!((env["width"].as_u64(), env["path"].as_str()), (Some(3840), Some(out("wave.mp4").as_str())));
        assert!(app.run("script.export", json!({})).is_err(), "one at a time");
        let send = |e: ScriptEvent| tx.lock().unwrap().as_ref().unwrap().send(e).unwrap();
        send(ScriptEvent::Stdout(format!("{PREFIX}{}", json!({"total": 4, "name": "wave"}))));
        send(ScriptEvent::Stdout("an ordinary line".into()));
        for k in [2, 1] {
            send(ScriptEvent::Stdout(format!("{PREFIX}{}", json!({"frame": k}))));
        }
        poll(&mut app, &ctx);
        let st = app.run("script.export.status", json!({})).unwrap();
        assert_eq!((st["state"].as_str(), st["frames"].as_u64(), st["total"].as_u64()), (Some("running"), Some(2), Some(4)));
        assert!(app.ui.status.contains("2 / 4"), "{}", app.ui.status);
        let done = json!({"path": out("wave.mp4"), "frames": 4, "fps": 24, "width": 3840, "height": 2160, "size": 1000, "duration": 1.0});
        send(ScriptEvent::Stdout(format!("{PREFIX}{}", json!({"done": done}))));
        send(ScriptEvent::Exit(Some(0)));
        poll(&mut app, &ctx);
        let st = app.run("script.export.status", json!({"id": v["id"]})).unwrap();
        assert_eq!((st["state"].as_str(), st["width"].as_u64(), st["size"].as_u64()), (Some("done"), Some(3840), Some(1000)));
        assert!(app.ui.status.starts_with("Exported wave.mp4"), "{}", app.ui.status);
        // A script that never exports, and one that fails.
        app.run("script.export", json!({"path": out("w2.mp4")})).unwrap();
        send(ScriptEvent::Exit(Some(0)));
        poll(&mut app, &ctx);
        assert!(app.run("script.export.status", json!({})).unwrap()["error"].as_str().unwrap().contains("no animation named \"wave\""));
        app.run("script.export", json!({"path": out("w3.mp4")})).unwrap();
        send(ScriptEvent::Stderr("Traceback (most recent call last):".into()));
        send(ScriptEvent::Stderr("  File \"x.py\", line 3".into()));
        send(ScriptEvent::Stderr("RuntimeError: mp4() needs ffmpeg".into()));
        send(ScriptEvent::Exit(Some(1)));
        poll(&mut app, &ctx);
        assert_eq!(app.run("script.export.status", json!({})).unwrap()["error"], "RuntimeError: mp4() needs ffmpeg");
        // Cancel.
        app.run("script.export", json!({"path": out("w4.mp4")})).unwrap();
        assert_eq!(app.run("script.export.cancel", json!({})).unwrap()["cancelled"], true);
        assert_eq!(app.run("script.export.status", json!({})).unwrap()["state"], "cancelled");
        assert!(app.run("script.export", json!({"path": "/nonexistent-folder/x.mp4"})).unwrap_err().contains("doesn't exist"));
    }

    #[test]
    fn the_dialog_opens_for_the_timelines_animation() {
        let (mut app, jobs, _) = app();
        assert!(app.run("script.export.dialog", json!({})).is_err());
        with_timeline(&mut app);
        app.run("script.export.dialog", json!({})).unwrap();
        let d = app.script.export.dialog.clone().unwrap();
        assert_eq!((d.preset, d.fps, d.bg), (0, 24.0, "document"));
        let p = dialog_params(&Dialog { preset: 1, bg: "custom", color: "#112233".into(), path: "/tmp/a.mp4".into(), captions: "burn", ..d });
        assert_eq!(p, json!({"preset": "mp4-4k", "fps": 24.0, "bg": "#112233", "path": "/tmp/a.mp4", "captions": "burn"}));
        // In a frame: it lays out.
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))), ..Default::default() };
            ctx.run_ui(input, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            })
            .textures_delta
            .clear();
        }
        assert!(app.script.export.dialog.is_some() && jobs.lock().unwrap().is_empty());
    }
}
