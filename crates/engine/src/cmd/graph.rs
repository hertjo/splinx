//! Graphs: the nine graph tools and Object → Graph (Type…, Data…).
//!
//! A graph is a group carrying a [`GraphSpec`]; its children (axes, labels, one group per series
//! with that series' legend swatch, like Illustrator's group-selectable series) are generated from
//! the spec. Editing the data or the type regenerates them in place, keeping any move/scale the
//! user applied to the graph since it was generated.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::{
    Appearance, CharStyle, ColumnDesign, ColumnStyle, Document, GraphDesign, GraphKind, GraphSpec, Justify, Node, NodeId, NodeKind, SeriesDesign,
    TextObject,
};
use splinx_geom::{Affine, BezPath, PathData, Point, Rect, shapes};

use super::typecmd::refresh_bounds;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "graph.create",
            "Create Graph",
            [],
            None,
            "{type: column|stackedColumn|bar|stackedBar|line|area|scatter|pie|radar, x, y, width, height, series?: [..], categories?: [..], rows?: [[..]], csv?} → {id}",
            has_doc,
            create
        ),
        cmd!(
            "graph.setData",
            "Data…",
            ["Object", "Graph"],
            None,
            "{id?, series?, categories?, rows?, csv?: first row = series labels (first cell empty), then one row per category: label, values…} replace the graph's data; no data → the current {csv, series, categories, rows}",
            has_selection,
            set_data
        ),
        cmd!(
            "graph.setType",
            "Type…",
            ["Object", "Graph"],
            None,
            "{id?, type?, columnWidth?: %, clusterWidth?: %, legend?: bool, markPoints?: bool, connectPoints?: bool, ticks?: n, axisMin?, axisMax?} change the graph type and options; no options → the current ones",
            has_selection,
            set_type
        ),
        cmd!(
            "graph.design",
            "Design…",
            ["Object", "Graph"],
            None,
            "{name?: (default \"New Design\"), ids?: the art (default: the selection), slide?: 0..1 (the sliding line, from the art's top; 0.5)} New Design: save art under a name for graph columns and markers (a name taken gets a number) → {name, designs}",
            has_doc,
            design_new
        ),
        cmd!(
            query "graph.design.list",
            "Graph Designs",
            [],
            None,
            "{} → {designs: [{name, size: [w, h], slide, used: graph count]}",
            has_doc,
            design_list
        ),
        cmd!(
            "graph.design.edit",
            "Edit Graph Design",
            [],
            None,
            "{name, newName?, slide?, delete?: bool} rename a design, move its sliding line, or delete it (its graphs draw plain columns and markers again); the graphs using it are drawn again → {designs}",
            has_doc,
            design_edit
        ),
        cmd!(
            "graph.column",
            "Column…",
            ["Object", "Graph"],
            None,
            "{id?, series?: index or [indices] (default: the series selected with the Group Selection tool, else all), design: name | null (plain columns), style?: vertical|uniform|repeat|sliding (vertical), unit?: the value one copy stands for (repeat; 1), chop?: true (repeat: cut the last copy, else squash it)} draw a column or bar graph's columns with a design → {id, series}",
            has_selection,
            column
        ),
        cmd!(
            "graph.marker",
            "Marker…",
            ["Object", "Graph"],
            None,
            "{id?, series?, design: name | null (plain squares)} draw a line or scatter graph's markers with a design (scaled to 8 pt across, centred on the points) → {id, series}",
            has_selection,
            marker_cmd
        ),
    ]
}

// ---------- designs ----------

fn design_new(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.design";
    let ids = match ids_param(p, "ids") {
        Some(v) => v,
        None => s.doc()?.selection.in_paint_order(&s.doc()?.doc),
    };
    if ids.is_empty() {
        return Err(bad(C, "select the art for the design"));
    }
    let d = &s.doc()?.doc;
    if ids.iter().any(|id| d.node(*id).is_some_and(|n| n.graph.is_some())) {
        return Err(bad(C, "a graph can't be a design: select other art"));
    }
    let nodes: Vec<Arc<Node>> = ids.iter().filter_map(|id| d.node(*id).cloned().map(Arc::new)).collect();
    let art = if nodes.len() == 1 { (*nodes[0]).clone() } else { Node::group(NodeId(0), nodes) };
    if art.geometric_bounds().is_none_or(|b| b.width() < 1e-6 || b.height() < 1e-6) {
        return Err(bad(C, "the art has no area"));
    }
    let slide = f64_or(p, "slide", 0.5);
    if !(0.0..=1.0).contains(&slide) {
        return Err(bad(C, "slide is between 0 (the top) and 1 (the bottom)"));
    }
    let base = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).unwrap_or("New Design").to_string();
    let name = s.edit("New Design", |d, _| {
        let name = unique_name(&base, |n| d.graph_designs.iter().any(|g| g.name == n));
        let art = d.reid(&art);
        d.graph_designs.push(GraphDesign { name: name.clone(), art: Arc::new(art), slide });
        Ok(name)
    })?;
    let designs: Vec<&String> = s.doc()?.doc.graph_designs.iter().map(|g| &g.name).collect();
    Ok(json!({"name": name, "designs": designs}))
}

fn graphs_using(d: &Document, name: &str) -> Vec<NodeId> {
    let mut v = vec![];
    d.walk(|n| {
        if let Some(g) = &n.graph
            && g.designs.iter().any(|sd| sd.column.as_ref().is_some_and(|c| c.design == name) || sd.marker.as_deref() == Some(name))
        {
            v.push(n.id);
        }
    });
    v
}

fn design_list(s: &mut Session, _: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let v: Vec<Value> = d
        .graph_designs
        .iter()
        .map(|g| {
            let b = g.art.geometric_bounds().unwrap_or(Rect::ZERO);
            json!({"name": g.name, "size": [b.width(), b.height()], "slide": g.slide, "used": graphs_using(d, &g.name).len()})
        })
        .collect();
    Ok(json!({"designs": v}))
}

fn design_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.design.edit";
    let name = str_param(p, "name").ok_or_else(|| bad(C, "missing `name`"))?.to_string();
    if !s.doc()?.doc.graph_designs.iter().any(|g| g.name == name) {
        return Err(bad(C, format!("no graph design `{name}`")));
    }
    let new_name = str_param(p, "newName").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    if let Some(n) = &new_name
        && *n != name
        && s.doc()?.doc.graph_designs.iter().any(|g| &g.name == n)
    {
        return Err(bad(C, format!("a design is named `{n}` already")));
    }
    let slide = p.get("slide").and_then(Value::as_f64);
    if slide.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
        return Err(bad(C, "slide is between 0 and 1"));
    }
    let delete = bool_or(p, "delete", false);
    s.edit(if delete { "Delete Design" } else { "Edit Design" }, |d, _| {
        let graphs = graphs_using(d, &name);
        if delete {
            d.graph_designs.retain(|g| g.name != name);
        } else if let Some(g) = d.graph_designs.iter_mut().find(|g| g.name == name) {
            if let Some(v) = slide {
                g.slide = v;
            }
            if let Some(n) = &new_name {
                g.name = n.clone();
            }
        }
        for id in graphs {
            let Some(mut spec) = d.node(id).and_then(|n| n.graph.as_deref().cloned()) else { continue };
            for sd in &mut spec.designs {
                if sd.column.as_ref().is_some_and(|c| c.design == name) {
                    match (&new_name, delete) {
                        (_, true) => sd.column = None,
                        (Some(n), false) => sd.column.as_mut().into_iter().for_each(|c| c.design = n.clone()),
                        _ => {}
                    }
                }
                if sd.marker.as_deref() == Some(name.as_str()) {
                    sd.marker = if delete { None } else { new_name.clone().or(Some(name.clone())) };
                }
            }
            regenerate(d, id, spec)?;
        }
        Ok(())
    })?;
    design_list(s, &json!({}))
}

/// The series `p` names (`series`), else those selected inside graph `id` (their series groups),
/// else all of them.
fn series_param(s: &Session, p: &Value, id: NodeId, spec: &GraphSpec, cmd: &str) -> Result<Vec<usize>> {
    let n = spec.rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let n = if spec.kind == GraphKind::Scatter { n.div_ceil(2) } else { n };
    match p.get("series") {
        Some(Value::Number(v)) => {
            let i = v.as_u64().map(|i| i as usize).filter(|i| *i < n).ok_or_else(|| bad(cmd, format!("series is 0–{}", n - 1)))?;
            return Ok(vec![i]);
        }
        Some(Value::Array(a)) => {
            return a
                .iter()
                .map(|v| v.as_u64().map(|i| i as usize).filter(|i| *i < n).ok_or_else(|| bad(cmd, format!("series are 0–{}", n - 1))))
                .collect();
        }
        _ => {}
    }
    let st = s.doc()?;
    let d = &st.doc;
    let label = |i: usize| spec.series.get(i).cloned().filter(|l| !l.is_empty()).unwrap_or_else(|| format!("Series {}", i + 1));
    let mut picked = vec![];
    for sel in &st.selection.objects {
        // The selected object's ancestor right under the graph: a series group.
        let mut cur = *sel;
        while let Some(par) = d.parent_of(cur) {
            if par == id {
                if let Some(name) = d.node(cur).and_then(|g| g.name.clone())
                    && let Some(i) = (0..n).find(|i| label(*i) == name)
                    && !picked.contains(&i)
                {
                    picked.push(i);
                }
                break;
            }
            cur = par;
        }
    }
    Ok(if picked.is_empty() { (0..n).collect() } else { picked })
}

fn design_name(s: &Session, p: &Value, cmd: &str) -> Result<Option<String>> {
    match p.get("design") {
        None => Err(bad(cmd, "give `design`: a design's name (graph.design.list) or null")),
        Some(Value::Null) => Ok(None),
        Some(Value::String(n)) if s.doc()?.doc.graph_designs.iter().any(|g| &g.name == n) => Ok(Some(n.clone())),
        Some(v) => Err(bad(cmd, format!("no graph design {v}"))),
    }
}

fn column(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.column";
    let id = target(s, p, C)?;
    let mut spec = spec_of(s, id)?;
    if !matches!(spec.kind, GraphKind::Column | GraphKind::StackedColumn | GraphKind::Bar | GraphKind::StackedBar) {
        return Err(bad(C, "column designs are for column and bar graphs"));
    }
    let design = design_name(s, p, C)?;
    let style = match str_param(p, "style") {
        Some(t) => ColumnStyle::parse(t).ok_or_else(|| bad(C, "style is vertical, uniform, repeat or sliding"))?,
        None => ColumnStyle::Vertical,
    };
    let unit = f64_or(p, "unit", 1.0);
    if !(unit.is_finite() && unit > 0.0) {
        return Err(bad(C, "unit must be above 0"));
    }
    let series = series_param(s, p, id, &spec, C)?;
    for &i in &series {
        if spec.designs.len() <= i {
            spec.designs.resize(i + 1, SeriesDesign::default());
        }
        spec.designs[i].column = design.clone().map(|d| ColumnDesign { design: d, style, unit, chop: bool_or(p, "chop", true) });
    }
    spec.designs.truncate(spec.designs.iter().rposition(|d| *d != SeriesDesign::default()).map_or(0, |i| i + 1));
    s.edit("Graph Column", |d, _| regenerate(d, id, spec))?;
    Ok(json!({"id": id.0, "series": series}))
}

fn marker_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.marker";
    let id = target(s, p, C)?;
    let mut spec = spec_of(s, id)?;
    if !matches!(spec.kind, GraphKind::Line | GraphKind::Scatter) {
        return Err(bad(C, "marker designs are for line and scatter graphs"));
    }
    let design = design_name(s, p, C)?;
    let series = series_param(s, p, id, &spec, C)?;
    for &i in &series {
        if spec.designs.len() <= i {
            spec.designs.resize(i + 1, SeriesDesign::default());
        }
        spec.designs[i].marker = design.clone();
    }
    spec.designs.truncate(spec.designs.iter().rposition(|d| *d != SeriesDesign::default()).map_or(0, |i| i + 1));
    s.edit("Graph Marker", |d, _| regenerate(d, id, spec))?;
    Ok(json!({"id": id.0, "series": series}))
}

// ---------- data ----------

fn parse_csv(csv: &str) -> (Vec<String>, Vec<String>, Vec<Vec<f64>>) {
    let rows: Vec<Vec<String>> = csv
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let sep = if l.contains('\t') { '\t' } else { ',' };
            l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect()
        })
        .collect();
    let Some(first) = rows.first() else { return (vec![], vec![], vec![]) };
    // A header row has a non-numeric cell after the first one (or an empty first cell).
    let header = first.first().is_some_and(|c| c.is_empty()) || first.iter().skip(1).any(|c| c.parse::<f64>().is_err());
    let series = if header { first.iter().skip(1).cloned().collect() } else { vec![] };
    let mut categories = vec![];
    let mut values = vec![];
    for r in rows.iter().skip(header as usize) {
        let labelled = r.first().is_some_and(|c| c.parse::<f64>().is_err());
        categories.push(if labelled { r[0].clone() } else { String::new() });
        values.push(r.iter().skip(labelled as usize).map(|c| c.parse::<f64>().unwrap_or(0.0)).collect());
    }
    if categories.iter().all(String::is_empty) {
        categories.clear();
    }
    (series, categories, values)
}

fn to_csv(g: &GraphSpec) -> String {
    let mut out = String::new();
    if !g.series.is_empty() {
        out.push(',');
        out.push_str(&g.series.join(","));
        out.push('\n');
    }
    for (i, r) in g.rows.iter().enumerate() {
        if let Some(c) = g.categories.get(i) {
            out.push_str(c);
            out.push(',');
        }
        out.push_str(&r.iter().map(|v| fmt_value(*v)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

fn apply_data(g: &mut GraphSpec, p: &Value) -> bool {
    let mut changed = false;
    if let Some(csv) = str_param(p, "csv") {
        let (s, c, r) = parse_csv(csv);
        g.series = s;
        g.categories = c;
        g.rows = r;
        changed = true;
    }
    let strings =
        |v: &Value| v.as_array().map(|a| a.iter().map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string())).collect::<Vec<_>>());
    if let Some(s) = p.get("series").and_then(strings) {
        g.series = s;
        changed = true;
    }
    if let Some(c) = p.get("categories").and_then(strings) {
        g.categories = c;
        changed = true;
    }
    if let Some(rows) = p.get("rows").and_then(Value::as_array) {
        g.rows = rows.iter().map(|r| r.as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default()).collect();
        changed = true;
    }
    g.rows.retain(|r| !r.is_empty());
    changed
}

fn fmt_value(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.2}", v).trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

// ---------- generation ----------

/// Series colours: black, then greys (Illustrator's graphs start in greyscale too).
fn series_paint(i: usize) -> Paint {
    const LEVELS: [f32; 8] = [0.0, 0.55, 0.8, 0.3, 0.68, 0.15, 0.9, 0.42];
    let l = LEVELS[i % LEVELS.len()];
    Paint::solid(Color::rgb(l, l, l))
}

const LABEL_SIZE: f64 = 9.0;

/// A "nice" axis: (min, max, step).
fn nice_axis(lo: f64, hi: f64, ticks: usize) -> (f64, f64, f64) {
    let (lo, hi) = if (hi - lo).abs() < 1e-12 { (lo.min(0.0), lo.max(0.0) + 1.0) } else { (lo, hi) };
    let n = if ticks == 0 { 5 } else { ticks.clamp(1, 100) } as f64;
    let raw = (hi - lo) / n;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw - 1e-12).unwrap_or(10.0 * mag);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

struct Gen<'a> {
    d: &'a mut Document,
    out: Vec<Arc<Node>>,
}

impl Gen<'_> {
    fn path(&mut self, pd: PathData, fill: Paint, stroke: Paint, w: f64) -> Arc<Node> {
        Arc::new(Node::path(self.d.alloc_id(), pd, Appearance::basic(fill, stroke, w)))
    }
    fn line(&mut self, a: Point, b: Point) -> Arc<Node> {
        let mut bp = BezPath::new();
        bp.move_to(a);
        bp.line_to(b);
        self.path(PathData::from_bezpath(&bp), Paint::None, Paint::solid(Color::BLACK), 0.5)
    }
    fn text(&mut self, at: Point, s: &str, justify: Justify) -> Arc<Node> {
        let style = CharStyle { size: LABEL_SIZE, fill: Paint::solid(Color::BLACK), ..CharStyle::default() };
        let mut t = TextObject::point(at, s, style);
        t.para.justify = justify;
        refresh_bounds(&mut t);
        Arc::new(Node::new(self.d.alloc_id(), NodeKind::Text(Box::new(t))))
    }
    fn group(&mut self, name: &str, children: Vec<Arc<Node>>) -> Arc<Node> {
        let mut g = Node::group(self.d.alloc_id(), children);
        g.name = Some(name.into());
        Arc::new(g)
    }
    /// A copy of design art with fresh ids, mapped point by point by `f` (paths) or by `xf`.
    fn art(&mut self, art: &Node, xf: Affine, f: Option<&dyn Fn(Point) -> Point>) -> Arc<Node> {
        let mut n = self.d.reid(art);
        match f {
            Some(f) => map_points(&mut n, f),
            None => n.transform(xf, false),
        }
        Arc::new(n)
    }
    /// Column `rect` drawn with design `cd` (art `g`): `value_len` is the column's length along the
    /// value axis per unit of value (repeating designs), `value` the column's value.
    fn design_column(&mut self, g: &GraphDesign, cd: &ColumnDesign, rect: Rect, horizontal: bool, value: f64, unit_len: f64) -> Vec<Arc<Node>> {
        let Some(b) = g.art.geometric_bounds().filter(|b| b.width() > 1e-9 && b.height() > 1e-9) else { return vec![] };
        let (w, h) = (b.width(), b.height());
        // Column space: x across the column, y along the value from the base.
        let (across, along) = if horizontal { (rect.height(), rect.width()) } else { (rect.width(), rect.height()) };
        let to_page =
            if horizontal { Affine::new([0.0, 1.0, 1.0, 0.0, rect.x0, rect.y0]) } else { Affine::new([1.0, 0.0, 0.0, -1.0, rect.x0, rect.y1]) };
        // Art (y down) into a box `bw` × `bh` of column space at `y0` up the column.
        let place = |x0: f64, bw: f64, y0: f64, bh: f64| Affine::new([bw / w, 0.0, 0.0, -bh / h, x0 - b.x0 * bw / w, y0 + b.y1 * bh / h]);
        match cd.style {
            ColumnStyle::Vertical => vec![self.art(&g.art, to_page * place(0.0, across, 0.0, along), None)],
            ColumnStyle::Uniform => {
                let k = along / h;
                vec![self.art(&g.art, to_page * place((across - w * k) / 2.0, w * k, 0.0, along), None)]
            }
            ColumnStyle::Repeat => {
                let unit = cd.unit.abs().max(1e-9);
                let n = (value.abs() / unit).min(500.0);
                let step = unit * unit_len;
                let mut out = vec![];
                let whole = n.floor() as usize;
                for k in 0..whole {
                    out.push(self.art(&g.art, to_page * place(0.0, across, k as f64 * step, step), None));
                }
                let part = n - whole as f64;
                if part > 1e-6 {
                    let y0 = whole as f64 * step;
                    if cd.chop {
                        let copy = self.art(&g.art, to_page * place(0.0, across, y0, step), None);
                        let clip_rect = to_page.transform_rect_bbox(Rect::new(0.0, y0, across, y0 + part * step));
                        let mut clip = Node::path(self.d.alloc_id(), shapes::rectangle(clip_rect), Appearance::default());
                        if let NodeKind::Path { clipping, .. } = &mut clip.kind {
                            *clipping = true;
                        }
                        let grp = Node::new(self.d.alloc_id(), NodeKind::Group { children: vec![Arc::new(clip), copy], clip: true });
                        out.push(Arc::new(grp));
                    } else {
                        out.push(self.art(&g.art, to_page * place(0.0, across, y0, part * step), None));
                    }
                }
                out
            }
            ColumnStyle::Sliding => {
                // Above the sliding line: scaled with the column's width only; below: stretched.
                let kx = across / w;
                let split = b.y0 + g.slide.clamp(0.0, 1.0) * h;
                let top = (split - b.y0) * kx;
                let rest = (along - top).max(0.0);
                let below = (b.y1 - split).max(1e-9);
                let k = if along < top { along / top.max(1e-9) } else { 1.0 };
                let f = move |p: Point| {
                    let x = (p.x - b.x0) * kx;
                    let y = if p.y <= split { rest + (split - p.y) * kx } else { (b.y1 - p.y) / below * rest };
                    to_page * Point::new(x, y * if k < 1.0 { k } else { 1.0 })
                };
                vec![self.art(&g.art, Affine::IDENTITY, Some(&f))]
            }
        }
    }
    /// A marker at `p` drawn with design `g`: scaled evenly to `size` across, centred on `p`.
    fn design_marker(&mut self, g: &GraphDesign, p: Point, size: f64) -> Option<Arc<Node>> {
        let b = g.art.geometric_bounds()?;
        let k = size / b.width().max(b.height()).max(1e-9);
        let xf = Affine::translate(p.to_vec2()) * Affine::scale(k) * Affine::translate(-b.center().to_vec2());
        Some(self.art(&g.art, xf, None))
    }
}

/// Map every anchor and handle of the paths in `n` by `f` (other objects by its effect on their
/// centre).
fn map_points(n: &mut Node, f: &dyn Fn(Point) -> Point) {
    match &mut n.kind {
        NodeKind::Path { path, live, .. } => {
            *live = None;
            for sp in &mut path.subpaths {
                for a in &mut sp.anchors {
                    a.p = f(a.p);
                    a.h_in = f(a.h_in);
                    a.h_out = f(a.h_out);
                }
            }
        }
        _ => {
            if let Some(ch) = n.children_mut() {
                for c in ch.iter_mut() {
                    map_points(Arc::make_mut(c), f);
                }
            } else if let Some(c) = n.geometric_bounds().map(|b| b.center()) {
                let to = f(c);
                n.transform(Affine::translate(to - c), false);
            }
        }
    }
}

fn polyline(pts: &[Point], closed: bool) -> PathData {
    let mut bp = BezPath::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            bp.move_to(*p);
        } else {
            bp.line_to(*p);
        }
    }
    if closed {
        bp.close_path();
    }
    PathData::from_bezpath(&bp)
}

fn marker(p: Point, s: f64) -> PathData {
    shapes::rectangle(Rect::from_center_size(p, (s, s)))
}

/// Build the graph's children.
fn generate(d: &mut Document, g: &GraphSpec) -> Vec<Arc<Node>> {
    // The designs the series use (Object → Graph → Column… / Marker…), by series.
    let design = |name: &str| d.graph_designs.iter().find(|x| x.name == name).cloned();
    let columns: Vec<Option<(GraphDesign, ColumnDesign)>> =
        g.designs.iter().map(|sd| sd.column.as_ref().and_then(|c| Some((design(&c.design)?, c.clone())))).collect();
    let markers: Vec<Option<GraphDesign>> = g.designs.iter().map(|sd| sd.marker.as_deref().and_then(design)).collect();
    let mut b = Gen { d, out: vec![] };
    let r = g.rect;
    let nser = g.rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let ncat = g.rows.len().max(1);
    let series_label = |i: usize| g.series.get(i).cloned().unwrap_or_default();
    let mut series: Vec<Vec<Arc<Node>>> = vec![vec![]; nser];
    let val = |c: usize, s: usize| g.rows.get(c).and_then(|r| r.get(s)).copied().unwrap_or(0.0);
    let stacked = matches!(g.kind, GraphKind::StackedColumn | GraphKind::StackedBar | GraphKind::Area);
    let horizontal = matches!(g.kind, GraphKind::Bar | GraphKind::StackedBar);

    match g.kind {
        GraphKind::Pie => {
            // One pie per row, side by side; a wedge per series, clockwise from 12 o'clock.
            let w = r.width() / ncat as f64;
            let rad = (w.min(r.height()) / 2.0 * 0.9).max(1.0);
            for c in 0..ncat {
                let centre = Point::new(r.x0 + w * (c as f64 + 0.5), r.y0 + r.height() / 2.0);
                let total: f64 = (0..nser).map(|s| val(c, s).max(0.0)).sum();
                let mut a0 = -std::f64::consts::FRAC_PI_2;
                for (s, items) in series.iter_mut().enumerate() {
                    let v = val(c, s).max(0.0);
                    if total <= 0.0 || v <= 0.0 {
                        continue;
                    }
                    let sweep = v / total * std::f64::consts::TAU;
                    let mut bp = BezPath::new();
                    bp.move_to(centre);
                    let arc = splinx_geom::kurbo::Arc::new(centre, (rad, rad), a0, sweep, 0.0);
                    bp.line_to(centre + splinx_geom::Vec2::new(a0.cos(), a0.sin()) * rad);
                    arc.to_cubic_beziers(0.1, |p1, p2, p| bp.curve_to(p1, p2, p));
                    bp.close_path();
                    let n = b.path(PathData::from_bezpath(&bp), series_paint(s), Paint::solid(Color::WHITE), 0.5);
                    items.push(n);
                    a0 += sweep;
                }
                if let Some(cat) = g.categories.get(c).filter(|c| !c.is_empty()) {
                    let t = b.text(Point::new(centre.x, centre.y + rad + LABEL_SIZE * 1.6), cat, Justify::Center);
                    b.out.push(t);
                }
            }
        }
        GraphKind::Radar => {
            let centre = r.center();
            let rad = (r.width().min(r.height()) / 2.0).max(1.0);
            let hi = g.axis_max.unwrap_or_else(|| g.rows.iter().flatten().copied().fold(0.0, f64::max));
            let (lo, hi, step) = nice_axis(g.axis_min.unwrap_or(0.0), hi, g.ticks);
            let at = |c: usize, v: f64| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * c as f64 / ncat as f64;
                centre + splinx_geom::Vec2::new(a.cos(), a.sin()) * (rad * ((v - lo) / (hi - lo)).clamp(0.0, 1.0))
            };
            let mut axes = vec![];
            for c in 0..ncat {
                axes.push(b.line(centre, at(c, hi)));
                if let Some(cat) = g.categories.get(c).filter(|c| !c.is_empty()) {
                    let p = at(c, hi) + (at(c, hi) - centre).normalize() * (LABEL_SIZE * 1.2);
                    axes.push(b.text(Point::new(p.x, p.y + LABEL_SIZE * 0.35), cat, Justify::Center));
                }
            }
            let mut v = lo + step;
            while v <= hi + step * 1e-6 {
                let ring: Vec<Point> = (0..ncat).map(|c| at(c, v)).collect();
                axes.push(b.path(polyline(&ring, true), Paint::None, Paint::solid(Color::rgb(0.6, 0.6, 0.6)), 0.25));
                v += step;
            }
            let ax = b.group("Axes", axes);
            b.out.push(ax);
            for (s, items) in series.iter_mut().enumerate() {
                let pts: Vec<Point> = (0..ncat).map(|c| at(c, val(c, s))).collect();
                items.push(b.path(polyline(&pts, true), Paint::None, series_paint(s), 1.0));
                for p in pts {
                    items.push(b.path(marker(p, 4.0), series_paint(s), Paint::None, 0.0));
                }
            }
        }
        _ => {
            // Value range (stacked graphs stack positives and negatives separately).
            let (mut lo, mut hi) = (0.0f64, 0.0f64);
            let scatter = g.kind == GraphKind::Scatter;
            let (mut xlo, mut xhi) = (f64::MAX, f64::MIN);
            for c in 0..ncat {
                if stacked {
                    let pos: f64 = (0..nser).map(|s| val(c, s).max(0.0)).sum();
                    let neg: f64 = (0..nser).map(|s| val(c, s).min(0.0)).sum();
                    hi = hi.max(pos);
                    lo = lo.min(neg);
                } else if scatter {
                    for s in (0..nser).step_by(2) {
                        hi = hi.max(val(c, s));
                        lo = lo.min(val(c, s));
                        xlo = xlo.min(val(c, s + 1));
                        xhi = xhi.max(val(c, s + 1));
                    }
                } else {
                    for s in 0..nser {
                        hi = hi.max(val(c, s));
                        lo = lo.min(val(c, s));
                    }
                }
            }
            let (lo, hi, step) = nice_axis(g.axis_min.unwrap_or(lo), g.axis_max.unwrap_or(hi), g.ticks);
            // Value → coordinate along the value axis (y for columns/lines, x for bars).
            let vpos = |v: f64| {
                let t = (v - lo) / (hi - lo);
                if horizontal { r.x0 + t * r.width() } else { r.y1 - t * r.height() }
            };
            let mut axes = vec![];
            // Value axis with ticks and labels.
            let mut v = lo;
            while v <= hi + step * 1e-6 {
                let q = vpos(v);
                if horizontal {
                    axes.push(b.line(Point::new(q, r.y1), Point::new(q, r.y1 + 4.0)));
                    axes.push(b.text(Point::new(q, r.y1 + 4.0 + LABEL_SIZE * 1.1), &fmt_value(v), Justify::Center));
                } else {
                    axes.push(b.line(Point::new(r.x0 - 4.0, q), Point::new(r.x0, q)));
                    axes.push(b.text(Point::new(r.x0 - 6.0, q + LABEL_SIZE * 0.35), &fmt_value(v), Justify::Right));
                }
                v += step;
            }
            if horizontal {
                axes.push(b.line(Point::new(r.x0, r.y1), Point::new(r.x1, r.y1)));
                axes.push(b.line(Point::new(vpos(0.0f64.clamp(lo, hi)), r.y0), Point::new(vpos(0.0f64.clamp(lo, hi)), r.y1)));
            } else {
                axes.push(b.line(Point::new(r.x0, r.y0), Point::new(r.x0, r.y1)));
                axes.push(b.line(Point::new(r.x0, vpos(0.0f64.clamp(lo, hi))), Point::new(r.x1, vpos(0.0f64.clamp(lo, hi)))));
            }
            // Category positions.
            let span = if horizontal { r.height() } else { r.width() };
            let cat_w = span / ncat as f64;
            let cat_start = |c: usize| if horizontal { r.y0 + c as f64 * cat_w } else { r.x0 + c as f64 * cat_w };
            let points_mode = matches!(g.kind, GraphKind::Line | GraphKind::Area);
            let cat_mid = |c: usize| {
                if points_mode && ncat > 1 { r.x0 + r.width() * c as f64 / (ncat - 1) as f64 } else { cat_start(c) + cat_w / 2.0 }
            };
            if !scatter {
                for c in 0..ncat {
                    if let Some(cat) = g.categories.get(c).filter(|c| !c.is_empty()) {
                        let t = if horizontal {
                            b.text(Point::new(r.x0 - 6.0, cat_mid(c) + LABEL_SIZE * 0.35), cat, Justify::Right)
                        } else {
                            b.text(Point::new(cat_mid(c), r.y1 + LABEL_SIZE * 1.4), cat, Justify::Center)
                        };
                        axes.push(t);
                    }
                }
            } else {
                // Scatter: a horizontal value axis too.
                let (xl, xh, xs) = nice_axis(if xlo == f64::MAX { 0.0 } else { xlo.min(0.0) }, if xhi == f64::MIN { 1.0 } else { xhi }, g.ticks);
                let mut x = xl;
                while x <= xh + xs * 1e-6 {
                    let q = r.x0 + (x - xl) / (xh - xl) * r.width();
                    axes.push(b.line(Point::new(q, r.y1), Point::new(q, r.y1 + 4.0)));
                    axes.push(b.text(Point::new(q, r.y1 + 4.0 + LABEL_SIZE * 1.1), &fmt_value(x), Justify::Center));
                    x += xs;
                }
                for (si, s) in (0..nser).step_by(2).enumerate() {
                    let pts: Vec<Point> =
                        (0..ncat).map(|c| Point::new(r.x0 + (val(c, s + 1) - xl) / (xh - xl) * r.width(), vpos(val(c, s)))).collect();
                    if g.connect_points && pts.len() > 1 {
                        series[si].push(b.path(polyline(&pts, false), Paint::None, series_paint(si), 1.0));
                    }
                    if g.mark_points {
                        for p in &pts {
                            let m = markers.get(si).and_then(Option::as_ref).and_then(|gd| b.design_marker(gd, *p, 8.0));
                            series[si].push(m.unwrap_or_else(|| b.path(marker(*p, 5.0), series_paint(si), Paint::None, 0.0)));
                        }
                    }
                }
            }
            let ax = b.group("Axes", axes);
            b.out.push(ax);
            match g.kind {
                GraphKind::Column | GraphKind::Bar => {
                    let cluster = cat_w * (g.cluster_width / 100.0).clamp(0.01, 1.0);
                    let slot = cluster / nser as f64;
                    let bar = slot * (g.column_width / 100.0).clamp(0.01, 1.0);
                    for c in 0..ncat {
                        let c0 = cat_start(c) + (cat_w - cluster) / 2.0;
                        for (s, items) in series.iter_mut().enumerate() {
                            let a = c0 + slot * s as f64 + (slot - bar) / 2.0;
                            let (v0, v1) = (vpos(0.0f64.clamp(lo, hi)), vpos(val(c, s)));
                            let rect = if horizontal {
                                Rect::new(v0.min(v1), a, v0.max(v1), a + bar)
                            } else {
                                Rect::new(a, v0.min(v1), a + bar, v0.max(v1))
                            };
                            match columns.get(s).and_then(Option::as_ref) {
                                Some((gd, cd)) => items.extend(b.design_column(gd, cd, rect, horizontal, val(c, s), (vpos(1.0) - vpos(0.0)).abs())),
                                None => items.push(b.path(shapes::rectangle(rect), series_paint(s), Paint::None, 0.0)),
                            }
                        }
                    }
                }
                GraphKind::StackedColumn | GraphKind::StackedBar => {
                    let bar = cat_w * (g.column_width / 100.0).clamp(0.01, 1.0) * (g.cluster_width / 100.0).clamp(0.01, 1.0) * 1.2;
                    let bar = bar.min(cat_w);
                    for c in 0..ncat {
                        let a = cat_start(c) + (cat_w - bar) / 2.0;
                        let (mut pos, mut neg) = (0.0, 0.0);
                        for (s, items) in series.iter_mut().enumerate() {
                            let v = val(c, s);
                            let base = if v >= 0.0 { &mut pos } else { &mut neg };
                            let (v0, v1) = (vpos(*base), vpos(*base + v));
                            *base += v;
                            let rect = if horizontal {
                                Rect::new(v0.min(v1), a, v0.max(v1), a + bar)
                            } else {
                                Rect::new(a, v0.min(v1), a + bar, v0.max(v1))
                            };
                            match columns.get(s).and_then(Option::as_ref) {
                                Some((gd, cd)) => items.extend(b.design_column(gd, cd, rect, horizontal, v, (vpos(1.0) - vpos(0.0)).abs())),
                                None => items.push(b.path(shapes::rectangle(rect), series_paint(s), Paint::solid(Color::WHITE), 0.25)),
                            }
                        }
                    }
                }
                GraphKind::Line => {
                    for (s, items) in series.iter_mut().enumerate() {
                        let pts: Vec<Point> = (0..ncat).map(|c| Point::new(cat_mid(c), vpos(val(c, s)))).collect();
                        if g.connect_points && pts.len() > 1 {
                            items.push(b.path(polyline(&pts, false), Paint::None, series_paint(s), 1.0));
                        }
                        if g.mark_points {
                            for p in &pts {
                                let m = markers.get(s).and_then(Option::as_ref).and_then(|gd| b.design_marker(gd, *p, 8.0));
                                items.push(m.unwrap_or_else(|| b.path(marker(*p, 5.0), series_paint(s), Paint::None, 0.0)));
                            }
                        }
                    }
                }
                GraphKind::Area => {
                    // Cumulative bands, each from the previous total up to its own.
                    let mut below: Vec<f64> = vec![0.0; ncat];
                    for (s, items) in series.iter_mut().enumerate() {
                        let above: Vec<f64> = (0..ncat).map(|c| below[c] + val(c, s)).collect();
                        let mut pts: Vec<Point> = (0..ncat).map(|c| Point::new(cat_mid(c), vpos(above[c]))).collect();
                        pts.extend((0..ncat).rev().map(|c| Point::new(cat_mid(c), vpos(below[c]))));
                        items.push(b.path(polyline(&pts, true), series_paint(s), Paint::solid(Color::WHITE), 0.25));
                        below = above;
                    }
                }
                _ => {}
            }
        }
    }
    // Legend: a swatch + label per series, right of the plot; the swatch joins its series group.
    let legend_series = if g.kind == GraphKind::Scatter { nser.div_ceil(2) } else { nser };
    let mut labels = vec![];
    if g.legend && !g.series.is_empty() {
        let x = r.x1 + 14.0;
        for (s, items) in series.iter_mut().enumerate().take(legend_series) {
            let label = if g.kind == GraphKind::Scatter { series_label(s * 2) } else { series_label(s) };
            if label.is_empty() {
                continue;
            }
            let y = r.y0 + s as f64 * (LABEL_SIZE * 1.8);
            items.push(b.path(shapes::rectangle(Rect::new(x, y, x + 8.0, y + 8.0)), series_paint(s), Paint::None, 0.0));
            labels.push(b.text(Point::new(x + 12.0, y + 7.5), &label, Justify::Left));
        }
    }
    for (s, items) in series.into_iter().enumerate() {
        if !items.is_empty() {
            let name = g.series.get(s).cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Series {}", s + 1));
            let grp = b.group(&name, items);
            b.out.push(grp);
        }
    }
    if !labels.is_empty() {
        let grp = b.group("Legend", labels);
        b.out.push(grp);
    }
    b.out
}

fn children_bounds(children: &[Arc<Node>]) -> Option<Rect> {
    children.iter().filter_map(|c| c.geometric_bounds()).reduce(|a, b| a.union(b))
}

/// Regenerate graph `id` from `spec` (adjusting the plot rect for any move/scale since the last
/// generation, which is recorded in the spec's `placed` bounds).
fn regenerate(d: &mut Document, id: NodeId, mut spec: GraphSpec) -> Result<()> {
    let n = d.node(id).ok_or(EngineError::NoNode(id))?;
    if let (Some(placed), Some(now)) = (n.graph.as_ref().and_then(|g| g.placed), n.children().and_then(|c| children_bounds(c)))
        && placed.width() > 1e-9
        && placed.height() > 1e-9
        && (placed.x0 - now.x0).abs() + (placed.y0 - now.y0).abs() + (placed.x1 - now.x1).abs() + (placed.y1 - now.y1).abs() > 1e-6
    {
        let a = Affine::translate(now.origin().to_vec2())
            * Affine::scale_non_uniform(now.width() / placed.width(), now.height() / placed.height())
            * Affine::translate(-placed.origin().to_vec2());
        spec.rect = a.transform_rect_bbox(spec.rect);
    }
    let children = generate(d, &spec);
    spec.placed = children_bounds(&children);
    let n = d.node_mut(id).ok_or(EngineError::NoNode(id))?;
    if let Some(ch) = n.children_mut() {
        *ch = children;
    }
    n.graph = Some(Box::new(spec));
    Ok(())
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.create";
    let kind =
        str_param(p, "type").map(|t| GraphKind::parse(t).ok_or_else(|| bad(C, format!("unknown graph type `{t}`")))).transpose()?.unwrap_or_default();
    let (x, y) = (f64_req(p, "x", C)?, f64_req(p, "y", C)?);
    let (w, h) = (f64_or(p, "width", 200.0).abs().max(1.0), f64_or(p, "height", 150.0).abs().max(1.0));
    let mut spec = GraphSpec { kind, rect: Rect::new(x, y, x + w, y + h), ..GraphSpec::default() };
    if !apply_data(&mut spec, p) {
        // Starter data so the new graph shows something (edit it with Object → Graph → Data…).
        spec.series = vec!["Series 1".into(), "Series 2".into()];
        spec.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
        spec.rows = vec![vec![3.0, 2.0], vec![5.0, 4.0], vec![4.0, 6.0], vec![7.0, 5.0]];
    }
    let parent = s.doc()?.insertion_parent();
    let id = s.edit("Graph", |d, sel| {
        let gid = d.alloc_id();
        let mut g = Node::group(gid, vec![]);
        g.name = Some(format!("{} Graph", kind.label()));
        d.insert(parent, usize::MAX, g)?;
        regenerate(d, gid, spec)?;
        sel.set([gid]);
        Ok(gid)
    })?;
    Ok(json!({ "id": id.0 }))
}

/// The selected graph (or the graph containing the selection).
fn target(s: &Session, p: &Value, cmd: &str) -> Result<NodeId> {
    let st = s.doc()?;
    let start = id_param(p, "id").into_iter().chain(st.selection.objects.iter().copied());
    for id in start {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if st.doc.node(c).is_some_and(|n| n.graph.is_some()) {
                return Ok(c);
            }
            cur = st.doc.parent_of(c);
        }
    }
    Err(bad(cmd, "select a graph"))
}

fn spec_of(s: &Session, id: NodeId) -> Result<GraphSpec> {
    s.doc()?.doc.node(id).and_then(|n| n.graph.as_deref().cloned()).ok_or(EngineError::NoNode(id))
}

fn set_data(s: &mut Session, p: &Value) -> Result<Value> {
    let id = target(s, p, "graph.setData")?;
    let mut spec = spec_of(s, id)?;
    if !apply_data(&mut spec, p) {
        return Ok(json!({ "csv": to_csv(&spec), "series": spec.series, "categories": spec.categories, "rows": spec.rows }));
    }
    s.edit("Graph Data", |d, _| regenerate(d, id, spec))?;
    Ok(json!({ "id": id.0 }))
}

fn set_type(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "graph.setType";
    let id = target(s, p, C)?;
    let mut spec = spec_of(s, id)?;
    let keys = ["type", "columnWidth", "clusterWidth", "legend", "markPoints", "connectPoints", "ticks", "axisMin", "axisMax"];
    if !keys.iter().any(|k| p.get(*k).is_some()) {
        return Ok(json!({
            "type": spec.kind.id(), "columnWidth": spec.column_width, "clusterWidth": spec.cluster_width, "legend": spec.legend,
            "markPoints": spec.mark_points, "connectPoints": spec.connect_points, "ticks": spec.ticks,
        }));
    }
    if let Some(t) = str_param(p, "type") {
        spec.kind = GraphKind::parse(t).ok_or_else(|| bad(C, format!("unknown graph type `{t}`")))?;
    }
    spec.column_width = f64_or(p, "columnWidth", spec.column_width).clamp(1.0, 1000.0);
    spec.cluster_width = f64_or(p, "clusterWidth", spec.cluster_width).clamp(1.0, 100.0);
    spec.legend = bool_or(p, "legend", spec.legend);
    spec.mark_points = bool_or(p, "markPoints", spec.mark_points);
    spec.connect_points = bool_or(p, "connectPoints", spec.connect_points);
    spec.ticks = p.get("ticks").and_then(Value::as_u64).map_or(spec.ticks, |t| t.min(100) as usize);
    if let Some(v) = p.get("axisMin") {
        spec.axis_min = v.as_f64();
    }
    if let Some(v) = p.get("axisMax") {
        spec.axis_max = v.as_f64();
    }
    let label = format!("{} Graph", spec.kind.label());
    s.edit("Graph Type", |d, _| {
        regenerate(d, id, spec)?;
        if let Some(n) = d.node_mut(id)
            && n.name.as_deref().is_some_and(|nm| nm.ends_with(" Graph"))
        {
            n.name = Some(label);
        }
        Ok(())
    })?;
    Ok(json!({ "id": id.0 }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_doc::NodeKind;

    use crate::{NodeId, Session};

    fn graph(s: &mut Session, ty: &str) -> NodeId {
        let csv = ",2024,2025\nQ1,3,2\nQ2,5,4\nQ3,-1,6";
        NodeId(
            s.execute("graph.create", &json!({"type": ty, "x": 100, "y": 100, "width": 300, "height": 200, "csv": csv})).unwrap()["id"]
                .as_u64()
                .unwrap(),
        )
    }

    fn group<'a>(n: &'a splinx_doc::Node, name: &str) -> &'a splinx_doc::Node {
        n.children().unwrap().iter().find(|c| c.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn every_graph_type_generates_series_groups() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 800, "height": 800})).unwrap();
        for ty in ["column", "stackedColumn", "bar", "stackedBar", "line", "area", "scatter", "pie", "radar"] {
            let id = graph(&mut s, ty);
            let n = s.doc().unwrap().doc.node(id).unwrap().clone();
            assert!(n.graph.is_some(), "{ty}");
            if ty != "scatter" {
                assert!(!group(&n, "2024").children().unwrap().is_empty(), "{ty}");
                assert!(!group(&n, "2025").children().unwrap().is_empty(), "{ty}");
            }
            assert!(n.geometric_bounds().unwrap().width() > 100.0, "{ty}");
        }
    }

    #[test]
    fn column_heights_follow_data_and_data_edits_regenerate_in_place() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 800, "height": 800})).unwrap();
        let id = graph(&mut s, "column");
        let heights = |s: &Session| -> Vec<f64> {
            let n = s.doc().unwrap().doc.node(id).unwrap().clone();
            // Bars only (the legend swatch is the 8 × 8 square at the end).
            let g = group(&n, "2025");
            let ch = g.children().unwrap();
            ch[..ch.len() - 1].iter().map(|c| c.geometric_bounds().unwrap().height()).collect()
        };
        let h = heights(&s);
        assert!((h[2] / h[0] - 3.0).abs() < 1e-6, "{h:?}");
        // Move the graph, then change the data: it stays where it was moved.
        s.execute("select.set", &json!({"ids": [id.0]})).unwrap();
        s.execute("object.move", &json!({"dx": 50, "dy": 0})).unwrap();
        let x0 = s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().x0;
        let v = s.execute("graph.setData", &json!({})).unwrap();
        assert!(v["csv"].as_str().unwrap().contains("Q2,5,4"));
        s.execute("graph.setData", &json!({"csv": ",2024,2025\nQ1,3,2\nQ2,5,8\nQ3,-1,6"})).unwrap();
        let h2 = heights(&s);
        assert!((h2[1] / h2[0] - 4.0).abs() < 1e-6, "{h2:?}");
        assert!((s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().x0 - x0).abs() < 1.0);
        // Type change keeps the data; undo restores the columns.
        s.execute("graph.setType", &json!({"type": "pie"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.node(id).unwrap().graph.as_ref().unwrap().kind, splinx_doc::GraphKind::Pie);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("graph.setType", &json!({})).unwrap()["type"], json!("column"));
        // Selecting a bar inside still targets the graph.
        let n = s.doc().unwrap().doc.node(id).unwrap().clone();
        let bar = group(&n, "2024").children().unwrap()[0].id;
        s.execute("select.set", &json!({"ids": [bar.0]})).unwrap();
        assert!(s.execute("graph.setData", &json!({})).is_ok());
        assert!(matches!(n.kind, NodeKind::Group { .. }));
    }

    #[test]
    fn csv_parsing() {
        let (s, c, r) = super::parse_csv("\t2024\t2025\nQ1\t1\t2\nQ2\t3\t4\n");
        assert_eq!(s, vec!["2024", "2025"]);
        assert_eq!(c, vec!["Q1", "Q2"]);
        assert_eq!(r, vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let (s, c, r) = super::parse_csv("1,2\n3,4");
        assert!(s.is_empty() && c.is_empty());
        assert_eq!(r.len(), 2);
        assert_eq!(super::nice_axis(0.0, 7.0, 0), (0.0, 8.0, 2.0));
    }

    fn series_children(s: &Session, id: NodeId, name: &str) -> Vec<splinx_doc::Node> {
        let n = s.doc().unwrap().doc.node(id).unwrap().clone();
        group(&n, name).children().unwrap().iter().map(|c| (**c).clone()).collect()
    }

    fn design(s: &mut Session, name: &str) {
        // A small "bottle": a body and a neck, 10 × 30.
        let a = s.execute("shape.rectangle", &json!({"x": 500, "y": 600, "width": 10, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("shape.rectangle", &json!({"x": 503, "y": 590, "width": 4, "height": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("graph.design", &json!({"name": name, "ids": [a, b]})).unwrap();
    }

    #[test]
    fn column_designs_fill_columns_four_ways() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 800, "height": 800})).unwrap();
        let id = graph(&mut s, "column");
        design(&mut s, "Bottle");
        let plain = series_children(&s, id, "2024");
        let undo = s.doc().unwrap().history.undo.len();
        s.execute("graph.column", &json!({"id": id.0, "series": 0, "design": "Bottle"})).unwrap();
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        let vert = series_children(&s, id, "2024");
        // Each column is now the design (a group of two parts) filling the column's box.
        let (pb, vb) = (plain[1].geometric_bounds().unwrap(), vert[1].geometric_bounds().unwrap());
        assert!(matches!(vert[1].kind, NodeKind::Group { .. }), "{:?}", vert[1].kind);
        assert!((pb.width() - vb.width()).abs() < 1e-6 && (pb.height() - vb.height()).abs() < 1e-6, "{pb:?} {vb:?}");
        // The other series keeps rectangles.
        assert!(matches!(series_children(&s, id, "2025")[0].kind, NodeKind::Path { .. }));
        // Uniform: height kept, width from the design's proportions (1:3).
        s.execute("graph.column", &json!({"id": id.0, "series": 0, "design": "Bottle", "style": "uniform"})).unwrap();
        let ub = series_children(&s, id, "2024")[1].geometric_bounds().unwrap();
        assert!((ub.height() - pb.height()).abs() < 1e-6 && (ub.width() * 3.0 - ub.height()).abs() < 1e-6, "{ub:?}");
        // Repeating: one bottle per unit; Q2 = 5 → five copies.
        s.execute("graph.column", &json!({"id": id.0, "series": 0, "design": "Bottle", "style": "repeat", "unit": 1})).unwrap();
        let rep = series_children(&s, id, "2024");
        let q2: Vec<_> = rep.iter().filter(|n| (n.geometric_bounds().unwrap().center().x - pb.center().x).abs() < 1e-6).collect();
        assert_eq!(q2.len(), 5, "{}", rep.len());
        // A partial last copy is clipped.
        s.execute("graph.column", &json!({"id": id.0, "series": 0, "design": "Bottle", "style": "repeat", "unit": 2})).unwrap();
        let rep = series_children(&s, id, "2024");
        assert!(rep.iter().any(|n| matches!(n.kind, NodeKind::Group { clip: true, .. })));
        // Sliding: the top part keeps its size.
        s.execute("graph.column", &json!({"id": id.0, "series": 0, "design": "Bottle", "style": "sliding"})).unwrap();
        let sl = series_children(&s, id, "2024")[1].geometric_bounds().unwrap();
        assert!((sl.height() - pb.height()).abs() < 1e-6, "{sl:?}");
        // Back to plain columns.
        s.execute("graph.column", &json!({"id": id.0, "design": null})).unwrap();
        assert!(matches!(series_children(&s, id, "2024")[1].kind, NodeKind::Path { .. }));
        assert!(s.execute("graph.column", &json!({"id": id.0, "design": "Nope"})).is_err());
    }

    #[test]
    fn marker_designs_and_design_edits() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 800, "height": 800})).unwrap();
        let id = graph(&mut s, "line");
        design(&mut s, "Bottle");
        s.execute("graph.marker", &json!({"id": id.0, "design": "Bottle"})).unwrap();
        let m = series_children(&s, id, "2025");
        let marks: Vec<_> = m.iter().filter(|n| matches!(n.kind, NodeKind::Group { .. })).collect();
        assert_eq!(marks.len(), 3);
        let b = marks[0].geometric_bounds().unwrap();
        assert!((b.height() - 8.0).abs() < 1e-6, "{b:?}");
        assert!(s.execute("graph.column", &json!({"id": id.0, "design": "Bottle"})).is_err(), "not a column graph");
        // Renaming follows into the graph; deleting turns markers back into squares.
        s.execute("graph.design.edit", &json!({"name": "Bottle", "newName": "Flask"})).unwrap();
        let spec = s.doc().unwrap().doc.node(id).unwrap().graph.clone().unwrap();
        assert!(spec.designs.iter().all(|d| d.marker.as_deref() == Some("Flask")));
        assert_eq!(s.execute("graph.design.list", &json!({})).unwrap()["designs"][0]["used"], 1);
        s.execute("graph.design.edit", &json!({"name": "Flask", "delete": true})).unwrap();
        let m = series_children(&s, id, "2025");
        assert!(m.iter().all(|n| matches!(n.kind, NodeKind::Path { .. })));
        // A graph can't be a design.
        s.execute("select.set", &json!({"ids": [id.0]})).unwrap();
        assert!(s.execute("graph.design", &json!({})).is_err());
    }
}
