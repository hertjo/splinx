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

/// A sound decoded for playback: at the output's rate (and sped up, for a line played faster), with its peaks, its
/// loudness and its level every 10 ms (for ducking).
pub struct Loaded {
    pub audio: Arc<Audio>,
    pub peaks: Peaks,
    /// The sound's own length (seconds), before any tempo (a cleaned take: after trimming).
    pub seconds: f64,
    /// Integrated loudness (LUFS) and true peak (dBTP).
    pub loudness: f64,
    pub true_peak: f64,
    /// Its level every 10 ms (dBFS), as played.
    pub activity: Arc<Vec<f32>>,
    /// Seconds trimmed off the head of the file (a cleaned take).
    pub trimmed: f64,
}

/// A sound to decode: its file (or `builtin:<effect>`), the rate to play it at, its tempo in thousandths, and how it
/// is cleaned up (a take's settings as JSON; empty: as recorded).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: String,
    pub rate: u32,
    pub tempo: u32,
    pub clean: String,
}

impl Key {
    pub fn new(path: &str, rate: u32, tempo: f64) -> Key {
        let tempo = if tempo.is_finite() && tempo > 0.0 { (tempo * 1000.0).round() as u32 } else { 1000 };
        Key { path: path.to_string(), rate, tempo, clean: String::new() }
    }

    /// A take cleaned up with `clean`.
    pub fn cleaned(path: &str, rate: u32, tempo: f64, clean: Option<&splinx_doc::mix::Clean>) -> Key {
        let mut k = Key::new(path, rate, tempo);
        if let Some(c) = clean {
            k.clean = serde_json::to_string(c).unwrap_or_default();
        }
        k
    }
}

/// The audio crate's clean-up settings from the document's.
pub fn clean_of(c: &splinx_doc::mix::Clean) -> splinx_audio::clean::Clean {
    splinx_audio::clean::Clean {
        highpass: c.highpass,
        highpass_hz: c.highpass_hz,
        plosives: c.plosives,
        declick: c.declick,
        denoise: c.denoise,
        strength: c.strength,
        trim: c.trim,
        margin: c.margin,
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
    /// The keyframe Timeline started the transport (and follows it while it plays).
    pub keyframes: bool,
    /// Stop when the position reaches this (a line played on its own).
    pub stop_at: Option<f64>,
    ended_seen: u64,
    /// The meter as shown: peak hold (amplitude) and since when.
    pub hold: [f32; 2],
    hold_at: f64,
    /// The last meter reading, smoothed.
    pub meter: Meter,
    /// The program last built (before the master gain), what it was built from, and the music's ducking.
    pub program: Option<Arc<Program>>,
    mix_key: u64,
    pub duck: Option<Arc<splinx_audio::mix::Envelope>>,
    /// The whole mix's loudness (measured in the background) for the program it was measured on.
    pub mix_loudness: Option<splinx_audio::loudness::Loudness>,
    measured_key: u64,
    #[cfg(not(target_arch = "wasm32"))]
    measuring: Option<Receiver<(u64, splinx_audio::loudness::Loudness)>>,
    /// The master gain (dB) bringing the mix to its loudness target.
    pub master_db: f64,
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
            keyframes: false,
            stop_at: None,
            ended_seen: 0,
            hold: [0.0; 2],
            hold_at: 0.0,
            meter: Meter::default(),
            program: None,
            mix_key: 0,
            duck: None,
            mix_loudness: None,
            measured_key: u64::MAX,
            #[cfg(not(target_arch = "wasm32"))]
            measuring: None,
            master_db: 0.0,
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

    /// Play the assembly's sounds from now on (rebuilt only when they changed): each clip at its place with its
    /// fades and volume envelope (a voice clip brought to the speech loudness), the music ducked under the voice and
    /// shaped by the points drawn on its lane, everything at the master gain that meets the loudness target.
    pub fn update_program(&mut self, asm: &Assembly) {
        let Some(t) = self.transport.clone() else { return };
        let rate = t.rate();
        let r = f64::from(rate);
        let mix = &asm.narration.mix;
        let mut clips = Vec::new();
        let mut voice: Vec<(i64, Arc<Vec<f32>>, f32)> = Vec::new();
        let mut key = std::hash::DefaultHasher::new();
        use std::hash::{Hash, Hasher};
        rate.hash(&mut key);
        self.generation.hash(&mut key);
        for c in &asm.clips {
            let Some(k) = c.key(rate) else { continue };
            let Some(l) = self.load(&k) else { continue };
            let start = (c.start * r).round() as i64;
            let offset = (c.offset / c.tempo.max(0.25) * r).round().max(0.0) as usize;
            let want = ((c.end - c.start) * r).round().max(0.0) as usize;
            let len = want.min(l.audio.frames().saturating_sub(offset));
            let fade_in = (c.fade_in * r).round().max(0.0) as usize;
            let fade_out = (c.fade_out * r).round().max(0.0) as usize;
            // a voice clip at the common speech loudness
            let mut gain = c.volume;
            if c.track == Track::Narration && mix.normalize && l.loudness.is_finite() {
                gain *= splinx_audio::amplitude((mix.speech - l.loudness).clamp(-24.0, 24.0) as f32);
            }
            let env: Vec<(i64, f32)> = c.volume_env.iter().map(|p| ((p.t * r).round() as i64, p.db as f32)).collect();
            (&k, start, offset, len, gain.to_bits(), c.track, fade_in, fade_out).hash(&mut key);
            for (f, d) in &env {
                (f, d.to_bits()).hash(&mut key);
            }
            let volume = (!env.is_empty()).then(|| Arc::new(splinx_audio::mix::Envelope::from_points(&env, 0, len as i64, rate / 100)));
            if c.track == Track::Narration {
                voice.push((start, l.activity.clone(), gain));
            }
            clips.push(splinx_audio::mix::Clip {
                fade_in,
                fade_out,
                volume,
                ..splinx_audio::mix::Clip::new(c.track, l.audio.clone(), start, offset, len, gain)
            });
        }
        let end = (asm.length * r).round().max(0.0) as u64;
        end.hash(&mut key);
        serde_json::to_string(mix).unwrap_or_default().hash(&mut key);
        let gains = super::render::track_gains(&asm.narration);
        for g in gains {
            g.to_bits().hash(&mut key);
        }
        let base = key.finish();
        if base != self.mix_key {
            self.mix_key = base;
            let mut p = Program::new(rate, clips, end);
            // the music: ducked under the voice, times the points drawn on its lane
            let d = &mix.duck;
            let duck = d.on.then(|| {
                let dk = splinx_audio::duck::Duck {
                    depth: d.depth as f32,
                    attack: d.attack,
                    release: d.release,
                    lookahead: d.lookahead,
                    ..Default::default()
                };
                splinx_audio::duck::envelope(&voice, rate, end, &dk)
            });
            let drawn = (!mix.music.is_empty()).then(|| {
                let pts: Vec<(i64, f32)> = mix.music.iter().map(|q| ((q.t * r).round() as i64, q.db as f32)).collect();
                splinx_audio::mix::Envelope::from_points(&pts, 0, end as i64, rate / 100)
            });
            let music = match (duck, drawn) {
                (Some(a), Some(b)) => Some(a.times(&b)),
                (a, b) => a.or(b),
            };
            self.duck = music.map(Arc::new);
            p.tracks[Track::Music.index()] = self.duck.clone();
            let p = Arc::new(p);
            self.program = Some(p.clone());
            self.measure(base, p, gains);
        }
        // the master gain from the measured loudness
        let Some(p) = self.program.clone() else { return };
        let master = match self.mix_loudness.filter(|_| self.measured_key == self.mix_key) {
            Some(l) => splinx_audio::loudness::gain_to(l.integrated, mix.target).clamp(-30.0, 30.0),
            None => self.master_db,
        };
        self.master_db = master;
        let mut k = std::hash::DefaultHasher::new();
        (self.mix_key, master.to_bits()).hash(&mut k);
        let key = k.finish();
        if key != self.program_key {
            self.program_key = key;
            let mut q = (*p).clone();
            q.master = splinx_audio::amplitude(master as f32);
            t.set_program(q);
        }
    }

    /// Measure the whole mix's loudness in the background (the program at unit master gain).
    fn measure(&mut self, key: u64, p: Arc<Program>, gains: [f32; 3]) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = channel();
            let spawned = std::thread::Builder::new()
                .name("splinx-loudness".into())
                .spawn(move || {
                    let _ = tx.send((key, measure_program(&p, gains)));
                })
                .is_ok();
            if spawned {
                self.measuring = Some(rx);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (key, p, gains);
    }

    /// Take the mix's loudness when measured. True when it arrived.
    pub fn poll_loudness(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(rx) = &self.measuring
            && let Ok((k, l)) = rx.try_recv()
        {
            self.measuring = None;
            if k == self.mix_key {
                self.mix_loudness = Some(l);
                self.measured_key = k;
                return true;
            }
        }
        false
    }

    /// Measuring the mix now.
    pub fn measuring(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.measuring.is_some();
        #[cfg(target_arch = "wasm32")]
        false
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

/// The loudness of a whole program as mixed (its master gain left as it is).
pub fn measure_program(p: &Program, gains: [f32; 3]) -> splinx_audio::loudness::Loudness {
    let mut m = splinx_audio::loudness::Meter::new(p.rate, 2);
    let mut peak = 0.0f64;
    let block = 8192usize;
    let mut at = 0i64;
    let (mut left, mut right): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    let (mut mmax, mut smax) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut buf = vec![0.0f32; 2 * block];
    while (at as u64) < p.end {
        let n = block.min((p.end - at as u64) as usize);
        buf[..2 * n].iter_mut().for_each(|x| *x = 0.0);
        p.render(at, &mut buf[..2 * n], gains, gains);
        for f in buf[..2 * n].chunks(2) {
            m.push(f);
        }
        mmax = mmax.max(m.momentary());
        smax = smax.max(m.short_term());
        left.extend(buf[..2 * n].iter().step_by(2));
        right.extend(buf[1..2 * n].iter().step_by(2));
        at += n as i64;
    }
    for ch in [&left, &right] {
        peak = peak.max(splinx_audio::loudness::true_peak(ch));
    }
    splinx_audio::loudness::Loudness {
        integrated: m.integrated(),
        momentary_max: mmax,
        short_term_max: smax,
        true_peak: 20.0 * peak.max(1e-9).log10(),
    }
}

/// Decode, resample, speed up and summarise a sound (the loader thread).
#[cfg(not(target_arch = "wasm32"))]
fn decode(key: &Key, ffmpeg: Option<&std::path::Path>) -> Result<Loaded, String> {
    let mut a = match key.path.strip_prefix("builtin:") {
        Some(id) => splinx_audio::sfx::make(id, key.rate).ok_or_else(|| format!("no built-in effect {id:?}"))?,
        None => splinx_audio::decode::decode_file(std::path::Path::new(&key.path), ffmpeg)?,
    };
    let mut trimmed = 0.0;
    if !key.clean.is_empty() {
        // a take: mono, cleaned at its own rate
        let c: splinx_doc::mix::Clean = serde_json::from_str(&key.clean).map_err(|e| e.to_string())?;
        let mono: Vec<f32> = (0..a.frames())
            .map(|i| {
                let (l, r) = a.frame(i);
                if a.channels.len() > 1 { 0.5 * (l + r) } else { l }
            })
            .collect();
        let out = splinx_audio::clean::clean(&mono, a.rate, &clean_of(&c));
        trimmed = out.kept.0;
        a = Audio::mono(a.rate, out.samples);
    }
    let seconds = a.seconds();
    let mut a = a.resampled(key.rate);
    // stereo or mono only
    a.channels.truncate(2);
    if key.tempo != 1000 {
        a = stretched(&a, f64::from(key.tempo) / 1000.0);
    }
    let peaks = Peaks::new(&a);
    let mut l = splinx_audio::loudness::measure(&a);
    if a.channels.len() == 1 {
        // a mono sound plays on both channels: as loud as the same in stereo
        l.integrated += 10.0 * 2f64.log10();
    }
    let activity = Arc::new(splinx_audio::duck::activity(&a));
    Ok(Loaded { audio: Arc::new(a), peaks, seconds, loudness: l.integrated, true_peak: l.true_peak, activity, trimmed })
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
