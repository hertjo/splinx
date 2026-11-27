//! Linear Map (`math.linearMap`): the art through a 2×2 matrix, and the pieces of a plane that show what the matrix
//! does: its grid, basis vectors, unit cell, eigenlines, singular vectors, rows and labels.
//!
//! The art's box is a window on the plane centred on (`cx`, `cy`), `span` wide; the matrix acts about the plane's
//! origin, so the art goes through an affine map of the page and keeps its curves exactly. The matrix is `a, b, c, d`
//! (`[[a, b], [c, d]]`), or the sequence `matrices` at `step` (between whole steps, the path from one to the next);
//! `t` (0–1) runs along the path from the identity to it. `path` chooses the path ([`splinx_math::linalg::PathMode`]):
//! `auto` turns a rotation rigidly, keeps shears linear and goes the polar way round a singular matrix.
//!
//! On a group the effect reshapes every member, and a member carrying a **Linear Map Part** effect
//! (`math.linearPart {part, …}`) is drawn as that part of the plane instead of being mapped: `grid` (the bent grid
//! with no holes, one class of lines), `gridFade` (lines thinning out, drawn as strips as wide as they are still
//! visible), `basis` (î or ĵ's image), `cell` (the unit square's image when det has the part's sign), `eigen`
//! (eigenlines across the window, by the sign of λ), `eigenVector`, `svd` (σ u or v), `rows`, `rowLines`, `probe`
//! (a vector, its image and the column walk to it), `label` (det, λ, î, ĵ, σ as glyph outlines) and `fixed` (left
//! as it is: the ghost grid, the frame). `math.linearPlane` builds such a group.

use kurbo::{Affine, BezPath, Point, Rect};
use serde_json::{Value, json};
use splinx_geom::PathData;
use splinx_math::linalg::{self, GridStyle, LineClass, Mat, MatrixPath, PathMode};

/// The effect's id.
pub const LINEAR_MAP: &str = "math.linearMap";
/// The part effect's id: what a member of a linear map group draws.
pub const LINEAR_PART: &str = "math.linearPart";

/// The most matrices in a sequence.
pub const MAX_MATRICES: usize = 64;

/// Defaults (also the catalogue's).
pub fn linear_defaults() -> Value {
    json!({"a": 1.0, "b": 1.0, "c": 0.0, "d": 1.0, "t": 1.0, "path": "auto", "step": 0.0, "cx": 0.0, "cy": 0.0, "span": 10.0, "grid": 1.0, "minor": 2, "minGap": 6.0})
}

/// The part effect's defaults.
pub fn part_defaults() -> Value {
    json!({"part": "fixed"})
}

/// The catalogue's documentation.
pub const LINEAR_DOC: &str = "{a, b, c, d: the matrix [[a, b], [c, d]] (1, 1, 0, 1: a shear), matrices: [[[a, b], [c, d]], …] (optional, at most 64: a sequence that replaces a–d), step: 0…n−1 (0; the sequence's place: between whole steps the path from one matrix to the next), t: 0–1 (1; along the path from the identity: 0 is the art as it is), path: \"auto\"|\"linear\"|\"polar\"|\"exp\" (auto: a rotation turns rigidly, shears and stretches go straight, polar when the straight way would pass through det 0 or shrink the plane; linear: (1 − t) A + t B; polar: the rotation turned by angle, the stretch blended; exp: A exp(t log(A⁻¹B)), a continuous flow), cx, cy: the window's centre (0, 0), span: the window's width in data units across the art's box (10), grid: data units between major grid lines (1), minor: subdivisions (2), minGap: pt (6; grid lines crowding closer thin out)} the art pushed through a 2×2 matrix about the window's origin, curves kept exactly. Every number is keyable (effect:math.linearMap:/a, /t, /step). On a group, members with a Linear Map Part effect draw the plane's pieces (grid, basis, unit cell, eigenlines, singular vectors, rows, labels); math.linearPlane makes one";

/// The part effect's documentation.
pub const PART_DOC: &str = "{part: \"fixed\"|\"grid\"|\"gridFade\"|\"basis\"|\"cell\"|\"eigen\"|\"eigenVector\"|\"svd\"|\"rows\"|\"rowLines\"|\"probe\"|\"label\" (fixed), class: \"minor\"|\"major\"|\"axis\" (grid, gridFade), width: pt (gridFade: the strip's full width, 1), which: 0|1 (basis: î or ĵ; eigenVector, svd, rows, rowLines: the first or second), sign: \"pos\"|\"neg\"|\"any\" (cell, eigen, label det: drawn only when det or λ has this sign; any), of: \"now\"|\"target\" (eigen, eigenVector: the eigenvectors of the matrix now or of the end of its path; now for eigen, target for eigenVector), length: data units (eigenVector: 1), side: \"out\"|\"in\" (svd: σ u, the ellipse's semi-axis, or v on the unit circle), x, y: the probe vector (1, 1), show: \"out\"|\"in\"|\"walk\" (probe: M x, x, or the column walk x₁ c₁ then x₂ c₂), text: \"det\"|\"eigen\"|\"i\"|\"j\"|\"sigma\"|\"matrix\" (label), size: pt (label: 12), at: [x, y] data (label det, matrix: where; default top left)} what a member of a group with a Linear Map effect draws in the group's window, each frame from the matrix there; outside such a group it changes nothing";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn text<'a>(p: &'a Value, k: &str, d: &'a str) -> &'a str {
    p.get(k).and_then(Value::as_str).unwrap_or(d)
}

/// A 2×2 matrix from `[[a, b], [c, d]]`.
pub fn mat_of(v: &Value) -> Option<Mat> {
    let rows = v.as_array()?;
    let rows: Vec<Vec<f64>> = rows.iter().map(|r| r.as_array().map(|r| r.iter().filter_map(Value::as_f64).collect())).collect::<Option<_>>()?;
    Mat::from_rows(&rows).filter(|m| m.n() == 2)
}

/// The sequence of matrices in `p` (empty when there is none or one is malformed).
pub fn matrices_of(p: &Value) -> Vec<Mat> {
    let Some(list) = p.get("matrices").and_then(Value::as_array) else { return vec![] };
    let ms: Option<Vec<Mat>> = list.iter().take(MAX_MATRICES).map(mat_of).collect();
    ms.unwrap_or_default()
}

/// The path mode of `p` (`auto` when missing or unknown).
pub fn mode_of(p: &Value) -> PathMode {
    PathMode::parse(text(p, "path", "auto")).unwrap_or(PathMode::Auto)
}

/// The matrix at the end of the effect's path (its entries, or the sequence at `step`).
pub fn target_of(p: &Value) -> Mat {
    let ms = matrices_of(p);
    let mode = mode_of(p);
    linalg::sequence_at(&ms, num(p, "step", 0.0), mode)
        .unwrap_or_else(|| Mat::new2(num(p, "a", 1.0), num(p, "b", 1.0), num(p, "c", 0.0), num(p, "d", 1.0)))
}

/// The matrix the effect applies now: the path from the identity to [`target_of`] at `t`.
pub fn linear_matrix(p: &Value) -> Mat {
    let target = target_of(p);
    let t = num(p, "t", 1.0);
    if t >= 1.0 {
        return target;
    }
    MatrixPath::from_identity(&target, mode_of(p)).map_or(target, |path| path.at(t))
}

/// The window: the box's centre, the window's centre, data units per pt, the window in data units.
struct View {
    fc: Point,
    dc: (f64, f64),
    k: f64,
    window: [f64; 4],
    /// The matrix now and at the end of its path.
    m: Mat,
    target: Mat,
}

impl View {
    fn of(p: &Value, b: Rect) -> Option<View> {
        let span = num(p, "span", 10.0);
        if !(span > 0.0 && span < 1e12 && b.width() > 1e-6 && b.height() >= 0.0 && b.height() / b.width() < 1e6) {
            return None;
        }
        let k = span / b.width();
        let dc = (num(p, "cx", 0.0), num(p, "cy", 0.0));
        let (hw, hh) = (span / 2.0, b.height() * k / 2.0);
        let m = linear_matrix(p);
        if !m.is_finite() {
            return None;
        }
        Some(View { fc: b.center(), dc, k, window: [dc.0 - hw, dc.1 - hh, dc.0 + hw, dc.1 + hh], m, target: target_of(p) })
    }

    fn page(&self, x: f64, y: f64) -> Point {
        Point::new(self.fc.x + (x - self.dc.0) / self.k, self.fc.y - (y - self.dc.1) / self.k)
    }

    /// The page affine of matrix `m` acting about the data origin.
    fn affine(&self, m: &Mat) -> Affine {
        let o = self.page(0.0, 0.0);
        let (a, b, c, d) = (m.get(0, 0), m.get(0, 1), m.get(1, 0), m.get(1, 1));
        // page y runs down: F M F with F = diag(1, −1)
        Affine::translate(o.to_vec2()) * Affine::new([a, -c, -b, d, 0.0, 0.0]) * Affine::translate(-o.to_vec2())
    }

    /// Segment p–q (data units) cut to the window, on the page.
    fn segment(&self, out: &mut BezPath, p: [f64; 2], q: [f64; 2]) {
        if let Some((t0, t1)) = linalg::clip_segment(p, q, self.window) {
            let a = [p[0] + (q[0] - p[0]) * t0, p[1] + (q[1] - p[1]) * t0];
            let b = [p[0] + (q[0] - p[0]) * t1, p[1] + (q[1] - p[1]) * t1];
            if (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-12 {
                out.move_to(self.page(a[0], a[1]));
                out.line_to(self.page(b[0], b[1]));
            }
        }
    }

    /// An arrow's shaft from the origin to `v` (the member's stroke puts the head on), cut to the window.
    fn vector(&self, out: &mut BezPath, from: [f64; 2], v: [f64; 2]) {
        if (v[0] - from[0]).hypot(v[1] - from[1]) > 1e-9 {
            self.segment(out, from, v);
        }
    }

    /// The line through the origin along `v`, across the window.
    fn line(&self, out: &mut BezPath, v: [f64; 2]) {
        let reach = 4.0 * (self.window[2] - self.window[0]).max(self.window[3] - self.window[1]) + self.dc.0.hypot(self.dc.1);
        let l = v[0].hypot(v[1]);
        if l > 0.0 && l.is_finite() {
            let u = [v[0] / l * reach, v[1] / l * reach];
            self.segment(out, [-u[0], -u[1]], u);
        }
    }
}

/// `path` (art in the box `b`) through the effect's matrix, or the plane's part `part` drawn in its window.
pub fn linear_map(path: &PathData, b: Rect, p: &Value, part: Option<&Value>) -> PathData {
    let Some(view) = View::of(p, b) else { return path.clone() };
    let kind = part.map_or("art", |q| text(q, "part", "fixed"));
    let q = part.cloned().unwrap_or(Value::Null);
    let mut out = BezPath::new();
    match kind {
        "art" => {
            return path.transformed(view.affine(&view.m));
        }
        "grid" | "gridFade" => {
            let class = match text(&q, "class", "major") {
                "minor" => LineClass::Minor,
                "axis" => LineClass::Axis,
                _ => LineClass::Major,
            };
            let step = num(p, "grid", 1.0);
            if step <= 0.0 || (view.window[2] - view.window[0]) / step > 2000.0 {
                return PathData::default();
            }
            let st = GridStyle {
                step,
                minor: (num(p, "minor", 2.0).clamp(0.0, 10.0) as usize).max(1),
                pt: 1.0 / view.k,
                min_gap: num(p, "minGap", 6.0).clamp(0.5, 200.0),
                cap: 240,
                fade: true,
                axes: true,
            };
            let lines = linalg::plane_lines(&view.m, view.window, [0.0, 0.0], &st);
            let width = num(&q, "width", 1.0).clamp(0.0, 100.0);
            for (c, alpha, (a, z)) in lines.segs {
                if c != class {
                    continue;
                }
                if kind == "grid" && alpha >= 1.0 {
                    out.move_to(view.page(a[0], a[1]));
                    out.line_to(view.page(z[0], z[1]));
                } else if kind == "gridFade" && alpha < 1.0 && alpha > 0.0 {
                    // a strip as wide as the line is still visible
                    let (p0, p1) = (view.page(a[0], a[1]), view.page(z[0], z[1]));
                    let d = p1 - p0;
                    let l = d.hypot();
                    if l <= 0.0 {
                        continue;
                    }
                    let n = kurbo::Vec2::new(-d.y, d.x) * (0.5 * width * alpha / l);
                    out.move_to(p0 + n);
                    out.line_to(p1 + n);
                    out.line_to(p1 - n);
                    out.line_to(p0 - n);
                    out.close_path();
                }
            }
        }
        "basis" => {
            let j = which(&q);
            let c = view.m.col(j);
            view.vector(&mut out, [0.0, 0.0], [c[0], c[1]]);
        }
        "cell" => {
            let d = view.m.det();
            if sign_ok(&q, d) {
                let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                for (i, (x, y)) in corners.iter().enumerate() {
                    let (u, v) = view.m.apply2(*x, *y);
                    let pt = view.page(u, v);
                    if i == 0 { out.move_to(pt) } else { out.line_to(pt) }
                }
                out.close_path();
            }
        }
        "eigen" => {
            let m = if text(&q, "of", "now") == "target" { view.target } else { view.m };
            for (lam, v) in linalg::eigen(&m).lines {
                if sign_ok(&q, lam) {
                    view.line(&mut out, [v[0], v[1]]);
                }
            }
        }
        "eigenVector" => {
            let m = if text(&q, "of", "target") == "now" { view.m } else { view.target };
            let e = linalg::eigen(&m);
            if let Some((_, v)) = e.lines.get(which(&q)) {
                let len = num(&q, "length", 1.0).clamp(-1e6, 1e6);
                let (x, y) = view.m.apply2(v[0] * len, v[1] * len);
                view.vector(&mut out, [0.0, 0.0], [x, y]);
            }
        }
        "svd" => {
            let (u, s, v) = svd_now(&view);
            let k = which(&q);
            let w = if text(&q, "side", "out") == "in" { v[k] } else { [u[k][0] * s[k], u[k][1] * s[k]] };
            view.vector(&mut out, [0.0, 0.0], w);
        }
        "rows" => {
            let r = view.m.row(which(&q));
            view.vector(&mut out, [0.0, 0.0], [r[0], r[1]]);
        }
        "rowLines" => {
            // the lines r · x = k: where the output's coordinate is a whole number of grid steps
            let r = view.m.row(which(&q));
            let l2 = r[0] * r[0] + r[1] * r[1];
            let step = num(p, "grid", 1.0);
            if l2 > 1e-18 && step > 0.0 {
                let l = l2.sqrt();
                let gap = step / l; // data units between neighbouring lines
                let reach = (view.window[0].abs().max(view.window[2].abs())).hypot(view.window[1].abs().max(view.window[3].abs()));
                let n = (reach / gap).ceil();
                if n.is_finite() && n <= 240.0 {
                    let (u, w) = ([r[0] / l, r[1] / l], [-r[1] / l, r[0] / l]);
                    let n = n as i64;
                    for i in -n..=n {
                        let o = [u[0] * gap * i as f64, u[1] * gap * i as f64];
                        let e = 2.0 * reach;
                        view.segment(&mut out, [o[0] - w[0] * e, o[1] - w[1] * e], [o[0] + w[0] * e, o[1] + w[1] * e]);
                    }
                }
            }
        }
        "probe" => {
            let (x, y) = (num(&q, "x", 1.0), num(&q, "y", 1.0));
            match text(&q, "show", "out") {
                "in" => view.vector(&mut out, [0.0, 0.0], [x, y]),
                "walk" => {
                    let c0 = view.m.col(0);
                    let c1 = view.m.col(1);
                    let mid = [x * c0[0], x * c0[1]];
                    let end = [mid[0] + y * c1[0], mid[1] + y * c1[1]];
                    view.vector(&mut out, [0.0, 0.0], mid);
                    view.vector(&mut out, mid, end);
                }
                _ => {
                    let (u, v) = view.m.apply2(x, y);
                    view.vector(&mut out, [0.0, 0.0], [u, v]);
                }
            }
        }
        "label" => return label(&view, &q),
        _ => return path.clone(),
    }
    PathData::from_bezpath(&out)
}

fn which(q: &Value) -> usize {
    usize::from(num(q, "which", 0.0) >= 0.5)
}

fn sign_ok(q: &Value, x: f64) -> bool {
    match text(q, "sign", "any") {
        "pos" => x >= 0.0,
        "neg" => x < 0.0,
        _ => true,
    }
}

/// The SVD of the matrix now, with signs following the end of its path (so arrows don't flip as it moves): u_k, σ_k,
/// v_k.
fn svd_now(view: &View) -> ([[f64; 2]; 2], [f64; 2], [[f64; 2]; 2]) {
    let d = linalg::svd(&view.m);
    let end = linalg::svd(&view.target);
    let mut u = [[0.0; 2]; 2];
    let mut v = [[0.0; 2]; 2];
    for k in 0..2 {
        let vk = [d.vt.get(k, 0), d.vt.get(k, 1)];
        let ve = [end.vt.get(k, 0), end.vt.get(k, 1)];
        let flip = if vk[0] * ve[0] + vk[1] * ve[1] < 0.0 { -1.0 } else { 1.0 };
        v[k] = [vk[0] * flip, vk[1] * flip];
        u[k] = [d.u.get(0, k) * flip, d.u.get(1, k) * flip];
    }
    (u, [d.s[0], d.s[1]], v)
}

/// A number with two decimals and a true minus sign.
pub fn fmt_num(x: f64) -> String {
    let s = format!("{:.2}", if x.abs() < 0.005 { 0.0 } else { x });
    s.replace('-', "\u{2212}")
}

/// The label's text and where it sits (data units, anchor: 0 left, 0.5 centred).
fn label_text(view: &View, q: &Value) -> Vec<(String, [f64; 2], f64)> {
    let (w, h) = (view.window[2] - view.window[0], view.window[3] - view.window[1]);
    let at = q.get("at").and_then(Value::as_array).and_then(|a| Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?]));
    let corner = [view.window[0] + 0.03 * w, view.window[3] - 0.08 * h];
    let size_data = num(q, "size", 12.0) * view.k;
    let m = view.m;
    match text(q, "text", "det") {
        "det" => {
            let d = m.det();
            if !sign_ok(q, d) {
                return vec![];
            }
            vec![(format!("det = {}", fmt_num(d)), at.unwrap_or(corner), 0.0)]
        }
        "matrix" => {
            let s = format!("[{}  {} ; {}  {}]", fmt_num(m.get(0, 0)), fmt_num(m.get(0, 1)), fmt_num(m.get(1, 0)), fmt_num(m.get(1, 1)));
            vec![(s, at.unwrap_or(corner), 0.0)]
        }
        "i" | "j" => {
            let j = usize::from(text(q, "text", "i") == "j");
            let c = m.col(j);
            let l = c[0].hypot(c[1]);
            if l < 1e-9 {
                return vec![];
            }
            let off = 0.9 * size_data;
            let pos = [c[0] + c[0] / l * off, c[1] + c[1] / l * off - 0.35 * size_data];
            vec![(if j == 0 { "î" } else { "ĵ" }.to_string(), pos, 0.5)]
        }
        "sigma" => {
            let (u, s, _) = svd_now(view);
            let k = which(q);
            let tip = [u[k][0] * s[k], u[k][1] * s[k]];
            let l = tip[0].hypot(tip[1]);
            if l < 1e-9 {
                return vec![];
            }
            let pos = [tip[0] + tip[0] / l * size_data, tip[1] + tip[1] / l * size_data - 0.35 * size_data];
            vec![(format!("σ{} = {}", k + 1, fmt_num(s[k])), pos, 0.5)]
        }
        _ => {
            // eigen: λ by its line, 80 % of the way to the window's edge, just off the line
            let e = linalg::eigen(&m);
            let n = e.lines.len();
            let mut out = vec![];
            for (i, (lam, v)) in e.lines.iter().enumerate() {
                if !sign_ok(q, *lam) {
                    continue;
                }
                let mut vv = [v[0], v[1]];
                if vv[1] < 0.0 || (vv[1] == 0.0 && vv[0] < 0.0) {
                    vv = [-vv[0], -vv[1]];
                }
                // how far the line runs inside the window that way
                let reach = 8.0 * w.max(h);
                let Some((_, t1)) = linalg::clip_segment([0.0, 0.0], [vv[0] * reach, vv[1] * reach], view.window) else { continue };
                let far = [vv[0] * reach * t1 * 0.8, vv[1] * reach * t1 * 0.8];
                let nrm = [vv[1], -vv[0]];
                let nrm = if nrm[1] < 0.0 { [-nrm[0], -nrm[1]] } else { nrm };
                let pos = [far[0] + nrm[0] * 0.9 * size_data, far[1] + nrm[1] * 0.9 * size_data - 0.35 * size_data];
                let name = if n > 1 { format!("λ{} = {}", i + 1, fmt_num(*lam)) } else { format!("λ = {}", fmt_num(*lam)) };
                out.push((name, pos, 0.5));
            }
            if out.is_empty() && e.kind == linalg::EigenKind::Complex && text(q, "sign", "any") == "any" {
                let s = format!("λ = {} e^±{}°", fmt_num(e.r), fmt_num(e.theta.to_degrees()));
                out.push((s, at.unwrap_or([view.window[0] + 0.03 * w, view.window[1] + 0.05 * h]), 0.0));
            }
            out
        }
    }
}

/// A label's glyph outlines in the window (filled with the member's paint).
fn label(view: &View, q: &Value) -> PathData {
    let size = num(q, "size", 12.0).clamp(1.0, 500.0);
    let mut all = BezPath::new();
    for (s, at, anchor) in label_text(view, q) {
        let style = splinx_doc::text::CharStyle { size, ..Default::default() };
        let t = splinx_doc::TextObject::point(Point::ZERO, &s, style);
        let (_, outline) = crate::reshape::glyph_outlines(&t);
        let width = kurbo::Shape::bounding_box(&outline).width();
        let mut base = view.page(at[0], at[1]);
        base.x -= anchor * width;
        // keep the label inside the window
        let x0 = view.page(view.window[0], 0.0).x + 2.0;
        let x1 = view.page(view.window[2], 0.0).x - 2.0 - width;
        if x1 > x0 {
            base.x = base.x.clamp(x0, x1);
        }
        let y0 = view.page(0.0, view.window[3]).y + size;
        let y1 = view.page(0.0, view.window[1]).y - 0.3 * size;
        if y1 > y0 {
            base.y = base.y.clamp(y0, y1);
        }
        all.extend((Affine::translate(base.to_vec2()) * outline).iter());
    }
    PathData::from_bezpath(&all)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Rect = Rect::new(0.0, 0.0, 400.0, 240.0);

    fn line(a: (f64, f64), b: (f64, f64)) -> PathData {
        let mut p = BezPath::new();
        p.move_to(a);
        p.line_to(b);
        PathData::from_bezpath(&p)
    }

    fn pts(p: &PathData) -> Vec<Point> {
        p.to_bezpath().elements().iter().filter_map(|e| e.end_point()).collect()
    }

    #[test]
    fn art_goes_through_the_matrix_about_the_origin() {
        // the window spans 10 across 400 pt: 40 pt per unit, the origin at the box's centre (200, 120)
        let l = line((240.0, 120.0), (200.0, 80.0)); // (1, 0) to (0, 1)
        let p = json!({"a": 2, "b": 1, "c": 0.5, "d": 3});
        let r = pts(&linear_map(&l, BOX, &p, None));
        // (1, 0) → (2, 0.5); (0, 1) → (1, 3)
        assert!((r[0] - Point::new(280.0, 100.0)).hypot() < 1e-9, "{r:?}");
        assert!((r[1] - Point::new(240.0, 0.0)).hypot() < 1e-9, "{r:?}");
        // t = 0 is the identity
        let r = pts(&linear_map(&l, BOX, &json!({"a": 2, "t": 0}), None));
        assert!((r[0] - Point::new(240.0, 120.0)).hypot() < 1e-9);
    }

    #[test]
    fn a_rotation_turns_rigidly_half_way() {
        let l = line((200.0, 120.0), (240.0, 120.0));
        let p = json!({"a": 0, "b": -1, "c": 1, "d": 0, "t": 0.5});
        let r = pts(&linear_map(&l, BOX, &p, None));
        // the auto path is the exp path: (1, 0) at 45°, still 1 long
        let s = std::f64::consts::FRAC_1_SQRT_2 * 40.0;
        assert!((r[1] - Point::new(200.0 + s, 120.0 - s)).hypot() < 1e-9, "{r:?}");
        let lin = pts(&linear_map(&l, BOX, &json!({"a": 0, "b": -1, "c": 1, "d": 0, "t": 0.5, "path": "linear"}), None));
        assert!((lin[1] - Point::new(220.0, 100.0)).hypot() < 1e-9, "{lin:?}");
    }

    #[test]
    fn sequences_follow_step() {
        let l = line((200.0, 120.0), (240.0, 120.0));
        let p = json!({"matrices": [[[1, 0], [0, 1]], [[2, 0], [0, 1]], [[2, 0], [0, 3]]], "step": 1.0});
        assert!((pts(&linear_map(&l, BOX, &p, None))[1] - Point::new(280.0, 120.0)).hypot() < 1e-9);
        let p = json!({"matrices": [[[1, 0], [0, 1]], [[2, 0], [0, 1]]], "step": 0.5});
        assert!((pts(&linear_map(&l, BOX, &p, None))[1] - Point::new(260.0, 120.0)).hypot() < 1e-9);
    }

    #[test]
    fn parts_draw_the_plane() {
        let any = line((0.0, 0.0), (1.0, 1.0));
        let p = json!({"a": 2, "b": 1, "c": 1, "d": 1});
        let part = |q: Value| linear_map(&any, BOX, &p, Some(&q));
        // the basis: î lands on (2, 1)
        let i = pts(&part(json!({"part": "basis", "which": 0})));
        assert_eq!(i, vec![Point::new(200.0, 120.0), Point::new(280.0, 80.0)]);
        // the unit cell: det 1 > 0, so the pos cell draws and the neg one doesn't
        assert_eq!(pts(&part(json!({"part": "cell", "sign": "pos"}))).len(), 5);
        assert!(part(json!({"part": "cell", "sign": "neg"})).is_empty());
        // two eigenlines (λ = (3 ± √5)/2, both positive) across the window
        assert_eq!(pts(&part(json!({"part": "eigen", "sign": "pos"}))).len(), 4);
        assert!(part(json!({"part": "eigen", "sign": "neg"})).is_empty());
        // the grid: lines in the window, each class apart
        let g = part(json!({"part": "grid", "class": "major"}));
        assert!(pts(&g).iter().all(|q| BOX.inflate(1e-6, 1e-6).contains(*q)) && pts(&g).len() > 20);
        // fixed: as it is
        assert_eq!(part(json!({"part": "fixed"})), any);
        // labels are glyph outlines
        assert!(!part(json!({"part": "label", "text": "det"})).is_empty());
        assert!(!part(json!({"part": "label", "text": "eigen"})).is_empty());
        // svd: σ1 u1 is as long as the largest singular value
        let s = pts(&part(json!({"part": "svd", "which": 0})));
        let len = (s[1] - s[0]).hypot() / 40.0;
        assert!((len - linalg::svd(&Mat::new2(2.0, 1.0, 1.0, 1.0)).s[0]).abs() < 1e-9);
        // rows: r2 = (1, 1)
        assert_eq!(pts(&part(json!({"part": "rows", "which": 1})))[1], Point::new(240.0, 80.0));
        // the column walk to M (1, 1) = (3, 2): via x c1 = (2, 1)
        let w = pts(&part(json!({"part": "probe", "show": "walk"})));
        assert_eq!(w[1], Point::new(280.0, 80.0));
        assert_eq!(w[3], Point::new(320.0, 40.0));
        // row lines: r1 · x = k are perpendicular to r1
        let rl = pts(&part(json!({"part": "rowLines", "which": 0})));
        let d = rl[1] - rl[0];
        assert!((d.x * 2.0 - d.y * 1.0).abs() < 1e-6 * d.hypot(), "{d:?}");
    }

    #[test]
    fn the_cell_flips_with_the_determinant() {
        let any = line((0.0, 0.0), (1.0, 1.0));
        let p = json!({"a": 1, "b": 2, "c": 3, "d": 4});
        assert!(linear_map(&any, BOX, &p, Some(&json!({"part": "cell", "sign": "pos"}))).is_empty());
        assert!(!linear_map(&any, BOX, &p, Some(&json!({"part": "cell", "sign": "neg"}))).is_empty());
        assert!(!linear_map(&any, BOX, &p, Some(&json!({"part": "label", "text": "det", "sign": "neg"}))).is_empty());
    }

    #[test]
    fn odd_matrices_never_panic() {
        let any = line((0.0, 0.0), (100.0, 100.0));
        for p in [
            json!({"a": 0, "b": 0, "c": 0, "d": 0}),
            json!({"a": 1e300, "b": 1e300, "c": 1e300, "d": 1e300}),
            json!({"a": 1e-300, "b": 0, "c": 0, "d": 1e-300}),
            json!({"span": 0}),
            json!({"span": 1e-9, "grid": 1e-12}),
            json!({"matrices": [[[1]]]}),
            json!({"matrices": []}),
            json!({"path": "spiral", "t": f64::MAX}),
        ] {
            for part in ["grid", "gridFade", "basis", "cell", "eigen", "eigenVector", "svd", "rows", "rowLines", "probe", "label", "fixed"] {
                let _ = linear_map(&any, BOX, &p, Some(&json!({"part": part})));
            }
            let _ = linear_map(&any, BOX, &p, None);
        }
    }

    /// ms per frame of a full plane (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_plane() {
        let any = line((0.0, 0.0), (1.0, 1.0));
        let parts = [
            json!({"part": "grid", "class": "minor"}),
            json!({"part": "grid", "class": "major"}),
            json!({"part": "grid", "class": "axis"}),
            json!({"part": "gridFade", "class": "minor"}),
            json!({"part": "gridFade", "class": "major"}),
            json!({"part": "basis", "which": 0}),
            json!({"part": "basis", "which": 1}),
            json!({"part": "cell", "sign": "pos"}),
            json!({"part": "eigen", "sign": "pos"}),
            json!({"part": "svd", "which": 0}),
            json!({"part": "label", "text": "det"}),
            json!({"part": "label", "text": "eigen"}),
        ];
        let circle = PathData::from_bezpath(&kurbo::Shape::to_path(&kurbo::Circle::new((200.0, 120.0), 40.0), 0.1));
        let n = 200;
        let start = std::time::Instant::now();
        for f in 0..n {
            let p = json!({"a": 2, "b": 1, "c": 1, "d": 1, "t": f64::from(f) / f64::from(n)});
            for q in &parts {
                let _ = linear_map(&any, BOX, &p, Some(q));
            }
            let _ = linear_map(&circle, BOX, &p, None);
        }
        println!("plane, 13 members: {:.3} ms per frame", start.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
    }
}
