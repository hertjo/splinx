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
    let shapes = water(&f, [0.2, 0.5, 0.9], &LIGHT);
    assert!(!shapes.is_empty() && shapes.iter().all(|s| s.contours.iter().flatten().all(|p| p[0].is_finite())));
}

#[test]
fn degenerate_water_is_empty() {
    let f = Fluid::from_region(&[], 4.0, 0.0, 100.0, 100.0);
    assert!(f.pos.is_empty() && water(&f, [0.0; 3], &LIGHT).is_empty());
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
