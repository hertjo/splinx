//! Constructions (`math.construction`): a dynamic geometry figure as a live effect on a group. The effect holds the
//! construction ([`splinx_math::construct`]) as named objects; members of the group with a **Construction Part**
//! effect (`math.constructionPart {obj, …}`) are drawn from them every frame.
//!
//! The objects are a map from names to definitions, `objects: {A: {kind: "point", x, y}, c: {kind: "circle", of:
//! ["O", "A"]}, …}`, each `of` naming its inputs. Free numbers are keyable: `effect:math.construction:/objects/A/x`,
//! `/objects/P/t` (a point on an object), `/objects/r/angle` (a rotation), `/objects/m/t` (a translation).

use serde_json::{Map, Value, json};
use splinx_math::Program;
use splinx_math::construct::{Construction, Def, Extent, Kind, MAX_OBJECTS, Param, Val};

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
}
