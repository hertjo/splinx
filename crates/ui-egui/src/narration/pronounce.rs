//! Teaching a word by saying it: the Pronunciation section's **Record**.
//!
//! The word as written is typed in the add row; **Record** listens to the microphone, shows the input's level and
//! stops by itself once the word has been said and a moment of silence follows (or on **Stop**). The recording is
//! written as a WAV next to the document's takes (an unsaved document's, and global entries', in the support
//! folder) and handed to the Python package's phoneme recogniser (`splinx.anim.phonemes.recognise`, run in the
//! Script panel's Python), which answers with the readings that best explain the sound. The review offers the
//! best three as choices, each with **▶** to hear the voice say it; the phonemes stay editable, and **Sounds like**
//! turns a respelling ("sequel") into phonemes. **▶ Recording** plays the recording, **Say it again** records
//! another take and ranks the readings on all takes together, **Keep** adds the entry (`source: "recording"`, the
//! newest take's file and the word's length). Nothing is written or recognised on the user interface's thread.

use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, channel};

use serde_json::{Value, json};

use super::record::Input;
use crate::SplinxApp;

/// A level above this is speech (0–1 peak).
pub const SPEECH: f32 = 0.06;
/// Below this, after speech, is silence.
pub const QUIET: f32 = 0.025;
/// Silence after the word that ends the recording (ms).
pub const TAIL_MS: f64 = 700.0;
/// The longest recording (ms), and how long to wait for the word to start (ms).
pub const LONGEST_MS: f64 = 8000.0;
pub const WAIT_MS: f64 = 5000.0;

/// A reading offered in the review.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub ipa: String,
    /// Where it comes from: `default` (the voice's reading), `letters`, `fr-fr`/`de`/`es`/`it` (as in that
    /// language), `heard`/`guided` (the recording), `typed` (a respelling).
    pub source: String,
    /// How much worse it explains the recording than the best fitting reading (nats, 0 or less).
    pub fit: f64,
}

impl Choice {
    /// Where the reading comes from, as the review says it.
    pub fn label(&self) -> &'static str {
        match self.source.as_str() {
            "default" => "the voice's reading",
            "letters" => "spelled",
            "fr-fr" => "as in French",
            "de" => "as in German",
            "es" => "as in Spanish",
            "it" => "as in Italian",
            "typed" => "typed",
            _ => "heard",
        }
    }
}

/// What the recogniser heard (`splinx.anim.phonemes.recognise`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// The phonemes to store (the best reading).
    pub ipa: String,
    /// The readings offered, the best first.
    pub choices: Vec<Choice>,
    /// The recogniser's own reading, without the default as a guide.
    pub heard: String,
    /// The voice's reading of the written word.
    pub default: Option<String>,
    /// How long the word sounds in the recording.
    pub seconds: f64,
}

impl Heard {
    pub fn parse(v: &Value) -> Result<Heard, String> {
        if let Some(e) = v.get("error").and_then(Value::as_str) {
            return Err(e.to_string());
        }
        let ipa = v.get("ipa").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or("no phonemes were heard")?;
        let mut choices: Vec<Choice> = v
            .get("choices")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| {
                        let ipa = c.get("ipa").and_then(Value::as_str)?.trim();
                        (!ipa.is_empty()).then(|| Choice {
                            ipa: ipa.to_string(),
                            source: c.get("source").and_then(Value::as_str).unwrap_or("heard").to_string(),
                            fit: c.get("fit").and_then(Value::as_f64).unwrap_or(0.0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if choices.is_empty() {
            choices.push(Choice { ipa: ipa.trim().to_string(), source: "heard".into(), fit: 0.0 });
        }
        Ok(Heard {
            ipa: ipa.trim().to_string(),
            choices,
            heard: v.get("heard").and_then(Value::as_str).unwrap_or_default().to_string(),
            default: v.get("default").and_then(Value::as_str).map(str::to_string),
            seconds: v.get("seconds").and_then(Value::as_f64).unwrap_or(0.0),
        })
    }
}

/// Answers a request to the recogniser: `{written, paths}` (the takes, newest first) is answered as
/// `phonemes.recognise` answers; `{respell}` with `{ipa}`, the voice's reading of that respelling.
pub type Recognise = Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>;

/// Where a learning is.
pub enum Stage {
    /// Listening since `since` (ms), from the input's sample `from`; `spoke`: when the level last showed speech.
    Recording { input: Box<dyn Input>, from: usize, since: f64, spoke: Option<f64>, levels: Vec<f32> },
    /// Written and being recognised.
    #[cfg(not(target_arch = "wasm32"))]
    Recognising { rx: Receiver<Result<Heard, String>> },
    /// Heard: waiting for Keep or Discard.
    Review(Heard),
}

/// A word being learned.
pub struct Learn {
    pub written: String,
    pub global: bool,
    pub stage: Stage,
    /// The recording's file: the absolute path, and as the entry stores it (relative to a saved document).
    pub path: String,
    pub stored: String,
    /// The phonemes as edited in the review.
    pub ipa: String,
    /// The earlier takes of the word (absolute paths, newest first), judged together with this one.
    pub takes: Vec<String>,
    /// The respelling typed in the review ("sequel"), and its phonemes on the way.
    pub respell: String,
    #[cfg(not(target_arch = "wasm32"))]
    pub respelling: Option<Receiver<Result<String, String>>>,
}

impl Learn {
    fn new(written: String, global: bool, stage: Stage, path: String, takes: Vec<String>) -> Learn {
        Learn {
            written,
            global,
            stage,
            stored: path.clone(),
            path,
            ipa: String::new(),
            takes,
            respell: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            respelling: None,
        }
    }

    /// The readings offered (none until recognised).
    pub fn choices(&self) -> &[Choice] {
        match &self.stage {
            Stage::Review(h) => &h.choices,
            _ => &[],
        }
    }
}

/// Learning's state in the app.
#[derive(Default)]
pub struct State {
    pub learn: Option<Learn>,
    pub error: Option<String>,
    /// The recogniser (tests set one; none: the Python package's).
    pub recognise: Option<Recognise>,
}

/// The Python run: `argv[1]` = the request as JSON (see [`Recognise`]); one JSON line on standard output.
pub const RECOGNISE_CODE: &str = r#"
import json, sys
from splinx.anim import phonemes
try:
    q = json.loads(sys.argv[1])
    if "respell" in q:
        print(json.dumps({"ipa": phonemes.default(q["respell"]) or ""}), flush=True)
    else:
        print(json.dumps(phonemes.recognise(q["paths"], q["written"])), flush=True)
except Exception as e:
    print(json.dumps({"error": f"{type(e).__name__}: {e}"}), flush=True)
"#;

/// The recogniser in force: the test's, else the Script panel's Python running [`RECOGNISE_CODE`].
fn recogniser(app: &mut SplinxApp) -> Result<Recognise, String> {
    if let Some(r) = &app.narration.learn.recognise {
        return Ok(r.clone());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let py = super::voice_python(app).ok_or("Python isn't set up: the Script panel's Python recognises the recording")?;
        let run = |py: &crate::script::PythonCommand, q: &Value| -> Result<Value, String> {
            let out = std::process::Command::new(&py.program)
                .args(&py.args)
                .arg("-c")
                .arg(RECOGNISE_CODE)
                .arg(q.to_string())
                .envs(py.env.iter().map(|(k, v)| (k, v)))
                .output()
                .map_err(|e| format!("couldn't run Python ({}): {e}", py.program))?;
            let text = String::from_utf8_lossy(&out.stdout);
            match text.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()) {
                Some(v) => Ok(v),
                None => {
                    let err = String::from_utf8_lossy(&out.stderr);
                    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Python ended without an answer").to_string())
                }
            }
        };
        Ok(Arc::new(move |q: &Value| {
            let missing = |r: &Result<Value, String>| match r {
                Ok(v) => v.get("error").and_then(Value::as_str).is_some_and(super::lacks_voice_package),
                Err(e) => super::lacks_voice_package(e),
            };
            let mut r = run(&py, q);
            // the chosen Python lacks the packages: Splinx's own environment, when it has them
            if missing(&r)
                && let Some(fb) = super::fallback_python(&py)
            {
                r = run(&fb, q);
                if missing(&r) {
                    return Err(super::explain_missing_voice(&py));
                }
            } else if missing(&r) {
                return Err(super::explain_missing_voice(&py));
            }
            r
        }))
    }
    #[cfg(target_arch = "wasm32")]
    Err("recognising a recording works in the desktop app".into())
}

/// The folder for a word's recording: the document's takes folder (stored relative when the document is saved),
/// else (global entries, unsaved documents) `Pronunciations` in the support folder.
fn folder(app: &SplinxApp, global: bool) -> Option<(std::path::PathBuf, Option<String>)> {
    if !global && let Some((f, relative)) = super::record::takes_folder(app) {
        let stem = f.file_name().map(|s| s.to_string_lossy().into_owned());
        return Some((f, if relative { stem } else { None }));
    }
    splinx_engine::support_dir().map(|d| (d.join("Pronunciations"), None))
}

/// A file name for the word: its letters and digits, then a stamp.
fn file_name(written: &str) -> String {
    let slug: String = written.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let slug = slug.trim_matches('-').chars().take(40).collect::<String>();
    format!("pronounce-{}-{:013}.wav", if slug.is_empty() { "word" } else { &slug }, crate::now_ms() as u64)
}

fn written_of(p: &Value) -> Result<(String, bool), String> {
    let w = p.get("written").and_then(Value::as_str).map(str::trim).filter(|w| !w.is_empty()).ok_or("written: the word or phrase as written")?;
    if w.chars().count() > 200 {
        return Err("written: at most 200 characters".into());
    }
    Ok((w.to_string(), p.get("scope").and_then(Value::as_str) == Some("global")))
}

/// `~/…` as the home folder.
fn expand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(h)) => std::path::Path::new(&h).join(rest).to_string_lossy().into_owned(),
        _ => p.to_string(),
    }
}

/// With `again`, the takes of the word under review (it, then its earlier ones), else none.
fn earlier_takes(app: &SplinxApp, written: &str, p: &Value) -> Vec<String> {
    if p.get("again").and_then(Value::as_bool) != Some(true) {
        return Vec::new();
    }
    match app.narration.learn.learn.as_ref() {
        Some(l) if l.written == written && matches!(l.stage, Stage::Review(_)) && !l.path.is_empty() => {
            std::iter::once(l.path.clone()).chain(l.takes.iter().cloned()).take(MOST_TAKES - 1).collect()
        }
        _ => Vec::new(),
    }
}

/// The most takes judged together.
pub const MOST_TAKES: usize = 5;

/// `narration.lexicon.record`: listen for `written` (or, with `path`, recognise that sound file); `again`: a
/// further take of the word under review, judged together with the earlier ones.
pub fn start(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let (written, global) = written_of(p)?;
    if matches!(app.narration.learn.learn.as_ref().map(|l| &l.stage), Some(Stage::Recording { .. })) {
        return Err("already recording a word".into());
    }
    if app.narration.record.recording.is_some() {
        return Err("a take is being recorded".into());
    }
    app.narration.learn.error = None;
    if let Some(path) = p.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let path = expand_home(path);
        if !std::path::Path::new(&path).is_file() {
            return Err(format!("no sound file at {path}"));
        }
        let takes = earlier_takes(app, &written, p);
        app.narration.learn.learn = Some(Learn::new(written.clone(), global, Stage::Review(Heard::default()), path, takes));
        recognise(app, None)?;
        return Ok(json!({"recognising": written}));
    }
    if app.narration.audio.driving || super::is_playing(app) {
        super::pause(app);
    }
    let device = app.narration.record.device.clone();
    let input: Result<Box<dyn Input>, String> = match app.narration.record.open.as_mut() {
        Some(f) => f(device.as_deref()),
        None => super::record::open_mic(device.as_deref()),
    };
    let input = input.inspect_err(|e| app.narration.learn.error = Some(e.clone()))?;
    let takes = earlier_takes(app, &written, p);
    let stage = Stage::Recording { from: input.len(), input, since: crate::now_ms(), spoke: None, levels: Vec::new() };
    let n = takes.len() + 1;
    app.narration.learn.learn = Some(Learn::new(written.clone(), global, stage, String::new(), takes));
    Ok(json!({"recording": written, "take": n}))
}

/// Stop listening: write the recording and recognise it (`keep: false` throws it away).
pub fn stop(app: &mut SplinxApp, keep: bool) -> Result<Value, String> {
    let recording = matches!(app.narration.learn.learn.as_ref().map(|l| &l.stage), Some(Stage::Recording { .. }));
    let Some(l) = app.narration.learn.learn.as_mut().filter(|_| recording) else { return Err("not recording a word".into()) };
    let Stage::Recording { input, from, .. } = std::mem::replace(&mut l.stage, Stage::Review(Heard::default())) else {
        return Err("not recording a word".into());
    };
    let (rate, mut samples) = input.finish();
    samples.drain(..from.min(samples.len()));
    if !keep {
        app.narration.learn.learn = None;
        return Ok(json!({"kept": false}));
    }
    let seconds = samples.len() as f64 / f64::from(rate.max(1));
    if seconds < super::record::SHORTEST || samples.iter().all(|v| v.abs() < QUIET) {
        app.narration.learn.learn = None;
        let msg = tl!("Nothing was heard: say the word after pressing Record.").to_string();
        app.narration.learn.error = Some(msg.clone());
        return Err(msg);
    }
    let (written, global) = (l.written.clone(), l.global);
    let (dir, relative) = folder(app, global).ok_or("no folder to keep the recording in")?;
    let name = file_name(&written);
    let path = dir.join(&name).to_string_lossy().into_owned();
    if let Some(l) = app.narration.learn.learn.as_mut() {
        l.stored = relative.map_or_else(|| path.clone(), |stem| format!("{stem}/{name}"));
        l.path = path;
    }
    recognise(app, Some((rate, samples)))?;
    Ok(json!({"kept": true, "seconds": seconds}))
}

/// Write the recording (when given) and recognise the learning's file, in the background.
fn recognise(app: &mut SplinxApp, samples: Option<(u32, Vec<f32>)>) -> Result<(), String> {
    let r = match recogniser(app) {
        Ok(r) => r,
        Err(e) => {
            app.narration.learn.learn = None;
            app.narration.learn.error = Some(e.clone());
            return Err(e);
        }
    };
    let Some(l) = app.narration.learn.learn.as_mut() else { return Err("nothing to recognise".into()) };
    let (path, written) = (l.path.clone(), l.written.clone());
    let paths: Vec<String> = std::iter::once(path.clone()).chain(l.takes.iter().cloned()).collect();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("splinx-pronounce".into()).spawn(move || {
            let saved = match samples {
                Some((rate, s)) => super::record::write_take(std::path::Path::new(&path), rate, s),
                None => Ok(()),
            };
            let q = json!({"written": written, "paths": paths});
            let _ = tx.send(saved.and_then(|_| r(&q)).and_then(|v| Heard::parse(&v)));
        });
        if spawned.is_err() {
            return Err("couldn't start recognising".into());
        }
        l.stage = Stage::Recognising { rx };
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (r, path, written, samples, paths);
    Ok(())
}

/// Turn the respelling `text` into phonemes in the background; they become a choice, chosen, when they come.
pub fn respell(app: &mut SplinxApp, text: &str) -> Result<(), String> {
    let text: String = text.trim().chars().take(200).collect();
    if text.is_empty() {
        return Err("respell: how the word sounds, in ordinary letters (\"sequel\")".into());
    }
    if reviewing(app).is_none() {
        return Err("nothing to review: record a word first".into());
    }
    let r = recogniser(app)?;
    let Some(l) = app.narration.learn.learn.as_mut() else { return Err("nothing to review".into()) };
    l.respell = text.clone();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("splinx-respell".into()).spawn(move || {
            let answer = r(&json!({"respell": text})).and_then(|v| {
                if let Some(e) = v.get("error").and_then(Value::as_str) {
                    return Err(e.to_string());
                }
                v.get("ipa")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| "no phonemes for that spelling".to_string())
            });
            let _ = tx.send(answer);
        });
        if spawned.is_err() {
            return Err("couldn't start reading the respelling".into());
        }
        l.respelling = Some(rx);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (r, text);
    Ok(())
}

/// Make the reading `ipa` (from `source`) the one under review, offered first among the choices.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn offer(l: &mut Learn, ipa: String, source: &str) {
    if let Stage::Review(h) = &mut l.stage {
        h.choices.retain(|c| c.ipa != ipa);
        h.choices.insert(0, Choice { ipa: ipa.clone(), source: source.into(), fit: 0.0 });
    }
    l.ipa = ipa;
}

/// Per frame: the level, stopping after the word, a refused microphone, the recogniser's answer.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    let now = crate::now_ms();
    let mut end: Option<Result<(), String>> = None;
    if let Some(Learn { stage: Stage::Recording { input, from, since, spoke, levels }, .. }) = app.narration.learn.learn.as_mut() {
        let level = input.level();
        levels.push(level);
        if levels.len() > 120 {
            levels.remove(0);
        }
        if level > SPEECH {
            *spoke = Some(now);
        }
        let waited = now - *since;
        match *spoke {
            Some(t) if level < QUIET && now - t > TAIL_MS => end = Some(Ok(())),
            None if waited > WAIT_MS => end = Some(Err(tl!("Nothing was heard: say the word after pressing Record.").to_string())),
            _ if waited > LONGEST_MS => end = Some(Ok(())),
            _ => {}
        }
        // a refused microphone gives exact zeros
        if waited > 1500.0 && spoke.is_none() {
            let heard = input.since(*from);
            if !heard.is_empty() && heard.iter().all(|v| *v == 0.0) {
                end = Some(Err(if cfg!(target_os = "macos") {
                    tl!("Splinx can't hear the microphone. Allow it in System Settings › Privacy & Security › Microphone, then try again.")
                        .to_string()
                } else {
                    tl!("The microphone gives only silence: check that it is connected, not muted, and that Splinx may use it.").to_string()
                }));
            }
        }
        ctx.request_repaint();
    }
    match end {
        Some(Ok(())) => {
            if let Err(e) = stop(app, true) {
                app.status(e);
            }
        }
        Some(Err(e)) => {
            let _ = stop(app, false);
            app.narration.learn.error = Some(e.clone());
            app.status(e);
        }
        None => {}
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let answer = match app.narration.learn.learn.as_ref().map(|l| &l.stage) {
            Some(Stage::Recognising { rx }) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                rx.try_recv().ok()
            }
            _ => None,
        };
        match answer {
            Some(Ok(h)) => {
                if let Some(l) = app.narration.learn.learn.as_mut() {
                    l.ipa = h.ipa.clone();
                    l.stage = Stage::Review(h);
                }
            }
            Some(Err(e)) => {
                app.narration.learn.learn = None;
                let msg = format!("{} {e}", tl!("Couldn't recognise the recording:"));
                app.narration.learn.error = Some(msg.clone());
                app.status(msg);
            }
            None => {}
        }
        let respelled = match app.narration.learn.learn.as_ref().and_then(|l| l.respelling.as_ref()) {
            Some(rx) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                rx.try_recv().ok()
            }
            None => None,
        };
        if let Some(answer) = respelled
            && let Some(l) = app.narration.learn.learn.as_mut()
        {
            l.respelling = None;
            match answer {
                Ok(ipa) => offer(l, ipa, "typed"),
                Err(e) => app.status(format!("{} {e}", tl!("Couldn't read the respelling:"))),
            }
        }
    }
}

fn reviewing(app: &SplinxApp) -> Option<&Learn> {
    app.narration.learn.learn.as_ref().filter(|l| matches!(l.stage, Stage::Review(_)) && !l.path.is_empty())
}

/// `narration.lexicon.review`: where the learning is; `choose` picks one of the choices (by number, from 0), `ipa`
/// edits the phonemes, `respell` turns a respelling into phonemes (a choice when ready), `play` ("recording" or
/// "voice"; with `choice`, the voice saying that choice) plays one.
pub fn review(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if let Some(n) = p.get("choose").and_then(Value::as_u64) {
        let l = reviewing(app).ok_or("nothing to review: record a word first")?;
        let ipa =
            l.choices().get(n as usize).map(|c| c.ipa.clone()).ok_or_else(|| format!("choose: 0 to {}", l.choices().len().saturating_sub(1)))?;
        if let Some(l) = app.narration.learn.learn.as_mut() {
            l.ipa = ipa;
        }
    }
    if let Some(text) = p.get("respell").and_then(Value::as_str) {
        respell(app, text)?;
    }
    if let Some(ipa) = p.get("ipa").and_then(Value::as_str) {
        if reviewing(app).is_none() {
            return Err("nothing to review: record a word first".into());
        }
        if let Some(l) = app.narration.learn.learn.as_mut() {
            l.ipa = ipa.trim().chars().take(400).collect();
        }
    }
    match p.get("play").and_then(Value::as_str) {
        Some("recording") => play_recording(app)?,
        Some("voice") => match p.get("choice").and_then(Value::as_u64) {
            Some(n) => {
                let ipa = reviewing(app).and_then(|l| l.choices().get(n as usize)).map(|c| c.ipa.clone()).ok_or("choice: no such choice")?;
                hear(app, &ipa)?;
            }
            None => hear_candidate(app)?,
        },
        Some(other) => return Err(format!("play: recording or voice, not {other:?}")),
        None => {}
    }
    Ok(status(app))
}

/// Play the learning's recording.
pub fn play_recording(app: &mut SplinxApp) -> Result<(), String> {
    let path = reviewing(app).map(|l| l.path.clone()).ok_or("nothing recorded to play")?;
    super::play_file(app, &path);
    Ok(())
}

/// The voice reading the word with the phonemes under review.
pub fn hear_candidate(app: &mut SplinxApp) -> Result<(), String> {
    let ipa = reviewing(app).ok_or("nothing to hear: record a word first")?.ipa.clone();
    hear(app, &ipa)
}

/// The voice reading the word under review with the phonemes `ipa`.
pub fn hear(app: &mut SplinxApp, ipa: &str) -> Result<(), String> {
    let w = reviewing(app).ok_or("nothing to hear: record a word first")?.written.clone();
    if ipa.trim().is_empty() {
        return Err("no phonemes to hear".into());
    }
    super::test_speak_with(app, &w, None, Some(json!({"written": w, "ipa": ipa})));
    Ok(())
}

/// `narration.lexicon.keep`: add the entry learned (with `ipa` given, those phonemes).
pub fn keep(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    if let Some(ipa) = p.get("ipa").and_then(Value::as_str) {
        review(app, &json!({"ipa": ipa}))?;
    }
    let l = reviewing(app).ok_or("nothing to keep: record a word first, and wait until it is recognised")?;
    let Stage::Review(h) = &l.stage else { return Err("still recognising".into()) };
    if l.ipa.is_empty() {
        return Err("no phonemes to keep".into());
    }
    let mut entry =
        json!({"written": l.written, "ipa": l.ipa, "source": "recording", "file": l.stored, "scope": if l.global { "global" } else { "document" }});
    if h.seconds > 0.0 {
        entry["seconds"] = json!((h.seconds * 1000.0).round() / 1000.0);
    }
    let written = l.written.clone();
    let r = super::run(app, "narration.lexicon.add", entry)?;
    app.narration.learn.learn = None;
    super::test_speak(app, &written, None);
    Ok(r)
}

/// `narration.lexicon.discard`: drop the learning (a recording under way stops).
pub fn discard(app: &mut SplinxApp) -> Value {
    if matches!(app.narration.learn.learn.as_ref().map(|l| &l.stage), Some(Stage::Recording { .. })) {
        let _ = stop(app, false);
    }
    let had = app.narration.learn.learn.take().is_some();
    json!({"discarded": had})
}

/// Where the learning is, for `narration.lexicon.review`.
pub fn status(app: &SplinxApp) -> Value {
    let Some(l) = &app.narration.learn.learn else { return json!({"stage": "idle", "error": app.narration.learn.error}) };
    let (stage, extra) = match &l.stage {
        Stage::Recording { input, since, .. } => ("recording", json!({"level": input.level(), "seconds": (crate::now_ms() - since) / 1000.0})),
        #[cfg(not(target_arch = "wasm32"))]
        Stage::Recognising { .. } => ("recognising", json!({})),
        Stage::Review(h) => {
            let choices: Vec<Value> = h.choices.iter().map(|c| json!({"ipa": c.ipa, "source": c.source, "fit": c.fit})).collect();
            ("review", json!({"heard": h.heard, "default": h.default, "suggested": h.ipa, "seconds": h.seconds, "choices": choices}))
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let respelling = l.respelling.is_some();
    #[cfg(target_arch = "wasm32")]
    let respelling = false;
    let mut v = json!({"stage": stage, "written": l.written, "scope": if l.global { "global" } else { "document" }, "ipa": l.ipa, "file": l.stored,
        "takes": l.takes.len() + 1, "respell": l.respell, "respelling": respelling});
    if let (Some(a), Some(b)) = (v.as_object_mut(), extra.as_object()) {
        a.extend(b.clone());
    }
    v
}
