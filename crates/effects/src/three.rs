//! Effect → 3D and Materials: the object turned into a solid (Extrude & Bevel, Revolve), seen
//! through a camera and lit, drawn as shaded vector faces ([`splinx_three`]). Like Crop Marks it
//! adds art of its own: the renderer, the exporters ([`crate::bake_document`]) and Expand
//! Appearance draw the object as [`three_d_art`].

use std::sync::Arc;

use serde_json::Value;
use splinx_doc::color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientStop, Paint};
use splinx_doc::{Appearance, AppearanceItem, FillLayer, Node, NodeKind, StrokeLayer};
use splinx_geom::{FillRule, PathData, Point, SubPath};
use splinx_three::{Bevel, Camera, Light, Lighting, Mesh, P2};

/// Effect → 3D and Materials → Extrude & Bevel.
pub const EXTRUDE: &str = "threeD.extrude";
/// Effect → 3D and Materials → Revolve.
pub const REVOLVE: &str = "threeD.revolve";
/// Effect → 3D and Materials → Inflate.
pub const INFLATE: &str = "threeD.inflate";
/// Effect → 3D and Materials → Rotate: the art itself turned in space, without depth.
pub const ROTATE: &str = "threeD.rotate";

/// Is `id` a 3D effect?
pub fn is_three_d(id: &str) -> bool {
    matches!(id, EXTRUDE | REVOLVE | INFLATE | ROTATE)
}

/// Does `n` carry a visible 3D effect?
pub fn has_three_d(n: &Node) -> bool {
    n.appearance.effects.iter().any(|e| e.visible && is_three_d(&e.id))
}

fn num(p: &Value, key: &str, default: f64) -> f64 {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

/// The object's outline as closed polygons (type as its glyphs, groups as their members).
fn outline(n: &Node) -> Vec<(PathData, FillRule)> {
    match &n.kind {
        NodeKind::Path { guide: false, .. } | NodeKind::Compound { .. } => crate::reshape::leaf_geometry(n).into_iter().collect(),
        NodeKind::Text(t) => {
            let (_, all) = crate::reshape::glyph_outlines(t);
            if all.elements().is_empty() { vec![] } else { vec![(PathData::from_bezpath(&all).transformed(t.xf), FillRule::NonZero)] }
        }
        _ => crate::member_shapes(n),
    }
}

/// The colour the solid is made of: the object's fill, else its stroke, else a light grey.
fn base_color(n: &Node) -> [f64; 3] {
    let solid = |p: &Paint| p.color().map(|c| c.to_rgb());
    let own = |n: &Node| n.appearance.fill().and_then(|f| solid(&f.paint)).or_else(|| n.appearance.stroke().and_then(|s| solid(&s.paint)));
    // type paints its characters: the first run's colour (its outline's first piece)
    let first_run = || crate::reshape::outline_text(n).and_then(|o| o.children().and_then(|c| c.first().and_then(|c| own(c))).or_else(|| own(&o)));
    let c = own(n).or_else(|| matches!(n.kind, NodeKind::Text(_)).then(first_run).flatten());
    let [r, g, b] = c.unwrap_or([0.8, 0.8, 0.8]);
    [f64::from(r), f64::from(g), f64::from(b)]
}

/// The camera and lights an effect's parameters describe (percentages as 0–100).
fn view(p: &Value) -> (Camera, Lighting) {
    let camera =
        Camera { x: num(p, "rotateX", -18.0), y: num(p, "rotateY", -26.0), z: num(p, "rotateZ", 8.0), perspective: num(p, "perspective", 0.0) };
    let pct = |key, d| num(p, key, d) / 100.0;
    // where the light comes from: its angle round the object as seen on screen (0° from the
    // right, counter-clockwise) and its height above the art plane (90° straight from the viewer)
    let (a, h) = (num(p, "lightAngle", 130.0).to_radians(), num(p, "lightHeight", 45.0).clamp(-90.0, 90.0).to_radians());
    let light = Light {
        dir: [h.cos() * a.cos(), -h.cos() * a.sin(), h.sin()],
        intensity: pct("lightIntensity", 100.0),
        highlight: pct("highlight", 60.0),
        highlight_size: pct("highlightSize", 90.0),
        ..Light::default()
    };
    (camera, Lighting { ambient: pct("ambient", 50.0), lights: vec![light] })
}

/// The solid an effect makes of the object's outline polygons.
fn solid(id: &str, p: &Value, polys: &[(Vec<P2>, bool)]) -> Mesh {
    if id == REVOLVE {
        // the axis is the left (or right) edge of the outline's bounds, moved by `offset`
        let xs = polys.iter().flat_map(|(c, _)| c.iter().map(|q| q[0]));
        let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        if lo > hi {
            return Mesh::default();
        }
        let right = p.get("from").and_then(Value::as_str) == Some("right");
        let axis = if right { hi + num(p, "offset", 0.0) } else { lo - num(p, "offset", 0.0) };
        let angle = num(p, "angle", 360.0);
        let segments = num(p, "segments", 64.0).clamp(3.0, 360.0) as usize;
        let mut mesh = Mesh { faces: vec![], closed: true, vertex_normals: vec![] };
        for (c, closed) in polys {
            let m = splinx_three::revolve(c, *closed, axis, angle, segments);
            mesh.closed &= m.closed;
            mesh.faces.extend(m.faces);
        }
        if mesh.faces.is_empty() { Mesh::default() } else { mesh }
    } else if id == INFLATE {
        let rings: Vec<Vec<P2>> = polys.iter().map(|(c, _)| c.clone()).collect();
        let both = p.get("bothSides").and_then(Value::as_bool).unwrap_or(true);
        splinx_three::inflate(&rings, num(p, "depth", 20.0), both, num(p, "resolution", 40.0).clamp(8.0, 96.0) as usize)
    } else {
        let rings: Vec<Vec<P2>> = polys.iter().map(|(c, _)| c.clone()).collect();
        let caps = p.get("cap").and_then(Value::as_bool).unwrap_or(true);
        let (w, h) = (num(p, "bevelWidth", 4.0), num(p, "bevelHeight", 4.0));
        let bevel = match p.get("bevel").and_then(Value::as_str).unwrap_or("none") {
            "classic" => Some(Bevel::classic(w, h)),
            "round" => Some(Bevel::round(w, h, 8)),
            "cove" => Some(Bevel::cove(w, h, 8)),
            "steps" => Some(Bevel::steps(w, h)),
            _ => None,
        };
        splinx_three::extrude_bevelled(&rings, num(p, "depth", 50.0), caps, bevel.as_ref())
    }
}

/// The art of an object with a 3D effect: a group (with the object's id, name and transparency)
/// of the solid's visible faces as filled paths, back to front. Each face is filled with its
/// shaded colour and edged with a hairline of the same colour, so neighbouring faces meet without
/// a seam. `None` without a visible 3D effect or without an outline to turn into a solid.
pub fn three_d_art(n: &Node) -> Option<Node> {
    let fx = n.appearance.effects.iter().rev().find(|e| e.visible && is_three_d(&e.id))?;
    let p = crate::merged_params(&fx.id, &fx.params);
    if fx.id == ROTATE {
        return rotated_art(n, &p);
    }
    let polys: Vec<(Vec<P2>, bool)> = outline(n)
        .iter()
        .flat_map(|(path, _)| crate::stylize::flatten(path))
        .map(|ring| {
            let closed = ring.len() > 2 && ring.first().zip(ring.last()).is_some_and(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs() < 1e-9);
            (ring.iter().map(|q| [q.x, q.y]).collect(), closed)
        })
        .collect();
    let mut mesh = solid(&fx.id, &p, &polys);
    if p.get("smooth").and_then(Value::as_bool).unwrap_or(true) {
        mesh.smooth(40.0);
    }
    let (camera, lighting) = view(&p);
    // a solid can stand in front of the art plane (offsetZ) and turn about a shared pivot
    mesh.translate([0.0, 0.0, num(&p, "offsetZ", 0.0)]);
    let pivot = match (p.get("pivotX").and_then(Value::as_f64), p.get("pivotY").and_then(Value::as_f64)) {
        (Some(x), Some(y)) => Some(([x, y, num(&p, "pivotZ", 0.0)], num(&p, "pivotSize", 0.0))),
        _ => None,
    };
    let faces = splinx_three::draw_about(&mesh, &camera, &lighting, base_color(n), pivot);
    let children: Vec<Arc<Node>> = faces
        .into_iter()
        .map(|f| {
            let subs = f.contours.iter().map(|c| SubPath::polyline(&c.iter().map(|q| Point::new(q[0], q[1])).collect::<Vec<_>>(), true)).collect();
            let rgb = |c: [f64; 3]| Color::rgb(c[0] as f32, c[1] as f32, c[2] as f32);
            let paint = match f.gradient() {
                Some(g) => {
                    let mut gp = GradientPaint::new(Gradient {
                        kind: GradientKind::Linear,
                        stops: vec![GradientStop::new(0.0, rgb(g.from)), GradientStop::new(1.0, rgb(g.to))],
                    });
                    gp.geom = Some(GradientGeom {
                        start: Point::new(g.start[0], g.start[1]),
                        end: Point::new(g.end[0], g.end[1]),
                        aspect: 1.0,
                        focal: None,
                    });
                    Paint::Gradient(Box::new(gp))
                }
                None => Paint::solid(rgb(f.rgb)),
            };
            let ap = Appearance {
                items: vec![AppearanceItem::Fill(FillLayer::new(paint.clone())), AppearanceItem::Stroke(StrokeLayer::new(paint, 0.3))],
                ..Appearance::default()
            };
            let mut face = Node::path(n.id, PathData::new(subs), ap);
            if let NodeKind::Path { rule, .. } = &mut face.kind {
                *rule = FillRule::EvenOdd;
            }
            Arc::new(face)
        })
        .collect();
    let mut g = Node::group(n.id, children);
    (g.visible, g.locked) = (n.visible, n.locked);
    g.name = n.name.clone();
    g.opacity = n.opacity;
    g.blend = n.blend;
    g.isolate = n.isolate;
    g.mask = n.mask.clone();
    g.attrs = n.attrs.clone();
    Some(g)
}

/// 3D Rotate: the object's own art (fills, strokes, type as outlines) with every point turned and
/// projected, so it keeps its look and only tilts in space. Curves are flattened finely first.
fn rotated_art(n: &Node, p: &Value) -> Option<Node> {
    let b = n.geometric_bounds()?;
    let center = [(b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0, 0.0];
    let size = (b.width().powi(2) + b.height().powi(2)).sqrt();
    let (camera, _) = view(p);
    let pr = camera.projector(center, size);
    fn map(n: &Node, pr: &splinx_three::Projector) -> Option<Node> {
        let mut out = n.clone();
        out.appearance.effects.retain(|e| !is_three_d(&e.id));
        match &mut out.kind {
            NodeKind::Path { path, live, .. } => {
                *live = None;
                let subs: Vec<SubPath> = path
                    .subpaths
                    .iter()
                    .filter_map(|sp| {
                        let one = PathData::single(sp.clone());
                        let ring = crate::stylize::flatten(&one).into_iter().next()?;
                        let pts: Vec<Point> = ring
                            .iter()
                            .map(|q| {
                                let (r, _) = pr.project([q.x, q.y, 0.0]);
                                Point::new(r[0], r[1])
                            })
                            .collect();
                        Some(SubPath::polyline(&pts, sp.closed))
                    })
                    .collect();
                *path = PathData::new(subs);
                Some(out)
            }
            NodeKind::Compound { children, .. } | NodeKind::Group { children, .. } => {
                *children = children.iter().filter_map(|c| map(c, pr).map(Arc::new)).collect();
                Some(out)
            }
            NodeKind::Text(_) => crate::reshape::outline_text(&out).and_then(|o| map(&o, pr)),
            _ => None,
        }
    }
    map(n, &pr)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::{Effect, NodeId};
    use splinx_geom::Rect;

    use super::*;

    fn square_with(effect: &str, params: Value) -> Node {
        let path = PathData::single(SubPath::polyline(
            &[Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0), Point::new(0.0, 100.0)],
            true,
        ));
        let mut n = Node::path(NodeId(7), path, Appearance::basic(Paint::solid(Color::rgb(0.2, 0.4, 0.9)), Paint::None, 0.0));
        n.appearance.effects.push(Effect { id: effect.into(), params, visible: true });
        n
    }

    #[test]
    fn extrude_draws_shaded_faces_in_the_objects_place() {
        let n = square_with(EXTRUDE, json!({}));
        assert!(has_three_d(&n) && !crate::is_geometry(EXTRUDE));
        let art = three_d_art(&n).unwrap();
        assert_eq!(art.id, NodeId(7));
        let faces = art.children().unwrap();
        assert!(faces.len() >= 3, "the face and two walls");
        // shades of the fill's blue: never brighter than full light plus highlight
        let b = art.visual_bounds().unwrap();
        assert!(b.intersect(Rect::new(0.0, 0.0, 100.0, 100.0)).area() > 1000.0, "{b:?}");
    }

    #[test]
    fn front_view_without_depth_effect_is_one_face() {
        let n = square_with(EXTRUDE, json!({"rotateX": 0.0, "rotateY": 0.0, "rotateZ": 0.0}));
        assert_eq!(three_d_art(&n).unwrap().children().unwrap().len(), 1);
    }

    #[test]
    fn revolve_sweeps_round_the_left_edge() {
        let n = square_with(REVOLVE, json!({"segments": 24}));
        let art = three_d_art(&n).unwrap();
        let w = art.visual_bounds().unwrap().width();
        // a 100 pt square swept round its left edge is a cylinder 200 pt across
        assert!(w > 150.0, "{w}");
    }

    #[test]
    fn hidden_effect_and_empty_outline_draw_nothing() {
        let mut n = square_with(EXTRUDE, json!({}));
        n.appearance.effects[0].visible = false;
        assert!(three_d_art(&n).is_none());
        let empty = Node::group(NodeId(1), vec![]);
        assert!(three_d_art(&empty).is_none());
    }

    #[test]
    fn inflate_and_rotate_draw_art() {
        let n = square_with(INFLATE, json!({"resolution": 16}));
        assert!(three_d_art(&n).unwrap().children().unwrap().len() > 16);
        let r = square_with(ROTATE, json!({"rotateX": 0.0, "rotateY": 60.0, "rotateZ": 0.0}));
        let art = three_d_art(&r).unwrap();
        // the square itself, half as wide, keeping its blue fill
        let b = art.visual_bounds().unwrap();
        assert!((b.width() - 50.0).abs() < 1.0 && (b.height() - 100.0).abs() < 1.0, "{b:?}");
        assert_eq!(art.appearance.fill().and_then(|f| f.paint.color()), Some(Color::rgb(0.2, 0.4, 0.9)));
        assert!(art.appearance.effects.is_empty());
    }
}
