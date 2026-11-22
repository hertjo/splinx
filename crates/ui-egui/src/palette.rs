//! The command palette: fuzzy search over every command, tool, panel and plug-in filter, ranked by
//! how well the query names an entry (exact, prefix, a word's prefix, contained, in its menu path,
//! then letters in order), equal matches by how recently the palette ran them.

use std::sync::Arc;

use serde_json::json;

use crate::theme::Tokens;
use crate::{SplinxApp, menus};

/// The prefix of a panel's palette id (`panel:<id>` runs `window.panel {panel: id}`).
const PANEL: &str = "panel:";
/// The prefix of an Insert gallery item (`insert:<id>` puts it at the centre of the view).
const INSERT: &str = "insert:";
/// The prefix of an object filter plug-in (`plugin:<id>` runs `plugin.dialog {id}`).
const PLUGIN: &str = "plugin:";
/// How many entries the palette remembers as run recently.
pub const RECENT: usize = 20;

/// Every panel the palette opens: the Inspector's tabs, then the other panels (id, English label).
fn panels() -> impl Iterator<Item = (&'static str, &'static str)> {
    crate::state::DockTab::ALL.into_iter().map(|t| (t.info().0, t.info().1)).chain(crate::state::ICON_PANELS.iter().map(|p| (p.0, p.1)))
}

/// Everything the palette searches: (label, command id, `tool:<id>` or `panel:<id>`, shortcut).
pub fn items() -> Vec<(String, String, String)> {
    let mut items = vec![];
    // Aliases kept for older scripts run a command that is listed already.
    for c in splinx_engine::command_specs().iter().filter(|c| !splinx_engine::cmd::is_alias(c.id)) {
        let path = c.menu.join(" › ");
        let label = if path.is_empty() { c.label.to_string() } else { format!("{path} › {}", c.label) };
        items.push((label, c.id.to_string(), menus::shortcut_of(c.id).unwrap_or("").to_string()));
    }
    for c in menus::UI_COMMANDS {
        items.push((c.1.to_string(), c.0.to_string(), menus::shortcut_of(c.0).unwrap_or("").to_string()));
    }
    for tool in splinx_tools::catalog::all_tools() {
        items.push((tool.label.to_string(), format!("tool:{}", tool.id), crate::shortcut_editor::tool_shortcut(tool.id).unwrap_or("").to_string()));
    }
    for it in splinx_engine::cmd::insert::ITEMS {
        items.push((format!("Insert: {} ({})", it.name, it.keywords), format!("{INSERT}{}", it.id), String::new()));
    }
    for (id, label) in panels() {
        let shortcut = crate::shortcut_editor::panel_shortcut(id).unwrap_or("").to_string();
        items.push((format!("Panel: {label}"), format!("{PANEL}{id}"), shortcut));
    }
    // Object › Plug-ins: the installed filters (the entries are rebuilt when plug-ins change).
    for p in splinx_plugins::registry::list().iter().filter(|p| p.manifest().kind == splinx_plugins::Kind::Filter) {
        items.push((format!("Object › Plug-ins › {}", p.manifest().name), format!("{PLUGIN}{}", p.id()), String::new()));
    }
    items
}

/// A palette label in `lang`: each `›`-separated menu segment and the command label translate on
/// their own; "Panel: Name" as "Panel" and the panel's name.
fn shown_label(lang: crate::i18n::Lang, label: &str) -> String {
    if let Some(name) = label.strip_prefix("Object › Plug-ins › ") {
        // the plug-in's own name, as it is
        return format!("{} › {} › {name}", crate::i18n::tr(lang, "Object"), crate::i18n::tr(lang, "Plug-ins"));
    }
    if label.starts_with("Insert: ") {
        // the item's name, its search words in brackets: shown as they are
        return label.to_string();
    }
    if let Some(name) = label.strip_prefix("Panel: ") {
        // Entries are built for the UI language (`tl!`); tests build them for others too.
        let template = if lang == crate::i18n::current() { tl!("Panel: {name}") } else { crate::i18n::tr(lang, "Panel: {name}") };
        return crate::i18n::fmt(template, &[("name", crate::i18n::tr(lang, name))]);
    }
    label.split(" › ").map(|s| crate::i18n::tr(lang, s)).collect::<Vec<_>>().join(" › ")
}

/// One palette entry, with what it shows and what a query matches worked out once.
struct Entry {
    id: String,
    shortcut: String,
    /// The label in the UI language.
    shown: String,
    /// The English label (what agents document), the shown label and the id, lowercased, one per
    /// line: a query word (which has no line break) matches within one of them.
    haystack: String,
}

/// The palette's entries in `lang`. They are built when the language, the installed plug-ins or
/// the keyboard shortcuts (shown beside each entry) change, not on every frame while a query is
/// typed.
fn entries(ctx: &egui::Context, lang: crate::i18n::Lang) -> Arc<Vec<Entry>> {
    type Cached = ((&'static str, u64, u64), Arc<Vec<Entry>>);
    let shortcuts = crate::shortcut_editor::GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let key = (lang.code(), menus::plugin_revision(), shortcuts);
    let id = egui::Id::new("palette-entries");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<Cached>(id))
        && k == key
    {
        return v;
    }
    let built: Arc<Vec<Entry>> = Arc::new(
        items()
            .into_iter()
            .map(|(label, id, shortcut)| {
                let shown = shown_label(lang, &label);
                let haystack = format!("{}\n{}\n{}", label.to_lowercase(), shown.to_lowercase(), id.to_lowercase());
                Entry { id, shortcut, shown, haystack }
            })
            .collect(),
    );
    ctx.data_mut(|d| d.insert_temp::<Cached>(id, (key, built.clone())));
    built
}

/// How well `q` names an entry (lower is better): its own name (the label's last segment, without "Panel: " or
/// " Tool") equal to the query, starting with it, a word of it starting with it, containing it; else every query
/// word somewhere in the label, path or id; else the query's letters in order in the name (fuzzy). `None`: no
/// match.
fn rank(e: &Entry, q: &str) -> Option<u8> {
    let q = q.trim();
    let last = e.shown.rsplit(" › ").next().unwrap_or(&e.shown).to_lowercase();
    let name = last.trim_start_matches("panel: ").trim_end_matches(" tool").trim_end_matches('…');
    if name == q {
        Some(0)
    } else if name.starts_with(q) {
        Some(1)
    } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| !w.is_empty() && w.starts_with(q)) {
        Some(2)
    } else if name.contains(q) {
        Some(3)
    } else if q.split_whitespace().all(|w| e.haystack.contains(w)) {
        Some(4)
    } else if fuzzy(name, q) {
        Some(5)
    } else {
        None
    }
}

/// Whether the letters of `q` (spaces ignored) appear in `name` in order ("lyrs" in "layers").
fn fuzzy(name: &str, q: &str) -> bool {
    let mut it = name.chars();
    q.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|n| n == c))
}

/// The entries matching `q`, best first; equal matches: the one the palette ran more recently (`recent`, most
/// recent first), then the shorter label, then catalogue order. At most 14.
fn ranked<'a>(entries: &'a [Entry], q: &str, recent: &[String]) -> Vec<&'a Entry> {
    if q.trim().is_empty() {
        // Nothing typed: what was run recently, then the catalogue.
        let mut m: Vec<&Entry> = recent.iter().filter_map(|id| entries.iter().find(|e| e.id == *id)).collect();
        m.extend(entries.iter().filter(|e| !recent.contains(&e.id)).take(14));
        m.truncate(14);
        return m;
    }
    let age = |e: &Entry| recent.iter().position(|r| *r == e.id).unwrap_or(usize::MAX);
    let mut m: Vec<(u8, usize, usize, &Entry)> =
        entries.iter().filter_map(|e| rank(e, q).map(|r| (r, age(e), e.shown.chars().count(), e))).collect();
    // Stable: equal keys keep the catalogue order.
    m.sort_by_key(|(r, a, n, _)| (*r, *a, *n));
    m.into_iter().take(14).map(|(.., e)| e).collect()
}

/// Remember that the palette ran `id` (most recent first, at most [`RECENT`]).
fn remember(recent: &mut Vec<String>, id: &str) {
    recent.retain(|r| r != id);
    recent.insert(0, id.to_string());
    recent.truncate(RECENT);
}

pub fn show(app: &mut SplinxApp, ctx: &egui::Context) {
    if !app.ui.palette_open {
        return;
    }
    let t = Tokens::get(ctx);
    let entries = entries(ctx, crate::i18n::current());
    let mut run: Option<String> = None;
    egui::Area::new(egui::Id::new("palette")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_TOP, [0.0, 70.0]).show(ctx, |ui| {
        egui::Frame::popup(ui.style())
            .fill(t.panel)
            .stroke(egui::Stroke::new(1.0, t.divider))
            .corner_radius(egui::CornerRadius::same(t.radius + 4))
            .inner_margin(egui::Margin::same(8))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 28,
                spread: 0,
                color: egui::Color32::from_black_alpha(if t.dark { 110 } else { 40 }),
            })
            .show(ui, |ui| {
                ui.set_width(560.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let r = ui.add(
                    egui::TextEdit::singleline(&mut app.ui.palette_query)
                        .hint_text(tl!("Search commands, tools and panels…"))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(8, 8))
                        .font(egui::FontId::proportional(14.0))
                        .desired_width(544.0),
                );
                r.request_focus();
                // After the field took this frame's typing: Enter typed with the last letters runs
                // the best match for the whole query, not for what was there before.
                let q = app.ui.palette_query.to_lowercase();
                let matches = ranked(&entries, &q, &app.ui.palette_recent);
                if !matches.is_empty() {
                    ui.add_space(6.0);
                    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(line, 0.0, t.divider);
                    ui.add_space(6.0);
                }
                for (i, e) in matches.iter().enumerate() {
                    let (row, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());
                    if i == 0 {
                        ui.painter().rect_filled(row, t.cr(), t.row_selected);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(row, t.cr(), t.hover);
                    }
                    let shortcut = menus::pretty_shortcut(&e.shortcut);
                    let sc = ui.painter().layout_no_wrap(shortcut, egui::FontId::proportional(12.0), t.text_dim);
                    let label_right = row.right() - 16.0 - sc.size().x;
                    ui.painter().galley(egui::pos2(row.right() - 10.0 - sc.size().x, row.center().y - sc.size().y / 2.0), sc, t.text_dim);
                    let mut job = egui::text::LayoutJob::simple_singleline(e.shown.clone(), egui::FontId::proportional(13.0), t.text_strong);
                    job.wrap = egui::text::TextWrapping::truncate_at_width((label_right - row.left() - 20.0).max(40.0));
                    let label = ui.fonts_mut(|f| f.layout_job(job));
                    ui.painter().galley(egui::pos2(row.left() + 10.0, row.center().y - label.size().y / 2.0), label, t.text_strong);
                    if resp.clicked() {
                        run = Some(e.id.clone());
                    }
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(first) = matches.first()
                {
                    run = Some(first.id.clone());
                }
            });
    });
    if let Some(id) = run {
        app.ui.palette_open = false;
        remember(&mut app.ui.palette_recent, &id);
        if let Some(plugin) = id.strip_prefix(PLUGIN) {
            menus::invoke(app, "plugin.dialog", json!({ "id": plugin }));
        } else if let Some(tool) = id.strip_prefix("tool:") {
            app.select_tool(tool);
        } else if let Some(item) = id.strip_prefix(INSERT) {
            crate::panels::insert::insert(app, item);
        } else if let Some(panel) = id.strip_prefix(PANEL) {
            menus::invoke(app, "window.panel", json!({ "panel": panel }));
        } else {
            menus::invoke(app, &id, json!({}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn the_best_named_entry_comes_first() {
        let ctx = egui::Context::default();
        let entries = entries(&ctx, crate::i18n::Lang::EN);
        let first = |q: &str| ranked(&entries, q, &[]).first().map(|e| e.id.clone()).unwrap_or_default();
        assert_eq!(first("layers"), format!("{PANEL}layers"), "the panel, not a command that mentions layers");
        assert_eq!(first("group"), "object.group");
        assert!(first("rectangle").contains("rectangle"), "{}", first("rectangle"));
        // with no query, the catalogue order
        assert_eq!(ranked(&entries, "", &[]).first().map(|e| e.id.clone()), entries.first().map(|e| e.id.clone()));
    }

    #[test]
    fn matches_rank_exact_prefix_word_start_then_fuzzy_and_recent_breaks_ties() {
        let ctx = egui::Context::default();
        let entries = entries(&ctx, crate::i18n::Lang::EN);
        let ids = |q: &str, recent: &[String]| ranked(&entries, q, recent).into_iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let pos = |v: &[String], id: &str| v.iter().position(|x| x == id).unwrap_or_else(|| panic!("{id} not in {v:?}"));
        // "layers": the panel named so, before a command whose name only mentions layers.
        let v = ids("layers", &[]);
        assert_eq!(v[0], format!("{PANEL}layers"));
        let same = entries.iter().find(|e| e.shown.ends_with("All on Same Layers")).map(|e| e.id.clone());
        if let Some(same) = same.filter(|s| v.contains(s)) {
            assert!(pos(&v, &format!("{PANEL}layers")) < pos(&v, &same));
        }
        // Letters in order still find it.
        assert!(ids("lyrs", &[]).contains(&format!("{PANEL}layers")), "{:?}", ids("lyrs", &[]));
        assert!(ids("qqqzzz", &[]).is_empty());
        // Of equal matches, the one run last comes first.
        let v = ids("group", &[]);
        let rank_of = |id: &str| rank(entries.iter().find(|e| e.id == id).unwrap(), "group");
        let i = (0..v.len() - 1).find(|&i| rank_of(&v[i]) == rank_of(&v[i + 1])).expect("two equal matches");
        let (a, b) = (v[i].clone(), v[i + 1].clone());
        let w = ids("group", std::slice::from_ref(&b));
        assert!(pos(&w, &b) < pos(&w, &a), "recent first among equals: {w:?}");
        // A better match still wins over a recent worse one.
        assert_eq!(ids("layers", &["object.group".into()])[0], format!("{PANEL}layers"));
        // Nothing typed: the recent ones first.
        assert_eq!(ids("", std::slice::from_ref(&b))[0], b);
        let mut recent = vec![];
        for id in ["a", "b", "a"] {
            remember(&mut recent, id);
        }
        assert_eq!(recent, ["a", "b"]);
    }

    #[test]
    fn plug_in_filters_are_listed() {
        let _turn = crate::tests_plugins::registry_lock();
        let p = splinx_plugins::registry::install_bytes(include_bytes!("../../plugins/tests/fixtures/desaturate.wasm")).unwrap();
        let id = format!("{PLUGIN}{}", p.id());
        let found = items().into_iter().find(|(_, i, _)| *i == id);
        let (label, ..) = found.unwrap_or_else(|| panic!("{id} isn't listed"));
        assert_eq!(label, format!("Object › Plug-ins › {}", p.manifest().name));
        assert_eq!(shown_label(Lang::EN, &label), label);
    }

    #[test]
    fn entries_are_built_once_per_language_and_match_english_shown_text_and_ids() {
        let ctx = egui::Context::default();
        let qps = Lang::from_code("qps").unwrap();
        let revision = menus::plugin_revision();
        let en = entries(&ctx, Lang::EN);
        // (unless a test running beside this one installed a plug-in meanwhile)
        assert!(Arc::ptr_eq(&en, &entries(&ctx, Lang::EN)) || menus::plugin_revision() != revision, "kept while the language stays");
        let qps_entries = entries(&ctx, qps);
        assert!(!Arc::ptr_eq(&en, &qps_entries), "rebuilt for another language");
        // Editing a shortcut rebuilds them, so the palette shows the new one.
        crate::shortcut_editor::GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(!Arc::ptr_eq(&qps_entries, &entries(&ctx, qps)), "rebuilt after a shortcut edit");
        let group = qps_entries.iter().find(|e| e.id == "object.group").unwrap();
        assert!(group.shown.ends_with(crate::i18n::tr(qps, "Group")), "{}", group.shown);
        // A query matches the English label, the shown label or the id.
        for word in ["group", crate::i18n::tr(qps, "Group"), "object.group"] {
            assert!(group.haystack.contains(&word.to_lowercase()), "{word}");
        }
    }
}
