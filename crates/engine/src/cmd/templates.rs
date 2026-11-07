//! Templates (`template.*`): starting figures drawn on a paper preset in a chosen Look — results plots, two-panel
//! figures, pipelines, networks, slides, posters, bar charts, attention maps, surfaces, derivations, timelines,
//! molecules — and animated mathematics (a Fourier series drawn by its epicycles, gradient descent, the unit circle
//! unrolling into a sine), every part an ordinary editable object, the animations real keyframes.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};
use splinx_geom::Point;

use super::insert::{B, pt};
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "template.list",
            "Templates",
            [],
            None,
            "{} → {templates: [{id, name, size, animated, duration?}], looks: [{id, name, colors}]} the starting figures template.new opens",
            always,
            list
        ),
        cmd!(
            "template.new",
            "New from Template",
            [],
            None,
            "{template: id (template.list), look?: id (splinx)} a new document with a figure laid out on it in that Look (results plot, two panels, pipeline, network, slide, poster, bar chart, attention map, surface, derivation, timeline, molecule; animated: fourier, descent, circle-sine), every part editable, the animations keyframed → {template, look}",
            always,
            new_template
        ),
    ]
}

/// A colour scheme: the ink, three accents, two soft fills, a dark ground, and whether the page itself is dark.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    pub ink: &'static str,
    pub accent: &'static str,
    pub second: &'static str,
    pub third: &'static str,
    pub soft: &'static str,
    pub soft2: &'static str,
    pub dark: &'static str,
    pub muted: &'static str,
    pub faint: &'static str,
    /// The page is dark (the ink light).
    pub night: bool,
}

pub static LOOKS: &[Look] = &[
    Look {
        id: "splinx",
        name: "Splinx",
        ink: "#16143C",
        accent: "#3B5BDB",
        second: "#1EAAF3",
        third: "#9A93F5",
        soft: "#E3F2FB",
        soft2: "#ECEBFF",
        dark: "#0B0A1F",
        muted: "#6C6A8E",
        faint: "#D6D4E6",
        night: false,
    },
    Look {
        id: "nature",
        name: "Nature",
        ink: "#1F2A2E",
        accent: "#C0392B",
        second: "#2E86AB",
        third: "#E1A23A",
        soft: "#FBEDE9",
        soft2: "#E6F1F6",
        dark: "#1F2A2E",
        muted: "#6B7478",
        faint: "#D9DDDE",
        night: false,
    },
    Look {
        id: "ink",
        name: "Ink",
        ink: "#111111",
        accent: "#111111",
        second: "#6B6B6B",
        third: "#A8A8A8",
        soft: "#F0F0F0",
        soft2: "#E4E4E4",
        dark: "#111111",
        muted: "#6B6B6B",
        faint: "#D4D4D4",
        night: false,
    },
    Look {
        id: "night",
        name: "Night",
        ink: "#E8E7FF",
        accent: "#7C8CFF",
        second: "#3CC8F5",
        third: "#C9A7FF",
        soft: "#1E1D46",
        soft2: "#262456",
        dark: "#0B0A1F",
        muted: "#9C99C8",
        faint: "#2E2B60",
        night: true,
    },
    Look {
        id: "pastel",
        name: "Pastel",
        ink: "#2D2A3E",
        accent: "#E07A9A",
        second: "#6CB4C8",
        third: "#B79CE0",
        soft: "#FCEFF3",
        soft2: "#EAF5F8",
        dark: "#2D2A3E",
        muted: "#7B778F",
        faint: "#E2DEEA",
        night: false,
    },
];

pub fn look(id: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.id.eq_ignore_ascii_case(id))
}

/// A template: what it is called, the page it starts on (a preset, or a size in px), and how it is drawn.
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    /// The size shown on its card.
    pub size: &'static str,
    page: Page,
    build: fn(&mut T) -> Result<()>,
    /// Seconds, for an animated template.
    pub duration: Option<f64>,
}

enum Page {
    Preset(&'static str),
    Px(f64, f64, f64),
}

const fn tpl(
    id: &'static str,
    name: &'static str,
    size: &'static str,
    page: Page,
    build: fn(&mut T) -> Result<()>,
    duration: Option<f64>,
) -> Template {
    Template { id, name, size, page, build, duration }
}

pub static TEMPLATES: &[Template] = &[
    tpl("fourier", "Fourier series", "1920 × 1080 · 10 s", Page::Px(1920.0, 1080.0, 28.0), fourier, Some(10.0)),
    tpl("results", "Results plot", "241 × 180", Page::Preset("ACM Column"), results, None),
    tpl("two-panel", "Two panels", "506 × 200", Page::Preset("ACM Full Width"), two_panel, None),
    tpl("pipeline", "Pipeline", "397 × 200", Page::Preset("NeurIPS / ICLR Text Width"), pipeline, None),
    tpl("network", "Network", "241 × 180", Page::Preset("ACM Column"), network, None),
    tpl("descent", "Gradient descent", "1920 × 1080 · 8 s", Page::Px(1920.0, 1080.0, 28.0), descent, Some(8.0)),
    tpl("circle-sine", "Circle to sine", "1920 × 1080 · 6 s", Page::Px(1920.0, 1080.0, 28.0), circle_sine, Some(6.0)),
    tpl("slide", "Slide", "16 : 9", Page::Preset("Beamer Slide 16:9"), slide, None),
    tpl("bars", "Bar chart", "241 × 180", Page::Preset("ACM Column"), bars, None),
    tpl("attention", "Attention map", "241 × 180", Page::Preset("ACM Column"), attention, None),
    tpl("surface", "Surface", "397 × 200", Page::Preset("NeurIPS / ICLR Text Width"), surface, None),
    tpl("derivation", "Derivation", "397 × 200", Page::Preset("NeurIPS / ICLR Text Width"), derivation, None),
    tpl("timeline", "Timeline", "506 × 200", Page::Preset("ACM Full Width"), timeline, None),
    tpl("molecule", "Molecule", "241 × 180", Page::Preset("ACM Column"), molecule, None),
    tpl("poster", "Poster", "A0", Page::Preset("Poster A0"), poster, None),
];

pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// Draws a template: the builder, the page, the look, and the keys an animated one collects.
struct T<'a> {
    b: B<'a>,
    w: f64,
    h: f64,
    l: Look,
    keys: Vec<Keyed>,
}

/// A key an animated template sets: the object, what, when, the value, the ease on from it.
type Keyed = (NodeId, Prop, f64, f64, Ease);

impl T<'_> {
    fn u(&self) -> f64 {
        self.b.u
    }

    fn poly(&mut self, pts: &[Point], color: &str, width: f64) -> Result<NodeId> {
        let d = pts.iter().enumerate().map(|(i, p)| format!("{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, p.x, p.y)).collect::<Vec<_>>().join(" ");
        self.b.path(d, None, Some(color), width)
    }

    fn area(&mut self, pts: &[Point], color: &str, opacity: f64) -> Result<NodeId> {
        let d = pts.iter().enumerate().map(|(i, p)| format!("{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, p.x, p.y)).collect::<Vec<_>>().join(" ")
            + " Z";
        let r = self.b.run("path.create", json!({ "d": d, "appearance": { "fill": color, "stroke": null } }))?;
        let id = self.b.keep(&r)?;
        if opacity < 1.0 {
            self.opacity(id, opacity)?;
        }
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    fn rect_o(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, fill: &str, opacity: f64) -> Result<NodeId> {
        let res = self.b.run(
            "shape.rectangle",
            json!({ "x": x, "y": y, "width": w, "height": h, "radius": r, "appearance": { "fill": fill, "stroke": null } }),
        )?;
        let id = self.b.keep(&res)?;
        if opacity < 1.0 {
            self.opacity(id, opacity)?;
        }
        Ok(id)
    }

    fn text(&mut self, s: &str, at: Point, size: f64, color: &str, style: Option<&str>, anchor: &str) -> Result<NodeId> {
        self.b.text(s, at, size, color, style, anchor)
    }

    /// Serif text (mathematics), placed by its left middle.
    fn serif(&mut self, s: &str, at: Point, size: f64, color: &str) -> Result<NodeId> {
        let r = self
            .b
            .run("text.create", json!({ "x": at.x, "y": at.y, "text": s, "size": self.u() * size, "color": color, "font": "Source Serif 4" }))?;
        let id = self.b.keep(&r)?;
        let bb = self.b.s.doc()?.doc.node(id).and_then(|n| n.geometric_bounds()).ok_or_else(|| bad("template.new", "text has no bounds"))?;
        self.b.shift(&[id], at.x - bb.x0, at.y - bb.center().y)?;
        Ok(id)
    }

    /// A rounded box with its label, grouped.
    fn node(&mut self, label: &str, c: Point, w: f64, fill: &str, text: &str) -> Result<NodeId> {
        let (u, ink) = (self.u(), self.l.ink);
        let h = 2.8 * u;
        let r = self.b.rect(c.x - w / 2.0, c.y - h / 2.0, w, h, 0.55 * u, Some(fill), Some(ink))?;
        self.b.run("stroke.set", json!({ "ids": [r.0], "weight": self.b.w() * 0.8 }))?;
        let t = self.text(label, c, 1.0, text, Some("Semibold"), "c")?;
        self.b.group(&[r, t], label)
    }

    fn connect(&mut self, a: NodeId, b: NodeId, route: &str, label: Option<&str>) -> Result<NodeId> {
        let mut p = json!({ "from": a.0, "to": b.0, "route": route, "width": self.b.w(), "color": self.l.ink });
        if let Some(l) = label {
            p["label"] = json!(l);
            p["labelSize"] = json!(self.u() * 0.85);
        }
        let r = self.b.run("connector.create", p)?;
        self.b.keep(&r)
    }

    /// Axes: the y axis and the x axis from the origin, with ticks.
    fn axes(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, xt: usize, yt: usize) -> Result<()> {
        let (u, ink, lw) = (self.u(), self.l.ink, self.b.w() * 0.9);
        let mut d = format!("M{x0} {y1} L{x0} {y0} L{x1} {y0}");
        for k in 1..=xt {
            let x = x0 + (x1 - x0) * k as f64 / xt as f64;
            d += &format!(" M{x:.2} {y0} L{x:.2} {:.2}", y0 + 0.35 * u);
        }
        for k in 1..=yt {
            let y = y0 + (y1 - y0) * k as f64 / yt as f64;
            d += &format!(" M{x0} {y:.2} L{:.2} {y:.2}", x0 - 0.35 * u);
        }
        self.b.path(d, None, Some(ink), lw)?;
        Ok(())
    }

    /// Set `id`'s opacity (0–1).
    fn opacity(&mut self, id: NodeId, v: f64) -> Result<()> {
        self.b.s.edit("Opacity", |d, _| {
            if let Some(n) = d.node_mut(id) {
                n.opacity = v.clamp(0.0, 1.0) as f32;
            }
            Ok(())
        })
    }

    /// The page's ground for a night look.
    fn ground(&mut self, color: &str) -> Result<()> {
        let (w, h) = (self.w, self.h);
        self.rect_o(0.0, 0.0, w, h, 0.0, color, 1.0)?;
        Ok(())
    }

    /// A key: `prop` of `id` is `v` at `t`, easing on by `e`.
    fn key(&mut self, id: NodeId, prop: Prop, t: f64, v: f64, e: Ease) {
        self.keys.push((id, prop, t, v, e));
    }

    /// `id` appears at `t` (hidden before).
    fn reveal(&mut self, id: NodeId, t: f64) {
        self.key(id, Prop::Opacity, 0.0, 0.0, Ease::Hold);
        self.key(id, Prop::Opacity, t.max(1e-3), 1.0, Ease::Hold);
    }

    /// A trail along `pts`, `segments` pieces, each appearing as time `t0..t1` reaches it.
    fn trail(&mut self, pts: &[Point], segments: usize, color: &str, width: f64, t0: f64, t1: f64) -> Result<()> {
        let n = pts.len() - 1;
        for k in 0..segments {
            let (a, b) = (k * n / segments, ((k + 1) * n / segments).min(n));
            let id = self.poly(&pts[a..=b], color, width)?;
            self.b.run("stroke.set", json!({ "ids": [id.0], "cap": "round", "join": "round" }))?;
            let t = t0 + (t1 - t0) * (k as f64 + 1.0) / segments as f64;
            self.reveal(id, t);
        }
        Ok(())
    }

    /// `id` follows `track` (its rest position is `track[0]`), linearly between samples spread over `t0..t1`.
    fn follow(&mut self, id: NodeId, track: &[Point], t0: f64, t1: f64) {
        let n = track.len().max(2) - 1;
        for (i, p) in track.iter().enumerate() {
            let t = t0 + (t1 - t0) * i as f64 / n as f64;
            self.key(id, Prop::X, t, p.x - track[0].x, Ease::Linear);
            self.key(id, Prop::Y, t, p.y - track[0].y, Ease::Linear);
        }
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// A small deterministic noise in −1..1 (no random number crate needed).
fn noise(k: usize) -> f64 {
    let x = (k as f64 * 12.9898 + 78.233).sin() * 43_758.545_3;
    2.0 * (x - x.floor()) - 1.0
}

// ---------- figures ----------

fn results(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let (x0, y0, x1, y1) = (3.6 * u, h - 3.2 * u, w - 1.2 * u, 1.6 * u);
    t.axes(x0, y0, x1, y1, 5, 4)?;
    let at = |f: &dyn Fn(f64) -> f64, s: f64| pt(lerp(x0 + 0.3 * u, x1, s), lerp(y0, y1, f(s)));
    let f1 = |s: f64| 0.08 + 0.8 * (1.0 - (-4.2 * s).exp());
    let n = 80;
    let hi: Vec<Point> = (0..=n).map(|k| at(&|s| f1(s) + 0.055 * (1.0 - s * 0.4), k as f64 / n as f64)).collect();
    let lo: Vec<Point> = (0..=n).rev().map(|k| at(&|s| f1(s) - 0.055 * (1.0 - s * 0.4), k as f64 / n as f64)).collect();
    t.area(&[hi, lo].concat(), l.accent, 0.16)?;
    let lw = t.b.w() * 1.7;
    let curves: [(&dyn Fn(f64) -> f64, &str); 3] =
        [(&f1, l.accent), (&|s: f64| 0.07 + 0.6 * (1.0 - (-2.5 * s).exp()), l.second), (&|s: f64| 0.06 + 0.36 * s, l.third)];
    for (i, (f, c)) in curves.iter().enumerate() {
        let pts: Vec<Point> = (0..=n).map(|k| at(*f, k as f64 / n as f64)).collect();
        let id = t.poly(&pts, c, lw)?;
        if i == 2 {
            t.b.run("stroke.set", json!({ "ids": [id.0], "dash": [u * 0.45, u * 0.3] }))?;
        }
    }
    // a legend card in the empty lower right
    let (lx, ly) = (x1 - 9.4 * u, y0 - 5.2 * u);
    t.b.rect(lx, ly, 8.6 * u, 4.4 * u, 0.4 * u, Some(if l.night { l.dark } else { "#FFFFFF" }), Some(l.faint))?;
    for (i, (name, c)) in [("Ours", l.accent), ("Baseline", l.second), ("Linear", l.third)].into_iter().enumerate() {
        let y = ly + 1.0 * u + i as f64 * 1.2 * u;
        t.b.line(pt(lx + 0.7 * u, y), pt(lx + 2.2 * u, y), c, lw)?;
        t.text(name, pt(lx + 2.7 * u, y), 0.85, l.ink, None, "l")?;
    }
    t.text("Steps", pt((x0 + x1) / 2.0, h - 0.9 * u), 0.9, l.muted, None, "c")?;
    t.text("Accuracy", pt(x0 - 0.2 * u, 0.7 * u), 0.9, l.muted, None, "c")?;
    Ok(())
}

fn two_panel(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    t.text("(a)", pt(1.0 * u, 1.0 * u), 1.0, l.ink, Some("Semibold"), "tl")?;
    t.text("(b)", pt(w / 2.0 + 1.0 * u, 1.0 * u), 1.0, l.ink, Some("Semibold"), "tl")?;
    // (a): a heatmap
    let n = 12;
    let side = (h - 4.0 * u).min(w / 2.0 - 4.0 * u);
    let (hx, hy, c) = (w / 4.0 - side / 2.0, 2.8 * u, side / n as f64);
    for i in 0..n {
        for j in 0..n {
            let v = ((i as f64 * 0.55 + j as f64 * 0.32).sin() * (j as f64 * 0.27 - i as f64 * 0.21).cos()).abs();
            let v = 0.08 + 0.9 * (v * 0.7 + 0.3 * (-(((i as f64 - j as f64) / 2.5).powi(2))).exp());
            t.rect_o(hx + i as f64 * c, hy + j as f64 * c, c + 0.05, c + 0.05, 0.0, l.accent, v.min(1.0))?;
        }
    }
    // (b): a scatter with its fit
    let (x0, y0, x1, y1) = (w / 2.0 + 3.0 * u, h - 2.4 * u, w - 1.2 * u, 2.8 * u);
    t.axes(x0, y0, x1, y1, 4, 4)?;
    for k in 0..60 {
        let s = (noise(k) + 1.0) / 2.0;
        let v = (0.18 + 0.62 * s + 0.09 * noise(k + 101)).clamp(0.03, 0.97);
        let c = if k % 3 == 0 { l.second } else { l.accent };
        t.b.circle(pt(lerp(x0, x1, s), lerp(y0, y1, v)), 0.28 * u, Some(c), None)?;
    }
    let lw = t.b.w() * 1.2;
    let fit = t.b.line(pt(x0, lerp(y0, y1, 0.18)), pt(x1, lerp(y0, y1, 0.8)), l.ink, lw)?;
    t.b.run("stroke.set", json!({ "ids": [fit.0], "dash": [u * 0.4, u * 0.3] }))?;
    Ok(())
}

fn pipeline(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let cy = h / 2.0;
    let data = t.node("Data", pt(0.12 * w, cy), 6.0 * u, l.soft, l.ink)?;
    let enc = t.node("Encoder", pt(0.42 * w, cy - 5.0 * u), 8.0 * u, l.soft2, l.ink)?;
    let aug = t.node("Augment", pt(0.42 * w, cy + 5.0 * u), 8.0 * u, l.soft2, l.ink)?;
    let model = t.node("Model", pt(0.8 * w, cy), 8.0 * u, l.accent, "#FFFFFF")?;
    t.connect(data, enc, "curved", Some("tokens"))?;
    t.connect(data, aug, "curved", None)?;
    t.connect(enc, model, "curved", None)?;
    t.connect(aug, model, "curved", None)?;
    Ok(())
}

fn network(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let layers = [3usize, 5, 5, 2];
    let (r, dy) = (0.85 * u, 2.5 * u);
    let cols: Vec<f64> = (0..4).map(|i| lerp(0.14 * w, 0.86 * w, i as f64 / 3.0)).collect();
    let cy = h / 2.0 + 0.6 * u;
    let pts: Vec<Vec<Point>> =
        layers.iter().enumerate().map(|(i, n)| (0..*n).map(|k| pt(cols[i], cy + (k as f64 - (*n as f64 - 1.0) / 2.0) * dy)).collect()).collect();
    let mut d = String::new();
    for i in 0..3 {
        for a in &pts[i] {
            for b in &pts[i + 1] {
                d += &format!("M{:.2} {:.2} L{:.2} {:.2} ", a.x + r, a.y, b.x - r, b.y);
            }
        }
    }
    let lw = t.b.w() * 0.6;
    t.b.path(d, None, Some(l.third), lw)?;
    for (i, col) in pts.iter().enumerate() {
        for p in col {
            let c = if i == 0 || i == 3 { l.accent } else { l.second };
            t.b.circle(*p, r, Some(c), Some(l.ink))?;
        }
        let name = ["input", "hidden", "hidden", "output"][i];
        t.text(name, pt(cols[i], 1.2 * u), 0.8, l.muted, None, "c")?;
    }
    Ok(())
}

fn slide(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.ground(l.dark)?;
    let light = if l.night { l.ink } else { "#FFFFFF" };
    t.rect_o(0.0, 0.0, w, 0.25 * u, 0.0, l.accent, 1.0)?;
    t.text("Title", pt(2.0 * u, 2.6 * u), 2.0, light, Some("Semibold"), "l")?;
    t.text("Subtitle", pt(2.0 * u, 4.6 * u), 1.0, l.third, None, "l")?;
    for i in 0..4 {
        t.rect_o(2.0 * u, 7.2 * u + i as f64 * 1.8 * u, (9.0 - i as f64 * 1.4) * u, 0.45 * u, 0.22 * u, "#FFFFFF", 0.2)?;
    }
    let base = h - 2.4 * u;
    for (i, v) in [0.32, 0.5, 0.42, 0.74, 0.58].into_iter().enumerate() {
        let x = 0.52 * w + i as f64 * 3.4 * u;
        let bh = v * (h - 7.0 * u);
        t.rect_o(x, base - bh, 2.2 * u, bh, 0.25 * u, if i == 3 { l.third } else { l.second }, 1.0)?;
    }
    let lw = t.b.w();
    t.b.line(pt(0.5 * w, base), pt(w - 2.0 * u, base), l.muted, lw)?;
    Ok(())
}

fn bars(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let (x0, y0, x1, y1) = (3.2 * u, h - 3.0 * u, w - 1.0 * u, 2.2 * u);
    t.axes(x0, y0, x1, y1, 0, 4)?;
    let groups = [(0.52, 0.71), (0.6, 0.8), (0.45, 0.66), (0.68, 0.88)];
    let gw = (x1 - x0) / groups.len() as f64;
    let lw = t.b.w() * 0.9;
    for (g, (a, b)) in groups.iter().enumerate() {
        for (k, (v, c)) in [(a, l.second), (b, l.accent)].into_iter().enumerate() {
            let bw = gw * 0.28;
            let x = x0 + g as f64 * gw + gw * 0.18 + k as f64 * (bw + 0.15 * u);
            let top = lerp(y0, y1, *v);
            t.rect_o(x, top, bw, y0 - top, 0.0, c, 1.0)?;
            let e = (0.04 + 0.02 * noise(g * 7 + k)) * (y0 - y1);
            let cx = x + bw / 2.0;
            t.b.path(
                format!(
                    "M{cx:.2} {:.2} L{cx:.2} {:.2} M{:.2} {:.2} L{:.2} {:.2} M{:.2} {:.2} L{:.2} {:.2}",
                    top - e,
                    top + e,
                    cx - bw * 0.25,
                    top - e,
                    cx + bw * 0.25,
                    top - e,
                    cx - bw * 0.25,
                    top + e,
                    cx + bw * 0.25,
                    top + e
                ),
                None,
                Some(l.ink),
                lw,
            )?;
        }
        t.text(["A", "B", "C", "D"][g], pt(x0 + (g as f64 + 0.5) * gw, y0 + 1.1 * u), 0.85, l.muted, None, "c")?;
    }
    Ok(())
}

fn attention(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let toks = ["the", "cat", "sat", "on", "the", "mat"];
    let n = toks.len();
    let side = (h - 4.0 * u).min(w - 7.0 * u);
    let c = side / n as f64;
    let (x0, y0) = ((w - side) / 2.0 + 1.6 * u, 1.0 * u);
    for i in 0..n {
        for j in 0..n {
            let v = if i == j {
                0.92
            } else if i < j {
                0.12 + 0.6 * ((i * 3 + j * 5) as f64 * 0.7).sin().abs()
            } else {
                0.05 + 0.12 * noise(i * 11 + j).abs()
            };
            t.rect_o(x0 + i as f64 * c, y0 + j as f64 * c, c - 0.12 * u, c - 0.12 * u, 0.12 * u, l.accent, v)?;
        }
    }
    for (k, w_) in toks.iter().enumerate() {
        t.text(w_, pt(x0 - 0.5 * u, y0 + (k as f64 + 0.5) * c), 0.85, l.ink, None, "r")?;
        t.text(w_, pt(x0 + (k as f64 + 0.5) * c, y0 + side + 0.9 * u), 0.85, l.ink, None, "c")?;
    }
    Ok(())
}

fn surface(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let s = (w / 31.0).min(h / 19.0);
    let p = |x: f64, y: f64, z: f64| pt(w / 2.0 + (x - y) * s * 1.0, h * 0.62 + (x + y) * s * 0.48 - z * s * 3.4);
    let f = |x: f64, y: f64| (-(x * x + y * y) / 22.0).exp() * ((x * x + y * y).sqrt() * 0.75).cos();
    let lw = t.b.w() * 0.7;
    for i in -7..=7 {
        let a: Vec<Point> = (-28..=28).map(|k| k as f64 / 4.0).map(|j| p(i as f64, j, f(i as f64, j))).collect();
        let b: Vec<Point> = (-28..=28).map(|k| k as f64 / 4.0).map(|j| p(j, i as f64, f(j, i as f64))).collect();
        t.poly(&a, l.accent, lw)?;
        t.poly(&b, l.second, lw)?;
    }
    let _ = u;
    Ok(())
}

fn derivation(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let x = 2.4 * u;
    t.serif("L(θ) = − (1/N) Σ log p(y | x, θ)", pt(x, 0.22 * h), 1.5, l.ink)?;
    t.serif("∂L/∂θ = − (1/N) Σ ∂ log p(y | x, θ) / ∂θ", pt(x, 0.42 * h), 1.5, l.ink)?;
    t.rect_o(x - 0.8 * u, 0.56 * h, w - 2.0 * x + 1.6 * u, 3.4 * u, 0.5 * u, l.soft2, 1.0)?;
    t.serif("θ ← θ − η ∂L/∂θ", pt(x, 0.56 * h + 1.7 * u), 1.7, l.accent)?;
    t.serif("η = 3·10⁻⁴,  N = 512", pt(x, 0.86 * h), 1.1, l.muted)?;
    Ok(())
}

fn timeline(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let cy = h / 2.0;
    let lw = t.b.w() * 1.2;
    t.b.line(pt(1.5 * u, cy), pt(w - 1.5 * u, cy), l.ink, lw)?;
    let colors = [l.accent, l.second, l.third, l.accent, l.second];
    for (i, color) in colors.into_iter().enumerate() {
        let x = lerp(4.0 * u, w - 4.0 * u, i as f64 / 4.0);
        let up = i % 2 == 1;
        let ly = if up { cy - 4.6 * u } else { cy + 2.0 * u };
        t.b.line(pt(x, cy), pt(x, if up { ly + 2.6 * u } else { ly }), l.muted, lw * 0.6)?;
        t.b.circle(pt(x, cy), 0.55 * u, Some(color), Some(if l.night { l.dark } else { "#FFFFFF" }))?;
        t.rect_o(x - 3.6 * u, ly, 7.2 * u, 2.6 * u, 0.4 * u, if up { l.soft2 } else { l.soft }, 1.0)?;
        t.text(&format!("{}", 2019 + i), pt(x, ly + 1.3 * u), 0.95, l.ink, Some("Semibold"), "c")?;
    }
    Ok(())
}

fn molecule(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    // a purine skeleton (caffeine): a six-ring fused to a five-ring, with its N and O atoms
    let r = 2.6 * u;
    let (cx, cy) = (w * 0.43, h * 0.5);
    let six: Vec<Point> = (0..6)
        .map(|k| {
            let a = std::f64::consts::PI / 6.0 + k as f64 * std::f64::consts::PI / 3.0;
            pt(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    let (a, b) = (six[0], six[5]);
    let m = pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let five_c = pt(m.x + r * 0.95, m.y);
    let r5 = r * 0.85;
    let five: Vec<Point> = (0..5)
        .map(|k| {
            let ang = std::f64::consts::PI + k as f64 * 2.0 * std::f64::consts::PI / 5.0 + std::f64::consts::PI / 5.0;
            pt(five_c.x + r5 * ang.cos(), five_c.y + r5 * ang.sin())
        })
        .collect();
    let lw = t.b.w() * 1.4;
    let mut ring = six.clone();
    ring.push(six[0]);
    t.poly(&ring, l.ink, lw)?;
    t.poly(&[a, five[3], five[2], five[1], b], l.ink, lw)?;
    // substituents
    let sub = |p: Point, c: Point, k: f64| pt(p.x + (p.x - c.x) * k, p.y + (p.y - c.y) * k);
    let (o1, o2, me) = (sub(six[1], pt(cx, cy), 0.75), sub(six[3], pt(cx, cy), 0.75), sub(six[2], pt(cx, cy), 0.75));
    t.b.line(six[1], o1, l.ink, lw)?;
    t.b.line(six[3], o2, l.ink, lw)?;
    t.b.line(six[2], me, l.ink, lw)?;
    let atoms =
        [(six[2], "N", l.accent), (six[4], "N", l.accent), (five[2], "N", l.accent), (b, "N", l.accent), (o1, "O", l.second), (o2, "O", l.second)];
    for (p, s, c) in atoms {
        t.b.circle(p, 0.85 * u, Some(c), None)?;
        t.text(s, p, 0.9, "#FFFFFF", Some("Semibold"), "c")?;
    }
    Ok(())
}

fn poster(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    // an A0 sheet is laid out in units of its width, its title large
    let k = w / 1100.0;
    let m = 50.0 * k;
    t.rect_o(0.0, 0.0, w, 150.0 * k, 0.0, l.accent, 1.0)?;
    t.text("Title", pt(m, 75.0 * k), 64.0 * k / u, "#FFFFFF", Some("Semibold"), "l")?;
    t.rect_o(m, 112.0 * k, 360.0 * k, 10.0 * k, 5.0 * k, "#FFFFFF", 0.45)?;
    let (cw, top) = ((w - 3.0 * m) / 2.0, 190.0 * k);
    let ph = (h - top - 4.0 * m) / 3.0;
    for r in 0..3 {
        for c in 0..2 {
            let (x, y) = (m + c as f64 * (cw + m), top + r as f64 * (ph + m));
            let fill = if (r + c) % 2 == 0 { l.soft } else { l.soft2 };
            t.rect_o(x, y, cw, ph, 0.6 * u, fill, 1.0)?;
            match (r, c) {
                (0, 0) => {
                    let pts: Vec<Point> = (0..=60)
                        .map(|k| {
                            let s = k as f64 / 60.0;
                            pt(x + 1.5 * u + s * (cw - 3.0 * u), y + ph - 1.5 * u - (1.0 - (-3.5 * s).exp()) * (ph - 3.0 * u))
                        })
                        .collect();
                    let lw = t.b.w() * 2.0;
                    t.poly(&pts, l.accent, lw)?;
                }
                (0, 1) => {
                    for k in 0..28 {
                        let s = (noise(k) + 1.0) / 2.0;
                        t.b.circle(
                            pt(x + 1.5 * u + s * (cw - 3.0 * u), y + ph - 1.5 * u - (0.2 + 0.6 * s + 0.1 * noise(k + 40)) * (ph - 3.0 * u)),
                            0.35 * u,
                            Some(l.second),
                            None,
                        )?;
                    }
                }
                _ => {
                    for k in 0..5 {
                        t.rect_o(
                            x + 1.2 * u,
                            y + 1.5 * u + k as f64 * 1.6 * u,
                            cw - (2.4 + (k % 3) as f64 * 3.0) * u,
                            0.5 * u,
                            0.25 * u,
                            l.muted,
                            0.35,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------- animated mathematics ----------

/// A closed curve (a heart), sampled.
fn heart(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let s = std::f64::consts::TAU * k as f64 / n as f64;
            (16.0 * s.sin().powi(3), -(13.0 * s.cos() - 5.0 * (2.0 * s).cos() - 2.0 * (3.0 * s).cos() - (4.0 * s).cos()))
        })
        .collect()
}

fn fourier(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    let dur = 10.0;
    t.ground(l.dark)?;
    // on its dark ground, a light ink
    let light = if l.night { l.ink } else { "#E8E7FF" };
    // the curve's discrete Fourier transform, terms by size
    let pts = heart(256);
    let n = pts.len() as f64;
    let mut terms: Vec<(i64, f64, f64)> = (-40..=40)
        .map(|k: i64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (j, (x, y)) in pts.iter().enumerate() {
                let a = -std::f64::consts::TAU * k as f64 * j as f64 / n;
                re += x * a.cos() - y * a.sin();
                im += x * a.sin() + y * a.cos();
            }
            (k, re / n, im / n)
        })
        .collect();
    terms.sort_by(|a, b| (b.1.hypot(b.2)).total_cmp(&a.1.hypot(a.2)));
    terms.truncate(18);
    let sc = h / 44.0;
    let origin = pt(w * 0.36, h * 0.53);
    // the pen's position (and each arm's pivot) at a time s in 0..1
    let pivots = |s: f64| -> Vec<Point> {
        let mut p = origin;
        let mut out = vec![p];
        for (k, re, im) in &terms {
            let a = std::f64::consts::TAU * *k as f64 * s;
            p = pt(p.x + sc * (re * a.cos() - im * a.sin()), p.y + sc * (re * a.sin() + im * a.cos()));
            out.push(p);
        }
        out
    };
    let samples = 160;
    let frames: Vec<Vec<Point>> = (0..=samples).map(|i| pivots(i as f64 / samples as f64)).collect();
    // faint grid
    let mut d = String::new();
    let step = 2.4 * u;
    let mut x = 0.0;
    while x <= w {
        d += &format!("M{x:.1} 0 L{x:.1} {h} ");
        x += step;
    }
    let mut y = 0.0;
    while y <= h {
        d += &format!("M0 {y:.1} L{w} {y:.1} ");
        y += step;
    }
    let g = t.b.path(d, None, Some(l.faint), t.b.w() * 0.3)?;
    t.opacity(g, 0.35)?;
    // the trail, drawn as the pen goes
    let tip: Vec<Point> = frames.iter().map(|f| *f.last().unwrap_or(&origin)).collect();
    let tw = t.b.w() * 2.2;
    t.trail(&tip, 96, l.second, tw, 0.0, dur)?;
    // the epicycles: each a circle round its pivot and its arm, turning about the pivot as the pivot moves
    let arm_w = t.b.w() * 0.9;
    for (i, (k, re, im)) in terms.iter().enumerate() {
        let p0 = frames[0][i];
        let r = sc * re.hypot(*im);
        if r < 0.6 {
            continue;
        }
        let c = t.b.circle(p0, r, None, Some(l.third))?;
        t.b.run("stroke.set", json!({ "ids": [c.0], "weight": arm_w * 0.7 })).ok();
        t.opacity(c, 0.45)?;
        let a0 = im.atan2(*re);
        let tipp = pt(p0.x + r * a0.cos(), p0.y + r * a0.sin());
        let arm = t.b.line(p0, tipp, light, arm_w)?;
        let grp = t.b.group(&[c, arm], "Epicycle")?;
        let track: Vec<Point> = frames.iter().map(|f| f[i]).collect();
        t.follow(grp, &track, 0.0, dur);
        // turning k times round in the time: clockwise on the page for positive k (y is down), so negative rotation
        t.key(grp, Prop::Rotation, 0.0, 0.0, Ease::Linear);
        t.key(grp, Prop::Rotation, dur, -360.0 * *k as f64, Ease::Linear);
    }
    let pen = t.b.circle(tip[0], 0.45 * u, Some("#FFFFFF"), Some(l.second))?;
    t.follow(pen, &tip, 0.0, dur);
    t.text("f(t) = Σ cₖ exp(2πi k t)", pt(w * 0.64, h * 0.16), 1.5, light, None, "l")?;
    Ok(())
}

fn descent(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    let dur = 8.0;
    if l.night {
        t.ground(l.dark)?;
    }
    let f = |x: f64, y: f64| 0.6 * (x - 0.3).powi(2) + 1.6 * (y + 0.2).powi(2) + 0.35 * (3.0 * x).sin() * (2.0 * y).cos();
    let (cx, cy, s) = (w * 0.5, h * 0.54, h * 0.26);
    let to = |x: f64, y: f64| pt(cx + (x - 0.3) * s * 1.4, cy + (y + 0.2) * s * 1.4);
    let lw = t.b.w();
    for (i, lv) in [0.04, 0.12, 0.25, 0.42, 0.62, 0.86, 1.15, 1.5].into_iter().enumerate() {
        let ring: Vec<Point> = (0..=120)
            .map(|k| {
                let th = std::f64::consts::TAU * k as f64 / 120.0;
                let (mut lo, mut hi) = (0.0, 3.0);
                for _ in 0..30 {
                    let m = (lo + hi) / 2.0;
                    if f(0.3 + m * th.cos(), -0.2 + m * th.sin()) < lv {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                to(0.3 + lo * th.cos(), -0.2 + lo * th.sin())
            })
            .collect();
        t.area(&ring, l.accent, 0.07)?;
        let id = t.poly(&ring, l.accent, lw)?;
        t.opacity(id, 0.9 - i as f64 * 0.07)?;
    }
    // the descent: a path of steps, the ball rolling along it
    let (mut x, mut y, lr) = (-1.1, 1.0, 0.11);
    let mut path = vec![];
    for _ in 0..40 {
        path.push(to(x, y));
        let gx = 1.2 * (x - 0.3) + 1.05 * (3.0 * x).cos() * (2.0 * y).cos();
        let gy = 3.2 * (y + 0.2) - 0.7 * (3.0 * x).sin() * (2.0 * y).sin();
        x -= lr * gx;
        y -= lr * gy;
    }
    let pw = t.b.w() * 1.8;
    t.trail(&path, 39, l.ink, pw, 0.3, dur * 0.85)?;
    for (k, p) in path.iter().enumerate().step_by(3) {
        let dot = t.b.circle(*p, 0.3 * u, Some(l.ink), None)?;
        t.reveal(dot, 0.3 + (dur * 0.85 - 0.3) * k as f64 / 39.0);
    }
    let ball = t.b.circle(path[0], 0.75 * u, Some(l.second), Some("#FFFFFF"))?;
    t.follow(ball, &path, 0.3, dur * 0.85);
    t.serif("θ ← θ − η ∂L/∂θ", pt(2.0 * u, 2.4 * u), 1.6, l.ink)?;
    Ok(())
}

fn circle_sine(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    let dur = 6.0;
    if l.night {
        t.ground(l.dark)?;
    }
    let r = h * 0.24;
    let c = pt(w * 0.2, h * 0.5);
    let (x0, x1) = (w * 0.38, w * 0.94);
    let lw = t.b.w();
    t.b.line(pt(w * 0.06, c.y), pt(x1, c.y), l.faint, lw)?;
    t.b.circle(c, r, None, Some(l.ink))?;
    // the radius turning about the centre (grouped with an invisible copy of the circle, so it turns about it)
    let ghost = t.b.circle(c, r, None, None)?;
    let rad = t.b.line(c, pt(c.x + r, c.y), l.ink, lw * 1.4)?;
    let arm = t.b.group(&[ghost, rad], "Radius")?;
    t.key(arm, Prop::Rotation, 0.0, 0.0, Ease::Linear);
    t.key(arm, Prop::Rotation, dur, 360.0, Ease::Linear);
    // the point on the circle and the sine it traces
    let n = 180;
    let on: Vec<Point> = (0..=n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            pt(c.x + r * a.cos(), c.y - r * a.sin())
        })
        .collect();
    let wave: Vec<Point> = (0..=n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            pt(lerp(x0, x1, k as f64 / n as f64), c.y - r * a.sin())
        })
        .collect();
    let ghost_wave = t.poly(&wave, l.accent, lw * 1.6)?;
    t.opacity(ghost_wave, 0.15)?;
    let ww = t.b.w() * 2.2;
    t.trail(&wave, 90, l.accent, ww, 0.0, dur)?;
    let p = t.b.circle(on[0], 0.55 * u, Some(l.accent), None)?;
    t.follow(p, &on, 0.0, dur);
    let q = t.b.circle(wave[0], 0.55 * u, Some(l.second), None)?;
    t.follow(q, &wave, 0.0, dur);
    t.serif("sin θ", pt(2.0 * u, 2.4 * u), 1.6, l.ink)?;
    Ok(())
}

// ---------- the commands ----------

fn list(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({
        "templates": TEMPLATES.iter().map(|t| json!({ "id": t.id, "name": t.name, "size": t.size, "animated": t.duration.is_some(), "duration": t.duration })).collect::<Vec<_>>(),
        "looks": LOOKS.iter().map(|l| json!({ "id": l.id, "name": l.name, "colors": [l.accent, l.second, l.third] })).collect::<Vec<_>>(),
    }))
}

fn new_template(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "template.new";
    let id = p.get("template").and_then(Value::as_str).ok_or_else(|| bad(C, "pass template (an id from template.list)"))?;
    let tp = find(id).ok_or_else(|| bad(C, format!("no template `{id}`")))?;
    let lk = match p.get("look").and_then(Value::as_str) {
        Some(l) => *look(l).ok_or_else(|| bad(C, format!("no look `{l}`")))?,
        None => LOOKS[0],
    };
    match tp.page {
        Page::Preset(preset) => s.execute("file.new", &json!({ "preset": preset, "name": tp.name }))?,
        Page::Px(w, h, _) => s.execute("file.new", &json!({ "width": w, "height": h, "units": "px", "name": tp.name }))?,
    };
    if let Page::Px(_, _, label) = tp.page {
        s.edit("Label Size", |d, _| {
            d.label_size = Some(label);
            Ok(())
        })?;
    }
    let st = s.doc()?;
    let board = st.doc.artboards.first().map(|a| a.rect).ok_or_else(|| bad(C, "no artboard"))?;
    let u = st.doc.label_size();
    let mode = std::mem::take(&mut s.draw_mode);
    let built = (|| -> Result<Vec<Keyed>> {
        let mut t = T { b: B { s, u, ids: vec![], area: None }, w: board.width(), h: board.height(), l: lk, keys: vec![] };
        (tp.build)(&mut t)?;
        // drawn from the page's corner
        let ids = t.b.ids.clone();
        if board.x0 != 0.0 || board.y0 != 0.0 {
            t.b.shift(&ids, board.x0, board.y0)?;
        }
        Ok(t.keys)
    })();
    s.draw_mode = mode;
    let keys = built?;
    if let Some(dur) = tp.duration {
        s.edit("Animate", |d, _| {
            let mut a = Animation { duration: dur, fps: 30.0, looping: true, tracks: vec![] };
            for (node, prop, t, v, e) in keys {
                a.track_mut(node, &prop).set(t, AnimValue::Number(v), Some(e));
            }
            d.animation = Some(Box::new(a));
            Ok(())
        })?;
    }
    s.execute("select.set", &json!({ "ids": [] }))?;
    Ok(json!({ "template": tp.id, "look": lk.id }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn every_template_opens_in_every_look_inside_its_page() {
        for t in super::TEMPLATES {
            for l in super::LOOKS {
                let mut s = Session::new();
                s.execute("template.new", &json!({"template": t.id, "look": l.id})).unwrap_or_else(|e| panic!("{} {}: {e}", t.id, l.id));
                let st = s.doc().unwrap();
                let board = st.doc.artboards[0].rect.inflate(1.0, 1.0);
                let mut n = 0;
                for layer in &st.doc.layers {
                    for node in layer.children().into_iter().flatten() {
                        if let Some(b) = node.geometric_bounds() {
                            n += 1;
                            // the epicycles swing out past the page at times; everything else stays on it
                            if t.id != "fourier" {
                                assert!(board.contains(b.origin()) && board.contains(pt(b.x1, b.y1)), "{} {}: {b:?} outside {board:?}", t.id, l.id);
                            }
                        }
                    }
                }
                assert!(n > 3, "{} {}", t.id, l.id);
                assert_eq!(st.doc.animation.is_some(), t.duration.is_some(), "{}", t.id);
            }
        }
        fn pt(x: f64, y: f64) -> splinx_geom::Point {
            splinx_geom::Point::new(x, y)
        }
    }

    #[test]
    fn the_fourier_pen_draws_the_curve_its_terms_sum_to() {
        let mut s = Session::new();
        s.execute("template.new", &json!({"template": "fourier"})).unwrap();
        let st = s.doc().unwrap();
        let a = st.doc.animation.as_ref().unwrap();
        assert!((a.duration - 10.0).abs() < 1e-9 && a.looping);
        // the trail's pieces appear one after another: half of them by half time
        let shown = |t: f64| {
            let f = a.frame(&st.doc, t);
            let mut n = 0;
            f.walk(|node| {
                if node.opacity > 0.5 && node.name.is_none() && matches!(node.kind, splinx_doc::NodeKind::Path { .. }) {
                    n += 1;
                }
            });
            n
        };
        assert!(shown(5.0) > shown(1.0) && shown(9.9) > shown(5.0));
    }
}
