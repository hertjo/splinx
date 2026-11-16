//! Per-request document targeting: a control, MCP or headless request may name the document it
//! acts on (`doc`), so scripts drawing into different documents don't have to take turns at the
//! active one.
//!
//! A target is a document's id (its [`DocState::uid`], `doc` in `document.list`, `file.new` and
//! `document.open` results) or a string: the document's name (`file.new`'s `name`), its tab title,
//! its path or its file name, tried in that order, then an id written as a string (`"2"` or
//! `"doc 2"`, as error messages show it). The request runs as if its document were active
//! ([`Session::enter_document`]); afterwards the document that was active before is again
//! ([`Session::leave_document`]), unless the request itself opened, activated or closed documents
//! in a way that left another one active. Switching resets the tool as a tab switch does.
//! Without a target nothing changes: requests act on the active document.

use serde_json::Value;

use crate::{DocState, EngineError, Result, Session};

/// Where a targeted request came from and went: restored by [`Session::leave_document`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entered {
    /// The document that was active before ([`DocState::uid`]), if any.
    prev: Option<u64>,
    /// The targeted document.
    target: u64,
}

/// Take the `doc` target out of a request's params (an object), leaving the rest for the method.
/// `null` or no `doc` → no target.
pub fn take_target(params: &mut Value) -> Option<Value> {
    params.as_object_mut().and_then(|o| o.remove("doc")).filter(|v| !v.is_null())
}

/// A `batch`'s `doc`: the target of each call in it that names none of its own.
pub fn inherit_target(params: &mut Value, doc: Option<&Value>) {
    if let (Some(doc), Some(o)) = (doc, params.as_object_mut()) {
        o.entry("doc").or_insert_with(|| doc.clone());
    }
}

fn describe(d: &DocState) -> String {
    format!("\"{}\" (doc {})", d.title(), d.uid)
}

impl Session {
    /// The index of the open document `target` names (see the module docs).
    pub fn find_document(&self, target: &Value) -> Result<usize> {
        let docs = self.documents();
        let open = || {
            if docs.is_empty() {
                "no document is open".to_string()
            } else {
                format!("open: {}", docs.iter().map(describe).collect::<Vec<_>>().join(", "))
            }
        };
        match target {
            Value::Number(n) => {
                let uid = n.as_u64().ok_or_else(|| EngineError::Other(format!("`doc` {n} is not a document id ({})", open())))?;
                docs.iter().position(|d| d.uid == uid).ok_or_else(|| EngineError::Other(format!("no open document with id {uid} ({})", open())))
            }
            Value::String(name) => {
                let file_name =
                    |d: &DocState| d.path.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|f| f.to_string_lossy().into_owned());
                let tiers: [&dyn Fn(&DocState) -> bool; 4] =
                    [&|d| d.doc.title == *name, &|d| d.title() == *name, &|d| d.path.as_deref() == Some(name.as_str()), &|d| {
                        file_name(d).as_deref() == Some(name.as_str())
                    }];
                for tier in tiers {
                    let hits: Vec<usize> = docs.iter().enumerate().filter(|(_, d)| tier(d)).map(|(i, _)| i).collect();
                    match hits.as_slice() {
                        [] => continue,
                        [i] => return Ok(*i),
                        many => {
                            let names: Vec<String> = many.iter().filter_map(|&i| docs.get(i)).map(describe).collect();
                            return Err(EngineError::Other(format!(
                                "{} open documents are called \"{name}\": name one by its id ({})",
                                many.len(),
                                names.join(", ")
                            )));
                        }
                    }
                }
                // No document by that name: an id given as a string (`"2"`, or `"doc 2"` as errors show it).
                let id = name.trim();
                if let Ok(uid) = id.strip_prefix("doc").map_or(id, str::trim_start).parse::<u64>() {
                    return self.find_document(&Value::from(uid));
                }
                Err(EngineError::Other(format!("no open document called \"{name}\" ({})", open())))
            }
            other => Err(EngineError::Other(format!("`doc` must be a document id or name, not {other}"))),
        }
    }

    /// Make the document `target` names active for one request → what [`Session::leave_document`]
    /// needs to make the previous one active again.
    pub fn enter_document(&mut self, target: &Value) -> Result<Entered> {
        let i = self.find_document(target)?;
        let prev = self.active().map(|d| d.uid);
        let uid = self.documents().get(i).map(|d| d.uid).ok_or(EngineError::NoDocument)?;
        self.set_active(i);
        Ok(Entered { prev, target: uid })
    }

    /// The targeted request is done: the document active before it is active again, if it is still
    /// open and the request left the target active (or closed it). A request that made another
    /// document active (`file.new`, `document.open`, `document.activate`) keeps that one.
    pub fn leave_document(&mut self, entered: Entered) {
        let Some(prev) = entered.prev else { return };
        let now = self.active().map(|d| d.uid);
        let target_open = self.documents().iter().any(|d| d.uid == entered.target);
        if now != Some(entered.target) && target_open {
            return;
        }
        if let Some(i) = self.documents().iter().position(|d| d.uid == prev) {
            self.set_active(i);
        }
    }

    /// Run `f` with the document `target` names active (no target: the active document), then
    /// make the previously active document active again ([`Session::leave_document`]).
    pub fn in_document<T>(&mut self, target: Option<&Value>, f: impl FnOnce(&mut Self) -> T) -> Result<T> {
        let Some(target) = target else { return Ok(f(self)) };
        let entered = self.enter_document(target)?;
        let r = f(self);
        self.leave_document(entered);
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{inherit_target, take_target};
    use crate::Session;

    fn objects(s: &Session, i: usize) -> usize {
        s.documents()[i].doc.layers[0].children().map_or(0, |c| c.len())
    }

    fn two_docs() -> (Session, u64, u64) {
        let mut s = Session::new();
        let a = s.execute("file.new", &json!({"name": "wave", "width": 300, "height": 160})).unwrap()["doc"].as_u64().unwrap();
        let b = s.execute("file.new", &json!({"name": "surface", "width": 200, "height": 100})).unwrap()["doc"].as_u64().unwrap();
        (s, a, b)
    }

    fn rect(s: &mut Session, target: Option<&Value>) {
        s.in_document(target, |s| s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5}))).unwrap().unwrap();
    }

    #[test]
    fn a_target_draws_into_its_document_and_leaves_the_active_one_active() {
        let (mut s, a, b) = two_docs();
        assert_ne!(a, b);
        assert_eq!(s.active_index(), Some(1));
        rect(&mut s, Some(&json!(a)));
        rect(&mut s, Some(&json!("wave")));
        rect(&mut s, Some(&json!("surface")));
        // No target: the active document, as always.
        rect(&mut s, None);
        assert_eq!((objects(&s, 0), objects(&s, 1)), (2, 2));
        assert_eq!(s.active_index(), Some(1), "the active document stays active");
        // document.list names every document's id.
        let list = s.execute("document.list", &json!({})).unwrap();
        assert_eq!((list[0]["doc"].as_u64(), list[1]["doc"].as_u64()), (Some(a), Some(b)));
    }

    #[test]
    fn names_titles_paths_and_file_names_find_a_document() {
        let dir = splinx_testkit::temp_dir("doc-target");
        let path = dir.join("figure.splinx").to_string_lossy().to_string();
        let (mut s, a, _) = two_docs();
        s.in_document(Some(&json!(a)), |s| s.execute("document.save", &json!({"path": path}))).unwrap().unwrap();
        assert_eq!(s.find_document(&json!("wave")).unwrap(), 0, "its name");
        assert_eq!(s.find_document(&json!("figure.splinx")).unwrap(), 0, "its tab title / file name");
        assert_eq!(s.find_document(&json!(path)).unwrap(), 0, "its path");
        assert_eq!(s.find_document(&json!("surface")).unwrap(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_ambiguous_and_malformed_targets_are_errors() {
        let (mut s, _, _) = two_docs();
        let e = s.find_document(&json!("nope")).unwrap_err().to_string();
        assert!(e.contains("no open document called \"nope\"") && e.contains("\"wave\""), "{e}");
        assert!(s.find_document(&json!(999_999)).unwrap_err().to_string().contains("no open document with id"));
        for bad in [json!(-1), json!(1.5), json!(true), json!([1]), json!({})] {
            assert!(s.find_document(&bad).is_err(), "{bad}");
        }
        s.execute("file.new", &json!({"name": "wave", "width": 50, "height": 50})).unwrap();
        let e = s.find_document(&json!("wave")).unwrap_err().to_string();
        assert!(e.contains("2 open documents are called \"wave\""), "{e}");
        // A failed target runs nothing and leaves the active document as it was.
        let before = s.active_index();
        assert!(s.in_document(Some(&json!("nope")), |s| s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 5, "height": 5}))).is_err());
        assert_eq!(s.active_index(), before);
        assert_eq!(objects(&s, 2), 0);
        assert!(Session::new().find_document(&json!("x")).unwrap_err().to_string().contains("no document is open"));
    }

    #[test]
    fn a_request_that_switches_documents_itself_keeps_its_switch() {
        let (mut s, a, b) = two_docs();
        // Closing the target: the previously active document is active again.
        let c = s.execute("file.new", &json!({"name": "scratch", "width": 50, "height": 50})).unwrap()["doc"].as_u64().unwrap();
        s.execute("document.activate", &json!({"index": 1})).unwrap();
        s.in_document(Some(&json!(c)), |s| s.execute("file.close", &json!({}))).unwrap().unwrap();
        assert_eq!(s.active().map(|d| d.uid), Some(b));
        // Opening a document from a targeted request: the new one is active.
        let r = s.in_document(Some(&json!(a)), |s| s.execute("file.new", &json!({"name": "new"}))).unwrap().unwrap();
        assert_eq!(s.active().map(|d| d.uid), r["doc"].as_u64());
        // Activating another document from a targeted request keeps it.
        s.in_document(Some(&json!(a)), |s| s.execute("document.activate", &json!({"index": 1}))).unwrap().unwrap();
        assert_eq!(s.active().map(|d| d.uid), Some(b));
    }

    /// An id written as a string, as error messages show it ("(doc 2)"), names that document; a
    /// document called "2" still wins over the one with id 2.
    #[test]
    fn ids_given_as_strings_name_documents() {
        let (mut s, a, b) = two_docs();
        for t in [json!(a.to_string()), json!(format!(" {a} ")), json!(format!("doc {a}")), json!(format!("doc{a}"))] {
            assert_eq!(s.find_document(&t).unwrap(), 0, "{t}");
        }
        assert_eq!(s.find_document(&json!(b.to_string())).unwrap(), 1);
        rect(&mut s, Some(&json!(a.to_string())));
        assert_eq!((objects(&s, 0), objects(&s, 1)), (1, 0));
        let e = s.find_document(&json!("999999")).unwrap_err().to_string();
        assert!(e.contains("no open document with id 999999") && e.contains(&format!("(doc {a})")), "{e}");
        assert!(s.find_document(&json!("doc x")).unwrap_err().to_string().contains("no open document called \"doc x\""));
        let named = s.execute("file.new", &json!({"name": b.to_string()})).unwrap()["doc"].as_u64().unwrap();
        assert_eq!(s.documents()[s.find_document(&json!(b.to_string())).unwrap()].uid, named);
    }

    #[test]
    fn take_target_strips_doc_from_params() {
        let mut p = json!({"doc": "wave", "path": "/tmp/x.svg"});
        assert_eq!(take_target(&mut p), Some(json!("wave")));
        assert_eq!(p, json!({"path": "/tmp/x.svg"}));
        assert_eq!(take_target(&mut json!({"doc": null})), None);
        assert_eq!(take_target(&mut json!({})), None);
        assert_eq!(take_target(&mut json!([1])), None);
        let mut p = json!({"x": 1});
        inherit_target(&mut p, Some(&json!("wave")));
        assert_eq!(p, json!({"x": 1, "doc": "wave"}));
        let mut p = json!({"doc": 7});
        inherit_target(&mut p, Some(&json!("wave")));
        assert_eq!(p, json!({"doc": 7}), "a call's own target wins");
    }
}
