//! Shared boundaries for cutout (abutting) output.
//!
//! Fitting every colour region's outline on its own leaves hairline gaps and overlaps between
//! neighbours, because each side smooths and fits the common edge differently. Instead the pixel
//! boundaries of all regions form one planar graph on the pixel-corner grid: *junctions* are the
//! corners where three or more boundary edges meet (three or four regions, or a diagonal saddle),
//! and the boundary between two junctions is a *chain* separating exactly two regions (closed
//! chains have no junction at all, e.g. an island). Every chain is fitted once, from junction to
//! junction, and each region's outline is assembled from its chains — forwards on one side,
//! backwards on the other — so neighbouring shapes share exactly the same curves.

use std::collections::HashMap;

use splinx_geom::{CubicBez, PathData, SubPath};

use crate::cluster::NONE;
use crate::contour::trace_mask;
use crate::fit::{self, FitOptions};
use crate::par_map;

/// Pixel-corner vertex.
type V = (i32, i32);

/// Reassign 4-connected pieces of the owner map smaller than `speckle` pixels to the neighbouring
/// owner they share the longest edge with (a cutout must not leave them as holes). Smallest first.
pub(crate) fn absorb_small(owner: &mut [u32], w: usize, h: usize, speckle: usize) {
    if speckle <= 1 || owner.len() != w * h {
        return;
    }
    let mut comp = vec![u32::MAX; w * h];
    let mut small: Vec<Vec<usize>> = Vec::new();
    let mut stack = Vec::new();
    let mut pix = Vec::new();
    for s in 0..w * h {
        if owner[s] == NONE || comp[s] != u32::MAX {
            continue;
        }
        let o = owner[s];
        comp[s] = 0;
        stack.push(s);
        pix.clear();
        while let Some(i) = stack.pop() {
            pix.push(i);
            let (x, y) = (i % w, i / w);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
                if ok && owner[j] == o && comp[j] == u32::MAX {
                    comp[j] = 0;
                    stack.push(j);
                }
            }
        }
        if pix.len() < speckle {
            small.push(pix.clone());
        }
    }
    small.sort_by_key(Vec::len);
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for piece in small {
        let Some(&first) = piece.first() else { continue };
        let me = owner[first];
        counts.clear();
        for &i in &piece {
            let (x, y) = (i % w, i / w);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
                if ok && owner[j] != me && owner[j] != NONE {
                    *counts.entry(owner[j]).or_default() += 1;
                }
            }
        }
        // Most shared edges; ties to the lower layer index (deterministic).
        let Some((&to, _)) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) else { continue };
        for &i in &piece {
            owner[i] = to;
        }
    }
}

/// Junction flags per pixel corner (`(w + 1) × (h + 1)`): three or more boundary edges meet.
fn junctions(owner: &[u32], w: usize, h: usize) -> Vec<bool> {
    let lab = |x: isize, y: isize| -> u32 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            return NONE;
        }
        owner.get(y as usize * w + x as usize).copied().unwrap_or(NONE)
    };
    let mut out = vec![false; (w + 1) * (h + 1)];
    for y in 0..=h {
        for x in 0..=w {
            let (xi, yi) = (x as isize, y as isize);
            let (a, b, c, d) = (lab(xi - 1, yi - 1), lab(xi, yi - 1), lab(xi - 1, yi), lab(xi, yi));
            let deg = (a != b) as u8 + (c != d) as u8 + (a != c) as u8 + (b != d) as u8;
            out[y * (w + 1) + x] = deg >= 3;
        }
    }
    out
}

/// Every vertex of a loop given by its turn vertices (unit steps; the first is not repeated).
fn expand(turns: &[V]) -> Vec<V> {
    let n = turns.len();
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = (turns[i], turns[(i + 1) % n]);
        let (dx, dy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
        let steps = (b.0 - a.0).abs() + (b.1 - a.1).abs();
        for k in 0..steps {
            out.push((a.0 + dx * k, a.1 + dy * k));
        }
    }
    out
}

/// One piece of a region loop: a chain in canonical orientation and whether the loop runs it
/// backwards.
#[derive(Clone, Copy, Debug)]
struct Use {
    chain: usize,
    reversed: bool,
}

/// A chain in canonical orientation: the lexicographically smaller of its two directions (closed
/// chains start at their smallest vertex). Returns it and whether `v` runs the other way.
fn canonical(v: &[V], closed: bool) -> (Vec<V>, bool) {
    if closed {
        let n = v.len();
        let m = (0..n).min_by_key(|&i| v[i]).unwrap_or(0);
        let fwd: Vec<V> = (0..n).map(|k| v[(m + k) % n]).collect();
        let bwd: Vec<V> = (0..n).map(|k| v[(m + n - k) % n]).collect();
        if bwd < fwd { (bwd, true) } else { (fwd, false) }
    } else {
        let rev: Vec<V> = v.iter().rev().copied().collect();
        if rev.as_slice() < v { (rev, true) } else { (v.to_vec(), false) }
    }
}

/// A region's loops split into raw pieces (vertex lists, closed or junction to junction).
type RawLoop = Vec<(Vec<V>, bool)>;

/// Split a closed loop (all vertices) at the junctions.
fn split(full: Vec<V>, is_j: &[bool], vw: usize) -> RawLoop {
    let j = |p: V| p.0 >= 0 && p.1 >= 0 && is_j.get(p.1 as usize * vw + p.0 as usize).copied().unwrap_or(false);
    let n = full.len();
    let Some(start) = (0..n).find(|&i| j(full[i])) else { return vec![(full, true)] };
    let mut out = Vec::new();
    let mut cur = vec![full[start]];
    for k in 1..=n {
        let p = full[(start + k) % n];
        cur.push(p);
        if j(p) {
            out.push((std::mem::replace(&mut cur, vec![p]), false));
        }
    }
    out
}

/// Cutout shapes for `jobs` (layer indices of `owner`) with shared, gap-free boundaries. Returns per
/// job its shapes (one per connected piece) with their pixel counts.
pub(crate) fn trace_cutout(owner: &[u32], w: usize, h: usize, jobs: &[(usize, [u32; 4])], opts: &FitOptions) -> Vec<Vec<(PathData, usize)>> {
    if owner.len() != w * h {
        return vec![Vec::new(); jobs.len()];
    }
    let is_j = junctions(owner, w, h);
    let vw = w + 1;
    // 1. Each layer's loops as raw pieces (in parallel).
    let raw: Vec<Vec<(usize, Vec<RawLoop>)>> = par_map(jobs, |&(layer, [x0, y0, x1, y1])| {
        let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, (x1 as usize).min(w), (y1 as usize).min(h));
        if x1 <= x0 || y1 <= y0 {
            return Vec::new();
        }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let mut mask = vec![false; bw * bh];
        for y in 0..bh {
            let row = (y0 + y) * w + x0;
            let (Some(src), Some(dst)) = (owner.get(row..row + bw), mask.get_mut(y * bw..(y + 1) * bw)) else { continue };
            for (m, &o) in dst.iter_mut().zip(src) {
                *m = o as usize == layer;
            }
        }
        let off = |p: &V| (p.0 + x0 as i32, p.1 + y0 as i32);
        trace_mask(&mask, bw, bh)
            .into_iter()
            .map(|c| {
                let loops =
                    std::iter::once(&c.outer).chain(&c.holes).map(|l| split(expand(&l.pts.iter().map(off).collect::<Vec<_>>()), &is_j, vw)).collect();
                (c.pixels, loops)
            })
            .collect()
    });
    // 2. Unique chains.
    let mut table: HashMap<Vec<V>, usize> = HashMap::new();
    let mut chains: Vec<(Vec<V>, bool)> = Vec::new();
    let shapes: Vec<Vec<(usize, Vec<Vec<Use>>)>> = raw
        .into_iter()
        .map(|comps| {
            comps
                .into_iter()
                .map(|(pixels, loops)| {
                    let uses = loops
                        .into_iter()
                        .map(|pieces| {
                            pieces
                                .into_iter()
                                .map(|(v, closed)| {
                                    let (c, reversed) = canonical(&v, closed);
                                    let chain = *table.entry(c.clone()).or_insert_with(|| {
                                        chains.push((c, closed));
                                        chains.len() - 1
                                    });
                                    Use { chain, reversed }
                                })
                                .collect()
                        })
                        .collect();
                    (pixels, uses)
                })
                .collect()
        })
        .collect();
    drop(table);
    // 3. Fit every chain once.
    let fitted = par_map(&chains, |(v, closed)| fit::fit_chain(v, *closed, opts));
    // 4. Assemble.
    let snap = opts.snap_lines.then_some((opts.tol * 2.0).max(1.5));
    shapes
        .into_iter()
        .map(|comps| {
            comps
                .into_iter()
                .filter_map(|(pixels, loops)| {
                    let subs: Vec<SubPath> = loops.iter().filter_map(|uses| assemble(uses, &fitted, snap)).collect();
                    (!subs.is_empty()).then(|| (PathData::new(subs), pixels))
                })
                .collect()
        })
        .collect()
}

/// One region loop from its chains.
fn assemble(uses: &[Use], fitted: &[Vec<(CubicBez, bool)>], snap: Option<f64>) -> Option<SubPath> {
    let mut segs: Vec<(CubicBez, bool)> = Vec::new();
    for u in uses {
        let Some(f) = fitted.get(u.chain) else { continue };
        if u.reversed {
            let m = f.len();
            for k in (0..m).rev() {
                let (c, _) = f[k];
                // The reversed curve starts where the next forward curve starts; the last one at the
                // chain's end (a junction, or for a closed chain where its first curve starts).
                let corner = f.get(k + 1).or(f.first()).is_none_or(|x| x.1);
                segs.push((CubicBez::new(c.p3, c.p2, c.p1, c.p0), corner));
            }
        } else {
            segs.extend_from_slice(f);
        }
    }
    drop_collinear_joints(&mut segs);
    fit::subpath_from_curves(&segs, snap)
}

/// Remove anchors between two collinear straight segments (a junction on a straight edge of this
/// shape); the outline is unchanged.
fn drop_collinear_joints(segs: &mut Vec<(CubicBez, bool)>) {
    let is_line = |c: &CubicBez| c.p1 == c.p0 && c.p2 == c.p3;
    let mut i = 0;
    while segs.len() > 2 && i < segs.len() {
        let n = segs.len();
        let (a, b) = (segs[(i + n - 1) % n].0, segs[i].0);
        let (u, v) = (a.p3 - a.p0, b.p3 - b.p0);
        let cross = u.cross(v);
        if is_line(&a) && is_line(&b) && u.dot(v) > 0.0 && cross.abs() <= 1e-9 * u.hypot() * v.hypot() {
            let corner = segs[(i + n - 1) % n].1;
            segs[(i + n - 1) % n] = (CubicBez::new(a.p0, a.p0, b.p3, b.p3), corner);
            segs.remove(i);
        } else {
            i += 1;
        }
    }
}
