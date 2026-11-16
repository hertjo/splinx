#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use serde_json::json;

pub(crate) const SAMPLE_BIB: &str = r#"
@string{nat = "Nature"}

% A journal article with accents, braces and a DOI.
@article{smith2021,
  author  = {Smith, Jane and M{\"u}ller, J{\"o}rg and Lee, Kim},
  title   = {Diffusion models for {RNA} and protein design},
  journal = nat,
  year    = {2021},
  month   = may,
  volume  = {600},
  number  = {7889},
  pages   = {123--130},
  doi     = {https://doi.org/10.1038/s41586-021-00001-x},
}

@inproceedings{doe2019,
  author    = {Doe, John and van der Berg, Anna},
  title     = {Attention is not all you need},
  booktitle = {Proceedings of the 33rd Conference on Neural Information Processing Systems ({NeurIPS})},
  year      = 2019,
  pages     = {1--10},
  publisher = {Curran Associates},
  address   = {Vancouver, Canada},
}

@misc{garcia2023,
  author        = {Garc{\'\i}a, Mar{\'\i}a and {The Splinx Consortium}},
  title         = {Fast {CSL} formatting for figures},
  year          = {2023},
  eprint        = {2301.01234},
  archivePrefix = {arXiv},
  primaryClass  = {cs.DL},
}

@book{knuth1984,
  author    = {Knuth, Donald E.},
  title     = {The {\TeX}book},
  publisher = {Addison-Wesley},
  address   = {Reading, MA},
  year      = {1984},
}
"#;

pub(crate) fn sample() -> Vec<Item> {
    bibtex::parse(SAMPLE_BIB).unwrap().0
}

fn by_key<'a>(items: &'a [Item], k: &str) -> &'a Item {
    items.iter().find(|i| i["id"] == k).unwrap()
}

#[test]
fn bibtex_reads_accents_braces_misc_inproceedings_and_dois() {
    let (items, warnings) = bibtex::parse(SAMPLE_BIB).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(items.len(), 4);
    let a = by_key(&items, "smith2021");
    assert_eq!(a["type"], "article-journal");
    assert_eq!(a["container-title"], "Nature");
    assert_eq!(a["author"][1]["family"], "Müller");
    assert_eq!(a["author"][1]["given"], "Jörg");
    assert_eq!(a["DOI"], "10.1038/s41586-021-00001-x");
    assert_eq!(a["issue"], "7889");
    assert_eq!(a["page"], "123-130");
    assert_eq!(a["issued"], json!({"date-parts": [[2021, 5]]}));
    assert_eq!(a["title"], "Diffusion models for <span class=\"nocase\">RNA</span> and protein design");
    let p = by_key(&items, "doe2019");
    assert_eq!(p["type"], "paper-conference");
    assert_eq!(p["author"][1], json!({"family": "Berg", "given": "Anna", "non-dropping-particle": "van der"}));
    assert!(p["container-title"].as_str().unwrap().contains("NeurIPS"));
    assert_eq!(p["publisher-place"], "Vancouver, Canada");
    let m = by_key(&items, "garcia2023");
    assert_eq!(m["type"], "article");
    assert_eq!(m["author"][0]["family"], "García");
    assert_eq!(m["author"][0]["given"], "María");
    assert_eq!(m["author"][1], json!({"literal": "The Splinx Consortium"}));
    assert_eq!(m["number"], "arXiv:2301.01234");
    assert_eq!(m["DOI"], "10.48550/arXiv.2301.01234");
    assert_eq!(m["publisher"], "arXiv");
    let b = by_key(&items, "knuth1984");
    assert_eq!(b["type"], "book");
    assert_eq!(b["issued"], json!({"date-parts": [[1984]]}));
}

#[test]
fn a_broken_entry_leaves_the_others() {
    let src =
        format!("{SAMPLE_BIB}\n@article{{broken, title = {{Unclosed, year = 2020\n\n@book{{ok2020, title={{Fine}}, author={{Ok, A.}}, year=2020}}\n");
    let (items, warnings) = bibtex::parse(&src).unwrap();
    assert!(items.iter().any(|i| i["id"] == "ok2020"), "{items:?}");
    assert!(items.iter().any(|i| i["id"] == "smith2021"));
    assert!(!warnings.is_empty());
    assert!(bibtex::parse("no entries here").is_err());
}

#[test]
fn csl_json_reads_arrays_objects_and_gives_keys() {
    let (items, w) = csl_json::parse(
        r#"[{"type":"book","title":"A","author":[{"family":"Ng","given":"A"}],"issued":{"date-parts":[["2020"]]}},
        {"id":"x","title":"B"},{"id":"x","title":"C"}, 3]"#,
    )
    .unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["id"], "ng2020");
    assert_eq!(items[1]["type"], "document");
    assert_eq!(items[2]["id"], "xa");
    assert_eq!(w.len(), 2, "{w:?}");
    // One object, and parse_any telling the formats apart.
    assert_eq!(parse_any(r#"{"id":"k","type":"book","title":"T"}"#).unwrap().0.len(), 1);
    assert_eq!(parse_any(SAMPLE_BIB).unwrap().0.len(), 4);
}

#[test]
fn prepare_cleans_dates_markup_and_odd_values() {
    let it: Item = serde_json::from_value(json!({
        "id": "r", "type": "nonsense", "title": "On <i>E. coli</i> and <span class=\"nocase\">pH</span> in mRNA",
        "issued": {"date-parts": [[2020, 1], [2021, 3]]}, "author": ["Plato", {"given": "Only"}, {"family": "F", "x": 1}],
        "volume": 3, "flag": true, "categories": ["a"]
    }))
    .unwrap();
    let (item, protect) = csl_json::prepare(&it).unwrap();
    let v = serde_json::to_value(&item).unwrap();
    assert_eq!(v["type"], "document");
    assert_eq!(v["title"], "On E. coli and pH in mRNA");
    assert_eq!(csl_json::clean_date(&it["issued"]), Some(json!({"date-parts": [[2020, 1]]})));
    assert_eq!(csl_json::clean_date(&json!({"raw": "2019-04-02/2019-05-01"})), Some(json!({"date-parts": [[2019, 4, 2]]})));
    assert_eq!(csl_json::clean_date(&json!("May 2018")), Some(json!({"date-parts": [[2018, 5]]})));
    assert!(v.get("issued").is_some());
    assert_eq!(v["author"][0], json!({"literal": "Plato"}));
    assert_eq!(v["author"][1], json!({"literal": "Only"}));
    assert_eq!(v["author"][2]["family"], "F");
    assert!(v.get("flag").is_none() && v.get("categories").is_none());
    assert!(protect.contains(&"pH".to_string()) && protect.contains(&"mRNA".to_string()), "{protect:?}");
}

#[test]
fn dois_are_recognised() {
    assert_eq!(doi::normalize("https://doi.org/10.1038/nature14539").as_deref(), Some("10.1038/nature14539"));
    assert_eq!(doi::normalize("doi:10.1103/PhysRevLett.116.061102.").as_deref(), Some("10.1103/PhysRevLett.116.061102"));
    assert_eq!(doi::normalize("not a doi"), None);
    assert_eq!(doi::normalize("10.12/"), None);
    let fetched = json!({"type": "article-journal", "title": ["Deep learning"], "author": [{"family": "LeCun", "given": "Yann"}],
        "issued": {"date-parts": [[2015, 5, 27]]}, "reference": [1, 2], "indexed": {}, "container-title": "Nature"});
    let it = doi::clean_fetched(fetched, "10.1038/nature14539").unwrap();
    assert_eq!(it["id"], "lecun2015");
    assert_eq!(it["title"], "Deep learning");
    assert!(it.get("reference").is_none() && it.get("indexed").is_none());
}

fn fmt(style: &str, citations: &[Vec<String>]) -> Formatted {
    let items = sample();
    format(&Request {
        items: &items,
        style: &StyleChoice::Named(style.into()),
        locale: "",
        citations,
        order: &[],
        numbering: Numbering::Appearance,
        list: ListScope::Cited,
    })
    .unwrap()
}

fn keys(k: &[&str]) -> Vec<String> {
    k.iter().map(|s| s.to_string()).collect()
}

fn cites() -> Vec<Vec<String>> {
    vec![keys(&["doe2019"]), keys(&["doe2019", "smith2021", "knuth1984"]), keys(&["smith2021"])]
}

fn lines(f: &Formatted) -> Vec<String> {
    f.references.iter().map(|r| format!("{} {}", plain(&r.label), plain(&r.body)).trim().to_string()).collect()
}

fn texts(f: &Formatted) -> Vec<String> {
    f.citations.iter().map(|c| plain(c)).collect()
}

#[test]
fn numeric_style_known_good() {
    let f = fmt("numeric", &cites());
    assert_eq!(texts(&f), ["[1]", "[1–3]", "[2]"]);
    assert_eq!(
        lines(&f),
        [
            "[1] Doe J, van der Berg A. Attention is not all you need. In Proceedings of the 33rd Conference on Neural Information Processing Systems (NeurIPS). Vancouver, Canada: Curran Associates; 2019. pp. 1–10.",
            "[2] Smith J, Müller J, Lee K. Diffusion models for RNA and protein design. Nature. 2021;600(7889):123–130.",
            "[3] Knuth DE. The TeXbook. Reading, MA: Addison-Wesley; 1984.",
        ]
    );
}

#[test]
fn apa_style_known_good() {
    let f = fmt("apa", &cites());
    assert_eq!(texts(&f), ["(Doe & van der Berg, 2019)", "(Doe & van der Berg, 2019; Knuth, 1984; Smith et al., 2021)", "(Smith et al., 2021)"]);
    assert!(f.hanging);
    assert_eq!(
        lines(&f),
        [
            "Doe, J., & van der Berg, A. (2019). Attention is not all you need. Proceedings of the 33rd Conference on Neural Information Processing Systems (NeurIPS), 1–10.",
            "Knuth, D. E. (1984). The TeXbook. Addison-Wesley.",
            "Smith, J., Müller, J., & Lee, K. (2021). Diffusion models for RNA and protein design. Nature, 600(7889), 123–130. https://doi.org/10.1038/s41586-021-00001-x",
        ]
    );
    // Journal and book titles in italics.
    let knuth = &f.references[1].body;
    assert!(knuth.iter().any(|p| p.italic && p.text == "The TeXbook"), "{knuth:?}");
}

#[test]
fn nature_style_known_good() {
    let f = fmt("nature", &cites());
    assert_eq!(texts(&f), ["1", "1–3", "2"]);
    assert!(f.superscript());
    assert_eq!(
        lines(&f),
        [
            "1. Doe, J. & van der Berg, A. Attention is not all you need. in Proceedings of the 33rd Conference on Neural Information Processing Systems (NeurIPS) 1–10 (Curran Associates, Vancouver, Canada, 2019).",
            "2. Smith, J., Müller, J. & Lee, K. Diffusion models for RNA and protein design. Nature 600, 123–130 (2021).",
            "3. Knuth, D. E. The TeXbook. (Addison-Wesley, Reading, MA, 1984).",
        ]
    );
}

#[test]
fn ieee_style_known_good() {
    let f = fmt("ieee", &cites());
    assert_eq!(texts(&f), ["[1]", "[1], [2], [3]", "[2]"]);
    assert_eq!(
        lines(&f),
        [
            "[1] J. Doe and A. van der Berg, “Attention is not all you need,” in Proceedings of the 33rd Conference on Neural Information Processing Systems (NeurIPS), Vancouver, Canada: Curran Associates, 2019, pp. 1–10.",
            "[2] J. Smith, J. Müller, and K. Lee, “Diffusion models for RNA and protein design,” Nature, vol. 600, no. 7889, pp. 123–130, May 2021, doi: 10.1038/s41586-021-00001-x.",
            "[3] D. E. Knuth, The TeXbook. Reading, MA: Addison-Wesley, 1984.",
        ]
    );
}

#[test]
fn numbering_follows_first_appearance_and_reordering() {
    let f = fmt("numeric", &[keys(&["knuth1984"]), keys(&["smith2021", "knuth1984"])]);
    assert_eq!(texts(&f), ["[1]", "[1,2]"]);
    assert_eq!(f.references[0].key, "knuth1984");
    // Cited the other way round, the numbers follow.
    let f = fmt("numeric", &[keys(&["smith2021"]), keys(&["smith2021", "knuth1984"])]);
    assert_eq!(texts(&f), ["[1]", "[1,2]"]);
    assert_eq!(f.references[0].key, "smith2021");
    // Alphabetical numbering and a fixed order (a deck's .bbl).
    let items = sample();
    let req = |numbering, order: &[String]| {
        format(&Request {
            items: &items,
            style: &StyleChoice::Named("numeric".into()),
            locale: "",
            citations: &[keys(&["smith2021"]), keys(&["doe2019"])],
            order,
            numbering,
            list: ListScope::Cited,
        })
        .unwrap()
    };
    let f = req(Numbering::Alphabetical, &[]);
    assert_eq!(texts(&f), ["[2]", "[1]"]);
    let order = keys(&["knuth1984", "doe2019", "smith2021"]);
    let f = req(Numbering::Appearance, &order);
    assert_eq!(texts(&f), ["[3]", "[2]"]);
    // Only the cited works are listed, in their numbers' order.
    assert_eq!(f.references.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["doe2019", "smith2021"]);
}

#[test]
fn unknown_keys_and_whole_lists() {
    let f = fmt("numeric", &[keys(&["nope"]), keys(&["smith2021"])]);
    assert_eq!(texts(&f), ["", "[1]"]);
    assert_eq!(f.missing, ["nope"]);
    let items = sample();
    let f = format(&Request {
        items: &items,
        style: &StyleChoice::Named("apa".into()),
        locale: "",
        citations: &[],
        order: &[],
        numbering: Numbering::Appearance,
        list: ListScope::All,
    })
    .unwrap();
    assert_eq!(f.references.len(), 4);
}

#[test]
fn locales_and_style_choices() {
    let items = sample();
    let f = format(&Request {
        items: &items,
        style: &StyleChoice::Named("chicago-author-date".into()),
        locale: "de-DE",
        citations: &[keys(&["doe2019"])],
        order: &[],
        numbering: Numbering::Appearance,
        list: ListScope::Cited,
    })
    .unwrap();
    assert_eq!(texts(&f), ["(Doe und van der Berg 2019)"]);
    assert!(has_locale("de-DE") && has_locale("fr") && !has_locale("xx-YY"));
    assert_eq!(style_kind(&StyleChoice::Named("chicago-author-date".into())), StyleKind::AuthorDate);
    assert_eq!(style_kind(&StyleChoice::Named("american-medical-association".into())), StyleKind::Superscript);
    assert!(format(&Request { style: &StyleChoice::Named("nope".into()), ..base(&items) }).is_err());
    assert!(check_csl("<xml/>").is_err());
    assert!(bundled_styles().len() > 50);
}

const NO_STYLE: &StyleChoice = &StyleChoice::Named(String::new());

fn base(items: &[Item]) -> Request<'_> {
    Request { items, style: NO_STYLE, locale: "", citations: &[], order: &[], numbering: Numbering::Appearance, list: ListScope::Cited }
}

#[test]
fn search_finds_by_author_year_and_title() {
    let items = sample();
    let hit = |q: &str| search(&items, q).into_iter().map(|i| items[i]["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(hit("müller"), ["smith2021"]);
    assert_eq!(hit("2019 attention"), ["doe2019"]);
    assert_eq!(hit("knuth"), ["knuth1984"]);
    assert_eq!(hit("design").len(), 1);
    assert_eq!(hit("").len(), 4);
}
