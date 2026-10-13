//! EWA projection: each 3D Gaussian becomes a 2D Gaussian on screen.
//!
//! With `W` the world → camera rotation and `J` the Jacobian of the perspective projection at the
//! splat's centre (Zwicker et al., EWA splatting), the screen covariance is `Σ' = J W Σ Wᵀ Jᵀ`,
//! plus `0.3 px²` on the diagonal as a low-pass filter so that no splat is thinner than a pixel.
//! The Jacobian is evaluated with the centre's view direction clamped to 1.3 × the field of view,
//! which keeps splats near the edge of the frustum from exploding. Splats behind the near plane,
//! with a degenerate footprint, or whose 3σ footprint misses the image are culled.

use crate::Splats;
use crate::camera::View;
use crate::linalg::{M3, eigen2, sym};

/// A splat on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    /// The splat's index in the scene.
    pub index: u32,
    /// Centre (px).
    pub mean: [f32; 2],
    /// Screen covariance `[a, b, c]` of `[[a, b], [b, c]]` (px², low-pass included).
    pub cov: [f32; 3],
    /// Its inverse `[A, B, C]`: the Gaussian is `exp(−½ (A dx² + 2 B dx dy + C dy²))`.
    pub conic: [f32; 3],
    /// Camera-space depth (larger is farther).
    pub depth: f32,
    /// 3σ along the major axis (px).
    pub radius: f32,
    pub colour: [f32; 3],
    pub opacity: f32,
}

/// The low-pass filter added to the screen covariance (px²).
pub const LOW_PASS: f64 = 0.3;

/// `R C Rᵀ` for a rotation `r` (rows) and a symmetric `c`.
fn rotate(r: &M3, c: &M3) -> M3 {
    let mut rc = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            rc[i][j] = (0..3).map(|k| r[i][k] * c[k][j]).sum();
        }
    }
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = (0..3).map(|k| rc[i][k] * r[j][k]).sum();
        }
    }
    out
}

/// One splat on screen, or `None` when culled.
pub fn project_one(s: &Splats, i: usize, v: &View) -> Option<Projected> {
    let m = s.means.get(i)?.map(f64::from);
    let t = v.to_camera(m);
    let screen = v.to_screen(t)?;
    let c = rotate(&v.rot, &sym(s.covariances.get(i)?));
    // J (2 × 3) at the clamped view direction.
    let j: [[f64; 3]; 2] = if v.orthographic {
        [[v.fx, 0.0, 0.0], [0.0, v.fy, 0.0]]
    } else {
        let z = t[2];
        let lim = [1.3 * v.tan_half[0], 1.3 * v.tan_half[1]];
        let x = (t[0] / z).clamp(-lim[0], lim[0]) * z;
        let y = (t[1] / z).clamp(-lim[1], lim[1]) * z;
        [[v.fx / z, 0.0, -v.fx * x / (z * z)], [0.0, v.fy / z, -v.fy * y / (z * z)]]
    };
    let mut jc = [[0.0; 3]; 2];
    for (r, row) in jc.iter_mut().enumerate() {
        for (k, out) in row.iter_mut().enumerate() {
            *out = (0..3).map(|l| j[r][l] * c[l][k]).sum();
        }
    }
    let e = |r: usize, q: usize| (0..3).map(|l| jc[r][l] * j[q][l]).sum::<f64>();
    let (a, b, cc) = (e(0, 0) + LOW_PASS, e(0, 1), e(1, 1) + LOW_PASS);
    let det = a * cc - b * b;
    if det.is_nan() || det <= 1e-12 || !det.is_finite() {
        return None;
    }
    let (l1, _, _) = eigen2(a, b, cc);
    let radius = 3.0 * l1.sqrt();
    if !radius.is_finite() {
        return None;
    }
    // The 3σ box must touch the image.
    if screen[0] + radius < 0.0 || screen[0] - radius > v.width || screen[1] + radius < 0.0 || screen[1] - radius > v.height {
        return None;
    }
    let opacity = *s.opacities.get(i)?;
    if opacity < 1.0 / 255.0 {
        return None;
    }
    Some(Projected {
        index: i as u32,
        mean: [screen[0] as f32, screen[1] as f32],
        cov: [a as f32, b as f32, cc as f32],
        conic: [(cc / det) as f32, (-b / det) as f32, (a / det) as f32],
        depth: t[2] as f32,
        radius: radius as f32,
        colour: *s.colours.get(i)?,
        opacity,
    })
}

/// Every splat that survives culling, in scene order.
pub fn project(s: &Splats, v: &View) -> Vec<Projected> {
    let parts = crate::render::parallel(s.len(), |range| range.filter_map(|i| project_one(s, i, v)).collect::<Vec<_>>());
    parts.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, covariance};

    fn scene(scale: [f32; 3], rot: [f32; 4], mean: [f32; 3]) -> Splats {
        Splats { means: vec![mean], covariances: vec![covariance(scale, rot)], colours: vec![[1.0; 3]], opacities: vec![0.8], ..Default::default() }
    }

    #[test]
    fn an_isotropic_splat_projects_to_a_circle_of_the_expected_size() {
        // σ = 0.1 at distance 10 with f = 50 / tan(25°): σ' ≈ f · 0.1 / 10.
        let cam = Camera { distance: 10.0, ..Camera::default() };
        let v = cam.view(100, 100);
        let p = project_one(&scene([0.1; 3], [1.0, 0.0, 0.0, 0.0], [0.0; 3]), 0, &v).unwrap();
        let f = 50.0 / 25f64.to_radians().tan();
        let want = (f * 0.01).powi(2) + LOW_PASS;
        assert!((p.mean[0] - 50.0).abs() < 1e-4 && (p.mean[1] - 50.0).abs() < 1e-4);
        assert!((p.cov[0] as f64 - want).abs() < 1e-3 && p.cov[1].abs() < 1e-6 && (p.cov[2] as f64 - want).abs() < 1e-3, "{p:?}");
        assert!((p.depth - 10.0).abs() < 1e-5);
    }

    #[test]
    fn a_rotated_anisotropic_splat_projects_to_the_rotated_ellipse() {
        // Long along world x, turned 30° about the view axis (z): on screen (x right, y down) the
        // major axis is at +30°.
        let h = 15f32.to_radians();
        let cam = Camera { distance: 10.0, orthographic: true, ..Camera::default() };
        let v = cam.view(200, 200);
        let p = project_one(&scene([1.0, 0.25, 0.25], [h.cos(), 0.0, 0.0, h.sin()], [0.0; 3]), 0, &v).unwrap();
        let (l1, l2, dir) = eigen2(p.cov[0] as f64, p.cov[1] as f64, p.cov[2] as f64);
        let s = v.fx;
        assert!((l1 - s * s - LOW_PASS).abs() < 1e-2 && (l2 - s * s / 16.0 - LOW_PASS).abs() < 1e-2, "{l1} {l2} s={s}");
        let angle = dir[1].atan2(dir[0]).to_degrees().rem_euclid(180.0);
        assert!((angle - 30.0).abs() < 0.01, "{angle}");
    }

    #[test]
    fn culling() {
        let v = Camera { distance: 10.0, ..Camera::default() }.view(100, 100);
        // Behind the camera, far off to the side, and transparent.
        assert!(project_one(&scene([0.1; 3], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -20.0]), 0, &v).is_none());
        assert!(project_one(&scene([0.1; 3], [1.0, 0.0, 0.0, 0.0], [100.0, 0.0, 0.0]), 0, &v).is_none());
        let mut t = scene([0.1; 3], [1.0, 0.0, 0.0, 0.0], [0.0; 3]);
        t.opacities[0] = 0.0;
        assert!(project_one(&t, 0, &v).is_none());
    }
}
