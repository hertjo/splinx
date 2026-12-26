//! Detail View (`threeD.detail`): a frame that shows a magnified part of another 3D object, drawn from that object
//! itself: the same mesh, camera, lights and material, so turning or lighting the source turns and lights the detail
//! in the same frame.
//!
//! The effect sits on the frame, a path of its own: a rectangle, a circle, any closed shape. The frame's fill is what
//! lies behind the picture and its stroke is the border, the outline drawn on the source and the lines leading from one
//! to the other. With the frame $F$ centred at $f$ and enlarging $k$ times, the part shown is $F$ scaled by $1/k$ about
//! the region's centre $c$, and a page point $q$ of the source is drawn at $f + k\\,(q - c)$.
//!
//! The region's centre is either a place on the page, given from the source's middle in shares of its size, or a point
//! *on the surface* ([`Anchor`]): a triangle of the mesh and barycentric coordinates in it, which the source's own
//! camera projects, so the detail follows the same patch of surface as the object turns.
//!
//! Three looks: the faces with their edges (`mesh`), the faces alone (`shaded`), both vector art, or a closer picture
//! drawn as the source is (`source`: ray traced when it is). The first two take their colours from the source's
//! renderer too: of a ray-traced source each corner's colour is traced ([`splinx_three::trace::probe`]), so a
//! reflection seen on the source runs over the mesh at the same place.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::color::{Color, Paint};
use splinx_doc::three_link::{Linked, State, detail_of};
use splinx_doc::{Appearance, AppearanceItem, Node, NodeId, NodeKind, StrokeLayer};
use splinx_geom::{FillRule, PathData, Point, Rect, SubPath};
use splinx_three::{Camera, DrawnFace, Lighting, Mesh, P2, Projector, Window};

use super::{
    Built, Lens, Member, RayJob, SCENE, SPLATS, build, extent, eye_size, face_nodes, group_like, hex_rgb, is_raytraced, is_three_d, laid_maps, num,
    pivot_of, scene_frame, scene_members, solid_face_nodes, three_d_art, trace, view,
};

pub const DETAIL: &str = splinx_doc::three_link::DETAIL;

/// Is `n` a visible detail view?
pub fn is_detail(n: &Node) -> bool {
    n.appearance.effects.iter().any(|e| e.visible && e.id == DETAIL)
}

/// The magnification's limits.
pub const ZOOM: std::ops::RangeInclusive<f64> = 1.0..=200.0;

/// How the detail draws the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Mesh,
    Shaded,
    Source,
}

/// A point on a source's surface: a face of its mesh and barycentric coordinates in its triangle (its first three
/// corners). `at` is the same point in shares of the mesh's box: when the mesh is another one (another level of detail),
/// the surface point nearest to it stands in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The solid it lies on, in a scene.
    pub member: Option<NodeId>,
    pub face: usize,
    pub bary: [f64; 3],
    /// How many faces the mesh had.
    pub faces: usize,
    pub at: [f64; 3],
}

impl Anchor {
    pub fn to_value(&self) -> Value {
        json!({"member": self.member.map(|m| m.0), "face": self.face, "bary": self.bary, "faces": self.faces, "at": self.at})
    }

    fn of(v: &Value) -> Option<Anchor> {
        let three = |k: &str| -> Option<[f64; 3]> {
            let a = v.get(k)?.as_array()?;
            let q = [a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?];
            q.iter().all(|x| x.is_finite()).then_some(q)
        };
        let count = |k: &str| v.get(k).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
        Some(Anchor {
            member: v.get("member").and_then(Value::as_u64).map(NodeId),
            face: count("face")?,
            bary: three("bary")?,
            faces: count("faces").unwrap_or(0),
            at: three("at").unwrap_or([0.5; 3]),
        })
    }

    /// Where it lies on `mesh`.
    fn point(&self, mesh: &Arc<Mesh>) -> Option<[f64; 3]> {
        if self.faces == mesh.faces.len()
            && let Some([a, b, c]) = triangle(mesh, self.face)
        {
            let s: f64 = self.bary.iter().sum();
            let w = if s.abs() > 1e-9 { self.bary.map(|v| v / s) } else { [1.0 / 3.0; 3] };
            return Some([0, 1, 2].map(|k| w[0] * a[k] + w[1] * b[k] + w[2] * c[k]));
        }
        let (lo, hi) = extent::of(mesh).bounds;
        let want = [0, 1, 2].map(|k| lo[k] + self.at[k] * (hi[k] - lo[k]));
        let far = |q: &[f64; 3]| (0..3).map(|k| (q[k] - want[k]).powi(2)).sum::<f64>();
        (0..mesh.faces.len())
            .filter_map(|f| triangle(mesh, f))
            .map(|t| [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

/// The first three corners of face `f`.
fn triangle(mesh: &Mesh, f: usize) -> Option<[[f64; 3]; 3]> {
    let c = mesh.faces.get(f)?.contours.first()?;
    Some([*c.first()?, *c.get(1)?, *c.get(2)?])
}

/// A solid of the source: which object it is and its mesh as the source draws it.
struct Solid {
    id: NodeId,
    mesh: Arc<Mesh>,
}

/// The source as it is seen: its solids, its camera on the page.
struct Seen {
    solids: Vec<Solid>,
    /// The solid itself, when the source is one (not a scene, a plane or water).
    single: Option<Box<Built>>,
    camera: Camera,
    lighting: Lighting,
    pivot: ([f64; 3], f64),
    pr: Projector,
    /// A scene's lens, after the projection.
    lens: kurbo::Affine,
    traced: bool,
}

impl Seen {
    fn of(source: &Node) -> Option<Seen> {
        let fx = source.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
        if fx.id == SPLATS || fx.id == DETAIL {
            return None;
        }
        let traced = is_raytraced(source);
        if fx.id == SCENE {
            let p = crate::merged_params(&fx.id, &fx.params);
            let members = scene_members(source, false);
            let (center, size) = scene_frame(&members)?;
            let lens = Lens::of(&p, center);
            let (camera, lighting) = view(&p);
            let pivot = (lens.target, eye_size(&p, size));
            let solids = members
                .into_iter()
                .filter_map(|m| match m {
                    Member::Solid(n, b) if !b.water => Some(Solid { id: n.id, mesh: b.mesh }),
                    _ => None,
                })
                .collect();
            let pr = camera.projector(pivot.0, pivot.1);
            return Some(Seen { solids, single: None, camera, lighting, pivot, pr, lens: lens.affine(), traced });
        }
        let b = build(source, fx, traced);
        if b.mesh.faces.is_empty() {
            return None;
        }
        let (camera, lighting) = view(&b.p);
        // (a flat plane drawn as art turns about the art's centre, which is its mesh's)
        let pivot = pivot_of(&b.p).filter(|(c, s)| c.iter().all(|v| v.is_finite()) && s.is_finite() && *s > 0.0);
        let pivot = pivot.unwrap_or_else(|| extent::of(&b.mesh).pivot());
        let solids = vec![Solid { id: source.id, mesh: b.mesh.clone() }];
        let single = (fx.id != super::ROTATE && !b.water).then(|| Box::new(b));
        let pr = camera.projector(pivot.0, pivot.1);
        Some(Seen { solids, single, camera, lighting, pivot, pr, lens: kurbo::Affine::IDENTITY, traced })
    }

    /// Where a point in space is drawn, and its depth.
    fn page(&self, q: [f64; 3]) -> (Point, f64) {
        let (s, z) = self.pr.project(q);
        (self.lens * Point::new(s[0], s[1]), z)
    }

    /// The front-most surface point drawn at page point `at`: its anchor and its depth.
    fn pick(&self, at: Point) -> Option<(Anchor, f64)> {
        let q = self.lens.inverse() * at;
        let p = [q.x, q.y];
        let mut best: Option<(f64, usize, usize, [f64; 3])> = None;
        for (k, s) in self.solids.iter().enumerate() {
            let window = Window { lo: p, hi: p, reach: extent::of(&s.mesh).reach };
            for f in 0..s.mesh.faces.len() {
                let Some(t) = triangle(&s.mesh, f) else { continue };
                let (a, za) = self.pr.project(t[0]);
                if !window.near(a, self.pr.scale_at(za)) {
                    continue;
                }
                let faces = s.mesh.faces.get(f).and_then(|f| f.contours.first()).map_or(0, Vec::len);
                let hit = if faces == 3 {
                    let ((b, zb), (c, zc)) = (self.pr.project(t[1]), self.pr.project(t[2]));
                    bary(p, a, b, c).filter(|w| w.iter().all(|v| *v >= -1e-9)).map(|w| (w[0] * za + w[1] * zb + w[2] * zc, w))
                } else {
                    self.pick_polygon(&s.mesh, f, p, t)
                };
                if let Some((z, w)) = hit
                    && best.is_none_or(|b| z > b.0)
                {
                    best = Some((z, k, f, w));
                }
            }
        }
        let (z, k, face, bary) = best?;
        let s = self.solids.get(k)?;
        let anchor = Anchor { member: self.single.is_none().then_some(s.id), face, bary, faces: s.mesh.faces.len(), at: [0.5; 3] };
        let (lo, hi) = extent::of(&s.mesh).bounds;
        let q = anchor.point(&s.mesh)?;
        Some((Anchor { at: [0, 1, 2].map(|k| if hi[k] > lo[k] { (q[k] - lo[k]) / (hi[k] - lo[k]) } else { 0.5 }), ..anchor }, z))
    }

    /// [`Self::pick`] on a face that isn't a triangle (a cap, a wall): inside its outline, then barycentric in its first
    /// three corners (beyond the triangle, some coordinates are negative).
    fn pick_polygon(&self, mesh: &Mesh, f: usize, p: P2, t: [[f64; 3]; 3]) -> Option<(f64, [f64; 3])> {
        let rings: Vec<Vec<P2>> = mesh.faces.get(f)?.contours.iter().map(|c| c.iter().map(|q| self.pr.project(*q).0).collect()).collect();
        if rings.iter().filter(|r| splinx_three::inside(p, r)).count() % 2 == 0 {
            return None;
        }
        let [(a, za), (b, zb), (c, zc)] = t.map(|q| self.pr.project(q));
        let w = bary(p, a, b, c)?;
        Some((w[0] * za + w[1] * zb + w[2] * zc, w))
    }
}

/// The barycentric coordinates of `p` in the triangle `a`, `b`, `c` (none for a sliver seen edge on).
fn bary(p: P2, a: P2, b: P2, c: P2) -> Option<[f64; 3]> {
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if d.abs() < 1e-12 {
        return None;
    }
    let u = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / d;
    let v = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / d;
    Some([u, v, 1.0 - u - v])
}

/// The surface point of `source` drawn at page point `at`, nearest the viewer: what a detail view pins its region to.
pub fn pick_surface(source: &Node, at: Point) -> Option<Anchor> {
    Seen::of(source)?.pick(at).map(|p| p.0)
}

/// A page point on `source`'s surface near its middle (its middle may be a hole), to start a detail view at.
pub fn surface_near_middle(source: &Node) -> Option<Point> {
    let seen = Seen::of(source)?;
    let b = drawn_box(&seen)?;
    let c = b.center();
    // rings of points outwards from the middle
    (0..12).find_map(|r| {
        let n = if r == 0 { 1 } else { 6 * r };
        (0..n).find_map(|k| {
            let a = f64::from(k) / f64::from(n) * std::f64::consts::TAU;
            let q = c + kurbo::Vec2::new(a.cos() * b.width(), a.sin() * b.height()) * (0.5 * f64::from(r) / 12.0);
            seen.pick(q).map(|_| q)
        })
    })
}

/// The box round everything drawn of the source's solids.
fn drawn_box(seen: &Seen) -> Option<Rect> {
    let mut pts = seen.solids.iter().flat_map(|s| s.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten())).map(|q| seen.page(*q).0);
    let first = pts.next()?;
    Some(pts.fold(Rect::from_points(first, first), |r, q| r.union_pt(q)))
}

/// The region of a source that a detail view shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Its centre on the page.
    pub center: Point,
    /// Its outline on the page: the frame, reduced.
    pub outline: PathData,
    /// The point it is pinned to is out of sight, behind another part of the surface.
    pub hidden: bool,
    pub anchored: bool,
    pub zoom: f64,
}

/// Everything a detail view is drawn from.
struct Detail<'a> {
    node: &'a Node,
    p: Value,
    linked: &'a Linked,
    seen: Seen,
    /// The frame, its fill rule and its bounds.
    frame: PathData,
    rule: FillRule,
    region: Region,
    /// Source page → detail page.
    to_frame: kurbo::Affine,
}

impl<'a> Detail<'a> {
    fn of(n: &'a Node) -> Option<Detail<'a>> {
        let p = crate::merged_params(DETAIL, detail_of(n)?);
        let linked = n.linked.as_deref()?;
        let seen = Seen::of(&linked.node)?;
        let (frame, rule) = crate::reshape::leaf_geometry(n)?;
        let b = n.geometric_bounds()?;
        let zoom = num(&p, "zoom", 6.0).clamp(*ZOOM.start(), *ZOOM.end());
        let anchor = p.get("anchor").and_then(Anchor::of);
        let on_surface = anchor.and_then(|a| {
            let s = seen.solids.iter().find(|s| a.member.is_none_or(|m| m == s.id))?;
            Some(seen.page(a.point(&s.mesh)?))
        });
        let (center, hidden) = match on_surface {
            Some((q, z)) => {
                let front = seen.pick(q).map_or(z, |(_, front)| front);
                (q, front > z + 1e-3 * seen.pivot.1)
            }
            None => {
                let (o, size) = (seen.page(seen.pivot.0).0, seen.pivot.1);
                (o + kurbo::Vec2::new(num(&p, "atX", 0.0), num(&p, "atY", 0.0)) * size, false)
            }
        };
        if !(center.x.is_finite() && center.y.is_finite()) {
            return None;
        }
        let to_frame = kurbo::Affine::translate(b.center().to_vec2()) * kurbo::Affine::scale(zoom) * kurbo::Affine::translate(-center.to_vec2());
        let mut outline = frame.clone();
        outline.transform(to_frame.inverse());
        let region = Region { center, outline, hidden, anchored: on_surface.is_some(), zoom };
        Some(Detail { node: n, p, linked, seen, frame, rule, region, to_frame })
    }

    fn look(&self) -> Look {
        match self.p.get("look").and_then(Value::as_str) {
            Some("shaded") => Look::Shaded,
            Some("source") => Look::Source,
            _ => Look::Mesh,
        }
    }

    fn on(&self, key: &str) -> bool {
        self.p.get(key).and_then(Value::as_bool).unwrap_or(true)
    }

    /// The region's box on the source's page.
    fn area(&self) -> Rect {
        use splinx_geom::Shape;
        self.region.outline.to_bezpath().bounding_box()
    }

    /// The faces (and, of a scene, what else shows) in the region, drawn as vector art in the frame.
    fn faces(&self) -> Vec<Arc<Node>> {
        let (look, area) = (self.look(), self.area());
        let edge = (look == Look::Mesh).then(|| {
            let color = self.p.get("edgeColor").and_then(Value::as_str).and_then(hex_rgb).unwrap_or([1.0; 3]);
            let mut s = StrokeLayer::new(
                Paint::solid(Color::rgb(color[0] as f32, color[1] as f32, color[2] as f32)),
                num(&self.p, "edgeWidth", 0.75).clamp(0.0, 100.0),
            );
            s.join = splinx_doc::LineJoin::Round;
            s
        });
        let source = &self.linked.node;
        if let Some(b) = &self.seen.single
            && (look != Look::Source || !super::renders_wireframe(&b.p))
        {
            let window = Window { lo: [area.x0, area.y0], hi: [area.x1, area.y1], reach: extent::of(&b.mesh).reach };
            let laid = laid_maps(&b.p, &b.mesh);
            let mut faces = splinx_three::draw_window(
                &b.mesh,
                &self.seen.camera,
                &self.seen.lighting,
                b.base,
                Some(self.seen.pivot),
                &b.material,
                &laid,
                Some(&window),
            );
            if self.seen.traced && !b.material.see_through() {
                self.traced_colours(&mut faces);
            }
            return solid_face_nodes(source, b, faces).into_iter().map(|n| self.framed(n, edge.as_ref())).collect();
        }
        // a scene, a plane or a wireframe: what of the source's own art reaches the region
        let Some(art) = three_d_art(source) else { return vec![] };
        let mut pieces = vec![];
        fn collect(n: &Arc<Node>, area: Rect, out: &mut Vec<Arc<Node>>) {
            match (&n.kind, n.visual_bounds()) {
                (NodeKind::Group { children, clip: false }, _) if n.opacity >= 1.0 && n.appearance.effects.is_empty() => {
                    children.iter().for_each(|c| collect(c, area, out));
                }
                (_, Some(b)) if b.x1 >= area.x0 && b.x0 <= area.x1 && b.y1 >= area.y0 && b.y0 <= area.y1 => out.push(n.clone()),
                _ => {}
            }
        }
        art.children().into_iter().flatten().for_each(|c| collect(c, area, &mut pieces));
        if self.seen.traced && look != Look::Source {
            // the scene's opaque faces take the colours the tracer gives them
            let at: Vec<usize> = pieces.iter().enumerate().filter(|(_, n)| face_of(n).is_some()).map(|(i, _)| i).collect();
            let mut faces: Vec<DrawnFace> = at.iter().filter_map(|i| pieces.get(*i).and_then(|n| face_of(n))).collect();
            self.traced_colours(&mut faces);
            for (i, n) in at.into_iter().zip(face_nodes(source, faces, false)) {
                if let Some(slot) = pieces.get_mut(i) {
                    *slot = n;
                }
            }
        }
        pieces.into_iter().map(|n| self.framed(n, edge.as_ref())).collect()
    }

    /// `n` of the source's page moved into the frame: a face keeps its hairline's width, or gets the mesh's `edge`;
    /// anything else (a label, a line in space) is enlarged whole.
    fn framed(&self, mut n: Arc<Node>, edge: Option<&StrokeLayer>) -> Arc<Node> {
        let m = Arc::make_mut(&mut n);
        let face = is_face(m);
        m.transform(self.to_frame, !face);
        if face && let Some(edge) = edge {
            m.appearance.items.retain(|i| matches!(i, AppearanceItem::Fill(_)));
            if edge.width > 0.0 {
                m.appearance.items.push(AppearanceItem::Stroke(edge.clone()));
            }
        }
        n
    }

    /// The colours the source's ray tracer gives the corners of `faces`: one bundle of camera paths a corner, corners
    /// that several faces share traced once. Every corner uses the same random numbers, so what noise is left is the
    /// same all over: no grain, and nothing that flickers from one frame of a drag to the next.
    fn traced_colours(&self, faces: &mut [DrawnFace]) {
        /// Paths traced for one detail, over all its corners.
        const PATHS: usize = 50_000;
        let Some(job) = trace::ray_job_of(&self.linked.node) else { return };
        let mut index: HashMap<([u64; 2], [u64; 3]), usize> = HashMap::new();
        let mut spots: Vec<(P2, f64)> = vec![];
        // (which spot colours each corner; a flat face is one spot at its middle)
        let mut uses: Vec<Vec<Vec<usize>>> = Vec::with_capacity(faces.len());
        for f in faces.iter() {
            let pts: Vec<P2> = f.contours.iter().flatten().copied().collect();
            let n = pts.len().max(1) as f64;
            let mid = pts.iter().fold([0.0; 2], |a, q| [a[0] + q[0] / n, a[1] + q[1] / n]);
            let across = pts.iter().map(|q| (q[0] - mid[0]).hypot(q[1] - mid[1])).fold(0.0, f64::max);
            let size = 0.15 * across;
            // a little in from the corner, off the outline
            let inward = |q: P2| [q[0] + 0.08 * (mid[0] - q[0]), q[1] + 0.08 * (mid[1] - q[1])];
            uses.push(match (&f.vertex_rgb, f.mapped) {
                (_, true) => vec![],
                (Some(cols), _) => f
                    .contours
                    .iter()
                    .zip(cols)
                    .map(|(ring, cols)| {
                        ring.iter()
                            .zip(cols)
                            .map(|(q, c)| {
                                // (the same place with the same shading: the same smooth corner, not two sides of a crease)
                                *index.entry((q.map(f64::to_bits), c.map(f64::to_bits))).or_insert_with(|| {
                                    spots.push((inward(*q), size));
                                    spots.len() - 1
                                })
                            })
                            .collect()
                    })
                    .collect(),
                (None, _) => {
                    spots.push((mid, size));
                    vec![vec![spots.len() - 1]]
                }
            });
        }
        if spots.is_empty() {
            return;
        }
        // (sixty paths or so place a reflection; a region of very many corners gets fewer each)
        let samples = (PATHS / spots.len()).clamp(8, 96) as u32;
        let colours = splinx_three::trace::probe(&job.scene, &job.view, &job.lights, &job.options, &spots, samples);
        for (f, uses) in faces.iter_mut().zip(&uses) {
            let colour = |i: &usize| colours.get(*i).filter(|c| c[3] > 0.05).map(|c| [c[0], c[1], c[2]]);
            match (&mut f.vertex_rgb, uses.first()) {
                (_, None) => {}
                (Some(cols), Some(_)) => {
                    for (cols, uses) in cols.iter_mut().zip(uses) {
                        for (c, i) in cols.iter_mut().zip(uses) {
                            *c = colour(i).unwrap_or(*c);
                        }
                    }
                    let n = cols.iter().map(Vec::len).sum::<usize>().max(1) as f64;
                    f.rgb = cols.iter().flatten().fold([0.0; 3], |a, c| [a[0] + c[0] / n, a[1] + c[1] / n, a[2] + c[2] / n]);
                }
                (None, Some(one)) => f.rgb = one.first().and_then(colour).unwrap_or(f.rgb),
            }
        }
    }

    /// The frame's own strokes, and the stroke the outline and the leader lines take from it.
    fn line(&self) -> Option<StrokeLayer> {
        let mut s = self.node.appearance.stroke().cloned().unwrap_or_else(|| StrokeLayer::new(Paint::solid(Color::BLACK), 1.0));
        if let Some([r, g, b]) = self.p.get("lineColor").and_then(Value::as_str).and_then(hex_rgb) {
            s.paint = Paint::solid(Color::rgb(r as f32, g as f32, b as f32));
        }
        if let Some(w) = self.p.get("lineWidth").and_then(Value::as_f64).filter(|w| w.is_finite()) {
            s.width = w.clamp(0.0, 200.0);
        }
        (s.start_arrow, s.end_arrow) = (None, None);
        (s.width > 0.0).then_some(s)
    }

    /// The outline on the source and the leader lines, each over a white halo so they show on a dark surface.
    fn marks(&self) -> Vec<Arc<Node>> {
        // the source is gone: there is nothing to point at
        if self.linked.state == State::Gone {
            return vec![];
        }
        let Some(line) = self.line() else { return vec![] };
        let mut outline = line.clone();
        if self.region.hidden {
            // the patch it is pinned to is behind the surface: dashed, as a hidden edge is
            let k = (line.width * 3.0).max(2.0);
            outline.dash = Some(splinx_doc::Dash { pattern: vec![k, k], offset: 0.0, align_corners: false });
        }
        let mut out = vec![];
        let mut mark = |name: &str, path: PathData, s: &StrokeLayer| {
            let mut items = vec![];
            if self.on("halo") {
                let mut h = StrokeLayer::new(Paint::solid(Color::WHITE), s.width * 2.6 + 0.4);
                (h.join, h.cap) = (s.join, s.cap);
                items.push(AppearanceItem::Stroke(h));
            }
            items.push(AppearanceItem::Stroke(s.clone()));
            let mut n = Node::path(self.node.id, path, Appearance { items, ..Appearance::default() });
            n.name = Some(name.into());
            out.push(Arc::new(n));
        };
        if self.on("leaders") {
            for [a, b] in self.leaders() {
                mark("Leader", PathData::single(SubPath::polyline(&[a, b], false)), &line);
            }
        }
        if self.on("outline") {
            mark("Region", self.region.outline.clone(), &outline);
        }
        out
    }

    /// The two lines that touch the region and the frame on their outer sides, from one to the other. The two shapes are
    /// one shape at two sizes, so both lines pass through the point $h = (k c - f) / (k - 1)$ from which the frame looks
    /// like the region enlarged $k$ times: they are the frame's tangents through it.
    fn leaders(&self) -> Vec<[Point; 2]> {
        let k = self.region.zoom;
        let pts: Vec<Point> = crate::stylize::flatten(&self.frame).into_iter().flatten().collect();
        if k <= 1.0 + 1e-6 || pts.len() < 3 {
            return vec![];
        }
        // the fixed point of to_frame: q = f + k (q - c)
        let f = self.to_frame * self.region.center;
        let h = Point::new((k * self.region.center.x - f.x) / (k - 1.0), (k * self.region.center.y - f.y) / (k - 1.0));
        let ring: Vec<P2> = pts.iter().map(|q| [q.x, q.y]).collect();
        if splinx_three::inside([h.x, h.y], &ring) {
            return vec![];
        }
        let away = f - h;
        let side = |q: &Point| {
            let d = *q - h;
            away.cross(d).atan2(away.dot(d))
        };
        let end = |q: Point| [self.to_frame.inverse() * q, q];
        // (of corners in line with it, the nearest: the line then stops where it first touches the frame)
        let pick = |sign: f64| {
            pts.iter().copied().max_by(|a, b| {
                let (x, y) = (sign * side(a), sign * side(b));
                if (x - y).abs() < 1e-9 { (*b - h).hypot().total_cmp(&(*a - h).hypot()) } else { x.total_cmp(&y) }
            })
        };
        [pick(1.0), pick(-1.0)].into_iter().flatten().map(end).filter(|[a, b]| (*b - *a).hypot() > 1e-6).collect()
    }

    /// The magnification as text above the frame's right end.
    fn label(&self) -> Option<Arc<Node>> {
        let text = match self.p.get("label") {
            Some(Value::Bool(false)) => return None,
            Some(Value::String(s)) if s.is_empty() => return None,
            Some(Value::String(s)) => s.chars().take(200).collect(),
            _ => format!("×{}", (self.region.zoom * 10.0).round() / 10.0),
        };
        let size = num(&self.p, "labelSize", 12.0).clamp(1.0, 500.0);
        let b = self.node.geometric_bounds()?;
        let mut style = splinx_doc::text::CharStyle { size, ..Default::default() };
        if let Some(s) = self.line() {
            style.fill = s.paint;
        }
        let at = |x: f64| splinx_doc::TextObject::point(Point::new(x, b.y0 - 0.45 * size), &text, style.clone());
        let t = at(0.0);
        let (_, glyphs) = crate::reshape::glyph_outlines(&t);
        let right = if glyphs.elements().is_empty() { 0.0 } else { splinx_geom::Shape::bounding_box(&glyphs).x1 };
        let mut n = Node::new(self.node.id, NodeKind::Text(Box::new(at(b.x1 - right))));
        n.name = Some("Scale".into());
        Some(Arc::new(n))
    }

    /// The frame painted by those of its items `keep` takes.
    fn painted(&self, keep: impl Fn(&AppearanceItem) -> bool) -> Option<Arc<Node>> {
        let items: Vec<AppearanceItem> = self.node.appearance.items.iter().filter(|i| keep(i)).cloned().collect();
        (!items.is_empty()).then(|| {
            let mut n = Node::path(self.node.id, self.frame.clone(), Appearance { items, ..Appearance::default() });
            if let NodeKind::Path { rule, .. } = &mut n.kind {
                *rule = self.rule;
            }
            Arc::new(n)
        })
    }

    /// `content` cut to the frame.
    fn clipped(&self, content: Vec<Arc<Node>>) -> Arc<Node> {
        let mut path = Node::path(self.node.id, self.frame.clone(), Appearance::default());
        if let NodeKind::Path { rule, clipping, .. } = &mut path.kind {
            (*rule, *clipping) = (self.rule, true);
        }
        let mut g = Node::group(self.node.id, std::iter::once(Arc::new(path)).chain(content).collect());
        g.name = Some("Detail".into());
        if let NodeKind::Group { clip, .. } = &mut g.kind {
            *clip = true;
        }
        Arc::new(g)
    }
}

/// Is this a face of a solid as [`face_nodes`] draws it (one closed outline, filled, with or without its hairline)?
fn is_face(n: &Node) -> bool {
    matches!(&n.kind, NodeKind::Path { path, clipping: false, .. } if path.subpaths.iter().all(|s| s.closed))
        && matches!(n.appearance.items.as_slice(), [AppearanceItem::Fill(_)] | [AppearanceItem::Fill(_), AppearanceItem::Stroke(_)])
        && n.appearance.effects.is_empty()
}

/// The opaque face [`face_nodes`] drew as `n`, its corners' colours read back.
fn face_of(n: &Node) -> Option<DrawnFace> {
    let [AppearanceItem::Fill(fill), AppearanceItem::Stroke(_)] = n.appearance.items.as_slice() else { return None };
    let path = n.path_data().filter(|_| is_face(n))?;
    let contours: Vec<Vec<P2>> = path.subpaths.iter().map(|s| s.anchors.iter().map(|a| [a.p.x, a.p.y]).collect()).collect();
    let rgb = |c: &Color| c.to_rgb().map(f64::from);
    let (flat, corners) = match &fill.paint {
        Paint::Gradient(g) => {
            let f = g.freeform.as_ref()?;
            let cols: Vec<[f64; 3]> = f.points.iter().map(|p| rgb(&p.color)).collect();
            (*cols.first()?, (contours.len() == 1 && contours.first()?.len() == cols.len()).then_some(vec![cols]))
        }
        p => (rgb(&p.color()?), None),
    };
    Some(DrawnFace {
        contours,
        rgb: flat,
        part: splinx_three::Part::Side,
        depth: 0.0,
        vertex_rgb: corners,
        vertex_alpha: None,
        alpha: 1.0,
        mapped: false,
        clip: None,
        face: None,
    })
}

/// A detail's ray-traced picture: the source's own job over the region, where it goes on the page, and the frame it is
/// cut to.
pub struct DetailPicture {
    pub job: RayJob,
    /// Source page → detail page.
    pub xf: kurbo::Affine,
    pub clip: PathData,
    pub rule: FillRule,
}

/// A detail view ready to draw: the art below its traced picture, the picture if it has one, and the art above.
pub struct DetailParts {
    pub under: Node,
    pub picture: Option<DetailPicture>,
    pub over: Option<Node>,
}

/// What detail view `n` draws: `None` when `n` isn't one. Without a source it is its frame.
pub fn detail_parts(n: &Node) -> Option<DetailParts> {
    if !is_detail(n) {
        return None;
    }
    let Some(d) = Detail::of(n) else {
        let mut frame = n.clone();
        frame.appearance.effects.clear();
        (frame.opacity, frame.blend, frame.mask, frame.linked) = (1.0, Default::default(), None, None);
        return Some(DetailParts { under: group_like(n, vec![Arc::new(frame)]), picture: None, over: None });
    };
    let fill = |i: &AppearanceItem| matches!(i, AppearanceItem::Fill(_));
    let mut under = d.marks();
    under.extend(d.painted(fill));
    let above: Vec<Arc<Node>> = d.painted(|i| !fill(i)).into_iter().chain(d.label()).collect();
    if d.look() == Look::Source
        && d.seen.traced
        && let Some(source) = trace::ray_job_of(&d.linked.node)
    {
        let mut job = (*source).clone();
        use std::hash::{Hash, Hasher};
        job.bounds = d.area();
        // (a picture of its own: the same view, another part of it, kept apart from the source's)
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (job.signature, "detail").hash(&mut h);
        [job.bounds.x0, job.bounds.y0, job.bounds.x1, job.bounds.y1].map(f64::to_bits).hash(&mut h);
        job.signature = h.finish();
        let picture = DetailPicture { job, xf: d.to_frame, clip: d.frame.clone(), rule: d.rule };
        return Some(DetailParts { under: group_like(n, under), picture: Some(picture), over: Some(group_like(n, above)) });
    }
    under.push(d.clipped(d.faces()));
    under.extend(above);
    Some(DetailParts { under: group_like(n, under), picture: None, over: None })
}

/// Detail view `n` as art: for a traced picture, the art round it alone ([`detail_parts`]).
pub(super) fn detail_art(n: &Node) -> Option<Node> {
    let parts = detail_parts(n)?;
    let mut art = parts.under;
    if let (Some(children), Some(over)) = (art.children_mut(), parts.over) {
        children.extend(over.children().into_iter().flatten().cloned());
    }
    Some(art)
}

/// Detail view `n` for export, its traced picture rendered to the end at `ppi` (pixels per inch, of the detail): the art,
/// and the picture's image with its key.
pub fn detail_image(n: &Node, ppi: f64) -> Option<(Node, String, splinx_doc::ImageBlob)> {
    let parts = detail_parts(n)?;
    let picture = parts.picture?;
    let k = picture.xf.determinant().abs().sqrt();
    let (blob, width, height, xf) = trace::render_job(&picture.job, ppi * k, 1200.0 * k)?;
    let key = blob.content_key();
    let image = splinx_doc::ImageObject { key: key.clone(), width, height, xf: picture.xf * xf, link: None, placement: Default::default() };
    let d = Detail::of(n)?;
    let clipped = d.clipped(vec![Arc::new(Node::new(n.id, NodeKind::Image(image)))]);
    let mut art = parts.under;
    if let Some(children) = art.children_mut() {
        children.push(clipped);
        children.extend(parts.over.iter().flat_map(|o| o.children()).flatten().cloned());
    }
    Some((art, key, blob))
}

/// The region detail view `n` shows of its source, on the page as it is now.
pub fn detail_region(n: &Node) -> Option<Region> {
    if !is_detail(n) {
        return None;
    }
    Detail::of(n).map(|d| d.region)
}

/// The parameters that put the region of detail view `n` at page point `at`: pinned to the surface there (`anchor`), or
/// a place on the page. `None` when it is to be pinned and nothing of the surface is drawn there.
pub fn region_at(source: &Node, at: Point, anchor: bool) -> Option<Value> {
    let seen = Seen::of(source)?;
    if anchor {
        return seen.pick(at).map(|(a, _)| json!({"anchor": a.to_value()}));
    }
    let d = at - seen.page(seen.pivot.0).0;
    let size = seen.pivot.1.max(1e-9);
    Some(json!({"anchor": null, "atX": d.x / size, "atY": d.y / size}))
}
