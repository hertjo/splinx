//! 3D models read from files: Wavefront OBJ and Stanford PLY (text and binary), simplified to a face
//! budget and turned into a [`Mesh`].
//!
//! - [`Model::parse`] reads either format into indexed triangles (polygons fanned), with the file's
//!   texture coordinates when it has them. Input is untrusted: counts are capped, indices checked and
//!   non-finite numbers dropped.
//! - [`Model::simplify`] collapses edges by quadric error (Garland & Heckbert, 1997) until the model
//!   has at most a given number of triangles: each vertex carries the summed squared distances to the
//!   planes of its triangles, every edge is collapsed to the point that keeps that error least, cheapest
//!   first; collapses that would flip a triangle are skipped and open edges are held in place by planes
//!   at right angles to them, so holes keep their outline.
//! - [`Model::mesh`] places it in the document's space (y down: the model's up is the page's up), with
//!   every face's normal pointing out of the solid.

use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::mesh::{Face, Island, Mesh, Part};
use crate::{P2, V3, sub, unit};

/// At most this many vertices and triangles are read from a file.
pub const MAX_READ: usize = 2_000_000;

/// A model as indexed triangles in its own units (y up, as model files are written).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub positions: Vec<V3>,
    pub triangles: Vec<[usize; 3]>,
    /// The file's texture coordinates per corner of each triangle (0–1, v up), when it has them.
    pub uvs: Option<Vec<[P2; 3]>>,
    /// A colour per vertex (sRGB, 0–1), when the file has them: an OBJ's `v x y z r g b`, a PLY's
    /// `red green blue`. They colour the solid instead of its fill, ray traced and drawn as faces.
    pub colors: Option<Vec<[f64; 3]>>,
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Model {
    /// Read an OBJ or PLY file (told apart by its first bytes).
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let m =
            if bytes.starts_with(b"ply") { parse_ply(bytes)? } else { parse_obj(std::str::from_utf8(bytes).map_err(|_| "not an OBJ or PLY file")?)? };
        if m.triangles.is_empty() {
            return Err("the model has no faces".into());
        }
        Ok(m)
    }

    /// The bounding box (min, max).
    pub fn bounds(&self) -> Option<(V3, V3)> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for t in &self.triangles {
            for &i in t {
                let p = self.positions[i];
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }

    /// Simplify to at most `budget` triangles (quadric edge collapse). File texture coordinates are
    /// dropped when the model is simplified (they no longer match its corners): it is unwrapped instead.
    /// Vertex colours are kept: two vertices merging average theirs.
    pub fn simplify(&mut self, budget: usize) {
        if self.triangles.len() <= budget || budget < 4 {
            return;
        }
        self.uvs = None;
        simplify(self, budget);
    }

    /// Has the surface an inside and an outside? Not when neighbouring triangles disagree about which side is out (two
    /// triangles run along their common edge the same way), however they are turned: a Klein bottle, a Möbius band, a
    /// file wound carelessly. Hiding the faces turned away would then hide faces in plain view, so both sides are drawn.
    fn has_inside(&self) -> bool {
        // by place, not by index: files often repeat a vertex along a seam
        let mut ids: HashMap<[u64; 3], u32> = HashMap::with_capacity(self.positions.len());
        let id: Vec<u32> = self
            .positions
            .iter()
            .map(|p| {
                let next = ids.len() as u32;
                *ids.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(next)
            })
            .collect();
        let mut seen: HashSet<(u32, u32)> = HashSet::with_capacity(self.triangles.len() * 3);
        self.triangles.iter().all(|t| {
            let c = t.map(|v| id.get(v).copied().unwrap_or(u32::MAX));
            // (a triangle folded flat has no sides)
            if c[0] == c[1] || c[1] == c[2] || c[0] == c[2] {
                return true;
            }
            (0..3).all(|k| seen.insert((c[k], c[(k + 1) % 3])))
        })
    }

    /// The model as a solid in the document's space: y turned down (the model's up stays up on the page),
    /// scaled by `scale` about its centre and moved to `center`; every face's normal out of the solid.
    pub fn mesh(&self, scale: f64, center: V3) -> Mesh {
        let Some((lo, hi)) = self.bounds() else { return Mesh::default() };
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let place = |p: V3| [center[0] + (p[0] - mid[0]) * scale, center[1] - (p[1] - mid[1]) * scale, center[2] + (p[2] - mid[2]) * scale];
        // Turning y down mirrors the model (the page's axes are left-handed), which turns its faces' winding
        // inside out: the winding is kept and the normals worked out from it are flipped once for the whole
        // model, by the sign of its volume (positive with normals pointing out).
        let pts: Vec<V3> = self.positions.iter().map(|p| place(*p)).collect();
        let raw = |t: &[usize; 3]| cross(sub(pts[t[1]], pts[t[0]]), sub(pts[t[2]], pts[t[0]]));
        let volume: f64 = self.triangles.iter().map(|t| dot(pts[t[0]], raw(t))).sum();
        let out = if volume >= 0.0 { 1.0 } else { -1.0 };
        let mut faces = Vec::with_capacity(self.triangles.len());
        let mut vertex_colors = vec![];
        let colors = self.colors.as_ref().filter(|c| c.len() == self.positions.len());
        for (k, t) in self.triangles.iter().enumerate() {
            let Some(n) = unit(raw(t)) else { continue };
            let contour = vec![pts[t[0]], pts[t[1]], pts[t[2]]];
            // the file's UVs in points (the model's size across), v down as on the page
            let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) * scale;
            let uv = match &self.uvs {
                Some(uvs) => vec![uvs[k].iter().map(|q| [q[0] * size, (1.0 - q[1]) * size]).collect()],
                None => vec![vec![[0.0; 2]; 3]],
            };
            faces.push(Face { contours: vec![contour], normal: [n[0] * out, n[1] * out, n[2] * out], part: Part::Side, uv, island: Island::Surface });
            if let Some(c) = colors {
                vertex_colors.push(vec![vec![c[t[0]], c[t[1]], c[t[2]]]]);
            }
        }
        // a model's own UVs may run either way round: they are the file's
        Mesh { faces, closed: self.has_inside(), vertex_normals: vec![], vertex_colors, concave: false }
    }
}

/// The texture space of an anchored model ([`Model::mesh_anchored`]): its file's 0–1 texture coordinates span this
/// many points (Map Art placed on it, and an image texture, use it).
pub const UV_SPAN: f64 = 512.0;

impl Model {
    /// The model as a solid at its own place and size: each point p becomes `points_per_unit` · A p, A the map of the file's axes
    /// onto the scene's ([`crate::gltf::space::Axes`]), with nothing centred or fitted (a glTF scene's member, its
    /// local origin at the scene's origin). The file's triangles are front-facing counter-clockwise in its right-handed
    /// space, so each face's outward normal is A n with n = (b − a) × (c − a) worked out in the file's space (exact for
    /// open surfaces too). Texture coordinates span [`UV_SPAN`] points, v down as in the file's image.
    pub fn mesh_anchored(&self, axes: crate::gltf::space::Axes, points_per_unit: f64) -> Mesh {
        let k = if points_per_unit.is_finite() && points_per_unit > 0.0 { points_per_unit } else { 1.0 };
        let pts: Vec<V3> = self.positions.iter().map(|p| axes.map(*p).map(|v| v * k)).collect();
        let colors = self.colors.as_ref().filter(|c| c.len() == self.positions.len());
        let mut faces = Vec::with_capacity(self.triangles.len());
        let mut vertex_colors = vec![];
        for (k, t) in self.triangles.iter().enumerate() {
            let (Some(a), Some(b), Some(c)) = (self.positions.get(t[0]), self.positions.get(t[1]), self.positions.get(t[2])) else { continue };
            let Some(n) = unit(cross(sub(*b, *a), sub(*c, *a))) else { continue };
            let contour = t.iter().filter_map(|i| pts.get(*i).copied()).collect();
            let uv = match self.uvs.as_ref().and_then(|u| u.get(k)) {
                Some(q) => vec![q.iter().map(|q| [q[0] * UV_SPAN, (1.0 - q[1]) * UV_SPAN]).collect()],
                None => vec![vec![[0.0; 2]; 3]],
            };
            faces.push(Face { contours: vec![contour], normal: axes.map(n), part: Part::Side, uv, island: Island::Surface });
            if let Some(c) = colors {
                vertex_colors.push(vec![t.iter().map(|i| c.get(*i).copied().unwrap_or([0.8; 3])).collect()]);
            }
        }
        // A small member is ordered face by face (where two triangles' pictures overlap, the farther one there is
        // painted first), which an order by the faces' middles gets wrong where a long face reaches past a short one
        // (a book's board over its pages); a large one keeps the order by middles, whose cost grows with its faces.
        let concave = faces.len() <= ORDERED_FACES;
        Mesh { faces, closed: true, vertex_normals: vec![], vertex_colors, concave }
    }
}

/// The most triangles a scene member ([`Model::mesh_anchored`]) may have to be painted face by face in depth order.
pub const ORDERED_FACES: usize = 2048;

/// Vertex colours as read, made 0–1: bytes (any above 1) are divided by 255; non-finite ones are grey.
fn unit_colors(mut c: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    let bytes = c.iter().flatten().any(|v| *v > 1.0 + 1e-9);
    for rgb in &mut c {
        for v in rgb.iter_mut() {
            *v = if v.is_finite() { (if bytes { *v / 255.0 } else { *v }).clamp(0.0, 1.0) } else { 0.5 };
        }
    }
    c
}

// ---------------------------------------------------------------- OBJ

fn parse_obj(text: &str) -> Result<Model, String> {
    let mut positions: Vec<V3> = vec![];
    let mut texcoords: Vec<P2> = vec![];
    let mut triangles: Vec<[usize; 3]> = vec![];
    let mut corner_uvs: Vec<[Option<usize>; 3]> = vec![];
    let mut colors: Vec<Option<[f64; 3]>> = vec![];
    // OBJ indices are 1-based, negative ones count back from the last vertex read
    let index = |s: &str, len: usize| -> Option<usize> {
        let i: i64 = s.parse().ok()?;
        let i = if i < 0 { len as i64 + i } else { i - 1 };
        usize::try_from(i).ok().filter(|i| *i < len)
    };
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let v: Vec<f64> = it.take(6).filter_map(|s| s.parse().ok()).collect();
                if v.len() >= 3 && v[..3].iter().all(|x| x.is_finite()) && positions.len() < MAX_READ {
                    positions.push([v[0], v[1], v[2]]);
                } else {
                    // keep the numbering: a bad vertex still takes its index
                    positions.push([0.0; 3]);
                }
                // the common extension `v x y z r g b` (0–1)
                colors.push((v.len() == 6 && v[3..].iter().all(|x| x.is_finite())).then(|| [v[3], v[4], v[5]]));
            }
            Some("vt") => {
                let v: Vec<f64> = it.take(2).filter_map(|s| s.parse().ok()).collect();
                texcoords.push(if v.len() == 2 && v.iter().all(|x| x.is_finite()) { [v[0], v[1]] } else { [0.0; 2] });
            }
            Some("f") => {
                let corners: Vec<(usize, Option<usize>)> = it
                    .filter_map(|c| {
                        let mut parts = c.split('/');
                        let p = index(parts.next()?, positions.len())?;
                        let t = parts.next().filter(|s| !s.is_empty()).and_then(|s| index(s, texcoords.len()));
                        Some((p, t))
                    })
                    .collect();
                for k in 1..corners.len().saturating_sub(1) {
                    if triangles.len() >= MAX_READ {
                        break;
                    }
                    let (a, b, c) = (corners[0], corners[k], corners[k + 1]);
                    triangles.push([a.0, b.0, c.0]);
                    corner_uvs.push([a.1, b.1, c.1]);
                }
            }
            _ => {}
        }
    }
    let uvs = corner_uvs.iter().all(|c| c.iter().all(Option::is_some)) && !texcoords.is_empty();
    let uvs = uvs.then(|| corner_uvs.iter().map(|c| c.map(|i| texcoords[i.unwrap_or(0)])).collect());
    let colors = (!colors.is_empty() && colors.iter().all(Option::is_some)).then(|| unit_colors(colors.into_iter().flatten().collect()));
    Ok(Model { positions, triangles, uvs, colors })
}

// ---------------------------------------------------------------- PLY

#[derive(Clone, Copy, Debug, PartialEq)]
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
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }

    fn read(self, b: &[u8], big: bool) -> f64 {
        macro_rules! num {
            ($t:ty, $n:expr) => {{
                let mut a = [0u8; $n];
                a.copy_from_slice(&b[..$n]);
                (if big { <$t>::from_be_bytes(a) } else { <$t>::from_le_bytes(a) }) as f64
            }};
        }
        match self {
            Self::I8 => f64::from(b[0] as i8),
            Self::U8 => f64::from(b[0]),
            Self::I16 => num!(i16, 2),
            Self::U16 => num!(u16, 2),
            Self::I32 => num!(i32, 4),
            Self::U32 => num!(u32, 4),
            Self::F32 => num!(f32, 4),
            Self::F64 => num!(f64, 8),
        }
    }
}

#[derive(Debug)]
enum Property {
    Scalar(String, Scalar),
    List(Scalar, Scalar),
}

#[derive(Debug)]
struct Element {
    name: String,
    count: usize,
    props: Vec<Property>,
}

fn parse_ply(bytes: &[u8]) -> Result<Model, String> {
    let end = bytes.windows(10).position(|w| w == b"end_header").ok_or("PLY without end_header")?;
    let header = std::str::from_utf8(&bytes[..end]).map_err(|_| "unreadable PLY header")?;
    let mut body = end + 10;
    // the line break after end_header (\n or \r\n)
    while body < bytes.len() && (bytes[body] == b'\r' || bytes[body] == b'\n') {
        body += 1;
        if bytes[body - 1] == b'\n' {
            break;
        }
    }
    let mut format = None;
    let mut elements: Vec<Element> = vec![];
    for line in header.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            ["format", f, ..] => format = Some(f.to_string()),
            ["element", name, count] => {
                let count: usize = count.parse().map_err(|_| "bad PLY element count")?;
                elements.push(Element { name: name.to_string(), count: count.min(MAX_READ), props: vec![] });
            }
            ["property", "list", c, t, _name] => {
                let (c, t) = (Scalar::parse(c).ok_or("bad PLY list type")?, Scalar::parse(t).ok_or("bad PLY list type")?);
                elements.last_mut().ok_or("PLY property before any element")?.props.push(Property::List(c, t));
            }
            ["property", t, name] => {
                let t = Scalar::parse(t).ok_or("bad PLY property type")?;
                elements.last_mut().ok_or("PLY property before any element")?.props.push(Property::Scalar(name.to_string(), t));
            }
            _ => {}
        }
    }
    let format = format.ok_or("PLY without a format")?;
    let mut positions = vec![];
    let mut texcoords: Vec<P2> = vec![];
    let mut colors: Vec<[f64; 3]> = vec![];
    let mut triangles = vec![];
    // one record's values: scalars by name, the first list
    let mut read_element = |el: &Element, values: &HashMap<&str, f64>, list: &[f64]| {
        if el.name == "vertex" {
            let p = [values.get("x").copied(), values.get("y").copied(), values.get("z").copied()];
            positions.push(match p {
                [Some(x), Some(y), Some(z)] if x.is_finite() && y.is_finite() && z.is_finite() => [x, y, z],
                _ => [0.0; 3],
            });
            let u = values.get("u").or(values.get("s")).or(values.get("texture_u")).copied();
            let v = values.get("v").or(values.get("t")).or(values.get("texture_v")).copied();
            if let (Some(u), Some(v)) = (u, v) {
                texcoords.push([u, v]);
            }
            let rgb = ["red", "green", "blue"].map(|k| values.get(k).or(values.get(format!("diffuse_{k}").as_str())).copied());
            if let [Some(r), Some(g), Some(b)] = rgb {
                colors.push([r, g, b]);
            }
        } else if el.name == "face" {
            let idx: Vec<usize> = list.iter().filter(|i| i.is_finite() && **i >= 0.0).map(|i| *i as usize).collect();
            for k in 1..idx.len().saturating_sub(1) {
                if triangles.len() < MAX_READ {
                    triangles.push([idx[0], idx[k], idx[k + 1]]);
                }
            }
        }
    };
    if format == "ascii" {
        let text = std::str::from_utf8(&bytes[body..]).map_err(|_| "unreadable PLY body")?;
        let mut words = text.split_whitespace();
        for el in &elements {
            for _ in 0..el.count {
                let mut values = HashMap::new();
                let mut list = vec![];
                for p in &el.props {
                    match p {
                        Property::Scalar(name, _) => {
                            values.insert(name.as_str(), words.next().and_then(|w| w.parse().ok()).unwrap_or(f64::NAN));
                        }
                        Property::List(_, _) => {
                            let n: usize = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                            let items: Vec<f64> = (0..n.min(64)).map(|_| words.next().and_then(|w| w.parse().ok()).unwrap_or(f64::NAN)).collect();
                            if list.is_empty() {
                                list = items;
                            }
                        }
                    }
                }
                read_element(el, &values, &list);
            }
        }
    } else {
        let big = match format.as_str() {
            "binary_little_endian" => false,
            "binary_big_endian" => true,
            f => return Err(format!("unknown PLY format `{f}`")),
        };
        let mut at = body;
        let take = |at: &mut usize, n: usize| -> Result<&[u8], String> {
            let s = bytes.get(*at..*at + n).ok_or("the PLY file ends early")?;
            *at += n;
            Ok(s)
        };
        for el in &elements {
            for _ in 0..el.count {
                let mut values = HashMap::new();
                let mut list = vec![];
                for p in &el.props {
                    match p {
                        Property::Scalar(name, t) => {
                            values.insert(name.as_str(), t.read(take(&mut at, t.size())?, big));
                        }
                        Property::List(c, t) => {
                            let n = c.read(take(&mut at, c.size())?, big).max(0.0) as usize;
                            let mut items = Vec::with_capacity(n.min(64));
                            for _ in 0..n {
                                let v = t.read(take(&mut at, t.size())?, big);
                                if items.len() < 64 {
                                    items.push(v);
                                }
                            }
                            if list.is_empty() {
                                list = items;
                            }
                        }
                    }
                }
                read_element(el, &values, &list);
            }
        }
    }
    let n = positions.len();
    triangles.retain(|t: &[usize; 3]| t.iter().all(|i| *i < n));
    let uvs = (texcoords.len() == n && n > 0).then(|| triangles.iter().map(|t| t.map(|i| texcoords[i])).collect());
    let colors = (colors.len() == n && n > 0).then(|| unit_colors(colors));
    Ok(Model { positions, triangles, uvs, colors })
}

// ---------------------------------------------------------------- quadric simplification

/// A symmetric 4×4 matrix (the sum of squared distances to a set of planes), upper triangle row by row.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    /// Squared distance to the plane n·p + d = 0, weighted.
    fn plane(n: V3, d: f64, w: f64) -> Self {
        let (a, b, c) = (n[0], n[1], n[2]);
        Self([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * w))
    }

    fn add(self, o: Self) -> Self {
        let mut q = self.0;
        for (a, b) in q.iter_mut().zip(o.0) {
            *a += b;
        }
        Self(q)
    }

    fn error(&self, p: V3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (p[0], p[1], p[2]);
        q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9]
    }

    /// The point of least error, if the 3×3 part is well conditioned.
    fn optimum(&self) -> Option<V3> {
        let q = &self.0;
        let m = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
        let r = [-q[3], -q[6], -q[8]];
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        if det.abs() < 1e-12 {
            return None;
        }
        let solve = |col: usize| {
            let mut a = m;
            for (row, v) in a.iter_mut().zip(r) {
                row[col] = v;
            }
            (a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
                / det
        };
        let p = [solve(0), solve(1), solve(2)];
        p.iter().all(|v| v.is_finite()).then_some(p)
    }
}

/// An edge collapse waiting in the queue: cheapest first (`BinaryHeap` is a max-heap, so the cost is
/// negated), stamped with both vertices' versions so stale entries are skipped.
#[derive(PartialEq)]
struct Candidate {
    cost: f64,
    a: usize,
    b: usize,
    stamp: (u32, u32),
    to: V3,
}

impl Eq for Candidate {}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Candidate {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.cost.total_cmp(&self.cost)
    }
}

fn simplify(m: &mut Model, budget: usize) {
    let n = m.positions.len();
    let mut pos = m.positions.clone();
    // colours carried through the collapses: a merged vertex averages the colours it stands for
    let mut col = m.colors.clone().filter(|c| c.len() == n);
    let mut weight = vec![1.0f64; n];
    let mut tris: Vec<Option<[usize; 3]>> = m.triangles.iter().map(|t| Some(*t)).collect();
    let mut faces_of: Vec<Vec<usize>> = vec![vec![]; n];
    for (k, t) in m.triangles.iter().enumerate() {
        for &v in t {
            faces_of[v].push(k);
        }
    }
    let normal = |p: &[V3], t: &[usize; 3]| unit(cross(sub(p[t[1]], p[t[0]]), sub(p[t[2]], p[t[0]])));
    // each vertex's quadric: its triangles' planes, weighted by area
    let mut quad = vec![Quadric::default(); n];
    for t in m.triangles.iter() {
        let c = cross(sub(pos[t[1]], pos[t[0]]), sub(pos[t[2]], pos[t[0]]));
        let area = dot(c, c).sqrt() / 2.0;
        let Some(nv) = unit(c) else { continue };
        let q = Quadric::plane(nv, -dot(nv, pos[t[0]]), area);
        for &v in t {
            quad[v] = quad[v].add(q);
        }
    }
    // open edges (one triangle): held by a plane through them at right angles to the triangle, strongly
    let mut edge_count: HashMap<(usize, usize), usize> = HashMap::new();
    for t in m.triangles.iter() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edge_count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let scale = m.bounds().map_or(1.0, |(lo, hi)| (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(1e-12));
    for t in m.triangles.iter() {
        let Some(nv) = normal(&pos, t) else { continue };
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if edge_count.get(&(a.min(b), a.max(b))) == Some(&1) {
                let e = sub(pos[b], pos[a]);
                if let Some(side) = unit(cross(e, nv)) {
                    let q = Quadric::plane(side, -dot(side, pos[a]), 1e3 * scale * scale);
                    quad[a] = quad[a].add(q);
                    quad[b] = quad[b].add(q);
                }
            }
        }
    }
    let mut version = vec![0u32; n];
    let mut alive = m.triangles.len();
    let mut heap = BinaryHeap::new();
    let candidate = |a: usize, b: usize, pos: &[V3], quad: &[Quadric], version: &[u32]| {
        let q = quad[a].add(quad[b]);
        let mid = [(pos[a][0] + pos[b][0]) / 2.0, (pos[a][1] + pos[b][1]) / 2.0, (pos[a][2] + pos[b][2]) / 2.0];
        let to = q
            .optimum()
            .filter(|p| dot(sub(*p, mid), sub(*p, mid)).sqrt() < 2.0 * dot(sub(pos[a], pos[b]), sub(pos[a], pos[b])).sqrt().max(1e-12))
            .unwrap_or(mid);
        Candidate { cost: q.error(to).max(0.0), a, b, stamp: (version[a], version[b]), to }
    };
    let mut seen = HashSet::new();
    for t in m.triangles.iter() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if seen.insert((a.min(b), a.max(b))) {
                heap.push(candidate(a.min(b), a.max(b), &pos, &quad, &version));
            }
        }
    }
    while alive > budget {
        let Some(c) = heap.pop() else { break };
        if (version[c.a], version[c.b]) != c.stamp {
            continue;
        }
        let (a, b) = (c.a, c.b);
        // the triangles around both ends; those holding both go
        let around: Vec<usize> =
            faces_of[a].iter().chain(&faces_of[b]).copied().filter(|f| tris[*f].is_some()).collect::<HashSet<_>>().into_iter().collect();
        let shared: Vec<usize> = around.iter().copied().filter(|f| tris[*f].is_some_and(|t| t.contains(&a) && t.contains(&b))).collect();
        if shared.is_empty() {
            continue;
        }
        // no triangle that stays may flip (or collapse to a sliver)
        let flips = around.iter().filter(|f| !shared.contains(f)).any(|f| {
            let Some(t) = tris[*f] else { return false };
            let Some(before) = normal(&pos, &t) else { return false };
            let moved: Vec<V3> = t.iter().map(|v| if *v == a || *v == b { c.to } else { pos[*v] }).collect();
            let after = unit(cross(sub(moved[1], moved[0]), sub(moved[2], moved[0])));
            after.is_none_or(|n| dot(n, before) < 0.2)
        });
        if flips {
            continue;
        }
        pos[a] = c.to;
        if let Some(col) = col.as_mut() {
            let (wa, wb) = (weight[a], weight[b]);
            col[a] = [0, 1, 2].map(|k| (col[a][k] * wa + col[b][k] * wb) / (wa + wb));
            weight[a] = wa + wb;
        }
        quad[a] = quad[a].add(quad[b]);
        version[a] += 1;
        version[b] += 1;
        for f in &shared {
            tris[*f] = None;
            alive -= 1;
        }
        let moving: Vec<usize> = faces_of[b].clone();
        for f in moving {
            if let Some(t) = tris[f].as_mut() {
                for v in t.iter_mut() {
                    if *v == b {
                        *v = a;
                    }
                }
                faces_of[a].push(f);
            }
        }
        faces_of[b].clear();
        faces_of[a].retain(|f| tris[*f].is_some());
        faces_of[a].sort_unstable();
        faces_of[a].dedup();
        // the edges around the kept vertex, priced again
        let ring: HashSet<usize> = faces_of[a].iter().filter_map(|f| tris[*f]).flat_map(|t| t.into_iter()).filter(|v| *v != a).collect();
        for v in ring {
            heap.push(candidate(a.min(v), a.max(v), &pos, &quad, &version));
        }
    }
    // the triangles left, their vertices renumbered
    let mut remap = vec![usize::MAX; n];
    let mut positions = vec![];
    let mut colors = vec![];
    let mut triangles = vec![];
    for t in tris.into_iter().flatten() {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            continue;
        }
        let t = t.map(|v| {
            if remap[v] == usize::MAX {
                remap[v] = positions.len();
                positions.push(pos[v]);
                if let Some(col) = &col {
                    colors.push(col[v]);
                }
            }
            remap[v]
        });
        triangles.push(t);
    }
    m.positions = positions;
    m.triangles = triangles;
    m.colors = col.map(|_| colors);
}

#[cfg(test)]
mod side_tests {
    use super::*;

    #[test]
    fn a_surface_without_an_inside_shows_both_its_sides() {
        // a band of eight squares closed into a ring, joined straight or with a half turn
        let band = |half_turn: bool| {
            let n = 8;
            let mut m = Model::default();
            for i in 0..n {
                let a = i as f64 / n as f64 * std::f64::consts::TAU;
                let tilt = if half_turn { a / 2.0 } else { 0.0 };
                for s in [-0.3, 0.3] {
                    let r = 1.0 + s * f64::sin(tilt);
                    m.positions.push([r * a.cos(), s * tilt.cos(), r * a.sin()]);
                }
            }
            for i in 0..n {
                let (a, b) = (2 * i, 2 * i + 1);
                let (c, d) = if i + 1 < n {
                    (a + 2, b + 2)
                } else if half_turn {
                    (1, 0)
                } else {
                    (0, 1)
                };
                m.triangles.extend([[a, b, c], [b, d, c]]);
            }
            m.mesh(10.0, [0.0; 3])
        };
        assert!(band(false).closed);
        let moebius = band(true);
        assert!(!moebius.closed, "no side of it is the outside");
        assert_eq!(crate::draw(&moebius, &crate::Camera::default(), &crate::Lighting::default(), [0.5; 3]).len(), moebius.faces.len());
    }
}
