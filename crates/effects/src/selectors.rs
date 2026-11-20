//! Text selectors: how much each character, word or line of a text is chosen by a text animator.
//!
//! A selection is a number per unit: 1 fully chosen, 0 not at all, in between partly (a negative value turns the
//! animator's change the other way). The **range** selector chooses the units between a start and an end (fractions
//! of the count, slid by an offset) with a profile ([`Shape`]): square with a soft edge, ramps, a triangle, a round
//! bump or a smooth one, its slopes optionally eased ([`ease`]). The **wiggly** selector chooses by smooth seeded
//! noise in time and along the units. Several selectors combine by a [`Mode`].

/// The profile of a range selector across its range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Everything in the range, its edges softened over `smoothness` of a unit.
    #[default]
    Square,
    /// From nothing at the start to everything at the end, and everything after it.
    RampUp,
    /// From everything at the start to nothing at the end, and everything before it.
    RampDown,
    /// Rising to the middle and falling again.
    Triangle,
    /// A half circle over the range.
    Round,
    /// A smoothstep bump.
    Smooth,
}

impl Shape {
    pub const NAMES: [&'static str; 6] = ["square", "rampUp", "rampDown", "triangle", "round", "smooth"];

    pub fn parse(s: &str) -> Option<Shape> {
        Some(match s {
            "square" => Shape::Square,
            "rampUp" => Shape::RampUp,
            "rampDown" => Shape::RampDown,
            "triangle" => Shape::Triangle,
            "round" => Shape::Round,
            "smooth" => Shape::Smooth,
            _ => return None,
        })
    }
}

/// How a selector combines with the ones before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Add,
    Subtract,
    Intersect,
    Min,
    Max,
    Difference,
}

impl Mode {
    pub const NAMES: [&'static str; 6] = ["add", "subtract", "intersect", "min", "max", "difference"];

    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "add" => Mode::Add,
            "subtract" => Mode::Subtract,
            "intersect" => Mode::Intersect,
            "min" => Mode::Min,
            "max" => Mode::Max,
            "difference" => Mode::Difference,
            _ => return None,
        })
    }

    /// The selection before the first selector: nothing for add, max and difference; everything for subtract,
    /// intersect and min (so a subtract selector on its own chooses what is outside its range).
    pub fn initial(self) -> f64 {
        match self {
            Mode::Subtract | Mode::Intersect | Mode::Min => 1.0,
            Mode::Add | Mode::Max | Mode::Difference => 0.0,
        }
    }

    /// The selection so far, `acc`, combined with a selector's `v`; kept to −1..1. Subtracting from a unit that is
    /// not chosen leaves it not chosen rather than turning it the other way.
    pub fn combine(self, acc: f64, v: f64) -> f64 {
        let r = match self {
            Mode::Add => acc + v,
            Mode::Subtract if acc >= 0.0 => (acc - v).max(0.0),
            Mode::Subtract => acc - v,
            Mode::Intersect => acc * v,
            Mode::Min => acc.min(v),
            Mode::Max => acc.max(v),
            Mode::Difference => (acc - v).abs(),
        };
        r.clamp(-1.0, 1.0)
    }
}

/// What a selector counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Characters,
    /// Characters, spaces not counted (they take the selection of the character before them).
    CharactersExcludingSpaces,
    Words,
    Lines,
}

impl Unit {
    pub const NAMES: [&'static str; 4] = ["characters", "charactersExcludingSpaces", "words", "lines"];

    pub fn parse(s: &str) -> Option<Unit> {
        Some(match s {
            "characters" => Unit::Characters,
            "charactersExcludingSpaces" => Unit::CharactersExcludingSpaces,
            "words" => Unit::Words,
            "lines" => Unit::Lines,
            _ => return None,
        })
    }
}

/// A range selector, its numbers as fractions (not percent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub start: f64,
    pub end: f64,
    pub offset: f64,
    /// −1..1: how strongly the chosen units change (negative: the other way).
    pub amount: f64,
    pub shape: Shape,
    /// 0..1 (square only): the width of the soft edge, in units.
    pub smoothness: f64,
    /// −1..1: positive slows the change near full selection, negative makes it sudden.
    pub ease_high: f64,
    /// −1..1: the same near no selection.
    pub ease_low: f64,
}

impl Default for Range {
    fn default() -> Self {
        Range { start: 0.0, end: 1.0, offset: 0.0, amount: 1.0, shape: Shape::Square, smoothness: 1.0, ease_high: 0.0, ease_low: 0.0 }
    }
}

/// The profile of `shape` at `f` across the range (0 at its start, 1 at its end).
pub fn shape_value(shape: Shape, f: f64) -> f64 {
    match shape {
        Shape::Square => f64::from(u8::from((0.0..=1.0).contains(&f))),
        // ramps hold their end values outside the range, so sliding the offset across passes a wave along
        Shape::RampUp => f.clamp(0.0, 1.0),
        Shape::RampDown => 1.0 - f.clamp(0.0, 1.0),
        _ if !(0.0..=1.0).contains(&f) => 0.0,
        Shape::Triangle => 1.0 - (2.0 * f - 1.0).abs(),
        Shape::Round => (1.0 - (2.0 * f - 1.0).powi(2)).max(0.0).sqrt(),
        Shape::Smooth => {
            let t = 1.0 - (2.0 * f - 1.0).abs();
            t * t * (3.0 - 2.0 * t)
        }
    }
}

/// `v` (0..1) eased: the cubic Bézier `y(t)` from 0 to 1 with inner control values `(1 − low)/3` and
/// `1 − (1 − high)/3`. Zero for both is the identity; both in −1..1 keep it monotonic.
pub fn ease(v: f64, high: f64, low: f64) -> f64 {
    if high == 0.0 && low == 0.0 {
        return v;
    }
    let t = v.clamp(0.0, 1.0);
    let p1 = (1.0 - low.clamp(-1.0, 1.0)) / 3.0;
    let p2 = 1.0 - (1.0 - high.clamp(-1.0, 1.0)) / 3.0;
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

/// The selection of unit `i` of `n` (in its order, after any shuffle) by range `r`: measured at the unit's centre
/// `(i + ½)/n`.
pub fn range_value(r: &Range, i: usize, n: usize) -> f64 {
    let n = n.max(1) as f64;
    let (mut s, mut e) = (r.start, r.end);
    if s > e {
        std::mem::swap(&mut s, &mut e);
    }
    s += r.offset;
    e += r.offset;
    let unit = 1.0 / n;
    let c = (i as f64 + 0.5) * unit;
    let v = match r.shape {
        Shape::Square => {
            let w = r.smoothness.clamp(0.0, 1.0) * unit;
            let edge = |d: f64| {
                if w > 1e-12 { (d / w + 0.5).clamp(0.0, 1.0) } else { f64::from(u8::from(d >= 0.0)) }
            };
            if e - s <= 1e-12 { 0.0 } else { edge(c - s).min(edge(e - c)) }
        }
        shape if e - s <= 1e-12 => match shape {
            // an empty range: ramps step at its point, the bumps choose nothing
            Shape::RampUp => f64::from(u8::from(c >= s)),
            Shape::RampDown => f64::from(u8::from(c < s)),
            _ => 0.0,
        },
        shape => ease(shape_value(shape, (c - s) / (e - s)), r.ease_high, r.ease_low),
    };
    v * r.amount
}

/// One step of SplitMix64: a well-mixed 64-bit hash.
pub fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn hash3(a: u64, b: u64, c: u64) -> u64 {
    splitmix(splitmix(splitmix(a) ^ b.wrapping_mul(0x632B_E59B_D9B4_E019)) ^ c.wrapping_mul(0x8CB9_2BA7_2F3D_8DD7))
}

/// A seeded shuffle of `n` units: `p[i]` is the place unit `i` takes in the selector's order (Fisher–Yates).
pub fn random_order(n: usize, seed: u64) -> Vec<usize> {
    let mut p: Vec<usize> = (0..n).collect();
    let mut s = splitmix(seed ^ 0x5EED);
    for i in (1..n).rev() {
        s = splitmix(s);
        let j = (s % (i as u64 + 1)) as usize;
        p.swap(i, j);
    }
    p
}

/// Smooth value noise in −1..1: seeded values at the integers, blended by the quintic `6t⁵ − 15t⁴ + 10t³`.
pub fn noise1(x: f64, seed: u64, channel: u64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let lat = |k: f64| {
        let h = hash3(seed, channel, k as i64 as u64);
        (h >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let (a, b) = (lat(i), lat(i + 1.0));
    let t = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    a + (b - a) * t
}

/// A wiggly selector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wiggly {
    /// −1..1: the selection's range.
    pub max: f64,
    pub min: f64,
    pub per_second: f64,
    /// 0..1: 1 moves every unit together, 0 each on its own.
    pub correlation: f64,
    /// Degrees (360 is one wiggle) in time and along the units.
    pub temporal_phase: f64,
    pub spatial_phase: f64,
    pub seed: u64,
}

impl Default for Wiggly {
    fn default() -> Self {
        Wiggly { max: 1.0, min: -1.0, per_second: 2.0, correlation: 0.5, temporal_phase: 0.0, spatial_phase: 0.0, seed: 0 }
    }
}

/// The wiggly selection of unit `i` at time `t` (seconds), for property channel `dim` (x, y… wiggle apart).
pub fn wiggly_value(w: &Wiggly, t: f64, i: usize, dim: usize) -> f64 {
    let ch = dim as u64;
    let tau = t * w.per_second + w.temporal_phase / 360.0;
    let shared = noise1(tau, w.seed, ch * 2);
    let along = i as f64 * 0.61 + w.spatial_phase / 360.0;
    let own = 0.5 * noise1(tau + along, w.seed ^ 0xA5A5, ch * 2 + 1)
        + 0.5 * noise1(tau * 1.37 + along * 1.7, w.seed ^ (i as u64 + 1).wrapping_mul(0x9E37), ch);
    let c = w.correlation.clamp(0.0, 1.0);
    let v = (c * shared + (1.0 - c) * own.clamp(-1.0, 1.0)).clamp(-1.0, 1.0);
    w.min + (v + 1.0) * 0.5 * (w.max - w.min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(start: f64, end: f64, shape: Shape) -> Range {
        Range { start, end, shape, ..Default::default() }
    }

    #[test]
    fn a_square_range_covers_units_by_their_centres_with_a_soft_edge() {
        // four units, the range 0 to 3/8: the first whole, the second half (its centre on the edge), the third none
        let rg = r(0.0, 0.375, Shape::Square);
        assert!((range_value(&rg, 0, 4) - 1.0).abs() < 1e-9);
        assert!((range_value(&rg, 1, 4) - 0.5).abs() < 1e-9);
        assert_eq!(range_value(&rg, 2, 4), 0.0);
        let hard = Range { smoothness: 0.0, ..rg };
        assert_eq!(range_value(&hard, 1, 4), 1.0);
        assert_eq!(range_value(&Range { end: 0.3, ..hard }, 1, 4), 0.0);
        assert!((0..7).all(|i| (range_value(&Range::default(), i, 7) - 1.0).abs() < 1e-9), "everything by default");
    }

    #[test]
    fn the_shapes_have_their_profiles_and_ramps_hold_outside() {
        let n = 5;
        let row = |s: Shape| (0..n).map(|i| range_value(&r(0.0, 1.0, s), i, n)).collect::<Vec<f64>>();
        let up = row(Shape::RampUp);
        assert!(up.windows(2).all(|w| w[1] > w[0]) && (up[0] - 0.1).abs() < 1e-9 && (up[4] - 0.9).abs() < 1e-9);
        assert!((row(Shape::RampDown)[0] - 0.9).abs() < 1e-9);
        let tri = row(Shape::Triangle);
        assert!((tri[2] - 1.0).abs() < 1e-9 && (tri[0] - tri[4]).abs() < 1e-9);
        assert!(row(Shape::Round)[0] > tri[0] && row(Shape::Smooth)[0] < tri[0], "round bulges, smooth eases");
        assert_eq!(range_value(&r(0.0, 0.2, Shape::RampUp), 4, n), 1.0);
        assert_eq!(range_value(&r(0.8, 1.0, Shape::RampDown), 0, n), 1.0);
        assert_eq!(range_value(&r(0.0, 0.2, Shape::Triangle), 4, n), 0.0);
        let off = Range { offset: 0.6, ..r(0.0, 0.2, Shape::Square) };
        assert_eq!(range_value(&off, 0, n), 0.0);
        assert!((range_value(&off, 3, n) - 1.0).abs() < 1e-9);
        assert!((range_value(&Range { amount: -0.5, ..Range::default() }, 2, n) + 0.5).abs() < 1e-9);
    }

    #[test]
    fn easing_keeps_the_ends_and_stays_monotonic() {
        assert_eq!(ease(0.3, 0.0, 0.0), 0.3);
        assert!(ease(0.0, 1.0, 1.0).abs() < 1e-12 && (ease(1.0, 1.0, 1.0) - 1.0).abs() < 1e-12);
        assert!(ease(0.1, 0.0, 1.0) < 0.1 && ease(0.9, 1.0, 0.0) > 0.9 && ease(0.1, 0.0, -1.0) > 0.1);
        let v: Vec<f64> = (0..=20).map(|i| ease(f64::from(i) / 20.0, -1.0, 1.0)).collect();
        assert!(v.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn modes_combine_selectors() {
        assert_eq!(Mode::Add.combine(0.5, 0.75), 1.0);
        assert_eq!(Mode::Subtract.combine(1.0, 0.25), 0.75);
        assert_eq!(Mode::Intersect.combine(0.5, 0.5), 0.25);
        assert_eq!(Mode::Difference.combine(0.3, 1.0), 0.7);
        assert_eq!(Mode::Subtract.combine(Mode::Subtract.initial(), 1.0), 0.0, "a lone subtract chooses the outside");
        assert_eq!(Mode::Subtract.combine(0.25, 1.0), 0.0, "never below nothing");
    }

    #[test]
    fn the_shuffle_is_a_seeded_permutation_and_the_wiggle_is_smooth_and_bounded() {
        let a = random_order(20, 7);
        let mut s = a.clone();
        s.sort_unstable();
        assert_eq!(s, (0..20).collect::<Vec<_>>());
        assert_eq!(a, random_order(20, 7));
        assert_ne!(a, random_order(20, 8));
        let w = Wiggly { seed: 3, ..Default::default() };
        for i in 0..50 {
            assert!((-1.0..=1.0).contains(&wiggly_value(&w, f64::from(i) * 0.137, i as usize % 7, i as usize % 3)));
        }
        assert!((wiggly_value(&w, 1.0, 2, 0) - wiggly_value(&w, 1.001, 2, 0)).abs() < 0.02);
        let together = Wiggly { correlation: 1.0, ..w };
        assert_eq!(wiggly_value(&together, 0.7, 0, 0), wiggly_value(&together, 0.7, 9, 0));
        assert_ne!(wiggly_value(&Wiggly { correlation: 0.0, ..w }, 0.7, 0, 0), wiggly_value(&Wiggly { correlation: 0.0, ..w }, 0.7, 9, 0));
    }
}
