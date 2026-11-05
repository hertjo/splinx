//! Voice in the Agent panel: talk instead of typing, and hear the answers.
//!
//! - **Dictation.** The mic button, or holding ⌥ Space, records; letting go (or a second click) sends the recording to
//!   the chosen speech to text — Wispr Flow's Voice API, OpenAI or ElevenLabs — with the words it should know
//!   (Splinx's terms, the user's own) and the conversation so far, and the text goes into the input; when held, it is
//!   sent at once (Send when I let go). "Wispr Flow app" leaves the listening to the Wispr Flow app on this computer:
//!   the input is focused for it to type into, and what it types is sent once it has finished.
//! - **Replies read aloud.** With Speak replies on, the agent's answer is read sentence by sentence as it streams in
//!   (no code, tables or maths), in the computer's voice or OpenAI's or ElevenLabs'. Starting to talk, or sending a
//!   message, stops it.
//!
//! API keys come from `WISPR_API_KEY`, `OPENAI_API_KEY` and `ELEVENLABS_API_KEY` when set, else from the Voice
//! Settings (kept in the support folder, readable by this user only). `agent.voice.*` commands drive all of it.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, channel};

use egui::{Align, Color32, CornerRadius, Key, Layout, Modifiers, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};
use splinx_voice::audio::{Mic, Player};
use splinx_voice::speaker::Speaker;
use splinx_voice::{Context, Listen, Talk};

use crate::SplinxApp;
use crate::icons;
use crate::theme::Tokens;

pub use super::VoicePrefs;

/// The dictation engines: (id, name).
pub(crate) const DICTATION: &[(&str, &str)] = &[
    ("local", "This computer (Whisper)"),
    ("wispr", "Wispr Flow (API key)"),
    ("wispr-app", "Wispr Flow app"),
    ("openai", "OpenAI"),
    ("elevenlabs", "ElevenLabs Scribe"),
];

/// Where the local speech models are kept.
pub fn models_dir() -> Option<std::path::PathBuf> {
    splinx_engine::agent_workspace::support_dir().map(|d| d.join("voice-models"))
}

/// A model download: which, its progress, and how it ended (None while it runs).
type Download = (String, splinx_voice::local::Progress, Option<Result<(), String>>);
static DOWNLOAD: std::sync::Mutex<Option<Download>> = std::sync::Mutex::new(None);

/// Start downloading the local model `id` (one at a time).
pub fn download(id: &str) -> Result<(), String> {
    let m = splinx_voice::local::model(id).ok_or_else(|| format!("model `{id}`: fast, good or best"))?;
    let dir = models_dir().ok_or("no support folder")?;
    let mut d = DOWNLOAD.lock().map_err(|_| "busy")?;
    if d.as_ref().is_some_and(|x| x.2.is_none()) {
        return Err("a model is downloading already".into());
    }
    let progress = splinx_voice::local::Progress::default();
    *d = Some((id.to_string(), progress.clone(), None));
    drop(d);
    std::thread::Builder::new()
        .name("splinx-model-download".into())
        .spawn(move || {
            let r = splinx_voice::local::download(&dir, m, &progress).map(|_| ());
            if let Ok(mut d) = DOWNLOAD.lock()
                && let Some(x) = d.as_mut()
            {
                x.2 = Some(r);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// A download's state: (model, share done 0–1, how it ended: None while it runs).
pub type DownloadStatus = (String, f32, Option<Result<(), String>>);

/// The download under way or last finished.
pub fn download_status() -> Option<DownloadStatus> {
    DOWNLOAD.lock().ok()?.as_ref().map(|(id, p, r)| (id.clone(), p.fraction(), r.clone()))
}

/// Stop the download under way.
pub fn cancel_download() {
    if let Ok(d) = DOWNLOAD.lock()
        && let Some((_, p, None)) = d.as_ref()
    {
        p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Is the local model `id` downloaded?
pub fn has_model(id: &str) -> bool {
    match (splinx_voice::local::model(id), models_dir()) {
        (Some(m), Some(dir)) => splinx_voice::local::downloaded(&dir, m),
        _ => false,
    }
}
/// The voices: (id, name).
pub const VOICES: &[(&str, &str)] = &[("system", "This computer's voice"), ("openai", "OpenAI"), ("elevenlabs", "ElevenLabs")];
/// OpenAI's voices.
pub const OPENAI_VOICES: &[&str] =
    &["coral", "marin", "cedar", "alloy", "ash", "ballad", "echo", "fable", "nova", "onyx", "sage", "shimmer", "verse"];

/// Words dictation is told about: Splinx's names and terms it would otherwise mishear.
const WORDS: &[&str] = &[
    "Splinx",
    "artboard",
    "Pathfinder",
    "ray traced",
    "raytraced",
    "path tracing",
    "Gaussian splat",
    "splats",
    "glTF",
    "SVG",
    "PDF",
    "LaTeX",
    "Bézier",
    "turntable",
    "isosurface",
    "smokeTime",
    "Henyey-Greenstein",
    "equiangular",
    "denoiser",
    "caustics",
    "Kokoro",
    "Wispr Flow",
    "MCP",
    "Inspector",
    "Timeline",
    "Script panel",
    "matplotlib",
    "numpy",
];

/// The services a key is kept for: (id, environment variable, name).
pub const SERVICES: &[(&str, &str, &str)] =
    &[("wispr", "WISPR_API_KEY", "Wispr Flow"), ("openai", "OPENAI_API_KEY", "OpenAI"), ("elevenlabs", "ELEVENLABS_API_KEY", "ElevenLabs")];

fn keys_file() -> Option<std::path::PathBuf> {
    splinx_engine::agent_workspace::support_dir().map(|d| d.join("voice-keys.json"))
}

/// A service's API key: its environment variable, else the one saved in Voice Settings.
pub fn key(service: &str) -> Option<String> {
    let var = SERVICES.iter().find(|s| s.0 == service)?.1;
    if let Some(k) = std::env::var(var).ok().filter(|k| !k.trim().is_empty()) {
        return Some(k.trim().to_string());
    }
    let saved: Value = serde_json::from_slice(&std::fs::read(keys_file()?).ok()?).ok()?;
    saved.get(service).and_then(Value::as_str).filter(|k| !k.is_empty()).map(str::to_string)
}

/// Where a service's key comes from: "env", "saved" or none.
pub fn key_source(service: &str) -> Option<&'static str> {
    let var = SERVICES.iter().find(|s| s.0 == service)?.1;
    if std::env::var(var).ok().is_some_and(|k| !k.trim().is_empty()) {
        return Some("env");
    }
    key(service).map(|_| "saved")
}

/// Save (or, empty, forget) a service's key, in a file only this user can read.
pub fn set_key(service: &str, value: &str) -> Result<(), String> {
    if !SERVICES.iter().any(|s| s.0 == service) {
        return Err(format!("service `{service}`: wispr, openai or elevenlabs"));
    }
    let path = keys_file().ok_or("no support folder")?;
    let mut saved: serde_json::Map<String, Value> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if value.trim().is_empty() {
        saved.remove(service);
    } else {
        saved.insert(service.into(), json!(value.trim()));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&saved).unwrap_or_default()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The speech to text the settings ask for.
pub fn listen_of(p: &VoicePrefs) -> Result<Listen, String> {
    let need = |s: &str| {
        key(s)
            .ok_or_else(|| format!("add a {} API key in Voice Settings (or set {})", name(s), SERVICES.iter().find(|x| x.0 == s).map_or("", |x| x.1)))
    };
    Ok(match p.dictation.as_str() {
        "local" => {
            let m = splinx_voice::local::model(&p.local_model).unwrap_or(splinx_voice::local::MODELS[1]);
            let dir = models_dir().ok_or("no support folder")?;
            if !splinx_voice::local::downloaded(&dir, m) {
                return Err(format!("download the speech model first (Voice Settings › {}, {} MB)", m.name, m.mb));
            }
            Listen::Local { model: splinx_voice::local::path(&dir, m), english: m.english }
        }
        "wispr" => Listen::Wispr { key: need("wispr")? },
        "elevenlabs" => Listen::ElevenLabs { key: need("elevenlabs")? },
        "wispr-app" => return Err("the Wispr Flow app listens on its own".into()),
        _ => Listen::OpenAi { key: need("openai")?, model: p.openai_listen_model.clone() },
    })
}

/// The voice the settings ask for.
pub fn talk_of(p: &VoicePrefs) -> Result<Talk, String> {
    let need = |s: &str| key(s).ok_or_else(|| format!("add a {} API key in Voice Settings, or use this computer's voice", name(s)));
    Ok(match p.voice.as_str() {
        "openai" => Talk::OpenAi { key: need("openai")?, model: p.openai_tts_model.clone(), voice: p.openai_voice.clone(), speed: p.speed },
        "elevenlabs" => Talk::ElevenLabs { key: need("elevenlabs")?, voice: p.elevenlabs_voice.clone(), model: p.elevenlabs_model.clone() },
        _ => Talk::System { voice: p.system_voice.clone(), rate: p.speed },
    })
}

fn name(service: &str) -> &'static str {
    SERVICES.iter().find(|s| s.0 == service).map_or("", |s| s.2)
}

/// Voice's live state in the panel (not saved).
#[derive(Default)]
pub struct Voice {
    mic: Option<Mic>,
    /// The recording is held (⌥ Space or a long press): letting go ends it.
    held: bool,
    /// A transcription under way, and whether its text is sent.
    pending: Option<(Receiver<Result<String, String>>, bool)>,
    player: Option<Player>,
    speaker: Option<Speaker>,
    /// The voice the speaker was made for (made again when the settings change).
    speaker_for: Option<Talk>,
    /// The meter's recent levels, newest last.
    pub levels: VecDeque<f32>,
    pub error: Option<String>,
    /// Waiting for the Wispr Flow app to type: (since, the input then, the input last frame, when it last changed).
    wispr: Option<(f64, String, String, f64)>,
    /// The mic button went down at this time (a long press holds).
    press: Option<f64>,
}

impl Voice {
    /// Recording?
    pub fn listening(&self) -> bool {
        self.mic.is_some() || self.wispr.is_some()
    }

    /// Transcribing?
    pub fn transcribing(&self) -> bool {
        self.pending.is_some()
    }

    /// Reading a reply aloud?
    pub fn speaking(&self) -> bool {
        self.speaker.as_ref().is_some_and(Speaker::busy)
    }

    /// Stop reading aloud (what was still to come is dropped).
    pub fn hush(&mut self) {
        if let Some(s) = self.speaker.as_mut() {
            s.stop();
        }
    }
}

/// Before the app exits: stop the voice and free the local speech model.
pub fn shutdown() {
    splinx_voice::local::unload();
}

/// A streamed piece of the agent's answer.
pub fn heard(rt: &mut super::Runtime, chunk: &str) {
    if let Some(s) = rt.voice.speaker.as_mut() {
        s.feed(chunk);
    }
}

/// The agent's turn ended: the rest of its answer is read.
pub fn finished(rt: &mut super::Runtime) {
    if let Some(s) = rt.voice.speaker.as_mut() {
        s.finish();
    }
}

/// Start listening (`held`: letting go of the key or button ends it).
pub fn start(app: &mut SplinxApp, held: bool) -> Result<(), String> {
    let v = &mut app.agent.voice;
    if v.listening() || v.transcribing() {
        return Ok(());
    }
    v.hush();
    v.error = None;
    v.held = held;
    app.ui.agent.open = true;
    if app.ui.agent.voice.dictation == "wispr-app" {
        // the Wispr Flow app types into the focused input; Splinx sends once it has finished
        app.agent.focus_input = true;
        let now = crate::now_ms();
        app.agent.voice.wispr = Some((now, app.agent.input.clone(), app.agent.input.clone(), now));
        return Ok(());
    }
    // check the engine before recording (no key: say so now, not after the user has talked)
    listen_of(&app.ui.agent.voice)?;
    match Mic::start() {
        Ok(m) => {
            app.agent.voice.mic = Some(m);
            app.agent.voice.levels.clear();
            Ok(())
        }
        Err(e) => {
            app.agent.voice.error = Some(e.clone());
            Err(e)
        }
    }
}

/// Stop listening: transcribe what was said (and send it when `send`).
pub fn stop(app: &mut SplinxApp, send: bool) -> Result<(), String> {
    if app.agent.voice.wispr.take().is_some() {
        return Ok(());
    }
    let Some(mic) = app.agent.voice.mic.take() else { return Ok(()) };
    let pcm = mic.finish();
    if pcm.seconds() < 0.3 || splinx_voice::level(&pcm.samples) < 0.05 {
        app.agent.voice.error = Some("Didn't hear anything".into());
        return Ok(());
    }
    let listen = listen_of(&app.ui.agent.voice)?;
    let cx = context(app);
    let (tx, rx) = channel();
    let wake = app.agent.ctx.clone();
    std::thread::Builder::new()
        .name("splinx-dictation".into())
        .spawn(move || {
            let _ = tx.send(splinx_voice::transcribe(&listen, &pcm, &cx));
            if let Some(c) = wake {
                c.request_repaint();
            }
        })
        .map_err(|e| e.to_string())?;
    app.agent.voice.pending = Some((rx, send));
    Ok(())
}

/// Stop listening and throw the recording away.
pub fn cancel(app: &mut SplinxApp) {
    let v = &mut app.agent.voice;
    v.mic = None;
    v.wispr = None;
    v.pending = None;
}

/// What helps dictation: the words, the text in the box, and the chat so far.
fn context(app: &SplinxApp) -> Context {
    let mut words: Vec<String> = WORDS.iter().map(|w| w.to_string()).collect();
    words.extend(app.ui.agent.voice.words.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string));
    let conversation = app
        .agent
        .entries
        .iter()
        .filter_map(|e| match e {
            super::Entry::User { text, .. } => Some(("user".to_string(), text.clone())),
            super::Entry::Agent { text } => Some(("assistant".to_string(), splinx_voice::text::speakable(text))),
            _ => None,
        })
        .collect::<Vec<_>>();
    let tail = conversation.len().saturating_sub(6);
    Context { words, before: app.agent.input.clone(), conversation: conversation[tail..].to_vec() }
}

/// Each frame: the meter, a finished transcription, the Wispr Flow app's typing, and the reading voice.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let now = crate::now_ms();
    // the meter
    if let Some(m) = app.agent.voice.mic.as_ref() {
        let l = m.level();
        let v = &mut app.agent.voice;
        v.levels.push_back(l);
        while v.levels.len() > 48 {
            v.levels.pop_front();
        }
        ctx.request_repaint();
    }
    // a transcription's text
    let done = app.agent.voice.pending.as_ref().and_then(|(rx, send)| rx.try_recv().ok().map(|r| (r, *send)));
    if let Some((result, send)) = done {
        app.agent.voice.pending = None;
        match result {
            Ok(text) => insert(app, &splinx_voice::text::clean_dictation(&text), send),
            Err(e) => app.agent.voice.error = Some(e),
        }
    } else if app.agent.voice.pending.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    // the Wispr Flow app: its text has arrived once the input stops changing
    if let Some((since, before, last, changed)) = app.agent.voice.wispr.clone() {
        let input = app.agent.input.clone();
        if input != last {
            app.agent.voice.wispr = Some((since, before.clone(), input.clone(), now));
        } else if input != before && now - changed > 900.0 {
            app.agent.voice.wispr = None;
            if app.ui.agent.voice.send_on_release && !input.trim().is_empty() {
                crate::menus::invoke(app, "agent.send", json!({}));
            }
        } else if input == before && now - since > 60_000.0 {
            // nothing came: give up waiting
            app.agent.voice.wispr = None;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
    }
    // the reading voice: made when Speak replies is on, again when its voice changes
    let p = app.ui.agent.voice.clone();
    let v = &mut app.agent.voice;
    if p.speak {
        match talk_of(&p) {
            Ok(talk) if v.speaker_for.as_ref() != Some(&talk) => {
                if v.player.is_none() {
                    match Player::start() {
                        Ok(pl) => v.player = Some(pl),
                        Err(e) => v.error = Some(e),
                    }
                }
                if let Some(pl) = v.player.as_ref() {
                    if let Some(old) = v.speaker.as_mut() {
                        old.stop();
                    }
                    v.speaker = Some(Speaker::new(talk.clone(), pl.queue()));
                    v.speaker_for = Some(talk);
                }
            }
            Ok(_) => {}
            Err(e) => {
                if v.error.is_none() {
                    v.error = Some(e);
                }
            }
        }
    } else if v.speaker.is_some() {
        v.hush();
        v.speaker = None;
        v.speaker_for = None;
        v.player = None;
    }
    if let Some(s) = v.speaker.as_ref() {
        if let Some(e) = s.status.lock().ok().and_then(|mut st| st.error.take()) {
            v.error = Some(e);
        }
        if s.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
}

/// Dictated `text` into the input (after what's there); sent when `send`.
fn insert(app: &mut SplinxApp, text: &str, send: bool) {
    if text.is_empty() {
        app.agent.voice.error = Some("Didn't catch that".into());
        return;
    }
    let input = &mut app.agent.input;
    if !input.is_empty() && !input.ends_with(char::is_whitespace) {
        input.push(' ');
    }
    input.push_str(text);
    app.agent.focus_input = true;
    if send {
        crate::menus::invoke(app, "agent.send", json!({}));
    }
}

/// ⌥ Space held: talk; let go: send. Esc while recording: cancel.
pub fn keys(app: &mut SplinxApp, ui: &Ui) {
    let (down, up, esc) = ui.input_mut(|i| {
        let down = !app.agent.voice.listening() && i.consume_key(Modifiers::ALT, Key::Space);
        let up = app.agent.voice.held && app.agent.voice.listening() && i.key_released(Key::Space);
        let esc = app.agent.voice.listening() && i.consume_key(Modifiers::NONE, Key::Escape);
        (down, up, esc)
    });
    if down && let Err(e) = start(app, true) {
        app.agent.voice.error = Some(e);
    }
    if up {
        let send = app.ui.agent.voice.send_on_release;
        if let Err(e) = stop(app, send) {
            app.agent.voice.error = Some(e);
        }
    }
    if esc {
        cancel(app);
    }
}

/// The mic button in the composer: click to start and stop (the text waits in the input), or press and hold to talk
/// (sent when let go).
pub fn mic_button(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click_and_drag());
    let listening = app.agent.voice.listening();
    let busy = app.agent.voice.transcribing();
    let fill = if listening {
        t.error
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().circle_filled(rect.center(), 14.0, fill);
    if listening {
        // a ring that breathes with the voice
        let l = app.agent.voice.levels.back().copied().unwrap_or(0.0);
        ui.painter().circle_stroke(rect.center(), 14.0 + 4.0 * l, Stroke::new(1.5, t.error.gamma_multiply(0.5)));
    }
    let tint = if listening {
        Color32::WHITE
    } else if busy {
        t.accent
    } else {
        t.text_dim
    };
    icons::paint(ui, "mic", Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), tint);
    let now = crate::now_ms();
    if resp.is_pointer_button_down_on() && app.agent.voice.press.is_none() && !listening {
        app.agent.voice.press = Some(now);
    }
    // held past 350 ms: talking while it's held
    if let Some(at) = app.agent.voice.press
        && resp.is_pointer_button_down_on()
        && !listening
        && now - at > 350.0
        && let Err(e) = start(app, true)
    {
        app.agent.voice.error = Some(e);
    }
    if resp.drag_stopped() || resp.clicked() {
        let was_held = app.agent.voice.held && app.agent.voice.listening();
        app.agent.voice.press = None;
        if was_held {
            let send = app.ui.agent.voice.send_on_release;
            if let Err(e) = stop(app, send) {
                app.agent.voice.error = Some(e);
            }
        } else if resp.clicked() {
            let r = if app.agent.voice.listening() { stop(app, false) } else { start(app, false) };
            if let Err(e) = r {
                app.agent.voice.error = Some(e);
            }
        }
    }
    if app.agent.voice.press.is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let tip = if listening { tl!("Stop and transcribe") } else { tl!("Talk: click, or hold (⌥ Space)") };
    resp.on_hover_text(tip);
}

/// The speaker button beside the mic: Speak replies on and off.
pub fn speak_button(app: &mut SplinxApp, ui: &mut Ui) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let on = app.ui.agent.voice.speak;
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), t.hover);
    }
    icons::paint(
        ui,
        if on { "volume-2" } else { "volume-x" },
        Rect::from_center_size(rect.center(), vec2(15.0, 15.0)),
        if on { t.accent } else { t.text_dim },
    );
    if resp.clicked() {
        crate::menus::invoke(app, "agent.voice.speak", json!({"on": !on}));
    }
    resp.on_hover_text(if on { tl!("Speak replies: on") } else { tl!("Speak replies: off") })
}

/// The strip over the composer while listening, transcribing or speaking, or after a voice error.
pub fn strip(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let v = &app.agent.voice;
    let wispr = v.wispr.is_some();
    let (listening, transcribing, speaking) = (v.mic.is_some(), v.transcribing(), v.speaking());
    let error = v.error.clone();
    if !(listening || wispr || transcribing || speaking || error.is_some()) {
        return;
    }
    let mut action: Option<&str> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if listening {
            // the meter: a bar per recent level
            let (r, _) = ui.allocate_exact_size(vec2(96.0, 18.0), Sense::hover());
            let levels: Vec<f32> = app.agent.voice.levels.iter().copied().collect();
            let n = 24usize;
            let w = r.width() / n as f32;
            for i in 0..n {
                let l = levels.get(levels.len().saturating_sub(n) + i).copied().unwrap_or(0.0);
                let h = (2.0 + l * r.height()).min(r.height());
                let x = r.left() + i as f32 * w + w / 2.0;
                ui.painter()
                    .line_segment([egui::pos2(x, r.center().y - h / 2.0), egui::pos2(x, r.center().y + h / 2.0)], Stroke::new(w * 0.55, t.error));
            }
            let hint = if app.agent.voice.held { tl!("Listening… let go to send") } else { tl!("Listening… click the mic to finish") };
            ui.label(RichText::new(hint).size(11.5).color(t.text_dim));
        } else if wispr {
            ui.label(RichText::new(tl!("Speak with your Wispr Flow shortcut; it's sent when Wispr has typed it")).size(11.5).color(t.text_dim));
        } else if transcribing {
            ui.spinner();
            ui.label(RichText::new(tl!("Transcribing…")).size(11.5).color(t.text_dim));
        } else if speaking {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            icons::paint(ui, "audio-lines", r, t.accent);
            let saying = app.agent.voice.speaker.as_ref().and_then(|s| s.status.lock().ok().map(|st| st.saying.clone())).unwrap_or_default();
            ui.label(RichText::new(super::panel::elide_start(&saying, 70)).size(11.5).color(t.text_dim));
        } else if let Some(e) = &error {
            ui.label(RichText::new(e).size(11.5).color(t.error));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if listening || wispr || transcribing {
                if ui.small_button(tl!("Cancel")).clicked() {
                    action = Some("cancel");
                }
            } else if speaking {
                if ui.small_button(tl!("Stop")).clicked() {
                    action = Some("hush");
                }
            } else if error.is_some() {
                if ui.small_button(tl!("Settings…")).clicked() {
                    action = Some("settings");
                }
                if ui.small_button("✕").clicked() {
                    action = Some("dismiss");
                }
            }
        });
    });
    ui.add_space(4.0);
    match action {
        Some("cancel") => cancel(app),
        Some("hush") => app.agent.voice.hush(),
        Some("settings") => {
            app.agent.voice.error = None;
            crate::menus::invoke(app, "ui.voiceSettings", json!({}));
        }
        Some("dismiss") => app.agent.voice.error = None,
        _ => {}
    }
}

/// The `agent.voice.*` commands.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "agent.voice.listen" => match p.get("on").and_then(Value::as_bool) {
            Some(false) => stop(app, p.get("send").and_then(Value::as_bool).unwrap_or(false)).map(|_| Value::Null),
            _ => start(app, false).map(|_| Value::Null),
        },
        "agent.voice.download" => {
            let id = p.get("model").and_then(Value::as_str).unwrap_or(&app.ui.agent.voice.local_model).to_string();
            download(&id).map(|_| json!({"model": id}))
        }
        "agent.voice.cancelDownload" => {
            cancel_download();
            Ok(Value::Null)
        }
        "agent.voice.cancel" => {
            cancel(app);
            Ok(Value::Null)
        }
        "agent.voice.speak" => {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.agent.voice.speak);
            app.ui.agent.voice.speak = on;
            if !on {
                app.agent.voice.hush();
            }
            Ok(json!(on))
        }
        "agent.voice.hush" => {
            app.agent.voice.hush();
            Ok(Value::Null)
        }
        "agent.voice.say" => match p.get("text").and_then(Value::as_str) {
            Some(text) => talk_of(&app.ui.agent.voice).and_then(|talk| {
                let v = &mut app.agent.voice;
                if v.player.is_none() {
                    v.player = Some(Player::start()?);
                }
                if v.speaker_for.as_ref() != Some(&talk)
                    && let Some(pl) = v.player.as_ref()
                {
                    v.speaker = Some(Speaker::new(talk.clone(), pl.queue()));
                    v.speaker_for = Some(talk);
                }
                if let Some(s) = v.speaker.as_ref() {
                    s.say(&splinx_voice::text::speakable(text));
                }
                Ok(Value::Null)
            }),
            None => Err("text must be a string".into()),
        },
        "agent.voice.status" => {
            let v = &app.agent.voice;
            let pr = &app.ui.agent.voice;
            Ok(json!({
                "listening": v.listening(), "transcribing": v.transcribing(), "speaking": v.speaking(), "error": v.error,
                "dictation": pr.dictation, "localModel": pr.local_model,
                "models": splinx_voice::local::MODELS.iter().map(|m| (m.id.to_string(), json!({"name": m.name, "mb": m.mb, "downloaded": has_model(m.id)}))).collect::<serde_json::Map<_, _>>(),
                "download": download_status().map(|(id, f, r)| json!({"model": id, "done": f, "finished": r.as_ref().map(|r| r.is_ok()), "error": r.and_then(|r| r.err())})),
                "voice": pr.voice, "speak": pr.speak, "sendOnRelease": pr.send_on_release,
                "keys": SERVICES.iter().map(|s| (s.0.to_string(), json!(key_source(s.0)))).collect::<serde_json::Map<_, _>>(),
            }))
        }
        "agent.voice.settings" => {
            let mut pr = app.ui.agent.voice.clone();
            if let Some(o) = p.as_object() {
                let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
                if let Some(d) = s("dictation") {
                    if !DICTATION.iter().any(|x| x.0 == d) {
                        return Some(Err(format!("dictation `{d}`: local, wispr, wispr-app, openai or elevenlabs")));
                    }
                    pr.dictation = d;
                }
                if let Some(v) = s("voice") {
                    if !VOICES.iter().any(|x| x.0 == v) {
                        return Some(Err(format!("voice `{v}`: system, openai or elevenlabs")));
                    }
                    pr.voice = v;
                }
                if let Some(m) = s("localModel") {
                    if splinx_voice::local::model(&m).is_none() {
                        return Some(Err(format!("localModel `{m}`: fast, good or best")));
                    }
                    pr.local_model = m;
                }
                for (k, field) in [
                    ("systemVoice", &mut pr.system_voice),
                    ("openaiVoice", &mut pr.openai_voice),
                    ("openaiListenModel", &mut pr.openai_listen_model),
                    ("openaiTtsModel", &mut pr.openai_tts_model),
                    ("elevenlabsVoice", &mut pr.elevenlabs_voice),
                    ("elevenlabsModel", &mut pr.elevenlabs_model),
                    ("words", &mut pr.words),
                ] {
                    if let Some(v) = s(k) {
                        *field = v;
                    }
                }
                if let Some(x) = o.get("speed").and_then(Value::as_f64) {
                    pr.speed = (x as f32).clamp(0.5, 2.0);
                }
                if let Some(b) = o.get("sendOnRelease").and_then(Value::as_bool) {
                    pr.send_on_release = b;
                }
                if let Some(b) = o.get("speak").and_then(Value::as_bool) {
                    pr.speak = b;
                }
            }
            app.ui.agent.voice = pr;
            command(app, "agent.voice.status", &Value::Null).unwrap_or(Ok(Value::Null))
        }
        "agent.voice.setKey" => {
            let service = p.get("service").and_then(Value::as_str).unwrap_or_default();
            let k = p.get("key").and_then(Value::as_str).unwrap_or_default();
            set_key(service, k).map(|_| json!({"service": service, "saved": !k.trim().is_empty()}))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_without_a_key_say_where_to_add_one() {
        let p = VoicePrefs { dictation: "wispr".into(), ..Default::default() };
        if std::env::var("WISPR_API_KEY").is_err() && key("wispr").is_none() {
            let e = listen_of(&p).unwrap_err();
            assert!(e.contains("Wispr Flow API key") && e.contains("WISPR_API_KEY"), "{e}");
        }
        // the computer's voice needs no key
        assert!(matches!(talk_of(&VoicePrefs::default()), Ok(Talk::System { .. })));
    }

    #[test]
    fn settings_check_their_engines() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        assert!(command(&mut app, "agent.voice.settings", &json!({"dictation": "carrier pigeon"})).unwrap().is_err());
        let r = command(&mut app, "agent.voice.settings", &json!({"dictation": "wispr-app", "voice": "openai", "speed": 9})).unwrap().unwrap();
        assert_eq!(r["dictation"], "wispr-app");
        assert_eq!(app.ui.agent.voice.speed, 2.0);
        assert_eq!(command(&mut app, "agent.voice.speak", &json!({"on": true})).unwrap().unwrap(), json!(true));
    }

    #[test]
    fn the_wispr_flow_app_mode_waits_for_typing_and_sends_it() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.ui.agent.voice.dictation = "wispr-app".into();
        start(&mut app, true).unwrap();
        assert!(app.agent.voice.listening() && app.agent.focus_input);
        // Wispr types; once it has been still for a while, the message goes (here: no agent, so it lands in the chat)
        app.agent.input = "make the smoke denser".into();
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        if let Some(w) = app.agent.voice.wispr.as_mut() {
            w.3 -= 2000.0;
        }
        poll(&mut app, &ctx);
        assert!(!app.agent.voice.listening(), "done waiting");
        assert!(app.agent.input.is_empty(), "sent: {:?}", app.agent.input);
    }
}
