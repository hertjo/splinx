//! Window › Document › Variables (`variables.*`): variables bound to objects, data sets of their values, applying a data set,
//! importing and exporting data sets as CSV or XML, and a batch export that writes one file per data set. The model
//! is [`splinx_doc::variables`].

use serde_json::{Map, Value, json};
use splinx_doc::variables::{DataSet, Variable, VariableKind, Variables, csv_field, parse_csv};
use splinx_doc::{Document, NodeId, NodeKind};

use super::typecmd::refresh_bounds;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "variables.list",
            "Variables",
            [],
            None,
            "{} the document's variables and data sets → {variables: [{name, kind: text|visibility|image|graph, object: id|null, objectName}], dataSets: [{name, values: {variable: value}}], current: index|null}",
            has_doc,
            list
        ),
        cmd!(
            "variables.add",
            "New Variable",
            [],
            None,
            "{name?: (default Variable1, Variable2…), kind?: \"text\"|\"visibility\"|\"image\"|\"graph\" (default: from the object: text → text, a placed image → image, a graph → graph, else visibility), id?: object to bind (default: the first selected; null: unbound)} add a variable bound to an object; a text, image or graph variable needs an object of that kind → {name, kind, object}",
            has_doc,
            add
        ),
        cmd!(
            "variables.bind",
            "Bind Variable",
            [],
            None,
            "{name, id?: (default: the first selected; null unbinds)} bind a variable to an object of its kind → {name, object}",
            has_doc,
            bind
        ),
        cmd!("variables.remove", "Delete Variable", [], None, "{name} delete a variable and its values in every data set → {name}", has_doc, remove),
        cmd!(
            "variables.capture",
            "Capture Data Set",
            [],
            None,
            "{name?: (default Data Set 1, 2…)} a new data set holding what every bound variable's object shows now, made the current one → {index, name, values}",
            has_doc,
            capture
        ),
        cmd!(
            "variables.setDataSet",
            "Set Data Set",
            [],
            None,
            "{set?: index or name (absent or unknown name: a new data set), name?: rename it, values?: {variable: value} (merged; null removes a value)} add or change a data set without applying it → {index, name, values}",
            has_doc,
            set_data_set
        ),
        cmd!("variables.removeDataSet", "Delete Data Set", [], None, "{set: index or name} delete a data set → {name}", has_doc, remove_data_set),
        cmd!(
            "variables.apply",
            "Apply Data Set",
            [],
            None,
            "{set: index or name} write a data set's values into the bound objects (text: the words, keeping the first character style; visibility: true/false; image: relink to the file; graph: {series?, categories?, rows} or CSV text, or numbers separated by semicolons for one series), one undo step; it becomes the current data set → {index, name, applied: [variable names], skipped: [{name, reason}]}",
            has_doc,
            apply
        ),
        cmd!(
            "variables.import",
            "Import Data Sets",
            [],
            None,
            "{path? | text?, format?: \"csv\"|\"tsv\"|\"xml\" (default: from the path's extension, else csv), replace?: false (true: drop the data sets there are)} read data sets: CSV/TSV with one column per variable and one row per data set (a column named dataset or name gives the data sets' names; a header @name is an image variable, #name a visibility variable, %name a graph variable), or the XML variables.export writes; variables it names that don't exist yet are added unbound → {variables: [names added], dataSets: count}",
            has_doc,
            import
        ),
        cmd!(
            query "variables.export",
            "Export Data Sets",
            [],
            None,
            "{path?, format?: \"csv\"|\"xml\" (default: from the path's extension, else xml)} write the variables and data sets (XML keeps kinds, bindings and graph data; CSV one row per data set) → {path} or, without one, {text}",
            has_doc,
            export
        ),
        cmd!(
            "variables.batch",
            "Batch Export Data Sets",
            [],
            None,
            "{folder, format?: \"pdf\"|\"svg\"|\"png\"|… (any document.export format, default pdf), sets?: [index or name] (default: all), name?: file name pattern (\"{set}\": the data set's name, \"{index}\": its 1-based number; default \"{set}\"), plus document.export options (artboard, ppi…)} apply each data set and export the document, one file per data set; the document is left showing the data set it showed before → {files: [path]}",
            has_doc,
            batch
        ),
    ]
}

fn vars(d: &Document) -> Variables {
    d.variables.as_deref().cloned().unwrap_or_default()
}

/// Store `v` in the document (none when it is empty).
fn put(d: &mut Document, v: Variables) {
    d.variables = (!v.is_empty()).then(|| Box::new(v));
}

/// The kind a variable bound to `n` has by default.
fn kind_of(n: &splinx_doc::Node) -> VariableKind {
    match &n.kind {
        NodeKind::Text(_) => VariableKind::Text,
        NodeKind::Image(_) => VariableKind::Image,
        _ if n.graph.is_some() => VariableKind::Graph,
        _ => VariableKind::Visibility,
    }
}

/// Whether a variable of `kind` can be bound to `n`.
fn fits(kind: VariableKind, n: &splinx_doc::Node) -> bool {
    match kind {
        VariableKind::Text => matches!(n.kind, NodeKind::Text(_)),
        VariableKind::Image => matches!(n.kind, NodeKind::Image(_)),
        VariableKind::Graph => n.graph.is_some(),
        VariableKind::Visibility => true,
    }
}

/// The object `p` names (`id`), else the first selected; `Ok(None)` for an explicit null.
fn object_param(s: &Session, p: &Value, cmd: &str) -> Result<Option<NodeId>> {
    match p.get("id") {
        Some(Value::Null) => Ok(None),
        Some(v) => Ok(Some(NodeId(v.as_u64().ok_or_else(|| bad(cmd, "`id` must be an object id"))?))),
        None => Ok(s.doc()?.selection.objects.first().copied()),
    }
}

/// The index of data set `set` (an index or a name).
fn set_index(v: &Variables, set: Option<&Value>, cmd: &str) -> Result<usize> {
    let names = || v.data_sets.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ");
    match set {
        Some(Value::Number(n)) => n
            .as_u64()
            .map(|i| i as usize)
            .filter(|i| *i < v.data_sets.len())
            .ok_or_else(|| bad(cmd, format!("no data set {n}; there are {}", v.data_sets.len()))),
        Some(Value::String(s)) => {
            v.data_sets.iter().position(|d| d.name == *s).ok_or_else(|| bad(cmd, format!("no data set {s:?}; one of {}", names())))
        }
        _ => Err(bad(cmd, "give `set`: a data set's index or name")),
    }
}

fn object_name(d: &Document, id: Option<u64>) -> Value {
    id.and_then(|i| d.node(NodeId(i))).map_or(Value::Null, |n| json!(n.name.clone().unwrap_or_else(|| format!("<{}>", n.kind_label()))))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let v = vars(d);
    let variables: Vec<Value> = v
        .variables
        .iter()
        .map(|x| json!({"name": x.name, "kind": x.kind.id(), "object": x.object, "objectName": object_name(d, x.object)}))
        .collect();
    Ok(
        json!({"variables": variables, "dataSets": v.data_sets.iter().map(|d| json!({"name": d.name, "values": d.values})).collect::<Vec<_>>(), "current": v.current}),
    )
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.add";
    let object = object_param(s, p, C)?;
    let d = &s.doc()?.doc;
    let node = match object {
        Some(id) => Some(d.node(id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?),
        None => None,
    };
    let kind = match p.get("kind").and_then(Value::as_str) {
        Some(k) => VariableKind::parse(k).ok_or_else(|| bad(C, format!("no kind {k:?}; text, visibility, image or graph")))?,
        None => node.map_or(VariableKind::Text, kind_of),
    };
    if let Some(n) = node.filter(|n| !fits(kind, n)) {
        return Err(bad(C, format!("a {} variable needs a {} object, not {}", kind.id(), kind.id(), n.kind_label())));
    }
    let mut v = vars(d);
    let name = match p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) if v.variable(n).is_some() => return Err(bad(C, format!("there is a variable {n:?} already"))),
        Some(n) => n.to_string(),
        None => Variables::free_name(|n| v.variable(n).is_some(), "Variable"),
    };
    let var = Variable { name: name.clone(), kind, object: object.map(|i| i.0) };
    v.variables.push(var.clone());
    s.edit("New Variable", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"name": name, "kind": kind.id(), "object": var.object}))
}

fn bind(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.bind";
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `name`"))?;
    let object = object_param(s, p, C)?;
    let d = &s.doc()?.doc;
    let mut v = vars(d);
    let var = v.variables.iter_mut().find(|x| x.name == name).ok_or_else(|| bad(C, format!("no variable {name:?}")))?;
    if let Some(id) = object {
        let n = d.node(id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
        if !fits(var.kind, n) {
            return Err(bad(C, format!("a {} variable needs a {} object, not {}", var.kind.id(), var.kind.id(), n.kind_label())));
        }
    }
    var.object = object.map(|i| i.0);
    s.edit(if object.is_some() { "Bind Variable" } else { "Unbind Variable" }, |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"name": name, "object": object.map(|i| i.0)}))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.remove";
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `name`"))?.to_string();
    let mut v = vars(&s.doc()?.doc);
    let before = v.variables.len();
    v.variables.retain(|x| x.name != name);
    if v.variables.len() == before {
        return Err(bad(C, format!("no variable {name:?}")));
    }
    for set in &mut v.data_sets {
        set.values.remove(&name);
    }
    s.edit("Delete Variable", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"name": name}))
}

/// What the object bound to `var` shows now, as a data set value (`None`: unbound or gone).
fn current_value(d: &Document, var: &Variable) -> Option<Value> {
    let n = d.node(NodeId(var.object?))?;
    Some(match var.kind {
        VariableKind::Text => match &n.kind {
            NodeKind::Text(t) => json!(t.plain_text()),
            _ => return None,
        },
        VariableKind::Visibility => json!(n.visible),
        VariableKind::Image => match &n.kind {
            NodeKind::Image(im) => im.link.as_ref().map_or(Value::Null, |l| json!(l.path)),
            _ => return None,
        },
        VariableKind::Graph => {
            let g = n.graph.as_deref()?;
            json!({"series": g.series, "categories": g.categories, "rows": g.rows})
        }
    })
}

fn capture(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.capture";
    let d = &s.doc()?.doc;
    let mut v = vars(d);
    if v.variables.is_empty() {
        return Err(bad(C, "no variables: make one first (variables.add)"));
    }
    let values: Map<String, Value> = v.variables.iter().filter_map(|x| Some((x.name.clone(), current_value(d, x)?))).collect();
    let name = match p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => n.to_string(),
        None => Variables::free_name(|n| v.data_sets.iter().any(|d| d.name == n), "Data Set "),
    };
    v.data_sets.push(DataSet { name: name.clone(), values: values.clone() });
    let index = v.data_sets.len() - 1;
    v.current = Some(index);
    s.edit("Capture Data Set", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"index": index, "name": name, "values": values}))
}

fn set_data_set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.setDataSet";
    let mut v = vars(&s.doc()?.doc);
    let index = match p.get("set") {
        Some(Value::String(n)) if !v.data_sets.iter().any(|d| d.name == *n) => {
            v.data_sets.push(DataSet { name: n.clone(), ..Default::default() });
            v.data_sets.len() - 1
        }
        None | Some(Value::Null) => {
            let name = Variables::free_name(|n| v.data_sets.iter().any(|d| d.name == n), "Data Set ");
            v.data_sets.push(DataSet { name, ..Default::default() });
            v.data_sets.len() - 1
        }
        set => set_index(&v, set, C)?,
    };
    if let Some(name) = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
        if v.data_sets.iter().enumerate().any(|(i, d)| i != index && d.name == name) {
            return Err(bad(C, format!("there is a data set {name:?} already")));
        }
        v.data_sets[index].name = name.to_string();
    }
    match p.get("values") {
        None | Some(Value::Null) => {}
        Some(Value::Object(m)) => {
            for (k, val) in m {
                if v.variable(k).is_none() {
                    return Err(bad(C, format!("no variable {k:?}")));
                }
                match val {
                    Value::Null => v.data_sets[index].values.remove(k),
                    _ => v.data_sets[index].values.insert(k.clone(), val.clone()),
                };
            }
        }
        Some(_) => return Err(bad(C, "`values` must be an object: {variable: value}")),
    }
    let out = json!({"index": index, "name": v.data_sets[index].name, "values": v.data_sets[index].values});
    s.edit("Data Set", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(out)
}

fn remove_data_set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.removeDataSet";
    let mut v = vars(&s.doc()?.doc);
    let i = set_index(&v, p.get("set"), C)?;
    let gone = v.data_sets.remove(i);
    v.current = match v.current {
        Some(c) if c == i => None,
        Some(c) if c > i => Some(c - 1),
        c => c,
    };
    s.edit("Delete Data Set", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"name": gone.name}))
}

/// `true`/`false` from a data set's visibility value.
fn truthy(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64().unwrap_or(0.0) != 0.0),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" | "visible" | "show" | "on" => Some(true),
            "false" | "no" | "0" | "hidden" | "hide" | "off" | "" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `graph.setData` parameters for a graph value: an object as it is, CSV text, or numbers separated by semicolons
/// (one series, the graph's categories kept when there are as many).
fn graph_params(d: &Document, id: NodeId, v: &Value) -> Option<Value> {
    match v {
        Value::Object(_) => Some(v.clone()),
        Value::String(s) if s.contains('\n') || s.contains(',') => Some(json!({"csv": s})),
        Value::String(s) => {
            let values: Vec<f64> = s.split(';').map(|x| x.trim().parse::<f64>()).collect::<std::result::Result<_, _>>().ok()?;
            let g = d.node(id)?.graph.as_deref()?;
            let categories: Vec<String> =
                if g.categories.len() == values.len() { g.categories.clone() } else { (1..=values.len()).map(|i| i.to_string()).collect() };
            let series = g.series.first().cloned().map_or_else(Vec::new, |s| vec![s]);
            Some(json!({"series": series, "categories": categories, "rows": values.iter().map(|v| vec![*v]).collect::<Vec<_>>()}))
        }
        _ => None,
    }
}

/// Write data set `index` into the bound objects (no transaction: the caller groups it).
fn apply_set(s: &mut Session, index: usize) -> Result<(Vec<String>, Vec<Value>)> {
    let d = s.doc()?.doc.clone();
    let mut v = vars(&d);
    let set = v.data_sets[index].clone();
    let (mut applied, mut skipped) = (vec![], vec![]);
    let mut skip = |name: &str, reason: &str| skipped.push(json!({"name": name, "reason": reason}));
    // the words and visibilities in one edit; images and graphs through their own commands
    let mut direct: Vec<(NodeId, VariableKind, Value)> = vec![];
    let mut later: Vec<(String, Value)> = vec![];
    for var in &v.variables {
        let Some(val) = set.values.get(&var.name) else { continue };
        let Some(id) = var.object.map(NodeId).filter(|id| d.node(*id).is_some()) else {
            skip(&var.name, "not bound to an object");
            continue;
        };
        match var.kind {
            VariableKind::Text | VariableKind::Visibility => direct.push((id, var.kind, val.clone())),
            VariableKind::Image => match val.as_str().filter(|p| !p.trim().is_empty()) {
                Some(path) => later.push(("links.relink".into(), json!({"ids": [id.0], "path": path}))),
                None => {
                    skip(&var.name, "no file");
                    continue;
                }
            },
            VariableKind::Graph => match graph_params(&d, id, val) {
                Some(mut gp) => {
                    gp["id"] = json!(id.0);
                    later.push(("graph.setData".into(), gp));
                }
                None => {
                    skip(&var.name, "graph data must be {series, categories, rows}, CSV text or numbers separated by semicolons");
                    continue;
                }
            },
        }
        applied.push(var.name.clone());
    }
    let mut bad_visibility = vec![];
    v.current = Some(index);
    s.edit("Apply Data Set", |doc, _| {
        for (id, kind, val) in &direct {
            let Some(n) = doc.node_mut(*id) else { continue };
            match kind {
                VariableKind::Text => {
                    if let NodeKind::Text(t) = &mut n.kind {
                        let text = match val {
                            Value::String(s) => s.clone(),
                            Value::Null => String::new(),
                            other => other.to_string(),
                        };
                        let style = t.first_style();
                        t.runs = vec![splinx_doc::TextRun::new(text, style)];
                        refresh_bounds(t);
                    }
                }
                _ => match truthy(val) {
                    Some(b) => n.visible = b,
                    None => bad_visibility.push(*id),
                },
            }
        }
        put(doc, v);
        Ok(())
    })?;
    for (cmd, p) in later {
        if let Err(e) = s.execute(&cmd, &p) {
            skipped.push(json!({"name": cmd, "reason": e.to_string()}));
        }
    }
    for id in bad_visibility {
        skipped.push(json!({"name": id.0, "reason": "visibility must be true or false"}));
    }
    Ok((applied, skipped))
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.apply";
    let v = vars(&s.doc()?.doc);
    let index = set_index(&v, p.get("set"), C)?;
    let name = v.data_sets[index].name.clone();
    let own = s.begin_transaction(&format!("Apply Data Set {name}"));
    let r = apply_set(s, index);
    if own {
        s.end_transaction();
    }
    let (applied, skipped) = r?;
    Ok(json!({"index": index, "name": name, "applied": applied, "skipped": skipped}))
}

fn read_text(p: &Value, cmd: &str) -> Result<(String, Option<String>)> {
    if let Some(t) = p.get("text").and_then(Value::as_str) {
        return Ok((t.to_string(), None));
    }
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(cmd, "give `path` or `text`"))?;
    let text = std::fs::read_to_string(path).map_err(|e| bad(cmd, format!("{path}: {e}")))?;
    Ok((text, Some(path.to_string())))
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.import";
    let (text, path) = read_text(p, C)?;
    let ext = path.as_deref().and_then(|p| std::path::Path::new(p).extension()).map(|e| e.to_string_lossy().to_ascii_lowercase());
    let format = p.get("format").and_then(Value::as_str).map(str::to_ascii_lowercase).or(ext).unwrap_or_else(|| "csv".into());
    let mut v = vars(&s.doc()?.doc);
    if p.get("replace").and_then(Value::as_bool).unwrap_or(false) {
        v.data_sets.clear();
        v.current = None;
    }
    let mut added = vec![];
    let mut add_var = |v: &mut Variables, name: &str, kind: VariableKind, object: Option<u64>| {
        if v.variable(name).is_none() {
            v.variables.push(Variable { name: name.to_string(), kind, object });
            added.push(name.to_string());
        }
    };
    let mut sets = vec![];
    match format.as_str() {
        "xml" => {
            let doc = roxmltree::Document::parse(&text).map_err(|e| bad(C, format!("not XML: {e}")))?;
            for n in doc.root_element().children().filter(|n| n.has_tag_name("variable")) {
                let Some(name) = n.attribute("name") else { continue };
                let kind = n.attribute("type").and_then(VariableKind::parse).unwrap_or_default();
                let object =
                    n.attribute("object").and_then(|o| o.parse::<u64>().ok()).filter(|o| s.doc().is_ok_and(|st| st.doc.node(NodeId(*o)).is_some()));
                add_var(&mut v, name, kind, object);
            }
            for (k, n) in doc.root_element().children().filter(|n| n.has_tag_name("dataset")).enumerate() {
                let mut values = Map::new();
                for val in n.children().filter(|c| c.has_tag_name("value")) {
                    let Some(name) = val.attribute("name") else { continue };
                    let raw = val.text().unwrap_or_default();
                    let kind = v.variable(name).map(|x| x.kind).unwrap_or_default();
                    values.insert(name.to_string(), typed(kind, raw));
                }
                sets.push(DataSet { name: n.attribute("name").map_or_else(|| format!("Data Set {}", k + 1), str::to_string), values });
            }
        }
        "csv" | "tsv" | "txt" => {
            let delimiter = if format == "tsv" || (format == "txt" && text.contains('\t')) { '\t' } else { ',' };
            let rows = parse_csv(&text, delimiter);
            let Some((header, body)) = rows.split_first() else { return Err(bad(C, "the CSV has no header row")) };
            let mut columns = vec![];
            for h in header {
                let h = h.trim();
                let (kind, name) = match h.chars().next() {
                    Some('@') => (Some(VariableKind::Image), &h[1..]),
                    Some('#') => (Some(VariableKind::Visibility), &h[1..]),
                    Some('%') => (Some(VariableKind::Graph), &h[1..]),
                    _ => (None, h),
                };
                let is_name =
                    kind.is_none() && matches!(name.to_ascii_lowercase().as_str(), "dataset" | "data set" | "name" if v.variable(name).is_none());
                if !is_name && !name.is_empty() {
                    let kind = v.variable(name).map(|x| x.kind).or(kind).unwrap_or_default();
                    add_var(&mut v, name, kind, None);
                }
                columns.push((name.to_string(), is_name));
            }
            for (k, row) in body.iter().enumerate() {
                let mut values = Map::new();
                let mut set_name = None;
                for ((name, is_name), cell) in columns.iter().zip(row) {
                    if *is_name {
                        set_name = Some(cell.trim().to_string()).filter(|s| !s.is_empty());
                    } else if !name.is_empty() {
                        let kind = v.variable(name).map(|x| x.kind).unwrap_or_default();
                        values.insert(name.clone(), typed(kind, cell));
                    }
                }
                sets.push(DataSet { name: set_name.unwrap_or_else(|| format!("Data Set {}", k + 1)), values });
            }
        }
        f => return Err(bad(C, format!("unknown format {f:?}: csv, tsv or xml"))),
    }
    // names stay unique: a repeated one gets a number
    for mut set in sets {
        let base = set.name.clone();
        let mut i = 2;
        while v.data_sets.iter().any(|d| d.name == set.name) {
            set.name = format!("{base} {i}");
            i += 1;
        }
        v.data_sets.push(set);
    }
    let count = v.data_sets.len();
    s.edit("Import Data Sets", |d, _| {
        put(d, v);
        Ok(())
    })?;
    Ok(json!({"variables": added, "dataSets": count}))
}

/// A cell's text as a value of `kind`: visibility as true/false where it reads as one, graph data as JSON where it
/// is (else kept as text), everything else as text.
fn typed(kind: VariableKind, raw: &str) -> Value {
    match kind {
        VariableKind::Visibility => truthy(&json!(raw)).map_or_else(|| json!(raw), Value::Bool),
        VariableKind::Graph => serde_json::from_str::<Value>(raw).ok().filter(Value::is_object).unwrap_or_else(|| json!(raw)),
        _ => json!(raw),
    }
}

/// A value as text (a CSV cell, an XML value).
fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.export";
    let v = vars(&s.doc()?.doc);
    let path = p.get("path").and_then(Value::as_str);
    let ext = path.and_then(|p| std::path::Path::new(p).extension()).map(|e| e.to_string_lossy().to_ascii_lowercase());
    let format = p.get("format").and_then(Value::as_str).map(str::to_ascii_lowercase).or(ext).unwrap_or_else(|| "xml".into());
    let text = match format.as_str() {
        "csv" => {
            let prefix = |k: VariableKind| match k {
                VariableKind::Image => "@",
                VariableKind::Visibility => "#",
                VariableKind::Graph => "%",
                VariableKind::Text => "",
            };
            let mut out = String::from("dataset");
            for x in &v.variables {
                out.push(',');
                out.push_str(&csv_field(&format!("{}{}", prefix(x.kind), x.name), ','));
            }
            out.push('\n');
            for set in &v.data_sets {
                out.push_str(&csv_field(&set.name, ','));
                for x in &v.variables {
                    out.push(',');
                    out.push_str(&csv_field(&set.values.get(&x.name).map(cell).unwrap_or_default(), ','));
                }
                out.push('\n');
            }
            out
        }
        "xml" => {
            let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<variables>\n");
            for x in &v.variables {
                let object = x.object.map(|o| format!(" object=\"{o}\"")).unwrap_or_default();
                out.push_str(&format!("  <variable name=\"{}\" type=\"{}\"{object}/>\n", xml_escape(&x.name), x.kind.id()));
            }
            for set in &v.data_sets {
                out.push_str(&format!("  <dataset name=\"{}\">\n", xml_escape(&set.name)));
                for (k, val) in &set.values {
                    out.push_str(&format!("    <value name=\"{}\">{}</value>\n", xml_escape(k), xml_escape(&cell(val))));
                }
                out.push_str("  </dataset>\n");
            }
            out.push_str("</variables>\n");
            out
        }
        f => return Err(bad(C, format!("unknown format {f:?}: csv or xml"))),
    };
    match path {
        Some(path) => {
            std::fs::write(path, &text).map_err(|e| bad(C, format!("{path}: {e}")))?;
            Ok(json!({"path": path}))
        }
        None => Ok(json!({"text": text})),
    }
}

/// A data set's name as a file name: no path separators or characters some systems refuse.
fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "data-set".into() } else { s }
}

fn batch(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "variables.batch";
    let folder = p.get("folder").and_then(Value::as_str).ok_or_else(|| bad(C, "missing `folder`"))?.to_string();
    std::fs::create_dir_all(&folder).map_err(|e| bad(C, format!("{folder}: {e}")))?;
    let v = vars(&s.doc()?.doc);
    if v.data_sets.is_empty() {
        return Err(bad(C, "no data sets: capture or import some first"));
    }
    let indices: Vec<usize> = match p.get("sets").and_then(Value::as_array) {
        Some(list) => list.iter().map(|x| set_index(&v, Some(x), C)).collect::<Result<_>>()?,
        None => (0..v.data_sets.len()).collect(),
    };
    let format = p.get("format").and_then(Value::as_str).unwrap_or("pdf").to_ascii_lowercase();
    let pattern = p.get("name").and_then(Value::as_str).unwrap_or("{set}").to_string();
    let mut options = p.as_object().cloned().unwrap_or_default();
    for k in ["folder", "sets", "name", "format", "path"] {
        options.remove(k);
    }
    // what the document shows now, to put back afterwards
    let d = &s.doc()?.doc;
    let before: Map<String, Value> = v.variables.iter().filter_map(|x| Some((x.name.clone(), current_value(d, x)?))).collect();
    let current = v.current;
    let own = s.begin_transaction("Batch Export Data Sets");
    let mut files = vec![];
    let mut result = Ok(());
    for (k, i) in indices.iter().enumerate() {
        let name = file_stem(&pattern.replace("{set}", &v.data_sets[*i].name).replace("{index}", &(k + 1).to_string()));
        let path = std::path::Path::new(&folder).join(format!("{name}.{format}")).to_string_lossy().to_string();
        let mut ep = options.clone();
        ep.insert("path".into(), json!(path));
        ep.insert("format".into(), json!(format));
        if let Err(e) = apply_set(s, *i).and_then(|_| s.execute("document.export", &Value::Object(ep))) {
            result = Err(e);
            break;
        }
        files.push(path);
    }
    // back to what it showed: the values it had, and the data set that was current
    let restored = (|| -> Result<()> {
        let mut v = vars(&s.doc()?.doc);
        v.data_sets.push(DataSet { name: "\u{0}before".into(), values: before });
        let tmp = v.data_sets.len() - 1;
        s.edit("Batch Export Data Sets", |d, _| {
            put(d, v);
            Ok(())
        })?;
        apply_set(s, tmp)?;
        let mut v = vars(&s.doc()?.doc);
        v.data_sets.pop();
        v.current = current;
        s.edit("Batch Export Data Sets", |d, _| {
            put(d, v);
            Ok(())
        })
    })();
    if own {
        s.end_transaction();
    }
    result?;
    restored?;
    Ok(json!({"files": files}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn doc() -> (Session, u64, u64) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let title = s.execute("text.create", &json!({"x": 20, "y": 40, "text": "Placeholder", "size": 18})).unwrap()["id"].as_u64().unwrap();
        let badge = s.execute("shape.ellipse", &json!({"x": 240, "y": 20, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        (s, title, badge)
    }

    fn text_of(s: &Session, id: u64) -> String {
        match &s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().kind {
            splinx_doc::NodeKind::Text(t) => t.plain_text(),
            _ => panic!(),
        }
    }

    fn visible(s: &Session, id: u64) -> bool {
        s.doc().unwrap().doc.node(splinx_doc::NodeId(id)).unwrap().visible
    }

    #[test]
    fn variables_bind_capture_import_and_apply_in_one_undo_step() {
        let (mut s, title, badge) = doc();
        let r = s.execute("variables.add", &json!({"name": "title", "id": title})).unwrap();
        assert_eq!(r["kind"], "text");
        let r = s.execute("variables.add", &json!({"name": "new", "id": badge})).unwrap();
        assert_eq!(r["kind"], "visibility", "a shape's variable is its visibility");
        assert!(s.execute("variables.add", &json!({"name": "x", "kind": "image", "id": badge})).unwrap_err().to_string().contains("needs a image"));
        let r = s.execute("variables.capture", &json!({})).unwrap();
        assert_eq!(r["values"], json!({"title": "Placeholder", "new": true}));
        // two more from CSV: names from the dataset column, visibility typed, quoted commas kept
        let csv = "dataset,title,#new\nAlpha,\"Growth, 37 °C\",yes\nBeta,Decay,no\n";
        let r = s.execute("variables.import", &json!({"text": csv})).unwrap();
        assert_eq!((r["variables"].as_array().unwrap().len(), r["dataSets"].as_u64()), (0, Some(3)));
        let r = s.execute("variables.apply", &json!({"set": "Beta"})).unwrap();
        assert_eq!(r["applied"], json!(["title", "new"]));
        assert_eq!((text_of(&s, title).as_str(), visible(&s, badge)), ("Decay", false));
        s.execute("variables.apply", &json!({"set": 1})).unwrap();
        assert_eq!((text_of(&s, title).as_str(), visible(&s, badge)), ("Growth, 37 °C", true));
        assert_eq!(s.execute("variables.list", &json!({})).unwrap()["current"], 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!((text_of(&s, title).as_str(), visible(&s, badge)), ("Decay", false), "one undo step per apply");
    }

    #[test]
    fn export_round_trips_through_xml_and_csv() {
        let (mut s, title, _) = doc();
        s.execute("variables.add", &json!({"name": "title", "id": title})).unwrap();
        s.execute("variables.setDataSet", &json!({"set": "A & B", "values": {"title": "x < y"}})).unwrap();
        let xml = s.execute("variables.export", &json!({"format": "xml"})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(xml.contains("<dataset name=\"A &amp; B\">") && xml.contains("x &lt; y"), "{xml}");
        let csv = s.execute("variables.export", &json!({"format": "csv"})).unwrap()["text"].as_str().unwrap().to_string();
        assert_eq!(csv, "dataset,title\nA & B,x < y\n");
        // into a fresh document: the variable comes back bound (XML keeps the object), the data set too
        let (mut t, title2, _) = doc();
        assert_eq!(title2, title);
        let r = t.execute("variables.import", &json!({"text": xml, "format": "xml"})).unwrap();
        assert_eq!(r["variables"], json!(["title"]));
        t.execute("variables.apply", &json!({"set": "A & B"})).unwrap();
        assert_eq!(text_of(&t, title), "x < y");
    }

    #[test]
    fn a_batch_writes_one_file_per_data_set_and_leaves_the_document_as_it_was() {
        let (mut s, title, _) = doc();
        s.execute("variables.add", &json!({"name": "title", "id": title})).unwrap();
        s.execute("variables.import", &json!({"text": "name,title\nfig-a,First\nfig/b,Second\n"})).unwrap();
        let dir = std::env::temp_dir().join(format!("sx-var-batch-{}", std::process::id()));
        // plain text export: the stories, so the words each file shows can be read back
        let r = s.execute("variables.batch", &json!({"folder": dir.to_string_lossy(), "format": "txt"})).unwrap();
        let files: Vec<String> = r["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
        assert_eq!(files.len(), 2);
        assert!(files[1].ends_with("fig_b.txt"), "a slash can't be in a file name: {files:?}");
        let first = std::fs::read_to_string(&files[0]).unwrap();
        assert!(first.contains("First"), "the first file shows the first data set");
        assert!(std::fs::read_to_string(&files[1]).unwrap().contains("Second"));
        assert_eq!(text_of(&s, title), "Placeholder", "the document shows what it showed before");
        assert_eq!(s.execute("variables.list", &json!({})).unwrap()["dataSets"].as_array().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
