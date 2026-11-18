//! Wireframes with hidden lines, and shadows on the wall or the floor.

use crate::{Camera, ShadowPlane, WireEdges, WireOptions, cast_shadow_on, extrude, revolve, unit, wireframe};

fn square(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

fn length(lines: &[Vec<[f64; 2]>]) -> f64 {
    lines.iter().flat_map(|l| l.windows(2)).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum()
}

/// A view from above and to the left, in which a cube shows three faces.
fn iso() -> Camera {
    Camera { x: -35.264_389_682_754_654, y: -45.0, z: 0.0, perspective: 0.0 }
}

#[test]
fn an_isometric_cube_shows_nine_edges_and_hides_three() {
    let cube = extrude(&[square(0.0, 0.0, 60.0)], 60.0, true);
    let pr = iso().projector(cube.center(), cube.size());
    let w = wireframe(&[&cube], &pr, &WireOptions::default());
    // the three edges at the far corner (the one deepest from the viewer) are hidden, the other nine seen
    let corners: Vec<[f64; 3]> = (0..8).map(|k| [60.0 * f64::from(k & 1), 60.0 * f64::from(k >> 1 & 1), -60.0 * f64::from(k >> 2 & 1)]).collect();
    let far = (0..8).min_by(|a, b| pr.project(corners[*a]).1.total_cmp(&pr.project(corners[*b]).1)).unwrap();
    let span = |a: usize, b: usize| {
        let (p, q) = (pr.project(corners[a]).0, pr.project(corners[b]).0);
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
    };
    let edges: Vec<(usize, usize)> = (0..8).flat_map(|a| [1, 2, 4].map(move |bit| (a, a ^ bit))).filter(|(a, b)| a < b).collect();
    let hidden: f64 = edges.iter().filter(|(a, b)| *a == far || *b == far).map(|(a, b)| span(*a, *b)).sum();
    let total: f64 = edges.iter().map(|(a, b)| span(*a, *b)).sum();
    assert!((length(&w.hidden) - hidden).abs() < 1e-6, "hidden {} of {hidden}", length(&w.hidden));
    assert!((length(&w.visible) - (total - hidden)).abs() < 1e-6, "seen {} of {}", length(&w.visible), total - hidden);
    // the three hidden edges meet at the far corner: one line through it and one more, or three
    assert!(!w.hidden.is_empty() && w.hidden.len() <= 3);
    // without hidden lines: all twelve, nothing hidden
    let all = wireframe(&[&cube], &pr, &WireOptions { hidden: false, ..WireOptions::default() });
    assert!((length(&all.visible) - total).abs() < 1e-6 && all.hidden.is_empty());
}

#[test]
fn perspective_still_finds_the_three_hidden_edges() {
    let cube = extrude(&[square(0.0, 0.0, 60.0)], 60.0, true);
    let cam = Camera { perspective: 40.0, ..iso() };
    let pr = cam.projector(cube.center(), cube.size());
    let w = wireframe(&[&cube], &pr, &WireOptions::default());
    let near = wireframe(&[&cube], &pr, &WireOptions { hidden: false, ..WireOptions::default() });
    // the hidden edges are whole edges: seen and hidden add up to everything
    assert!((length(&w.visible) + length(&w.hidden) - length(&near.visible)).abs() < 1e-6);
    // the far edges are shorter on the page than the near ones
    assert!(length(&w.hidden) < length(&w.visible) / 3.0);
}

#[test]
fn a_cylinder_in_outline_is_its_rims_and_two_side_lines() {
    // a rectangle from the axis out, turned a full circle: a closed cylinder of radius 40, height 80
    let profile = [[0.0, 0.0], [40.0, 0.0], [40.0, 80.0], [0.0, 80.0]];
    let cyl = revolve(&profile, true, 0.0, 360.0, 64);
    let cam = Camera { x: -25.0, y: 0.0, z: 0.0, perspective: 0.0 };
    let pr = cam.projector(cyl.center(), cyl.size());
    let opts = WireOptions { edges: WireEdges::Outline, ..WireOptions::default() };
    let w = wireframe(&[&cyl], &pr, &opts);
    let all = wireframe(&[&cyl], &pr, &WireOptions::default());
    // the 64 seams down the side are gone; the top rim, the front of the bottom rim and two side lines stay
    assert!(length(&w.visible) < 0.5 * length(&all.visible));
    let ellipse = std::f64::consts::TAU * 40.0; // about the rims' length seen at a slant (an ellipse is shorter)
    assert!(length(&w.visible) > ellipse, "{}", length(&w.visible));
    // the back of the bottom rim is hidden: about half of an ellipse with semi-axes 40 and 40·sin 25°
    let (a, b) = (40.0, 40.0 * 25f64.to_radians().sin());
    let half = std::f64::consts::PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt()) / 2.0;
    assert!((length(&w.hidden) - half).abs() < 0.03 * half, "{} vs {half}", length(&w.hidden));
}

#[test]
fn a_shadow_below_falls_under_the_solid_and_ends_at_its_bounds() {
    let mut cube = extrude(&[square(0.0, 0.0, 20.0)], 20.0, true);
    cube.translate([0.0, 0.0, 10.0]);
    // y points down: the floor is below the cube at y = 30, its normal pointing up
    let floor = |half: Option<f64>| ShadowPlane { normal: [0.0, -1.0, 0.0], level: -30.0, bounds: half.map(|h| ([10.0, 30.0, 0.0], h)) };
    let light = unit([0.6, -1.0, 0.2]).unwrap(); // from the upper right
    let s = cast_shadow_on(&cube, light, &floor(None));
    assert!(!s.is_empty());
    assert!(s.iter().flatten().all(|p| (p[1] - 30.0).abs() < 1e-9), "on the floor");
    // cast away from the light: to the left
    let mean = s.iter().flatten().map(|p| p[0]).sum::<f64>() / s.iter().map(Vec::len).sum::<usize>() as f64;
    assert!(mean < 10.0, "{mean}");
    // with bounds, nothing past the square about the foot
    let cut = cast_shadow_on(&cube, light, &floor(Some(8.0)));
    assert!(!cut.is_empty());
    assert!(cut.iter().flatten().all(|p| (p[0] - 10.0).abs() <= 8.0 + 1e-9 && p[2].abs() <= 8.0 + 1e-9));
    // a light from below the floor casts nothing
    assert!(cast_shadow_on(&cube, unit([0.0, 1.0, 0.3]).unwrap(), &floor(None)).is_empty());
    // on the wall z = -20 (the cube's back is 10 in front of it, its front 30): every point shifted away from a light
    // 45 degrees to the right by its height above the wall, so the shadow spans x from 0 - 30 to 20 - 10
    let wall = cast_shadow_on(&cube, unit([1.0, 0.0, 1.0]).unwrap(), &ShadowPlane::wall(-20.0));
    assert!(wall.iter().flatten().all(|p| (p[2] + 20.0).abs() < 1e-9));
    let (lo, hi) = wall.iter().flatten().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    assert!((lo + 30.0).abs() < 1e-6 && (hi - 10.0).abs() < 1e-6, "{lo} {hi}");
}
