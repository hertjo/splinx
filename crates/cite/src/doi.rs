//! DOIs: recognising them, and fetching a work's metadata from doi.org.
//!
//! Fetching happens only when the user asks for it (Add by DOI): doi.org answers with CSL-JSON
//! (content negotiation, served by Crossref, DataCite or mEDRA). Everything else works offline.

use serde_json::Value;

use crate::Item;
use crate::csl_json::{DATE_VARS, NAME_VARS, suggest_key};

/// The CSL variables kept from fetched metadata (registries send much more).
const KEEP: [&str; 32] = [
    "type",
    "title",
    "title-short",
    "container-title",
    "container-title-short",
    "collection-title",
    "volume",
    "issue",
    "page",
    "number",
    "edition",
    "publisher",
    "publisher-place",
    "genre",
    "event-title",
    "event-place",
    "DOI",
    "ISBN",
    "ISSN",
    "URL",
    "language",
    "note",
    "medium",
    "archive",
    "source",
    "version",
    "status",
    "section",
    "chapter-number",
    "number-of-pages",
    "original-title",
    "references",
];

/// A DOI in canonical form (`10.xxxx/…`, lower-case prefix kept as given) from a DOI, a `doi:`
/// reference or a doi.org URL; None when there is none.
pub fn normalize(s: &str) -> Option<String> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    let start = lower.find("10.")?;
    let doi = s[start..].trim().trim_end_matches(['.', ',', ';', ')', ']']);
    let (prefix, suffix) = doi.split_once('/')?;
    let ok_prefix = prefix.len() > 3 && prefix[3..].chars().all(|c| c.is_ascii_digit() || c == '.');
    if !ok_prefix || suffix.is_empty() || doi.chars().any(char::is_whitespace) || doi.len() > 512 {
        return None;
    }
    Some(doi.to_string())
}

/// Clean metadata fetched for a DOI into an item: CSL variables only, an id from the first author
/// and year, and `DOI` set.
pub fn clean_fetched(v: Value, doi: &str) -> Result<Item, String> {
    let Value::Object(o) = v else { return Err("doi.org sent no metadata for this DOI".into()) };
    let mut it = Item::new();
    for (k, v) in o {
        let keep = (KEEP.contains(&k.as_str()) && k != "references") || NAME_VARS.contains(&k.as_str()) || DATE_VARS.contains(&k.as_str());
        if !keep {
            continue;
        }
        // Registries send some titles as one-element lists.
        let v = match v {
            Value::Array(a) if !NAME_VARS.contains(&k.as_str()) => match a.into_iter().next() {
                Some(first) => first,
                None => continue,
            },
            v => v,
        };
        it.insert(k, v);
    }
    if !it.contains_key("title") {
        return Err("doi.org sent metadata without a title".into());
    }
    it.insert("DOI".into(), Value::String(doi.to_string()));
    let key = suggest_key(&it);
    it.insert("id".into(), Value::String(key));
    if !it.get("type").is_some_and(Value::is_string) {
        it.insert("type".into(), "article-journal".into());
    }
    Ok(it)
}

/// Fetch the metadata of `doi` from doi.org (blocking; up to 20 s).
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch(doi: &str) -> Result<Item, String> {
    let doi = normalize(doi).ok_or_else(|| format!("`{doi}` is not a DOI (they start with 10.)"))?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .http_status_as_error(false)
        .user_agent("Splinx (https://github.com/hertjo/splinx)")
        .build()
        .into();
    let url = format!("https://doi.org/{doi}");
    let resp =
        agent.get(&url).header("Accept", "application/vnd.citationstyles.csl+json").call().map_err(|e| format!("couldn't reach doi.org: {e}"))?;
    let status = resp.status().as_u16();
    if status == 404 {
        return Err(format!("doi.org doesn't know the DOI {doi}"));
    }
    if status >= 400 {
        return Err(format!("doi.org answered with an error ({status})"));
    }
    let body = resp.into_body().with_config().limit(4 << 20).read_to_string().map_err(|e| format!("couldn't read the answer from doi.org: {e}"))?;
    let v: Value = serde_json::from_str(&body).map_err(|_| "doi.org didn't send CSL-JSON for this DOI".to_string())?;
    clean_fetched(v, &doi)
}

/// Fetching needs the network, which the web build doesn't reach directly.
#[cfg(target_arch = "wasm32")]
pub fn fetch(_doi: &str) -> Result<Item, String> {
    Err("adding by DOI isn't available in the web app: paste the reference as BibTeX".into())
}
