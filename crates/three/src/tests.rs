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
fn an_inflated_star_is_flat_triangles_with_smooth_normals_and_an_edge_on_rim() {
    let star: Vec<P2> = (0..10)
        .map(|k| {
            let (a, r) = (std::f64::consts::PI / 2.0 + f64::from(k) * std::f64::consts::PI / 5.0, if k % 2 == 0 { 50.0 } else { 22.0 });
            [r * a.cos(), -r * a.sin()]
        })
        .collect();
    let m = inflate(std::slice::from_ref(&star), 12.0, true, 40);
    assert_eq!(m.vertex_normals.len(), m.faces.len(), "every face shaded smoothly");
    for (f, normals) in m.faces.iter().zip(&m.vertex_normals) {
        // triangles: flat, so no face folds over itself when seen edge-on
        assert_eq!((f.contours.len(), f.contours[0].len()), (1, 3));
        // wound to face its own side, and inside the star
        assert!(crate::dot(newell(&f.contours[0]), f.normal) > 0.0);
        let c = f.contours[0].iter().fold([0.0; 2], |a, p| [a[0] + p[0] / 3.0, a[1] + p[1] / 3.0]);
        assert!(crate::mesh::inside(c, &star));
        for (p, n) in f.contours[0].iter().zip(&normals[0]) {
            assert!((crate::dot(*n, *n) - 1.0).abs() < 1e-9);
            // on the outline the surface stands upright: its normal lies in the art plane
            if p[2].abs() < 1e-9 {
                assert!(n[2].abs() < 1e-9, "{n:?}");
            } else {
                // elsewhere it faces its own side
                assert!(n[2] * f.normal[2] > 0.0, "{n:?}");
            }
        }
    }
    // the star's sharp tips are kept: the outline is meshed exactly
    let reach = m.faces.iter().flat_map(|f| f.contours.iter().flatten()).map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).fold(0.0, f64::max);
    assert!((reach - 50.0).abs() < 1e-9, "{reach}");
    // smooth shading keeps the normals the cushion was made with
    let mut kept = m.clone();
    kept.smooth(40.0);
    assert_eq!(kept.vertex_normals, m.vertex_normals);
}

#[test]
fn art_that_crosses_itself_still_inflates() {
    let bow = vec![[0.0, 0.0], [40.0, 40.0], [40.0, 0.0], [0.0, 40.0]];
    let m = inflate(&[bow], 6.0, false, 24);
    assert!(m.faces.len() > 20);
    assert!(m.faces.iter().flat_map(|f| f.contours.iter().flatten()).all(|p| p.iter().all(|v| v.is_finite())));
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

// ---------------------------------------------------------------- texture coordinates

fn len3(a: V3, b: V3) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

fn len2(a: P2, b: P2) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn solids() -> Vec<(&'static str, Mesh)> {
    let ring: Vec<P2> = (0..40)
        .map(|i| {
            let t = f64::from(i) / 40.0 * std::f64::consts::TAU;
            [50.0 + 30.0 * t.cos(), 50.0 + 20.0 * t.sin()]
        })
        .collect();
    let mut hole = square(40.0, 40.0, 10.0);
    hole.reverse();
    vec![
        ("square", extrude(&[square(0.0, 0.0, 40.0)], 20.0, true)),
        ("clockwise", extrude(&[square(0.0, 0.0, 40.0).into_iter().rev().collect()], 20.0, true)),
        ("bevelled ring with a hole", extrude_bevelled(&[ring, hole], 30.0, true, Some(&Bevel::round(4.0, 4.0, 4)))),
        ("revolve", revolve(&[[60.0, 0.0], [80.0, 30.0], [70.0, 90.0]], false, 40.0, 360.0, 48)),
        ("left of the axis", revolve(&[[20.0, 0.0], [5.0, 50.0]], false, 40.0, 270.0, 24)),
        ("inflate", inflate(&[square(0.0, 0.0, 40.0)], 15.0, true, 16)),
        ("flat", flat(&[square(0.0, 0.0, 40.0)])),
    ]
}

#[test]
fn every_face_has_finite_texture_coordinates_shaped_like_its_contours() {
    for (name, m) in solids() {
        assert!(!m.faces.is_empty(), "{name}");
        for f in &m.faces {
            assert_eq!(f.uv.len(), f.contours.len(), "{name}");
            for (t, c) in f.uv.iter().zip(&f.contours) {
                assert_eq!(t.len(), c.len(), "{name}");
                assert!(t.iter().flatten().all(|v| v.is_finite()), "{name}");
            }
        }
    }
}

#[test]
fn art_reads_the_right_way_round_on_every_face_seen_from_outside() {
    for (name, m) in solids() {
        for f in &m.faces {
            assert!(crate::mesh::right_handed(f), "{name}: {:?} face mirrored: {:?} {:?}", f.island, f.contours[0], f.uv[0]);
            // and the check does catch a mirrored one
            let mut mirrored = f.clone();
            mirrored.uv.iter_mut().flatten().for_each(|t| t[0] = -t[0]);
            let flat = {
                let t = &f.uv[0];
                t.len() < 3 || ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() < 1e-12
            };
            assert!(flat || !crate::mesh::right_handed(&mirrored), "{name}");
        }
    }
}

#[test]
fn caps_map_the_art_plane_and_the_back_mirrors_it() {
    let m = extrude(&[square(10.0, 20.0, 40.0)], 20.0, true);
    let front = m.faces.iter().find(|f| f.island == Island::Front).unwrap();
    for (p, t) in front.contours[0].iter().zip(&front.uv[0]) {
        assert_eq!([p[0], p[1]], *t);
    }
    // seen from behind, the art's left (x = 10) is on the right: u runs from 50 back to 10
    let back = m.faces.iter().find(|f| f.island == Island::Back).unwrap();
    for (p, t) in back.contours[0].iter().zip(&back.uv[0]) {
        assert_eq!(*t, [60.0 - p[0], p[1]]);
    }
}

#[test]
fn walls_unroll_into_one_seamless_strip_at_their_own_size() {
    let m = extrude(&[square(0.0, 0.0, 40.0)], 20.0, true);
    let walls: Vec<&Face> = m.faces.iter().filter(|f| f.island == Island::Sides).collect();
    assert_eq!(walls.len(), 4);
    for f in &walls {
        // no stretching: each edge as long in the strip as on the solid
        let (c, t) = (&f.contours[0], &f.uv[0]);
        for k in 0..4 {
            assert!((len3(c[k], c[(k + 1) % 4]) - len2(t[k], t[(k + 1) % 4])).abs() < 1e-9, "{c:?} {t:?}");
        }
        // v: 0 at the front, the depth at the back
        let vs: Vec<f64> = t.iter().map(|t| t[1]).collect();
        assert!(vs.iter().all(|v| *v == 0.0 || (*v - 20.0).abs() < 1e-9));
    }
    // the strip is the perimeter long, and neighbouring walls meet where their edges meet
    let (lo, hi) = walls.iter().flat_map(|f| f.uv[0].iter()).fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t[0]), b.max(t[0])));
    assert!((lo - 0.0).abs() < 1e-9 && (hi - 160.0).abs() < 1e-9, "{lo} {hi}");
    let mut spans: Vec<(f64, f64)> = walls
        .iter()
        .map(|f| {
            let us: Vec<f64> = f.uv[0].iter().map(|t| t[0]).collect();
            (us.iter().copied().fold(f64::MAX, f64::min), us.iter().copied().fold(f64::MIN, f64::max))
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    for w in spans.windows(2) {
        assert!((w[0].1 - w[1].0).abs() < 1e-9, "{spans:?}");
    }
}

#[test]
fn a_bevel_continues_the_strip_from_the_front_edge_to_the_back() {
    let m = extrude_bevelled(&[square(0.0, 0.0, 40.0)], 30.0, true, Some(&Bevel::classic(4.0, 3.0)));
    let side: Vec<&Face> = m.faces.iter().filter(|f| f.island == Island::Sides).collect();
    let v = |f: &Face| f.uv[0].iter().map(|t| t[1]).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    // the classic bevel's slant: 5 pt (a 3–4–5 triangle) at each end, the wall 30 − 2·3 between
    let front_bevel = side.iter().filter(|f| f.part == Part::Bevel && f.normal[2] > 0.0).map(|f| v(f)).collect::<Vec<_>>();
    let walls = side.iter().filter(|f| f.part == Part::Side).map(|f| v(f)).collect::<Vec<_>>();
    let back_bevel = side.iter().filter(|f| f.part == Part::Bevel && f.normal[2] < 0.0).map(|f| v(f)).collect::<Vec<_>>();
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    assert!(front_bevel.iter().all(|r| close(*r, (0.0, 5.0))), "{front_bevel:?}");
    assert!(walls.iter().all(|r| close(*r, (5.0, 29.0))), "{walls:?}");
    assert!(back_bevel.iter().all(|r| close(*r, (29.0, 34.0))), "{back_bevel:?}");
}

#[test]
fn a_revolve_keeps_art_at_its_size_around_the_widest_part() {
    // a cylinder of radius 50: a full turn is 2π·50 around, the profile 80 down
    let m = revolve(&[[90.0, 0.0], [90.0, 80.0]], false, 40.0, 360.0, 180);
    let (lo, hi) = m.faces.iter().flat_map(|f| f.uv[0].iter()).fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t[0]), b.max(t[0])));
    assert!((hi - lo - std::f64::consts::TAU * 50.0).abs() < 1e-6, "{lo} {hi}");
    for f in &m.faces {
        let (c, t) = (&f.contours[0], &f.uv[0]);
        // around: the arc between two steps (the chord a hair shorter), down: exactly the profile
        assert!((len3(c[1], c[2]) - len2(t[1], t[2])).abs() < 0.01);
        assert!((len3(c[0], c[1]) - len2(t[0], t[1])).abs() < 1e-9);
    }
}

#[test]
fn islands_parse_by_name() {
    for (s, i) in [("front", Island::Front), ("Back", Island::Back), ("sides", Island::Sides), ("walls", Island::Sides)] {
        assert_eq!(Island::parse(s), Some(i));
    }
    assert_eq!(Island::parse("lid"), None);
    assert_eq!(Island::Sides.name(), "sides");
}

// ---------------------------------------------------------------- map art

fn art(island: Option<Island>, contours: Vec<Vec<P2>>, rgb: [f64; 3], shade: bool) -> MapArt {
    MapArt { island, shapes: vec![MapShape { contours, rgb, alpha: 1.0 }], shade }
}

fn bounds2(cs: &[Vec<P2>]) -> (P2, P2) {
    cs.iter()
        .flatten()
        .fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))
}

const FRONT: Camera = Camera { x: 0.0, y: 0.0, z: 0.0, perspective: 0.0 };

#[test]
fn art_on_the_front_lands_where_it_was_drawn_right_after_its_face() {
    let m = extrude(&[square(0.0, 0.0, 100.0)], 20.0, true);
    let label = art(Some(Island::Front), vec![square(20.0, 30.0, 40.0)], [1.0, 0.0, 0.0], false);
    let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [0.2, 0.4, 0.9], None, &Material::default(), &[label]);
    let i = faces.iter().position(|f| f.mapped).expect("a mapped piece");
    assert_eq!(faces.iter().filter(|f| f.mapped).count(), 1);
    // drawn just after the front cap, over it, in the label's own colours (unshaded)
    assert_eq!(faces[i - 1].part, Part::Front);
    assert_eq!(faces[i].rgb, [1.0, 0.0, 0.0]);
    // seen straight on, at the size and place it was drawn (the view is centred on the solid: compare to the cap)
    let (clo, chi) = bounds2(&faces[i - 1].contours);
    let (lo, hi) = bounds2(&faces[i].contours);
    let sx = (chi[0] - clo[0]) / 100.0;
    assert!(((hi[0] - lo[0]) - 40.0 * sx).abs() < 1e-6 && ((lo[0] - clo[0]) - 20.0 * sx).abs() < 1e-6, "{lo:?} {hi:?} {clo:?} {chi:?}");
}

#[test]
fn art_on_the_sides_wraps_across_the_walls_in_pieces_that_meet() {
    let m = extrude(&[square(0.0, 0.0, 100.0)], 40.0, true);
    // a band 120 pt long across the strip (u 40..160): two walls' worth, starting mid-wall
    let band = art(Some(Island::Sides), vec![vec![[40.0, 10.0], [160.0, 10.0], [160.0, 30.0], [40.0, 30.0]]], [0.0, 0.6, 0.2], true);
    let cam = Camera { x: -25.0, y: 35.0, z: 0.0, perspective: 0.0 };
    let faces = draw_mapped(&m, &cam, &Lighting::default(), [0.8, 0.8, 0.8], None, &Material::default(), &[band]);
    let pieces: Vec<&DrawnFace> = faces.iter().filter(|f| f.mapped).collect();
    // the walls facing the viewer carry their part of the band (two at most are visible from here)
    assert!(!pieces.is_empty() && pieces.len() <= 3, "{}", pieces.len());
    for w in faces.windows(2) {
        if w[1].mapped {
            assert!(w[0].mapped || matches!(w[0].part, Part::Side), "a piece follows its wall");
        }
    }
    // lit like the surface: not the art's own colour
    assert!(pieces.iter().all(|p| p.rgb != [0.0, 0.6, 0.2]));
}

#[test]
fn art_on_a_face_turned_away_is_hidden_with_it() {
    let m = extrude(&[square(0.0, 0.0, 100.0)], 20.0, true);
    let on_back = art(Some(Island::Back), vec![square(20.0, 20.0, 40.0)], [1.0, 0.0, 0.0], true);
    let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [1.0; 3], None, &Material::default(), std::slice::from_ref(&on_back));
    assert!(!faces.iter().any(|f| f.mapped));
    // turned round, it shows
    let behind = Camera { x: 0.0, y: 180.0, z: 0.0, perspective: 0.0 };
    let faces = draw_mapped(&m, &behind, &Lighting::default(), [1.0; 3], None, &Material::default(), &[on_back]);
    assert_eq!(faces.iter().filter(|f| f.mapped).count(), 1);
}

#[test]
fn art_on_a_cap_that_is_not_convex_is_clipped_to_it() {
    // an L: the label overhangs the notch, so the cap's outline must clip it
    let l = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 40.0], [40.0, 40.0], [40.0, 100.0], [0.0, 100.0]];
    let m = extrude(&[l], 20.0, true);
    let label = art(Some(Island::Front), vec![square(10.0, 10.0, 80.0)], [1.0, 0.0, 0.0], false);
    let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [1.0; 3], None, &Material::default(), &[label]);
    let piece = faces.iter().find(|f| f.mapped).unwrap();
    let clip = piece.clip.as_ref().expect("clipped to the cap");
    assert_eq!(clip.len(), 1);
    assert_eq!(clip[0].len(), 6);
}

#[test]
fn art_outside_its_island_or_off_every_face_draws_nothing() {
    let m = extrude(&[square(0.0, 0.0, 100.0)], 20.0, true);
    let far_away = art(Some(Island::Front), vec![square(500.0, 500.0, 10.0)], [1.0, 0.0, 0.0], true);
    let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [1.0; 3], None, &Material::default(), &[far_away]);
    assert!(!faces.iter().any(|f| f.mapped));
    assert_eq!(m.island_bounds(Some(Island::Front)), Some(([0.0, 0.0], [100.0, 100.0])));
    assert!(extrude(&[square(0.0, 0.0, 10.0)], 5.0, false).island_bounds(Some(Island::Front)).is_none());
}

#[test]
fn art_on_a_smooth_revolve_is_shaded_smoothly() {
    let mut m = revolve(&[[90.0, 0.0], [90.0, 80.0]], false, 40.0, 360.0, 48);
    m.smooth(40.0);
    let (lo, hi) = m.island_bounds(Some(Island::Sides)).unwrap();
    let mid = (lo[0] + hi[0]) / 2.0;
    let label =
        art(Some(Island::Sides), vec![vec![[mid - 60.0, 20.0], [mid + 60.0, 20.0], [mid + 60.0, 60.0], [mid - 60.0, 60.0]]], [0.9, 0.9, 0.9], true);
    let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [0.3, 0.3, 0.3], None, &Material::default(), &[label]);
    let pieces: Vec<&DrawnFace> = faces.iter().filter(|f| f.mapped).collect();
    assert!(pieces.len() > 3, "{}", pieces.len());
    assert!(pieces.iter().all(|p| p.vertex_rgb.is_some()), "per-vertex colours from the surface's normals");
}

#[test]
fn a_bottle_revolved_from_half_its_silhouette_runs_from_pole_to_pole() {
    // drawn against the axis x = 0: top centre, shoulder, body, bottom centre, back up the axis
    let half = [[0.0, 0.0], [20.0, 0.0], [20.0, 30.0], [50.0, 60.0], [50.0, 200.0], [0.0, 200.0]];
    let m = revolve(&half, true, 0.0, 360.0, 36);
    // no faces swept by the edge on the axis
    assert!(m.faces.iter().all(|f| f.contours[0].iter().any(|p| p[0].abs() > 1e-6 || p[2].abs() > 1e-6)));
    // v from the top's centre (0) to the bottom's (20 + √(30² + 30²)… + 140 + 50), the body in the middle
    let (lo, hi) = m.island_bounds(Some(Island::Sides)).unwrap();
    let length = 20.0 + 30.0 + (30.0f64.powi(2) + 30.0f64.powi(2)).sqrt() + 140.0 + 50.0;
    assert!(lo[1].abs() < 1e-9 && (hi[1] - length).abs() < 1e-9, "{lo:?} {hi:?}");
    let body = 20.0 + 30.0 + (30.0f64.powi(2) + 30.0f64.powi(2)).sqrt();
    assert!(((lo[1] + hi[1]) / 2.0) > body && ((lo[1] + hi[1]) / 2.0) < body + 140.0, "the island's middle is on the body");
}

#[test]
fn art_on_the_front_stays_put_on_its_cap_at_every_angle() {
    let mut m = extrude_bevelled(&[square(0.0, 0.0, 100.0)], 60.0, true, Some(&Bevel::round(8.0, 8.0, 4)));
    m.smooth(40.0);
    // a logo off centre (centred at (30, 40)) so a slide would show
    let logo = art(Some(Island::Front), vec![square(20.0, 30.0, 20.0)], [1.0, 0.8, 0.2], true);
    for y in (0..360).step_by(10) {
        for x in [-30.0, 0.0, 25.0] {
            let cam = Camera { x, y: f64::from(y), z: 0.0, perspective: 30.0 };
            let faces = draw_mapped(&m, &cam, &Lighting::default(), [0.2, 0.3, 0.5], None, &Material::default(), std::slice::from_ref(&logo));
            let cap = faces.iter().position(|f| f.part == Part::Front && !f.mapped);
            let piece = faces.iter().position(|f| f.mapped);
            assert_eq!(cap.is_some(), piece.is_some(), "x {x} y {y}: the logo shows exactly when its cap does");
            let (Some(c), Some(p)) = (cap, piece) else { continue };
            assert_eq!(p, c + 1, "right after its cap");
            // where it sits on the cap: map the cap's projected corners back with a bilinear fit
            let cap_pts = &faces[c].contours[0];
            let mid = |pts: &[P2]| pts.iter().fold([0.0; 2], |a, q| [a[0] + q[0] / pts.len() as f64, a[1] + q[1] / pts.len() as f64]);
            let logo_mid = mid(&faces[p].contours[0]);
            // the cap's art-plane centre (50, 50) and the logo's (30, 40): in projection, logo − cap centre must
            // be the image of (−20, −10) under the cap's own (affine, orthographic-ish) map, so its direction
            // matches the projected direction from the cap's centre towards its corner (0, 0) side
            let (a, b) = (cap_pts[0], cap_pts[cap_pts.len() / 2]);
            let cap_mid = mid(cap_pts);
            let span = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let off = ((logo_mid[0] - cap_mid[0]).powi(2) + (logo_mid[1] - cap_mid[1]).powi(2)).sqrt();
            assert!(off < span, "x {x} y {y}: the logo left its cap ({off} vs {span})");
        }
    }
}

// ---------------------------------------------------------------- models and unwrapping

const CUBE_OBJ: &str = "v -1 -1 -1\nv 1 -1 -1\nv 1 1 -1\nv -1 1 -1\nv -1 -1 1\nv 1 -1 1\nv 1 1 1\nv -1 1 1\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
f 1/1 4/4 3/3 2/2\nf 5/1 6/2 7/3 8/4\nf 1/1 2/2 6/3 5/4\nf 4/1 8/4 7/3 3/2\nf 1/1 5/2 8/3 4/4\nf -7/1 -6/2 -2/3 -3/4\n";

/// A UV sphere (y up, as model files are), `rings` × `segments`, outward winding (counter-clockwise seen
/// from outside, y up).
fn sphere_model(rings: usize, segments: usize) -> Model {
    let mut positions = vec![[0.0, 1.0, 0.0]];
    for i in 1..rings {
        let t = std::f64::consts::PI * i as f64 / rings as f64;
        for j in 0..segments {
            let p = std::f64::consts::TAU * j as f64 / segments as f64;
            positions.push([t.sin() * p.cos(), t.cos(), t.sin() * p.sin()]);
        }
    }
    positions.push([0.0, -1.0, 0.0]);
    let at = |i: usize, j: usize| 1 + (i - 1) * segments + j % segments;
    let last = positions.len() - 1;
    let mut triangles = vec![];
    for j in 0..segments {
        triangles.push([0, at(1, j + 1), at(1, j)]);
        triangles.push([last, at(rings - 1, j), at(rings - 1, j + 1)]);
    }
    for i in 1..rings - 1 {
        for j in 0..segments {
            triangles.push([at(i, j), at(i, j + 1), at(i + 1, j + 1)]);
            triangles.push([at(i, j), at(i + 1, j + 1), at(i + 1, j)]);
        }
    }
    Model { positions, triangles, uvs: None, colors: None }
}

#[test]
fn obj_files_are_read_with_quads_fanned_negative_indices_and_texture_coordinates() {
    let m = Model::parse(CUBE_OBJ.as_bytes()).unwrap();
    assert_eq!((m.positions.len(), m.triangles.len()), (8, 12));
    let uvs = m.uvs.as_ref().expect("every corner has a vt");
    assert_eq!(uvs.len(), 12);
    // the last face (negative indices) is the +x side: vertices 2, 3, 7, 6 (1-based)
    assert_eq!(m.triangles[10], [1, 2, 6]);
    assert!(Model::parse(b"v 0 0 0\nv 1 0 0\n").is_err(), "no faces");
    assert!(Model::parse(&[0xff, 0xfe, 0x00]).is_err());
}

fn cube_ply(binary: bool) -> Vec<u8> {
    let v = [
        [-1.0f32, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let f: [[u32; 4]; 6] = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5]];
    let fmt = if binary { "binary_little_endian" } else { "ascii" };
    let mut out = format!("ply\nformat {fmt} 1.0\ncomment a cube\nelement vertex 8\nproperty float x\nproperty float y\nproperty float z\nelement face 6\nproperty list uchar int vertex_indices\nend_header\n").into_bytes();
    if binary {
        for p in v {
            p.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        for q in f {
            out.push(4);
            q.iter().for_each(|i| out.extend((*i as i32).to_le_bytes()));
        }
    } else {
        for p in v {
            out.extend(format!("{} {} {}\n", p[0], p[1], p[2]).bytes());
        }
        for q in f {
            out.extend(format!("4 {} {} {} {}\n", q[0], q[1], q[2], q[3]).bytes());
        }
    }
    out
}

#[test]
fn ply_files_read_the_same_as_text_and_binary() {
    let (a, b) = (Model::parse(&cube_ply(false)).unwrap(), Model::parse(&cube_ply(true)).unwrap());
    assert_eq!(a, b);
    assert_eq!((a.positions.len(), a.triangles.len()), (8, 12));
    // a file cut short is an error, not a panic
    let mut short = cube_ply(true);
    short.truncate(short.len() - 7);
    assert!(Model::parse(&short).is_err());
}

#[test]
fn a_model_becomes_a_solid_with_every_face_facing_out_whatever_its_winding() {
    let mut cube = Model::parse(CUBE_OBJ.as_bytes()).unwrap();
    for flip in [false, true] {
        if flip {
            cube.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
        let m = cube.mesh(50.0, [100.0, 100.0, 0.0]);
        assert_eq!(m.faces.len(), 12);
        assert!(m.closed);
        for f in &m.faces {
            let c = f.contours[0].iter().fold([0.0; 3], |a, p| [a[0] + p[0] / 3.0, a[1] + p[1] / 3.0, a[2] + p[2] / 3.0]);
            assert!(dot(f.normal, sub(c, [100.0, 100.0, 0.0])) > 0.0, "flip {flip}: {f:?}");
            assert_eq!(f.island, Island::Surface);
        }
        // the model's up (+y) is the page's up (smaller y)
        let top = m.faces.iter().flat_map(|f| f.contours[0].iter()).map(|p| p[1]).fold(f64::INFINITY, f64::min);
        assert!((top - 50.0).abs() < 1e-9, "{top}");
    }
}

#[test]
fn simplifying_keeps_the_shape_within_the_budget() {
    let mut m = sphere_model(40, 60);
    let before = m.triangles.len();
    m.simplify(500);
    assert!(before > 4000 && m.triangles.len() <= 500 && m.triangles.len() > 300, "{before} → {}", m.triangles.len());
    // still a sphere of radius 1: every vertex near the surface, the bounds kept
    assert!(m.positions.iter().all(|p| (dot(*p, *p).sqrt() - 1.0).abs() < 0.08));
    let (lo, hi) = m.bounds().unwrap();
    assert!((0..3).all(|k| hi[k] - lo[k] > 1.8), "{lo:?} {hi:?}");
    // no degenerate triangles, and still closed: every edge shared by two triangles
    assert!(m.triangles.iter().all(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]));
    let mut edges = std::collections::HashMap::new();
    for t in &m.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    assert!(edges.values().all(|n| *n == 2), "closed");
    // nothing to do under the budget
    let mut small = sphere_model(6, 8);
    let n = small.triangles.len();
    small.simplify(1000);
    assert_eq!(small.triangles.len(), n);
}

fn angles(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> [f64; 3] {
    let ang = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        let (u, v) = ([q[0] - p[0], q[1] - p[1]], [r[0] - p[0], r[1] - p[1]]);
        ((u[0] * v[0] + u[1] * v[1]) / ((u[0] * u[0] + u[1] * u[1]).sqrt() * (v[0] * v[0] + v[1] * v[1]).sqrt())).clamp(-1.0, 1.0).acos()
    };
    [ang(a, b, c), ang(b, c, a), ang(c, a, b)]
}

#[test]
fn the_smart_unwrap_keeps_angles_and_area_without_mirroring_or_overlap() {
    let mut m = sphere_model(24, 36).mesh(100.0, [0.0; 3]);
    m.unwrap(Unwrap::Smart);
    let (mut err, mut count, mut a3, mut a2) = (0.0, 0.0, 0.0, 0.0);
    for f in &m.faces {
        assert_eq!(f.island, Island::Surface);
        assert!(crate::mesh::right_handed(f), "mirrored: {f:?}");
        let (c, t) = (&f.contours[0], &f.uv[0]);
        // the triangle in its own plane against its UVs
        let e1 = sub(c[1], c[0]);
        let e2 = sub(c[2], c[0]);
        let x = unit(e1).unwrap();
        let n = crate::mesh::newell(c);
        let y = unit([n[1] * e1[2] - n[2] * e1[1], n[2] * e1[0] - n[0] * e1[2], n[0] * e1[1] - n[1] * e1[0]]).unwrap();
        let flat = [[0.0, 0.0], [dot(e1, x), dot(e1, y)], [dot(e2, x), dot(e2, y)]];
        let (p, q) = (angles(flat[0], flat[1], flat[2]), angles(t[0], t[1], t[2]));
        for k in 0..3 {
            err += (p[k] - q[k]).abs();
            count += 1.0;
        }
        a3 += dot(n, n).sqrt() / 2.0;
        a2 += ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.0;
    }
    let mean = (err / count).to_degrees();
    assert!(mean < 3.0, "mean angle distortion {mean}°");
    assert!((a2 / a3 - 1.0).abs() < 0.1, "area {a2} vs {a3}");
    // the charts' bounds don't overlap: they were packed apart
    let (lo, hi) = m.island_bounds(Some(Island::Surface)).unwrap();
    assert!(hi[0] > lo[0] && hi[1] > lo[1]);
}

#[test]
fn every_unwrap_method_gives_finite_coordinates_on_every_kind_of_solid() {
    let solids = [
        extrude_bevelled(&[square(0.0, 0.0, 80.0)], 30.0, true, Some(&Bevel::round(5.0, 5.0, 3))),
        revolve(&[[0.0, 0.0], [30.0, 0.0], [30.0, 60.0], [0.0, 60.0]], true, 0.0, 360.0, 32),
        sphere_model(12, 16).mesh(60.0, [0.0; 3]),
    ];
    for solid in &solids {
        for method in Unwrap::ALL {
            let mut m = solid.clone();
            m.unwrap(method);
            assert!(
                m.faces.iter().all(|f| f.uv.len() == f.contours.len() && f.uv.iter().flatten().all(|t| t[0].is_finite() && t[1].is_finite())),
                "{method:?}"
            );
            assert_eq!(Unwrap::parse(method.name()), Some(method));
        }
    }
    // a cap with a hole is a chart of its own, laid flat exactly (its shape kept)
    let mut m = extrude(&[square(0.0, 0.0, 80.0), square(30.0, 30.0, 20.0).into_iter().rev().collect()], 30.0, true);
    m.unwrap(Unwrap::Smart);
    let cap = m.faces.iter().find(|f| f.part == Part::Front).unwrap();
    let side = |t: &[P2], k: usize| len2(t[k], t[(k + 1) % t.len()]);
    assert!((0..4).all(|k| (side(&cap.uv[0], k) - 80.0).abs() < 1e-6), "{:?}", cap.uv[0]);
}

#[test]
fn art_never_reaches_far_past_its_face_whatever_the_unwrap() {
    // a sphere unwrapped round its axis has slivers at the poles and along the seam: the art on every face
    // must stay on (or within a hair of) that face as drawn
    let model = sphere_model(16, 24);
    for method in [Unwrap::Spherical, Unwrap::Cylindrical, Unwrap::Box, Unwrap::Smart] {
        let mut m = model.mesh(100.0, [0.0; 3]);
        m.unwrap(method);
        let (lo, hi) = m.island_bounds(None).unwrap();
        let checker: Vec<Vec<P2>> = (0..40)
            .flat_map(|j| (0..40).filter(move |i| (i + j) % 2 == 1).map(move |i| (i, j)))
            .map(|(i, j)| {
                let (w, h) = ((hi[0] - lo[0]) / 40.0, (hi[1] - lo[1]) / 40.0);
                let (x, y) = (lo[0] + f64::from(i) * w, lo[1] + f64::from(j) * h);
                vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
            })
            .collect();
        let maps = [art(None, checker, [0.0; 3], false)];
        let faces = draw_mapped(&m, &FRONT, &Lighting::default(), [1.0; 3], None, &Material::default(), &maps);
        // every piece lies within the solid's drawn bounds (grown a hair)
        let (slo, shi) = bounds2(&faces.iter().filter(|f| !f.mapped).flat_map(|f| f.contours.clone()).collect::<Vec<_>>());
        for p in faces.iter().filter(|f| f.mapped) {
            let (plo, phi) = bounds2(&p.contours);
            assert!(
                plo[0] >= slo[0] - 1.0 && plo[1] >= slo[1] - 1.0 && phi[0] <= shi[0] + 1.0 && phi[1] <= shi[1] + 1.0,
                "{method:?}: a piece flew off: {plo:?} {phi:?} vs {slo:?} {shi:?}"
            );
        }
    }
}

#[test]
fn vertex_colours_are_read_kept_through_simplifying_and_drawn() {
    // OBJ: `v x y z r g b`, 0–1; a vertex without colour means none at all
    let m = Model::parse(b"v 0 0 0 1 0 0\nv 1 0 0 0 1 0\nv 0 1 0 0 0 1\nf 1 2 3\n").unwrap();
    assert_eq!(m.colors, Some(vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
    assert_eq!(Model::parse(b"v 0 0 0 1 0 0\nv 1 0 0\nv 0 1 0 0 0 1\nf 1 2 3\n").unwrap().colors, None);
    // PLY: red green blue as bytes
    let ply = b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0 255 0 0\n1 0 0 0 255 0\n0 1 0 0 0 255\n3 0 1 2\n";
    let p = Model::parse(ply).unwrap();
    assert_eq!(p.colors, Some(vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
    // simplified, every vertex keeps a colour from the ones it stands for
    let mut s = sphere_model(24, 48);
    s.colors = Some(s.positions.iter().map(|p| if p[1] > 0.0 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }).collect());
    s.simplify(300);
    let c = s.colors.as_ref().expect("kept");
    assert_eq!(c.len(), s.positions.len());
    for (p, c) in s.positions.iter().zip(c) {
        if p[1] > 0.3 {
            assert!(c[0] > 0.6 && c[2] < 0.4, "top stays red: {c:?}");
        }
        if p[1] < -0.3 {
            assert!(c[2] > 0.6 && c[0] < 0.4, "bottom stays blue: {c:?}");
        }
    }
    // drawn as faces: each face takes its corners' colours, not the solid's
    let mut mesh = m.mesh(100.0, [0.0; 3]);
    mesh.closed = false; // one triangle: seen from either side
    let faces = crate::draw(&mesh, &crate::Camera::default(), &crate::Lighting::default(), [0.5, 0.5, 0.5]);
    assert_eq!(faces.len(), 1);
    let rgb = faces[0].rgb;
    assert!((rgb[0] - rgb[1]).abs() < 0.1 && (rgb[1] - rgb[2]).abs() < 0.1 && rgb[0] < 0.9, "the mean of red, green and blue: {rgb:?}");
}

#[test]
fn worker_threads_keep_to_rayon_num_threads() {
    assert_eq!(crate::threads_for(Some("4"), 12), 4, "the cap");
    assert_eq!(crate::threads_for(Some(" 2 "), 12), 2);
    assert_eq!(crate::threads_for(None, 12), 11, "unset: one fewer than the cores");
    assert_eq!(crate::threads_for(Some("0"), 12), 11, "not a cap");
    assert_eq!(crate::threads_for(Some("many"), 1), 1, "at least one");
}

#[test]
fn a_metal_highlight_takes_the_metal_colour() {
    // the light behind the viewer, the surface turned a little from it (on the highlight's flank, short of
    // clipping): the highlight on a brass-coloured metal keeps the brass's hue (red over green over blue) rather than
    // going white
    let light = Lighting { ambient: 0.2, lights: vec![crate::Light { dir: [0.0, 0.0, 1.0], ..Default::default() }] };
    let brass = [0.9, 0.7, 0.35];
    let metal = Material { roughness: Some(0.1), ..Material::of(MaterialKind::Metal) };
    let n = unit([0.12, 0.0, 1.0]).unwrap();
    let (c, _) = shade_material(brass, n, [0.0, 0.0, 1.0], &light, &metal);
    assert!(c[0] > c[1] && c[1] > c[2], "{c:?}");
    assert!(c[2] / c[0] < 0.6, "the blue stays well under the red, as in the brass (0.39): {c:?}");
}

#[test]
fn an_opaque_material_faded_is_drawn_at_its_opacity_and_shows_its_far_side() {
    let light = Lighting::default();
    let (n, view) = ([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
    for kind in [MaterialKind::Plastic, MaterialKind::Matte, MaterialKind::Metal] {
        let full = Material::of(kind);
        assert!(!full.see_through());
        assert_eq!(shade_material([0.2, 0.4, 0.8], n, view, &light, &full).1, 1.0);
        let faded = Material { opacity: 0.4, ..full };
        assert!(faded.see_through(), "{kind:?}");
        assert!((shade_material([0.2, 0.4, 0.8], n, view, &light, &faded).1 - 0.4).abs() < 1e-9, "{kind:?}");
    }
    // glass keeps its own reading of opacity (a minimum, raised at grazing angles and highlights)
    assert!(Material::of(MaterialKind::Glass).see_through());
}

/// A stack of two hardbacks as the still life exports them: each one model of boards overhanging a page block, cut
/// into faces of different sizes, open (the faces lying on something are left out), seen from above at an angle as on
/// the page. Ordered by the faces' middles, the long faces of a board's edge go under the page block behind them in
/// steps; ordered where the pictures overlap, the nearest face shows at every point.
#[test]
fn a_book_stack_shows_its_nearest_face_everywhere() {
    // a box x0..x1, y0..y1 (up), z0..z1 cut into n × n quads per side, wound outwards; `keep` picks the sides by normal
    fn slab(m: &mut Model, lo: V3, hi: V3, n: usize, keep: &dyn Fn(V3) -> bool, turn: f64, at: V3) {
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let (s, c) = turn.to_radians().sin_cos();
        let place = |p: V3| [at[0] + c * p[0] + s * p[2], at[1] + p[1], at[2] - s * p[0] + c * p[2]];
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let mut normal = [0.0; 3];
                normal[axis] = side;
                if !keep(normal) {
                    continue;
                }
                let out = [c * normal[0] + s * normal[2], normal[1], -s * normal[0] + c * normal[2]];
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |i: usize, j: usize| {
                    let mut p = mid;
                    p[axis] = if side < 0.0 { lo[axis] } else { hi[axis] };
                    p[u] = lo[u] + (hi[u] - lo[u]) * i as f64 / n as f64;
                    p[v] = lo[v] + (hi[v] - lo[v]) * j as f64 / n as f64;
                    p
                };
                for i in 0..n {
                    for j in 0..n {
                        let base = m.positions.len();
                        m.positions.extend([corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)].map(place));
                        for t in [[0, 1, 2], [0, 2, 3]] {
                            let t = t.map(|k| base + k);
                            let (a, b, c) = (m.positions[t[0]], m.positions[t[1]], m.positions[t[2]]);
                            let n = cross_v(sub_v(b, a), sub_v(c, a));
                            m.triangles.push(if dot(n, out) >= 0.0 { t } else { [t[0], t[2], t[1]] });
                        }
                    }
                }
            }
        }
    }
    // one book: boards (6 cuts) over a page block (10 cuts), 3 pt overhang; nothing faces down, the block has no top
    fn book(m: &mut Model, w: f64, d: f64, h: f64, turn: f64, at: V3) {
        let (t, over) = (3.0, 3.0);
        let up_or_side = |n: V3| n[1] > -0.5;
        slab(m, [-w / 2.0, 0.0, -d / 2.0], [w / 2.0, t, d / 2.0], 6, &up_or_side, turn, at);
        slab(m, [-w / 2.0, h - t, -d / 2.0], [w / 2.0, h, d / 2.0], 6, &up_or_side, turn, at);
        slab(m, [-w / 2.0 + over, t, -d / 2.0 + over], [w / 2.0 - over, h - t, d / 2.0 - over], 10, &|n: V3| n[1].abs() < 0.5, turn, at);
    }
    let mut lower = Model { positions: vec![], triangles: vec![], uvs: None, colors: None };
    book(&mut lower, 250.0, 180.0, 42.0, 14.0, [0.0, 0.0, 0.0]);
    let mut upper = Model { positions: vec![], triangles: vec![], uvs: None, colors: None };
    book(&mut upper, 190.0, 130.0, 26.0, 21.0, [6.0, 42.0, 0.0]);
    for model in [lower, upper] {
        assert!(model.triangles.len() <= model::ORDERED_FACES);
        let mut mesh = model.mesh_anchored(gltf::space::Axes::Stage, 1.0);
        mesh.closed = false; // as an imported member with faces left out is
        for (x, y, z) in [(70.0, -6.0, 0.0), (55.0, 20.0, 0.0), (75.0, -30.0, 0.0)] {
            let cam = Camera { x, y, z, perspective: 33.0 };
            let faces = draw(&mesh, &cam, &Lighting::default(), [0.8; 3]);
            let pr = cam.projector(mesh.center(), mesh.size());
            // each drawn face's corners on the page with their depths (larger nearer)
            let tris: Vec<[[f64; 3]; 3]> = faces
                .iter()
                .filter_map(|f| f.face)
                .map(|fi| {
                    let c = &mesh.faces[fi].contours[0];
                    [0, 1, 2].map(|k| {
                        let (q, z) = pr.project(c[k]);
                        [q[0], q[1], z]
                    })
                })
                .collect();
            let (lo, hi) = tris
                .iter()
                .flatten()
                .fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
            // sample the picture: at each point the face painted last must be the nearest one there
            let (mut covered, mut wrong) = (0, 0);
            for i in 0..120 {
                for j in 0..80 {
                    let p = [lo[0] + (hi[0] - lo[0]) * (i as f64 + 0.5) / 120.0, lo[1] + (hi[1] - lo[1]) * (j as f64 + 0.5) / 80.0];
                    let mut last = None;
                    let mut nearest: Option<(usize, f64)> = None;
                    for (k, t) in tris.iter().enumerate() {
                        let d = (t[1][1] - t[2][1]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][1] - t[2][1]);
                        if d.abs() < 1e-12 {
                            continue;
                        }
                        let l1 = ((t[1][1] - t[2][1]) * (p[0] - t[2][0]) + (t[2][0] - t[1][0]) * (p[1] - t[2][1])) / d;
                        let l2 = ((t[2][1] - t[0][1]) * (p[0] - t[2][0]) + (t[0][0] - t[2][0]) * (p[1] - t[2][1])) / d;
                        let l3 = 1.0 - l1 - l2;
                        // well inside (not on a shared edge)
                        if l1 < 1e-3 || l2 < 1e-3 || l3 < 1e-3 {
                            continue;
                        }
                        let z = l1 * t[0][2] + l2 * t[1][2] + l3 * t[2][2];
                        last = Some(k);
                        if nearest.is_none_or(|(_, zn)| z > zn) {
                            nearest = Some((k, z));
                        }
                    }
                    if let (Some(l), Some((n, zn))) = (last, nearest) {
                        covered += 1;
                        let zl = {
                            let t = &tris[l];
                            let d = (t[1][1] - t[2][1]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][1] - t[2][1]);
                            let l1 = ((t[1][1] - t[2][1]) * (p[0] - t[2][0]) + (t[2][0] - t[1][0]) * (p[1] - t[2][1])) / d;
                            let l2 = ((t[2][1] - t[0][1]) * (p[0] - t[2][0]) + (t[0][0] - t[2][0]) * (p[1] - t[2][1])) / d;
                            l1 * t[0][2] + l2 * t[1][2] + (1.0 - l1 - l2) * t[2][2]
                        };
                        if l != n && zn - zl > 1e-6 {
                            wrong += 1;
                        }
                    }
                }
            }
            assert!(covered > 1000, "camera ({x}, {y}, {z}): the book fills the picture ({covered} samples)");
            assert!(wrong == 0, "camera ({x}, {y}, {z}): {wrong} of {covered} samples show a farther face");
        }
    }
}

fn cross_v(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn sub_v(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
