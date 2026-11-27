//! Constructions (`math.construction`): a dynamic geometry figure as a live effect on a group. The effect holds the
//! construction ([`splinx_math::construct`]) as named objects; members of the group with a **Construction Part**
//! effect (`math.constructionPart {obj, …}`) are drawn from them every frame.
//!
//! The objects are a map from names to definitions, `objects: {A: {kind: "point", x, y}, c: {kind: "circle", of:
//! ["O", "A"]}, …}`, each `of` naming its inputs. Free numbers are keyable: `effect:math.construction:/objects/A/x`,
//! `/objects/P/t` (a point on an object), `/objects/r/angle` (a rotation), `/objects/m/t` (a translation).

use std::f64::consts::TAU;

use kurbo::{Affine, BezPath, Point, Rect, Vec2};
use serde_json::{Map, Value, json};
use splinx_geom::PathData;
use splinx_math::Program;
use splinx_math::construct::{Construction, Def, Extent, Kind, MAX_OBJECTS, P as P2, Param, Val};
use splinx_math::linalg;

/// The effect's id.
pub const CONSTRUCTION: &str = "math.construction";

/// The kinds, with their inputs and numbers, as the docs list them.
pub const KINDS_DOC: &str = "point {x, y} (free), on {of: [circle|arc|line], t} (circle: radians; arc, line: 0–1 from its first point), midpoint {of: [A, B]}, foot {of: [P, line]}, intersect {of: [a, b] (lines or circles), which: 0|1}, centroid|circumcenter|orthocenter|incenter {of: [A, B, C]}, line|segment|ray {of: [A, B]}, perpendicular|parallel {of: [line, P]}, bisector {of: [A, B]}, angleBisector {of: [A, V, B]}, tangent {of: [circle, P], which: 0|1}, circle {of: [O, A]} or {of: [O], r}, circumcircle|incircle {of: [A, B, C]}, arc {of: [O, A, B]} (about O from A counter-clockwise to OB), polygon {of: [A, B, C, …]}, reflect {of: [obj, line|point]}, rotate {of: [obj, O], angle: deg}, translate {of: [obj, A, B], t} (by t · AB), angle {of: [A, V, B]} (its size in degrees), length {of: [A, B] | [segment]}, area {of: [polygon|circle]}, calc {expr} (a formula of measures by name: \"a + b + c\"; names of built-in functions such as gamma can't be used), locus {of: [point, driver], param: x|y|t|angle, from, to, n: 240, trace: false} (the point's path as the driver's number runs; trace: only up to its value now), ticks|parallelMarks {of: [A, B] | [segment], n: 1–6}";

/// A finite number of `o`.
fn num(o: &Map<String, Value>, k: &str) -> Option<f64> {
    o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite())
}

fn names(o: &Map<String, Value>) -> Result<Vec<String>, String> {
    match o.get("of") {
        None => Ok(vec![]),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| "of: names of objects".to_string())).collect(),
        Some(_) => Err("of: a list of object names".into()),
    }
}

/// One definition from its JSON (`{kind, of, …}`).
pub fn def_of(id: &str, v: &Value) -> Result<Def, String> {
    let o = v.as_object().ok_or_else(|| format!("{id}: an object {{kind, of, …}}"))?;
    let kind = o.get("kind").and_then(Value::as_str).ok_or_else(|| format!("{id}: kind is required"))?;
    let of = names(o).map_err(|e| format!("{id}: {e}"))?;
    let want = |n: usize| -> Result<(), String> {
        if of.len() == n { Ok(()) } else { Err(format!("{id}: {kind} is built from {n} object{} (of)", if n == 1 { "" } else { "s" })) }
    };
    let a = |i: usize| of.get(i).cloned().unwrap_or_default();
    let which = || o.get("which").and_then(Value::as_u64).map_or(0, |w| usize::from(w >= 1));
    let need = |k: &str| num(o, k).ok_or_else(|| format!("{id}: {kind} needs a number {k}"));
    use Kind::*;
    let k = match kind {
        "point" => {
            want(0)?;
            Point { x: num(o, "x").unwrap_or(0.0), y: num(o, "y").unwrap_or(0.0) }
        }
        "on" => {
            want(1)?;
            On { of: a(0), t: num(o, "t").unwrap_or(0.0) }
        }
        "midpoint" => {
            want(2)?;
            Midpoint(a(0), a(1))
        }
        "foot" => {
            want(2)?;
            Foot(a(0), a(1))
        }
        "intersect" => {
            want(2)?;
            Intersect { a: a(0), b: a(1), which: which() }
        }
        "centroid" | "circumcenter" | "orthocenter" | "incenter" | "circumcircle" | "incircle" | "angle" | "angleBisector" => {
            want(3)?;
            let (x, y, z) = (a(0), a(1), a(2));
            match kind {
                "centroid" => Centroid(x, y, z),
                "circumcenter" => Circumcenter(x, y, z),
                "orthocenter" => Orthocenter(x, y, z),
                "incenter" => Incenter(x, y, z),
                "circumcircle" => Circumcircle(x, y, z),
                "incircle" => Incircle(x, y, z),
                "angle" => Angle(x, y, z),
                _ => AngleBisector(x, y, z),
            }
        }
        "line" | "segment" | "ray" => {
            want(2)?;
            let e = match kind {
                "line" => Extent::Line,
                "segment" => Extent::Segment,
                _ => Extent::Ray,
            };
            Line(a(0), a(1), e)
        }
        "perpendicular" => {
            want(2)?;
            Perpendicular { line: a(0), through: a(1) }
        }
        "parallel" => {
            want(2)?;
            Parallel { line: a(0), through: a(1) }
        }
        "bisector" => {
            want(2)?;
            Bisector(a(0), a(1))
        }
        "tangent" => {
            want(2)?;
            Tangent { circle: a(0), from: a(1), which: which() }
        }
        "circle" => {
            if of.len() == 1 {
                let r = need("r")?;
                if r < 0.0 {
                    return Err(format!("{id}: r ≥ 0"));
                }
                CircleR { center: a(0), r }
            } else {
                want(2)?;
                Circle { center: a(0), through: a(1) }
            }
        }
        "arc" => {
            want(3)?;
            Arc { center: a(0), from: a(1), to: a(2) }
        }
        "polygon" => Polygon(of.clone()),
        "reflect" => {
            want(2)?;
            Reflect { obj: a(0), mirror: a(1) }
        }
        "rotate" => {
            want(2)?;
            Rotate { obj: a(0), center: a(1), angle: num(o, "angle").unwrap_or(0.0) }
        }
        "translate" => {
            want(3)?;
            Translate { obj: a(0), from: a(1), to: a(2), t: num(o, "t").unwrap_or(1.0) }
        }
        "length" => {
            if of.len() == 1 {
                Length(a(0), None)
            } else {
                want(2)?;
                Length(a(0), Some(a(1)))
            }
        }
        "area" => {
            want(1)?;
            Area(a(0))
        }
        "calc" => {
            let src = o.get("expr").and_then(Value::as_str).ok_or_else(|| format!("{id}: calc needs expr, a formula of measures"))?;
            if src.len() > 2000 {
                return Err(format!("{id}: expr is at most 2000 characters"));
            }
            let program = Program::compile(src).map_err(|e| format!("{id}: {e}"))?;
            let args = program.params().to_vec();
            Calc { program, args }
        }
        "locus" => {
            want(2)?;
            let param =
                Param::parse(o.get("param").and_then(Value::as_str).unwrap_or("t")).ok_or_else(|| format!("{id}: param is x, y, t or angle"))?;
            let n = o.get("n").and_then(Value::as_u64).unwrap_or(240).clamp(2, splinx_math::construct::MAX_SAMPLES as u64) as usize;
            Locus {
                point: a(0),
                driver: a(1),
                param,
                from: need("from")?,
                to: need("to")?,
                n,
                trace: o.get("trace").and_then(Value::as_bool).unwrap_or(false),
            }
        }
        "ticks" | "parallelMarks" => {
            let n = o.get("n").and_then(Value::as_u64).unwrap_or(1).clamp(1, 6) as u32;
            let parallel = kind == "parallelMarks";
            match of.len() {
                1 => Mark { of: a(0), to: None, n, parallel },
                _ => {
                    want(2)?;
                    Mark { of: a(0), to: Some(a(1)), n, parallel }
                }
            }
        }
        other => return Err(format!("{id}: unknown kind {other:?} ({KINDS_DOC})")),
    };
    Ok(Def { id: id.to_string(), kind: k })
}

/// The definitions of `objects` (a map from names to definitions).
pub fn defs_of(objects: &Value) -> Result<Vec<Def>, String> {
    let Some(map) = objects.as_object() else {
        return if objects.is_null() { Ok(vec![]) } else { Err("objects: a map from names to {kind, of, …}".into()) };
    };
    if map.len() > MAX_OBJECTS {
        return Err(format!("objects: at most {MAX_OBJECTS}"));
    }
    map.iter().map(|(k, v)| def_of(k, v)).collect()
}

/// The construction of an effect's parameters (`objects`).
pub fn construction_of(p: &Value) -> Result<Construction, String> {
    let defs = defs_of(p.get("objects").unwrap_or(&Value::Null))?;
    Construction::build(&defs).map_err(|e| e.to_string())
}

fn pt(p: [f64; 2]) -> Value {
    json!([p[0], p[1]])
}

/// A value as JSON: a point `[x, y]`, a line `{p, q, extent}`, a circle `{center, r}`, an arc `{center, r, from, to}`
/// (degrees), a polygon `[[x, y], …]`, an angle `{degrees, a, v, b}`, a measure (a number), a locus `[[[x, y], …], …]`
/// (its runs), marks `{p, q, n, parallel}`, or null (undefined).
pub fn val_json(v: &Val) -> Value {
    match v {
        Val::None => Value::Null,
        Val::Point(p) => pt(*p),
        Val::Line { p, q, extent } => {
            let e = match extent {
                Extent::Line => "line",
                Extent::Segment => "segment",
                Extent::Ray => "ray",
            };
            json!({"p": pt(*p), "q": pt(*q), "extent": e})
        }
        Val::Circle { c, r, .. } => json!({"center": pt(*c), "r": r}),
        Val::Arc { c, r, a0, a1 } => json!({"center": pt(*c), "r": r, "from": a0.to_degrees(), "to": a1.to_degrees()}),
        Val::Polygon(ps) => Value::Array(ps.iter().map(|p| pt(*p)).collect()),
        Val::Angle { a, v, b, deg } => json!({"degrees": deg, "a": pt(*a), "v": pt(*v), "b": pt(*b)}),
        Val::Number(x) => json!(x),
        Val::Curve(runs) => Value::Array(runs.iter().map(|r| Value::Array(r.iter().map(|p| pt(*p)).collect())).collect()),
        Val::Mark { p, q, n, parallel } => json!({"p": pt(*p), "q": pt(*q), "n": n, "parallel": parallel}),
    }
}

/// Every object's value by name.
pub fn values_json(c: &Construction, vals: &[Val]) -> Map<String, Value> {
    c.ids().iter().zip(vals).map(|(id, v)| (id.clone(), val_json(v))).collect()
}

// ---------------------------------------------------------------- drawing

/// The part effect's id: what a member of a construction group draws.
pub const CONSTRUCTION_PART: &str = "math.constructionPart";

/// Defaults (also the catalogue's).
pub fn construction_defaults() -> Value {
    json!({"cx": 0.0, "cy": 0.0, "span": 10.0, "objects": {}})
}

/// The part effect's defaults.
pub fn part_defaults() -> Value {
    json!({"obj": "", "draw": 1.0})
}

/// The catalogue's documentation.
pub const CONSTRUCTION_DOC: &str = "{cx, cy: the window's centre (0, 0), span: its width in data units across the group's box (10; y up), objects: {name: {kind, of: [names], …}} (see math.construction.eval for the kinds)} a dynamic geometry figure on a group: each member with a Construction Part effect is drawn from one object every frame, so moving a free point moves everything built from it. Free numbers are keyable: effect:math.construction:/objects/A/x, /objects/P/t, /objects/r/angle; math.construction.create makes one";

/// The part effect's documentation.
pub const PART_DOC: &str = "{obj: an object's name (none: the member is left as it is, like the window), draw: 0–1 (1; how much is drawn: segments grow from their first point, lines from the middle, circles like a compass from the point they pass through, arcs and polygons along their length, points, labels and marks grow in; keyable as effect:math.constructionPart:/draw), as: \"shape\"|\"label\"|\"sector\" (shape: the object itself; label: text at it; sector: an angle's filled wedge), r: pt (points: 3.5), radius: pt (angle marks: 20), arcs: 1–4 (angle marks: equal angles share a count), spacing: pt (4), right: bool (a square mark; default when the angle is 90°), size: pt (marks: 10; labels: 14), at: 0–1 (marks along the segment: 0.5), text: label text ({name} is replaced by that measure's value, angles in degrees; default the object's name, or its value for a measure), digits: 0–6 (2), offset: [dx, dy] pt (labels, y down: [7, -7] by points), x, y: data units (a measure's label without an object to sit by: by default at the window's foot, left, one row up per row)} what a member of a group with a Construction effect draws, from the group's construction each frame; outside such a group it changes nothing";

fn f(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// The view of a construction's window in a box, and the construction worked out: shared by every member, so a group
/// is evaluated once per frame however many members it has.
pub struct Figure {
    fc: Point,
    dc: [f64; 2],
    /// Data units per pt.
    k: f64,
    window: [f64; 4],
    c: Construction,
    vals: Vec<Val>,
}

impl Figure {
    /// The construction of `p` in the box `b`, worked out (none when the window or the construction is bad).
    pub fn new(p: &Value, b: Rect) -> Option<Figure> {
        let span = f(p, "span", 10.0);
        if !(span > 0.0 && span < 1e12 && b.width() > 1e-6 && b.height() >= 0.0 && b.height() / b.width() < 1e6) {
            return None;
        }
        let k = span / b.width();
        let dc = [f(p, "cx", 0.0), f(p, "cy", 0.0)];
        let (hw, hh) = (span / 2.0, b.height() * k / 2.0);
        let c = construction_of(p).ok()?;
        let vals = c.eval();
        Some(Figure { fc: b.center(), dc, k, window: [dc[0] - hw, dc[1] - hh, dc[0] + hw, dc[1] + hh], c, vals })
    }

    /// The value of the object called `id`.
    pub fn value(&self, id: &str) -> Option<&Val> {
        self.vals.get(self.c.index(id)?)
    }

    pub fn construction(&self) -> &Construction {
        &self.c
    }

    pub fn values(&self) -> &[Val] {
        &self.vals
    }

    /// Page point of data point `p`.
    pub fn page(&self, p: P2) -> Point {
        Point::new(self.fc.x + (p[0] - self.dc[0]) / self.k, self.fc.y - (p[1] - self.dc[1]) / self.k)
    }

    /// Data point of page point `q`.
    pub fn data(&self, q: Point) -> P2 {
        [self.dc[0] + (q.x - self.fc.x) * self.k, self.dc[1] - (q.y - self.fc.y) * self.k]
    }

    /// Data units per pt.
    pub fn scale(&self) -> f64 {
        self.k
    }

    /// The member's geometry: `path` replaced by its part's drawing (`part` none, or without `obj`: as it is).
    pub fn draw(&self, path: &PathData, part: Option<&Value>) -> PathData {
        let Some(q) = part else { return path.clone() };
        let obj = q.get("obj").and_then(Value::as_str).unwrap_or("");
        if obj.is_empty() {
            return path.clone();
        }
        let Some(v) = self.value(obj) else { return PathData::default() };
        let d = f(q, "draw", 1.0).clamp(0.0, 1.0);
        if d <= 0.0 {
            return PathData::default();
        }
        let mut out = BezPath::new();
        match q.get("as").and_then(Value::as_str).unwrap_or("shape") {
            "label" => return self.label(obj, v, q, d),
            "sector" => self.sector(&mut out, v, q, d),
            _ => self.shape(&mut out, v, q, d),
        }
        PathData::from_bezpath(&out)
    }

    fn reach(&self) -> f64 {
        4.0 * (self.window[2] - self.window[0]).max(self.window[3] - self.window[1]) + self.dc[0].hypot(self.dc[1])
    }

    /// The part of the segment a–b inside the window, as data points.
    fn clip(&self, a: P2, b: P2) -> Option<(P2, P2)> {
        let (t0, t1) = linalg::clip_segment(a, b, self.window)?;
        let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        Some((at(t0), at(t1)))
    }

    fn polyline(&self, out: &mut BezPath, pts: &[P2], d: f64, close: bool) {
        // the first d of its length
        let mut total = 0.0;
        for w in pts.windows(2) {
            total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        }
        let Some(first) = pts.first() else { return };
        let mut left = total * d;
        out.move_to(self.page(*first));
        for w in pts.windows(2) {
            let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if l >= left {
                let s = if l > 0.0 { left / l } else { 0.0 };
                out.line_to(self.page([w[0][0] + (w[1][0] - w[0][0]) * s, w[0][1] + (w[1][1] - w[0][1]) * s]));
                return;
            }
            out.line_to(self.page(w[1]));
            left -= l;
        }
        if close && d >= 1.0 {
            out.close_path();
        }
    }

    /// An arc about `c` (data) of radius `r` pt from data angle `a0` sweeping `sweep` (radians, counter-clockwise
    /// in data space).
    fn arc_pt(&self, out: &mut BezPath, c: P2, r: f64, a0: f64, sweep: f64, start: bool) {
        if !(r > 0.0 && r.is_finite() && sweep.is_finite() && a0.is_finite()) {
            return;
        }
        let pc = self.page(c);
        // page y runs down: a data angle a is the page angle −a
        let arc = kurbo::Arc::new(pc, (r, r), -a0, -sweep, 0.0);
        let p0 = Point::new(pc.x + r * a0.cos(), pc.y - r * a0.sin());
        if start {
            out.move_to(p0);
        } else {
            out.line_to(p0);
        }
        arc.to_cubic_beziers(0.05, |p1, p2, p3| out.curve_to(p1, p2, p3));
    }

    fn shape(&self, out: &mut BezPath, v: &Val, q: &Value, d: f64) {
        match v {
            Val::Point(p) => {
                let r = f(q, "r", 3.5).clamp(0.0, 200.0) * d;
                if r > 0.0 {
                    self.arc_pt(out, *p, r, 0.0, TAU, true);
                    if !out.elements().is_empty() {
                        out.close_path();
                    }
                }
            }
            Val::Line { p, q: e, extent } => {
                let dir = [e[0] - p[0], e[1] - p[1]];
                let l = dir[0].hypot(dir[1]);
                if l <= 0.0 {
                    return;
                }
                let u = [dir[0] / l * self.reach(), dir[1] / l * self.reach()];
                let (a, b) = match extent {
                    Extent::Segment => (*p, *e),
                    Extent::Ray => (*p, [p[0] + u[0], p[1] + u[1]]),
                    Extent::Line => ([p[0] - u[0], p[1] - u[1]], [p[0] + u[0], p[1] + u[1]]),
                };
                let Some((a, b)) = self.clip(a, b) else { return };
                let (a, b) = if *extent == Extent::Line {
                    // grows from the middle out
                    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    let h = [(b[0] - a[0]) / 2.0 * d, (b[1] - a[1]) / 2.0 * d];
                    ([m[0] - h[0], m[1] - h[1]], [m[0] + h[0], m[1] + h[1]])
                } else {
                    (a, [a[0] + (b[0] - a[0]) * d, a[1] + (b[1] - a[1]) * d])
                };
                out.move_to(self.page(a));
                out.line_to(self.page(b));
            }
            Val::Circle { c, r, start } => {
                self.arc_pt(out, *c, r / self.k, *start, TAU * d, true);
                if d >= 1.0 && !out.elements().is_empty() {
                    out.close_path();
                }
            }
            Val::Arc { c, r, a0, a1 } => self.arc_pt(out, *c, r / self.k, *a0, (a1 - a0) * d, true),
            Val::Polygon(ps) => {
                let mut pts = ps.clone();
                if let Some(first) = ps.first() {
                    pts.push(*first);
                }
                self.polyline(out, &pts, d, true);
            }
            Val::Curve(runs) => {
                let total: usize = runs.iter().map(Vec::len).sum();
                let mut left = (total as f64 * d).round() as usize;
                for run in runs {
                    if left < 2 {
                        break;
                    }
                    let n = run.len().min(left);
                    self.polyline(out, &run[..n], 1.0, false);
                    left -= n;
                }
            }
            Val::Angle { a, v, b, deg } => self.angle_mark(out, *a, *v, *b, *deg, q, d),
            Val::Mark { p, q: e, n, parallel } => self.marks(out, *p, *e, *n, *parallel, q, d),
            Val::None | Val::Number(_) => {}
        }
    }

    /// The data angle of the ray v → a, and the signed sweep (−π, π] to the ray v → b.
    fn angle_span(a: P2, v: P2, b: P2) -> (f64, f64) {
        let a0 = (a[1] - v[1]).atan2(a[0] - v[0]);
        let a1 = (b[1] - v[1]).atan2(b[0] - v[0]);
        let mut s = (a1 - a0).rem_euclid(TAU);
        if s > std::f64::consts::PI {
            s -= TAU;
        }
        (a0, s)
    }

    fn is_right(q: &Value, deg: f64) -> bool {
        q.get("right").and_then(Value::as_bool).unwrap_or((deg - 90.0).abs() < 0.5)
    }

    #[allow(clippy::too_many_arguments)]
    fn angle_mark(&self, out: &mut BezPath, a: P2, v: P2, b: P2, deg: f64, q: &Value, d: f64) {
        let r = f(q, "radius", 20.0).clamp(1.0, 500.0);
        let (a0, s) = Self::angle_span(a, v, b);
        if Self::is_right(q, deg) {
            let k = r / std::f64::consts::SQRT_2 * self.k;
            let (ua, ub) = ([a0.cos(), a0.sin()], [(a0 + s).cos(), (a0 + s).sin()]);
            let p1 = [v[0] + ua[0] * k, v[1] + ua[1] * k];
            let p2 = [v[0] + (ua[0] + ub[0]) * k, v[1] + (ua[1] + ub[1]) * k];
            let p3 = [v[0] + ub[0] * k, v[1] + ub[1] * k];
            self.polyline(out, &[p1, p2, p3], d, false);
            return;
        }
        let n = f(q, "arcs", 1.0).clamp(1.0, 4.0) as usize;
        let gap = f(q, "spacing", 4.0).clamp(0.5, 50.0);
        for i in 0..n {
            self.arc_pt(out, v, r + i as f64 * gap, a0, s * d, true);
        }
    }

    fn sector(&self, out: &mut BezPath, v: &Val, q: &Value, d: f64) {
        let Val::Angle { a, v, b, deg } = v else { return self.shape(out, v, q, d) };
        let r = f(q, "radius", 20.0).clamp(1.0, 500.0);
        let (a0, s) = Self::angle_span(*a, *v, *b);
        if Self::is_right(q, *deg) {
            let k = r / std::f64::consts::SQRT_2 * self.k * d;
            let (ua, ub) = ([a0.cos(), a0.sin()], [(a0 + s).cos(), (a0 + s).sin()]);
            out.move_to(self.page(*v));
            out.line_to(self.page([v[0] + ua[0] * k, v[1] + ua[1] * k]));
            out.line_to(self.page([v[0] + (ua[0] + ub[0]) * k, v[1] + (ua[1] + ub[1]) * k]));
            out.line_to(self.page([v[0] + ub[0] * k, v[1] + ub[1] * k]));
            out.close_path();
            return;
        }
        out.move_to(self.page(*v));
        self.arc_pt(out, *v, r, a0, s * d, false);
        out.close_path();
    }

    #[allow(clippy::too_many_arguments)]
    fn marks(&self, out: &mut BezPath, p: P2, e: P2, n: u32, parallel: bool, q: &Value, d: f64) {
        let (pa, pb) = (self.page(p), self.page(e));
        let dv = pb - pa;
        let l = dv.hypot();
        if l <= 1e-9 {
            return;
        }
        let u = dv / l;
        let nrm = Vec2::new(-u.y, u.x);
        let size = f(q, "size", if parallel { 9.0 } else { 10.0 }).clamp(1.0, 200.0) * d;
        let gap = f(q, "spacing", if parallel { 5.0 } else { 4.0 }).clamp(0.5, 100.0);
        let mid = pa + dv * f(q, "at", 0.5).clamp(0.0, 1.0);
        let n = n.clamp(1, 6) as usize;
        for i in 0..n {
            let off = (i as f64 - (n as f64 - 1.0) / 2.0) * gap;
            let c = mid + u * off;
            if parallel {
                // an open arrowhead pointing p → q
                let back = c - u * (size * 0.6);
                out.move_to(back + nrm * (size * 0.5));
                out.line_to(c);
                out.line_to(back - nrm * (size * 0.5));
            } else {
                out.move_to(c + nrm * (size / 2.0));
                out.line_to(c - nrm * (size / 2.0));
            }
        }
    }

    /// A measure's value as text (angles in degrees with °).
    fn measure_text(&self, id: &str, digits: usize) -> Option<String> {
        let v = self.value(id)?;
        let x = v.number()?;
        let s = format!("{:.*}", digits, if x.abs() < 0.5 * 10f64.powi(-(digits as i32)) { 0.0 } else { x }).replace('-', "\u{2212}");
        Some(if matches!(v, Val::Angle { .. }) { format!("{s}°") } else { s })
    }

    /// The label's text: `text` with `{name}` replaced by measures, or the object's name (a measure: its value).
    pub fn label_text(&self, obj: &str, v: &Val, q: &Value) -> String {
        let digits = f(q, "digits", 2.0).clamp(0.0, 6.0) as usize;
        let given = q.get("text").and_then(Value::as_str);
        let template = match given {
            Some(t) => t.to_string(),
            None if v.number().is_some() => format!("{{{obj}}}"),
            None => obj.to_string(),
        };
        let mut out = String::new();
        let mut rest = template.as_str();
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            match after.find('}') {
                Some(j) => {
                    let name = &after[..j];
                    out.push_str(&self.measure_text(name, digits).unwrap_or_else(|| "–".into()));
                    rest = &after[j + 1..];
                }
                None => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// Where a label sits (page point) and its anchor (0 left, 0.5 centred).
    fn label_place(&self, v: &Val, q: &Value, size: f64) -> Option<(Point, f64)> {
        let off = q.get("offset").and_then(Value::as_array).and_then(|a| Some(Vec2::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?)));
        let shift = |p: Point, d: Vec2| p + off.unwrap_or(d);
        Some(match v {
            Val::Point(p) => (shift(self.page(*p), Vec2::new(7.0, -7.0)), 0.0),
            Val::Line { p, q: e, extent } => {
                let (a, b) = match extent {
                    Extent::Segment => (*p, *e),
                    _ => self.clip(*p, *e).unwrap_or((*p, *e)),
                };
                let (pa, pb) = (self.page(a), self.page(b));
                let m = pa.midpoint(pb);
                let dv = pb - pa;
                let l = dv.hypot().max(1e-9);
                let mut nrm = Vec2::new(dv.y, -dv.x) / l;
                if nrm.y > 0.0 {
                    nrm = -nrm;
                }
                (shift(m, nrm * (0.8 * size) + Vec2::new(0.0, 0.35 * size)), 0.5)
            }
            Val::Circle { c, r, .. } | Val::Arc { c, r, .. } => {
                let a = std::f64::consts::FRAC_PI_4;
                (shift(self.page([c[0] + r * a.cos(), c[1] + r * a.sin()]), Vec2::new(5.0, -5.0)), 0.0)
            }
            Val::Polygon(ps) if !ps.is_empty() => {
                let n = ps.len() as f64;
                let cx = ps.iter().map(|p| p[0]).sum::<f64>() / n;
                let cy = ps.iter().map(|p| p[1]).sum::<f64>() / n;
                (shift(self.page([cx, cy]), Vec2::new(0.0, 0.35 * size)), 0.5)
            }
            Val::Angle { a, v, b, .. } => {
                let (a0, s) = Self::angle_span(*a, *v, *b);
                let mid = a0 + s / 2.0;
                let r = f(q, "radius", 20.0) + f(q, "gap", 0.9 * size);
                let pv = self.page(*v);
                (shift(Point::new(pv.x + r * mid.cos(), pv.y - r * mid.sin()), Vec2::new(0.0, 0.35 * size)), 0.5)
            }
            Val::Mark { p, q: e, .. } => (shift(self.page(*p).midpoint(self.page(*e)), Vec2::new(0.0, -0.8 * size)), 0.5),
            _ => {
                let (w, h) = (self.window[2] - self.window[0], self.window[3] - self.window[1]);
                let x = f(q, "x", self.window[0] + 0.03 * w);
                // readouts stack up from the window's foot, clear of what stands above the figure
                let row = f(q, "row", 0.0).clamp(0.0, 1000.0);
                let y = f(q, "y", self.window[1] + 0.05 * h + row * 1.5 * size * self.k);
                (shift(self.page([x, y]), Vec2::ZERO), 0.0)
            }
        })
    }

    fn label(&self, obj: &str, v: &Val, q: &Value, d: f64) -> PathData {
        let size = f(q, "size", 14.0).clamp(1.0, 500.0);
        // a measure may sit by another object
        let at = q.get("at").and_then(Value::as_str).and_then(|n| self.value(n)).unwrap_or(v);
        if v.is_none() {
            return PathData::default();
        }
        let s = self.label_text(obj, v, q);
        if s.trim().is_empty() {
            return PathData::default();
        }
        let Some((base, anchor)) = self.label_place(at, q, size) else { return PathData::default() };
        let style = splinx_doc::text::CharStyle { size, ..Default::default() };
        let t = splinx_doc::TextObject::point(Point::ZERO, &s, style);
        let (_, outline) = crate::reshape::glyph_outlines(&t);
        let bb = kurbo::Shape::bounding_box(&outline);
        let mut base = base;
        base.x -= anchor * bb.width();
        // grows in about the text's middle
        let c = Point::new(base.x + bb.center().x, base.y + bb.center().y);
        let xf = Affine::translate(c.to_vec2()) * Affine::scale(d) * Affine::translate(-c.to_vec2()) * Affine::translate(base.to_vec2());
        PathData::from_bezpath(&(xf * outline))
    }
}

/// The parameters of `n`'s Construction Part effect.
pub fn part_of(n: &splinx_doc::Node) -> Option<&Value> {
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == CONSTRUCTION_PART).map(|e| &e.params)
}

/// One path drawn from a construction (outside a group: its own part).
pub fn construction(path: &PathData, b: Rect, p: &Value, part: Option<&Value>) -> PathData {
    Figure::new(p, b).map_or_else(|| path.clone(), |fig| fig.draw(path, part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_read_from_json_and_evaluate() {
        let p = json!({"objects": {
            "A": {"kind": "point", "x": 0, "y": 0},
            "B": {"kind": "point", "x": 4, "y": 0},
            "C": {"kind": "point", "x": 0, "y": 3},
            "tri": {"kind": "polygon", "of": ["A", "B", "C"]},
            "area": {"kind": "area", "of": ["tri"]},
            "c": {"kind": "length", "of": ["B", "C"]},
            "alpha": {"kind": "angle", "of": ["B", "A", "C"]},
            "beta": {"kind": "angle", "of": ["C", "B", "A"]},
            "g": {"kind": "angle", "of": ["A", "C", "B"]},
            "sum": {"kind": "calc", "expr": "alpha + beta + g"},
            "k": {"kind": "circle", "of": ["A"], "r": 2},
            "ticks": {"kind": "ticks", "of": ["A", "B"], "n": 2},
        }});
        let c = construction_of(&p).unwrap();
        let v = values_json(&c, &c.eval());
        assert_eq!(v["area"], json!(6.0));
        assert_eq!(v["c"], json!(5.0));
        assert_eq!(v["alpha"]["degrees"], json!(90.0));
        assert!((v["sum"].as_f64().unwrap() - 180.0).abs() < 1e-12);
        assert_eq!(v["k"]["r"], json!(2.0));
        assert_eq!(v["ticks"]["n"], json!(2));
    }

    #[test]
    fn bad_definitions_say_what_is_wrong() {
        let bad = |o: Value| construction_of(&json!({"objects": o})).unwrap_err();
        assert!(bad(json!({"A": {"kind": "blob"}})).contains("unknown kind"));
        assert!(bad(json!({"A": {"kind": "midpoint", "of": ["B"]}})).contains("2 objects"));
        assert!(bad(json!({"A": {"kind": "midpoint", "of": ["B", "C"]}})).contains("no object"));
        assert!(bad(json!({"A": {"kind": "circle", "of": ["B"]}})).contains("needs a number r"));
        assert!(bad(json!({"A": {"kind": "calc", "expr": "1 +"}})).starts_with("A:"));
        assert!(bad(json!({"A": {"kind": "locus", "of": ["B", "C"], "from": 0}})).contains("to"));
        assert!(bad(json!([1, 2])).contains("objects"));
    }

    const BOX: Rect = Rect::new(0.0, 0.0, 400.0, 240.0);

    fn fig() -> Figure {
        // 40 pt per unit, the origin at (200, 120)
        let p = json!({"objects": {
            "A": {"kind": "point", "x": -2, "y": 0},
            "B": {"kind": "point", "x": 2, "y": 0},
            "O": {"kind": "midpoint", "of": ["A", "B"]},
            "c": {"kind": "circle", "of": ["O", "B"]},
            "P": {"kind": "on", "of": ["c"], "t": std::f64::consts::FRAC_PI_2},
            "ab": {"kind": "segment", "of": ["A", "B"]},
            "l": {"kind": "line", "of": ["A", "B"]},
            "ang": {"kind": "angle", "of": ["A", "P", "B"]},
            "len": {"kind": "length", "of": ["A", "P"]},
            "t": {"kind": "ticks", "of": ["A", "O"], "n": 2},
        }});
        Figure::new(&p, BOX).unwrap()
    }

    fn pts(p: &PathData) -> Vec<Point> {
        p.to_bezpath().elements().iter().filter_map(|e| e.end_point()).collect()
    }

    fn stub() -> PathData {
        let mut b = BezPath::new();
        b.move_to((200.0, 120.0));
        b.line_to((201.0, 120.0));
        PathData::from_bezpath(&b)
    }

    #[test]
    fn parts_are_drawn_from_the_construction() {
        let f = fig();
        let part = |q: Value| f.draw(&stub(), Some(&q));
        // a segment from A (120, 120) to B (280, 120), half drawn
        assert_eq!(pts(&part(json!({"obj": "ab"}))), vec![Point::new(120.0, 120.0), Point::new(280.0, 120.0)]);
        assert_eq!(pts(&part(json!({"obj": "ab", "draw": 0.5})))[1], Point::new(200.0, 120.0));
        assert!(part(json!({"obj": "ab", "draw": 0})).is_empty());
        // a line runs across the whole window
        let l = pts(&part(json!({"obj": "l"})));
        assert!((l[0].x - 0.0).abs() < 1e-9 && (l[1].x - 400.0).abs() < 1e-9, "{l:?}");
        // the circle starts at B like a compass: a quarter drawn ends at P (200, 40)
        let c = pts(&part(json!({"obj": "c", "draw": 0.25})));
        assert!((c[0] - Point::new(280.0, 120.0)).hypot() < 1e-9 && (c.last().unwrap().to_vec2() - Vec2::new(200.0, 40.0)).hypot() < 1e-6, "{c:?}");
        // a point is a dot
        let b = part(json!({"obj": "P", "r": 4})).to_bezpath();
        assert!((kurbo::Shape::bounding_box(&b).center() - Point::new(200.0, 40.0)).hypot() < 1e-6);
        // Thales: the angle at P is right, marked with a square
        assert_eq!(pts(&part(json!({"obj": "ang"}))).len(), 3);
        assert!(pts(&part(json!({"obj": "ang", "right": false, "arcs": 2}))).len() >= 4);
        assert!(!part(json!({"obj": "ang", "as": "sector"})).is_empty());
        // two ticks across A–O
        assert_eq!(pts(&part(json!({"obj": "t"}))).len(), 4);
        // labels are glyph outlines; a measure's label shows its value
        assert!(!part(json!({"obj": "A", "as": "label"})).is_empty());
        assert_eq!(f.label_text("len", f.value("len").unwrap(), &json!({})), "2.83");
        // a measure's readout sits at the window's foot, rows stacking up
        let foot = |row: f64| kurbo::Shape::bounding_box(&part(json!({"obj": "len", "as": "label", "row": row})).to_bezpath()).center().y;
        assert!(foot(0.0) > 200.0 && foot(1.0) < foot(0.0), "{} {}", foot(0.0), foot(1.0));
        assert_eq!(f.label_text("ang", f.value("ang").unwrap(), &json!({"text": "∠APB = {ang}", "digits": 1})), "∠APB = 90.0°");
        assert_eq!(f.label_text("A", f.value("A").unwrap(), &json!({"text": "{nope}"})), "–");
        // no object: as it is; an unknown one: nothing
        assert_eq!(part(json!({})), stub());
        assert!(part(json!({"obj": "zz"})).is_empty());
        assert_eq!(f.draw(&stub(), None), stub());
    }

    #[test]
    fn a_group_is_worked_out_once_and_its_members_drawn_from_it() {
        use splinx_doc::{Appearance, Effect, Node, NodeId, NodeKind};
        let mut frame = BezPath::new();
        frame.move_to((0.0, 0.0));
        frame.line_to((400.0, 0.0));
        frame.line_to((400.0, 240.0));
        frame.line_to((0.0, 240.0));
        frame.close_path();
        let window = Node::path(NodeId(2), PathData::from_bezpath(&frame), Appearance::default());
        let mut seg = Node::path(NodeId(3), stub(), Appearance::default());
        seg.appearance.effects.push(Effect { id: CONSTRUCTION_PART.into(), params: json!({"obj": "ab"}), visible: true });
        let mut g = Node::new(NodeId(1), NodeKind::Group { children: vec![std::sync::Arc::new(window), std::sync::Arc::new(seg)], clip: false });
        g.appearance.effects.push(Effect {
            id: CONSTRUCTION.into(),
            params: json!({"objects": {"A": {"kind": "point", "x": -1, "y": 1}, "B": {"kind": "point", "x": 1, "y": -1}, "ab": {"kind": "segment", "of": ["A", "B"]}}}),
            visible: true,
        });
        let art = crate::evaluate_container(&g).unwrap();
        let NodeKind::Group { children, .. } = &art.kind else { panic!() };
        let p = children[1].path_data().unwrap();
        assert_eq!(pts(p), vec![Point::new(160.0, 80.0), Point::new(240.0, 160.0)]);
    }

    #[test]
    fn odd_settings_never_panic() {
        let p = json!({"span": 0, "objects": {"A": {"kind": "point", "x": 1e300, "y": -1e300}}});
        assert!(Figure::new(&p, BOX).is_none());
        let p = json!({"span": 1e-9, "objects": {"A": {"kind": "point", "x": 1e300}, "c": {"kind": "circle", "of": ["A"], "r": 1e300}, "B": {"kind": "point"}, "l": {"kind": "ray", "of": ["A", "B"]}, "a": {"kind": "angle", "of": ["A", "B", "A"]}}});
        let f = Figure::new(&p, BOX).unwrap();
        for obj in ["A", "c", "l", "a", "B"] {
            for q in [json!({"obj": obj}), json!({"obj": obj, "as": "label"}), json!({"obj": obj, "as": "sector", "draw": 0.3, "radius": 1e9})] {
                let _ = f.draw(&stub(), Some(&q));
            }
        }
    }

    /// ms per frame of a group of many members, the construction worked out once (run with --ignored --nocapture).
    #[test]
    #[ignore]
    fn bench_figure() {
        for rings in [10usize, 25, 50, 100] {
            let mut objects = Map::new();
            for i in 0..rings {
                let a = TAU * i as f64 / rings as f64;
                objects.insert(format!("P{i}"), json!({"kind": "point", "x": 3.0 * a.cos(), "y": 3.0 * a.sin()}));
            }
            for i in 0..rings {
                let j = (i + 1) % rings;
                let k = (i + 2) % rings;
                objects.insert(format!("M{i}"), json!({"kind": "midpoint", "of": [format!("P{i}"), format!("P{j}")]}));
                objects.insert(format!("C{i}"), json!({"kind": "circle", "of": [format!("P{i}"), format!("P{j}")]}));
                objects.insert(format!("S{i}"), json!({"kind": "segment", "of": [format!("P{i}"), format!("P{j}")]}));
                objects.insert(format!("B{i}"), json!({"kind": "bisector", "of": [format!("P{i}"), format!("P{j}")]}));
                objects.insert(format!("F{i}"), json!({"kind": "foot", "of": [format!("P{k}"), format!("B{i}")]}));
                objects.insert(format!("A{i}"), json!({"kind": "angle", "of": [format!("P{i}"), format!("P{j}"), format!("P{k}")]}));
            }
            for i in 0..rings {
                objects.insert(format!("X{i}"), json!({"kind": "intersect", "of": [format!("C{i}"), format!("C{}", (i + 1) % rings)]}));
            }
            let names: Vec<String> = objects.keys().cloned().collect();
            let mut p = json!({"objects": objects});
            let parts: Vec<Value> = names.iter().map(|n| json!({"obj": n})).collect();
            let frames = 200;
            let start = std::time::Instant::now();
            for fr in 0..frames {
                p["objects"]["P0"]["x"] = json!(3.0 + fr as f64 * 1e-3);
                let f = Figure::new(&p, BOX).unwrap();
                for q in &parts {
                    let _ = f.draw(&stub(), Some(q));
                }
            }
            println!("{} objects, one member each: {:.3} ms per frame", names.len(), start.elapsed().as_secs_f64() * 1000.0 / frames as f64);
        }
    }
}
