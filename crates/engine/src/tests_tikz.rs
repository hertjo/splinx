//! File › Import TikZ (`file.importTikz`): TikZ compiled with LaTeX and placed as editable art.
//! The tests that compile are skipped when tectonic isn't installed.

use serde_json::{Value, json};
use splinx_color::Paint;
use splinx_doc::{Node, NodeKind};

use super::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn latex() -> bool {
    crate::tex::find_tool("tectonic").is_some()
}

/// The paths of the placed figure (clipping paths left out), in paint order.
fn paths(n: &Node, out: &mut Vec<Node>) {
    match &n.kind {
        NodeKind::Path { clipping: true, .. } => {}
        NodeKind::Path { .. } => out.push(n.clone()),
        _ => {
            for c in n.children().into_iter().flatten() {
                paths(c, out);
            }
        }
    }
}

fn placed(s: &Session, r: &Value) -> (Node, Vec<Node>) {
    let n = s.doc().unwrap().doc.node(NodeId(r["id"].as_u64().unwrap())).unwrap().clone();
    let mut v = vec![];
    paths(&n, &mut v);
    (n, v)
}

fn hex(p: &Paint) -> Option<String> {
    match p {
        Paint::Solid { color, .. } => Some(color.to_hex()),
        _ => None,
    }
}

const SNIPPET: &str = r"\begin{tikzpicture}
  \fill[red] (0,0) circle (1);
  \draw[blue, dashed, ->, line width=1pt] (1.5,0) -- (4,1);
  \node at (2,-1) {$x^2$};
\end{tikzpicture}";

#[test]
fn a_snippet_imports_with_its_fills_strokes_dashes_and_label() {
    if !latex() {
        return;
    }
    let mut s = session();
    let r = s.execute("file.importTikz", &json!({"code": SNIPPET, "at": [200, 150], "labels": "outlines"})).unwrap();
    let (group, paths) = placed(&s, &r);
    assert!(matches!(group.kind, NodeKind::Group { .. }));
    assert_eq!(group.name.as_deref(), Some("TikZ figure"));
    assert_eq!(s.doc().unwrap().selection.objects, vec![group.id], "the figure is selected");
    // The disc, the dashed line, its arrow tip and the label.
    assert_eq!(paths.len(), 4, "{paths:#?}");
    assert_eq!(r["paths"], 4);
    assert!(r["warnings"].as_array().unwrap().iter().all(|w| w.as_str().unwrap().contains("downloaded")), "{r}");
    assert_eq!(r["labels"], json!({"text": 0, "equations": 0, "outlines": 0}));
    let fill = |p: &Node| hex(&p.appearance.fill_paint());
    let stroke = |p: &Node| hex(&p.appearance.stroke_paint());
    assert_eq!((fill(&paths[0]), stroke(&paths[0])), (Some("#ff0000".into()), None), "the red disc");
    let line = paths[1].appearance.stroke().unwrap();
    assert_eq!((fill(&paths[1]), stroke(&paths[1])), (None, Some("#0000ff".into())), "the blue line");
    // 1 TikZ pt is 1 pt: the 1pt line and TikZ's 3pt on, 3pt off dashes.
    assert!((line.width - 1.0).abs() < 1e-3, "{}", line.width);
    let dash = line.dash.as_ref().expect("dashed");
    assert!(dash.pattern.len() == 2 && dash.pattern.iter().all(|d| (d - 3.0).abs() < 1e-3), "{dash:?}");
    assert_eq!(stroke(&paths[2]), Some("#0000ff".into()), "the arrow tip");
    assert!(paths[2].appearance.stroke().unwrap().dash.is_none(), "tips aren't dashed");
    assert_eq!((paths[3].name.as_deref(), fill(&paths[3])), (Some("Text"), Some("#000000".into())), "the label as outlines");
    // Its natural size (TikZ's bounding box), centred on `at`: the disc is 2 cm across, the line
    // ends 4 cm right of its centre, and TikZ's box takes in half the line's width.
    let cm = 72.27 / 2.54;
    assert!((paths[0].geometric_bounds().unwrap().width() - 2.0 * cm).abs() < 0.05, "{:?}", paths[0].geometric_bounds());
    let (w, h) = (r["width"].as_f64().unwrap(), r["height"].as_f64().unwrap());
    assert!((w - (5.0 * cm + 0.5)).abs() < 0.6, "{r}");
    let b = r["bounds"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    assert!((b[0] + w / 2.0 - 200.0).abs() < 1e-6 && (b[1] + h / 2.0 - 150.0).abs() < 1e-6, "{r}");
    let art = group.geometric_bounds().unwrap();
    assert!(art.x0 >= b[0] - 0.01 && art.x1 <= b[0] + w + 0.01 && art.y1 <= b[1] + h + 0.01, "{art:?} in {r}");
    // One undo step.
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.doc().unwrap().doc.node(group.id).is_none());
}

#[test]
fn a_whole_document_and_a_tikz_file_import() {
    if !latex() {
        return;
    }
    let mut s = session();
    let doc = r"\documentclass{standalone}
\usepackage{tikz}
\begin{document}
\begin{tikzpicture}
  \draw[green!50!black, line width=2pt] (0,0) rectangle (2,1);
  \fill[orange, opacity=0.5] (1,0.5) circle (0.4);
\end{tikzpicture}
\end{document}";
    let r = s.execute("file.importTikz", &json!({"code": doc, "at": [100, 100]})).unwrap();
    let (_, paths) = placed(&s, &r);
    assert_eq!(paths.len(), 2, "{paths:#?}");
    let rect = paths[0].appearance.stroke().unwrap();
    assert_eq!(hex(&rect.paint), Some("#008000".into()));
    assert!((rect.width - 2.0).abs() < 1e-3);
    let disc = paths[1].appearance.fill().unwrap();
    let opacity = disc.opacity * paths[1].opacity;
    assert!((opacity - 0.5).abs() < 0.01, "{opacity}");
    // File › Place of a .tikz file compiles it the same way (`width` scales, aspect kept).
    let dir = splinx_testkit::temp_dir("tikz-place");
    let file = dir.join("disc.tikz");
    std::fs::write(&file, r"\fill[blue] (0,0) circle (1);").unwrap();
    let r = s.execute("file.place", &json!({"path": file.to_string_lossy(), "at": [50, 50]})).unwrap();
    let (g, paths) = placed(&s, &r);
    assert_eq!(g.name.as_deref(), Some("disc"));
    assert_eq!(paths.len(), 1);
    let r = s.execute("file.importTikz", &json!({"path": file.to_string_lossy(), "rect": [0, 0, 300, 20]})).unwrap();
    assert!((r["height"].as_f64().unwrap() - 20.0).abs() < 0.01, "{r}");
    let r = s.execute("file.importTikz", &json!({"code": r"\fill (0,0) circle (1);", "width": 100, "at": [10, 20], "anchor": "topLeft"})).unwrap();
    let b = placed(&s, &r).0.geometric_bounds().unwrap();
    assert!((b.width() - 100.0).abs() < 0.01 && (b.x0 - 10.0).abs() < 0.01 && (b.y0 - 20.0).abs() < 0.01, "{b:?}");
    assert_eq!(r["bounds"], json!([10.0, 20.0, 100.0, 100.0]));
}

#[test]
fn a_latex_error_names_the_line_of_the_code() {
    if !latex() {
        return;
    }
    let mut s = session();
    let code = "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1);\n  \\drwa (0,0) circle (1);\n\\end{tikzpicture}";
    let e = s.execute("file.importTikz", &json!({"code": code})).unwrap_err().to_string();
    assert!(e.contains("line 3: Undefined control sequence"), "{e}");
    assert!(e.contains("\\drwa (0,0) circle (1);"), "{e}");
    // A path without its semicolon: TikZ notices at the end of the picture.
    let e = s.execute("file.importTikz", &json!({"code": "\\draw (0,0) -- (1,1)\n\\draw (1,1) -- (2,0);"})).unwrap_err().to_string();
    assert!(e.contains("Did you forget a semicolon?") && e.contains("line "), "{e}");
    let e = s
        .execute("file.importTikz", &json!({"code": "\\draw (0,0) -- (1,1);", "preamble": "\\usepackage{no-such-package}"}))
        .unwrap_err()
        .to_string();
    assert!(e.contains("preamble line 1") && e.contains("isn't available"), "{e}");
    assert!(s.doc().unwrap().doc.layers.iter().all(|l| l.children().is_none_or(Vec::is_empty)), "nothing placed");
}

#[test]
fn params_and_waiting_for_the_background() {
    let mut s = session();
    for (p, msg) in [
        (json!({}), "give code, path"),
        (json!({"code": "  "}), "empty"),
        (json!({"code": "x", "anchor": "middle"}), "anchor"),
        (json!({"code": "x", "width": -1}), "width"),
        (json!({"code": "x", "libraries": 3}), "libraries"),
        (json!({"code": "x", "rect": [0, 0, 0, 1]}), "rect"),
    ] {
        let e = s.execute("file.importTikz", &p).unwrap_err().to_string();
        assert!(e.contains(msg), "{p}: {e}");
    }
    // The app compiles in the background first (tikz_needs) and never waits for LaTeX itself.
    s.tikz = std::sync::Arc::new(crate::tikz::TikzCompiler::new(None));
    s.tex_blocking = false;
    let p = json!({"code": "\\draw (0,0) -- (1,1);", "libraries": ["spy"]});
    let needs = s.tikz_needs("file.importTikz", &p);
    assert_eq!(needs.len(), 1);
    assert_eq!(needs[0].libraries, vec!["spy".to_string()]);
    assert!(s.tikz_needs("file.place", &json!({"path": "a.svg"})).is_empty());
    assert_eq!(
        s.tikz_needs("file.place", &json!({"name": "f.tikz", "dataBase64": splinx_format::base64_encode(b"\\draw (0,0) -- (1,1);")})).len(),
        1
    );
    let e = s.execute("file.importTikz", &p).unwrap_err().to_string();
    assert!(e.contains("still being compiled"), "{e}");
    // A tool failure the background met is the command's answer.
    let _ = s.tikz.compile(&needs[0]);
    assert!(s.tikz_needs("file.importTikz", &p).is_empty());
    let e = s.execute("file.importTikz", &p).unwrap_err().to_string();
    assert!(e.contains("can't be compiled here"), "{e}");
    assert!(crate::cmd::find_command("file.importTikz").is_some_and(|c| c.menu == ["File"] && c.params.contains("tikzpicture")));
}

/// Visual check (`TIKZ_VISUAL=<folder> cargo test -p splinx-engine --lib tikz_visual -- --ignored`): each
/// `<name>.tikz` in the folder imported (labels as type and live equations) and rendered to
/// `<name>.splinx.png`, next to the PDF LaTeX made (`<name>.pdf`), both at 4 px per PDF point, to compare
/// with `pdftoppm -r 288`. `<name>.labels.txt` lists each converted label's box against its glyphs'.
#[test]
#[ignore]
fn tikz_visual() {
    let Some(dir) = std::env::var_os("TIKZ_VISUAL").map(std::path::PathBuf::from) else { return };
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("tikz") {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        let mut s = session();
        let src = crate::tikz::TikzSource { labels: true, ..crate::tikz::TikzSource::new(code.clone()) };
        let out = s.tikz.compile(&src).unwrap();
        std::fs::write(path.with_extension("pdf"), &out.pdf).unwrap();
        let (_, _, page, _, _) = crate::tikz::figure_art(&out, &src).unwrap();
        let k = 72.27 / 72.0;
        let r = s.execute("file.importTikz", &json!({"code": code, "at": [0, 0], "anchor": "topLeft"})).unwrap();
        let (_, ps) = placed(&s, &r);
        let texts = ps.iter().filter(|p| p.name.as_deref() == Some("Text")).count();
        eprintln!("{}: {r} text paths: {texts}", path.display());
        // Each label against the same figure's outlines.
        let o = s.execute("file.importTikz", &json!({"code": code, "at": [0, 0], "anchor": "topLeft", "labels": "outlines"})).unwrap();
        let (outlined, _) = placed(&s, &o);
        let mut glyphs: Vec<splinx_geom::Rect> = vec![];
        outlined.walk(&mut |n| {
            if n.name.as_deref() == Some("Text")
                && let Some(b) = n.geometric_bounds()
            {
                glyphs.push(b);
            }
        });
        s.execute("edit.undo", &json!({})).unwrap();
        let mut report = String::new();
        let (g, _) = placed(&s, &r);
        let (types, eqs) = label_nodes(&g);
        let ink = |s: &mut Session, n: &Node| -> splinx_geom::Rect {
            match &n.kind {
                NodeKind::Text(_) => {
                    s.execute("select.set", &json!({"ids": [n.id.0]})).unwrap();
                    s.execute("type.createOutlines", &json!({})).unwrap();
                    let id = s.doc().unwrap().selection.objects[0];
                    let b = s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap();
                    s.execute("edit.undo", &json!({})).unwrap();
                    b
                }
                _ => n.geometric_bounds().unwrap(),
            }
        };
        for n in types.iter().chain(&eqs) {
            let what = match &n.kind {
                NodeKind::Text(t) => {
                    format!("type {:?} ({})", t.runs.iter().map(|r| r.text.clone()).collect::<String>(), t.runs[0].style.font_family)
                }
                _ => format!("equation {:?}", n.equation.as_ref().unwrap().latex),
            };
            let b = ink(&mut s, n);
            // LaTeX's glyphs inside it: the union of the outline labels it overlaps.
            let theirs = glyphs
                .iter()
                .filter(|q| q.intersect(b.inflate(0.5, 0.5)).area() > 0.0)
                .fold(None, |acc: Option<splinx_geom::Rect>, q| Some(acc.map_or(*q, |a| a.union(*q))));
            let d = theirs.map(|q| (q.x0 - b.x0).abs().max((q.y0 - b.y0).abs()).max((q.x1 - b.x1).abs()).max((q.y1 - b.y1).abs()));
            report.push_str(&format!("{what}: ink {b:?} vs LaTeX {theirs:?}: largest edge offset {d:.3?} pt\n"));
        }
        std::fs::write(path.with_extension("labels.txt"), report).unwrap();
        let region = splinx_geom::Rect::new(0.0, 0.0, page.width() * k, page.height() * k);
        let png = splinx_render::Renderer::new().render_region(&s.doc().unwrap().doc, region, 4.0 / k, true).to_png().unwrap();
        std::fs::write(path.with_extension("splinx.png"), png).unwrap();
    }
}

const LABELLED: &str = r"\begin{tikzpicture}
  \draw[->] (0,0) -- (3,0) node[right] {$x$};
  \node[draw, rounded corners] (a) at (1,1) {input layer};
  \node[blue] at (1,-1) {$f(x) = x^2$};
  \node[rotate=90] at (-1,0) {height};
  \node at (2.5,1) {\textbf{bold}};
\end{tikzpicture}";

/// Every node of the placed figure that is type or a live equation.
fn label_nodes(g: &Node) -> (Vec<Node>, Vec<Node>) {
    let (mut t, mut e) = (vec![], vec![]);
    g.walk(&mut |n| {
        if matches!(n.kind, NodeKind::Text(_)) {
            t.push(n.clone());
        } else if n.equation.is_some() {
            e.push(n.clone());
        }
    });
    (t, e)
}

#[test]
fn labels_come_in_as_type_and_live_equations_where_latex_put_them() {
    if !latex() {
        return;
    }
    let mut s = session();
    let r = s.execute("file.importTikz", &json!({"code": LABELLED, "at": [0, 0], "anchor": "topLeft"})).unwrap();
    let (g, _) = placed(&s, &r);
    let (types, eqs) = label_nodes(&g);
    let counts = &r["labels"];
    assert_eq!(counts["equations"], 3, "{r}");
    // Plain labels are type when LaTeX's font could be fetched (from tectonic's bundle), else equations.
    let text_of = |n: &Node| match &n.kind {
        NodeKind::Text(t) => t.runs.iter().map(|r| r.text.clone()).collect::<String>(),
        _ => String::new(),
    };
    let mut words: Vec<String> = types.iter().map(text_of).collect();
    words.sort();
    if counts["text"] == 2 {
        assert_eq!(words, ["height", "input layer"]);
        let NodeKind::Text(t) = &types[0].kind else { panic!("type") };
        assert!(t.runs[0].style.font_family.contains("Latin Modern"), "{}", t.runs[0].style.font_family);
        assert!((t.runs[0].style.size - 10.0).abs() < 1e-9);
    } else {
        assert_eq!(counts["equations"], 5, "{r}");
    }
    let mut latex: Vec<String> = eqs.iter().map(|n| n.equation.as_ref().unwrap().latex.clone()).collect();
    latex.sort();
    assert!(latex.contains(&"$x$".to_string()) && latex.contains(&"$f(x) = x^2$".to_string()), "{latex:?}");
    assert!(latex.iter().any(|l| l == "\\textbf {bold}"), "{latex:?}");
    // The blue equation is blue; equations carry LaTeX's own glyphs, so they sit exactly where the
    // outlines of the same figure do.
    let blue = eqs.iter().find(|n| n.equation.as_ref().unwrap().latex.starts_with("$f")).unwrap();
    assert_eq!(hex(&blue.appearance.fill_paint()), Some("#0000ff".into()));
    let o = s.execute("file.importTikz", &json!({"code": LABELLED, "at": [0, 0], "anchor": "topLeft", "labels": "outlines"})).unwrap();
    let (og, _) = placed(&s, &o);
    let mut outlines: Vec<splinx_geom::Rect> = vec![];
    og.walk(&mut |n| {
        if n.name.as_deref() == Some("Text") {
            outlines.push(n.geometric_bounds().unwrap());
        }
    });
    assert_eq!(o["labels"], json!({"text": 0, "equations": 0, "outlines": 0}));
    let off = |b: splinx_geom::Rect| {
        let q = outlines
            .iter()
            .filter(|q| q.intersect(b).area() > 0.0)
            .fold(None, |a: Option<splinx_geom::Rect>, q| Some(a.map_or(*q, |a| a.union(*q))))
            .unwrap();
        (q.x0 - b.x0).abs().max((q.y0 - b.y0).abs()).max((q.x1 - b.x1).abs()).max((q.y1 - b.y1).abs())
    };
    for e in &eqs {
        let b = e.geometric_bounds().unwrap();
        assert!(off(b) < 1e-6, "{:?} {b:?}", e.equation.as_ref().unwrap().latex);
        // Its box: the anchor on the baseline, the box as TeX measured it.
        let eq = e.equation.as_ref().unwrap();
        assert!(eq.bounds().contains(b.center()));
    }
    // Type in LaTeX's font sits on LaTeX's baseline: within half a point of the glyphs.
    for t in &types {
        s.execute("select.set", &json!({"ids": [t.id.0]})).unwrap();
        s.execute("type.createOutlines", &json!({})).unwrap();
        let id = s.doc().unwrap().selection.objects[0];
        let b = s.doc().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        // LaTeX's glyphs of the label: the outline clusters it overlaps.
        let theirs = outlines
            .iter()
            .filter(|q| q.intersect(b).area() > 0.0)
            .fold(None, |a: Option<splinx_geom::Rect>, q| Some(a.map_or(*q, |a| a.union(*q))))
            .unwrap();
        let d = (theirs.x0 - b.x0).abs().max((theirs.y0 - b.y0).abs()).max((theirs.x1 - b.x1).abs()).max((theirs.y1 - b.y1).abs());
        assert!(d < 0.5, "{}: {b:?} vs {theirs:?}", text_of(t));
        // The rotated label is rotated.
        if text_of(t) == "height" {
            assert!(b.height() > b.width() * 2.0, "{b:?}");
        }
    }
    // No glyph is left twice: the art has no outlines where the labels now are.
    let mut left = 0;
    g.walk(&mut |n| left += usize::from(n.name.as_deref() == Some("Text")));
    assert_eq!(left, 0, "every label converted");
    // An edited label typesets again (headless: at once) with the figure's preamble.
    s.execute("equation.edit", &json!({"id": blue.id.0, "latex": "$g(x)$"})).unwrap();
    let info = s.execute("equation.inspect", &json!({"id": blue.id.0})).unwrap();
    assert_eq!(info["latex"], "$g(x)$");
}

#[test]
fn tikzcd_cells_and_their_arrow_labels_become_equations() {
    let cells = super::cmd::place::tikz::tikzcd_cells(
        r#"\begin{tikzcd}[row sep=large]
A \arrow[r, "f"] \arrow[d, "g"'] & B \arrow{d}{k} \\[1em]
|[blue]| C \ar[r, hook] & \mathbb{Z}_2 % note
\end{tikzcd}"#,
    );
    assert_eq!(cells.get(&(1, 1)).map(String::as_str), Some("A"));
    assert_eq!(cells.get(&(1, 2)).map(String::as_str), Some("B"));
    assert_eq!(cells.get(&(2, 1)).map(String::as_str), Some("C"));
    assert_eq!(cells.get(&(2, 2)).map(String::as_str), Some("\\mathbb{Z}_2"));
    assert_eq!(super::cmd::place::tikz::plain_text("  input\n layer -- out~"), Some("input layer \u{2013} out\u{a0}".into()));
    assert_eq!(super::cmd::place::tikz::plain_text("50\\% off"), Some("50% off".into()));
    assert!(super::cmd::place::tikz::plain_text("$x$").is_none() && super::cmd::place::tikz::plain_text("\\textbf{a}").is_none());
    if !latex() {
        return;
    }
    let mut s = session();
    let code = "\\begin{tikzcd}\nA \\arrow[r, \"f\"] & B \\arrow[d, \"\\pi\"] \\\\\n & D\n\\end{tikzcd}";
    let r = s.execute("file.importTikz", &json!({"code": code})).unwrap();
    let (g, _) = placed(&s, &r);
    let (_, eqs) = label_nodes(&g);
    let mut latex: Vec<String> = eqs.iter().map(|n| n.equation.as_ref().unwrap().latex.clone()).collect();
    latex.sort();
    assert_eq!(latex, ["$A$", "$B$", "$D$", "$\\pi$", "$f$"], "{r}");
}

#[test]
fn replace_compiles_again_in_place_keeping_layer_order_and_transform() {
    if !latex() {
        return;
    }
    let mut s = session();
    let below = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
    let r = s.execute("file.importTikz", &json!({"code": "\\draw (0,0) rectangle (2,1);", "at": [150, 100], "labels": "outlines"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    let above = s.execute("shape.rectangle", &json!({"x": 300, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.set", &json!({"ids": [id]})).unwrap();
    s.execute("object.rotate", &json!({"angle": 30})).unwrap();
    s.execute("object.scale", &json!({"sx": 150})).unwrap();
    s.execute("object.rename", &json!({"name": "My figure"})).ok();
    let before = s.execute("tikz.inspect", &json!({"id": id})).unwrap();
    assert_eq!(before["code"], "\\draw (0,0) rectangle (2,1);");
    assert!((before["rotation"].as_f64().unwrap().abs() - 30.0).abs() < 1e-6, "{before}");
    assert!((before["scale"].as_f64().unwrap() - 1.5).abs() < 1e-6, "{before}");
    let order = |s: &Session| s.doc().unwrap().doc.layers[0].children().unwrap().iter().map(|n| n.id.0).collect::<Vec<_>>();
    assert_eq!(order(&s), [below, id, above]);
    let undo = s.doc().unwrap().history.undo.len();
    // A wider figure: same id, same place in the stack, same rotation and scale, same centre.
    let r2 = s.execute("file.importTikz", &json!({"code": "\\draw[red] (0,0) rectangle (4,1);", "replace": id})).unwrap();
    assert_eq!(r2["id"].as_u64(), Some(id));
    assert_eq!(order(&s), [below, id, above]);
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1, "one undo step");
    assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Edit TikZ");
    let after = s.execute("tikz.inspect", &json!({"id": id})).unwrap();
    assert_eq!(after["code"], "\\draw[red] (0,0) rectangle (4,1);");
    for k in ["rotation", "scale"] {
        assert!((after[k].as_f64().unwrap() - before[k].as_f64().unwrap()).abs() < 1e-6, "{k}: {before} {after}");
    }
    for i in 0..2 {
        assert!((after["center"][i].as_f64().unwrap() - before["center"][i].as_f64().unwrap()).abs() < 1e-6, "{before} {after}");
    }
    assert!(after["size"][0].as_f64().unwrap() > before["size"][0].as_f64().unwrap() * 1.8);
    let (g, paths) = placed(&s, &r2);
    assert_eq!(hex(&paths[0].appearance.stroke_paint()), Some("#ff0000".into()));
    assert_eq!(g.name, s.doc().unwrap().doc.node(NodeId(id)).unwrap().name);
    // Anchored at the top-left corner instead.
    let tl = after["topLeft"].clone();
    s.execute("file.importTikz", &json!({"code": "\\draw (0,0) circle (1);", "replace": id, "anchor": "topLeft"})).unwrap();
    let third = s.execute("tikz.inspect", &json!({"id": id})).unwrap();
    for i in 0..2 {
        assert!((third["topLeft"][i].as_f64().unwrap() - tl[i].as_f64().unwrap()).abs() < 1e-6);
    }
    // Undo brings the earlier version back.
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.execute("tikz.inspect", &json!({"id": id})).unwrap()["code"], "\\draw (0,0) rectangle (2,1);");
    // Only TikZ figures can be replaced; the source survives saving.
    let e = s.execute("file.importTikz", &json!({"code": "\\draw (0,0) -- (1,1);", "replace": below})).unwrap_err().to_string();
    assert!(e.contains("isn't a TikZ figure"), "{e}");
    let dir = splinx_testkit::temp_dir("tikz-save");
    let file = dir.join("fig.splinx");
    s.execute("file.saveAs", &json!({"path": file.to_string_lossy()})).unwrap();
    let mut t = Session::new();
    t.execute("document.open", &json!({"path": file.to_string_lossy()})).unwrap();
    assert_eq!(t.execute("tikz.inspect", &json!({"id": id})).unwrap()["code"], "\\draw (0,0) rectangle (2,1);");
}

#[test]
fn a_tex_file_finds_its_inputs_and_data_in_its_folder() {
    if !latex() {
        return;
    }
    let mut s = session();
    let dir = splinx_testkit::temp_dir("tikz-input");
    std::fs::write(dir.join("part.tex"), "\\draw[red] (0,0) -- (1,0);\n").unwrap();
    std::fs::write(dir.join("data.dat"), "x y\n0 0\n1 1\n2 4\n").unwrap();
    let file = dir.join("figure.tex");
    std::fs::write(
        &file,
        "\\begin{tikzpicture}\n\\input{part}\n\\begin{axis}[width=4cm]\\addplot table {data.dat};\\end{axis}\n\\end{tikzpicture}\n",
    )
    .unwrap();
    let r = s.execute("file.place", &json!({"path": file.to_string_lossy()})).unwrap();
    let (g, paths) = placed(&s, &r);
    assert!(paths.iter().any(|p| hex(&p.appearance.stroke_paint()) == Some("#ff0000".into())), "the \\input line");
    let t = g.tikz.as_ref().unwrap();
    assert_eq!(t.dir.as_deref(), Some(dir.to_string_lossy().as_ref()));
    // Replacing keeps the folder: the edited code still finds its data.
    let code = t.code.replace("red", "blue");
    s.execute("file.importTikz", &json!({"code": code, "replace": r["id"], "dir": t.dir})).unwrap();
}

#[test]
fn every_example_compiles_and_comes_in_with_editable_labels() {
    let mut s = session();
    let list = s.execute("tikz.examples", &json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), crate::tikz_examples::EXAMPLES.len());
    assert_eq!(list[0]["id"], "transformer");
    if !latex() {
        return;
    }
    for e in crate::tikz_examples::EXAMPLES {
        let r = s.execute("file.importTikz", &json!({"code": e.code})).unwrap_or_else(|err| panic!("{}: {err}", e.id));
        let l = &r["labels"];
        assert!(l["text"].as_u64().unwrap() + l["equations"].as_u64().unwrap() > 0, "{}: {r}", e.id);
        assert!(r["width"].as_f64().unwrap() < 500.0, "{}: cropped to the figure: {r}", e.id);
    }
}

/// Type set in a font a figure fetched (Latin Modern, from tectonic's bundle) reopens in that font
/// in a new process, where nothing was imported: the saved file is opened by a child run of this
/// test (the font list is per process), which checks the family is there and every label lays out
/// as wide as it did.
#[test]
fn labels_reopen_in_latex_s_font_in_a_new_session() {
    const REOPEN: &str = "SPLINX_TEST_TIKZ_REOPEN";
    let widths = |s: &Session| -> Vec<(u64, String, f64)> {
        let mut out = vec![];
        s.doc().unwrap().doc.walk(|n| {
            if let NodeKind::Text(t) = &n.kind {
                out.push((n.id.0, t.runs[0].style.font_family.clone(), n.geometric_bounds().unwrap().width()));
            }
        });
        out
    };
    if let Some(job) = std::env::var_os(REOPEN) {
        // The child: a fresh process opens the file.
        let job: Value = serde_json::from_slice(&std::fs::read(job).unwrap()).unwrap();
        let mut s = Session::new();
        s.execute("document.open", &json!({"path": job["path"]})).unwrap();
        let want: Vec<(u64, String, f64)> = serde_json::from_value(job["labels"].clone()).unwrap();
        let got = widths(&s);
        assert_eq!(got.len(), want.len());
        for ((id, family, w), (gid, gfamily, gw)) in want.iter().zip(&got) {
            assert_eq!((id, family), (gid, gfamily));
            assert!(splinx_text::FontDb::global().has_family(family), "{family} isn't loaded in the new session");
            assert!((w - gw).abs() < 1e-6, "label {id} lays out {gw} wide, {w} when imported");
        }
        return;
    }
    if !latex() {
        return;
    }
    let mut s = session();
    let r = s.execute("file.importTikz", &json!({"code": LABELLED, "at": [0, 0], "anchor": "topLeft"})).unwrap();
    if r["labels"]["text"] == 0 {
        return; // LaTeX's font couldn't be fetched: the labels are equations.
    }
    let labels = widths(&s);
    assert!(labels.iter().all(|(_, f, _)| f.contains("Latin Modern")), "{labels:?}");
    let dir = splinx_testkit::temp_dir("tikz-reopen");
    let path = dir.join("figure.splinx");
    s.execute("document.save", &json!({"path": path.to_string_lossy()})).unwrap();
    let job = dir.join("job.json");
    std::fs::write(&job, json!({"path": path.to_string_lossy(), "labels": labels}).to_string()).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests_tikz::labels_reopen_in_latex_s_font_in_a_new_session", "--nocapture", "--test-threads=1"])
        .env(REOPEN, &job)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
}
