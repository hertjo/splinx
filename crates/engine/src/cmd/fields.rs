//! Live fields, set again after every edit ([`refresh`], called by `Session::edit`): citation
//! labels and the reference lists, footnote marks and the notes they collect, and numbered lists
//! that continue another list's numbering.
//!
//! Numbering follows reading order: by artboard (in the Artboards panel's order), then top to
//! bottom and left to right, objects off every artboard last. Citations are numbered through the
//! document; footnotes start again on each artboard, as notes start again on each page.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};

use serde_json::Value;
use splinx_cite::{Formatted, ListScope, Numbering, Piece, Request, Script, StyleChoice};
use splinx_doc::text::{CharPosition, GeneratedText, ListKind, TabStop, TextField, TextWrap};
use splinx_doc::{CharStyle, CiteNumbering, Document, Node, NodeId, NodeKind, ParaStyle, TextKind, TextObject, TextRun};
use splinx_geom::{Affine, Rect, shapes};

use super::typecmd::refresh_bounds;

/// The style the document's bibliography formats in.
pub(crate) fn style_choice(d: &Document) -> StyleChoice {
    let b = &d.bibliography;
    match (&b.csl, b.style.as_str()) {
        (Some(xml), "custom") => StyleChoice::Csl(xml.clone()),
        _ => StyleChoice::Named(if b.style.is_empty() || b.style == "custom" { "numeric".into() } else { b.style.clone() }),
    }
}

fn wants_refresh(n: &Node) -> bool {
    match &n.kind {
        NodeKind::Text(t) => t.has_fields() || t.generated.is_some() || t.para.list.as_ref().is_some_and(|l| l.kind == ListKind::Number),
        _ => n.children().is_some_and(|c| c.iter().any(|x| wants_refresh(x))),
    }
}

/// [`refresh`] has something to do: the document has fields, generated text or numbered lists.
pub(crate) fn needed(d: &Document) -> bool {
    d.layers.iter().any(|l| wants_refresh(l))
}

/// A text object taking part, in reading order.
struct Txt {
    id: NodeId,
    /// Index into the document's artboards.
    artboard: Option<usize>,
    generated: bool,
}

fn reading_order(d: &Document) -> Vec<Txt> {
    let mut found: Vec<(usize, NodeId, Option<Rect>, bool)> = vec![];
    fn walk(n: &Node, out: &mut Vec<(usize, NodeId, Option<Rect>, bool)>) {
        match &n.kind {
            NodeKind::Text(t) => {
                if t.has_fields() || t.generated.is_some() || t.para.list.as_ref().is_some_and(|l| l.kind == ListKind::Number) {
                    out.push((out.len(), n.id, n.geometric_bounds(), t.generated.is_some()));
                }
            }
            _ => {
                for c in n.children().into_iter().flatten() {
                    walk(c, out);
                }
            }
        }
    }
    for l in &d.layers {
        walk(l, &mut found);
    }
    let mut keyed: Vec<((usize, i64, i64, usize), Txt)> = found
        .into_iter()
        .map(|(order, id, b, generated)| {
            let ab = b.and_then(|b| d.artboard_at(b.center()));
            let (y, x) = b.map_or((0, 0), |b| ((b.y0 * 4.0).round() as i64, (b.x0 * 4.0).round() as i64));
            ((ab.unwrap_or(usize::MAX), y, x, order), Txt { id, artboard: ab, generated })
        })
        .collect();
    keyed.sort_by_key(|k| k.0);
    keyed.into_iter().map(|k| k.1).collect()
}

fn text_of(d: &Document, id: NodeId) -> Option<&TextObject> {
    match d.node(id).map(|n| &n.kind) {
        Some(NodeKind::Text(t)) => Some(t),
        _ => None,
    }
}

fn text_mut(d: &mut Document, id: NodeId) -> Option<&mut TextObject> {
    match d.node_mut(id).map(|n| &mut n.kind) {
        Some(NodeKind::Text(t)) => Some(t),
        _ => None,
    }
}

/// Set fields, footnotes, reference lists and continued list numbers (after each edit).
pub(crate) fn refresh(d: &mut Document) {
    if !needed(d) {
        return;
    }
    let order = reading_order(d);
    footnotes(d, &order);
    citations(d, &order);
    lists(d, &order);
}

// ---------- citations and reference lists ----------

fn hash_value(v: &Value, h: &mut impl Hasher) {
    match v {
        Value::Null => 0u8.hash(h),
        Value::Bool(b) => b.hash(h),
        Value::Number(n) => n.to_string().hash(h),
        Value::String(s) => s.hash(h),
        Value::Array(a) => {
            a.len().hash(h);
            for x in a {
                hash_value(x, h);
            }
        }
        Value::Object(o) => {
            o.len().hash(h);
            for (k, x) in o {
                k.hash(h);
                hash_value(x, h);
            }
        }
    }
}

/// Format through a one-entry cache: typing elsewhere in the document formats nothing again.
pub(crate) fn format_cached(d: &Document, citations: &[Vec<String>], list: ListScope) -> Result<Formatted, String> {
    type Cached = Option<(u64, Result<Formatted, String>)>;
    static CACHE: OnceLock<Mutex<Cached>> = OnceLock::new();
    let b = &d.bibliography;
    let style = style_choice(d);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in &b.entries {
        hash_value(&Value::Object(e.clone()), &mut h);
    }
    style.hash(&mut h);
    b.locale.hash(&mut h);
    (b.numbering == CiteNumbering::Alphabetical).hash(&mut h);
    b.order.hash(&mut h);
    citations.hash(&mut h);
    format!("{list:?}").hash(&mut h);
    let key = h.finish();
    let cache = CACHE.get_or_init(Default::default);
    if let Some((k, r)) = cache.lock().ok().as_deref().and_then(|c| c.as_ref())
        && *k == key
    {
        return r.clone();
    }
    let r = splinx_cite::format(&Request {
        items: &b.entries,
        style: &style,
        locale: &b.locale,
        citations,
        order: &b.order,
        numbering: if b.numbering == CiteNumbering::Alphabetical { Numbering::Alphabetical } else { Numbering::Appearance },
        list,
    });
    if let Ok(mut c) = cache.lock() {
        *c = Some((key, r.clone()));
    }
    r
}

/// The citations of the document in reading order: (object, run index, keys).
pub(crate) fn citation_sites(d: &Document) -> Vec<(NodeId, usize, Vec<String>)> {
    let order = reading_order(d);
    sites(d, &order)
}

fn sites(d: &Document, order: &[Txt]) -> Vec<(NodeId, usize, Vec<String>)> {
    let mut out = vec![];
    for t in order.iter().filter(|t| !t.generated) {
        let Some(tx) = text_of(d, t.id) else { continue };
        for (ri, r) in tx.runs.iter().enumerate() {
            if let Some(TextField::Cite { keys }) = &r.field {
                out.push((t.id, ri, keys.clone()));
            }
        }
    }
    out
}

/// What the reference lists of the document hold.
fn list_scope(d: &Document, order: &[Txt]) -> (Vec<NodeId>, ListScope) {
    let mut ids = vec![];
    let mut all = false;
    let mut keys: Vec<String> = vec![];
    for t in order.iter().filter(|t| t.generated) {
        if let Some(GeneratedText::Bibliography { all: a, keys: k }) = text_of(d, t.id).and_then(|x| x.generated.as_ref()) {
            ids.push(t.id);
            all |= *a;
            for key in k {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
        }
    }
    let scope = if all {
        ListScope::All
    } else if keys.is_empty() {
        ListScope::Cited
    } else {
        ListScope::Keys(keys)
    };
    (ids, scope)
}

/// A citation's text: the style's `label` for the works the bibliography has, then the keys of those it doesn't
/// (deleted, or never added) with a question mark, so a work cited together with others isn't dropped silently:
/// `[1] [watson2023?]`. All missing (or no label): `[watson2023, ho2020?]`.
pub(crate) fn cite_text(label: Option<String>, keys: &[String], known: impl Fn(&str) -> bool) -> String {
    let missing: Vec<&str> = keys.iter().map(String::as_str).filter(|k| !known(k)).collect();
    match label.filter(|l| !l.trim().is_empty()) {
        Some(l) if missing.is_empty() => l,
        Some(l) if missing.len() < keys.len() => format!("{l}\u{a0}[{}?]", missing.join(", ")),
        _ => format!("[{}?]", keys.join(", ")),
    }
}

/// Whether the bibliography has a work with `key`.
pub(crate) fn has_work(d: &Document, key: &str) -> bool {
    d.bibliography.entries.iter().any(|e| e.get("id").and_then(Value::as_str) == Some(key))
}

fn citations(d: &mut Document, order: &[Txt]) {
    let sites = sites(d, order);
    let (lists, scope) = list_scope(d, order);
    if sites.is_empty() && lists.is_empty() {
        return;
    }
    let groups: Vec<Vec<String>> = sites.iter().map(|s| s.2.clone()).collect();
    let formatted = format_cached(d, &groups, scope).ok();
    let sup = formatted.as_ref().is_some_and(Formatted::superscript);
    let setup_sup = d.setup.superscript;
    let mut changed: Vec<NodeId> = vec![];
    for (i, (id, ri, keys)) in sites.iter().enumerate() {
        let label = formatted.as_ref().and_then(|f| f.citations.get(i)).map(|p| splinx_cite::plain(p));
        // A citation of works the bibliography doesn't have shows their keys, to be fixed.
        let text = cite_text(label, keys, |k| has_work(d, k));
        let position = if sup { CharPosition::Superscript(setup_sup) } else { CharPosition::Normal };
        let Some(t) = text_mut(d, *id) else { continue };
        // A citation in the line follows a word with a no-break space ("model [1]"); a raised one
        // touches it. A space or an opening bracket typed before it is enough.
        let before = t.runs.get(..*ri).and_then(|r| r.iter().rev().find_map(|r| r.text.chars().next_back()));
        let text = if !sup && before.is_some_and(|c| !c.is_whitespace() && !matches!(c, '(' | '[' | '{' | '\u{a0}')) {
            format!("\u{a0}{text}")
        } else {
            text
        };
        let Some(r) = t.runs.get_mut(*ri) else { continue };
        if r.text != text || r.style.position != position {
            r.text = text;
            r.style.position = position;
            if !changed.contains(id) {
                changed.push(*id);
            }
        }
    }
    let refs = formatted.as_ref().map(|f| f.references.as_slice()).unwrap_or_default();
    let hanging = formatted.as_ref().is_some_and(|f| f.hanging);
    for id in lists {
        let small_caps = d.setup.small_caps_size;
        let (sub, sup) = (d.setup.subscript, d.setup.superscript);
        let Some(t) = text_mut(d, id) else { continue };
        let base = base_style(t);
        let (runs, para) = reference_runs(&base, refs, hanging, &t.para, small_caps, sup, sub);
        if t.runs != runs || t.para != para {
            t.runs = runs;
            t.para = para;
            changed.push(id);
        }
        // The frame grows and shrinks with the list.
        if let TextKind::Area { frame } = &t.kind
            && let Some(b) = frame.bounds()
        {
            let h = text_height(t, b.width()) + 1.0;
            if (b.height() - h).abs() > 0.5 {
                t.kind = TextKind::Area { frame: shapes::rectangle(Rect::new(b.x0, b.y0, b.x1, b.y0 + h)) };
                if !changed.contains(&id) {
                    changed.push(id);
                }
            }
        }
    }
    for id in changed {
        if let Some(t) = text_mut(d, id) {
            refresh_bounds(t);
        }
    }
}

/// The style generated text is set in: its first run's, upright and on the baseline.
fn base_style(t: &TextObject) -> CharStyle {
    let mut st = t
        .runs
        .iter()
        .find(|r| r.field.is_none() && r.style.position == CharPosition::Normal)
        .or(t.runs.first())
        .map(|r| r.style.clone())
        .unwrap_or_default();
    st.position = CharPosition::Normal;
    st.small_caps = None;
    st.font_style = face_style(&st.font_style, false, false);
    st
}

/// A style name with italic and bold applied: "Light" + italic → "Light Italic".
fn face_style(base: &str, italic: bool, bold: bool) -> String {
    let words: Vec<&str> =
        base.split_whitespace().filter(|w| !matches!(w.to_ascii_lowercase().as_str(), "italic" | "oblique" | "regular" | "roman")).collect();
    let mut out: Vec<&str> = if bold { vec!["Bold"] } else { words };
    if italic {
        out.push("Italic");
    }
    if out.is_empty() { "Regular".into() } else { out.join(" ") }
}

fn piece_style(
    base: &CharStyle,
    p: &Piece,
    small_caps: f64,
    sup: splinx_doc::text::ScriptMetrics,
    sub: splinx_doc::text::ScriptMetrics,
) -> CharStyle {
    let mut st = base.clone();
    if p.italic || p.bold {
        st.font_style = face_style(&base.font_style, p.italic, p.bold);
    }
    if p.small_caps {
        st.small_caps = Some(small_caps);
    }
    st.position = match p.script {
        Script::Normal => CharPosition::Normal,
        Script::Super => CharPosition::Superscript(sup),
        Script::Sub => CharPosition::Subscript(sub),
    };
    st
}

/// Width of `runs` set on one line (pt).
fn width_of(runs: &[TextRun]) -> f64 {
    let mut t = TextObject::point(splinx_geom::Point::ZERO, "", CharStyle::default());
    t.runs = runs.to_vec();
    let lay = splinx_text::layout(splinx_text::FontDb::global(), &t);
    lay.lines.first().map_or(0.0, |l| (l.x1 - l.x0).max(0.0))
}

/// The reference list as runs, one paragraph per work: its label, a tab, its entry. Labels hang
/// in a column as wide as the widest; styles without labels hang their entries by 2 em when they
/// ask for a hanging indent.
#[allow(clippy::too_many_arguments)]
fn reference_runs(
    base: &CharStyle,
    refs: &[splinx_cite::Reference],
    hanging: bool,
    para: &ParaStyle,
    small_caps: f64,
    sup: splinx_doc::text::ScriptMetrics,
    sub: splinx_doc::text::ScriptMetrics,
) -> (Vec<TextRun>, ParaStyle) {
    let em = base.size;
    let mut para = para.clone();
    if refs.is_empty() {
        let mut st = base.clone();
        st.font_style = face_style(&base.font_style, true, false);
        para.left_indent = 0.0;
        para.first_line_indent = 0.0;
        para.tabs.clear();
        return (vec![TextRun::new("No cited works yet: cite a work and it is listed here.", st)], para);
    }
    let runs_of = |pieces: &[Piece]| -> Vec<TextRun> {
        pieces.iter().map(|p| TextRun::new(p.text.clone(), piece_style(base, p, small_caps, sup, sub))).collect()
    };
    let labelled = refs.iter().any(|r| !r.label.is_empty());
    let label_w = if labelled { refs.iter().map(|r| width_of(&runs_of(&r.label))).fold(0.0, f64::max) } else { 0.0 };
    let mut runs: Vec<TextRun> = vec![];
    for (k, r) in refs.iter().enumerate() {
        if k > 0 {
            runs.push(TextRun::new("\n", base.clone()));
        }
        if labelled {
            runs.extend(runs_of(&r.label));
            runs.push(TextRun::new("\t", base.clone()));
        }
        runs.extend(runs_of(&r.body));
    }
    splinx_text::edit::normalize(&mut runs);
    if labelled {
        let col = label_w + 0.6 * em;
        para.left_indent = col;
        para.first_line_indent = -col;
        para.tabs = vec![TabStop { position: col, align: Default::default(), leader: String::new(), align_on: '.' }];
    } else if hanging {
        para.left_indent = 2.0 * em;
        para.first_line_indent = -2.0 * em;
        para.tabs.clear();
    } else {
        para.left_indent = 0.0;
        para.first_line_indent = 0.0;
        para.tabs.clear();
    }
    para.space_after = 0.35 * em;
    para.list = None;
    (runs, para)
}

// ---------- footnotes ----------

/// Where a group of notes goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Target {
    /// Inside the bottom of this area type's frame (or under this point type, off the artboards).
    Frame(NodeId),
    /// The bottom of this artboard (by id): point type on it.
    Artboard(u32),
}

fn footnotes(d: &mut Document, order: &[Txt]) {
    let fmt = d.bibliography.footnotes;
    let sup = d.setup.superscript;
    let mut counters: HashMap<Option<usize>, usize> = HashMap::new();
    // Where, the style of the first text, its notes (mark, text), the left edge of the texts.
    type Group = (Target, CharStyle, Vec<(String, String)>, f64);
    let mut groups: Vec<Group> = vec![];
    let mut changed: Vec<NodeId> = vec![];
    for t in order.iter().filter(|t| !t.generated) {
        let Some(tx) = text_of(d, t.id) else { continue };
        if !tx.runs.iter().any(|r| matches!(r.field, Some(TextField::Footnote { .. }))) {
            continue;
        }
        let area = matches!(tx.kind, TextKind::Area { .. });
        let target = match (area, t.artboard.and_then(|i| d.artboards.get(i))) {
            (false, Some(ab)) => Target::Artboard(ab.id),
            _ => Target::Frame(t.id),
        };
        let base = base_style(tx);
        let left = d.node(t.id).and_then(Node::geometric_bounds).map_or(f64::INFINITY, |b| b.x0);
        let counter = counters.entry(t.artboard).or_insert(0);
        let mut notes = vec![];
        let Some(tx) = text_mut(d, t.id) else { continue };
        for r in tx.runs.iter_mut() {
            let Some(TextField::Footnote { note }) = &r.field else { continue };
            *counter += 1;
            let mark = fmt.mark(*counter);
            notes.push((mark.clone(), note.clone()));
            let position = CharPosition::Superscript(sup);
            if r.text != mark || r.style.position != position {
                r.text = mark;
                r.style.position = position;
                if !changed.contains(&t.id) {
                    changed.push(t.id);
                }
            }
        }
        match groups.iter_mut().find(|g| g.0 == target) {
            Some(g) => {
                g.2.extend(notes);
                g.3 = g.3.min(left);
            }
            None => groups.push((target, base, notes, left)),
        }
    }
    for id in changed {
        if let Some(t) = text_mut(d, id) {
            refresh_bounds(t);
        }
    }
    // The notes objects there are, by what they hold notes for.
    let mut existing: Vec<(Target, NodeId)> = vec![];
    fn walk(n: &Node, out: &mut Vec<(Target, NodeId)>) {
        if let NodeKind::Text(t) = &n.kind {
            match &t.generated {
                Some(GeneratedText::Footnotes { source: Some(s), .. }) => out.push((Target::Frame(*s), n.id)),
                Some(GeneratedText::Footnotes { artboard: Some(a), .. }) => out.push((Target::Artboard(*a), n.id)),
                _ => {}
            }
        }
        for c in n.children().into_iter().flatten() {
            walk(c, out);
        }
    }
    for l in &d.layers {
        walk(l, &mut existing);
    }
    // Notes objects whose notes are gone go too.
    let stale: Vec<NodeId> = existing.iter().filter(|(t, _)| !groups.iter().any(|g| g.0 == *t)).map(|e| e.1).collect();
    d.remove_many(&stale);
    for (target, base, notes, left) in groups {
        let have = existing.iter().find(|e| e.0 == target).map(|e| e.1).filter(|id| d.node(*id).is_some());
        sync_notes(d, target, have, &base, &notes, left);
    }
}

/// The notes' text: one paragraph per note, its mark raised, then the note.
fn notes_runs(base: &CharStyle, notes: &[(String, String)], sup: splinx_doc::text::ScriptMetrics) -> Vec<TextRun> {
    let mut runs = vec![];
    for (k, (mark, note)) in notes.iter().enumerate() {
        if k > 0 {
            runs.push(TextRun::new("\n", base.clone()));
        }
        runs.push(TextRun::new(mark.clone(), CharStyle { position: CharPosition::Superscript(sup), ..base.clone() }));
        runs.push(TextRun::new(format!("\u{2009}{}", note.replace('\n', " ")), base.clone()));
    }
    splinx_text::edit::normalize(&mut runs);
    runs
}

/// Height of `t`'s text set in a frame `width` wide.
fn text_height(t: &TextObject, width: f64) -> f64 {
    let mut probe = t.clone();
    probe.kind = TextKind::Area { frame: shapes::rectangle(Rect::new(0.0, 0.0, width.max(1.0), 1.0e5)) };
    probe.wrap.clear();
    let lay = splinx_text::layout(splinx_text::FontDb::global(), &probe);
    lay.lines.last().map_or(0.0, |l| l.baseline + l.descent).max(1.0)
}

fn sync_notes(d: &mut Document, target: Target, have: Option<NodeId>, source_base: &CharStyle, notes: &[(String, String)], left: f64) {
    let sup = d.setup.superscript;
    // The notes keep the style they were given. New ones are set in the text's family, upright and
    // regular, at three quarters of its size; at the foot of an artboard no larger than a caption
    // there (a footnote on a slide title stays small).
    let base = match have.and_then(|id| text_of(d, id)) {
        Some(t) => base_style(t),
        None => {
            let cap = match target {
                Target::Artboard(a) => {
                    d.artboards.iter().find(|x| x.id == a).map_or(f64::INFINITY, |x| (x.rect.width().min(x.rect.height()) / 45.0).max(8.0))
                }
                Target::Frame(_) => f64::INFINITY,
            };
            CharStyle { size: (source_base.size * 0.75).min(cap).max(5.0), font_style: "Regular".into(), ..source_base.clone() }
        }
    };
    let runs = notes_runs(&base, notes, sup);
    let mut t = match have.and_then(|id| text_of(d, id)) {
        Some(t) => t.clone(),
        None => {
            let mut t = TextObject::point(splinx_geom::Point::ZERO, "", base.clone());
            t.generated = Some(match target {
                Target::Frame(id) => GeneratedText::Footnotes { source: Some(id), artboard: None },
                Target::Artboard(a) => GeneratedText::Footnotes { source: None, artboard: Some(a) },
            });
            t
        }
    };
    t.runs = runs;
    t.para.list = None;
    // Where they go.
    let (frame, xf, wrap) = match target {
        Target::Frame(src) => {
            let Some(s) = text_of(d, src) else { return };
            match &s.kind {
                TextKind::Area { frame } => {
                    let Some(b) = frame.bounds() else { return };
                    let h = text_height(&t, b.width()).min(b.height());
                    (Rect::new(b.x0, b.y1 - h, b.x1, b.y1), s.xf, Some(TextWrap { offset: base.size * 0.9, invert: false }))
                }
                _ => {
                    let Some(b) = d.node(src).and_then(Node::geometric_bounds) else { return };
                    let w = b.width().max(160.0);
                    let h = text_height(&t, w);
                    (Rect::new(0.0, 0.0, w, h), Affine::translate((b.x0, b.y1 + base.size)), None)
                }
            }
        }
        Target::Artboard(a) => {
            let Some(ab) = d.artboards.iter().find(|x| x.id == a).map(|x| x.rect) else { return };
            // Under the texts' left edge, a margin from the artboard's bottom and right.
            let m = (ab.width().min(ab.height()) * 0.045).clamp(10.0, 48.0);
            let x = if left.is_finite() { left.clamp(ab.x0 + m.min(ab.width() / 4.0), ab.x0 + ab.width() / 2.0) } else { ab.x0 + m };
            let w = (ab.x1 - m - x).max(20.0);
            let h = text_height(&t, w);
            (Rect::new(0.0, 0.0, w, h), Affine::translate((x, ab.y1 - m - h)), None)
        }
    };
    t.kind = TextKind::Area { frame: shapes::rectangle(frame) };
    t.xf = xf;
    refresh_bounds(&mut t);
    match have {
        Some(id) => {
            let same = text_of(d, id).is_some_and(|old| old.runs == t.runs && old.kind == t.kind && old.xf == t.xf);
            if let Some(n) = d.node_mut(id) {
                if n.wrap.is_some() != wrap.is_some() {
                    n.wrap = wrap;
                }
                if !same {
                    n.kind = NodeKind::Text(Box::new(t));
                }
            }
        }
        None => {
            let id = d.alloc_id();
            let mut n = Node::new(id, NodeKind::Text(Box::new(t)));
            n.name = Some("Footnotes".into());
            n.wrap = wrap;
            // Above the type they belong to (so its area type flows around them), or at the top of
            // the layer of the first note's text.
            let place = match target {
                Target::Frame(src) => d.position(src).map(|(parent, i, _)| (parent, i + 1)),
                Target::Artboard(_) => None,
            };
            let place = place.or_else(|| d.default_layer().map(|l| (Some(l), usize::MAX)));
            if let Some((parent, i)) = place {
                let _ = d.insert(parent, i, n);
            }
        }
    }
}

// ---------- lists ----------

/// The last top-level number of a numbered list.
fn last_number(t: &TextObject) -> Option<u32> {
    let l = t.para.list.as_ref().filter(|l| l.kind == ListKind::Number)?;
    let text = t.plain_text();
    let items = text.split('\n').filter(|p| !p.starts_with('\t') && !p.is_empty()).count() as u32;
    Some(l.first_number().saturating_sub(1).saturating_add(items))
}

fn lists(d: &mut Document, order: &[Txt]) {
    for (i, t) in order.iter().enumerate() {
        let Some(tx) = text_of(d, t.id) else { continue };
        let Some(l) = tx.para.list.as_ref().filter(|l| l.kind == ListKind::Number) else { continue };
        let want = if l.continue_numbering {
            // The frame before in its thread, else the numbered list before it on its artboard.
            let in_thread = d
                .text_threads
                .iter()
                .find_map(|th| th.iter().position(|x| *x == t.id).and_then(|k| k.checked_sub(1)).and_then(|k| th.get(k).copied()));
            let prev = in_thread.or_else(|| {
                order[..i]
                    .iter()
                    .rev()
                    .find(|p| p.artboard == t.artboard && !p.generated && text_of(d, p.id).is_some_and(|x| last_number(x).is_some()))
                    .map(|p| p.id)
            });
            prev.and_then(|p| text_of(d, p)).and_then(last_number).map(|n| n.saturating_add(1))
        } else {
            None
        };
        if l.continued_at != want
            && let Some(tx) = text_mut(d, t.id)
            && let Some(l) = tx.para.list.as_mut()
        {
            l.continued_at = want;
            refresh_bounds(tx);
        }
    }
}
