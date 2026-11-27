//! A glTF clip as Timeline keys: each member's pose (its node's transform in the scene, its parents' animation
//! included) sampled where the file has keys and, where it turns or curves, every 1/30 s between; each number then
//! thinned to the keys a straight line between can't do without (within 0.01 pt, 0.05°, 0.0001 of scale). Keys: the
//! frame's X and Y (offsets from rest), its depth Z, and the model effect's `turnX/Y/Z`, `scaleX/Y/Z`, linear (STEP
//! keys hold). The camera's move goes onto the scene's `rotateX/Y/Z` and `targetX/Y/Z`.

use serde_json::{Value, json};
use splinx_doc::animation::{AnimValue, Animation, CORNER, Ease, Prop};
use splinx_doc::{Document, NodeId};
use splinx_geom::Rect;
use splinx_render::effects as fx;
use splinx_three::gltf::space::{self, Axes};
use splinx_three::gltf::{self, Gltf, Interpolation};

use super::{MemberMade, Placing, camera_depth};

/// Samples between keys where a move turns or curves, per second.
const RATE: f64 = 30.0;
/// At most this many samples per member (a clip of an hour at 30 per second is cut short, with a warning).
const MAX_SAMPLES: usize = 20_000;

/// The sample times for node `i` in `clip`: its (and its parents') key times, every 1/30 s between where it turns or
/// curves, and just before each key of a STEP sampler (so the jump stays a jump).
fn times(g: &Gltf, i: usize, clip: &gltf::Animation) -> Vec<f64> {
    let keys = g.key_times(i, clip);
    let curved = g.curved(i, clip);
    let mut steps = false;
    let mut at = Some(i);
    let mut n = 0;
    while let Some(k) = at {
        steps |= clip.moves(k).any(|(_, s)| s.interpolation == Interpolation::Step);
        at = g.nodes.get(k).and_then(|n| n.parent);
        n += 1;
        if n > gltf::MAX_DEPTH {
            break;
        }
    }
    let mut out = vec![];
    for w in keys.windows(2) {
        let (a, b) = (w[0], w[1]);
        out.push(a);
        if curved {
            let n = (((b - a) * RATE).ceil() as usize).clamp(1, MAX_SAMPLES);
            out.extend((1..n).map(|k| a + (b - a) * k as f64 / n as f64));
        }
        if steps && b - a > 2e-3 {
            out.push(b - 1e-3);
        }
    }
    out.extend(keys.last());
    out.truncate(MAX_SAMPLES);
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

/// The samples of one number worth keeping (Ramer–Douglas–Peucker): the first, the last, and every one a straight line
/// between its kept neighbours misses by more than `tol`.
fn thin(t: &[f64], v: &[f64], tol: f64) -> Vec<usize> {
    let n = t.len().min(v.len());
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let span = (t[b] - t[a]).max(1e-12);
        let (mut worst, mut at) = (0.0, a);
        for k in a + 1..b {
            let line = v[a] + (v[b] - v[a]) * (t[k] - t[a]) / span;
            let e = (v[k] - line).abs();
            if e > worst {
                (worst, at) = (e, k);
            }
        }
        if worst > tol {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    (0..n).filter(|k| keep[*k]).collect()
}

/// Angles made continuous (each within 180° of the one before).
fn unwrap(v: &mut [f64]) {
    for k in 1..v.len() {
        v[k] = space::unwrap_angle(v[k], v[k - 1]);
    }
}

/// Write one number's samples as keys (thinned to within `tol`; nothing when it never leaves `rest`).
fn write(a: &mut Animation, id: NodeId, prop: Prop, t: &[f64], v: &[f64], (rest, tol): (f64, f64), hold: bool) -> usize {
    if v.iter().all(|x| (x - rest).abs() <= tol) {
        return 0;
    }
    let keep = if hold { (0..t.len().min(v.len())).collect() } else { thin(t, v, tol) };
    let ease = if hold { Ease::Hold } else { Ease::Linear };
    let track = a.track_mut(id, &prop);
    track.keys.clear();
    for k in &keep {
        let (Some(time), Some(val)) = (t.get(*k), v.get(*k)) else { continue };
        track.set(*time, AnimValue::Number(*val), Some(ease));
    }
    // a position's keys move along straight lines, as the file does (not a smooth path through them)
    if matches!(prop, Prop::X | Prop::Y) {
        for key in &mut track.keys {
            key.path = CORNER;
        }
    }
    keep.len()
}

/// Does every sampler moving node `i` (and its parents) hold its keys (STEP)?
fn all_steps(g: &Gltf, i: usize, clip: &gltf::Animation) -> bool {
    let mut any = false;
    let mut at = Some(i);
    let mut n = 0;
    while let Some(k) = at {
        for (_, s) in clip.moves(k) {
            if s.interpolation != Interpolation::Step {
                return false;
            }
            any = true;
        }
        at = g.nodes.get(k).and_then(|n| n.parent);
        n += 1;
        if n > gltf::MAX_DEPTH {
            break;
        }
    }
    any
}

/// Key clip `clip` onto the members (and, given `camera`: (its node, the scene, the scene's centre and size, the
/// artboard), onto the scene's camera) → a summary for the result.
pub(super) fn key(
    d: &mut Document,
    g: &Gltf,
    clip: &gltf::Animation,
    members: &[MemberMade],
    pl: &Placing,
    camera: Option<(usize, NodeId, [f64; 3], f64, Rect)>,
) -> Value {
    let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
    let mut keys = 0;
    let mut moved = 0;
    for m in members.iter().filter(|m| m.posed && g.moved_by(m.node, clip)) {
        let t = times(g, m.node, clip);
        if t.is_empty() {
            continue;
        }
        let hold = all_steps(g, m.node, clip);
        let poses: Vec<super::Pose> = t.iter().map(|time| pl.pose(&g.world_at(m.node, Some(clip), *time))).collect();
        let col = |f: &dyn Fn(&super::Pose) -> f64| poses.iter().map(f).collect::<Vec<f64>>();
        let mut n = 0;
        n += write(a, m.id, Prop::X, &t, &col(&|p| p.page[0] - m.rest.page[0]), (0.0, 0.01), hold);
        n += write(a, m.id, Prop::Y, &t, &col(&|p| p.page[1] - m.rest.page[1]), (0.0, 0.01), hold);
        n += write(a, m.id, Prop::Z, &t, &col(&|p| p.z), (m.rest.z, 0.01), hold);
        for (k, name) in ["turnX", "turnY", "turnZ"].iter().enumerate() {
            let mut v = col(&|p| p.turn[k]);
            if let Some(first) = v.first_mut() {
                *first = space::unwrap_angle(*first, m.rest.turn[k]);
            }
            unwrap(&mut v);
            let prop = Prop::Effect { effect: fx::THREE_D_MODEL.into(), param: format!("/{name}") };
            n += write(a, m.id, prop, &t, &v, (m.rest.turn[k], 0.05), hold);
        }
        for (k, name) in ["scaleX", "scaleY", "scaleZ"].iter().enumerate() {
            let prop = Prop::Effect { effect: fx::THREE_D_MODEL.into(), param: format!("/{name}") };
            n += write(a, m.id, prop, &t, &col(&|p| p.scale[k]), (m.rest.scale[k], 1e-4), hold);
        }
        // a child turning under a parent scaled unevenly shears as it turns
        for (k, name) in super::SHEAR.iter().enumerate() {
            let prop = Prop::Effect { effect: fx::THREE_D_MODEL.into(), param: format!("/{name}") };
            n += write(a, m.id, prop, &t, &col(&|p| p.shear[k]), (m.rest.shear[k], 1e-4), hold);
        }
        if n > 0 {
            moved += 1;
            keys += n;
        }
    }
    // bending members: their morph weights and skin matrices, sampled where the clip has keys (every 1/30 s where a
    // joint turns), thinned like the rest
    for m in members {
        let Some(b) = m.deform else { continue };
        let skin = b.skin.and_then(|s| g.skins.get(s));
        let mut nodes = vec![m.node];
        nodes.extend(skin.map(|k| k.joints.clone()).unwrap_or_default());
        let mut t: Vec<f64> = vec![];
        for n in &nodes {
            t.extend(times(g, *n, clip));
        }
        // the weights' own keys (with every key of a cubic spline's in and out tangents, sampled between)
        if let Some(w) = clip.weights(m.node) {
            t.extend(w.times.iter().copied());
            if w.interpolation == Interpolation::CubicSpline {
                for p in w.times.windows(2) {
                    let n = (((p[1] - p[0]) * RATE).ceil() as usize).clamp(1, MAX_SAMPLES);
                    t.extend((1..n).map(|k| p[0] + (p[1] - p[0]) * k as f64 / n as f64));
                }
            }
        }
        t.sort_by(f64::total_cmp);
        t.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        t.truncate(MAX_SAMPLES);
        if t.is_empty() {
            continue;
        }
        // (a STEP key's jump is kept by the sample just before it)
        let hold = false;
        let mut n = 0;
        if b.targets > 0 {
            let rest = g.morph_weights(m.node, b.targets);
            let w: Vec<Vec<f64>> = t.iter().map(|time| g.morph_weights_at(m.node, b.targets, clip, *time)).collect();
            for (k, r) in rest.iter().enumerate() {
                let prop = Prop::Effect { effect: fx::THREE_D_MODEL.into(), param: format!("/deform/morph/{k}") };
                let v: Vec<f64> = w.iter().map(|x| x.get(k).copied().unwrap_or(0.0)).collect();
                n += write(a, m.id, prop, &t, &v, (*r, 1e-3), hold);
            }
        }
        if let Some(skin) = skin {
            let rest = g.skin_matrices(skin, None, 0.0);
            let mats: Vec<Vec<[f64; 12]>> = t.iter().map(|time| g.skin_matrices(skin, Some(clip), *time)).collect();
            for (j, r) in rest.iter().enumerate() {
                for (e, re) in r.iter().enumerate() {
                    let prop = Prop::Effect { effect: fx::THREE_D_MODEL.into(), param: format!("/deform/joints/{j}/{e}") };
                    let v: Vec<f64> = mats.iter().map(|x| x.get(j).map_or(0.0, |m| m[e])).collect();
                    n += write(a, m.id, prop, &t, &v, (*re, 1e-5), hold);
                }
            }
        }
        if n > 0 {
            moved += 1;
            keys += n;
        }
    }
    // the camera's move
    if let Some((ci, scene, centre, extent, _board)) = camera
        && g.moved_by(ci, clip)
        && let Some(node) = g.nodes.get(ci)
    {
        let depth = camera_depth(&node.world, centre, extent);
        let origin = [pl.origin[0], pl.origin[1], 0.0];
        let t = times(g, ci, clip);
        let hold = all_steps(g, ci, clip);
        let cams: Vec<space::StageCamera> =
            t.iter().map(|time| space::stage_camera(&g.world_at(ci, Some(clip), *time), pl.axes, pl.unit, origin, depth)).collect();
        let rest = space::stage_camera(&node.world, pl.axes, pl.unit, origin, depth);
        let turn_of = |c: &space::StageCamera, world: &space::M4| match pl.axes {
            Axes::Stage => c.turn,
            Axes::Page => {
                let (trs, _) = space::decompose(world);
                space::turn_of(&space::view_matrix(&space::quat_m3(trs.r), pl.axes))
            }
        };
        let turns: Vec<[f64; 3]> = t.iter().zip(&cams).map(|(time, c)| turn_of(c, &g.world_at(ci, Some(clip), *time))).collect();
        let rest_turn = turn_of(&rest, &node.world);
        let mut n = 0;
        for (k, name) in ["rotateX", "rotateY", "rotateZ"].iter().enumerate() {
            let mut v: Vec<f64> = turns.iter().map(|x| x[k]).collect();
            if let Some(first) = v.first_mut() {
                *first = space::unwrap_angle(*first, rest_turn[k]);
            }
            unwrap(&mut v);
            let prop = Prop::Effect { effect: fx::THREE_D_SCENE.into(), param: format!("/{name}") };
            n += write(a, scene, prop, &t, &v, (rest_turn[k], 0.05), hold);
        }
        for (k, name) in ["targetX", "targetY", "targetZ"].iter().enumerate() {
            let v: Vec<f64> = cams.iter().map(|c| c.target[k]).collect();
            let prop = Prop::Effect { effect: fx::THREE_D_SCENE.into(), param: format!("/{name}") };
            n += write(a, scene, prop, &t, &v, (rest.target[k], 0.01), hold);
        }
        keys += n;
    }
    let duration = clip.duration();
    a.duration = a.duration.max(duration);
    json!({"name": clip.name, "duration": duration, "keys": keys, "members": moved})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinning_keeps_corners_and_drops_straight_runs() {
        let t: Vec<f64> = (0..=10).map(f64::from).collect();
        let v: Vec<f64> = t.iter().map(|x| if *x <= 5.0 { *x } else { 10.0 - x }).collect();
        assert_eq!(thin(&t, &v, 0.01), vec![0, 5, 10]);
        let flat = vec![1.0; 11];
        assert_eq!(thin(&t, &flat, 0.01), vec![0, 10]);
    }

    #[test]
    fn angles_unwrap_to_stay_continuous() {
        let mut v = vec![170.0, -175.0, -160.0, 179.0];
        unwrap(&mut v);
        assert_eq!(v, vec![170.0, 185.0, 200.0, 179.0]);
    }
}
