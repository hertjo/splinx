//! Evenly spaced stream lines of a plane field (after Jobard and Lefer, 1997).
//!
//! A line is traced both ways from a seed along the field's direction (RK4 on the unit field, a fixed step in data
//! units) and stops where it comes closer than `sep · test` to a line already drawn (or to an earlier part of
//! itself), leaves the window, or reaches a point where the field vanishes. New seeds are taken `sep` to either side
//! of the lines already drawn, a line at a time in the order they were made, so the picture fills outward from the
//! first line with lines `sep` apart; where that runs out (a region cut off by a source or a separatrix), seeds on a
//! grid of spacing `sep` fill the rest. Lines shorter than `min_len` are dropped.
//!
//! Everything is deterministic: the same field and settings give the same lines, point for point.

/// Settings of [`streamlines`], in data units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreamOptions {
    /// Distance between neighbouring lines.
    pub sep: f64,
    /// A line stops `sep · test` from another (0.5 in the paper).
    pub test: f64,
    /// Step along a line (default sep / 5).
    pub step: f64,
    /// Lines shorter than this are dropped (default 2 sep).
    pub min_len: f64,
    /// The most points per line, both ways together.
    pub max_points: usize,
    /// The most lines.
    pub max_lines: usize,
}

impl StreamOptions {
    /// The usual settings for lines `sep` apart.
    pub fn new(sep: f64) -> StreamOptions {
        StreamOptions { sep, test: 0.5, step: sep / 5.0, min_len: 2.0 * sep, max_points: 4000, max_lines: 4000 }
    }
}

/// A stream line: its points in the field's direction and the field's speed |f| at each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stream {
    pub pts: Vec<[f64; 2]>,
    pub speed: Vec<f64>,
}

impl Stream {
    /// Its length.
    pub fn length(&self) -> f64 {
        self.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
    }
}

/// The most cells of the spacing grid (beyond, the spacing is widened).
const MAX_CELLS: usize = 250_000;

struct Grid {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    /// Per cell: (line, order along it, x, y).
    cells: Vec<Vec<(u32, i32, f64, f64)>>,
}

impl Grid {
    fn index(&self, x: f64, y: f64) -> Option<usize> {
        let i = ((x - self.x0) / self.cell).floor();
        let j = ((y - self.y0) / self.cell).floor();
        if i < 0.0 || j < 0.0 || i >= self.nx as f64 || j >= self.ny as f64 {
            return None;
        }
        Some(j as usize * self.nx + i as usize)
    }

    fn add(&mut self, line: u32, order: i32, p: [f64; 2]) -> Option<usize> {
        let k = self.index(p[0], p[1])?;
        self.cells.get_mut(k)?.push((line, order, p[0], p[1]));
        Some(k)
    }

    /// Is every point within `d` of p either on `line` within `skip` steps of `order`, or absent?
    fn clear(&self, p: [f64; 2], d: f64, own: Option<(u32, i32, i32)>) -> bool {
        let (ci, cj) = (((p[0] - self.x0) / self.cell).floor() as i64, ((p[1] - self.y0) / self.cell).floor() as i64);
        let reach = (d / self.cell).ceil() as i64;
        let d2 = d * d;
        for j in cj - reach..=cj + reach {
            if j < 0 || j >= self.ny as i64 {
                continue;
            }
            for i in ci - reach..=ci + reach {
                if i < 0 || i >= self.nx as i64 {
                    continue;
                }
                let Some(cell) = self.cells.get(j as usize * self.nx + i as usize) else { continue };
                for &(l, o, x, y) in cell {
                    if let Some((line, order, skip)) = own
                        && l == line
                        && (o - order).abs() <= skip
                    {
                        continue;
                    }
                    if (x - p[0]).powi(2) + (y - p[1]).powi(2) < d2 {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// Evenly spaced stream lines of `f` (a point to the field there) over `window` = [x0, y0, x1, y1].
pub fn streamlines(f: &mut impl FnMut([f64; 2]) -> [f64; 2], window: [f64; 4], o: &StreamOptions) -> Vec<Stream> {
    let [x0, y0, x1, y1] = window;
    let (w, h) = (x1 - x0, y1 - y0);
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() && o.sep > 0.0 && o.sep.is_finite()) {
        return vec![];
    }
    // the grid's cells are sep wide (at most MAX_CELLS of them)
    let mut sep = o.sep;
    if (w / sep) * (h / sep) > MAX_CELLS as f64 {
        sep = (w * h / MAX_CELLS as f64).sqrt();
    }
    let scale = sep / o.sep;
    let step = (if o.step > 0.0 { o.step } else { o.sep / 5.0 }) * scale;
    let d_test = sep * o.test.clamp(0.05, 1.0);
    let min_len = o.min_len.max(0.0) * scale;
    let (nx, ny) = (((w / sep).ceil() as usize).max(1), ((h / sep).ceil() as usize).max(1));
    let mut grid = Grid { x0, y0, cell: sep, nx, ny, cells: vec![vec![]; nx * ny] };
    // a line's own points closer along it than this are its neighbours, not a loop closing
    let skip = ((3.0 * d_test / step).ceil() as i32).max(3);
    let tiny = |v: [f64; 2]| !(v[0].is_finite() && v[1].is_finite()) || v[0].hypot(v[1]) <= 1e-12;
    let dir = |p: [f64; 2], sign: f64, f: &mut dyn FnMut([f64; 2]) -> [f64; 2]| -> Option<[f64; 2]> {
        let v = f(p);
        if tiny(v) {
            return None;
        }
        let n = v[0].hypot(v[1]);
        Some([sign * v[0] / n, sign * v[1] / n])
    };
    let inside = |p: [f64; 2]| p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1;
    let mut lines: Vec<Stream> = vec![];
    let mut queue_at = 0usize;
    let mut grid_seed = 0usize;
    let line_cap = o.max_lines.max(1);
    let half_cap = (o.max_points / 2).max(2);
    loop {
        if lines.len() >= line_cap {
            break;
        }
        // the next seed: beside the lines already drawn, else on the grid
        let mut seed = None;
        while seed.is_none() && queue_at < lines.len() {
            let line = &lines[queue_at];
            let every = ((sep / step).round() as usize).max(1);
            'pts: for k in (0..line.pts.len()).step_by(every) {
                let p = line.pts[k];
                let q = line.pts[(k + 1).min(line.pts.len() - 1)];
                let r = if k + 1 < line.pts.len() {
                    [q[0] - p[0], q[1] - p[1]]
                } else {
                    [p[0] - line.pts[k.saturating_sub(1)][0], p[1] - line.pts[k.saturating_sub(1)][1]]
                };
                let n = r[0].hypot(r[1]);
                if n <= 0.0 {
                    continue;
                }
                for s in [1.0, -1.0] {
                    let c = [p[0] - s * r[1] / n * sep, p[1] + s * r[0] / n * sep];
                    if inside(c) && grid.clear(c, sep * 0.999, None) {
                        seed = Some(c);
                        break 'pts;
                    }
                }
            }
            if seed.is_none() {
                queue_at += 1;
            }
        }
        if seed.is_none() {
            while grid_seed < nx * ny {
                let (i, j) = (grid_seed % nx, grid_seed / nx);
                grid_seed += 1;
                let c = [x0 + (i as f64 + 0.5) * sep, y0 + (j as f64 + 0.5) * sep];
                if inside(c) && grid.clear(c, sep * 0.999, None) {
                    seed = Some(c);
                    break;
                }
            }
        }
        let Some(p0) = seed else { break };
        let id = lines.len() as u32;
        // trace both ways, adding points to the grid as they come (a loop closing on itself stops there)
        let mut touched = vec![];
        let mut halves: [Vec<([f64; 2], f64)>; 2] = [vec![], vec![]];
        let v0 = f(p0);
        if tiny(v0) {
            // a seed on a zero of the field: marked so it isn't tried again, and no line
            grid.add(id, 0, p0);
            lines.push(Stream::default());
            continue;
        }
        if let Some(k) = grid.add(id, 0, p0) {
            touched.push(k);
        }
        for (side, sign) in [(0usize, 1.0f64), (1, -1.0)] {
            let mut p = p0;
            let mut order = 0i32;
            for _ in 0..half_cap {
                // RK4 on the unit field
                let Some(k1) = dir(p, sign, f) else { break };
                let Some(k2) = dir([p[0] + 0.5 * step * k1[0], p[1] + 0.5 * step * k1[1]], sign, f) else { break };
                let Some(k3) = dir([p[0] + 0.5 * step * k2[0], p[1] + 0.5 * step * k2[1]], sign, f) else { break };
                let Some(k4) = dir([p[0] + step * k3[0], p[1] + step * k3[1]], sign, f) else { break };
                let q = [
                    p[0] + step / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]),
                    p[1] + step / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]),
                ];
                if !inside(q) {
                    break;
                }
                order += if sign > 0.0 { 1 } else { -1 };
                if !grid.clear(q, d_test, Some((id, order, skip))) {
                    break;
                }
                let v = f(q);
                if tiny(v) {
                    break;
                }
                if let Some(k) = grid.add(id, order, q) {
                    touched.push(k);
                }
                halves[side].push((q, v[0].hypot(v[1])));
                p = q;
            }
        }
        let mut s = Stream::default();
        for &(q, sp) in halves[1].iter().rev() {
            s.pts.push(q);
            s.speed.push(sp);
        }
        s.pts.push(p0);
        s.speed.push(v0[0].hypot(v0[1]));
        for &(q, sp) in &halves[0] {
            s.pts.push(q);
            s.speed.push(sp);
        }
        let keep = s.pts.len() >= 3 && s.length() >= min_len;
        if !keep {
            // leave the seed in the grid so it isn't tried again, but drop the rest
            touched.sort_unstable();
            touched.dedup();
            for k in touched {
                if let Some(c) = grid.cells.get_mut(k) {
                    c.retain(|e| e.0 != id || e.1 == 0);
                }
            }
            // the seed's mark belongs to no line
            lines.push(Stream::default());
            continue;
        }
        lines.push(s);
    }
    lines.retain(|l| !l.pts.is_empty());
    lines
}

/// Arrowheads along stream lines: every `gap` of length (the first `gap / 2` in), the point and the unit direction.
pub fn arrow_marks(line: &Stream, gap: f64) -> Vec<([f64; 2], [f64; 2])> {
    let mut out = vec![];
    if gap.is_nan() || gap <= 0.0 || line.pts.len() < 2 {
        return out;
    }
    let mut next = gap * 0.5;
    let mut run = 0.0;
    for w in line.pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        if d <= 0.0 {
            continue;
        }
        while run + d >= next {
            let u = (next - run) / d;
            out.push(([a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])], [(b[0] - a[0]) / d, (b[1] - a[1]) / d]));
            next += gap;
        }
        run += d;
    }
    out
}
