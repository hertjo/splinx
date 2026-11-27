//! Flows (`math.*`): vector fields typed as text ([`splinx_math::field`]) integrated from a start, their fixed points
//! classified with nullclines and separatrices, and two nearby trajectories separating.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{Appearance, Node, NodeKind};
use splinx_geom::{BezPath, PathData};
use splinx_math::field::{Field, Preset, preset};
use splinx_math::ode::{lyapunov, rk4, rk45, separation};
use splinx_math::phase::{FixedPoint, fixed_points, nullclines, separatrices};
use splinx_render::effects;

use super::linear::{Look, appearance};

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
        cmd!(
            "math.field",
            "Vector Field",
            [],
            None,
            "{f?: text [u, v] in x, y and t (as math.integrate) | preset?: pendulum|dipole|vortex|saddle|vanDerPol|duffing|predatorPrey (default pendulum), params?: {name: number}, <parameter>?: number, x?, y?, width?: 480, height?: 300 (centred on the first artboard), cx?, cy?, span?: the window (default the preset's, fitted into the box; the height follows the box), time?: t in the formula, spacing?: pt between stream lines (16), bands?: speed bands, slow to fast (5), arrowGap?: pt (110), arrowSize?: pt (5), streak?: pt (18), phase?: pt the streaks have run, draw?: 0–1 (stream lines grown from their seeds), theme?: dark|light, lineWidth?: 1, streamlines?: true, arrows?: true, streaks?: false, quiver?: false, nullclines?: true, separatrices?: true, eigen?: false (each fixed point's eigenvectors, λ > 0 and λ < 0), points?: true, trajectories?: [[x, y], …] (each followed for duration time units, drawn with part draw 0–1), duration?: 20, dt?, background?: true, name?} a phase portrait as a group with an Effect › Mathematics › Vector Field effect, worked out every frame: a clipping window, a background and one member per piece with a Vector Field Part effect (stream lines per speed band, arrows, streaks, quiver, nullclines dashed, separatrices, eigenvectors, trajectories, fixed points: filled stable, open unstable, crossed saddle, dotted centre). Every number is keyable (effect:math.field:/damping, /time, /phase, /draw, /span; effect:math.fieldPart:/draw on a trajectory); one undo step → {id, parts: {name: id}, params: [names f uses], points: [fixed points as math.fixedPoints]}",
            has_doc,
            vector_field
        ),
        cmd!(
            "math.flow",
            "Flowing Particles",
            [],
            None,
            "{ids?: [id] (else a new rectangle: x?, y?, width?: 480, height?: 270, centred on the first artboard) | over?: a math.field group (its field, parameters and window, on a rectangle of its size), f?: text [u, v] (as math.integrate) | preset? (default vortex), params?, <parameter>?: number, cx?, cy?, span?: the window (the preset's, fitted), count?: 3000 (at most 100000), life?: time units between births (3; 0: all born at the start), trail?: time units of tail (0.4; 0: dots), dt?: RK4 step, seed?: 0, seeds?: region|grid|ball|points, ballX?, ballY?, radius? (ball), points?: [[x, y], …], spread? (points), size?: pt head radius (1.4), tailWidth?: pt tail width (1.4), opacity?, colors?: [hex, …] slow to fast, speedMax?: speed at the last colour (0: automatic), blend?: normal|add, fade?: bool, rate?: flow time per second (1), time? (given: no clock), clock?: bool (true: /time gets the expression t), name?} an Effect › Mathematics › Flowing Particles live effect: particles carried by the field, seeded so every frame is the same each time; drawn on the GPU on the canvas and on the CPU in exports. Every number is keyable (effect:math.flow:/count, /trail, /sink); one undo step → {ids, params: [names f uses]}",
            has_doc,
            flow
        ),
        cmd!(
            query "math.streamlines",
            "Stream Lines",
            [],
            None,
            "{f (a plane field [u, v] in x, y and t; see math.integrate) | preset, params?, window?: [x0, y0, x1, y1] (default the preset's, else [-2, -2, 2, 2]), spacing?: data units between lines (a thirtieth of the window), test?: 0.5 (a line stops this many spacings from another), t?: 0} evenly spaced stream lines (Jobard–Lefer), each in the field's direction, at most 2000 → {lines: [polyline], speed: [[|f| at each point]], spacing}",
            always,
            stream
        ),
        cmd!(
            "math.flow3d",
            "Flow in Space",
            [],
            None,
            "{scene?: a threeD.scene group to add to (else a new scene), preset?: lorenz|rossler (default lorenz) | f: text [u, v, w] in x, y, z and t, params?, <parameter>?: number, mode?: trajectory|cloud, start?: [x, y, z], pair?: number | [dx, dy, dz] (a second trajectory that far away; trajectory mode), origin?: [x, y] the scene point at the system's centre (the artboard's), unit?: pt per data unit (lorenz 6, rossler 9), centre?: [x, y, z] data, up?: z|y, dt?, chunks?: 64, fade?: 0.15, trail?: time units shown (0: all; cloud 0.3), count?: 1000 (cloud, at most 5000), radius?: 1 (cloud), seed?, rate?: 1, time? (given: no clock), clock?: bool, orbit?: degrees per second the camera turns (the scene's rotateZ gets an expression of t), rotateX?: -12, rotateZ?: 0, colors?: [hex, hex] (sky, coral), lineWidth?: 1.2, name?} a system in space drawn in a 3D scene by the Effect › Mathematics › Flow in Space effect: a trajectory drawing itself (a fading tail in depth-sorted pieces) or a cloud of comets, through the scene's camera among its members; /time gets the expression t. Keys: effect:math.flow3d:/rho, /time; effect:threeD.scene:/rotateZ; one undo step → {id: the scene, members: {name: id}, params}",
            has_doc,
            flow3d
        ),
        cmd!(
            "math.separationPlot",
            "Separation Plot",
            [],
            None,
            "{x?, y?, width?: 420, height?: 200, preset?: lorenz (default) | rossler | f, params?, <parameter>?: number, start?: [x, y, z] (lorenz: [-8, 7, 27]), delta?: [1e-9, 0, 0], t1?: 30, dt?, yMin?: -10, yMax?: 2 (log10 distance at the bottom and top), slope?: true (the dashed line of growth at the largest Lyapunov exponent), theme?: dark|light, labelSize?: 11, rate?, time? (given: no clock), clock?, name?} the distance between two trajectories that start delta apart, on a log scale against time, drawn up to the Timeline's time by the Effect › Mathematics › Separation Plot effect, with axes, decade and time ticks; one undo step → {id, lyapunov, final: the last log10 distance}",
            has_doc,
            separation_plot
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

/// Colours of a vector field group.
struct FieldTheme {
    bg: &'static str,
    ink: &'static str,
    ramp: [&'static str; 5],
    null_u: &'static str,
    null_v: &'static str,
    pos: &'static str,
    neg: &'static str,
    quiver: &'static str,
}

const FIELD_DARK: FieldTheme = FieldTheme {
    bg: "#08072A",
    ink: "#ECE9FF",
    ramp: ["#3B3990", "#6B67EE", "#9C9AE8", "#1EAAF3", "#BDEBFF"],
    null_u: "#1EAAF3",
    null_v: "#C9C6FF",
    pos: "#1EAAF3",
    neg: "#6B67EE",
    quiver: "#9C9AE8",
};

const FIELD_LIGHT: FieldTheme = FieldTheme {
    bg: "#FFFFFF",
    ink: "#1F1D4A",
    ramp: ["#C3C0F2", "#8C88F0", "#6B67EE", "#1EAAF3", "#0B5E9A"],
    null_u: "#1EAAF3",
    null_v: "#6B67EE",
    pos: "#1EAAF3",
    neg: "#6B67EE",
    quiver: "#8C88F0",
};

/// Colour `i` of `n` along a five-stop ramp, as hex.
pub(crate) fn ramp_at(ramp: &[&str; 5], i: usize, n: usize) -> String {
    let u = if n <= 1 { 1.0 } else { i as f64 / (n - 1) as f64 } * 4.0;
    let k = (u.floor() as usize).min(3);
    let f = u - k as f64;
    let rgb = |h: &str| -> [f64; 3] {
        let h = h.trim_start_matches('#');
        [0, 2, 4].map(|i| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map_or(0.0, f64::from))
    };
    let (a, b) = (rgb(ramp[k]), rgb(ramp[k + 1]));
    let mix = |c: usize| (a[c] * (1.0 - f) + b[c] * f).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", mix(0), mix(1), mix(2))
}

/// The settings of the Vector Field effect that are numbers, with their ranges.
const FIELD_NUMBERS: [(&str, f64, f64); 11] = [
    ("cx", -1e12, 1e12),
    ("cy", -1e12, 1e12),
    ("span", 1e-12, 1e12),
    ("time", -1e9, 1e9),
    ("spacing", 2.0, 1e4),
    ("bands", 1.0, 12.0),
    ("arrowGap", 0.0, 1e5),
    ("arrowSize", 0.0, 1e3),
    ("streak", 0.0, 1e5),
    ("phase", -1e12, 1e12),
    ("draw", 0.0, 1.0),
];

/// The field's text and parameter values a command was given (a preset filled in), and the preset.
fn field_settings(cmd: &str, p: &Value, own: &[&str]) -> Result<(String, serde_json::Map<String, Value>, Option<&'static Preset>)> {
    let (f, pre) = field_of(cmd, p, 2)?;
    let src = match p.get("f") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => format!("[{}]", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
        _ => pre.map(|pr| pr.f.to_string()).unwrap_or_default(),
    };
    if let Some(k) = f.param_names().iter().find(|k| effects::FIELD_KEYS.contains(&k.as_str())) {
        return Err(bad(cmd, format!("f: {k} is one of the effect's own settings; call the parameter something else")));
    }
    let mut vals = serde_json::Map::new();
    for (name, v) in f.param_names().iter().zip(f.params()) {
        // a top-level number of that name wins over params and the preset
        let top = p.get(name.as_str()).and_then(Value::as_f64).filter(|x| x.is_finite());
        vals.insert(name.clone(), json!(top.unwrap_or(*v)));
    }
    if let Some(o) = p.as_object() {
        for k in o.keys() {
            if !own.contains(&k.as_str()) && !FIELD_NUMBERS.iter().any(|n| n.0 == k) && !f.param_names().contains(k) {
                let mut known: Vec<&str> = own.to_vec();
                known.extend(FIELD_NUMBERS.iter().map(|n| n.0));
                known.extend(f.param_names().iter().map(String::as_str));
                return Err(bad(cmd, format!("unknown setting {k} (known: {}; any other name must be a parameter f uses)", known.join(", "))));
            }
        }
    }
    Ok((src, vals, pre))
}

fn vector_field(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.field";
    let mut with_preset;
    let p = if p.get("f").is_none() && p.get("preset").is_none() {
        with_preset = p.clone();
        if !with_preset.is_object() {
            with_preset = json!({});
        }
        with_preset["preset"] = json!("pendulum");
        &with_preset
    } else {
        p
    };
    const OWN: [&str; 24] = [
        "x",
        "y",
        "width",
        "height",
        "f",
        "preset",
        "params",
        "theme",
        "background",
        "streamlines",
        "arrows",
        "streaks",
        "quiver",
        "nullclines",
        "points",
        "eigen",
        "separatrices",
        "trajectories",
        "duration",
        "lineWidth",
        "name",
        "frame",
        "dt",
        "draw",
    ];
    let (src, vals, pre) = field_settings(CMD, p, &OWN)?;
    let theme = match p.get("theme").map(|v| v.as_str()) {
        None | Some(Some("dark")) => &FIELD_DARK,
        Some(Some("light")) => &FIELD_LIGHT,
        _ => return Err(bad(CMD, "theme: dark or light")),
    };
    let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let (w, h) = (f64_or(p, "width", 480.0), f64_or(p, "height", 300.0));
    if !(w >= 1.0 && h >= 1.0 && w < 1e6 && h < 1e6 && w / h <= 1e3 && h / w <= 1e3) {
        return Err(bad(CMD, "width, height: sizes in pt, 1–1000000, neither more than 1000 times the other"));
    }
    let (x, y) = (f64_or(p, "x", centre.x - w / 2.0), f64_or(p, "y", centre.y - h / 2.0));
    if !(x.is_finite() && y.is_finite() && x.abs() < 1e7 && y.abs() < 1e7) {
        return Err(bad(CMD, "x, y: finite positions in pt"));
    }
    let mut given = serde_json::Map::new();
    given.insert("f".into(), json!(src));
    // the window: the preset's, fitted into the box
    let pw = pre.map_or([-2.0, -2.0, 2.0, 2.0], |pr| pr.window);
    let fit_span = (pw[2] - pw[0]).max((pw[3] - pw[1]) * w / h);
    for (k, d) in [("cx", (pw[0] + pw[2]) / 2.0), ("cy", (pw[1] + pw[3]) / 2.0), ("span", fit_span)] {
        given.insert(k.into(), json!(d));
    }
    for (k, lo, hi) in FIELD_NUMBERS {
        if let Some(v) = p.get(k) {
            let x = v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(CMD, format!("{k}: a number {lo}–{hi}")))?;
            given.insert(k.into(), json!(x));
        }
    }
    if let Some(q) = p.get("quiver").and_then(Value::as_f64) {
        given.insert("quiver".into(), json!(q.round().clamp(0.0, 200.0)));
    }
    given.extend(vals.clone());
    let fx = effects::new_effect(effects::FIELD, &Value::Object(given.clone())).ok_or_else(|| bad(CMD, "no Vector Field effect"))?;
    let merged = effects::merged_params(effects::FIELD, &Value::Object(given));
    let bands = merged.get("bands").and_then(Value::as_f64).unwrap_or(5.0).round().clamp(1.0, 12.0) as usize;
    let lw = f64_or(p, "lineWidth", 1.0);
    if !(lw > 0.0 && lw <= 50.0) {
        return Err(bad(CMD, "lineWidth: pt, above 0 and at most 50"));
    }
    let trajectories: Vec<[f64; 2]> = match p.get("trajectories") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                let q: Vec<f64> = v.as_array().map(|q| q.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
                match q.as_slice() {
                    [a, b] => Ok([*a, *b]),
                    _ => Err(bad(CMD, "trajectories: a list of starts [x, y]")),
                }
            })
            .take(64)
            .collect::<Result<_>>()?,
        Some(_) => return Err(bad(CMD, "trajectories: a list of starts [x, y]")),
    };
    let duration = f64_or(p, "duration", 20.0).clamp(0.0, 1e5);
    let dt = f64_or(p, "dt", pre.map_or(0.02, |pr| pr.dt)).clamp(1e-5, 10.0);
    let on = |k: &str, d: bool| bool_or(p, k, d);
    let t = theme;
    let band_colours: Vec<String> = (0..bands).map(|i| ramp_at(&t.ramp, i, bands)).collect();
    let mut members: Vec<(String, Look, Value)> = vec![];
    macro_rules! add {
        ($name:expr, $look:expr, $part:expr $(,)?) => {
            members.push(($name, $look, $part))
        };
    }
    if on("quiver", false) {
        add!("Quiver".into(), Look { stroke: Some((t.quiver, 0.8 * lw, 0.9)), arrow: true, ..Default::default() }, json!({"part": "quiver"}));
    }
    if on("streamlines", true) {
        for (i, c) in band_colours.iter().enumerate() {
            add!(
                format!("Stream lines {}", i + 1),
                Look { stroke: Some((c.as_str(), 0.9 * lw, 1.0)), ..Default::default() },
                json!({"part": "streamlines", "band": i})
            );
        }
    }
    if on("streaks", false) {
        for (i, c) in band_colours.iter().enumerate() {
            add!(
                format!("Streaks {}", i + 1),
                Look { stroke: Some((c.as_str(), 2.2 * lw, 1.0)), ..Default::default() },
                json!({"part": "streaks", "band": i})
            );
        }
    }
    if on("arrows", true) {
        for (i, c) in band_colours.iter().enumerate() {
            add!(format!("Arrows {}", i + 1), Look { fill: Some((c.as_str(), 1.0)), ..Default::default() }, json!({"part": "arrows", "band": i}));
        }
    }
    if on("nullclines", true) {
        add!(
            "Nullcline x' = 0".into(),
            Look { stroke: Some((t.null_u, 1.3 * lw, 1.0)), dash: true, ..Default::default() },
            json!({"part": "nullclineU"})
        );
        add!(
            "Nullcline y' = 0".into(),
            Look { stroke: Some((t.null_v, 1.3 * lw, 1.0)), dash: true, ..Default::default() },
            json!({"part": "nullclineV"})
        );
    }
    if on("separatrices", true) {
        add!("Separatrices".into(), Look { stroke: Some((t.ink, 1.3 * lw, 1.0)), ..Default::default() }, json!({"part": "separatrices"}));
    }
    if on("eigen", false) {
        add!(
            "Eigenvectors λ > 0".into(),
            Look { stroke: Some((t.pos, 2.0 * lw, 1.0)), ..Default::default() },
            json!({"part": "eigen", "sign": "pos"})
        );
        add!(
            "Eigenvectors λ < 0".into(),
            Look { stroke: Some((t.neg, 2.0 * lw, 1.0)), ..Default::default() },
            json!({"part": "eigen", "sign": "neg"})
        );
    }
    for (i, st) in trajectories.iter().enumerate() {
        add!(
            format!("Trajectory {}", i + 1),
            Look { stroke: Some((t.ink, 1.6 * lw, 1.0)), ..Default::default() },
            json!({"part": "trajectory", "start": st, "duration": duration, "dt": dt, "draw": 1.0}),
        );
    }
    if on("points", true) {
        let r = 3.6 * lw.sqrt();
        add!(
            "Unstable points".into(),
            Look { fill: Some((t.bg, 1.0)), stroke: Some((t.ink, 1.2 * lw, 1.0)), ..Default::default() },
            json!({"part": "points", "kind": "unstable", "radius": r})
        );
        add!(
            "Saddles".into(),
            Look { fill: Some((t.bg, 1.0)), stroke: Some((t.ink, 1.2 * lw, 1.0)), ..Default::default() },
            json!({"part": "points", "kind": "saddle", "radius": r})
        );
        add!(
            "Centres".into(),
            Look { fill: Some((t.bg, 1.0)), stroke: Some((t.ink, 1.2 * lw, 1.0)), ..Default::default() },
            json!({"part": "points", "kind": "centre", "radius": r})
        );
        add!(
            "Stable points".into(),
            Look { fill: Some((t.ink, 1.0)), ..Default::default() },
            json!({"part": "points", "kind": "stable", "radius": r})
        );
    }
    let rect = splinx_geom::Rect::new(x, y, x + w, y + h);
    let background = on("background", true);
    let name = p.get("name").and_then(Value::as_str).unwrap_or("Vector field").to_string();
    let parent = s.doc()?.insertion_parent();
    let gid = {
        s.edit("Vector Field", |d, sel| {
            let mut children: Vec<Arc<Node>> = vec![];
            let mut frame = Node::path(d.alloc_id(), PathData::from_bezpath(&splinx_geom::Shape::to_path(&rect, 0.1)), Appearance::default());
            if let NodeKind::Path { clipping, .. } = &mut frame.kind {
                *clipping = true;
            }
            frame.name = Some("Window".into());
            children.push(Arc::new(frame));
            if background {
                let mut bg = Node::path(
                    d.alloc_id(),
                    PathData::from_bezpath(&splinx_geom::Shape::to_path(&rect, 0.1)),
                    appearance(Look { fill: Some((t.bg, 1.0)), ..Default::default() }),
                );
                bg.name = Some("Background".into());
                children.push(Arc::new(bg));
            }
            let c = rect.center();
            for (name, look, part) in &members {
                let mut stub = BezPath::new();
                stub.move_to(c);
                stub.line_to((c.x + 1.0, c.y));
                let mut n = Node::path(d.alloc_id(), PathData::from_bezpath(&stub), appearance(*look));
                n.name = Some(name.clone());
                if let Some(e) = effects::new_effect(effects::FIELD_PART, part) {
                    n.appearance.effects.push(e);
                }
                children.push(Arc::new(n));
            }
            let gid = d.alloc_id();
            let mut g = Node::new(gid, NodeKind::Group { children, clip: true });
            g.name = Some(name.clone());
            g.appearance.effects.push(fx.clone());
            d.insert(parent, usize::MAX, g)?;
            sel.set([gid]);
            Ok(gid)
        })?
    };
    let doc = &s.doc()?.doc;
    let mut parts = serde_json::Map::new();
    if let Some(g) = doc.node(gid) {
        for c in g.children().into_iter().flatten() {
            if let Some(n) = &c.name {
                parts.insert(n.clone(), json!(c.id.0));
            }
        }
    }
    // the fixed points it shows, for the caller
    let portrait = doc.node(gid).and_then(|g| {
        let b = g.geometric_bounds()?;
        effects::Portrait::new(&merged, b)
    });
    let points: Vec<Value> = portrait.map(|pf| pf.points().iter().map(fixed_json).collect()).unwrap_or_default();
    Ok(json!({"id": gid.0, "parts": parts, "params": vals.keys().collect::<Vec<_>>(), "points": points}))
}

/// Is `h` a colour as `#rrggbb`?
pub(crate) fn is_hex(h: &str) -> bool {
    h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The Flowing Particles settings that are numbers, with their ranges.
const FLOW_NUMBERS: [(&str, f64, f64); 18] = [
    ("cx", -1e12, 1e12),
    ("cy", -1e12, 1e12),
    ("span", 1e-12, 1e12),
    ("time", -1e9, 1e9),
    ("rate", -1e6, 1e6),
    ("count", 0.0, 100_000.0),
    ("life", 0.0, 1e6),
    ("trail", 0.0, 1e6),
    ("dt", 1e-5, 100.0),
    ("seed", 0.0, 1e15),
    ("ballX", -1e12, 1e12),
    ("ballY", -1e12, 1e12),
    ("radius", 0.0, 1e12),
    ("spread", 0.0, 1e12),
    ("size", 0.0, 200.0),
    ("tailWidth", 0.0, 200.0),
    ("opacity", 0.0, 1.0),
    ("speedMax", 0.0, 1e12),
];

fn flow(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.flow";
    let mut q = p.clone();
    if !q.is_object() {
        q = json!({});
    }
    // over a vector field group: its field, parameters and window, on a rectangle of its size
    let mut inherited = serde_json::Map::new();
    if let Some(over) = p.get("over") {
        let id = NodeId(over.as_u64().ok_or_else(|| bad(CMD, "over: the id of a vector field group"))?);
        let doc = &s.doc()?.doc;
        let g = doc.node(id).ok_or_else(|| bad(CMD, format!("no object {}", id.0)))?;
        let fx = g.appearance.effects.iter().rev().find(|e| e.id == effects::FIELD).ok_or_else(|| bad(CMD, "over: a group made by math.field"))?;
        let b = g.geometric_bounds().ok_or_else(|| bad(CMD, "over: the group is empty"))?;
        let fp = effects::merged_params(effects::FIELD, &fx.params);
        let field = effects::field_of(&fp).map_err(|e| bad(CMD, e))?;
        inherited.insert("f".into(), fp["f"].clone());
        for k in ["cx", "cy", "span"] {
            inherited.insert(k.into(), fp[k].clone());
        }
        for n in field.param_names() {
            inherited.insert(n.clone(), fp.get(n).cloned().unwrap_or(json!(0.0)));
        }
        if p.get("ids").is_none() {
            for (k, v) in [("x", b.x0), ("y", b.y0), ("width", b.width()), ("height", b.height())] {
                if q.get(k).is_none() {
                    q[k] = json!(v);
                }
            }
        }
        if q.get("f").is_none() && q.get("preset").is_none() {
            q["f"] = inherited["f"].clone();
        }
    }
    if q.get("f").is_none() && q.get("preset").is_none() && p.get("ids").is_none() {
        q["preset"] = json!("vortex");
    }
    let mut given = serde_json::Map::new();
    let mut uses: Vec<String> = vec![];
    if q.get("f").is_some() || q.get("preset").is_some() {
        let (f, pre) = field_of(CMD, &q, 2)?;
        if let Some(k) = f.param_names().iter().find(|k| effects::FLOW_KEYS.contains(&k.as_str()) || *k == "fade") {
            return Err(bad(CMD, format!("f: {k} is one of the effect's own settings; call the parameter something else")));
        }
        let src = match q.get("f") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(a)) => format!("[{}]", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
            _ => pre.map(|pr| pr.f.to_string()).unwrap_or_default(),
        };
        given.insert("f".into(), json!(src));
        for (n, v) in f.param_names().iter().zip(f.params()) {
            let top = q.get(n.as_str()).and_then(Value::as_f64).filter(|x| x.is_finite());
            let from_group = inherited.get(n).and_then(Value::as_f64).filter(|_| p.get("params").and_then(|m| m.get(n)).is_none());
            given.insert(n.clone(), json!(top.or(from_group).unwrap_or(*v)));
            uses.push(n.clone());
        }
        if let Some(pr) = pre.filter(|_| p.get("over").is_none()) {
            let pw = pr.window;
            given.insert("cx".into(), json!((pw[0] + pw[2]) / 2.0));
            given.insert("cy".into(), json!((pw[1] + pw[3]) / 2.0));
            let (w, h) = (f64_or(&q, "width", 480.0), f64_or(&q, "height", 270.0));
            given.insert("span".into(), json!((pw[2] - pw[0]).max((pw[3] - pw[1]) * w / h.max(1e-9))));
            if q.get("dt").is_none() {
                given.insert("dt".into(), json!(pr.dt));
            }
        }
    }
    for k in ["cx", "cy", "span"] {
        if let Some(v) = inherited.get(k) {
            given.insert(k.into(), v.clone());
        }
    }
    const OWN: [&str; 16] =
        ["ids", "over", "x", "y", "width", "height", "f", "preset", "params", "seeds", "blend", "colors", "points", "fade", "clock", "name"];
    if let Some(o) = q.as_object() {
        for (k, v) in o {
            if let Some((_, lo, hi)) = FLOW_NUMBERS.iter().find(|n| n.0 == k) {
                let x = v.as_f64().filter(|x| (*lo..=*hi).contains(x)).ok_or_else(|| bad(CMD, format!("{k}: a number {lo}–{hi}")))?;
                given.insert(k.clone(), json!(x));
            } else if !OWN.contains(&k.as_str()) && !uses.contains(k) {
                let known: Vec<&str> = OWN.iter().copied().chain(FLOW_NUMBERS.iter().map(|n| n.0)).collect();
                return Err(bad(CMD, format!("unknown setting {k} (known: {}; any other name must be a parameter f uses)", known.join(", "))));
            }
        }
    }
    if let Some(v) = q.get("seeds") {
        let ok = ["region", "grid", "ball", "points"];
        given.insert("seeds".into(), json!(v.as_str().filter(|s| ok.contains(s)).ok_or_else(|| bad(CMD, "seeds: region, grid, ball or points"))?));
    }
    if let Some(v) = q.get("blend") {
        given.insert("blend".into(), json!(v.as_str().filter(|s| ["normal", "add"].contains(s)).ok_or_else(|| bad(CMD, "blend: normal or add"))?));
    }
    if let Some(v) = q.get("fade") {
        given.insert("fade".into(), json!(v.as_bool().ok_or_else(|| bad(CMD, "fade: true or false"))?));
    }
    if let Some(v) = q.get("colors") {
        let ok = v.as_array().is_some_and(|a| !a.is_empty() && a.len() <= 16 && a.iter().all(|c| c.as_str().is_some_and(is_hex)));
        if !ok {
            return Err(bad(CMD, "colors: 1–16 colours as hex, slow to fast"));
        }
        given.insert("colors".into(), v.clone());
    }
    if let Some(v) = q.get("points") {
        let ok = v.as_array().is_some_and(|a| {
            a.len() <= 10_000
                && a.iter().all(|q| q.as_array().is_some_and(|q| q.len() == 2 && q.iter().all(|x| x.as_f64().is_some_and(f64::is_finite))))
        });
        if !ok {
            return Err(bad(CMD, "points: a list of [x, y] (at most 10000)"));
        }
        given.insert("points".into(), v.clone());
    }
    let clock = bool_or(&q, "clock", q.get("time").is_none());
    let label = "Flowing Particles";
    let targets = super::math::one_step(s, label, |s| {
        let targets = super::math::targets_or_rect(s, CMD, &q, (480.0, 270.0))?;
        super::math::put_effect(s, label, &targets, effects::FLOW, &given)?;
        if clock {
            s.edit(label, |d, _| {
                let a = d.animation.get_or_insert_with(Default::default);
                let prop = splinx_doc::animation::Prop::Effect { effect: effects::FLOW.into(), param: "/time".into() };
                for id in &targets {
                    a.track_mut(*id, &prop).expr = Some("t".into());
                }
                Ok(())
            })?;
        }
        if let Some(name) = q.get("name").and_then(Value::as_str) {
            let name = name.to_string();
            s.edit(label, |d, _| {
                for id in &targets {
                    if let Some(n) = d.node_mut(*id) {
                        n.name = Some(name.clone());
                    }
                }
                Ok(())
            })?;
        }
        Ok(targets)
    })?;
    Ok(json!({"ids": targets.iter().map(|i| i.0).collect::<Vec<_>>(), "params": uses}))
}

/// The Flow in Space settings that are numbers, with their ranges.
const FLOW3D_NUMBERS: [(&str, f64, f64); 11] = [
    ("time", -1e9, 1e9),
    ("rate", -1e6, 1e6),
    ("dt", 1e-5, 10.0),
    ("unit", 1e-6, 1e6),
    ("chunks", 1.0, 512.0),
    ("fade", 0.0, 1.0),
    ("trail", 0.0, 1e6),
    ("count", 0.0, 5000.0),
    ("radius", 0.0, 1e9),
    ("seed", 0.0, 1e15),
    ("lineWidth", 0.01, 50.0),
];

/// Where a preset in space sits in a scene: the data point at the scene's middle, and pt per data unit.
fn space_fit(name: &str) -> ([f64; 3], f64) {
    match name {
        "rossler" => ([1.0, -1.0, 4.0], 9.0),
        _ => ([0.0, 0.0, 25.0], 6.0),
    }
}

fn point3(cmd: &str, p: &Value, key: &str) -> Result<Option<[f64; 3]>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => point_of(cmd, v, key).map(Some),
    }
}

fn flow3d(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.flow3d";
    let mut q = if p.is_object() { p.clone() } else { json!({}) };
    if q.get("f").is_none() && q.get("preset").is_none() {
        q["preset"] = json!("lorenz");
    }
    let (f, pre) = field_of(CMD, &q, 3)?;
    if let Some(k) = f.param_names().iter().find(|k| effects::FLOW3D_KEYS.contains(&k.as_str())) {
        return Err(bad(CMD, format!("f: {k} is one of the effect's own settings; call the parameter something else")));
    }
    let src = match q.get("f") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => format!("[{}]", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
        _ => pre.map(|pr| pr.f.to_string()).unwrap_or_default(),
    };
    let mut given = serde_json::Map::new();
    given.insert("f".into(), json!(src));
    let mut uses = vec![];
    for (n, v) in f.param_names().iter().zip(f.params()) {
        let top = q.get(n.as_str()).and_then(Value::as_f64).filter(|x| x.is_finite());
        given.insert(n.clone(), json!(top.unwrap_or(*v)));
        uses.push(n.clone());
    }
    let (centre, unit) = space_fit(pre.map_or("", |pr| pr.name));
    given.insert("centre".into(), json!(point3(CMD, &q, "centre")?.unwrap_or(centre)));
    given.insert("unit".into(), json!(unit));
    if let Some(pr) = pre {
        given.insert("dt".into(), json!(pr.dt));
    }
    let start = point3(CMD, &q, "start")?.or(pre.map(|pr| pr.start)).unwrap_or([0.1, 0.0, 0.0]);
    given.insert("start".into(), json!(start));
    match q.get("mode").map(|v| v.as_str()) {
        None => {}
        Some(Some(m @ ("trajectory" | "cloud"))) => {
            given.insert("mode".into(), json!(m));
        }
        _ => return Err(bad(CMD, "mode: trajectory or cloud")),
    }
    match q.get("up").map(|v| v.as_str()) {
        None => {}
        Some(Some(u @ ("y" | "z"))) => {
            given.insert("up".into(), json!(u));
        }
        _ => return Err(bad(CMD, "up: y or z")),
    }
    const OWN: [&str; 17] = [
        "scene", "f", "preset", "params", "mode", "start", "centre", "up", "pair", "orbit", "rotateX", "rotateZ", "colors", "theme", "name", "clock",
        "origin",
    ];
    if let Some(o) = q.as_object() {
        for (k, v) in o {
            if let Some((_, lo, hi)) = FLOW3D_NUMBERS.iter().find(|n| n.0 == k) {
                let x = v.as_f64().filter(|x| (*lo..=*hi).contains(x)).ok_or_else(|| bad(CMD, format!("{k}: a number {lo}–{hi}")))?;
                if k != "lineWidth" {
                    given.insert(k.clone(), json!(x));
                }
            } else if !OWN.contains(&k.as_str()) && !uses.contains(k) {
                let known: Vec<&str> = OWN.iter().copied().chain(FLOW3D_NUMBERS.iter().map(|n| n.0)).collect();
                return Err(bad(CMD, format!("unknown setting {k} (known: {}; any other name must be a parameter f uses)", known.join(", "))));
            }
        }
    }
    // a second trajectory from start + delta
    let pair = match q.get("pair") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => Some([n.as_f64().unwrap_or(0.0), 0.0, 0.0]),
        Some(v) => Some(point_of(CMD, v, "pair")?),
    };
    let colors: Vec<String> = match q.get("colors") {
        None => vec!["#1EAAF3".into(), "#FF9C84".into()],
        Some(v) => {
            let list: Option<Vec<String>> =
                v.as_array().map(|a| a.iter().filter_map(Value::as_str).filter(|h| is_hex(h)).map(str::to_string).collect());
            list.filter(|l| !l.is_empty() && l.len() == v.as_array().map_or(0, Vec::len)).ok_or_else(|| bad(CMD, "colors: a list of hex colours"))?
        }
    };
    let lw = f64_or(&q, "lineWidth", 1.2);
    let orbit = match q.get("orbit") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_f64()
                .filter(|x| x.is_finite() && x.abs() <= 3600.0)
                .ok_or_else(|| bad(CMD, "orbit: degrees per second the camera turns, −3600–3600"))?,
        ),
    };
    let scene = id_param(&q, "scene");
    if let Some(sc) = scene {
        let n = s.doc()?.doc.node(sc).ok_or_else(|| bad(CMD, format!("no object {}", sc.0)))?;
        if !n.appearance.effects.iter().any(|e| e.id == "threeD.scene") {
            return Err(bad(CMD, "scene: a group with a 3D scene effect"));
        }
    }
    let origin = match (point3(CMD, &q, "origin")?, scene.and_then(|sc| s.doc().ok()?.doc.node(sc)?.geometric_bounds())) {
        (Some(o), _) => splinx_geom::Point::new(o[0], o[1]),
        (None, Some(r)) => r.center(),
        (None, None) => s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default(),
    };
    given.insert("origin".into(), json!([origin.x, origin.y, 0.0]));
    let rx = f64_or(&q, "rotateX", -12.0);
    let rz = f64_or(&q, "rotateZ", 0.0);
    let scene_fx = effects::new_effect("threeD.scene", &json!({"rotateX": rx, "rotateY": 0.0, "rotateZ": rz, "perspective": 0.0, "shadows": false}))
        .ok_or_else(|| bad(CMD, "no 3D scene effect"))?;
    let mut starts = vec![("Trajectory".to_string(), start, colors[0].clone())];
    if let Some(d) = pair {
        starts[0].0 = "Trajectory A".into();
        starts.push((
            "Trajectory B".into(),
            [start[0] + d[0], start[1] + d[1], start[2] + d[2]],
            colors.get(1).cloned().unwrap_or_else(|| colors[0].clone()),
        ));
    }
    if given.get("mode").and_then(Value::as_str) == Some("cloud") {
        starts.truncate(1);
        starts[0].0 = "Cloud".into();
    }
    // the frame keeps the camera still while the lines grow: an unpainted square about the origin
    let reach = given.get("unit").and_then(Value::as_f64).unwrap_or(6.0) * 28.0;
    let clock = bool_or(&q, "clock", q.get("time").is_none());
    let name = q
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(if pre.is_some_and(|p| p.name == "rossler") { "Rössler attractor" } else { "Lorenz attractor" })
        .to_string();
    let parent = s.doc()?.insertion_parent();
    let label = "Flow in Space";
    let (gid, members) = s.edit(label, |d, sel| {
        let mut children: Vec<Arc<Node>> = vec![];
        let mut members = serde_json::Map::new();
        if scene.is_none() {
            let mut frame = BezPath::new();
            frame.move_to((origin.x - reach, origin.y - reach));
            frame.line_to((origin.x + reach, origin.y - reach));
            frame.line_to((origin.x + reach, origin.y + reach));
            frame.line_to((origin.x - reach, origin.y + reach));
            frame.close_path();
            let mut fr = Node::path(d.alloc_id(), PathData::from_bezpath(&frame), Appearance::default());
            fr.name = Some("Frame".into());
            children.push(Arc::new(fr));
        }
        for (nm, st, col) in &starts {
            let mut params = given.clone();
            params.insert("start".into(), json!(st));
            let fx =
                effects::new_effect(effects::FLOW3D, &Value::Object(params)).ok_or_else(|| EngineError::Other("no Flow in Space effect".into()))?;
            let mut stub = BezPath::new();
            stub.move_to(origin);
            stub.line_to(origin + splinx_geom::Vec2::new(1.0, 0.0));
            let id = d.alloc_id();
            let mut nd =
                Node::path(id, PathData::from_bezpath(&stub), appearance(Look { stroke: Some((col.as_str(), lw, 1.0)), ..Default::default() }));
            nd.name = Some(nm.clone());
            nd.appearance.effects.push(fx);
            members.insert(nm.clone(), json!(id.0));
            children.push(Arc::new(nd));
        }
        let ids: Vec<splinx_doc::NodeId> = members.values().filter_map(Value::as_u64).map(splinx_doc::NodeId).collect();
        let gid = match scene {
            Some(sc) => {
                let g = d.node_mut(sc).ok_or(EngineError::NoNode(sc))?;
                if let Some(ch) = g.children_mut() {
                    ch.extend(children);
                }
                sc
            }
            None => {
                let gid = d.alloc_id();
                let mut g = Node::new(gid, NodeKind::Group { children, clip: false });
                g.name = Some(name.clone());
                g.appearance.effects.push(scene_fx.clone());
                d.insert(parent, usize::MAX, g)?;
                gid
            }
        };
        let a = d.animation.get_or_insert_with(Default::default);
        if clock {
            let prop = splinx_doc::animation::Prop::Effect { effect: effects::FLOW3D.into(), param: "/time".into() };
            for id in &ids {
                a.track_mut(*id, &prop).expr = Some("t".into());
            }
        }
        if let Some(deg) = orbit {
            let prop = splinx_doc::animation::Prop::Effect { effect: "threeD.scene".into(), param: "/rotateZ".into() };
            a.track_mut(gid, &prop).expr = Some(format!("{rz} + t * {deg}"));
        }
        sel.set([gid]);
        Ok((gid, members))
    })?;
    Ok(json!({"id": gid.0, "members": members, "params": uses}))
}

fn separation_plot(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.separationPlot";
    let mut q = if p.is_object() { p.clone() } else { json!({}) };
    if q.get("f").is_none() && q.get("preset").is_none() {
        q["preset"] = json!("lorenz");
    }
    let (f, pre) = field_of(CMD, &q, 0)?;
    if let Some(k) = f.param_names().iter().find(|k| effects::SEPARATION_KEYS.contains(&k.as_str())) {
        return Err(bad(CMD, format!("f: {k} is one of the effect's own settings; call the parameter something else")));
    }
    let src = match q.get("f") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => format!("[{}]", a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
        _ => pre.map(|pr| pr.f.to_string()).unwrap_or_default(),
    };
    let mut given = serde_json::Map::new();
    given.insert("f".into(), json!(src));
    for (n, v) in f.param_names().iter().zip(f.params()) {
        given.insert(n.clone(), json!(q.get(n.as_str()).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(*v)));
    }
    if let Some(pr) = pre {
        given.insert("dt".into(), json!(pr.dt));
        if pr.name == "lorenz" {
            given.insert("start".into(), json!([-8.0, 7.0, 27.0]));
        } else {
            given.insert("start".into(), json!(pr.start));
        }
    }
    if let Some(v) = point3(CMD, &q, "start")? {
        given.insert("start".into(), json!(v));
    }
    if let Some(v) = point3(CMD, &q, "delta")? {
        given.insert("delta".into(), json!(v));
    }
    for (k, lo, hi) in
        [("t1", 1e-6, 1e5), ("dt", 1e-5, 10.0), ("yMin", -300.0, 300.0), ("yMax", -300.0, 300.0), ("rate", -1e6, 1e6), ("time", -1e9, 1e9)]
    {
        if let Some(v) = q.get(k) {
            given.insert(k.into(), json!(v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(CMD, format!("{k}: a number {lo}–{hi}")))?));
        }
    }
    let merged = effects::merged_params(effects::SEPARATION_PLOT, &Value::Object(given.clone()));
    let num = |k: &str| merged.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (t1, y_lo, y_hi) = (num("t1"), num("yMin"), num("yMax"));
    if y_hi <= y_lo {
        return Err(bad(CMD, "yMin, yMax: yMin below yMax"));
    }
    let theme = match q.get("theme").map(|v| v.as_str()) {
        None | Some(Some("dark")) => &FIELD_DARK,
        Some(Some("light")) => &FIELD_LIGHT,
        _ => return Err(bad(CMD, "theme: dark or light")),
    };
    let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let (w, h) = (f64_or(&q, "width", 420.0), f64_or(&q, "height", 200.0));
    if !(w >= 40.0 && h >= 40.0 && w < 1e5 && h < 1e5) {
        return Err(bad(CMD, "width, height: pt, 40–100000"));
    }
    let (x, y) = (f64_or(&q, "x", centre.x - w / 2.0), f64_or(&q, "y", centre.y - h / 2.0));
    let clock = bool_or(&q, "clock", q.get("time").is_none());
    let slope = bool_or(&q, "slope", true);
    let size = f64_or(&q, "labelSize", 11.0).clamp(4.0, 72.0);
    let plot = splinx_geom::Rect::new(x, y, x + w, y + h);
    let t = theme;
    let label = "Separation Plot";
    let parent = s.doc()?.insertion_parent();
    let gid = super::math::one_step(s, label, |s| {
        let mut ids: Vec<u64> = vec![];
        let mut axes = BezPath::new();
        axes.move_to((x, y));
        axes.line_to((x, y + h));
        axes.line_to((x + w, y + h));
        // decades every 2 (or 1 when few), seconds at a round step
        let dec = if y_hi - y_lo > 8.0 { 2 } else { 1 };
        let mut labels: Vec<(f64, f64, String)> = vec![];
        let mut k = y_lo.ceil() as i64;
        while (k as f64) <= y_hi {
            if k.rem_euclid(dec) == 0 {
                let yy = y + h - h * (k as f64 - y_lo) / (y_hi - y_lo);
                axes.move_to((x - 4.0, yy));
                axes.line_to((x, yy));
                labels.push((x - 8.0 - size * 2.2, yy + size * 0.35, format!("1e{k}")));
            }
            k += 1;
        }
        let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0].into_iter().find(|s| t1 / s <= 8.0).unwrap_or(t1 / 6.0);
        let mut tt = 0.0;
        while tt <= t1 + 1e-9 {
            let xx = x + w * tt / t1;
            axes.move_to((xx, y + h));
            axes.line_to((xx, y + h + 4.0));
            labels.push((xx - size * 0.3, y + h + 6.0 + size, format!("{}", tt)));
            tt += step;
        }
        let axes_id = s.edit(label, |d, _| {
            let id = d.alloc_id();
            let mut n = Node::path(id, PathData::from_bezpath(&axes), appearance(Look { stroke: Some((t.quiver, 1.0, 1.0)), ..Default::default() }));
            n.name = Some("Axes".into());
            d.insert(parent, usize::MAX, n)?;
            Ok(id)
        })?;
        ids.push(axes_id.0);
        for (lx, ly, text) in labels {
            let r = s.execute("text.create", &json!({"x": lx, "y": ly, "text": text, "size": size, "color": t.quiver}))?;
            ids.extend(r.get("id").and_then(Value::as_u64));
        }
        let mut curve_ids = vec![];
        for (nm, show, col, dash) in [("Distance", "distance", t.pos, false), ("Lyapunov slope", "slope", t.null_v, true)] {
            if show == "slope" && !slope {
                continue;
            }
            let mut params = given.clone();
            params.insert("show".into(), json!(show));
            let fx = effects::new_effect(effects::SEPARATION_PLOT, &Value::Object(params)).ok_or_else(|| bad(CMD, "no Separation Plot effect"))?;
            let id = s.edit(label, |d, _| {
                let id = d.alloc_id();
                let mut n = Node::path(
                    id,
                    PathData::from_bezpath(&splinx_geom::Shape::to_path(&plot, 0.1)),
                    appearance(Look { stroke: Some((col, if dash { 1.0 } else { 1.6 }, 1.0)), dash, ..Default::default() }),
                );
                n.name = Some(nm.into());
                n.appearance.effects.push(fx.clone());
                d.insert(parent, usize::MAX, n)?;
                Ok(id)
            })?;
            curve_ids.push(id);
            ids.push(id.0);
        }
        if clock {
            s.edit(label, |d, _| {
                let a = d.animation.get_or_insert_with(Default::default);
                let prop = splinx_doc::animation::Prop::Effect { effect: effects::SEPARATION_PLOT.into(), param: "/time".into() };
                for id in &curve_ids {
                    a.track_mut(*id, &prop).expr = Some("t".into());
                }
                Ok(())
            })?;
        }
        let g = s.execute("object.group", &json!({"ids": ids}))?;
        let gid = g.get("id").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "the plot wasn't grouped"))?;
        let name = q.get("name").and_then(Value::as_str).unwrap_or("Separation").to_string();
        s.edit(label, |d, _| {
            if let Some(n) = d.node_mut(splinx_doc::NodeId(gid)) {
                n.name = Some(name.clone());
            }
            Ok(())
        })?;
        Ok(gid)
    })?;
    let mut sp = merged.clone();
    sp["show"] = json!("slope");
    let (d, lambda) = effects::separation_curve(&sp).unwrap_or_default();
    Ok(json!({
        "id": gid,
        "lyapunov": if lambda.is_finite() { json!(lambda) } else { Value::Null },
        "final": d.last().map(|x| x.1),
    }))
}

fn stream(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.streamlines";
    let (f, pre) = field_of(CMD, p, 2)?;
    let win = if p.get("window").is_some() {
        super::math::window(CMD, p, "window")?
    } else {
        pre.filter(|pr| pr.dim == 2).map_or([-2.0, -2.0, 2.0, 2.0], |pr| pr.window)
    };
    let size = (win[2] - win[0]).max(win[3] - win[1]);
    let sep = num_in(CMD, p, "spacing", size / 30.0, size * 1e-4, size)?;
    let test = num_in(CMD, p, "test", 0.5, 0.05, 1.0)?;
    let t = num_in(CMD, p, "t", 0.0, -1e9, 1e9)?;
    let mut o = splinx_math::stream::StreamOptions::new(sep);
    o.test = test;
    o.max_lines = 2000;
    let mut s = vec![];
    let lines = splinx_math::stream::streamlines(
        &mut |q| {
            let v = f.at([q[0], q[1], 0.0], t, &mut s);
            [v[0], v[1]]
        },
        win,
        &o,
    );
    Ok(json!({
        "lines": lines.iter().map(|l| json!(l.pts)).collect::<Vec<_>>(),
        "speed": lines.iter().map(|l| json!(l.speed)).collect::<Vec<_>>(),
        "spacing": sep,
    }))
}

#[cfg(test)]
mod tests {
    use splinx_doc::NodeId;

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

    #[test]
    fn a_vector_field_group_draws_its_portrait() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 480, "height": 300})).unwrap();
        let r = s.execute("math.field", &json!({"x": 0, "y": 0, "trajectories": [[0.5, 2.3]], "eigen": true, "streaks": true})).unwrap();
        assert_eq!(r["points"].as_array().unwrap().len(), 5, "{r}");
        assert_eq!(r["params"], json!(["damping"]));
        let g = NodeId(r["id"].as_u64().unwrap());
        let parts = r["parts"].as_object().unwrap();
        for name in [
            "Window",
            "Background",
            "Stream lines 1",
            "Stream lines 5",
            "Arrows 3",
            "Streaks 2",
            "Nullcline x' = 0",
            "Separatrices",
            "Eigenvectors λ > 0",
            "Trajectory 1",
            "Saddles",
            "Stable points",
        ] {
            assert!(parts.contains_key(name), "{name} missing: {r}");
        }
        let n = s.doc().unwrap().doc.node(g).cloned().unwrap();
        let art = effects::evaluate_container(&n).unwrap();
        let drawn = |name: &str| {
            let id = NodeId(parts[name].as_u64().unwrap());
            fn find(n: &Node, id: NodeId) -> Option<&Node> {
                if n.id == id {
                    return Some(n);
                }
                n.children().into_iter().flatten().find_map(|c| find(c, id))
            }
            find(&art, id).and_then(|m| m.geometric_bounds()).map_or(0.0, |b| b.width() * b.height())
        };
        for name in ["Stream lines 1", "Stream lines 5", "Arrows 5", "Nullcline y' = 0", "Separatrices", "Saddles", "Stable points", "Trajectory 1"] {
            assert!(drawn(name) > 10.0, "{name} draws nothing");
        }
        // a keyed parameter changes the picture: no damping turns the spirals into centres
        let before = drawn("Stable points");
        s.execute("effect.setParams", &json!({"ids": [g.0], "index": 0, "params": {"damping": 0.0}})).unwrap();
        let n = s.doc().unwrap().doc.node(g).cloned().unwrap();
        assert_eq!(n.appearance.effects[0].params["damping"], json!(0.0));
        let art2 = effects::evaluate_container(&n).unwrap();
        let centres = NodeId(parts["Centres"].as_u64().unwrap());
        let b = art2.children().into_iter().flatten().find(|c| c.id == centres).and_then(|m| m.geometric_bounds());
        assert!(b.is_some_and(|b| b.width() > 1.0), "centres with no damping");
        assert!(before > 0.0);
        // undo removes the whole group in one step
        let mut undos = 0;
        while s.doc().unwrap().doc.node(g).is_some() && undos < 3 {
            s.execute("edit.undo", &json!({})).unwrap();
            undos += 1;
        }
        assert!(s.doc().unwrap().doc.node(g).is_none());
        // errors
        for (q, needle) in [
            (json!({"preset": "lorenz"}), "a system in space"),
            (json!({"f": "[y, -x*span]"}), "own settings"),
            (json!({"preset": "pendulum", "wobble": 1}), "unknown setting wobble"),
            (json!({"preset": "pendulum", "bands": 40}), "bands"),
        ] {
            let e = s.execute("math.field", &q).unwrap_err().to_string();
            assert!(e.contains(needle), "{e}");
        }
    }

    /// The frames of a document as PPM bodies (w × h).
    fn frames(s: &mut Session, tag: &str, w: usize, h: usize) -> Vec<Vec<u8>> {
        let dir = std::env::temp_dir().join(format!("splinx-flows-{tag}-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1})).unwrap();
        let n = r["frames"].as_u64().or_else(|| r["count"].as_u64()).unwrap_or(0) as usize;
        let mut out = vec![];
        for k in 0..n.max(1) {
            let f = std::fs::read(dir.join(format!("f-{:05}.ppm", k + 1))).unwrap();
            out.push(f[f.len() - w * h * 3..].to_vec());
        }
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn particles_flow_with_the_timeline_and_frames_reproduce() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 96, "height": 54})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 96, "height": 54, "appearance": {"fill": "#08072A", "stroke": null}})).unwrap();
        let r = s.execute("math.flow", &json!({"x": 0, "y": 0, "width": 96, "height": 54, "count": 400, "size": 1.5})).unwrap();
        assert_eq!(r["params"], json!(["core", "sink"]));
        let id = NodeId(r["ids"][0].as_u64().unwrap());
        // the rectangle's width sizes the box, not the comets' tails
        let fx = s.doc().unwrap().doc.node(id).unwrap().appearance.effects.iter().find(|e| e.id == effects::FLOW).cloned().unwrap();
        assert!(fx.params.get("width").is_none());
        assert!(fx.params.get("tailWidth").is_none_or(|v| *v == json!(1.4)), "{}", fx.params);
        // the clock is the Timeline's time
        let a = s.doc().unwrap().doc.animation.as_deref().unwrap().tracks.iter().any(|t| t.node == id && t.expr.as_deref() == Some("t"));
        assert!(a);
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        let f1 = frames(&mut s, "a", 96, 54);
        assert!(f1.len() >= 2);
        assert_ne!(f1[0], f1[1], "the particles moved");
        // lit pixels over the dark background
        assert!(f1[1].chunks(3).filter(|c| c != &[8, 7, 42]).count() > 100);
        // the same frames again, exactly
        assert_eq!(frames(&mut s, "b", 96, 54), f1);
        // over a vector field group: its field and window
        let g = s.execute("math.field", &json!({"x": 0, "y": 0, "width": 96, "height": 54, "preset": "dipole"})).unwrap();
        let r = s.execute("math.flow", &json!({"over": g["id"], "count": 100, "trail": 0.2})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(r["ids"][0].as_u64().unwrap())).cloned().unwrap();
        let fx = n.appearance.effects.iter().find(|e| e.id == effects::FLOW).unwrap();
        assert_eq!(fx.params["d"], json!(1.0));
        assert!(fx.params["f"].as_str().unwrap().contains("sqrt"));
        // errors
        for (q, needle) in [
            (json!({"preset": "lorenz"}), "a system in space"),
            (json!({"preset": "vortex", "count": 1e7}), "count"),
            (json!({"preset": "vortex", "seeds": "edge"}), "seeds"),
            (json!({"preset": "vortex", "colors": ["red"]}), "colors"),
            (json!({"preset": "vortex", "wobble": 2}), "unknown setting"),
            (json!({"over": 1}), "math.field"),
        ] {
            let e = s.execute("math.flow", &q).unwrap_err().to_string();
            assert!(e.contains(needle), "{e}");
        }
    }

    #[test]
    fn an_attractor_in_a_scene_and_its_separation() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 640, "height": 360})).unwrap();
        let r = s.execute("math.flow3d", &json!({"preset": "lorenz", "pair": 1e-5, "orbit": 12, "time": 8})).unwrap();
        let g = NodeId(r["id"].as_u64().unwrap());
        let members = r["members"].as_object().unwrap();
        assert_eq!(members.len(), 2);
        assert_eq!(r["params"], json!(["sigma", "rho", "beta"]));
        let doc = s.doc().unwrap().doc.clone();
        let anim = doc.animation.as_deref().unwrap();
        assert!(anim.tracks.iter().any(|t| t.node == g && t.expr.as_deref() == Some("0 + t * 12")));
        // time was given: no clock
        assert!(!anim.tracks.iter().any(|t| t.expr.as_deref() == Some("t")));
        let n = doc.node(g).cloned().unwrap();
        let art = effects::three_d_art(&n).unwrap();
        let mut lines = 0;
        art.walk(&mut |m: &Node| {
            if matches!(m.kind, NodeKind::Path { .. }) && m.appearance.stroke().is_some() {
                lines += 1;
            }
        });
        assert!(lines >= 100, "{lines} lines drawn");
        // a cloud of the Rössler system, the clock on t
        let r = s.execute("math.flow3d", &json!({"preset": "rossler", "mode": "cloud", "count": 50})).unwrap();
        assert_eq!(r["members"].as_object().unwrap().len(), 1);
        let id = NodeId(r["members"]["Cloud"].as_u64().unwrap());
        assert!(s.doc().unwrap().doc.animation.as_deref().unwrap().tracks.iter().any(|t| t.node == id && t.expr.as_deref() == Some("t")));
        for (q, needle) in [(json!({"preset": "pendulum"}), "a plane field"), (json!({"mode": "swirl"}), "mode"), (json!({"orbit": 1e9}), "orbit")] {
            let e = s.execute("math.flow3d", &q).unwrap_err().to_string();
            assert!(e.contains(needle), "{e}");
        }
        // the separation plot
        let r = s.execute("math.separationPlot", &json!({"x": 20, "y": 20, "width": 400, "height": 180, "t1": 25})).unwrap();
        assert!((r["lyapunov"].as_f64().unwrap() - 0.906).abs() < 0.1, "{r}");
        assert!(r["final"].as_f64().unwrap() > 0.0);
        let g = s.doc().unwrap().doc.node(NodeId(r["id"].as_u64().unwrap())).cloned().unwrap();
        assert!(g.children().unwrap().len() > 8, "axes, labels and two curves");
        let e = s.execute("math.separationPlot", &json!({"yMin": 3, "yMax": 1})).unwrap_err().to_string();
        assert!(e.contains("yMin"));
    }
}
