//! Splats as vector ellipses.
//!
//! Each projected splat's screen covariance gives an ellipse: its centre, its 3σ radii along the
//! eigenvectors and the major axis's angle. The `k` most important splats are kept — by the area
//! of their 1σ ellipse (capped at a quarter of the image, so a few huge background blobs don't
//! crowd out the detail) times their opacity — and returned back to front, the order in which
//! drawing them with "over" compositing reproduces the front-to-back render.

use crate::linalg::eigen2;
use crate::project::Projected;

/// A splat as a 2D ellipse (screen px, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    /// The splat's index in the scene.
    pub index: u32,
    pub centre: [f64; 2],
    /// 3σ radii: along the major axis, then the minor.
    pub radii: [f64; 2],
    /// The major axis's direction (radians from +x towards +y).
    pub angle: f64,
    pub colour: [f32; 3],
    pub opacity: f32,
    pub depth: f32,
}

impl Ellipse {
    pub fn of(p: &Projected) -> Ellipse {
        let (l1, l2, v) = eigen2(p.cov[0] as f64, p.cov[1] as f64, p.cov[2] as f64);
        Ellipse {
            index: p.index,
            centre: [p.mean[0] as f64, p.mean[1] as f64],
            radii: [3.0 * l1.sqrt(), 3.0 * l2.sqrt()],
            angle: v[1].atan2(v[0]),
            colour: p.colour,
            opacity: p.opacity,
            depth: p.depth,
        }
    }
}

/// How much a splat contributes to the picture of a `width` × `height` px view.
pub fn importance(p: &Projected, width: f64, height: f64) -> f64 {
    let det = (p.cov[0] as f64 * p.cov[2] as f64 - (p.cov[1] as f64).powi(2)).max(0.0);
    let area = (std::f64::consts::PI * det.sqrt()).min(width * height / 4.0);
    area * p.opacity as f64
}

/// The `k` most important of `splats` (all when `k` ≥ their number) as ellipses, back to front,
/// by their geometric [`importance`].
pub fn vectorize(splats: &[Projected], k: usize, width: f64, height: f64) -> Vec<Ellipse> {
    let scores: Vec<f64> = splats.iter().map(|p| importance(p, width, height)).collect();
    vectorize_by(splats, &scores, k)
}

/// The `k` splats with the highest `scores` (one per splat, e.g. each one's contribution to a render,
/// [`crate::render::render_with_weights`]) as ellipses, back to front. Splats scoring zero are left out.
pub fn vectorize_by(splats: &[Projected], scores: &[f64], k: usize) -> Vec<Ellipse> {
    let mut scored: Vec<(f64, &Projected)> = splats.iter().zip(scores).map(|(p, &s)| (s, p)).filter(|(s, _)| s.is_finite() && *s > 0.0).collect();
    if k < scored.len() {
        if k == 0 {
            return Vec::new();
        }
        scored.select_nth_unstable_by(k - 1, |a, b| b.0.total_cmp(&a.0));
        scored.truncate(k);
    }
    let mut out: Vec<Ellipse> = scored.into_iter().map(|(_, p)| Ellipse::of(p)).collect();
    out.sort_by(|a, b| b.depth.total_cmp(&a.depth).then(a.index.cmp(&b.index)));
    out
}

/// Fit `kept` (a few of the splats behind `picture`, a render through `view` at its size) so that
/// on their own they look like the picture: each starts with the colour the picture shows under
/// it, then for `iterations` rounds the kept splats are rendered alone and each one's colour moves
/// by the difference between the picture and that render under it, and its opacity scales by the
/// ratio of the picture's coverage to the render's (both averaged over its footprint, weighted by
/// its own `α · T`; the ratio is held to 0.5–3 per round, the opacity to 0.99). Few splats then
/// stand in for many: they take on the colour and the coverage of the ones left out.
pub fn fit_to_picture(kept: &mut [Projected], view: &crate::camera::View, picture: &crate::Image, iterations: usize) -> crate::Result<()> {
    use crate::render::{footprint_colours, render_projected};
    let (w, h) = (picture.width, picture.height);
    // Coverage as an image: red = the picture's alpha, green = the subset's.
    let coverage = |sub: &crate::Image| crate::Image {
        width: w,
        height: h,
        rgba: picture.rgba.as_chunks::<4>().0.iter().zip(sub.rgba.as_chunks::<4>().0).flat_map(|(a, b)| [a[3], b[3], 0, 255]).collect(),
    };
    let target = footprint_colours(kept, view, picture)?;
    for (p, c) in kept.iter_mut().zip(&target) {
        p.colour = *c;
    }
    for _ in 0..iterations {
        let sub = render_projected(kept, view, w, h, None)?;
        let want = footprint_colours(kept, view, picture)?;
        let have = footprint_colours(kept, view, &sub)?;
        let cover = footprint_colours(kept, view, &coverage(&sub))?;
        for (((p, want), have), cover) in kept.iter_mut().zip(want).zip(have).zip(cover) {
            for k in 0..3 {
                p.colour[k] = (p.colour[k] + want[k] - have[k]).clamp(0.0, 1.0);
            }
            let ratio = if cover[1] > 1e-3 { (cover[0] / cover[1]).clamp(0.5, 3.0) } else { 1.0 };
            p.opacity = (p.opacity * ratio).clamp(1.0 / 255.0, 0.99);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(index: u32, cov: [f32; 3], opacity: f32, depth: f32) -> Projected {
        Projected { index, mean: [10.0, 20.0], cov, conic: [0.0; 3], depth, radius: 1.0, colour: [1.0; 3], opacity }
    }

    #[test]
    fn keeps_the_biggest_back_to_front() {
        let list = [
            p(0, [1.0, 0.0, 1.0], 1.0, 5.0),
            p(1, [100.0, 0.0, 100.0], 1.0, 1.0),
            p(2, [50.0, 0.0, 50.0], 1.0, 9.0),
            p(3, [100.0, 0.0, 100.0], 0.01, 3.0),
        ];
        let v = vectorize(&list, 2, 100.0, 100.0);
        assert_eq!(v.iter().map(|e| e.index).collect::<Vec<_>>(), vec![2, 1]);
        assert_eq!(vectorize(&list, 10, 100.0, 100.0).len(), 4);
        assert!(vectorize(&list, 0, 100.0, 100.0).is_empty());
    }

    #[test]
    fn a_fitted_subset_takes_on_the_coverage_it_stands_in_for() {
        use crate::{Camera, Splats, covariance, project, render::render_projected};
        // A big faint splat under a dense patch of small opaque ones: kept alone, it is too pale.
        let mut s = Splats::default();
        let mut add = |m: [f32; 3], sigma: f32, c: [f32; 3], o: f32| {
            s.means.push(m);
            s.covariances.push(covariance([sigma; 3], [1.0, 0.0, 0.0, 0.0]));
            s.colours.push(c);
            s.opacities.push(o);
        };
        add([0.0, 0.0, 1.0], 1.0, [0.9, 0.9, 0.9], 0.3);
        for i in 0..100 {
            add([(i % 10) as f32 * 0.2 - 0.9, (i / 10) as f32 * 0.2 - 0.9, 0.0], 0.12, [0.2, 0.1, 0.0], 0.95);
        }
        let v = Camera { distance: 10.0, ..Camera::default() }.view(64, 64);
        let all = project(&s, &v);
        let picture = render_projected(&all, &v, 64, 64, None).unwrap();
        let mut kept: Vec<Projected> = all.iter().filter(|p| p.index == 0).copied().collect();
        let before = render_projected(&kept, &v, 64, 64, None).unwrap().pixel(32, 32).unwrap();
        fit_to_picture(&mut kept, &v, &picture, 3).unwrap();
        let after = render_projected(&kept, &v, 64, 64, None).unwrap().pixel(32, 32).unwrap();
        let want = picture.pixel(32, 32).unwrap();
        let err = |p: [u8; 4]| (0..4).map(|k| (p[k] as i32 - want[k] as i32).abs()).max().unwrap();
        assert!(err(after) < err(before) / 3, "picture {want:?}, kept alone {before:?}, fitted {after:?}");
    }

    #[test]
    fn ellipse_axes_and_angle() {
        // Major σ = 4 along 30°, minor σ = 1.
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let cov = [(16.0 * c * c + s * s) as f32, (15.0 * c * s) as f32, (16.0 * s * s + c * c) as f32];
        let e = Ellipse::of(&p(0, cov, 1.0, 1.0));
        assert!((e.radii[0] - 12.0).abs() < 1e-4 && (e.radii[1] - 3.0).abs() < 1e-4, "{e:?}");
        assert!((e.angle.to_degrees().rem_euclid(180.0) - 30.0).abs() < 1e-3, "{e:?}");
    }
}
