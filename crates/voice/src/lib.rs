//! Splinx's voice: talking to the agent and hearing it answer.
//!
//! - [`text`]: what a voice reads of a Markdown reply (no code, tables or maths), the reply cut into sentences as it
//!   streams in, and dictation tidied (fillers dropped, the first letter capitalised);
//! - [`wav`]: 16-bit WAV in and out;
//! - [`audio`] (desktop): the microphone ([`audio::Mic`], mono, its level for a meter) and the speakers
//!   ([`audio::Player`], a queue that plays as it fills and can be cleared at once);
//! - [`local`] (desktop): speech to text on this computer (Whisper, a model downloaded once);
//! - [`cloud`] and [`system`] (desktop): speech to text through Wispr Flow, OpenAI or ElevenLabs, and a voice from OpenAI,
//!   ElevenLabs or the computer's own (`say`, Windows' speech synthesizer, `espeak-ng`);
//! - [`speaker`] (desktop): reads a streamed reply aloud sentence by sentence, the next one made while the last plays,
//!   and stops at once (when the user starts talking).
//!
//! Audio is mono `f32` samples in −1…1 ([`Pcm`]); speech to text takes 16 kHz.

pub mod text;
pub mod wav;

#[cfg(not(target_arch = "wasm32"))]
pub mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub mod cloud;
#[cfg(not(target_arch = "wasm32"))]
pub mod local;
#[cfg(not(target_arch = "wasm32"))]
pub mod speaker;
#[cfg(not(target_arch = "wasm32"))]
pub mod system;

/// Mono audio: `samples` in −1…1 at `rate` per second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Pcm {
    /// Its length in seconds.
    pub fn seconds(&self) -> f64 {
        if self.rate == 0 { 0.0 } else { self.samples.len() as f64 / f64::from(self.rate) }
    }

    /// The same sound at `rate` (linear interpolation: plenty for speech).
    pub fn resampled(&self, rate: u32) -> Pcm {
        Pcm { rate, samples: resample(&self.samples, self.rate, rate) }
    }
}

/// The rate speech to text takes.
pub const SPEECH_RATE: u32 = 16_000;

/// `samples` at `from` per second, at `to` per second.
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 || samples.is_empty() {
        return samples.to_vec();
    }
    let n = (samples.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    let step = f64::from(from) / f64::from(to);
    (0..n)
        .map(|i| {
            let x = i as f64 * step;
            let k = x.floor() as usize;
            let f = (x - k as f64) as f32;
            let a = samples[k.min(samples.len() - 1)];
            let b = samples[(k + 1).min(samples.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// The loudness of `samples` (root mean square) on a 0–1 scale a meter can show (speech sits around 0.3–0.8).
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    // about −50 dB to −6 dB, as 0 to 1
    let db = 20.0 * rms.max(1e-6).log10();
    ((db + 50.0) / 44.0).clamp(0.0, 1.0)
}

/// Where speech to text runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Listen {
    /// Whisper on this computer: the model file, and whether it is English only.
    Local { model: std::path::PathBuf, english: bool },
    /// Wispr Flow's Voice API (formats what is said as a prompt to an AI, and knows the words in the
    /// [`Context`]).
    Wispr { key: String },
    /// OpenAI's transcription (`model`: `gpt-4o-mini-transcribe`, `gpt-4o-transcribe` or `whisper-1`).
    OpenAi { key: String, model: String },
    /// ElevenLabs' Scribe.
    ElevenLabs { key: String },
}

/// What helps speech to text get it right: the unusual words it may hear (tool and layer names, "ray traced"),
/// the text already in the box before the cursor, and the conversation so far (role, text), latest last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub words: Vec<String>,
    pub before: String,
    pub conversation: Vec<(String, String)>,
}

/// What was said in `pcm`, by `listen`, with `cx` to help (blocking: run it off the UI thread).
#[cfg(not(target_arch = "wasm32"))]
pub fn transcribe(listen: &Listen, pcm: &Pcm, cx: &Context) -> Result<String, String> {
    match listen {
        Listen::Local { model, english } => local::transcribe(model, *english, pcm, cx),
        _ => cloud::transcribe(listen, pcm, cx),
    }
}

/// Which voice reads replies.
#[derive(Clone, Debug, PartialEq)]
pub enum Talk {
    /// The computer's own voice (`voice`: a name it knows, empty for its default; `rate`: 1 is normal).
    System { voice: String, rate: f32 },
    /// OpenAI's (`model` `gpt-4o-mini-tts`; `voice` such as `coral`, `marin` or `cedar`; `speed` 0.25–4).
    OpenAi { key: String, model: String, voice: String, speed: f32 },
    /// ElevenLabs' (`voice` an id; `model` such as `eleven_flash_v2_5`).
    ElevenLabs { key: String, voice: String, model: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_length_in_time_and_the_shape() {
        let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.01).sin()).collect();
        let p = Pcm { rate: 48_000, samples: tone }.resampled(SPEECH_RATE);
        assert_eq!(p.samples.len(), 16_000);
        assert!((p.seconds() - 1.0).abs() < 1e-9);
        // every third sample of the original
        assert!((p.samples[100] - (300.0f32 * 0.01).sin()).abs() < 1e-4);
    }

    #[test]
    fn silence_reads_as_nothing_and_speech_as_a_good_part_of_the_meter() {
        assert_eq!(level(&[0.0; 100]), 0.0);
        let speech: Vec<f32> = (0..1600).map(|i| 0.2 * (i as f32 * 0.3).sin()).collect();
        let l = level(&speech);
        assert!(l > 0.5 && l < 1.0, "{l}");
    }
}
