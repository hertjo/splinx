//! Playback: the timeline's sounds decoded off the user interface's thread, mixed by [`splinx_audio`], heard on the
//! speakers, and the transport's position driving the frames shown.
//!
//! **Audio is the master clock.** While the script timeline plays, each frame of the app reads the transport's
//! position (the sample being heard, latency taken off), turns it into animation time through the holds
//! ([`splinx_doc::narration::TimeMap::anim`]) and shows that frame. Frames never pace the sound: a slow frame of the
//! app drops a frame of the animation, never a sample.
//!
//! Without speakers (a headless run, the tests, the web) the transport plays on a virtual output advanced each frame
//! by the wall clock, so playback behaves the same.

use std::collections::HashMap;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, Sender, channel};

use splinx_audio::Audio;
use splinx_audio::mix::{Program, Track};
use splinx_audio::peaks::Peaks;
use splinx_audio::transport::{Meter, Transport, Virtual};

use super::assemble::Assembly;

/// A sound decoded for playback: at the output's rate (and sped up, for a line played faster), with its peaks.
pub struct Loaded {
    pub audio: Arc<Audio>,
    pub peaks: Peaks,
    /// The file's own length (seconds), before any tempo.
    pub seconds: f64,
}

/// A sound to decode: its file, the rate to play it at, its tempo in thousandths.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: String,
    pub rate: u32,
    pub tempo: u32,
}

impl Key {
    pub fn new(path: &str, rate: u32, tempo: f64) -> Key {
        let tempo = if tempo.is_finite() && tempo > 0.0 { (tempo * 1000.0).round() as u32 } else { 1000 };
        Key { path: path.to_string(), rate, tempo }
    }
}

pub enum Load {
    Loading,
    Ready(Arc<Loaded>),
    Failed(String),
}

/// Where the transport plays.
enum Output {
    None,
    /// The speakers: the stream lives here (it isn't `Send` everywhere).
    Device(#[allow(dead_code)] Box<dyn std::any::Any>),
    Virtual(Box<Virtual>),
}

/// Opens the speakers (desktop): the transport, the stream to keep, the device's name.
pub type OpenAudioFn = Box<dyn FnMut() -> Result<(Transport, Box<dyn std::any::Any>, String), String>>;

/// The app's playback.
pub struct AudioState {
    pub transport: Option<Transport>,
    output: Output,
    /// The speakers' name, or why there are none.
    pub device: String,
    pub loads: HashMap<Key, Load>,
    #[cfg(not(target_arch = "wasm32"))]
    requests: Option<Sender<(Key, Option<std::path::PathBuf>)>>,
    #[cfg(not(target_arch = "wasm32"))]
    results: Option<Receiver<(Key, Result<Loaded, String>)>>,
    /// Bumped when a sound finishes loading.
    pub generation: u64,
    /// What the program playing was built from.
    program_key: u64,
    /// The script timeline's playback is the transport's.
    pub driving: bool,
    /// Stop when the position reaches this (a line played on its own).
    pub stop_at: Option<f64>,
    ended_seen: u64,
    /// The meter as shown: peak hold (amplitude) and since when.
    pub hold: [f32; 2],
    hold_at: f64,
    /// The last meter reading, smoothed.
    pub meter: Meter,
}

impl Default for AudioState {
    fn default() -> Self {
        AudioState {
            transport: None,
            output: Output::None,
            device: String::new(),
            loads: HashMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            requests: None,
            #[cfg(not(target_arch = "wasm32"))]
            results: None,
            generation: 0,
            program_key: 0,
            driving: false,
            stop_at: None,
            ended_seen: 0,
            hold: [0.0; 2],
            hold_at: 0.0,
            meter: Meter::default(),
        }
    }
}

/// The rate sounds are decoded at before an output is open.
pub const DEFAULT_RATE: u32 = 48_000;

impl AudioState {
    /// The output's rate.
    pub fn rate(&self) -> u32 {
        self.transport.as_ref().map_or(DEFAULT_RATE, Transport::rate)
    }

    /// Open the output: the speakers when the host can, else a virtual one.
    pub fn ensure_output(&mut self, open: Option<&mut OpenAudioFn>) -> Transport {
        if let Some(t) = &self.transport {
            return t.clone();
        }
        match open.map(|f| f()) {
            Some(Ok((t, stream, name))) => {
                self.transport = Some(t.clone());
                self.output = Output::Device(stream);
                self.device = name;
                t
            }
            other => {
                if let Some(Err(e)) = other {
                    self.device = e;
                }
                let (t, r) = Transport::new(DEFAULT_RATE);
                self.transport = Some(t.clone());
                self.output = Output::Virtual(Box::new(Virtual::new(r)));
                t
            }
        }
    }

    /// Speakers are playing (not a virtual output).
    pub fn has_device(&self) -> bool {
        matches!(self.output, Output::Device(_))
    }

    /// Advance a virtual output to `now` (the speakers advance themselves).
    pub fn pump(&mut self, now: f64) {
        if let Output::Virtual(v) = &mut self.output {
            v.pump(now);
        }
    }

    /// Tests: make `frames` frames of a virtual output and return them.
    #[cfg(test)]
    pub fn take(&mut self, frames: usize, now: f64) -> Option<Vec<f32>> {
        match &mut self.output {
            Output::Virtual(v) => Some(v.take(frames, now)),
            _ => None,
        }
    }

    /// The loaded sound for `key`, asking for it when it isn't (decoded in the background).
    pub fn load(&mut self, key: &Key) -> Option<Arc<Loaded>> {
        match self.loads.get(key) {
            Some(Load::Ready(l)) => return Some(l.clone()),
            Some(_) => return None,
            None => {}
        }
        self.loads.insert(key.clone(), Load::Loading);
        self.request(key.clone());
        None
    }

    /// Why a sound couldn't be loaded.
    pub fn failure(&self, key: &Key) -> Option<&str> {
        match self.loads.get(key) {
            Some(Load::Failed(e)) => Some(e),
            _ => None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn request(&mut self, key: Key) {
        if self.requests.is_none() {
            let (tx, rx) = channel::<(Key, Option<std::path::PathBuf>)>();
            let (rtx, rrx) = channel();
            let ok = std::thread::Builder::new()
                .name("splinx-audio-load".into())
                .spawn(move || {
                    while let Ok((key, ffmpeg)) = rx.recv() {
                        let r = decode(&key, ffmpeg.as_deref());
                        if rtx.send((key, r)).is_err() {
                            return;
                        }
                    }
                })
                .is_ok();
            if ok {
                self.requests = Some(tx);
                self.results = Some(rrx);
            }
        }
        let ffmpeg = splinx_engine::search_path::find_tool("ffmpeg").ok();
        let sent = self.requests.as_ref().is_some_and(|tx| tx.send((key.clone(), ffmpeg)).is_ok());
        if !sent {
            self.loads.insert(key, Load::Failed("couldn't start loading sounds".into()));
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn request(&mut self, key: Key) {
        self.loads.insert(key, Load::Failed("sounds play in the desktop app".into()));
    }

    /// Load a sound now, on this thread (tests and the headless film).
    pub fn load_now(&mut self, key: &Key) -> Option<Arc<Loaded>> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let r = decode(key, None);
            let v = match r {
                Ok(l) => {
                    let l = Arc::new(l);
                    self.loads.insert(key.clone(), Load::Ready(l.clone()));
                    Some(l)
                }
                Err(e) => {
                    self.loads.insert(key.clone(), Load::Failed(e));
                    None
                }
            };
            self.generation += 1;
            v
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = key;
            None
        }
    }

    /// Take decoded sounds. True when any arrived.
    pub fn poll_loads(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut any = false;
            if let Some(rx) = &self.results {
                while let Ok((key, r)) = rx.try_recv() {
                    self.loads.insert(
                        key,
                        match r {
                            Ok(l) => Load::Ready(Arc::new(l)),
                            Err(e) => Load::Failed(e),
                        },
                    );
                    any = true;
                }
            }
            if any {
                self.generation += 1;
            }
            any
        }
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Play the assembly's sounds from now on (rebuilt only when they changed).
    pub fn update_program(&mut self, asm: &Assembly) {
        let Some(t) = self.transport.clone() else { return };
        let rate = t.rate();
        let mut clips = Vec::new();
        let mut key = std::hash::DefaultHasher::new();
        use std::hash::{Hash, Hasher};
        rate.hash(&mut key);
        self.generation.hash(&mut key);
        for c in &asm.clips {
            let Some(path) = &c.path else { continue };
            let k = Key::new(path, rate, c.tempo);
            let Some(l) = self.load(&k) else { continue };
            let start = (c.start * f64::from(rate)).round() as i64;
            let offset = (c.offset / c.tempo.max(0.25) * f64::from(rate)).round().max(0.0) as usize;
            let want = ((c.end - c.start) * f64::from(rate)).round().max(0.0) as usize;
            let len = want.min(l.audio.frames().saturating_sub(offset));
            let fade_in = (c.fade_in * f64::from(rate)).round().max(0.0) as usize;
            let fade_out = (c.fade_out * f64::from(rate)).round().max(0.0) as usize;
            (path, start, offset, len, c.volume.to_bits(), c.track, fade_in, fade_out).hash(&mut key);
            clips.push(splinx_audio::mix::Clip {
                fade_in,
                fade_out,
                ..splinx_audio::mix::Clip::new(c.track, l.audio.clone(), start, offset, len, c.volume)
            });
        }
        let end = (asm.length * f64::from(rate)).round().max(0.0) as u64;
        end.hash(&mut key);
        let key = key.finish();
        if key != self.program_key {
            self.program_key = key;
            t.set_program(Program::new(rate, clips, end));
        }
    }

    /// The meter for drawing: the reading, and a peak hold that falls back after a second.
    pub fn read_meter(&mut self, now: f64) -> (Meter, [f32; 2]) {
        let Some(t) = &self.transport else { return (Meter::default(), [0.0; 2]) };
        let m = if t.playing() { t.meter() } else { Meter::default() };
        let stale = now - self.hold_at > 1200.0;
        for (c, hold) in self.hold.iter_mut().enumerate() {
            // falls at about 20 dB a second
            self.meter.peak[c] = m.peak[c].max(self.meter.peak[c] * 0.86);
            self.meter.rms[c] = m.rms[c].max(self.meter.rms[c] * 0.86);
            if m.peak[c] >= *hold || stale {
                *hold = m.peak[c];
                self.hold_at = now;
            }
        }
        (self.meter, self.hold)
    }

    /// The transport stopped at the end since last asked.
    pub fn take_ended(&mut self) -> bool {
        let Some(t) = &self.transport else { return false };
        let e = t.ended();
        let ended = e != self.ended_seen;
        self.ended_seen = e;
        ended
    }
}

/// Decode, resample, speed up and summarise a sound (the loader thread).
#[cfg(not(target_arch = "wasm32"))]
fn decode(key: &Key, ffmpeg: Option<&std::path::Path>) -> Result<Loaded, String> {
    let a = splinx_audio::decode::decode_file(std::path::Path::new(&key.path), ffmpeg)?;
    let seconds = a.seconds();
    let mut a = a.resampled(key.rate);
    // stereo or mono only
    a.channels.truncate(2);
    if key.tempo != 1000 {
        a = stretched(&a, f64::from(key.tempo) / 1000.0);
    }
    let peaks = Peaks::new(&a);
    Ok(Loaded { audio: Arc::new(a), peaks, seconds })
}

/// `a` played `tempo` times as fast, its pitch kept.
pub fn stretched(a: &Audio, tempo: f64) -> Audio {
    let mut w = splinx_audio::stretch::Wsola::new(a.rate);
    w.reset(0.0);
    let frames = (a.frames() as f64 / tempo).ceil() as usize;
    let mut out = vec![0.0f32; 2 * frames];
    let mut src = |at: i64, buf: &mut [f32]| {
        for (k, s) in buf.chunks_mut(2).enumerate() {
            let i = at + k as i64;
            let (l, r) = if i < 0 { (0.0, 0.0) } else { a.frame(i as usize) };
            s[0] = l;
            s[1] = r;
        }
    };
    w.process(&mut out, tempo, &mut src);
    let (l, r): (Vec<f32>, Vec<f32>) = out.chunks(2).map(|s| (s[0], s[1])).unzip();
    Audio::stereo(a.rate, l, r)
}

/// The track a script sound's kind goes on.
pub fn track_name(t: Track) -> &'static str {
    match t {
        Track::Narration => "Narration",
        Track::Sound => "Sound",
        Track::Music => "Music",
    }
}
