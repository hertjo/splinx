use proptest::prelude::*;

use crate::*;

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
