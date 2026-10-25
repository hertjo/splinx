use proptest::prelude::*;

use crate::*;
use crate::{dot, unit};

fn square(x: f64, y: f64, s: f64) -> Vec<P2> {
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

fn ring_area(c: &[P2]) -> f64 {
    let n = c.len();
    (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f64>() / 2.0
}

#[test]
fn extruded_square_has_four_walls_and_two_caps() {
    let m = extrude(&[square(0.0, 0.0, 10.0)], 5.0, true);
    assert!(m.closed);
    assert_eq!(m.faces.iter().filter(|f| f.part == Part::Side).count(), 4);
    assert_eq!(m.faces.iter().filter(|f| f.part != Part::Side).count(), 2);
    // every wall's normal points away from the square's centre
    for f in m.faces.iter().filter(|f| f.part == Part::Side) {
        let mid = f.contours[0].iter().fold([0.0; 3], |a, p| [a[0] + p[0] / 4.0, a[1] + p[1] / 4.0, a[2] + p[2] / 4.0]);
        assert!(f.normal[0] * (mid[0] - 5.0) + f.normal[1] * (mid[1] - 5.0) > 0.0, "{f:?}");
    }
}

#[test]
fn wall_normals_point_out_whatever_the_winding_and_into_holes() {
    let outer = square(0.0, 0.0, 30.0);
    let hole: Vec<P2> = square(10.0, 10.0, 10.0).into_iter().rev().collect();
    for (o, h) in [(outer.clone(), hole.clone()), (outer.iter().rev().copied().collect(), hole.iter().rev().copied().collect())] {
        let m = extrude(&[o, h], 4.0, true);
        for f in m.faces.iter().filter(|f| f.part == Part::Side) {
            let p = f.contours[0][0];
            let on_hole = (10.0..=20.0).contains(&p[0]) && (10.0..=20.0).contains(&p[1]);
            let mid = [(f.contours[0][0][0] + f.contours[0][1][0]) / 2.0, (f.contours[0][0][1] + f.contours[0][1][1]) / 2.0];
            let away = f.normal[0] * (mid[0] - 15.0) + f.normal[1] * (mid[1] - 15.0);
            // outer walls face away from the centre, hole walls towards it
            assert!(if on_hole { away < 0.0 } else { away > 0.0 }, "{f:?}");
        }
    }
}

#[test]
fn front_view_shows_only_the_front_cap() {
    let m = extrude(&[square(0.0, 0.0, 10.0)], 5.0, true);
    let faces = draw(&m, &Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 }, &Lighting::default(), [1.0, 0.0, 0.0]);
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].part, Part::Front);
    assert!((ring_area(&faces[0].contours[0]).abs() - 100.0).abs() < 1e-9);
}

#[test]
fn turned_view_paints_walls_before_the_cap() {
    let m = extrude(&[square(0.0, 0.0, 10.0)], 5.0, true);
    let faces = draw(&m, &Camera::default(), &Lighting::default(), [0.2, 0.4, 0.9]);
    assert!(faces.len() >= 3, "a turned box shows its face and at least two walls");
    assert_eq!(faces.last().map(|f| f.part), Some(Part::Front));
    assert!(faces[..faces.len() - 1].iter().all(|f| f.part == Part::Side));
}

#[test]
fn perspective_makes_the_far_cap_smaller() {
    let m = extrude(&[square(0.0, 0.0, 10.0)], 40.0, true);
    let cam = Camera { x: 0.0, y: 180.0, z: 0.0, perspective: 60.0 };
    // seen from behind, the back cap faces the viewer; with perspective the front cap (now far) is smaller
    let back = draw(&m, &cam, &Lighting::default(), [1.0; 3]);
    let cap = back.iter().find(|f| f.part == Part::Back).map(|f| ring_area(&f.contours[0]).abs());
    assert!(cap.is_some_and(|a| a > 100.0), "the near cap is magnified: {cap:?}");
}

#[test]
fn lit_faces_are_brighter_than_unlit_and_ambient_is_the_floor() {
    let l = Lighting::default();
    let towards = unit(l.lights[0].dir).unwrap();
    let lit = shade([0.5, 0.5, 0.5], towards, [0.0, 0.0, 1.0], &l);
    let dark = shade([0.5, 0.5, 0.5], [-towards[0], -towards[1], -towards[2]], [0.0, 0.0, 1.0], &l);
    assert!(lit[0] > dark[0]);
    assert!((dark[0] - 0.25).abs() < 1e-9, "ambient 50% of the colour: {dark:?}");
}

#[test]
fn revolved_rectangle_is_a_cylinder() {
    // a rectangle 10 wide right of the axis x = 0, 20 tall: a full turn closes it
    let m = revolve(&square(0.0, 0.0, 10.0), true, 0.0, 360.0, 24);
    assert!(m.closed);
    assert!(m.faces.len() >= 24 * 3);
    let faces = draw(&m, &Camera::default(), &Lighting::default(), [0.8, 0.8, 0.8]);
    assert!(!faces.is_empty());
    // an open profile half way round stays open
    assert!(!revolve(&[[5.0, 0.0], [5.0, 10.0]], false, 0.0, 180.0, 12).closed);
}

#[test]
fn degenerate_input_gives_empty_meshes() {
    assert!(extrude(&[], 5.0, true).faces.is_empty());
    assert!(extrude(&[vec![[0.0, 0.0], [1.0, 1.0]]], 5.0, true).faces.is_empty());
    assert!(extrude(&[square(0.0, 0.0, 1.0)], f64::NAN, true).faces.is_empty());
    assert!(extrude(&[square(0.0, 0.0, 1.0)], -3.0, true).faces.is_empty());
    assert!(revolve(&[[f64::NAN, 0.0]], false, 0.0, 360.0, 10).faces.is_empty());
    assert!(draw(&Mesh::default(), &Camera::default(), &Lighting::default(), [1.0; 3]).is_empty());
}

#[test]
fn huge_input_is_capped() {
    let big: Vec<P2> = (0..200_000)
        .map(|i| {
            let t = i as f64 / 200_000.0 * std::f64::consts::TAU;
            [t.cos() * 100.0, t.sin() * 100.0]
        })
        .collect();
    assert!(extrude(std::slice::from_ref(&big), 10.0, true).faces.len() <= MAX_FACES);
    assert!(revolve(&big, true, -200.0, 360.0, 360).faces.len() <= MAX_FACES);
}

proptest! {
    #[test]
    fn drawing_never_panics_and_stays_finite(
        pts in prop::collection::vec((-1e6f64..1e6, -1e6f64..1e6), 0..40),
        depth in -10.0f64..1e4,
        x in -720.0f64..720.0, y in -720.0f64..720.0, z in -720.0f64..720.0,
        fov in -10.0f64..200.0,
    ) {
        let c: Vec<P2> = pts.iter().map(|&(a, b)| [a, b]).collect();
        let cam = Camera { x, y, z, perspective: fov };
        for m in [extrude(std::slice::from_ref(&c), depth, true), revolve(&c, true, 0.0, 270.0, 16)] {
            for f in draw(&m, &cam, &Lighting::default(), [0.3, 0.6, 0.9]) {
                prop_assert!(f.rgb.iter().all(|v| (0.0..=1.0).contains(v)));
                prop_assert!(f.contours.iter().flatten().all(|p| p[0].is_finite() && p[1].is_finite()));
            }
        }
    }
}

#[test]
fn bevelled_square_has_facets_and_smaller_caps() {
    let b = Bevel::round(3.0, 3.0, 6);
    let m = extrude_bevelled(&[square(0.0, 0.0, 20.0)], 10.0, true, Some(&b));
    assert!(m.closed);
    assert_eq!(m.faces.iter().filter(|f| f.part == Part::Bevel).count(), 2 * 6 * 4);
    let front = m.faces.iter().find(|f| f.part == Part::Front).unwrap();
    let c: Vec<P2> = front.contours[0].iter().map(|p| [p[0], p[1]]).collect();
    // the cap is inset 3 on each side: 14 × 14
    assert!((ring_area(&c).abs() - 196.0).abs() < 1e-6, "{}", ring_area(&c));
    // front bevel facets face the viewer side, back ones away
    for f in m.faces.iter().filter(|f| f.part == Part::Bevel) {
        let z = f.contours[0].iter().map(|p| p[2]).sum::<f64>() / 4.0;
        assert!(if z > -5.0 { f.normal[2] > 0.0 } else { f.normal[2] < 0.0 }, "{f:?}");
    }
    // a turned bevelled box still paints a cap last
    let faces = draw(&m, &Camera::default(), &Lighting::default(), [0.5; 3]);
    assert_eq!(faces.last().map(|f| f.part), Some(Part::Front));
}

#[test]
fn bevel_height_is_at_most_half_the_depth() {
    let m = extrude_bevelled(&[square(0.0, 0.0, 20.0)], 4.0, true, Some(&Bevel::classic(2.0, 50.0)));
    assert!(m.faces.iter().flat_map(|f| f.contours.iter().flatten()).all(|p| (-4.0 - 1e-9..=1e-9).contains(&p[2])));
}

#[test]
fn inflated_square_bulges_most_in_the_middle() {
    let m = inflate(&[square(0.0, 0.0, 40.0)], 10.0, true, 20);
    assert!(m.closed && !m.faces.is_empty());
    let top = m.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|p| p[2]).fold(f64::MIN, f64::max);
    assert!((top - 10.0).abs() < 1.5, "{top}");
    // the outline stays in the art plane
    let edge = m.faces.iter().flat_map(|f| f.contours.iter().flatten()).filter(|p| p[0].abs() < 1e-9).map(|p| p[2].abs()).fold(0.0, f64::max);
    assert!(edge < 1e-6, "{edge}");
    // a front view sees only front-facing (upper) faces, all lit
    assert!(!draw(&m, &Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 }, &Lighting::default(), [0.5; 3]).is_empty());
}

#[test]
fn inflate_keeps_holes_open() {
    let hole: Vec<P2> = square(15.0, 15.0, 10.0).into_iter().rev().collect();
    let m = inflate(&[square(0.0, 0.0, 40.0), hole], 8.0, true, 24);
    // nothing is drawn over the middle of the hole
    let covers = m.faces.iter().filter(|f| f.normal[2] > 0.0).any(|f| {
        let c: Vec<P2> = f.contours.iter().flatten().map(|p| [p[0], p[1]]).collect();
        let (x0, x1) = c.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let (y0, y1) = c.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        x0 > 17.0 && x1 < 23.0 && y0 > 17.0 && y1 < 23.0
    });
    assert!(!covers);
}

#[test]
fn flat_art_turns_without_depth() {
    let m = flat(&[square(0.0, 0.0, 10.0)]);
    let faces = draw(&m, &Camera { x: 0.0, y: 60.0, z: 0.0, perspective: 0.0 }, &Lighting::default(), [1.0; 3]);
    assert_eq!(faces.len(), 1);
    // turned 60° about the vertical axis: half as wide
    assert!((ring_area(&faces[0].contours[0]).abs() - 50.0).abs() < 1e-6);
    // seen from behind it still shows
    assert_eq!(draw(&m, &Camera { x: 0.0, y: 150.0, z: 0.0, perspective: 0.0 }, &Lighting::default(), [1.0; 3]).len(), 1);
}

#[test]
fn smooth_shading_shares_normals_across_shallow_edges_only() {
    // a 32-gon: its walls meet at 11.25°, smoothed; the caps meet the walls at 90°, kept sharp
    let ring: Vec<P2> = (0..32)
        .map(|i| {
            let t = i as f64 / 32.0 * std::f64::consts::TAU;
            [t.cos() * 50.0, t.sin() * 50.0]
        })
        .collect();
    let mut m = extrude(&[ring], 30.0, true);
    m.smooth(40.0);
    assert_eq!(m.vertex_normals.len(), m.faces.len());
    let wall = m.faces.iter().position(|f| f.part == Part::Side).unwrap();
    let vn = &m.vertex_normals[wall][0];
    // the vertex normals at a wall's two edges point radially (z = 0) and differ from the face normal
    assert!(vn.iter().all(|n| n[2].abs() < 1e-9));
    assert!(dot(vn[0], m.faces[wall].normal) < 0.999);
    let faces = draw(&m, &Camera::default(), &Lighting::default(), [0.4, 0.4, 0.9]);
    let g = faces.iter().filter(|f| f.part == Part::Side).filter_map(|f| f.gradient()).count();
    assert!(g > 4, "walls are drawn as gradients: {g}");
    // caps stay flat
    assert!(faces.iter().filter(|f| f.part == Part::Front).all(|f| f.gradient().is_none()));
}

#[test]
fn solids_sharing_a_pivot_turn_together() {
    // a small square standing 10 in front of a big one's face: turned about the big one's centre,
    // the small one stays over the same spot of the big face (its projected centre moves with it)
    let big = extrude(&[square(0.0, 0.0, 100.0)], 20.0, true);
    let mut small = extrude(&[square(40.0, 40.0, 20.0)], 10.0, true);
    small.translate([0.0, 0.0, 10.0]);
    let cam = Camera { x: 0.0, y: 40.0, z: 0.0, perspective: 0.0 };
    let pivot = Some(([50.0, 50.0, -10.0], 150.0));
    let centre = |faces: &[DrawnFace]| {
        let pts: Vec<P2> = faces.iter().flat_map(|f| f.contours.iter().flatten().copied()).collect();
        pts.iter().fold([0.0; 2], |a, p| [a[0] + p[0] / pts.len() as f64, a[1] + p[1] / pts.len() as f64])
    };
    let s = centre(&draw_about(&small, &cam, &Lighting::default(), [1.0; 3], pivot));
    let alone = centre(&draw(&small, &cam, &Lighting::default(), [1.0; 3]));
    // standing in front of the plate, turning right moves it right of where it would turn alone
    assert!(s[0] > alone[0] + 5.0, "{s:?} vs {alone:?}");
    assert!(!draw_about(&big, &cam, &Lighting::default(), [1.0; 3], pivot).is_empty());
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
    let shapes = water(&f, [0.2, 0.5, 0.9], &Lighting::default());
    assert!(!shapes.is_empty() && shapes.iter().all(|s| s.contours.iter().flatten().all(|p| p[0].is_finite())));
}

#[test]
fn degenerate_water_is_empty() {
    let f = Fluid::from_region(&[], 4.0, 0.0, 100.0, 100.0);
    assert!(f.pos.is_empty() && water(&f, [0.0; 3], &Lighting::default()).is_empty());
    let mut g = Fluid::from_region(&[square(0.0, 0.0, 10.0)], f64::NAN, 0.0, 100.0, 100.0);
    g.step(f64::NAN);
    g.step(0.1);
    assert!(g.pos.iter().all(|p| p[0].is_finite()));
}

#[test]
fn a_square_standing_off_a_wall_casts_its_shadow_beside_it() {
    let mut m = extrude(&[square(0.0, 0.0, 10.0)], 4.0, true);
    m.translate([0.0, 0.0, 20.0]); // its back 16 in front of the wall z = 0
    let light = unit([1.0, 0.0, 1.0]).unwrap(); // from the right, 45° up
    let s = cast_shadow(&m, light, 0.0);
    assert!(!s.is_empty());
    // shifted left by the height above the wall (16 to 20)
    let xs: Vec<f64> = s.iter().flatten().map(|p| p[0]).collect();
    let (lo, hi) = xs.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!((lo + 20.0).abs() < 1e-6 && (hi + 6.0).abs() < 1e-6, "{lo} {hi}");
    assert!(cast_shadow(&m, [0.0, 0.0, -1.0], 0.0).is_empty(), "no shadow from behind");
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
