//! Window › Document › SVG Interactivity: JavaScript event handlers and a `<title>` on objects, and the JavaScript files a
//! document links, all written out by SVG export (`svg.setInteractivity`, `svg.interactivity`, `svg.setScripts`).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use splinx_doc::{NodeId, SVG_EVENTS};

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "svg.setInteractivity",
            "Set SVG Interactivity",
            [],
            None,
            "{events?: {onclick: \"JavaScript\", onmouseover: …} (an empty string or null removes that event; the names: onclick, onmousedown, onmouseup, onmouseover, onmousemove, onmouseout, onfocusin, onfocusout, onactivate, onkeydown, onkeypress, onkeyup, onload, onunload, onabort, onerror, onresize, onscroll, onzoom), title?: the object's SVG <title> (a browser tooltip; \"\" removes it), replace?: bool (false: merge into the events it has; true: these events only), ids?: [..] (default: the selection)} the objects' event handlers and title in SVG output, one undo step → {ids}",
            has_doc,
            set
        ),
        cmd!(
            query "svg.interactivity",
            "SVG Interactivity",
            [],
            None,
            "{id?: an object (default: the first selected)} its SVG event handlers and title, and the document's linked JavaScript files → {id, events: {name: code}, title, scripts: [url], eventNames: [..]}",
            has_doc,
            get
        ),
        cmd!(
            "svg.setScripts",
            "Link JavaScript Files",
            [],
            None,
            "{scripts: [url or path, ..]} the JavaScript files SVG output links (<script xlink:href>), in order; [] removes them all → {scripts}",
            has_doc,
            set_scripts
        ),
    ]
}

/// `events` of `p` checked: event name → code (`None`: remove).
fn events_param(p: &Value, cmd: &str) -> Result<BTreeMap<String, Option<String>>> {
    let mut out = BTreeMap::new();
    let Some(m) = p.get("events") else { return Ok(out) };
    let Some(m) = m.as_object() else { return Err(bad(cmd, "`events` must be an object: {onclick: \"…\"}")) };
    for (k, v) in m {
        let name = k.to_ascii_lowercase();
        let name = if name.starts_with("on") { name } else { format!("on{name}") };
        if !SVG_EVENTS.contains(&name.as_str()) {
            return Err(bad(cmd, format!("no SVG event {k:?}; one of {}", SVG_EVENTS.join(", "))));
        }
        let code = match v {
            Value::Null => None,
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) => Some(s.clone()),
            _ => return Err(bad(cmd, format!("`{k}`: the JavaScript must be a string"))),
        };
        out.insert(name, code);
    }
    Ok(out)
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svg.setInteractivity";
    let events = events_param(p, C)?;
    let title = match p.get("title") {
        None => None,
        Some(Value::Null) => Some(String::new()),
        Some(Value::String(t)) => Some(t.clone()),
        Some(_) => return Err(bad(C, "`title` must be a string")),
    };
    let replace = p.get("replace").and_then(Value::as_bool).unwrap_or(false);
    if events.is_empty() && title.is_none() && !replace {
        return Err(bad(C, "nothing to set: give `events` or `title`"));
    }
    let ids = appearance_targets(s, p)?;
    if ids.is_empty() {
        return Err(bad(C, "select objects or give ids"));
    }
    s.edit("SVG Interactivity", |d, _| {
        for id in &ids {
            let Some(n) = d.node_mut(*id) else { continue };
            n.edit_attrs(|a| {
                if replace {
                    a.events.clear();
                }
                for (k, v) in &events {
                    match v {
                        Some(code) => a.events.insert(k.clone(), code.clone()),
                        None => a.events.remove(k),
                    };
                }
                if let Some(t) = &title {
                    a.svg_title = t.clone();
                }
            });
        }
        Ok(())
    })?;
    Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

fn get(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let id = p.get("id").and_then(Value::as_u64).map(NodeId).or_else(|| st.selection.objects.first().copied());
    let a = id.and_then(|id| st.doc.node(id)).and_then(|n| n.attrs.as_deref());
    Ok(json!({
        "id": id.map(|i| i.0),
        "events": a.map(|a| json!(a.events)).unwrap_or_else(|| json!({})),
        "title": a.map_or("", |a| a.svg_title.as_str()),
        "scripts": st.doc.svg_scripts,
        "eventNames": SVG_EVENTS,
    }))
}

fn set_scripts(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svg.setScripts";
    let list = p.get("scripts").and_then(Value::as_array).ok_or_else(|| bad(C, "missing `scripts`: [url, …]"))?;
    let mut scripts = vec![];
    for v in list {
        let s = v.as_str().ok_or_else(|| bad(C, "each script is a URL or path string"))?.trim();
        if !s.is_empty() && !scripts.iter().any(|x: &String| x == s) {
            scripts.push(s.to_string());
        }
    }
    let out = scripts.clone();
    s.edit("JavaScript Files", |d, _| {
        d.svg_scripts = scripts;
        Ok(())
    })?;
    Ok(json!({"scripts": out}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn svg(s: &mut Session) -> String {
        let r = s.execute("document.export", &json!({"format": "svg"})).unwrap();
        String::from_utf8(splinx_format::base64_decode(r["dataBase64"].as_str().unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn events_and_a_title_reach_the_svg_and_scripts_are_linked() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 60, "height": 40})).unwrap();
        s.execute("svg.setInteractivity", &json!({"events": {"onclick": "show('a & b')", "mouseover": "hi()"}, "title": "Sample <A>"})).unwrap();
        s.execute("svg.setScripts", &json!({"scripts": ["figure.js", "figure.js", " "]})).unwrap();
        let info = s.execute("svg.interactivity", &json!({})).unwrap();
        assert_eq!(info["events"], json!({"onclick": "show('a & b')", "onmouseover": "hi()"}));
        assert_eq!((info["title"].as_str(), &info["scripts"]), (Some("Sample <A>"), &json!(["figure.js"])));
        let out = svg(&mut s);
        assert!(
            out.contains("<g onclick=\"show(&apos;a &amp; b&apos;)\" onmouseover=\"hi()\">")
                || out.contains("<g onclick=\"show('a &amp; b')\" onmouseover=\"hi()\">"),
            "{out}"
        );
        assert!(out.contains("<title>Sample &lt;A&gt;</title>"), "{out}");
        assert!(out.contains("<script type=\"text/ecmascript\" xlink:href=\"figure.js\"/>"), "{out}");
        // an empty string removes one event; replace keeps only those given
        s.execute("svg.setInteractivity", &json!({"events": {"onclick": ""}})).unwrap();
        assert_eq!(s.execute("svg.interactivity", &json!({})).unwrap()["events"], json!({"onmouseover": "hi()"}));
        s.execute("svg.setInteractivity", &json!({"events": {"onmouseout": "bye()"}, "replace": true})).unwrap();
        assert_eq!(s.execute("svg.interactivity", &json!({})).unwrap()["events"], json!({"onmouseout": "bye()"}));
        // undo, one step each
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("svg.interactivity", &json!({})).unwrap()["events"], json!({"onmouseover": "hi()"}));
        assert!(s.execute("svg.setInteractivity", &json!({"events": {"onexplode": "x"}})).unwrap_err().to_string().contains("no SVG event"));
    }

    #[test]
    fn without_interactivity_the_svg_has_no_wrapper() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 60, "height": 40})).unwrap();
        s.execute("svg.setInteractivity", &json!({"title": "x"})).unwrap();
        s.execute("svg.setInteractivity", &json!({"title": ""})).unwrap();
        let out = svg(&mut s);
        assert!(!out.contains("<title>x") && !out.contains("onclick"), "{out}");
        let n = s.execute("svg.interactivity", &json!({})).unwrap();
        assert_eq!(n["events"], json!({}));
    }
}
