//! WGSL for the GPU: a compiled [`Program`] written out as a shader function on `vec2<f32>` complex numbers, with the
//! complex functions it may call ([`PRELUDE`]). One formula gives one picture on both: the GPU's code is written from
//! the same operations the CPU evaluates (in single precision, so within rounding of the CPU's).

use std::fmt::Write;

use crate::expr::{F1, F2, Op, Program};

/// The complex functions the emitted code calls (`c_mul`, `c_exp`, …, `c_zeta`).
pub const PRELUDE: &str = include_str!("complex.wgsl");

fn f32_lit(v: f64) -> String {
    if v.is_nan() {
        return "(0.0 / 0.0)".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "C_INF".into() } else { "(-C_INF)".into() };
    }
    let v = v as f32;
    if v.is_infinite() {
        return if v > 0.0 { "C_INF".into() } else { "(-C_INF)".into() };
    }
    let s = format!("{v:e}");
    // WGSL wants a digit before the exponent's e and accepts 1e5 as an abstract float: keep a dot for clarity
    if s.contains('.') { s } else { s.replacen('e', ".0e", 1) }
}

fn f1_call(f: F1, a: &str) -> String {
    match f {
        F1::Exp => format!("c_exp({a})"),
        F1::Ln => format!("c_ln({a})"),
        F1::Sqrt => format!("c_sqrt({a})"),
        F1::Sin => format!("c_sin({a})"),
        F1::Cos => format!("c_cos({a})"),
        F1::Tan => format!("c_tan({a})"),
        F1::Sinh => format!("c_sinh({a})"),
        F1::Cosh => format!("c_cosh({a})"),
        F1::Tanh => format!("c_tanh({a})"),
        F1::Asin => format!("c_asin({a})"),
        F1::Acos => format!("c_acos({a})"),
        F1::Atan => format!("c_atan({a})"),
        F1::Gamma => format!("c_gamma({a})"),
        F1::Zeta => format!("c_zeta({a})"),
        F1::Conj => format!("vec2<f32>({a}.x, -{a}.y)"),
        F1::Re => format!("vec2<f32>({a}.x, 0.0)"),
        F1::Im => format!("vec2<f32>({a}.y, 0.0)"),
        F1::Abs => format!("vec2<f32>(length({a}), 0.0)"),
        F1::Arg => format!("vec2<f32>(atan2({a}.y, {a}.x), 0.0)"),
    }
}

fn f2_call(f: F2, a: &str, b: &str) -> String {
    match f {
        F2::Atan2 => format!("atan2({a}, {b})"),
        F2::Min => format!("min({a}, {b})"),
        F2::Max => format!("max({a}, {b})"),
    }
}

/// The helper a real field's code calls for whole powers (`r_powi`, by products as the CPU's).
pub const REAL_PRELUDE: &str = "fn r_powi(x: f32, n: i32) -> f32 {
    var base = x;
    if n < 0 { base = 1.0 / x; }
    var k = u32(abs(n));
    var acc = 1.0;
    loop {
        if k == 0u { break; }
        if (k & 1u) == 1u { acc = acc * base; }
        k = k >> 1u;
        if k > 0u { base = base * base; }
    }
    return acc;
}
";

/// A real field's program ([`Program::compile_real`]) as `fn <name>(q: vec4<f32>) -> vec4<f32>`: variable k is
/// `q[k]`, output k is component k, parameters are read from `<params>[<first> + k].x`. None when it calls a function
/// the GPU doesn't have in real form (Γ, ζ) or uses more than four variables.
pub fn real_function(prog: &Program, name: &str, params: &str, first: usize) -> Option<String> {
    let mut s = format!("fn {name}(q: vec4<f32>) -> vec4<f32> {{\n");
    let v = |i: u32| format!("v{i}");
    for (i, op) in prog.ops().iter().enumerate() {
        let e = match *op {
            Op::Z => "0.0".to_string(),
            Op::Var(k) if k < 4 => format!("q[{k}]"),
            Op::Var(_) => return None,
            Op::Const(k) => f32_lit(k.re),
            Op::Param(k) => format!("{params}[{}].x", first + usize::from(k)),
            Op::Neg(a) => format!("-{}", v(a)),
            Op::Add(a, b) => format!("{} + {}", v(a), v(b)),
            Op::Sub(a, b) => format!("{} - {}", v(a), v(b)),
            Op::Mul(a, b) => format!("{} * {}", v(a), v(b)),
            Op::Div(a, b) => format!("{} / {}", v(a), v(b)),
            Op::Pow(a, b) => format!("pow({}, {})", v(a), v(b)),
            Op::PowI(a, n) => format!("r_powi({}, {n})", v(a)),
            Op::F1(f, a) => {
                let a = v(a);
                match f {
                    F1::Exp => format!("exp({a})"),
                    F1::Ln => format!("log({a})"),
                    F1::Sqrt => format!("sqrt({a})"),
                    F1::Sin => format!("sin({a})"),
                    F1::Cos => format!("cos({a})"),
                    F1::Tan => format!("tan({a})"),
                    F1::Sinh => format!("sinh({a})"),
                    F1::Cosh => format!("cosh({a})"),
                    F1::Tanh => format!("tanh({a})"),
                    F1::Asin => format!("asin({a})"),
                    F1::Acos => format!("acos({a})"),
                    F1::Atan => format!("atan({a})"),
                    F1::Conj | F1::Re => a,
                    F1::Im => "0.0".into(),
                    F1::Abs => format!("abs({a})"),
                    F1::Arg => format!("select(0.0, 3.14159265, {a} < 0.0)"),
                    F1::Gamma | F1::Zeta => return None,
                }
            }
            Op::F2(f, a, b) => f2_call(f, &v(a), &v(b)),
            Op::Mobius([q, a, b, c, d]) => format!("({a} * {q} + {b}) / ({c} * {q} + {d})", q = v(q), a = v(a), b = v(b), c = v(c), d = v(d)),
        };
        let _ = writeln!(s, "    let v{i}: f32 = {e};");
    }
    let o: Vec<String> = (0..4).map(|k| prog.outputs().get(k).map_or_else(|| "0.0".to_string(), |&i| v(i))).collect();
    let _ = writeln!(s, "    return vec4<f32>({});\n}}", o.join(", "));
    Some(s)
}

/// `prog` as `fn <name>(z: vec2<f32>) -> vec2<f32>`, its parameters read from `<params>[<first> + k]`.
pub fn function(prog: &Program, name: &str, params: &str, first: usize) -> String {
    let mut s = format!("fn {name}(z: vec2<f32>) -> vec2<f32> {{\n");
    let v = |i: u32| format!("v{i}");
    for (i, op) in prog.ops().iter().enumerate() {
        let e = match *op {
            Op::Z => "z".to_string(),
            Op::Var(_) => "vec2<f32>(0.0, 0.0)".to_string(),
            Op::Const(k) => format!("vec2<f32>({}, {})", f32_lit(k.re), f32_lit(k.im)),
            Op::Param(k) => format!("{params}[{}].xy", first + usize::from(k)),
            Op::Neg(a) => format!("-{}", v(a)),
            Op::Add(a, b) => format!("{} + {}", v(a), v(b)),
            Op::Sub(a, b) => format!("{} - {}", v(a), v(b)),
            Op::Mul(a, b) => format!("c_mul({}, {})", v(a), v(b)),
            Op::Div(a, b) => format!("c_div({}, {})", v(a), v(b)),
            Op::Pow(a, b) => format!("c_pow({}, {})", v(a), v(b)),
            Op::PowI(a, n) => format!("c_powi({}, {n})", v(a)),
            Op::F1(f, a) => f1_call(f, &v(a)),
            Op::F2(f, a, b) => format!("vec2<f32>({}, 0.0)", f2_call(f, &format!("{}.x", v(a)), &format!("{}.x", v(b)))),
            Op::Mobius([q, a, b, c, d]) => {
                format!("c_div(c_mul({a}, {q}) + {b}, c_mul({c}, {q}) + {d})", q = v(q), a = v(a), b = v(b), c = v(c), d = v(d))
            }
        };
        let _ = writeln!(s, "    let v{i} = {e};");
    }
    let _ = writeln!(s, "    return v{};\n}}", prog.result());
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_are_valid_wgsl_floats() {
        assert_eq!(f32_lit(2.0), "2.0e0");
        assert_eq!(f32_lit(0.5), "5e-1".replacen('e', ".0e", 1));
        assert_eq!(f32_lit(f64::INFINITY), "C_INF");
        assert_eq!(f32_lit(1e300), "C_INF");
    }

    #[test]
    fn every_operation_is_written() {
        let p = Program::compile("w = z - a; mobius(w, 1, i, 2, 3) + zeta(z)^0.5 + gamma(-w) * z^3 / conj(z) + re(z) - abs(z) * arg(z)").unwrap();
        let s = function(&p, "f0", "P", 4);
        for needle in ["P[4].xy", "c_powi(", "c_pow(", "c_zeta(", "c_gamma(", "c_div(", "vec2<f32>(length("] {
            assert!(s.contains(needle), "{needle} missing in\n{s}");
        }
        assert!(s.ends_with(&format!("return v{};\n}}\n", p.result())));
    }

    #[test]
    fn real_fields_are_written() {
        let p = Program::compile_real("r = x^2 + y^2; [atan2(y, x) * k, -sin(x) / sqrt(r) + t^0.5]", &["x", "y", "t"]).unwrap();
        let s = real_function(&p, "field0", "P", 2).unwrap();
        for needle in ["q[0]", "q[1]", "q[2]", "P[2].x", "r_powi(", "pow(", "atan2(", "sqrt("] {
            assert!(s.contains(needle), "{needle} missing in\n{s}");
        }
        assert!(real_function(&Program::compile_real("[gamma(x), y]", &["x", "y"]).unwrap(), "g", "P", 0).is_none());
    }
}
