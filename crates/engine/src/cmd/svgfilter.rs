//! Effect › SVG Filters: the SVG filters a document holds (`svgFilter.list`, `define`, `delete`,
//! `import`) and applying one to objects as a live `svg.filter` effect (`svgFilter.apply`).
//!
//! Every document lists the default filters ([`effects::svg_filter::DEFAULT_FILTERS`]) and its own
//! ([`Document::svg_filters`]); a filter of the document with a default's name stands in the
//! default's place. An applied effect carries the filter's code: it draws the same in another
//! document, and deleting the document's filter leaves it as it is. Redefining a filter
//! (`svgFilter.define` with `replace`) updates the effects that name it.

use serde_json::{Value, json};
use splinx_doc::{Document, Effect, NodeId, SvgFilter};
use splinx_render::effects::SVG_FILTER;
use splinx_render::effects::svg_filter::{self, DEFAULT_FILTERS, default_filter};

use super::*;

/// Most filters a document holds.
pub const MAX_FILTERS: usize = 256;

/// Largest SVG file `svgFilter.import` reads.
const MAX_IMPORT_BYTES: usize = 16 << 20;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "svgFilter.list",
            "SVG Filters",
            [],
            None,
            "{} → {filters: [{name, xml, default: bool (a default filter, or the document's filter in its place), inDocument: bool}…]} every filter Effect › SVG Filters lists: the defaults first (Splinx's own set: blurs, shadows, glow, neon, outline, bevel, emboss, rough edges, ripple, grain, grayscale, sepia, posterize, invert, hue shift), then the document's other filters in the order they were added",
            always,
            list
        ),
        cmd!(
            "svgFilter.define",
            "New SVG Filter",
            [],
            None,
            "{xml: one SVG <filter> element (at most 64 KB and 64 primitives; its id is its name), name?: the name (default: the element's id), replace?: the name of the filter it replaces} add a filter to the document, or replace one, as one undo step; with replace, every svg.filter effect naming it draws the new code (a default's name adds the document's own version, which then stands in its place); a name the document already has is refused unless it is replace → {name, filters}",
            has_doc,
            define
        ),
        cmd!(
            "svgFilter.delete",
            "Delete SVG Filter",
            [],
            None,
            "{name} remove the document's filter `name`, as one undo step; effects that use it keep drawing with their own copy of the code, and a default of that name is listed again → {filters}",
            has_doc,
            delete
        ),
        cmd!(
            "svgFilter.import",
            "Import SVG Filter…",
            ["Effect", "SVG Filters"],
            None,
            "{path?|svg?: SVG text} add the <filter> elements of an SVG file (at most 16 MB) to the document's filters, as one undo step; a name the document already has gets a number; filters Splinx can't read are left out → {added: [names…], skipped: count, filters}",
            has_doc,
            import
        ),
        cmd!(
            "svgFilter.apply",
            "Apply SVG Filter",
            [],
            None,
            "{name?: a filter of svgFilter.list (default \"Soft Blur\"), xml?: a <filter> element to apply instead (not added to the document), scale?: pt per filter user unit (1), origin?: [x, y] pt, ids?, item?, index?: replace the svg.filter effect at that index instead of adding one} apply an SVG filter to the selection or ids as a live svg.filter effect (the effect carries the filter's code), like effect.apply → {ids, index, item}",
            has_selection,
            apply
        ),
    ]
}

/// Every filter the lists show for `d`: (filter, is it in a default's place, does the document hold it).
pub fn listed(d: &Document) -> Vec<(SvgFilter, bool, bool)> {
    let held = |name: &str| d.svg_filters.iter().find(|f| f.name == name);
    let mut out: Vec<(SvgFilter, bool, bool)> = DEFAULT_FILTERS
        .iter()
        .map(|f| match held(f.name) {
            Some(own) => (own.clone(), true, true),
            None => (SvgFilter { name: f.name.into(), xml: f.xml.into() }, true, false),
        })
        .collect();
    out.extend(d.svg_filters.iter().filter(|f| default_filter(&f.name).is_none()).map(|f| (f.clone(), false, true)));
    out
}

/// The code of filter `name` as `d` lists it.
pub fn code_of(d: Option<&Document>, name: &str) -> Option<String> {
    d.and_then(|d| d.svg_filters.iter().find(|f| f.name == name)).map(|f| f.xml.clone()).or_else(|| default_filter(name).map(|f| f.xml.to_string()))
}

fn filters_json(d: &Document) -> Value {
    json!(
        listed(d)
            .into_iter()
            .map(|(f, default, held)| json!({"name": f.name, "xml": f.xml, "default": default, "inDocument": held}))
            .collect::<Vec<_>>()
    )
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let empty = Document::new(1.0, 1.0);
    let d = s.doc().map(|d| &*d.doc).unwrap_or(&empty);
    Ok(json!({ "filters": filters_json(d) }))
}

/// `svg.filter` parameters `p` made complete: `xml` from the filter called `name` (the document's,
/// else a default) when absent, checked when given. Errors name `cmd`.
pub(crate) fn resolve(d: Option<&Document>, p: &mut Value, cmd: &str) -> Result<()> {
    if !p.is_object() {
        *p = json!({});
    }
    match p.get("xml").and_then(Value::as_str) {
        Some(xml) => {
            let name = svg_filter::check(xml).map_err(|e| bad(cmd, e))?;
            if p.get("name").and_then(Value::as_str).is_none() {
                p["name"] = json!(name);
            }
        }
        None => {
            let name = p.get("name").and_then(Value::as_str).unwrap_or("Soft Blur").to_string();
            let xml = code_of(d, &name).ok_or_else(|| bad(cmd, format!("no SVG filter `{name}` (see svgFilter.list)")))?;
            p["name"] = json!(name);
            p["xml"] = json!(xml);
        }
    }
    Ok(())
}

/// The objects with an `svg.filter` effect naming `name` (on the object or a fill or stroke).
fn users(d: &Document, name: &str) -> Vec<NodeId> {
    let names = |fx: &[Effect]| fx.iter().any(|e| e.id == SVG_FILTER && e.params.get("name").and_then(Value::as_str) == Some(name));
    let mut v = vec![];
    d.walk(|n| {
        if names(&n.appearance.effects) || n.appearance.items.iter().any(|i| names(i.effects())) {
            v.push(n.id);
        }
    });
    v
}

fn define(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svgFilter.define";
    let xml = str_param(p, "xml").ok_or_else(|| bad(C, "missing `xml` (one <filter> element)"))?;
    let read = svg_filter::check(xml).map_err(|e| bad(C, e))?;
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map_or(read, str::to_string);
    let replace = str_param(p, "replace").map(str::to_string);
    let xml = svg_filter::with_name(xml, &name).ok_or_else(|| bad(C, "not a <filter> element"))?;
    let d = &s.doc()?.doc;
    let held = |n: &str| d.svg_filters.iter().any(|f| f.name == n);
    if let Some(r) = &replace
        && !held(r)
        && default_filter(r).is_none()
    {
        return Err(bad(C, format!("no SVG filter `{r}` to replace")));
    }
    if replace.as_deref() != Some(name.as_str()) && held(&name) {
        return Err(bad(C, format!("the document has a filter named `{name}` already")));
    }
    if replace.as_deref().is_none_or(|r| !held(r)) && d.svg_filters.len() >= MAX_FILTERS {
        return Err(bad(C, format!("a document holds at most {MAX_FILTERS} SVG filters")));
    }
    let label = if replace.is_some() { "Edit SVG Filter" } else { "New SVG Filter" };
    s.edit(label, |d, _| {
        let new = SvgFilter { name: name.clone(), xml: xml.clone() };
        match replace.as_deref().and_then(|r| d.svg_filters.iter().position(|f| f.name == r)) {
            Some(i) => d.svg_filters[i] = new,
            None => d.svg_filters.push(new),
        }
        if let Some(r) = &replace {
            for id in users(d, r) {
                let Some(n) = d.node_mut(id) else { continue };
                let update = |fx: &mut Vec<Effect>| {
                    for e in fx.iter_mut().filter(|e| e.id == SVG_FILTER && e.params.get("name").and_then(Value::as_str) == Some(r.as_str())) {
                        e.params["name"] = json!(name);
                        e.params["xml"] = json!(xml);
                    }
                };
                update(&mut n.appearance.effects);
                for item in &mut n.appearance.items {
                    update(item.effects_mut());
                }
            }
        }
        Ok(())
    })?;
    Ok(json!({ "name": name, "filters": filters_json(&s.doc()?.doc) }))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svgFilter.delete";
    let name = str_param(p, "name").ok_or_else(|| bad(C, "missing `name`"))?.to_string();
    if !s.doc()?.doc.svg_filters.iter().any(|f| f.name == name) {
        let why = if default_filter(&name).is_some() { "default filters can't be deleted" } else { "the document has no such filter" };
        return Err(bad(C, format!("`{name}`: {why}")));
    }
    s.edit("Delete SVG Filter", |d, _| {
        d.svg_filters.retain(|f| f.name != name);
        Ok(())
    })?;
    Ok(json!({ "filters": filters_json(&s.doc()?.doc) }))
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svgFilter.import";
    let text = match (str_param(p, "svg"), str_param(p, "path")) {
        (Some(t), _) => t.to_string(),
        (None, Some(path)) => {
            let bytes = super::fileio::read_file(path)?;
            if bytes.len() > MAX_IMPORT_BYTES {
                return Err(bad(C, "the file is larger than 16 MB"));
            }
            String::from_utf8(bytes).map_err(|_| bad(C, format!("{path}: not an SVG text file")))?
        }
        (None, None) => return Err(bad(C, "give `path` or `svg`")),
    };
    let room = MAX_FILTERS.saturating_sub(s.doc()?.doc.svg_filters.len());
    let (found, skipped) = svg_filter::filters_of(&text, room).map_err(|e| bad(C, e))?;
    if found.is_empty() {
        return Err(bad(C, "the file has no <filter> element Splinx reads"));
    }
    let added = s.edit("Import SVG Filter", |d, _| {
        let mut added = vec![];
        for (name, xml) in found {
            let name = unique_name(&name, |n| d.svg_filters.iter().any(|f| f.name == n));
            let xml = svg_filter::with_name(&xml, &name).unwrap_or(xml);
            d.svg_filters.push(SvgFilter { name: name.clone(), xml });
            added.push(name);
        }
        Ok(added)
    })?;
    Ok(json!({ "added": added, "skipped": skipped, "filters": filters_json(&s.doc()?.doc) }))
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "svgFilter.apply";
    let mut params = json!({});
    for k in ["name", "xml", "scale", "origin"] {
        if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
            params[k] = v.clone();
        }
    }
    resolve(s.doc().ok().map(|d| &*d.doc), &mut params, C)?;
    let mut q = json!({ "effect": SVG_FILTER, "params": params });
    for k in ["ids", "id", "item", "target"] {
        if let Some(v) = p.get(k) {
            q[k] = v.clone();
        }
    }
    match p.get("index").and_then(Value::as_u64) {
        Some(i) => {
            q["index"] = json!(i);
            super::effectcmd::set_params(s, &q)
        }
        None => super::effectcmd::apply(s, &q),
    }
}
