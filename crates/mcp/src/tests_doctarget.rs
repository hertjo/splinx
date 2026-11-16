//! Per-request document targeting (`doc`) through MCP tools, headless requests and batches.

use serde_json::{Value, json};

use crate::{Headless, Server, tool_definitions};

fn call(s: &mut Server, id: u64, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}).to_string();
    let v: Value = serde_json::from_str(&s.handle_line(&line).expect("reply")).expect("reply is JSON");
    assert!(v.get("error").is_none(), "{v}");
    v["result"].clone()
}

fn text_of(result: &Value) -> String {
    result["content"].as_array().unwrap().iter().filter(|c| c["type"] == "text").map(|c| c["text"].as_str().unwrap().to_string()).collect()
}

#[test]
fn tools_and_requests_can_target_a_document() {
    let mut s = Server::new(Box::new(Headless::new()));
    let r = call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"name": "wave", "width": 300, "height": 160}}));
    let wave: Value = serde_json::from_str(&text_of(&r)).unwrap();
    let wave = wave["doc"].clone();
    assert!(wave.is_u64(), "{wave}");
    call(&mut s, 2, "run_command", json!({"command": "file.new", "params": {"name": "surface", "width": 200, "height": 100}}));
    // Into "wave" (by id and by name) while "surface" stays active.
    let r = call(&mut s, 3, "draw_shape", json!({"shape": "rectangle", "x": 0, "y": 0, "width": 10, "height": 10, "fill": "#ff0000", "doc": wave}));
    assert_eq!(r["isError"], false, "{r}");
    let r = call(&mut s, 4, "run_command", json!({"command": "shape.ellipse", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "doc": "wave"}));
    assert_eq!(r["isError"], false, "{r}");
    let shot = call(&mut s, 5, "screenshot", json!({"doc": "wave"}));
    assert_eq!(serde_json::from_str::<Value>(&text_of(&shot)).unwrap()["width"], 300, "{shot}");
    let objects = |s: &mut Server, id: u64, args: Value| -> (usize, f64) {
        let d: Value = serde_json::from_str(&text_of(&call(s, id, "inspect_document", args))).unwrap();
        (d["layers"][0]["children"].as_array().map_or(0, Vec::len), d["artboards"][0]["width"].as_f64().unwrap())
    };
    assert_eq!(objects(&mut s, 6, json!({"doc": "wave"})), (2, 300.0));
    assert_eq!(objects(&mut s, 7, json!({})), (0, 200.0), "the active document is untouched and still active");
    // Every document tool advertises `doc`; others refuse it; unknown documents are errors.
    for t in tool_definitions() {
        let takes = t["inputSchema"]["properties"].get("doc").is_some();
        assert_eq!(takes, crate::tools::DOC_TOOLS.contains(&t["name"].as_str().unwrap()), "{}", t["name"]);
    }
    let r = call(&mut s, 8, "inspect_ui", json!({"doc": "wave"}));
    assert_eq!(r["isError"], true, "{r}");
    let r = call(&mut s, 9, "undo", json!({"doc": "nope"}));
    assert!(r["isError"] == true && text_of(&r).contains("no open document called \"nope\""), "{r}");
    assert_eq!(objects(&mut s, 10, json!({"doc": wave})).0, 2);
    // The id as a string, as error messages show it ("(doc 2)"), works in every document tool.
    let id = wave.as_u64().unwrap();
    for (n, doc) in [(11, json!(id.to_string())), (12, json!(format!("doc {id}")))] {
        let r = call(&mut s, n, "draw_shape", json!({"shape": "rectangle", "x": 0, "y": 0, "width": 4, "height": 4, "doc": doc}));
        assert_eq!(r["isError"], false, "{r}");
    }
    assert_eq!(objects(&mut s, 13, json!({"doc": id.to_string()})), (4, 300.0));
    assert_eq!(objects(&mut s, 14, json!({})).0, 0, "the active document is still untouched");
}

#[test]
fn headless_requests_and_batches_take_a_document() {
    use crate::control_lines::reply;
    let mut h = Headless::new();
    for name in ["a", "b"] {
        reply(&mut h, "engine.execute", json!({"command": "file.new", "params": {"name": name, "width": 50, "height": 50}}));
    }
    let rect = json!({"method": "engine.execute", "params": {"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}});
    let r = reply(&mut h, "batch", json!({"doc": "a", "calls": [rect.clone(), rect.clone()]}));
    assert_eq!(r["result"]["completed"], 2, "{r}");
    let r = reply(&mut h, "engine.execute", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}, "doc": "a"}));
    assert_eq!(r["ok"], true, "{r}");
    let count = |h: &Headless, i: usize| h.session.documents()[i].doc.layers[0].children().unwrap().len();
    assert_eq!((count(&h, 0), count(&h, 1)), (3, 0));
    assert_eq!(h.session.active_index(), Some(1));
    let r = reply(&mut h, "ui.render", json!({"doc": "a"}));
    assert_eq!(r["result"]["width"], 50, "{r}");
    assert_eq!(reply(&mut h, "document.inspect", json!({"doc": "zzz"}))["ok"], false);
}
