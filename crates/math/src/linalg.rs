//! Small dense linear algebra for linear maps in motion: 2×2 and 3×3 matrices ([`Mat`]), their eigenvalues and
//! eigenlines ([`eigen`]), the singular value decomposition ([`svd`]), the polar decomposition ([`polar`]), the
//! matrix exponential and principal logarithm ([`expm`], [`logm`]), and paths between matrices ([`MatrixPath`]).
//!
//! Ported from `splinx.math.linalg` (numpy), with the same rules, so the native effects move a plane exactly as the
//! Python figures do. [`MatrixPath`]'s `auto` mode turns a rotation rigidly (exp path), keeps shears and stretches
//! linear, and switches to the polar path when the straight path would pass through a singular matrix or shrink the
//! plane on the way. [`plane_lines`] is the grid of a plane seen through a matrix with no holes: exactly the lines whose
//! images cross the window, thinned where they crowd.

use crate::complex::{C, c};

/// A 2×2 or 3×3 matrix of `f64`, row major (entries outside the size are 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat {
    n: usize,
    a: [[f64; 3]; 3],
}

impl Mat {
    /// The n × n identity (n is 2 or 3; other sizes give 3).
    pub fn identity(n: usize) -> Mat {
        let n = if n == 2 { 2 } else { 3 };
        let mut a = [[0.0; 3]; 3];
        for (i, row) in a.iter_mut().enumerate().take(n) {
            row[i] = 1.0;
        }
        Mat { n, a }
    }

    /// The 2×2 matrix `[[a, b], [c, d]]`.
    pub const fn new2(a: f64, b: f64, c: f64, d: f64) -> Mat {
        Mat { n: 2, a: [[a, b, 0.0], [c, d, 0.0], [0.0, 0.0, 0.0]] }
    }

    /// The 3×3 matrix with these rows.
    pub const fn new3(r: [[f64; 3]; 3]) -> Mat {
        Mat { n: 3, a: r }
    }

    /// A matrix from its rows: 2 rows of 2 or 3 rows of 3 finite numbers.
    pub fn from_rows(rows: &[Vec<f64>]) -> Option<Mat> {
        let n = rows.len();
        if !(n == 2 || n == 3) || rows.iter().any(|r| r.len() != n || r.iter().any(|x| !x.is_finite())) {
            return None;
        }
        let mut m = Mat::identity(n);
        for (i, r) in rows.iter().enumerate() {
            for (j, x) in r.iter().enumerate() {
                m.a[i][j] = *x;
            }
        }
        Some(m)
    }

    /// The rows.
    pub fn rows(&self) -> Vec<Vec<f64>> {
        (0..self.n).map(|i| self.a[i][..self.n].to_vec()).collect()
    }

    /// The size (2 or 3).
    pub fn n(&self) -> usize {
        self.n
    }

    /// Entry (i, j); 0 outside the matrix.
    pub fn get(&self, i: usize, j: usize) -> f64 {
        if i < self.n && j < self.n { self.a[i][j] } else { 0.0 }
    }

    /// Column j (zero padded to 3).
    pub fn col(&self, j: usize) -> [f64; 3] {
        [self.get(0, j), self.get(1, j), self.get(2, j)]
    }

    /// Row i (zero padded to 3).
    pub fn row(&self, i: usize) -> [f64; 3] {
        [self.get(i, 0), self.get(i, 1), self.get(i, 2)]
    }

    fn zero(n: usize) -> Mat {
        Mat { n, a: [[0.0; 3]; 3] }
    }

    pub fn det(&self) -> f64 {
        let a = &self.a;
        if self.n == 2 {
            a[0][0] * a[1][1] - a[0][1] * a[1][0]
        } else {
            a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
        }
    }

    pub fn trace(&self) -> f64 {
        (0..self.n).map(|i| self.a[i][i]).sum()
    }

    pub fn transpose(&self) -> Mat {
        let mut m = Mat::zero(self.n);
        for i in 0..self.n {
            for j in 0..self.n {
                m.a[j][i] = self.a[i][j];
            }
        }
        m
    }

    /// The inverse; `None` when the determinant is 0 or the result isn't finite.
    pub fn inverse(&self) -> Option<Mat> {
        let d = self.det();
        if d == 0.0 || !d.is_finite() {
            return None;
        }
        let a = &self.a;
        let mut m = Mat::zero(self.n);
        if self.n == 2 {
            m.a[0][0] = a[1][1] / d;
            m.a[0][1] = -a[0][1] / d;
            m.a[1][0] = -a[1][0] / d;
            m.a[1][1] = a[0][0] / d;
        } else {
            for (i, row) in m.a.iter_mut().enumerate() {
                for (j, e) in row.iter_mut().enumerate() {
                    // cofactor (j, i) over det
                    let (r0, r1) = ((j + 1) % 3, (j + 2) % 3);
                    let (c0, c1) = ((i + 1) % 3, (i + 2) % 3);
                    *e = (a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0]) / d;
                }
            }
        }
        m.is_finite().then_some(m)
    }

    /// `self · v` (v zero padded to 3).
    pub fn apply(&self, v: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0; 3];
        for (i, o) in out.iter_mut().enumerate().take(self.n) {
            *o = (0..self.n).map(|j| self.a[i][j] * v[j]).sum();
        }
        out
    }

    /// `self · (x, y)` for a 2×2 matrix.
    pub fn apply2(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a[0][0] * x + self.a[0][1] * y, self.a[1][0] * x + self.a[1][1] * y)
    }

    /// The largest absolute entry.
    pub fn max_abs(&self) -> f64 {
        self.a.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()))
    }

    /// The largest row sum of absolute entries (the ∞-norm).
    pub fn norm_inf(&self) -> f64 {
        self.a.iter().map(|r| r.iter().map(|x| x.abs()).sum::<f64>()).fold(0.0, f64::max)
    }

    pub fn is_finite(&self) -> bool {
        self.a.iter().flatten().all(|x| x.is_finite())
    }

    /// Every entry within `tol` of `other`'s.
    pub fn close_to(&self, other: &Mat, tol: f64) -> bool {
        self.n == other.n && self.a.iter().flatten().zip(other.a.iter().flatten()).all(|(x, y)| (x - y).abs() <= tol)
    }

    /// `self + (other − self) t`.
    pub fn lerp(&self, other: &Mat, t: f64) -> Mat {
        let mut m = *self;
        for i in 0..3 {
            for j in 0..3 {
                m.a[i][j] += (other.a[i][j] - self.a[i][j]) * t;
            }
        }
        m
    }

    /// `u vᵀ` (n × n).
    fn outer(n: usize, u: [f64; 3], v: [f64; 3]) -> Mat {
        let mut m = Mat::zero(n);
        for (row, ui) in m.a.iter_mut().zip(u).take(n) {
            for (x, vj) in row.iter_mut().zip(v).take(n) {
                *x = ui * vj;
            }
        }
        m
    }
}

impl std::ops::Mul for Mat {
    type Output = Mat;
    fn mul(self, o: Mat) -> Mat {
        let n = self.n.max(o.n);
        let mut m = Mat::zero(n);
        for i in 0..n {
            for j in 0..n {
                m.a[i][j] = (0..n).map(|k| self.a[i][k] * o.a[k][j]).sum();
            }
        }
        m
    }
}

impl std::ops::Add for Mat {
    type Output = Mat;
    fn add(mut self, o: Mat) -> Mat {
        for i in 0..3 {
            for j in 0..3 {
                self.a[i][j] += o.a[i][j];
            }
        }
        self
    }
}

impl std::ops::Sub for Mat {
    type Output = Mat;
    fn sub(mut self, o: Mat) -> Mat {
        for i in 0..3 {
            for j in 0..3 {
                self.a[i][j] -= o.a[i][j];
            }
        }
        self
    }
}

impl std::ops::Mul<f64> for Mat {
    type Output = Mat;
    fn mul(mut self, k: f64) -> Mat {
        for x in self.a.iter_mut().flatten() {
            *x *= k;
        }
        self
    }
}

fn dot(u: [f64; 3], v: [f64; 3]) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

fn norm(u: [f64; 3]) -> f64 {
    dot(u, u).sqrt()
}

fn unit(u: [f64; 3]) -> Option<[f64; 3]> {
    let l = norm(u);
    (l > 0.0 && l.is_finite()).then(|| [u[0] / l, u[1] / l, u[2] / l])
}

// ---------------------------------------------------------------- exp and log

/// The matrix exponential e^X, by scaling and squaring with 18 Taylor terms (as `linalg.expm`).
pub fn expm(x: &Mat) -> Mat {
    let n = x.n;
    let nrm = x.norm_inf();
    let s = if nrm > 0.5 && nrm.is_finite() { ((nrm.log2().ceil() as i64) + 1).clamp(0, 1100) as i32 } else { 0 };
    let a = *x * 0.5f64.powi(s);
    let mut e = Mat::identity(n);
    let mut term = Mat::identity(n);
    for k in 1..19 {
        term = term * a * (1.0 / f64::from(k));
        e = e + term;
    }
    for _ in 0..s {
        e = e * e;
    }
    e
}

/// The principal square root (Denman–Beavers); `None` when it doesn't converge.
fn sqrtm(a: &Mat) -> Option<Mat> {
    let n = a.n;
    let (mut y, mut z) = (*a, Mat::identity(n));
    for _ in 0..60 {
        let (yi, zi) = (y.inverse()?, z.inverse()?);
        let yn = (y + zi) * 0.5;
        let zn = (z + yi) * 0.5;
        if (yn - y).max_abs() < 1e-14 * y.max_abs().max(1.0) {
            return Some(yn);
        }
        (y, z) = (yn, zn);
    }
    y.is_finite().then_some(y)
}

/// The principal logarithm: `None` when an eigenvalue lies on (−∞, 0] (no real logarithm), by inverse scaling and
/// squaring (as `linalg.logm`).
pub fn logm(a: &Mat) -> Option<Mat> {
    if !a.is_finite() {
        return None;
    }
    let n = a.n;
    if eigenvalues(a).iter().any(|w| w.im.abs() < 1e-12 && w.re <= 1e-14) {
        return None;
    }
    let id = Mat::identity(n);
    let (mut x, mut k) = (*a, 0);
    while (x - id).max_abs() > 0.2 && k < 50 {
        x = sqrtm(&x)?;
        k += 1;
    }
    let e = x - id;
    let (mut l, mut p) = (Mat::zero(n), id);
    for m in 1..30 {
        p = p * e;
        let sign = if m % 2 == 1 { 1.0 } else { -1.0 };
        l = l + p * (sign / f64::from(m));
    }
    let l = l * 2f64.powi(k);
    l.is_finite().then_some(l)
}

/// The skew-symmetric K with e^K = R for a rotation R (2×2 or 3×3).
pub fn rotation_log(r: &Mat) -> Mat {
    if r.n == 2 {
        let th = r.a[1][0].atan2(r.a[0][0]);
        return Mat::new2(0.0, -th, th, 0.0);
    }
    let cth = ((r.trace() - 1.0) / 2.0).clamp(-1.0, 1.0);
    let th = cth.acos();
    if th < 1e-9 {
        return (*r - r.transpose()) * 0.5;
    }
    let ax = if std::f64::consts::PI - th < 1e-6 {
        let b = (*r + Mat::identity(3)) * 0.5;
        let k = (0..3).max_by(|&i, &j| b.a[i][i].total_cmp(&b.a[j][j])).unwrap_or(0);
        unit(b.col(k)).unwrap_or([1.0, 0.0, 0.0])
    } else {
        let s = 2.0 * th.sin();
        [(r.a[2][1] - r.a[1][2]) / s, (r.a[0][2] - r.a[2][0]) / s, (r.a[1][0] - r.a[0][1]) / s]
    };
    Mat::new3([[0.0, -ax[2], ax[1]], [ax[2], 0.0, -ax[0]], [-ax[1], ax[0], 0.0]]) * th
}

// ---------------------------------------------------------------- SVD and polar

/// A singular value decomposition M = U Σ Vᵀ: `s` descending (0 padded beyond n), U and V orthogonal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Svd {
    pub u: Mat,
    pub s: [f64; 3],
    pub vt: Mat,
}

/// The SVD of `m` (one-sided Jacobi: the columns of M V made orthogonal by plane rotations). Singular values
/// descend; for a rank-deficient m the missing columns of U complete an orthonormal basis.
pub fn svd(m: &Mat) -> Svd {
    let n = m.n;
    let mut w = *m; // columns become σ_i u_i
    let mut v = Mat::identity(n);
    for _ in 0..60 {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                let (cp, cq) = (w.col(p), w.col(q));
                let (alpha, beta, gamma) = (dot(cp, cp), dot(cq, cq), dot(cp, cq));
                if gamma.abs() <= 1e-300 {
                    continue;
                }
                off = off.max(gamma.abs() / (alpha * beta).sqrt().max(1e-300));
                let zeta = (beta - alpha) / (2.0 * gamma);
                let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let t = if zeta == 0.0 { 1.0 } else { t };
                let cs = 1.0 / (1.0 + t * t).sqrt();
                let sn = cs * t;
                for k in 0..n {
                    let (x, y) = (w.a[k][p], w.a[k][q]);
                    w.a[k][p] = cs * x - sn * y;
                    w.a[k][q] = sn * x + cs * y;
                    let (x, y) = (v.a[k][p], v.a[k][q]);
                    v.a[k][p] = cs * x - sn * y;
                    v.a[k][q] = sn * x + cs * y;
                }
            }
        }
        if off < 1e-15 {
            break;
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    let sig: Vec<f64> = (0..n).map(|j| norm(w.col(j))).collect();
    order.sort_by(|&i, &j| sig[j].total_cmp(&sig[i]));
    let mut s = [0.0; 3];
    let (mut u, mut vv) = (Mat::zero(n), Mat::zero(n));
    let tiny = sig.iter().fold(0.0f64, |a, b| a.max(*b)) * 1e-13;
    let mut ucols: Vec<[f64; 3]> = vec![];
    for (k, &j) in order.iter().enumerate() {
        s[k] = sig[j];
        for i in 0..n {
            vv.a[i][k] = v.a[i][j];
        }
        if sig[j] > tiny && sig[j] > 0.0 {
            let cj = w.col(j);
            ucols.push([cj[0] / sig[j], cj[1] / sig[j], cj[2] / sig[j]]);
        }
    }
    // complete U for a rank-deficient matrix
    while ucols.len() < n {
        let next = if n == 2 {
            match ucols.first() {
                Some(u0) => [-u0[1], u0[0], 0.0],
                None => [1.0, 0.0, 0.0],
            }
        } else {
            match ucols.as_slice() {
                [a, b] => cross(*a, *b),
                [a] => {
                    let e = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                    unit(cross(*a, e)).unwrap_or([0.0, 0.0, 1.0])
                }
                _ => [1.0, 0.0, 0.0],
            }
        };
        ucols.push(next);
    }
    for (k, col) in ucols.iter().enumerate().take(n) {
        for (row, x) in u.a.iter_mut().zip(col).take(n) {
            row[k] = *x;
        }
    }
    Svd { u, s, vt: vv.transpose() }
}

/// The polar decomposition M = R S: R orthogonal (a rotation, or a reflection when det M < 0), S symmetric positive
/// semi-definite (from the SVD, as `linalg.polar`).
pub fn polar(m: &Mat) -> (Mat, Mat) {
    let d = svd(m);
    let v = d.vt.transpose();
    let mut sig = Mat::zero(m.n);
    for i in 0..m.n {
        sig.a[i][i] = d.s[i];
    }
    (d.u * d.vt, v * sig * d.vt)
}

// ---------------------------------------------------------------- eigen

/// How a matrix's eigenvalues fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EigenKind {
    /// n distinct real eigenvalues, one eigenline each.
    Distinct,
    /// A repeated real eigenvalue with fewer lines than its count (a shear), or a repeated one with a whole plane of
    /// eigenvectors (3×3).
    Defective,
    /// λ I: every line an eigenline.
    Scalar,
    /// A complex pair λ = r e^{±iθ} (and, for 3×3, one real eigenvalue).
    Complex,
}

impl EigenKind {
    pub fn name(self) -> &'static str {
        match self {
            EigenKind::Distinct => "distinct",
            EigenKind::Defective => "defective",
            EigenKind::Scalar => "scalar",
            EigenKind::Complex => "complex",
        }
    }
}

/// Eigenvalues and eigenlines ([`eigen`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Eigen {
    pub kind: EigenKind,
    /// All n eigenvalues, real ones first (descending), then a complex pair (+ then −).
    pub values: Vec<C>,
    /// One (λ, unit vector) per real eigenline (none for complex 2×2 and for scalar matrices).
    pub lines: Vec<(f64, [f64; 3])>,
    /// Modulus and angle of the complex pair (0 otherwise).
    pub r: f64,
    pub theta: f64,
}

/// The eigenvalues (n of them, complex in conjugate pairs) from the characteristic polynomial.
pub fn eigenvalues(m: &Mat) -> Vec<C> {
    let tr = m.trace();
    let det = m.det();
    if m.n == 2 {
        let disc = tr * tr - 4.0 * det;
        return if disc >= 0.0 {
            let q = disc.sqrt();
            vec![c((tr + q) / 2.0, 0.0), c((tr - q) / 2.0, 0.0)]
        } else {
            let im = (-disc).sqrt() / 2.0;
            vec![c(tr / 2.0, im), c(tr / 2.0, -im)]
        };
    }
    // λ³ − tr λ² + c2 λ − det = 0
    let a = &m.a;
    let c2 = a[0][0] * a[1][1] - a[0][1] * a[1][0] + a[0][0] * a[2][2] - a[0][2] * a[2][0] + a[1][1] * a[2][2] - a[1][2] * a[2][1];
    let mut roots = cubic(-tr, c2, -det);
    // polish the real roots
    for r in roots.iter_mut().filter(|r| r.im == 0.0) {
        let mut x = r.re;
        for _ in 0..3 {
            let f = ((x - tr) * x + c2) * x - det;
            let df = (3.0 * x - 2.0 * tr) * x + c2;
            if df.abs() < 1e-300 {
                break;
            }
            let nx = x - f / df;
            if !nx.is_finite() {
                break;
            }
            x = nx;
        }
        r.re = x;
    }
    roots
}

/// The roots of x³ + b x² + c x + d: real ones first (descending), then a complex pair.
fn cubic(b: f64, cc: f64, d: f64) -> Vec<C> {
    let p = cc - b * b / 3.0;
    let q = 2.0 * b * b * b / 27.0 - b * cc / 3.0 + d;
    let shift = -b / 3.0;
    let disc = (q / 2.0) * (q / 2.0) + (p / 3.0) * (p / 3.0) * (p / 3.0);
    let scale = 1.0 + b.abs() + cc.abs().sqrt() + d.abs().cbrt();
    if disc > 1e-14 * scale.powi(6) {
        // one real root, a complex pair
        let sq = disc.sqrt();
        let u = (-q / 2.0 + sq).cbrt();
        let v = (-q / 2.0 - sq).cbrt();
        let x = u + v + shift;
        let re = -(u + v) / 2.0 + shift;
        let im = (u - v).abs() * 3f64.sqrt() / 2.0;
        vec![c(x, 0.0), c(re, im), c(re, -im)]
    } else if p.abs() < 1e-300 {
        vec![c(shift, 0.0); 3]
    } else {
        // three real roots (trigonometric form)
        let r = (-p / 3.0).max(0.0).sqrt();
        let arg = if r > 0.0 { (-q / (2.0 * r * r * r)).clamp(-1.0, 1.0) } else { 0.0 };
        let phi = arg.acos() / 3.0;
        let mut xs: Vec<f64> = (0..3).map(|k| 2.0 * r * (phi - 2.0 * std::f64::consts::PI * f64::from(k) / 3.0).cos() + shift).collect();
        xs.sort_by(|x, y| y.total_cmp(x));
        xs.into_iter().map(|x| c(x, 0.0)).collect()
    }
}

/// A unit vector v with B v ≈ 0 for a rank-1 (or 0) 2×2 B, pointing right (or up), as `linalg._kernel_dir`.
fn kernel_dir2(b: &Mat, scale: f64) -> [f64; 3] {
    let s0 = b.a[0][0].abs() + b.a[0][1].abs();
    let s1 = b.a[1][0].abs() + b.a[1][1].abs();
    let row = if s1 > s0 { b.row(1) } else { b.row(0) };
    if row[0].abs().max(row[1].abs()) <= 1e-12 * scale {
        return [1.0, 0.0, 0.0];
    }
    let l = row[0].hypot(row[1]);
    let v = [-row[1] / l, row[0] / l, 0.0];
    if v[0] > 1e-12 || (v[0].abs() <= 1e-12 && v[1] > 0.0) { v } else { [-v[0], -v[1], 0.0] }
}

/// Unit vectors spanning the kernel of a 3×3 B (rank ≤ 2): one from the rows' largest cross product, else two
/// perpendicular to the largest row, else the basis.
fn kernel3(b: &Mat, scale: f64) -> Vec<[f64; 3]> {
    let rows = [b.row(0), b.row(1), b.row(2)];
    let crosses = [cross(rows[0], rows[1]), cross(rows[0], rows[2]), cross(rows[1], rows[2])];
    let best = crosses.iter().copied().max_by(|x, y| norm(*x).total_cmp(&norm(*y))).unwrap_or([0.0; 3]);
    if norm(best) > 1e-9 * scale * scale {
        return unit(best).map(|v| vec![orient(v)]).unwrap_or_default();
    }
    let big = rows.iter().copied().max_by(|x, y| norm(*x).total_cmp(&norm(*y))).unwrap_or([0.0; 3]);
    match unit(big) {
        Some(r) if norm(big) > 1e-7 * scale => {
            let e = if r[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            let a = unit(cross(r, e)).unwrap_or([0.0, 0.0, 1.0]);
            let b2 = unit(cross(r, a)).unwrap_or([0.0, 1.0, 0.0]);
            vec![orient(a), orient(b2)]
        }
        _ => vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

/// The sign of v chosen so its first clearly non-zero entry is positive.
fn orient(v: [f64; 3]) -> [f64; 3] {
    let lead = v.iter().copied().find(|x| x.abs() > 1e-12).unwrap_or(0.0);
    if lead < 0.0 { [-v[0], -v[1], -v[2]] } else { v }
}

/// Eigenvalues, eigenlines and their kind, with a tolerance relative to the matrix's size (as `linalg.eigen2` for
/// 2×2).
pub fn eigen(m: &Mat) -> Eigen {
    let tol = 1e-9;
    let scale = m.max_abs().max(1.0);
    let tr = m.trace();
    if m.n == 2 {
        let det = m.det();
        let disc = tr * tr - 4.0 * det;
        let eps = tol * scale * scale;
        if disc > eps {
            let q = disc.sqrt();
            let (l1, l2) = ((tr + q) / 2.0, (tr - q) / 2.0);
            let lines = [l1, l2].iter().map(|&l| (l, kernel_dir2(&(*m - Mat::identity(2) * l), scale))).collect();
            return Eigen { kind: EigenKind::Distinct, values: vec![C::real(l1), C::real(l2)], lines, r: 0.0, theta: 0.0 };
        }
        if disc < -eps {
            let (re, im) = (tr / 2.0, (-disc).sqrt() / 2.0);
            return Eigen { kind: EigenKind::Complex, values: vec![c(re, im), c(re, -im)], lines: vec![], r: re.hypot(im), theta: im.atan2(re) };
        }
        let lam = tr / 2.0;
        let b = *m - Mat::identity(2) * lam;
        if b.max_abs() <= tol.sqrt() * scale {
            return Eigen { kind: EigenKind::Scalar, values: vec![C::real(lam); 2], lines: vec![], r: 0.0, theta: 0.0 };
        }
        return Eigen { kind: EigenKind::Defective, values: vec![C::real(lam); 2], lines: vec![(lam, kernel_dir2(&b, scale))], r: 0.0, theta: 0.0 };
    }
    let vals = eigenvalues(m);
    let reals: Vec<f64> = vals.iter().filter(|v| v.im == 0.0).map(|v| v.re).collect();
    if let Some(pair) = vals.iter().find(|v| v.im > 0.0) {
        let lam = reals.first().copied().unwrap_or(0.0);
        let lines = kernel3(&(*m - Mat::identity(3) * lam), scale).into_iter().take(1).map(|v| (lam, v)).collect();
        return Eigen { kind: EigenKind::Complex, values: vals.clone(), lines, r: pair.abs(), theta: pair.arg() };
    }
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-6 * scale;
    let mut distinct: Vec<f64> = vec![];
    for &l in &reals {
        if !distinct.iter().any(|&d| close(d, l)) {
            distinct.push(l);
        }
    }
    if distinct.len() == 1 && (*m - Mat::identity(3) * distinct[0]).max_abs() <= tol.sqrt() * scale {
        return Eigen { kind: EigenKind::Scalar, values: vals, lines: vec![], r: 0.0, theta: 0.0 };
    }
    let mut lines = vec![];
    for &l in &distinct {
        for v in kernel3(&(*m - Mat::identity(3) * l), scale) {
            lines.push((l, v));
        }
    }
    let kind = if distinct.len() == 3 {
        EigenKind::Distinct
    } else {
        // repeated: a shear-like loss of lines, or a whole plane (then counted lines = 3)
        if lines.len() >= 3 { EigenKind::Distinct } else { EigenKind::Defective }
    };
    lines.truncate(3);
    Eigen { kind, values: vals, lines, r: 0.0, theta: 0.0 }
}

// ---------------------------------------------------------------- matrix paths

/// How a [`MatrixPath`] runs between its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathMode {
    /// Chosen from the ends: exp for a rotation, linear unless that goes singular or shrinks, else polar.
    Auto,
    /// (1 − t) A + t B.
    Linear,
    /// The rotations of the polar decompositions turned by angle, the stretches blended.
    Polar,
    /// A exp(t log(A⁻¹ B)), a one-parameter group.
    Exp,
}

impl PathMode {
    pub fn parse(s: &str) -> Option<PathMode> {
        match s {
            "auto" => Some(PathMode::Auto),
            "linear" => Some(PathMode::Linear),
            "polar" => Some(PathMode::Polar),
            "exp" | "log" => Some(PathMode::Exp),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PathMode::Auto => "auto",
            PathMode::Linear => "linear",
            PathMode::Polar => "polar",
            PathMode::Exp => "exp",
        }
    }
}

/// A path of matrices from `start` to `end`, called with t ∈ [0, 1] (as `linalg.MatrixPath`).
///
/// `auto`: exp when A⁻¹B is a rotation (it turns rigidly rather than shrinking half way); else linear when the straight
/// path stays invertible and doesn't shrink the plane (det^{1/n} never more than [`MatrixPath::SHRINK`] below the
/// blend of the ends'); else polar. An explicit mode always wins. Ends of opposite orientation pass through det = 0
/// whatever the mode.
#[derive(Clone, Debug, PartialEq)]
pub struct MatrixPath {
    a: Mat,
    b: Mat,
    /// The mode used (never `Auto`).
    pub mode: PathMode,
    /// Why `auto` (or a failed `exp`) chose the mode it did; empty when there is nothing to say.
    pub note: &'static str,
    l: Option<Mat>,
    polar: Option<PolarPath>,
}

#[derive(Clone, Debug, PartialEq)]
struct PolarPath {
    ra: Mat,
    sa: Mat,
    sb: Mat,
    k: Mat,
    flip: Option<[f64; 3]>,
}

impl MatrixPath {
    /// How far `auto` lets the straight path's det^{1/n} sag below the blend of the ends'.
    pub const SHRINK: f64 = 0.05;

    /// The path from `start` to `end` (same size; `None` otherwise or when not finite).
    pub fn new(start: &Mat, end: &Mat, mode: PathMode) -> Option<MatrixPath> {
        if start.n != end.n || !start.is_finite() || !end.is_finite() {
            return None;
        }
        let mut p = MatrixPath { a: *start, b: *end, mode, note: "", l: None, polar: None };
        if mode == PathMode::Auto {
            if let Some(k) = p.relative_rotation() {
                p.mode = PathMode::Exp;
                p.l = Some(k);
                p.note = "start⁻¹·M is a rotation: it turns rigidly (exp path)";
            } else if !p.linear_ok() {
                p.mode = PathMode::Polar;
                p.note = "the straight path would pass through a singular matrix: polar path instead";
            } else if p.linear_shrinks() {
                p.mode = PathMode::Polar;
                p.note = "the straight path would shrink the plane on the way: polar path instead";
            } else {
                p.mode = PathMode::Linear;
            }
        }
        if p.mode == PathMode::Exp && p.l.is_none() {
            p.l = p.a.inverse().map(|ai| ai * p.b).and_then(|d| logm(&d));
            if p.l.is_none() {
                p.mode = PathMode::Polar;
                p.note = "start⁻¹·M has no real logarithm: polar path instead";
            }
        }
        if p.mode == PathMode::Polar {
            p.polar = Some(p.polar_setup());
        }
        Some(p)
    }

    /// The path from the identity to `end`.
    pub fn from_identity(end: &Mat, mode: PathMode) -> Option<MatrixPath> {
        MatrixPath::new(&Mat::identity(end.n), end, mode)
    }

    pub fn start(&self) -> Mat {
        self.a
    }

    pub fn end(&self) -> Mat {
        self.b
    }

    fn lerp_dets(&self, k: usize) -> Vec<f64> {
        (1..k - 1).map(|i| self.a.lerp(&self.b, i as f64 / (k - 1) as f64).det()).collect()
    }

    /// det((1 − t)A + tB) keeps away from 0 for t in (0, 1) (a singular end is fine).
    fn linear_ok(&self) -> bool {
        let d = self.lerp_dets(257);
        let (d0, d1) = (self.a.det(), self.b.det());
        let scale = d0.abs().max(d1.abs()).max(1e-300);
        let sign = |x: f64| {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        };
        let n = self.a.n as i32;
        if d1.abs() < 1e-12 * self.b.max_abs().powi(n).max(1.0) {
            let head = &d[..d.len().saturating_sub(1)];
            return head.iter().all(|&x| sign(x) == sign(d0)) || d0 == 0.0;
        }
        d.iter().all(|&x| sign(x) == sign(d0)) && sign(d1) == sign(d0) && d.iter().fold(f64::INFINITY, |m, x| m.min(x.abs())) > 1e-9 * scale
    }

    /// log(A⁻¹B) (skew-symmetric) when A⁻¹B is a rotation other than the identity.
    fn relative_rotation(&self) -> Option<Mat> {
        let d = self.a.inverse()? * self.b;
        let id = Mat::identity(self.a.n);
        if !d.is_finite() || (d - id).max_abs() < 1e-9 {
            return None;
        }
        if (d.transpose() * d - id).max_abs() > 1e-9 || d.det() <= 0.0 {
            return None;
        }
        Some(rotation_log(&d))
    }

    /// det((1 − t)A + tB)^{1/n} sags more than SHRINK below the blend of the ends' (never for a singular end).
    fn linear_shrinks(&self) -> bool {
        let n = self.a.n as f64;
        let (d0, d1) = (self.a.det().abs(), self.b.det().abs());
        if d0.min(d1) < 1e-12 {
            return false;
        }
        let (r0, r1) = (d0.powf(1.0 / n), d1.powf(1.0 / n));
        (1..64).any(|i| {
            let t = i as f64 / 64.0;
            let r = self.a.lerp(&self.b, t).det().abs().powf(1.0 / n);
            r < (1.0 - Self::SHRINK) * ((1.0 - t) * r0 + t * r1)
        })
    }

    fn polar_setup(&self) -> PolarPath {
        let n = self.a.n;
        let (ra, sa) = polar(&self.a);
        let (rb, sb) = polar(&self.b);
        let mut o = ra.transpose() * rb;
        let mut flip = None;
        if o.det() < 0.0 {
            // an improper turn: a reflection along u (eigenvalue −1 of O) shrinks through 0, the rest rotates
            let plus = o + Mat::identity(n);
            let u = if n == 2 { kernel_dir2(&plus, 1.0) } else { kernel3(&plus, 1.0).first().copied().unwrap_or([1.0, 0.0, 0.0]) };
            o = o * (Mat::identity(n) - Mat::outer(n, u, u) * 2.0);
            flip = Some(u);
        }
        PolarPath { ra, sa, sb, k: rotation_log(&o), flip }
    }

    /// The matrix at t (clamped to [0, 1]).
    pub fn at(&self, t: f64) -> Mat {
        if t.is_nan() || t <= 0.0 {
            return self.a;
        }
        if t >= 1.0 {
            return self.b;
        }
        match (self.mode, &self.l, &self.polar) {
            (PathMode::Exp, Some(l), _) => self.a * expm(&(*l * t)),
            (PathMode::Polar, _, Some(pp)) => {
                let n = self.a.n;
                let mut r = pp.ra * expm(&(pp.k * t));
                if let Some(u) = pp.flip {
                    r = r * (Mat::identity(n) - Mat::outer(n, u, u) * (2.0 * t));
                }
                r * pp.sa.lerp(&pp.sb, t)
            }
            _ => self.a.lerp(&self.b, t),
        }
    }
}

/// The matrix at `step` along a sequence (`step` 0 is the first; between whole steps, the [`MatrixPath`] from one to
/// the next in `mode`); clamped to the ends. `None` for an empty sequence.
pub fn sequence_at(ms: &[Mat], step: f64, mode: PathMode) -> Option<Mat> {
    let last = ms.len().checked_sub(1)?;
    let s = if step.is_finite() { step.clamp(0.0, last as f64) } else { 0.0 };
    let i = (s.floor() as usize).min(last);
    let f = s - i as f64;
    let a = ms.get(i)?;
    match ms.get(i + 1) {
        Some(b) if f > 0.0 => MatrixPath::new(a, b, mode).map(|p| p.at(f)),
        _ => Some(*a),
    }
}

// ---------------------------------------------------------------- the plane's grid

/// One family of grid lines: which lines a segment belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineClass {
    Minor,
    Major,
    Axis,
}

/// A segment in data units: ([x0, y0], [x1, y1]).
pub type Seg = ([f64; 2], [f64; 2]);

/// The grid of a plane seen through a matrix ([`plane_lines`]), in data units, clipped to the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaneLines {
    /// (class, opacity 0–1, segment): lines fully drawn have opacity 1; lines on their way out fade.
    pub segs: Vec<(LineClass, f64, Seg)>,
}

/// How a plane's grid is drawn ([`plane_lines`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridStyle {
    /// Data units between major lines.
    pub step: f64,
    /// Subdivisions of a major step (1: none).
    pub minor: usize,
    /// pt per data unit.
    pub pt: f64,
    /// Below this gap (pt) a family drops its minor lines, then thins by powers of two.
    pub min_gap: f64,
    /// The most lines per family.
    pub cap: usize,
    /// Lines on their way out fade rather than vanish.
    pub fade: bool,
    /// The axes as their own class.
    pub axes: bool,
}

impl Default for GridStyle {
    fn default() -> Self {
        GridStyle { step: 1.0, minor: 2, pt: 40.0, min_gap: 6.0, cap: 240, fade: true, axes: true }
    }
}

/// The part of segment a–b inside the box (Liang–Barsky): the parameters it enters and leaves at.
pub fn clip_segment(a: [f64; 2], b: [f64; 2], bx: [f64; 4]) -> Option<(f64, f64)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a[0] - bx[0]), (dx, bx[2] - a[0]), (-dy, a[1] - bx[1]), (dy, bx[3] - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// The grid lines x = c and y = c of the plane, seen through 2×2 `m` about `origin`, that cross `window`
/// ([x0, y0, x1, y1], data units): the preimage of the window is covered, so a shrinking matrix brings more lines in.
/// Where a family's images crowd closer than `min_gap` pt its minor lines go and it thins by powers of two; the next
/// finer level fades in between (as `linalg.LinearPlane.lines`).
pub fn plane_lines(m: &Mat, window: [f64; 4], origin: [f64; 2], st: &GridStyle) -> PlaneLines {
    let mut out = PlaneLines::default();
    if m.n != 2 || !m.is_finite() || !(st.step > 0.0 && st.step.is_finite() && st.pt > 0.0 && st.pt.is_finite()) {
        return out;
    }
    let corners = [[window[0], window[1]], [window[2], window[1]], [window[2], window[3]], [window[0], window[3]]]
        .map(|q| [q[0] - origin[0], q[1] - origin[1]]);
    let r = corners.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs())) * 1.5;
    let (lo, hi) = match m.inverse().filter(|mi| mi.max_abs() < 1e6) {
        Some(mi) => {
            let pre = corners.map(|q| mi.apply2(q[0], q[1]));
            let lo = [pre.iter().map(|p| p.0).fold(f64::INFINITY, f64::min), pre.iter().map(|p| p.1).fold(f64::INFINITY, f64::min)];
            let hi = [pre.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max), pre.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max)];
            (lo, hi)
        }
        None => {
            let s = svd(m);
            let big = r / s.s[1].max(s.s[0] * 1e-3).max(1e-9);
            ([-big, -big], [big, big])
        }
    };
    let mn = st.minor.max(1);
    let sub = st.step / mn as f64;
    let det = m.det().abs();
    for fam in 0..2usize {
        let o = 1 - fam;
        let along = m.get(0, o).hypot(m.get(1, o));
        let gap = if along > 1e-12 { det / along } else { 0.0 } * st.pt * sub;
        let mut stride: i64 = 1;
        if mn > 1 && gap < st.min_gap {
            stride = mn as i64;
        }
        while (stride as f64) * gap < st.min_gap * 0.75 && stride < 1 << 20 {
            stride *= 2;
        }
        let (a, b) = (lo[fam], hi[fam]);
        if !(a.is_finite() && b.is_finite()) || (b - a) / sub > 1e9 {
            continue;
        }
        let snap = |k0: i64, k1: i64, s: i64| (k0 - k0.rem_euclid(s), k1 + (-k1).rem_euclid(s));
        let (mut k0, mut k1) = snap((a / sub).floor() as i64, (b / sub).ceil() as i64, stride);
        let mut n_lines = (k1 - k0) / stride + 1;
        let mut capped = false;
        while n_lines > st.cap as i64 {
            stride *= 2;
            capped = true;
            (k0, k1) = snap(k0, k1, stride);
            n_lines = (k1 - k0) / stride + 1;
        }
        let (mut fine, mut alpha) = (stride, 0.0f64);
        if st.fade && stride > 1 && !capped {
            let (h, lo_g, hi_g);
            if mn > 1 && stride == mn as i64 {
                fine = 1;
                (h, lo_g, hi_g) = (gap, 0.75 * st.min_gap / mn as f64, st.min_gap);
            } else {
                fine = stride / 2;
                (h, lo_g, hi_g) = (fine as f64 * gap, 0.375 * st.min_gap, 0.75 * st.min_gap);
            }
            let a_ = ((h - lo_g) / (hi_g - lo_g)).clamp(0.0, 1.0);
            alpha = a_ * a_ * (3.0 - 2.0 * a_);
            if alpha < 0.02 || n_lines * (stride / fine.max(1)) > 2 * st.cap as i64 {
                (fine, alpha) = (stride, 0.0);
            }
        }
        let fine = fine.max(1);
        let (s0, s1) = (lo[o] - 1.0, hi[o] + 1.0);
        let mut k = k0;
        while k <= k1 {
            let cval = k as f64 * sub;
            let (mut pa, mut pb) = ([0.0; 2], [0.0; 2]);
            pa[fam] = cval;
            pa[o] = s0;
            pb[fam] = cval;
            pb[o] = s1;
            let (ax, ay) = m.apply2(pa[0], pa[1]);
            let (bx, by) = m.apply2(pb[0], pb[1]);
            let (pa, pb) = ([ax + origin[0], ay + origin[1]], [bx + origin[0], by + origin[1]]);
            if let Some((t0, t1)) = clip_segment(pa, pb, window) {
                let p = [pa[0] + (pb[0] - pa[0]) * t0, pa[1] + (pb[1] - pa[1]) * t0];
                let q = [pa[0] + (pb[0] - pa[0]) * t1, pa[1] + (pb[1] - pa[1]) * t1];
                if (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-9 {
                    let class = if k == 0 && st.axes {
                        LineClass::Axis
                    } else if k % mn as i64 == 0 || k == 0 {
                        LineClass::Major
                    } else {
                        LineClass::Minor
                    };
                    let fading = fine != stride && k % stride != 0;
                    out.segs.push((class, if fading { alpha } else { 1.0 }, (p, q)));
                }
            }
            k += fine;
        }
    }
    out
}

#[cfg(test)]
mod tests;
