//! Insert (`insert.*`): ready-made, editable building blocks for figures (labels, arrows, callouts, braces, scale
//! bars, axes and plots, panel grids, legends, flowcharts, …), each made of ordinary objects by the commands a
//! person would use, in one undo step, sized from the document's label size ([`splinx_doc::Document::label_size`]).

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_geom::Point;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "insert.list",
            "Insert Items",
            [],
            None,
            "{} → [{id, name, category, keywords}] the building blocks insert.item makes",
            has_doc,
            list
        ),
        cmd!(
            "insert.item",
            "Insert",
            [],
            None,
            "{item: id (insert.list), x?, y?: where its centre goes (the first artboard's centre), width?, height?: the size to fill (panel grids, axes, plots, grids)} a ready-made, editable building block (label, arrow, callout, brace, scale bar, axes, plot, panel grid, legend, colour bar, flowchart, tree, network, …) sized from the document's label size; or {path: one of insert.mine, x?, y?} one of your own, at the size it was saved; one undo step; selects it → {ids, item} or {ids, path}",
            has_doc,
            item
        ),
        cmd!(
            query "insert.mine",
            "My Inserts",
            [],
            None,
            "{} → [{name, path, modified (unix s)}] your own building blocks (saved with insert.save), newest first; insert.item {path} places one",
            always,
            list_mine
        ),
        cmd!(
            "insert.save",
            "Save Selection to Insert Gallery",
            ["Object"],
            None,
            "{name: text} the selected objects saved as one of your own building blocks (in the Splinx support folder's Templates/Inserts; one of the same name is replaced), with the images, symbols, swatches and styles they use; it shows first in the Insert gallery and places as a new, editable copy at the size it was saved (insert.item {path}); the clipboard is left as it was → {name, path, objects}",
            has_selection,
            save_mine
        ),
        cmd!(
            "insert.delete",
            "Delete My Insert",
            [],
            None,
            "{path: one of insert.mine} remove one of your own building blocks → {path}",
            always,
            delete_mine
        ),
    ]
}

/// Where your own building blocks live (beside your templates).
pub fn my_inserts_dir() -> Option<std::path::PathBuf> {
    super::templates::my_templates_dir().map(|d| d.join("Inserts"))
}

/// Your own building blocks: (name, path, modified in unix seconds), newest first.
pub fn mine() -> Vec<(String, String, u64)> {
    let Some(dir) = my_inserts_dir() else { return vec![] };
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(String, String, u64)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "splinx"))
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

fn list_mine(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!(mine().into_iter().map(|(name, path, modified)| json!({"name": name, "path": path, "modified": modified})).collect::<Vec<_>>()))
}

/// `path` when it is one of your building blocks (a file in the inserts folder), else an error.
fn my_insert(c: &str, path: &str) -> Result<std::path::PathBuf> {
    let dir = my_inserts_dir().ok_or_else(|| bad(c, "no inserts folder"))?;
    let p = std::path::PathBuf::from(path);
    match (p.canonicalize(), dir.canonicalize()) {
        (Ok(p), Ok(d)) if p.starts_with(&d) && p.extension().is_some_and(|x| x == "splinx") => Ok(p),
        _ => Err(bad(c, format!("`{path}` is not one of your inserts (insert.mine)"))),
    }
}

/// A session holding only what `s`'s clipboard would paste: the copied objects in a page fitted round them.
/// `s`'s clipboard is left as it was.
fn selection_alone(s: &mut Session) -> Result<Session> {
    let keep = s.clipboard.clone();
    let copied = s.execute("edit.copy", &json!({}));
    let clip = std::mem::replace(&mut s.clipboard, keep);
    copied?;
    let st = s.doc()?;
    let b = st.doc.bounds_of(&st.selection.in_paint_order(&st.doc), false).ok_or_else(|| bad("insert.save", "the selection has no size"))?;
    let label = st.doc.label_size;
    let mut t = Session::new();
    let pad = 8.0;
    t.execute("file.new", &json!({"width": (b.width() + 2.0 * pad).max(1.0), "height": (b.height() + 2.0 * pad).max(1.0)}))?;
    t.edit("Label Size", |d, _| {
        d.label_size = label;
        Ok(())
    })?;
    t.clipboard = clip;
    t.execute("edit.pasteInPlace", &json!({}))?;
    // its corner at the page's, a margin in
    let board = t.doc()?.doc.artboards.first().map(|a| a.rect).unwrap_or_default();
    t.execute("object.move", &json!({"dx": board.x0 + pad - b.x0, "dy": board.y0 + pad - b.y0}))?;
    t.execute("select.set", &json!({"ids": []}))?;
    Ok(t)
}

fn save_mine(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "insert.save";
    let name =
        p.get("name").and_then(Value::as_str).map(super::templates::file_name).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "pass a name"))?;
    let dir = my_inserts_dir().ok_or_else(|| bad(C, "no support folder to keep inserts in"))?;
    std::fs::create_dir_all(&dir).map_err(|e| bad(C, format!("can't make {}: {e}", dir.display())))?;
    let mut t = selection_alone(s)?;
    let objects = t.doc()?.doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum::<usize>();
    let path = dir.join(format!("{name}.splinx")).to_string_lossy().to_string();
    t.execute("document.export", &json!({"path": path, "format": "splinx"}))?;
    Ok(json!({"name": name, "path": path, "objects": objects}))
}

fn delete_mine(_s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "insert.delete";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "pass path"))?;
    let file = my_insert(C, path)?;
    std::fs::remove_file(&file).map_err(|e| bad(C, format!("can't delete: {e}")))?;
    Ok(json!({"path": path}))
}

/// One of your own building blocks placed with its centre at `at`, in one undo step, selected.
fn item_mine(s: &mut Session, path: &str, at: Point) -> Result<Value> {
    const C: &str = "insert.item";
    let file = my_insert(C, path)?;
    let mut t = Session::new();
    t.execute("document.open", &json!({"path": file.to_string_lossy()}))?;
    t.execute("select.all", &json!({}))?;
    t.execute("edit.copy", &json!({}))?;
    let name = file.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let keep = std::mem::replace(&mut s.clipboard, std::mem::take(&mut t.clipboard));
    let opened = s.begin_transaction(&format!("Insert {name}"));
    let mode = std::mem::take(&mut s.draw_mode);
    let placed = (|| -> Result<Vec<u64>> {
        s.execute("edit.pasteInPlace", &json!({}))?;
        let st = s.doc()?;
        let sel = st.selection.in_paint_order(&st.doc);
        let b = st.doc.bounds_of(&sel, false).ok_or_else(|| bad(C, "it has nothing in it"))?;
        let ids: Vec<u64> = sel.iter().map(|i| i.0).collect();
        let c = b.center();
        s.execute("object.move", &json!({"dx": at.x - c.x, "dy": at.y - c.y}))?;
        s.execute("select.set", &json!({"ids": ids}))?;
        Ok(ids)
    })();
    s.draw_mode = mode;
    s.clipboard = keep;
    if opened {
        s.end_transaction();
    }
    let ids = placed?;
    Ok(json!({"ids": ids, "path": path}))
}

/// One building block: its id, name, category and search words.
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub keywords: &'static str,
    build: fn(&mut B) -> Result<()>,
    /// Make one group of it (else its parts stay loose and selected: panels, diagrams).
    group: bool,
}

const fn it(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    keywords: &'static str,
    group: bool,
    build: fn(&mut B) -> Result<()>,
) -> Item {
    Item { id, name, category, keywords, build, group }
}

/// The catalogue, in the order the gallery shows it.
pub static ITEMS: &[Item] = &[
    it("label", "Label", "Annotate", "text caption note", true, label),
    it("arrow", "Arrow", "Annotate", "pointer line", true, arrow),
    it("labelled-arrow", "Labelled arrow", "Annotate", "arrow text annotation", true, labelled_arrow),
    it("callout", "Callout", "Annotate", "leader line note point annotation", true, callout),
    it("brace", "Brace", "Annotate", "curly bracket span range group", true, brace),
    it("highlight", "Highlight box", "Annotate", "frame emphasis region dashed", true, highlight),
    it("marker", "Numbered marker", "Annotate", "step number badge circle", true, marker),
    it("scale-bar", "Scale bar", "Annotate", "microscopy length micrometre ruler", true, scale_bar),
    it("detail-view", "3D detail view", "Annotate", "zoom inset magnifier close-up local mesh linked solid", true, detail_view),
    it("axes", "Axes", "Math", "coordinate system x y axis ticks", true, axes),
    it("plot", "Function plot", "Math", "graph curve sine axes", true, plot),
    it("vector", "Vector", "Math", "arrow origin linear algebra", true, vector),
    it("angle", "Angle", "Math", "theta arc geometry", true, angle),
    it("grid", "Coordinate grid", "Math", "graph paper lattice", true, grid),
    it("domain-coloring", "Domain coloring", "Math", "complex function phase modulus zeros poles f(z) colouring", true, domain_coloring),
    it("conformal-grid", "Conformal grid", "Math", "complex map warp z^2 exp mobius", true, conformal_grid),
    it("linear-map", "Linear map", "Math", "matrix shear plane grid basis determinant transformation", true, linear_map),
    it("eigenvectors", "Eigenvectors", "Math", "eigenvalue eigenline matrix symmetric", true, eigenvectors),
    it("svd", "Singular values", "Math", "svd ellipse unit circle matrix decomposition", true, svd_plane),
    it(
        "construction",
        "Construction",
        "Math",
        "dynamic geometry euclid compass ruler circle intersection drag point equilateral",
        true,
        construction,
    ),
    it("proof-thales", "Thales' theorem", "Math", "proof geometry semicircle right angle diameter circle", true, proof_thales),
    it("proof-angle-sum", "Angle sum", "Math", "proof geometry triangle angles 180 parallel alternate", true, proof_angle_sum),
    it("proof-pythagoras", "Pythagoras", "Math", "proof geometry right triangle squares rearrangement hypotenuse", true, proof_pythagoras),
    it("proof-inscribed-angle", "Inscribed angle", "Math", "proof geometry circle central angle twice arc", true, proof_inscribed),
    it(
        "phase-portrait",
        "Phase portrait",
        "Math",
        "vector field ode stream lines nullcline fixed point pendulum dynamical system",
        true,
        phase_portrait,
    ),
    it("stream-lines", "Stream lines", "Math", "vector field dipole electric field lines flow", true, stream_lines),
    it("flowing-particles", "Flowing particles", "Math", "vector field vortex comets advection flow particles", true, flowing_particles),
    it("lorenz", "Lorenz attractor", "Math", "chaos attractor butterfly ode 3d trajectory strange", true, lorenz),
    it(
        "separation",
        "Chaos: nearby paths separate",
        "Math",
        "chaos lyapunov sensitivity initial conditions butterfly effect log",
        true,
        separation_item,
    ),
    it("panels-2", "Two panels (a)(b)", "Layout", "subfigure multipanel side by side", false, panels2),
    it("panels-4", "Four panels (a)–(d)", "Layout", "subfigure multipanel 2x2 grid", false, panels4),
    it("title", "Title and subtitle", "Layout", "heading", true, title),
    it("legend", "Legend", "Layout", "key series colours", true, legend),
    it("colorbar", "Colour bar", "Layout", "colormap scale heatmap viridis", true, colorbar),
    it("table", "Table", "Layout", "grid rows columns", true, table),
    it("node", "Box", "Diagram", "node step rounded rectangle", true, node_item),
    it("flow", "Three-step flow", "Diagram", "pipeline process flowchart connectors", false, flow),
    it("decision", "Decision", "Diagram", "flowchart branch if yes no diamond", false, decision),
    it("cycle", "Cycle", "Diagram", "loop circular process feedback", false, cycle),
    it("tree", "Tree", "Diagram", "hierarchy org chart children", false, tree),
    it("network", "Neural network", "Diagram", "layers neurons perceptron mlp ml", false, network),
];

pub fn find(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.id == id)
}

const INK: &str = "#16143C";
const MUTED: &str = "#6C6A8E";
const ACCENT: &str = "#3B5BDB";
const SKY: &str = "#1EAAF3";
const SOFT: &str = "#DDEFFA";
const LILAC: &str = "#ECEBFF";
const FAINT: &str = "#D6D4E6";

/// Builds an item: draws in units of the label size `u` from an origin, collecting the ids it makes.
pub(crate) struct B<'a> {
    pub(crate) s: &'a mut Session,
    pub(crate) u: f64,
    pub(crate) ids: Vec<NodeId>,
    /// The size to fill (pt), for the items that can (panels, axes, plots, grids); else their own size.
    pub(crate) area: Option<(f64, f64)>,
}

impl B<'_> {
    pub(crate) fn run(&mut self, c: &str, p: Value) -> Result<Value> {
        self.s.execute(c, &p)
    }

    pub(crate) fn keep(&mut self, r: &Value) -> Result<NodeId> {
        let id = NodeId(r["id"].as_u64().ok_or_else(|| bad("insert.item", "a part made no object"))?);
        self.ids.push(id);
        Ok(id)
    }

    /// A line width that suits the label size.
    pub(crate) fn w(&self) -> f64 {
        (self.u * 0.11).max(0.5)
    }

    pub(crate) fn path(&mut self, d: String, fill: Option<&str>, stroke: Option<&str>, width: f64) -> Result<NodeId> {
        let mut ap = json!({ "fill": fill.unwrap_or("none"), "stroke": stroke.unwrap_or("none"), "width": width });
        if fill.is_none() {
            ap["fill"] = Value::Null;
        }
        if stroke.is_none() {
            ap["stroke"] = Value::Null;
        }
        let r = self.run("path.create", json!({ "d": d, "appearance": ap }))?;
        self.keep(&r)
    }

    pub(crate) fn line(&mut self, a: Point, b: Point, color: &str, width: f64) -> Result<NodeId> {
        self.path(format!("M{} {} L{} {}", a.x, a.y, b.x, b.y), None, Some(color), width)
    }

    pub(crate) fn arrowhead(&mut self, id: NodeId, end: bool, start: bool) -> Result<()> {
        let mut p = json!({ "ids": [id.0], "arrowAlign": "tip" });
        if end {
            p["endArrow"] = json!("Triangle");
        }
        if start {
            p["startArrow"] = json!("Triangle");
        }
        self.run("stroke.set", p)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64, fill: Option<&str>, stroke: Option<&str>) -> Result<NodeId> {
        let ap = json!({ "fill": fill.map(Value::from).unwrap_or(Value::Null), "stroke": stroke.map(Value::from).unwrap_or(Value::Null), "width": self.w() });
        let r = self.run("shape.rectangle", json!({ "x": x, "y": y, "width": w, "height": h, "radius": radius, "appearance": ap }))?;
        self.keep(&r)
    }

    pub(crate) fn circle(&mut self, c: Point, r: f64, fill: Option<&str>, stroke: Option<&str>) -> Result<NodeId> {
        let ap = json!({ "fill": fill.map(Value::from).unwrap_or(Value::Null), "stroke": stroke.map(Value::from).unwrap_or(Value::Null), "width": self.w() });
        let res = self.run("shape.ellipse", json!({ "x": c.x - r, "y": c.y - r, "width": 2.0 * r, "height": 2.0 * r, "appearance": ap }))?;
        self.keep(&res)
    }

    /// Text of `size` (× the label size) placed by `anchor` ("c" centre, "l" left-middle, "r" right-middle, "tl" top-left).
    pub(crate) fn text(&mut self, s: &str, at: Point, size: f64, color: &str, style: Option<&str>, anchor: &str) -> Result<NodeId> {
        let mut p = json!({ "x": at.x, "y": at.y, "text": s, "size": self.u * size, "color": color });
        if let Some(st) = style {
            p["style"] = json!(st);
        }
        let r = self.run("text.create", p)?;
        let id = self.keep(&r)?;
        let b = self.s.doc()?.doc.node(id).and_then(|n| n.geometric_bounds()).ok_or_else(|| bad("insert.item", "text has no bounds"))?;
        let target = match anchor {
            "l" => Point::new(at.x + b.width() / 2.0, at.y),
            "r" => Point::new(at.x - b.width() / 2.0, at.y),
            "tl" => Point::new(at.x + b.width() / 2.0, at.y + b.height() / 2.0),
            _ => at,
        };
        self.shift(&[id], target.x - b.center().x, target.y - b.center().y)?;
        Ok(id)
    }

    pub(crate) fn shift(&mut self, ids: &[NodeId], dx: f64, dy: f64) -> Result<()> {
        if dx.abs() + dy.abs() < 1e-9 {
            return Ok(());
        }
        self.run("select.set", json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }))?;
        self.run("object.move", json!({ "dx": dx, "dy": dy }))?;
        Ok(())
    }

    pub(crate) fn group(&mut self, ids: &[NodeId], name: &str) -> Result<NodeId> {
        self.run("select.set", json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }))?;
        let g = NodeId(self.run("object.group", json!({}))?["id"].as_u64().ok_or_else(|| bad("insert.item", "no group"))?);
        self.s.edit("Name", |d, _| {
            if let Some(n) = d.node_mut(g) {
                n.name = Some(name.into());
            }
            Ok(())
        })?;
        self.ids.retain(|i| !ids.contains(i));
        self.ids.push(g);
        Ok(g)
    }

    /// A rounded box with centred text, grouped: a diagram node.
    pub(crate) fn node(&mut self, label: &str, c: Point, fill: &str) -> Result<NodeId> {
        let u = self.u;
        let (w, h) = ((label.chars().count() as f64 * 0.55 + 2.4) * u, 2.6 * u);
        let r = self.rect(c.x - w / 2.0, c.y - h / 2.0, w, h, 0.5 * u, Some(fill), Some(INK))?;
        let t = self.text(label, c, 1.0, INK, None, "c")?;
        self.group(&[r, t], label)
    }

    pub(crate) fn connect(&mut self, a: NodeId, b: NodeId, route: &str, label: Option<&str>) -> Result<NodeId> {
        let mut p = json!({ "from": a.0, "to": b.0, "route": route, "width": self.w(), "color": INK });
        if let Some(l) = label {
            p["label"] = json!(l);
            p["labelSize"] = json!(self.u * 0.85);
        }
        let r = self.run("connector.create", p)?;
        let id = self.keep(&r)?;
        if let Some(l) = r["label"].as_u64() {
            self.ids.push(NodeId(l));
        }
        Ok(id)
    }
}

pub(crate) fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

// ---------- Annotate ----------

fn label(b: &mut B) -> Result<()> {
    b.text("Label", pt(0.0, 0.0), 1.0, INK, None, "c")?;
    Ok(())
}

fn arrow(b: &mut B) -> Result<()> {
    let u = b.u;
    let w = b.w() * 1.3;
    let a = b.line(pt(0.0, 0.0), pt(7.0 * u, 0.0), INK, w)?;
    b.arrowhead(a, true, false)
}

fn labelled_arrow(b: &mut B) -> Result<()> {
    let u = b.u;
    let w = b.w() * 1.3;
    let a = b.line(pt(0.0, 0.0), pt(8.0 * u, 0.0), INK, w)?;
    b.arrowhead(a, true, false)?;
    b.text("increases", pt(4.0 * u, -0.9 * u), 1.0, INK, None, "c")?;
    Ok(())
}

fn callout(b: &mut B) -> Result<()> {
    let u = b.u;
    b.circle(pt(0.0, 0.0), 0.32 * u, Some(ACCENT), None)?;
    let w = b.w();
    b.path(format!("M0 0 L{} {} L{} {}", 2.5 * u, -2.5 * u, 6.0 * u, -2.5 * u), None, Some(ACCENT), w)?;
    b.text("Note", pt(6.5 * u, -2.5 * u), 1.0, INK, None, "l")?;
    Ok(())
}

fn brace(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = (10.0 * u, 1.1 * u);
    let m = w / 2.0;
    let d = format!(
        "M0 0 Q0 {h2} {h} {h2} L{a} {h2} Q{m} {h2} {m} {h} Q{m} {h2} {c} {h2} L{e} {h2} Q{w} {h2} {w} 0",
        h2 = h / 2.0,
        a = m - h,
        c = m + h,
        e = w - h,
    );
    let wd = b.w() * 1.1;
    b.path(d, None, Some(INK), wd)?;
    b.text("n samples", pt(m, h + 1.0 * u), 1.0, INK, None, "c")?;
    Ok(())
}

fn highlight(b: &mut B) -> Result<()> {
    let u = b.u;
    let id = b.rect(0.0, 0.0, 10.0 * u, 6.0 * u, 0.6 * u, None, Some(ACCENT))?;
    b.run("stroke.set", json!({ "ids": [id.0], "dash": [u * 0.5, u * 0.35], "weight": b.w() * 1.3 }))?;
    Ok(())
}

fn marker(b: &mut B) -> Result<()> {
    let u = b.u;
    b.circle(pt(0.0, 0.0), 0.95 * u, Some(ACCENT), None)?;
    b.text("1", pt(0.0, 0.0), 1.0, "#FFFFFF", Some("Semibold"), "c")?;
    Ok(())
}

fn scale_bar(b: &mut B) -> Result<()> {
    let u = b.u;
    b.rect(0.0, 0.0, 6.0 * u, 0.45 * u, 0.0, Some(INK), None)?;
    b.text("10 µm", pt(3.0 * u, 1.3 * u), 1.0, INK, None, "c")?;
    Ok(())
}

/// A torus and a round detail view of its mesh, linked to it: turning or lighting the torus turns and lights both.
fn detail_view(b: &mut B) -> Result<()> {
    let u = b.u;
    let r = b.run("shape.ellipse", json!({"x": 5.0 * u, "y": 3.0 * u, "width": 5.0 * u, "height": 5.0 * u, "fill": SKY, "stroke": "none"}))?;
    let ring = b.keep(&r)?;
    b.run(
        "effect.apply",
        json!({"effect": "threeD.revolve", "ids": [ring.0], "params": {
            "offset": 2.4 * u, "segments": 40, "rotateX": -58, "rotateY": 0, "rotateZ": 14, "lights": "studio"
        }}),
    )?;
    let d = b.run(
        "threeD.detail",
        json!({"source": ring.0, "rect": [14.0 * u, -1.5 * u, 7.5 * u, 7.5 * u], "shape": "circle", "zoom": 5, "stroke": INK, "width": b.w(), "labelSize": u}),
    )?;
    b.keep(&d)?;
    Ok(())
}

// ---------- Math ----------

/// Axes from the origin, x to the right and y up, ticks every `step`.
fn axes_at(b: &mut B, w: f64, h: f64, ticks: bool) -> Result<()> {
    let u = b.u;
    let lw = b.w();
    let x = b.line(pt(0.0, 0.0), pt(w, 0.0), INK, lw)?;
    b.arrowhead(x, true, false)?;
    let y = b.line(pt(0.0, 0.0), pt(0.0, -h), INK, lw)?;
    b.arrowhead(y, true, false)?;
    if ticks {
        let mut d = String::new();
        let step = 2.0 * u;
        let mut t = step;
        while t < w - u {
            d += &format!("M{t} 0 L{t} {} ", 0.35 * u);
            t += step;
        }
        let mut t = step;
        while t < h - u {
            d += &format!("M0 {} L{} {} ", -t, -0.35 * u, -t);
            t += step;
        }
        b.path(d, None, Some(INK), lw)?;
    }
    b.text("x", pt(w + 0.4 * u, 0.0), 1.0, INK, None, "l")?;
    b.text("y", pt(0.0, -h - 0.9 * u), 1.0, INK, None, "c")?;
    Ok(())
}

fn axes(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.map(|(w, h)| (w - 2.0 * u, h - 2.5 * u)).unwrap_or((12.0 * u, 8.0 * u));
    axes_at(b, w, h, true)
}

fn plot(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.map(|(w, h)| (w - 2.0 * u, h - 2.5 * u)).unwrap_or((14.0 * u, 8.0 * u));
    axes_at(b, w, h, false)?;
    let mut d = String::new();
    for k in 0..=96 {
        let t = k as f64 / 96.0;
        let x = 0.4 * u + t * (w - 1.6 * u);
        let y = -h / 2.0 - (t * std::f64::consts::TAU * 1.5).sin() * h * 0.32;
        d += &format!("{}{x:.2} {y:.2} ", if k == 0 { "M" } else { "L" });
    }
    let lw = b.w() * 1.6;
    b.path(d, None, Some(ACCENT), lw)?;
    b.text("f(x)", pt(w - 1.0 * u, -h + 0.6 * u), 1.0, ACCENT, None, "c")?;
    Ok(())
}

fn vector(b: &mut B) -> Result<()> {
    let u = b.u;
    b.circle(pt(0.0, 0.0), 0.22 * u, Some(INK), None)?;
    let lw = b.w() * 1.5;
    let v = b.line(pt(0.0, 0.0), pt(7.0 * u, -4.0 * u), ACCENT, lw)?;
    b.arrowhead(v, true, false)?;
    b.text("v", pt(7.6 * u, -4.6 * u), 1.1, ACCENT, Some("Semibold"), "c")?;
    Ok(())
}

fn angle(b: &mut B) -> Result<()> {
    let u = b.u;
    let lw = b.w() * 1.2;
    b.line(pt(0.0, 0.0), pt(8.0 * u, 0.0), INK, lw)?;
    let (a, r) = (35f64.to_radians(), 8.0 * u);
    b.line(pt(0.0, 0.0), pt(r * a.cos(), -r * a.sin()), INK, lw)?;
    let ra = 2.4 * u;
    b.path(format!("M{ra} 0 A{ra} {ra} 0 0 0 {} {}", ra * a.cos(), -ra * a.sin()), None, Some(ACCENT), lw)?;
    let m = a / 2.0;
    b.text("θ", pt(3.4 * u * m.cos(), -3.4 * u * m.sin()), 1.0, ACCENT, None, "c")?;
    Ok(())
}

fn grid(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.map(|(w, h)| (w - 3.0 * u, h - 3.5 * u)).unwrap_or((12.0 * u, 8.0 * u));
    let step = 1.0 * u;
    let mut d = String::new();
    let mut x = 0.0;
    while x <= w + 1e-9 {
        d += &format!("M{x} 0 L{x} {} ", -h);
        x += step;
    }
    let mut y = 0.0;
    while y <= h + 1e-9 {
        d += &format!("M0 {} L{w} {} ", -y, -y);
        y += step;
    }
    let lw = b.w() * 0.6;
    b.path(d, None, Some(FAINT), lw)?;
    axes_at(b, w + 0.8 * u, h + 0.8 * u, false)
}

/// A domain colouring of a rational function with its zeros and poles marked.
fn domain_coloring(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((24.0 * u, 13.5 * u));
    let r = b.run("math.domainColor", json!({"x": 0, "y": -h, "width": w, "height": h, "f": "(z^2 - 1)/(z^2 + 1)", "span": 4.8, "marks": true}))?;
    for id in r["ids"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
        b.ids.push(NodeId(id));
    }
    Ok(())
}

/// A grid of the plane bent by z².
fn conformal_grid(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((18.0 * u, 18.0 * u));
    let r =
        b.run("math.grid", json!({"x": 0, "y": -h, "width": w, "height": h, "f": "z^2", "span": 3, "step": 0.25, "minor": 1, "lineWidth": b.w()}))?;
    b.keep(&r)?;
    Ok(())
}

/// A plane under a matrix (`math.linearPlane`) in the item's area, its group kept.
fn plane_item(b: &mut B, extra: Value) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((24.0 * u, 15.0 * u));
    let mut p = json!({"x": 0, "y": -h, "width": w, "height": h, "span": 8, "lineWidth": b.w(), "labelSize": (1.2 * u).max(6.0)});
    if let (Value::Object(m), Value::Object(e)) = (&mut p, extra) {
        m.extend(e);
    }
    let r = b.run("math.linearPlane", p)?;
    b.keep(&r)?;
    Ok(())
}

/// The plane under a shear, its basis and unit cell.
fn linear_map(b: &mut B) -> Result<()> {
    plane_item(b, json!({"matrix": [[1, 1], [0, 1]]}))
}

/// A symmetric matrix with its eigenlines and eigenvalues.
fn eigenvectors(b: &mut B) -> Result<()> {
    plane_item(b, json!({"matrix": [[2, 1], [1, 2]], "span": 10, "eigen": true}))
}

/// The unit circle to an ellipse, with the singular vectors.
fn svd_plane(b: &mut B) -> Result<()> {
    plane_item(b, json!({"matrix": [[1.5, 1], [0.5, 1]], "svd": true, "cell": false, "det": false}))
}

/// Euclid I.1: the equilateral triangle on a segment, from two circles that meet; drag A or B.
fn construction(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((24.0 * u, 16.0 * u));
    let objects = json!({
        "A": {"kind": "point", "x": -1.5, "y": -1.2},
        "B": {"kind": "point", "x": 1.5, "y": -1.2},
        "ca": {"kind": "circle", "of": ["A", "B"]},
        "cb": {"kind": "circle", "of": ["B", "A"]},
        "C": {"kind": "intersect", "of": ["ca", "cb"], "which": 0},
        "tri": {"kind": "polygon", "of": ["A", "B", "C"], "style": {"fill": "#1EAAF3", "width": 2.0}},
        "t1": {"kind": "ticks", "of": ["A", "B"], "n": 1},
        "t2": {"kind": "ticks", "of": ["B", "C"], "n": 1},
        "t3": {"kind": "ticks", "of": ["C", "A"], "n": 1},
    });
    let p = json!({"x": 0, "y": -h, "width": w, "height": h, "span": 9, "objects": objects, "lineWidth": b.w() * 1.2, "labelSize": (1.2 * u).max(6.0), "pointSize": (0.3 * u).max(2.0)});
    let r = b.run("math.construction.create", p)?;
    b.keep(&r)?;
    Ok(())
}

/// A proof template (`math.proof.template`) in the item's area: the figure and its statements.
fn proof_item(b: &mut B, name: &str) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((32.0 * u, 18.0 * u));
    let r = b.run("math.proof.template", json!({"name": name, "x": 0, "y": -h, "width": w, "height": h}))?;
    b.keep(&r)?;
    if let Some(e) = r.get("equation").and_then(Value::as_u64) {
        b.ids.push(NodeId(e));
    }
    Ok(())
}

fn proof_thales(b: &mut B) -> Result<()> {
    proof_item(b, "thales")
}

fn proof_angle_sum(b: &mut B) -> Result<()> {
    proof_item(b, "angleSum")
}

fn proof_pythagoras(b: &mut B) -> Result<()> {
    proof_item(b, "pythagoras")
}

fn proof_inscribed(b: &mut B) -> Result<()> {
    proof_item(b, "inscribedAngle")
}

/// The damped pendulum's phase portrait: stream lines by speed, nullclines, the five fixed points, separatrices, one
/// trajectory spiralling in.
fn phase_portrait(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((32.0 * u, 18.0 * u));
    let r = b.run(
        "math.field",
        json!({"x": 0, "y": -h, "width": w, "height": h, "preset": "pendulum", "trajectories": [[-6.0, 2.6]], "spacing": (0.9 * u).max(6.0), "lineWidth": b.w()}),
    )?;
    b.keep(&r)?;
    Ok(())
}

/// The field lines of two charges, evenly spaced, with arrows.
fn stream_lines(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((32.0 * u, 18.0 * u));
    let r = b.run(
        "math.field",
        json!({"x": 0, "y": -h, "width": w, "height": h, "preset": "dipole", "nullclines": false, "separatrices": false, "points": false, "spacing": (0.8 * u).max(5.0), "lineWidth": b.w()}),
    )?;
    b.keep(&r)?;
    Ok(())
}

/// Comets running through a draining vortex, over its stream lines.
fn flowing_particles(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((32.0 * u, 18.0 * u));
    let r = b.run(
        "math.field",
        json!({"x": 0, "y": -h, "width": w, "height": h, "preset": "vortex", "nullclines": false, "separatrices": false, "arrows": false, "spacing": (1.2 * u).max(8.0), "lineWidth": 0.6 * b.w()}),
    )?;
    b.keep(&r)?;
    let p = b.run(
        "math.flow",
        json!({"over": r["id"], "count": 2500, "trail": 0.5, "blend": "add", "size": (0.08 * u).max(0.8), "tailWidth": (0.08 * u).max(0.8)}),
    )?;
    if let Some(id) = p["ids"].get(0).and_then(Value::as_u64) {
        b.ids.push(NodeId(id));
    }
    Ok(())
}

/// The Lorenz attractor up to t = 40 while the camera turns (key or drive `time` to draw it on).
fn lorenz(b: &mut B) -> Result<()> {
    let r =
        b.run("math.flow3d", json!({"preset": "lorenz", "orbit": 12, "fade": 0.25, "time": 40, "unit": (0.35 * b.u).max(2.0), "lineWidth": b.w()}))?;
    b.keep(&r)?;
    Ok(())
}

/// Two Lorenz trajectories 10⁻⁹ apart: their distance on a log scale, growing at the Lyapunov rate until it
/// saturates.
fn separation_item(b: &mut B) -> Result<()> {
    let u = b.u;
    let (w, h) = b.area.unwrap_or((28.0 * u, 14.0 * u));
    let r = b.run("math.separationPlot", json!({"x": 0, "y": -h, "width": w, "height": h, "labelSize": (0.9 * u).max(6.0)}))?;
    b.keep(&r)?;
    Ok(())
}

// ---------- Layout ----------

/// Empty panels in `cols` × `rows`, each with its letter.
fn panels(b: &mut B, cols: usize, rows: usize) -> Result<()> {
    let u = b.u;
    let gap = 1.6 * u;
    let (w, h) = match b.area {
        Some((aw, ah)) => ((aw - gap * (cols as f64 - 1.0)) / cols as f64, (ah - gap * (rows as f64 - 1.0)) / rows as f64),
        None => (14.0 * u, 10.0 * u),
    };
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (c as f64 * (w + gap), r as f64 * (h + gap));
            let f = b.rect(x, y, w, h, 0.0, None, Some(FAINT))?;
            b.s.edit("Name", |d, _| {
                if let Some(n) = d.node_mut(f) {
                    n.name = Some("Panel".into());
                }
                Ok(())
            })?;
            let letter = (b'a' + (r * cols + c) as u8) as char;
            b.text(&format!("({letter})"), pt(x + 0.5 * u, y + 0.5 * u), 1.1, INK, Some("Semibold"), "tl")?;
        }
    }
    Ok(())
}

fn panels2(b: &mut B) -> Result<()> {
    panels(b, 2, 1)
}

fn panels4(b: &mut B) -> Result<()> {
    panels(b, 2, 2)
}

fn title(b: &mut B) -> Result<()> {
    let u = b.u;
    b.text("Figure title", pt(0.0, 0.0), 1.8, INK, Some("Semibold"), "l")?;
    b.text("A one-line subtitle that says what it shows", pt(0.0, 1.9 * u), 1.0, MUTED, None, "l")?;
    Ok(())
}

fn legend(b: &mut B) -> Result<()> {
    let u = b.u;
    // a white card under it, so it reads over a plot
    b.rect(-0.8 * u, -1.1 * u, 9.6 * u, 5.4 * u, 0.4 * u, Some("#FFFFFF"), Some(FAINT))?;
    for (i, (name, c)) in [("Series A", ACCENT), ("Series B", SKY), ("Series C", MUTED)].into_iter().enumerate() {
        let y = i as f64 * 1.6 * u;
        let lw = b.w() * 2.2;
        b.line(pt(0.0, y), pt(1.8 * u, y), c, lw)?;
        b.text(name, pt(2.4 * u, y), 1.0, INK, None, "l")?;
    }
    Ok(())
}

fn colorbar(b: &mut B) -> Result<()> {
    let u = b.u;
    // a stepped viridis-like map, dark at the bottom
    let stops = ["#FDE725", "#B5DE2B", "#6ECE58", "#35B779", "#1F9E89", "#26828E", "#31688E", "#3E4989", "#482878", "#440154"];
    let (w, h) = (1.1 * u, 9.0 * u);
    let step = h / stops.len() as f64;
    for (i, c) in stops.iter().enumerate() {
        b.rect(0.0, i as f64 * step, w, step + 0.02, 0.0, Some(c), None)?;
    }
    b.rect(0.0, 0.0, w, h, 0.0, None, Some(INK))?;
    b.text("1", pt(w + 0.5 * u, 0.0), 0.9, INK, None, "l")?;
    b.text("0", pt(w + 0.5 * u, h), 0.9, INK, None, "l")?;
    Ok(())
}

fn table(b: &mut B) -> Result<()> {
    let u = b.u;
    let (cols, rows, cw, rh) = (3usize, 4usize, 6.0 * u, 1.9 * u);
    let (w, h) = (cols as f64 * cw, rows as f64 * rh);
    b.rect(0.0, 0.0, w, rh, 0.0, Some(LILAC), None)?;
    let mut d = format!("M0 0 L{w} 0 M0 {rh} L{w} {rh} M0 {h} L{w} {h} ");
    for r in 2..rows {
        d += &format!("M0 {y} L{w} {y} ", y = r as f64 * rh);
    }
    let lw = b.w();
    b.path(d, None, Some(INK), lw)?;
    for (c, head) in ["Model", "Accuracy", "Time"].iter().enumerate() {
        b.text(head, pt(c as f64 * cw + 0.5 * u, rh / 2.0), 1.0, INK, Some("Semibold"), "l")?;
    }
    for r in 1..rows {
        for c in 0..cols {
            let v = match c {
                0 => format!("Model {r}"),
                1 => format!("{:.1}", 90.0 + r as f64 * 1.7),
                _ => format!("{} s", 12 * r),
            };
            b.text(&v, pt(c as f64 * cw + 0.5 * u, r as f64 * rh + rh / 2.0), 1.0, INK, None, "l")?;
        }
    }
    Ok(())
}

// ---------- Diagram ----------

fn node_item(b: &mut B) -> Result<()> {
    b.node("Step", pt(0.0, 0.0), SOFT)?;
    Ok(())
}

fn flow(b: &mut B) -> Result<()> {
    let u = b.u;
    let a = b.node("Input", pt(0.0, 0.0), SOFT)?;
    // room between the boxes for a label on each connector
    let p = b.node("Process", pt(13.0 * u, 0.0), LILAC)?;
    let o = b.node("Output", pt(26.0 * u, 0.0), SOFT)?;
    b.connect(a, p, "straight", None)?;
    b.connect(p, o, "straight", None)?;
    Ok(())
}

fn decision(b: &mut B) -> Result<()> {
    let u = b.u;
    let s = 2.6 * u;
    let dia = b.path(format!("M0 {} L{s} 0 L0 {s} L{} 0 Z", -s, -s), Some(LILAC), Some(INK), 0.0)?;
    b.run("stroke.set", json!({ "ids": [dia.0], "weight": b.w() }))?;
    let q = b.text("Valid?", pt(0.0, 0.0), 0.9, INK, None, "c")?;
    let d = b.group(&[dia, q], "Decision")?;
    let y = b.node("Yes", pt(9.0 * u, -4.5 * u), SOFT)?;
    let n = b.node("No", pt(9.0 * u, 4.5 * u), SOFT)?;
    b.connect(d, y, "elbow", Some("yes"))?;
    b.connect(d, n, "elbow", Some("no"))?;
    Ok(())
}

fn cycle(b: &mut B) -> Result<()> {
    let u = b.u;
    let r = 7.0 * u;
    let names = ["Plan", "Build", "Measure", "Learn"];
    let mut ids = vec![];
    for (i, n) in names.iter().enumerate() {
        let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::FRAC_PI_2;
        ids.push(b.node(n, pt(r * a.cos(), r * a.sin()), if i % 2 == 0 { SOFT } else { LILAC })?);
    }
    for i in 0..ids.len() {
        b.connect(ids[i], ids[(i + 1) % ids.len()], "curved", None)?;
    }
    Ok(())
}

fn tree(b: &mut B) -> Result<()> {
    let u = b.u;
    let root = b.node("Root", pt(0.0, 0.0), LILAC)?;
    let mut kids = vec![];
    for (i, n) in ["Left", "Middle", "Right"].iter().enumerate() {
        kids.push(b.node(n, pt((i as f64 - 1.0) * 9.0 * u, 6.0 * u), SOFT)?);
    }
    for k in &kids {
        b.connect(root, *k, "elbow", None)?;
    }
    Ok(())
}

fn network(b: &mut B) -> Result<()> {
    let u = b.u;
    let layers = [3usize, 4, 4, 2];
    let (dx, dy, r) = (7.0 * u, 3.0 * u, 0.9 * u);
    let mut pts: Vec<Vec<Point>> = vec![];
    for (l, n) in layers.iter().enumerate() {
        let x = l as f64 * dx;
        pts.push((0..*n).map(|i| pt(x, (i as f64 - (*n as f64 - 1.0) / 2.0) * dy)).collect());
    }
    // the weights first, under the neurons
    let mut d = String::new();
    for l in 0..layers.len() - 1 {
        for a in &pts[l] {
            for c in &pts[l + 1] {
                d += &format!("M{} {} L{} {} ", a.x + r, a.y, c.x - r, c.y);
            }
        }
    }
    let lw = b.w() * 0.7;
    let wts = b.path(d, None, Some(FAINT), lw)?;
    b.s.edit("Name", |doc, _| {
        if let Some(n) = doc.node_mut(wts) {
            n.name = Some("Weights".into());
        }
        Ok(())
    })?;
    for (l, col) in pts.iter().enumerate() {
        let fill = if l == 0 || l == layers.len() - 1 { ACCENT } else { SKY };
        for p in col {
            b.circle(*p, r, Some(fill), Some(INK))?;
        }
    }
    for (l, name) in ["input", "hidden", "hidden", "output"].iter().enumerate() {
        let top = pts[l].first().map(|p| p.y).unwrap_or(0.0);
        b.text(name, pt(l as f64 * dx, top - 1.8 * u), 0.85, MUTED, None, "c")?;
    }
    Ok(())
}

// ---------- the commands ----------

fn list(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!(ITEMS.iter().map(|i| json!({ "id": i.id, "name": i.name, "category": i.category, "keywords": i.keywords })).collect::<Vec<_>>()))
}

fn item(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "insert.item";
    if let Some(path) = p.get("path").and_then(Value::as_str) {
        let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
        let at = Point::new(p.get("x").and_then(Value::as_f64).unwrap_or(centre.x), p.get("y").and_then(Value::as_f64).unwrap_or(centre.y));
        return item_mine(s, path, at);
    }
    let id = p.get("item").and_then(Value::as_str).ok_or_else(|| bad(C, "pass item (an id from insert.list)"))?;
    let it = find(id).ok_or_else(|| bad(C, format!("no item `{id}`; insert.list has them")))?;
    let st = s.doc()?;
    let centre = st.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let at = Point::new(p.get("x").and_then(Value::as_f64).unwrap_or(centre.x), p.get("y").and_then(Value::as_f64).unwrap_or(centre.y));
    let u = st.doc.label_size();
    let area = match (p.get("width").and_then(Value::as_f64), p.get("height").and_then(Value::as_f64)) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some((w, h)),
        _ => None,
    };
    let opened = s.begin_transaction(&format!("Insert {}", it.name));
    // new art goes in front, whatever the drawing mode
    let mode = std::mem::take(&mut s.draw_mode);
    let built = (|| -> Result<Vec<NodeId>> {
        let mut b = B { s, u, ids: vec![], area };
        (it.build)(&mut b)?;
        if it.group && b.ids.len() > 1 {
            let all = b.ids.clone();
            b.group(&all, it.name)?;
        }
        // its centre where asked
        let ids = b.ids.clone();
        let doc = &b.s.doc()?.doc;
        let bounds = ids.iter().filter_map(|i| doc.node(*i).and_then(|n| n.geometric_bounds())).reduce(|a, c| a.union(c));
        if let Some(r) = bounds {
            let c = r.center();
            b.shift(&ids, at.x - c.x, at.y - c.y)?;
        }
        b.run("select.set", json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }))?;
        Ok(ids)
    })();
    s.draw_mode = mode;
    match built {
        Ok(ids) => {
            if opened {
                s.end_transaction();
            }
            Ok(json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "item": it.id }))
        }
        Err(e) => {
            if opened {
                s.rollback_transaction();
            }
            Err(e)
        }
    }
}

#[cfg(test)]
mod mine_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn a_selection_saved_as_your_insert_places_as_an_editable_copy_and_leaves_the_clipboard() {
        let dir = std::env::temp_dir().join(format!("sx-my-inserts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::cmd::templates::TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        let a = s.execute("shape.rectangle", &json!({"x": 20, "y": 30, "width": 40, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.ellipse", &json!({"x": 70, "y": 30, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("shape.ellipse", &json!({"x": 300, "y": 200, "width": 10, "height": 10})).unwrap();
        // something on the clipboard already: saving and placing leave it
        s.execute("select.set", &json!({"ids": [b]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        let clip = s.clipboard.clone();
        s.execute("select.set", &json!({"ids": [a, b]})).unwrap();
        let saved = s.execute("insert.save", &json!({"name": "Key / v1"})).unwrap();
        assert_eq!((saved["name"].as_str(), saved["objects"].as_u64()), (Some("Key - v1"), Some(2)));
        assert_eq!(s.clipboard, clip);
        let mine = s.execute("insert.mine", &json!({})).unwrap();
        assert_eq!(mine.as_array().unwrap().len(), 1);
        let path = mine[0]["path"].as_str().unwrap().to_string();
        // placed into another document, centred where asked, at its size, one undo step
        s.execute("file.new", &json!({"width": 500, "height": 500})).unwrap();
        let placed = s.execute("insert.item", &json!({"path": path, "x": 250, "y": 100})).unwrap();
        let ids = placed["ids"].as_array().unwrap().len();
        assert_eq!(ids, 2);
        let st = s.doc().unwrap();
        let bounds = st.doc.bounds_of(&st.selection.in_paint_order(&st.doc), false).unwrap();
        assert!((bounds.center().x - 250.0).abs() < 1e-6 && (bounds.center().y - 100.0).abs() < 1e-6, "{bounds:?}");
        assert!((bounds.width() - 70.0).abs() < 1e-6 && (bounds.height() - 20.0).abs() < 1e-6, "{bounds:?}");
        assert_eq!(s.clipboard, clip);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.layers.iter().all(|l| l.children().is_none_or(|c| c.is_empty())), "one undo removes it");
        // only your inserts can be placed or deleted by path
        assert!(s.execute("insert.item", &json!({"path": "/etc/hosts"})).is_err());
        assert!(s.execute("insert.delete", &json!({"path": "/etc/hosts"})).is_err());
        s.execute("insert.delete", &json!({"path": path})).unwrap();
        assert!(s.execute("insert.mine", &json!({})).unwrap().as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    /// A session that typesets with the test runner, so the items with equations insert without
    /// LaTeX installed.
    fn session() -> Session {
        let mut s = Session::new();
        s.typesetter = std::sync::Arc::new(crate::tex::Typesetter::new(Some(crate::tex::tests::FakeRunner::new())));
        s
    }

    #[test]
    fn every_item_inserts_as_one_undo_step_sized_from_the_label_size_and_centred_where_asked() {
        let mut s = session();
        s.execute("file.new", &json!({"preset": "ACM Column"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.label_size(), 8.0);
        for it in super::ITEMS {
            let before = s.doc().unwrap().doc.clone();
            let r = s.execute("insert.item", &json!({"item": it.id, "x": 120, "y": 90})).unwrap_or_else(|e| panic!("{}: {e}", it.id));
            let ids: Vec<u64> = r["ids"].as_array().unwrap().iter().filter_map(|v| v.as_u64()).collect();
            assert!(!ids.is_empty(), "{}", it.id);
            let doc = &s.doc().unwrap().doc;
            let b = ids.iter().filter_map(|i| doc.node(splinx_doc::NodeId(*i)).and_then(|n| n.geometric_bounds())).reduce(|a, c| a.union(c)).unwrap();
            assert!((b.center().x - 120.0).abs() < 0.5 && (b.center().y - 90.0).abs() < 0.5, "{}: centred at {:?}", it.id, b.center());
            if it.group {
                assert_eq!(ids.len(), 1, "{}: one group", it.id);
            }
            assert_eq!(s.doc().unwrap().selection.objects.len(), ids.len(), "{}: selected", it.id);
            // one undo takes it all away
            s.execute("edit.undo", &json!({})).unwrap();
            assert_eq!(s.doc().unwrap().doc.layers, before.layers, "{}: one undo step", it.id);
        }
        assert!(s.execute("insert.item", &json!({"item": "nope"})).is_err());
        assert_eq!(s.execute("insert.list", &json!({})).unwrap().as_array().unwrap().len(), super::ITEMS.len());
    }

    #[test]
    fn items_scale_with_the_document() {
        let size = |preset: &str| {
            let mut s = Session::new();
            s.execute("file.new", &json!({"preset": preset})).unwrap();
            let r = s.execute("insert.item", &json!({"item": "axes"})).unwrap();
            let id = splinx_doc::NodeId(r["ids"][0].as_u64().unwrap());
            s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().width()
        };
        let (column, poster) = (size("ACM Column"), size("Poster A0"));
        assert!((poster / column - 28.0 / 8.0).abs() < 0.05, "{column} {poster}");
    }
}
