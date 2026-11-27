//! Vector Field (`math.field`): a plane field x' = f(x, y, t) as a live effect on a group, drawn as its phase
//! portrait. The effect holds the field as text ([`splinx_math::field::Field`]) and the window; members of the group
//! with a **Vector Field Part** effect (`math.fieldPart {part, …}`) are drawn from it every frame:
//!
//! - `streamlines`: evenly spaced stream lines ([`splinx_math::stream`], Jobard–Lefer), the part of them whose speed
//!   falls in `band` of the effect's `bands` (by quantiles of the speeds on screen), so a few members coloured from
//!   slow to fast colour the lines by speed; `arrows`: arrowheads along them, `streaks`: short pieces running along
//!   them as `phase` grows;
//! - `quiver`: arrows on a grid, their lengths compressed (tanh) under the grid's spacing;
//! - `nullclineU`, `nullclineV`: the curves u = 0 and v = 0 (marching squares);
//! - `points` (`kind`: stable, unstable, saddle, centre): the fixed points, found by Newton's method and classified
//!   by the trace and determinant of the Jacobian; marks are filled when stable, open rings when not, a ring with a
//!   cross for a saddle, a ring with a dot for a centre;
//! - `eigen` (`sign`: pos, neg): short segments along each fixed point's real eigenvectors, by the sign of λ (the
//!   linearisation that `math.linearPlane` shows with the point's Jacobian);
//! - `separatrices`: each saddle's stable and unstable curves (`which`);
//! - `trajectory`: the path from `start` for `duration` time units, revealed by `draw` (0–1).
//!
//! Every number is keyable: the field's parameters, the window (`cx`, `cy`, `span`), `time` (t in the formula),
//! `phase` (streaks), `draw` (stream lines growing from their seeds) and a part's `draw`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use kurbo::{BezPath, Circle, Point, Rect, Shape};
use serde_json::{Value, json};
use splinx_geom::PathData;
use splinx_math::field::Field;
use splinx_math::ode::rk4_step;
use splinx_math::phase::{FixedPoint, Kind, fixed_points, nullclines, separatrices};
use splinx_math::stream::{Stream, StreamOptions, streamlines};

/// The effect's id.
pub const FIELD: &str = "math.field";
/// The part effect's id: what a member of a vector field group draws.
pub const FIELD_PART: &str = "math.fieldPart";

/// The effect's own settings: the field may not use them as parameter names.
pub const FIELD_KEYS: [&str; 13] =
    ["f", "cx", "cy", "span", "time", "spacing", "bands", "arrowGap", "arrowSize", "streak", "phase", "draw", "quiver"];

/// The most speed bands.
pub const MAX_BANDS: usize = 12;

/// Defaults (also the catalogue's).
pub fn field_defaults() -> Value {
    json!({
        "f": "[y, -sin(x) - damping*y]", "damping": 0.25,
        "cx": 0.0, "cy": 0.0, "span": 14.0, "time": 0.0,
        "spacing": 16.0, "bands": 5, "arrowGap": 110.0, "arrowSize": 5.0,
        "streak": 18.0, "phase": 0.0, "draw": 1.0, "quiver": 0
    })
}

/// The part effect's defaults.
pub fn field_part_defaults() -> Value {
    json!({"part": "fixed"})
}

/// The catalogue's documentation.
pub const FIELD_DOC: &str = "{f: text [u, v] (a plane field in x, y and t: numbers, + - * / ^, sqrt, exp, log, sin, cos, tan, sinh, cosh, tanh, asin, acos, atan, atan2(y, x), min, max, abs; name = … lines; any other name is a parameter, read from the effect's number of that name, keyable), cx, cy: the window's centre (0, 0), span: the window's width in data units (14; the height follows the box), time: t in the formula (0), spacing: pt between stream lines (16), bands: speed bands the stream lines are split into (5; members draw one each), arrowGap: pt between arrowheads along a line (110), arrowSize: pt (5), streak: pt, the length of a streak (18), phase: pt the streaks have run along their lines (key it, or the expression t * 60), draw: 0–1 (1; the stream lines grow from their seeds), quiver: arrows across the window for the quiver part (0: 20)} a plane vector field on a group, worked out once per frame: members with a Vector Field Part effect draw its stream lines (by speed band), arrowheads, streaks, quiver arrows, nullclines, fixed points classified by the Jacobian (filled stable, open unstable, crossed saddle, dotted centre), eigenvector segments, separatrices and trajectories; math.field makes one";

/// The part effect's documentation.
pub const FIELD_PART_DOC: &str = "{part: \"fixed\"|\"streamlines\"|\"arrows\"|\"streaks\"|\"quiver\"|\"nullclineU\"|\"nullclineV\"|\"points\"|\"eigen\"|\"separatrices\"|\"trajectory\" (fixed), band: 0…bands−1 (streamlines, arrows, streaks: which speed band, slow first; missing: all), kind: \"stable\"|\"unstable\"|\"saddle\"|\"centre\"|\"all\" (points: which marks; all), radius: pt (points: 3.2; eigen: the segments' half length 18), sign: \"pos\"|\"neg\" (eigen: eigenvectors with λ > 0 or < 0), which: \"stable\"|\"unstable\"|\"both\" (separatrices; both), start: [x, y] data (trajectory), duration: time units (trajectory: 20), dt: (trajectory: 0.02), draw: 0–1 (trajectory, separatrices, nullclines: how much is drawn; 1), dot: pt (trajectory: a dot of this radius at its head; 0)} what a member of a group with a Vector Field effect draws in the group's window, each frame; outside such a group it changes nothing";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// The field of the effect's parameters `p` (its parameters' values from `p`), or what is wrong.
pub fn field_of(p: &Value) -> Result<Field, String> {
    let src = p.get("f").and_then(Value::as_str).unwrap_or("[0, 0]");
    let mut f = Field::compile(src, 2).map_err(|e| format!("f: {e}"))?;
    if let Some(k) = f.param_names().iter().find(|k| FIELD_KEYS.contains(&k.as_str())) {
        return Err(format!("f: {k} is one of the effect's own settings; call the parameter something else"));
    }
    f.set_params(|k| p.get(k).and_then(Value::as_f64), |_| None);
    Ok(f)
}

/// The visible Vector Field Part parameters of `n`.
pub fn field_part_of(n: &splinx_doc::Node) -> Option<&Value> {
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == FIELD_PART).map(|e| &e.params)
}

/// A field's phase portrait in one window, worked out as members ask for its pieces.
pub struct Portrait {
    field: Field,
    time: f64,
    /// Data window [x0, y0, x1, y1], the box's centre, the window's centre, data units per pt.
    window: [f64; 4],
    fc: Point,
    dc: [f64; 2],
    k: f64,
    spacing: f64,
    bands: usize,
    draw: f64,
    arrow_gap: f64,
    arrow_size: f64,
    streak: f64,
    phase: f64,
    quiver: usize,
    lines: OnceLock<(Vec<Stream>, Vec<f64>)>,
    points: OnceLock<Vec<FixedPoint>>,
    nulls: OnceLock<[Vec<Vec<[f64; 2]>>; 2]>,
    seps: OnceLock<Vec<Vec<[f64; 2]>>>,
}

/// Portraits kept (by the effect's settings and box), so members and frames that ask again share one.
const KEEP: usize = 24;

fn kept() -> &'static Mutex<HashMap<u64, Arc<Portrait>>> {
    static K: OnceLock<Mutex<HashMap<u64, Arc<Portrait>>>> = OnceLock::new();
    K.get_or_init(|| Mutex::new(HashMap::new()))
}

impl Portrait {
    /// The portrait of merged effect parameters `p` over box `b` (None: a broken field or window).
    pub fn new(p: &Value, b: Rect) -> Option<Arc<Portrait>> {
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            p.to_string().hash(&mut h);
            [b.x0, b.y0, b.x1, b.y1].map(f64::to_bits).hash(&mut h);
            h.finish()
        };
        if let Ok(k) = kept().lock()
            && let Some(hit) = k.get(&key)
        {
            return Some(hit.clone());
        }
        let field = field_of(p).ok()?;
        let span = num(p, "span", 14.0);
        if !(span > 0.0 && span < 1e12 && b.width() > 1e-6 && b.height() > 1e-6 && b.height() / b.width() < 1e4 && b.width() / b.height() < 1e4) {
            return None;
        }
        let k = span / b.width();
        let dc = [num(p, "cx", 0.0), num(p, "cy", 0.0)];
        let (hw, hh) = (span / 2.0, b.height() * k / 2.0);
        let spacing = num(p, "spacing", 16.0).clamp(2.0, 1e4);
        let out = Arc::new(Portrait {
            field,
            time: num(p, "time", 0.0),
            window: [dc[0] - hw, dc[1] - hh, dc[0] + hw, dc[1] + hh],
            fc: b.center(),
            dc,
            k,
            spacing,
            bands: (num(p, "bands", 5.0).round() as usize).clamp(1, MAX_BANDS),
            draw: num(p, "draw", 1.0).clamp(0.0, 1.0),
            arrow_gap: num(p, "arrowGap", 110.0).clamp(0.0, 1e5),
            arrow_size: num(p, "arrowSize", 5.0).clamp(0.0, 1e3),
            streak: num(p, "streak", 18.0).clamp(0.0, 1e5),
            phase: num(p, "phase", 0.0),
            quiver: num(p, "quiver", 0.0).round().clamp(0.0, 200.0) as usize,
            lines: OnceLock::new(),
            points: OnceLock::new(),
            nulls: OnceLock::new(),
            seps: OnceLock::new(),
        });
        if let Ok(mut kp) = kept().lock() {
            if kp.len() >= KEEP {
                kp.clear();
            }
            kp.insert(key, out.clone());
        }
        Some(out)
    }

    fn eval(&self) -> impl FnMut([f64; 2]) -> [f64; 2] + '_ {
        let mut s = Vec::with_capacity(self.field.program().ops().len());
        move |q| {
            let v = self.field.at([q[0], q[1], 0.0], self.time, &mut s);
            [v[0], v[1]]
        }
    }

    /// Page point of data point `q`.
    pub fn page(&self, q: [f64; 2]) -> Point {
        Point::new(self.fc.x + (q[0] - self.dc[0]) / self.k, self.fc.y - (q[1] - self.dc[1]) / self.k)
    }

    /// The data window.
    pub fn window(&self) -> [f64; 4] {
        self.window
    }

    /// The stream lines and the speeds that split them into bands (bands − 1 thresholds).
    pub fn lines(&self) -> &(Vec<Stream>, Vec<f64>) {
        self.lines.get_or_init(|| {
            let o = StreamOptions::new(self.spacing * self.k);
            let lines = streamlines(&mut self.eval(), self.window, &o);
            let mut speeds: Vec<f64> = lines.iter().flat_map(|l| l.speed.iter().copied()).filter(|v| v.is_finite()).collect();
            speeds.sort_by(f64::total_cmp);
            let cuts = (1..self.bands)
                .map(|i| speeds.get(((speeds.len().saturating_sub(1)) as f64 * i as f64 / self.bands as f64) as usize).copied().unwrap_or(0.0))
                .collect();
            (lines, cuts)
        })
    }

    /// The fixed points in the window.
    pub fn points(&self) -> &[FixedPoint] {
        self.points.get_or_init(|| fixed_points(&mut self.eval(), self.window, 24))
    }

    /// The nullclines u = 0 and v = 0.
    pub fn nullclines(&self) -> &[Vec<Vec<[f64; 2]>>; 2] {
        self.nulls.get_or_init(|| nullclines(&mut self.eval(), self.window, 160))
    }

    /// Every saddle's branches, four each: stable, stable, unstable, unstable.
    pub fn separatrices(&self) -> &[Vec<[f64; 2]>] {
        self.seps.get_or_init(|| {
            let size = (self.window[2] - self.window[0]).max(self.window[3] - self.window[1]);
            let mut f = self.eval();
            self.points().iter().flat_map(|fp| separatrices(&mut f, fp, self.window, 40.0, size / 600.0)).collect()
        })
    }

    fn band_of(&self, speed: f64) -> usize {
        self.lines().1.iter().take_while(|c| speed > **c).count()
    }

    fn polyline(&self, out: &mut BezPath, pts: &[[f64; 2]]) {
        let mut first = true;
        for q in pts {
            let pt = self.page(*q);
            if !(pt.x.is_finite() && pt.y.is_finite()) {
                first = true;
                continue;
            }
            if first {
                out.move_to(pt);
                first = false;
            } else {
                out.line_to(pt);
            }
        }
    }

    /// The part of a stream line drawn at `draw`: from its seed outward both ways (the seed is the point the line
    /// was traced from, kept at the index where its two halves meet, about the middle by count).
    fn revealed(pts: &[[f64; 2]], draw: f64) -> std::ops::Range<usize> {
        if draw >= 1.0 {
            return 0..pts.len();
        }
        let mid = pts.len() / 2;
        let half = ((pts.len() as f64 / 2.0) * draw).ceil() as usize;
        mid.saturating_sub(half)..(mid + half + 1).min(pts.len())
    }

    /// The member's geometry: `path` replaced by its part's drawing (no part, or `fixed`: as it is).
    pub fn draw(&self, path: &PathData, part: Option<&Value>) -> PathData {
        let Some(q) = part else { return path.clone() };
        let what = q.get("part").and_then(Value::as_str).unwrap_or("fixed");
        let band = q.get("band").and_then(Value::as_f64).map(|b| b.round().max(0.0) as usize);
        let in_band = |b: usize| band.is_none_or(|w| w == b);
        let reveal = num(q, "draw", 1.0).clamp(0.0, 1.0);
        let mut out = BezPath::new();
        match what {
            "streamlines" => {
                for l in &self.lines().0 {
                    let r = Self::revealed(&l.pts, self.draw);
                    // runs of points in the band (sharing the boundary point with the next run)
                    let mut run: Vec<[f64; 2]> = vec![];
                    for i in r {
                        let b = self.band_of(l.speed[i]);
                        if in_band(b) {
                            if run.is_empty() && i > 0 {
                                run.push(l.pts[i - 1]);
                            }
                            run.push(l.pts[i]);
                        } else if !run.is_empty() {
                            run.push(l.pts[i]);
                            self.polyline(&mut out, &run);
                            run.clear();
                        }
                    }
                    if run.len() >= 2 {
                        self.polyline(&mut out, &run);
                    }
                }
            }
            "arrows" => {
                let gap = num(q, "gap", f64::NAN);
                let size = num(q, "size", f64::NAN);
                let (gap, size) = (if gap.is_finite() { gap } else { self.arrow_gap }, if size.is_finite() { size } else { self.arrow_size });
                self.arrows(&mut out, gap, size, &in_band);
            }
            "streaks" => self.streaks(&mut out, &in_band),
            "quiver" => self.quiver(&mut out),
            "nullclineU" | "nullclineV" => {
                let lines = &self.nullclines()[usize::from(what == "nullclineV")];
                for l in lines {
                    let n = ((l.len() as f64) * reveal).ceil() as usize;
                    self.polyline(&mut out, &l[..n.min(l.len())]);
                }
            }
            "points" => {
                let r = num(q, "radius", 3.2).clamp(0.1, 200.0);
                let kind = q.get("kind").and_then(Value::as_str).unwrap_or("all");
                for fp in self.points() {
                    let class = match (fp.kind, fp.stable) {
                        (Kind::Saddle, _) => "saddle",
                        (Kind::Centre, _) => "centre",
                        (_, Some(true)) => "stable",
                        _ => "unstable",
                    };
                    if kind != "all" && kind != class {
                        continue;
                    }
                    let c = self.page(fp.at);
                    out.extend(Circle::new(c, r).to_path(0.05));
                    match class {
                        "saddle" => {
                            let k = r * 0.5;
                            out.move_to((c.x - k, c.y - k));
                            out.line_to((c.x + k, c.y + k));
                            out.move_to((c.x - k, c.y + k));
                            out.line_to((c.x + k, c.y - k));
                        }
                        // a dot: a tiny ring, which the mark's stroke fills
                        "centre" => out.extend(Circle::new(c, r * 0.12).to_path(0.01)),
                        _ => {}
                    }
                }
            }
            "eigen" => {
                let half = num(q, "radius", 18.0).clamp(0.5, 1e4);
                let pos = q.get("sign").and_then(Value::as_str) != Some("neg");
                for fp in self.points() {
                    let c = self.page(fp.at);
                    for (l, v) in &fp.eigen.lines {
                        if (*l > 0.0) != pos || *l == 0.0 {
                            continue;
                        }
                        let n = v[0].hypot(v[1]);
                        if n <= 0.0 {
                            continue;
                        }
                        let (dx, dy) = (v[0] / n * half, -v[1] / n * half);
                        out.move_to((c.x - dx, c.y - dy));
                        out.line_to((c.x + dx, c.y + dy));
                    }
                }
            }
            "separatrices" => {
                let which = q.get("which").and_then(Value::as_str).unwrap_or("both");
                for (i, l) in self.separatrices().iter().enumerate() {
                    let stable = i % 4 < 2;
                    if (which == "stable" && !stable) || (which == "unstable" && stable) {
                        continue;
                    }
                    let n = ((l.len() as f64) * reveal).ceil() as usize;
                    self.polyline(&mut out, &l[..n.min(l.len())]);
                }
            }
            "trajectory" => {
                let start = q.get("start").and_then(Value::as_array).and_then(|a| Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?]));
                let Some(s0) = start.filter(|s| s[0].is_finite() && s[1].is_finite()) else { return PathData::default() };
                let duration = num(q, "duration", 20.0).clamp(0.0, 1e5);
                let dt = num(q, "dt", 0.02).clamp(1e-5, 10.0);
                let steps = ((duration * reveal / dt).round() as usize).min(200_000);
                let mut f = self.eval();
                let mut g = |x: [f64; 3], _t: f64| {
                    let v = f([x[0], x[1]]);
                    [v[0], v[1], 0.0]
                };
                let mut x = [s0[0], s0[1], 0.0];
                let mut pts = vec![s0];
                let size = (self.window[2] - self.window[0]).max(self.window[3] - self.window[1]);
                for i in 0..steps {
                    x = rk4_step(&mut g, x, self.time + i as f64 * dt, dt);
                    if !(x[0].is_finite() && x[1].is_finite()) || (x[0] - self.dc[0]).abs() > 50.0 * size || (x[1] - self.dc[1]).abs() > 50.0 * size {
                        break;
                    }
                    pts.push([x[0], x[1]]);
                }
                self.polyline(&mut out, &pts);
                let dot = num(q, "dot", 0.0);
                if dot > 0.0
                    && let Some(last) = pts.last()
                {
                    out.extend(Circle::new(self.page(*last), dot.min(200.0)).to_path(0.05));
                }
            }
            _ => return path.clone(),
        }
        PathData::from_bezpath(&out)
    }

    fn arrows(&self, out: &mut BezPath, gap: f64, size: f64, in_band: &dyn Fn(usize) -> bool) {
        if !(gap > 0.0 && size > 0.0) {
            return;
        }
        let gap = gap * self.k;
        for l in &self.lines().0 {
            let r = Self::revealed(&l.pts, self.draw);
            let (pts, speed) = (&l.pts[r.clone()], &l.speed[r]);
            // walk the line: an arrow every gap (the first half a gap in), banded by the speed where it sits
            let mut next = gap * 0.5;
            let mut run = 0.0;
            for i in 1..pts.len() {
                let (a, b) = (pts[i - 1], pts[i]);
                let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                if d <= 0.0 {
                    continue;
                }
                while run + d >= next {
                    let u = (next - run) / d;
                    next += gap;
                    if !in_band(self.band_of(if u < 0.5 { speed[i - 1] } else { speed[i] })) {
                        continue;
                    }
                    let tip = self.page([a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])]);
                    let (dx, dy) = ((b[0] - a[0]) / d, -(b[1] - a[1]) / d);
                    let back = Point::new(tip.x - dx * size, tip.y - dy * size);
                    let (nx, ny) = (-dy * size * 0.45, dx * size * 0.45);
                    let tip = Point::new(tip.x + dx * size * 0.5, tip.y + dy * size * 0.5);
                    out.move_to(tip);
                    out.line_to((back.x + nx, back.y + ny));
                    out.line_to((back.x - nx, back.y - ny));
                    out.close_path();
                }
                run += d;
            }
        }
    }

    fn streaks(&self, out: &mut BezPath, in_band: &dyn Fn(usize) -> bool) {
        let len = self.streak * self.k;
        let gap = self.arrow_gap.max(self.streak * 2.0) * self.k;
        if !(len > 0.0 && gap > 0.0) {
            return;
        }
        let phase = (self.phase * self.k).rem_euclid(gap);
        for l in &self.lines().0 {
            // cumulative lengths
            let mut cum = vec![0.0];
            for w in l.pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                cum.push(cum.last().copied().unwrap_or(0.0) + d);
            }
            let total = cum.last().copied().unwrap_or(0.0);
            let at = |s: f64| -> [f64; 2] {
                let i = cum.partition_point(|c| *c < s).clamp(1, l.pts.len() - 1);
                let (a, b) = (l.pts[i - 1], l.pts[i]);
                let seg = cum[i] - cum[i - 1];
                let u = if seg > 0.0 { ((s - cum[i - 1]) / seg).clamp(0.0, 1.0) } else { 0.0 };
                [a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])]
            };
            let mut s0 = phase - gap;
            while s0 < total {
                let (a, b) = (s0.max(0.0), (s0 + len).min(total));
                if b > a {
                    let i_mid = cum.partition_point(|c| *c < (a + b) / 2.0).min(l.speed.len() - 1);
                    if in_band(self.band_of(l.speed[i_mid])) {
                        let mut pts = vec![at(a)];
                        for (i, c) in cum.iter().enumerate() {
                            if *c > a && *c < b {
                                pts.push(l.pts[i]);
                            }
                        }
                        pts.push(at(b));
                        self.polyline(out, &pts);
                    }
                }
                s0 += gap;
            }
        }
    }

    fn quiver(&self, out: &mut BezPath) {
        let n = if self.quiver > 0 { self.quiver } else { 20 };
        let [x0, y0, x1, y1] = self.window;
        let step = (x1 - x0) / n as f64;
        let ny = ((y1 - y0) / step).floor().max(1.0) as usize;
        let mut f = self.eval();
        let mut vals = vec![];
        for j in 0..ny {
            for i in 0..n {
                let p = [x0 + (i as f64 + 0.5) * step, y0 + (y1 - y0) * (j as f64 + 0.5) / ny as f64];
                let v = f(p);
                if v[0].is_finite() && v[1].is_finite() {
                    vals.push((p, v));
                }
            }
        }
        // lengths compressed below the grid's spacing: tanh of the speed over its median
        let mut sp: Vec<f64> = vals.iter().map(|(_, v)| v[0].hypot(v[1])).collect();
        sp.sort_by(f64::total_cmp);
        let median = sp.get(sp.len() / 2).copied().unwrap_or(1.0).max(1e-12);
        let cap = 0.85 * step / self.k;
        for (p, v) in vals {
            let s = v[0].hypot(v[1]);
            if s <= 0.0 {
                continue;
            }
            let len = cap * (s / median).tanh();
            let c = self.page(p);
            let (dx, dy) = (v[0] / s * len * 0.5, -v[1] / s * len * 0.5);
            out.move_to((c.x - dx, c.y - dy));
            out.line_to((c.x + dx, c.y + dy));
        }
    }
}

/// One path drawn from a vector field (outside a group: its own part).
pub fn field(path: &PathData, b: Rect, p: &Value, part: Option<&Value>) -> PathData {
    Portrait::new(p, b).map_or_else(|| path.clone(), |pf| pf.draw(path, part))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(extra: Value) -> Value {
        let mut p = crate::merged_params(FIELD, &json!({}));
        if let (Value::Object(m), Value::Object(e)) = (&mut p, extra) {
            m.extend(e);
        }
        p
    }

    fn area(p: &PathData) -> usize {
        p.subpaths.len()
    }

    #[test]
    fn a_portrait_draws_every_part() {
        let b = Rect::new(0.0, 0.0, 480.0, 300.0);
        let pf = Portrait::new(&params(json!({})), b).unwrap();
        let stub = PathData::default();
        let part = |q: Value| pf.draw(&stub, Some(&q));
        // the bands split the stream lines between them: together as many pieces as or more than the lines
        let lines = pf.lines().0.len();
        assert!(lines > 20, "{lines}");
        let all = area(&part(json!({"part": "streamlines"})));
        assert_eq!(all, lines);
        let banded: usize = (0..5).map(|k| area(&part(json!({"part": "streamlines", "band": k})))).sum();
        assert!(banded >= lines);
        assert!((0..5).all(|k| area(&part(json!({"part": "streamlines", "band": k}))) > 0));
        assert!(area(&part(json!({"part": "arrows"}))) > 10);
        assert!(area(&part(json!({"part": "streaks"}))) > 10);
        assert!(area(&part(json!({"part": "quiver"}))) > 100);
        // the pendulum: five points in this window, three stable spirals and two saddles
        assert_eq!(pf.points().len(), 5);
        assert_eq!(area(&part(json!({"part": "points", "kind": "stable"}))), 3);
        assert_eq!(area(&part(json!({"part": "points", "kind": "saddle"}))), 2 * 3);
        assert_eq!(area(&part(json!({"part": "points", "kind": "centre"}))), 0);
        assert_eq!(area(&part(json!({"part": "eigen", "sign": "pos"}))), 2);
        assert_eq!(area(&part(json!({"part": "eigen", "sign": "neg"}))), 2);
        assert_eq!(area(&part(json!({"part": "separatrices"}))), 8);
        assert_eq!(area(&part(json!({"part": "separatrices", "which": "stable"}))), 4);
        assert!(area(&part(json!({"part": "nullclineU"}))) >= 1 && area(&part(json!({"part": "nullclineV"}))) >= 1);
        // a trajectory grows with draw, and stays in the picture's coordinates
        let len = |d: f64| part(json!({"part": "trajectory", "start": [0.5, 2.3], "draw": d})).to_bezpath().elements().len();
        assert!(len(0.2) < len(1.0));
        assert_eq!(len(0.0), 1);
        // fixed and unknown parts keep the path
        let sq = PathData::from_bezpath(&kurbo::Rect::new(1.0, 1.0, 2.0, 2.0).to_path(0.1));
        assert_eq!(pf.draw(&sq, Some(&json!({"part": "fixed"}))), sq);
        assert_eq!(pf.draw(&sq, None), sq);
        // the same settings give the same portrait
        assert_eq!(pf.lines().0, Portrait::new(&params(json!({})), b).unwrap().lines().0);
    }

    #[test]
    fn settings_change_the_picture() {
        let b = Rect::new(0.0, 0.0, 480.0, 300.0);
        let base = Portrait::new(&params(json!({})), b).unwrap();
        // no damping: the spirals are centres
        let undamped = Portrait::new(&params(json!({"damping": 0.0})), b).unwrap();
        assert_eq!(undamped.points().iter().filter(|p| p.kind == Kind::Centre).count(), 3);
        // wider spacing, fewer lines; drawing from the seeds shortens them
        let sparse = Portrait::new(&params(json!({"spacing": 32.0})), b).unwrap();
        assert!(sparse.lines().0.len() < base.lines().0.len());
        let half = Portrait::new(&params(json!({"draw": 0.3})), b).unwrap();
        let count = |pf: &Portrait| pf.draw(&PathData::default(), Some(&json!({"part": "streamlines"}))).to_bezpath().elements().len();
        assert!(count(&half) < count(&base) / 2);
        // streaks move with the phase
        let a = Portrait::new(&params(json!({"phase": 0.0})), b).unwrap();
        let c = Portrait::new(&params(json!({"phase": 37.0})), b).unwrap();
        let streaks = |pf: &Portrait| pf.draw(&PathData::default(), Some(&json!({"part": "streaks"})));
        assert_ne!(streaks(&a), streaks(&c));
        // a time-dependent field reads time
        let tf = |t: f64| Portrait::new(&params(json!({"f": "[1, sin(x - t)]", "time": t})), b).unwrap();
        assert_ne!(tf(0.0).lines().0, tf(1.0).lines().0);
        // broken input draws nothing instead of failing
        assert!(Portrait::new(&params(json!({"f": "[y"})), b).is_none());
        assert!(Portrait::new(&params(json!({"f": "[y, cx]"})), b).is_none());
        assert!(Portrait::new(&params(json!({"span": -1.0})), b).is_none());
        assert!(Portrait::new(&params(json!({})), Rect::new(0.0, 0.0, 0.0, 10.0)).is_none());
        let sq = PathData::from_bezpath(&kurbo::Rect::new(1.0, 1.0, 2.0, 2.0).to_path(0.1));
        assert_eq!(field(&sq, b, &params(json!({"f": "[y"})), Some(&json!({"part": "streamlines"}))), sq);
    }

    /// ms for a whole portrait (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_portrait() {
        let b = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        for (name, f, extra) in [
            ("pendulum", "[y, -sin(x) - damping*y]", json!({"span": 14.0})),
            (
                "dipole",
                "a1 = (x - d)^2 + y^2\na2 = (x + d)^2 + y^2\nr1 = a1*sqrt(a1)\nr2 = a2*sqrt(a2)\n[(x - d)/r1 - (x + d)/r2, y/r1 - y/r2]",
                json!({"d": 1.0, "span": 6.4}),
            ),
        ] {
            for spacing in [16.0, 10.0] {
                let mut e = extra.clone();
                e["f"] = json!(f);
                e["spacing"] = json!(spacing);
                let t = std::time::Instant::now();
                let n = 10;
                for k in 0..n {
                    e["time"] = json!(k);
                    let pf = Portrait::new(&params(e.clone()), b).unwrap();
                    for part in ["streamlines", "arrows", "nullclineU", "nullclineV", "points", "separatrices"] {
                        let _ = pf.draw(&PathData::default(), Some(&json!({"part": part})));
                    }
                }
                println!("{name:9} at 1920×1080, spacing {spacing} pt: {:.2} ms per portrait", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
            }
        }
    }
}
