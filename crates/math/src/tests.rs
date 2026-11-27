use std::f64::consts::PI;

use crate::complex::{C, c};
use crate::expr::{FUNCTIONS, Op, Program};
use crate::zeros::zeros_poles;

fn close(a: C, b: C, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + b.abs())
}

#[track_caller]
fn assert_close(a: C, b: C, tol: f64) {
    assert!(close(a, b, tol), "{a:?} is not {b:?} (tol {tol})");
}

fn f(src: &str) -> impl Fn(C) -> C {
    let p = Program::compile(src).unwrap();
    move |z| p.eval(z, &[])
}

#[test]
fn zeta_matches_the_python_figures() {
    // splinx.math.number.zeta at the same points
    let cases = [
        (c(2.0, 0.0), c(1.644_934_066_848_226_9, 0.0)),
        (c(-1.0, 0.0), c(-0.083_333_333_333_333_41, 0.0)),
        (c(0.3, 2.0), c(0.385_310_350_907_644_87, -0.282_528_211_686_481_6)),
        (c(-2.5, 8.0), c(1.123_005_534_312_914_4, 2.029_841_307_799_804)),
        (c(3.0, -40.0), c(0.932_609_143_928_498_1, 0.063_757_506_071_177_85)),
        (c(0.5, 100.0), c(2.692_619_885_543_861, -0.020_386_029_794_989_04)),
    ];
    for (s, want) in cases {
        assert_close(s.zeta(), want, 1e-9);
    }
    assert!((c(2.0, 0.0).zeta().re - PI * PI / 6.0).abs() < 1e-12);
    // the first zero on the critical line
    assert!(c(0.5, 14.134_725_141_734_693).zeta().abs() < 1e-9);
    assert!(!C::ONE.zeta().is_finite());
}

#[test]
fn gamma_matches_and_reflects() {
    let cases = [
        (c(0.5, 0.0), c(PI.sqrt(), 0.0)),
        (c(5.0, 0.0), c(24.0, 0.0)),
        (c(0.0, 1.0), c(-0.154_949_828_301_810_67, -0.498_015_668_118_355_85)),
        (c(-2.5, 0.5), c(-0.333_875_203_522_431_5, -0.206_457_307_963_608_2)),
        (c(3.0, 4.0), c(0.005_225_538_471_369_709, -0.172_547_079_294_300_63)),
    ];
    for (z, want) in cases {
        assert_close(z.gamma(), want, 1e-12);
    }
    // Γ(z) Γ(1 − z) = π / sin πz
    for z in [c(0.3, 0.7), c(-1.2, 2.0), c(2.5, -1.5)] {
        assert_close(z.gamma() * (C::ONE - z).gamma(), C::real(PI) / (C::real(PI) * z).sin(), 1e-10);
    }
    for n in [0.0, -1.0, -7.0] {
        assert!(!C::real(n).gamma().is_finite());
    }
}

#[test]
fn branches_are_principal_as_numpy() {
    // ln: arg in (−π, π], the upper side of the cut continuous
    assert_close(c(-1.0, 0.0).ln(), c(0.0, PI), 1e-15);
    assert_close(c(-1.0, -0.0).ln(), c(0.0, -PI), 1e-15);
    assert_close(c(-4.0, 0.0).sqrt(), c(0.0, 2.0), 1e-15);
    assert_close(c(-4.0, -0.0).sqrt(), c(0.0, -2.0), 1e-15);
    assert_close(c(3.0, 4.0).sqrt(), c(2.0, 1.0), 1e-15);
    assert_eq!(C::ZERO.ln().re, f64::NEG_INFINITY);
    // exp(log z) = z off the cut, sqrt(z)² = z, asin(sin z) = z near 0, atan(tan z) = z
    for k in 0..200 {
        let t = k as f64 * 0.731;
        let z = c(3.0 * (t * 1.3).sin(), 2.0 * (t * 0.7).cos() + 0.01);
        assert_close(z.ln().exp(), z, 1e-13);
        assert_close(z.sqrt() * z.sqrt(), z, 1e-13);
        let small = z * 0.2;
        assert_close(small.sin().asin(), small, 1e-12);
        assert_close(small.tan().atan(), small, 1e-12);
        assert_close(small.cos().acos(), small.cos().acos(), 0.0);
        assert_close(small.tanh(), small.sinh() / small.cosh(), 1e-12);
    }
    // tan far up the imaginary axis tends to i instead of overflowing
    assert_close(c(0.3, 900.0).tan(), C::I, 1e-12);
    // whole powers are products (exact), 0^0 = 1
    assert_eq!(c(1.0, 1.0).powi(4), c(-4.0, 0.0));
    assert_eq!(C::ZERO.pow(C::ZERO), C::ONE);
    // division by zero is a pole, 0/0 not a number
    assert!(!(C::ONE / C::ZERO).is_finite());
    assert!((C::ZERO / C::ZERO).re.is_nan());
}

#[test]
fn expressions_compile_and_evaluate() {
    let z = c(0.7, -0.4);
    let cases: [(&str, C); 12] = [
        ("(z^2 - 1) / (z^2 + 1)", (z * z - C::ONE) / (z * z + C::ONE)),
        ("(z**2 - 1) / (z**2 + 1)", (z * z - C::ONE) / (z * z + C::ONE)),
        ("2z^2 + 3i", z * z * 2.0 + c(0.0, 3.0)),
        ("-z^2", -(z * z)),
        ("z^-1", C::ONE / z),
        ("2^3^2", C::real(512.0)),
        ("exp(z) * sin(z)", z.exp() * z.sin()),
        ("w = z - 1; w^3 - 2w", (z - C::ONE).powi(3) - (z - C::ONE) * 2.0),
        ("w = z - 1\n# a comment\nw * w", (z - C::ONE) * (z - C::ONE)),
        ("mobius(z, 1, -i, 1, i)", (z - C::I) / (z + C::I)),
        ("log(z) + ln(z)", z.ln() * 2.0),
        ("3(z - 1) + 0.5i + e^(i*pi)", (z - C::ONE) * 3.0 + c(-1.0, 0.5)),
    ];
    for (src, want) in cases {
        let got = Program::compile(src).unwrap_or_else(|e| panic!("{src}: {e}")).eval(z, &[]);
        assert_close(got, want, 1e-12);
    }
    // every listed function compiles
    for (name, n, _) in FUNCTIONS {
        let args = vec!["z"; *n].join(", ");
        Program::compile(&format!("{name}({args})")).unwrap();
    }
}

#[test]
fn constants_fold_and_whole_powers_become_products() {
    let p = Program::compile("z^3 + (2 + 3) * 4").unwrap();
    assert!(p.ops().iter().any(|o| matches!(o, Op::PowI(_, 3))));
    assert!(p.ops().iter().any(|o| matches!(o, Op::Const(k) if *k == C::real(20.0))));
    assert!(!p.ops().iter().any(|o| matches!(o, Op::Pow(..))));
    // a constant expression needs no z
    assert!(!Program::compile("gamma(0.5)^2").unwrap().uses_z());
}

#[test]
fn parameters_are_complex_numbers_by_name() {
    let p = Program::compile("(z^2 - a) / (z^2 + b)").unwrap();
    assert_eq!(p.params(), ["a", "b"]);
    let vals = p.param_values(|k| match k {
        "a" => Some(1.0),
        "aIm" => Some(0.5),
        "b" => Some(2.0),
        _ => None,
    });
    assert_eq!(vals, vec![c(1.0, 0.5), c(2.0, 0.0)]);
    let z = c(0.2, 0.3);
    assert_close(p.eval(z, &vals), (z * z - c(1.0, 0.5)) / (z * z + C::real(2.0)), 1e-14);
}

#[test]
fn bad_expressions_say_where() {
    for (src, at) in [("z +", 3), ("sinn(z)", 0), ("(z", 2), ("z $ 2", 2), ("sin(z, z)", 0), ("z 2", 2), ("exp = 2; z", 0), ("", 0)] {
        let e = Program::compile(src).unwrap_err();
        assert_eq!(e.at, at, "{src}: {e}");
    }
    let deep = format!("{}z{}", "(".repeat(200), ")".repeat(200));
    assert!(Program::compile(&deep).is_err());
    assert!(Program::compile(&"z+".repeat(3000)).is_err());
    let many: Vec<String> = (0..20).map(|k| format!("p{k}")).collect();
    assert!(Program::compile(&many.join(" + ")).is_err());
}

#[test]
fn arbitrary_text_never_panics() {
    // a small deterministic fuzz over the expression alphabet
    let alphabet: Vec<char> = "z i 0123456789.e+-*/^()=,;\n#abcsinexplogzetagammamobius".chars().collect();
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    for _ in 0..20_000 {
        let len = (x % 24) as usize;
        let mut s = String::new();
        for _ in 0..len {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            s.push(alphabet[(x % alphabet.len() as u64) as usize]);
        }
        if let Ok(p) = Program::compile(&s) {
            let _ = p.eval(c(0.3, -0.2), &[C::ONE; 16]);
        }
    }
}

#[test]
fn zeros_and_poles_with_their_orders() {
    // z³ − 1: the three cube roots of unity
    let roots = zeros_poles(&f("z^3 - 1"), [-2.0, -2.0, 2.0, 2.0], 32);
    assert_eq!(roots.len(), 3, "{roots:?}");
    for r in &roots {
        assert_eq!(r.order, 1);
        assert!((r.at.powi(3) - C::ONE).abs() < 1e-10, "{r:?}");
    }
    // (z − 1)² (z + 1) / (z² + 1): a double zero, a simple zero, two simple poles
    let roots = zeros_poles(&f("(z - 1)^2 * (z + 1) / (z^2 + 1)"), [-2.0, -2.0, 2.0, 2.0], 40);
    let orders: Vec<i32> = roots.iter().map(|r| r.order).collect();
    assert_eq!(orders, vec![1, 2, -1, -1], "{roots:?}");
    assert!((roots[1].at - C::ONE).abs() < 1e-6);
    for want in [C::I, c(0.0, -1.0)] {
        assert!(roots[2..].iter().any(|r| (r.at - want).abs() < 1e-9), "{roots:?}");
    }
    // log z: a zero at 1, the cut on the negative reals ignored
    let roots = zeros_poles(&f("log(z)"), [-2.0, -2.0, 2.0, 2.0], 32);
    assert_eq!(roots.len(), 1, "{roots:?}");
    assert!((roots[0].at - C::ONE).abs() < 1e-10);
    // ζ: the trivial zeros at −2, −4 and the pole at 1 (and the first non-trivial zero)
    let roots = zeros_poles(&|z: C| z.zeta(), [-5.0, -1.0, 2.0, 15.0], 64);
    let zeros: Vec<C> = roots.iter().filter(|r| r.order > 0).map(|r| r.at).collect();
    assert!(zeros.iter().any(|z| (*z - c(-2.0, 0.0)).abs() < 1e-8), "{roots:?}");
    assert!(zeros.iter().any(|z| (*z - c(-4.0, 0.0)).abs() < 1e-8), "{roots:?}");
    assert!(zeros.iter().any(|z| (*z - c(0.5, 14.134_725_141_734_693)).abs() < 1e-7), "{roots:?}");
    assert!(roots.iter().any(|r| r.order == -1 && (r.at - C::ONE).abs() < 1e-8), "{roots:?}");
    // a triple zero right on the window's centre
    let roots = zeros_poles(&f("z^3"), [-1.0, -1.0, 1.0, 1.0], 64);
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].order, 3);
    // nothing in an empty or broken window
    assert!(zeros_poles(&f("z"), [1.0, 1.0, 1.0, 2.0], 8).is_empty());
    assert!(zeros_poles(&f("z"), [f64::NAN, 0.0, 1.0, 1.0], 8).is_empty());
}

/// ns per evaluation of typical programs (run with `--ignored --nocapture`, release).
#[test]
#[ignore]
fn bench_eval() {
    let srcs = ["(z^2 - 1) / (z^2 + 1)", "z^5 - 3z^2 + 2z - 1", "exp(z) * sin(z) + 1/z", "mobius(z, 1, -i, 1, i)", "gamma(z)", "zeta(z)"];
    for src in srcs {
        let p = Program::compile(src).unwrap();
        let mut scratch = Vec::with_capacity(64);
        let n = 400_000;
        let t = std::time::Instant::now();
        let mut acc = C::ZERO;
        for k in 0..n {
            let z = c(-2.0 + 4.0 * (k % 1000) as f64 / 1000.0, -2.0 + 4.0 * (k / 1000) as f64 / 400.0);
            acc = acc + p.eval_with(z, &[], &mut scratch);
        }
        let ns = t.elapsed().as_nanos() as f64 / n as f64;
        println!("{src:28} {ns:8.1} ns/eval  ({:.3e})", acc.abs());
    }
}
