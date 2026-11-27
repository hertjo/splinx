//! Linear maps (`math.*`): matrices asked about ([`splinx_math::linalg`]: eigenvalues and eigenlines, SVD, polar
//! decomposition, paths between matrices).

use serde_json::{Value, json};
use splinx_math::linalg::{self, Mat, MatrixPath, PathMode};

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
