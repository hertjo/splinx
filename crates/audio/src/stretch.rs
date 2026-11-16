//! Faster or slower playback with the pitch kept: WSOLA (waveform-similarity overlap-add).
//!
//! The output is built from overlapping windows of the input, $N$ frames long (about 21 ms), laid down every
//! $H = N/2$ output frames with a Hann window, whose overlapping halves add up to one. Each window is read from the
//! input $H \cdot v$ frames after the last (at speed $v$), so the input passes $v$ times as fast as the output while
//! every window plays at its own pitch. To keep the waves in phase where windows overlap, each one is shifted by up
//! to ±5 ms to where it best matches the natural continuation of the window before (the largest normalised
//! cross-correlation). Speech and music stay clear from half to twice the speed.

/// A WSOLA stretcher reading stereo frames of a timeline.
pub struct Wsola {
    n: usize,
    hop: usize,
    search: usize,
    window: Vec<f32>,
    /// The nominal input frame of the next window.
    pos: f64,
    /// The input frame the last window was read from.
    prev: Option<i64>,
    /// The overlap-add accumulator (stereo, `n` frames).
    ola: Vec<f32>,
    /// Output ready to hand out (stereo) and how much of it has been.
    ready: Vec<f32>,
    read: usize,
    /// The input frame the first ready frame stands for, and the speed it was made at.
    ready_in: f64,
    ready_speed: f64,
    buf: Vec<f32>,
    reference: Vec<f32>,
}

impl Wsola {
    /// A stretcher for sound at `rate` frames per second.
    pub fn new(rate: u32) -> Wsola {
        // about 21 ms windows (1024 frames at 48 kHz), searched over ±5 ms
        let n = ((f64::from(rate.max(8000)) * 0.0213) as usize / 2 * 2).max(64);
        let window = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
        Wsola {
            n,
            hop: n / 2,
            search: ((f64::from(rate.max(8000)) * 0.005) as usize).max(8),
            window,
            pos: 0.0,
            prev: None,
            ola: vec![0.0; 2 * n],
            ready: Vec::new(),
            read: 0,
            ready_in: 0.0,
            ready_speed: 1.0,
            buf: Vec::new(),
            reference: Vec::new(),
        }
    }

    /// Start again from input frame `pos` (a seek, or a change into stretched playback).
    pub fn reset(&mut self, pos: f64) {
        self.pos = pos;
        self.prev = None;
        self.ola.iter_mut().for_each(|s| *s = 0.0);
        self.ready.clear();
        self.read = 0;
        self.ready_in = pos;
    }

    /// The input frame being heard at the start of the next output frame.
    pub fn position(&self) -> f64 {
        self.ready_in + self.read as f64 * self.ready_speed
    }

    /// Fill `out` (stereo, interleaved) at `speed` × real time, reading the input with `src(at, buf)` (it fills
    /// `buf.len() / 2` stereo frames from input frame `at`).
    pub fn process(&mut self, out: &mut [f32], speed: f64, src: &mut dyn FnMut(i64, &mut [f32])) {
        let speed = if speed.is_finite() { speed.clamp(0.25, 4.0) } else { 1.0 };
        let mut done = 0;
        while done < out.len() {
            if self.read * 2 >= self.ready.len() {
                self.step(speed, src);
            }
            let avail = self.ready.len() - self.read * 2;
            let take = avail.min(out.len() - done);
            if let (Some(o), Some(r)) = (out.get_mut(done..done + take), self.ready.get(self.read * 2..self.read * 2 + take)) {
                o.copy_from_slice(r);
            }
            done += take;
            self.read += take / 2;
        }
    }

    /// Lay down one more window: `hop` output frames become ready.
    fn step(&mut self, speed: f64, src: &mut dyn FnMut(i64, &mut [f32])) {
        let (n, hop, d) = (self.n, self.hop, self.search);
        let nominal = self.pos.round() as i64;
        // the input around the nominal place: [nominal - d, nominal + d + n)
        self.buf.clear();
        self.buf.resize(2 * (n + 2 * d), 0.0);
        src(nominal - d as i64, &mut self.buf);
        let best = match self.prev {
            None => nominal,
            Some(prev) => {
                // the natural continuation of the last window, to match
                let natural = prev + hop as i64;
                self.reference.clear();
                self.reference.resize(2 * hop, 0.0);
                src(natural, &mut self.reference);
                let (buf, reference) = (&self.buf, &self.reference);
                let mono = |v: &[f32], i: usize| v.get(2 * i).copied().unwrap_or(0.0) + v.get(2 * i + 1).copied().unwrap_or(0.0);
                let ref_energy: f32 = (0..hop).step_by(2).map(|i| mono(reference, i).powi(2)).sum();
                let mut best = (f32::NEG_INFINITY, 0usize);
                for delta in (0..=2 * d).step_by(2) {
                    let (mut dot, mut energy) = (0.0f32, 0.0f32);
                    for i in (0..hop).step_by(2) {
                        let x = mono(buf, delta + i);
                        dot += x * mono(reference, i);
                        energy += x * x;
                    }
                    let score = dot / (energy * ref_energy).sqrt().max(1e-9);
                    // ties (silence): the nominal place
                    let score = if energy < 1e-9 || ref_energy < 1e-9 { -((delta as f32 - d as f32).abs()) * 1e-6 } else { score };
                    if score > best.0 {
                        best = (score, delta);
                    }
                }
                nominal - d as i64 + best.1 as i64
            }
        };
        // overlap-add the window read at `best`
        let at = (best - (nominal - d as i64)).max(0) as usize;
        for i in 0..n {
            let w = self.window.get(i).copied().unwrap_or(0.0);
            let (l, r) = (self.buf.get(2 * (at + i)).copied().unwrap_or(0.0), self.buf.get(2 * (at + i) + 1).copied().unwrap_or(0.0));
            if let Some(o) = self.ola.get_mut(2 * i..2 * i + 2) {
                o[0] += l * w;
                o[1] += r * w;
            }
        }
        // the first hop of the accumulator is complete
        let start_in = self.position();
        let rest = self.ready.len() - self.read * 2;
        self.ready.drain(..self.read * 2);
        self.read = 0;
        self.ready_in = if rest == 0 { self.pos } else { start_in };
        self.ready_speed = speed;
        self.ready.extend_from_slice(self.ola.get(..2 * hop).unwrap_or_default());
        self.ola.copy_within(2 * hop.., 0);
        let len = self.ola.len();
        self.ola.get_mut(len - 2 * hop..).unwrap_or_default().iter_mut().for_each(|s| *s = 0.0);
        self.prev = Some(best);
        self.pos += hop as f64 * speed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(f: f64, rate: f64) -> impl FnMut(i64, &mut [f32]) {
        move |at, buf: &mut [f32]| {
            for (k, s) in buf.chunks_mut(2).enumerate() {
                let t = (at + k as i64) as f64 / rate;
                let v = if t < 0.0 { 0.0 } else { (std::f64::consts::TAU * f * t).sin() as f32 * 0.5 };
                s[0] = v;
                s[1] = v;
            }
        }
    }

    /// The frequency of a stereo signal, by its rising zero crossings.
    fn frequency(x: &[f32], rate: f64) -> f64 {
        let left: Vec<f32> = x.chunks(2).map(|s| s[0]).collect();
        let ups: Vec<usize> = left.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, _)| i).collect();
        let (a, b) = (ups[0], ups[ups.len() - 1]);
        (ups.len() - 1) as f64 * rate / (b - a) as f64
    }

    #[test]
    fn the_pitch_stays_and_the_time_changes() {
        let rate = 48_000.0;
        for speed in [0.5, 0.75, 1.5, 2.0] {
            let mut w = Wsola::new(48_000);
            w.reset(0.0);
            let mut src = sine(440.0, rate);
            let mut out = vec![0.0; 2 * 48_000];
            // in uneven blocks, as a sound card asks
            for chunk in out.chunks_mut(2 * 517) {
                w.process(chunk, speed, &mut src);
            }
            let f = frequency(&out[2 * 4800..], rate);
            assert!((f - 440.0).abs() < 4.0, "speed {speed}: {f} Hz");
            // one second out took `speed` seconds of input
            let p = w.position();
            assert!((p - speed * rate).abs() < 0.03 * rate, "speed {speed}: at {p}");
            // and the level holds (no gaps or doubled windows)
            let peak = out[2 * 4800..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!((0.4..0.62).contains(&peak), "speed {speed}: peak {peak}");
        }
    }
}
