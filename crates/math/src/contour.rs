//! Marching squares: the curves where a function sampled on a grid crosses a level, joined into polylines.
//!
//! Each cell's corners are compared with the level; a crossing on an edge is placed by linear interpolation, the
//! two crossings of a cell joined by a segment (a cell with four crossings is resolved by the mean of its corners).
//! Segments sharing a crossing are joined into polylines, closed ones ending where they began. A cell with a corner
//! that is not a number is skipped.

use std::collections::HashMap;

/// The most grid points (beyond, None).
pub const MAX_POINTS: usize = 4_000_000;

/// The level curves `v = level` of values `v` on an `nx` × `ny` grid of points spanning `window` = [x0, y0, x1, y1]
/// (row by row, y increasing), as polylines in the window's units.
pub fn contours(v: &[f64], nx: usize, ny: usize, window: [f64; 4], level: f64) -> Vec<Vec<[f64; 2]>> {
    if nx < 2 || ny < 2 || nx.saturating_mul(ny) > MAX_POINTS || v.len() < nx * ny {
        return vec![];
    }
    let [x0, y0, x1, y1] = window;
    let (dx, dy) = ((x1 - x0) / (nx - 1) as f64, (y1 - y0) / (ny - 1) as f64);
    let at = |i: usize, j: usize| v[j * nx + i] - level;
    // an edge by its lower grid point and direction (0: along x, 1: along y)
    type Edge = (u32, u32, u8);
    let point = |e: Edge| -> [f64; 2] {
        let (i, j, d) = (e.0 as usize, e.1 as usize, e.2);
        let (a, b) = if d == 0 { (at(i, j), at(i + 1, j)) } else { (at(i, j), at(i, j + 1)) };
        let u = if a == b { 0.5 } else { (a / (a - b)).clamp(0.0, 1.0) };
        if d == 0 { [x0 + (i as f64 + u) * dx, y0 + j as f64 * dy] } else { [x0 + i as f64 * dx, y0 + (j as f64 + u) * dy] }
    };
    let mut segs: Vec<(Edge, Edge)> = vec![];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let c = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            if c.iter().any(|x| !x.is_finite()) {
                continue;
            }
            let (i32_, j32) = (i as u32, j as u32);
            // edges: bottom, right, top, left
            let edges: [Edge; 4] = [(i32_, j32, 0), (i32_ + 1, j32, 1), (i32_, j32 + 1, 0), (i32_, j32, 1)];
            let above = |k: usize| c[k] > 0.0;
            let crosses = |a: usize, b: usize| above(a) != above(b);
            let mut cut = vec![];
            for (k, (a, b)) in [(0usize, 1usize), (1, 2), (2, 3), (3, 0)].iter().enumerate() {
                if crosses(*a, *b) {
                    cut.push(edges[k]);
                }
            }
            match cut.len() {
                2 => segs.push((cut[0], cut[1])),
                4 => {
                    // a saddle cell: the mean decides which corners join
                    let mean = (c[0] + c[1] + c[2] + c[3]) / 4.0;
                    if (mean > 0.0) == above(0) {
                        segs.push((cut[0], cut[1]));
                        segs.push((cut[2], cut[3]));
                    } else {
                        segs.push((cut[0], cut[3]));
                        segs.push((cut[1], cut[2]));
                    }
                }
                _ => {}
            }
        }
    }
    // join segments that share an edge crossing
    let mut by_edge: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (k, (a, b)) in segs.iter().enumerate() {
        by_edge.entry(*a).or_default().push(k);
        by_edge.entry(*b).or_default().push(k);
    }
    let mut used = vec![false; segs.len()];
    let mut out = vec![];
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (a, b) = segs[start];
        let mut chain: std::collections::VecDeque<Edge> = [a, b].into_iter().collect();
        // grow both ends
        for front in [false, true] {
            while let Some(&end) = if front { chain.front() } else { chain.back() } {
                let next = by_edge.get(&end).and_then(|l| l.iter().copied().find(|&k| !used[k]));
                let Some(k) = next else { break };
                used[k] = true;
                let (p, q) = segs[k];
                let other = if p == end { q } else { p };
                if front {
                    chain.push_front(other);
                } else {
                    chain.push_back(other);
                }
            }
        }
        out.push(chain.into_iter().map(point).collect::<Vec<_>>());
    }
    // longest first, then by first point (a fixed order)
    out.sort_by(|a: &Vec<[f64; 2]>, b: &Vec<[f64; 2]>| b.len().cmp(&a.len()).then(a[0][0].total_cmp(&b[0][0])).then(a[0][1].total_cmp(&b[0][1])));
    out
}
