//! Flow in space (`math.flow3d`): a system x' = f(x, y, z, t) as a member of a 3D scene, drawn as a trajectory that
//! draws itself or as a cloud of comets, through the scene's camera and among its solids and labels by depth.
//!
//! The member is a path with the effect; each frame it becomes lines in space (`threeD.line`): the trajectory from
//! `start` up to the flow's clock `time` (× `rate`) by RK4 steps of `dt`, cut into `chunks` pieces so each piece
//! takes its own place in the depth order and older pieces fade (`fade`, the opacity at the oldest end); or, as a
//! `cloud`, `count` particles born together in a ball of `radius` about `start`, each a comet `trail` time units
//! long. Data points go into the scene at `origin` (a scene point: x, y on the page, z off it) with `unit` pt per
//! data unit about `centre`; with `up: "z"` (the default) data z is up the page and data y towards the viewer, so
//! the Lorenz butterfly stands upright. Every number is keyable (`effect:math.flow3d:/rho`, `/time`, `/unit`).

use serde_json::{Value, json};
use splinx_doc::{AppearanceItem, Effect, Node, NodeKind};
use splinx_math::field::Field;
use splinx_math::ode::rk4;
use splinx_math::particles::{Seeding, Swarm};

/// The effect's id.
pub const FLOW3D: &str = "math.flow3d";

/// The effect's own settings: the field may not use them as parameter names.
pub const FLOW3D_KEYS: [&str; 18] = [
    "f",
    "mode",
    "start",
    "time",
    "rate",
    "dt",
    "origin",
    "unit",
    "centre",
    "up",
    "chunks",
    "fade",
    "count",
    "radius",
    "trail",
    "seed",
    "span",
    "maxPoints",
];

/// The most points of a trajectory drawn (beyond, every k-th).
pub const MAX_POINTS: usize = 10_000;
/// The most particles of a cloud.
pub const MAX_CLOUD: usize = 5_000;

/// Defaults (also the catalogue's).
pub fn flow3d_defaults() -> Value {
    json!({
        "f": "[sigma*(y - x), x*(rho - z) - y, x*y - beta*z]", "sigma": 10.0, "rho": 28.0, "beta": 8.0 / 3.0,
        "mode": "trajectory", "start": [0.1, 0.0, 20.0], "time": 0.0, "rate": 1.0, "dt": 0.005,
        "origin": [0.0, 0.0, 0.0], "unit": 6.0, "centre": [0.0, 0.0, 25.0], "up": "z",
        "chunks": 64, "fade": 0.15, "count": 1000, "radius": 1.0, "trail": 0.0, "seed": 0
    })
}

/// The catalogue's documentation.
pub const FLOW3D_DOC: &str = "{f: text [u, v, w] in x, y, z and t (the Lorenz system by default; any other name is a parameter read from the effect's number of that name: sigma, rho, beta; keyable), mode: \"trajectory\"|\"cloud\" (trajectory), start: [x, y, z] (the trajectory's start, the cloud's centre), time: the flow's clock (math.flow3d gives it the expression t), rate: flow time per unit of time (1), dt: RK4 step (0.005), origin: [x, y, z] the scene point where centre sits, unit: pt per data unit (6), centre: [x, y, z] data (0, 0, 25), up: \"z\"|\"y\" (which data axis points up the page; z: data y towards the viewer), chunks: pieces the trajectory is cut into for depth order and fading (64), fade: opacity at the oldest end (0.15; 1: none), trail: time units shown (trajectory: 0 is the whole path; cloud: each comet's tail, 0.3), count: particles (cloud: 1000, at most 5000), radius: data units (cloud: the ball they start in, 1), seed (cloud)} on a path in a 3D scene: a system in space drawn through the scene's camera, as a trajectory drawing itself or a cloud of comets, among the scene's members by depth, in the path's own stroke; math.flow3d makes one";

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

/// The field of merged effect parameters `p` (or what is wrong).
pub fn flow3d_field(p: &Value) -> Result<Field, String> {
    let src = p.get("f").and_then(Value::as_str).unwrap_or("[0, 0, 0]");
    let mut f = Field::compile(src, 3).map_err(|e| format!("f: {e}"))?;
    if let Some(k) = f.param_names().iter().find(|k| FLOW3D_KEYS.contains(&k.as_str())) {
        return Err(format!("f: {k} is one of the effect's own settings; call the parameter something else"));
    }
    f.set_params(|k| p.get(k).and_then(Value::as_f64), |_| None);
    Ok(f)
}

/// The visible effect of `n`.
pub fn flow3d_of(n: &Node) -> Option<&Effect> {
    if !matches!(n.kind, NodeKind::Path { .. }) {
        return None;
    }
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == FLOW3D)
}

/// The polylines in data space the effect draws now: one per trajectory piece or comet, oldest point first, with how
/// recent each piece is (0 oldest – 1 newest).
pub fn paths(p: &Value) -> Vec<(Vec<[f64; 3]>, f64)> {
    let Ok(field) = flow3d_field(p) else { return vec![] };
    let dt = num(p, "dt", 0.005).clamp(1e-5, 10.0);
    let tau = (num(p, "time", 0.0) * num(p, "rate", 1.0)).max(0.0);
    let start = point(p, "start", [0.1, 0.0, 20.0]);
    if p.get("mode").and_then(Value::as_str) == Some("cloud") {
        let swarm = Swarm {
            field,
            region: [0.0; 4],
            z_range: [0.0, 0.0],
            count: (num(p, "count", 1000.0).round().max(0.0) as usize).min(MAX_CLOUD),
            life: 0.0,
            trail: Some(num(p, "trail", 0.0)).filter(|t| *t > 0.0).unwrap_or(0.3).clamp(0.0, 1e4),
            dt,
            seed: num(p, "seed", 0.0).round().clamp(0.0, 1e15) as u64,
            t0: 0.0,
            seeding: Seeding::Ball { centre: start, radius: num(p, "radius", 1.0).abs() },
        };
        let f = swarm.frame(tau);
        return (0..f.len()).map(|i| (f.trail(i).to_vec(), 1.0)).filter(|(t, _)| !t.is_empty()).collect();
    }
    let steps = ((tau / dt).floor() as usize).min(splinx_math::ode::MAX_STEPS / 4);
    let mut s = vec![];
    let tr = rk4(&mut |x, t| field.at(x, t, &mut s), start, 0.0, dt, steps);
    let mut pts = tr.x;
    // a last partial step to the clock, so the head moves smoothly between frames
    let rest = tau - steps as f64 * dt;
    if pts.len() == steps + 1
        && rest > 1e-12
        && let Some(&last) = pts.last()
    {
        let x = splinx_math::ode::rk4_step(&mut |x, t| field.at(x, t, &mut s), last, steps as f64 * dt, rest);
        if x.iter().all(|v| v.is_finite()) {
            pts.push(x);
        }
    }
    let trail = num(p, "trail", 0.0);
    if trail > 0.0 {
        let keep = ((trail / dt).ceil() as usize + 2).min(pts.len());
        pts.drain(..pts.len() - keep);
    }
    if pts.len() < 2 {
        return vec![];
    }
    // at most MAX_POINTS points: every k-th, the head kept
    if pts.len() > MAX_POINTS {
        let k = pts.len().div_ceil(MAX_POINTS);
        let last = pts[pts.len() - 1];
        pts = pts.iter().step_by(k).copied().collect();
        if pts.last() != Some(&last) {
            pts.push(last);
        }
    }
    let chunks = (num(p, "chunks", 64.0).round() as usize).clamp(1, 512).min(pts.len() - 1);
    // exactly `chunks` pieces, as even as whole points allow
    let last = pts.len() - 1;
    let mut out = vec![];
    for k in 0..chunks {
        let (i, j) = (k * last / chunks, (k + 1) * last / chunks);
        if j > i {
            out.push((pts[i..=j].to_vec(), j as f64 / last as f64));
        }
    }
    out
}

/// A data point in the scene: x, y on the page and z off it.
pub fn to_scene(p: &Value, q: [f64; 3]) -> [f64; 3] {
    let o = point(p, "origin", [0.0; 3]);
    let c = point(p, "centre", [0.0, 0.0, 25.0]);
    let u = num(p, "unit", 6.0);
    let d = [q[0] - c[0], q[1] - c[1], q[2] - c[2]];
    if p.get("up").and_then(Value::as_str) == Some("y") {
        [o[0] + u * d[0], o[1] - u * d[1], o[2] + u * d[2]]
    } else {
        [o[0] + u * d[0], o[1] - u * d[2], o[2] + u * d[1]]
    }
}

/// Member `n` of a scene as the lines in space it draws now (None: it has no flow effect).
pub fn resolve(n: &Node) -> Option<Vec<Node>> {
    let fx = flow3d_of(n)?;
    let p = crate::merged_params(FLOW3D, &fx.params);
    let fade = num(&p, "fade", 0.15).clamp(0.0, 1.0);
    let cloud = p.get("mode").and_then(Value::as_str) == Some("cloud");
    let mut out = vec![];
    for (pts, recent) in paths(&p) {
        if pts.len() < 2 {
            continue;
        }
        let mut m = n.clone();
        m.appearance.effects.retain(|e| e.id != FLOW3D);
        let scene: Vec<Value> = pts.iter().map(|q| json!(to_scene(&p, *q))).collect();
        m.appearance.effects.push(Effect { id: crate::three::line::LINE.into(), params: json!({"points": scene}), visible: true });
        let o = if cloud { 1.0 } else { fade + (1.0 - fade) * recent };
        for item in m.appearance.items.iter_mut() {
            if let AppearanceItem::Stroke(s) = item {
                s.opacity *= o as f32;
            }
        }
        out.push(m);
    }
    Some(out)
}

/// Outside a scene: the flat drawing of the lines (x, y of their scene points).
pub fn flat(path: &splinx_geom::PathData, p: &Value) -> splinx_geom::PathData {
    let mut sub = vec![];
    for (pts, _) in paths(p) {
        let page: Vec<splinx_geom::Point> = pts.iter().map(|q| to_scene(p, *q)).map(|s| splinx_geom::Point::new(s[0], s[1])).collect();
        if page.len() >= 2 {
            sub.push(splinx_geom::SubPath::polyline(&page, false));
        }
    }
    if sub.is_empty() { path.clone() } else { splinx_geom::PathData::new(sub) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(extra: Value) -> Value {
        let mut p = crate::merged_params(FLOW3D, &json!({}));
        if let (Value::Object(m), Value::Object(e)) = (&mut p, extra) {
            m.extend(e);
        }
        p
    }

    #[test]
    fn a_trajectory_draws_itself_in_pieces() {
        assert!(paths(&params(json!({"time": 0.0}))).is_empty());
        let a = paths(&params(json!({"time": 10.0})));
        assert_eq!(a.len(), 64);
        // pieces join end to end, newest last
        for w in a.windows(2) {
            assert_eq!(w[0].0.last(), w[1].0.first());
            assert!(w[0].1 < w[1].1);
        }
        assert_eq!(a.last().unwrap().1, 1.0);
        // longer as time runs; the same at the same time
        let total = |v: &[(Vec<[f64; 3]>, f64)]| v.iter().map(|x| x.0.len()).sum::<usize>();
        assert!(total(&paths(&params(json!({"time": 20.0})))) > total(&a));
        assert_eq!(paths(&params(json!({"time": 10.0}))), a);
        // a trail keeps only the last stretch; a huge time is thinned to the cap
        let t = paths(&params(json!({"time": 10.0, "trail": 1.0})));
        assert!(total(&t) < 300);
        let big = paths(&params(json!({"time": 400.0})));
        assert!(total(&big) <= MAX_POINTS + 64);
        // ρ below 24.74: it settles on a fixed point at z = ρ − 1
        let calm = paths(&params(json!({"time": 60.0, "rho": 14.0})));
        let head = *calm.last().unwrap().0.last().unwrap();
        assert!((head[2] - 13.0).abs() < 1e-3, "{head:?}");
    }

    #[test]
    fn a_cloud_spreads_over_the_attractor() {
        let p = params(json!({"mode": "cloud", "count": 300, "radius": 0.5, "time": 0.0, "trail": 0.1}));
        let start = paths(&p);
        assert_eq!(start.len(), 300);
        let spread = |v: &[(Vec<[f64; 3]>, f64)]| {
            let heads: Vec<[f64; 3]> = v.iter().map(|x| *x.0.last().unwrap()).collect();
            heads.iter().map(|h| (h[0] - 0.1).abs() + h[1].abs() + (h[2] - 20.0).abs()).fold(0.0, f64::max)
        };
        assert!(spread(&start) < 1.6);
        let later = paths(&params(json!({"mode": "cloud", "count": 300, "radius": 0.5, "time": 15.0, "trail": 0.1})));
        assert!(spread(&later) > 20.0, "{}", spread(&later));
    }

    #[test]
    fn data_goes_into_the_scene_upright() {
        let p = params(json!({"origin": [100, 200, 0], "unit": 2.0, "centre": [0, 0, 25]}));
        assert_eq!(to_scene(&p, [1.0, 3.0, 30.0]), [102.0, 190.0, 6.0]);
        let q = params(json!({"up": "y", "unit": 1.0, "centre": [0, 0, 0]}));
        assert_eq!(to_scene(&q, [1.0, 3.0, 5.0]), [1.0, -3.0, 5.0]);
        // a member becomes lines in space, fading towards the oldest
        let path = splinx_geom::PathData::from_bezpath(&kurbo::Shape::to_path(&kurbo::Line::new((0.0, 0.0), (1.0, 0.0)), 0.1));
        let mut n = Node::path(
            splinx_doc::NodeId(3),
            path,
            splinx_doc::Appearance::basic(splinx_doc::color::Paint::None, splinx_doc::color::Paint::solid(splinx_doc::color::Color::WHITE), 1.0),
        );
        n.appearance.effects.push(crate::new_effect(FLOW3D, &json!({"time": 5.0})).unwrap());
        let lines = resolve(&n).unwrap();
        assert_eq!(lines.len(), 64);
        assert!(lines.iter().all(crate::three::line::is_line));
        let op = |m: &Node| m.appearance.stroke().unwrap().opacity;
        assert!(op(&lines[0]) < 0.2 && op(&lines[63]) > 0.99);
        assert!(flow3d_field(&params(json!({"f": "[x, y]"}))).is_err());
        assert!(flow3d_field(&params(json!({"f": "[x, y, unit]"}))).unwrap_err().contains("own settings"));
    }

    /// ms per frame of a trajectory and a cloud (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_flow3d() {
        for (label, extra) in
            [("trajectory to t = 30 (6000 steps)", json!({"time": 30.0})), ("trajectory to t = 120 (24000 steps)", json!({"time": 120.0}))]
        {
            let p = params(extra);
            let t = std::time::Instant::now();
            let n = 20;
            let mut pts = 0;
            for _ in 0..n {
                pts = paths(&p).iter().map(|x| x.0.len()).sum::<usize>();
            }
            println!("{label:40} {:8.3} ms ({pts} points)", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
        }
        for count in [2000usize, 5000] {
            let at = |tau: f64| params(json!({"mode": "cloud", "count": count, "trail": 0.3, "time": tau}));
            let t = std::time::Instant::now();
            let _ = paths(&at(10.0));
            let fresh = t.elapsed();
            let t = std::time::Instant::now();
            for k in 1..=30 {
                let _ = paths(&at(10.0 + f64::from(k) / 30.0));
            }
            println!("cloud of {count}: from nothing to t = 10 {fresh:?}, next frame {:?}", t.elapsed() / 30);
        }
        let mut s = vec![];
        let f = splinx_math::field::preset("lorenz").unwrap().field().unwrap();
        let t = std::time::Instant::now();
        let d = splinx_math::ode::separation(&mut |x, tt| f.at(x, tt, &mut s), [-8.0, 7.0, 27.0], [1e-9, 0.0, 0.0], 0.0, 0.005, 6000, 1);
        println!("separation curve, 6000 steps: {:?} ({} points)", t.elapsed(), d.len());
    }
}
