//! Effect › SVG Filters (`svg.filter`): an SVG `<filter>` element applied as a live raster effect.
//!
//! This module reads the element into a [`Filter`]: its region and its primitives, each with its
//! inputs resolved to earlier results, its lengths and colours parsed and its colour space
//! decided. The renderer runs the primitives on the object's pixels (`splinx-render`, module
//! `svgfilter`); the SVG writer writes the element back ([`Filter::xml`]).
//!
//! The primitives follow Filter Effects Module Level 1 (<https://www.w3.org/TR/filter-effects-1/>):
//! all seventeen `fe*` primitives are read, and all but `feImage` are drawn. Lengths are in the
//! filter's user space, whose unit is `scale` points and whose origin is the effect's `origin`
//! (in points, `[0, 0]` by default). `kernelUnitLength` defaults to one user unit, so convolutions
//! and lighting look the same at every zoom and in every export.
//!
//! Parsing is memoised by the element's text ([`parsed`]): drawing asks for the filter every
//! frame, and reading the XML again each time would be wasted work.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;
use splinx_geom::{Affine, Rect, Vec2};

use crate::util::{num, text};

pub mod defaults;
#[cfg(test)]
mod tests;

pub use defaults::{DEFAULT_FILTERS, DefaultFilter, default_filter};

/// Effect › SVG Filters' effect id.
pub const SVG_FILTER: &str = "svg.filter";

/// Most primitives a filter may hold.
pub const MAX_PRIMITIVES: usize = 64;

/// Longest filter element, in bytes.
pub const MAX_XML: usize = 64 * 1024;

/// Most octaves an `feTurbulence` adds up.
pub const MAX_OCTAVES: u32 = 10;

/// Largest `feConvolveMatrix` kernel, in cells along a side.
pub const MAX_KERNEL: usize = 9;

/// A length of a filter region or primitive subregion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    /// In user units.
    User(f64),
    /// A fraction of the object's bounding box (its width for x and width, its height for y and
    /// height).
    Box(f64),
}

/// Where a primitive takes its pixels from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The object as drawn.
    SourceGraphic,
    /// Its alpha channel, black.
    SourceAlpha,
    /// Inputs Splinx has no pixels for (`BackgroundImage`, `BackgroundAlpha`, `FillPaint`,
    /// `StrokePaint`): transparent black.
    Transparent,
    /// The result of the primitive at this index.
    Result(usize),
}

/// `feBlend`'s modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendOp {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// `feComposite`'s operators.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompositeOp {
    Over,
    In,
    Out,
    Atop,
    Xor,
    Lighter,
    /// `k1·i1·i2 + k2·i1 + k3·i2 + k4`, on premultiplied values.
    Arithmetic([f32; 4]),
}

/// A transfer function of `feComponentTransfer`.
#[derive(Clone, Debug, PartialEq)]
pub enum Transfer {
    Identity,
    Table(Vec<f32>),
    Discrete(Vec<f32>),
    Linear { slope: f32, intercept: f32 },
    Gamma { amplitude: f32, exponent: f32, offset: f32 },
}

impl Transfer {
    /// The function at `c` (0..1), clamped to 0..1.
    pub fn apply(&self, c: f32) -> f32 {
        let v = match self {
            Transfer::Identity => c,
            Transfer::Table(t) if t.len() >= 2 => {
                let n = (t.len() - 1) as f32;
                let k = ((c * n).floor() as usize).min(t.len() - 2);
                t[k] + (c * n - k as f32) * (t[k + 1] - t[k])
            }
            Transfer::Table(t) | Transfer::Discrete(t) if t.len() == 1 => t[0],
            Transfer::Table(_) => c,
            Transfer::Discrete(t) if t.is_empty() => c,
            Transfer::Discrete(t) => t[((c * t.len() as f32).floor() as usize).min(t.len() - 1)],
            Transfer::Linear { slope, intercept } => slope * c + intercept,
            Transfer::Gamma { amplitude, exponent, offset } => amplitude * c.max(0.0).powf(*exponent) + offset,
        };
        v.clamp(0.0, 1.0)
    }
}

/// `feConvolveMatrix`'s and `feGaussianBlur`'s edge modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Duplicate,
    Wrap,
    None,
}

/// An `feConvolveMatrix`.
#[derive(Clone, Debug, PartialEq)]
pub struct Convolve {
    /// Columns and rows.
    pub order: (usize, usize),
    /// Row by row, as written (the renderer flips it, as the specification says).
    pub kernel: Vec<f32>,
    pub divisor: f32,
    pub bias: f32,
    /// The target cell (column, row).
    pub target: (usize, usize),
    pub edge: Edge,
    pub preserve_alpha: bool,
    /// The distance between cells, in user units.
    pub unit: (f64, f64),
}

/// The light source of a lighting primitive, in user space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// Degrees.
    Distant {
        azimuth: f64,
        elevation: f64,
    },
    Point {
        x: f64,
        y: f64,
        z: f64,
    },
    Spot {
        x: f64,
        y: f64,
        z: f64,
        at: (f64, f64, f64),
        exponent: f64,
        cone: Option<f64>,
    },
}

/// `feDiffuseLighting` and `feSpecularLighting`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    pub specular: bool,
    pub surface_scale: f64,
    /// `diffuseConstant` or `specularConstant`.
    pub constant: f64,
    /// `specularExponent` (1..128).
    pub exponent: f64,
    /// `lighting-color`, sRGB 0..1.
    pub color: [f32; 3],
    pub light: Light,
    /// The distance between the normal's samples, in user units.
    pub unit: (f64, f64),
}

/// `feTurbulence`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turbulence {
    pub base: (f64, f64),
    pub octaves: u32,
    pub seed: i32,
    pub stitch: bool,
    /// `fractalNoise` rather than `turbulence`.
    pub fractal: bool,
}

/// What a primitive does. Lengths are in primitive units: user units, or fractions of the
/// object's box with `primitiveUnits="objectBoundingBox"`.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Blend(BlendOp),
    /// A 4×5 matrix, row by row (`matrix`, `saturate`, `hueRotate` and `luminanceToAlpha` all
    /// become one).
    ColorMatrix([f32; 20]),
    /// Red, green, blue, alpha.
    ComponentTransfer(Box<[Transfer; 4]>),
    Composite(CompositeOp),
    ConvolveMatrix(Box<Convolve>),
    /// Channels as indices (0 red … 3 alpha).
    DisplacementMap {
        scale: f64,
        x: usize,
        y: usize,
    },
    /// Colour sRGB 0..1 with its opacity.
    DropShadow {
        dx: f64,
        dy: f64,
        sx: f64,
        sy: f64,
        color: [f32; 4],
    },
    /// Colour sRGB 0..1 with its opacity.
    Flood([f32; 4]),
    GaussianBlur {
        sx: f64,
        sy: f64,
    },
    /// `feImage`: read, not drawn (transparent).
    Image,
    /// `feMerge`: the inputs, bottom first.
    Merge,
    Morphology {
        dilate: bool,
        rx: f64,
        ry: f64,
    },
    Offset {
        dx: f64,
        dy: f64,
    },
    Tile,
    Turbulence(Turbulence),
    Lighting(Box<Lighting>),
}

/// One filter primitive.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    pub kind: Kind,
    /// `in`, then `in2` (`feMerge`: its nodes). Primitives without inputs (`feFlood`,
    /// `feTurbulence`, `feImage`) have none.
    pub inputs: Vec<Input>,
    /// x, y, width, height of its subregion, where given.
    pub subregion: [Option<Len>; 4],
    /// Computes in linear RGB (`color-interpolation-filters`, `linearRGB` by default).
    pub linear: bool,
}

/// A parsed `<filter>` element.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    /// Its `id`.
    pub name: String,
    /// x, y, width, height (default −10 %, −10 %, 120 %, 120 % of the box).
    pub region: [Len; 4],
    /// `primitiveUnits="objectBoundingBox"`.
    pub box_units: bool,
    pub primitives: Vec<Primitive>,
    /// The element as Splinx writes it: known elements and attributes only, `style` properties as
    /// attributes, on one line.
    pub xml: String,
}

/// The elements a filter may hold, and their children.
const PRIMITIVES: [&str; 17] = [
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDropShadow",
    "feFlood",
    "feGaussianBlur",
    "feImage",
    "feMerge",
    "feMorphology",
    "feOffset",
    "feSpecularLighting",
    "feTile",
    "feTurbulence",
];
const CHILDREN: [&str; 8] = ["feFuncR", "feFuncG", "feFuncB", "feFuncA", "feMergeNode", "feDistantLight", "fePointLight", "feSpotLight"];

/// The attributes kept when a filter is written ([`Filter::xml`]).
const ATTRIBUTES: &[&str] = &[
    "x",
    "y",
    "width",
    "height",
    "filterUnits",
    "primitiveUnits",
    "color-interpolation-filters",
    "in",
    "in2",
    "result",
    "mode",
    "type",
    "values",
    "operator",
    "k1",
    "k2",
    "k3",
    "k4",
    "order",
    "kernelMatrix",
    "divisor",
    "bias",
    "targetX",
    "targetY",
    "edgeMode",
    "kernelUnitLength",
    "preserveAlpha",
    "surfaceScale",
    "diffuseConstant",
    "specularConstant",
    "specularExponent",
    "lighting-color",
    "scale",
    "xChannelSelector",
    "yChannelSelector",
    "dx",
    "dy",
    "stdDeviation",
    "flood-color",
    "flood-opacity",
    "radius",
    "baseFrequency",
    "numOctaves",
    "seed",
    "stitchTiles",
    "tableValues",
    "slope",
    "intercept",
    "amplitude",
    "exponent",
    "offset",
    "azimuth",
    "elevation",
    "z",
    "pointsAtX",
    "pointsAtY",
    "pointsAtZ",
    "limitingConeAngle",
    "color",
];

/// `style` properties a filter keeps, written as attributes.
const STYLE_PROPERTIES: [&str; 5] = ["color", "color-interpolation-filters", "flood-color", "flood-opacity", "lighting-color"];

/// An element's value for `name`: its attribute, else the property of its `style` attribute.
fn attr<'a>(n: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    if let Some(v) = n.attribute(name) {
        return Some(v.trim());
    }
    if !STYLE_PROPERTIES.contains(&name) {
        return None;
    }
    let style = n.attribute("style")?;
    style.split(';').filter_map(|d| d.split_once(':')).find(|(k, _)| k.trim() == name).map(|(_, v)| v.trim())
}

/// `v` as an SVG number list.
fn numbers(v: &str) -> Option<Vec<f64>> {
    svgtypes::NumberListParser::from(v).collect::<Result<Vec<f64>, _>>().ok().filter(|n| n.iter().all(|x| x.is_finite()))
}

fn number(n: roxmltree::Node, name: &str, default: f64) -> f64 {
    attr(n, name).and_then(numbers).and_then(|v| v.first().copied()).unwrap_or(default)
}

/// A pair like `stdDeviation="2 3"` (one number: both).
fn pair(n: roxmltree::Node, name: &str, default: f64) -> (f64, f64) {
    match attr(n, name).and_then(numbers).as_deref() {
        Some([a]) => (*a, *a),
        Some([a, b, ..]) => (*a, *b),
        _ => (default, default),
    }
}

/// The colour property `name` of `n` (sRGB 0..1 and its alpha), `currentColor` from `color`.
fn color(n: roxmltree::Node, name: &str, default: [f32; 4]) -> [f32; 4] {
    let Some(v) = attr(n, name) else { return default };
    let v = if v.eq_ignore_ascii_case("currentColor") { attr(n, "color").unwrap_or("black") } else { v };
    match v.parse::<svgtypes::Color>() {
        Ok(c) => [c.red, c.green, c.blue, c.alpha].map(|x| x as f32 / 255.0),
        Err(_) => default,
    }
}

/// The opacity property `name` (a number or a percentage), 0..1.
fn opacity(n: roxmltree::Node, name: &str) -> f32 {
    let Some(v) = attr(n, name) else { return 1.0 };
    let o = match v.strip_suffix('%') {
        Some(p) => p.trim().parse::<f64>().map(|p| p / 100.0),
        None => v.parse::<f64>(),
    };
    o.ok().filter(|o| o.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0) as f32
}

/// A region or subregion length: a fraction or percentage of the box, or (in user space) a number
/// or an absolute length in user units. Anything unreadable is `None`.
fn length(v: Option<&str>, user: bool) -> Option<Len> {
    let v = v?.trim();
    if let Some(p) = v.strip_suffix('%') {
        return p.trim().parse::<f64>().ok().filter(|p| p.is_finite()).map(|p| Len::Box(p / 100.0));
    }
    let split = v.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(v.len());
    let (number, unit) = v.split_at(split);
    let number = number.parse::<f64>().ok().filter(|n| n.is_finite())?;
    if !user {
        return unit.trim().is_empty().then_some(Len::Box(number));
    }
    let per = match unit.trim() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    };
    Some(Len::User(number * per))
}

/// `v` written as an XML attribute value.
fn escaped(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The filter element `f` as Splinx writes it, named `id`: known elements and attributes only.
fn rebuilt(f: roxmltree::Node, id: &str) -> String {
    fn write(n: roxmltree::Node, id: Option<&str>, out: &mut String) {
        let tag = n.tag_name().name();
        out.push('<');
        out.push_str(tag);
        if let Some(id) = id {
            out.push_str(&format!(" id=\"{}\"", escaped(id)));
        }
        for a in ATTRIBUTES {
            if let Some(v) = attr(n, a) {
                out.push_str(&format!(" {a}=\"{}\"", escaped(v)));
            }
        }
        let kids: Vec<_> = n
            .children()
            .filter(|c| c.is_element() && (PRIMITIVES.contains(&c.tag_name().name()) || CHILDREN.contains(&c.tag_name().name())))
            .collect();
        if kids.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for k in kids {
            write(k, None, out);
        }
        out.push_str(&format!("</{tag}>"));
    }
    let mut out = String::new();
    write(f, Some(id), &mut out);
    out
}

/// The first `<filter>` element of `doc`.
fn filter_element<'a, 'i>(doc: &'a roxmltree::Document<'i>) -> Option<roxmltree::Node<'a, 'i>> {
    doc.descendants().find(|n| n.is_element() && n.tag_name().name() == "filter")
}

/// Read `xml`, one `<filter>` element (or an SVG file: its first one), into a [`Filter`].
pub fn parse(xml: &str) -> Result<Filter, String> {
    if xml.len() > MAX_XML {
        return Err(format!("the filter is longer than {} KB", MAX_XML / 1024));
    }
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("not valid XML: {e}"))?;
    let f = filter_element(&doc).ok_or("no <filter> element")?;
    read_filter(f)
}

fn read_filter(f: roxmltree::Node) -> Result<Filter, String> {
    let name = f.attribute("id").map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Untitled").to_string();
    let user = attr(f, "filterUnits") == Some("userSpaceOnUse");
    let box_units = attr(f, "primitiveUnits") == Some("objectBoundingBox");
    let region = [("x", -0.1), ("y", -0.1), ("width", 1.2), ("height", 1.2)].map(|(k, d)| length(attr(f, k), user).unwrap_or(Len::Box(d)));
    let linear_default = attr(f, "color-interpolation-filters") != Some("sRGB");
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut primitives: Vec<Primitive> = vec![];
    for n in f.children().filter(|c| c.is_element()) {
        let tag = n.tag_name().name();
        if !PRIMITIVES.contains(&tag) {
            continue;
        }
        if primitives.len() == MAX_PRIMITIVES {
            return Err(format!("more than {MAX_PRIMITIVES} primitives"));
        }
        let i = primitives.len();
        let previous = if i == 0 { Input::SourceGraphic } else { Input::Result(i - 1) };
        let input = |v: Option<&str>| match v.map(str::trim) {
            None | Some("") => previous,
            Some("SourceGraphic") => Input::SourceGraphic,
            Some("SourceAlpha") => Input::SourceAlpha,
            Some("BackgroundImage" | "BackgroundAlpha" | "FillPaint" | "StrokePaint") => Input::Transparent,
            Some(name) => names.get(name).map_or(previous, |&k| Input::Result(k)),
        };
        let in1 = input(attr(n, "in"));
        let in2 = input(attr(n, "in2"));
        let (kind, inputs) = match tag {
            "feBlend" => (Kind::Blend(blend_op(attr(n, "mode").unwrap_or("normal"))), vec![in1, in2]),
            "feColorMatrix" => (Kind::ColorMatrix(color_matrix(n)), vec![in1]),
            "feComponentTransfer" => {
                let func = |t: &str| n.children().filter(|c| c.tag_name().name() == t).last().map_or(Transfer::Identity, transfer);
                (Kind::ComponentTransfer(Box::new([func("feFuncR"), func("feFuncG"), func("feFuncB"), func("feFuncA")])), vec![in1])
            }
            "feComposite" => (Kind::Composite(composite_op(n)), vec![in1, in2]),
            "feConvolveMatrix" => match convolve(n) {
                Some(c) => (Kind::ConvolveMatrix(Box::new(c)), vec![in1]),
                // An unusable kernel: the primitive is in error and its result transparent.
                None => (Kind::Image, vec![]),
            },
            "feDiffuseLighting" | "feSpecularLighting" => match lighting(n, tag == "feSpecularLighting") {
                Some(l) => (Kind::Lighting(Box::new(l)), vec![in1]),
                None => (Kind::Image, vec![]),
            },
            "feDisplacementMap" => {
                let ch = |k: &str| match attr(n, k) {
                    Some("R") => 0,
                    Some("G") => 1,
                    Some("B") => 2,
                    _ => 3,
                };
                (Kind::DisplacementMap { scale: number(n, "scale", 0.0), x: ch("xChannelSelector"), y: ch("yChannelSelector") }, vec![in1, in2])
            }
            "feDropShadow" => {
                let (sx, sy) = pair(n, "stdDeviation", 2.0);
                let mut c = color(n, "flood-color", [0.0, 0.0, 0.0, 1.0]);
                c[3] *= opacity(n, "flood-opacity");
                (Kind::DropShadow { dx: number(n, "dx", 2.0), dy: number(n, "dy", 2.0), sx: sx.max(0.0), sy: sy.max(0.0), color: c }, vec![in1])
            }
            "feFlood" => {
                let mut c = color(n, "flood-color", [0.0, 0.0, 0.0, 1.0]);
                c[3] *= opacity(n, "flood-opacity");
                (Kind::Flood(c), vec![])
            }
            "feGaussianBlur" => {
                let (sx, sy) = pair(n, "stdDeviation", 0.0);
                (Kind::GaussianBlur { sx: sx.max(0.0), sy: sy.max(0.0) }, vec![in1])
            }
            "feImage" => (Kind::Image, vec![]),
            "feMerge" => {
                let nodes: Vec<Input> = n.children().filter(|c| c.tag_name().name() == "feMergeNode").map(|m| input(attr(m, "in"))).collect();
                (Kind::Merge, nodes)
            }
            "feMorphology" => {
                let (rx, ry) = pair(n, "radius", 0.0);
                (Kind::Morphology { dilate: attr(n, "operator") == Some("dilate"), rx: rx.max(0.0), ry: ry.max(0.0) }, vec![in1])
            }
            "feOffset" => (Kind::Offset { dx: number(n, "dx", 0.0), dy: number(n, "dy", 0.0) }, vec![in1]),
            "feTile" => (Kind::Tile, vec![in1]),
            "feTurbulence" => {
                let (bx, by) = pair(n, "baseFrequency", 0.0);
                let t = Turbulence {
                    base: (bx.max(0.0), by.max(0.0)),
                    octaves: number(n, "numOctaves", 1.0).clamp(0.0, MAX_OCTAVES as f64) as u32,
                    seed: number(n, "seed", 0.0).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32,
                    stitch: attr(n, "stitchTiles") == Some("stitch"),
                    fractal: attr(n, "type") == Some("fractalNoise"),
                };
                (Kind::Turbulence(t), vec![])
            }
            _ => continue,
        };
        let subregion = [("x", 0), ("y", 1), ("width", 2), ("height", 3)].map(|(k, _)| length(attr(n, k), !box_units));
        let linear = match attr(n, "color-interpolation-filters") {
            Some("sRGB") => false,
            Some("linearRGB") => true,
            _ => linear_default,
        };
        if let Some(r) = attr(n, "result").filter(|r| !r.is_empty()) {
            names.insert(r, i);
        }
        primitives.push(Primitive { kind, inputs, subregion, linear });
    }
    if primitives.is_empty() {
        return Err("the filter has no primitives".into());
    }
    Ok(Filter { xml: rebuilt(f, &name), name, region, box_units, primitives })
}

fn blend_op(mode: &str) -> BlendOp {
    match mode {
        "multiply" => BlendOp::Multiply,
        "screen" => BlendOp::Screen,
        "overlay" => BlendOp::Overlay,
        "darken" => BlendOp::Darken,
        "lighten" => BlendOp::Lighten,
        "color-dodge" => BlendOp::ColorDodge,
        "color-burn" => BlendOp::ColorBurn,
        "hard-light" => BlendOp::HardLight,
        "soft-light" => BlendOp::SoftLight,
        "difference" => BlendOp::Difference,
        "exclusion" => BlendOp::Exclusion,
        "hue" => BlendOp::Hue,
        "saturation" => BlendOp::Saturation,
        "color" => BlendOp::Color,
        "luminosity" => BlendOp::Luminosity,
        _ => BlendOp::Normal,
    }
}

fn composite_op(n: roxmltree::Node) -> CompositeOp {
    match attr(n, "operator") {
        Some("in") => CompositeOp::In,
        Some("out") => CompositeOp::Out,
        Some("atop") => CompositeOp::Atop,
        Some("xor") => CompositeOp::Xor,
        Some("lighter") => CompositeOp::Lighter,
        Some("arithmetic") => CompositeOp::Arithmetic(["k1", "k2", "k3", "k4"].map(|k| number(n, k, 0.0) as f32)),
        _ => CompositeOp::Over,
    }
}

/// The identity as a 4×5 matrix.
const IDENTITY: [f32; 20] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn color_matrix(n: roxmltree::Node) -> [f32; 20] {
    let values = attr(n, "values").and_then(numbers);
    match attr(n, "type").unwrap_or("matrix") {
        "saturate" => {
            let s = values.and_then(|v| v.first().copied()).unwrap_or(1.0) as f32;
            [
                0.213 + 0.787 * s,
                0.715 - 0.715 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 + 0.285 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 - 0.715 * s,
                0.072 + 0.928 * s,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        "hueRotate" => {
            let a = values.and_then(|v| v.first().copied()).unwrap_or(0.0).to_radians();
            let (c, s) = (a.cos() as f32, a.sin() as f32);
            [
                0.213 + c * 0.787 - s * 0.213,
                0.715 - c * 0.715 - s * 0.715,
                0.072 - c * 0.072 + s * 0.928,
                0.0,
                0.0,
                0.213 - c * 0.213 + s * 0.143,
                0.715 + c * 0.285 + s * 0.140,
                0.072 - c * 0.072 - s * 0.283,
                0.0,
                0.0,
                0.213 - c * 0.213 - s * 0.787,
                0.715 - c * 0.715 + s * 0.715,
                0.072 + c * 0.928 + s * 0.072,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        "luminanceToAlpha" => {
            let mut m = [0.0f32; 20];
            m[15..18].copy_from_slice(&[0.2125, 0.7154, 0.0721]);
            m
        }
        _ => match values {
            Some(v) if v.len() == 20 => {
                let mut m = [0.0f32; 20];
                for (o, x) in m.iter_mut().zip(v) {
                    *o = x as f32;
                }
                m
            }
            _ => IDENTITY,
        },
    }
}

fn transfer(n: roxmltree::Node) -> Transfer {
    let list = || attr(n, "tableValues").and_then(numbers).unwrap_or_default().into_iter().map(|v| v as f32).collect::<Vec<f32>>();
    let f = |k: &str, d: f64| number(n, k, d) as f32;
    match attr(n, "type") {
        Some("table") => Transfer::Table(list()),
        Some("discrete") => Transfer::Discrete(list()),
        Some("linear") => Transfer::Linear { slope: f("slope", 1.0), intercept: f("intercept", 0.0) },
        Some("gamma") => Transfer::Gamma { amplitude: f("amplitude", 1.0), exponent: f("exponent", 1.0), offset: f("offset", 0.0) },
        _ => Transfer::Identity,
    }
}

/// `kernelUnitLength`, one user unit when absent or not positive.
fn kernel_unit(n: roxmltree::Node) -> (f64, f64) {
    let (x, y) = pair(n, "kernelUnitLength", 1.0);
    (if x > 0.0 { x } else { 1.0 }, if y > 0.0 { y } else { 1.0 })
}

fn convolve(n: roxmltree::Node) -> Option<Convolve> {
    let (ox, oy) = pair(n, "order", 3.0);
    let ok = |v: f64| v >= 1.0 && v.fract() == 0.0 && v as usize <= MAX_KERNEL;
    if !ok(ox) || !ok(oy) {
        return None;
    }
    let (cols, rows) = (ox as usize, oy as usize);
    let kernel: Vec<f32> = attr(n, "kernelMatrix").and_then(numbers)?.into_iter().map(|v| v as f32).collect();
    if kernel.len() != cols * rows {
        return None;
    }
    let sum: f32 = kernel.iter().sum();
    let divisor = match attr(n, "divisor").and_then(numbers).and_then(|v| v.first().copied()) {
        Some(d) if d != 0.0 => d as f32,
        _ if sum != 0.0 => sum,
        _ => 1.0,
    };
    let target = |k: &str, size: usize| match attr(n, k).and_then(numbers).and_then(|v| v.first().copied()) {
        Some(t) if t >= 0.0 && (t as usize) < size => Some(t as usize),
        Some(_) => None,
        None => Some(size / 2),
    };
    let edge = match attr(n, "edgeMode") {
        Some("wrap") => Edge::Wrap,
        Some("none") => Edge::None,
        _ => Edge::Duplicate,
    };
    Some(Convolve {
        order: (cols, rows),
        kernel,
        divisor,
        bias: number(n, "bias", 0.0) as f32,
        target: (target("targetX", cols)?, target("targetY", rows)?),
        edge,
        preserve_alpha: attr(n, "preserveAlpha") == Some("true"),
        unit: kernel_unit(n),
    })
}

fn lighting(n: roxmltree::Node, specular: bool) -> Option<Lighting> {
    let source = n.children().find(|c| matches!(c.tag_name().name(), "feDistantLight" | "fePointLight" | "feSpotLight"))?;
    let f = |k: &str, d: f64| number(source, k, d);
    let light = match source.tag_name().name() {
        "feDistantLight" => Light::Distant { azimuth: f("azimuth", 0.0), elevation: f("elevation", 0.0) },
        "fePointLight" => Light::Point { x: f("x", 0.0), y: f("y", 0.0), z: f("z", 0.0) },
        _ => Light::Spot {
            x: f("x", 0.0),
            y: f("y", 0.0),
            z: f("z", 0.0),
            at: (f("pointsAtX", 0.0), f("pointsAtY", 0.0), f("pointsAtZ", 0.0)),
            exponent: f("specularExponent", 1.0),
            cone: attr(source, "limitingConeAngle").and_then(numbers).and_then(|v| v.first().copied()),
        },
    };
    let c = color(n, "lighting-color", [1.0; 4]);
    let (constant, exponent) =
        if specular { (number(n, "specularConstant", 1.0), number(n, "specularExponent", 1.0)) } else { (number(n, "diffuseConstant", 1.0), 1.0) };
    if constant < 0.0 || (specular && !(1.0..=128.0).contains(&exponent)) {
        return None;
    }
    Some(Lighting {
        specular,
        surface_scale: number(n, "surfaceScale", 1.0),
        constant,
        exponent,
        color: [c[0], c[1], c[2]],
        light,
        unit: kernel_unit(n),
    })
}

/// `xml` read into a [`Filter`], remembered for the filters seen last ([`parse`] is not cheap,
/// and drawing asks every frame). `None` when it isn't a filter Splinx reads.
pub fn parsed(xml: &str) -> Option<Arc<Filter>> {
    type Memo = Mutex<HashMap<Arc<str>, Option<Arc<Filter>>>>;
    static MEMO: OnceLock<Memo> = OnceLock::new();
    const MAX_REMEMBERED: usize = 512;
    let memo = MEMO.get_or_init(Default::default);
    if let Some(hit) = memo.lock().ok().and_then(|m| m.get(xml).cloned()) {
        return hit;
    }
    let f = parse(xml).ok().map(Arc::new);
    if let Ok(mut m) = memo.lock() {
        if m.len() >= MAX_REMEMBERED {
            m.clear();
        }
        m.insert(Arc::from(xml), f.clone());
    }
    f
}

/// Check `xml` as `svgFilter.define` and the dialogs do: the filter's name when Splinx reads it.
pub fn check(xml: &str) -> Result<String, String> {
    parse(xml).map(|f| f.name)
}

/// `xml` (one filter) renamed `name`, as Splinx writes it.
pub fn with_name(xml: &str, name: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    Some(rebuilt(filter_element(&doc)?, name))
}

/// The `<filter>` elements of an SVG file `svg` (at most `max`): (name, element as Splinx writes
/// it) for those Splinx reads, in document order, and how many others were left out.
pub fn filters_of(svg: &str, max: usize) -> Result<(Vec<(String, String)>, usize), String> {
    let doc = roxmltree::Document::parse(svg).map_err(|e| format!("not valid XML: {e}"))?;
    let (mut found, mut skipped) = (vec![], 0);
    for f in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "filter") {
        match read_filter(f) {
            Ok(filter) if found.len() < max => found.push((filter.name, filter.xml)),
            _ => skipped += 1,
        }
    }
    Ok((found, skipped))
}

/// An `svg.filter` effect, ready to draw: the filter, how many points one of its user units is, and
/// where its user space's origin lies in the document.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgFilterFx {
    pub filter: Arc<Filter>,
    pub scale: f64,
    pub origin: Vec2,
}

impl SvgFilterFx {
    /// The effect's parameters `p`: `xml` (else the default filter named `name`), `scale`
    /// (0.001..1000, 1) and `origin` (`[x, y]` in points). `None` when there's no filter Splinx
    /// reads: the object is then drawn without it.
    pub fn of(p: &Value) -> Option<Self> {
        let xml = match p.get("xml").and_then(Value::as_str).filter(|x| !x.trim().is_empty()) {
            Some(x) => x,
            None => default_filter(text(p, "name", ""))?.xml,
        };
        let filter = parsed(xml)?;
        let at = |i: usize| p.get("origin").and_then(|o| o.get(i)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
        Some(Self { filter, scale: num(p, "scale", 1.0).clamp(1e-3, 1e3), origin: Vec2::new(at(0), at(1)) })
    }

    /// The filter's user space → the document.
    pub fn to_doc(&self) -> Affine {
        Affine::translate(self.origin) * Affine::scale(self.scale)
    }

    /// The object's box `bbox` (document) in user space.
    pub fn user_box(&self, bbox: Rect) -> Rect {
        self.to_doc().inverse().transform_rect_bbox(bbox)
    }

    /// The filter region in the document for an object whose box is `bbox`.
    pub fn region(&self, bbox: Rect) -> Rect {
        let b = self.user_box(bbox);
        let [x, y, w, h] = self.filter.region;
        let at = |l: Len, from: f64, size: f64| match l {
            Len::User(v) => v,
            Len::Box(k) => from + k * size,
        };
        let len = |l: Len, size: f64| match l {
            Len::User(v) => v,
            Len::Box(k) => k * size,
        };
        let (x0, y0) = (at(x, b.x0, b.width()), at(y, b.y0, b.height()));
        let r = Rect::new(x0, y0, x0 + len(w, b.width()).max(0.0), y0 + len(h, b.height()).max(0.0));
        self.to_doc().transform_rect_bbox(r)
    }

    /// How far, in document units, a pixel's value can come from (blurs, offsets, morphology,
    /// displacement, convolution, lighting), for an object whose box is `bbox`: drawing only part
    /// of the region needs this much of the art around it. `None` when every pixel may depend on
    /// any other (`feTile`).
    pub fn reach(&self, bbox: Rect) -> Option<f64> {
        let b = self.user_box(bbox);
        let (kx, ky) = if self.filter.box_units { (b.width(), b.height()) } else { (1.0, 1.0) };
        let mut total = 0.0;
        for p in &self.filter.primitives {
            total += match &p.kind {
                Kind::Tile => return None,
                Kind::GaussianBlur { sx, sy } => 3.0 * (sx * kx).max(sy * ky),
                Kind::DropShadow { dx, dy, sx, sy, .. } => 3.0 * (sx * kx).max(sy * ky) + (dx * kx).abs().max((dy * ky).abs()),
                Kind::Offset { dx, dy } => (dx * kx).abs().max((dy * ky).abs()),
                Kind::Morphology { rx, ry, .. } => (rx * kx).max(ry * ky),
                Kind::DisplacementMap { scale, .. } => scale.abs() * kx.max(ky) / 2.0,
                Kind::ConvolveMatrix(c) => (c.order.0.max(c.order.1) as f64) * c.unit.0.max(c.unit.1),
                Kind::Lighting(l) => 2.0 * l.unit.0.max(l.unit.1),
                _ => 0.0,
            };
        }
        Some(total * self.scale + 1.0)
    }
}
