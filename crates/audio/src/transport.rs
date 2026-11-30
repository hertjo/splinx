//! The transport: play, pause, seek, loop, scrub and speed, shared by the user interface and the audio thread.
//!
//! The user interface holds a [`Transport`]; the audio thread (the sound card's callback, or a virtual output the
//! caller advances) holds a [`Renderer`] that fills each block of output from the [`Program`]. They share atomics
//! and a program behind a lock the audio thread only ever *tries* (it never waits: a block made while the user
//! interface swaps the program in plays the one before).
//!
//! **The clock.** The renderer counts the timeline frames it has played: that count is the position. The user
//! interface reads it with [`Transport::position`], which adds the time since the block was made and takes off the
//! output's latency (the time a block takes to reach the speakers), so the frame shown is the one being heard. Audio
//! is therefore the master clock: frames follow the samples, never the other way round, and a long session can't
//! drift.
//!
//! **Speed.** At 1× clips play sample for sample. From 0.5× to 2× the mix is time-stretched with its pitch kept
//! ([`crate::stretch`]). Slower or faster than that the sound is muted while the clock (and the frames) run on at the
//! speed asked.
//!
//! **Scrub.** While the playhead is dragged, each new place plays a short snippet (80 ms, faded in and out), as in a
//! tape editor: you hear where you are.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::mix::{Program, TrackMix};
use crate::stretch::Wsola;

/// The slowest and fastest speeds heard (outside them the sound is muted, the frames run on).
pub const AUDIBLE_SPEEDS: (f64, f64) = (0.5, 2.0);
/// A scrub snippet's length (seconds).
pub const SCRUB_SECONDS: f64 = 0.08;
/// Fades at play, pause and seek (seconds): no clicks.
const FADE_SECONDS: f64 = 0.004;

fn store_f64(a: &AtomicU64, v: f64) {
    a.store(v.to_bits(), Ordering::Relaxed);
}
fn load_f64(a: &AtomicU64) -> f64 {
    f64::from_bits(a.load(Ordering::Relaxed))
}
fn store_f32(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}
fn load_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// What the user interface and the audio thread share.
pub struct Shared {
    rate: u32,
    playing: AtomicBool,
    /// The timeline frame at the start of the block last made, and when it was made (ms on the caller's clock; NaN
    /// after a seek or a start, until the next block: no time since to add).
    pos: AtomicU64,
    stamp: AtomicU64,
    /// The output's latency (frames).
    latency: AtomicU64,
    seek_gen: AtomicU64,
    seek_to: AtomicU64,
    speed: AtomicU64,
    looping: AtomicBool,
    loop_from: AtomicU64,
    loop_to: AtomicU64,
    scrub_gen: AtomicU64,
    scrub_at: AtomicU64,
    /// Each track's level, mute and solo.
    level: [AtomicU32; 3],
    mute: [AtomicBool; 3],
    solo: [AtomicBool; 3],
    /// Peak and RMS of the last block, left and right (meter).
    meter: [AtomicU32; 4],
    /// Momentary, short-term and integrated loudness of what has played since playback last started (LUFS).
    lufs: [AtomicU32; 3],
    /// Bumped by the renderer each time playback stops at the end.
    ended: AtomicU64,
    program_gen: AtomicU64,
    program: Mutex<Arc<Program>>,
}

impl Shared {
    fn new(rate: u32) -> Shared {
        Shared {
            rate,
            playing: AtomicBool::new(false),
            pos: AtomicU64::new(0f64.to_bits()),
            stamp: AtomicU64::new(0f64.to_bits()),
            latency: AtomicU64::new(0),
            seek_gen: AtomicU64::new(0),
            seek_to: AtomicU64::new(0f64.to_bits()),
            speed: AtomicU64::new(1f64.to_bits()),
            looping: AtomicBool::new(false),
            loop_from: AtomicU64::new(0f64.to_bits()),
            loop_to: AtomicU64::new(0f64.to_bits()),
            scrub_gen: AtomicU64::new(0),
            scrub_at: AtomicU64::new(0f64.to_bits()),
            level: [1.0f32, 1.0, 1.0].map(|v| AtomicU32::new(v.to_bits())),
            mute: [false; 3].map(AtomicBool::new),
            solo: [false; 3].map(AtomicBool::new),
            meter: [0.0f32; 4].map(|v| AtomicU32::new(v.to_bits())),
            lufs: [f32::NEG_INFINITY; 3].map(|v| AtomicU32::new(v.to_bits())),
            ended: AtomicU64::new(0),
            program_gen: AtomicU64::new(0),
            program: Mutex::new(Arc::new(Program::empty(rate))),
        }
    }

    fn mix(&self) -> TrackMix {
        let mut m = TrackMix::default();
        for i in 0..3 {
            m.level[i] = load_f32(&self.level[i]);
            m.mute[i] = self.mute[i].load(Ordering::Relaxed);
            m.solo[i] = self.solo[i].load(Ordering::Relaxed);
        }
        m
    }
}

/// The user interface's handle on playback.
#[derive(Clone)]
pub struct Transport {
    shared: Arc<Shared>,
}

/// The level meter's reading: peak and RMS of what plays, left and right (0–1 amplitudes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    pub peak: [f32; 2],
    pub rms: [f32; 2],
}

impl Transport {
    /// A transport for output at `rate` frames per second and the renderer that plays it.
    pub fn new(rate: u32) -> (Transport, Renderer) {
        let rate = rate.clamp(8000, 384_000);
        let shared = Arc::new(Shared::new(rate));
        let renderer = Renderer::new(shared.clone());
        (Transport { shared }, renderer)
    }

    pub fn rate(&self) -> u32 {
        self.shared.rate
    }

    /// Play `program` from now on (the position stays).
    pub fn set_program(&self, program: Program) {
        if let Ok(mut p) = self.shared.program.lock() {
            *p = Arc::new(program);
        }
        self.shared.program_gen.fetch_add(1, Ordering::Release);
    }

    /// The program playing.
    pub fn program(&self) -> Arc<Program> {
        self.shared.program.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Play from `seconds`.
    pub fn play_from(&self, seconds: f64) {
        self.seek(seconds);
        self.shared.playing.store(true, Ordering::Release);
    }

    /// Play from where it is.
    pub fn play(&self) {
        // the stamp is the last block's, made before the pause: no time has passed since in playback
        store_f64(&self.shared.stamp, f64::NAN);
        self.shared.playing.store(true, Ordering::Release);
    }

    pub fn pause(&self) {
        self.shared.playing.store(false, Ordering::Release);
    }

    pub fn playing(&self) -> bool {
        self.shared.playing.load(Ordering::Acquire)
    }

    /// Go to `seconds` (playing on from there when playing).
    pub fn seek(&self, seconds: f64) {
        let f = if seconds.is_finite() { (seconds * f64::from(self.shared.rate)).max(0.0) } else { 0.0 };
        store_f64(&self.shared.seek_to, f);
        // the position reads the new place at once, before the next block
        store_f64(&self.shared.pos, f);
        store_f64(&self.shared.stamp, f64::NAN);
        self.shared.seek_gen.fetch_add(1, Ordering::Release);
    }

    /// Play a short snippet at `seconds` (dragging the playhead), unless playing.
    pub fn scrub(&self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        self.seek(seconds);
        store_f64(&self.shared.scrub_at, seconds.max(0.0) * f64::from(self.shared.rate));
        self.shared.scrub_gen.fetch_add(1, Ordering::Release);
    }

    /// The speed (1: real time; heard from 0.5 to 2, muted outside).
    pub fn set_speed(&self, speed: f64) {
        let s = if speed.is_finite() && speed > 0.0 { speed.clamp(0.01, 16.0) } else { 1.0 };
        store_f64(&self.shared.speed, s);
    }

    pub fn speed(&self) -> f64 {
        load_f64(&self.shared.speed)
    }

    /// Loop `from..to` seconds (none: play to the end and stop).
    pub fn set_loop(&self, range: Option<(f64, f64)>) {
        match range.filter(|(a, b)| a.is_finite() && b.is_finite() && b > a) {
            Some((a, b)) => {
                let r = f64::from(self.shared.rate);
                store_f64(&self.shared.loop_from, a.max(0.0) * r);
                store_f64(&self.shared.loop_to, b * r);
                self.shared.looping.store(true, Ordering::Release);
            }
            None => self.shared.looping.store(false, Ordering::Release),
        }
    }

    /// A track's level, mute and solo.
    pub fn set_track(&self, track: crate::mix::Track, level: f32, mute: bool, solo: bool) {
        let i = track.index();
        store_f32(&self.shared.level[i], if level.is_finite() { level.clamp(0.0, 4.0) } else { 1.0 });
        self.shared.mute[i].store(mute, Ordering::Relaxed);
        self.shared.solo[i].store(solo, Ordering::Relaxed);
    }

    /// Where playback is, in seconds, at `now_ms` (the clock the renderer was given): the frame being heard.
    pub fn position(&self, now_ms: f64) -> f64 {
        let s = &self.shared;
        let rate = f64::from(s.rate);
        let pos = load_f64(&s.pos);
        if !self.playing() {
            return pos / rate;
        }
        let speed = load_f64(&s.speed);
        // no block made since a seek or a start: the position is the place itself
        let stamp = load_f64(&s.stamp);
        let since = if stamp.is_nan() { 0.0 } else { (now_ms - stamp).clamp(0.0, 100.0) / 1000.0 };
        let latency = s.latency.load(Ordering::Relaxed) as f64;
        ((pos + (since * rate - latency) * speed) / rate).max(0.0)
    }

    /// Times playback has stopped at the end so far (a change: it ended).
    pub fn ended(&self) -> u64 {
        self.shared.ended.load(Ordering::Acquire)
    }

    /// Loudness of what plays (LUFS): momentary (400 ms), short-term (3 s) and integrated since playback started.
    pub fn loudness(&self) -> [f32; 3] {
        let l = &self.shared.lufs;
        [load_f32(&l[0]), load_f32(&l[1]), load_f32(&l[2])]
    }

    /// The level meter now.
    pub fn meter(&self) -> Meter {
        let m = &self.shared.meter;
        Meter { peak: [load_f32(&m[0]), load_f32(&m[1])], rms: [load_f32(&m[2]), load_f32(&m[3])] }
    }
}

/// Where the soft knee starts (−1 dBFS).
const KNEE: f32 = 0.891;

/// Unchanged below the knee; above it, bent smoothly towards full scale and never past it.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    x.signum() * (KNEE + room * ((a - KNEE) / room).tanh())
}

/// The audio thread's side: makes each block of output.
pub struct Renderer {
    shared: Arc<Shared>,
    program: Arc<Program>,
    program_gen: u64,
    seek_gen: u64,
    scrub_gen: u64,
    /// The timeline frame next played.
    pos: f64,
    was_playing: bool,
    /// Gains at the end of the last block (ramps start from them).
    gains: [f32; 3],
    /// The output gain (fades at play, pause and seek) and where it heads.
    fade: f32,
    stretch: Wsola,
    stretching: bool,
    /// A scrub snippet: where it reads and frames left.
    scrub: Option<(f64, usize)>,
    block: Vec<f32>,
    /// The loudness of what plays (reset when playback starts).
    loudness: crate::loudness::Meter,
}

impl Renderer {
    fn new(shared: Arc<Shared>) -> Renderer {
        let rate = shared.rate;
        Renderer {
            shared,
            program: Arc::new(Program::empty(rate)),
            program_gen: u64::MAX,
            seek_gen: 0,
            scrub_gen: 0,
            pos: 0.0,
            was_playing: false,
            gains: [1.0; 3],
            fade: 0.0,
            stretch: Wsola::new(rate),
            stretching: false,
            scrub: None,
            block: Vec::new(),
            loudness: crate::loudness::Meter::new(rate, 2),
        }
    }

    pub fn rate(&self) -> u32 {
        self.shared.rate
    }

    /// Tell the clock how long a block takes from here to the speakers.
    pub fn set_latency(&self, frames: u64) {
        self.shared.latency.store(frames.min(u64::from(self.shared.rate)), Ordering::Relaxed);
    }

    /// Fill `out` (interleaved, `channels` per frame) with the next block, made at `now_ms` on the caller's clock.
    pub fn render(&mut self, out: &mut [f32], channels: usize, now_ms: f64) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        self.block.clear();
        self.block.resize(2 * frames, 0.0);
        let mut block = std::mem::take(&mut self.block);
        self.make(&mut block, now_ms);
        // a mix brought up to its loudness target can peak above full scale between exports' limiting: a soft knee
        // above −1 dBFS keeps the speakers from clipping (exports use the true-peak limiter instead)
        for x in block.iter_mut() {
            *x = soft_clip(*x);
        }
        // stereo onto the device's channels
        for (f, s) in out.chunks_mut(channels).zip(block.chunks(2)) {
            match f {
                [m] => *m = 0.5 * (s[0] + s[1]),
                [l, r, rest @ ..] => {
                    *l = s[0];
                    *r = s[1];
                    rest.iter_mut().for_each(|x| *x = 0.0);
                }
                [] => {}
            }
        }
        self.block = block;
    }

    /// The next block, stereo.
    fn make(&mut self, out: &mut [f32], now_ms: f64) {
        let s = self.shared.clone();
        let n = out.len() / 2;
        let rate = f64::from(s.rate);
        // a new program (never waiting for the lock)
        let generation = s.program_gen.load(Ordering::Acquire);
        if generation != self.program_gen
            && let Ok(p) = s.program.try_lock()
        {
            self.program = p.clone();
            self.program_gen = generation;
        }
        let seek = s.seek_gen.load(Ordering::Acquire);
        if seek != self.seek_gen {
            self.seek_gen = seek;
            self.pos = load_f64(&s.seek_to).round();
            self.stretching = false;
            self.fade = 0.0;
        }
        let playing = s.playing.load(Ordering::Acquire);
        let speed = load_f64(&s.speed);
        let target = s.mix().gains();
        let (from, to) = (self.gains, target);
        self.gains = target;
        let fade_step = 1.0 / (FADE_SECONDS * rate).max(1.0) as f32;
        let end = self.program.end as f64;
        let looping = s.looping.load(Ordering::Acquire);
        let (la, lb) = (load_f64(&s.loop_from), load_f64(&s.loop_to));
        let (lo, hi) = if looping && lb > la { (la, lb) } else { (0.0, end) };
        if playing {
            // scrubbing stops when playback starts
            self.scrub = None;
            let start = self.pos;
            let audible = speed >= AUDIBLE_SPEEDS.0 && speed <= AUDIBLE_SPEEDS.1;
            if (speed - 1.0).abs() < 1e-9 {
                self.stretching = false;
                // sample for sample, cut where the loop wraps
                let mut done = 0usize;
                while done < n {
                    if looping && hi > lo && self.pos >= hi {
                        self.pos = lo + (self.pos - hi) % (hi - lo);
                    }
                    if !looping && self.pos >= end {
                        break;
                    }
                    let room = if hi > self.pos { (hi - self.pos).ceil() as usize } else { n - done };
                    let take = (n - done).min(room.max(1));
                    let at = self.pos.round() as i64;
                    if let Some(o) = out.get_mut(2 * done..2 * (done + take)) {
                        self.program.render(at, o, from, to);
                    }
                    self.pos += take as f64;
                    done += take;
                }
            } else if audible {
                if !self.stretching {
                    self.stretch.reset(self.pos);
                    self.stretching = true;
                }
                let program = self.program.clone();
                let mut src = |at: i64, buf: &mut [f32]| {
                    buf.iter_mut().for_each(|x| *x = 0.0);
                    program.render(at, buf, to, to);
                };
                self.stretch.process(out, speed, &mut src);
                self.pos = self.stretch.position();
                if looping && hi > lo && self.pos >= hi {
                    self.pos = lo + (self.pos - hi) % (hi - lo);
                    self.stretch.reset(self.pos);
                }
            } else {
                self.stretching = false;
                self.pos += n as f64 * speed;
                if looping && hi > lo && self.pos >= hi {
                    self.pos = lo + (self.pos - hi) % (hi - lo);
                }
            }
            // fade in after a start or a seek
            for f in out.chunks_mut(2) {
                self.fade = (self.fade + fade_step).min(1.0);
                f[0] *= self.fade;
                f[1] *= self.fade;
            }
            store_f64(&s.pos, start);
            store_f64(&s.stamp, now_ms);
            if !looping && self.pos >= end {
                // the end: stop there
                self.pos = end;
                store_f64(&s.pos, end);
                s.playing.store(false, Ordering::Release);
                s.ended.fetch_add(1, Ordering::AcqRel);
            }
        } else {
            if self.was_playing {
                // fade out what was playing (the block after the pause)
                let at = self.pos.round() as i64;
                self.program.render(at, out, from, to);
                for f in out.chunks_mut(2) {
                    self.fade = (self.fade - fade_step).max(0.0);
                    f[0] *= self.fade;
                    f[1] *= self.fade;
                }
                store_f64(&s.pos, self.pos);
            }
            self.fade = 0.0;
            self.stretching = false;
            let sg = s.scrub_gen.load(Ordering::Acquire);
            if sg != self.scrub_gen {
                self.scrub_gen = sg;
                self.scrub = Some((load_f64(&s.scrub_at), (SCRUB_SECONDS * rate) as usize));
            }
            if let Some((at, left)) = self.scrub.take() {
                let total = (SCRUB_SECONDS * rate).max(1.0);
                let take = left.min(n);
                let mut tmp = vec![0.0; 2 * take];
                self.program.render(at.round() as i64, &mut tmp, to, to);
                for (k, f) in tmp.chunks(2).enumerate() {
                    // a Hann window over the snippet
                    let u = ((total as usize - left + k) as f64 / total) as f32;
                    let w = 0.5 - 0.5 * (std::f32::consts::TAU * u).cos();
                    if let Some(o) = out.get_mut(2 * k..2 * k + 2) {
                        o[0] += f[0] * w;
                        o[1] += f[1] * w;
                    }
                }
                if left > take {
                    self.scrub = Some((at + take as f64, left - take));
                }
            }
        }
        if playing && !self.was_playing {
            self.loudness.reset();
        }
        if playing {
            self.loudness.push_interleaved(out);
            let l = &self.shared.lufs;
            store_f32(&l[0], self.loudness.momentary() as f32);
            store_f32(&l[1], self.loudness.short_term() as f32);
            // integrated: gate the blocks once a second at most (cheap enough; their number grows 10 a second)
            if self.loudness.blocks.len().is_multiple_of(10) {
                store_f32(&l[2], self.loudness.integrated() as f32);
            }
        }
        self.was_playing = playing;
        self.meter(out);
    }

    fn meter(&self, out: &[f32]) {
        let (mut pk, mut sq) = ([0.0f32; 2], [0.0f32; 2]);
        for f in out.chunks(2) {
            for c in 0..2 {
                pk[c] = pk[c].max(f[c].abs());
                sq[c] += f[c] * f[c];
            }
        }
        let n = (out.len() / 2).max(1) as f32;
        let m = &self.shared.meter;
        for c in 0..2 {
            store_f32(&m[c], pk[c]);
            store_f32(&m[2 + c], (sq[c] / n).sqrt());
        }
    }
}

/// An output without a sound device: the caller advances it in real time (each frame of the user interface) or by
/// hand (tests), and it plays into nothing. The transport, its clock, loops and meters work as with speakers.
pub struct Virtual {
    pub renderer: Renderer,
    last: Option<f64>,
    scratch: Vec<f32>,
}

impl Virtual {
    pub fn new(renderer: Renderer) -> Virtual {
        Virtual { renderer, last: None, scratch: Vec::new() }
    }

    /// Advance to `now_ms` (at most a quarter second at a time): the blocks a sound card would have asked for.
    pub fn pump(&mut self, now_ms: f64) {
        let rate = f64::from(self.renderer.rate());
        let last = self.last.unwrap_or(now_ms);
        let frames = (((now_ms - last).clamp(0.0, 250.0) / 1000.0) * rate).round() as usize;
        if frames == 0 && self.last.is_some() {
            return;
        }
        self.last = Some(now_ms);
        self.frames(frames, now_ms);
    }

    /// Make `frames` frames of output (discarded) at `now_ms`.
    pub fn frames(&mut self, frames: usize, now_ms: f64) {
        self.scratch.clear();
        self.scratch.resize(2 * frames, 0.0);
        let mut buf = std::mem::take(&mut self.scratch);
        self.renderer.render(&mut buf, 2, now_ms);
        self.scratch = buf;
    }

    /// Make `frames` frames and return them (stereo, interleaved): tests listen to the output.
    pub fn take(&mut self, frames: usize, now_ms: f64) -> Vec<f32> {
        let mut buf = vec![0.0; 2 * frames];
        self.renderer.render(&mut buf, 2, now_ms);
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Audio;
    use crate::mix::{Clip, Track};

    fn program(rate: u32, seconds: f64) -> Program {
        // a click every 0.1 s on the narration track
        let mut v = vec![0.0; (seconds * f64::from(rate)) as usize];
        for k in 0..(seconds * 10.0) as usize {
            v[k * rate as usize / 10] = 1.0;
        }
        let len = v.len();
        Program::new(rate, vec![Clip::new(Track::Narration, Arc::new(Audio::mono(rate, v)), 0, 0, len, 1.0)], len as u64)
    }

    fn clicks(x: &[f32]) -> Vec<usize> {
        x.chunks(2).enumerate().filter(|(_, s)| s[0] > 0.5).map(|(i, _)| i).collect()
    }

    #[test]
    fn the_clock_counts_the_samples_played() {
        let (t, r) = Transport::new(48_000);
        t.set_program(program(48_000, 2.0));
        let mut v = Virtual::new(r);
        t.play_from(0.5);
        let out = v.take(4800, 0.0);
        // the first click heard is the one at 0.5 s, at the block's first frame (after the fade-in, which starts at 0)
        assert_eq!(clicks(&out), Vec::<usize>::new(), "faded in: the click at the very first frame is silent");
        let out = v.take(4800, 100.0);
        assert_eq!(clicks(&out), vec![0], "the click at 0.6 s is the first frame of the second block");
        // the clock: block start + time since, minus the latency
        assert!((t.position(100.0) - 0.6).abs() < 1e-9);
        assert!((t.position(150.0) - 0.65).abs() < 1e-9);
        v.renderer.set_latency(480);
        assert!((t.position(150.0) - 0.64).abs() < 1e-9, "what is heard lags what is made by the latency");
        t.pause();
        v.take(480, 160.0);
        assert!(!t.playing());
    }

    #[test]
    fn the_clock_adds_no_time_before_the_first_block() {
        let (t, r) = Transport::new(48_000);
        t.set_program(program(48_000, 2.0));
        let mut v = Virtual::new(r);
        t.play_from(0.5);
        assert_eq!(t.position(1e12), 0.5, "started, nothing made yet: where it starts");
        v.take(4800, 1000.0);
        assert!((t.position(1050.0) - 0.55).abs() < 1e-9);
        // a seek while playing, then a pause and a play long after the last block
        t.seek(1.0);
        assert_eq!(t.position(1050.0), 1.0);
        v.take(4800, 2000.0);
        t.pause();
        v.take(480, 2100.0);
        t.play();
        assert!((t.position(9000.0) - 1.1).abs() < 1e-9, "resumed where it paused");
    }

    #[test]
    fn playback_stops_at_the_end_or_loops() {
        let (t, r) = Transport::new(48_000);
        t.set_program(program(48_000, 1.0));
        let mut v = Virtual::new(r);
        t.play_from(0.9);
        let ended = t.ended();
        v.take(9600, 0.0);
        assert!(!t.playing() && t.ended() == ended + 1);
        assert!((t.position(0.0) - 1.0).abs() < 1e-9, "it holds at the end");
        // a loop over 0.2..0.5: sample-accurate wrap, the clicks at 0.2, 0.3, 0.4 again and again
        t.set_loop(Some((0.2, 0.5)));
        t.play_from(0.2);
        v.take(1, 0.0); // the fade-in sample
        let out = v.take(48_000, 1.0);
        let c = clicks(&out);
        assert_eq!(&c[..6], &[4799, 9599, 14_399, 19_199, 23_999, 28_799], "every 0.1 s, across the wrap");
        assert!(t.playing());
    }

    #[test]
    fn scrubbing_plays_a_snippet_and_speed_moves_the_clock() {
        let (t, r) = Transport::new(48_000);
        // a steady tone so the snippet's window shows
        let tone: Vec<f32> = vec![0.5; 48_000];
        t.set_program(Program::new(48_000, vec![Clip::new(Track::Music, Arc::new(Audio::mono(48_000, tone)), 0, 0, 48_000, 1.0)], 48_000));
        let mut v = Virtual::new(r);
        t.scrub(0.3);
        let out = v.take(9600, 0.0);
        let heard = out.chunks(2).filter(|s| s[0].abs() > 1e-4).count();
        assert!((3700..=3840).contains(&heard), "80 ms of sound: {heard} frames");
        assert!(out.chunks(2).skip(3900).all(|s| s[0] == 0.0), "then silence");
        assert!((t.position(0.0) - 0.3).abs() < 1e-9, "the playhead is where it was dragged");
        // 4×: muted, the clock four times as fast
        t.set_speed(4.0);
        t.play_from(0.0);
        let out = v.take(4800, 0.0);
        assert!(out.iter().all(|s| *s == 0.0), "muted above 2×");
        v.take(10, 100.0);
        assert!((t.position(100.0) - 0.4).abs() < 1e-3, "{}", t.position(100.0));
        // 1.5×: heard, the clock 1.5 times as fast
        t.set_speed(1.5);
        t.play_from(0.0);
        let out = v.take(9600, 0.0);
        assert!(out.chunks(2).skip(4800).any(|s| s[0].abs() > 0.4), "heard at 1.5×");
        v.take(10, 200.0);
        assert!((t.position(200.0) - 0.3).abs() < 0.03, "{}", t.position(200.0));
    }

    #[test]
    fn the_meter_reads_peak_and_rms() {
        let (t, r) = Transport::new(48_000);
        let tone: Vec<f32> = (0..48_000).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }).collect();
        t.set_program(Program::new(48_000, vec![Clip::new(Track::Music, Arc::new(Audio::mono(48_000, tone)), 0, 0, 48_000, 1.0)], 48_000));
        let mut v = Virtual::new(r);
        t.play_from(0.0);
        v.take(4800, 0.0);
        v.take(4800, 100.0);
        let m = t.meter();
        assert!((m.peak[0] - 0.5).abs() < 1e-6 && (m.rms[1] - 0.5).abs() < 1e-6, "{m:?}");
        t.set_track(Track::Music, 0.0, false, false);
        v.take(4800, 200.0);
        v.take(4800, 300.0);
        assert_eq!(t.meter().peak, [0.0, 0.0], "a track at zero is silent");
    }

    #[test]
    fn the_soft_knee_never_passes_full_scale_and_leaves_normal_levels_alone() {
        assert_eq!(soft_clip(0.5), 0.5);
        assert_eq!(soft_clip(-0.89), -0.89);
        for x in [0.95f32, 1.0, 1.5, 4.0] {
            let y = soft_clip(x);
            assert!(y <= 1.0 && y > KNEE, "{x} → {y}");
            assert_eq!(soft_clip(-x), -y);
        }
        assert!(soft_clip(1.2) > soft_clip(1.0), "still rising");
    }
}
