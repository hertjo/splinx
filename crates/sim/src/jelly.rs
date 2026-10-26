//! A dropped jelly: [`jelly_state`].

/// A dropped jelly's state: how high its bottom is above where it lands, how squashed it is (positive
/// flat, negative stretched) and how far its top sways (fractions of its size, x and y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JellyState {
    pub lift: f64,
    pub squash: f64,
    pub sway: [f64; 2],
}

/// A jelly dropped from `height`, `time` seconds after release: a small mass–spring model stepped at
/// 1/600 s. The body falls, stretched by its speed; each landing stores the impact in the squash
/// spring (and kicks the sway springs), bounces back a little, and the springs ring down slowly, so
/// it keeps wobbling well after it has stopped bouncing.
pub fn jelly_state(height: f64, time: f64) -> JellyState {
    const G: f64 = 2600.0;
    const DT: f64 = 1.0 / 600.0;
    let (mut z, mut v) = (height, 0.0f64);
    let (mut sq, mut sqv) = (0.0f64, 0.0f64);
    let (mut sw, mut swv) = ([0.0f64; 2], [0.0f64; 2]);
    let v_ref = (2.0 * G * height.max(1.0)).sqrt();
    let steps = (time.clamp(0.0, 30.0) / DT) as usize;
    for _ in 0..steps {
        // flight: falling stretches it (the squash spring pulled towards a slight stretch)
        let target = if z > 0.0 { -0.12 * (v.abs() / v_ref).min(1.0) } else { 0.0 };
        let sqa = -170.0 * (sq - target) - 3.2 * sqv;
        sqv += sqa * DT;
        sq += sqv * DT;
        for k in 0..2 {
            let a = -95.0 * sw[k] - 2.2 * swv[k];
            swv[k] += a * DT;
            sw[k] += swv[k] * DT;
        }
        if z > 0.0 || v > 0.0 {
            v -= G * DT;
            z += v * DT;
        }
        if z <= 0.0 && v < 0.0 {
            // landing: the impact squashes it and sets it swaying; it bounces back softly
            let hit = (-v / v_ref).min(1.0);
            sqv += 9.0 * hit;
            swv[0] += 1.1 * hit;
            swv[1] -= 0.7 * hit;
            v = if -v > 0.12 * v_ref { -v * 0.28 } else { 0.0 };
            z = 0.0;
        }
    }
    JellyState { lift: z.max(0.0), squash: sq.clamp(-0.3, 0.55), sway: [sw[0].clamp(-0.25, 0.25), sw[1].clamp(-0.25, 0.25)] }
}
