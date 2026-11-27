//! Flows (`math.*`): vector fields typed as text ([`splinx_math::field`]) integrated from a start, their fixed points
//! classified with nullclines and separatrices, and two nearby trajectories separating.

use serde_json::{Value, json};
use splinx_math::field::{Field, Preset, preset};
use splinx_math::ode::{lyapunov, rk4, rk45, separation};
use splinx_math::phase::{FixedPoint, fixed_points, nullclines, separatrices};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "math.integrate",
            "Integrate a Field",
            [],
            None,
            "{f | preset (as math.fixedPoints), params?, start: [x, y] or [x, y, z] (default the preset's), t0?: 0, t1?: end time (default t0 + 10), dt?: RK4 step (default the preset's, else 0.01; shortened a little so whole steps end on t1), method?: rk4 (fixed steps, what the live effects use) | rk45 (adaptive Dormand–Prince 5(4), each step's error under tol), tol?: 1e-8, every?: keep every n-th point (1)} the trajectory from start, at most 100000 points kept → {t: [times], points: [[x, y(, z)]], steps, rejected (rk45: steps tried again smaller), end: the last point}",
            always,
            integrate
        ),
        cmd!(
            query "math.fixedPoints",
            "Fixed Points",
            [],
            None,
            "{f (a plane field [u, v] in x, y; see math.integrate) | preset, params?, window?: [x0, y0, x1, y1] (default the preset's, else [-2, -2, 2, 2]), seeds?: 24 (Newton from seeds × seeds points), nullclines?: bool (the curves u = 0 and v = 0, by marching squares), separatrices?: bool (each saddle's four branches), t?: how far separatrices are followed (20)} the fixed points of x' = u, y' = v in the window, each classified by the trace and determinant of its Jacobian: saddle (det < 0), node, spiral, centre, star, degenerate node, non-isolated; stable when trace < 0 → {points: [{at, name (e.g. \"stable spiral\"), kind, stable: true|false|null, trace, det, jacobian: [[a, b], [c, d]] (pass it to math.linearPlane as matrix to see the linearisation), eigenvalues: [[re, im]], eigenvectors: [{lambda, vector}]}], nullclines?: {u: [polyline], v: [polyline]}, separatrices?: [{at, stable: [polyline, polyline], unstable: [polyline, polyline]}]}",
            always,
            fixed
        ),
        cmd!(
            query "math.separation",
            "Separation of Trajectories",
            [],
            None,
            "{f | preset (as math.integrate; default lorenz), params?, start?: [x, y, z] (the preset's), delta?: [dx, dy, dz] ([1e-8, 0, 0]), t1?: 30, dt?: the preset's step, every?: keep every n-th step (10), lyapunov?: bool (true: the largest Lyapunov exponent by Benettin's method along the same start)} two trajectories that start delta apart, integrated side by side by RK4 → {t: [times], distance: [|x₁ − x₂|], log10: [log10 distance], lyapunov?: λ (per unit time), doubling?: ln 2 / λ (time for the distance to double)}",
            always,
            separate
        ),
    ]
}

/// The most points a query returns.
const MAX_OUT: usize = 100_000;

fn number_map(cmd: &str, p: &Value) -> Result<serde_json::Map<String, Value>> {
    match p.get("params") {
        None | Some(Value::Null) => Ok(serde_json::Map::new()),
        Some(Value::Object(m)) => {
            for (k, v) in m {
                if !v.as_f64().is_some_and(f64::is_finite) {
                    return Err(bad(cmd, format!("params: {k} must be a number")));
                }
            }
            Ok(m.clone())
        }
        Some(_) => Err(bad(cmd, "params: an object of numbers by name ({damping: 0.3})")),
    }
}

/// The field a command was given (`f` text or component texts, or `preset`), with its parameters set; `dim` 2 or 3,
/// or 0 for either (the preset's, else from the number of components).
pub(crate) fn field_of(cmd: &str, p: &Value, dim: usize) -> Result<(Field, Option<&'static Preset>)> {
    let params = number_map(cmd, p)?;
    let pre = match p.get("preset") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let name = v.as_str().unwrap_or("");
            let names: Vec<&str> = splinx_math::field::PRESETS.iter().map(|p| p.name).collect();
            Some(preset(name).ok_or_else(|| bad(cmd, format!("preset: one of {}", names.join(", "))))?)
        }
    };
    let src: String = match p.get("f") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            let parts: Option<Vec<&str>> = a.iter().map(Value::as_str).collect();
            let parts = parts.filter(|v| (2..=3).contains(&v.len())).ok_or_else(|| bad(cmd, "f: a text [u, v], or a list of 2 or 3 texts"))?;
            format!("[{}]", parts.join(", "))
        }
        Some(Value::Null) | None => match pre {
            Some(pr) => pr.f.to_string(),
            None => return Err(bad(cmd, "f: a vector field such as \"[y, -sin(x) - 0.25*y]\", or preset")),
        },
        Some(_) => return Err(bad(cmd, "f: a text [u, v], or a list of 2 or 3 texts")),
    };
    if let Some(pr) = pre
        && dim != 0
        && pr.dim != dim
        && p.get("f").is_none()
    {
        let what = if pr.dim == 3 { "a system in space" } else { "a plane field" };
        let want = if dim == 2 { "a plane field" } else { "a system in space" };
        return Err(bad(cmd, format!("preset: {} is {what}; this takes {want}", pr.name)));
    }
    let dim = match (dim, pre) {
        (0, Some(pr)) if p.get("f").is_none() => pr.dim,
        (0, _) => {
            if Field::compile(&src, 3).is_ok() {
                3
            } else {
                2
            }
        }
        (d, _) => d,
    };
    let mut field = Field::compile(&src, dim).map_err(|e| bad(cmd, format!("f: {e}")))?;
    field.set_params(|n| params.get(n).and_then(Value::as_f64), |n| pre.and_then(|pr| pr.param(n)));
    Ok((field, pre))
}

fn point_of(cmd: &str, v: &Value, key: &str) -> Result<[f64; 3]> {
    let a: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match a.as_slice() {
        [x, y] => Ok([*x, *y, 0.0]),
        [x, y, z] => Ok([*x, *y, *z]),
        _ => Err(bad(cmd, format!("{key}: [x, y] or [x, y, z], finite numbers"))),
    }
}

fn pt(x: [f64; 3], dim: usize) -> Value {
    if dim == 2 { json!([x[0], x[1]]) } else { json!(x) }
}

fn num_in(cmd: &str, p: &Value, key: &str, default: f64, lo: f64, hi: f64) -> Result<f64> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(cmd, format!("{key}: a number {lo}–{hi}"))),
    }
}

fn integrate(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.integrate";
    let (f, pre) = field_of(CMD, p, 0)?;
    let start = match p.get("start") {
        Some(v) => point_of(CMD, v, "start")?,
        None => pre.map(|pr| pr.start).ok_or_else(|| bad(CMD, "start: [x, y] or [x, y, z]"))?,
    };
    let t0 = num_in(CMD, p, "t0", 0.0, -1e9, 1e9)?;
    let t1 = num_in(CMD, p, "t1", t0 + 10.0, -1e9, 1e9)?;
    let dt = num_in(CMD, p, "dt", pre.map_or(0.01, |pr| pr.dt), 1e-9, 1e6)?;
    let every = num_in(CMD, p, "every", 1.0, 1.0, 1e6)?.round() as usize;
    let tol = num_in(CMD, p, "tol", 1e-8, 1e-14, 1.0)?;
    let method = p.get("method").map_or(Some("rk4"), Value::as_str).unwrap_or("");
    let mut s = vec![];
    let mut g = |x: [f64; 3], t: f64| f.at(x, t, &mut s);
    let tr = match method {
        "rk4" => {
            let steps = ((t1 - t0).abs() / dt).round();
            if steps > splinx_math::ode::MAX_STEPS as f64 {
                return Err(bad(CMD, format!("at most {} steps: a larger dt or a nearer t1", splinx_math::ode::MAX_STEPS)));
            }
            // whole steps that end on t1 exactly: dt shortened a little when it doesn't divide the span
            let steps = steps.max(((t1 - t0).abs() / dt - 1e-9).ceil()).max(1.0) as usize;
            rk4(&mut g, start, t0, (t1 - t0) / steps as f64, steps)
        }
        "rk45" => rk45(&mut g, start, t0, t1, tol, splinx_math::ode::MAX_STEPS),
        _ => return Err(bad(CMD, "method: rk4 or rk45")),
    };
    let n = tr.t.len();
    let every = every.max(n.div_ceil(MAX_OUT));
    let mut idx: Vec<usize> = (0..n).step_by(every).collect();
    if idx.last() != Some(&(n - 1)) {
        idx.push(n - 1);
    }
    let end = tr.x.last().copied().unwrap_or(start);
    Ok(json!({
        "t": idx.iter().map(|&i| tr.t[i]).collect::<Vec<_>>(),
        "points": idx.iter().map(|&i| pt(tr.x[i], f.dim)).collect::<Vec<_>>(),
        "steps": n - 1,
        "rejected": tr.rejected,
        "end": pt(end, f.dim),
    }))
}

/// A fixed point as the queries give it.
pub(crate) fn fixed_json(fp: &FixedPoint) -> Value {
    json!({
        "at": fp.at,
        "name": fp.name(),
        "kind": fp.kind.name(),
        "stable": fp.stable,
        "trace": fp.trace,
        "det": fp.det,
        "jacobian": fp.jacobian,
        "eigenvalues": fp.eigen.values.iter().map(|v| [v.re, v.im]).collect::<Vec<_>>(),
        "eigenvectors": fp.eigen.lines.iter().map(|(l, v)| json!({"lambda": l, "vector": [v[0], v[1]]})).collect::<Vec<_>>(),
    })
}

fn polylines(v: &[Vec<[f64; 2]>]) -> Value {
    json!(v)
}

fn fixed(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.fixedPoints";
    let (f, pre) = field_of(CMD, p, 2)?;
    let win = if p.get("window").is_some() {
        super::math::window(CMD, p, "window")?
    } else {
        pre.filter(|pr| pr.dim == 2).map_or([-2.0, -2.0, 2.0, 2.0], |pr| pr.window)
    };
    let seeds = num_in(CMD, p, "seeds", 24.0, 2.0, 64.0)?.round() as usize;
    let t = num_in(CMD, p, "t", 20.0, 0.0, 1e4)?;
    let mut s = vec![];
    let mut g = |q: [f64; 2]| {
        let v = f.at([q[0], q[1], 0.0], 0.0, &mut s);
        [v[0], v[1]]
    };
    let fps = fixed_points(&mut g, win, seeds);
    let mut out = json!({"points": fps.iter().map(fixed_json).collect::<Vec<_>>()});
    if bool_or(p, "nullclines", false) {
        let [u, v] = nullclines(&mut g, win, 160);
        out["nullclines"] = json!({"u": polylines(&u), "v": polylines(&v)});
    }
    if bool_or(p, "separatrices", false) {
        let size = (win[2] - win[0]).max(win[3] - win[1]);
        let h = size / 400.0;
        let list: Vec<Value> = fps
            .iter()
            .filter_map(|fp| {
                let br = separatrices(&mut g, fp, win, t, h);
                (br.len() == 4).then(|| json!({"at": fp.at, "stable": [br[0], br[1]], "unstable": [br[2], br[3]]}))
            })
            .collect();
        out["separatrices"] = json!(list);
    }
    Ok(out)
}

fn separate(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.separation";
    let mut q = p.clone();
    if q.get("f").is_none() && q.get("preset").is_none() {
        q["preset"] = json!("lorenz");
    }
    let (f, pre) = field_of(CMD, &q, 0)?;
    let start = match p.get("start") {
        Some(v) => point_of(CMD, v, "start")?,
        None => pre.map(|pr| pr.start).ok_or_else(|| bad(CMD, "start: [x, y, z]"))?,
    };
    let delta = match p.get("delta") {
        Some(v) => point_of(CMD, v, "delta")?,
        None => [1e-8, 0.0, 0.0],
    };
    let t1 = num_in(CMD, p, "t1", 30.0, 0.0, 1e6)?;
    let dt = num_in(CMD, p, "dt", pre.map_or(0.01, |pr| pr.dt), 1e-9, 1e3)?;
    let every = num_in(CMD, p, "every", 10.0, 1.0, 1e6)?.round() as usize;
    let steps = (t1 / dt).round();
    if steps > splinx_math::ode::MAX_STEPS as f64 {
        return Err(bad(CMD, format!("at most {} steps: a larger dt or a smaller t1", splinx_math::ode::MAX_STEPS)));
    }
    let steps = steps as usize;
    let every = every.max(steps.div_ceil(MAX_OUT).max(1));
    let mut s = vec![];
    let mut g = |x: [f64; 3], t: f64| f.at(x, t, &mut s);
    let d = separation(&mut g, start, delta, 0.0, dt, steps, every);
    let mut out = json!({
        "t": d.iter().map(|x| x.0).collect::<Vec<_>>(),
        "distance": d.iter().map(|x| x.1).collect::<Vec<_>>(),
        "log10": d.iter().map(|x| if x.1 > 0.0 { json!(x.1.log10()) } else { Value::Null }).collect::<Vec<_>>(),
    });
    if bool_or(p, "lyapunov", true) {
        let (l, _) = lyapunov(&mut g, start, dt, (5.0 / dt) as usize, ((t1.max(50.0) / dt) as usize).min(2_000_000), 10, 1e-8);
        out["lyapunov"] = if l.is_finite() { json!(l) } else { Value::Null };
        out["doubling"] = if l.is_finite() && l > 0.0 { json!(std::f64::consts::LN_2 / l) } else { Value::Null };
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(cmd: &str, p: Value) -> Value {
        let mut s = Session::new();
        s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd}: {e}"))
    }

    fn fails(cmd: &str, p: Value, needle: &str) {
        let mut s = Session::new();
        let e = s.execute(cmd, &p).unwrap_err().to_string();
        assert!(e.contains(needle), "{cmd}: {e}");
    }

    #[test]
    fn integrate_a_field_by_rk4_and_rk45() {
        let r = run("math.integrate", json!({"f": "[y, -x]", "start": [1, 0], "t1": std::f64::consts::TAU, "dt": 0.001}));
        let end = r["end"].as_array().unwrap();
        assert!((end[0].as_f64().unwrap() - 1.0).abs() < 1e-9 && end[1].as_f64().unwrap().abs() < 1e-9);
        assert_eq!(r["steps"], 6284);
        let r = run("math.integrate", json!({"f": ["y", "-x"], "start": [1, 0], "t1": 3, "method": "rk45", "tol": 1e-10}));
        let end = r["end"].as_array().unwrap();
        assert!((end[0].as_f64().unwrap() - 3f64.cos()).abs() < 1e-7);
        assert!(r["steps"].as_u64().unwrap() < 200);
        // a preset in space, with a parameter changed, and thinned output
        let r = run("math.integrate", json!({"preset": "lorenz", "params": {"rho": 14}, "t1": 50, "every": 100}));
        let end = r["end"].as_array().unwrap();
        // below ρ ≈ 24.7 the trajectory settles on a fixed point (±√(β(ρ−1)), …, ρ − 1)
        assert!((end[2].as_f64().unwrap() - 13.0).abs() < 1e-3, "{end:?}");
        assert_eq!(r["points"].as_array().unwrap().len(), 101);
        fails("math.integrate", json!({"f": "[y, -x]"}), "start");
        fails("math.integrate", json!({"f": "[y, -x", "start": [0, 0]}), "f:");
        fails("math.integrate", json!({"preset": "nope"}), "preset: one of");
        fails("math.integrate", json!({"f": "[y, -x]", "start": [0, 0], "method": "euler"}), "rk4 or rk45");
        fails("math.integrate", json!({"f": "[y, -x]", "start": [0, 0], "t1": 1e9, "dt": 1e-6}), "at most");
        fails("math.integrate", json!({"f": "[y, -x]", "start": [0, 0], "params": {"a": "x"}}), "params");
    }

    #[test]
    fn fixed_points_with_nullclines_and_separatrices() {
        let r = run("math.fixedPoints", json!({"preset": "duffing", "nullclines": true, "separatrices": true}));
        let pts = r["points"].as_array().unwrap();
        let names: Vec<&str> = pts.iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["stable spiral", "saddle", "stable spiral"]);
        assert_eq!(pts[1]["kind"], "saddle");
        assert_eq!(pts[1]["stable"], false);
        assert!((pts[1]["det"].as_f64().unwrap() + 1.0).abs() < 1e-6);
        assert_eq!(pts[1]["eigenvectors"].as_array().unwrap().len(), 2);
        assert!(!r["nullclines"]["u"].as_array().unwrap().is_empty());
        assert!(!r["nullclines"]["v"].as_array().unwrap().is_empty());
        let sep = r["separatrices"].as_array().unwrap();
        assert_eq!(sep.len(), 1);
        assert_eq!(sep[0]["stable"].as_array().unwrap().len(), 2);
        // a centre has no stability
        let r = run("math.fixedPoints", json!({"f": "[-y, x]", "window": [-1, -1, 1, 1]}));
        assert_eq!(r["points"][0]["name"], "centre");
        assert_eq!(r["points"][0]["stable"], Value::Null);
        fails("math.fixedPoints", json!({"preset": "lorenz"}), "a system in space");
        fails("math.fixedPoints", json!({"f": "[y, x]", "window": [1, 0, 0, 1]}), "window");
    }

    #[test]
    fn nearby_lorenz_trajectories_separate() {
        let r = run("math.separation", json!({"t1": 25}));
        let d = r["distance"].as_array().unwrap();
        assert_eq!(d.len(), 501);
        assert!((d[0].as_f64().unwrap() - 1e-8).abs() < 1e-15);
        assert!(d.iter().filter_map(Value::as_f64).fold(0.0, f64::max) > 5.0);
        let l = r["lyapunov"].as_f64().unwrap();
        assert!((l - 0.906).abs() < 0.08, "{l}");
        assert!((r["doubling"].as_f64().unwrap() - std::f64::consts::LN_2 / l).abs() < 1e-12);
        // without the exponent
        let r = run("math.separation", json!({"preset": "rossler", "t1": 5, "lyapunov": false}));
        assert!(r.get("lyapunov").is_none());
    }
}
