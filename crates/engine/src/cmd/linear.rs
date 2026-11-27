//! Linear maps (`math.*`): matrices asked about ([`splinx_math::linalg`]: eigenvalues and eigenlines, SVD, polar
//! decomposition, paths between matrices) and the Linear Map effect on art or a whole plane.

use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::appearance::{ArrowAlign, Arrowhead, Dash, LineCap, LineJoin};
use splinx_doc::{Appearance, AppearanceItem, Effect, FillLayer, Node, NodeKind, StrokeLayer};
use splinx_geom::{BezPath, PathData, Point};
use splinx_math::linalg::{self, Mat, MatrixPath, PathMode};
use splinx_render::effects;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "math.eigen",
            "Eigenvalues",
            [],
            None,
            "{matrix: [[a, b], [c, d]] or a 3×3 [[…], […], […]]} what the matrix does → {kind: distinct|defective (a repeated eigenvalue short of lines: a shear)|scalar (λI)|complex (a rotation-scaling: λ = r e^{±iθ}), values: [[re, im]] (real ones first, descending), lines: [{lambda, vector: unit}] (each real eigenline), r, theta: degrees (the complex pair), det, trace, inverse: rows | null (singular), svd: {u, s: singular values descending, vt} (M = U Σ Vᵀ: the unit circle goes to an ellipse with semi-axes s_k u_k, the images of the rows of vt), polar: {r: rotation (or reflection), s: symmetric stretch} (M = R S), log: rows | null (the principal logarithm: exp of it is M; none when an eigenvalue is ≤ 0)}",
            always,
            eigen
        ),
        cmd!(
            query "math.matrixPath",
            "Matrix Path",
            [],
            None,
            "{to: [[a, b], [c, d]] (or 3×3), from?: same size (the identity), path?: auto|linear|polar|exp (auto: a rotation turns rigidly (exp), shears and stretches go straight, polar when the straight path would pass through det 0 or shrink the plane on the way; an explicit mode always wins), t?: 0–1 or a list of them (at most 1000; default [0, 0.25, 0.5, 0.75, 1])} the matrices along a path between two matrices, as math.linearMap moves a plane → {path: the mode used, note: why auto chose it (empty when straight), matrices: [rows] (one per t), det: [number] (one per t)}",
            always,
            matrix_path
        ),
        cmd!(
            "math.linearMap",
            "Linear Map",
            [],
            None,
            "{ids: [id], matrix?: [[a, b], [c, d]] (or a, b, c, d), matrices?: [[[a, b], [c, d]], …] (a sequence, at most 64; [] removes it), step?: 0…n−1 (the sequence's place), t?: 0–1 (1: along the path from the identity), path?: auto|linear|polar|exp, cx?, cy?: the window's centre (0, 0), span?: the window's width in data units across the art's box (10), grid?: data units between major grid lines (1), minor?: 0–10 (2), minGap?: pt (6)} an Effect › Mathematics › Linear Map live effect: the art (paths, type, groups) through a 2×2 matrix about the window's origin, curves kept exactly; settings merge into an effect already there. Every number is keyable (effect:math.linearMap:/a, /t, /step); one undo step → {ids, matrix: the matrix applied now}",
            has_doc,
            linear_map
        ),
        cmd!(
            "math.linearPlane",
            "Linear Map Plane",
            [],
            None,
            "{x?, y?, width?: 480, height?: 300 (pt, centred on the first artboard), cx?, cy?, span?: 10 (the window, data units), matrix?: [[a, b], [c, d]] ([[1, 1], [0, 1]]), matrices?, step?, t?, path? (as math.linearMap), grid?: 1, minor?: 2, ghost?: true (the grid before the map, faint), basis?: true (î and ĵ), cell?: true (the unit square's image, sky while det > 0, violet below), det?: true (the det readout), labels?: true (î, ĵ), circle?: false (the unit circle, an ellipse after), orientation?: false (a turning arrow in the unit cell: it runs the other way once det < 0), eigen?: false (eigenlines by the sign of λ, glowing, with λ, and the target's eigenvectors), svd?: false (the circle, σ₁u₁ and σ₂u₂ on the ellipse, v₁ and v₂ on the circle, σ labels), rows?: false (the row view: r₁, r₂ and the lines r · x = k), probe?: [x, y] (a vector, its image and the column walk x₁c₁ + x₂c₂), theme?: dark|light, background?: true, lineWidth?: pt (1), arrowWidth?: pt (2), labelSize?: pt (12)} a plane under a matrix as a clip group with a Linear Map effect: every piece is a member drawn from the matrix each frame, so keying the group's a, b, c, d, t or step moves them all; one undo step → {id, parts: {name: id}, matrix}",
            has_doc,
            plane
        ),
        cmd!(
            "math.linearSequence",
            "Linear Map Sequence",
            [],
            None,
            "{id: a plane (math.linearPlane), art with a Linear Map, or a scene with a Linear Map of Space, matrices?: [M₀, M₁, …] (the whole sequence), apply?: [A, B, …] (each map composed onto what is there: M₀ = the matrix now, then A M₀, B A M₀, …), inverse?: bool (then the inverses, step by step, back to M₀), start?: s (0), duration?: s per step (1), hold?: s between steps (0.5), ease?: (smooth), path?: auto|linear|polar|exp, equation?: bool or {x, y, size, color} (a live equation showing each matrix, its steps timed to the plane's, so the typeset matrix morphs with the shape; needs LaTeX)} a sequence of matrices played step by step: sets the effect's matrices and keys its step (0 → 1 → … over the steps; old step keys replaced); one undo step → {id, matrices, times: [[from, to], …], equation: id | null}",
            has_doc,
            sequence
        ),
        cmd!(
            "math.linearSpace",
            "Linear Map of Space",
            [],
            None,
            "{scene?: id (a 3D scene to add to; default: a new scene centred on the first artboard), matrix?: 3×3 ([[1, 0.5, 0], [0, 1, 0], [0, 0, 1]]), matrices?, step?, t?, path?, unit?: pt per data unit (40), lattice?: 0–5 (2: lines through the whole points of [−n, n] on the three coordinate planes; 0: none), cube?: true (the unit cube's edges: a parallelepiped after), basis?: true (e₁ sky, e₂ violet, e₃ lilac), eigen?: false (lines through the real eigenvectors), det?: true (the signed volume, upright), rotateX?, rotateZ?: the camera (−60, 30), theme?: dark|light, lineWidth?: pt (1), arrowWidth?: pt (2)} a 3×3 linear map in a 3D scene: lines in space drawn from the matrix each frame, sharing the scene's camera and depth order (keyed rotateZ orbits). Keys: effect:math.linearSpace:/t, /step, /matrix/0/1 → {id: the scene, parts: {name: id}, matrix}",
            has_doc,
            space
        ),
    ]
}

/// A matrix (2×2 or 3×3) from `p[key]`.
pub(crate) fn matrix(cmd: &str, p: &Value, key: &str) -> Result<Mat> {
    let v = p.get(key).ok_or_else(|| bad(cmd, format!("{key}: a matrix [[a, b], [c, d]] (or 3×3)")))?;
    let rows: Option<Vec<Vec<f64>>> =
        v.as_array().and_then(|r| r.iter().map(|r| r.as_array().map(|r| r.iter().filter_map(Value::as_f64).collect())).collect());
    rows.and_then(|r| Mat::from_rows(&r)).ok_or_else(|| bad(cmd, format!("{key}: 2 rows of 2 or 3 rows of 3 finite numbers")))
}

fn rows_json(m: &Mat) -> Value {
    json!(m.rows())
}

fn path_mode(cmd: &str, p: &Value) -> Result<PathMode> {
    match p.get("path") {
        None => Ok(PathMode::Auto),
        Some(v) => v.as_str().and_then(PathMode::parse).ok_or_else(|| bad(cmd, "path: auto, linear, polar or exp")),
    }
}

fn eigen(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.eigen";
    let m = matrix(CMD, p, "matrix")?;
    let n = m.n();
    let e = linalg::eigen(&m);
    let d = linalg::svd(&m);
    let (r, s) = linalg::polar(&m);
    let lines: Vec<Value> = e.lines.iter().map(|(l, v)| json!({"lambda": l, "vector": &v[..n]})).collect();
    Ok(json!({
        "kind": e.kind.name(),
        "values": e.values.iter().map(|v| json!([v.re, v.im])).collect::<Vec<_>>(),
        "lines": lines,
        "r": e.r,
        "theta": e.theta.to_degrees(),
        "det": m.det(),
        "trace": m.trace(),
        "inverse": m.inverse().map_or(Value::Null, |i| rows_json(&i)),
        "svd": {"u": rows_json(&d.u), "s": &d.s[..n], "vt": rows_json(&d.vt)},
        "polar": {"r": rows_json(&r), "s": rows_json(&s)},
        "log": linalg::logm(&m).map_or(Value::Null, |l| rows_json(&l)),
    }))
}

fn matrix_path(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.matrixPath";
    let to = matrix(CMD, p, "to")?;
    let from = if p.get("from").is_some() { matrix(CMD, p, "from")? } else { Mat::identity(to.n()) };
    if from.n() != to.n() {
        return Err(bad(CMD, "from and to: the same size"));
    }
    let mode = path_mode(CMD, p)?;
    let ts: Vec<f64> = match p.get("t") {
        None => vec![0.0, 0.25, 0.5, 0.75, 1.0],
        Some(Value::Array(a)) => {
            if a.len() > 1000 {
                return Err(bad(CMD, "t: at most 1000 values"));
            }
            a.iter().map(|v| v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(CMD, "t: numbers"))).collect::<Result<_>>()?
        }
        Some(v) => vec![v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(CMD, "t: a number or a list of numbers"))?],
    };
    let path = MatrixPath::new(&from, &to, mode).ok_or_else(|| bad(CMD, "from and to: finite matrices of the same size"))?;
    let ms: Vec<Mat> = ts.iter().map(|&t| path.at(t)).collect();
    Ok(json!({
        "path": path.mode.name(),
        "note": path.note,
        "matrices": ms.iter().map(rows_json).collect::<Vec<_>>(),
        "det": ms.iter().map(Mat::det).collect::<Vec<_>>(),
    }))
}

/// The Linear Map effect's settings that are numbers, with their ranges.
const MAP_NUMBERS: [(&str, f64, f64); 12] = [
    ("a", -1e6, 1e6),
    ("b", -1e6, 1e6),
    ("c", -1e6, 1e6),
    ("d", -1e6, 1e6),
    ("t", -10.0, 10.0),
    ("step", 0.0, 64.0),
    ("cx", -1e12, 1e12),
    ("cy", -1e12, 1e12),
    ("span", 1e-9, 1e12),
    ("grid", 1e-9, 1e12),
    ("minor", 0.0, 10.0),
    ("minGap", 0.5, 200.0),
];

/// The effect settings `p` gives (checked), with `matrix` spread into a–d and `matrices` checked; `skip` keys are the
/// command's own.
fn map_settings(cmd: &str, p: &Value, skip: &[&str]) -> Result<Map<String, Value>> {
    let mut given = Map::new();
    let Some(obj) = p.as_object() else { return Ok(given) };
    for (k, v) in obj {
        if skip.contains(&k.as_str()) {
            continue;
        }
        match k.as_str() {
            "matrix" => {
                let m = matrix(cmd, p, "matrix")?;
                if m.n() != 2 {
                    return Err(bad(cmd, "matrix: 2 rows of 2 (math.linearMap is a map of the plane)"));
                }
                for (key, (i, j)) in [("a", (0, 0)), ("b", (0, 1)), ("c", (1, 0)), ("d", (1, 1))] {
                    given.insert(key.into(), json!(m.get(i, j)));
                }
            }
            "matrices" => {
                let list = v.as_array().ok_or_else(|| bad(cmd, "matrices: a list of [[a, b], [c, d]]"))?;
                if list.len() > effects::MAX_MATRICES {
                    return Err(bad(cmd, format!("matrices: at most {}", effects::MAX_MATRICES)));
                }
                if list.iter().any(|m| effects::mat_of(m).is_none()) {
                    return Err(bad(cmd, "matrices: each [[a, b], [c, d]] of finite numbers"));
                }
                given.insert(k.clone(), v.clone());
            }
            "path" => {
                v.as_str().and_then(PathMode::parse).ok_or_else(|| bad(cmd, "path: auto, linear, polar or exp"))?;
                given.insert(k.clone(), v.clone());
            }
            _ => match MAP_NUMBERS.iter().find(|n| n.0 == k) {
                Some((_, lo, hi)) => {
                    let x = v.as_f64().filter(|x| (*lo..=*hi).contains(x)).ok_or_else(|| bad(cmd, format!("{k}: a number {lo}–{hi}")))?;
                    given.insert(k.clone(), json!(x));
                }
                None => {
                    let known: Vec<&str> =
                        skip.iter().copied().chain(["matrix", "matrices", "path"]).chain(MAP_NUMBERS.iter().map(|n| n.0)).collect();
                    return Err(bad(cmd, format!("unknown parameter {k} (known: {})", known.join(", "))));
                }
            },
        }
    }
    Ok(given)
}

/// The matrix an effect with settings `given` (over the defaults) applies now.
fn applied(given: &Map<String, Value>) -> Mat {
    let mut p = effects::linear_defaults();
    if let Value::Object(m) = &mut p {
        m.extend(given.clone());
    }
    effects::linear_matrix(&p)
}

fn linear_map(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.linearMap";
    let given = map_settings(CMD, p, &["ids"])?;
    if p.get("ids").is_none() {
        return Err(bad(CMD, "ids: the objects to map (math.linearPlane makes a plane)"));
    }
    let label = "Linear Map";
    let targets = super::math::one_step(s, label, |s| {
        let targets = super::math::targets_or_rect(s, CMD, p, (0.0, 0.0))?;
        super::math::put_effect(s, label, &targets, effects::LINEAR_MAP, &given)?;
        Ok(targets)
    })?;
    // the matrix the first target's effect applies now
    let now = targets
        .first()
        .and_then(|id| s.doc().ok()?.doc.node(*id)?.appearance.effects.iter().rev().find(|e| e.id == effects::LINEAR_MAP).map(|e| e.params.clone()))
        .map(|params| effects::linear_matrix(&effects::merged_params(effects::LINEAR_MAP, &params)))
        .unwrap_or_else(|| applied(&given));
    Ok(json!({"ids": targets.iter().map(|i| i.0).collect::<Vec<_>>(), "matrix": rows_json(&now)}))
}

/// The plane's colours.
struct Theme {
    bg: &'static str,
    grid: &'static str,
    major: &'static str,
    axis: &'static str,
    ghost: &'static str,
    pos: &'static str,
    neg: &'static str,
    lilac: &'static str,
    soft: &'static str,
}

const DARK: Theme = Theme {
    bg: "#08072A",
    grid: "#22205A",
    major: "#3B3990",
    axis: "#9C9AE8",
    ghost: "#2A2866",
    pos: "#1EAAF3",
    neg: "#6B67EE",
    lilac: "#C9C6FF",
    soft: "#9C9AE8",
};

const LIGHT: Theme = Theme {
    bg: "#FFFFFF",
    grid: "#E4E2FA",
    major: "#C3C0F2",
    axis: "#6B67EE",
    ghost: "#F0EFFC",
    pos: "#1EAAF3",
    neg: "#6B67EE",
    lilac: "#8C88F0",
    soft: "#6B67EE",
};

pub(crate) fn color(hex: &str) -> Color {
    Color::from_hex(hex).unwrap_or(Color::BLACK)
}

/// How a member is painted.
#[derive(Clone, Copy, Default)]
pub(crate) struct Look<'a> {
    pub(crate) fill: Option<(&'a str, f32)>,
    pub(crate) stroke: Option<(&'a str, f64, f32)>,
    pub(crate) arrow: bool,
    pub(crate) dash: bool,
}

pub(crate) fn appearance(look: Look) -> Appearance {
    let mut items = vec![];
    if let Some((c, o)) = look.fill {
        let mut f = FillLayer::new(Paint::solid(color(c)));
        f.opacity = o;
        items.push(AppearanceItem::Fill(f));
    }
    if let Some((c, w, o)) = look.stroke {
        let mut st = StrokeLayer::new(Paint::solid(color(c)), w);
        st.opacity = o;
        st.cap = LineCap::Round;
        st.join = LineJoin::Round;
        if look.arrow {
            st.end_arrow = Some(Arrowhead::Triangle);
            st.arrow_align = ArrowAlign::Tip;
        }
        if look.dash {
            st.dash = Some(Dash { pattern: vec![3.0 * w, 3.0 * w], offset: 0.0, align_corners: false });
        }
        items.push(AppearanceItem::Stroke(st));
    }
    Appearance { items, ..Default::default() }
}

fn plane(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.linearPlane";
    const OWN: [&str; 23] = [
        "x",
        "y",
        "width",
        "height",
        "ghost",
        "basis",
        "cell",
        "det",
        "labels",
        "circle",
        "orientation",
        "eigen",
        "svd",
        "rows",
        "probe",
        "theme",
        "background",
        "lineWidth",
        "arrowWidth",
        "labelSize",
        "name",
        "ids",
        "parts",
    ];
    let mut given = map_settings(CMD, p, &OWN)?;
    if !["a", "b", "c", "d"].iter().any(|k| given.contains_key(*k)) {
        for (k, v) in [("a", 1.0), ("b", 1.0), ("c", 0.0), ("d", 1.0)] {
            given.insert(k.into(), json!(v));
        }
    }
    let theme = match p.get("theme").map(|v| v.as_str()) {
        None | Some(Some("dark")) => &DARK,
        Some(Some("light")) => &LIGHT,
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
    let span = given.get("span").and_then(Value::as_f64).unwrap_or(10.0);
    let (cx, cy) = (given.get("cx").and_then(Value::as_f64).unwrap_or(0.0), given.get("cy").and_then(Value::as_f64).unwrap_or(0.0));
    let grid_step = given.get("grid").and_then(Value::as_f64).unwrap_or(1.0);
    if span / grid_step > 400.0 || span * h / w / grid_step > 400.0 {
        return Err(bad(CMD, "grid: at most 400 lines across the window"));
    }
    let lw = f64_or(p, "lineWidth", 1.0);
    let aw = f64_or(p, "arrowWidth", 2.0);
    let ls = f64_or(p, "labelSize", 12.0);
    for (k, v, hi) in [("lineWidth", lw, 50.0), ("arrowWidth", aw, 50.0), ("labelSize", ls, 200.0)] {
        if !(v > 0.0 && v <= hi) {
            return Err(bad(CMD, format!("{k}: pt, above 0 and at most {hi}")));
        }
    }
    let probe = match p.get("probe") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let a: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
            match a.as_slice() {
                [px, py] => Some((*px, *py)),
                _ => return Err(bad(CMD, "probe: [x, y] in data units")),
            }
        }
    };
    let on = |k: &str, d: bool| bool_or(p, k, d);
    // data → page
    let k = w / span;
    let (x0, y0) = (x + w / 2.0, y + h / 2.0);
    let page = |u: f64, v: f64| Point::new(x0 + (u - cx) * k, y0 - (v - cy) * k);
    let half = (span / 2.0, span * h / w / 2.0);
    let stub = || {
        let mut b = BezPath::new();
        b.move_to(page(0.0, 0.0));
        b.line_to(page(0.0, 0.0) + splinx_geom::Vec2::new(1.0, 0.0));
        b
    };
    let rect = {
        let mut b = BezPath::new();
        b.move_to((x, y));
        b.line_to((x + w, y));
        b.line_to((x + w, y + h));
        b.line_to((x, y + h));
        b.close_path();
        b
    };
    // (name, path, look, part)
    let mut members: Vec<(String, BezPath, Look, Option<Value>)> = vec![];
    let mut add = |name: &str, path: BezPath, look: Look<'static>, part: Option<Value>| members.push((name.to_string(), path, look, part));
    let t = theme;
    let fixed = Some(json!({"part": "fixed"}));
    if on("background", true) {
        add("Background", rect.clone(), Look { fill: Some((t.bg, 1.0)), ..Default::default() }, fixed.clone());
    }
    if on("ghost", true) {
        let mut g = BezPath::new();
        let (lo, hi) = ((cx - half.0) / grid_step, (cx + half.0) / grid_step);
        for i in lo.ceil() as i64..=hi.floor() as i64 {
            let u = i as f64 * grid_step;
            g.move_to(page(u, cy - half.1));
            g.line_to(page(u, cy + half.1));
        }
        let (lo, hi) = ((cy - half.1) / grid_step, (cy + half.1) / grid_step);
        for i in lo.ceil() as i64..=hi.floor() as i64 {
            let v = i as f64 * grid_step;
            g.move_to(page(cx - half.0, v));
            g.line_to(page(cx + half.0, v));
        }
        add("Grid before", g, Look { stroke: Some((t.ghost, 0.6 * lw, 1.0)), ..Default::default() }, fixed.clone());
    }
    let part = |q: Value| Some(q);
    let minor = given.get("minor").and_then(Value::as_f64).unwrap_or(2.0);
    if minor > 1.0 {
        add(
            "Grid minor fading",
            stub(),
            Look { fill: Some((t.grid, 1.0)), ..Default::default() },
            part(json!({"part": "gridFade", "class": "minor", "width": 0.5 * lw})),
        );
        add(
            "Grid minor",
            stub(),
            Look { stroke: Some((t.grid, 0.5 * lw, 1.0)), ..Default::default() },
            part(json!({"part": "grid", "class": "minor"})),
        );
    }
    add(
        "Grid major fading",
        stub(),
        Look { fill: Some((t.major, 1.0)), ..Default::default() },
        part(json!({"part": "gridFade", "class": "major", "width": 0.9 * lw})),
    );
    add("Grid", stub(), Look { stroke: Some((t.major, 0.9 * lw, 1.0)), ..Default::default() }, part(json!({"part": "grid", "class": "major"})));
    add("Axes", stub(), Look { stroke: Some((t.axis, 1.2 * lw, 1.0)), ..Default::default() }, part(json!({"part": "grid", "class": "axis"})));
    if on("rows", false) {
        for (i, c) in [(0, t.pos), (1, t.neg)] {
            add(
                &format!("Row {} lines", i + 1),
                stub(),
                Look { stroke: Some((c, 0.8 * lw, 0.55)), dash: true, ..Default::default() },
                part(json!({"part": "rowLines", "which": i})),
            );
        }
    }
    if on("cell", true) {
        for (sign, c) in [("pos", t.pos), ("neg", t.neg)] {
            add(
                &format!("Unit cell ({sign})"),
                stub(),
                Look { fill: Some((c, 0.22)), stroke: Some((c, 0.8 * lw, 0.7)), ..Default::default() },
                part(json!({"part": "cell", "sign": sign})),
            );
        }
    }
    if on("orientation", false) {
        let r = 0.42;
        let mut arc = BezPath::new();
        let n = 24;
        for i in 0..=n {
            let a = (20.0 + 50.0 * f64::from(i) / f64::from(n)).to_radians();
            let q = page(r * a.cos(), r * a.sin());
            if i == 0 { arc.move_to(q) } else { arc.line_to(q) }
        }
        add("Orientation", arc, Look { stroke: Some((t.lilac, 1.2 * lw, 1.0)), arrow: true, ..Default::default() }, None);
    }
    let svd = on("svd", false);
    if on("circle", false) || svd {
        let o = page(0.0, 0.0);
        let circle = kurbo::Shape::to_path(&kurbo::Circle::new(o, k), 0.01);
        add("Unit circle", circle, Look { stroke: Some((t.lilac, 1.4 * lw, 1.0)), ..Default::default() }, None);
    }
    if on("eigen", false) {
        for (sign, c) in [("pos", t.pos), ("neg", t.neg)] {
            add(
                &format!("Eigenline glow ({sign})"),
                stub(),
                Look { stroke: Some((c, 7.0 * lw, 0.16)), ..Default::default() },
                part(json!({"part": "eigen", "sign": sign})),
            );
            add(
                &format!("Eigenlines ({sign})"),
                stub(),
                Look { stroke: Some((c, 1.4 * lw, 0.9)), ..Default::default() },
                part(json!({"part": "eigen", "sign": sign})),
            );
        }
        for i in 0..2 {
            add(
                &format!("Eigenvector {}", i + 1),
                stub(),
                Look { stroke: Some((t.lilac, aw, 1.0)), arrow: true, ..Default::default() },
                part(json!({"part": "eigenVector", "which": i})),
            );
        }
    }
    if svd {
        for i in 0..2 {
            add(
                &format!("v{}", i + 1),
                stub(),
                Look { stroke: Some((t.soft, 0.8 * aw, 0.8)), arrow: true, dash: true, ..Default::default() },
                part(json!({"part": "svd", "which": i, "side": "in"})),
            );
        }
        for (i, c) in [(0, t.pos), (1, t.neg)] {
            add(
                &format!("σ{} u{}", i + 1, i + 1),
                stub(),
                Look { stroke: Some((c, aw, 1.0)), arrow: true, ..Default::default() },
                part(json!({"part": "svd", "which": i})),
            );
        }
    }
    if on("rows", false) {
        for (i, c) in [(0, t.pos), (1, t.neg)] {
            add(
                &format!("Row {}", i + 1),
                stub(),
                Look { stroke: Some((c, aw, 0.85)), arrow: true, dash: true, ..Default::default() },
                part(json!({"part": "rows", "which": i})),
            );
        }
    }
    if let Some((px, py)) = probe {
        add(
            "Probe walk",
            stub(),
            Look { stroke: Some((t.soft, 0.9 * lw, 0.9)), dash: true, ..Default::default() },
            part(json!({"part": "probe", "x": px, "y": py, "show": "walk"})),
        );
        add(
            "Probe before",
            stub(),
            Look { stroke: Some((t.soft, 0.8 * aw, 0.6)), arrow: true, ..Default::default() },
            part(json!({"part": "probe", "x": px, "y": py, "show": "in"})),
        );
        add(
            "Probe",
            stub(),
            Look { stroke: Some((t.lilac, aw, 1.0)), arrow: true, ..Default::default() },
            part(json!({"part": "probe", "x": px, "y": py, "show": "out"})),
        );
    }
    if on("basis", true) {
        for (i, c) in [(0, t.pos), (1, t.neg)] {
            add(
                if i == 0 { "î" } else { "ĵ" },
                stub(),
                Look { stroke: Some((c, aw, 1.0)), arrow: true, ..Default::default() },
                part(json!({"part": "basis", "which": i})),
            );
        }
        if on("labels", true) {
            for (name, c) in [("i", t.pos), ("j", t.neg)] {
                add(
                    &format!("Label {name}"),
                    stub(),
                    Look { fill: Some((c, 1.0)), ..Default::default() },
                    part(json!({"part": "label", "text": name, "size": ls})),
                );
            }
        }
    }
    if on("eigen", false) {
        for (sign, c) in [("pos", t.pos), ("neg", t.neg)] {
            add(
                &format!("λ labels ({sign})"),
                stub(),
                Look { fill: Some((c, 1.0)), ..Default::default() },
                part(json!({"part": "label", "text": "eigen", "sign": sign, "size": ls})),
            );
        }
    }
    if svd {
        for (i, c) in [(0, t.pos), (1, t.neg)] {
            add(
                &format!("σ{} label", i + 1),
                stub(),
                Look { fill: Some((c, 1.0)), ..Default::default() },
                part(json!({"part": "label", "text": "sigma", "which": i, "size": ls})),
            );
        }
    }
    if on("det", true) {
        for (sign, c) in [("pos", t.pos), ("neg", t.neg)] {
            add(
                &format!("det ({sign})"),
                stub(),
                Look { fill: Some((c, 1.0)), ..Default::default() },
                part(json!({"part": "label", "text": "det", "sign": sign, "size": ls})),
            );
        }
    }
    drop(add);
    let fx = effects::new_effect(effects::LINEAR_MAP, &Value::Object(given.clone())).ok_or_else(|| bad(CMD, "no Linear Map effect"))?;
    let group_name = p.get("name").and_then(Value::as_str).unwrap_or("Linear map").to_string();
    let parent = s.doc()?.insertion_parent();
    let label = "Linear Map Plane";
    let (gid, parts) = s.edit(label, |d, sel| {
        let mut children: Vec<Arc<Node>> = vec![];
        // the window: the clipping path (no paint), left as it is
        let mut frame = Node::path(d.alloc_id(), PathData::from_bezpath(&rect), Appearance::default());
        if let NodeKind::Path { clipping, .. } = &mut frame.kind {
            *clipping = true;
        }
        frame.name = Some("Window".into());
        frame.appearance.effects.push(Effect { id: effects::LINEAR_PART.into(), params: json!({"part": "fixed"}), visible: true });
        children.push(Arc::new(frame));
        let mut parts = Map::new();
        for (name, path, look, part) in &members {
            let id = d.alloc_id();
            let mut n = Node::path(id, PathData::from_bezpath(path), appearance(*look));
            n.name = Some(name.clone());
            if let Some(q) = part {
                n.appearance.effects.push(Effect { id: effects::LINEAR_PART.into(), params: q.clone(), visible: true });
            }
            parts.insert(name.clone(), json!(id.0));
            children.push(Arc::new(n));
        }
        let gid = d.alloc_id();
        let mut g = Node::new(gid, NodeKind::Group { children, clip: true });
        g.name = Some(group_name.clone());
        g.appearance.effects.push(fx.clone());
        d.insert(parent, usize::MAX, g)?;
        sel.set([gid]);
        Ok((gid, parts))
    })?;
    Ok(json!({"id": gid.0, "parts": parts, "matrix": rows_json(&applied(&given))}))
}

/// A number for LaTeX: whole numbers as they are, others with up to two decimals.
fn tex_num(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// A matrix as LaTeX (pmatrix).
pub(crate) fn tex_matrix(m: &Mat) -> String {
    let rows: Vec<String> = m.rows().iter().map(|r| r.iter().map(|x| tex_num(*x)).collect::<Vec<_>>().join(" & ")).collect();
    format!("\\begin{{pmatrix}} {} \\end{{pmatrix}}", rows.join(" \\\\ "))
}

fn matrices_param(cmd: &str, p: &Value, key: &str, n: usize) -> Result<Option<Vec<Mat>>> {
    let Some(v) = p.get(key) else { return Ok(None) };
    let list = v.as_array().ok_or_else(|| bad(cmd, format!("{key}: a list of matrices")))?;
    if list.len() > effects::MAX_MATRICES {
        return Err(bad(cmd, format!("{key}: at most {} matrices", effects::MAX_MATRICES)));
    }
    let ms = list
        .iter()
        .map(|m| matrix(cmd, &json!({"m": m}), "m").and_then(|m| if m.n() == n { Ok(m) } else { Err(bad(cmd, format!("{key}: {n}×{n} matrices"))) }))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(ms))
}

fn sequence(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.linearSequence";
    let id = id_param(p, "id").ok_or_else(|| bad(CMD, "id: the plane or object with a Linear Map"))?;
    let node = s.doc()?.doc.node(id).cloned().ok_or_else(|| bad(CMD, format!("no object {}", id.0)))?;
    let fx = node
        .appearance
        .effects
        .iter()
        .rev()
        .find(|e| e.id == effects::LINEAR_MAP || e.id == effects::LINEAR_SPACE)
        .cloned()
        .ok_or_else(|| bad(CMD, "the object has no Linear Map (math.linearPlane, math.linearMap or math.linearSpace)"))?;
    let space = fx.id == effects::LINEAR_SPACE;
    let n = if space { 3 } else { 2 };
    let params = effects::merged_params(&fx.id, &fx.params);
    let now = if space { effects::space_matrix(&params) } else { effects::linear_matrix(&params) };
    let mut ms: Vec<Mat> = match (matrices_param(CMD, p, "matrices", n)?, matrices_param(CMD, p, "apply", n)?) {
        (Some(_), Some(_)) => return Err(bad(CMD, "matrices or apply, not both")),
        (Some(ms), None) => ms,
        (None, Some(maps)) => {
            let mut out = vec![now];
            for a in maps {
                let last = out.last().copied().unwrap_or(now);
                out.push(a * last);
            }
            out
        }
        (None, None) => return Err(bad(CMD, "matrices: the sequence, or apply: the maps to compose")),
    };
    if bool_or(p, "inverse", false) {
        let forward = ms.clone();
        for w in forward.windows(2).rev() {
            // undo the step from w[0] to w[1]: apply (w[1] w[0]⁻¹)⁻¹
            let back = w[0]
                .inverse()
                .and_then(|i0| (w[1] * i0).inverse())
                .ok_or_else(|| bad(CMD, "inverse: a step's matrix is singular, it has no inverse"))?;
            let last = ms.last().copied().unwrap_or(now);
            ms.push(back * last);
        }
    }
    if ms.len() < 2 || ms.len() > effects::MAX_MATRICES {
        return Err(bad(CMD, format!("2–{} matrices in the sequence", effects::MAX_MATRICES)));
    }
    let mode = path_mode(CMD, p)?;
    let (start, dur, hold) = (f64_or(p, "start", 0.0), f64_or(p, "duration", 1.0), f64_or(p, "hold", 0.5));
    if !((0.0..1e5).contains(&start) && dur > 0.0 && dur < 600.0 && (0.0..600.0).contains(&hold)) {
        return Err(bad(CMD, "start ≥ 0, duration > 0 and hold ≥ 0 seconds"));
    }
    let ease = p.get("ease").and_then(Value::as_str).unwrap_or("smooth").to_string();
    if splinx_doc::animation::Ease::parse(&ease).is_none() {
        return Err(bad(CMD, "ease: linear, smooth, in, out, hold, expo or cubic-bezier(…)"));
    }
    let times: Vec<(f64, f64)> = (1..ms.len())
        .map(|k| {
            let from = start + (k - 1) as f64 * (dur + hold);
            (from, from + dur)
        })
        .collect();
    let rows: Vec<Value> = ms.iter().map(rows_json).collect();
    let prop = format!("effect:{}:/step", fx.id);
    let label = "Linear Map Sequence";
    let eq_req = p.get("equation").filter(|v| !matches!(v, Value::Bool(false) | Value::Null)).cloned();
    let bounds = node.geometric_bounds().unwrap_or_default();
    let eq = super::math::one_step(s, label, |s| {
        let mut given = Map::new();
        given.insert("matrices".into(), Value::Array(rows.clone()));
        given.insert("path".into(), json!(mode.name()));
        given.insert("t".into(), json!(1.0));
        given.insert("step".into(), json!(0.0));
        super::math::put_effect(s, label, &[id], &fx.id, &given)?;
        // old step keys go
        let parsed = splinx_doc::animation::Prop::parse(&prop).ok_or_else(|| bad(CMD, "the step can't be keyed"))?;
        s.edit(label, |d, _| {
            if let Some(a) = d.animation.as_mut() {
                a.track_mut(id, &parsed).keys.clear();
            }
            Ok(())
        })?;
        for (k, (from, to)) in times.iter().enumerate() {
            s.execute("anim.setKey", &json!({"ids": [id.0], "prop": prop, "t": from, "value": k as f64, "ease": ease}))?;
            s.execute("anim.setKey", &json!({"ids": [id.0], "prop": prop, "t": to, "value": (k + 1) as f64, "ease": ease}))?;
        }
        let Some(req) = &eq_req else { return Ok(None) };
        let size = req.get("size").and_then(Value::as_f64).unwrap_or(18.0);
        let x = req.get("x").and_then(Value::as_f64).unwrap_or(bounds.x1 + 24.0);
        let y = req.get("y").and_then(Value::as_f64).unwrap_or(bounds.y0 + 2.5 * size);
        let mut create = json!({"latex": format!("${}$", tex_matrix(&ms[0])), "x": x, "y": y, "size": size});
        if let Some(c) = req.get("color") {
            create["color"] = c.clone();
        }
        let r = s.execute("equation.create", &create)?;
        let eid = r.get("id").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "the equation wasn't made"))?;
        let mut steps = vec![json!({"latex": format!("${}$", tex_matrix(&ms[0])), "t": 0.0})];
        for (k, (_, to)) in times.iter().enumerate() {
            steps.push(json!({"latex": format!("${}$", tex_matrix(&ms[k + 1])), "t": to, "duration": dur}));
        }
        s.execute("equation.steps", &json!({"id": eid, "steps": steps}))?;
        Ok(Some(eid))
    })?;
    Ok(json!({
        "id": id.0,
        "matrices": rows,
        "times": times.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "equation": eq,
    }))
}

fn space(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.linearSpace";
    let mut given = Map::new();
    if p.get("matrix").is_some() {
        let m = matrix(CMD, p, "matrix")?;
        if m.n() != 3 {
            return Err(bad(CMD, "matrix: 3 rows of 3"));
        }
        given.insert("matrix".into(), rows_json(&m));
    }
    if let Some(ms) = matrices_param(CMD, p, "matrices", 3)? {
        given.insert("matrices".into(), json!(ms.iter().map(Mat::rows).collect::<Vec<_>>()));
    }
    for (k, lo, hi) in [("t", -10.0, 10.0), ("step", 0.0, 64.0)] {
        if let Some(v) = p.get(k) {
            given.insert(k.into(), json!(v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(CMD, format!("{k}: a number {lo}–{hi}")))?));
        }
    }
    if p.get("path").is_some() {
        given.insert("path".into(), json!(path_mode(CMD, p)?.name()));
    }
    let unit = f64_or(p, "unit", 40.0);
    let lattice = p.get("lattice").map_or(Some(2), Value::as_u64).filter(|n| *n <= 5).ok_or_else(|| bad(CMD, "lattice: 0–5"))? as i64;
    let theme = match p.get("theme").map(|v| v.as_str()) {
        None | Some(Some("dark")) => &DARK,
        Some(Some("light")) => &LIGHT,
        _ => return Err(bad(CMD, "theme: dark or light")),
    };
    let (lw, aw) = (f64_or(p, "lineWidth", 1.0), f64_or(p, "arrowWidth", 2.0));
    if !(unit > 0.0 && unit < 1e4 && lw > 0.0 && lw <= 50.0 && aw > 0.0 && aw <= 50.0) {
        return Err(bad(CMD, "unit, lineWidth, arrowWidth: pt, above 0"));
    }
    let scene = id_param(p, "scene");
    if let Some(sc) = scene {
        let n = s.doc()?.doc.node(sc).ok_or_else(|| bad(CMD, format!("no object {}", sc.0)))?;
        if !n.appearance.effects.iter().any(|e| e.id == "threeD.scene") {
            return Err(bad(CMD, "scene: a group with a 3D scene effect"));
        }
    }
    let origin = match scene.and_then(|sc| s.doc().ok()?.doc.node(sc)?.geometric_bounds()) {
        Some(r) => r.center(),
        None => s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default(),
    };
    given.insert("origin".into(), json!([origin.x, origin.y, 0.0]));
    given.insert("unit".into(), json!(unit));
    let t = theme;
    // (name, look, part, line in space?)
    let mut members: Vec<(String, Look, Value, bool)> = vec![];
    let n = lattice;
    for axis in 0..3usize {
        // lines along `axis` through the whole points of the two coordinate planes that contain it
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        for i in -n..=n {
            for j in -n..=n {
                if i != 0 && j != 0 || (i == 0 && j == 0 && n == 0) {
                    continue;
                }
                let (mut from, mut to) = ([0.0; 3], [0.0; 3]);
                from[a] = i as f64;
                from[b] = j as f64;
                to[a] = i as f64;
                to[b] = j as f64;
                from[axis] = -(n.max(1) as f64);
                to[axis] = n.max(1) as f64;
                let is_axis = i == 0 && j == 0;
                let look = if is_axis {
                    Look { stroke: Some((t.axis, 1.2 * lw, 1.0)), ..Default::default() }
                } else {
                    Look { stroke: Some((t.major, 0.7 * lw, 0.8)), ..Default::default() }
                };
                let name = if is_axis { format!("Axis {}", ["x", "y", "z"][axis]) } else { format!("Lattice {axis} {i} {j}") };
                members.push((name, look, json!({"part": "segment", "from": from, "to": to}), true));
            }
        }
    }
    if bool_or(p, "cube", true) {
        let corner = |m: usize| [(m & 1) as f64, ((m >> 1) & 1) as f64, ((m >> 2) & 1) as f64];
        for a in 0..8usize {
            for bit in [1usize, 2, 4] {
                if a & bit == 0 {
                    let look = Look { stroke: Some((t.lilac, 1.2 * lw, 0.9)), ..Default::default() };
                    members.push((
                        format!("Cube edge {a}-{}", a | bit),
                        look,
                        json!({"part": "segment", "from": corner(a), "to": corner(a | bit)}),
                        true,
                    ));
                }
            }
        }
    }
    if bool_or(p, "eigen", false) {
        for k in 0..3 {
            let look = Look { stroke: Some((t.pos, 1.4 * lw, 0.9)), dash: true, ..Default::default() };
            members.push((format!("Eigenline {}", k + 1), look, json!({"part": "eigen", "which": k, "reach": n.max(1) as f64 + 1.0}), true));
        }
    }
    if bool_or(p, "basis", true) {
        for (k, c) in [(0, t.pos), (1, t.neg), (2, t.lilac)] {
            let look = Look { stroke: Some((c, aw, 1.0)), arrow: true, ..Default::default() };
            members.push((format!("e{}", k + 1), look, json!({"part": "basis", "which": k}), true));
        }
    }
    if bool_or(p, "det", true) {
        members.push((
            "det".into(),
            Look { fill: Some((t.soft, 1.0)), ..Default::default() },
            json!({"part": "label", "text": "det", "size": 14}),
            false,
        ));
    }
    let reach = unit * (n.max(1) as f64 + 1.5);
    let fx = effects::new_effect(effects::LINEAR_SPACE, &Value::Object(given.clone())).ok_or_else(|| bad(CMD, "no Linear Map of Space effect"))?;
    let scene_fx = effects::new_effect(
        "threeD.scene",
        &json!({"rotateX": f64_or(p, "rotateX", -60.0), "rotateY": 0.0, "rotateZ": f64_or(p, "rotateZ", 30.0), "perspective": 0.0, "shadows": false}),
    )
    .ok_or_else(|| bad(CMD, "no 3D scene effect"))?;
    let parent = s.doc()?.insertion_parent();
    let label = "Linear Map of Space";
    let (gid, parts) = s.edit(label, |d, sel| {
        let mut children: Vec<Arc<Node>> = vec![];
        let mut parts = Map::new();
        // the frame keeps the camera still while the lines move: an unpainted square about the origin
        let mut frame = BezPath::new();
        frame.move_to((origin.x - reach, origin.y - reach));
        frame.line_to((origin.x + reach, origin.y - reach));
        frame.line_to((origin.x + reach, origin.y + reach));
        frame.line_to((origin.x - reach, origin.y + reach));
        frame.close_path();
        let mut f = Node::path(d.alloc_id(), PathData::from_bezpath(&frame), Appearance::default());
        f.name = Some("Frame".into());
        children.push(Arc::new(f));
        for (name, look, part, line) in &members {
            let id = d.alloc_id();
            let mut stub = BezPath::new();
            stub.move_to(origin);
            stub.line_to(origin + splinx_geom::Vec2::new(1.0, 0.0));
            if !*line {
                // a label sits upright at the frame's top left
                stub = BezPath::new();
                stub.move_to((origin.x - reach, origin.y - reach + 16.0));
                stub.line_to((origin.x - reach + 1.0, origin.y - reach + 16.0));
            }
            let mut nd = Node::path(id, PathData::from_bezpath(&stub), appearance(*look));
            nd.name = Some(name.clone());
            if *line {
                nd.appearance.effects.push(Effect { id: effects::THREE_D_LINE.into(), params: json!({"points": []}), visible: true });
            } else {
                nd.place3d = Some(splinx_doc::Place3d { face: true, ..Default::default() });
            }
            nd.appearance.effects.push(Effect { id: effects::LINEAR_PART.into(), params: part.clone(), visible: true });
            parts.insert(name.clone(), json!(id.0));
            children.push(Arc::new(nd));
        }
        let gid = match scene {
            Some(sc) => {
                let g = d.node_mut(sc).ok_or(EngineError::NoNode(sc))?;
                if let Some(ch) = g.children_mut() {
                    ch.extend(children);
                }
                g.appearance.effects.retain(|e| e.id != effects::LINEAR_SPACE);
                g.appearance.effects.push(fx.clone());
                sc
            }
            None => {
                let gid = d.alloc_id();
                let mut g = Node::new(gid, NodeKind::Group { children, clip: false });
                g.name = Some("Linear map of space".into());
                g.appearance.effects.push(scene_fx.clone());
                g.appearance.effects.push(fx.clone());
                d.insert(parent, usize::MAX, g)?;
                gid
            }
        };
        sel.set([gid]);
        Ok((gid, parts))
    })?;
    let m = effects::space_matrix(&effects::merged_params(effects::LINEAR_SPACE, &Value::Object(given)));
    Ok(json!({"id": gid.0, "parts": parts, "matrix": rows_json(&m)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_doc::NodeId;

    /// The frames of a 64 × 40 document as PPM bodies.
    fn frames(s: &mut Session, tag: &str) -> Vec<Vec<u8>> {
        let dir = std::env::temp_dir().join(format!("splinx-linear-{tag}-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1})).unwrap();
        let n = r["frames"].as_u64().or_else(|| r["count"].as_u64()).unwrap_or(0) as usize;
        let mut out = vec![];
        for k in 0..n.max(1) {
            let f = std::fs::read(dir.join(format!("f-{:05}.ppm", k + 1))).unwrap();
            out.push(f[f.len() - 64 * 40 * 3..].to_vec());
        }
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn eigen_reports_what_a_matrix_does() {
        let mut s = Session::new();
        let r = s.execute("math.eigen", &json!({"matrix": [[2, 1], [1, 2]]})).unwrap();
        assert_eq!(r["kind"], "distinct");
        assert_eq!(r["values"], json!([[3.0, 0.0], [1.0, 0.0]]));
        assert_eq!(r["det"], 3.0);
        let v = r["lines"][0]["vector"].as_array().unwrap();
        assert!((v[0].as_f64().unwrap() - v[1].as_f64().unwrap()).abs() < 1e-12);
        assert!((r["svd"]["s"][0].as_f64().unwrap() - 3.0).abs() < 1e-12);
        let r = s.execute("math.eigen", &json!({"matrix": [[0, -1], [1, 0]]})).unwrap();
        assert_eq!(r["kind"], "complex");
        assert!((r["theta"].as_f64().unwrap() - 90.0).abs() < 1e-9);
        let r = s.execute("math.eigen", &json!({"matrix": [[1, 1], [0, 1]]})).unwrap();
        assert_eq!(r["kind"], "defective");
        let r = s.execute("math.eigen", &json!({"matrix": [[1, 2], [2, 4]]})).unwrap();
        assert_eq!(r["inverse"], Value::Null);
        assert_eq!(r["log"], Value::Null);
        let r = s.execute("math.eigen", &json!({"matrix": [[2, 0, 0], [0, 3, 4], [0, 4, 9]]})).unwrap();
        assert_eq!(r["lines"].as_array().unwrap().len(), 3);
        for bad_p in [json!({}), json!({"matrix": [[1, 2]]}), json!({"matrix": [[1, 2], [3]]}), json!({"matrix": "I"})] {
            assert!(s.execute("math.eigen", &bad_p).is_err(), "{bad_p}");
        }
    }

    #[test]
    fn matrix_paths_choose_and_explain() {
        let mut s = Session::new();
        let r = s.execute("math.matrixPath", &json!({"to": [[0, -1], [1, 0]], "t": 0.5})).unwrap();
        assert_eq!(r["path"], "exp");
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let m = &r["matrices"][0];
        assert!((m[0][0].as_f64().unwrap() - h).abs() < 1e-12 && (m[1][0].as_f64().unwrap() - h).abs() < 1e-12);
        let r = s.execute("math.matrixPath", &json!({"to": [[1, 2], [3, 4]]})).unwrap();
        assert_eq!(r["path"], "polar");
        assert!(r["note"].as_str().unwrap().contains("singular"));
        let r = s.execute("math.matrixPath", &json!({"to": [[1, 1], [0, 1]], "t": [0, 0.5, 1]})).unwrap();
        assert_eq!(r["path"], "linear");
        assert_eq!(r["matrices"][1], json!([[1.0, 0.5], [0.0, 1.0]]));
        assert_eq!(r["det"], json!([1.0, 1.0, 1.0]));
        for bad_p in [json!({"to": [[1, 0], [0, 1]], "path": "spiral"}), json!({"to": [[1, 0], [0, 1]], "from": [[1, 0, 0], [0, 1, 0], [0, 0, 1]]})] {
            assert!(s.execute("math.matrixPath", &bad_p).is_err(), "{bad_p}");
        }
    }

    #[test]
    fn linear_map_puts_a_keyable_effect_on_art() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 40})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 22, "y": 10, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("math.linearMap", &json!({"ids": [id], "matrix": [[2, 0], [0, 1]], "t": 0.5})).unwrap();
        assert_eq!(r["matrix"], json!([[1.5, 0.0], [0.0, 1.0]]));
        // merged: the matrix stays, the path changes
        let r = s.execute("math.linearMap", &json!({"ids": [id], "path": "polar", "t": 1})).unwrap();
        assert_eq!(r["matrix"], json!([[2.0, 0.0], [0.0, 1.0]]));
        let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
        assert_eq!(n.appearance.effects.len(), 1);
        assert_eq!(n.appearance.effects[0].params["path"], "polar");
        // the art is twice as wide on the page
        let mapped = effects::apply_geometry(&n.appearance.effects, n.path_data().unwrap(), n.geometric_bounds().unwrap());
        let b = mapped.bounds().unwrap();
        assert!((b.width() - 40.0).abs() < 1e-6 && (b.height() - 20.0).abs() < 1e-6, "{b:?}");
        for bad_p in [
            json!({"matrix": [[1, 0], [0, 1]]}),
            json!({"ids": [id], "matrix": [[1, 0, 0], [0, 1, 0], [0, 0, 1]]}),
            json!({"ids": [id], "path": "spiral"}),
            json!({"ids": [id], "matrices": [[[1, 0]]]}),
            json!({"ids": [id], "q": 1}),
            json!({"ids": [id], "span": 0}),
        ] {
            assert!(s.execute("math.linearMap", &bad_p).is_err(), "{bad_p}");
        }
    }

    #[test]
    fn a_plane_moves_as_its_matrix_is_keyed() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 40})).unwrap();
        let r = s
            .execute(
                "math.linearPlane",
                &json!({"x": 0, "y": 0, "width": 64, "height": 40, "span": 8, "matrix": [[1, 0], [0, 1]], "eigen": true, "svd": true, "rows": true, "probe": [1, 1], "orientation": true}),
            )
            .unwrap();
        let g = NodeId(r["id"].as_u64().unwrap());
        assert!(r["parts"]["î"].is_u64() && r["parts"]["Grid"].is_u64());
        let n = s.doc().unwrap().doc.node(g).cloned().unwrap();
        assert!(matches!(n.kind, NodeKind::Group { clip: true, .. }));
        assert_eq!(n.appearance.effects[0].id, effects::LINEAR_MAP);
        // one undo step takes the whole plane away
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.node(g).is_none());
        s.execute("edit.redo", &json!({})).unwrap();
        // keyed from the identity to a quarter turn: the frames differ, and the first is the identity's
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        for (k, v) in [("a", (1.0, 0.0)), ("b", (0.0, -1.0)), ("c", (0.0, 1.0)), ("d", (1.0, 0.0))] {
            let prop = format!("effect:math.linearMap:/{k}");
            s.execute("anim.setKey", &json!({"ids": [g.0], "prop": prop, "t": 0, "value": v.0, "ease": "linear"})).unwrap();
            s.execute("anim.setKey", &json!({"ids": [g.0], "prop": prop, "t": 1, "value": v.1})).unwrap();
        }
        let f = frames(&mut s, "plane");
        assert!(f.len() >= 2);
        assert_ne!(f[0], *f.last().unwrap());
        // the background is the dark theme's
        let px = |f: &Vec<u8>, x: usize, y: usize| [f[(y * 64 + x) * 3], f[(y * 64 + x) * 3 + 1], f[(y * 64 + x) * 3 + 2]];
        assert!(f[0].chunks(3).filter(|c| c == &[8, 7, 42]).count() > 200, "{:?}", px(&f[0], 1, 1));
        for bad_p in [json!({"theme": "neon"}), json!({"probe": [1]}), json!({"grid": 0.001}), json!({"labelSize": 0}), json!({"width": -1})] {
            assert!(s.execute("math.linearPlane", &bad_p).is_err(), "{bad_p}");
        }
    }

    #[test]
    fn sequences_compose_and_undo_step_by_step() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 40})).unwrap();
        let g = s.execute("math.linearPlane", &json!({"x": 0, "y": 0, "width": 64, "height": 40, "matrix": [[1, 0], [0, 1]]})).unwrap()["id"]
            .as_u64()
            .unwrap();
        let r = s
            .execute(
                "math.linearSequence",
                &json!({"id": g, "apply": [[[1, 1], [0, 1]], [[0, -1], [1, 0]]], "inverse": true, "duration": 1, "hold": 0.5}),
            )
            .unwrap();
        // I, shear, turn of the shear, back to the shear, back to I
        assert_eq!(
            r["matrices"],
            json!([
                [[1.0, 0.0], [0.0, 1.0]],
                [[1.0, 1.0], [0.0, 1.0]],
                [[0.0, -1.0], [1.0, 1.0]],
                [[1.0, 1.0], [0.0, 1.0]],
                [[1.0, 0.0], [0.0, 1.0]]
            ])
        );
        assert_eq!(r["times"], json!([[0.0, 1.0], [1.5, 2.5], [3.0, 4.0], [4.5, 5.5]]));
        let at = |s: &mut Session, t: f64| {
            s.execute("anim.valueAt", &json!({"id": g, "prop": "effect:math.linearMap:/step", "t": t})).unwrap().as_f64().unwrap()
        };
        assert_eq!((at(&mut s, 0.0), at(&mut s, 1.2), at(&mut s, 2.5), at(&mut s, 9.0)), (0.0, 1.0, 2.0, 4.0));
        // given again, the old step keys go
        s.execute("math.linearSequence", &json!({"id": g, "matrices": [[[1, 0], [0, 1]], [[2, 0], [0, 2]]], "duration": 2})).unwrap();
        assert_eq!(at(&mut s, 9.0), 1.0);
        for bad_p in [
            json!({"id": g}),
            json!({"id": g, "matrices": [[[1, 0], [0, 1]]]}),
            json!({"id": g, "apply": [[[1, 0], [0, 0]]], "inverse": true}),
            json!({"id": g, "matrices": [[[1, 0], [0, 1]], [[1, 0], [0, 1]]], "duration": 0}),
            json!({"id": 999, "matrices": []}),
        ] {
            assert!(s.execute("math.linearSequence", &bad_p).is_err(), "{bad_p}");
        }
    }

    #[test]
    fn space_draws_lines_in_a_scene() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 40})).unwrap();
        let r =
            s.execute("math.linearSpace", &json!({"matrix": [[1, 0, 0.8], [0, 1, 0.5], [0, 0, 1]], "unit": 6, "lattice": 1, "eigen": true})).unwrap();
        let g = NodeId(r["id"].as_u64().unwrap());
        assert!(r["parts"]["e3"].is_u64() && r["parts"]["Cube edge 0-1"].is_u64());
        let n = s.doc().unwrap().doc.node(g).cloned().unwrap();
        assert!(n.appearance.effects.iter().any(|e| e.id == "threeD.scene") && n.appearance.effects.iter().any(|e| e.id == effects::LINEAR_SPACE));
        // keyed from the identity: the frames differ
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g.0], "prop": "effect:math.linearSpace:/t", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g.0], "prop": "effect:math.linearSpace:/t", "t": 1, "value": 1})).unwrap();
        let f = frames(&mut s, "space");
        assert_ne!(f[0], *f.last().unwrap());
        // a sequence works on the scene too
        let r = s.execute("math.linearSequence", &json!({"id": g.0, "apply": [[[2, 0, 0], [0, 1, 0], [0, 0, 1]]]})).unwrap();
        assert_eq!(r["matrices"].as_array().unwrap().len(), 2);
        assert!(s.execute("math.linearSpace", &json!({"matrix": [[1, 0], [0, 1]]})).is_err());
        assert!(s.execute("math.linearSpace", &json!({"lattice": 9})).is_err());
    }
}
