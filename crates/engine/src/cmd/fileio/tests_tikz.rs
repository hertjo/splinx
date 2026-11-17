//! TikZ export (`file.exportTikz`, `document.export {format: tikz}`): the code it writes, its
//! options, and the round trip through File › Import TikZ when LaTeX (tectonic) is installed.

use serde_json::{Value, json};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn tikz(s: &mut Session, p: Value) -> String {
    s.execute("file.exportTikz", &p).unwrap()["text"].as_str().unwrap().to_string()
}

/// The picture's body lines, trimmed.
fn body(code: &str) -> Vec<String> {
    let start = code.find("\\begin{tikzpicture}").unwrap();
    code[start..].lines().skip(1).take_while(|l| !l.starts_with("\\end{tikzpicture}")).map(|l| l.trim().to_string()).collect()
}

fn has(code: &str, line: &str) -> bool {
    body(code).iter().any(|l| l == line)
}

fn rect(s: &mut Session, [x, y, w, h]: [f64; 4], fill: &str, stroke: Option<&str>) -> u64 {
    let id = s.execute("shape.rectangle", &json!({"x": x, "y": y, "width": w, "height": h})).unwrap()["id"].as_u64().unwrap();
    s.execute("paint.setFill", &json!({"color": fill})).unwrap();
    match stroke {
        Some(c) => s.execute("paint.setStroke", &json!({"color": c})).unwrap(),
        None => s.execute("paint.setStroke", &json!({"none": true})).unwrap(),
    };
    id
}

#[test]
fn a_standalone_document_in_centimetres_with_y_up() {
    let mut s = session();
    rect(&mut s, [28.3465, 28.3465, 56.693, 28.3465], "#ff0000", None);
    // Beside the artboard: left out.
    rect(&mut s, [500.0, 20.0, 40.0, 40.0], "#0000ff", None);
    let code = tikz(&mut s, json!({}));
    assert!(!code.contains("blue"), "{code}");
    assert!(code.starts_with("% Untitled-1, artboard \"Artboard 1\": exported from Splinx.\n% 1 unit = 1 cm"), "{code}");
    assert!(code.contains("\\documentclass[tikz, border=0pt]{standalone}\n") && code.ends_with("\\end{tikzpicture}\n\\end{document}\n"), "{code}");
    // The artboard is the bounding box; y is measured up from its bottom edge (300 pt = 10.58 cm).
    assert!(has(&code, "\\useasboundingbox (0,0) rectangle (14.11,10.58);"), "{code}");
    assert!(has(&code, "\\fill[red] (1,8.58) rectangle (3,9.58);"), "{code}");
    assert!(has(&code, "% Layer 1"), "{code}");
}

#[test]
fn colours_take_swatch_names_or_hue_names() {
    let mut s = session();
    s.execute("swatch.new", &json!({"name": "Deep Accent", "color": "#7c8cff", "global": true})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
    s.execute("paint.setFill", &json!({"swatch": "Deep Accent"})).unwrap();
    s.execute("paint.setStroke", &json!({"color": "#16143c"})).unwrap();
    rect(&mut s, [100.0, 10.0, 50.0, 50.0], "#16143c", None);
    rect(&mut s, [200.0, 10.0, 50.0, 50.0], "#e8590c", None);
    let code = tikz(&mut s, json!({"units": "pt"}));
    assert!(code.contains("\\definecolor{DeepAccent}{HTML}{7C8CFF}\n"), "{code}");
    assert!(code.contains("\\definecolor{blue1}{HTML}{16143C}\n"), "the same colour is defined once: {code}");
    assert!(code.contains("\\definecolor{orange1}{HTML}{E8590C}\n"), "{code}");
    assert_eq!(code.matches("\\definecolor").count(), 3, "{code}");
    assert!(has(&code, "\\filldraw[fill=DeepAccent, draw=blue1, line width=1bp] (10,240) rectangle (60,290);"), "{code}");
    assert!(has(&code, "\\fill[blue1] (100,240) rectangle (150,290);"), "{code}");
    // pt: the document's points, as bp.
    assert!(code.contains("\\begin{tikzpicture}[x=1bp, y=1bp]\n"), "{code}");
}

#[test]
fn curves_arrows_dashes_caps_and_opacity() {
    let mut s = session();
    let anchors = json!([{"x": 0, "y": 300}, {"x": 100, "y": 200, "in": [50, 200], "out": [150, 200]}, {"x": 200, "y": 300}]);
    s.execute("path.create", &json!({"anchors": anchors})).unwrap();
    s.execute("paint.setFill", &json!({"none": true})).unwrap();
    s.execute("paint.setStroke", &json!({"color": "#0000ff"})).unwrap();
    s.execute("stroke.set", &json!({"weight": 2, "cap": "round", "join": "round", "dash": [4, 2], "endArrow": "Arrow"})).unwrap();
    let code = tikz(&mut s, json!({"units": "pt"}));
    let line = body(&code).into_iter().find(|l| l.starts_with("\\draw")).unwrap();
    assert!(line.starts_with("\\draw[-{Latex}, blue, line width=2bp, line cap=round, line join=round, dash pattern=on 4bp off 2bp"), "{line}");
    assert!(line.ends_with("] (0,0) .. controls (0,0) and (50,100) .. (100,100) .. controls (150,100) and (200,0) .. (200,0);"), "{line}");
    assert!(code.contains("\\usetikzlibrary{arrows.meta}\n"), "{code}");
}

#[test]
fn compound_paths_fill_even_odd_and_circles_stay_circles() {
    let mut s = session();
    rect(&mut s, [0.0, 0.0, 100.0, 100.0], "#00ff00", None);
    s.execute("shape.rectangle", &json!({"x": 25, "y": 25, "width": 50, "height": 50})).unwrap();
    s.execute("select.all", &json!({})).unwrap();
    s.execute("object.compoundPath.make", &json!({})).unwrap();
    s.execute("path.setFillRule", &json!({"rule": "evenOdd"})).unwrap();
    s.execute("shape.ellipse", &json!({"x": 200, "y": 100, "width": 50, "height": 50})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#ffff00"})).unwrap();
    s.execute("paint.setStroke", &json!({"none": true})).unwrap();
    s.execute("shape.ellipse", &json!({"x": 300, "y": 100, "width": 60, "height": 20})).unwrap();
    let code = tikz(&mut s, json!({"units": "pt"}));
    let compound = body(&code).into_iter().find(|l| l.contains("even odd rule")).unwrap_or_else(|| panic!("{code}"));
    assert!(compound.starts_with("\\fill[green, even odd rule] (0,300) -- "), "{compound}");
    assert_eq!(compound.matches("cycle").count(), 2, "{compound}");
    assert!(has(&code, "\\fill[yellow] (225,175) circle[radius=25];"), "{code}");
    assert!(has(&code, "\\fill[yellow] (330,190) ellipse[x radius=30, y radius=10];"), "{code}");
}

#[test]
fn groups_are_scopes_and_text_and_equations_are_nodes() {
    let mut s = session();
    rect(&mut s, [10.0, 10.0, 20.0, 20.0], "#000000", None);
    rect(&mut s, [40.0, 10.0, 20.0, 20.0], "#000000", None);
    s.execute("select.all", &json!({})).unwrap();
    s.execute("object.group", &json!({})).unwrap();
    s.execute("text.create", &json!({"x": 100, "y": 100, "text": "Rate & cost: 5%", "size": 12, "font": "Inter"})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#ff0000"})).unwrap();
    let outlines = json!({"d": "M0 0 L10 0 L10 -7 L0 -7 Z", "width": 10, "height": 9, "baseline": 7});
    s.execute("equation.create", &json!({"latex": "$x^2 + y^2$", "x": 200, "y": 150, "size": 14, "anchor": "center", "outlines": outlines})).unwrap();
    let code = tikz(&mut s, json!({"units": "pt"}));
    let lines = body(&code);
    let open = lines.iter().position(|l| l.starts_with("\\begin{scope}")).unwrap_or_else(|| panic!("{code}"));
    assert!(lines[open + 1].starts_with("\\fill[black] (10,270)") && lines[open + 3] == "\\end{scope}", "{code}");
    assert!(
        has(
            &code,
            "\\node[anchor=base west, inner sep=0, font=\\fontsize{12}{14.4}\\selectfont\\sffamily, text=red] at (100,200) {Rate \\& cost: 5\\%};"
        ),
        "{code}"
    );
    assert!(has(&code, "\\node[anchor=base, inner sep=0, font=\\fontsize{14}{16.8}\\selectfont] at (200,150) {$x^2 + y^2$};"), "{code}");
    // The equation's preamble comes along (amsmath at least).
    assert!(code.lines().any(|l| l.starts_with("\\usepackage") && l.contains("amsmath")), "{code}");
}

#[test]
fn shadings_and_the_middle_colour_of_other_gradients() {
    let mut s = session();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 100, "height": 100})).unwrap();
    s.execute("paint.setStroke", &json!({"none": true})).unwrap();
    s.execute("paint.setFill", &json!({"gradient": {"stops": [{"offset": 0, "color": "#ff0000"}, {"offset": 1, "color": "#0000ff"}]}})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 200, "y": 0, "width": 100, "height": 100})).unwrap();
    s.execute(
        "paint.setFill",
        &json!({"gradient": {"kind": "radial", "stops": [{"offset": 0, "color": "#ffffff"}, {"offset": 1, "color": "#000000"}]}}),
    )
    .unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 150, "width": 100, "height": 100})).unwrap();
    let three = json!([{"offset": 0, "color": "#ff0000"}, {"offset": 0.5, "color": "#00ff00"}, {"offset": 1, "color": "#0000ff"}]);
    s.execute("paint.setFill", &json!({"gradient": {"stops": three}})).unwrap();
    let r = s.execute("file.exportTikz", &json!({"units": "pt"})).unwrap();
    let code = r["text"].as_str().unwrap();
    // Left to right: TikZ's bottom-to-top shading turned a quarter clockwise.
    assert!(has(code, "\\shade[bottom color=red, top color=blue, shading angle=-90] (0,200) rectangle (100,300);"), "{code}");
    assert!(has(code, "\\shade[inner color=white, outer color=black] (200,200) rectangle (300,300);"), "{code}");
    assert!(has(code, "\\fill[green] (0,50) rectangle (100,150);"), "{code}");
    assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("middle colour")), "{r}");
}

#[test]
fn images_are_written_next_to_the_file() {
    let mut s = super::tests_svg::image_session();
    let r = s.execute("file.exportTikz", &json!({})).unwrap();
    let code = r["text"].as_str().unwrap();
    let linked = r["linked"].as_array().unwrap();
    let name = linked[0]["name"].as_str().unwrap();
    assert!(name.starts_with("image-") && name.ends_with(".png"), "{r}");
    assert!(code.contains(&format!("{{\\includegraphics[width=0.07cm, height=0.07cm]{{{name}}}}};")), "{code}");
    let dir = splinx_testkit::temp_dir("tikz");
    let path = dir.join("figure.tex").to_string_lossy().to_string();
    let r = s.execute("file.exportTikz", &json!({"path": path})).unwrap();
    assert_eq!(r["path"], path.as_str());
    assert!(std::fs::read_to_string(&path).unwrap().contains(name));
    assert!(std::fs::read(dir.join(name)).unwrap().starts_with(b"\x89PNG"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn options_selection_and_the_bare_picture() {
    let mut s = session();
    rect(&mut s, [10.0, 10.0, 20.0, 20.0], "#000000", None);
    rect(&mut s, [200.0, 200.0, 50.0, 50.0], "#ff0000", None);
    // The selection alone, its bounds' bottom-left corner the origin.
    let code = tikz(&mut s, json!({"selectedOnly": true, "units": "pt", "standalone": false}));
    assert!(code.contains("% Preamble: \\usepackage{tikz}\n\\begin{tikzpicture}[x=1bp, y=1bp]\n"), "{code}");
    assert!(!code.contains("documentclass") && !code.contains("useasboundingbox"), "{code}");
    assert_eq!(body(&code).iter().filter(|l| l.starts_with("\\fill")).collect::<Vec<_>>(), ["\\fill[red] (0,0) rectangle (50,50);"], "{code}");
    // Decimals; serialize and document.export give the same code.
    let code = tikz(&mut s, json!({"decimals": 4}));
    assert!(has(&code, "\\fill[black] (0.3528,9.525) rectangle (1.0583,10.2306);"), "{code}");
    let ser = s.execute("document.serialize", &json!({"format": "tikz", "decimals": 4})).unwrap();
    assert_eq!(ser["text"].as_str().unwrap(), code);
    let exp = s.execute("document.export", &json!({"format": "tikz", "decimals": 4})).unwrap();
    assert_eq!(splinx_format::base64_decode(exp["dataBase64"].as_str().unwrap()).unwrap(), code.as_bytes());
    for bad in [json!({"units": "mm"}), json!({"decimals": 9}), json!({"artboard": 4})] {
        assert!(s.execute("file.exportTikz", &bad).is_err(), "{bad}");
    }
    // A .tex path picks TikZ.
    assert_eq!(fileio::writable_format(None, Some("a/figure.tex")).unwrap().id, "tikz");
}

/// Export, then read the code back with File › Import TikZ: the figure keeps its size, colours
/// and shapes. Skipped without tectonic.
#[test]
fn exported_code_imports_back() {
    if crate::tex::find_tool("tectonic").is_none() {
        return;
    }
    let mut s = session();
    rect(&mut s, [20.0, 20.0, 100.0, 60.0], "#7c8cff", Some("#16143c"));
    s.execute("shape.ellipse", &json!({"x": 200, "y": 100, "width": 80, "height": 80})).unwrap();
    s.execute("paint.setFill", &json!({"color": "#e8590c"})).unwrap();
    s.execute("paint.setStroke", &json!({"none": true})).unwrap();
    s.execute("shape.line", &json!({"x1": 40, "y1": 250, "x2": 300, "y2": 200})).unwrap();
    s.execute("paint.setStroke", &json!({"color": "#000000"})).unwrap();
    s.execute("stroke.set", &json!({"weight": 2, "endArrow": "Arrow", "dash": [6, 3]})).unwrap();
    let code = tikz(&mut s, json!({}));
    let r = s.execute("file.importTikz", &json!({"code": code, "at": [200, 150], "labels": "outlines"})).unwrap();
    // The artboard is the bounding box: 400 × 300 pt, which import reads in TeX points (1 pt =
    // 72/72.27 of a document point).
    let (w, h) = (r["width"].as_f64().unwrap(), r["height"].as_f64().unwrap());
    let tex = 72.27 / 72.0;
    assert!((w - 400.0 * tex).abs() < 0.5 && (h - 300.0 * tex).abs() < 0.5, "{r}");
    let fig = s.doc().unwrap().doc.node(NodeId(r["id"].as_u64().unwrap())).unwrap().clone();
    let mut fills = vec![];
    fig.walk(&mut |n| {
        if let (splinx_doc::NodeKind::Path { .. }, splinx_color::Paint::Solid { color, .. }) = (&n.kind, n.appearance.fill_paint()) {
            fills.push(color.to_hex());
        }
    });
    for c in ["#7c8cff", "#e8590c"] {
        assert!(fills.contains(&c.to_string()), "{c} in {fills:?}");
    }
    assert!(r["paths"].as_u64().unwrap() >= 4, "rectangle, circle, line and its tip: {r}");
}
