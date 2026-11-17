//! The microphone and the speakers (through `cpal`: Core Audio, WASAPI, ALSA/PulseAudio).
//!
//! A [`Mic`] records the default input, mixed to mono, until it is [taken](Mic::finish); its [level](Mic::level) moves a
//! meter while it listens. A [`Player`] plays samples pushed into its queue (from any thread, through a
//! [`PlayQueue`]) on the default output, and [clears](PlayQueue::clear) at once. Keep each on the thread that made it:
//! audio streams aren't `Send` everywhere.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use crate::{Pcm, level};

/// The microphone, recording.
pub struct Mic {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    /// The latest block's level (f32 bits).
    meter: Arc<AtomicU32>,
}

/// At most this long a recording (longer is cut: a forgotten microphone doesn't fill the memory).
const MAX_SECONDS: usize = 600;

impl Mic {
    /// Start recording from the default input.
    pub fn start() -> Result<Mic, String> {
        Mic::start_on(None)
    }

    /// Start recording from the input named `name` (none, or not found: the default).
    pub fn start_on(name: Option<&str>) -> Result<Mic, String> {
        let host = cpal::default_host();
        let named = name.and_then(|n| host.input_devices().ok()?.find(|d| d.description().ok().is_some_and(|x| x.to_string() == n)));
        let device = named.or_else(|| host.default_input_device()).ok_or("no microphone found")?;
        let config = device.default_input_config().map_err(|e| format!("the microphone: {e}"))?;
        let (rate, channels) = (config.sample_rate(), usize::from(config.channels().max(1)));
        let samples = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 30)));
        let meter = Arc::new(AtomicU32::new(0));
        let limit = rate as usize * MAX_SECONDS;
        fn build<T: SizedSample>(
            device: &cpal::Device,
            config: cpal::StreamConfig,
            channels: usize,
            limit: usize,
            samples: Arc<Mutex<Vec<f32>>>,
            meter: Arc<AtomicU32>,
        ) -> Result<cpal::Stream, cpal::Error>
        where
            f32: FromSample<T>,
        {
            device.build_input_stream(
                config,
                move |data: &[T], _: &cpal::InputCallbackInfo| {
                    let mono: Vec<f32> =
                        data.chunks(channels).map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / f.len() as f32).collect();
                    meter.store(level(&mono).to_bits(), Ordering::Relaxed);
                    if let Ok(mut s) = samples.lock()
                        && s.len() < limit
                    {
                        s.extend_from_slice(&mono);
                    }
                },
                |e| eprintln!("microphone: {e}"),
                None,
            )
        }
        let cfg: cpal::StreamConfig = config.into();
        let (s, m) = (samples.clone(), meter.clone());
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, cfg, channels, limit, s, m),
            SampleFormat::I16 => build::<i16>(&device, cfg, channels, limit, s, m),
            SampleFormat::U16 => build::<u16>(&device, cfg, channels, limit, s, m),
            SampleFormat::I32 => build::<i32>(&device, cfg, channels, limit, s, m),
            SampleFormat::U8 => build::<u8>(&device, cfg, channels, limit, s, m),
            f => return Err(format!("the microphone's sample format ({f}) isn't supported")),
        }
        .map_err(|e| format!("couldn't open the microphone: {e}"))?;
        stream.play().map_err(|e| format!("couldn't start the microphone: {e}"))?;
        Ok(Mic { stream, samples, rate, meter })
    }

    /// Its sample rate.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Everything heard from sample `from` on (mono), for watching a recording as it goes.
    pub fn since(&self, from: usize) -> Vec<f32> {
        self.samples.lock().map(|s| s.get(from..).map(<[f32]>::to_vec).unwrap_or_default()).unwrap_or_default()
    }

    /// How loud it is now (0–1).
    pub fn level(&self) -> f32 {
        f32::from_bits(self.meter.load(Ordering::Relaxed))
    }

    /// How long it has recorded.
    pub fn seconds(&self) -> f64 {
        self.samples.lock().map_or(0.0, |s| s.len() as f64 / f64::from(self.rate))
    }

    /// Stop, and what it heard.
    pub fn finish(self) -> Pcm {
        let _ = self.stream.pause();
        drop(self.stream);
        let samples = self.samples.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
        Pcm { rate: self.rate, samples }
    }
}

/// The inputs (microphones) by name, and the default one's name.
pub fn inputs() -> (Vec<String>, Option<String>) {
    let host = cpal::default_host();
    let name = |d: &cpal::Device| d.description().ok().map(|x| x.to_string());
    let all = host.input_devices().map(|ds| ds.filter_map(|d| name(&d)).collect()).unwrap_or_default();
    (all, host.default_input_device().and_then(|d| name(&d)))
}

/// What a [`Player`] plays: samples at its rate, pushed from any thread.
#[derive(Clone)]
pub struct PlayQueue {
    inner: Arc<Mutex<VecDeque<f32>>>,
    rate: u32,
    meter: Arc<AtomicU32>,
}

impl PlayQueue {
    /// Queue `pcm` to play after what is queued.
    pub fn push(&self, pcm: &Pcm) {
        let samples = if pcm.rate == self.rate { pcm.samples.clone() } else { pcm.resampled(self.rate).samples };
        if let Ok(mut q) = self.inner.lock() {
            q.extend(samples);
        }
    }

    /// Stop at once: everything queued goes.
    pub fn clear(&self) {
        if let Ok(mut q) = self.inner.lock() {
            q.clear();
        }
    }

    /// Seconds of sound still queued.
    pub fn pending(&self) -> f64 {
        self.inner.lock().map_or(0.0, |q| q.len() as f64 / f64::from(self.rate))
    }

    /// How loud what is playing is (0–1).
    pub fn level(&self) -> f32 {
        f32::from_bits(self.meter.load(Ordering::Relaxed))
    }
}

/// The speakers, playing what is queued.
pub struct Player {
    _stream: cpal::Stream,
    queue: PlayQueue,
}

impl Player {
    /// Open the default output.
    pub fn start() -> Result<Player, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no speakers found")?;
        let config = device.default_output_config().map_err(|e| format!("the speakers: {e}"))?;
        let (rate, channels) = (config.sample_rate(), usize::from(config.channels().max(1)));
        let queue = PlayQueue { inner: Arc::new(Mutex::new(VecDeque::new())), rate, meter: Arc::new(AtomicU32::new(0)) };
        fn build<T: SizedSample + FromSample<f32>>(
            device: &cpal::Device,
            config: cpal::StreamConfig,
            channels: usize,
            queue: PlayQueue,
        ) -> Result<cpal::Stream, cpal::Error> {
            device.build_output_stream(
                config,
                move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                    let mut played = Vec::with_capacity(data.len() / channels);
                    if let Ok(mut q) = queue.inner.lock() {
                        for frame in data.chunks_mut(channels) {
                            let s = q.pop_front().unwrap_or(0.0);
                            played.push(s);
                            for out in frame {
                                *out = T::from_sample(s);
                            }
                        }
                    } else {
                        for out in data.iter_mut() {
                            *out = T::EQUILIBRIUM;
                        }
                    }
                    queue.meter.store(level(&played).to_bits(), Ordering::Relaxed);
                },
                |e| eprintln!("speakers: {e}"),
                None,
            )
        }
        let cfg: cpal::StreamConfig = config.into();
        let q = queue.clone();
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, cfg, channels, q),
            SampleFormat::I16 => build::<i16>(&device, cfg, channels, q),
            SampleFormat::U16 => build::<u16>(&device, cfg, channels, q),
            SampleFormat::I32 => build::<i32>(&device, cfg, channels, q),
            f => return Err(format!("the speakers' sample format ({f}) isn't supported")),
        }
        .map_err(|e| format!("couldn't open the speakers: {e}"))?;
        stream.play().map_err(|e| format!("couldn't start the speakers: {e}"))?;
        Ok(Player { _stream: stream, queue })
    }

    /// Its queue, to push sound into from any thread.
    pub fn queue(&self) -> PlayQueue {
        self.queue.clone()
    }
}
