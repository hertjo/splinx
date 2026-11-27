//! The fonts available (`text.fontList`), the installed ones listed without asking for them (#36),
//! Refresh Font List (`text.rescanFonts`) and adding a font from a file (`text.addFont`).

use serde_json::{Value, json};
use splinx_text::{FontDb, system_font_dirs};

use super::*;

fn names(v: &Value) -> Vec<String> {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn the_font_list_names_every_available_family_with_its_styles() {
    let mut s = Session::new();
    let fams = names(&s.execute("text.fontList", &json!({})).unwrap()["families"]);
    assert_eq!(fams, *FontDb::global().menu_family_list());
    for f in ["Source Sans 3", "Source Serif 4", "Inter", "JetBrains Mono"] {
        assert!(fams.iter().any(|x| x == f), "{f}");
    }
    // Every installed family, though nothing asked for system fonts.
    let installed = FontDb::with_font_dirs(system_font_dirs());
    installed.load_system_fonts();
    let missing: Vec<String> = installed.menu_family_list().iter().filter(|f| !fams.contains(f)).cloned().collect();
    assert!(missing.is_empty(), "{missing:?}");
    let r = s.execute("text.fontList", &json!({"family": "source sans 3"})).unwrap();
    assert_eq!(r["family"], "Source Sans 3");
    let styles = names(&r["styles"]);
    assert!(["Regular", "Semibold", "Bold", "Italic"].iter().all(|x| styles.iter().any(|s| s == x)), "{styles:?}");
    assert!(s.execute("text.fontList", &json!({"family": "No Such Font"})).is_err());
}

#[test]
fn refreshing_the_font_list_redraws_type_without_editing_the_document() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
    s.execute("text.create", &json!({"x": 10, "y": 40, "text": "Type", "font": "No Such Font"})).unwrap();
    s.doc_mut().unwrap().mark_saved();
    let revision = s.doc().unwrap().revision;
    let r = s.execute("text.rescanFonts", &json!({})).unwrap();
    assert_eq!(r["families"], json!(FontDb::global().menu_family_list().len()));
    assert!(r["faces"].is_u64());
    let d = s.doc().unwrap();
    assert!(d.revision > revision, "the canvas redraws");
    assert!(!d.is_dirty(), "nothing to save");
}

#[test]
fn adding_a_font_file_folder_or_bytes_names_its_families() {
    let mut s = Session::new();
    let font = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/Inter-Regular.ttf");
    let r = s.execute("text.addFont", &json!({"path": font})).unwrap();
    assert_eq!(names(&r["families"]), ["Inter"]);
    assert_eq!(r["faces"], 0, "bundled already");
    let b64 = splinx_format::base64_encode(&std::fs::read(font).unwrap());
    assert_eq!(names(&s.execute("text.addFont", &json!({"dataBase64": b64})).unwrap()["families"]), ["Inter"]);
    // A folder: its font files; other files and broken fonts in it are skipped.
    let dir = std::env::temp_dir().join(format!("splinx-addfont-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(font, dir.join("a.TTF")).unwrap();
    std::fs::write(dir.join("notes.txt"), b"not a font").unwrap();
    std::fs::write(dir.join("broken.otf"), b"not a font").unwrap();
    let r = s.execute("text.addFont", &json!({"path": dir.to_str().unwrap()}));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(names(&r.unwrap()["families"]), ["Inter"]);
}

#[test]
fn adding_a_font_fails_clearly_on_bad_input() {
    let mut s = Session::new();
    let font = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/Inter-Regular.ttf");
    let empty = std::env::temp_dir().join(format!("splinx-addfont-empty-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let cases = [
        json!({}),
        json!({"path": "/no/such/font.ttf"}),
        json!({"path": empty.to_str().unwrap()}),
        json!({"dataBase64": "!!!"}),
        json!({"dataBase64": "AAAA"}),
        json!({"path": font, "dataBase64": "AAAA"}),
        json!({"path": concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")}),
    ];
    for p in cases {
        assert!(s.execute("text.addFont", &p).is_err(), "{p}");
    }
    let _ = std::fs::remove_dir_all(&empty);
}
