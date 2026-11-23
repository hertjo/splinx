use super::*;
use crate::tex::Typesetter;
use crate::tex::tests::FakeRunner;

fn session() -> Session {
    let mut s = Session::new();
    s.typesetter = Arc::new(Typesetter::new(Some(FakeRunner::new())));
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn text(s: &mut Session, t: &str, y: f64) -> u64 {
    s.execute("text.create", &json!({"x": 10, "y": y, "text": t})).unwrap()["id"].as_u64().unwrap()
}

fn plain(s: &Session, id: u64) -> String {
    match &s.doc().unwrap().doc.node(NodeId(id)).unwrap().kind {
        NodeKind::Text(t) => t.plain_text(),
        _ => panic!("not text"),
    }
}

fn words(r: &Value) -> Vec<String> {
    r["issues"].as_array().unwrap().iter().map(|i| i["word"].as_str().unwrap().to_string()).collect()
}

#[test]
fn checks_text_and_the_text_parts_of_equations() {
    let mut s = session();
    let a = text(&mut s, "A recieve and the the end", 50.0);
    s.execute("equation.create", &json!({"latex": r"\sum_i x_i \quad \text{for evrey } i", "x": 10, "y": 150})).unwrap();
    s.execute("select.none", &json!({})).unwrap();
    let r = s.execute("spell.check", &json!({})).unwrap();
    assert_eq!(r["language"], "en_US");
    assert_eq!(r["checked"], 2);
    assert_eq!(words(&r), vec!["recieve", "the", "evrey"]);
    let first = &r["issues"][0];
    assert_eq!(first["id"], a);
    assert_eq!(first["source"], "text");
    assert_eq!((first["start"].as_u64(), first["end"].as_u64()), (Some(2), Some(9)));
    assert_eq!(first["suggestions"][0]["word"], "receive");
    assert_eq!(r["issues"][1]["kind"], "repeated");
    assert_eq!(r["issues"][2]["source"], "equation");
    // Selection scope: just the text object.
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    assert_eq!(words(&s.execute("spell.check", &json!({"suggestions": 0})).unwrap()), vec!["recieve", "the"]);
    assert_eq!(s.execute("spell.check", &json!({"equations": false, "scope": "document"})).unwrap()["checked"], 1);
}

#[test]
fn change_replaces_one_word_and_checks_what_is_there() {
    let mut s = session();
    let a = text(&mut s, "Teh cat and the the dog", 50.0);
    let bad_word = s.execute("spell.change", &json!({"id": a, "start": 0, "end": 3, "to": "The", "word": "Tex"}));
    assert!(bad_word.is_err());
    let undo = s.doc().unwrap().history.undo.len();
    s.execute("spell.change", &json!({"id": a, "start": 0, "end": 3, "to": "The", "word": "Teh"})).unwrap();
    assert_eq!(plain(&s, a), "The cat and the the dog");
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    // A repeated word: changing its range to "" removes it.
    let r = s.execute("spell.check", &json!({})).unwrap();
    let i = &r["issues"][0];
    assert_eq!(i["kind"], "repeated");
    s.execute("spell.change", &json!({"id": a, "start": i["start"], "end": i["end"], "to": ""})).unwrap();
    assert_eq!(plain(&s, a), "The cat and the dog");
}

#[test]
fn change_all_is_one_undo_step_over_text_and_equations() {
    let mut s = session();
    let a = text(&mut s, "colour, colourful colour", 50.0);
    let b = text(&mut s, "One colour", 90.0);
    let e = s.execute("equation.create", &json!({"latex": r"x \text{ colour}", "x": 10, "y": 150})).unwrap()["id"].as_u64().unwrap();
    s.execute("select.none", &json!({})).unwrap();
    let undo = s.doc().unwrap().history.undo.len();
    let r = s.execute("spell.changeAll", &json!({"word": "colour", "to": "color"})).unwrap();
    assert_eq!(r["count"], 4);
    assert_eq!(plain(&s, a), "color, colourful color");
    assert_eq!(plain(&s, b), "One color");
    let latex = s.doc().unwrap().doc.node(NodeId(e)).unwrap().equation.as_ref().unwrap().latex.clone();
    assert_eq!(latex, r"x \text{ color}");
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(plain(&s, a), "colour, colourful colour");
}

#[test]
fn custom_dictionary_and_ignored_words_pass() {
    let mut s = session();
    text(&mut s, "Splinx renders splats with Gaussians and glyphz", 50.0);
    s.execute("select.none", &json!({})).unwrap();
    let before = words(&s.execute("spell.check", &json!({})).unwrap());
    assert!(before.contains(&"Splinx".to_string()) && before.contains(&"glyphz".to_string()), "{before:?}");
    let r = s.execute("spell.dictionary", &json!({"add": ["Splinx", "splats"]})).unwrap();
    assert_eq!(r["words"], json!(["splats", "Splinx"]));
    assert_eq!(s.prefs.custom_words, vec!["splats", "Splinx"]);
    s.execute("spell.ignore", &json!({"word": "glyphz"})).unwrap();
    let after = words(&s.execute("spell.check", &json!({})).unwrap());
    assert!(!after.iter().any(|w| ["Splinx", "splats", "glyphz"].contains(&w.as_str())), "{after:?}");
    // The user's words are suggested when close.
    let r = s.execute("spell.suggest", &json!({"word": "Splinks"})).unwrap();
    assert!(r["suggestions"].as_array().unwrap().iter().any(|v| v["word"] == "Splinx"), "{r}");
    assert_eq!(s.execute("spell.dictionary", &json!({"remove": "splats"})).unwrap()["words"], json!(["Splinx"]));
    assert!(s.execute("spell.dictionary", &json!({"add": "two words"})).is_err());
    // Resetting the preferences keeps the custom dictionary.
    s.execute("prefs.reset", &json!({})).unwrap();
    assert_eq!(s.prefs.custom_words, vec!["Splinx"]);
}

#[test]
fn languages_from_the_user_folder_and_files() {
    let mut s = session();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("xx_TEST.aff"), "SET UTF-8\nTRY abc\n").unwrap();
    std::fs::write(dir.path().join("xx_TEST.dic"), "2\nfoo\nbar\n").unwrap();
    s.spell.set_user_dir(Some(dir.path().to_string_lossy().to_string()));
    let r = s.execute("spell.languages", &json!({})).unwrap();
    let codes: Vec<&str> = r["languages"].as_array().unwrap().iter().map(|l| l["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["en_US", "xx_TEST"]);
    s.execute("spell.setLanguage", &json!({"language": "xx_TEST"})).unwrap();
    assert_eq!(s.prefs.spelling_language, "xx_TEST");
    text(&mut s, "foo bar baz", 50.0);
    assert_eq!(words(&s.execute("spell.check", &json!({})).unwrap()), vec!["baz"]);
    assert!(s.execute("spell.setLanguage", &json!({"language": "zz"})).is_err());
    // Loaded from anywhere for the session.
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("mine.aff"), "SET UTF-8\n").unwrap();
    std::fs::write(other.path().join("mine.dic"), "1\nbaz\n").unwrap();
    let r = s.execute("spell.loadDictionary", &json!({"aff": other.path().join("mine.aff").to_string_lossy()})).unwrap();
    assert_eq!(r["code"], "mine");
    assert_eq!(words(&s.execute("spell.check", &json!({})).unwrap()), vec!["foo", "bar"]);
    // From text.
    s.execute("spell.loadDictionary", &json!({"affData": "SET UTF-8\n", "dicData": "2\nfoo\nbaz\n", "code": "inline"})).unwrap();
    assert_eq!(words(&s.execute("spell.check", &json!({})).unwrap()), vec!["bar"]);
    assert!(s.execute("spell.loadDictionary", &json!({"affData": "SET UTF-8\n", "dicData": "0\n"})).is_err());
}

#[test]
fn auto_spell_check_toggles_the_preference() {
    let mut s = session();
    assert!(!s.prefs.auto_spell_check);
    assert_eq!(s.execute("spell.auto", &json!({})).unwrap()["on"], true);
    assert!(s.prefs.auto_spell_check);
    assert_eq!(s.execute("spell.auto", &json!({"on": false})).unwrap()["on"], false);
}

#[test]
fn checks_a_string_without_a_document() {
    let mut s = Session::new();
    let r = s.execute("spell.check", &json!({"text": "Ths is fine"})).unwrap();
    assert_eq!(words(&r), vec!["Ths"]);
    assert!(r["issues"][0].get("id").is_none());
    let r = s.execute("spell.check", &json!({"text": r"a \text{wrod} b", "latex": true})).unwrap();
    assert_eq!(words(&r), vec!["wrod"]);
    assert!(s.execute("spell.check", &json!({})).is_err());
}

#[test]
fn auto_check_finds_misspelled_ranges_with_the_users_words() {
    use splinx_tools::MisspelledWords;
    let mut s = session();
    let check = |s: &Session| {
        AutoCheck { state: &s.spell, words: &s.prefs.custom_words, language: &s.prefs.spelling_language }.misspelled("A wrod and Splinx")
    };
    assert_eq!(check(&s), vec![2..6, 11..17]);
    // Cached, and the cache follows the user's words.
    assert_eq!(check(&s), vec![2..6, 11..17]);
    s.execute("spell.dictionary", &json!({"add": "Splinx"})).unwrap();
    assert_eq!(check(&s), vec![2..6]);
    s.execute("spell.ignore", &json!({"word": "wrod"})).unwrap();
    assert!(check(&s).is_empty());
}

#[test]
fn without_a_document_it_checks_text_and_asks_for_it_otherwise() {
    let mut s = Session::new();
    assert_eq!(words(&s.execute("spell.check", &json!({"text": "recieve"})).unwrap()), vec!["recieve"]);
    let e = s.execute("spell.check", &json!({})).unwrap_err();
    assert!(matches!(e, EngineError::BadParams { .. }), "{e}");
    assert!(e.to_string().contains("text"), "{e}");
}
