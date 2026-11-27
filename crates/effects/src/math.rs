//! Live maths effects (Effect › Mathematics).
//!
//! [`DOMAIN_COLOR`]: the object's box shows the domain colouring of f(z) ([`splinx_math::domain`]) over a data window
//! centred on (`cx`, `cy`), `span` wide (the height follows the box, so pixels stay square). f is text
//! ([`splinx_math::Program`]); a name it uses that is not built in is a parameter, read from the effect's numbers
//! (`a` is `/a + i /aIm`), so every parameter, the window and `step` (between `functions`) are keyable
//! (`effect:math.domainColor:/a`). The renderer draws it at the output's resolution ([`domain_job`]); exports and
//! Expand Appearance get the CPU's pixels ([`domain_image`]).

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{Effect, Node};
use splinx_geom::Rect;
use splinx_math::domain::{Domain, Look, Modulus, Palette, View};
use splinx_math::{C, Program};

/// The domain colouring effect's id.
pub const DOMAIN_COLOR: &str = "math.domainColor";

/// The domain colouring's defaults (also the catalogue's).
pub fn domain_defaults() -> Value {
    json!({
        "f": "(z^2 - 1)/(z^2 + 1)", "functions": [], "step": 0.0,
        "cx": 0.0, "cy": 0.0, "span": 4.0,
        "palette": "splinx", "modulus": "lines", "base": 2.0, "phaseLines": 0, "lineWidth": 1.1, "strength": 0.55,
        "brightness": 0.92, "background": "#08072A", "marks": false, "markColor": "#FFFFFF"
    })
}

/// The effect's own parameter names: f may not use them as parameters.
pub const DOMAIN_KEYS: [&str; 16] = [
    "f",
    "functions",
    "step",
    "cx",
    "cy",
    "span",
    "palette",
    "modulus",
    "base",
    "phaseLines",
    "lineWidth",
    "strength",
    "brightness",
    "background",
    "marks",
    "markColor",
];

/// The catalogue's documentation of the domain colouring's parameters.
pub const DOMAIN_DOC: &str = "{f: text (f(z): z, i, pi, e, numbers, + - * / ^, exp, log, sqrt, sin, cos, tan, sinh, cosh, tanh, asin, acos, atan, gamma, zeta, mobius(z, a, b, c, d), conj, re, im, abs, arg; principal branches; any other name is a parameter: a reads the numbers a and aIm, keyable), functions: [text] (more functions after f; step blends from one to the next), step: 0…len(functions) (0: f), cx, cy: the window's centre (0, 0), span: the window's width in data units (4; the height follows the object's box), palette: \"splinx\"|\"perceptual\"|\"classic\" (splinx: sky, lilac, violet, deep; perceptual: a constant-lightness hue circle; classic: HSV hues, red at arg 0), modulus: \"lines\"|\"shade\"|\"none\" (lines: rings |f| = base^k), base: ratio between rings (2), phaseLines: lines arg f = 2πk/n (0), lineWidth: pt (1.1), strength: 0–1 how dark lines are (0.55), brightness (0.92), background: hex (lines darken toward it; not-finite values), marks: bool (rings on zeros, crosses on poles, found by the argument principle), markColor: hex} the object's box shows the domain colouring of f: each point coloured by the phase of f(z), the modulus as contour rings a constant width that fade where they crowd (near zeros and poles)";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn colour(p: &Value, k: &str, d: [u8; 3]) -> [u8; 3] {
    let Some(s) = p.get(k).and_then(Value::as_str) else { return d };
    let h = s.trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return d;
    }
    let byte = |i: usize| h.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
    match (byte(0), byte(2), byte(4)) {
        (Some(r), Some(g), Some(b)) => [r, g, b],
        _ => d,
    }
}

/// The look a domain colouring's parameters ask for.
pub fn domain_look(p: &Value) -> Look {
    let d = Look::default();
    let palette = match p.get("palette").and_then(Value::as_str) {
        Some("perceptual") => Palette::Perceptual,
        Some("classic") => Palette::Classic,
        _ => Palette::Splinx,
    };
    let modulus = match p.get("modulus").and_then(Value::as_str) {
        Some("shade") => Modulus::Shade,
        Some("none") => Modulus::None,
        _ => Modulus::Lines,
    };
    Look {
        palette,
        modulus,
        base: num(p, "base", d.base).clamp(1.0001, 1e6),
        phase_lines: num(p, "phaseLines", 0.0).round().clamp(0.0, 360.0) as u32,
        line_width: num(p, "lineWidth", d.line_width).clamp(0.0, 50.0),
        strength: num(p, "strength", d.strength).clamp(0.0, 1.0),
        brightness: num(p, "brightness", d.brightness).clamp(0.0, 2.0),
        background: colour(p, "background", d.background),
        marks: p.get("marks").and_then(Value::as_bool).unwrap_or(false),
        mark_colour: colour(p, "markColor", d.mark_colour),
    }
}

/// A function of the effect compiled, with its parameters' values; an error names what is wrong.
fn compiled(src: &str, p: &Value) -> Result<(Program, Vec<C>), String> {
    let prog = Program::compile(src).map_err(|e| format!("f: {e}"))?;
    if let Some(k) = prog.params().iter().find(|k| DOMAIN_KEYS.contains(&k.as_str())) {
        return Err(format!("f: {k} is one of the effect's own settings; call the parameter something else"));
    }
    let vals = prog.param_values(|k| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()));
    Ok((prog, vals))
}

/// The domain colouring (its functions compiled) of merged effect parameters `p`.
pub fn domain_of(p: &Value) -> Result<Domain, String> {
    let f = p.get("f").and_then(Value::as_str).unwrap_or("z");
    let mut functions = vec![compiled(f, p)?];
    if let Some(list) = p.get("functions").and_then(Value::as_array) {
        for g in list.iter().take(16) {
            functions.push(compiled(g.as_str().ok_or("functions: a list of texts")?, p)?);
        }
    }
    Ok(Domain { functions, step: num(p, "step", 0.0), look: domain_look(p) })
}

/// The visible domain colouring effect of `n`.
fn domain_effect(n: &Node) -> Option<&Effect> {
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == DOMAIN_COLOR)
}

/// Does `n` show a domain colouring?
pub fn has_domain(n: &Node) -> bool {
    domain_effect(n).is_some()
}

/// What the renderer needs to draw a domain colouring.
#[derive(Clone, Debug)]
pub struct DomainJob {
    pub domain: Arc<Domain>,
    /// The object's box (page points): the picture fills it.
    pub frame: Rect,
    /// The window's centre and data units per point.
    pub centre: C,
    pub k: f64,
    /// Changes whenever the picture would.
    pub signature: u64,
}

impl DomainJob {
    /// The view of the page pixels `(x0, y0, pt per pixel, w, h)`.
    pub fn view(&self, x0: f64, y0: f64, px: f64, w: u32, h: u32) -> View {
        let (fx, fy) = ((self.frame.x0 + self.frame.x1) * 0.5, (self.frame.y0 + self.frame.y1) * 0.5);
        View { x0: self.centre.re + (x0 - fx) * self.k, y1: self.centre.im - (y0 - fy) * self.k, du: px * self.k, w, h, ppt: 1.0 / px }
    }
}

/// `n`'s domain colouring, ready to draw (None: none, or its f doesn't compile).
pub fn domain_job(n: &Node) -> Option<DomainJob> {
    let e = domain_effect(n)?;
    let p = crate::merged_params(&e.id, &e.params);
    let frame = n.geometric_bounds().filter(|r| r.width() > 0.0 && r.height() > 0.0)?;
    let domain = domain_of(&p).ok()?;
    let span = num(&p, "span", 4.0);
    if !(span > 0.0 && span < 1e12) {
        return None;
    }
    let signature = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        p.to_string().hash(&mut h);
        [frame.x0, frame.y0, frame.x1, frame.y1].map(f64::to_bits).hash(&mut h);
        h.finish()
    };
    Some(DomainJob {
        domain: Arc::new(domain),
        frame,
        centre: C { re: num(&p, "cx", 0.0), im: num(&p, "cy", 0.0) },
        k: span / frame.width(),
        signature,
    })
}

/// The most pixels an exported domain colouring has (beyond, it is coarser).
const MAX_EXPORT_PIXELS: f64 = 16.0e6;

/// `n`'s domain colouring as an embedded image at `ppi` (CPU pixels, the same on every machine), its size in pixels
/// and its placement on the page.
pub fn domain_image(n: &Node, ppi: f64) -> Option<(splinx_doc::ImageBlob, u32, u32, splinx_geom::Affine)> {
    let job = domain_job(n)?;
    let b = job.frame;
    let mut px = 72.0 / ppi.max(1.0);
    let count = (b.width() / px) * (b.height() / px);
    if count > MAX_EXPORT_PIXELS {
        px *= (count / MAX_EXPORT_PIXELS).sqrt();
    }
    let (w, h) = ((b.width() / px).ceil().max(1.0) as u32, (b.height() / px).ceil().max(1.0) as u32);
    let rgba = job.domain.render(&job.view(b.x0, b.y0, px, w, h))?;
    let blob = splinx_doc::ImageBlob::from_rgba(w, h, rgba)?;
    Some((blob, w, h, splinx_geom::Affine::translate((b.x0, b.y0)) * splinx_geom::Affine::scale(px)))
}
