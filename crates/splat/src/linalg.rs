//! The little linear algebra the projection needs (f64 for stability).

pub(crate) type V3 = [f64; 3];
pub(crate) type M3 = [[f64; 3]; 3];

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn normalize(a: V3) -> Option<V3> {
    let n = dot(a, a).sqrt();
    (n > 1e-12 && n.is_finite()).then(|| a.map(|c| c / n))
}

/// The symmetric matrix of an upper triangle `[xx, xy, xz, yy, yz, zz]`.
pub(crate) fn sym(c: &[f32; 6]) -> M3 {
    let c = c.map(f64::from);
    [[c[0], c[1], c[2]], [c[1], c[3], c[4]], [c[2], c[4], c[5]]]
}

/// Eigenvalues (larger first) and the unit eigenvector of the larger one, of the symmetric 2 × 2
/// matrix `[[a, b], [b, c]]`.
pub(crate) fn eigen2(a: f64, b: f64, c: f64) -> (f64, f64, [f64; 2]) {
    let mid = 0.5 * (a + c);
    let det = a * c - b * b;
    let disc = (mid * mid - det).max(0.0).sqrt();
    let (l1, l2) = (mid + disc, (mid - disc).max(0.0));
    let v = if b.abs() > 1e-12 {
        [b, l1 - a]
    } else if a >= c {
        [1.0, 0.0]
    } else {
        [0.0, 1.0]
    };
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let v = if n > 0.0 && n.is_finite() { [v[0] / n, v[1] / n] } else { [1.0, 0.0] };
    (l1, l2, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigen_of_a_rotated_ellipse() {
        // Axes 4 and 1 rotated by 30°.
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let (a, b, d) = (4.0 * c * c + s * s, 3.0 * c * s, 4.0 * s * s + c * c);
        let (l1, l2, v) = eigen2(a, b, d);
        assert!((l1 - 4.0).abs() < 1e-9 && (l2 - 1.0).abs() < 1e-9);
        assert!((v[0].abs() - c).abs() < 1e-9 && (v[1].abs() - s).abs() < 1e-9);
        assert_eq!(eigen2(1.0, 0.0, 2.0).2, [0.0, 1.0]);
    }
}
