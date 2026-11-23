//! Panels. Each panel reads engine state and acts only through `app.run(...)` (slider drags
//! preview through the session's interaction so one drag is one undo step).
//!
//! Every icon panel has a body (`show_icon_panel`) and a panel (≡) menu (`panel_menu`).

pub mod actions;
pub mod align;
pub mod appearance;
pub mod artboards;
pub mod asset_export;
pub mod attributes;
pub mod bibliography;
pub mod brush_symbol_libraries;
pub mod brushes;
pub mod character;
pub mod color;
pub mod color_guide;
pub mod color_themes;
pub mod css_properties;
pub mod doc_info;
pub mod flattener_preview;
pub mod glyphs;
pub mod gradient;
pub mod graphic_styles;
pub mod history;
pub mod image_trace;
pub mod info;
pub mod insert;
pub mod layers;
pub mod library_panel;
pub mod links;
pub mod magic_wand;
pub mod navigator;
pub mod opentype;
pub mod paragraph;
pub mod pathfinder;
pub mod pattern_options;
pub mod properties;
pub mod separations;
pub mod stroke;
pub mod svg_interactivity;
pub mod swatches;
pub mod symbols;
pub mod tabs;
pub mod text_styles;
pub mod three_d;
pub mod transform;
pub mod transparency;
pub mod uv_map;
pub mod variables;

use egui::{Rect, Sense, Ui, vec2};
use serde_json::{Value, json};
use splinx_color::{BlendMode, Color, Paint};
use splinx_doc::{Node, StrokeLayer};
use splinx_engine::inspect::StrokeMixed;

use crate::theme::Tokens;
use crate::widgets::{Live, dim_label};
use crate::{SplinxApp, icons};

/// The first selected node (cloned), if any.
pub fn first_selected(app: &SplinxApp) -> Option<Node> {
    first_node(app).cloned()
}

/// What the Fill and Stroke chips show for an object whose colours aren't a fill or stroke of its
/// own: a gradient mesh, coloured point by point, and a symbol instance, drawn in its symbol's
/// colours. An object with a fill (or stroke) of its own in its appearance shows that instead.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ProxyArt {
    /// The mesh's point colours, row-major, `cols` + 1 to a row.
    Mesh { rows: usize, cols: usize, colors: Vec<egui::Color32> },
    /// The symbol's name and the solid and gradient colours its art fills and strokes with (the
    /// first few, in paint order).
    Symbol { name: String, fills: Vec<egui::Color32>, strokes: Vec<egui::Color32> },
}

impl ProxyArt {
    /// The most colours a symbol's chip shows.
    const MAX_COLORS: usize = 4;

    fn of(n: &Node, doc: &splinx_doc::Document, stroke: bool) -> Option<Self> {
        let own = if stroke { n.appearance.stroke_at(None).is_some() } else { n.appearance.fill_at(None).is_some() };
        if own {
            return None;
        }
        let c32 = |c: &Color, opacity: f32| {
            let [r, g, b, a] = c.to_rgba8(opacity);
            egui::Color32::from_rgba_unmultiplied(r, g, b, a)
        };
        match &n.kind {
            splinx_doc::NodeKind::Mesh(m) => Some(ProxyArt::Mesh {
                rows: m.rows as usize,
                cols: m.cols as usize,
                colors: m.points.iter().map(|p| c32(&p.color, p.opacity)).collect(),
            }),
            splinx_doc::NodeKind::SymbolInstance { symbol, .. } => {
                let art = &doc.symbols.iter().find(|s| s.name == *symbol)?.art;
                let (mut fills, mut strokes) = (vec![], vec![]);
                let add = |out: &mut Vec<egui::Color32>, paint: &Paint| {
                    let colors: Vec<Color> = match paint {
                        Paint::Solid { color, .. } => vec![*color],
                        Paint::Gradient(g) => g.gradient.stops.iter().map(|s| s.color).collect(),
                        _ => vec![],
                    };
                    for c in colors {
                        let c = c32(&c, 1.0);
                        if out.len() < Self::MAX_COLORS && !out.contains(&c) {
                            out.push(c);
                        }
                    }
                };
                // a clip's colour controls: this instance's own fill and stroke colours for their targets
                let (mut own_fill, mut own_stroke) = (std::collections::HashMap::new(), std::collections::HashMap::new());
                for c in doc.clip_of(n).map_or(&[][..], |k| &k.controls[..]) {
                    let Some(color) = splinx_doc::clips::instance_value(doc, n, &c.name).and_then(|v| v.color()) else { continue };
                    match c.prop {
                        Some(splinx_doc::animation::Prop::Fill) => _ = own_fill.insert(c.target, color),
                        Some(splinx_doc::animation::Prop::Stroke) => _ = own_stroke.insert(c.target, color),
                        _ => {}
                    }
                }
                art.walk(&mut |x: &Node| {
                    for it in &x.appearance.items {
                        match it {
                            splinx_doc::AppearanceItem::Fill(f) if f.visible => match own_fill.get(&x.id) {
                                Some(c) => add(&mut fills, &Paint::solid(*c)),
                                None => add(&mut fills, &f.paint),
                            },
                            splinx_doc::AppearanceItem::Stroke(s) if s.visible => match own_stroke.get(&x.id) {
                                Some(c) => add(&mut strokes, &Paint::solid(*c)),
                                None => add(&mut strokes, &s.paint),
                            },
                            _ => {}
                        }
                    }
                    if let splinx_doc::NodeKind::Text(t) = &x.kind {
                        if let Some(c) = own_fill.get(&x.id) {
                            add(&mut fills, &Paint::solid(*c));
                        }
                        for run in &t.runs {
                            if !own_fill.contains_key(&x.id) {
                                add(&mut fills, &run.style.fill);
                            }
                            add(&mut strokes, &run.style.stroke);
                        }
                    }
                });
                Some(ProxyArt::Symbol { name: symbol.clone(), fills, strokes })
            }
            _ => None,
        }
    }

    /// Draw the chip into `rect` (`ring`: a stroke chip's frame width).
    fn paint(&self, ui: &Ui, rect: Rect, stroke: bool, ring: Option<f32>) {
        let t = Tokens::get(ui.ctx());
        let p = ui.painter();
        match self {
            // A stroke chip of a mesh: it has none.
            ProxyArt::Mesh { .. } if stroke => {
                crate::widgets::proxy_chip(ui, rect, &Paint::None, false, ring);
            }
            ProxyArt::Mesh { rows, cols, colors } => {
                // The mesh's own colours, blended across the chip as the mesh blends them.
                p.rect_filled(rect, 0.0, egui::Color32::WHITE);
                let mut mesh = egui::epaint::Mesh::default();
                let at = |r: usize, c: usize| {
                    egui::pos2(
                        rect.left() + rect.width() * c as f32 / (*cols).max(1) as f32,
                        rect.top() + rect.height() * r as f32 / (*rows).max(1) as f32,
                    )
                };
                for r in 0..=*rows {
                    for c in 0..=*cols {
                        let color = colors.get(r * (cols + 1) + c).copied().unwrap_or(egui::Color32::WHITE);
                        mesh.colored_vertex(at(r, c), color);
                    }
                }
                let w = (cols + 1) as u32;
                for r in 0..*rows as u32 {
                    for c in 0..*cols as u32 {
                        let i = r * w + c;
                        mesh.add_triangle(i, i + 1, i + w);
                        mesh.add_triangle(i + 1, i + w + 1, i + w);
                    }
                }
                p.add(mesh);
            }
            ProxyArt::Symbol { fills, strokes, .. } => {
                let colors = if stroke { strokes } else { fills };
                if colors.is_empty() {
                    crate::widgets::proxy_chip(ui, rect, &Paint::None, false, ring);
                    return;
                }
                // One band per colour.
                let w = rect.width() / colors.len() as f32;
                for (i, c) in colors.iter().enumerate() {
                    let band = Rect::from_min_size(egui::pos2(rect.left() + i as f32 * w, rect.top()), vec2(w + 0.5, rect.height()));
                    p.rect_filled(band.intersect(rect), 0.0, *c);
                }
                if let Some(w) = ring {
                    p.rect_filled(rect.shrink(w), 0.0, t.panel);
                }
            }
        }
    }

    /// What the chip stands for, under the Fill or Stroke label.
    pub(crate) fn caption(&self, stroke: bool) -> Option<String> {
        match self {
            ProxyArt::Mesh { .. } if stroke => None,
            ProxyArt::Mesh { rows, cols, .. } => {
                Some(crate::i18n::fmt(tl!("Gradient mesh, {r} × {c}"), &[("r", &rows.to_string()), ("c", &cols.to_string())]))
            }
            ProxyArt::Symbol { name, .. } => Some(crate::i18n::fmt(tl!("From symbol “{name}”"), &[("name", name)])),
        }
    }

    fn tooltip(&self, stroke: bool) -> String {
        match self {
            ProxyArt::Mesh { .. } if stroke => tl!("Stroke: a gradient mesh has no stroke").to_string(),
            ProxyArt::Mesh { .. } => {
                tl!("Fill: a gradient mesh, coloured point by point. To recolour a point, click it with the Mesh tool, then pick a colour.")
                    .to_string()
            }
            ProxyArt::Symbol { name, .. } => crate::i18n::fmt(
                if stroke {
                    tl!("Stroke: the colours symbol “{name}” strokes with. Edit the symbol to change them.")
                } else {
                    tl!("Fill: the colours symbol “{name}” fills with. Edit the symbol to change them.")
                },
                &[("name", name)],
            ),
        }
    }
}

/// The [`ProxyArt`] the first selected object's Fill (or `stroke`) chip shows, cached per document
/// revision.
pub(crate) fn proxy_art(app: &SplinxApp, ctx: &egui::Context, stroke: bool) -> Option<ProxyArt> {
    let st = app.session.active()?;
    let key = (st.uid, st.revision, stroke);
    let cache = if stroke { "proxy-art-stroke" } else { "proxy-art-fill" };
    if let Some((k, art)) = pstate::<Option<((u64, u64, bool), Option<ProxyArt>)>>(ctx, cache)
        && k == key
    {
        return art;
    }
    let art = st.selection.subjects().first().and_then(|id| st.doc.node(*id)).and_then(|n| ProxyArt::of(n, &st.doc, stroke));
    set_pstate(ctx, cache, Some((key, art.clone())));
    art
}

/// Number of selected objects.
pub(crate) fn selection_len(app: &SplinxApp) -> usize {
    app.session.active().map(|d| d.selection.len()).unwrap_or(0)
}

pub fn show_icon_panel(app: &mut SplinxApp, ui: &mut Ui, id: &str) {
    match id {
        "swatches" => swatches::show(app, ui),
        "color" => color::show(app, ui),
        "colorGuide" => color_guide::show(app, ui),
        "stroke" => stroke::show(app, ui),
        "transparency" => transparency::show(app, ui),
        "appearance" => appearance::show(app, ui),
        "graphicStyles" => graphic_styles::show(app, ui),
        "align" => align::show(app, ui),
        "pathfinder" => pathfinder::show(app, ui),
        "transform" => transform::show(app, ui),
        "history" => history::show(app, ui),
        "actions" => actions::show(app, ui),
        "info" => info::show(app, ui),
        "separations" => separations::show(app, ui),
        "artboards" => artboards::show(app, ui),
        "gradient" => gradient::show(app, ui),
        "character" => character::show(app, ui),
        "paragraph" => paragraph::show(app, ui),
        "glyphs" => glyphs::show(app, ui),
        "navigator" => navigator::show(app, ui),
        "brushes" => brushes::show(app, ui),
        "symbols" => symbols::show(app, ui),
        "patternOptions" => pattern_options::show(app, ui),
        "imageTrace" => image_trace::show(app, ui),
        "openType" => opentype::show(app, ui),
        "docInfo" => doc_info::show(app, ui),
        "charStyles" => text_styles::show(app, ui, text_styles::Kind::Char),
        "paraStyles" => text_styles::show(app, ui, text_styles::Kind::Para),
        "magicWand" => magic_wand::show(app, ui),
        "tabs" => tabs::show(app, ui),
        flattener_preview::ID => flattener_preview::show(app, ui),
        "attributes" => attributes::show(app, ui),
        "colorThemes" => color_themes::show(app, ui),
        links::ID => links::show(app, ui),
        bibliography::ID => bibliography::show(app, ui),
        asset_export::ID => asset_export::show(app, ui),
        css_properties::ID => css_properties::show(app, ui),
        three_d::ID => three_d::show(app, ui),
        uv_map::ID => uv_map::show(app, ui),
        svg_interactivity::ID => svg_interactivity::show(app, ui),
        variables::ID => variables::show(app, ui),
        _ => {
            dim_label(ui, tl!("This panel is on the roadmap (see the parity plan)."));
        }
    }
}

/// Items of a panel's (≡) menu. Unimplemented Illustrator items are listed disabled.
pub fn panel_menu_items(app: &mut SplinxApp, ui: &mut Ui, id: &str) {
    match id {
        "swatches" => swatches::menu(app, ui),
        "color" => color::menu(app, ui),
        "colorGuide" => color_guide::menu(app, ui),
        "stroke" => stroke::menu(app, ui),
        "transparency" => transparency::menu(app, ui),
        "appearance" => appearance::menu(app, ui),
        "graphicStyles" => graphic_styles::menu(app, ui),
        "align" => align::menu(app, ui),
        "pathfinder" => pathfinder::menu(app, ui),
        "transform" => transform::menu(app, ui),
        "history" => history::menu(app, ui),
        "info" => info::menu(app, ui),
        "separations" => separations::menu(app, ui),
        "artboards" => artboards::menu(app, ui),
        "gradient" => gradient::menu(app, ui),
        "character" => character::menu(app, ui),
        "paragraph" => paragraph::menu(app, ui),
        "glyphs" => glyphs::menu(app, ui),
        "navigator" => navigator::menu(app, ui),
        "brushes" => brushes::menu(app, ui),
        "symbols" => symbols::menu(app, ui),
        "patternOptions" => pattern_options::menu(app, ui),
        "imageTrace" => image_trace::menu(app, ui),
        "openType" => opentype::menu(app, ui),
        "docInfo" => doc_info::menu(app, ui),
        "charStyles" => text_styles::menu(app, ui, text_styles::Kind::Char),
        "paraStyles" => text_styles::menu(app, ui, text_styles::Kind::Para),
        "magicWand" => magic_wand::menu(app, ui),
        "tabs" => tabs::menu(app, ui),
        flattener_preview::ID => flattener_preview::menu(app, ui),
        "attributes" => attributes::menu(app, ui),
        "colorThemes" => color_themes::menu(app, ui),
        "layers" => layers::menu(app, ui),
        links::ID => links::menu(app, ui),
        bibliography::ID => bibliography::menu(app, ui),
        asset_export::ID => asset_export::menu(app, ui),
        css_properties::ID => css_properties::menu(app, ui),
        "script" => crate::script::menu(app, ui),
        _ => {
            ui.add_enabled(false, egui::Button::new(tl!("No options")).frame(false));
        }
    }
}

/// The ≡ panel-menu button drawn into `rect` (the right end of a panel's title/tab strip).
pub fn panel_menu(app: &mut SplinxApp, ui: &mut Ui, id: &str, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    let resp = ui.interact(rect, ui.id().with(("panel-menu", id)), Sense::click());
    icons::paint(ui, "menu", rect.shrink(1.0), if resp.hovered() { t.text_strong } else { t.text_dim });
    let resp = resp.on_hover_text(tl!("Panel menu"));
    egui::Popup::menu(&resp).show(|ui| {
        crate::widgets::menu_scroll(ui, |ui| {
            ui.set_min_width(220.0);
            panel_menu_items(app, ui, id);
        });
    });
}

/// The dock's Insert tab: the gallery of ready-made building blocks ([`insert`]).
pub fn libraries(app: &mut SplinxApp, ui: &mut Ui) {
    insert::show(app, ui);
}

// ---------- shared helpers ----------

/// The paint command of the active proxy (Fill or Stroke), or of the inactive one.
pub(crate) fn proxy_cmd(app: &SplinxApp, inactive: bool) -> &'static str {
    if app.session.fill_active != inactive { "paint.setFill" } else { "paint.setStroke" }
}

/// The first selected node, borrowed (for per-frame reads that need no copy of it).
fn first_node(app: &SplinxApp) -> Option<&Node> {
    let st = app.session.active()?;
    st.selection.objects.first().and_then(|id| st.doc.node(*id))
}

/// Is Alt held? A click on a colour then paints the inactive proxy.
pub(crate) fn alt_held(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.alt)
}

/// Apply a clicked colour, swatch or None (`params`: `{color}`, `{swatch}` or `{none}`) to the
/// active proxy, or with Alt held to the inactive one, which stays behind.
pub(crate) fn apply_click(app: &mut SplinxApp, ui: &Ui, mut params: Value) {
    let alt = alt_held(ui);
    params["focus"] = json!(!alt);
    app.run(proxy_cmd(app, alt), params).ok();
}

/// Fill and stroke as the proxies show them ([`splinx_engine::Session::proxy_paints`]: the
/// Appearance panel's active item for the proxy of its kind, else the first selected object's, a
/// group's first painted object's, else the defaults for new art).
pub(crate) fn current_paints(app: &SplinxApp) -> (Paint, Paint) {
    app.session.proxy_paints()
}

/// Whether the selected objects' fills and strokes differ (the proxies show "?"), cached per
/// document revision and Appearance panel item.
pub(crate) fn mixed_paints(app: &SplinxApp, ctx: &egui::Context) -> (bool, bool) {
    let Some(st) = app.session.active() else { return (false, false) };
    let key = (st.uid, st.revision, app.session.appearance_item());
    match pstate::<Option<((u64, u64, Option<usize>), (bool, bool))>>(ctx, "proxy-mixed") {
        Some((k, mixed)) if k == key => mixed,
        _ => {
            let mixed = app.session.proxy_mixed();
            set_pstate(ctx, "proxy-mixed", Some((key, mixed)));
            mixed
        }
    }
}

/// The stroke the Stroke panel, Control bar and Properties show: while the Type tool edits text,
/// the selected characters' stroke, else [`splinx_engine::Session::shown_stroke`].
pub(crate) fn current_stroke(app: &SplinxApp) -> Option<StrokeLayer> {
    if character::text_editing(app).is_some() {
        return character::text_style(app).map(|(c, _)| c.stroke_layer());
    }
    app.session.shown_stroke()
}

/// Which Stroke panel values the selection doesn't share and whether Align Stroke applies
/// ([`splinx_engine::DocState::stroke_mixed`]), cached per document revision. While the Type
/// tool edits text, the selected characters' stroke shows as it is.
pub(crate) fn stroke_mixed(app: &SplinxApp, ctx: &egui::Context) -> StrokeMixed {
    let Some(st) = app.session.active().filter(|_| character::text_editing(app).is_none()) else { return StrokeMixed::default() };
    let key = (st.uid, st.revision);
    match pstate::<Option<((u64, u64), StrokeMixed)>>(ctx, "stroke-mixed") {
        Some((k, mixed)) if k == key => mixed,
        _ => {
            let mixed = st.stroke_mixed();
            set_pstate(ctx, "stroke-mixed", Some((key, mixed)));
            mixed
        }
    }
}

/// Opacity and blend mode as the Transparency panel and Control bar show them: the Appearance
/// panel's active item's, else the first selected object's.
pub(crate) fn current_transparency(app: &SplinxApp) -> Option<(f32, BlendMode)> {
    let n = first_node(app)?;
    Some(match app.session.appearance_item().and_then(|i| n.appearance.items.get(i)) {
        Some(it) => (it.opacity(), it.blend()),
        None => (n.opacity, n.blend),
    })
}

/// Is the active proxy "?" (the selected objects' paints differ)?
pub(crate) fn active_mixed(app: &SplinxApp, ctx: &egui::Context) -> bool {
    let (f, s) = mixed_paints(app, ctx);
    if app.session.fill_active { f } else { s }
}

/// The paint behind the active proxy.
pub(crate) fn active_paint(app: &SplinxApp) -> Paint {
    let (f, s) = current_paints(app);
    if app.session.fill_active { f } else { s }
}

/// Draw the Fill/Stroke proxy and handle its clicks through commands.
pub(crate) fn proxy(app: &mut SplinxApp, ui: &mut Ui, size: f32) {
    let (f, s) = current_paints(app);
    let mixed = mixed_paints(app, ui.ctx());
    let c = crate::widgets::fill_stroke_proxy(ui, &f, &s, mixed, app.session.fill_active, size);
    if (c.fill && !app.session.fill_active) || (c.stroke && app.session.fill_active) {
        app.run("paint.toggleActive", json!({})).ok();
    }
    if c.swap {
        app.run("paint.swap", json!({})).ok();
    }
    if c.default {
        app.run("paint.default", json!({})).ok();
    }
    if let Some(stroke) = c.pick {
        app.run("ui.colorPicker", json!({ "stroke": stroke })).ok();
    }
}

/// The Fill (or `stroke`) chip of the Control bar and the Properties panel, `size` square (with a
/// `chevron` after it): the proxy's paint, "?" when the selected objects' paints differ. A click
/// brings that proxy forward and opens a popover with the Swatches panel; Shift-click (or the
/// popover's toggle) shows the Color panel's mixer instead.
pub(crate) fn paint_chip(app: &mut SplinxApp, ui: &mut Ui, stroke: bool, size: f32, chevron: bool) {
    let (fill, stroke_paint) = current_paints(app);
    let mixed = mixed_paints(app, ui.ctx());
    let (paint, mixed) = if stroke { (stroke_paint, mixed.1) } else { (fill, mixed.0) };
    // A gradient mesh or a symbol instance shows the colours it is drawn in.
    let art = if mixed { None } else { proxy_art(app, ui.ctx(), stroke) };
    let resp = crate::widgets::chip_button(ui, size, chevron, |ui, chip| match &art {
        Some(a) => a.paint(ui, chip, stroke, stroke.then_some(size * 0.25)),
        None => {
            crate::widgets::proxy_chip(ui, chip, &paint, mixed, stroke.then_some(size * 0.25));
        }
    });
    let resp = resp.on_hover_text(match &art {
        Some(a) => a.tooltip(stroke),
        None if stroke => tl!("Stroke: click for swatches, Shift-click for the color mixer").to_string(),
        None => tl!("Fill: click for swatches, Shift-click for the color mixer").to_string(),
    });
    if resp.clicked() {
        app.run("paint.toggleActive", json!({ "fill": !stroke })).ok();
        set_pstate(ui.ctx(), MIXER, ui.input(|i| i.modifiers.shift));
    }
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(POPOVER_WIDTH)
        .show(|ui| paint_popover(app, ui));
}

/// The chip popovers' width (a narrow Swatches or Color panel).
const POPOVER_WIDTH: f32 = 248.0;
/// Panel state: the chip popovers show the Color panel's mixer instead of the swatches.
const MIXER: &str = "paint-popover-mixer";

/// The body of a Fill/Stroke chip popover: a Swatches / Color mixer toggle above that panel's body.
fn paint_popover(app: &mut SplinxApp, ui: &mut Ui) {
    ui.set_width(POPOVER_WIDTH);
    let mixer: bool = pstate(ui.ctx(), MIXER);
    ui.horizontal(|ui| {
        for (icon, tip, m) in [("swatch-book", "Swatches", false), ("palette", "Color Mixer (Shift-click the chip)", true)] {
            if crate::widgets::icon_button(ui, icon, tip, mixer == m, 22.0).clicked() {
                set_pstate(ui.ctx(), MIXER, m);
            }
        }
    });
    crate::widgets::divider(ui);
    if mixer {
        color::show(app, ui);
    } else {
        swatches::popover(app, ui);
    }
}

/// Run `cmd` live: while dragging, preview on top of an interaction snapshot; on release, commit
/// it as one undo step. Falls back to a plain run when no document is open.
pub(crate) fn live_run(app: &mut SplinxApp, label: &str, cmd: &str, params: Value, phase: Live) {
    match phase {
        Live::Idle => {}
        Live::Dragging | Live::Released => {
            if app.session.begin_interaction(label).is_ok() {
                if let Err(e) = app.session.preview(cmd, &params) {
                    app.ui.status = e.to_string();
                }
                if phase == Live::Released {
                    app.session.commit_interaction().ok();
                }
                app.sync_views();
            } else if phase == Live::Released {
                app.run(cmd, params).ok();
            }
        }
    }
}

/// Per-panel UI state kept in egui memory (not document state).
pub(crate) fn pstate<T: Clone + Default + Send + Sync + 'static>(ctx: &egui::Context, key: &str) -> T {
    ctx.data(|d| d.get_temp::<T>(egui::Id::new(("panel-state", key)))).unwrap_or_default()
}
pub(crate) fn set_pstate<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &str, v: T) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("panel-state", key)), v));
}

/// [`crate::i18n::label_or_name`] in the UI language.
pub(crate) fn label_or_name(s: &str, built_in: bool) -> &str {
    crate::i18n::label_or_name(crate::i18n::current(), s, built_in)
}

/// "Recent Colors" header + a row of chips (the Session's recent colours, which every paint
/// command feeds); clicking one applies it to the active proxy (Alt: the inactive one).
pub(crate) fn recent_colors_row(app: &mut SplinxApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    crate::widgets::subheader(ui, "Recent Colors");
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let mut chosen = None;
    for (i, c) in app.session.recent_colors.iter().enumerate() {
        let cell = Rect::from_min_size(r.min + vec2(3.0 + i as f32 * 19.0, 3.0), vec2(16.0, 16.0));
        if cell.right() > r.right() - 2.0 {
            break;
        }
        let resp = ui.interact(cell, ui.id().with(("recent", i)), Sense::click());
        crate::widgets::swatch_tile(ui, cell, &Paint::solid(*c), false, resp.hovered());
        if resp.on_hover_text(c.to_hex()).clicked() {
            chosen = Some(*c);
        }
    }
    if let Some(c) = chosen {
        apply_click(app, ui, json!({"color": color_json(&c)}));
    }
}

/// A colour as command JSON, keeping its model.
pub(crate) use splinx_tools::params::color_json;

/// Paint as command params (`{color}`, `{swatch, tint?}`, `{none}`, `{gradient}` (lossless) or
/// `{pattern}`).
pub(crate) fn paint_params(p: &Paint) -> Value {
    match p {
        Paint::None => json!({"none": true}),
        Paint::Solid { swatch: Some(n), tint, .. } if *tint < 1.0 => json!({"swatch": n, "tint": tint * 100.0}),
        Paint::Solid { swatch: Some(n), .. } => json!({"swatch": n}),
        Paint::Solid { color, .. } => json!({"color": color_json(color)}),
        Paint::Gradient(g) => json!({"gradient": splinx_tools::params::gradient_params(g)}),
        Paint::Pattern { pattern, .. } => json!({"pattern": pattern}),
    }
}

/// Egui colour of a document colour.
pub(crate) fn c32(c: &Color) -> egui::Color32 {
    let [r, g, b, _] = c.to_rgba8(1.0);
    egui::Color32::from_rgb(r, g, b)
}

/// A labelled empty-state message used by list panels.
pub(crate) fn empty_state(ui: &mut Ui, icon: &str, title: &str, body: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        icons::icon(ui, icon, 28.0, t.text_disabled);
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tl!(title)).size(12.5).color(t.text));
        ui.label(egui::RichText::new(tl!(body)).size(11.5).color(t.text_dim));
    });
    ui.add_space(12.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_params_roundtrip_shapes() {
        assert_eq!(paint_params(&Paint::None), json!({"none": true}));
        let p = paint_params(&Paint::solid(Color::cmyk(0.1, 0.2, 0.3, 0.4)));
        assert!((p["color"]["k"].as_f64().unwrap() - 0.4).abs() < 1e-6);
        let g = Paint::Gradient(Box::new(splinx_color::GradientPaint::new(Default::default())));
        let p = paint_params(&g);
        assert_eq!(p["gradient"]["kind"], "linear");
        assert_eq!(p["gradient"]["stops"].as_array().unwrap().len(), 2);
        assert_eq!(paint_params(&splinx_doc::pattern::pattern_paint("Dots")), json!({"pattern": "Dots"}));
        assert_eq!(p["gradient"]["stops"][0]["midpoint"], json!(0.5));
        let tint = Paint::Solid { color: Color::gray(0.5), swatch: Some("Ink".into()), tint: 0.5 };
        assert_eq!(paint_params(&tint), json!({"swatch": "Ink", "tint": 50.0}), "a tint keeps its percentage");
    }

    /// The Inspector's Appearance rows, drawn headless: every text shown.
    fn inspector_texts(app: &mut SplinxApp) -> Vec<String> {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut texts = vec![];
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 1400.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| properties::show(app, ui));
            out.textures_delta.clear();
            texts.clear();
            fn walk(s: &egui::Shape, v: &mut Vec<String>) {
                match s {
                    egui::Shape::Text(t) => v.push(t.galley.text().to_string()),
                    egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        texts
    }

    /// A gradient mesh's Fill shows its point colours ("Gradient mesh"), not "none"; a symbol
    /// instance shows the colours of its symbol.
    #[test]
    fn meshes_and_symbols_show_the_colours_they_are_drawn_in() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 80})).unwrap();
        app.run("paint.setFill", json!({"color": "#3b5bdb"})).unwrap();
        app.run("object.mesh.create", json!({"rows": 2, "cols": 3})).unwrap();
        let ctx = egui::Context::default();
        match proxy_art(&app, &ctx, false) {
            Some(ProxyArt::Mesh { rows: 2, cols: 3, colors }) => {
                assert_eq!(colors.len(), 12);
                assert!(colors.contains(&egui::Color32::from_rgb(0x3b, 0x5b, 0xdb)), "{colors:?}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(proxy_art(&app, &ctx, false).and_then(|a| a.caption(false)).as_deref(), Some("Gradient mesh, 2 × 3"));
        assert!(inspector_texts(&mut app).iter().any(|t| t == "Gradient mesh, 2 × 3"));

        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 80})).unwrap();
        app.run("paint.setFill", json!({"color": "#e03131"})).unwrap();
        app.run("symbol.new", json!({"name": "Red"})).unwrap();
        let ctx = egui::Context::default();
        match proxy_art(&app, &ctx, false) {
            Some(ProxyArt::Symbol { name, fills, .. }) => {
                assert_eq!(name, "Red");
                assert_eq!(fills, [egui::Color32::from_rgb(0xe0, 0x31, 0x31)]);
            }
            other => panic!("{other:?}"),
        }
        assert!(inspector_texts(&mut app).iter().any(|t| t == "From symbol “Red”"));
        // An ordinary path: its own fill, no caption.
        app.run("shape.rectangle", json!({"x": 200, "y": 20, "width": 40, "height": 40})).unwrap();
        assert!(proxy_art(&app, &egui::Context::default(), false).is_none());

        // A clip instance with its own colour control value: the chip shows that colour, not the symbol's.
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let bar = app
            .run("shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 40, "appearance": {"fill": "#3B5BDB", "stroke": null}}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        app.run("object.setProps", json!({"name": "Bar"})).unwrap();
        app.run("anim.setKey", json!({"ids": [bar], "prop": "opacity", "t": 0, "value": 100})).unwrap();
        let inst = app.run("anim.clip.make", json!({"ids": [bar], "name": "Badge"})).unwrap()["id"].as_u64().unwrap();
        app.run("anim.clip.control", json!({"symbol": "Badge", "name": "Colour", "target": "Bar", "prop": "fill"})).unwrap();
        app.run("anim.clip.set", json!({"ids": [inst], "values": {"Colour": "#E8590C"}})).unwrap();
        app.run("select.set", json!({"ids": [inst]})).unwrap();
        match proxy_art(&app, &egui::Context::default(), false) {
            Some(ProxyArt::Symbol { fills, .. }) => assert_eq!(fills, [egui::Color32::from_rgb(0xe8, 0x59, 0x0c)]),
            other => panic!("{other:?}"),
        }
    }
}
#[cfg(test)]
mod tests_appearance;
#[cfg(test)]
mod tests_asset_export;
#[cfg(test)]
mod tests_brush_symbol_libraries;
#[cfg(test)]
mod tests_constrain;
#[cfg(test)]
mod tests_css_properties;
#[cfg(test)]
mod tests_effectedit;
#[cfg(test)]
mod tests_freeform;
#[cfg(test)]
mod tests_gradient_types;
#[cfg(test)]
mod tests_links;
#[cfg(test)]
mod tests_maskview;
#[cfg(test)]
mod tests_stroke;
#[cfg(test)]
mod tests_strokedepth;
#[cfg(test)]
mod tests_strokeux;
#[cfg(test)]
mod tests_style_libraries;
#[cfg(test)]
mod tests_three_d;
#[cfg(test)]
mod tests_units;
