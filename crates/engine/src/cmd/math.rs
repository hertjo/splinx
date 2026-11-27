//! Complex functions (`math.*`): f(z) typed as text ([`splinx_math::Program`]) evaluated at points, and its zeros
//! and poles in a window. Parameters are complex numbers given by name: `a` is `params.a + i params.aIm`.

use serde_json::{Value, json};
use splinx_math::{C, Program, c, zeros_poles};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "math.eval",
            "Evaluate f(z)",
            [],
            None,
            "{f: text (f(z): z, i, pi, e, numbers, + - * / ^ (or **), exp, log, sqrt, sin, cos, tan, sinh, cosh, tanh, asin, acos, atan, gamma, zeta, mobius(z, a, b, c, d), conj, re, im, abs, arg; any other name is a parameter), z: [re, im] or [[re, im], …] (at most 100000), params?: {a: re, aIm: im, …} (missing: 0)} f at the points, principal branches (log and sqrt cut on the negative reals) → {values: [[re, im] | null (not finite)], params: [names f uses]}",
            always,
            eval
        ),
        cmd!(
            query "math.zeros",
            "Zeros and Poles",
            [],
            None,
            "{f: text (as math.eval), window?: [x0, y0, x1, y1] (data units, y up; default [-2, -2, 2, 2]), params?: {…}, cells?: int (cells across the longer side, 4–256, default 64)} the zeros and poles of f in the window by the argument principle (the turn of f's phase round each cell), refined by Newton's method; cells a branch cut crosses are skipped → {zeros: [{at: [re, im], order}], poles: [{at, order}]}",
            always,
            zeros
        ),
    ]
}

/// The most points `math.eval` takes at once.
const MAX_POINTS: usize = 100_000;

/// `f` compiled, with its parameters' values from `params`.
pub(crate) fn program(cmd: &str, p: &Value) -> Result<(Program, Vec<C>)> {
    let src = p.get("f").and_then(Value::as_str).ok_or_else(|| bad(cmd, "f: an expression in z, e.g. \"(z^2 - 1)/(z^2 + 1)\""))?;
    let prog = Program::compile(src).map_err(|e| bad(cmd, format!("f: {e}")))?;
    let given = p.get("params");
    if given.is_some_and(|g| !g.is_object()) {
        return Err(bad(cmd, "params: an object of numbers by name ({a: 1, aIm: 0.5})"));
    }
    let vals = prog.param_values(|k| given.and_then(|g| g.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()));
    Ok((prog, vals))
}

fn point(v: &Value) -> Option<C> {
    let a = v.as_array()?;
    let (re, im) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
    (a.len() == 2 && re.is_finite() && im.is_finite()).then_some(c(re, im))
}

fn json_c(z: C) -> Value {
    if z.is_finite() { json!([z.re, z.im]) } else { Value::Null }
}

fn eval(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.eval";
    let (prog, vals) = program(CMD, p)?;
    let zs = p.get("z").ok_or_else(|| bad(CMD, "z: [re, im] or a list of them"))?;
    let one = point(zs);
    let pts: Vec<C> = match one {
        Some(z) => vec![z],
        None => {
            let list = zs.as_array().ok_or_else(|| bad(CMD, "z: [re, im] or a list of them"))?;
            if list.len() > MAX_POINTS {
                return Err(bad(CMD, format!("z: at most {MAX_POINTS} points")));
            }
            list.iter().map(|v| point(v).ok_or_else(|| bad(CMD, "z: each point [re, im], finite numbers"))).collect::<Result<_>>()?
        }
    };
    let mut scratch = Vec::with_capacity(prog.ops().len());
    let values: Vec<Value> = pts.iter().map(|&z| json_c(prog.eval_with(z, &vals, &mut scratch))).collect();
    Ok(json!({"values": values, "params": prog.params()}))
}

/// A window `[x0, y0, x1, y1]` from `p[key]` (default `[-2, -2, 2, 2]`).
pub(crate) fn window(cmd: &str, p: &Value, key: &str) -> Result<[f64; 4]> {
    let Some(v) = p.get(key) else { return Ok([-2.0, -2.0, 2.0, 2.0]) };
    let a: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match a.as_slice() {
        [x0, y0, x1, y1] if x1 > x0 && y1 > y0 && (x1 - x0) < 1e12 && (y1 - y0) < 1e12 => Ok([*x0, *y0, *x1, *y1]),
        _ => Err(bad(cmd, format!("{key}: [x0, y0, x1, y1] with x0 < x1 and y0 < y1"))),
    }
}

fn zeros(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.zeros";
    let (prog, vals) = program(CMD, p)?;
    let win = window(CMD, p, "window")?;
    let cells = match p.get("cells") {
        None => 64,
        Some(v) => v.as_u64().filter(|n| (4..=256).contains(n)).ok_or_else(|| bad(CMD, "cells: a whole number 4–256"))? as usize,
    };
    let f = |z: C| prog.eval(z, &vals);
    let roots = zeros_poles(&f, win, cells);
    let item = |r: &splinx_math::Root| json!({"at": [r.at.re, r.at.im], "order": r.order.abs()});
    Ok(json!({
        "zeros": roots.iter().filter(|r| r.order > 0).map(item).collect::<Vec<_>>(),
        "poles": roots.iter().filter(|r| r.order < 0).map(item).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_one_point_and_many() {
        let mut s = Session::new();
        let r = s.execute("math.eval", &json!({"f": "(z^2 - a)/(z^2 + 1)", "z": [0.5, 0.25], "params": {"a": 1, "aIm": 0.5}})).unwrap();
        let z = c(0.5, 0.25);
        let want = (z * z - c(1.0, 0.5)) / (z * z + C::ONE);
        let got = &r["values"][0];
        assert!((got[0].as_f64().unwrap() - want.re).abs() < 1e-12 && (got[1].as_f64().unwrap() - want.im).abs() < 1e-12);
        assert_eq!(r["params"], json!(["a"]));
        let r = s.execute("math.eval", &json!({"f": "1/z", "z": [[0, 0], [2, 0]]})).unwrap();
        assert_eq!(r["values"], json!([null, [0.5, 0.0]]));
    }

    #[test]
    fn eval_reports_bad_input() {
        let mut s = Session::new();
        let err = s.execute("math.eval", &json!({"f": "sinn(z)", "z": [0, 0]})).unwrap_err().to_string();
        assert!(err.contains("no function sinn"), "{err}");
        assert!(s.execute("math.eval", &json!({"f": "z", "z": [0]})).is_err());
        assert!(s.execute("math.eval", &json!({"f": "z", "z": [0, 0], "params": 3})).is_err());
        assert!(s.execute("math.eval", &json!({"z": [0, 0]})).is_err());
    }

    #[test]
    fn zeros_and_poles_of_a_rational_function() {
        let mut s = Session::new();
        let r = s.execute("math.zeros", &json!({"f": "(z^2 - 1)/(z^2 + 1)"})).unwrap();
        assert_eq!(r["zeros"].as_array().unwrap().len(), 2);
        assert_eq!(r["poles"].as_array().unwrap().len(), 2);
        let at = r["poles"][1]["at"].as_array().unwrap();
        assert!(at[0].as_f64().unwrap().abs() < 1e-9 && (at[1].as_f64().unwrap() - 1.0).abs() < 1e-9);
        let r = s.execute("math.zeros", &json!({"f": "z^3", "window": [-1, -1, 1, 1]})).unwrap();
        assert_eq!(r["zeros"].as_array().unwrap().len(), 1);
        assert_eq!(r["zeros"][0]["order"], 3);
        assert!(r["zeros"][0]["at"][0].as_f64().unwrap().abs() < 1e-6);
        assert!(s.execute("math.zeros", &json!({"f": "z", "window": [1, 0, 0, 1]})).is_err());
        assert!(s.execute("math.zeros", &json!({"f": "z", "cells": 1000})).is_err());
    }
}
