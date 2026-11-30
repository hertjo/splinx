//! Edit → Preferences (⌘K): Illustrator-style category list + fields, rendered from the engine's
//! preference table ([`PREF_SPECS`]). The dialog edits a working copy in `Dialog::fields`
//! (one field per preference key, so agents can `ui.dialog.set` any of them) and OK applies it
//! through `prefs.set`. Also: persistence of engine prefs inside `UiState` and the per-frame
//! application of the UI-side preferences (brightness, canvas colour, UI scaling, render threads).
//! Preferences kept for features not built yet ([`splinx_engine::cmd::prefscmds::HIDDEN_PREFS`])
//! aren't shown, and a category left with none isn't listed.

use serde_json::{Map, Value, json};
use splinx_engine::Prefs;
use splinx_engine::cmd::prefscmds::{PREF_CATEGORIES, PREF_GROUPS, PrefKind, shown_categories, shown_specs};

use crate::state::Dialog;
use crate::theme::{self, Brightness, Tokens};
use crate::{SplinxApp, widgets};

/// UI-only fields shown in the dialog (backed by `UiState`, not engine prefs).
pub const UI_FIELDS: &[(&str, &str, &str)] = &[
    ("__smartGuides", "Smart Guides", "Smart Guides (View → Smart Guides)"),
    ("__snapToGrid", "Guides & Grid", "Snap to Grid"),
    ("__taskBar", "General", "Enable Contextual Task Bar"),
];

/// The dialog's categories: the engine's with a shown preference (or a dialog-only field), then
/// (desktop) the agents' house style.
fn categories() -> Vec<&'static str> {
    let shown = shown_categories();
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut c: Vec<&'static str> = PREF_CATEGORIES.iter().copied().filter(|c| shown.contains(c) || UI_FIELDS.iter().any(|f| f.1 == *c)).collect();
    #[cfg(not(target_arch = "wasm32"))]
    c.push(crate::agent::style_prefs::CATEGORY);
    #[cfg(not(target_arch = "wasm32"))]
    c.push(crate::storage_prefs::CATEGORY);
    c
}

pub fn open(app: &mut SplinxApp, category: Option<&str>) {
    // One field per preference key or group (the flattener presets have commands of their own).
    let mut fields: Map<String, Value> = app.session.prefs.to_json().as_object().cloned().unwrap_or_default();
    fields.retain(|k, _| splinx_engine::cmd::prefscmds::spec(k).is_some() || PREF_GROUPS.contains(&k.as_str()));
    // Units ▸ General shows (and OK sets) the open document's units.
    if let Some(st) = app.session.active() {
        fields.insert("unitsGeneral".into(), json!(st.doc.units.key()));
    }
    let cat = category.and_then(|c| categories().into_iter().find(|x| x.eq_ignore_ascii_case(c))).unwrap_or(PREF_CATEGORIES[0]);
    fields.insert("__category".into(), json!(cat));
    #[cfg(not(target_arch = "wasm32"))]
    crate::agent::style_prefs::open(&mut fields);
    fields.insert("__smartGuides".into(), json!(app.ui.view.smart_guides));
    fields.insert("__snapToGrid".into(), json!(app.ui.view.snap_to_grid));
    fields.insert("__taskBar".into(), json!(app.ui.task_bar));
    app.ui.dialog = Some(Dialog { kind: "preferences".into(), fields });
}

/// OK: validate and apply every preference in the dialog (nothing changes on error).
pub fn confirm(app: &mut SplinxApp) -> Result<Value, String> {
    let Some(d) = app.ui.dialog.clone() else { return Err("no dialog open".into()) };
    let values: Map<String, Value> = d.fields.iter().filter(|(k, _)| !k.starts_with("__")).map(|(k, v)| (k.clone(), v.clone())).collect();
    app.run("prefs.set", json!({ "values": values }))?;
    #[cfg(not(target_arch = "wasm32"))]
    crate::agent::style_prefs::confirm(&d.fields)?;
    app.ui.view.smart_guides = d.fields.get("__smartGuides").and_then(Value::as_bool).unwrap_or(app.ui.view.smart_guides);
    app.ui.view.snap_to_grid = d.fields.get("__snapToGrid").and_then(Value::as_bool).unwrap_or(app.ui.view.snap_to_grid);
    app.ui.task_bar = d.fields.get("__taskBar").and_then(Value::as_bool).unwrap_or(app.ui.task_bar);
    app.ui.dialog = None;
    app.ui.engine_prefs = app.session.prefs.to_json();
    Ok(Value::Null)
}

/// Copy the engine prefs into `UiState` so the host persists them with the UI state.
pub fn snapshot(app: &mut SplinxApp) {
    app.ui.engine_prefs = app.session.prefs.to_json();
}

/// Restore engine prefs from `UiState` after the host loaded saved UI state.
pub fn restore(app: &mut SplinxApp) {
    let mut p: Prefs = serde_json::from_value(app.ui.engine_prefs.clone()).unwrap_or_default();
    if app.ui.engine_prefs.is_null() {
        // Older preference files: keep the saved brightness.
        p.ui_brightness = app.ui.brightness.id().into();
    }
    // Older versions saved four brightness levels: map them onto the theme choices.
    p.ui_brightness = Brightness::from_saved(&p.ui_brightness).id().into();
    // Older preference files kept the interface language with the UI state; English was the
    // default there, so only another language is carried over (onto an unset preference).
    if let Some(code) = app.ui.legacy_language.take()
        && p.interface_language == "auto"
        && code != "en"
        && crate::i18n::Lang::from_code(&code).is_some()
    {
        p.interface_language = code;
    }
    app.session.apply_prefs(p);
}

/// How long the pointer rests on a control before its tooltip shows (egui's default).
const TOOLTIP_DELAY: f32 = 0.5;

#[derive(Clone, Copy, PartialEq)]
struct Applied {
    /// The resolved palette (System follows the operating system's appearance).
    dark: bool,
    white_canvas: bool,
    threads: i32,
    /// General › Anti-aliased Artwork (the canvas redraws when it changes).
    anti_aliased: bool,
    /// Performance › GPU Performance and File Handling › Display Bitmaps as Anti-aliased Images
    /// (the canvas redraws when they change).
    gpu: bool,
    smooth_bitmaps: bool,
}

/// Per frame: push UI-side preferences into egui / the renderer when they change.
pub fn apply_runtime(app: &mut SplinxApp, ctx: &egui::Context) {
    let p = &app.session.prefs;
    if let Some(b) = Brightness::parse(&p.ui_brightness)
        && b != app.ui.brightness
    {
        app.ui.brightness = b;
    }
    // Cheap per-frame check: the palette is re-applied only when the resolved value changes.
    let dark = app.ui.brightness.is_dark(ctx.system_theme());
    let want = Applied {
        dark,
        white_canvas: p.canvas_color == "white",
        threads: p.render_threads,
        anti_aliased: p.anti_aliased_artwork,
        gpu: p.gpu_performance,
        smooth_bitmaps: p.anti_aliased_bitmaps,
    };
    let id = egui::Id::new("sx-applied-prefs");
    let prev: Option<Applied> = ctx.data(|d| d.get_temp::<Option<Applied>>(id)).flatten();
    if prev != Some(want) {
        theme::apply(ctx, want.dark);
        if want.white_canvas {
            let mut t = Tokens::get(ctx);
            t.pasteboard = egui::Color32::WHITE;
            ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, t));
        }
        if prev.is_some_and(|pr| pr.threads != want.threads) {
            splinx_render::set_default_threads(u16::try_from(want.threads).ok());
            app.canvas.renderer.threads = splinx_render::default_threads();
            app.canvas.worker = None;
            app.canvas.worker_started = false;
        }
        app.canvas.key = None;
        app.split.invalidate();
        ctx.data_mut(|d| d.insert_temp(id, Some(want)));
    }
    crate::widgets::set_bare_numbers_are_points(app.session.prefs.numbers_without_units_are_points);
    // General › Show Tool Tips: off, no tooltip waits long enough to show.
    let delay = if app.session.prefs.show_tool_tips { TOOLTIP_DELAY } else { f32::INFINITY };
    if ctx.global_style().interaction.tooltip_delay != delay {
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
    }
    let z = app.session.prefs.ui_scaling.clamp(0.75, 2.0) as f32;
    if (ctx.zoom_factor() - z).abs() > 1e-3 {
        ctx.set_zoom_factor(z);
    }
}

pub fn show(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(mut d) = app.ui.dialog.clone() else { return };
    let t = Tokens::get(ctx);
    let (mut ok, mut cancel, mut reset) = (false, false, false);
    egui::Area::new(egui::Id::new("modal-dim")).order(egui::Order::Middle).fixed_pos(egui::pos2(0.0, 0.0)).show(ctx, |ui| {
        ui.allocate_rect(ctx.content_rect(), egui::Sense::click());
    });
    let cats = categories();
    let cat = d.str("__category");
    let cat = cats.iter().find(|c| **c == cat).copied().unwrap_or(PREF_CATEGORIES[0]);
    let notes = Notes { script_python: script_python_note(app) };
    egui::Window::new(tl!("Preferences"))
        .id(egui::Id::new("dialog-preferences"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, -20.0])
        .frame(egui::Frame::window(&ctx.global_style()).fill(t.panel).inner_margin(egui::Margin::same(20)))
        .show(ctx, |ui| {
            ui.set_width(760.0);
            ui.label(egui::RichText::new(tl!("Preferences")).font(theme::semibold(16.0)).color(t.text));
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                // Category list.
                egui::Frame::NONE.fill(t.panel_darker).corner_radius(egui::CornerRadius::same(4)).inner_margin(egui::Margin::same(6)).show(
                    ui,
                    |ui| {
                        ui.set_width(196.0);
                        ui.set_min_height(430.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for c in &cats {
                                let sel = *c == cat;
                                let text = egui::RichText::new(tl!(*c)).size(12.5).color(if sel { t.text_strong } else { t.text });
                                let b = egui::Button::selectable(sel, text).frame_when_inactive(false).min_size(egui::vec2(184.0, 24.0));
                                if ui.add(b).clicked() {
                                    d.fields.insert("__category".into(), json!(c));
                                }
                            }
                        });
                    },
                );
                ui.add_space(14.0);
                // Fields.
                ui.vertical(|ui| {
                    ui.set_width(530.0);
                    ui.label(egui::RichText::new(tl!(cat)).font(theme::semibold(14.0)).color(t.text_strong));
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().id_salt(("prefs", cat)).max_height(400.0).auto_shrink([false, false]).show(ui, |ui| {
                        category_fields(ui, &mut d, cat, &notes);
                    });
                });
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if widgets::secondary_button(ui, tl!("Reset Preferences"))
                    .on_hover_text(tl!("Restore every preference to its default (applied on OK)"))
                    .clicked()
                {
                    reset = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::primary_button(ui, tl!("OK")).clicked() {
                        ok = true;
                    }
                    ui.add_space(8.0);
                    if widgets::secondary_button(ui, tl!("Cancel")).clicked() {
                        cancel = true;
                    }
                    ui.add_space(16.0);
                    let i = cats.iter().position(|c| *c == cat).unwrap_or(0);
                    if ui.add_enabled(i + 1 < cats.len(), egui::Button::new(tl!("Next"))).clicked() {
                        d.fields.insert("__category".into(), json!(cats[i + 1]));
                    }
                    if ui.add_enabled(i > 0, egui::Button::new(tl!("Previous"))).clicked() {
                        d.fields.insert("__category".into(), json!(cats[i - 1]));
                    }
                });
            });
        });
    if reset {
        for (k, v) in Prefs::default().to_json().as_object().cloned().unwrap_or_default() {
            d.fields.insert(k, v);
        }
    }
    app.ui.dialog = Some(d);
    if cancel {
        app.ui.dialog = None;
    } else if ok && let Err(e) = confirm(app) {
        app.status(e);
    }
}

/// What some fields show beside their value (from the app's state, not the preference).
#[derive(Default)]
struct Notes {
    /// Under `scriptPython`: which Python Auto picked.
    script_python: String,
}

/// The note under Python Interpreter: what Auto (an empty field) found and what the field takes.
fn script_python_note(app: &SplinxApp) -> String {
    let found = match (&app.script.python, app.script.python_for.as_deref()) {
        (_, None) if app.services.find_python.is_none() => String::new(),
        (Some(p), Some(pref)) => {
            let now = if crate::script::python_is_auto(pref) { tl!("Auto finds:") } else { tl!("Scripts run with:") };
            format!("{now} {}.\n", p.describe())
        }
        _ => format!("{}\n", tl!("Looking for Python…")),
    };
    format!(
        "{found}{}",
        tl!(
            "Empty (Auto): the first Python that has numpy and Pillow (an active virtualenv, ~/.cache/splinx-venv, uv, then python3). A path or command picks one; “uv” runs scripts through uv."
        )
    )
}

fn category_fields(ui: &mut egui::Ui, d: &mut Dialog, cat: &str, notes: &Notes) {
    #[cfg(not(target_arch = "wasm32"))]
    if cat == crate::agent::style_prefs::CATEGORY {
        return crate::agent::style_prefs::show(ui, d);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if cat == crate::storage_prefs::CATEGORY {
        return crate::storage_prefs::show(ui, d);
    }
    let t = Tokens::get(ui.ctx());
    let mut section = "";
    let mut first = true;
    let specs: Vec<_> = shown_specs().filter(|s| s.category == cat).collect();
    for (key, c, label) in UI_FIELDS {
        if *c == cat && cat != "Smart Guides" {
            bool_row(ui, d, key, label);
        }
    }
    if cat == "Smart Guides" {
        bool_row(ui, d, "__smartGuides", UI_FIELDS[0].2);
        ui.add_space(4.0);
    }
    for sp in specs {
        if sp.section != section {
            section = sp.section;
            if !section.is_empty() {
                if !first {
                    ui.add_space(8.0);
                }
                ui.label(egui::RichText::new(tl!(section)).font(theme::semibold(12.5)).color(t.text_strong));
                ui.add_space(2.0);
            }
        }
        first = false;
        let v = d.fields.get(sp.key).cloned().unwrap_or(Value::Null);
        match sp.kind {
            PrefKind::Bool => bool_row(ui, d, sp.key, sp.label),
            PrefKind::Num { min, max, unit } => {
                labeled(ui, sp.label, |ui| {
                    let mut x = v.as_f64().unwrap_or(min);
                    let r = if sp.key == "uiScaling" {
                        ui.add(egui::Slider::new(&mut x, min..=max).step_by(0.05).text(tl!("Smaller ↔ Larger")))
                    } else {
                        let speed = if max - min > 100.0 { 0.5 } else { 0.05 };
                        ui.add(egui::DragValue::new(&mut x).range(min..=max).speed(speed).max_decimals(3).suffix(format!(" {unit}")))
                    };
                    if r.changed() {
                        d.fields.insert(sp.key.into(), json!(x));
                    }
                });
            }
            PrefKind::Length { min, max, measure } => {
                // In the dialog's own Units choice, so a change there shows right away.
                let unit = splinx_doc::Unit::named(&d.str(measure.pref_key())).unwrap_or_default();
                let x = d.f64(sp.key, min);
                labeled(ui, sp.label, |ui| {
                    if let Some(x) = widgets::num_field(ui, sp.key, Some(x), unit, 110.0) {
                        d.fields.insert(sp.key.into(), json!(x.clamp(min, max)));
                    }
                });
            }
            PrefKind::Int { min, max } => {
                labeled(ui, sp.label, |ui| {
                    let mut x = v.as_i64().unwrap_or(min);
                    let r = if sp.key == "anchorSize" {
                        ui.add(egui::Slider::new(&mut x, min..=max).show_value(false).text(tl!("Size")))
                    } else {
                        ui.add(egui::DragValue::new(&mut x).range(min..=max).speed(0.2))
                    };
                    if r.changed() {
                        d.fields.insert(sp.key.into(), json!(x));
                    }
                });
            }
            PrefKind::Choice(opts) => {
                labeled(ui, sp.label, |ui| {
                    let cur = v.as_str().unwrap_or("");
                    let cur_label = opts.iter().find(|o| o.0 == cur).map(|o| o.1).unwrap_or(cur);
                    let labels: Vec<&str> = opts.iter().map(|o| o.1).collect();
                    if let Some(i) = widgets::dropdown(ui, sp.key, cur_label, &labels, 260.0) {
                        d.fields.insert(sp.key.into(), json!(opts[i].0));
                    }
                });
                if sp.key == "gpuPreference" {
                    // The window's graphics device is chosen once, when the app starts.
                    ui.label(egui::RichText::new(tl!("Applies the next time Splinx starts.")).color(t.text_dim).size(11.0));
                }
            }
            PrefKind::Color => {
                labeled(ui, sp.label, |ui| {
                    let hex = v.as_str().unwrap_or("#000000");
                    let c = splinx_color::Color::from_hex(hex).map(|c| c.to_rgba8(1.0)).unwrap_or([0, 0, 0, 255]);
                    let mut rgb = [c[0], c[1], c[2]];
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        d.fields.insert(sp.key.into(), json!(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])));
                    }
                    ui.label(egui::RichText::new(hex).color(t.text_dim).size(11.0));
                });
            }
            // One language (English only for now): nothing to choose.
            PrefKind::Text if sp.key == "interfaceLanguage" && crate::i18n::Lang::all().count() < 2 => {}
            PrefKind::Text if sp.key == "interfaceLanguage" => {
                // `auto` plus every registered language, by its own name.
                labeled(ui, sp.label, |ui| {
                    let cur = v.as_str().unwrap_or("auto");
                    let codes: Vec<&str> = std::iter::once("auto").chain(crate::i18n::Lang::all().map(|l| l.code())).collect();
                    let labels: Vec<&str> = std::iter::once(tl!("Auto")).chain(crate::i18n::Lang::all().map(|l| l.name())).collect();
                    let cur_label = codes.iter().position(|c| c.eq_ignore_ascii_case(cur)).and_then(|i| labels.get(i).copied()).unwrap_or(cur);
                    if let Some(i) = widgets::dropdown(ui, sp.key, cur_label, &labels, 260.0)
                        && let Some(code) = codes.get(i)
                    {
                        d.fields.insert(sp.key.into(), json!(code));
                    }
                });
            }
            PrefKind::Text => {
                // Opened at this field (`edit.preferences {focus}`): it takes the keyboard, once.
                let focus = d.fields.get("__focus").and_then(Value::as_str) == Some(sp.key);
                if focus {
                    d.fields.remove("__focus");
                }
                labeled(ui, sp.label, |ui| {
                    let mut s = v.as_str().unwrap_or("").to_string();
                    // Python Interpreter: "python3", the default of earlier versions, is Auto too.
                    if sp.key == "scriptPython" && crate::script::python_is_auto(&s) {
                        s.clear();
                    }
                    let mut edit = egui::TextEdit::singleline(&mut s).desired_width(260.0).id_salt(("pref", sp.key));
                    if sp.key == "scriptPython" {
                        edit = edit.hint_text(tl!("Auto"));
                    }
                    let r = ui.add(edit);
                    if focus {
                        r.request_focus();
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    if r.changed() {
                        d.fields.insert(sp.key.into(), json!(s));
                    }
                });
                if sp.key == "scriptPython" && !notes.script_python.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(214.0);
                        ui.add(egui::Label::new(egui::RichText::new(&notes.script_python).color(t.text_dim).size(11.0)).wrap());
                    });
                }
            }
        }
    }
}

fn bool_row(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str) {
    let mut b = d.bool(key);
    if crate::widgets::check(ui, tl!(label), b, true) {
        b = !b;
        d.fields.insert(key.into(), json!(b));
    }
}

fn labeled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(210.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(210.0);
            ui.add(egui::Label::new(egui::RichText::new(format!("{}{}", tl!(label), tl!(":"))).color(t.text)).truncate());
        });
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use splinx_engine::Session;

    fn app() -> SplinxApp {
        SplinxApp::new(Session::new(), Services::default())
    }

    #[test]
    fn dialog_ok_applies_prefs_and_ui_fields() {
        let mut a = app();
        open(&mut a, Some("general"));
        let d = a.ui.dialog.as_mut().unwrap();
        assert_eq!(d.str("__category"), "General");
        d.fields.insert("keyboardIncrement".into(), json!(4));
        d.fields.insert("uiBrightness".into(), json!("light"));
        d.fields.insert("__smartGuides".into(), json!(false));
        confirm(&mut a).unwrap();
        assert!(a.ui.dialog.is_none());
        assert_eq!(a.session.prefs.keyboard_increment, 4.0);
        assert_eq!(a.session.prefs.ui_brightness, "light");
        assert!(!a.ui.view.smart_guides);
        assert_eq!(a.ui.engine_prefs["keyboardIncrement"], json!(4.0));
    }

    #[test]
    fn dialog_ok_with_invalid_value_keeps_dialog_and_prefs() {
        let mut a = app();
        open(&mut a, None);
        a.ui.dialog.as_mut().unwrap().fields.insert("anchorSize".into(), json!(42));
        assert!(confirm(&mut a).is_err());
        assert!(a.ui.dialog.is_some());
        assert_eq!(a.session.prefs, Prefs::default());
    }

    #[test]
    fn prefs_persist_through_ui_state() {
        let mut a = app();
        a.run("prefs.set", json!({"key": "gridlineEvery", "value": 50})).unwrap();
        snapshot(&mut a);
        let saved = serde_json::to_vec(&a.ui).unwrap();
        let mut b = app();
        b.ui = serde_json::from_slice::<crate::UiState>(&saved).unwrap().sanitized();
        restore(&mut b);
        assert_eq!(b.session.prefs.gridline_every, 50.0);
    }

    #[test]
    fn old_pref_files_keep_their_brightness() {
        let mut a = app();
        a.ui.brightness = Brightness::Light;
        a.ui.engine_prefs = Value::Null;
        restore(&mut a);
        assert_eq!(a.session.prefs.ui_brightness, "light");
    }

    #[test]
    fn older_brightness_levels_map_onto_the_theme() {
        for (saved, theme) in [("mediumDark", "dark"), ("mediumLight", "light"), ("dark", "dark"), ("purple", "system")] {
            let mut a = app();
            let p = Prefs { ui_brightness: saved.into(), ..Prefs::default() };
            a.ui.engine_prefs = p.to_json();
            restore(&mut a);
            assert_eq!(a.session.prefs.ui_brightness, theme, "{saved}");
        }
        assert_eq!(Prefs::default().ui_brightness, "system");
    }

    #[test]
    fn system_theme_follows_the_os_appearance() {
        let mut a = app();
        let ctx = egui::Context::default();
        assert_eq!(a.ui.brightness, Brightness::System);
        let frame = |ctx: &egui::Context, theme: Option<egui::Theme>, a: &mut SplinxApp| {
            let input = egui::RawInput { system_theme: theme, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| apply_runtime(a, ui.ctx()));
            out.textures_delta.clear();
            Tokens::get(ctx)
        };
        assert!(!frame(&ctx, Some(egui::Theme::Light), &mut a).dark);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert!(frame(&ctx, Some(egui::Theme::Dark), &mut a).dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert!(frame(&ctx, None, &mut a).dark, "unknown appearance falls back to dark");
        a.run("window.brightness", json!({"brightness": "light"})).unwrap();
        assert!(!frame(&ctx, Some(egui::Theme::Dark), &mut a).dark);
        assert_eq!(a.session.prefs.ui_brightness, "light");
        assert!(a.run("window.brightness", json!({"brightness": "mediumGrey"})).is_err());
    }

    /// Performance › Graphics Processor (#306): shown with its restart note, applied by OK and
    /// saved with the UI state under the key the desktop app reads before the window opens.
    #[test]
    fn graphics_processor_preference_shows_and_persists() {
        fn texts(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut a = app();
        open(&mut a, Some("Performance"));
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        // The window sizes itself on the first frame and draws on the second.
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| show(&mut a, ui.ctx()));
        out.textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| show(&mut a, ui.ctx()));
        out.textures_delta.clear();
        let mut shown = vec![];
        out.shapes.iter().for_each(|c| texts(&c.shape, &mut shown));
        assert!(shown.iter().any(|t| t.starts_with("Graphics Processor")), "{shown:?}");
        assert!(shown.iter().any(|t| t == "Power Saving (integrated)"), "{shown:?}");
        assert!(shown.iter().any(|t| t == "Applies the next time Splinx starts."), "{shown:?}");
        a.ui.dialog.as_mut().unwrap().fields.insert("gpuPreference".into(), json!("highPerformance"));
        confirm(&mut a).unwrap();
        assert_eq!(a.session.prefs.gpu_preference, "highPerformance");
        let saved: Value = serde_json::from_slice(&serde_json::to_vec(&a.ui).unwrap()).unwrap();
        assert_eq!(saved["engine_prefs"]["gpuPreference"], json!("highPerformance"));
    }

    #[test]
    fn every_category_renders_fields() {
        for c in categories() {
            let own = c == crate::agent::style_prefs::CATEGORY || c == crate::storage_prefs::CATEGORY;
            assert!(own || shown_specs().any(|s| s.category == c) || UI_FIELDS.iter().any(|f| f.1 == c), "{c} is empty");
        }
    }

    #[test]
    fn hidden_preferences_and_their_empty_categories_are_not_shown() {
        use splinx_engine::cmd::prefscmds::HIDDEN_PREFS;
        let cats = categories();
        // Every key of Appearance of Black waits for a rich-black colour pipeline.
        assert!(!cats.contains(&"Appearance of Black"), "{cats:?}");
        assert!(cats.contains(&"General") && cats.contains(&"Smart Guides"));
        let mut a = app();
        for c in &cats {
            open(&mut a, Some(c));
            let mut d = a.ui.dialog.clone().unwrap();
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let mut out = ctx.run_ui(Default::default(), |ui| category_fields(ui, &mut d, c, &Notes::default()));
            out.textures_delta.clear();
            let mut shown = vec![];
            fn texts(s: &egui::Shape, out: &mut Vec<String>) {
                match s {
                    egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| texts(&c.shape, &mut shown));
            assert!(!shown.is_empty(), "{c} shows nothing");
            for (key, _) in HIDDEN_PREFS {
                let sp = splinx_engine::cmd::prefscmds::spec(key).unwrap();
                if sp.category == *c && !shown_specs().any(|s| s.category == *c && s.label == sp.label) {
                    assert!(!shown.iter().any(|t| t.starts_with(sp.label)), "{c} shows hidden `{key}` ({}): {shown:?}", sp.label);
                }
            }
        }
    }

    #[test]
    fn show_tool_tips_switches_every_tooltip_off_and_on() {
        let mut a = app();
        let ctx = egui::Context::default();
        apply_runtime(&mut a, &ctx);
        assert_eq!(ctx.global_style().interaction.tooltip_delay, TOOLTIP_DELAY);
        a.run("prefs.set", json!({"key": "showToolTips", "value": false})).unwrap();
        apply_runtime(&mut a, &ctx);
        assert_eq!(ctx.global_style().interaction.tooltip_delay, f32::INFINITY);
        // A hovered button with a tooltip: shown only with the preference on.
        let clock = std::cell::Cell::new(0.0);
        let shows = |ctx: &egui::Context| {
            let mut shown = false;
            for i in 0..4 {
                clock.set(clock.get() + 2.0);
                let moved = if i == 0 { vec![egui::Event::PointerMoved(egui::pos2(20.0, 15.0))] } else { vec![] };
                let raw = egui::RawInput { time: Some(clock.get()), events: moved, ..Default::default() };
                let mut out = ctx.run_ui(raw, |ui| {
                    let r = ui.button("Hover me").on_hover_text("a tooltip");
                    shown |= r.is_tooltip_open();
                });
                out.textures_delta.clear();
            }
            shown
        };
        assert!(!shows(&ctx), "off: no tooltip");
        a.run("prefs.set", json!({"key": "showToolTips", "value": true})).unwrap();
        apply_runtime(&mut a, &ctx);
        assert!(shows(&ctx), "on: the tooltip shows");
    }

    /// One click on a category opens it, also on a category whose name the Inspector behind the
    /// dialog shows too ("Units").
    #[test]
    fn one_click_opens_a_category_named_like_an_inspector_row() {
        use egui_kittest::kittest::Queryable;
        let mut a = app();
        a.run("file.new", json!({})).unwrap();
        a.run("window.panel", json!({"panel": "properties"})).unwrap();
        open(&mut a, None);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1000.0, 720.0)).build_ui_state(
            |ui, app: &mut SplinxApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        let all: Vec<egui::Rect> = h.query_all_by_label("Units").map(|n| n.rect()).collect();
        // the dialog's list is on the left of the window (the Inspector docks on the right)
        let row = all.iter().min_by(|a, b| a.left().total_cmp(&b.left())).copied().expect("the Units category");
        let c = row.center();
        h.event(egui::Event::PointerMoved(c));
        h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.run_steps(2);
        assert_eq!(h.state().ui.dialog.as_ref().map(|d| d.str("__category")), Some("Units".to_string()));
    }

    #[test]
    fn the_rounded_rectangle_dialog_starts_at_the_corner_radius() {
        let mut a = app();
        a.run("file.new", json!({})).unwrap();
        a.run("prefs.set", json!({"key": "cornerRadius", "value": 7})).unwrap();
        crate::dialogs::open_tool_dialog(&mut a, "roundedRectangle", json!({"x": 10, "y": 10}));
        assert_eq!(a.ui.dialog.as_ref().unwrap().str("radius"), "7 pt");
    }
}
