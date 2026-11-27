//! Constructions (`math.construction.*`): dynamic geometry figures. A construction is a DAG of named objects built
//! from free points ([`splinx_math::construct`]); `math.construction.eval` works one out without a document.

use serde_json::{Value, json};
use splinx_render::effects;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "math.construction.eval",
        "Evaluate Construction",
        [],
        None,
        "{objects: {name: {kind, of: [names], …}} (kinds: point {x, y}, on {of: [circle|arc|line], t}, midpoint, foot {of: [P, line]}, intersect {of: [a, b], which: 0|1}, centroid, circumcenter, orthocenter, incenter, line, segment, ray, perpendicular|parallel {of: [line, P]}, bisector, angleBisector {of: [A, V, B]}, tangent {of: [circle, P], which}, circle {of: [O, A]} or {of: [O], r}, circumcircle, incircle, arc {of: [O, A, B]}, polygon, reflect {of: [obj, line|point]}, rotate {of: [obj, O], angle}, translate {of: [obj, A, B], t}, angle {of: [A, V, B]}, length, area, calc {expr}, locus {of: [point, driver], param, from, to, n?, trace?}, ticks|parallelMarks {of, n}; at most 4096), set?: {name: {x?, y?, t?, angle?}} (free numbers changed first)} every object worked out, in an order where each comes after its inputs. Two circles meet first left of the line from the first centre to the second, a line and a circle first in the line's direction, so a chosen intersection keeps its branch while points move; parallel lines and circles apart give null → {values: {name: [x, y] (point) | {p, q, extent} (line) | {center, r} (circle) | {center, r, from, to} (arc, degrees) | [[x, y], …] (polygon) | {degrees, a, v, b} (angle) | number (measure) | [[[x, y], …], …] (locus runs) | {p, q, n, parallel} (marks) | null (undefined)}, order: [names]}",
        always,
        eval
    )]
}

fn eval(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "math.construction.eval";
    let mut obj = p.get("objects").cloned().ok_or_else(|| bad(C, "objects: {name: {kind, of, …}}"))?;
    if let Some(set) = p.get("set") {
        let set = set.as_object().ok_or_else(|| bad(C, "set: {name: {x?, y?, t?, angle?}}"))?;
        for (name, v) in set {
            let target = obj.get_mut(name).and_then(Value::as_object_mut).ok_or_else(|| bad(C, format!("set: no object {name:?}")))?;
            for (k, x) in v.as_object().ok_or_else(|| bad(C, format!("set.{name}: {{x?, y?, t?, angle?}}")))? {
                if !matches!(k.as_str(), "x" | "y" | "t" | "angle") || !x.as_f64().is_some_and(f64::is_finite) {
                    return Err(bad(C, format!("set.{name}.{k}: x, y, t or angle, a number")));
                }
                target.insert(k.clone(), x.clone());
            }
        }
    }
    let c = effects::construction_of(&json!({"objects": obj})).map_err(|e| bad(C, e))?;
    let vals = c.eval();
    Ok(json!({"values": effects::values_json(&c, &vals), "order": c.ids()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_works_out_a_construction() {
        let mut s = Session::new();
        let objects = json!({
            "A": {"kind": "point", "x": -2, "y": 0},
            "B": {"kind": "point", "x": 2, "y": 0},
            "c1": {"kind": "circle", "of": ["A"], "r": 4},
            "c2": {"kind": "circle", "of": ["B"], "r": 4},
            "X": {"kind": "intersect", "of": ["c1", "c2"], "which": 0},
            "tri": {"kind": "polygon", "of": ["A", "B", "X"]},
            "ab": {"kind": "length", "of": ["A", "B"]},
            "ax": {"kind": "length", "of": ["A", "X"]},
        });
        let r = s.execute("math.construction.eval", &json!({"objects": objects})).unwrap();
        // Euclid I.1: the apex of the equilateral triangle on AB, above it
        let x = r["values"]["X"].as_array().unwrap();
        assert!(x[0].as_f64().unwrap().abs() < 1e-12 && (x[1].as_f64().unwrap() - 12f64.sqrt()).abs() < 1e-12);
        assert!((r["values"]["ax"].as_f64().unwrap() - 4.0).abs() < 1e-12);
        assert_eq!(r["order"].as_array().unwrap().len(), 8);
        // move B away: the circles part and X is undefined
        let r = s.execute("math.construction.eval", &json!({"objects": objects, "set": {"B": {"x": 30}}})).unwrap();
        assert!(r["values"]["X"].is_null());
        assert!(s.execute("math.construction.eval", &json!({"objects": objects, "set": {"Q": {"x": 1}}})).is_err());
        let e = s.execute("math.construction.eval", &json!({"objects": {"A": {"kind": "foot", "of": ["A", "A"]}}})).unwrap_err().to_string();
        assert!(e.contains("cycle"), "{e}");
    }
}
