//! Linear Map of space (`math.linearSpace`): a 3×3 matrix acting on the lines of a 3D scene.
//!
//! The effect sits on a `threeD.scene` group beside the scene's own effect. Members of the scene with a Linear Map
//! Part effect are drawn from the matrix each frame, in the scene's space: the data origin at `origin` (a scene point:
//! x, y on the page, z off it) and `unit` pt per data unit, data x to the right, y up the page and z towards the
//! viewer. So they share the scene's camera (its orbit, zoom and `camera.frame`) and its depth order with solids and
//! labels. Parts on lines in space: `segment` (`from` → `to`, both mapped: lattice lines and the unit cube's edges),
//! `basis` (the image of e₁, e₂ or e₃), `eigen` (the line through a real eigenvector); on flat art: `label`
//! (`det = …`, the cube's signed volume, upright). The matrix is `matrix` (3×3), or `matrices` at `step`, along
//! `path` from the identity by `t`, as in the plane's Linear Map.

use serde_json::{Value, json};
use splinx_doc::{Effect, Node, NodeKind};
use splinx_geom::PathData;
use splinx_math::linalg::{self, Mat, MatrixPath};

/// The effect's id.
pub const LINEAR_SPACE: &str = "math.linearSpace";

/// Defaults (also the catalogue's).
pub fn space_defaults() -> Value {
    json!({"matrix": [[1.0, 0.5, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], "t": 1.0, "path": "auto", "step": 0.0, "origin": [0.0, 0.0, 0.0], "unit": 40.0})
}

/// The catalogue's documentation.
pub const SPACE_DOC: &str = "{matrix: [[…], […], […]] 3×3 ([[1, 0.5, 0], [0, 1, 0], [0, 0, 1]]; each entry keyable: /matrix/0/1), matrices: [3×3, …] (a sequence, at most 64), step: 0…n−1, t: 0–1 (1: along the path from the identity), path: \"auto\"|\"linear\"|\"polar\"|\"exp\", origin: [x, y, z] (the scene point where the data origin sits), unit: pt per data unit (40)} on a 3D scene: its members with a Linear Map Part effect are drawn from the matrix each frame in the scene's space (data x right, y up, z towards the viewer): lines in space as part segment (from, to), basis (which 0–2) or eigen (which, reach), flat art as part label (det, the unit cube's signed volume); math.linearSpace makes one";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// A 3×3 matrix from rows.
pub fn mat3_of(v: &Value) -> Option<Mat> {
    let rows: Vec<Vec<f64>> =
        v.as_array()?.iter().map(|r| r.as_array().map(|r| r.iter().filter_map(Value::as_f64).collect())).collect::<Option<_>>()?;
    Mat::from_rows(&rows).filter(|m| m.n() == 3)
}

fn point_of(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect();
    match x[..] {
        [x, y, z] => Some([x, y, z]),
        [x, y] => Some([x, y, 0.0]),
        _ => None,
    }
}

/// The matrix the effect applies now.
pub fn space_matrix(p: &Value) -> Mat {
    let mode = crate::mode_of(p);
    let seq: Vec<Mat> =
        p.get("matrices").and_then(Value::as_array).map(|l| l.iter().take(crate::MAX_MATRICES).filter_map(mat3_of).collect()).unwrap_or_default();
    let target =
        linalg::sequence_at(&seq, num(p, "step", 0.0), mode).or_else(|| p.get("matrix").and_then(mat3_of)).unwrap_or_else(|| Mat::identity(3));
    let t = num(p, "t", 1.0);
    if t >= 1.0 {
        return target;
    }
    MatrixPath::from_identity(&target, mode).map_or(target, |path| path.at(t))
}

/// Where data point `q` sits in the scene.
fn scene_point(p: &Value, q: [f64; 3]) -> [f64; 3] {
    let o = point_of(p.get("origin")).unwrap_or([0.0; 3]);
    let u = num(p, "unit", 40.0).clamp(1e-6, 1e6);
    [o[0] + u * q[0], o[1] - u * q[1], o[2] + u * q[2]]
}

/// The visible Linear Map of space on scene `n`.
pub fn space_of(n: &Node) -> Option<&Value> {
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == LINEAR_SPACE).map(|e| &e.params)
}

/// `c`, a member of a scene with the Linear Map of space `space` (its parameters, merged), drawn from the matrix:
/// a line in space with its points worked out, or flat art as its label. `None` when `c` has no part.
pub fn resolve(space: &Value, m: &Mat, c: &Node) -> Option<Node> {
    let part = c.appearance.effects.iter().rev().find(|e| e.visible && e.id == crate::LINEAR_PART).map(|e| &e.params)?;
    let kind = part.get("part").and_then(Value::as_str).unwrap_or("fixed");
    let k = usize::from(num(part, "which", 0.0) >= 0.5) + usize::from(num(part, "which", 0.0) >= 1.5);
    let pts: Vec<[f64; 3]> = match kind {
        "segment" => {
            let (a, b) = (point_of(part.get("from"))?, point_of(part.get("to"))?);
            vec![m.apply(a), m.apply(b)]
        }
        "basis" => vec![[0.0; 3], m.col(k)],
        "eigen" => {
            let reach = num(part, "reach", 3.0).clamp(0.0, 1e6);
            match linalg::eigen(m).lines.get(k) {
                Some((_, v)) => vec![[-v[0] * reach, -v[1] * reach, -v[2] * reach], [v[0] * reach, v[1] * reach, v[2] * reach]],
                None => vec![],
            }
        }
        "label" => {
            let mut out = c.clone();
            let size = num(part, "size", 12.0).clamp(1.0, 500.0);
            let at = c.geometric_bounds().map(|r| kurbo::Point::new(r.x0, r.y1)).unwrap_or_default();
            let style = splinx_doc::text::CharStyle { size, ..Default::default() };
            let s = format!("det = {}", crate::fmt_num(m.det()));
            let t = splinx_doc::TextObject::point(at, &s, style);
            let (_, outline) = crate::reshape::glyph_outlines(&t);
            if let NodeKind::Path { path, .. } = &mut out.kind {
                *path = PathData::from_bezpath(&outline).transformed(t.xf);
            }
            return Some(out);
        }
        _ => return None,
    };
    let mut out = c.clone();
    // no line (no real eigenvector there): hidden this frame
    out.visible = pts.len() >= 2;
    let points: Vec<Value> = pts.iter().filter(|q| q.iter().all(|x| x.is_finite())).map(|q| json!(scene_point(space, *q))).collect();
    let fx = out.appearance.effects.iter_mut().rev().find(|e| e.id == crate::THREE_D_LINE);
    match fx {
        Some(e) => {
            if let Value::Object(o) = &mut e.params {
                o.insert("points".into(), Value::Array(points));
            }
            e.visible = true;
        }
        None => out.appearance.effects.push(Effect { id: crate::THREE_D_LINE.into(), params: json!({"points": points}), visible: true }),
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splinx_doc::{Appearance, NodeId};

    fn member(part: Value) -> Node {
        let mut p = kurbo::BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((1.0, 0.0));
        let mut n = Node::path(NodeId(3), PathData::from_bezpath(&p), Appearance::default_art());
        n.appearance.effects.push(Effect { id: crate::THREE_D_LINE.into(), params: json!({}), visible: true });
        n.appearance.effects.push(Effect { id: crate::LINEAR_PART.into(), params: part, visible: true });
        n
    }

    fn points(n: &Node) -> Vec<[f64; 3]> {
        crate::three::line::points_of(n).unwrap_or_default()
    }

    #[test]
    fn members_are_drawn_from_the_matrix_in_scene_space() {
        let space = json!({"matrix": [[2, 0, 0], [0, 1, 0], [0, 0, 3]], "origin": [100, 100, 0], "unit": 10});
        let m = space_matrix(&space);
        let seg = resolve(&space, &m, &member(json!({"part": "segment", "from": [1, 1, 1], "to": [0, 0, 1]}))).unwrap();
        // (1, 1, 1) → (2, 1, 3): 20 right, 10 up, 30 towards the viewer
        assert_eq!(points(&seg), vec![[120.0, 90.0, 30.0], [100.0, 100.0, 30.0]]);
        let e3 = resolve(&space, &m, &member(json!({"part": "basis", "which": 2}))).unwrap();
        assert_eq!(points(&e3)[1], [100.0, 100.0, 30.0]);
        // three eigenlines along the axes
        for k in 0..3 {
            assert_eq!(points(&resolve(&space, &m, &member(json!({"part": "eigen", "which": k, "reach": 1}))).unwrap()).len(), 2);
        }
        // half way along the path: t keys it
        let half = space_matrix(&json!({"matrix": [[2, 0, 0], [0, 1, 0], [0, 0, 3]], "t": 0.5, "path": "linear"}));
        assert!((half.det() - 1.5 * 2.0).abs() < 1e-12);
        // no part: left to the scene as it is
        let mut plain = member(json!({}));
        plain.appearance.effects.pop();
        assert!(resolve(&space, &m, &plain).is_none());
    }

    #[test]
    fn a_rotation_about_an_axis_has_one_eigenline() {
        let a = 1.2f64;
        let space = json!({"matrix": [[a.cos(), -a.sin(), 0], [a.sin(), a.cos(), 0], [0, 0, 1]]});
        let m = space_matrix(&space);
        assert!(resolve(&space, &m, &member(json!({"part": "eigen", "which": 0}))).is_some_and(|n| points(&n).len() == 2));
        assert!(!resolve(&space, &m, &member(json!({"part": "eigen", "which": 1}))).unwrap().visible);
    }
}
