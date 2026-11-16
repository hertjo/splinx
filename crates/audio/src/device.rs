//! The speakers: the default output device through `cpal` (Core Audio on macOS, WASAPI on Windows, ALSA or
//! PulseAudio on Linux), playing a [`Renderer`]'s blocks.
//!
//! Keep a [`Device`] on the thread that opened it: audio streams aren't `Send` everywhere. The callback measures the
//! output's latency (from the time it was called to the time its block will be heard) and gives it to the clock.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::transport::{Renderer, Transport};

/// An open output device playing a transport.
pub struct Device {
    _stream: cpal::Stream,
    pub transport: Transport,
    /// The device's name, rate and channels.
    pub name: String,
    pub rate: u32,
    pub channels: usize,
}

/// Milliseconds since the Unix epoch: the clock the user interface reads positions with.
pub fn now_ms() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

/// Open the default output and play a new transport on it.
pub fn open() -> Result<Device, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no speakers found")?;
    let name = device.description().map(|d| d.to_string()).unwrap_or_else(|_| "speakers".into());
    let config = device.default_output_config().map_err(|e| format!("the speakers: {e}"))?;
    let (rate, channels) = (config.sample_rate(), usize::from(config.channels().max(1)));
    let (transport, renderer) = Transport::new(rate);
    fn build<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        channels: usize,
        mut renderer: Renderer,
    ) -> Result<cpal::Stream, cpal::Error> {
        let mut buf: Vec<f32> = Vec::new();
        let rate = f64::from(renderer.rate());
        device.build_output_stream(
            config,
            move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                let lag = ts.playback.duration_since(ts.callback);
                renderer.set_latency((lag.as_secs_f64() * rate) as u64);
                buf.clear();
                buf.resize(data.len(), 0.0);
                renderer.render(&mut buf, channels, now_ms());
                for (o, s) in data.iter_mut().zip(&buf) {
                    *o = T::from_sample(*s);
                }
            },
            |e| eprintln!("speakers: {e}"),
            None,
        )
    }
    let cfg: cpal::StreamConfig = config.into();
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, cfg, channels, renderer),
        SampleFormat::I16 => build::<i16>(&device, cfg, channels, renderer),
        SampleFormat::U16 => build::<u16>(&device, cfg, channels, renderer),
        SampleFormat::I32 => build::<i32>(&device, cfg, channels, renderer),
        f => return Err(format!("the speakers' sample format ({f}) isn't supported")),
    }
    .map_err(|e| format!("couldn't open the speakers: {e}"))?;
    stream.play().map_err(|e| format!("couldn't start the speakers: {e}"))?;
    Ok(Device { _stream: stream, transport, name, rate, channels })
}
