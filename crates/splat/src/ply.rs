//! A small PLY reader for Gaussian splat point clouds (the 3D Gaussian Splatting layout).
//!
//! Supports `ascii 1.0`, `binary_little_endian 1.0` and `binary_big_endian 1.0`, every PLY scalar
//! type, and elements before or after `vertex` (skipped, list properties included). The vertex
//! element is read as splats:
//!
//! - `x y z`: the centre (required);
//! - `f_dc_0..2`: degree-0 SH colour, shown as `0.5 + C0 · f_dc` (else `red green blue`, 0..255
//!   for integer types or 0..1 for floats; else grey);
//! - `opacity`: a logit, shown as `sigmoid(opacity)` (else `alpha`; else opaque);
//! - `scale_0..2`: log standard deviations (else a small isotropic size from the scene's extent);
//! - `rot_0..3`: the rotation quaternion `w x y z` (else the identity);
//! - `nx ny nz` and the higher-order SH `f_rest_*` are skipped;
//! - every other scalar property (e.g. `f_lang_*`, `language_feature_*`, custom channels) is kept
//!   as a named per-splat attribute.

use std::collections::BTreeMap;

use crate::{MAX_ATTRIBUTES, MAX_SPLATS, Result, SH_C0, SplatError, Splats, push_gaussian, sigmoid};

/// The longest header read.
const MAX_HEADER: usize = 256 * 1024;
const MAX_ELEMENTS: usize = 64;
const MAX_PROPERTIES: usize = 4096;
/// The most list items one list property may hold (skipped elements).
const MAX_LIST: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Encoding {
    Ascii,
    LittleEndian,
    BigEndian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "char" | "int8" => Scalar::I8,
            "uchar" | "uint8" => Scalar::U8,
            "short" | "int16" => Scalar::I16,
            "ushort" | "uint16" => Scalar::U16,
            "int" | "int32" => Scalar::I32,
            "uint" | "uint32" => Scalar::U32,
            "float" | "float32" => Scalar::F32,
            "double" | "float64" => Scalar::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Scalar::I8 | Scalar::U8 => 1,
            Scalar::I16 | Scalar::U16 => 2,
            Scalar::I32 | Scalar::U32 | Scalar::F32 => 4,
            Scalar::F64 => 8,
        }
    }

    fn is_float(self) -> bool {
        matches!(self, Scalar::F32 | Scalar::F64)
    }

    /// The value at the start of `b` (at least `size` bytes).
    fn decode(self, b: &[u8], enc: Encoding) -> Option<f64> {
        let le = enc != Encoding::BigEndian;
        macro_rules! num {
            ($t:ty, $n:literal) => {{
                let a: [u8; $n] = b.get(..$n)?.try_into().ok()?;
                (if le { <$t>::from_le_bytes(a) } else { <$t>::from_be_bytes(a) }) as f64
            }};
        }
        Some(match self {
            Scalar::I8 => num!(i8, 1),
            Scalar::U8 => num!(u8, 1),
            Scalar::I16 => num!(i16, 2),
            Scalar::U16 => num!(u16, 2),
            Scalar::I32 => num!(i32, 4),
            Scalar::U32 => num!(u32, 4),
            Scalar::F32 => num!(f32, 4),
            Scalar::F64 => num!(f64, 8),
        })
    }
}

#[derive(Clone, Debug)]
enum PropType {
    Scalar(Scalar),
    List(Scalar, Scalar),
}

#[derive(Clone, Debug)]
struct Property {
    name: String,
    ty: PropType,
}

#[derive(Clone, Debug)]
struct Element {
    name: String,
    count: usize,
    props: Vec<Property>,
}

struct Header {
    encoding: Encoding,
    elements: Vec<Element>,
    /// Where the body starts.
    body: usize,
}

fn fmt_err(m: impl Into<String>) -> SplatError {
    SplatError::Format(m.into())
}

fn parse_header(bytes: &[u8]) -> Result<Header> {
    if !bytes.starts_with(b"ply") {
        return Err(fmt_err("no `ply` magic"));
    }
    let window = bytes.get(..bytes.len().min(MAX_HEADER)).unwrap_or(bytes);
    let marker = b"end_header";
    let end = window.windows(marker.len()).position(|w| w == marker).ok_or_else(|| fmt_err("no `end_header` in the first 256 KB"))?;
    // The body starts after the end_header line's newline.
    let after = end + marker.len();
    let rest = bytes.get(after..).unwrap_or_default();
    let nl = rest.iter().position(|&b| b == b'\n').ok_or_else(|| SplatError::Truncated("the header never ends".into()))?;
    let body = after + nl + 1;
    let text = std::str::from_utf8(bytes.get(..end).unwrap_or_default()).map_err(|_| fmt_err("the header is not text"))?;
    let mut encoding = None;
    let mut elements: Vec<Element> = Vec::new();
    for (n, line) in text.lines().enumerate().skip(1) {
        let mut t = line.split_whitespace();
        let Some(kw) = t.next() else { continue };
        match kw {
            "format" => {
                encoding = Some(match t.next() {
                    Some("ascii") => Encoding::Ascii,
                    Some("binary_little_endian") => Encoding::LittleEndian,
                    Some("binary_big_endian") => Encoding::BigEndian,
                    other => return Err(fmt_err(format!("unknown format {other:?}"))),
                });
            }
            "comment" | "obj_info" => {}
            "element" => {
                let (Some(name), Some(count)) = (t.next(), t.next()) else {
                    return Err(fmt_err(format!("header line {}: `element NAME COUNT`", n + 1)));
                };
                let count: usize = count.parse().map_err(|_| fmt_err(format!("element `{name}`: bad count `{count}`")))?;
                if elements.len() >= MAX_ELEMENTS {
                    return Err(SplatError::TooLarge(format!("more than {MAX_ELEMENTS} elements")));
                }
                elements.push(Element { name: name.to_string(), count, props: Vec::new() });
            }
            "property" => {
                let el = elements.last_mut().ok_or_else(|| fmt_err("a property before any element"))?;
                if el.props.len() >= MAX_PROPERTIES {
                    return Err(SplatError::TooLarge(format!("more than {MAX_PROPERTIES} properties")));
                }
                let words: Vec<&str> = t.collect();
                let bad = || fmt_err(format!("header line {}: bad property `{line}`", n + 1));
                let prop = match words.as_slice() {
                    ["list", c, i, name] => {
                        Property { name: name.to_string(), ty: PropType::List(Scalar::parse(c).ok_or_else(bad)?, Scalar::parse(i).ok_or_else(bad)?) }
                    }
                    [ty, name] => Property { name: name.to_string(), ty: PropType::Scalar(Scalar::parse(ty).ok_or_else(bad)?) },
                    _ => return Err(bad()),
                };
                el.props.push(prop);
            }
            other => return Err(fmt_err(format!("unknown header keyword `{other}`"))),
        }
    }
    let encoding = encoding.ok_or_else(|| fmt_err("no `format` line"))?;
    Ok(Header { encoding, elements, body })
}

/// What a vertex property feeds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Pos(usize),
    Dc(usize),
    Rgb(usize, bool),
    Alpha(bool),
    Opacity,
    Scale(usize),
    Rot(usize),
    Attr(usize),
    Skip,
}

fn role(name: &str, ty: Scalar, attrs: &mut Vec<String>) -> Role {
    let idx = |prefix: &str, n: usize| name.strip_prefix(prefix).and_then(|s| s.parse::<usize>().ok()).filter(|&i| i < n);
    match name {
        "x" => return Role::Pos(0),
        "y" => return Role::Pos(1),
        "z" => return Role::Pos(2),
        "nx" | "ny" | "nz" => return Role::Skip,
        "opacity" => return Role::Opacity,
        "red" | "r" => return Role::Rgb(0, ty.is_float()),
        "green" | "g" => return Role::Rgb(1, ty.is_float()),
        "blue" | "b" => return Role::Rgb(2, ty.is_float()),
        "alpha" | "a" => return Role::Alpha(ty.is_float()),
        _ => {}
    }
    if let Some(i) = idx("f_dc_", 3) {
        return Role::Dc(i);
    }
    if let Some(i) = idx("scale_", 3) {
        return Role::Scale(i);
    }
    if let Some(i) = idx("rot_", 4) {
        return Role::Rot(i);
    }
    if name.starts_with("f_rest_") || attrs.len() >= MAX_ATTRIBUTES || attrs.iter().any(|a| a == name) {
        return Role::Skip;
    }
    attrs.push(name.to_string());
    Role::Attr(attrs.len() - 1)
}

/// One vertex's raw values, gathered by role.
#[derive(Default, Clone, Copy)]
struct Raw {
    pos: [f32; 3],
    dc: [f32; 3],
    rgb: [f32; 3],
    alpha: f32,
    opacity: f32,
    scale: [f32; 3],
    rot: [f32; 4],
}

fn set(raw: &mut Raw, attr_row: &mut [f32], r: Role, v: f64) {
    let v32 = v as f32;
    let put = |a: &mut [f32], i: usize| {
        if let Some(s) = a.get_mut(i) {
            *s = v32;
        }
    };
    match r {
        Role::Pos(i) => put(&mut raw.pos, i),
        Role::Dc(i) => put(&mut raw.dc, i),
        Role::Rgb(i, float) => {
            if let Some(s) = raw.rgb.get_mut(i) {
                *s = if float { v32 } else { v32 / 255.0 };
            }
        }
        Role::Alpha(float) => raw.alpha = if float { v32 } else { v32 / 255.0 },
        Role::Opacity => raw.opacity = v32,
        Role::Scale(i) => put(&mut raw.scale, i),
        Role::Rot(i) => put(&mut raw.rot, i),
        Role::Attr(i) => put(attr_row, i),
        Role::Skip => {}
    }
}

/// Skip one binary element instance at `at`; returns the new offset.
fn skip_binary(el: &Element, bytes: &[u8], mut at: usize, enc: Encoding) -> Result<usize> {
    let trunc = || SplatError::Truncated(format!("element `{}`", el.name));
    for p in &el.props {
        match p.ty {
            PropType::Scalar(s) => at = at.checked_add(s.size()).ok_or_else(trunc)?,
            PropType::List(c, i) => {
                let n = c.decode(bytes.get(at..).ok_or_else(trunc)?, enc).ok_or_else(trunc)?;
                if !(0.0..=MAX_LIST as f64).contains(&n) {
                    return Err(SplatError::TooLarge(format!("a list of {n} items in `{}`", el.name)));
                }
                at = at.checked_add(c.size() + n as usize * i.size()).ok_or_else(trunc)?;
            }
        }
        if at > bytes.len() {
            return Err(trunc());
        }
    }
    Ok(at)
}

/// PlayCanvas's compressed PLY (SuperSplat's `.compressed.ply`): splats in chunks of 256, each chunk a `chunk` row
/// with its bounds (`min_x` … `max_z`), its log-scale bounds (`min_scale_x` … `max_scale_z`) and, optionally, its
/// colour bounds (`min_r` … `max_b`); each splat a `vertex` row of four u32: position and log scale as 11-10-11-bit
/// fractions of its chunk's bounds, the rotation as "smallest three" (2 bits the largest's index in (w, x, y, z), three
/// 10-bit components ×√2 about ½), the colour RGBA as 8 bits each (the opacity after the sigmoid). An `sh` element of
/// higher SH bands, if any, is skipped. Binary little-endian only.
fn compressed(h: &Header, bytes: &[u8]) -> Result<Splats> {
    if h.encoding != Encoding::LittleEndian {
        return Err(fmt_err("a compressed PLY is binary little-endian"));
    }
    // each element's rows: where they start and how long one is (all scalar properties)
    let mut at = h.body;
    let mut table = Vec::new();
    for el in &h.elements {
        let mut row = 0usize;
        for p in &el.props {
            match p.ty {
                PropType::Scalar(s) => row += s.size(),
                PropType::List(..) => return Err(fmt_err(format!("`{}` has a list property", el.name))),
            }
        }
        table.push((el, at, row));
        at = at
            .checked_add(row.checked_mul(el.count).ok_or_else(|| SplatError::TooLarge(el.name.clone()))?)
            .ok_or_else(|| SplatError::TooLarge(el.name.clone()))?;
    }
    if at > bytes.len() {
        return Err(SplatError::Truncated("the compressed PLY's body".into()));
    }
    // a column of an element by name: f64 per row
    let column = |name: &str, prop: &str| -> Result<Vec<f64>> {
        let (el, start, row) = table.iter().find(|(e, ..)| e.name == name).copied().ok_or_else(|| fmt_err(format!("no `{name}` element")))?;
        let mut off = 0usize;
        let mut found = None;
        for p in &el.props {
            if let PropType::Scalar(s) = p.ty {
                if p.name == prop {
                    found = Some((off, s));
                }
                off += s.size();
            }
        }
        let (off, s) = found.ok_or_else(|| fmt_err(format!("`{name}` has no `{prop}`")))?;
        (0..el.count)
            .map(|i| {
                s.decode(bytes.get(start + i * row + off..).unwrap_or_default(), Encoding::LittleEndian)
                    .ok_or_else(|| SplatError::Truncated(name.into()))
            })
            .collect()
    };
    let n = h.elements.iter().find(|e| e.name == "vertex").map_or(0, |v| v.count);
    if n > MAX_SPLATS {
        return Err(SplatError::TooLarge(format!("{n} splats (at most {MAX_SPLATS})")));
    }
    let chunks = h.elements.iter().find(|e| e.name == "chunk").map_or(0, |c| c.count);
    if chunks != n.div_ceil(256) {
        return Err(fmt_err(format!("{chunks} chunks for {n} splats")));
    }
    let names = [
        "min_x",
        "min_y",
        "min_z",
        "max_x",
        "max_y",
        "max_z",
        "min_scale_x",
        "min_scale_y",
        "min_scale_z",
        "max_scale_x",
        "max_scale_y",
        "max_scale_z",
    ];
    let bounds: Vec<Vec<f64>> = names.iter().map(|p| column("chunk", p)).collect::<Result<_>>()?;
    let colour_bounds: Option<Vec<Vec<f64>>> =
        ["min_r", "min_g", "min_b", "max_r", "max_g", "max_b"].iter().map(|p| column("chunk", p).ok()).collect();
    let [pos, rot, scale, col] = ["packed_position", "packed_rotation", "packed_scale", "packed_color"].map(|p| column("vertex", p));
    let (pos, rot, scale, col) = (pos?, rot?, scale?, col?);
    let unorm = |v: u32, bits: u32| f64::from(v & ((1 << bits) - 1)) / f64::from((1u32 << bits) - 1);
    let p111011 = |v: u32| [unorm(v >> 21, 11), unorm(v >> 11, 10), unorm(v, 11)];
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let mut out = Splats::default();
    for i in 0..n {
        let c = i / 256;
        let b = |k: usize| bounds[k][c];
        let p = p111011(pos[i] as u32);
        let mean = [0, 1, 2].map(|k| lerp(b(k), b(k + 3), p[k]) as f32);
        let s = p111011(scale[i] as u32);
        let sigma = [0, 1, 2].map(|k| lerp(b(k + 6), b(k + 9), s[k]).exp() as f32);
        let r = rot[i] as u32;
        let norm = std::f64::consts::SQRT_2;
        let [a1, a2, a3] = [unorm(r >> 20, 10), unorm(r >> 10, 10), unorm(r, 10)].map(|v| (v - 0.5) * norm);
        let m = (1.0 - (a1 * a1 + a2 * a2 + a3 * a3)).max(0.0).sqrt();
        // (rot_0 … rot_3) = (w, x, y, z), the largest at its index
        let q = match r >> 30 {
            0 => [m, a1, a2, a3],
            1 => [a1, m, a2, a3],
            2 => [a1, a2, m, a3],
            _ => [a1, a2, a3, m],
        };
        let rgba = col[i] as u32;
        let ch = |shift: u32| f64::from((rgba >> shift) & 0xff) / 255.0;
        let raw = [ch(24), ch(16), ch(8)];
        let colour = match &colour_bounds {
            Some(cb) => [0, 1, 2].map(|k| lerp(cb[k][c], cb[k + 3][c], raw[k]) as f32),
            None => raw.map(|v| v as f32),
        };
        crate::push_gaussian(&mut out, mean, sigma, q.map(|v| v as f32), colour, ch(0) as f32);
    }
    Ok(out)
}

/// Read a Gaussian splat PLY (the 3DGS layout, or PlayCanvas's compressed one: [`compressed`]).
pub fn read(bytes: &[u8]) -> Result<Splats> {
    let h = parse_header(bytes)?;
    let packed = h.elements.iter().find(|e| e.name == "vertex").is_some_and(|v| v.props.iter().any(|p| p.name == "packed_position"));
    if packed && h.elements.iter().any(|e| e.name == "chunk") {
        return compressed(&h, bytes);
    }
    let vi = h.elements.iter().position(|e| e.name == "vertex").ok_or_else(|| fmt_err("no `vertex` element"))?;
    let vertex = h.elements.get(vi).ok_or_else(|| fmt_err("no `vertex` element"))?;
    if vertex.count > MAX_SPLATS {
        return Err(SplatError::TooLarge(format!("{} splats (at most {MAX_SPLATS})", vertex.count)));
    }
    let mut attr_names = Vec::new();
    let mut scalars = Vec::with_capacity(vertex.props.len());
    for p in &vertex.props {
        match p.ty {
            PropType::Scalar(s) => scalars.push((s, role(&p.name, s, &mut attr_names))),
            PropType::List(..) => return Err(fmt_err(format!("vertex property `{}` is a list", p.name))),
        }
    }
    let has = |f: &dyn Fn(Role) -> bool| scalars.iter().any(|(_, r)| f(*r));
    for axis in 0..3 {
        if !has(&|r| r == Role::Pos(axis)) {
            return Err(fmt_err(format!("the vertices have no `{}`", ["x", "y", "z"].get(axis).copied().unwrap_or("x"))));
        }
    }
    let (has_dc, has_rgb) = (has(&|r| matches!(r, Role::Dc(_))), has(&|r| matches!(r, Role::Rgb(..))));
    let (has_opacity, has_alpha) = (has(&|r| r == Role::Opacity), has(&|r| matches!(r, Role::Alpha(_))));
    let has_scale = has(&|r| matches!(r, Role::Scale(_)));
    let has_rot = has(&|r| matches!(r, Role::Rot(_)));

    let n = vertex.count;
    let stride: usize = scalars.iter().map(|(s, _)| s.size()).sum();
    let mut raws: Vec<Raw> = Vec::new();
    let mut attrs: Vec<Vec<f32>> = vec![Vec::new(); attr_names.len()];
    let mut row = vec![0.0f32; attr_names.len()];
    fn push(raw: Raw, row: &[f32], raws: &mut Vec<Raw>, attrs: &mut [Vec<f32>]) {
        raws.push(raw);
        for (col, v) in attrs.iter_mut().zip(row) {
            col.push(*v);
        }
    }
    let default_raw = Raw { alpha: 1.0, rgb: [0.5; 3], rot: [1.0, 0.0, 0.0, 0.0], ..Raw::default() };
    match h.encoding {
        Encoding::Ascii => {
            let body = std::str::from_utf8(bytes.get(h.body..).unwrap_or_default()).map_err(|_| fmt_err("the ASCII body is not text"))?;
            let mut lines = body.lines().filter(|l| !l.trim().is_empty());
            for el in h.elements.get(..vi).unwrap_or_default() {
                for _ in 0..el.count {
                    lines.next().ok_or_else(|| SplatError::Truncated(format!("element `{}`", el.name)))?;
                }
            }
            // Untrusted counts: grow as lines arrive rather than reserving up front.
            for k in 0..n {
                let line = lines.next().ok_or_else(|| SplatError::Truncated(format!("vertex {k} of {n}")))?;
                let mut tok = line.split_whitespace();
                let mut raw = default_raw;
                for &(_, r) in &scalars {
                    let t = tok.next().ok_or_else(|| SplatError::Truncated(format!("vertex {k}: too few values")))?;
                    let v: f64 = t.parse().map_err(|_| fmt_err(format!("vertex {k}: `{t}` is not a number")))?;
                    set(&mut raw, &mut row, r, v);
                }
                push(raw, &row, &mut raws, &mut attrs);
            }
        }
        enc => {
            let mut at = h.body;
            for el in h.elements.get(..vi).unwrap_or_default() {
                for _ in 0..el.count {
                    at = skip_binary(el, bytes, at, enc)?;
                }
            }
            let need = n.checked_mul(stride).and_then(|b| b.checked_add(at)).ok_or_else(|| SplatError::TooLarge("vertex data".into()))?;
            if need > bytes.len() {
                return Err(SplatError::Truncated(format!(
                    "{n} vertices of {stride} bytes need {} bytes, the file has {}",
                    need - at,
                    bytes.len().saturating_sub(at)
                )));
            }
            raws.reserve(n);
            for col in attrs.iter_mut() {
                col.reserve(n);
            }
            let data = bytes.get(at..need).unwrap_or_default();
            for rec in data.chunks_exact(stride.max(1)).take(n) {
                let mut raw = default_raw;
                let mut off = 0;
                for &(s, r) in &scalars {
                    if r != Role::Skip {
                        let v = rec.get(off..).and_then(|b| s.decode(b, enc)).unwrap_or(0.0);
                        set(&mut raw, &mut row, r, v);
                    }
                    off += s.size();
                }
                push(raw, &row, &mut raws, &mut attrs);
            }
        }
    }

    let mut s = Splats::default();
    s.means.reserve(raws.len());
    // Without scales: a small isotropic size from the extent of the cloud.
    let fallback_sigma = if has_scale {
        0.0
    } else {
        let tmp = Splats { means: raws.iter().map(|r| r.pos).collect(), opacities: vec![1.0; raws.len()], ..Default::default() };
        tmp.robust_bounds(0.01, 0.99).map_or(0.01, |b| (b.radius() / 400.0).max(1e-6))
    };
    for r in &raws {
        let colour = if has_dc {
            r.dc.map(|d| 0.5 + SH_C0 * d)
        } else if has_rgb {
            r.rgb
        } else {
            [0.5; 3]
        };
        let opacity = if has_opacity {
            sigmoid(r.opacity)
        } else if has_alpha {
            r.alpha
        } else {
            1.0
        };
        let scale = if has_scale { r.scale.map(|v| v.clamp(-30.0, 30.0).exp()) } else { [fallback_sigma; 3] };
        let rot = if has_rot { r.rot } else { [1.0, 0.0, 0.0, 0.0] };
        let pos = r.pos.map(|v| if v.is_finite() { v } else { 0.0 });
        push_gaussian(&mut s, pos, scale, rot, colour, opacity);
    }
    s.attributes = attr_names
        .into_iter()
        .zip(attrs)
        .map(|(k, v)| (k, v.into_iter().map(|x| if x.is_finite() { x } else { 0.0 }).collect()))
        .collect::<BTreeMap<_, _>>();
    Ok(s)
}

/// Write `s` as a binary little-endian 3DGS PLY (degree-0 SH, logit opacity, log scales, with the
/// covariance factored back into scales and a rotation) — for tests and round trips. Attributes are
/// written as extra float properties.
pub fn write_gaussians(
    means: &[[f32; 3]],
    log_scales: &[[f32; 3]],
    rots: &[[f32; 4]],
    f_dc: &[[f32; 3]],
    logits: &[f32],
    attrs: &BTreeMap<String, Vec<f32>>,
) -> Vec<u8> {
    let n = means.len();
    let mut out = format!("ply\nformat binary_little_endian 1.0\nelement vertex {n}\n");
    for p in ["x", "y", "z", "nx", "ny", "nz", "f_dc_0", "f_dc_1", "f_dc_2"] {
        out.push_str(&format!("property float {p}\n"));
    }
    for k in attrs.keys() {
        out.push_str(&format!("property float {k}\n"));
    }
    for p in ["opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"] {
        out.push_str(&format!("property float {p}\n"));
    }
    out.push_str("end_header\n");
    let mut b = out.into_bytes();
    let get3 = |v: &[[f32; 3]], i: usize| v.get(i).copied().unwrap_or_default();
    for i in 0..n {
        let mut vals: Vec<f32> = Vec::new();
        vals.extend(get3(means, i));
        vals.extend([0.0; 3]);
        vals.extend(get3(f_dc, i));
        for v in attrs.values() {
            vals.push(v.get(i).copied().unwrap_or_default());
        }
        vals.push(logits.get(i).copied().unwrap_or_default());
        vals.extend(get3(log_scales, i));
        vals.extend(rots.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]));
        for v in vals {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Vec<u8> {
        let mut attrs = BTreeMap::new();
        attrs.insert("f_lang_0".to_string(), vec![0.25]);
        write_gaussians(&[[1.0, 2.0, 3.0]], &[[0.0, (2.0f32).ln(), (0.5f32).ln()]], &[[1.0, 0.0, 0.0, 0.0]], &[[1.0, 0.0, -1.0]], &[0.0], &attrs)
    }

    #[test]
    fn reads_the_3dgs_layout() {
        let s = read(&one()).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s.means[0], [1.0, 2.0, 3.0]);
        assert!((s.opacities[0] - 0.5).abs() < 1e-6);
        let c = s.colours[0];
        assert!((c[0] - (0.5 + SH_C0)).abs() < 1e-6 && (c[1] - 0.5).abs() < 1e-6 && (c[2] - (0.5 - SH_C0)).abs() < 1e-6, "{c:?}");
        let cov = s.covariances[0];
        assert!((cov[0] - 1.0).abs() < 1e-5 && (cov[3] - 4.0).abs() < 1e-5 && (cov[5] - 0.25).abs() < 1e-5, "{cov:?}");
        assert_eq!(s.attributes.get("f_lang_0"), Some(&vec![0.25]));
        assert_eq!(s.attribute_names(), vec!["f_lang_0".to_string()]);
    }

    #[test]
    fn ascii_and_big_endian_and_foreign_elements() {
        let ascii = b"ply\nformat ascii 1.0\ncomment hi\nelement camera 1\nproperty float fx\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty float confidence\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n7\n0 0 0 255 0 0 0.5\n1 1 1 0 255 0 0.75\n3 0 1 0\n";
        let s = read(ascii).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s.colours[0], [1.0, 0.0, 0.0]);
        assert_eq!(s.opacities, vec![1.0, 1.0]);
        assert_eq!(s.attributes["confidence"], vec![0.5, 0.75]);
        // Without scales, a small isotropic size.
        assert!(s.covariances[0][0] > 0.0 && s.covariances[0][0] == s.covariances[0][3]);
        let mut be = b"ply\nformat binary_big_endian 1.0\nelement junk 1\nproperty list uchar float v\nelement vertex 1\nproperty double x\nproperty float y\nproperty short z\nend_header\n".to_vec();
        be.extend([2u8]);
        be.extend(1.0f32.to_be_bytes());
        be.extend(2.0f32.to_be_bytes());
        be.extend(1.5f64.to_be_bytes());
        be.extend((-2.0f32).to_be_bytes());
        be.extend(7i16.to_be_bytes());
        let s = read(&be).unwrap();
        assert_eq!(s.means, vec![[1.5, -2.0, 7.0]]);
    }

    #[test]
    fn bad_files_are_errors() {
        let good = one();
        for cut in [3, 20, good.len() - 1] {
            assert!(read(&good[..cut]).is_err(), "cut at {cut}");
        }
        assert!(matches!(
            read(b"ply\nformat binary_little_endian 1.0\nelement vertex 99999999999\nproperty float x\nend_header\n"),
            Err(SplatError::TooLarge(_))
        ));
        assert!(read(b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float q\nend_header\n1\n").is_err());
        assert!(
            read(b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nend_header\n1 2 nope\n").is_err()
        );
        assert!(read(b"ply\nformat utf9 1.0\nend_header\n").is_err());
    }
}
