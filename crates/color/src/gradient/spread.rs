//! A repeating or reflecting gradient as one that pads, for outputs whose gradients only pad past
//! their ends (PDF's axial and radial shadings, SVG import's expansion of `spreadMethod`): the stops
//! repeated (every other run mirrored, for Reflect) as many times as the painted area needs, and
//! the vector stretched over those runs.

use kurbo::{Point, Rect};

use super::{Gradient, GradientGeom, GradientKind, GradientSpread, GradientStop};

/// Most runs of the stops [`Gradient::padded_over`] writes.
pub const MAX_SPREAD_RUNS: usize = 256;

/// A repeating or reflecting gradient written as one that pads ([`Gradient::padded_over`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Padded {
    /// The gradient with its stops repeated, padding past its ends.
    pub gradient: Gradient,
    /// Where those runs lie.
    pub geom: GradientGeom,
    /// The area needed more than [`MAX_SPREAD_RUNS`] runs: the gradient pads past the ones written.
    pub capped: bool,
}

impl Gradient {
    /// A linear, radial or diamond gradient that repeats or reflects, placed at `geom`, as one that
    /// pads and paints `area` alike: its stops repeated over as many runs as the area reaches, each
    /// run [`GradientGeom::period`] of `geom` (a radial or diamond from its centre outwards).
    /// `None` for a gradient that pads, a conic or freeform one, one without stops, and a placement
    /// whose levels at the area's corners are not finite.
    pub fn padded_over(&self, geom: &GradientGeom, area: Rect) -> Option<Padded> {
        if !self.is_spread() || matches!(self.kind, GradientKind::Conic | GradientKind::Freeform) || self.stops.is_empty() {
            return None;
        }
        let reflect = self.spread == GradientSpread::Reflect;
        // A mirrored run of a hue gradient turns the wheel the other way: written as its curve of
        // Classic stops, every run mirrors exactly.
        let source = if reflect && self.method.is_hue() { self.as_classic_curve() } else { self.clone() };
        let mut g = geom.period(self.kind, self.repeat_count());
        let mut stops = source.stops.clone();
        let capped = expand(self.kind, &mut g, &mut stops, reflect, area)?;
        Some(Padded { gradient: Gradient { stops, spread: GradientSpread::Pad, repeats: 1, ..source }, geom: g, capped })
    }
}

impl Gradient {
    /// `n` runs of the stops laid end to end over 0..1 (every other one mirrored with Reflect), as a
    /// gradient that pads: what the stops of a gradient that repeats `n` times along its vector (or
    /// around its circle) paint between its ends.
    pub fn runs(&self, n: u32) -> Gradient {
        let reflect = self.spread == GradientSpread::Reflect;
        let source = if reflect && self.method.is_hue() { self.as_classic_curve() } else { self.clone() };
        let period = whole_period(&source.stops);
        let n = n.max(1) as usize;
        let mut stops = Vec::with_capacity(period.len() * n);
        for j in 0..n {
            let one = if reflect && j % 2 == 1 { mirror(&period) } else { period.clone() };
            stops.extend(one.into_iter().map(|s| GradientStop { offset: ((j as f64 + f64::from(s.offset)) / n as f64) as f32, ..s }));
        }
        Gradient { stops, spread: GradientSpread::Pad, repeats: 1, ..source }
    }
}

/// Expand `stops` and `geom` (one run of the stops, in document space) so the padded gradient
/// paints `area` as repeating the run does: `reflect` mirrors every other run. Returns whether the
/// runs were capped at [`MAX_SPREAD_RUNS`]; `None` when the levels at the corners are not finite.
pub fn expand(kind: GradientKind, geom: &mut GradientGeom, stops: &mut Vec<GradientStop>, reflect: bool, area: Rect) -> Option<bool> {
    let corners = [Point::new(area.x0, area.y0), Point::new(area.x1, area.y0), Point::new(area.x1, area.y1), Point::new(area.x0, area.y1)];
    let ts = corners.map(|p| geom.param_at(kind, p));
    if ts.iter().any(|t| !t.is_finite()) || stops.is_empty() {
        return None;
    }
    let centered = kind.is_centered();
    // The level's range over the area: a corner holds its extremes (radial and diamond levels are
    // nested convex rings from the centre, where the level is 0).
    let lo = if centered { 0.0 } else { ts.iter().copied().fold(f64::INFINITY, f64::min).floor() };
    let hi = ts.iter().copied().fold(f64::NEG_INFINITY, f64::max).ceil().max(lo + 1.0);
    let period = whole_period(stops);
    if lo >= 0.0 && hi <= 1.0 {
        *stops = period;
        return Some(false);
    }
    let capped = hi - lo > MAX_SPREAD_RUNS as f64;
    // Capped, the runs kept start no further back than half of them.
    let lo = if capped && !centered { lo.max(-(MAX_SPREAD_RUNS as f64) / 2.0) } else { lo };
    let n = (hi - lo).min(MAX_SPREAD_RUNS as f64);
    let mut out = Vec::with_capacity(period.len() * n as usize);
    for j in 0..n as usize {
        let mirrored = reflect && (lo as i64 + j as i64).rem_euclid(2) == 1;
        let one = if mirrored { mirror(&period) } else { period.clone() };
        out.extend(one.into_iter().map(|s| GradientStop { offset: ((j as f64 + f64::from(s.offset)) / n) as f32, ..s }));
    }
    *stops = out;
    let u = geom.end - geom.start;
    if centered {
        // Level t of an off-centre radial is the extent ellipse scaled by t about the line from the
        // focal point to the centre; level n·t' of the new one: the centre moves away from the focal
        // point n times as far, and the radius grows n times. A diamond (no focal point) grows
        // about its centre.
        let frame = geom.unit_frame()?;
        let f = geom.focal.map_or(Point::ORIGIN, |f| frame.inverse() * f);
        geom.start = frame * (f.to_vec2() * (1.0 - n)).to_point();
        geom.end = geom.start + u * n;
    } else {
        let start = geom.start;
        geom.start = start + u * lo;
        geom.end = start + u * (lo + n);
    }
    Some(capped)
}

/// The stops of one run, from offset 0 to 1: the end colours held out to the ends.
fn whole_period(stops: &[GradientStop]) -> Vec<GradientStop> {
    let mut out = stops.to_vec();
    if let Some(first) = out.first().filter(|s| s.offset > 0.0).cloned() {
        out.insert(0, GradientStop { offset: 0.0, ..first });
    }
    if let Some(last) = out.last_mut() {
        // The last stop's midpoint leads nowhere; the copy at 1 takes over.
        if last.offset < 1.0 {
            let end = GradientStop { offset: 1.0, ..last.clone() };
            out.push(end);
        }
    }
    out
}

/// A run mirrored: the stops in reverse, each midpoint measured from the other side.
fn mirror(period: &[GradientStop]) -> Vec<GradientStop> {
    let rev: Vec<&GradientStop> = period.iter().rev().collect();
    rev.iter()
        .enumerate()
        .map(|(i, s)| GradientStop {
            offset: 1.0 - s.offset,
            // The midpoint from this stop to the next one is the mirror of the one the next stop
            // had towards this one.
            midpoint: rev.get(i + 1).map_or(0.5, |next| 1.0 - next.midpoint),
            ..(*s).clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    fn stops() -> Vec<GradientStop> {
        let mut a = GradientStop::new(0.0, Color::BLACK);
        a.midpoint = 0.3;
        vec![a, GradientStop::new(1.0, Color::WHITE)]
    }

    fn line(x: f64) -> GradientGeom {
        GradientGeom { start: Point::new(0.0, 0.0), end: Point::new(x, 0.0), aspect: 1.0, focal: None }
    }

    #[test]
    fn a_linear_gradient_repeats_over_the_area() {
        let mut geom = line(10.0);
        let mut s = stops();
        assert_eq!(expand(GradientKind::Linear, &mut geom, &mut s, false, Rect::new(-5.0, 0.0, 25.0, 10.0)), Some(false));
        // From -10 to 30: four runs.
        assert_eq!((geom.start, geom.end), (Point::new(-10.0, 0.0), Point::new(30.0, 0.0)));
        let offsets: Vec<f32> = s.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, [0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0]);
        assert!(s.iter().step_by(2).all(|s| s.color == Color::BLACK && (s.midpoint - 0.3).abs() < 1e-6));
    }

    #[test]
    fn reflect_mirrors_every_other_run_and_its_midpoints() {
        let mut geom = line(10.0);
        let mut s = stops();
        expand(GradientKind::Linear, &mut geom, &mut s, true, Rect::new(0.0, 0.0, 20.0, 10.0));
        let colours: Vec<Color> = s.iter().map(|s| s.color).collect();
        assert_eq!(colours, [Color::BLACK, Color::WHITE, Color::WHITE, Color::BLACK]);
        assert!((s[2].midpoint - 0.7).abs() < 1e-6, "{s:?}");
    }

    #[test]
    fn padded_over_paints_what_the_spread_samples() {
        for (kind, spread) in [
            (GradientKind::Linear, GradientSpread::Repeat),
            (GradientKind::Linear, GradientSpread::Reflect),
            (GradientKind::Radial, GradientSpread::Reflect),
            (GradientKind::Diamond, GradientSpread::Repeat),
        ] {
            let mut g =
                Gradient::new(kind, vec![GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)), GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0))]);
            g.spread = spread;
            g.repeats = 3;
            let geom = GradientGeom { start: Point::new(50.0, 50.0), end: Point::new(90.0, 60.0), aspect: 0.8, focal: None };
            let area = Rect::new(0.0, 0.0, 120.0, 100.0);
            let p = g.padded_over(&geom, area).unwrap();
            assert!(!p.capped && p.gradient.spread.is_pad());
            for q in [Point::new(3.0, 7.0), Point::new(70.0, 52.0), Point::new(110.0, 95.0), Point::new(40.0, 80.0)] {
                let want = g.sample(g.spread_param(geom.param_at(kind, q)) as f32).0.to_rgb();
                let got = p.gradient.sample(p.geom.param_at(kind, q) as f32).0.to_rgb();
                assert!((0..3).all(|k| (want[k] - got[k]).abs() < 1e-3), "{kind:?} {spread:?} at {q:?}: {want:?} vs {got:?}");
            }
        }
    }

    #[test]
    fn runs_lay_the_stops_end_to_end() {
        let mut g = Gradient::new(GradientKind::Conic, stops());
        g.spread = GradientSpread::Reflect;
        g.repeats = 4;
        let r = g.runs(4);
        for k in 0..40 {
            let t = k as f64 / 40.0 + 0.01;
            let (a, b) = (g.sample(g.spread_param(t) as f32).0.to_rgb()[0], r.sample(t as f32).0.to_rgb()[0]);
            assert!((a - b).abs() < 1e-4, "{t}: {a} {b}");
        }
    }

    #[test]
    fn far_repeats_are_capped() {
        let mut geom = line(0.01);
        let mut s = stops();
        assert_eq!(expand(GradientKind::Linear, &mut geom, &mut s, false, Rect::new(0.0, 0.0, 100.0, 1.0)), Some(true));
        assert_eq!(s.len(), 2 * MAX_SPREAD_RUNS);
    }
}
