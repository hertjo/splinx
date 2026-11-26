//! Brush and symbol libraries (Window → Libraries → Brush Libraries, Window → Libraries → Symbol Libraries, and the
//! library buttons of the Brushes and Symbols panels): read-only sets the library panel shows.
//! The built-in ones are drawn in code ([`splinx_brush::libraries`], [`splinx_doc::symbol_libs`]);
//! User Defined ones are the `.sxbrushes` and `.sxsymbols` files of the user library folders
//! ([`super::swatchlib::Libraries`]); Other Library… loads more from files. `*.addFromLibrary`
//! copies brushes or symbols into the document, `*.saveLibrary` writes the document's.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_brush as brush;
pub use splinx_brush::Brush;
use splinx_brush::libraries::{self as blib, builtin_brush_library};
pub use splinx_brush::libraries::{BRUSH_LIBRARIES, BRUSHES_EXT, BrushLibrary};
use splinx_doc::symbol_libs::{self as slib, LibrarySymbol, SYMBOL_LIBRARIES, SYMBOLS_EXT, SymbolLibrary, builtin_symbol_library};
use splinx_doc::{Document, Node, NodeKind, Symbol};
use splinx_geom::Point;

use super::brushsym::{natural_size, normalize, place_xf, set_natural_size};
use super::menucmds::squash;
use super::swatch::str_list;
use super::swatchlib::{LibraryFile, LibraryInfo, stem};
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "brush.libraries",
            "Brush Libraries",
            [],
            None,
            "{} → {libraries: [{id, name, category: \"builtIn\"|\"user\" (User Defined: the .sxbrushes files in the user library folder, rescanned now)|\"loaded\" (brush.loadLibrary), count, path?}], userFolder} every brush library the library panel opens, in menu order",
            always,
            brush_libraries
        ),
        cmd!(
            query "brush.library",
            "Brush Library",
            [],
            None,
            "{library: id or name} → {id, name, category, brushes: [{name, type}]}",
            always,
            brush_get
        ),
        cmd!(
            "brush.addFromLibrary",
            "Add to Brushes",
            ["Window", "Brush Libraries"],
            None,
            "{library: id or name, name? | names?: [brush names] (default: all of it), apply?: false (also apply the first one to the selected paths, as brush.apply)} copy library brushes into the document's Brushes panel as one undo step (with the apply). A brush the document already has (same name and definition) isn't added again; a name taken by another brush gets a number → {library, added: [names in the document], existing: [names], applied?: name}",
            has_doc,
            brush_add
        ),
        cmd!(
            "brush.saveLibrary",
            "Save Brush Library…",
            ["Window", "Brushes"],
            None,
            "{path?, names?: [brush names] (default: all), name?: library name (default: the document's), user?: false (save into the user library folder, listed under User Defined)} save the document's brushes as a .sxbrushes library → {path, count, library?}; without path or user → {data: the file's text, count}",
            has_doc,
            brush_save
        ),
        cmd!(
            query "brush.loadLibrary",
            "Other Library…",
            ["Window", "Brush Libraries"],
            None,
            "{path? | data?: file text | dataBase64?, name?: file name} load a .sxbrushes library, or the brushes of any document Splinx opens, for the library panel (listed until the app quits) → {library: id, name, count}",
            always,
            brush_load
        ),
        cmd!(
            query "symbol.libraries",
            "Symbol Libraries",
            [],
            None,
            "{} → {libraries: [{id, name, category: \"builtIn\"|\"user\" (the .sxsymbols files in the user library folder, rescanned now)|\"loaded\" (symbol.loadLibrary), count, path?}], userFolder} every symbol library the library panel opens, in menu order",
            always,
            symbol_libraries
        ),
        cmd!(
            query "symbol.library",
            "Symbol Library",
            [],
            None,
            "{library: id or name} → {id, name, category, symbols: [{name, size: [w, h]}]}",
            always,
            symbol_get
        ),
        cmd!(
            "symbol.addFromLibrary",
            "Add to Symbols",
            ["Window", "Symbol Libraries"],
            None,
            "{library: id or name, name? | names?: [symbol names] (default: all of it), place?: false (also place an instance of the first one), x?, y? (where; default: the first artboard's centre)} copy library symbols into the document's Symbols panel as one undo step (with the instance). A symbol the document already has (same name and art) isn't added again; a name taken by another symbol gets a number → {library, added, existing, placed?: instance id}",
            has_doc,
            symbol_add
        ),
        cmd!(
            "symbol.saveLibrary",
            "Save Symbol Library…",
            ["Window", "Symbols"],
            None,
            "{path?, names?: [symbol names] (default: all), name?: library name, user?: false (into the user library folder)} save the document's symbols, at their natural size, as a .sxsymbols library → {path, count, library?}; without path or user → {data, count}",
            has_doc,
            symbol_save
        ),
        cmd!(
            query "symbol.loadLibrary",
            "Other Library…",
            ["Window", "Symbol Libraries"],
            None,
            "{path? | data? | dataBase64?, name?} load a .sxsymbols library, or the symbols of any document Splinx opens, for the library panel (listed until the app quits) → {library: id, name, count}",
            always,
            symbol_load
        ),
    ]
}

impl LibraryFile for BrushLibrary {
    const EXTS: &'static [&'static str] = &[BRUSHES_EXT];
    fn read(text: &str, stem: &str) -> std::result::Result<Self, String> {
        blib::read(text, stem)
    }
    fn name(&self) -> &str {
        &self.name
    }
}

impl LibraryFile for SymbolLibrary {
    const EXTS: &'static [&'static str] = &[SYMBOLS_EXT];
    fn read(text: &str, stem: &str) -> std::result::Result<Self, String> {
        slib::read(text, stem)
    }
    fn name(&self) -> &str {
        &self.name
    }
}

/// User Defined and loaded brush libraries.
pub type BrushLibraries = super::swatchlib::Libraries<BrushLibrary>;
/// User Defined and loaded symbol libraries.
pub type SymbolLibraries = super::swatchlib::Libraries<SymbolLibrary>;

fn info(id: &str, name: &str) -> LibraryInfo {
    LibraryInfo { id: id.into(), name: name.into(), category: "builtIn" }
}

/// Every brush library, in menu order: built-in, User Defined, loaded.
pub fn brush_library_infos(s: &Session) -> Vec<LibraryInfo> {
    BRUSH_LIBRARIES.iter().map(|b| info(b.id, b.name)).chain(s.brush_libraries.infos().cloned()).collect()
}

/// Every symbol library, in menu order.
pub fn symbol_library_infos(s: &Session) -> Vec<LibraryInfo> {
    SYMBOL_LIBRARIES.iter().map(|b| info(b.id, b.name)).chain(s.symbol_libraries.infos().cloned()).collect()
}

/// Brush library `key` (an id, or a name in any case).
pub fn brush_library(s: &Session, key: &str) -> Option<(LibraryInfo, Arc<BrushLibrary>)> {
    if let Some(found) = s.brush_libraries.get(key) {
        return Some(found);
    }
    if let Some(b) = BRUSH_LIBRARIES.iter().find(|b| b.id == key) {
        return Some((info(b.id, b.name), builtin_brush_library(key)?));
    }
    let id = brush_library_infos(s).into_iter().find(|l| l.name.eq_ignore_ascii_case(key))?.id;
    brush_library(s, &id)
}

/// Symbol library `key` (an id, or a name in any case).
pub fn symbol_library(s: &Session, key: &str) -> Option<(LibraryInfo, Arc<SymbolLibrary>)> {
    if let Some(found) = s.symbol_libraries.get(key) {
        return Some(found);
    }
    if let Some(b) = SYMBOL_LIBRARIES.iter().find(|b| b.id == key) {
        return Some((info(b.id, b.name), builtin_symbol_library(key)?));
    }
    let id = symbol_library_infos(s).into_iter().find(|l| l.name.eq_ignore_ascii_case(key))?.id;
    symbol_library(s, &id)
}

fn key<'a>(p: &'a Value, cmd: &str, list: &str) -> Result<&'a str> {
    str_param(p, "library").ok_or_else(|| bad(cmd, format!("missing `library` (see {list})")))
}

fn names(p: &Value) -> Vec<String> {
    let mut v = str_list(p, "names");
    v.extend(str_param(p, "name").map(str::to_string));
    let mut seen = std::collections::HashSet::new();
    v.retain(|n| seen.insert(n.clone()));
    v
}

// ---------- brushes ----------

fn brush_libraries(s: &mut Session, _: &Value) -> Result<Value> {
    s.brush_libraries.rescan();
    let libs: Vec<Value> = brush_library_infos(s)
        .into_iter()
        .map(|l| {
            let count = brush_library(s, &l.id).map_or(0, |(_, lib)| lib.len());
            json!({"id": l.id, "name": l.name, "category": l.category, "count": count, "path": s.brush_libraries.path(&l.id)})
        })
        .collect();
    Ok(json!({"libraries": libs, "userFolder": s.brush_libraries.user_dir()}))
}

fn brush_get(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "brush.library";
    let k = key(p, C, "brush.libraries")?;
    let (info, lib) = brush_library(s, k).ok_or_else(|| bad(C, format!("no brush library `{k}` (see brush.libraries)")))?;
    let brushes: Vec<Value> = lib.brushes.iter().map(|b| json!({"name": b.name, "type": b.kind.type_id()})).collect();
    Ok(json!({"id": info.id, "name": info.name, "category": info.category, "brushes": brushes}))
}

fn brush_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "brush.addFromLibrary";
    let k = key(p, C, "brush.libraries")?;
    let (info, lib) = brush_library(s, k).ok_or_else(|| bad(C, format!("no brush library `{k}` (see brush.libraries)")))?;
    let wanted = names(p);
    if let Some(n) = wanted.iter().find(|n| lib.brush(n).is_none()) {
        return Err(bad(C, format!("no brush `{n}` in `{}`", lib.name)));
    }
    let picked: Vec<&Brush> = if wanted.is_empty() { lib.brushes.iter().collect() } else { wanted.iter().filter_map(|n| lib.brush(n)).collect() };
    let have = brush::library(&s.doc()?.doc);
    let (existing, fresh): (Vec<&Brush>, Vec<&Brush>) = picked.iter().partition(|b| have.iter().any(|h| h == **b));
    let undo_before = s.doc()?.history.undo.len();
    let added: Vec<(String, String)> = if fresh.is_empty() {
        vec![]
    } else {
        s.edit("Add to Brushes", |d, _| {
            let mut all = brush::library(d);
            let mut out = vec![];
            for b in fresh {
                let name = unique_name(&b.name, |n| all.iter().any(|x| x.name == n));
                out.push((b.name.clone(), name.clone()));
                all.push(Brush { name, ..b.clone() });
            }
            brush::store(d, &all);
            Ok(out)
        })?
    };
    let doc_name = |lib_name: &str| added.iter().find(|(l, _)| l == lib_name).map_or_else(|| lib_name.to_string(), |(_, n)| n.clone());
    let mut out = json!({
        "library": info.id,
        "added": added.iter().map(|(_, n)| n).collect::<Vec<_>>(),
        "existing": existing.iter().map(|b| &b.name).collect::<Vec<_>>(),
    });
    let has_sel = !s.doc()?.selection.objects.is_empty();
    if let Some(first) = picked.first().map(|b| doc_name(&b.name)).filter(|_| bool_or(p, "apply", false) && has_sel) {
        s.execute("brush.apply", &json!({"name": first}))?;
        squash(s, undo_before, "Add to Brushes");
        out["applied"] = json!(first);
    }
    Ok(out)
}

fn brush_save(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "brush.saveLibrary";
    let st = s.doc()?;
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| stem(&st.title()).to_string(), str::to_string);
    let wanted = str_list(p, "names");
    let all = brush::library(&st.doc);
    if let Some(n) = wanted.iter().find(|n| !all.iter().any(|b| &b.name == *n)) {
        return Err(bad(C, format!("no brush named `{n}`")));
    }
    let brushes: Vec<Brush> = all.into_iter().filter(|b| wanted.is_empty() || wanted.contains(&b.name)).collect();
    if brushes.is_empty() {
        return Err(bad(C, "the document has no brushes to save"));
    }
    let lib = BrushLibrary { name, brushes };
    let mut out = json!({"count": lib.len()});
    s.brush_libraries.write(p, &lib.name, BRUSHES_EXT, blib::write(&lib), &mut out, C)?;
    Ok(out)
}

fn brush_load(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "brush.loadLibrary";
    let (info, lib) = s.brush_libraries.load(p, C, |bytes, file| match std::str::from_utf8(bytes).ok().filter(|t| blib::sniff(t)) {
        Some(t) => blib::read(t, stem(file)).map_err(|e| bad(C, e)),
        None => {
            let doc = super::fileio::load(file, bytes).map_err(|e| bad(C, e.to_string()))?.doc;
            Ok(BrushLibrary { name: stem(file).to_string(), brushes: brush::library(&doc) })
        }
    })?;
    Ok(json!({"library": info.id, "name": info.name, "count": lib.len()}))
}

// ---------- symbols ----------

fn symbol_libraries(s: &mut Session, _: &Value) -> Result<Value> {
    s.symbol_libraries.rescan();
    let libs: Vec<Value> = symbol_library_infos(s)
        .into_iter()
        .map(|l| {
            let count = symbol_library(s, &l.id).map_or(0, |(_, lib)| lib.len());
            json!({"id": l.id, "name": l.name, "category": l.category, "count": count, "path": s.symbol_libraries.path(&l.id)})
        })
        .collect();
    Ok(json!({"libraries": libs, "userFolder": s.symbol_libraries.user_dir()}))
}

fn symbol_get(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "symbol.library";
    let k = key(p, C, "symbol.libraries")?;
    let (info, lib) = symbol_library(s, k).ok_or_else(|| bad(C, format!("no symbol library `{k}` (see symbol.libraries)")))?;
    let symbols: Vec<Value> = lib
        .symbols
        .iter()
        .map(|y| {
            let b = y.art.geometric_bounds();
            json!({"name": y.name, "size": b.map(|b| [b.width(), b.height()])})
        })
        .collect();
    Ok(json!({"id": info.id, "name": info.name, "category": info.category, "symbols": symbols}))
}

/// Art without its ids, to compare two symbols' art.
fn art_key(n: &Node) -> Value {
    fn strip(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.remove("id");
                m.values_mut().for_each(strip);
            }
            Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(n).unwrap_or_default();
    strip(&mut v);
    v
}

/// A document symbol at its natural size, centred on the origin (as libraries keep them).
fn natural_art(d: &Document, y: &Symbol) -> Node {
    let mut art = (*y.art).clone();
    art.transform(place_xf(Point::ZERO, natural_size(d, &y.name)), false);
    art
}

fn symbol_add(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "symbol.addFromLibrary";
    let k = key(p, C, "symbol.libraries")?;
    let (info, lib) = symbol_library(s, k).ok_or_else(|| bad(C, format!("no symbol library `{k}` (see symbol.libraries)")))?;
    let wanted = names(p);
    if let Some(n) = wanted.iter().find(|n| lib.symbol(n).is_none()) {
        return Err(bad(C, format!("no symbol `{n}` in `{}`", lib.name)));
    }
    let picked: Vec<&LibrarySymbol> =
        if wanted.is_empty() { lib.symbols.iter().collect() } else { wanted.iter().filter_map(|n| lib.symbol(n)).collect() };
    // Normalised as symbols are kept; a symbol with the same name and art is there already.
    let mut prepared = vec![];
    for y in &picked {
        let (art, size, _) = normalize(y.art.clone())?;
        prepared.push((y.name.clone(), art, size));
    }
    let d = &s.doc()?.doc;
    let (existing, fresh): (Vec<_>, Vec<_>) =
        prepared.into_iter().partition(|(n, art, _)| d.symbols.iter().any(|x| &x.name == n && art_key(&x.art) == art_key(art)));
    let place = bool_or(p, "place", false);
    let centre = d.artboards.first().map(|a| a.rect.center()).unwrap_or(Point::ZERO);
    let at = Point::new(f64_or(p, "x", centre.x), f64_or(p, "y", centre.y));
    let first = picked.first().map(|y| y.name.clone());
    let parent = s.doc()?.insertion_parent();
    if fresh.is_empty() && !place {
        return Ok(json!({"library": info.id, "added": [], "existing": existing.iter().map(|(n, _, _)| n).collect::<Vec<_>>()}));
    }
    let (added, placed) = s.edit("Add to Symbols", |d, sel| {
        let mut out: Vec<(String, String)> = vec![];
        for (name, art, size) in &fresh {
            let new = unique_name(name, |n| d.symbols.iter().any(|x| x.name == n));
            let art = d.reid(art);
            d.symbols.push(Symbol { name: new.clone(), art: Arc::new(art) });
            set_natural_size(d, &new, Some(*size));
            out.push((name.clone(), new));
        }
        let placed = match first.as_ref().filter(|_| place) {
            Some(f) => {
                let name = out.iter().find(|(l, _)| l == f).map_or_else(|| f.clone(), |(_, n)| n.clone());
                let size = natural_size(d, &name);
                let id = d.alloc_id();
                d.insert(parent, usize::MAX, Node::new(id, NodeKind::SymbolInstance { symbol: name, xf: place_xf(at, size) }))?;
                sel.set([id]);
                Some(id)
            }
            None => None,
        };
        Ok((out, placed))
    })?;
    let mut out = json!({
        "library": info.id,
        "added": added.iter().map(|(_, n)| n).collect::<Vec<_>>(),
        "existing": existing.iter().map(|(n, _, _)| n).collect::<Vec<_>>(),
    });
    if let Some(id) = placed {
        out["placed"] = json!(id.0);
    }
    Ok(out)
}

fn symbol_save(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "symbol.saveLibrary";
    let st = s.doc()?;
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| stem(&st.title()).to_string(), str::to_string);
    let wanted = str_list(p, "names");
    let d = &st.doc;
    if let Some(n) = wanted.iter().find(|n| !d.symbols.iter().any(|y| &y.name == *n)) {
        return Err(bad(C, format!("no symbol named `{n}`")));
    }
    let symbols: Vec<LibrarySymbol> = d
        .symbols
        .iter()
        .filter(|y| wanted.is_empty() || wanted.contains(&y.name))
        .map(|y| LibrarySymbol { name: y.name.clone(), art: natural_art(d, y) })
        .collect();
    if symbols.is_empty() {
        return Err(bad(C, "the document has no symbols to save"));
    }
    let lib = SymbolLibrary { name, symbols };
    let mut out = json!({"count": lib.len()});
    s.symbol_libraries.write(p, &lib.name, SYMBOLS_EXT, slib::write(&lib), &mut out, C)?;
    Ok(out)
}

fn symbol_load(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "symbol.loadLibrary";
    let (info, lib) = s.symbol_libraries.load(p, C, |bytes, file| match std::str::from_utf8(bytes).ok().filter(|t| slib::sniff(t)) {
        Some(t) => slib::read(t, stem(file)).map_err(|e| bad(C, e)),
        None => {
            let doc = super::fileio::load(file, bytes).map_err(|e| bad(C, e.to_string()))?.doc;
            let symbols = doc.symbols.iter().map(|y| LibrarySymbol { name: y.name.clone(), art: natural_art(&doc, y) }).collect();
            Ok(SymbolLibrary { name: stem(file).to_string(), symbols })
        }
    })?;
    Ok(json!({"library": info.id, "name": info.name, "count": lib.len()}))
}

#[cfg(test)]
#[path = "tests_brushsymlib.rs"]
mod tests;
