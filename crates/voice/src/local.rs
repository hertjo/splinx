//! Speech to text on this computer: Whisper (whisper.cpp; on a Mac it runs on the GPU through Metal) with a model
//! downloaded once into a folder of the caller's choosing. No account, no key, nothing leaves the machine.
//!
//! [`MODELS`] are the sizes offered; [`download`] fetches one (with progress, to a `.part` file renamed when
//! complete); [`transcribe`] keeps the last model loaded, so only the first dictation pays for loading it.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{Context, Pcm, SPEECH_RATE};

/// A Whisper model to download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    /// What settings call it: `fast`, `good`, `best`.
    pub id: &'static str,
    pub name: &'static str,
    /// Its file (in whisper.cpp's model repository).
    pub file: &'static str,
    /// Roughly how big, in MB.
    pub mb: u32,
    /// English only (else it hears any language).
    pub english: bool,
}

/// The models offered, smallest first.
pub const MODELS: &[Model] = &[
    Model { id: "fast", name: "Fast (Whisper base, English)", file: "ggml-base.en.bin", mb: 148, english: true },
    Model { id: "good", name: "Good (Whisper small, English)", file: "ggml-small.en.bin", mb: 488, english: true },
    Model { id: "best", name: "Best (Whisper large-v3 turbo, any language)", file: "ggml-large-v3-turbo-q5_0.bin", mb: 574, english: false },
];

/// The model a settings id names.
pub fn model(id: &str) -> Option<Model> {
    MODELS.iter().copied().find(|m| m.id == id)
}

/// Where `m` is (or will be) in `dir`.
pub fn path(dir: &Path, m: Model) -> PathBuf {
    dir.join(m.file)
}

/// Is `m` downloaded into `dir`?
pub fn downloaded(dir: &Path, m: Model) -> bool {
    std::fs::metadata(path(dir, m)).is_ok_and(|md| md.len() > 10 << 20)
}

/// A download's progress, shared with the thread doing it.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub done: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    /// Set to stop it.
    pub cancel: Arc<AtomicBool>,
}

impl Progress {
    /// The share done (0–1; 0 until the size is known).
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed);
        if t == 0 { 0.0 } else { (self.done.load(Ordering::Relaxed) as f64 / t as f64) as f32 }
    }
}

/// Download `m` into `dir` (blocking: run it on a thread), reporting to `progress`. → its path.
pub fn download(dir: &Path, m: Model, progress: &Progress) -> Result<PathBuf, String> {
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", m.file);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut resp = agent.get(&url).call().map_err(|e| format!("couldn't reach the model download: {e}"))?;
    if resp.status().as_u16() >= 300 {
        return Err(format!("the model download answered {}", resp.status()));
    }
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(u64::from(m.mb) << 20);
    progress.total.store(total, Ordering::Relaxed);
    let part = dir.join(format!("{}.part", m.file));
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut body = resp.body_mut().with_config().limit(u64::MAX).reader();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            drop(out);
            let _ = std::fs::remove_file(&part);
            return Err("stopped".into());
        }
        let n = body.read(&mut buf).map_err(|e| format!("the download broke off: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress.done.store(done, Ordering::Relaxed);
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    if done < 10 << 20 {
        let _ = std::fs::remove_file(&part);
        return Err("the download was too small to be a model".into());
    }
    let to = path(dir, m);
    std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// The model loaded last, kept for the next dictation.
static LOADED: Mutex<Option<(PathBuf, WhisperContext)>> = Mutex::new(None);

/// Free the loaded model. Call before the process exits: whisper.cpp's GPU (Metal) device asserts at exit while a
/// model is still loaded. (A dictation under way keeps it; it is freed with the process then.)
pub fn unload() {
    if let Ok(mut loaded) = LOADED.try_lock() {
        *loaded = None;
    }
}

/// What was said in `pcm`, by the model at `model` (English only when `english`), with `cx`'s words as a hint.
pub fn transcribe(model: &Path, english: bool, pcm: &Pcm, cx: &Context) -> Result<String, String> {
    let mut loaded = LOADED.lock().map_err(|_| "the speech model is busy")?;
    if loaded.as_ref().is_none_or(|(p, _)| p != model) {
        *loaded = None;
        let ctx = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|e| format!("couldn't load the speech model: {e}"))?;
        *loaded = Some((model.to_path_buf(), ctx));
    }
    let Some((_, ctx)) = loaded.as_ref() else { return Err("no speech model".into()) };
    let mut state = ctx.create_state().map_err(|e| e.to_string())?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(if english { "en" } else { "auto" }));
    // the words it should know and how the text so far reads, as the prompt it continues
    let prompt = format!("{}. {}", cx.words.join(", "), cx.before.chars().rev().take(200).collect::<String>().chars().rev().collect::<String>());
    params.set_initial_prompt(prompt.trim());
    params.set_n_threads(std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_suppress_blank(true);
    params.set_no_context(true);
    let samples = pcm.resampled(SPEECH_RATE).samples;
    state.full(params, &samples).map_err(|e| format!("the speech model failed: {e}"))?;
    let text: String = state.as_iter().map(|s| s.to_str_lossy().map(|t| t.to_string()).unwrap_or_default()).collect::<Vec<_>>().join(" ");
    // Whisper writes "[BLANK_AUDIO]" or "(music)" for no speech
    let text = text.split_whitespace().filter(|w| !(w.starts_with('[') && w.ends_with(']'))).collect::<Vec<_>>().join(" ");
    Ok(text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_have_their_files_and_sizes() {
        assert_eq!(model("best").map(|m| m.file), Some("ggml-large-v3-turbo-q5_0.bin"));
        assert!(MODELS.windows(2).all(|w| w[0].mb < w[1].mb));
        let dir = std::env::temp_dir().join("splinx-voice-none");
        assert!(!downloaded(&dir, MODELS[0]));
    }
}
