//! Symbol libraries (Window › Symbol Libraries): the built-in ones are drawn here in code
//! ([`SYMBOL_LIBRARIES`]); user libraries are `.sxsymbols` files ([`write`], [`read`]): JSON holding
//! each symbol's art at its natural size.

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use splinx_color::{Color, Paint};
use splinx_geom::{Anchor, FillRule, PathData, Point, Rect, SubPath, shapes};

use crate::{Appearance, AppearanceItem, FillLayer, LineCap, LineJoin, Node, NodeId, NodeKind, StrokeLayer};

/// The extension of symbol library files.
pub const SYMBOLS_EXT: &str = "sxsymbols";
const FORMAT: &str = "splinx-symbols";

/// One symbol of a library: its name and art, at the size it is placed at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibrarySymbol {
    pub name: String,
    pub art: Node,
}

/// A symbol library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SymbolLibrary {
    pub name: String,
    #[serde(default)]
    pub symbols: Vec<LibrarySymbol>,
}

impl SymbolLibrary {
    pub fn len(&self) -> usize {
        self.symbols.len()
    }
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
    pub fn symbol(&self, name: &str) -> Option<&LibrarySymbol> {
        self.symbols.iter().find(|s| s.name == name)
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    #[serde(flatten)]
    lib: SymbolLibrary,
}

/// A library as a `.sxsymbols` file's text.
pub fn write(lib: &SymbolLibrary) -> String {
    serde_json::to_string_pretty(&File { format: FORMAT.into(), lib: lib.clone() }).unwrap_or_default()
}

/// Whether `text` looks like a `.sxsymbols` file.
pub fn sniff(text: &str) -> bool {
    text.trim_start().starts_with('{') && text.contains(FORMAT)
}

/// Read a `.sxsymbols` file (`stem`: the name of an unnamed library).
pub fn read(text: &str, stem: &str) -> Result<SymbolLibrary, String> {
    let f: File = serde_json::from_str(text).map_err(|e| format!("not a symbol library: {e}"))?;
    if f.format != FORMAT {
        return Err(format!("not a symbol library (format `{}`)", f.format));
    }
    let mut lib = f.lib;
    if lib.name.trim().is_empty() {
        lib.name = stem.to_string();
    }
    if lib.symbols.len() > 10_000 {
        return Err("too many symbols".into());
    }
    Ok(lib)
}

/// A built-in symbol library: its id, name and maker.
pub struct BuiltinSymbolLibrary {
    pub id: &'static str,
    pub name: &'static str,
    make: fn() -> Vec<LibrarySymbol>,
}

pub const SYMBOL_LIBRARIES: &[BuiltinSymbolLibrary] = &[
    BuiltinSymbolLibrary { id: "plot-markers", name: "Plot Markers", make: markers },
    BuiltinSymbolLibrary { id: "arrows-pointers", name: "Arrows and Pointers", make: pointers },
    BuiltinSymbolLibrary { id: "circuit-elements", name: "Circuit Elements", make: circuits },
    BuiltinSymbolLibrary { id: "lab-equipment", name: "Lab Equipment", make: lab },
    BuiltinSymbolLibrary { id: "cells-molecules", name: "Cells and Molecules", make: biology },
    BuiltinSymbolLibrary { id: "annotations", name: "Annotations", make: annotations },
];

/// Built-in library `id`, made once.
pub fn builtin_symbol_library(id: &str) -> Option<Arc<SymbolLibrary>> {
    static LIBS: OnceLock<Vec<Arc<SymbolLibrary>>> = OnceLock::new();
    let libs = LIBS.get_or_init(|| SYMBOL_LIBRARIES.iter().map(|b| Arc::new(SymbolLibrary { name: b.name.into(), symbols: (b.make)() })).collect());
    SYMBOL_LIBRARIES.iter().position(|b| b.id == id).and_then(|i| libs.get(i).cloned())
}

// ---------- drawing helpers ----------

const INK: Color = Color::BLACK;

fn filled(c: Color) -> Appearance {
    Appearance { items: vec![AppearanceItem::Fill(FillLayer::new(Paint::solid(c)))], ..Default::default() }
}

fn stroked(w: f64) -> Appearance {
    let mut s = StrokeLayer::new(Paint::solid(INK), w);
    s.cap = LineCap::Round;
    s.join = LineJoin::Round;
    Appearance { items: vec![AppearanceItem::Stroke(s)], ..Default::default() }
}

fn both(fill: Color, w: f64) -> Appearance {
    let mut a = stroked(w);
    a.items.insert(0, AppearanceItem::Fill(FillLayer::new(Paint::solid(fill))));
    a
}

fn node(p: PathData, a: Appearance) -> Node {
    Node::path(NodeId(0), p, a)
}

fn group(children: Vec<Node>) -> Node {
    Node::group(NodeId(0), children.into_iter().map(Arc::new).collect())
}

fn sym(name: &str, art: Node) -> LibrarySymbol {
    LibrarySymbol { name: name.into(), art }
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn poly(pts: &[(f64, f64)], closed: bool) -> PathData {
    PathData::single(SubPath::polyline(&pts.iter().map(|&(x, y)| pt(x, y)).collect::<Vec<_>>(), closed))
}

fn circle(cx: f64, cy: f64, r: f64) -> PathData {
    shapes::ellipse(Rect::new(cx - r, cy - r, cx + r, cy + r))
}

fn line(a: (f64, f64), b: (f64, f64)) -> PathData {
    shapes::line(pt(a.0, a.1), pt(b.0, b.1))
}

/// A smooth open curve through `pts` (Catmull–Rom handles).
fn smooth(pts: &[(f64, f64)], closed: bool) -> PathData {
    let p: Vec<Point> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
    let n = p.len();
    let at = |i: isize| -> Point { if closed { p[i.rem_euclid(n as isize) as usize] } else { p[i.clamp(0, n as isize - 1) as usize] } };
    let anchors = (0..n as isize)
        .map(|i| {
            let t = (at(i + 1) - at(i - 1)) / 6.0;
            Anchor::with_handles(at(i), at(i) - t, at(i) + t)
        })
        .collect();
    PathData::single(SubPath::new(anchors, closed))
}

fn compound(paths: Vec<PathData>, a: Appearance) -> Node {
    let children = paths.into_iter().map(|p| Arc::new(node(p, Appearance::default()))).collect();
    let mut n = Node::new(NodeId(0), NodeKind::Compound { children, rule: FillRule::EvenOdd });
    n.appearance = a;
    n
}

// ---------- Plot markers (8 pt) ----------

fn markers() -> Vec<LibrarySymbol> {
    let f = || filled(INK);
    let open = || both(Color::WHITE, 1.0);
    let tri = |rot: f64| shapes::polygon(Point::ZERO, 4.6, 3, rot);
    let diamond = poly(&[(0.0, -4.6), (4.0, 0.0), (0.0, 4.6), (-4.0, 0.0)], true);
    let plus = |a: Appearance| group(vec![node(line((-4.0, 0.0), (4.0, 0.0)), a.clone()), node(line((0.0, -4.0), (0.0, 4.0)), a)]);
    let cross = |a: Appearance| group(vec![node(line((-3.2, -3.2), (3.2, 3.2)), a.clone()), node(line((-3.2, 3.2), (3.2, -3.2)), a)]);
    vec![
        sym("Circle", node(circle(0.0, 0.0, 4.0), f())),
        sym("Square", node(shapes::rectangle(Rect::new(-3.6, -3.6, 3.6, 3.6)), f())),
        sym("Diamond", node(diamond.clone(), f())),
        sym("Triangle Up", node(tri(-90.0), f())),
        sym("Triangle Down", node(tri(90.0), f())),
        sym("Pentagon", node(shapes::polygon(Point::ZERO, 4.3, 5, -90.0), f())),
        sym("Hexagon", node(shapes::polygon(Point::ZERO, 4.2, 6, 0.0), f())),
        sym("Star", node(shapes::star(Point::ZERO, 5.0, 2.1, 5, -90.0), f())),
        sym("Plus", plus(stroked(1.4))),
        sym("Cross", cross(stroked(1.4))),
        sym("Open Circle", node(circle(0.0, 0.0, 3.6), open())),
        sym("Open Square", node(shapes::rectangle(Rect::new(-3.3, -3.3, 3.3, 3.3)), open())),
        sym("Open Diamond", node(poly(&[(0.0, -4.2), (3.6, 0.0), (0.0, 4.2), (-3.6, 0.0)], true), open())),
        sym("Open Triangle", node(shapes::polygon(Point::ZERO, 4.2, 3, -90.0), open())),
    ]
}

// ---------- Arrows and pointers ----------

fn pointers() -> Vec<LibrarySymbol> {
    let f = || filled(INK);
    let curved = {
        // A quarter-circle arrow: a band along the arc with a head at its end.
        let (r0, r1) = (9.0, 13.0);
        let arc = |r: f64, rev: bool| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = (0..=16)
                .map(|i| {
                    let t = PI * (1.0 + 0.5 * i as f64 / 16.0);
                    (r * t.cos(), r * t.sin())
                })
                .collect();
            if rev {
                v.reverse();
            }
            v
        };
        let mut pts = arc(r1, false);
        pts.extend([(0.0, -r1 - 3.0), (7.0, -(r0 + r1) / 2.0), (0.0, -r0 + 3.0)]);
        pts.extend(arc(r0, true));
        node(poly(&pts, true), f())
    };
    vec![
        sym("Block Arrow", node(poly(&[(-14.0, -3.5), (4.0, -3.5), (4.0, -8.0), (14.0, 0.0), (4.0, 8.0), (4.0, 3.5), (-14.0, 3.5)], true), f())),
        sym(
            "Double Block Arrow",
            node(
                poly(
                    &[
                        (-14.0, 0.0),
                        (-5.0, -8.0),
                        (-5.0, -3.5),
                        (5.0, -3.5),
                        (5.0, -8.0),
                        (14.0, 0.0),
                        (5.0, 8.0),
                        (5.0, 3.5),
                        (-5.0, 3.5),
                        (-5.0, 8.0),
                    ],
                    true,
                ),
                f(),
            ),
        ),
        sym("Chevron", node(poly(&[(-8.0, -8.0), (0.0, -8.0), (8.0, 0.0), (0.0, 8.0), (-8.0, 8.0), (0.0, 0.0)], true), f())),
        sym("Curved Arrow", curved),
        sym(
            "Pointer",
            node(poly(&[(0.0, 0.0), (0.0, 16.0), (4.0, 12.2), (7.0, 18.6), (9.4, 17.4), (6.5, 11.2), (11.6, 11.2)], true), both(Color::WHITE, 1.0)),
        ),
        sym(
            "Callout",
            node(
                poly(&[(-16.0, -10.0), (16.0, -10.0), (16.0, 6.0), (-2.0, 6.0), (-8.0, 12.0), (-8.0, 6.0), (-16.0, 6.0)], true),
                both(Color::WHITE, 1.0),
            ),
        ),
        sym(
            "Equilibrium Arrows",
            group(vec![
                node(poly(&[(-14.0, -2.6), (14.0, -2.6), (8.0, -6.6)], false), stroked(1.0)),
                node(poly(&[(14.0, 2.6), (-14.0, 2.6), (-8.0, 6.6)], false), stroked(1.0)),
            ]),
        ),
    ]
}

// ---------- Circuit elements (1 pt lines, leads to the edges) ----------

fn circuits() -> Vec<LibrarySymbol> {
    let s = || stroked(1.0);
    let zig: Vec<(f64, f64)> = std::iter::once((-20.0, 0.0))
        .chain([(-10.0, 0.0), (-8.33, -4.0), (-5.0, 4.0), (-1.67, -4.0), (1.67, 4.0), (5.0, -4.0), (8.33, 4.0), (10.0, 0.0), (20.0, 0.0)])
        .collect();
    let coil = {
        let mut v = vec![(-20.0, 0.0), (-12.0, 0.0)];
        for k in 0..4 {
            let x0 = -12.0 + 6.0 * k as f64;
            v.extend((1..=12).map(|i| {
                let t = PI * i as f64 / 12.0;
                (x0 + 3.0 - 3.0 * t.cos(), -4.0 * t.sin())
            }));
        }
        v.push((20.0, 0.0));
        v
    };
    vec![
        sym("Resistor", node(poly(&zig, false), s())),
        sym(
            "Capacitor",
            group(vec![
                node(line((-20.0, 0.0), (-2.0, 0.0)), s()),
                node(line((2.0, 0.0), (20.0, 0.0)), s()),
                node(line((-2.0, -8.0), (-2.0, 8.0)), stroked(1.4)),
                node(line((2.0, -8.0), (2.0, 8.0)), stroked(1.4)),
            ]),
        ),
        sym("Inductor", node(poly(&coil, false), s())),
        sym(
            "Battery",
            group(vec![
                node(line((-20.0, 0.0), (-3.0, 0.0)), s()),
                node(line((3.0, 0.0), (20.0, 0.0)), s()),
                node(line((-3.0, -9.0), (-3.0, 9.0)), s()),
                node(line((3.0, -4.5), (3.0, 4.5)), stroked(2.2)),
            ]),
        ),
        sym(
            "Voltage Source",
            group(vec![
                node(line((-20.0, 0.0), (-8.0, 0.0)), s()),
                node(line((8.0, 0.0), (20.0, 0.0)), s()),
                node(circle(0.0, 0.0, 8.0), s()),
                node(line((-5.0, 0.0), (-1.4, 0.0)), stroked(0.8)),
                node(line((-3.2, -1.8), (-3.2, 1.8)), stroked(0.8)),
                node(line((1.6, 0.0), (5.0, 0.0)), stroked(0.8)),
            ]),
        ),
        sym(
            "Diode",
            group(vec![
                node(line((-20.0, 0.0), (-5.0, 0.0)), s()),
                node(line((5.0, 0.0), (20.0, 0.0)), s()),
                node(poly(&[(-5.0, -6.0), (5.0, 0.0), (-5.0, 6.0)], true), both(INK, 1.0)),
                node(line((5.0, -6.0), (5.0, 6.0)), s()),
            ]),
        ),
        sym(
            "Switch",
            group(vec![
                node(line((-20.0, 0.0), (-8.0, 0.0)), s()),
                node(line((8.0, 0.0), (20.0, 0.0)), s()),
                node(line((-8.0, 0.0), (7.0, -7.0)), s()),
                node(circle(-8.0, 0.0, 1.3), filled(INK)),
                node(circle(8.0, 0.0, 1.3), filled(INK)),
            ]),
        ),
        sym(
            "Ground",
            group(vec![
                node(line((0.0, -10.0), (0.0, 0.0)), s()),
                node(line((-8.0, 0.0), (8.0, 0.0)), s()),
                node(line((-5.0, 3.0), (5.0, 3.0)), s()),
                node(line((-2.0, 6.0), (2.0, 6.0)), s()),
            ]),
        ),
        sym(
            "Lamp",
            group(vec![
                node(line((-20.0, 0.0), (-8.0, 0.0)), s()),
                node(line((8.0, 0.0), (20.0, 0.0)), s()),
                node(circle(0.0, 0.0, 8.0), s()),
                node(line((-5.66, -5.66), (5.66, 5.66)), s()),
                node(line((-5.66, 5.66), (5.66, -5.66)), s()),
            ]),
        ),
        sym("Junction", node(circle(0.0, 0.0, 1.8), filled(INK))),
    ]
}

// ---------- Lab equipment (1 pt outlines, a liquid where it helps) ----------

fn lab() -> Vec<LibrarySymbol> {
    let glass = || both(Color::WHITE, 1.0);
    let liquid = || filled(Color::rgb8(0xbf, 0xd4, 0xff));
    let s = || stroked(1.0);
    let beaker_out = poly(&[(-12.0, -16.0), (-11.0, -15.0), (-11.0, 16.0), (11.0, 16.0), (11.0, -16.0)], false);
    let flask = poly(&[(-3.5, -18.0), (-3.5, -6.0), (-13.0, 14.0), (-13.0, 16.0), (13.0, 16.0), (13.0, 14.0), (3.5, -6.0), (3.5, -18.0)], false);
    let rb = {
        // A round-bottom flask: neck plus a circle, as one outline.
        let mut v = vec![(-3.0, -20.0), (-3.0, -7.6)];
        let (cy, r) = (4.0, 12.0);
        let a0 = (3.0f64 / r).asin();
        v.extend((0..=40).map(|i| {
            let t = -PI / 2.0 - a0 - (2.0 * PI - 2.0 * a0) * i as f64 / 40.0;
            (r * t.cos(), cy - r * t.sin())
        }));
        v.extend([(3.0, -7.6), (3.0, -20.0)]);
        v.iter().map(|&(x, y)| (x, y)).collect::<Vec<_>>()
    };
    vec![
        sym(
            "Beaker",
            group(vec![
                node(poly(&[(-11.0, 2.0), (11.0, 2.0), (11.0, 16.0), (-11.0, 16.0)], true), liquid()),
                node(beaker_out, s()),
                node(line((-11.0, -6.0), (-6.0, -6.0)), stroked(0.6)),
                node(line((-11.0, 2.0), (-6.0, 2.0)), stroked(0.6)),
                node(line((-11.0, 10.0), (-6.0, 10.0)), stroked(0.6)),
            ]),
        ),
        sym(
            "Erlenmeyer Flask",
            group(vec![
                node(poly(&[(-8.6, 5.0), (8.6, 5.0), (13.0, 14.0), (13.0, 16.0), (-13.0, 16.0), (-13.0, 14.0)], true), liquid()),
                node(flask, s()),
            ]),
        ),
        sym(
            "Round-Bottom Flask",
            group(vec![node(smooth(&[(-11.0, 7.0), (0.0, 16.0), (11.0, 7.0)], false), Appearance::default()), node(poly(&rb, false), s())]),
        ),
        sym(
            "Test Tube",
            group(vec![
                node(poly(&[(-4.0, -20.0), (-4.0, 14.0), (0.0, 18.0), (4.0, 14.0), (4.0, -20.0)], false), s()),
                node(poly(&[(-4.0, 4.0), (4.0, 4.0), (4.0, 14.0), (0.0, 18.0), (-4.0, 14.0)], true), liquid()),
            ]),
        ),
        sym(
            "Petri Dish",
            group(vec![
                node(shapes::ellipse(Rect::new(-16.0, -5.0, 16.0, 5.0)), glass()),
                node(shapes::ellipse(Rect::new(-13.0, -3.4, 13.0, 3.4)), liquid()),
            ]),
        ),
        sym(
            "Graduated Cylinder",
            group(vec![
                node(poly(&[(-5.0, -2.0), (5.0, -2.0), (5.0, 16.0), (-5.0, 16.0)], true), liquid()),
                node(poly(&[(-6.5, -20.0), (-5.0, -18.5), (-5.0, 16.0), (5.0, 16.0), (5.0, -20.0)], false), s()),
                node(line((-9.0, 16.0), (9.0, 16.0)), stroked(1.4)),
                group((0..6).map(|k| node(line((-5.0, -14.0 + 5.0 * k as f64), (-2.0, -14.0 + 5.0 * k as f64)), stroked(0.5))).collect()),
            ]),
        ),
        sym(
            "Pipette",
            group(vec![
                node(shapes::rounded_rectangle(Rect::new(-2.5, -20.0, 2.5, -10.0), 2.5), glass()),
                node(poly(&[(-1.6, -10.0), (-1.6, 12.0), (0.0, 20.0), (1.6, 12.0), (1.6, -10.0)], false), s()),
            ]),
        ),
    ]
}

// ---------- Cells and molecules ----------

fn biology() -> Vec<LibrarySymbol> {
    let membrane = || both(Color::rgb8(0xfd, 0xf0, 0xd5), 1.0);
    let nucleus = || both(Color::rgb8(0xd9, 0xc8, 0xf0), 0.8);
    let cell = group(vec![
        node(smooth(&[(-18.0, 0.0), (-12.0, -12.0), (2.0, -14.0), (16.0, -6.0), (17.0, 6.0), (6.0, 14.0), (-10.0, 12.0)], true), membrane()),
        node(circle(-1.0, 0.0, 5.5), nucleus()),
        node(circle(0.5, -1.0, 1.4), filled(Color::rgb8(0x6e, 0x4f, 0xa8))),
    ]);
    let bacterium = group(vec![
        node(shapes::rounded_rectangle(Rect::new(-16.0, -6.0, 16.0, 6.0), 6.0), both(Color::rgb8(0xd8, 0xf0, 0xd0), 1.0)),
        node(smooth(&[(-10.0, 0.0), (-4.0, -2.0), (2.0, 2.0), (8.0, -1.0)], false), stroked(0.7)),
        node(smooth(&[(16.0, 0.0), (19.0, -3.0), (22.0, 2.0), (25.0, -2.0)], false), stroked(0.7)),
    ]);
    let virus = {
        let mut parts = vec![];
        for k in 0..12 {
            let t = 2.0 * PI * k as f64 / 12.0;
            let (c, s) = (t.cos(), t.sin());
            parts.push(node(line((9.0 * c, 9.0 * s), (13.0 * c, 13.0 * s)), stroked(0.9)));
            parts.push(node(circle(14.0 * c, 14.0 * s, 1.5), filled(INK)));
        }
        parts.push(node(circle(0.0, 0.0, 9.0), both(Color::rgb8(0xff, 0xdd, 0xd5), 1.0)));
        group(parts)
    };
    let dna = {
        let strand = |ph: f64| -> Vec<(f64, f64)> {
            (0..=32)
                .map(|i| {
                    let x = -18.0 + 36.0 * i as f64 / 32.0;
                    (x, 6.0 * (2.0 * PI * x / 18.0 + ph).sin())
                })
                .collect()
        };
        let mut parts: Vec<Node> = (0..10)
            .map(|k| {
                let x = -16.2 + 3.6 * k as f64;
                let (a, b) = (6.0 * (2.0 * PI * x / 18.0).sin(), 6.0 * (2.0 * PI * x / 18.0 + PI).sin());
                node(line((x, a), (x, b)), stroked(0.6))
            })
            .collect();
        parts.push(node(smooth(&strand(0.0), false), stroked(1.3)));
        parts.push(node(smooth(&strand(PI), false), stroked(1.3)));
        group(parts)
    };
    let atom = {
        let orbit = |deg: f64| {
            let mut p = shapes::ellipse(Rect::new(-16.0, -5.5, 16.0, 5.5));
            p = p.transformed(splinx_geom::Affine::rotate(deg.to_radians()));
            node(p, stroked(0.8))
        };
        group(vec![orbit(0.0), orbit(60.0), orbit(-60.0), node(circle(0.0, 0.0, 2.6), filled(INK))])
    };
    let membrane_patch = {
        let mut parts = vec![];
        for k in 0..7 {
            let x = -15.0 + 5.0 * k as f64;
            for (y, dir) in [(-6.0, 1.0), (6.0, -1.0)] {
                parts.push(node(circle(x, y, 2.0), filled(Color::rgb8(0x3b, 0x5b, 0xdb))));
                parts.push(node(smooth(&[(x - 0.6, y + dir * 2.0), (x - 1.0, y + dir * 4.0), (x - 0.4, y + dir * 6.0)], false), stroked(0.6)));
                parts.push(node(smooth(&[(x + 0.6, y + dir * 2.0), (x + 1.0, y + dir * 4.0), (x + 0.4, y + dir * 6.0)], false), stroked(0.6)));
            }
        }
        group(parts)
    };
    let mito = group(vec![
        node(shapes::ellipse(Rect::new(-18.0, -8.0, 18.0, 8.0)), both(Color::rgb8(0xff, 0xe3, 0xc4), 1.0)),
        node(
            poly(&[(-13.0, 0.0), (-10.0, -5.0), (-7.0, 4.0), (-3.0, -5.0), (0.0, 4.0), (4.0, -5.0), (7.0, 4.0), (10.0, -5.0), (13.0, 0.0)], false),
            stroked(0.7),
        ),
    ]);
    vec![
        sym("Animal Cell", cell),
        sym("Bacterium", bacterium),
        sym("Virus", virus),
        sym("DNA Double Helix", dna),
        sym("Atom", atom),
        sym("Lipid Bilayer", membrane_patch),
        sym("Mitochondrion", mito),
    ]
}

// ---------- Annotations ----------

fn annotations() -> Vec<LibrarySymbol> {
    let f = || filled(INK);
    vec![
        sym(
            "Scale Bar",
            group(vec![
                node(shapes::rectangle(Rect::new(-20.0, -1.5, 0.0, 1.5)), f()),
                node(shapes::rectangle(Rect::new(0.0, -1.5, 20.0, 1.5)), both(Color::WHITE, 0.8)),
                node(line((-20.0, -4.0), (-20.0, 4.0)), stroked(0.8)),
                node(line((20.0, -4.0), (20.0, 4.0)), stroked(0.8)),
            ]),
        ),
        sym(
            "North Arrow",
            group(vec![
                node(poly(&[(0.0, -16.0), (6.0, 10.0), (0.0, 5.0)], true), f()),
                node(poly(&[(0.0, -16.0), (-6.0, 10.0), (0.0, 5.0)], true), both(Color::WHITE, 0.8)),
            ]),
        ),
        sym("Check Mark", node(poly(&[(-8.0, 0.0), (-3.0, 6.0), (8.0, -7.0)], false), stroked(2.4))),
        sym("Cross Mark", group(vec![node(line((-6.0, -6.0), (6.0, 6.0)), stroked(2.4)), node(line((-6.0, 6.0), (6.0, -6.0)), stroked(2.4))])),
        sym(
            "Warning",
            group(vec![
                node(poly(&[(0.0, -11.0), (12.0, 9.0), (-12.0, 9.0)], true), both(Color::rgb8(0xff, 0xd4, 0x3b), 1.2)),
                node(line((0.0, -4.0), (0.0, 2.5)), stroked(1.8)),
                node(circle(0.0, 5.6, 1.1), f()),
            ]),
        ),
        sym("Magnifier", group(vec![node(circle(-2.0, -2.0, 8.0), both(Color::WHITE, 1.6)), node(line((3.8, 3.8), (11.0, 11.0)), stroked(3.0))])),
        sym(
            "Info",
            group(vec![
                node(circle(0.0, 0.0, 10.0), both(Color::WHITE, 1.2)),
                node(circle(0.0, -5.0, 1.4), f()),
                node(line((0.0, -1.0), (0.0, 6.0)), stroked(2.0)),
            ]),
        ),
        sym("Bracket", node(poly(&[(-4.0, -14.0), (0.0, -14.0), (0.0, 14.0), (-4.0, 14.0)], false), stroked(1.0))),
        sym("Ring", compound(vec![circle(0.0, 0.0, 10.0), circle(0.0, 0.0, 8.0)], filled(INK))),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_symbol_libraries_are_complete_and_round_trip() {
        let mut ids = std::collections::HashSet::new();
        for b in SYMBOL_LIBRARIES {
            assert!(ids.insert(b.id));
            let lib = builtin_symbol_library(b.id).unwrap();
            assert!(lib.len() >= 6, "{}", b.name);
            let mut names = std::collections::HashSet::new();
            for s in &lib.symbols {
                assert!(names.insert(s.name.clone()), "{}", s.name);
                let r = s.art.geometric_bounds().unwrap();
                assert!(r.width() >= 2.0 && r.width() <= 60.0 && r.height() >= 2.0 && r.height() <= 60.0, "{} {r:?}", s.name);
            }
            let back = read(&write(&lib), "x").unwrap();
            assert_eq!(&back, lib.as_ref());
        }
        assert!(read("{\"format\":\"other\"}", "x").is_err());
        assert!(sniff(&write(&builtin_symbol_library("annotations").unwrap())));
    }
}
