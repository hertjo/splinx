use super::*;

fn s(x: &str) -> String {
    x.to_string()
}

fn pnt(id: &str, x: f64, y: f64) -> Def {
    Def { id: s(id), kind: Kind::Point { x, y } }
}

fn def(id: &str, kind: Kind<String>) -> Def {
    Def { id: s(id), kind }
}

fn get<'a>(c: &Construction, v: &'a [Val], id: &str) -> &'a Val {
    &v[c.index(id).unwrap()]
}

fn close(a: P, b: [f64; 2], tol: f64) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol
}

/// The figure of `ref_construct.py`: the same objects as `splinx.math.construct`.
fn reference() -> Vec<Def> {
    use Kind::*;
    vec![
        pnt("A", -2.0, 0.3),
        pnt("B", 2.5, -0.4),
        pnt("C", 0.7, 2.9),
        def("c1", Circle { center: s("A"), through: s("B") }),
        def("c2", Circle { center: s("B"), through: s("A") }),
        def("X0", Intersect { a: s("c1"), b: s("c2"), which: 0 }),
        def("X1", Intersect { a: s("c1"), b: s("c2"), which: 1 }),
        def("ab", Line(s("A"), s("B"), Extent::Line)),
        def("bc", Line(s("B"), s("C"), Extent::Segment)),
        def("F", Foot(s("C"), s("ab"))),
        def("M", Midpoint(s("A"), s("C"))),
        def("cc", Circumcircle(s("A"), s("B"), s("C"))),
        def("O", Circumcenter(s("A"), s("B"), s("C"))),
        def("H", Orthocenter(s("A"), s("B"), s("C"))),
        def("G", Centroid(s("A"), s("B"), s("C"))),
        def("L0", Intersect { a: s("ab"), b: s("cc"), which: 0 }),
        def("L1", Intersect { a: s("ab"), b: s("cc"), which: 1 }),
        def("per", Perpendicular { line: s("ab"), through: s("C") }),
        def("par", Parallel { line: s("ab"), through: s("C") }),
        def("bis", Bisector(s("A"), s("B"))),
        def("ab2", AngleBisector(s("A"), s("C"), s("B"))),
        def("K", Intersect { a: s("bis"), b: s("per"), which: 0 }),
        def("P", On { of: s("cc"), t: 0.8 }),
        def("Q", On { of: s("bc"), t: 0.25 }),
        def("ang", Angle(s("A"), s("C"), s("B"))),
        def("cr", CircleR { center: s("C"), r: 1.3 }),
        def("Y0", Intersect { a: s("cr"), b: s("bc"), which: 0 }),
        def("Y1", Intersect { a: s("cr"), b: s("bc"), which: 1 }),
    ]
}

#[test]
fn points_land_where_the_python_construction_puts_them() {
    let c = Construction::build(&reference()).unwrap();
    let v = c.eval();
    // printed by splinx.math.construct (numpy)
    let want: [(&str, Option<[f64; 2]>); 14] = [
        ("X0", Some([0.856217782649107, 3.847114317029974])),
        ("X1", Some([-0.356217782649107, -3.947114317029974])),
        ("F", Some([0.24132111861137906, -0.04864995178399234])),
        ("M", Some([-0.65, 1.5999999999999999])),
        ("O", Some([0.34580573951434884, 0.5658940397350993])),
        ("H", Some([0.5083885209713023, 1.6682119205298012])),
        ("G", Some([0.39999999999999997, 0.9333333333333332])),
        ("L0", Some([-2.0000000000000004, 0.30000000000000004])),
        ("L1", Some([2.500000000000001, -0.4000000000000001])),
        ("K", None),
        ("P", Some([1.9906097624134387, 2.2594476805035524])),
        ("Q", Some([2.05, 0.42499999999999993])),
        ("Y0", Some([1.3225077698847452, 1.7587357552113003])),
        ("Y1", Some([0.07749223011525475, 4.041264244788699])),
    ];
    for (id, w) in want {
        let got = get(&c, &v, id).point();
        match w {
            Some(w) => assert!(got.is_some_and(|g| close(g, w, 1e-12)), "{id}: {got:?} vs {w:?}"),
            None => assert!(got.is_none(), "{id} should be undefined (parallel lines): {got:?}"),
        }
    }
    let Val::Circle { c: o, r, .. } = get(&c, &v, "cc") else { panic!() };
    assert!(close(*o, [0.34580573951434884, 0.5658940397350993], 1e-12) && (r - 2.360827017785317).abs() < 1e-12);
    assert!((get(&c, &v, "ang").number().unwrap() - 74.6913838526259).abs() < 1e-11);
    let Val::Line { p, q, extent: Extent::Ray } = get(&c, &v, "ab2") else { panic!() };
    assert!(close(*p, [0.7, 2.9], 1e-12) && close(*q, [0.45853191718909214, 1.3284627400197446], 1e-12));
}

/// Two unit circles about A = (0, 0) and B = (x, 0), with B dragged from 0.2 to 2.6 and back: the first
/// intersection stays above the axis (left of A → B), moves continuously, meets the second at the tangency (x = 2)
/// and is undefined past it; it never swaps with the second branch.
#[test]
fn intersection_branches_stay_put_while_dragging_across_tangency() {
    use Kind::*;
    let mut c = Construction::build(&[
        pnt("A", 0.0, 0.0),
        pnt("B", 0.2, 0.0),
        pnt("R", 1.0, 0.0),
        def("ca", Circle { center: s("A"), through: s("R") }),
        def("cb", CircleR { center: s("B"), r: 1.0 }),
        def("X", Intersect { a: s("ca"), b: s("cb"), which: 0 }),
        def("Y", Intersect { a: s("ca"), b: s("cb"), which: 1 }),
    ])
    .unwrap();
    let b = c.index("B").unwrap();
    let (x, y) = (c.index("X").unwrap(), c.index("Y").unwrap());
    let mut last: Option<P> = None;
    let steps = 2400;
    for k in 0..=2 * steps {
        let u = if k <= steps { k } else { 2 * steps - k };
        let bx = 0.2 + 2.4 * u as f64 / steps as f64;
        c.set(b, Param::X, bx);
        let v = c.eval();
        match (v[x].point(), v[y].point()) {
            (Some(p), Some(q)) => {
                assert!(bx <= 2.0 + 1e-9, "defined past tangency at {bx}");
                assert!(p[1] >= 0.0 && q[1] <= 0.0, "branches swapped at {bx}: {p:?} {q:?}");
                if let Some(l) = last {
                    assert!((p[0] - l[0]).hypot(p[1] - l[1]) < 0.1, "a jump at {bx}");
                }
                last = Some(p);
            }
            (None, None) => {
                assert!(bx > 2.0 - 1e-9, "undefined before tangency at {bx}");
                last = None;
            }
            other => panic!("one branch without the other at {bx}: {other:?}"),
        }
    }
    // exactly tangent, and a hair past it through rounding: one double point, not a flicker to nothing
    for bx in [2.0, 2.0 + 1e-13, 2.0 - 1e-13] {
        c.set(b, Param::X, bx);
        let v = c.eval();
        assert!(close(v[x].point().unwrap(), [1.0, 0.0], 1e-6) && close(v[y].point().unwrap(), [1.0, 0.0], 1e-6), "{bx}");
    }
}

#[test]
fn lines_and_circles_meet_in_the_lines_direction_and_touch_once() {
    use Kind::*;
    let mut defs = vec![
        pnt("O", 0.0, 0.0),
        pnt("A", -3.0, 1.0),
        pnt("B", 3.0, 1.0),
        def("c", CircleR { center: s("O"), r: 1.0 }),
        def("l", Line(s("A"), s("B"), Extent::Segment)),
        def("T0", Intersect { a: s("l"), b: s("c"), which: 0 }),
        def("T1", Intersect { a: s("c"), b: s("l"), which: 1 }),
    ];
    let c = Construction::build(&defs).unwrap();
    let v = c.eval();
    assert!(close(get(&c, &v, "T0").point().unwrap(), [0.0, 1.0], 1e-6), "tangent line: one double point");
    assert!(close(get(&c, &v, "T1").point().unwrap(), [0.0, 1.0], 1e-6));
    // lower the line: two points, the first in the line's direction (from A towards B)
    defs[1] = pnt("A", -3.0, 0.5);
    defs[2] = pnt("B", 3.0, 0.5);
    let c = Construction::build(&defs).unwrap();
    let v = c.eval();
    assert!(get(&c, &v, "T0").point().unwrap()[0] < 0.0 && get(&c, &v, "T1").point().unwrap()[0] > 0.0);
    // parallel lines never meet; a line through a circle's centre does
    let c = Construction::build(&[
        pnt("A", 0.0, 0.0),
        pnt("B", 1.0, 1.0),
        pnt("C", 0.0, 1.0),
        def("l", Line(s("A"), s("B"), Extent::Line)),
        def("m", Parallel { line: s("l"), through: s("C") }),
        def("X", Intersect { a: s("l"), b: s("m"), which: 0 }),
    ])
    .unwrap();
    assert!(c.eval()[c.index("X").unwrap()].is_none());
}

#[test]
fn tangents_touch_and_reflections_rotations_translations_move_everything() {
    use Kind::*;
    let c = Construction::build(&[
        pnt("O", 1.0, 2.0),
        pnt("R", 3.0, 2.0),
        pnt("P", 6.0, 3.0),
        def("c", Circle { center: s("O"), through: s("R") }),
        def("t0", Tangent { circle: s("c"), from: s("P"), which: 0 }),
        def("t1", Tangent { circle: s("c"), from: s("P"), which: 1 }),
        def("T0", Intersect { a: s("t0"), b: s("c"), which: 0 }),
        def("Q", Tangent { circle: s("c"), from: s("R"), which: 0 }),
        pnt("M1", 0.0, 0.0),
        pnt("M2", 1.0, 1.0),
        def("m", Line(s("M1"), s("M2"), Extent::Line)),
        def("Pr", Reflect { obj: s("P"), mirror: s("m") }),
        def("cr", Reflect { obj: s("c"), mirror: s("m") }),
        def("Ph", Reflect { obj: s("P"), mirror: s("O") }),
        def("Prot", Rotate { obj: s("P"), center: s("O"), angle: 90.0 }),
        def("ctr", Translate { obj: s("c"), from: s("M1"), to: s("M2"), t: 0.5 }),
    ])
    .unwrap();
    let v = c.eval();
    for id in ["t0", "t1"] {
        let Val::Line { p, q, .. } = get(&c, &v, id) else { panic!("{id}") };
        // the centre is r away from the tangent line
        let d = cross(sub(*q, *p), sub([1.0, 2.0], *p)).abs() / norm(sub(*q, *p));
        assert!((d - 2.0).abs() < 1e-12, "{id}: {d}");
    }
    // the tangent meets the circle once, at its touching point
    let Val::Line { q: touch, .. } = get(&c, &v, "t0") else { panic!() };
    assert!(close(get(&c, &v, "T0").point().unwrap(), *touch, 1e-6));
    // the two touching points: the first counter-clockwise of the centre's direction
    let Val::Line { q: t1, .. } = get(&c, &v, "t1") else { panic!() };
    assert!(cross(sub([6.0, 3.0], [1.0, 2.0]), sub(*touch, [1.0, 2.0])) > 0.0 && cross(sub([6.0, 3.0], [1.0, 2.0]), sub(*t1, [1.0, 2.0])) < 0.0);
    // from a point on the circle: the tangent there, perpendicular to the radius
    let Val::Line { p, q, .. } = get(&c, &v, "Q") else { panic!() };
    assert!(close(*p, [3.0, 2.0], 1e-12) && (q[0] - 3.0).abs() < 1e-12);
    assert!(close(get(&c, &v, "Pr").point().unwrap(), [3.0, 6.0], 1e-12));
    let Val::Circle { c: rc, r, .. } = get(&c, &v, "cr") else { panic!() };
    assert!(close(*rc, [2.0, 1.0], 1e-12) && (r - 2.0).abs() < 1e-12);
    assert!(close(get(&c, &v, "Ph").point().unwrap(), [-4.0, 1.0], 1e-12));
    assert!(close(get(&c, &v, "Prot").point().unwrap(), [0.0, 7.0], 1e-12));
    let Val::Circle { c: tc, .. } = get(&c, &v, "ctr") else { panic!() };
    assert!(close(*tc, [1.5, 2.5], 1e-12));
    // a point inside the circle has no tangent
    let c = Construction::build(&[
        pnt("O", 0.0, 0.0),
        def("c", CircleR { center: s("O"), r: 1.0 }),
        pnt("P", 0.2, 0.1),
        def("t", Tangent { circle: s("c"), from: s("P"), which: 0 }),
    ])
    .unwrap();
    assert!(c.eval()[3].is_none());
}

/// A triangle's angles add up to 180°, Thales' angle is 90°, and the inscribed angle is half the central one, for
/// any position of the free points: measures are worked out from coordinates, not from drawn paths.
#[test]
fn measures_are_exact_for_any_position() {
    use Kind::*;
    let mut seed = 7u64;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 11) as f64 / (1u64 << 53) as f64) * 8.0 - 4.0
    };
    for _ in 0..500 {
        let defs = vec![
            pnt("A", rnd(), rnd()),
            pnt("B", rnd(), rnd()),
            pnt("C", rnd(), rnd()),
            def("a", Angle(s("B"), s("A"), s("C"))),
            def("b", Angle(s("C"), s("B"), s("A"))),
            def("g", Angle(s("A"), s("C"), s("B"))),
            def("sum", Calc { program: Program::compile("a + b + g").unwrap(), args: vec![s("a"), s("b"), s("g")] }),
            def("O", Midpoint(s("A"), s("B"))),
            def("circ", Circle { center: s("O"), through: s("A") }),
            def("P", On { of: s("circ"), t: rnd() }),
            def("thales", Angle(s("A"), s("P"), s("B"))),
            def("tri", Polygon(vec![s("A"), s("B"), s("C")])),
            def("area", Area(s("tri"))),
            def("ab", Length(s("A"), Some(s("B")))),
            def("cc", Circumcircle(s("A"), s("B"), s("C"))),
            def("K", Circumcenter(s("A"), s("B"), s("C"))),
            def("central", Angle(s("A"), s("K"), s("B"))),
        ];
        let c = Construction::build(&defs).unwrap();
        let v = c.eval();
        let n = |id: &str| get(&c, &v, id).number();
        let (Some(sum), Some(area)) = (n("sum"), n("area")) else { continue };
        if area < 1e-3 {
            continue;
        }
        assert!((sum - 180.0).abs() < 1e-11, "{sum}");
        if let Some(t) = n("thales") {
            assert!((t - 90.0).abs() < 1e-9, "{t}");
        }
        // the inscribed angle at C on arc AB: half the central angle (or 180° less half, on the other side)
        let (g, central) = (n("g").unwrap(), n("central").unwrap());
        assert!((g - central / 2.0).abs() < 1e-9 || (g - (180.0 - central / 2.0)).abs() < 1e-9, "{g} {central}");
    }
}

#[test]
fn a_locus_follows_its_driver_and_a_trace_grows_behind_it() {
    use Kind::*;
    let mut defs = vec![
        pnt("O", 0.0, 0.0),
        def("c", CircleR { center: s("O"), r: 2.0 }),
        def("P", On { of: s("c"), t: 1.0 }),
        pnt("Q", 4.0, 0.0),
        def("M", Midpoint(s("P"), s("Q"))),
        def("loc", Locus { point: s("M"), driver: s("P"), param: Param::T, from: 0.0, to: std::f64::consts::TAU, n: 200, trace: false }),
    ];
    let c = Construction::build(&defs).unwrap();
    let v = c.eval();
    let Val::Curve(runs) = get(&c, &v, "loc") else { panic!() };
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].len(), 200);
    // the midpoint of P and Q runs round the circle of radius 1 about (2, 0)
    assert!(runs[0].iter().all(|p| ((p[0] - 2.0).hypot(p[1]) - 1.0).abs() < 1e-12));
    // a trace stops at the driver's value now
    defs[5] = def("loc", Locus { point: s("M"), driver: s("P"), param: Param::T, from: 0.0, to: std::f64::consts::TAU, n: 200, trace: true });
    let mut c = Construction::build(&defs).unwrap();
    let Val::Curve(runs) = c.eval()[c.index("loc").unwrap()].clone() else { panic!() };
    let last = *runs[0].last().unwrap();
    let m = c.eval()[c.index("M").unwrap()].point().unwrap();
    assert!(close(last, m, 1e-12), "ends where the point is now");
    assert!(runs[0].len() < 40);
    c.set(c.index("P").unwrap(), Param::T, 0.0);
    let Val::Curve(runs) = c.eval()[c.index("loc").unwrap()].clone() else { panic!() };
    assert!(runs.is_empty(), "nothing traced yet");
    // the driver's own value is left as it was
    assert!(close(c.eval()[c.index("P").unwrap()].point().unwrap(), [2.0, 0.0], 1e-12));
}

#[test]
fn a_locus_breaks_where_its_point_is_undefined() {
    use Kind::*;
    // the intersection of a fixed unit circle with the circle about X through the origin exists for |X| ≤ 2
    let c = Construction::build(&[
        pnt("O", 0.0, 0.0),
        def("c", CircleR { center: s("O"), r: 1.0 }),
        pnt("X", -3.0, 0.0),
        def("d", Circle { center: s("X"), through: s("O") }),
        def("Y", Intersect { a: s("c"), b: s("d"), which: 0 }),
        def("loc", Locus { point: s("Y"), driver: s("X"), param: Param::X, from: -3.0, to: 3.0, n: 601, trace: false }),
    ])
    .unwrap();
    let Val::Curve(runs) = c.eval()[5].clone() else { panic!() };
    assert_eq!(runs.len(), 2, "one run each side of the gap about 0");
}

#[test]
fn bad_constructions_are_refused_with_the_reason() {
    use Kind::*;
    let e = Construction::build(&[pnt("A", 0.0, 0.0), def("m", Midpoint(s("A"), s("Z")))]).unwrap_err();
    assert_eq!(e.id, "m");
    assert!(e.message.contains("\"Z\""), "{e}");
    let e = Construction::build(&[def("a", Midpoint(s("b"), s("b"))), def("b", Midpoint(s("a"), s("a")))]).unwrap_err();
    assert!(e.message.contains("cycle"), "{e}");
    let e = Construction::build(&[pnt("A", 0.0, 0.0), pnt("A", 1.0, 0.0)]).unwrap_err();
    assert!(e.message.contains("two objects"), "{e}");
    let e = Construction::build(&[pnt("A", 0.0, 0.0), pnt("B", 1.0, 0.0), def("f", Foot(s("A"), s("B")))]).unwrap_err();
    assert!(e.to_string().contains("foot can't be built from a point"), "{e}");
    let e = Construction::build(&[pnt("A", 0.0, 0.0), pnt("B", 1.0, 0.0), def("p", Polygon(vec![s("A"), s("B")]))]).unwrap_err();
    assert!(e.message.contains("3 to"), "{e}");
    let e = Construction::build(&[
        pnt("A", 0.0, 0.0),
        pnt("B", 1.0, 0.0),
        def("M", Midpoint(s("A"), s("B"))),
        def("l", Locus { point: s("B"), driver: s("M"), param: Param::X, from: 0.0, to: 1.0, n: 10, trace: false }),
    ])
    .unwrap_err();
    assert!(e.message.contains("locus"), "{e}");
    // definitions may come in any order
    let c = Construction::build(&[def("M", Midpoint(s("A"), s("B"))), pnt("B", 2.0, 0.0), pnt("A", 0.0, 0.0)]).unwrap();
    assert_eq!(c.eval()[c.index("M").unwrap()].point(), Some([1.0, 0.0]));
}

#[test]
fn odd_numbers_never_panic() {
    use Kind::*;
    for (x, y) in [(f64::NAN, 0.0), (f64::INFINITY, 1.0), (1e300, -1e300), (1e-300, 1e-300), (0.0, 0.0)] {
        let c = Construction::build(&[
            pnt("A", x, y),
            pnt("B", 0.0, 0.0),
            pnt("C", 0.0, 0.0),
            def("c", Circle { center: s("A"), through: s("B") }),
            def("d", CircleR { center: s("B"), r: x }),
            def("l", Line(s("A"), s("B"), Extent::Ray)),
            def("X", Intersect { a: s("c"), b: s("d"), which: 1 }),
            def("Y", Intersect { a: s("l"), b: s("d"), which: 0 }),
            def("t", Tangent { circle: s("c"), from: s("C"), which: 1 }),
            def("cc", Circumcircle(s("A"), s("B"), s("C"))),
            def("ic", Incircle(s("A"), s("B"), s("C"))),
            def("ab", AngleBisector(s("A"), s("B"), s("C"))),
            def("r", Rotate { obj: s("c"), center: s("B"), angle: x }),
            def("m", Reflect { obj: s("r"), mirror: s("l") }),
            def("arc", Arc { center: s("A"), from: s("B"), to: s("C") }),
            def("P", On { of: s("arc"), t: x }),
            def("g", Angle(s("A"), s("B"), s("C"))),
            def("k", Calc { program: Program::compile("g / 0").unwrap(), args: vec![s("g")] }),
            def("loc", Locus { point: s("P"), driver: s("A"), param: Param::X, from: x, to: 1e300, n: usize::MAX, trace: true }),
        ])
        .unwrap();
        let _ = c.eval();
    }
}

/// µs per evaluation of a construction of `n` objects (run with `--ignored --nocapture`, release).
#[test]
#[ignore]
fn bench_eval() {
    use Kind::*;
    for rings in [10usize, 25, 50, 100] {
        // a ring of free points; per point: a midpoint with the next, a circle through the next, an intersection
        // with the next circle, a segment, a perpendicular bisector and a foot on it, and an angle
        let mut defs = vec![];
        for i in 0..rings {
            let a = std::f64::consts::TAU * i as f64 / rings as f64;
            defs.push(pnt(&format!("P{i}"), 3.0 * a.cos(), 3.0 * a.sin()));
        }
        for i in 0..rings {
            let j = (i + 1) % rings;
            let k = (i + 2) % rings;
            defs.push(def(&format!("M{i}"), Midpoint(format!("P{i}"), format!("P{j}"))));
            defs.push(def(&format!("C{i}"), Circle { center: format!("P{i}"), through: format!("P{j}") }));
            defs.push(def(&format!("S{i}"), Line(format!("P{i}"), format!("P{j}"), Extent::Segment)));
            defs.push(def(&format!("B{i}"), Bisector(format!("P{i}"), format!("P{j}"))));
            defs.push(def(&format!("F{i}"), Foot(format!("P{k}"), format!("B{i}"))));
            defs.push(def(&format!("A{i}"), Angle(format!("P{i}"), format!("P{j}"), format!("P{k}"))));
        }
        for i in 0..rings {
            let j = (i + 1) % rings;
            defs.push(def(&format!("X{i}"), Intersect { a: format!("C{i}"), b: format!("C{j}"), which: 0 }));
        }
        let mut c = Construction::build(&defs).unwrap();
        let n = 2000;
        let p0 = c.index("P0").unwrap();
        let start = std::time::Instant::now();
        let mut sink = 0.0;
        for f in 0..n {
            c.set(p0, Param::X, 3.0 + f as f64 * 1e-4);
            let v = c.eval();
            sink += v.len() as f64;
        }
        let per = start.elapsed().as_secs_f64() * 1e6 / n as f64;
        let t0 = std::time::Instant::now();
        let _ = Construction::build(&defs).unwrap();
        println!("{} objects: eval {per:.2} µs per frame, build {:.1} µs ({sink})", defs.len(), t0.elapsed().as_secs_f64() * 1e6);
    }
}
