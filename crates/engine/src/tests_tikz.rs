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
    let r = s.execute("file.importTikz", &json!({"code": SNIPPET, "at": [200, 150]})).unwrap();
    let (group, paths) = placed(&s, &r);
    assert!(matches!(group.kind, NodeKind::Group { .. }));
    assert_eq!(group.name.as_deref(), Some("TikZ figure"));
    assert_eq!(s.doc().unwrap().selection.objects, vec![group.id], "the figure is selected");
    // The disc, the dashed line, its arrow tip and the label.
    assert_eq!(paths.len(), 4, "{paths:#?}");
    assert_eq!(r["paths"], 4);
    assert_eq!(r["warnings"], json!([]));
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
    assert!(e.contains("preamble line 1"), "{e}");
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
/// `<name>.tikz` in the folder imported and rendered to `<name>.splinx.png`, next to the PDF LaTeX
/// made (`<name>.pdf`), both at 4 px per PDF point, to compare with `pdftoppm -r 288`.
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
        let pdf = s.tikz.compile(&crate::tikz::TikzSource::new(code.clone())).unwrap();
        std::fs::write(path.with_extension("pdf"), pdf.as_slice()).unwrap();
        let (_, _, page, _) = crate::tikz::figure_art(&pdf, true).unwrap();
        let k = 72.27 / 72.0;
        let r = s.execute("file.importTikz", &json!({"code": code, "at": [0, 0], "anchor": "topLeft"})).unwrap();
        let (_, ps) = placed(&s, &r);
        let texts = ps.iter().filter(|p| p.name.as_deref() == Some("Text")).count();
        eprintln!("{}: {r} text paths: {texts}", path.display());
        let region = splinx_geom::Rect::new(0.0, 0.0, page.width() * k, page.height() * k);
        let png = splinx_render::Renderer::new().render_region(&s.doc().unwrap().doc, region, 4.0 / k, true).to_png().unwrap();
        std::fs::write(path.with_extension("splinx.png"), png).unwrap();
    }
}
