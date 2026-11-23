//! Recording a take of a line from the microphone.
//!
//! **Record** on a line opens the teleprompter over the app: the line large, the next one greyed below, the input's
//! level, and a count-in (3, 2, 1) before recording starts. **Stop** (or Space) keeps the take: it is resampled to
//! 48 kHz mono and written as a 32-bit float WAV in the document's takes folder (`<document> takes/` next to it; an
//! unsaved document's go to the support folder), added to the line as its newest take and made the one heard. Esc
//! throws it away. Nothing is written on the user interface's thread.
//!
//! macOS asks once whether Splinx may use the microphone. Refused, the input gives pure silence; a recording that
//! hears exactly nothing for a second and a half stops and says where to allow it.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::SplinxApp;

/// A microphone, or a stand-in for one.
pub trait Input {
    /// The latest block's level (0–1).
    fn level(&self) -> f32;
    fn rate(&self) -> u32;
    /// Samples heard so far.
    fn len(&self) -> usize;
    /// Nothing heard yet.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Samples from `from` on.
    fn since(&self, from: usize) -> Vec<f32>;
    /// Stop: the rate and everything heard.
    fn finish(self: Box<Self>) -> (u32, Vec<f32>);
}

#[cfg(not(target_arch = "wasm32"))]
impl Input for splinx_voice::audio::Mic {
    fn level(&self) -> f32 {
        splinx_voice::audio::Mic::level(self)
    }
    fn rate(&self) -> u32 {
        splinx_voice::audio::Mic::rate(self)
    }
    fn len(&self) -> usize {
        (self.seconds() * f64::from(splinx_voice::audio::Mic::rate(self))) as usize
    }
    fn since(&self, from: usize) -> Vec<f32> {
        splinx_voice::audio::Mic::since(self, from)
    }
    fn finish(self: Box<Self>) -> (u32, Vec<f32>) {
        let p = (*self).finish();
        (p.rate, p.samples)
    }
}

/// A virtual input: samples pushed by the caller (tests, and runs without a microphone).
#[derive(Clone, Default)]
pub struct Virtual {
    pub rate: u32,
    pub samples: Arc<Mutex<Vec<f32>>>,
}

impl Virtual {
    pub fn new(rate: u32) -> Virtual {
        Virtual { rate, samples: Arc::default() }
    }

    /// "Speak": add samples.
    pub fn push(&self, s: &[f32]) {
        if let Ok(mut v) = self.samples.lock() {
            v.extend_from_slice(s);
        }
    }
}

impl Input for Virtual {
    fn level(&self) -> f32 {
        self.samples.lock().map_or(0.0, |s| {
            let tail = &s[s.len().saturating_sub(1024)..];
            tail.iter().fold(0.0f32, |m, v| m.max(v.abs()))
        })
    }
    fn rate(&self) -> u32 {
        self.rate
    }
    fn len(&self) -> usize {
        self.samples.lock().map_or(0, |s| s.len())
    }
    fn since(&self, from: usize) -> Vec<f32> {
        self.samples.lock().map(|s| s.get(from..).map(<[f32]>::to_vec).unwrap_or_default()).unwrap_or_default()
    }
    fn finish(self: Box<Self>) -> (u32, Vec<f32>) {
        (self.rate, self.samples.lock().map(|s| s.clone()).unwrap_or_default())
    }
}

/// Opens an input by name (none: the default).
pub type OpenInput = Box<dyn FnMut(Option<&str>) -> Result<Box<dyn Input>, String>>;

/// Seconds a count-in beat lasts.
pub const BEAT: f64 = 0.7;
/// A take shorter than this is not kept (seconds).
pub const SHORTEST: f64 = 0.3;

/// Where a recording is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Counting in until `until` (ms).
    CountIn { until: f64 },
    /// Recording since sample `from`, started at `since` (ms).
    Recording { from: usize, since: f64 },
}

/// A recording under way.
pub struct Recording {
    pub line: u64,
    pub input: Box<dyn Input>,
    pub phase: Phase,
    /// The level over the last moments (for the meter's trail).
    pub levels: Vec<f32>,
}

/// Recording's state in the app.
#[derive(Default)]
pub struct State {
    pub recording: Option<Recording>,
    /// The input chosen (none: the system's default), and whether to count in.
    pub device: Option<String>,
    pub no_count_in: bool,
    /// Why the last recording failed or was refused.
    pub error: Option<String>,
    /// A take being written: (line, its file).
    #[cfg(not(target_arch = "wasm32"))]
    pub saving: Option<Receiver<Result<(u64, String), String>>>,
    /// Opens inputs (tests set a virtual one; none: the microphone).
    pub open: Option<OpenInput>,
    /// The inputs' names, listed once.
    pub inputs: Option<(Vec<String>, Option<String>)>,
}

/// The folder a document's takes are written to, and whether paths in it are kept relative to the document.
pub fn takes_folder(app: &SplinxApp) -> Option<(std::path::PathBuf, bool)> {
    let uid = super::assemble::doc_uid(app)?;
    let d = app.session.documents().iter().find(|d| d.uid == uid)?;
    match d.path.as_deref().map(std::path::Path::new) {
        Some(p) => {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into());
            Some((p.parent()?.join(format!("{stem} takes")), true))
        }
        None => splinx_engine::agent_workspace::support_dir().map(|s| (s.join("Takes").join(format!("document-{uid}")), false)),
    }
}

/// Start recording a take of line `id` (with a count-in unless turned off).
pub fn start(app: &mut SplinxApp, id: u64) -> Result<Value, String> {
    if app.narration.record.recording.is_some() {
        return Err("already recording".into());
    }
    let known = super::assemble::doc_uid(app)
        .and_then(|u| app.session.documents().iter().find(|d| d.uid == u))
        .and_then(|d| d.doc.narration.as_deref())
        .is_some_and(|n| n.line(id).is_some());
    if !known {
        return Err("no such line".into());
    }
    // stop playback: the speakers would be heard in the take
    if app.narration.audio.driving {
        let _ = app.run("script.timeline.play", json!({"on": false}));
    }
    let device = app.narration.record.device.clone();
    let input: Result<Box<dyn Input>, String> = match app.narration.record.open.as_mut() {
        Some(f) => f(device.as_deref()),
        None => open_mic(device.as_deref()),
    };
    let input = input.inspect_err(|e| app.narration.record.error = Some(e.clone()))?;
    let now = crate::now_ms();
    let phase = if app.narration.record.no_count_in {
        Phase::Recording { from: input.len(), since: now }
    } else {
        Phase::CountIn { until: now + 3.0 * BEAT * 1000.0 }
    };
    app.narration.record.error = None;
    app.narration.record.recording = Some(Recording { line: id, input, phase, levels: Vec::new() });
    super::select(app, Some(super::Source::Line(id)));
    Ok(json!({"recording": id, "countIn": !app.narration.record.no_count_in}))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open_mic(device: Option<&str>) -> Result<Box<dyn Input>, String> {
    splinx_voice::audio::Mic::start_on(device).map(|m| Box::new(m) as Box<dyn Input>)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn open_mic(_device: Option<&str>) -> Result<Box<dyn Input>, String> {
    Err("recording works in the desktop app".into())
}

/// Per frame: the count-in, the level trail, a refused microphone, a take written.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let now = crate::now_ms();
    let mut refused = false;
    if let Some(r) = app.narration.record.recording.as_mut() {
        if let Phase::CountIn { until } = r.phase
            && now >= until
        {
            r.phase = Phase::Recording { from: r.input.len(), since: now };
        }
        r.levels.push(r.input.level());
        if r.levels.len() > 240 {
            r.levels.remove(0);
        }
        // a refused microphone gives exact zeros
        if let Phase::Recording { from, since } = r.phase
            && now - since > 1500.0
            && now - since < 1700.0
        {
            let heard = r.input.since(from);
            refused = !heard.is_empty() && heard.iter().all(|v| *v == 0.0);
        }
        ctx.request_repaint();
    }
    if refused {
        if let Some(r) = app.narration.record.recording.take() {
            let _ = r.input.finish();
        }
        let msg = if cfg!(target_os = "macos") {
            tl!("Splinx can't hear the microphone. Allow it in System Settings › Privacy & Security › Microphone, then try again.")
        } else {
            tl!("The microphone gives only silence: check that it is connected, not muted, and that Splinx may use it.")
        };
        app.narration.record.error = Some(msg.to_string());
        app.status(msg);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(rx) = &app.narration.record.saving
        && let Ok(r) = rx.try_recv()
    {
        app.narration.record.saving = None;
        match r {
            Ok((line, file)) => {
                if let Err(e) = super::run(app, "narration.take.add", json!({"id": line, "file": file})) {
                    app.status(e);
                }
            }
            Err(e) => {
                app.narration.record.error = Some(e.clone());
                app.status(e);
            }
        }
    }
}

/// Stop recording: keep the take (written in the background, then added to the line) or throw it away.
pub fn stop(app: &mut SplinxApp, keep: bool) -> Result<Value, String> {
    let Some(r) = app.narration.record.recording.take() else { return Err("not recording".into()) };
    let from = match r.phase {
        Phase::Recording { from, .. } => from,
        Phase::CountIn { .. } => usize::MAX,
    };
    let (rate, all) = r.input.finish();
    if !keep {
        return Ok(json!({"kept": false}));
    }
    let samples: Vec<f32> = all.get(from..).map(<[f32]>::to_vec).unwrap_or_default();
    if (samples.len() as f64) < SHORTEST * f64::from(rate.max(1)) {
        let msg = tl!("That take was too short to keep.").to_string();
        app.narration.record.error = Some(msg.clone());
        return Err(msg);
    }
    let (folder, relative) = takes_folder(app).ok_or("no document to keep the take with")?;
    let name = format!("line-{}-{}.wav", r.line, chrono_stamp());
    let path = folder.join(&name);
    let stored = if relative {
        let stem = folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{stem}/{name}")
    } else {
        path.to_string_lossy().into_owned()
    };
    let seconds = samples.len() as f64 / f64::from(rate.max(1));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = channel();
        let line = r.line;
        let spawned = std::thread::Builder::new().name("splinx-take".into()).spawn(move || {
            let _ = tx.send(write_take(&path, rate, samples).map(|_| (line, stored)));
        });
        if spawned.is_err() {
            return Err("couldn't write the take".into());
        }
        app.narration.record.saving = Some(rx);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (path, stored, samples);
    Ok(json!({"kept": true, "seconds": seconds}))
}

/// A sortable stamp for a take's file name (local time isn't needed: unique and ordered is enough).
fn chrono_stamp() -> String {
    format!("{:013}", crate::now_ms() as u64)
}

/// Write a take: mono, 48 kHz, 32-bit float.
pub fn write_take(path: &std::path::Path, rate: u32, samples: Vec<f32>) -> Result<(), String> {
    let a = splinx_audio::Audio::mono(rate, samples).resampled(48_000);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("couldn't make the takes folder: {e}"))?;
    }
    let tmp = path.with_extension("wav.part");
    std::fs::write(&tmp, splinx_audio::decode::wav_f32(&a)).map_err(|e| format!("couldn't write the take: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("couldn't write the take: {e}"))
}

/// The inputs' names (listed once) and the default's.
pub fn inputs(app: &mut SplinxApp) -> (Vec<String>, Option<String>) {
    if app.narration.record.inputs.is_none() {
        #[cfg(not(target_arch = "wasm32"))]
        let list = if app.narration.record.open.is_some() { (vec!["Virtual input".to_string()], None) } else { splinx_voice::audio::inputs() };
        #[cfg(target_arch = "wasm32")]
        let list = (Vec::new(), None);
        app.narration.record.inputs = Some(list);
    }
    app.narration.record.inputs.clone().unwrap_or_default()
}

/// `narration.record.status`.
pub fn status(app: &SplinxApp) -> Value {
    let rec = app.narration.record.recording.as_ref().map(|r| {
        let (phase, seconds) = match r.phase {
            Phase::CountIn { until } => ("countIn", -((until - crate::now_ms()) / 1000.0).max(0.0)),
            Phase::Recording { from, .. } => ("recording", r.input.len().saturating_sub(from) as f64 / f64::from(r.input.rate().max(1))),
        };
        json!({"line": r.line, "phase": phase, "seconds": seconds, "level": r.input.level()})
    });
    #[cfg(not(target_arch = "wasm32"))]
    let saving = app.narration.record.saving.is_some();
    #[cfg(target_arch = "wasm32")]
    let saving = false;
    json!({"recording": rec, "saving": saving, "device": app.narration.record.device, "countIn": !app.narration.record.no_count_in, "error": app.narration.record.error})
}

/// The teleprompter over the app while recording: the line large, the next greyed below, the count-in or the
/// running time, the input's level, and Stop / Discard (Space / Esc).
pub fn show(app: &mut SplinxApp, ctx: &egui::Context) {
    use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
    let Some(r) = app.narration.record.recording.as_ref() else { return };
    let t = crate::theme::Tokens::get(ctx);
    let n = &app.narration.asm.narration;
    let line = r.line;
    let idx = n.index(line);
    let text = n.line(line).map(|l| l.text.clone()).unwrap_or_default();
    let next = idx.and_then(|i| n.lines.get(i + 1)).map(|l| l.text.clone());
    let voice = n.line(line).map(|l| l.takes.len()).unwrap_or(0);
    let phase = r.phase;
    let level = r.levels.last().copied().unwrap_or(0.0);
    let trail = r.levels.clone();
    let now = crate::now_ms();
    let (mut keep, mut discard) = (false, false);
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
            keep = true;
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
            discard = true;
        }
    });
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("narration-teleprompter")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let bg = ui.allocate_rect(screen, Sense::click());
        let p = ui.painter();
        p.rect_filled(screen, 0.0, t.panel);
        let _ = bg;
        let c = screen.center();
        let w = (screen.width() * 0.72).min(980.0);
        // where we are
        let head = match idx {
            Some(i) => format!("{} {} {} {}  ·  {} {}", tl!("Line"), i + 1, tl!("of"), n.lines.len(), tl!("take"), voice + 1),
            None => String::new(),
        };
        p.text(pos2(c.x, screen.top() + 54.0), Align2::CENTER_CENTER, head, crate::theme::semibold(13.0), t.text_dim);
        // the line, large, and the next greyed
        let g = p.layout(text, crate::theme::serif(38.0), t.text_strong, w);
        let gh = g.size().y;
        let top = c.y - 70.0 - gh / 2.0;
        p.galley(pos2(c.x - g.size().x / 2.0, top), g, t.text_strong);
        if let Some(nx) = next {
            let g2 = p.layout(nx, crate::theme::serif(22.0), t.text_dim.gamma_multiply(0.55), w);
            p.galley(pos2(c.x - g2.size().x / 2.0, top + gh + 34.0), g2, t.text_dim.gamma_multiply(0.55));
        }
        // the count-in, or the running time
        let status_y = screen.bottom() - 210.0;
        match phase {
            Phase::CountIn { until } => {
                let left = ((until - now) / 1000.0).max(0.0);
                let beat = (left / BEAT).ceil().max(1.0) as u32;
                let frac = ((left / BEAT).fract()) as f32;
                let rad = 30.0 + 6.0 * frac;
                p.circle_stroke(pos2(c.x, status_y), rad, Stroke::new(2.0, t.accent.gamma_multiply(0.4 + 0.6 * frac)));
                p.text(pos2(c.x, status_y), Align2::CENTER_CENTER, beat.to_string(), crate::theme::semibold(30.0), t.accent);
                p.text(pos2(c.x, status_y + 52.0), Align2::CENTER_CENTER, tl!("Get ready…"), FontId::proportional(13.0), t.text_dim);
            }
            Phase::Recording { since, .. } => {
                let secs = (now - since) / 1000.0;
                let pulse = 0.65 + 0.35 * ((now / 1000.0 * std::f64::consts::TAU * 0.6).sin() as f32 * 0.5 + 0.5);
                let rec = Color32::from_rgb(226, 86, 86);
                p.circle_filled(pos2(c.x - 58.0, status_y), 7.0, rec.gamma_multiply(pulse));
                p.text(
                    pos2(c.x - 44.0, status_y),
                    Align2::LEFT_CENTER,
                    format!("{} {}", tl!("Recording"), super::tracks::clock(secs)),
                    crate::theme::semibold(15.0),
                    t.text_strong,
                );
            }
        }
        // the input level: a calm bar with a trail, marks at −18, −12 and −6 dB
        let meter = Rect::from_center_size(pos2(c.x, status_y + 92.0), vec2(360.0, 8.0));
        p.rect_filled(meter, CornerRadius::same(4), t.text_dim.gamma_multiply(0.15));
        let x_of = |a: f32| meter.left() + meter.width() * ((splinx_audio::db(a) + 60.0) / 60.0).clamp(0.0, 1.0);
        let hold = trail.iter().rev().take(90).fold(0.0f32, |m, v| m.max(*v));
        let hot = splinx_audio::db(level) > -6.0;
        let fill = if hot { t.warning } else { t.track_voice };
        p.rect_filled(Rect::from_min_max(meter.min, pos2(x_of(level), meter.bottom())), CornerRadius::same(4), fill);
        p.line_segment([pos2(x_of(hold), meter.top() - 2.0), pos2(x_of(hold), meter.bottom() + 2.0)], Stroke::new(2.0, fill.gamma_multiply(0.8)));
        for db in [-18.0f32, -12.0, -6.0] {
            let x = x_of(splinx_audio::amplitude(db));
            p.line_segment([pos2(x, meter.bottom() + 4.0), pos2(x, meter.bottom() + 8.0)], Stroke::new(1.0, t.text_dim.gamma_multiply(0.6)));
            p.text(pos2(x, meter.bottom() + 18.0), Align2::CENTER_CENTER, format!("{db:.0}"), FontId::proportional(10.0), t.text_dim);
        }
        let hint = if splinx_audio::db(hold) < -40.0 && matches!(phase, Phase::Recording { .. }) {
            tl!("Very quiet: move closer or raise the input level")
        } else if splinx_audio::db(hold) > -3.0 {
            tl!("Too loud: it may clip")
        } else {
            tl!("Input level")
        };
        p.text(pos2(c.x, meter.top() - 14.0), Align2::CENTER_CENTER, hint, FontId::proportional(11.5), t.text_dim);
        // Stop and keep, Discard
        let by = screen.bottom() - 64.0;
        let keep_r = Rect::from_center_size(pos2(c.x + 86.0, by), vec2(156.0, 40.0));
        let disc_r = Rect::from_center_size(pos2(c.x - 80.0, by), vec2(128.0, 40.0));
        let kr = ui.interact(keep_r, ui.id().with("tp-keep"), Sense::click());
        let dr = ui.interact(disc_r, ui.id().with("tp-discard"), Sense::click());
        let p = ui.painter();
        p.rect_filled(keep_r, CornerRadius::same(20), if kr.hovered() { t.accent } else { t.accent.gamma_multiply(0.9) });
        p.text(keep_r.center(), Align2::CENTER_CENTER, tl!("Stop and keep"), crate::theme::semibold(14.0), Color32::WHITE);
        p.rect_stroke(
            disc_r,
            CornerRadius::same(20),
            Stroke::new(1.0, t.text_dim.gamma_multiply(if dr.hovered() { 0.9 } else { 0.5 })),
            egui::StrokeKind::Inside,
        );
        p.text(disc_r.center(), Align2::CENTER_CENTER, tl!("Discard"), FontId::proportional(14.0), t.text);
        p.text(
            pos2(c.x, by + 34.0),
            Align2::CENTER_CENTER,
            tl!("Space: stop and keep   ·   Esc: discard"),
            FontId::proportional(11.0),
            t.text_dim.gamma_multiply(0.8),
        );
        kr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Stop and keep")));
        dr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Discard")));
        keep |= kr.clicked();
        discard |= dr.clicked();
        let _ = Pos2::ZERO;
    });
    if keep {
        if let Err(e) = stop(app, true) {
            app.status(e);
        }
    } else if discard {
        let _ = stop(app, false);
    }
}
