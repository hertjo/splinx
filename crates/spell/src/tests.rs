use super::*;

fn en() -> Arc<Speller> {
    bundled("en_US").expect("bundled en_US")
}

fn issues(text: &str) -> Vec<(String, &'static str)> {
    check(&en(), text, Options::default(), &|_| false).into_iter().map(|i| (i.word, i.kind.as_str())).collect()
}

#[test]
fn checks_words_with_the_bundled_dictionary() {
    let sp = en();
    for w in ["the", "The", "colour's", "running", "Parisian", "don't", "don\u{2019}t", "doesn't"] {
        assert!(sp.check(w) || w == "colour's", "{w}");
    }
    assert!(!sp.check("teh"));
    assert_eq!(issues("Teh quick brown fox jumpd over the lazy dog."), vec![("Teh".into(), "misspelled"), ("jumpd".into(), "misspelled")]);
}

#[test]
fn skips_numbers_links_acronyms_and_mixed_case() {
    assert!(issues("SVG 3D x_1 https://exmaple.org mail@exmaple.org iPhone a b c").is_empty());
    let strict = Options { ignore_uppercase: false, ..Options::default() };
    assert_eq!(check(&en(), "QWZX", strict, &|_| false).len(), 1);
}

#[test]
fn finds_repeated_words_with_a_range_that_removes_them() {
    let text = "It is the the best.";
    let is = check(&en(), text, Options::default(), &|_| false);
    assert_eq!(is.len(), 1);
    assert_eq!(is[0].kind, IssueKind::Repeated);
    let mut fixed = text.to_string();
    fixed.replace_range(is[0].range.clone(), "");
    assert_eq!(fixed, "It is the best.");
}

#[test]
fn known_words_are_not_reported() {
    let is = check(&en(), "Splinx draws figures", Options::default(), &|w| w == "Splinx");
    assert!(is.is_empty());
}

#[test]
fn suggestions_are_ranked_by_edit_distance() {
    let s = en().suggest("teh", &[], 5);
    assert_eq!(s.first().map(|s| s.word.as_str()), Some("the"), "{s:?}");
    assert!(s.windows(2).all(|w| w[0].distance <= w[1].distance));
    // Capitalised, and with "Eh" as close as "The": the first letter decides.
    assert_eq!(en().suggest("Teh", &[], 3)[0].word, "The");
    let s = en().suggest("recieve", &[], 3);
    assert_eq!(s[0].word, "receive");
    // The user's words join when close.
    let s = en().suggest("Splinks", &["Splinx", "Unrelated"], 8);
    assert!(s.iter().any(|s| s.word == "Splinx"), "{s:?}");
    assert!(!s.iter().any(|s| s.word == "Unrelated"));
}

#[test]
fn damerau_levenshtein() {
    assert_eq!(edit_distance("teh", "the"), 1);
    assert_eq!(edit_distance("kitten", "sitting"), 3);
    assert_eq!(edit_distance("", "abc"), 3);
    assert_eq!(edit_distance("Abc", "abc"), 0);
    assert_eq!(edit_distance("ca", "abc"), 3);
}

#[test]
fn latex_text_parts() {
    let src = r"\int_0^1 f(x)\,dx \quad\text{for evrey } x \in \mathrm{dom} \textbf{and \alpha{} $y$ smoth}";
    let ws: Vec<&str> = latex_words(src).iter().map(|w| &src[w.range.clone()]).collect();
    assert_eq!(ws, vec!["for", "evrey", "and", "smoth"]);
    let is: Vec<String> = check_latex(&en(), src, Options::default(), &|_| false).into_iter().map(|i| i.word).collect();
    assert_eq!(is, vec!["evrey", "smoth"]);
}

#[test]
fn reads_latin1_dictionaries() {
    let aff = b"SET ISO8859-1\nTRY e\n";
    let dic = b"2\ncaf\xe9\nna\xefve\n";
    let sp = Speller::from_bytes("xx", "Test", aff, dic).unwrap();
    assert!(sp.check("café"));
    assert!(sp.check("naïve"));
    assert!(!sp.check("cafe"));
    assert!(Speller::from_bytes("xx", "Test", b"SET KOI8-R\n", b"0\n").is_err());
}

#[test]
fn words_split_on_hyphens_and_trim_quotes() {
    let ws: Vec<String> = words("'well-known' rock\u{2019}n\u{2019}roll (e.g.)").into_iter().map(|w| w.text).collect();
    assert_eq!(ws, vec!["well", "known", "rock\u{2019}n\u{2019}roll", "e", "g"]);
}
