#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use splinx_doc::text::{GeneratedText, TextField};
use splinx_doc::{NodeId, NodeKind, TextObject};

use crate::Session;

const BIB: &str = r#"
@article{smith2021, author = {Smith, Jane and M{\"u}ller, J{\"o}rg and Lee, Kim}, title = {Diffusion models for protein design},
  journal = {Nature}, year = 2021, volume = 600, pages = {123--130}, doi = {10.1038/s41586-021-00001-x}}
@inproceedings{doe2019, author = {Doe, John}, title = {Attention is not all you need}, booktitle = {Proceedings of NeurIPS}, year = 2019, pages = {1--10}}
@book{knuth1984, author = {Knuth, Donald E.}, title = {The {\TeX}book}, publisher = {Addison-Wesley}, year = 1984}
"#;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 400})).unwrap();
    s.execute("bib.import", &json!({"text": BIB})).unwrap();
    s
}

fn text(s: &mut Session, x: f64, y: f64, t: &str) -> u64 {
    s.execute("text.create", &json!({"x": x, "y": y, "text": t, "size": 12})).unwrap()["id"].as_u64().unwrap()
}

fn obj(s: &Session, id: u64) -> TextObject {
    match &s.doc().unwrap().doc.node(NodeId(id)).unwrap().kind {
        NodeKind::Text(t) => (**t).clone(),
        _ => panic!("not text"),
    }
}

fn plain(s: &Session, id: u64) -> String {
    obj(s, id).plain_text()
}

fn cite(s: &mut Session, id: u64, at: Option<usize>, keys: &[&str]) -> Value {
    let mut p = json!({"id": id, "keys": keys});
    if let Some(a) = at {
        p["at"] = json!(a);
    }
    s.execute("text.insertCitation", &p).unwrap()
}

#[test]
fn import_list_and_edit_works() {
    let mut s = session();
    let l = s.execute("bib.list", &json!({})).unwrap();
    assert_eq!(l["total"], 3);
    assert_eq!(l["style"], "numeric");
    let hits = s.execute("bib.list", &json!({"query": "müller 2021"})).unwrap();
    assert_eq!(hits["entries"].as_array().unwrap().len(), 1);
    assert_eq!(hits["entries"][0]["key"], "smith2021");
    assert_eq!(hits["entries"][0]["authors"], "Smith et al.");
    // Importing again updates instead of doubling.
    let r = s.execute("bib.import", &json!({"text": BIB})).unwrap();
    assert_eq!((r["added"].as_u64(), r["total"].as_u64()), (Some(0), Some(3)));
    // Add by hand, edit, rename (citations follow), delete.
    s.execute("bib.add", &json!({"entry": {"id": "ng2020", "type": "book", "title": "Notes", "author": [{"family": "Ng", "given": "A"}]}})).unwrap();
    let t = text(&mut s, 20.0, 40.0, "See ");
    cite(&mut s, t, None, &["ng2020"]);
    s.execute("bib.update", &json!({"key": "ng2020", "set": {"title": "Better notes", "volume": null}, "newKey": "ng2020b"})).unwrap();
    assert_eq!(s.execute("bib.get", &json!({"key": "ng2020b"})).unwrap()["title"], "Better notes");
    let runs = obj(&s, t).runs;
    assert!(runs.iter().any(|r| r.field == Some(TextField::Cite { keys: vec!["ng2020b".into()] })), "{runs:?}");
    s.execute("bib.remove", &json!({"keys": ["ng2020b"]})).unwrap();
    assert!(plain(&s, t).contains("[ng2020b?]"), "{}", plain(&s, t));
    // Undo brings the work back, and its label.
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(plain(&s, t), "See [1]");
}

/// Deleting one of several works cited together keeps its key in the citation, with a question mark, as the
/// citation of a lone deleted work does: nothing is dropped silently.
#[test]
fn a_deleted_work_cited_with_others_keeps_its_key() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "See ");
    cite(&mut s, t, None, &["smith2021", "doe2019"]);
    assert_eq!(plain(&s, t), "See [1,2]");
    s.execute("bib.remove", &json!({"keys": ["doe2019"]})).unwrap();
    assert_eq!(plain(&s, t), "See [1]\u{a0}[doe2019?]");
    let f = s.execute("bib.format", &json!({"citations": [["smith2021", "doe2019"], ["doe2019"]]})).unwrap();
    assert_eq!(f["citations"][0]["text"], "[1]\u{a0}[doe2019?]");
    assert_eq!(f["citations"][1]["text"], "[doe2019?]");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(plain(&s, t), "See [1,2]");
}

#[test]
fn citations_number_by_first_appearance_and_renumber_when_moved() {
    let mut s = session();
    let a = text(&mut s, 20.0, 40.0, "First ");
    let b = text(&mut s, 20.0, 200.0, "Second ");
    cite(&mut s, a, None, &["smith2021"]);
    let r = cite(&mut s, b, None, &["doe2019", "knuth1984", "smith2021"]);
    assert_eq!(plain(&s, a), "First [1]");
    assert_eq!(plain(&s, b), "Second [1–3]");
    assert_eq!(r["text"], "[1–3]");
    // The caret goes after the citation.
    assert_eq!(r["caret"].as_u64().unwrap() as usize, "Second [1–3]".len());
    // Moving the second text above the first renumbers: reading order is top to bottom.
    s.execute("select.set", &json!({"ids": [b]})).unwrap();
    s.execute("object.move", &json!({"dx": 0, "dy": -190})).unwrap();
    assert_eq!(plain(&s, b), "Second [1–3]");
    assert_eq!(plain(&s, a), "First [3]");
    // Another style relabels every citation.
    s.execute("bib.setStyle", &json!({"style": "apa"})).unwrap();
    assert_eq!(plain(&s, a), "First (Smith et al., 2021)");
    s.execute("bib.setStyle", &json!({"style": "nature"})).unwrap();
    // Raised, it touches the word: no space.
    let r = &obj(&s, a).runs;
    let c = r.iter().find(|r| r.field.is_some()).unwrap();
    assert_eq!(c.text, "3");
    assert!(matches!(c.style.position, splinx_doc::text::CharPosition::Superscript(_)));
    // Alphabetical numbering and a fixed order.
    s.execute("bib.setStyle", &json!({"style": "numeric", "numbering": "alphabetical"})).unwrap();
    assert_eq!(plain(&s, a), "First [3]");
    s.execute("bib.setStyle", &json!({"numbering": "appearance", "order": ["smith2021", "knuth1984", "doe2019"]})).unwrap();
    assert_eq!(plain(&s, a), "First [1]");
    assert_eq!(plain(&s, b), "Second [1–3]");
}

#[test]
fn citations_edit_as_one_character() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "Proteins fold.");
    let r = cite(&mut s, t, Some(13), &["smith2021"]);
    assert_eq!(plain(&s, t), "Proteins fold\u{a0}[1].", "a no-break space ties it to the word");
    let caret = r["caret"].as_u64().unwrap();
    // Typing after it isn't part of it (nor raised); a range cutting into it takes all of it.
    s.execute("text.editRange", &json!({"id": t, "start": caret, "end": caret, "insert": "!"})).unwrap();
    assert_eq!(plain(&s, t), "Proteins fold\u{a0}[1]!.");
    let o = obj(&s, t);
    assert_eq!(o.runs.iter().filter(|r| r.field.is_some()).count(), 1);
    s.execute("text.editRange", &json!({"id": t, "start": 14, "end": 15, "insert": ""})).unwrap();
    assert_eq!(plain(&s, t), "Proteins fold!.");
    // Typing inside a field puts the text after it.
    let t2 = text(&mut s, 20.0, 80.0, "x");
    cite(&mut s, t2, None, &["doe2019"]);
    s.execute("text.editRange", &json!({"id": t2, "start": 2, "end": 2, "insert": "y"})).unwrap();
    assert_eq!(plain(&s, t2), "x\u{a0}[1]y");
    // Editing a citation's works.
    s.execute("text.editField", &json!({"id": t2, "at": 2, "keys": ["doe2019", "knuth1984"]})).unwrap();
    assert_eq!(plain(&s, t2), "x\u{a0}[1,2]y");
    let f = s.execute("text.editField", &json!({"id": t2, "at": 3})).unwrap();
    assert_eq!(f["keys"], json!(["doe2019", "knuth1984"]));
}

#[test]
fn reference_list_follows_the_citations() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "A ");
    cite(&mut s, t, None, &["knuth1984"]);
    let list = s.execute("bib.insertList", &json!({"x": 20, "y": 200, "width": 400})).unwrap()["id"].as_u64().unwrap();
    let o = obj(&s, list);
    assert!(matches!(o.generated, Some(GeneratedText::Bibliography { .. })));
    assert_eq!(o.plain_text(), "[1]\tKnuth DE. The TeXbook. Addison-Wesley; 1984.");
    // Hanging under its labels: a tab stop at the indent.
    assert!(o.para.left_indent > 10.0 && o.para.first_line_indent == -o.para.left_indent);
    assert_eq!(o.para.tabs.len(), 1);
    cite(&mut s, t, Some(0), &["smith2021"]);
    let lines: Vec<String> = obj(&s, list).plain_text().split('\n').map(str::to_string).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("[1]\tSmith J, Müller J, Lee K."), "{lines:?}");
    assert!(lines[1].starts_with("[2]\tKnuth DE."), "{lines:?}");
    // APA: no labels, a hanging indent, titles in italics.
    s.execute("bib.setStyle", &json!({"style": "apa"})).unwrap();
    let o = obj(&s, list);
    assert!(o.plain_text().starts_with("Knuth, D. E. (1984). The TeXbook."), "{}", o.plain_text());
    assert!(o.para.tabs.is_empty() && o.para.first_line_indent < 0.0);
    assert!(o.runs.iter().any(|r| r.text == "The TeXbook" && r.style.font_style == "Italic"), "{:?}", o.runs);
    // The list's text can't be typed into: it is written again.
    assert!(s.execute("text.insertCitation", &json!({"id": list, "keys": ["doe2019"]})).is_err());
}

#[test]
fn footnotes_number_per_artboard_and_sit_at_the_bottom() {
    let mut s = session();
    let area = s
        .execute("text.create", &json!({"x": 20, "y": 20, "text": "Body text. ".repeat(6), "size": 12, "area": {"width": 300, "height": 200}}))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let r = s.execute("text.insertFootnote", &json!({"id": area, "at": 10, "note": "A first note."})).unwrap();
    assert_eq!(r["mark"], "1");
    s.execute("text.insertFootnote", &json!({"id": area, "note": "A second note."})).unwrap();
    let marks: Vec<String> = obj(&s, area).runs.iter().filter(|r| r.field.is_some()).map(|r| r.text.clone()).collect();
    assert_eq!(marks, ["1", "2"]);
    // The notes: one object at the bottom of the frame, which the body flows around.
    let notes: Vec<(u64, TextObject, bool)> = {
        let d = &s.doc().unwrap().doc;
        let mut v = vec![];
        for l in &d.layers {
            l.walk(&mut |n| {
                if let NodeKind::Text(t) = &n.kind
                    && matches!(t.generated, Some(GeneratedText::Footnotes { .. }))
                {
                    v.push((n.id.0, (**t).clone(), n.wrap.is_some()));
                }
            });
        }
        v
    };
    assert_eq!(notes.len(), 1);
    let (nid, n, wraps) = &notes[0];
    assert!(*wraps);
    assert_eq!(n.plain_text(), "1\u{2009}A first note.\n2\u{2009}A second note.");
    let nb = s.doc().unwrap().doc.node(NodeId(*nid)).unwrap().geometric_bounds().unwrap();
    assert!((nb.y1 - 220.0).abs() < 0.5 && nb.y0 > 150.0, "{nb:?}");
    assert!(!obj(&s, area).wrap.is_empty(), "the body wraps around the notes");
    // Symbols, and point type on a second artboard numbering from 1 at that artboard's bottom.
    s.execute("bib.setStyle", &json!({"footnotes": "symbols"})).unwrap();
    let marks: Vec<String> = obj(&s, area).runs.iter().filter(|r| r.field.is_some()).map(|r| r.text.clone()).collect();
    assert_eq!(marks, ["*", "†"]);
    s.execute("artboard.new", &json!({"x": 700, "y": 0, "width": 600, "height": 400})).unwrap();
    s.execute("bib.setStyle", &json!({"footnotes": "numbers"})).unwrap();
    let p = text(&mut s, 720.0, 60.0, "A slide title");
    let r = s.execute("text.insertFootnote", &json!({"id": p, "note": "Source: the lab."})).unwrap();
    assert_eq!(r["mark"], "1");
    // Deleting the marks deletes the notes.
    let len = plain(&s, area).len();
    s.execute("text.editRange", &json!({"id": area, "start": 0, "end": len, "insert": "Plain."})).unwrap();
    let count = |s: &Session| {
        let mut c = 0;
        for l in &s.doc().unwrap().doc.layers {
            l.walk(&mut |n| {
                if matches!(&n.kind, NodeKind::Text(t) if matches!(t.generated, Some(GeneratedText::Footnotes { .. }))) {
                    c += 1;
                }
            });
        }
        c
    };
    assert_eq!(count(&s), 1, "only the slide's notes are left");
}

#[test]
fn lists_set_levels_and_continue_numbering() {
    let mut s = session();
    let a = text(&mut s, 20.0, 40.0, "One\nTwo\n\tTwo a\n\tTwo b\nThree");
    s.execute("text.list.numbers", &json!({"ids": [a]})).unwrap();
    let o = obj(&s, a);
    assert_eq!(o.para.list.as_ref().unwrap().kind, splinx_doc::text::ListKind::Number);
    let lay = splinx_text::layout(splinx_text::FontDb::global(), &o);
    let marker_text: Vec<String> =
        lay.lines.iter().map(|l| lay.glyphs[l.glyph_start..l.glyph_end].iter().filter_map(|g| g.marker).collect::<String>()).collect();
    assert_eq!(marker_text, ["1.", "2.", "a)", "b)", "3."]);
    // A second list continues the first.
    let b = text(&mut s, 20.0, 200.0, "Four\nFive");
    s.execute("text.list.set", &json!({"ids": [b], "kind": "number", "continue": true})).unwrap();
    assert_eq!(obj(&s, b).para.list.unwrap().continued_at, Some(4));
    // Adding an item to the first moves the second on.
    let len = plain(&s, a).len();
    s.execute("text.editRange", &json!({"id": a, "start": len, "end": len, "insert": "\nThree and a half"})).unwrap();
    assert_eq!(obj(&s, b).para.list.unwrap().continued_at, Some(5));
    s.execute("text.list.restart", &json!({"ids": [b]})).unwrap();
    assert_eq!(obj(&s, b).para.list.unwrap().first_number(), 1);
    // Levels: deeper and back.
    let r = s.execute("text.list.indent", &json!({"id": b, "start": 0, "end": 0})).unwrap();
    assert_eq!(plain(&s, b), "\tFour\nFive");
    assert_eq!(r["start"], 1);
    s.execute("text.list.outdent", &json!({"id": b, "start": 1, "end": 1})).unwrap();
    assert_eq!(plain(&s, b), "Four\nFive");
    s.execute("text.list.none", &json!({"ids": [b]})).unwrap();
    assert!(obj(&s, b).para.list.is_none());
    assert!(s.execute("text.list.set", &json!({"ids": [a], "kind": "zigzag"})).is_err());
}

#[test]
fn bibliography_and_fields_survive_save_and_open() {
    let mut s = session();
    s.execute("bib.setStyle", &json!({"style": "ieee", "locale": "en-GB"})).unwrap();
    let t = text(&mut s, 20.0, 40.0, "See ");
    cite(&mut s, t, None, &["doe2019"]);
    s.execute("text.insertFootnote", &json!({"id": t, "note": "Note."})).unwrap();
    let dir = tempfile_dir();
    let path = dir.join("cite.splinx");
    s.execute("file.saveAs", &json!({"path": path.to_string_lossy()})).unwrap();
    let mut s2 = Session::new();
    s2.execute("document.open", &json!({"path": path.to_string_lossy()})).unwrap();
    let d = &s2.doc().unwrap().doc;
    assert_eq!(d.bibliography.entries.len(), 3);
    assert_eq!(d.bibliography.style, "ieee");
    assert_eq!(d.bibliography.locale, "en-GB");
    let t2 = match &d.node(NodeId(t)).unwrap().kind {
        NodeKind::Text(t) => (**t).clone(),
        _ => panic!(),
    };
    assert_eq!(t2.plain_text(), "See [1]1");
    assert!(matches!(&t2.runs[1].field, Some(TextField::Cite { keys }) if keys == &["doe2019"]));
    assert!(matches!(&t2.runs[2].field, Some(TextField::Footnote { note }) if note == "Note."));
    let _ = std::fs::remove_dir_all(&dir);
}

fn tempfile_dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("splinx-bib-{}-{:?}", std::process::id(), std::thread::current().id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn bbl_order_and_format_queries() {
    let bbl = r"\begin{thebibliography}{3}
\bibitem[Knuth(1984)]{knuth1984} D.~E. Knuth. \newblock The \TeX book.
\bibitem[{Smith et~al.}(2021)]{smith2021} J.~Smith.
\bibitem{doe2019} J.~Doe.
\end{thebibliography}";
    assert_eq!(super::bbl_keys(bbl), ["knuth1984", "smith2021", "doe2019"]);
    let mut s = session();
    let f = s.execute("bib.format", &json!({"citations": [["doe2019"], ["smith2021", "doe2019"]], "style": "numeric"})).unwrap();
    assert_eq!(f["citations"][0]["text"], "[1]");
    assert_eq!(f["citations"][1]["text"], "[1,2]");
    assert_eq!(f["references"].as_array().unwrap().len(), 2);
    let st = s.execute("bib.styles", &json!({})).unwrap();
    assert_eq!(st["presets"].as_array().unwrap().len(), 4);
    assert!(s.execute("bib.setStyle", &json!({"style": "nope"})).is_err());
    assert!(s.execute("bib.setStyle", &json!({"locale": "xx-YY"})).is_err());
    assert!(s.execute("bib.setStyle", &json!({"csl": "<style/>"})).is_err());
}

#[test]
fn a_batch_sets_the_fields_it_makes() {
    let mut s = session();
    let t = text(&mut s, 20.0, 40.0, "A ");
    let steps = json!([
        {"command": "text.insertCitation", "params": {"id": t, "keys": ["knuth1984"]}},
        {"command": "text.insertCitation", "params": {"id": t, "keys": ["doe2019"], "at": 0}},
    ]);
    s.execute("command.batch", &json!({"commands": steps})).unwrap();
    assert_eq!(plain(&s, t), "[1]A [2]");
}
