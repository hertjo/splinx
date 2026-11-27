//! Separation plot (`math.separationPlot`): on a path, the distance between two trajectories that start `delta`
//! apart, on a log scale against time, drawn up to the flow's clock. The path's box is the plot area: time 0 at its
//! left edge, `t1` at its right, log10 distance from `yMin` at the bottom to `yMax` at the top. `show: "slope"`
//! draws the straight line of growth at the largest Lyapunov exponent instead (from the first distance), so the
//! curve can be seen to follow it until it saturates at the attractor's size.

use kurbo::{BezPath, Rect};
use serde_json::{Value, json};
use splinx_geom::PathData;
use splinx_math::field::Field;
use splinx_math::ode::{lyapunov, separation};

/// The effect's id.
pub const SEPARATION_PLOT: &str = "math.separationPlot";

/// The effect's own settings: the field may not use them as parameter names.
pub const SEPARATION_KEYS: [&str; 11] = ["f", "start", "delta", "t1", "dt", "yMin", "yMax", "time", "rate", "show", "lambda"];

/// Defaults (also the catalogue's).
pub fn separation_defaults() -> Value {
    json!({
        "f": "[sigma*(y - x), x*(rho - z) - y, x*y - beta*z]", "sigma": 10.0, "rho": 28.0, "beta": 8.0 / 3.0,
        "start": [-8.0, 7.0, 27.0], "delta": [1e-9, 0.0, 0.0], "t1": 30.0, "dt": 0.005,
        "yMin": -10.0, "yMax": 2.0, "time": 30.0, "rate": 1.0, "show": "distance"
    })
}

/// The catalogue's documentation.
pub const SEPARATION_DOC: &str = "{f: text [u, v, w] in x, y, z and t (or [u, v] in x, y, t; the Lorenz system by default, parameters by name: sigma, rho, beta), start: [x, y, z], delta: [dx, dy, dz] (the second start's offset, [1e-9, 0, 0]), t1: the time at the box's right edge (30), dt: RK4 step (0.005), yMin, yMax: log10 distance at the box's bottom and top (−10, 2), time: drawn up to this time (math.separationPlot gives it the expression t), rate: flow time per unit of time (1), show: \"distance\"|\"slope\" (slope: the line of growth e^{λ t} at the largest Lyapunov exponent, worked out along the start), lambda: the slope's exponent (missing: worked out)} on a path whose box is the plot area: the distance between two nearby trajectories on a log scale against time, drawn up to time";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn point(p: &Value, k: &str, d: [f64; 3]) -> [f64; 3] {
    p.get(k)
        .and_then(Value::as_array)
        .and_then(|a| {
            let v: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect();
            match v[..] {
                [x, y, z] => Some([x, y, z]),
                [x, y] => Some([x, y, 0.0]),
                _ => None,
            }
        })
        .unwrap_or(d)
}

/// The field of merged effect parameters `p`: in space, else in the plane.
pub fn separation_field(p: &Value) -> Result<Field, String> {
    let src = p.get("f").and_then(Value::as_str).unwrap_or("[0, 0, 0]");
    let mut f = Field::compile(src, 3).or_else(|_| Field::compile(src, 2)).map_err(|e| format!("f: {e}"))?;
    if let Some(k) = f.param_names().iter().find(|k| SEPARATION_KEYS.contains(&k.as_str())) {
        return Err(format!("f: {k} is one of the effect's own settings; call the parameter something else"));
    }
    f.set_params(|k| p.get(k).and_then(Value::as_f64), |_| None);
    Ok(f)
}

/// The distances `(t, log10 d)` up to t1, every step (at most 20000 points), and λ.
pub fn curve(p: &Value) -> Option<(Vec<(f64, f64)>, f64)> {
    let f = separation_field(p).ok()?;
    let dt = num(p, "dt", 0.005).clamp(1e-5, 10.0);
    let t1 = num(p, "t1", 30.0).clamp(0.0, 1e5);
    let steps = ((t1 / dt).ceil() as usize).min(splinx_math::ode::MAX_STEPS / 2);
    let every = steps.div_ceil(20_000).max(1);
    let start = point(p, "start", [-8.0, 7.0, 27.0]);
    let delta = point(p, "delta", [1e-9, 0.0, 0.0]);
    let mut s = vec![];
    let mut g = |x: [f64; 3], t: f64| f.at(x, t, &mut s);
    let d: Vec<(f64, f64)> =
        separation(&mut g, start, delta, 0.0, dt, steps, every).into_iter().filter(|x| x.1 > 0.0).map(|(t, d)| (t, d.log10())).collect();
    let lambda = match p.get("lambda").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        Some(l) => l,
        None if p.get("show").and_then(Value::as_str) == Some("slope") => {
            lyapunov(&mut g, start, dt, (5.0 / dt) as usize, ((60.0 / dt) as usize).min(2_000_000), 10, 1e-8).0
        }
        None => f64::NAN,
    };
    Some((d, lambda))
}

/// The plot's drawing on a path whose box is `b`.
pub fn separation_plot(path: &PathData, b: Rect, p: &Value) -> PathData {
    let Some((d, lambda)) = curve(p) else { return path.clone() };
    let t1 = num(p, "t1", 30.0).max(1e-9);
    let (lo, hi) = (num(p, "yMin", -10.0), num(p, "yMax", 2.0));
    if hi.is_nan() || lo.is_nan() || hi <= lo || b.width() <= 0.0 || b.height() <= 0.0 {
        return path.clone();
    }
    let upto = (num(p, "time", t1) * num(p, "rate", 1.0)).clamp(0.0, t1);
    let at = |t: f64, y: f64| (b.x0 + b.width() * t / t1, b.y1 - b.height() * (y.clamp(lo, hi) - lo) / (hi - lo));
    let mut out = BezPath::new();
    if p.get("show").and_then(Value::as_str) == Some("slope") {
        let Some(&(_, y0)) = d.first() else { return PathData::default() };
        if !lambda.is_finite() || upto <= 0.0 {
            return PathData::default();
        }
        // y = y0 + λ t / ln 10, cut where it leaves the box
        let slope = lambda / std::f64::consts::LN_10;
        let t_end = if slope > 0.0 { ((hi - y0) / slope).min(upto) } else { upto };
        out.move_to(at(0.0, y0));
        out.line_to(at(t_end.max(0.0), y0 + slope * t_end.max(0.0)));
        return PathData::from_bezpath(&out);
    }
    let mut first = true;
    for &(t, y) in &d {
        if t > upto {
            break;
        }
        if first {
            out.move_to(at(t, y));
            first = false;
        } else {
            out.line_to(at(t, y));
        }
    }
    PathData::from_bezpath(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(extra: Value) -> Value {
        let mut p = crate::merged_params(SEPARATION_PLOT, &json!({}));
        if let (Value::Object(m), Value::Object(e)) = (&mut p, extra) {
            m.extend(e);
        }
        p
    }

    #[test]
    fn the_distance_grows_then_saturates() {
        let (d, _) = curve(&params(json!({}))).unwrap();
        assert!((d[0].1 + 9.0).abs() < 1e-6);
        let max = d.iter().map(|x| x.1).fold(f64::MIN, f64::max);
        assert!(max > 1.0 && max < 2.0, "{max}");
        let b = Rect::new(0.0, 0.0, 300.0, 120.0);
        let full = separation_plot(&PathData::default(), b, &params(json!({})));
        let half = separation_plot(&PathData::default(), b, &params(json!({"time": 15.0})));
        let n = |p: &PathData| p.to_bezpath().elements().len();
        assert!(n(&half) < n(&full) && n(&half) > 100);
        // inside the box
        let bb = full.bounds().unwrap();
        assert!(bb.x0 >= -1e-9 && bb.x1 <= 300.0 + 1e-9 && bb.y0 >= -1e-9 && bb.y1 <= 120.0 + 1e-9);
        // the slope: a straight line rising at λ / ln 10 per unit time
        let s = separation_plot(&PathData::default(), b, &params(json!({"show": "slope", "lambda": 0.9})));
        let e: Vec<kurbo::PathEl> = s.to_bezpath().elements().to_vec();
        let (kurbo::PathEl::MoveTo(a), kurbo::PathEl::LineTo(c)) = (e[0], e[1]) else { panic!() };
        let rise = -(c.y - a.y) / 120.0 * 12.0;
        let run = (c.x - a.x) / 300.0 * 30.0;
        assert!((rise / run - 0.9 / std::f64::consts::LN_10).abs() < 1e-9);
        // a broken field keeps the path
        let sq = PathData::from_bezpath(&kurbo::Shape::to_path(&b, 0.1));
        assert_eq!(separation_plot(&sq, b, &params(json!({"f": "[x"}))), sq);
    }
}
