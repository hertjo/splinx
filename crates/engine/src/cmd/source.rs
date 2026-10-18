//! Where scripts drew objects: a create request may carry `source: {line, lines?, file?}` (the
//! script line that made the object and the lines that called it), which the object keeps as
//! runtime metadata ([`splinx_doc::Node::source`], never saved or exported). The Script panel uses
//! it to go from a shape to its line and from a line to its shapes.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{NodeId, Source, SourceTag, provenance};

use super::*;

/// Lines kept of a call chain.
pub const MAX_CHAIN: usize = 16;
/// Sources kept for sharing (one object per call site and chain).
const MAX_INTERNED: usize = 20_000;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "document.sourceOf",
            "Source of Object",
            [],
            None,
            "{id} → {id, line, lines, file, run} where a script drew the object (its own source, else that of the first object inside it with one, else that of the closest container around it with one), or null. Sources come with create requests (`source` next to `command` and `params`) and are never saved",
            has_doc,
            source_of
        ),
        cmd!(
            query "document.objectsOf",
            "Objects of Source Line",
            [],
            None,
            "{line, run?, file?} → {ids, count} the objects whose source has `line` in its call chain (it drew them or called the code that did), outermost first; `run` limits them to one run of the Script panel, `file` to a module the script imports (default: the script itself)",
            has_doc,
            objects_of
        ),
        cmd!(
            query "document.sourceLines",
            "Source Line Counts",
            [],
            None,
            "{run?, file?} → {lines: [[line, objects]…]} how many objects each script line drew (an object counts for every line of its call chain)",
            has_doc,
            source_lines
        ),
    ]
}

fn run_param(p: &Value) -> Option<u64> {
    p.get("run").and_then(Value::as_u64)
}

fn source_json(id: NodeId, s: &Source) -> Value {
    json!({"id": id.0, "line": s.line(), "lines": s.lines, "file": s.file, "run": s.run})
}

fn source_of(s: &mut Session, p: &Value) -> Result<Value> {
    let id = id_param(p, "id").ok_or_else(|| bad("document.sourceOf", "missing id"))?;
    let d = &s.doc()?.doc;
    d.node(id).ok_or(EngineError::NoNode(id))?;
    Ok(provenance::source_of(d, id).map_or(Value::Null, |src| source_json(id, src)))
}

fn objects_of(s: &mut Session, p: &Value) -> Result<Value> {
    let line = p
        .get("line")
        .and_then(Value::as_u64)
        .filter(|l| *l >= 1)
        .ok_or_else(|| bad("document.objectsOf", "line must be a line number (1 or more)"))?;
    let line = u32::try_from(line).map_err(|_| bad("document.objectsOf", "line too large"))?;
    let ids = provenance::objects_of(&s.doc()?.doc.layers, line, run_param(p), str_param(p, "file"));
    Ok(json!({"count": ids.len(), "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

fn source_lines(s: &mut Session, p: &Value) -> Result<Value> {
    let counts = provenance::line_counts(&s.doc()?.doc.layers, run_param(p), str_param(p, "file"));
    Ok(json!({"lines": counts.into_iter().map(|(l, n)| json!([l, n])).collect::<Vec<_>>()}))
}

/// Read a request's `source` (`{line, lines?, file?}`): untrusted, so checked and capped.
pub fn parse_source(v: &Value, run: u64) -> std::result::Result<Source, String> {
    let o = v.as_object().ok_or("source must be an object {line, lines?, file?}")?;
    let num = |x: &Value| x.as_u64().filter(|n| (1..=u64::from(u32::MAX)).contains(n)).and_then(|n| u32::try_from(n).ok());
    let line = o.get("line").and_then(num).ok_or("source.line must be a line number (1 or more)")?;
    let mut lines = match o.get("lines") {
        None | Some(Value::Null) => vec![line],
        Some(Value::Array(a)) => {
            a.iter().take(MAX_CHAIN).map(|x| num(x).ok_or("source.lines must hold line numbers")).collect::<std::result::Result<Vec<_>, _>>()?
        }
        Some(_) => return Err("source.lines must be an array of line numbers".into()),
    };
    if lines.first() != Some(&line) {
        lines.insert(0, line);
        lines.truncate(MAX_CHAIN);
    }
    let file = match o.get("file") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) if f.len() <= 4096 => Some(f.clone()),
        Some(_) => return Err("source.file must be a path (at most 4096 bytes)".into()),
    };
    Ok(Source { run, file, lines })
}

/// Sources shared between the objects one call site draws ([`Session::execute_sourced`]).
#[derive(Default)]
pub struct Interned(HashMap<Source, Arc<Source>>);

impl Interned {
    fn get(&mut self, s: Source) -> Arc<Source> {
        if let Some(a) = self.0.get(&s) {
            return a.clone();
        }
        if self.0.len() >= MAX_INTERNED {
            self.0.clear();
        }
        let a = Arc::new(s.clone());
        self.0.insert(s, a.clone());
        a
    }
}

impl Session {
    /// [`Session::execute`] for a request that says where a script made it: `source` (see
    /// [`parse_source`]; checked before the command runs) goes on the objects the command creates
    /// (its result's `id`, and each of `ids`), with `run` the Script panel's run (0 elsewhere).
    pub fn execute_sourced(&mut self, id: &str, params: &Value, source: Option<&Value>, run: u64) -> Result<Value> {
        let src = match source.filter(|v| !v.is_null()) {
            Some(v) => Some(parse_source(v, run).map_err(|e| bad(id, e))?),
            None => None,
        };
        let r = self.execute(id, params)?;
        if let Some(src) = src {
            self.tag_created(&r, src);
        }
        Ok(r)
    }

    /// Give the objects a create command reported (`id`, `ids`) the source `src`.
    pub fn tag_created(&mut self, created: &Value, src: Source) {
        let mut ids: Vec<u64> = created.get("id").and_then(Value::as_u64).into_iter().collect();
        if let Some(a) = created.get("ids").and_then(Value::as_array) {
            ids.extend(a.iter().filter_map(Value::as_u64));
        }
        if ids.is_empty() {
            return;
        }
        let src = self.sources.get(src);
        let Ok(st) = self.doc_mut() else { return };
        for id in ids {
            // Runtime metadata: no undo step, no new revision (nothing is drawn differently).
            if let Some(n) = Arc::make_mut(&mut st.doc).node_mut_recent(NodeId(id)) {
                n.source = SourceTag(Some(src.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_are_checked() {
        let s = parse_source(&json!({"line": 4, "lines": [4, 9, 12]}), 3).unwrap();
        assert_eq!((s.run, s.line(), s.lines.clone(), s.file.clone()), (3, 4, vec![4, 9, 12], None));
        assert_eq!(parse_source(&json!({"line": 7, "lines": [9]}), 0).unwrap().lines, vec![7, 9]);
        assert_eq!(parse_source(&json!({"line": 2, "file": "m.py"}), 0).unwrap().file.as_deref(), Some("m.py"));
        let long: Vec<u32> = (1..100).collect();
        assert_eq!(parse_source(&json!({"line": 1, "lines": long}), 0).unwrap().lines.len(), MAX_CHAIN);
        for bad in [
            json!(3),
            json!({}),
            json!({"line": 0}),
            json!({"line": -1}),
            json!({"line": "4"}),
            json!({"line": 1, "lines": "x"}),
            json!({"line": 1, "lines": [0]}),
            json!({"line": 1, "file": 5}),
        ] {
            assert!(parse_source(&bad, 0).is_err(), "{bad}");
        }
    }

    #[test]
    fn created_objects_keep_their_source_without_an_undo_step() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let undo = s.doc().unwrap().history.undo.len();
        let a = s
            .execute_sourced(
                "shape.rectangle",
                &json!({"x": 0, "y": 0, "width": 10, "height": 10, "appearance": {"fill": "#ff0000"}}),
                Some(&json!({"line": 12, "lines": [12, 30]})),
                2,
            )
            .unwrap();
        let b = s.execute_sourced("path.create", &json!({"d": "M0 0 L10 10"}), Some(&json!({"line": 12, "lines": [12, 30]})), 2).unwrap();
        let c = s.execute("shape.ellipse", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 3, "one undo step per object");
        let of = s.execute("document.sourceOf", &json!({"id": a["id"]})).unwrap();
        assert_eq!((of["line"].as_u64(), of["lines"].clone(), of["run"].as_u64()), (Some(12), json!([12, 30]), Some(2)));
        assert_eq!(s.execute("document.sourceOf", &json!({"id": c["id"]})).unwrap(), Value::Null);
        let d = &s.doc().unwrap().doc;
        let (na, nb) = (d.node(NodeId(a["id"].as_u64().unwrap())).unwrap(), d.node(NodeId(b["id"].as_u64().unwrap())).unwrap());
        assert!(Arc::ptr_eq(na.source.0.as_ref().unwrap(), nb.source.0.as_ref().unwrap()), "one call site, one shared source");
        let of = s.execute("document.objectsOf", &json!({"line": 30, "run": 2})).unwrap();
        assert_eq!(of["ids"], json!([a["id"], b["id"]]));
        assert_eq!(s.execute("document.objectsOf", &json!({"line": 30, "run": 1})).unwrap()["count"], 0);
        assert_eq!(s.execute("document.sourceLines", &json!({})).unwrap()["lines"], json!([[12, 2], [30, 2]]));
        // A group of drawn shapes: the first one's line.
        s.execute("select.set", &json!({"ids": [a["id"], b["id"]]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap();
        assert_eq!(s.execute("document.sourceOf", &json!({"id": g["id"]})).unwrap()["line"], 12);
        // A bad source is refused before anything is created.
        let undo = s.doc().unwrap().history.undo.len();
        assert!(s.execute_sourced("path.create", &json!({"d": "M0 0 L1 1"}), Some(&json!({"line": "x"})), 0).is_err());
        assert_eq!(s.doc().unwrap().history.undo.len(), undo);
    }

    #[test]
    fn sources_are_not_saved() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        s.execute_sourced(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 10, "height": 10}),
            Some(&json!({"line": 5, "file": "/tmp/secret_path.py"})),
            1,
        )
        .unwrap();
        let json = s.execute("document.json", &json!({})).unwrap().to_string();
        assert!(!json.contains("secret_path"));
        let saved = splinx_format::save(&s.doc().unwrap().doc, true);
        assert!(!String::from_utf8_lossy(&saved).contains("secret_path"));
    }
}
