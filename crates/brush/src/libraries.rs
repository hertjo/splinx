//! The built-in brush libraries (Window › Brush Libraries). All art is original and drawn here in
//! code, left → right and centred on y = 0, as the default brushes are ([`crate::defaults`]).

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use splinx_color::{Color, Paint};
use splinx_doc::{Appearance, AppearanceItem, FillLayer, Node, NodeId};
use splinx_geom::{Anchor, PathData, Point, Rect, SubPath, shapes};

use crate::{ArtBrush, ArtScale, Brush, BrushKind, Calligraphic, Colorization, PatternBrush, PatternFit, Scatter};

/// The extension of brush library files.
pub const BRUSHES_EXT: &str = "sxbrushes";
const FORMAT: &str = "splinx-brushes";

/// A brush library: a name and its brushes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BrushLibrary {
    pub name: String,
    #[serde(default)]
    pub brushes: Vec<Brush>,
}

impl BrushLibrary {
    pub fn len(&self) -> usize {
        self.brushes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.brushes.is_empty()
    }
    pub fn brush(&self, name: &str) -> Option<&Brush> {
        self.brushes.iter().find(|b| b.name == name)
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct File {
    format: String,
    #[serde(flatten)]
    lib: BrushLibrary,
}

/// A library as a `.sxbrushes` file's text.
pub fn write(lib: &BrushLibrary) -> String {
    serde_json::to_string_pretty(&File { format: FORMAT.into(), lib: lib.clone() }).unwrap_or_default()
}

/// Whether `text` looks like a `.sxbrushes` file.
pub fn sniff(text: &str) -> bool {
    text.trim_start().starts_with('{') && text.contains(FORMAT)
}

/// Read a `.sxbrushes` file (`stem`: the name of an unnamed library).
pub fn read(text: &str, stem: &str) -> Result<BrushLibrary, String> {
    let f: File = serde_json::from_str(text).map_err(|e| format!("not a brush library: {e}"))?;
    if f.format != FORMAT {
        return Err(format!("not a brush library (format `{}`)", f.format));
    }
    let mut lib = f.lib;
    if lib.name.trim().is_empty() {
        lib.name = stem.to_string();
    }
    if lib.brushes.len() > 10_000 {
        return Err("too many brushes".into());
    }
    Ok(lib)
}

/// A built-in brush library: its id, name and maker.
pub struct BuiltinBrushLibrary {
    pub id: &'static str,
    pub name: &'static str,
    make: fn() -> Vec<Brush>,
}

pub const BRUSH_LIBRARIES: &[BuiltinBrushLibrary] = &[
    BuiltinBrushLibrary { id: "arrows", name: "Arrows", make: arrows },
    BuiltinBrushLibrary { id: "science-lines", name: "Science Lines", make: science_lines },
    BuiltinBrushLibrary { id: "pens-and-nibs", name: "Pens and Nibs", make: pens },
    BuiltinBrushLibrary { id: "scatter-marks", name: "Scatter Marks", make: scatter_marks },
    BuiltinBrushLibrary { id: "borders", name: "Borders", make: borders },
];

/// Built-in library `id`, made once.
pub fn builtin_brush_library(id: &str) -> Option<Arc<BrushLibrary>> {
    static LIBS: OnceLock<Vec<Arc<BrushLibrary>>> = OnceLock::new();
    let libs = LIBS.get_or_init(|| BRUSH_LIBRARIES.iter().map(|b| Arc::new(BrushLibrary { name: b.name.into(), brushes: (b.make)() })).collect());
    BRUSH_LIBRARIES.iter().position(|b| b.id == id).and_then(|i| libs.get(i).cloned())
}

fn fill(c: Color) -> Appearance {
    Appearance { items: vec![AppearanceItem::Fill(FillLayer::new(Paint::solid(c)))], ..Default::default() }
}

fn path(p: PathData) -> Node {
    Node::path(NodeId(0), p, fill(Color::BLACK))
}

fn group(children: Vec<Node>) -> Node {
    Node::group(NodeId(0), children.into_iter().map(Arc::new).collect())
}

fn poly(pts: &[(f64, f64)]) -> PathData {
    PathData::single(SubPath::polyline(&pts.iter().map(|&(x, y)| Point::new(x, y)).collect::<Vec<_>>(), true))
}

/// An invisible rectangle fixing a pattern tile's size.
fn spacer(w: f64, h: f64) -> Node {
    let mut n = path(shapes::rectangle(Rect::new(0.0, -h / 2.0, w, h / 2.0)));
    n.appearance = Appearance::default();
    n
}

/// A band of half-width `w` along the polyline `pts` (a thick line as a filled outline).
fn band(pts: &[(f64, f64)], w: f64) -> PathData {
    let p: Vec<Point> = pts.iter().map(|&(x, y)| Point::new(x, y)).collect();
    let normal = |i: usize| {
        let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
        let d = b - a;
        let l = d.hypot().max(1e-9);
        splinx_geom::Vec2::new(-d.y / l, d.x / l)
    };
    let mut out: Vec<Point> = (0..p.len()).map(|i| p[i] + normal(i) * w).collect();
    out.extend((0..p.len()).rev().map(|i| p[i] - normal(i) * w));
    PathData::single(SubPath::polyline(&out, true))
}

fn art(name: &str, art: Node, scale: ArtScale) -> Brush {
    Brush { name: name.into(), kind: BrushKind::Art(ArtBrush { art, scale, colorization: Colorization::Tints, ..Default::default() }) }
}

fn pattern(name: &str, side: Node, fit: PatternFit) -> Brush {
    Brush { name: name.into(), kind: BrushKind::Pattern(PatternBrush { side, fit, colorization: Colorization::Tints, ..Default::default() }) }
}

// ---------- Arrows ----------

fn arrows() -> Vec<Brush> {
    let shaft = |x0: f64, x1: f64, w: f64| path(shapes::rectangle(Rect::new(x0, -w, x1, w)));
    let solid_head = |x: f64, len: f64, half: f64| path(poly(&[(x - len, -half), (x, 0.0), (x - len, half)]));
    let open_head = |x: f64| path(band(&[(x - 9.0, -5.0), (x, 0.0), (x - 9.0, 5.0)], 0.6));
    let ends = |a: f64, b: f64| ArtScale::BetweenGuides { start: a, end: b };
    vec![
        art("Arrow, Solid Head", group(vec![shaft(0.0, 88.0, 0.6), solid_head(100.0, 14.0, 4.5)]), ends(0.0, 0.86)),
        art("Arrow, Open Head", group(vec![shaft(0.0, 99.0, 0.6), open_head(100.0)]), ends(0.0, 0.89)),
        art(
            "Arrow, Both Ends",
            group(vec![shaft(12.0, 88.0, 0.6), solid_head(100.0, 14.0, 4.5), path(poly(&[(14.0, -4.5), (0.0, 0.0), (14.0, 4.5)]))]),
            ends(0.14, 0.86),
        ),
        art(
            "Arrow, Tapered",
            path(poly(&[(0.0, -0.2), (82.0, -1.6), (82.0, -5.0), (100.0, 0.0), (82.0, 5.0), (82.0, 1.6), (0.0, 0.2)])),
            ends(0.0, 0.8),
        ),
        art("Harpoon", group(vec![shaft(0.0, 99.0, 0.6), path(poly(&[(86.0, -5.5), (100.0, -0.6), (100.0, 0.6), (86.0, 0.6)]))]), ends(0.0, 0.85)),
        art(
            "Arrow, Dashed",
            group((0..8).map(|i| shaft(i as f64 * 11.0, i as f64 * 11.0 + 7.0, 0.6)).chain([solid_head(100.0, 14.0, 4.5)]).collect()),
            ArtScale::Stretch,
        ),
        art(
            "Arrow, Bar Ends",
            group(vec![
                shaft(0.0, 100.0, 0.6),
                path(shapes::rectangle(Rect::new(0.0, -4.0, 1.2, 4.0))),
                path(shapes::rectangle(Rect::new(98.8, -4.0, 100.0, 4.0))),
            ]),
            ends(0.02, 0.98),
        ),
    ]
}

// ---------- Science lines ----------

fn science_lines() -> Vec<Brush> {
    // One turn of a spring (a coil seen from the side), 8 pt long, 8 pt tall.
    let spring = {
        let pts: Vec<(f64, f64)> = (0..=24)
            .map(|i| {
                let t = i as f64 / 24.0;
                (8.0 * t + 1.6 * (2.0 * PI * t).sin(), -4.0 * (2.0 * PI * t).cos())
            })
            .collect();
        group(vec![spacer(8.0, 8.0), path(band(&pts, 0.45))])
    };
    // One period of a sine wave, 12 × 6 pt.
    let wave = |amp: f64, w: f64| {
        let pts: Vec<(f64, f64)> = (0..=24)
            .map(|i| {
                let t = i as f64 / 24.0;
                (12.0 * t, -amp * (2.0 * PI * t).sin())
            })
            .collect();
        group(vec![spacer(12.0, 2.0 * amp + 2.0 * w), path(band(&pts, w))])
    };
    let zigzag = group(vec![spacer(8.0, 6.0), path(band(&[(0.0, 0.0), (2.0, -2.6), (6.0, 2.6), (8.0, 0.0)], 0.45))]);
    let double = group(vec![path(shapes::rectangle(Rect::new(0.0, -2.0, 10.0, -1.2))), path(shapes::rectangle(Rect::new(0.0, 1.2, 10.0, 2.0)))]);
    // A surface: a line with hatching on one side (fixed walls, ground).
    let hatched =
        group(vec![spacer(6.0, 12.0), path(shapes::rectangle(Rect::new(0.0, -0.5, 6.0, 0.5))), path(band(&[(1.0, 5.0), (5.0, 0.6)], 0.35))]);
    let ladder = group(vec![
        path(shapes::rectangle(Rect::new(0.0, -3.4, 8.0, -2.6))),
        path(shapes::rectangle(Rect::new(0.0, 2.6, 8.0, 3.4))),
        path(shapes::rectangle(Rect::new(3.6, -2.6, 4.4, 2.6))),
    ]);
    let dash_dot = group(vec![
        spacer(14.0, 1.2),
        path(shapes::rectangle(Rect::new(0.0, -0.5, 8.0, 0.5))),
        path(shapes::ellipse(Rect::new(10.4, -0.6, 11.6, 0.6))),
    ]);
    let wedge_dash = group(vec![spacer(4.0, 6.0), path(shapes::rectangle(Rect::new(1.5, -0.5, 2.5, 0.5)))]);
    vec![
        pattern("Spring", spring, PatternFit::Stretch),
        pattern("Wave", wave(2.5, 0.45), PatternFit::Stretch),
        pattern("Wave, Fine", wave(1.5, 0.3), PatternFit::Stretch),
        pattern("Zigzag", zigzag, PatternFit::Stretch),
        pattern("Double Line", double, PatternFit::Stretch),
        pattern("Hatched Surface", hatched, PatternFit::Stretch),
        pattern("Ladder", ladder, PatternFit::Stretch),
        pattern("Dash Dot", dash_dot, PatternFit::Stretch),
        pattern("Dotted Bond", wedge_dash, PatternFit::Stretch),
    ]
}

// ---------- Pens and nibs ----------

fn pens() -> Vec<Brush> {
    let calli = |name: &str, angle: f64, roundness: f64, size: f64| Brush {
        name: name.into(),
        kind: BrushKind::Calligraphic(Calligraphic { angle, roundness, size, variation: [0.0; 3] }),
    };
    vec![
        calli("Fine Point 0.5 pt", 0.0, 100.0, 0.5),
        calli("Round 1 pt", 0.0, 100.0, 1.0),
        calli("Round 2 pt", 0.0, 100.0, 2.0),
        calli("Flat 4 pt, 30°", 30.0, 20.0, 4.0),
        calli("Flat 8 pt, 45°", 45.0, 12.0, 8.0),
        calli("Oval 6 pt", 60.0, 50.0, 6.0),
        calli("Broad Nib 12 pt", 40.0, 8.0, 12.0),
        art(
            "Tapered Both Ends",
            {
                let sp = SubPath::new(
                    vec![
                        Anchor::with_handles(Point::new(0.0, 0.0), Point::new(25.0, 2.0), Point::new(25.0, -2.0)),
                        Anchor::with_handles(Point::new(100.0, 0.0), Point::new(75.0, -2.0), Point::new(75.0, 2.0)),
                    ],
                    true,
                );
                path(PathData::single(sp))
            },
            ArtScale::Stretch,
        ),
        art("Tapered End", path(poly(&[(0.0, -1.5), (100.0, -0.05), (100.0, 0.05), (0.0, 1.5)])), ArtScale::Stretch),
    ]
}

// ---------- Scatter marks ----------

fn scatter_marks() -> Vec<Brush> {
    let scatter = |name: &str, art: Node, size: (f64, f64), spacing: (f64, f64), scatter: (f64, f64), rotation: (f64, f64)| Brush {
        name: name.into(),
        kind: BrushKind::Scatter(Scatter {
            art,
            size,
            spacing,
            scatter,
            rotation,
            rotation_relative_to_path: true,
            colorization: Colorization::Tints,
        }),
    };
    let dot = |r: f64| path(shapes::ellipse(Rect::new(-r, -r, r, r)));
    let ring = {
        let mut n = Node::new(
            NodeId(0),
            splinx_doc::NodeKind::Compound {
                children: vec![
                    Arc::new(path(shapes::ellipse(Rect::new(-2.0, -2.0, 2.0, 2.0)))),
                    Arc::new(path(shapes::ellipse(Rect::new(-1.4, -1.4, 1.4, 1.4)))),
                ],
                rule: splinx_geom::FillRule::EvenOdd,
            },
        );
        n.appearance = fill(Color::BLACK);
        n
    };
    let plus = group(vec![path(shapes::rectangle(Rect::new(-2.0, -0.35, 2.0, 0.35))), path(shapes::rectangle(Rect::new(-0.35, -2.0, 0.35, 2.0)))]);
    let star = path(shapes::star(Point::ZERO, 2.4, 1.0, 5, -90.0));
    let tri = path(shapes::polygon(Point::ZERO, 2.2, 3, -90.0));
    vec![
        scatter("Small Dots", dot(1.0), (100.0, 100.0), (180.0, 180.0), (0.0, 0.0), (0.0, 0.0)),
        scatter("Open Circles", ring, (100.0, 100.0), (150.0, 150.0), (0.0, 0.0), (0.0, 0.0)),
        scatter("Plus Signs", plus, (100.0, 100.0), (160.0, 160.0), (0.0, 0.0), (0.0, 0.0)),
        scatter("Stars", star, (80.0, 120.0), (130.0, 170.0), (-30.0, 30.0), (-20.0, 20.0)),
        scatter("Triangles", tri, (100.0, 100.0), (150.0, 150.0), (0.0, 0.0), (0.0, 0.0)),
        scatter("Particles", dot(1.0), (40.0, 140.0), (60.0, 160.0), (-180.0, 180.0), (0.0, 0.0)),
    ]
}

// ---------- Borders ----------

fn borders() -> Vec<Brush> {
    let ticks = group(vec![
        spacer(6.0, 8.0),
        path(shapes::rectangle(Rect::new(0.0, -0.4, 6.0, 0.4))),
        path(shapes::rectangle(Rect::new(2.6, -4.0, 3.4, 0.0))),
    ]);
    let ruler = group(vec![
        spacer(20.0, 8.0),
        path(shapes::rectangle(Rect::new(0.0, -0.4, 20.0, 0.4))),
        path(shapes::rectangle(Rect::new(0.0, -5.0, 0.6, 0.0))),
        path(shapes::rectangle(Rect::new(9.7, -3.0, 10.3, 0.0))),
        path(shapes::rectangle(Rect::new(4.85, -1.8, 5.15, 0.0))),
        path(shapes::rectangle(Rect::new(14.85, -1.8, 15.15, 0.0))),
    ]);
    let beads = group(vec![spacer(6.0, 4.0), path(shapes::ellipse(Rect::new(1.0, -2.0, 5.0, 2.0)))]);
    let squares = group(vec![spacer(7.0, 4.0), path(shapes::rectangle(Rect::new(1.5, -2.0, 5.5, 2.0)))]);
    let dotted = group(vec![spacer(3.0, 1.0), path(shapes::ellipse(Rect::new(1.0, -0.5, 2.0, 0.5)))]);
    let rope = group(vec![spacer(6.0, 4.0), path(band(&[(0.0, -1.8), (3.0, 0.0), (6.0, 1.8)], 0.7))]);
    vec![
        pattern("Tick Marks", ticks, PatternFit::Stretch),
        pattern("Ruler", ruler, PatternFit::Stretch),
        pattern("Beads", beads, PatternFit::Stretch),
        pattern("Squares", squares, PatternFit::Stretch),
        pattern("Dotted Rule", dotted, PatternFit::Stretch),
        pattern("Rope", rope, PatternFit::Stretch),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_library_has_uniquely_named_brushes_with_bounded_art() {
        let mut seen = std::collections::HashSet::new();
        for b in BRUSH_LIBRARIES {
            assert!(seen.insert(b.id));
            let lib = builtin_brush_library(b.id).unwrap();
            assert!(lib.len() >= 5, "{}", b.name);
            let mut names = std::collections::HashSet::new();
            for br in lib.brushes.iter() {
                assert!(names.insert(br.name.clone()), "{}", br.name);
                let art = match &br.kind {
                    BrushKind::Art(a) => Some(&a.art),
                    BrushKind::Pattern(p) => Some(&p.side),
                    BrushKind::Scatter(s) => Some(&s.art),
                    _ => None,
                };
                if let Some(a) = art {
                    let r = a.geometric_bounds().unwrap();
                    assert!(r.width() > 0.5 && r.height() > 0.5 && r.width() <= 101.0, "{} {r:?}", br.name);
                }
                // Brushes survive a save and a load.
                let back: Brush = serde_json::from_value(serde_json::to_value(br).unwrap()).unwrap();
                assert_eq!(&back, br);
            }
        }
        assert!(builtin_brush_library("nope").is_none());
        let lib = builtin_brush_library("arrows").unwrap();
        assert_eq!(&read(&write(&lib), "x").unwrap(), lib.as_ref());
        assert!(read("{}", "x").is_err());
    }
}
