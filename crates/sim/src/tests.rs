use crate::*;

const LIGHT: [SurfaceLight; 1] = [SurfaceLight { dir: [-0.45, -0.55, 0.7], highlight: 0.6 }];

fn square(x: f64, y: f64, s: f64) -> Vec<P2> {
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

#[test]
fn water_falls_splashes_and_stays_in_its_box() {
    let mut f = Fluid::from_region(&[square(100.0, 100.0, 60.0)], 4.0, 0.0, 400.0, 400.0);
    let n = f.pos.len();
    assert!(n > 150, "{n} particles");
    let mean_y = |f: &Fluid| f.pos.iter().map(|p| p[1]).sum::<f64>() / f.pos.len() as f64;
    let y0 = mean_y(&f);
    for _ in 0..60 {
        f.step(1.0 / 30.0);
    }
    assert_eq!(f.pos.len(), n);
    assert!(mean_y(&f) > y0 + 150.0, "it fell: {} → {}", y0, mean_y(&f));
    assert!(f.pos.iter().all(|p| p[0].is_finite() && p[1].is_finite() && (0.0..=400.0).contains(&p[0]) && p[1] <= 400.0));
    // it spread out over the floor instead of staying a column
    let (lo, hi) = f.pos.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    assert!(hi - lo > 90.0, "spread {}", hi - lo);
    f.tint([0.2, 0.5, 0.9]);
    let shapes = water(&f, &LIGHT);
    assert!(!shapes.is_empty() && shapes.iter().all(|s| s.contours.iter().flatten().all(|p| p[0].is_finite())));
}

#[test]
fn degenerate_water_is_empty() {
    let f = Fluid::from_region(&[], 4.0, 0.0, 100.0, 100.0);
    assert!(f.pos.is_empty() && water(&f, &LIGHT).is_empty());
    let mut g = Fluid::from_region(&[square(0.0, 0.0, 10.0)], f64::NAN, 0.0, 100.0, 100.0);
    g.step(f64::NAN);
    g.step(0.1);
    assert!(g.pos.iter().all(|p| p[0].is_finite()));
}

#[test]
fn water_in_a_round_container_follows_its_curve() {
    // a circle of radius 100: water dropped in settles inside it, nothing outside
    let ring: Vec<P2> = (0..96)
        .map(|i| {
            let t = i as f64 / 96.0 * std::f64::consts::TAU;
            [200.0 + 100.0 * t.cos(), 200.0 + 100.0 * t.sin()]
        })
        .collect();
    let mut f = Fluid::from_region(&[square(170.0, 120.0, 60.0)], 4.0, 0.0, 400.0, 400.0);
    f.container = Some(ring);
    for _ in 0..45 {
        f.step(1.0 / 30.0);
    }
    assert!(f.pos.iter().all(|p| ((p[0] - 200.0).powi(2) + (p[1] - 200.0).powi(2)).sqrt() <= 100.0 + 1e-6));
    // it pooled in the bottom of the circle, so the lowest water sits near its curve at the centre
    let low = f.pos.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!(low > 290.0, "{low}");
}

#[test]
fn a_dropped_jelly_falls_lands_squashes_and_settles() {
    let falling = jelly_state(200.0, 0.1);
    assert!(falling.lift > 100.0 && falling.squash < 0.0, "stretched while falling: {falling:?}");
    // it lands near (2·200/2600)^½ ≈ 0.39 s and squashes
    let landed = (40..70).map(|k| jelly_state(200.0, f64::from(k) / 100.0)).fold(0.0f64, |m, s| m.max(s.squash));
    assert!(landed > 0.15, "{landed}");
    let late = jelly_state(200.0, 6.0);
    assert!(late.lift == 0.0 && late.squash.abs() < 0.02 && late.sway.iter().all(|s| s.abs() < 0.02), "settled: {late:?}");
}

/// Two waters side by side in a box: the left half dyed `a`, the right `b`.
fn two_colours(a: [f64; 3], b: [f64; 3]) -> Fluid {
    let mut f = Fluid::from_region(&[vec![[100.0, 100.0], [300.0, 100.0], [300.0, 200.0], [100.0, 200.0]]], 4.0, 100.0, 300.0, 200.0);
    f.dye = f.pos.iter().map(|p| dye(if p[0] < 200.0 { a } else { b })).collect();
    f
}

fn hue_of(rgb: [f64; 3]) -> &'static str {
    let [r, g, b] = rgb;
    if r > g + 0.08 && b > g + 0.08 && (r - b).abs() < 0.25 {
        "purple"
    } else if r > g + 0.08 && r > b + 0.08 {
        "red"
    } else if b > r + 0.08 && b > g + 0.04 {
        "blue"
    } else if g > r + 0.04 && g > b + 0.04 {
        "green"
    } else if r > b + 0.08 && g > b + 0.08 {
        "yellow"
    } else {
        "grey"
    }
}

#[test]
fn dye_mixes_like_dyed_water() {
    // absorption averages: yellow and blue make green, red and blue purple; one colour stays itself
    let mix = |a: [f64; 3], b: [f64; 3]| dye_colour([0, 1, 2].map(|c| (dye(a)[c] + dye(b)[c]) / 2.0));
    assert_eq!(hue_of(mix([1.0, 0.85, 0.15], [0.15, 0.45, 1.0])), "green");
    assert_eq!(hue_of(mix([1.0, 0.2, 0.3], [0.2, 0.4, 1.0])), "purple");
    let same = mix([0.3, 0.6, 0.9], [0.3, 0.6, 0.9]);
    assert!((0..3).all(|c| (same[c] - [0.3, 0.6, 0.9][c]).abs() < 1e-9));
    // untrusted colours give finite dye
    assert!(dye([f64::NAN, -1.0, 9.0]).iter().all(|v| v.is_finite() && *v >= 0.0));
}

#[test]
fn colours_flow_and_blend_only_where_they_meet() {
    let (red, blue) = ([1.0, 0.2, 0.3], [0.2, 0.4, 1.0]);
    let mut f = two_colours(red, blue);
    let total = |f: &Fluid| f.dye.iter().fold([0.0; 3], |s, d| [s[0] + d[0], s[1] + d[1], s[2] + d[2]]);
    let before = total(&f);
    for _ in 0..30 {
        f.step(1.0 / 30.0);
    }
    // no dye made or lost
    let after = total(&f);
    assert!((0..3).all(|c| (after[c] - before[c]).abs() < 1e-6 * before[c].max(1.0)), "{before:?} → {after:?}");
    // the far walls keep their colour, the middle has blended
    let at = |x0: f64, x1: f64| {
        let ds: Vec<[f64; 3]> = f.pos.iter().zip(&f.dye).filter(|(p, _)| (x0..x1).contains(&p[0])).map(|(_, d)| *d).collect();
        dye_colour([0, 1, 2].map(|c| ds.iter().map(|d| d[c]).sum::<f64>() / ds.len() as f64))
    };
    assert_eq!(hue_of(at(100.0, 125.0)), "red");
    assert_eq!(hue_of(at(275.0, 300.0)), "blue");
    assert_eq!(hue_of(at(192.0, 208.0)), "purple");
    // with mixing off, every particle keeps its own dye exactly
    let mut g = two_colours(red, blue);
    g.mixing = 0.0;
    let start = g.dye.clone();
    for _ in 0..10 {
        g.step(1.0 / 30.0);
    }
    assert_eq!(g.dye, start);
}

#[test]
fn water_of_several_colours_is_drawn_in_each() {
    let mut f = two_colours([1.0, 0.85, 0.15], [0.15, 0.45, 1.0]);
    for _ in 0..20 {
        f.step(1.0 / 30.0);
    }
    let shapes = water(&f, &LIGHT);
    // the thick body of each side shows its colour; the middle, mixed, is green
    let hues: Vec<&str> = shapes.iter().filter(|s| s.alpha < 0.69).map(|s| hue_of(s.rgb)).collect();
    for want in ["yellow", "blue", "green"] {
        assert!(hues.contains(&want), "{want} in {hues:?}");
    }
    // one colour: a single region, banded as before
    let mut one = Fluid::from_region(&[square(100.0, 100.0, 60.0)], 4.0, 0.0, 400.0, 400.0);
    one.tint([0.2, 0.5, 0.9]);
    let n = water(&one, &LIGHT).len();
    assert!((2..=15).contains(&n), "{n} shapes");
}

#[test]
fn the_fixed_clock_lands_exactly_on_whole_seconds() {
    let mut f = Fluid::from_region(&[square(100.0, 100.0, 20.0)], 4.0, 0.0, 400.0, 400.0);
    for k in 1..=3 {
        f.advance_to(f64::from(k));
        assert_eq!(f.time, f64::from(k));
    }
    // asking again for the same moment does nothing
    let before = f.pos.clone();
    f.advance_to(3.0);
    assert_eq!(f.pos, before);
}
