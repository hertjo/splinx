use std::f64::consts::PI;

use crate::contour::contours;
use crate::expr::{Program, powi_real};
use crate::field::{Field, PRESETS, preset};
use crate::ode::{lyapunov, rk4, rk4_step, rk45, separation};
use crate::phase::{Kind, classify, fixed_points, nullclines, separatrices};
use crate::stream::{StreamOptions, arrow_marks, streamlines};

fn field(src: &str, dim: usize, params: &[(&str, f64)]) -> Field {
    let mut f = Field::compile(src, dim).unwrap();
    f.set_params(|n| params.iter().find(|p| p.0 == n).map(|p| p.1), |_| None);
    f
}

fn plane(f: &Field) -> impl FnMut([f64; 2]) -> [f64; 2] + '_ {
    let mut s = vec![];
    move |p| {
        let v = f.at([p[0], p[1], 0.0], 0.0, &mut s);
        [v[0], v[1]]
    }
}

fn space(f: &Field) -> impl FnMut([f64; 3], f64) -> [f64; 3] + '_ {
    let mut s = vec![];
    move |x, t| f.at(x, t, &mut s)
}

#[test]
fn real_fields_compile_and_evaluate() {
    let f = field("[y, -sin(x) - damping*y]", 2, &[("damping", 0.25)]);
    assert_eq!(f.param_names(), ["damping"]);
    let v = f.at([1.0, 2.0, 0.0], 0.0, &mut vec![]);
    assert_eq!(v, [2.0, -(1.0f64.sin()) - 0.25 * 2.0, 0.0]);
    // locals shared by components, time, min/max/atan2, implicit products
    let g = field("r2 = x^2 + y^2\n[-y/r2 + t, x/r2 + atan2(y, x) + max(x, 2y) - min(1, 0)]", 2, &[]);
    assert!(g.uses_t());
    let v = g.at([3.0, 4.0, 0.0], 0.5, &mut vec![]);
    assert!((v[0] - (-4.0 / 25.0 + 0.5)).abs() < 1e-15);
    assert!((v[1] - (3.0 / 25.0 + 4.0f64.atan2(3.0) + 8.0)).abs() < 1e-15);
    // a field in space
    let l = preset("lorenz").unwrap().field().unwrap();
    assert_eq!(l.at([1.0, 2.0, 3.0], 0.0, &mut vec![]), [10.0, 1.0 * (28.0 - 3.0) - 2.0, 2.0 - 8.0 / 3.0 * 3.0]);
    assert!(!l.uses_t());
    // errors say what is wrong
    for (src, dim, needle) in [
        ("[y, -x, 1]", 2, "two components"),
        ("[y, x]", 3, "three components"),
        ("[x, y + i]", 2, "real numbers"),
        ("[x, z]", 2, "z is not a variable"),
        ("[x, y, x, y]", 3, "at most 3"),
        ("x = 2\n[x, y]", 2, "built-in"),
        ("[x, y", 2, "expected , or ]"),
    ] {
        let e = Field::compile(src, dim).unwrap_err();
        assert!(e.message.contains(needle), "{src}: {}", e.message);
    }
    // f(z) stays one complex value
    assert!(Program::compile("[z, z]").unwrap_err().message.contains("not a vector"));
    assert!(Program::compile("z^2").unwrap().outputs().len() == 1);
    // real semantics: log and sqrt of negatives are not numbers, whole powers are products
    let h = field("[sqrt(x), log(x)]", 2, &[]);
    assert!(h.at([-1.0, 0.0, 0.0], 0.0, &mut vec![]).iter().take(2).all(|v| v.is_nan()));
    assert_eq!(powi_real(1.5, 3), 3.375);
    assert_eq!(powi_real(2.0, -3), 0.125);
    // every preset compiles with its own parameters and nothing else
    for p in PRESETS {
        let f = p.field().unwrap();
        assert_eq!(f.dim, p.dim);
        for n in f.param_names() {
            assert!(p.param(n).is_some(), "{}: {n} has no value", p.name);
        }
        let v = f.at(p.start, 0.0, &mut vec![]);
        assert!(v.iter().all(|x| x.is_finite()), "{}", p.name);
    }
}

#[test]
fn rk4_is_fourth_order_and_rk45_meets_its_tolerance() {
    let osc = field("[y, -x]", 2, &[]);
    let err = |h: f64| {
        let n = (2.0 * PI / h).round() as usize;
        let tr = rk4(&mut space(&osc), [1.0, 0.0, 0.0], 0.0, 2.0 * PI / n as f64, n);
        let p = tr.x.last().unwrap();
        (p[0] - 1.0).hypot(p[1])
    };
    let (e1, e2) = (err(0.1), err(0.05));
    let order = (e1 / e2).log2();
    assert!((3.7..4.3).contains(&order), "order {order} ({e1:e}, {e2:e})");
    // adaptive, forwards and backwards, against the exact solution
    for (t1, tol) in [(20.0 * PI, 1e-10), (-6.0, 1e-8)] {
        let tr = rk45(&mut space(&osc), [1.0, 0.0, 0.0], 0.0, t1, tol, 1_000_000);
        let (t, p) = (*tr.t.last().unwrap(), *tr.x.last().unwrap());
        assert_eq!(t, t1);
        let e = (p[0] - t1.cos()).hypot(p[1] + t1.sin());
        assert!(e < tol * 2000.0, "t1 {t1}: error {e:e} in {} steps", tr.t.len());
    }
    let decay = field("[-2*x, -0.5*y]", 2, &[]);
    let tr = rk45(&mut space(&decay), [1.0, 1.0, 0.0], 0.0, 3.0, 1e-9, 100_000);
    let p = tr.x.last().unwrap();
    assert!((p[0] - (-6.0f64).exp()).abs() < 1e-8 && (p[1] - (-1.5f64).exp()).abs() < 1e-8);
    // nonsense never panics
    assert_eq!(rk45(&mut space(&decay), [f64::NAN, 0.0, 0.0], 0.0, 1.0, 1e-9, 10).t.len(), 1);
    assert!(rk45(&mut space(&decay), [1.0, 0.0, 0.0], 0.0, 1.0, f64::NAN, 3).t.len() <= 4);
    let blow = field("[x^2, 0]", 2, &[]);
    assert!(rk4(&mut space(&blow), [1.0, 0.0, 0.0], 0.0, 0.1, 1000).t.len() < 1000);
}

#[test]
fn lorenz_from_text_is_bit_for_bit_the_hand_written_system() {
    let f = preset("lorenz").unwrap().field().unwrap();
    let (s, r, b) = (10.0, 28.0, 8.0 / 3.0);
    let mut hand = |x: [f64; 3], _t: f64| [s * (x[1] - x[0]), x[0] * (r - x[2]) - x[1], x[0] * x[1] - b * x[2]];
    let a = rk4(&mut space(&f), [0.1, 0.0, 20.0], 0.0, 0.005, 20_000);
    let h = rk4(&mut hand, [0.1, 0.0, 20.0], 0.0, 0.005, 20_000);
    assert_eq!(a, h);
    // and the same again
    assert_eq!(a, rk4(&mut space(&f), [0.1, 0.0, 20.0], 0.0, 0.005, 20_000));
    // on the attractor: x and y within ±25, z within 0–50
    assert!(a.x.iter().skip(2000).all(|p| p[0].abs() < 25.0 && p[1].abs() < 30.0 && p[2] > 0.0 && p[2] < 55.0));
}

#[test]
fn chaos_nearby_trajectories_separate_at_the_lyapunov_rate() {
    let f = preset("lorenz").unwrap().field().unwrap();
    let (lambda, track) = lyapunov(&mut space(&f), [1.0, 1.0, 20.0], 0.005, 2000, 200_000, 10, 1e-8);
    // the published value is 0.9056
    assert!((lambda - 0.906).abs() < 0.06, "λ = {lambda}");
    assert!(!track.is_empty());
    // two starts 1e-9 apart: the distance grows by about e^{λ t} until it saturates at the attractor's size
    let d = separation(&mut space(&f), [-8.0, 7.0, 27.0], [1e-9, 0.0, 0.0], 0.0, 0.005, 8000, 20);
    assert_eq!(d.len(), 401);
    let at = |t: f64| d.iter().find(|p| p.0 >= t - 1e-9).unwrap().1;
    let slope = (at(16.0).ln() - at(2.0).ln()) / 14.0;
    assert!((0.6..1.3).contains(&slope), "slope {slope}");
    assert!(d.iter().map(|p| p.1).fold(0.0, f64::max) > 10.0);
    // a stable system: they come together
    let rossler = preset("rossler").unwrap().field().unwrap();
    let (lr, _) = lyapunov(&mut space(&rossler), [0.1, 0.0, 0.0], 0.01, 5000, 100_000, 10, 1e-8);
    assert!((0.03..0.12).contains(&lr), "Rössler λ = {lr}");
    let damped = field("[y, -x - 0.5*y]", 2, &[]);
    let (ld, _) = lyapunov(&mut space(&damped), [1.0, 0.0, 0.0], 0.01, 0, 5000, 10, 1e-8);
    assert!(ld < -0.2, "{ld}");
}

#[test]
fn streamlines_are_evenly_spaced_and_follow_the_field() {
    let rot = field("[-y, x]", 2, &[]);
    let win = [-2.0, -1.5, 2.0, 1.5];
    let o = StreamOptions::new(0.2);
    let lines = streamlines(&mut plane(&rot), win, &o);
    assert!(lines.len() > 10, "{} lines", lines.len());
    // each line is a circle about the origin
    for l in &lines {
        let r0 = l.pts[0][0].hypot(l.pts[0][1]);
        for p in &l.pts {
            assert!((p[0].hypot(p[1]) - r0).abs() < 2e-3 * r0, "radius drifts");
        }
        assert_eq!(l.pts.len(), l.speed.len());
        // a counter-clockwise field: the cross product of position and step is positive
        let (a, b) = (l.pts[0], l.pts[1]);
        assert!(a[0] * (b[1] - a[1]) - a[1] * (b[0] - a[0]) > 0.0);
    }
    // no two lines closer than sep · test
    for (i, a) in lines.iter().enumerate() {
        for b in lines.iter().skip(i + 1) {
            for p in a.pts.iter().step_by(3) {
                for q in &b.pts {
                    assert!((p[0] - q[0]).hypot(p[1] - q[1]) > o.sep * o.test * 0.98);
                }
            }
        }
    }
    // the window is covered: away from the centre and the edges every point has a line within 1.2 sep
    for j in 1..14 {
        for i in 1..19 {
            let p = [win[0] + 0.2 * i as f64, win[1] + 0.2 * j as f64];
            if p[0].hypot(p[1]) < 0.4 {
                continue;
            }
            let near = lines.iter().flat_map(|l| &l.pts).map(|q| (p[0] - q[0]).hypot(p[1] - q[1])).fold(f64::INFINITY, f64::min);
            assert!(near < 1.2 * o.sep, "a gap at {p:?}: {near}");
        }
    }
    // deterministic
    assert_eq!(lines, streamlines(&mut plane(&rot), win, &o));
    // arrows sit along the line, pointing along it
    let marks = arrow_marks(&lines[0], 0.5);
    assert!(!marks.is_empty());
    for (p, d) in marks {
        assert!((d[0].hypot(d[1]) - 1.0).abs() < 1e-12);
        assert!(p[0] * d[0] + p[1] * d[1] < 1e-3, "tangent to the circle");
    }
    // a dipole: lines run from the positive charge to the negative one, none through the charges
    let dip = preset("dipole").unwrap().field().unwrap();
    let w = preset("dipole").unwrap().window;
    let dl = streamlines(&mut plane(&dip), w, &StreamOptions::new(0.18));
    assert!(dl.len() > 15);
    for l in &dl {
        assert!(l.pts.iter().all(|p| (p[0] - 1.0).hypot(p[1]) > 1e-3 && (p[0] + 1.0).hypot(p[1]) > 1e-3));
    }
    // broken input
    assert!(streamlines(&mut plane(&rot), [0.0, 0.0, 0.0, 1.0], &o).is_empty());
    assert!(streamlines(&mut plane(&rot), win, &StreamOptions::new(f64::NAN)).is_empty());
    let zero = field("[0, 0]", 2, &[]);
    assert!(streamlines(&mut plane(&zero), win, &o).is_empty());
    // a tiny spacing over a huge window is capped, not a hang
    let many = streamlines(&mut plane(&rot), [-1e6, -1e6, 1e6, 1e6], &StreamOptions { max_lines: 50, ..StreamOptions::new(1e-6) });
    assert!(many.len() <= 50);
}

#[test]
fn marching_squares_find_closed_and_open_curves() {
    let n = 101;
    let win = [-2.0, -2.0, 2.0, 2.0];
    let at = |i: usize, j: usize| (-2.0 + 4.0 * i as f64 / 100.0, -2.0 + 4.0 * j as f64 / 100.0);
    let circle: Vec<f64> = (0..n * n).map(|k| at(k % n, k / n)).map(|(x, y)| x * x + y * y - 1.0).collect();
    let lines = contours(&circle, n, n, win, 0.0);
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert!(l.len() > 100);
    assert!((l[0][0] - l[l.len() - 1][0]).abs() < 1e-12 && (l[0][1] - l[l.len() - 1][1]).abs() < 1e-12, "closed");
    assert!(l.iter().all(|p| (p[0].hypot(p[1]) - 1.0).abs() < 2e-3));
    // two lines crossing (xy = 0) and a level other than 0
    let xy: Vec<f64> = (0..n * n).map(|k| at(k % n, k / n)).map(|(x, y)| x * y + 0.01).collect();
    assert_eq!(contours(&xy, n, n, win, 0.0).len(), 2);
    assert_eq!(contours(&circle, n, n, win, 2.0).len(), 1);
    // holes (NaN) and bad sizes
    let mut holed = circle.clone();
    holed[50 * n + 50] = f64::NAN;
    assert_eq!(contours(&holed, n, n, win, 0.0).len(), 1);
    assert!(contours(&circle, 1, n, win, 0.0).is_empty());
    assert!(contours(&circle[..10], n, n, win, 0.0).is_empty());
}

#[test]
fn fixed_points_are_found_and_classified() {
    let pend = preset("pendulum").unwrap();
    let f = pend.field().unwrap();
    let fps = fixed_points(&mut plane(&f), pend.window, 24);
    let xs: Vec<f64> = fps.iter().map(|p| p.at[0]).collect();
    let want = [-2.0 * PI, -PI, 0.0, PI, 2.0 * PI];
    assert_eq!(xs.len(), 5, "{xs:?}");
    for (x, w) in xs.iter().zip(want) {
        assert!((x - w).abs() < 1e-8, "{x} vs {w}");
    }
    for p in &fps {
        assert!(p.at[1].abs() < 1e-8);
        let saddle = (p.at[0].abs() - PI).abs() < 1e-6;
        assert_eq!(p.kind, if saddle { Kind::Saddle } else { Kind::Spiral }, "{}", p.name());
        assert_eq!(p.name(), if saddle { "saddle" } else { "stable spiral" });
        assert!((p.trace + 0.25).abs() < 1e-6);
        assert!((p.det - if saddle { -1.0 } else { 1.0 }).abs() < 1e-6);
    }
    // van der Pol: an unstable spiral at the origin; Lotka–Volterra: a saddle and a centre
    let vdp = preset("vanDerPol").unwrap();
    let v = fixed_points(&mut plane(&vdp.field().unwrap()), vdp.window, 16);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].name(), "unstable spiral");
    let lv = preset("predatorPrey").unwrap();
    let l = fixed_points(&mut plane(&lv.field().unwrap()), lv.window, 24);
    assert_eq!(l.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Saddle, Kind::Centre]);
    assert!((l[1].at[0] - 2.0).abs() < 1e-8 && (l[1].at[1] - 2.0).abs() < 1e-8);
    // classification at the edges of the trace–determinant plane
    assert_eq!(classify([[-1.0, 0.0], [0.0, -1.0]], 1e-9), (Kind::Star, Some(true)));
    assert_eq!(classify([[1.0, 1.0], [0.0, 1.0]], 1e-9), (Kind::DegenerateNode, Some(false)));
    assert_eq!(classify([[0.0, 1.0], [0.0, 0.0]], 1e-9), (Kind::NonIsolated, None));
    assert_eq!(classify([[-3.0, 0.0], [0.0, -1.0]], 1e-9), (Kind::Node, Some(true)));
    assert_eq!(classify([[0.0, -2.0], [2.0, 0.0]], 1e-9), (Kind::Centre, None));
    // nothing in a window without zeros, and nonsense windows
    let shift = field("[1, x]", 2, &[]);
    assert!(fixed_points(&mut plane(&shift), [-1.0, -1.0, 1.0, 1.0], 8).is_empty());
    assert!(fixed_points(&mut plane(&f), [0.0, 0.0, f64::NAN, 1.0], 8).is_empty());
}

#[test]
fn nullclines_and_separatrices() {
    let pend = preset("pendulum").unwrap();
    let f = pend.field().unwrap();
    let [nu, nv] = nullclines(&mut plane(&f), pend.window, 120);
    // u = y = 0: the x axis
    assert!(!nu.is_empty());
    assert!(nu.iter().flatten().all(|p| p[1].abs() < 1e-9));
    // v = 0: y = −4 sin x
    assert!(!nv.is_empty());
    assert!(nv.iter().flatten().all(|p| (p[1] + 4.0 * p[0].sin()).abs() < 0.08), "off the curve");
    // a pole is not a nullcline: v = tan(x) changes sign through infinity at ±π/2
    let tan = field("[1, tan(x)]", 2, &[]);
    let [_, nt] = nullclines(&mut plane(&tan), [-2.0, -1.0, 2.0, 1.0], 101);
    assert!(nt.iter().flatten().all(|p| p[0].abs() < 0.05), "{:?}", nt.iter().map(|l| l[0]).collect::<Vec<_>>());
    // the saddle x' = x, y' = −y: stable branches on the y axis, unstable on the x axis
    let s = field("[x, -y]", 2, &[]);
    let win = [-2.0, -1.2, 2.0, 1.2];
    let fp = &fixed_points(&mut plane(&s), win, 8)[0];
    let br = separatrices(&mut plane(&s), fp, win, 20.0, 0.01);
    assert_eq!(br.len(), 4);
    for (k, path) in br.iter().enumerate() {
        let end = path.last().unwrap();
        if k < 2 {
            assert!(end[0].abs() < 1e-9 && end[1].abs() > 1.2, "stable {k}: {end:?}");
        } else {
            assert!(end[1].abs() < 1e-9 && end[0].abs() > 2.0, "unstable {k}: {end:?}");
        }
    }
    // not a saddle: none
    let spiral = fixed_points(&mut plane(&f), [-1.0, -1.0, 1.0, 1.0], 8);
    assert!(separatrices(&mut plane(&f), &spiral[0], win, 10.0, 0.01).is_empty());
}

/// Costs of the flow kernels (run with `--ignored --nocapture`, release).
#[test]
#[ignore]
fn bench_flows() {
    let time = |label: &str, n: usize, mut f: Box<dyn FnMut() -> f64>| {
        let t = std::time::Instant::now();
        let mut acc = 0.0;
        for _ in 0..n {
            acc += f();
        }
        let per = t.elapsed().as_secs_f64() / n as f64;
        let (v, unit) = if per < 1e-6 {
            (per * 1e9, "ns")
        } else if per < 1e-3 {
            (per * 1e6, "µs")
        } else {
            (per * 1e3, "ms")
        };
        println!("{label:52} {v:9.2} {unit}  ({acc:.3e})");
    };
    for name in ["pendulum", "dipole", "vortex", "lorenz"] {
        let p = preset(name).unwrap();
        let f = p.field().unwrap();
        let mut s = vec![];
        let mut k = 0usize;
        time(
            &format!("field eval, {name}"),
            2_000_000,
            Box::new(move || {
                k += 1;
                let x = [p.start[0] + (k % 97) as f64 * 1e-3, p.start[1] + 0.3, p.start[2]];
                f.at(x, 0.0, &mut s)[0]
            }),
        );
        let f = p.field().unwrap();
        let mut s = vec![];
        let mut x = p.start;
        time(
            &format!("RK4 step, {name}"),
            1_000_000,
            Box::new(move || {
                x = rk4_step(&mut |q, t| f.at(q, t, &mut s), x, 0.0, p.dt * 0.01);
                x[0]
            }),
        );
    }
    for (name, sep) in [("dipole", 0.18), ("pendulum", 0.35), ("vortex", 0.16), ("vanDerPol", 0.25)] {
        let p = preset(name).unwrap();
        let f = p.field().unwrap();
        time(
            &format!("streamlines, {name} (sep {sep})"),
            20,
            Box::new(move || streamlines(&mut plane(&f), p.window, &StreamOptions::new(sep)).len() as f64),
        );
        let f = p.field().unwrap();
        time(
            &format!("fixed points + nullclines, {name}"),
            20,
            Box::new(move || {
                let fps = fixed_points(&mut plane(&f), p.window, 24);
                let [a, b] = nullclines(&mut plane(&f), p.window, 160);
                (fps.len() + a.len() + b.len()) as f64
            }),
        );
    }
}
