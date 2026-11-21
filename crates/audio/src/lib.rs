//! Splinx audio: the sound of an explainer's timeline, heard in the app as it plays.
//!
//! - [`align`]: forced alignment, when each word of a known text is spoken in a recording;
//! - [`clean`]: a recorded take cleaned up (high-pass, plosives, clicks, spectral-gating noise reduction, trim);
//! - [`duck`]: the music ducked under the voice (side-chain from the narration, look-ahead, attack, release);
//! - [`decode`]: WAV and AIFF read in pure Rust (8/16/24/32-bit integer and 32/64-bit float, AIFF-C included), other
//!   formats (MP3, M4A, FLAC…) through `ffmpeg` when it is installed;
//! - [`resample`]: a cubic resampler, so every clip plays at the output's rate;
//! - [`loudness`]: loudness to ITU-R BS.1770 / EBU R128 (K-weighting, gating, momentary, short-term, integrated)
//!   and true peak;
//! - [`peaks`]: each sound's waveform summarised once as a pyramid of min/max/RMS buckets, so a waveform draws in
//!   time proportional to the pixels shown at any zoom;
//! - [`mix`]: the clips of the narration, sound and music tracks mixed sample-accurately at their places, with each
//!   track's level, mute and solo;
//! - [`sfx`]: a small library of synthesised sound effects (whoosh, impact, chime, riser, click, tick);
//! - [`stretch`]: playback faster or slower than real time with the pitch kept (WSOLA), from half to twice the
//!   speed;
//! - [`transport`]: play, pause, seek, loop a range, scrub, the speed and the level meter, shared between the user
//!   interface and the audio thread; its position is the clock the frames follow;
//! - [`device`] (desktop): the speakers, through `cpal` (Core Audio, WASAPI, ALSA/PulseAudio).
//!
//! Without a sound device (tests, a headless run, the web) the same transport runs on a virtual output that the
//! caller advances, so playback, loops and the clock behave the same with or without speakers.

pub mod align;
pub mod clean;
pub mod decode;
pub mod duck;
pub mod loudness;
pub mod mix;
pub mod peaks;
pub mod resample;
pub mod sfx;
pub mod stretch;
pub mod transport;

#[cfg(all(feature = "device", not(target_arch = "wasm32")))]
pub mod device;

/// Decoded sound: one channel (mono) or two (left, right) of samples in −1…1 at `rate` per second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    pub rate: u32,
    /// One or two channels, all the same length.
    pub channels: Vec<Vec<f32>>,
}

impl Audio {
    /// Mono sound.
    pub fn mono(rate: u32, samples: Vec<f32>) -> Audio {
        Audio { rate, channels: vec![samples] }
    }

    /// Stereo sound (the shorter channel is padded with silence).
    pub fn stereo(rate: u32, mut left: Vec<f32>, mut right: Vec<f32>) -> Audio {
        let n = left.len().max(right.len());
        left.resize(n, 0.0);
        right.resize(n, 0.0);
        Audio { rate, channels: vec![left, right] }
    }

    /// Frames (samples per channel).
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// Its length in seconds.
    pub fn seconds(&self) -> f64 {
        if self.rate == 0 { 0.0 } else { self.frames() as f64 / f64::from(self.rate) }
    }

    /// The left and right sample of frame `i` (a mono sound gives the same to both; past the end: silence).
    #[inline]
    pub fn frame(&self, i: usize) -> (f32, f32) {
        match self.channels.as_slice() {
            [m] => {
                let s = m.get(i).copied().unwrap_or(0.0);
                (s, s)
            }
            [l, r, ..] => (l.get(i).copied().unwrap_or(0.0), r.get(i).copied().unwrap_or(0.0)),
            [] => (0.0, 0.0),
        }
    }

    /// The same sound at `rate` per second ([`resample::cubic`]).
    pub fn resampled(&self, rate: u32) -> Audio {
        if rate == self.rate || rate == 0 || self.rate == 0 {
            return self.clone();
        }
        Audio { rate, channels: self.channels.iter().map(|c| resample::cubic(c, self.rate, rate)).collect() }
    }
}

/// Decibels of an amplitude (silence is clamped to −120 dB).
pub fn db(amplitude: f32) -> f32 {
    20.0 * amplitude.abs().max(1e-6).log10()
}

/// The amplitude of a level in decibels.
pub fn amplitude(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
