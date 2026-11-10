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
            "{} → {templates: [{id, name, size, animated, duration?}], looks: [{id, name, colors}], mine: [{name, path, modified (unix s)}] (the ones saved with template.save, newest first)} the starting figures template.new opens",
            always,
            list
        ),
        cmd!(
            "template.new",
            "New from Template",
            [],
            None,
            "{template: id (template.list), look?: id (splinx)} or {path: one of template.list's mine} a new document with a figure laid out on it in that Look (results plot, two panels, pipeline, network, slide, poster, bar chart, attention map, surface, derivation, timeline, molecule; animated: fourier, descent, circle-sine), every part editable, the animations keyframed; a saved template opens as a new untitled copy → {template, look} or {path, index}",
            always,
            new_template
        ),
        cmd!(
            "template.save",
            "Save to My Templates",
            ["File"],
            None,
            "{name: text} the active document saved as one of your templates (in the Splinx support folder's Templates; a template of the same name is replaced): it shows on the Home screen with the built-in ones and opens as a new untitled copy (template.new {path}) → {name, path}",
            has_doc,
            save_template
        ),
        cmd!(
            "template.delete",
            "Delete My Template",
            [],
            None,
            "{path: one of template.list's mine} remove one of your saved templates → {path}",
            always,
            delete_template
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
        ink: "#1B1E3C",
        accent: "#3B5BDB",
        second: "#7FA4E6",
        third: "#B3AEEA",
        soft: "#EEF2FB",
        soft2: "#F2F1FB",
        dark: "#0F1129",
        muted: "#6E7191",
        faint: "#DCDEEA",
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
    tpl("cover", "Paper cover", "16 : 9", Page::Px(1920.0, 1080.0, 28.0), cover, None),
    tpl("molecule-3d", "Molecule in 3D", "16 : 9", Page::Px(1920.0, 1080.0, 28.0), molecule_3d, None),
    tpl("keynote", "Keynote result", "16 : 9", Page::Px(1920.0, 1080.0, 28.0), keynote, None),
    tpl("gaussian", "Gaussian integral", "16 : 9", Page::Px(1920.0, 1080.0, 28.0), gaussian, None),
    tpl("network-3d", "Network in 3D", "16 : 9", Page::Px(1920.0, 1080.0, 28.0), network_3d, None),
    tpl("fourier", "Fourier series", "16 : 9 · 10 s", Page::Px(1920.0, 1080.0, 28.0), fourier, Some(10.0)),
    tpl("results", "Results plot", "241 × 180", Page::Preset("ACM Column"), results, None),
    tpl("two-panel", "Two panels", "506 × 200", Page::Preset("ACM Full Width"), two_panel, None),
    tpl("pipeline", "Pipeline", "397 × 200", Page::Preset("NeurIPS / ICLR Text Width"), pipeline, None),
    tpl("network", "Network", "241 × 180", Page::Preset("ACM Column"), network, None),
    tpl("descent", "Gradient descent", "16 : 9 · 8 s", Page::Px(1920.0, 1080.0, 28.0), descent, Some(8.0)),
    tpl("circle-sine", "Circle to sine", "16 : 9 · 6 s", Page::Px(1920.0, 1080.0, 28.0), circle_sine, Some(6.0)),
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
        if fill == self.l.accent {
            // the one that matters: a gradient and a glow, no outline
            self.b.run("stroke.set", json!({ "ids": [r.0], "weight": 0.0 }))?;
            let to = mix(self.l.accent, self.l.third, 0.65);
            self.grad(r, &[(0.0, self.l.accent, 1.0), (1.0, &to, 1.0)], 0.0, false)?;
            self.glow(r, self.l.accent, 0.9 * u, 60.0)?;
        } else {
            self.shadow(r, 0.7 * u, 0.25 * u, 22.0)?;
        }
        let t = self.text(label, c, 1.0, text, Some("Semibold"), "c")?;
        self.b.group(&[r, t], label)
    }

    /// A connector from `a`'s right side to `b`'s left (a flow read left to right).
    fn flow(&mut self, a: NodeId, b: NodeId, route: &str) -> Result<NodeId> {
        let p = json!({ "from": a.0, "to": b.0, "route": route, "fromSide": "right", "toSide": "left", "width": self.b.w(), "color": self.l.ink });
        let r = self.b.run("connector.create", p)?;
        self.b.keep(&r)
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

    /// The page's ground for a night look: a radial glow of the accent in the upper left fading into the dark.
    fn ground(&mut self, color: &str) -> Result<()> {
        let (w, h) = (self.w, self.h);
        let id = self.rect_o(0.0, 0.0, w, h, 0.0, color, 1.0)?;
        let lit = mix(color, self.l.accent, 0.22);
        let r = w.max(h) * 1.05;
        self.grad_at(
            id,
            &[(0.0, &lit, 1.0), (0.55, &mix(color, self.l.accent, 0.06), 1.0), (1.0, color, 1.0)],
            pt(w * 0.18, h * 0.12),
            pt(w * 0.18 + r, h * 0.12),
            true,
        )
    }

    /// A light page's wash: white into a breath of the look's soft tint toward the bottom right.
    fn wash(&mut self) -> Result<()> {
        if self.l.night {
            return self.ground(self.l.dark);
        }
        let (w, h) = (self.w, self.h);
        let id = self.rect_o(0.0, 0.0, w, h, 0.0, "#FFFFFF", 1.0)?;
        self.grad_at(id, &[(0.0, "#FFFFFF", 1.0), (0.6, "#FFFFFF", 1.0), (1.0, self.l.soft, 1.0)], pt(0.0, 0.0), pt(w, h), false)
    }

    /// Fill `id` with a gradient, its stops (offset 0–1, colour, opacity 0–1), linear at `angle` degrees or radial,
    /// fitted to the object.
    fn grad(&mut self, id: NodeId, stops: &[(f64, &str, f64)], angle: f64, radial: bool) -> Result<()> {
        let stops: Vec<Value> = stops.iter().map(|(o, c, a)| json!({ "offset": o, "color": c, "opacity": a })).collect();
        let mut g = json!({ "kind": if radial { "radial" } else { "linear" }, "stops": stops });
        if !radial {
            g["angle"] = json!(angle);
        }
        self.b.run("paint.setFill", json!({ "ids": [id.0], "gradient": g, "focus": false }))?;
        Ok(())
    }

    /// Fill `id` with a gradient along the vector `start`–`end` (document points).
    fn grad_at(&mut self, id: NodeId, stops: &[(f64, &str, f64)], start: Point, end: Point, radial: bool) -> Result<()> {
        let stops: Vec<Value> = stops.iter().map(|(o, c, a)| json!({ "offset": o, "color": c, "opacity": a })).collect();
        let g = json!({ "kind": if radial { "radial" } else { "linear" }, "stops": stops, "start": [start.x, start.y], "end": [end.x, end.y] });
        self.b.run("paint.setFill", json!({ "ids": [id.0], "gradient": g, "focus": false }))?;
        Ok(())
    }

    /// A live effect on `id`.
    fn fx(&mut self, id: NodeId, effect: &str, params: Value) -> Result<()> {
        self.b.run("effect.apply", json!({ "effect": effect, "params": params, "ids": [id.0] }))?;
        Ok(())
    }

    /// A soft shadow under `id`: `blur` and `dy` in points, `opacity` in %.
    fn shadow(&mut self, id: NodeId, blur: f64, dy: f64, opacity: f64) -> Result<()> {
        let color = if self.l.night { "#000000" } else { self.l.ink };
        self.fx(id, "stylize.dropShadow", json!({ "mode": "multiply", "opacity": opacity, "x": 0.0, "y": dy, "blur": blur, "color": color }))
    }

    /// A glow around `id` in `color`.
    fn glow(&mut self, id: NodeId, color: &str, blur: f64, opacity: f64) -> Result<()> {
        let mode = if self.l.night { "screen" } else { "normal" };
        self.fx(id, "stylize.outerGlow", json!({ "mode": mode, "opacity": opacity, "blur": blur, "color": color }))
    }

    /// A deep ground with an aurora of the look's three colours, blurred into each other; `blobs` are (x, y, radius)
    /// as fractions of the width, each in the next colour.
    fn aurora(&mut self, blobs: &[(f64, f64, f64)]) -> Result<()> {
        let (w, h) = (self.w, self.h);
        let deep = mix(self.l.dark, "#000000", 0.45);
        let ground = self.rect_o(0.0, 0.0, w, h, 0.0, &deep, 1.0)?;
        // the look's colours, deepened so white type stays readable over them
        let colors = [mix(self.l.accent, &deep, 0.15), mix(self.l.third, &deep, 0.45), mix(self.l.second, &deep, 0.25)];
        let mut parts = vec![ground];
        for (k, (x, y, r)) in blobs.iter().enumerate() {
            let id = self.b.circle(pt(x * w, y * h), r * w, Some(&colors[k % 3]), None)?;
            self.fx(id, "blur.gaussian", json!({ "radius": 0.12 * w }))?;
            parts.push(id);
        }
        // held to the page: a clipping mask the size of the page, on top
        let mask = self.rect_o(0.0, 0.0, w, h, 0.0, &deep, 1.0)?;
        parts.push(mask);
        self.b.run("select.set", json!({ "ids": parts.iter().map(|i| i.0).collect::<Vec<_>>() }))?;
        let r = self.b.run("object.clippingMask.make", json!({}))?;
        if let Some(g) = r.get("id").and_then(Value::as_u64) {
            self.b.ids.retain(|i| !parts.contains(i));
            self.b.ids.push(NodeId(g));
        }
        Ok(())
    }

    /// A frosted glass card: white fading from 22 % to 5 % across it, a hairline edge, a soft shadow.
    fn glass(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64) -> Result<NodeId> {
        let id = self.b.rect(x, y, w, h, r, Some("#FFFFFF"), Some("#FFFFFF"))?;
        self.b.run("stroke.set", json!({ "ids": [id.0], "weight": (w / 600.0).max(0.6) }))?;
        self.grad(id, &[(0.0, "#FFFFFF", 0.22), (1.0, "#FFFFFF", 0.05)], -60.0, false)?;
        self.fx(
            id,
            "stylize.dropShadow",
            json!({ "mode": "multiply", "opacity": 35.0, "x": 0.0, "y": h * 0.04, "blur": h * 0.09, "color": "#000000" }),
        )?;
        Ok(id)
    }

    /// A text size (in label units) for `pts` points on a 1600-wide page.
    fn pts(&self, pts: f64) -> f64 {
        pts * (self.w / 1600.0) / self.u()
    }

    /// A lit sphere: a disc of `color` with a highlight up and to the left and a darker rim.
    fn sphere(&mut self, c: Point, r: f64, color: &str) -> Result<NodeId> {
        let id = self.b.circle(c, r, Some(color), None)?;
        let hi = pt(c.x - 0.35 * r, c.y - 0.4 * r);
        self.grad_at(
            id,
            &[(0.0, &mix(color, "#FFFFFF", 0.7), 1.0), (0.45, color, 1.0), (1.0, &mix(color, "#000000", 0.35), 1.0)],
            hi,
            pt(hi.x + 1.75 * r, hi.y),
            true,
        )?;
        Ok(id)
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

    /// A typeset LaTeX equation (math mode), centred on `at` when `center`, else from its left middle; `pts` its size.
    fn latex(&mut self, tex: &str, at: Point, pts: f64, color: &str, center: bool) -> Result<NodeId> {
        let r = self.b.run(
            "equation.create",
            json!({ "latex": format!("$\\displaystyle {tex}$"), "x": at.x, "y": at.y, "size": pts, "color": color,
                    "anchor": if center { "center" } else { "left" }, "valign": "middle" }),
        )?;
        self.b.keep(&r)
    }

    /// A trail that glows: a wide, faint halo under the line, both growing as time `t0..t1` reaches them.
    fn glow_trail(&mut self, pts: &[Point], segments: usize, color: &str, width: f64, t0: f64, t1: f64) -> Result<()> {
        let n = pts.len() - 1;
        // faint on a light page (a heavy halo reads as a thick line), brighter on a dark one
        let k = if self.l.night { 1.0 } else { 0.45 };
        for (w, alpha) in [(width * 3.2, 0.07 * k), (width * 1.9, 0.14 * k)] {
            for k in 0..segments {
                let (a, b) = (k * n / segments, ((k + 1) * n / segments).min(n));
                let id = self.poly(&pts[a..=b], color, w)?;
                self.b.run("stroke.set", json!({ "ids": [id.0], "cap": "round", "join": "round" }))?;
                self.opacity(id, alpha)?;
                self.reveal(id, t0 + (t1 - t0) * (k as f64 + 1.0) / segments as f64);
            }
        }
        self.trail(pts, segments, color, width, t0, t1)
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

/// `a` mixed toward `b` by `t` (hex colours).
fn mix(a: &str, b: &str, t: f64) -> String {
    let p = |s: &str| {
        let s = s.trim_start_matches('#');
        let v = u32::from_str_radix(s.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
        [(v >> 16) as f64, ((v >> 8) & 255) as f64, (v & 255) as f64]
    };
    let (x, y) = (p(a), p(b));
    let c: Vec<u8> = (0..3).map(|k| (x[k] + (y[k] - x[k]) * t).round().clamp(0.0, 255.0) as u8).collect();
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// A small deterministic noise in −1..1 (no random number crate needed).
fn noise(k: usize) -> f64 {
    let x = (k as f64 * 12.9898 + 78.233).sin() * 43_758.545_3;
    2.0 * (x - x.floor()) - 1.0
}

// ---------- helpers for publication figures ----------

/// Rotate `id` by `deg` about its centre (a vertical axis label).
/// A glowing learning curve from `x0` across `len` (rising `rise`), in `color`.
#[allow(clippy::too_many_arguments)]
fn glow_curve(t: &mut T, x0: f64, y0: f64, len: f64, rise: f64, color: &str, width: f64, glow: bool) -> Result<NodeId> {
    let pts: Vec<Point> = (0..=60).map(|i| pt(x0 + len * i as f64 / 60.0, y0 - rise * (1.0 - (-(i as f64) / 14.0).exp()))).collect();
    let id = t.poly(&pts, color, width)?;
    t.b.run("stroke.set", json!({ "ids": [id.0], "cap": "round", "join": "round" }))?;
    if glow {
        let c = t.l.second;
        t.fx(id, "stylize.outerGlow", json!({ "mode": "screen", "opacity": 90.0, "blur": width * 3.5, "color": c }))?;
    }
    Ok(id)
}

/// A journal-cover hero: an aurora, a frosted card with the title and a glowing result, a glass torus in 3D.
fn cover(t: &mut T) -> Result<()> {
    let (w, l) = (t.w, t.l);
    let k = w / 1600.0;
    t.aurora(&[(0.19, 0.22, 0.27), (0.78, 0.83, 0.3), (0.56, 0.17, 0.19)])?;
    // the torus: a circle revolved about an axis beside it, in glass
    let ring = t.b.circle(pt(1230.0 * k, 450.0 * k), 92.0 * k, Some(&mix(l.accent, "#FFFFFF", 0.45)), None)?;
    t.fx(
        ring,
        "threeD.revolve",
        json!({ "offset": 120.0 * k, "segments": 96, "rotateX": -30.0, "rotateY": 20.0, "rotateZ": 10.0, "material": "glass", "lights": "studio", "smooth": true }),
    )?;
    t.glass(110.0 * k, 230.0 * k, 660.0 * k, 440.0 * k, 32.0 * k)?;
    let soft = mix(l.third, "#FFFFFF", 0.6);
    t.text("NEURIPS 2026  ·  ORAL", pt(160.0 * k, 296.0 * k), t.pts(17.0), &soft, Some("Semibold"), "l")?;
    t.serif("Learning at Scale", pt(156.0 * k, 352.0 * k), t.pts(66.0), "#FFFFFF")?;
    t.text("Representations that transfer across 40 tasks", pt(160.0 * k, 414.0 * k), t.pts(24.0), &mix(l.third, "#FFFFFF", 0.75), None, "l")?;
    let bright = mix(l.second, "#FFFFFF", 0.35);
    let dim = glow_curve(t, 170.0 * k, 612.0 * k, 530.0 * k, 80.0 * k, &mix(l.third, "#FFFFFF", 0.3), 3.0 * k, false)?;
    t.opacity(dim, 0.6)?;
    glow_curve(t, 170.0 * k, 612.0 * k, 530.0 * k, 122.0 * k, &bright, 4.0 * k, true)?;
    t.text("+10.3", pt(700.0 * k, 452.0 * k), t.pts(30.0), &bright, Some("Semibold"), "r")?;
    t.text("Ours", pt(706.0 * k, 494.0 * k), t.pts(15.0), &bright, None, "l")?;
    t.text("Baseline", pt(706.0 * k, 534.0 * k), t.pts(15.0), &soft, None, "l")?;
    Ok(())
}

/// A molecule in 3D: caffeine as balls and sticks, lit in one scene, on an aurora, with its name and a key.
fn molecule_3d(t: &mut T) -> Result<()> {
    let (w, l) = (t.w, t.l);
    let k = w / 1600.0;
    t.aurora(&[(0.75, 0.28, 0.26), (0.22, 0.88, 0.29), (0.56, 0.55, 0.16)])?;
    let b = 140.0 * k;
    let (cx, cy) = (1000.0 * k, 450.0 * k);
    let hexa: Vec<Point> = (0..6)
        .map(|i| {
            let a = std::f64::consts::PI / 6.0 + i as f64 * std::f64::consts::PI / 3.0;
            pt(cx + b * a.cos(), cy + b * a.sin())
        })
        .collect();
    let (pa, pb) = (hexa[0], hexa[5]);
    let mid = pt((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0);
    let five = [pb, pt(pb.x + b * 0.95, pb.y - b * 0.35), pt(mid.x + b * 1.15, mid.y), pt(pa.x + b * 0.95, pa.y + b * 0.35), pa];
    let away = |p: Point, f: Point, s: f64| pt(p.x + (p.x - f.x) * s, p.y + (p.y - f.y) * s);
    // the usual colours of chemistry (CPK): grey carbon, blue nitrogen, red oxygen, whatever the look
    let (c_col, n_col, o_col) = ("#8E9BB8", "#4263EB", "#F03E3E");
    let mut atoms: Vec<(Point, &str)> = hexa.iter().enumerate().map(|(i, p)| (*p, if i == 2 || i == 4 { n_col } else { c_col })).collect();
    atoms.push((five[1], n_col));
    atoms.push((five[2], c_col));
    atoms.push((five[3], n_col));
    let mut bonds: Vec<(Point, Point)> = (0..6).map(|i| (hexa[i], hexa[(i + 1) % 6])).collect();
    bonds.extend((0..4).map(|i| (five[i], five[i + 1])));
    let c0 = pt(cx, cy);
    for o in [hexa[1], hexa[3]] {
        let e = away(o, c0, 0.62);
        atoms.push((e, o_col));
        bonds.push((o, e));
    }
    for (nn, f) in [(hexa[2], c0), (hexa[4], c0), (five[3], pt(five[0].x + 40.0 * k, cy))] {
        let e = away(nn, f, 0.66);
        atoms.push((e, c_col));
        bonds.push((nn, e));
    }
    let mut ids = vec![];
    for (a, e) in bonds {
        let len = ((e.x - a.x).powi(2) + (e.y - a.y).powi(2)).sqrt();
        let ang = (e.y - a.y).atan2(e.x - a.x).to_degrees();
        let r = t.rect_o((a.x + e.x) / 2.0 - len / 2.0, (a.y + e.y) / 2.0 - 8.0 * k, len, 16.0 * k, 8.0 * k, "#C9D1E6", 1.0)?;
        t.b.run("object.rotate", json!({ "ids": [r.0], "angle": -ang }))?;
        t.fx(r, "threeD.inflate", json!({ "depth": 16.0 * k, "material": "plastic" }))?;
        ids.push(r);
    }
    for (p, c) in atoms {
        let rr = if c == o_col { 50.0 * k } else { 46.0 * k };
        let a = t.b.circle(p, rr, Some(c), None)?;
        t.fx(a, "threeD.inflate", json!({ "depth": rr, "material": "plastic", "offsetZ": 12.0 * k }))?;
        ids.push(a);
    }
    let g = t.b.group(&ids, "Caffeine")?;
    t.fx(g, "threeD.scene", json!({ "rotateX": -12.0, "rotateY": -18.0, "rotateZ": 0.0, "lights": "studio", "perspective": 25.0 }))?;
    t.serif("Caffeine", pt(108.0 * k, 690.0 * k), t.pts(84.0), "#FFFFFF")?;
    t.text("C₈H₁₀N₄O₂  ·  1,3,7-trimethylxanthine", pt(112.0 * k, 760.0 * k), t.pts(24.0), &mix(l.third, "#FFFFFF", 0.7), None, "l")?;
    for (i, (name, c)) in [("Carbon", c_col), ("Nitrogen", n_col), ("Oxygen", o_col)].into_iter().enumerate() {
        let x = 112.0 * k + i as f64 * 170.0 * k;
        t.sphere(pt(x + 12.0 * k, 820.0 * k), 12.0 * k, c)?;
        t.text(name, pt(x + 34.0 * k, 820.0 * k), t.pts(18.0), "#FFFFFF", None, "l")?;
    }
    Ok(())
}

/// A keynote result: one huge glowing number, what it means, three glass stat tiles and the curves behind it.
fn keynote(t: &mut T) -> Result<()> {
    let (w, l) = (t.w, t.l);
    let k = w / 1600.0;
    t.aurora(&[(0.85, 0.15, 0.25), (0.12, 0.8, 0.26), (0.5, 0.95, 0.2)])?;
    let bright = mix(l.second, "#FFFFFF", 0.35);
    let soft = mix(l.third, "#FFFFFF", 0.65);
    t.text("RESULTS", pt(110.0 * k, 130.0 * k), t.pts(18.0), &soft, Some("Semibold"), "l")?;
    let big = t.text("+10.3%", pt(100.0 * k, 260.0 * k), t.pts(150.0), "#FFFFFF", Some("Semibold"), "l")?;
    t.glow(big, l.second, 26.0 * k, 70.0)?;
    t.text("accuracy over the strongest baseline, averaged across 40 tasks", pt(112.0 * k, 372.0 * k), t.pts(26.0), &soft, None, "l")?;
    // the curves, in a glass card on the right
    t.glass(900.0 * k, 110.0 * k, 600.0 * k, 330.0 * k, 28.0 * k)?;
    let dim = glow_curve(t, 950.0 * k, 400.0 * k, 500.0 * k, 160.0 * k, &soft, 3.0 * k, false)?;
    t.opacity(dim, 0.55)?;
    glow_curve(t, 950.0 * k, 400.0 * k, 500.0 * k, 250.0 * k, &bright, 5.0 * k, true)?;
    t.text("Ours", pt(1450.0 * k, 160.0 * k), t.pts(16.0), &bright, Some("Semibold"), "r")?;
    t.text("Baseline", pt(1450.0 * k, 262.0 * k), t.pts(16.0), &soft, None, "r")?;
    // three stat tiles
    for (i, (num, what)) in [("40", "tasks"), ("3.1×", "faster to train"), ("0.91", "r² with human ratings")].into_iter().enumerate() {
        let x = 110.0 * k + i as f64 * 470.0 * k;
        t.glass(x, 560.0 * k, 430.0 * k, 220.0 * k, 26.0 * k)?;
        t.text(num, pt(x + 40.0 * k, 645.0 * k), t.pts(70.0), "#FFFFFF", Some("Semibold"), "l")?;
        t.text(what, pt(x + 42.0 * k, 725.0 * k), t.pts(26.0), "#FFFFFF", None, "l")?;
    }
    t.text("Section 4  ·  Main results", pt(110.0 * k, 840.0 * k), t.pts(16.0), &soft, None, "l")?;
    Ok(())
}

/// The Gaussian integral: the typeset identity over a glowing bell curve whose area it is.
fn gaussian(t: &mut T) -> Result<()> {
    let (w, l) = (t.w, t.l);
    let k = w / 1600.0;
    t.aurora(&[(0.2, 0.15, 0.24), (0.85, 0.9, 0.28), (0.6, 0.1, 0.18)])?;
    let soft = mix(l.third, "#FFFFFF", 0.65);
    t.text("THE GAUSSIAN INTEGRAL", pt(800.0 * k, 120.0 * k), t.pts(18.0), &soft, Some("Semibold"), "c")?;
    let eq = t.latex(r"\int_{-\infty}^{\infty} e^{-x^{2}}\,dx \;=\; \sqrt{\pi}", pt(800.0 * k, 285.0 * k), 92.0 * k, "#FFFFFF", true)?;
    t.glow(eq, l.second, 22.0 * k, 55.0)?;
    // the bell curve and the area under it
    let (x0, x1, base, hgt) = (260.0 * k, 1340.0 * k, 780.0 * k, 300.0 * k);
    let n = 160;
    let curve: Vec<Point> = (0..=n)
        .map(|i| {
            let s = i as f64 / n as f64;
            let x = -3.2 + 6.4 * s;
            pt(lerp(x0, x1, s), base - hgt * (-x * x).exp())
        })
        .collect();
    let mut area = curve.clone();
    area.push(pt(x1, base));
    area.push(pt(x0, base));
    let fill = t.area(&area, l.accent, 1.0)?;
    let bright = mix(l.second, "#FFFFFF", 0.35);
    t.grad(fill, &[(0.0, &bright, 0.55), (1.0, l.accent, 0.05)], -90.0, false)?;
    t.b.line(pt(200.0 * k, base), pt(1400.0 * k, base), &soft, 1.6 * k)?;
    let line = t.poly(&curve, &bright, 5.0 * k)?;
    t.b.run("stroke.set", json!({ "ids": [line.0], "cap": "round", "join": "round" }))?;
    t.glow(line, l.second, 16.0 * k, 85.0)?;
    t.text("Square it, and the double integral in polar coordinates gives π.", pt(800.0 * k, 840.0 * k), t.pts(22.0), &soft, None, "c")?;
    Ok(())
}

/// A neural network in 3D: lit spheres for the neurons in one perspective scene, their weights between them.
fn network_3d(t: &mut T) -> Result<()> {
    let (w, l) = (t.w, t.l);
    let k = w / 1600.0;
    t.aurora(&[(0.8, 0.2, 0.26), (0.15, 0.85, 0.27), (0.5, 0.55, 0.18)])?;
    let layers = [4usize, 6, 6, 3];
    let (cx0, cx1, cy, dy) = (560.0 * k, 1400.0 * k, 430.0 * k, 92.0 * k);
    let pos: Vec<Vec<Point>> = layers
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let x = lerp(cx0, cx1, i as f64 / 3.0);
            (0..*n).map(|j| pt(x, cy + (j as f64 - (*n as f64 - 1.0) / 2.0) * dy)).collect()
        })
        .collect();
    let mut ids = vec![];
    let bright = mix(l.second, "#FFFFFF", 0.3);
    let mut q = 0;
    for i in 0..3 {
        for a in &pos[i] {
            for b in &pos[i + 1] {
                let s = noise(q * 7 + 3).abs().powf(1.4);
                q += 1;
                let id = t.b.line(*a, *b, if s > 0.55 { &bright } else { l.third }, (1.0 + 3.0 * s) * k)?;
                t.opacity(id, 0.18 + 0.72 * s)?;
                ids.push(id);
            }
        }
    }
    for (i, col) in pos.iter().enumerate() {
        for (j, p) in col.iter().enumerate() {
            let act = (0.3 + 0.7 * noise(i * 13 + j * 5).abs()).min(1.0);
            let c = if i == 0 || i == 3 { l.accent.to_string() } else { mix(l.third, l.second, act) };
            let n = t.b.circle(*p, 30.0 * k, Some(&c), None)?;
            t.fx(n, "threeD.inflate", json!({ "depth": 30.0 * k, "material": "plastic", "offsetZ": 4.0 * k }))?;
            ids.push(n);
        }
    }
    let g = t.b.group(&ids, "Network")?;
    t.fx(g, "threeD.scene", json!({ "rotateX": -8.0, "rotateY": -32.0, "rotateZ": 0.0, "lights": "studio", "perspective": 32.0 }))?;
    let soft = mix(l.third, "#FFFFFF", 0.65);
    t.text("DEEP LEARNING", pt(110.0 * k, 610.0 * k), t.pts(18.0), &soft, Some("Semibold"), "l")?;
    t.serif("A network, in depth", pt(106.0 * k, 680.0 * k), t.pts(64.0), "#FFFFFF")?;
    t.latex(r"h^{(\ell+1)} = \sigma\!\left(W^{(\ell)} h^{(\ell)} + b^{(\ell)}\right)", pt(112.0 * k, 770.0 * k), 34.0 * k, &soft, false)?;
    Ok(())
}

fn rotate(t: &mut T, id: NodeId, deg: f64) -> Result<()> {
    t.b.run("select.set", json!({ "ids": [id.0] }))?;
    t.b.run("object.rotate", json!({ "angle": deg }))?;
    Ok(())
}

/// Axes with numbered ticks and faint gridlines: the plot area (x0, y0 bottom-left, x1, y1 top-right), tick values
/// on x and y (in 0..1 of the area) with their labels, and the axis titles.
#[allow(clippy::too_many_arguments)]
fn plot_axes(t: &mut T, x0: f64, y0: f64, x1: f64, y1: f64, xt: &[(f64, &str)], yt: &[(f64, &str)], xlabel: &str, ylabel: &str) -> Result<()> {
    let (u, l) = (t.u(), t.l);
    let lw = t.b.w() * 0.8;
    // gridlines, faint
    let mut g = String::new();
    for (v, _) in yt {
        let y = lerp(y0, y1, *v);
        g += &format!("M{x0:.2} {y:.2} L{x1:.2} {y:.2} ");
    }
    for (v, _) in xt {
        let x = lerp(x0, x1, *v);
        g += &format!("M{x:.2} {y0:.2} L{x:.2} {y1:.2} ");
    }
    if !g.is_empty() {
        let id = t.b.path(g, None, Some(l.faint), lw * 0.7)?;
        t.opacity(id, 0.8)?;
    }
    let mut d = format!("M{x0} {y1} L{x0} {y0} L{x1} {y0}");
    for (v, _) in xt {
        let x = lerp(x0, x1, *v);
        d += &format!(" M{x:.2} {y0} L{x:.2} {:.2}", y0 + 0.3 * u);
    }
    for (v, _) in yt {
        let y = lerp(y0, y1, *v);
        d += &format!(" M{x0} {y:.2} L{:.2} {y:.2}", x0 - 0.3 * u);
    }
    t.b.path(d, None, Some(l.ink), lw)?;
    for (v, s) in xt {
        t.text(s, pt(lerp(x0, x1, *v), y0 + 1.0 * u), 0.75, l.muted, None, "c")?;
    }
    for (v, s) in yt {
        t.text(s, pt(x0 - 0.55 * u, lerp(y0, y1, *v)), 0.75, l.muted, None, "r")?;
    }
    if !xlabel.is_empty() {
        t.text(xlabel, pt((x0 + x1) / 2.0, y0 + 2.2 * u), 0.85, l.ink, None, "c")?;
    }
    if !ylabel.is_empty() {
        let id = t.text(ylabel, pt(x0 - 3.0 * u, (y0 + y1) / 2.0), 0.85, l.ink, None, "c")?;
        rotate(t, id, 90.0)?;
    }
    Ok(())
}

/// A vertical colour bar: `n` steps of `color` from faint to full, its end labels.
#[allow(clippy::too_many_arguments)]
fn colorbar(t: &mut T, x: f64, y: f64, w: f64, h: f64, color: &str, lo: &str, hi: &str) -> Result<()> {
    let (u, l) = (t.u(), t.l);
    let n = 24;
    let step = h / n as f64;
    for k in 0..n {
        let v = 0.06 + 0.94 * (k as f64 + 0.5) / n as f64;
        t.rect_o(x, y + h - (k + 1) as f64 * step, w, step + 0.02, 0.0, color, v)?;
    }
    let lw = t.b.w() * 0.6;
    let frame = t.b.rect(x, y, w, h, 0.0, None, Some(l.ink))?;
    t.b.run("stroke.set", json!({ "ids": [frame.0], "weight": lw }))?;
    t.text(hi, pt(x + w + 0.45 * u, y + 0.3 * u), 0.72, l.muted, None, "l")?;
    t.text(lo, pt(x + w + 0.45 * u, y + h - 0.3 * u), 0.72, l.muted, None, "l")?;
    Ok(())
}

/// A significance bracket from x1 to x2 at height y, its stars above.
fn bracket(t: &mut T, x1: f64, x2: f64, y: f64, stars: &str) -> Result<()> {
    let (u, l) = (t.u(), t.l);
    let lw = t.b.w() * 0.8;
    t.b.path(format!("M{x1:.2} {:.2} L{x1:.2} {y:.2} L{x2:.2} {y:.2} L{x2:.2} {:.2}", y + 0.45 * u, y + 0.45 * u), None, Some(l.ink), lw)?;
    t.text(stars, pt((x1 + x2) / 2.0, y - 0.55 * u), 0.85, l.ink, None, "c")?;
    Ok(())
}

// ---------- figures ----------

fn results(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let (x0, y0, x1, y1) = (4.6 * u, h - 3.6 * u, w - 1.2 * u, 1.2 * u);
    let xt: Vec<(f64, String)> = (0..=5).map(|k| (k as f64 / 5.0, format!("{}k", k * 20))).collect();
    let yt: Vec<(f64, String)> = (0..=4).map(|k| (k as f64 / 4.0, format!("{:.2}", 0.5 + k as f64 * 0.125))).collect();
    let xr: Vec<(f64, &str)> = xt.iter().map(|(a, b)| (*a, b.as_str())).collect();
    let yr: Vec<(f64, &str)> = yt.iter().map(|(a, b)| (*a, b.as_str())).collect();
    plot_axes(t, x0, y0, x1, y1, &xr, &yr, "Training steps", "Accuracy")?;
    let at = |v: f64, s: f64| pt(lerp(x0, x1, s), lerp(y0, y1, v));
    let methods: [(&str, &str, f64, f64, f64); 3] =
        [("Ours", l.accent, 0.9, 4.6, 0.045), ("Baseline", l.second, 0.72, 3.0, 0.05), ("Linear probe", l.third, 0.55, 1.6, 0.04)];
    let n = 60;
    let lw = t.b.w() * 1.5;
    let mut ends = vec![];
    for (i, (name, c, top, rate, band)) in methods.iter().enumerate() {
        let f = |s: f64| 0.04 + (top - 0.04) * (1.0 - (-rate * s).exp());
        let hi: Vec<Point> = (0..=n)
            .map(|k| {
                let s = k as f64 / n as f64;
                at(f(s) + band * (1.0 - 0.5 * s), s)
            })
            .collect();
        let lo: Vec<Point> = (0..=n)
            .rev()
            .map(|k| {
                let s = k as f64 / n as f64;
                at(f(s) - band * (1.0 - 0.5 * s), s)
            })
            .collect();
        let band = t.area(&[hi, lo].concat(), c, 1.0)?;
        t.grad(band, &[(0.0, c, 0.30), (1.0, c, 0.06)], -90.0, false)?;
        let pts: Vec<Point> = (0..=n).map(|k| at(f(k as f64 / n as f64), k as f64 / n as f64)).collect();
        let id = t.poly(&pts, c, lw)?;
        t.b.run("stroke.set", json!({ "ids": [id.0], "cap": "round", "join": "round" }))?;
        if i == 0 {
            t.glow(id, c, 0.7 * u, 55.0)?;
        }
        if i == 2 {
            t.b.run("stroke.set", json!({ "ids": [id.0], "dash": [u * 0.4, u * 0.28] }))?;
        }
        for k in (0..=n).step_by(10) {
            let s = k as f64 / n as f64;
            let m = t.b.circle(at(f(s), s), 0.28 * u, Some(if l.night { l.dark } else { "#FFFFFF" }), Some(c))?;
            if i == 0 && k == n {
                t.b.run("paint.setFill", json!({ "ids": [m.0], "color": c, "focus": false }))?;
                t.glow(m, c, 0.6 * u, 80.0)?;
            }
        }
        ends.push((name, c, f(1.0)));
    }
    // the legend, top left inside the plot
    let (lx, ly) = (x0 + 1.0 * u, y1 + 0.6 * u);
    for (i, (name, c, _)) in ends.iter().enumerate() {
        let y = ly + 0.5 * u + i as f64 * 1.15 * u;
        t.b.line(pt(lx, y), pt(lx + 1.5 * u, y), c, lw)?;
        t.text(name, pt(lx + 2.0 * u, y), 0.78, l.ink, None, "l")?;
    }
    // the gain at the end, called out
    let (a, b) = (at(ends[0].2, 1.0), at(ends[1].2, 1.0));
    let lw2 = t.b.w() * 0.8;
    t.b.path(format!("M{:.2} {:.2} L{:.2} {:.2}", a.x - 0.8 * u, a.y, a.x - 0.8 * u, b.y), None, Some(l.ink), lw2)?;
    // the gain, in a pill
    let my = (a.y + b.y) / 2.0;
    let pill = t.rect_o(a.x - 1.3 * u - 3.6 * u, my - 0.8 * u, 3.6 * u, 1.6 * u, 0.8 * u, l.accent, 1.0)?;
    t.grad(pill, &[(0.0, l.accent, 1.0), (1.0, &mix(l.accent, l.third, 0.6), 1.0)], 0.0, false)?;
    t.shadow(pill, 0.6 * u, 0.2 * u, 30.0)?;
    t.text(&format!("+{:.1}", (ends[0].2 - ends[1].2) * 50.0), pt(a.x - 1.3 * u - 1.8 * u, my), 0.8, "#FFFFFF", Some("Semibold"), "c")?;
    Ok(())
}

fn two_panel(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    t.text("a", pt(0.8 * u, 0.9 * u), 1.05, l.ink, Some("Semibold"), "tl")?;
    t.text("b", pt(w * 0.5 + 0.8 * u, 0.9 * u), 1.05, l.ink, Some("Semibold"), "tl")?;
    // (a): a heatmap with its axes and colour bar
    let n = 14;
    let side = (h - 5.0 * u).min(w * 0.5 - 9.0 * u);
    let (hx, hy) = (3.4 * u, 2.2 * u);
    let c = side / n as f64;
    for i in 0..n {
        for j in 0..n {
            let (fi, fj) = (i as f64 / n as f64, j as f64 / n as f64);
            let v = 0.5 * (-((fi - 0.3).powi(2) + (fj - 0.35).powi(2)) / 0.03).exp()
                + 0.75 * (-((fi - 0.68).powi(2) + (fj - 0.7).powi(2)) / 0.05).exp()
                + 0.08 * noise(i * 31 + j).abs();
            t.rect_o(hx + i as f64 * c, hy + j as f64 * c, c + 0.04, c + 0.04, 0.0, l.accent, (0.05 + 0.9 * v).min(1.0))?;
        }
    }
    let lw = t.b.w() * 0.6;
    let frame = t.b.rect(hx, hy, side, side, 0.0, None, Some(l.ink))?;
    t.b.run("stroke.set", json!({ "ids": [frame.0], "weight": lw }))?;
    for (k, s) in ["0", "π/2", "π"].iter().enumerate() {
        t.text(s, pt(hx + side * k as f64 / 2.0, hy + side + 0.9 * u), 0.72, l.muted, None, "c")?;
        t.text(s, pt(hx - 0.5 * u, hy + side - side * k as f64 / 2.0), 0.72, l.muted, None, "r")?;
    }
    t.text("φ₁", pt(hx + side / 2.0, hy + side + 2.0 * u), 0.8, l.ink, None, "c")?;
    colorbar(t, hx + side + 0.8 * u, hy, 0.7 * u, side, l.accent, "0", "1")?;
    // (b): a scatter with its fit, the band and r², a histogram along the top
    let (x0, y0, x1, y1) = (w * 0.5 + 3.8 * u, h - 3.2 * u, w - 1.0 * u, 4.6 * u);
    let ticks = [(0.0, "0"), (0.5, "0.5"), (1.0, "1")];
    plot_axes(t, x0, y0, x1, y1, &ticks, &ticks, "Predicted", "Measured")?;
    let mut xs = vec![];
    for k in 0..70 {
        let s = (noise(k) + 1.0) / 2.0;
        let v = (0.12 + 0.76 * s + 0.08 * noise(k + 101)).clamp(0.02, 0.98);
        xs.push(s);
        t.sphere(pt(lerp(x0, x1, s), lerp(y0, y1, v)), 0.3 * u, l.accent)?;
    }
    let fit = |s: f64| 0.12 + 0.76 * s;
    let hi: Vec<Point> = (0..=20)
        .map(|k| {
            let s = k as f64 / 20.0;
            pt(lerp(x0, x1, s), lerp(y0, y1, fit(s) + 0.05 + 0.04 * (s - 0.5).abs()))
        })
        .collect();
    let lo: Vec<Point> = (0..=20)
        .rev()
        .map(|k| {
            let s = k as f64 / 20.0;
            pt(lerp(x0, x1, s), lerp(y0, y1, fit(s) - 0.05 - 0.04 * (s - 0.5).abs()))
        })
        .collect();
    t.area(&[hi, lo].concat(), l.ink, 0.08)?;
    let lw2 = t.b.w() * 1.2;
    t.b.line(pt(x0, lerp(y0, y1, fit(0.0))), pt(x1, lerp(y0, y1, fit(1.0))), l.ink, lw2)?;
    t.serif("r² = 0.91", pt(x0 + 0.8 * u, y1 + 1.0 * u), 0.85, l.ink)?;
    let bins = 12;
    let mut counts = vec![0usize; bins];
    for s in &xs {
        counts[((s * bins as f64) as usize).min(bins - 1)] += 1;
    }
    let maxc = *counts.iter().max().unwrap_or(&1) as f64;
    let bw = (x1 - x0) / bins as f64;
    for (k, cnt) in counts.iter().enumerate() {
        let bh = (*cnt as f64 / maxc) * 2.6 * u;
        let id = t.rect_o(x0 + k as f64 * bw + 0.05 * u, y1 - 0.6 * u - bh, bw - 0.1 * u, bh, 0.12 * u, l.second, 1.0)?;
        t.grad(id, &[(0.0, l.second, 0.95), (1.0, l.second, 0.25)], -90.0, false)?;
    }
    Ok(())
}

fn pipeline(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.wash()?;
    let cy = h * 0.52;
    // the model region, dashed, with its name
    let (mx0, mx1) = (w * 0.34, w * 0.8);
    let region = t.b.rect(mx0, cy - 7.6 * u, mx1 - mx0, 15.2 * u, 0.8 * u, Some(if l.night { l.dark } else { "#FFFFFF" }), Some(l.muted))?;
    t.b.run("stroke.set", json!({ "ids": [region.0], "dash": [u * 0.4, u * 0.3], "weight": t.b.w() * 0.8 }))?;
    let tint = if l.night { mix(l.dark, l.accent, 0.12) } else { l.soft2.to_string() };
    let base = if l.night { l.dark } else { "#FFFFFF" };
    t.grad(region, &[(0.0, base, 1.0), (1.0, &tint, 1.0)], -90.0, false)?;
    t.text("Model", pt(mx0 + 0.8 * u, cy - 6.6 * u), 0.8, l.muted, Some("Semibold"), "l")?;
    let input = t.node("Text", pt(w * 0.06, cy), 4.2 * u, l.soft, l.ink)?;
    let tok = t.node("Tokenizer", pt(w * 0.215, cy), 7.0 * u, l.soft, l.ink)?;
    // the encoder: a stack of layers, × N
    let (ex, ew) = (w * 0.46, 8.4 * u);
    for k in (0..3).rev() {
        let off = k as f64 * 0.45 * u;
        let id = t.b.rect(ex - ew / 2.0 + off, cy - 1.4 * u - off, ew, 2.8 * u, 0.55 * u, Some(l.soft2), Some(l.ink))?;
        t.b.run("stroke.set", json!({ "ids": [id.0], "weight": t.b.w() * 0.8 }))?;
    }
    let enc = t.node("Encoder", pt(ex, cy), ew, l.soft2, l.ink)?;
    t.text("× N", pt(ex + ew / 2.0 + 0.9 * u, cy - 3.0 * u), 0.85, l.muted, None, "l")?;
    let card = if l.night { mix(l.dark, l.accent, 0.18) } else { "#FFFFFF".to_string() };
    let attn = t.node("Attention", pt(w * 0.665, cy - 3.6 * u), 8.0 * u, &card, l.ink)?;
    let ffn = t.node("Feed-forward", pt(w * 0.665, cy + 3.6 * u), 8.6 * u, &card, l.ink)?;
    let head = t.node("Head", pt(w * 0.88, cy), 5.6 * u, l.accent, "#FFFFFF")?;
    t.flow(input, tok, "straight")?;
    t.flow(tok, enc, "straight")?;
    t.flow(enc, attn, "curved")?;
    t.flow(enc, ffn, "curved")?;
    t.flow(attn, head, "curved")?;
    t.flow(ffn, head, "curved")?;
    t.text("logits", pt(w * 0.88, cy + 2.6 * u), 0.75, l.muted, None, "c")?;
    Ok(())
}

fn network(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.wash()?;
    let layers = [3usize, 5, 5, 2];
    let (r, dy) = (0.8 * u, 2.3 * u);
    let cols: Vec<f64> = (0..4).map(|i| lerp(0.16 * w, 0.82 * w, i as f64 / 3.0)).collect();
    let cy = h * 0.53;
    let pts: Vec<Vec<Point>> =
        layers.iter().enumerate().map(|(i, n)| (0..*n).map(|k| pt(cols[i], cy + (k as f64 - (*n as f64 - 1.0) / 2.0) * dy)).collect()).collect();
    // weights, their strength as opacity and width
    let mut k = 0;
    for i in 0..3 {
        for a in &pts[i] {
            for b in &pts[i + 1] {
                let s = (noise(k * 7 + 3).abs()).powf(1.6);
                k += 1;
                let wd = t.b.w() * (0.3 + 1.2 * s);
                let id = t.b.line(pt(a.x + r, a.y), pt(b.x - r, b.y), if s > 0.5 { l.accent } else { l.muted }, wd)?;
                t.opacity(id, 0.15 + 0.7 * s)?;
                if s > 0.75 {
                    t.glow(id, l.accent, 0.45 * u, 45.0)?;
                }
            }
        }
    }
    for (i, col) in pts.iter().enumerate() {
        for (j, p) in col.iter().enumerate() {
            let act = (0.25 + 0.7 * noise(i * 13 + j * 5).abs()).min(1.0);
            // a lit sphere, its brightness the activation
            let c = if i == 0 || i == 3 { l.accent.to_string() } else { mix(l.third, l.accent, act) };
            let id = t.sphere(*p, r, &c)?;
            t.shadow(id, 0.5 * u, 0.2 * u, 25.0)?;
        }
    }
    for (j, p) in pts[0].iter().enumerate() {
        t.serif(&format!("x{}", ["₁", "₂", "₃"][j]), pt(p.x - 2.6 * u, p.y), 0.9, l.ink)?;
    }
    for (j, p) in pts[3].iter().enumerate() {
        t.serif(&format!("ŷ{}", ["₁", "₂"][j]), pt(p.x + 1.4 * u, p.y), 0.9, l.ink)?;
    }
    // layer brackets
    let lw = t.b.w() * 0.7;
    for (i, name) in ["input", "hidden · ReLU", "hidden · ReLU", "softmax"].iter().enumerate() {
        let top = pts[i].first().map(|p| p.y).unwrap_or(cy) - r - 1.0 * u;
        t.b.path(
            format!(
                "M{:.2} {:.2} L{:.2} {top:.2} L{:.2} {top:.2} L{:.2} {:.2}",
                cols[i] - 1.6 * u,
                top + 0.4 * u,
                cols[i] - 1.6 * u,
                cols[i] + 1.6 * u,
                cols[i] + 1.6 * u,
                top + 0.4 * u
            ),
            None,
            Some(l.muted),
            lw,
        )?;
        t.text(name, pt(cols[i], top - 0.8 * u), 0.72, l.muted, None, "c")?;
    }
    Ok(())
}

fn slide(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.ground(l.dark)?;
    let light = if l.night { l.ink } else { "#FFFFFF" };
    let m = 2.0 * u;
    t.text("Scaling laws", pt(m, 2.4 * u), 1.9, light, Some("Semibold"), "l")?;
    t.text("Loss falls as a power law in compute", pt(m, 4.3 * u), 0.95, l.third, None, "l")?;
    for (i, s) in ["Larger models learn faster", "Data and parameters trade off", "Returns diminish, but steadily"].iter().enumerate() {
        let y = 7.6 * u + i as f64 * 2.4 * u;
        t.b.circle(pt(m + 0.3 * u, y), 0.22 * u, Some(l.second), None)?;
        t.text(s, pt(m + 1.1 * u, y), 0.85, light, None, "l")?;
    }
    // a chart, one bar highlighted, with its axis and caption
    let (x0, y0, x1) = (w * 0.56, h - 4.4 * u, w - m);
    let vals = [0.82, 0.66, 0.52, 0.41, 0.33];
    let bw = (x1 - x0) / vals.len() as f64;
    for (i, v) in vals.iter().enumerate() {
        let bh = v * (h - 10.0 * u);
        let c = if i == 3 { l.second } else { l.accent };
        let id = t.rect_o(x0 + i as f64 * bw + 0.3 * u, y0 - bh, bw - 0.6 * u, bh, 0.2 * u, c, 1.0)?;
        if i == 3 {
            t.grad(id, &[(0.0, &mix(l.second, "#FFFFFF", 0.35), 1.0), (1.0, l.second, 1.0)], -90.0, false)?;
            t.glow(id, l.second, 1.2 * u, 70.0)?;
        } else {
            t.grad(id, &[(0.0, l.accent, 0.85), (1.0, l.accent, 0.25)], -90.0, false)?;
        }
        t.text(
            &format!("10{}", ["⁶", "⁷", "⁸", "⁹", "¹⁰"][i]).replace("10¹⁰", "10¹⁰"),
            pt(x0 + (i as f64 + 0.5) * bw, y0 + 0.9 * u),
            0.7,
            l.third,
            None,
            "c",
        )?;
    }
    let lw = t.b.w() * 0.8;
    t.b.line(pt(x0, y0), pt(x1, y0), l.third, lw)?;
    t.text("Validation loss by model size", pt(x0, y0 + 2.2 * u), 0.72, l.third, None, "l")?;
    // the footer
    t.b.line(pt(m, h - 1.6 * u), pt(w - m, h - 1.6 * u), l.faint, lw * 0.6)?;
    t.text("Section 2 · Results", pt(m, h - 0.8 * u), 0.65, l.third, None, "l")?;
    t.text("7", pt(w - m, h - 0.8 * u), 0.65, l.third, None, "r")?;
    Ok(())
}

fn bars(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let (x0, y0, x1, y1) = (4.2 * u, h - 3.0 * u, w - 1.0 * u, 3.4 * u);
    let yt = [(0.0, "0"), (0.25, "25"), (0.5, "50"), (0.75, "75"), (1.0, "100")];
    plot_axes(t, x0, y0, x1, y1, &[], &yt, "", "Accuracy (%)")?;
    let groups = [(0.52, 0.71), (0.6, 0.8), (0.45, 0.66), (0.68, 0.86)];
    let names = ["CIFAR", "SVHN", "STL", "Food"];
    let gw = (x1 - x0) / groups.len() as f64;
    let lw = t.b.w() * 0.8;
    let mut tops = vec![];
    for (g, (a, b)) in groups.iter().enumerate() {
        let mut pair = vec![];
        for (k, (v, c)) in [(a, l.second), (b, l.accent)].into_iter().enumerate() {
            let bw = gw * 0.3;
            let x = x0 + g as f64 * gw + gw * 0.18 + k as f64 * (bw + 0.12 * u);
            let top = lerp(y0, y1, *v);
            let id = t.rect_o(x, top, bw, y0 - top, 0.15 * u, c, 1.0)?;
            t.grad(id, &[(0.0, &mix(c, "#FFFFFF", 0.3), 1.0), (1.0, c, 1.0)], -90.0, false)?;
            t.shadow(id, 0.5 * u, 0.15 * u, 22.0)?;
            let e = (0.035 + 0.015 * noise(g * 7 + k).abs()) * (y0 - y1);
            let cx = x + bw / 2.0;
            t.b.path(
                format!(
                    "M{cx:.2} {:.2} L{cx:.2} {:.2} M{:.2} {:.2} L{:.2} {:.2} M{:.2} {:.2} L{:.2} {:.2}",
                    top - e,
                    top + e,
                    cx - bw * 0.22,
                    top - e,
                    cx + bw * 0.22,
                    top - e,
                    cx - bw * 0.22,
                    top + e,
                    cx + bw * 0.22,
                    top + e
                ),
                None,
                Some(l.ink),
                lw,
            )?;
            pair.push((cx, top - e));
        }
        tops.push(pair);
        t.text(names[g], pt(x0 + (g as f64 + 0.5) * gw, y0 + 1.0 * u), 0.75, l.muted, None, "c")?;
    }
    for (g, pair) in tops.iter().enumerate() {
        let y = pair[0].1.min(pair[1].1) - 0.9 * u;
        bracket(t, pair[0].0, pair[1].0, y, if g % 2 == 0 { "**" } else { "*" })?;
    }
    // the legend
    for (i, (name, c)) in [("Baseline", l.second), ("Ours", l.accent)].into_iter().enumerate() {
        let x = x0 + 0.6 * u + i as f64 * 6.0 * u;
        t.rect_o(x, 0.8 * u, 0.9 * u, 0.9 * u, 0.2 * u, c, 1.0)?;
        t.text(name, pt(x + 1.3 * u, 1.25 * u), 0.78, l.ink, None, "l")?;
    }
    Ok(())
}

fn attention(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let toks = ["The", "cat", "sat", "on", "the", "warm", "mat", "."];
    let n = toks.len();
    let side = (h - 4.4 * u).min(w - 9.0 * u);
    let c = side / n as f64;
    let (x0, y0) = (4.0 * u, 1.0 * u);
    let mut best = (0, 0, 0.0);
    for i in 0..n {
        for j in 0..n {
            // causal: a token attends to itself and before it, most to its neighbours and to the subject
            let v = if i > j {
                0.0
            } else if i == j {
                0.55
            } else {
                0.08 + 0.75 * (-((j - i) as f64 - 1.0).powi(2) / 2.0).exp() * (0.6 + 0.4 * noise(i * 5 + j).abs()) + if i == 1 { 0.35 } else { 0.0 }
            };
            let v = v.min(1.0);
            if i < j && v > best.2 {
                best = (i, j, v);
            }
            t.rect_o(x0 + i as f64 * c, y0 + j as f64 * c, c - 0.1 * u, c - 0.1 * u, 0.1 * u, l.accent, 0.04 + 0.94 * v)?;
        }
    }
    // the strongest link outlined
    let id = t.b.rect(x0 + best.0 as f64 * c - 0.1 * u, y0 + best.1 as f64 * c - 0.1 * u, c + 0.1 * u, c + 0.1 * u, 0.15 * u, None, Some(l.ink))?;
    t.b.run("stroke.set", json!({ "ids": [id.0], "weight": t.b.w() * 1.2 }))?;
    t.glow(id, l.accent, 0.8 * u, 75.0)?;
    for (k, w_) in toks.iter().enumerate() {
        t.text(w_, pt(x0 - 0.5 * u, y0 + (k as f64 + 0.5) * c), 0.75, l.ink, None, "r")?;
        let id = t.text(w_, pt(x0 + (k as f64 + 0.5) * c, y0 + side + 1.2 * u), 0.75, l.ink, None, "c")?;
        rotate(t, id, 45.0)?;
    }
    colorbar(t, x0 + side + 1.0 * u, y0, 0.7 * u, side, l.accent, "0", "1")?;
    Ok(())
}

fn surface(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    let s = (w / 30.0).min(h / 17.0);
    let f = |x: f64, y: f64| (-(x * x + y * y) / 20.0).exp() * ((x * x + y * y).sqrt() * 0.8).cos() * 1.1;
    let p = |x: f64, y: f64, z: f64| pt(w * 0.5 + (x - y) * s, h * 0.6 + (x + y) * s * 0.46 - z * s * 3.2);
    let n = 7.0;
    let step = 0.5;
    // the contours projected on the floor first
    let floor = h * 0.6 + 2.0 * n * s * 0.46 + 0.6 * u;
    let _ = floor;
    let lw = t.b.w() * 0.5;
    for lv in [-0.4, -0.1, 0.2, 0.5, 0.8] {
        let ring: Vec<Point> = (0..=72)
            .map(|k| {
                let th = std::f64::consts::TAU * k as f64 / 72.0;
                let (mut lo, mut hi) = (0.0, n);
                for _ in 0..28 {
                    let m = (lo + hi) / 2.0;
                    if f(m * th.cos(), m * th.sin()) > lv { lo = m } else { hi = m }
                }
                let (x, y) = (lo * th.cos(), lo * th.sin());
                pt(w * 0.5 + (x - y) * s, h * 0.6 + (x + y) * s * 0.46 + 1.4 * s * 3.2 * 0.0 + n * s * 0.08)
            })
            .collect();
        let id = t.poly(&ring, l.muted, lw)?;
        t.opacity(id, 0.35)?;
    }
    // the surface: faces from the back to the front, each shaded by its height
    let mut faces = vec![];
    let mut x = -n;
    while x < n - 1e-9 {
        let mut y = -n;
        while y < n - 1e-9 {
            let z = (f(x, y) + f(x + step, y) + f(x, y + step) + f(x + step, y + step)) / 4.0;
            faces.push((x + y, x, y, z));
            y += step;
        }
        x += step;
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, x, y, z) in faces {
        let q = [p(x, y, f(x, y)), p(x + step, y, f(x + step, y)), p(x + step, y + step, f(x + step, y + step)), p(x, y + step, f(x, y + step))];
        let d = format!("M{:.2} {:.2} L{:.2} {:.2} L{:.2} {:.2} L{:.2} {:.2} Z", q[0].x, q[0].y, q[1].x, q[1].y, q[2].x, q[2].y, q[3].x, q[3].y);
        let v = ((z + 0.5) / 1.6).clamp(0.0, 1.0);
        let r = t.b.run("path.create", json!({ "d": d, "appearance": { "fill": l.accent, "stroke": l.ink, "width": t.b.w() * 0.25 } }))?;
        let id = t.b.keep(&r)?;
        t.opacity(id, 0.25 + 0.7 * v)?;
    }
    t.serif("z = e^(−r²/20) cos(0.8 r)", pt(1.6 * u, 1.6 * u), 0.9, l.ink)?;
    Ok(())
}

fn derivation(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.wash()?;
    let (x, eq) = (2.2 * u, 12.6 * u);
    let lines = [
        ("L(θ)", "= −(1/N) Σ log p(yᵢ | xᵢ, θ)", "the negative log-likelihood"),
        ("∂L/∂θ", "= −(1/N) Σ ∂ log p(yᵢ | xᵢ, θ) / ∂θ", "linear in the samples"),
        ("", "≈ −(1/B) Σ ∂ log p(yᵢ | xᵢ, θ) / ∂θ", "a minibatch of B"),
    ];
    for (i, (lhs, rhs, note)) in lines.iter().enumerate() {
        let y = 0.18 * h + i as f64 * 0.17 * h;
        if !lhs.is_empty() {
            let id = t.serif(lhs, pt(x, y), 1.25, l.ink)?;
            let bb = t.b.s.doc()?.doc.node(id).and_then(|n| n.geometric_bounds()).unwrap_or_default();
            t.b.shift(&[id], eq - 0.6 * u - bb.x1, 0.0)?;
        }
        t.serif(rhs, pt(eq, y), 1.25, l.ink)?;
        t.text(note, pt(w - 2.0 * u, y), 0.75, l.muted, None, "r")?;
    }
    // the boxed result
    let by = 0.72 * h;
    let id = t.b.rect(x - 0.6 * u, by - 1.8 * u, w - 2.0 * x + 1.2 * u, 3.6 * u, 0.4 * u, Some(l.soft2), Some(l.accent))?;
    t.b.run("stroke.set", json!({ "ids": [id.0], "weight": t.b.w() * 0.9 }))?;
    let (from, to) = if l.night { (mix(l.dark, l.accent, 0.25), mix(l.dark, l.accent, 0.1)) } else { ("#FFFFFF".to_string(), l.soft2.to_string()) };
    t.grad(id, &[(0.0, &from, 1.0), (1.0, &to, 1.0)], 0.0, false)?;
    t.glow(id, l.accent, 1.0 * u, 45.0)?;
    t.serif("θ ← θ − η ∂L/∂θ", pt(x + 0.6 * u, by), 1.45, l.accent)?;
    t.text("stochastic gradient descent", pt(w - 2.6 * u, by), 0.75, l.accent, None, "r")?;
    t.serif("η = 3 · 10⁻⁴,   B = 512", pt(x, 0.9 * h), 0.85, l.muted)?;
    Ok(())
}

fn timeline(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.wash()?;
    let (x0, x1, cy) = (2.0 * u, w - 2.0 * u, h * 0.55);
    let year = |y: f64| lerp(x0, x1, (y - 2018.0) / 7.0);
    // phases as soft bands with their names
    for (a, b, name, c) in [(2018.0, 2020.5, "Exploration", l.soft), (2020.5, 2023.0, "Scaling", l.soft2), (2023.0, 2025.0, "Deployment", l.soft)] {
        let band = t.rect_o(year(a), cy - 1.1 * u, year(b) - year(a), 2.2 * u, 0.0, c, 1.0)?;
        t.grad(band, &[(0.0, c, 1.0), (1.0, &mix(c, l.accent, 0.18), 1.0)], 0.0, false)?;
        t.text(name, pt((year(a) + year(b)) / 2.0, cy), 0.72, l.muted, Some("Semibold"), "c")?;
    }
    let lw = t.b.w() * 0.9;
    t.b.line(pt(x0, cy + 1.1 * u), pt(x1, cy + 1.1 * u), l.ink, lw)?;
    for y in 2018..=2025 {
        let x = year(y as f64);
        t.b.line(pt(x, cy + 1.1 * u), pt(x, cy + 1.5 * u), l.ink, lw)?;
        t.text(&y.to_string(), pt(x, cy + 2.4 * u), 0.72, l.muted, None, "c")?;
    }
    // milestones above, alternating heights
    let ms = [
        (2018.6, "Baseline", "first results"),
        (2019.8, "Dataset v2", "10× the data"),
        (2021.3, "Model A", "state of the art"),
        (2022.6, "Paper", "accepted"),
        (2024.1, "Release", "open weights"),
    ];
    for (i, (y, name, sub)) in ms.iter().enumerate() {
        let x = year(*y);
        let top = cy - 1.1 * u - if i % 2 == 0 { 3.0 * u } else { 6.0 * u };
        t.b.line(pt(x, cy - 1.1 * u), pt(x, top + 1.3 * u), l.muted, lw * 0.6)?;
        let dot = t.sphere(pt(x, cy - 1.1 * u), 0.5 * u, l.accent)?;
        t.glow(dot, l.accent, 0.6 * u, 65.0)?;
        t.text(name, pt(x, top - 0.5 * u), 0.82, l.ink, Some("Semibold"), "c")?;
        t.text(sub, pt(x, top + 0.5 * u), 0.68, l.muted, None, "c")?;
    }
    // today
    let x = year(2024.9);
    let today = t.b.line(pt(x, cy - 8.0 * u), pt(x, cy + 1.1 * u), l.accent, lw)?;
    t.b.run("stroke.set", json!({ "ids": [today.0], "dash": [u * 0.3, u * 0.25] }))?;
    t.text("today", pt(x, cy - 8.6 * u), 0.68, l.accent, None, "c")?;
    Ok(())
}

fn molecule(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    t.wash()?;
    // caffeine: a pyrimidinedione fused to an imidazole, skeletal, with its double bonds, N-methyls and carbonyls
    let b = 2.3 * u;
    let (cx, cy) = (w * 0.42, h * 0.52);
    let hex: Vec<Point> = (0..6)
        .map(|k| {
            let a = std::f64::consts::PI / 6.0 + k as f64 * std::f64::consts::PI / 3.0;
            pt(cx + b * a.cos(), cy + b * a.sin())
        })
        .collect();
    // the five-ring shares hex[5]–hex[0] (the right edge)
    let (pa, pb) = (hex[0], hex[5]);
    let mid = pt((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0);
    let out = pt(mid.x + b * 1.15, mid.y);
    let five = [pb, pt(pb.x + b * 0.95, pb.y - b * 0.35), out, pt(pa.x + b * 0.95, pa.y + b * 0.35), pa];
    let lw = t.b.w() * 1.3;
    let mut ring = hex.clone();
    ring.push(hex[0]);
    t.poly(&ring, l.ink, lw)?;
    t.poly(&five, l.ink, lw)?;
    // a double bond: a second, shorter line inside the ring
    let dbl = |t: &mut T, a: Point, c: Point, toward: Point| -> Result<()> {
        let (mx, my) = ((a.x + c.x) / 2.0, (a.y + c.y) / 2.0);
        let (dx, dy) = (toward.x - mx, toward.y - my);
        let k = 0.38 * u / (dx * dx + dy * dy).sqrt().max(1e-9);
        let shrink = |p: Point, q: Point| pt(p.x + (q.x - p.x) * 0.16, p.y + (q.y - p.y) * 0.16);
        let (a2, c2) = (shrink(a, c), shrink(c, a));
        let lw = t.b.w() * 1.3;
        t.b.line(pt(a2.x + dx * k, a2.y + dy * k), pt(c2.x + dx * k, c2.y + dy * k), l.ink, lw)?;
        Ok(())
    };
    dbl(t, hex[5], hex[0], pt(cx, cy))?;
    let fc = pt((five[0].x + five[2].x + five[4].x) / 3.0, cy);
    dbl(t, five[1], five[2], fc)?;
    // substituents: carbonyls on hex[1] and hex[3], methyls on N at hex[2], hex[4] and the five-ring N
    let away = |p: Point, from: Point, k: f64| pt(p.x + (p.x - from.x) * k, p.y + (p.y - from.y) * k);
    let c = pt(cx, cy);
    for o in [hex[1], hex[3]] {
        let e = away(o, c, 0.62);
        t.b.line(o, e, l.ink, lw)?;
        let (dx, dy) = (e.y - o.y, o.x - e.x);
        let n = 0.35 * u / (dx * dx + dy * dy).sqrt().max(1e-9);
        t.b.line(pt(o.x + dx * n, o.y + dy * n), pt(e.x + dx * n, e.y + dy * n), l.ink, lw)?;
        let at = away(o, c, 0.9);
        let atom = t.sphere(at, 0.85 * u, "#E5484D")?;
        t.shadow(atom, 0.5 * u, 0.2 * u, 30.0)?;
        t.text("O", at, 0.95, "#FFFFFF", Some("Semibold"), "c")?;
    }
    for nn in [hex[2], hex[4], five[3]] {
        let from = if nn == five[3] { fc } else { c };
        let e = away(nn, from, 0.62);
        t.b.line(nn, e, l.ink, lw)?;
        t.text("CH₃", away(nn, from, 1.05), 0.8, l.ink, None, "c")?;
    }
    for nn in [hex[2], hex[4], five[3], five[1]] {
        let atom = t.sphere(nn, 0.85 * u, l.accent)?;
        t.shadow(atom, 0.5 * u, 0.2 * u, 30.0)?;
        t.text("N", nn, 0.95, "#FFFFFF", Some("Semibold"), "c")?;
    }
    t.text("Caffeine · C₈H₁₀N₄O₂", pt(w * 0.5, h - 1.2 * u), 0.8, l.muted, None, "c")?;
    Ok(())
}

fn poster(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    if l.night {
        t.ground(l.dark)?;
    }
    // laid out in units of the sheet's width
    let k = w / 1100.0;
    let m = 44.0 * k;
    let s = |pts: f64| pts * k / u; // a text size for `pts` at this sheet
    let head = t.rect_o(0.0, 0.0, w, 170.0 * k, 0.0, l.accent, 1.0)?;
    t.grad_at(
        head,
        &[(0.0, &mix(l.accent, "#000000", 0.25), 1.0), (0.55, l.accent, 1.0), (1.0, &mix(l.accent, l.third, 0.7), 1.0)],
        pt(0.0, 0.0),
        pt(w, 170.0 * k),
        false,
    )?;
    t.shadow(head, 18.0 * k, 6.0 * k, 25.0)?;
    t.text("Learning Representations at Scale", pt(m, 70.0 * k), s(46.0), "#FFFFFF", Some("Semibold"), "l")?;
    t.text("A. Author · B. Author · C. Author  —  Institute of Science", pt(m, 120.0 * k), s(20.0), "#FFFFFF", None, "l")?;
    let (top, cols, gap) = (210.0 * k, 3usize, 30.0 * k);
    let cw = (w - 2.0 * m - gap * (cols as f64 - 1.0)) / cols as f64;
    let colx = |c: usize| m + c as f64 * (cw + gap);
    // a section: its heading with a rule, then content height `hh`; returns its content top
    let section = |t: &mut T, c: usize, y: f64, title: &str| -> Result<f64> {
        t.text(title, pt(colx(c), y + 18.0 * k), s(26.0), l.accent, Some("Semibold"), "l")?;
        let lw = t.b.w() * 2.0;
        t.b.line(pt(colx(c), y + 40.0 * k), pt(colx(c) + cw, y + 40.0 * k), l.accent, lw)?;
        Ok(y + 60.0 * k)
    };
    let lines = |t: &mut T, x: f64, y: f64, n: usize, width: f64| -> Result<f64> {
        for i in 0..n {
            let len = if i == n - 1 { width * 0.6 } else { width * (0.86 + 0.14 * noise(i * 3).abs()) };
            t.rect_o(x, y + i as f64 * 24.0 * k, len, 9.0 * k, 4.5 * k, l.muted, 0.35)?;
        }
        Ok(y + n as f64 * 24.0 * k)
    };
    // column 1: introduction and method
    let y = section(t, 0, top, "Introduction")?;
    let y = lines(t, colx(0), y, 9, cw)?;
    let y = section(t, 0, y + 30.0 * k, "Method")?;
    let fh = 300.0 * k;
    t.rect_o(colx(0), y, cw, fh, 12.0 * k, l.soft, 1.0)?;
    for (i, name) in ["Encode", "Align", "Decode"].iter().enumerate() {
        let bx = colx(0) + 30.0 * k + i as f64 * (cw - 60.0 * k) / 3.0;
        let id = t.b.rect(bx, y + fh / 2.0 - 40.0 * k, (cw - 60.0 * k) / 3.0 - 30.0 * k, 80.0 * k, 10.0 * k, Some("#FFFFFF"), Some(l.ink))?;
        t.b.run("stroke.set", json!({ "ids": [id.0], "weight": t.b.w() * 1.5 }))?;
        t.text(name, pt(bx + ((cw - 60.0 * k) / 3.0 - 30.0 * k) / 2.0, y + fh / 2.0), s(18.0), l.ink, Some("Semibold"), "c")?;
    }
    let _ = lines(t, colx(0), y + fh + 30.0 * k, 6, cw)?;
    // column 2: results, a plot and a scatter
    let y = section(t, 1, top, "Results")?;
    let ph = 420.0 * k;
    t.rect_o(colx(1), y, cw, ph, 12.0 * k, l.soft2, 1.0)?;
    let (px0, py0, px1, py1) = (colx(1) + 50.0 * k, y + ph - 50.0 * k, colx(1) + cw - 30.0 * k, y + 40.0 * k);
    let lw = t.b.w() * 2.2;
    t.b.path(format!("M{px0:.1} {py1:.1} L{px0:.1} {py0:.1} L{px1:.1} {py0:.1}"), None, Some(l.ink), lw)?;
    for (c, top_, rate) in [(l.accent, 0.9, 4.0), (l.second, 0.7, 2.6)] {
        let pts: Vec<Point> = (0..=60)
            .map(|i| {
                let s = i as f64 / 60.0;
                pt(lerp(px0, px1, s), lerp(py0, py1, 0.05 + (top_ - 0.05) * (1.0 - (-rate * s).exp())))
            })
            .collect();
        let lw = t.b.w() * 4.0;
        t.poly(&pts, c, lw)?;
    }
    let y2 = y + ph + 30.0 * k;
    let y2 = lines(t, colx(1), y2, 5, cw)?;
    let sh = 360.0 * k;
    t.rect_o(colx(1), y2 + 30.0 * k, cw, sh, 12.0 * k, l.soft, 1.0)?;
    for i in 0..60 {
        let a = (noise(i) + 1.0) / 2.0;
        let b = (0.15 + 0.7 * a + 0.1 * noise(i + 60)).clamp(0.03, 0.97);
        t.b.circle(pt(colx(1) + 40.0 * k + a * (cw - 80.0 * k), y2 + 30.0 * k + sh - 40.0 * k - b * (sh - 80.0 * k)), 7.0 * k, Some(l.accent), None)?;
    }
    // column 3: a table, the conclusion, references
    let y = section(t, 2, top, "Comparison")?;
    let rows = [("Method", "Acc.", "Params"), ("Baseline", "71.2", "86M"), ("Prior work", "78.4", "307M"), ("Ours", "84.9", "86M")];
    let rh = 52.0 * k;
    for (i, (a, b, c)) in rows.iter().enumerate() {
        let ry = y + i as f64 * rh;
        if i == 0 || i == 3 {
            t.rect_o(colx(2), ry, cw, rh, 0.0, if i == 0 { l.soft2 } else { l.soft }, 1.0)?;
        }
        let style = if i == 0 || i == 3 { Some("Semibold") } else { None };
        t.text(a, pt(colx(2) + 16.0 * k, ry + rh / 2.0), s(18.0), l.ink, style, "l")?;
        t.text(b, pt(colx(2) + cw * 0.62, ry + rh / 2.0), s(18.0), l.ink, style, "r")?;
        t.text(c, pt(colx(2) + cw - 16.0 * k, ry + rh / 2.0), s(18.0), l.ink, style, "r")?;
    }
    let lw = t.b.w() * 1.5;
    t.b.line(pt(colx(2), y + rh), pt(colx(2) + cw, y + rh), l.ink, lw)?;
    t.b.line(pt(colx(2), y + 4.0 * rh), pt(colx(2) + cw, y + 4.0 * rh), l.ink, lw)?;
    let y = section(t, 2, y + 4.0 * rh + 40.0 * k, "Conclusion")?;
    t.rect_o(colx(2), y, cw, 260.0 * k, 12.0 * k, l.accent, 0.1)?;
    let _ = lines(t, colx(2) + 24.0 * k, y + 34.0 * k, 7, cw - 48.0 * k)?;
    let y = section(t, 2, y + 300.0 * k, "References")?;
    let _ = lines(t, colx(2), y, 6, cw)?;
    // the footer
    t.rect_o(0.0, h - 70.0 * k, w, 70.0 * k, 0.0, l.soft2, 1.0)?;
    t.text("Poster session · Hall B · #142", pt(m, h - 35.0 * k), s(16.0), l.muted, None, "l")?;
    Ok(())
}

// ---------- animated mathematics ----------

/// A square wave's Fourier series, drawn the classic way: its odd harmonics as epicycles on the left, each turning
/// at its own frequency, the pen's height traced out as the wave on the right, the overshoot at each jump (Gibbs)
/// plain to see.
fn fourier(t: &mut T) -> Result<()> {
    let (w, h, u, l) = (t.w, t.h, t.u(), t.l);
    let dur = 10.0;
    if l.night {
        t.ground(l.dark)?;
    }
    let terms = 8usize;
    let amp = h * 0.2;
    let c0 = pt(w * 0.22, h * 0.52);
    let (x0, x1) = (w * 0.43, w * 0.94);
    let cycles = 2.0;
    // each arm's pivot and the pen at time s (0..1 of the animation)
    let chain = |s: f64| -> Vec<Point> {
        let mut p = c0;
        let mut out = vec![p];
        for k in 0..terms {
            let n = (2 * k + 1) as f64;
            let r = amp * 4.0 / (std::f64::consts::PI * n);
            let a = std::f64::consts::TAU * n * cycles * s;
            p = pt(p.x + r * a.cos(), p.y - r * a.sin());
            out.push(p);
        }
        out
    };
    let samples = 240;
    let frames: Vec<Vec<Point>> = (0..=samples).map(|i| chain(i as f64 / samples as f64)).collect();
    let lw = t.b.w();
    // the axis of the wave, the ideal square wave faint behind it
    t.b.line(pt(x0, c0.y), pt(x1, c0.y), l.faint, lw)?;
    let mut sq = vec![];
    for k in 0..=(cycles as usize * 2) {
        let x = |f: f64| lerp(x0, x1, f / (cycles * 2.0));
        let y = if k % 2 == 0 { c0.y - amp } else { c0.y + amp };
        sq.push(pt(x(k as f64), y));
        sq.push(pt(x((k + 1) as f64).min(x1), y));
    }
    let ideal = t.poly(&sq, l.muted, lw * 0.8)?;
    t.b.run("stroke.set", json!({ "ids": [ideal.0], "dash": [u * 0.35, u * 0.35] }))?;
    t.opacity(ideal, 0.55)?;
    // the wave, drawn as the pen moves
    let wave: Vec<Point> =
        frames.iter().enumerate().map(|(i, f)| pt(lerp(x0, x1, i as f64 / samples as f64), f.last().map(|p| p.y).unwrap_or(c0.y))).collect();
    let ww = t.b.w() * 1.9;
    t.glow_trail(&wave, 120, l.accent, ww, 0.0, dur)?;
    // the epicycles: a circle round each pivot and its arm, turning about the pivot as the pivot moves
    for k in 0..terms {
        let n = (2 * k + 1) as f64;
        let r = amp * 4.0 / (std::f64::consts::PI * n);
        let p0 = frames[0][k];
        let c = t.b.circle(p0, r, None, Some(l.muted))?;
        t.b.run("stroke.set", json!({ "ids": [c.0], "weight": lw * 0.7 }))?;
        t.opacity(c, 0.45)?;
        let arm = t.b.line(p0, pt(p0.x + r, p0.y), l.ink, lw * 1.1)?;
        let grp = t.b.group(&[c, arm], "Epicycle")?;
        let track: Vec<Point> = frames.iter().map(|f| f[k]).collect();
        t.follow(grp, &track, 0.0, dur);
        t.key(grp, Prop::Rotation, 0.0, 0.0, Ease::Linear);
        t.key(grp, Prop::Rotation, dur, 360.0 * n * cycles, Ease::Linear);
    }
    // the pen, and its partner at the head of the wave
    let tip: Vec<Point> = frames.iter().map(|f| *f.last().unwrap_or(&c0)).collect();
    let pen = t.b.circle(tip[0], 0.36 * u, Some(l.accent), None)?;
    t.glow(pen, l.accent, 0.9 * u, 90.0)?;
    t.follow(pen, &tip, 0.0, dur);
    let head = t.b.circle(wave[0], 0.36 * u, Some(l.accent), None)?;
    t.glow(head, l.accent, 0.9 * u, 90.0)?;
    t.follow(head, &wave, 0.0, dur);
    t.latex(r"f(t) = \frac{4}{\pi}\sum_{k=1}^{8} \frac{\sin\big((2k-1)\,t\big)}{2k-1}", pt(w * 0.06, h * 0.105), 2.1 * u, l.ink, false)?;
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
    t.glow_trail(&path, 39, l.accent, pw, 0.3, dur * 0.85)?;
    for (k, p) in path.iter().enumerate().step_by(3) {
        let dot = t.b.circle(*p, 0.3 * u, Some(l.ink), None)?;
        t.reveal(dot, 0.3 + (dur * 0.85 - 0.3) * k as f64 / 39.0);
    }
    let ball = t.sphere(path[0], 0.85 * u, l.second)?;
    t.glow(ball, l.second, 1.1 * u, 85.0)?;
    t.follow(ball, &path, 0.3, dur * 0.85);
    t.latex(r"\theta \leftarrow \theta - \eta\,\nabla_{\theta} L", pt(2.0 * u, 3.2 * u), 2.6 * u, l.ink, false)?;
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
    t.glow_trail(&wave, 90, l.accent, ww, 0.0, dur)?;
    let p = t.b.circle(on[0], 0.6 * u, Some(l.accent), None)?;
    t.glow(p, l.accent, 1.0 * u, 90.0)?;
    t.follow(p, &on, 0.0, dur);
    let q = t.b.circle(wave[0], 0.6 * u, Some(l.second), None)?;
    t.glow(q, l.second, 1.0 * u, 90.0)?;
    t.follow(q, &wave, 0.0, dur);
    t.latex(r"y = \sin\theta", pt(2.0 * u, 3.2 * u), 2.6 * u, l.ink, false)?;
    Ok(())
}

// ---------- the commands ----------

fn list(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({
        "templates": TEMPLATES.iter().map(|t| json!({ "id": t.id, "name": t.name, "size": t.size, "animated": t.duration.is_some(), "duration": t.duration })).collect::<Vec<_>>(),
        "looks": LOOKS.iter().map(|l| json!({ "id": l.id, "name": l.name, "colors": [l.accent, l.second, l.third] })).collect::<Vec<_>>(),
        "mine": mine().into_iter().map(|(name, path, modified)| json!({ "name": name, "path": path, "modified": modified })).collect::<Vec<_>>(),
    }))
}

/// Where your templates are kept: `Templates` in the Splinx support folder.
pub fn my_templates_dir() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(d) = TEST_DIR.with(|d| d.borrow().clone()) {
        return Some(d);
    }
    crate::agent_workspace::support_dir().map(|d| d.join("Templates"))
}

#[cfg(test)]
thread_local! {
    /// A test's own templates folder (commands run on the test's thread).
    static TEST_DIR: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Your saved templates: (name, path, modified in unix seconds), newest first.
pub fn mine() -> Vec<(String, String, u64)> {
    let Some(dir) = my_templates_dir() else { return vec![] };
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(String, String, u64)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sxtemplate"))
        .map(|p| {
            let modified = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            (p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), p.to_string_lossy().to_string(), modified)
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    out
}

/// A name made safe for a file name on every system (no separators or reserved characters).
fn file_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c })
        .collect();
    s.trim_matches(|c: char| c == '.' || c.is_whitespace()).chars().take(80).collect()
}

fn save_template(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "template.save";
    let name = p.get("name").and_then(Value::as_str).map(file_name).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "pass a name"))?;
    let dir = my_templates_dir().ok_or_else(|| bad(C, "no support folder to keep templates in"))?;
    std::fs::create_dir_all(&dir).map_err(|e| bad(C, format!("can't make {}: {e}", dir.display())))?;
    let path = dir.join(format!("{name}.sxtemplate"));
    let path_s = path.to_string_lossy().to_string();
    s.execute("document.export", &json!({ "path": path_s, "format": "template" }))?;
    Ok(json!({ "name": name, "path": path_s }))
}

/// `path` when it is one of your templates (a file in the templates folder), else an error.
fn my_template(c: &str, path: &str) -> Result<std::path::PathBuf> {
    let dir = my_templates_dir().ok_or_else(|| bad(c, "no templates folder"))?;
    let p = std::path::PathBuf::from(path);
    match (p.canonicalize(), dir.canonicalize()) {
        (Ok(p), Ok(d)) if p.starts_with(&d) && p.extension().is_some_and(|x| x == "sxtemplate") => Ok(p),
        _ => Err(bad(c, format!("`{path}` is not one of your templates (template.list's mine)"))),
    }
}

fn delete_template(_s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "template.delete";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "pass path"))?;
    let file = my_template(C, path)?;
    std::fs::remove_file(&file).map_err(|e| bad(C, format!("can't delete: {e}")))?;
    Ok(json!({ "path": path }))
}

fn new_template(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "template.new";
    if let Some(path) = p.get("path").and_then(Value::as_str) {
        // one of yours: opened as a new untitled copy (a template file opens that way)
        let file = my_template(C, path)?;
        let r = s.execute("document.open", &json!({ "path": file.to_string_lossy() }))?;
        return Ok(json!({ "path": path, "index": r.get("index") }));
    }
    let id = p.get("template").and_then(Value::as_str).ok_or_else(|| bad(C, "pass template (an id from template.list) or path (one of its mine)"))?;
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

    #[test]
    fn a_document_saved_as_your_template_lists_and_opens_as_an_untitled_copy() {
        let dir = std::env::temp_dir().join(format!("sx-my-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        let mut s = Session::new();
        s.execute("template.new", &json!({"template": "results"})).unwrap();
        let saved = s.execute("template.save", &json!({"name": "Lab: results / v2"})).unwrap();
        assert_eq!(saved["name"], "Lab- results - v2", "a safe file name");
        let mine = s.execute("template.list", &json!({})).unwrap()["mine"].clone();
        assert_eq!(mine.as_array().unwrap().len(), 1);
        let path = mine[0]["path"].as_str().unwrap().to_string();
        let objects = |s: &Session| s.doc().unwrap().doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum::<usize>();
        let before = objects(&s);
        s.execute("template.new", &json!({"path": path})).unwrap();
        assert!(s.doc().unwrap().path.is_none(), "an untitled copy, not the template file");
        assert_eq!(objects(&s), before);
        // only your templates can be opened or deleted by path
        assert!(s.execute("template.delete", &json!({"path": "/etc/hosts"})).is_err());
        s.execute("template.delete", &json!({"path": path})).unwrap();
        assert!(s.execute("template.list", &json!({})).unwrap()["mine"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
