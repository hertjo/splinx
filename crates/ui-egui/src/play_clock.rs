//! Which time the Timeline should pose while it plays, so that the picture on screen matches the sound heard.
//!
//! A frame posed for the time `t` heard now reaches the screen later: the pose, the render (on the render thread for
//! a heavy document, which may still be busy with the frame before) and the presentation all take time, and the
//! sound has moved on by then. So the clock measures, for each picture that reaches the screen, how long it took
//! from the tick that posed it to the start of the next frame (when the frame that drew it has been presented), and
//! how long pictures stay up before the next one replaces them. Both are smoothed (an exponential moving average
//! with weight [`WEIGHT`]), and the Timeline poses the time heard plus the lead
//!
//! ```text
//! lead = latency + interval / 2   (at most MAX_LEAD)
//! ```
//!
//! which puts the middle of each picture's time on screen on the sound it was posed for. A light document's frame
//! takes one display refresh, so its lead is about 1.5 refreshes; the explainer's frames take a few hundred
//! milliseconds and lead by about that.

/// The weight of a new measurement in the moving averages.
pub const WEIGHT: f64 = 0.25;
/// The most the picture leads the sound, in milliseconds (a frame slower than this shows late).
pub const MAX_LEAD: f64 = 1000.0;

/// The play clock's measurements.
#[derive(Clone, Debug, Default)]
pub struct PlayClock {
    /// When the current frame began (its tick), wall-clock ms.
    pub tick_ms: f64,
    /// The moving averages, ms: tick-to-screen latency and the time between pictures; none before the first.
    latency: Option<f64>,
    interval: Option<f64>,
    /// A picture went to the screen this frame: the tick that posed it.
    shown: Option<f64>,
    /// When the last picture reached the screen.
    last_shown: Option<f64>,
    /// How long posing a frame takes, smoothed (ms).
    pose: Option<f64>,
    /// The tick that posed the picture on screen now (wall-clock ms; 0 before the first).
    pub on_screen: f64,
    /// Off: the time heard is posed, every frame (as before; measures the lag the lead removes).
    pub off: bool,
}

impl PlayClock {
    /// Playback starts: measure afresh (another document or view may draw at a different speed). The lead found so
    /// far is kept as the first guess.
    pub fn start(&mut self, now: f64) {
        self.tick_ms = now;
        self.shown = None;
        self.last_shown = None;
    }

    /// A frame begins at `now`: the picture drawn by the frame before has been presented.
    pub fn tick(&mut self, now: f64) {
        if let Some(posed) = self.shown.take() {
            let latency = (now - posed).clamp(0.0, MAX_LEAD);
            self.latency = Some(ema(self.latency, latency));
            if let Some(last) = self.last_shown {
                self.interval = Some(ema(self.interval, (now - last).clamp(0.0, MAX_LEAD)));
            }
            self.last_shown = Some(now);
            self.on_screen = posed;
        }
        self.tick_ms = now;
    }

    /// The canvas put up a picture this frame, posed at the tick `posed_ms`.
    pub fn shown(&mut self, posed_ms: f64) {
        if posed_ms > 0.0 {
            // two in one frame: the later counts (the earlier was never seen)
            self.shown = Some(self.shown.map_or(posed_ms, |p| p.max(posed_ms)));
        }
    }

    /// Posing a frame took `ms`.
    pub fn posed(&mut self, ms: f64) {
        self.pose = Some(ema(self.pose, ms.max(0.0)));
    }

    /// Is posing a new frame while the render thread is still drawing the last one wasted? When drawing takes
    /// longer than posing (`render_ms` against the measured pose time), the pose would be replaced by a newer one
    /// before the thread is free; when posing is the slower step, posing during the drawing keeps both busy.
    pub fn skip_pose(&self, render_ms: f64) -> bool {
        !self.off && render_ms > self.pose.unwrap_or(0.0)
    }

    /// How far ahead of the sound to pose, in seconds.
    pub fn lead(&self) -> f64 {
        if self.off {
            return 0.0;
        }
        let ms = self.latency.unwrap_or(0.0) + self.interval.unwrap_or(0.0) / 2.0;
        ms.min(MAX_LEAD) / 1000.0
    }

    /// The smoothed tick-to-screen latency and time between pictures, ms (for the status and measurements).
    pub fn measured(&self) -> (f64, f64) {
        (self.latency.unwrap_or(0.0), self.interval.unwrap_or(0.0))
    }
}

fn ema(avg: Option<f64>, x: f64) -> f64 {
    avg.map_or(x, |a| a + WEIGHT * (x - a))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame every `every` ms whose picture reaches the screen `late` frames after its tick.
    fn run(c: &mut PlayClock, every: f64, late: usize, frames: usize) {
        let mut posed = std::collections::VecDeque::new();
        let start = c.tick_ms + every;
        for k in 0..frames {
            let now = start + k as f64 * every;
            c.tick(now);
            posed.push_back(now);
            if posed.len() > late {
                c.shown(posed.pop_front().unwrap());
            }
        }
    }

    #[test]
    fn a_light_frame_leads_by_one_and_a_half_refreshes() {
        let mut c = PlayClock::default();
        assert_eq!(c.lead(), 0.0, "nothing measured: no lead");
        run(&mut c, 16.0, 0, 60);
        let (lat, int) = c.measured();
        assert!((lat - 16.0).abs() < 1e-9 && (int - 16.0).abs() < 1e-9, "{lat} {int}");
        assert!((c.lead() - 0.024).abs() < 1e-9);
    }

    #[test]
    fn a_heavy_frame_leads_by_its_render_time() {
        // the render thread takes 200 ms: a picture every 200 ms, up 200 ms after the frame that posed it
        let mut c = PlayClock::default();
        let mut posed = None;
        for k in 0..100 {
            let now = 5000.0 + k as f64 * 20.0;
            c.tick(now);
            if k % 10 == 0 {
                if let Some(p) = posed {
                    c.shown(p);
                }
                posed = Some(now);
            }
        }
        let (lat, int) = c.measured();
        assert!((lat - 220.0).abs() < 1.0 && (int - 200.0).abs() < 1.0, "{lat} {int}");
        assert!((c.lead() - 0.320).abs() < 0.002, "{}", c.lead());
    }

    #[test]
    fn it_follows_a_change_in_speed_and_is_capped() {
        let mut c = PlayClock::default();
        run(&mut c, 16.0, 0, 30);
        run(&mut c, 50.0, 1, 30);
        assert!((c.measured().0 - 100.0).abs() < 1.0, "{:?}", c.measured());
        run(&mut c, 1500.0, 0, 30);
        assert_eq!(c.lead(), MAX_LEAD / 1000.0);
        c.off = true;
        assert_eq!(c.lead(), 0.0);
    }

    #[test]
    fn a_pose_is_skipped_only_when_drawing_is_the_slower_step() {
        let mut c = PlayClock::default();
        c.posed(200.0);
        assert!(!c.skip_pose(80.0), "posing is slower: pose while the thread draws");
        assert!(c.skip_pose(300.0), "drawing is slower: a pose now would be thrown away");
        c.off = true;
        assert!(!c.skip_pose(300.0));
    }

    #[test]
    fn a_new_start_forgets_the_last_picture_but_keeps_the_lead() {
        let mut c = PlayClock::default();
        run(&mut c, 16.0, 0, 30);
        let lead = c.lead();
        c.start(1e9);
        c.tick(1e9 + 16.0);
        assert_eq!(c.lead(), lead, "no picture yet: the lead found before");
        c.shown(0.0);
        c.tick(1e9 + 32.0);
        assert_eq!(c.lead(), lead, "a picture not posed while playing doesn't count");
    }
}
