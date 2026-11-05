//! Voice Settings (the Agent panel's ⋯ menu): which speech to text dictation uses, which voice reads replies, its
//! speed, the API keys, and a Test button that says a sentence in the chosen voice. OK keeps them
//! (`agent.voice.settings`, `agent.voice.setKey`).
//!
//! Fields: `dictation`, `voice`, `systemVoice`, `openaiVoice`, `elevenlabsVoice`, `speed` (%), `sendOnRelease`,
//! `speak`, `words`, and `key_wispr`, `key_openai`, `key_elevenlabs` (empty: the key is left as it is).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::SplinxApp;
use crate::state::Dialog;
use crate::theme::Tokens;

/// The dialog kind of Voice Settings.
pub const KIND: &str = "voiceSettings";

pub(super) const SPEC: DialogSpec = DialogSpec { heading: |_| tl!("Voice Settings").into(), body, confirm, min_width: 440.0, ..DialogSpec::FORM };

const DICTATION: &[(&str, &str)] = &[
    ("local", "This computer (Whisper, private)"),
    ("wispr", "Wispr Flow (API key)"),
    ("wispr-app", "Wispr Flow app on this computer"),
    ("openai", "OpenAI"),
    ("elevenlabs", "ElevenLabs Scribe"),
];
const MODELS: &[(&str, &str)] =
    &[("fast", "Fast: Whisper base, 148 MB"), ("good", "Good: Whisper small, 488 MB"), ("best", "Best: Whisper large-v3 turbo, 574 MB")];
const VOICES: &[(&str, &str)] = &[("system", "This computer's voice"), ("openai", "OpenAI"), ("elevenlabs", "ElevenLabs")];
const OPENAI_VOICES: &[&str] = &["coral", "marin", "cedar", "alloy", "ash", "ballad", "echo", "fable", "nova", "onyx", "sage", "shimmer", "verse"];
const SERVICES: &[(&str, &str, &str)] =
    &[("wispr", "WISPR_API_KEY", "Wispr Flow"), ("openai", "OPENAI_API_KEY", "OpenAI"), ("elevenlabs", "ELEVENLABS_API_KEY", "ElevenLabs")];

/// Where a service's key comes from now: "env", "saved" or none.
fn source(service: &str) -> Option<&'static str> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::agent::voice::key_source(service)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = service;
        None
    }
}

/// The system's voices (for the dropdown).
fn system_voices() -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        splinx_voice::system::voices()
    }
    #[cfg(target_arch = "wasm32")]
    {
        vec![]
    }
}

pub fn open(app: &mut SplinxApp) {
    let p = &app.ui.agent.voice;
    app.ui.dialog = Some(Dialog::new(
        KIND,
        json!({
            "dictation": p.dictation, "localModel": p.local_model, "voice": p.voice, "systemVoice": p.system_voice, "openaiVoice": p.openai_voice,
            "elevenlabsVoice": p.elevenlabs_voice, "speed": (p.speed * 100.0).round(), "sendOnRelease": p.send_on_release,
            "speak": p.speak, "words": p.words, "key_wispr": "", "key_openai": "", "key_elevenlabs": "",
            "__systemVoices": system_voices(),
        }),
    ));
}

/// `agent.voice.settings` parameters from the fields.
fn params(d: &Dialog) -> Value {
    json!({
        "dictation": d.str("dictation"), "localModel": d.str("localModel"), "voice": d.str("voice"), "systemVoice": d.str("systemVoice"), "openaiVoice": d.str("openaiVoice"),
        "elevenlabsVoice": d.str("elevenlabsVoice"), "speed": d.f64("speed", 100.0) / 100.0, "sendOnRelease": d.bool("sendOnRelease"),
        "speak": d.bool("speak"), "words": d.str("words"),
    })
}

/// Save the keys typed in (an empty field leaves its key as it is).
fn save_keys(app: &mut SplinxApp, d: &Dialog) -> Result<(), String> {
    for (service, _, _) in SERVICES {
        let k = d.str(&format!("key_{service}"));
        if !k.trim().is_empty() {
            app.run("agent.voice.setKey", json!({"service": service, "key": k.trim()}))?;
        }
    }
    Ok(())
}

fn body(app: &mut SplinxApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let w = (150.0, 230.0);
    let section = |ui: &mut egui::Ui, s: &str| {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tl!(s)).strong().color(t.text_strong));
        ui.add_space(2.0);
    };
    section(ui, "Talking to the agent");
    form::choice(ui, d, "dictation", tl!("Dictation:"), w, DICTATION);
    if d.str("dictation") == "local" {
        form::choice(ui, d, "localModel", tl!("Model:"), w, MODELS);
        local_model(app, ui, d);
    }
    let hint = match d.str("dictation").as_str() {
        "local" => "Whisper runs on this computer (on the GPU on a Mac): private, no account, works offline. Downloaded once.",
        "wispr-app" => "Your Wispr Flow app types into the agent's input; Splinx focuses it and sends what Wispr typed.",
        "wispr" => "Wispr Flow's Voice API: formats your words as a prompt and knows Splinx's terms. Needs a developer key.",
        "elevenlabs" => "ElevenLabs Scribe, with an ElevenLabs key.",
        _ => "OpenAI's transcription (gpt-4o-mini-transcribe), with an OpenAI key.",
    };
    ui.label(egui::RichText::new(tl!(hint)).size(11.5).color(t.text_dim));
    form::check(ui, d, "sendOnRelease", "Send when I let go of the key or button (hold ⌥ Space to talk)");
    egui::Grid::new("voice-words").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        form::field_w(ui, d, "words", "Words it should know:", 230.0);
    });

    section(ui, "Hearing the agent");
    form::check(ui, d, "speak", "Speak replies");
    form::choice(ui, d, "voice", tl!("Voice:"), w, VOICES);
    match d.str("voice").as_str() {
        "openai" => {
            let opts: Vec<(&str, &str)> = OPENAI_VOICES.iter().map(|v| (*v, *v)).collect();
            form::choice(ui, d, "openaiVoice", tl!("OpenAI voice:"), w, &opts);
        }
        "elevenlabs" => {
            egui::Grid::new("voice-el").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                form::field_w(ui, d, "elevenlabsVoice", "ElevenLabs voice id:", 230.0);
            });
        }
        _ => {
            let names: Vec<String> = d
                .fields
                .get("__systemVoices")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let mut opts: Vec<(&str, &str)> = vec![("", "Default")];
            opts.extend(names.iter().map(|n| (n.as_str(), n.as_str())));
            form::choice(ui, d, "systemVoice", tl!("System voice:"), w, &opts);
        }
    }
    form::slider_w(ui, d, ("speed", "Speed:", w.0), 50.0..=200.0, "%", &|_| t.accent);
    if ui.button(tl!("Test Voice")).clicked() {
        let r = save_keys(app, d)
            .and_then(|_| app.run("agent.voice.settings", params(d)))
            .and_then(|_| app.run("agent.voice.say", json!({"text": "Hi! This is how I'll read the agent's replies to you."})));
        if let Err(e) = r {
            app.status(e);
        }
    }

    section(ui, "API keys");
    egui::Grid::new("voice-keys").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        for (service, var, name) in SERVICES {
            ui.label(egui::RichText::new(format!("{name}:")).color(t.text_dim));
            let key = format!("key_{service}");
            let mut v = d.str(&key);
            let hint = match source(service) {
                Some("env") => format!("from {var}"),
                Some(_) => "saved (type to replace)".to_string(),
                None => "not set".to_string(),
            };
            if ui.add(egui::TextEdit::singleline(&mut v).password(true).desired_width(230.0).hint_text(hint)).changed() {
                d.fields.insert(key, json!(v));
            }
            ui.end_row();
        }
    });
    ui.label(egui::RichText::new(tl!("Keys stay on this computer, in a file only your user can read.")).size(11.0).color(t.text_dim));
    false
}

/// The chosen local model: downloaded, downloading (a bar), or a Download button.
fn local_model(app: &mut SplinxApp, ui: &mut egui::Ui, d: &Dialog) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::agent::voice;
        let t = Tokens::get(ui.ctx());
        let id = d.str("localModel");
        let status = voice::download_status();
        ui.horizontal(|ui| {
            ui.add_space(162.0);
            match &status {
                Some((m, f, None)) => {
                    ui.add(egui::ProgressBar::new(*f).desired_width(170.0).text(format!("{m}: {:.0} %", f * 100.0)));
                    if ui.small_button(tl!("Stop")).clicked() {
                        let _ = app.run("agent.voice.cancelDownload", json!({}));
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
                _ if voice::has_model(&id) => {
                    ui.label(egui::RichText::new(tl!("✓ Downloaded")).size(11.5).color(t.accent));
                }
                _ => {
                    if ui.button(tl!("Download")).clicked()
                        && let Err(e) = app.run("agent.voice.download", json!({"model": id}))
                    {
                        app.status(e);
                    }
                    if let Some((m, _, Some(Err(e)))) = &status
                        && *m == id
                        && e != "stopped"
                    {
                        ui.label(egui::RichText::new(e).size(11.0).color(t.error));
                    }
                }
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (app, ui, d);
}

fn confirm(app: &mut SplinxApp, d: &Dialog) -> Result<Value, String> {
    save_keys(app, d)?;
    app.run("agent.voice.settings", params(d))
}
