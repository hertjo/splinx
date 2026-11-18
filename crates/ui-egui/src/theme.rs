//! Design tokens (Splinx's light "paper" and dark "ink" palettes), fonts and egui style.
//!
//! The theme preference is System (follow the operating system's light or dark appearance),
//! Light or Dark. [`Brightness::is_dark`] resolves it; [`apply`] styles both of egui's themes so
//! egui never falls back to its stock look when the system flips appearance.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The UI theme preference (`uiBrightness`, `window.brightness`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    /// Follow the system's light or dark appearance.
    #[default]
    System,
    Light,
    Dark,
}

impl Brightness {
    pub const ALL: [Brightness; 3] = [Brightness::System, Brightness::Light, Brightness::Dark];
    pub fn label(self) -> &'static str {
        match self {
            Brightness::System => "System",
            Brightness::Light => "Light",
            Brightness::Dark => "Dark",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Brightness::System => "system",
            Brightness::Light => "light",
            Brightness::Dark => "dark",
        }
    }
    /// An id or label, or one of the four brightness levels older versions saved (the two
    /// darker ones read as Dark, the two lighter ones as Light).
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(b) = Self::ALL.into_iter().find(|b| b.id().eq_ignore_ascii_case(s) || b.label().eq_ignore_ascii_case(s)) {
            return Some(b);
        }
        let squashed: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        if squashed.eq_ignore_ascii_case("mediumDark") {
            Some(Brightness::Dark)
        } else if squashed.eq_ignore_ascii_case("mediumLight") {
            Some(Brightness::Light)
        } else {
            None
        }
    }
    /// A saved value: anything unknown follows the system.
    pub fn from_saved(s: &str) -> Self {
        Self::parse(s).unwrap_or_default()
    }
    /// Whether the dark palette shows, given the system appearance (dark when it is unknown).
    pub fn is_dark(self, system: Option<egui::Theme>) -> bool {
        match self {
            Brightness::Dark => true,
            Brightness::Light => false,
            Brightness::System => system != Some(egui::Theme::Light),
        }
    }
}

impl Serialize for Brightness {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

/// Never fails, so an older or damaged UI state file still loads (unknown values follow the system).
impl<'de> Deserialize<'de> for Brightness {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().map_or_else(Self::default, Self::from_saved))
    }
}

/// All colours and metrics the UI uses. Never hard-code a colour in a widget.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    pub app_bar: Color32,
    pub panel: Color32,
    pub panel_darker: Color32,
    pub input: Color32,
    pub input_border: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_disabled: Color32,
    pub icon: Color32,
    pub hover: Color32,
    pub tool_active: Color32,
    pub accent: Color32,
    pub accent_strong: Color32,
    pub row_selected: Color32,
    pub pasteboard: Color32,
    pub ruler: Color32,
    pub ruler_tick: Color32,
    pub smart_guide: Color32,
    pub guide: Color32,
    pub measure_bg: Color32,
    pub button: Color32,
    pub radius: u8,
    /// Field values, button labels, link labels.
    pub text_strong: Color32,
    /// Panel tab strips, doc-tab bar, dock header.
    pub tab_strip: Color32,
    /// Outline of secondary (outlined) buttons.
    pub button_border: Color32,
    /// The rail of sliders and scrubbers (the part the handle travels along), set off from the panel.
    pub track: Color32,
    /// Default Layer 1 selection colour and selected-anchor fill.
    pub selection: Color32,
    pub anchor_selected: Color32,
    /// Active item text in tool flyouts.
    pub flyout_active: Color32,
    /// Hint-bar / tab-bar heights etc. scale with this base font size.
    pub font_size: f32,
    /// Window Close button (custom title bar) when hovered, and its glyph there.
    pub caption_close: Color32,
    pub caption_close_text: Color32,
    /// What preview images mark (Flattener Preview highlights).
    pub highlight: Color32,
    /// The bleed outline around artboards (Document Setup → Bleed).
    pub bleed: Color32,
    /// Error marks (a missing linked file).
    pub error: Color32,
    /// Warning marks (a modified linked file).
    pub warning: Color32,
    /// The Script panel's code editor: its background, line-number gutter and current line.
    pub code_bg: Color32,
    pub code_gutter: Color32,
    pub code_line: Color32,
    /// Python syntax colours in the code editor (all readable on `code_bg` and `code_line`).
    pub syn_keyword: Color32,
    pub syn_string: Color32,
    pub syn_number: Color32,
    pub syn_comment: Color32,
    pub syn_function: Color32,
    pub syn_builtin: Color32,
    pub syn_decorator: Color32,
    /// The canvas's highlights of what a script run changed (Script panel): added objects, changed
    /// ones and the ghosts of removed ones. They lie over art on white paper in both palettes.
    pub diff_added: Color32,
    pub diff_changed: Color32,
    pub diff_removed: Color32,
    /// The second colour of duotone icons: the flat shape set off register behind the outline.
    pub icon_fill: Color32,
    /// The audio tracks (narration, sound, music, captions): each track's clips and waveforms.
    pub track_voice: Color32,
    pub track_sound: Color32,
    pub track_music: Color32,
    pub track_caption: Color32,
}

impl Tokens {
    /// The dark ("ink") palette or the light ("paper") one.
    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::ink() } else { Self::paper() }
    }

    /// Dark: deep ink-blue chrome from the app icon, a lavender-blue accent.
    pub fn ink() -> Self {
        Tokens {
            dark: true,
            app_bar: hex(0x0e1230),
            panel: hex(0x141938),
            panel_darker: hex(0x10142e),
            input: hex(0x1a2046),
            input_border: hex(0x2a3262),
            border: hex(0x0b0e27),
            divider: hex(0x222952),
            text: hex(0xe8eaf6),
            text_dim: hex(0x9aa0c0),
            text_disabled: hex(0x5d6389),
            icon: hex(0xc6cbe8),
            hover: hex(0x212857),
            tool_active: hex(0x2c3678),
            accent: hex(0x7c8cff),
            accent_strong: hex(0x5366e0),
            row_selected: hex(0x262f6a),
            pasteboard: hex(0x0b0f26),
            ruler: hex(0x10142e),
            ruler_tick: hex(0x6b7299),
            smart_guide: hex(0xff5ad1),
            guide: hex(0x4ae0ff),
            measure_bg: Color32::from_rgba_unmultiplied(17, 22, 58, 235),
            button: hex(0x1d234d),
            radius: 7,
            text_strong: hex(0xf7f8fe),
            tab_strip: hex(0x10142e),
            button_border: hex(0x2f386c),
            track: hex(0x323b72),
            selection: hex(0x7c8cff),
            anchor_selected: hex(0x7c8cff),
            flyout_active: hex(0xa9b4f5),
            font_size: 13.0,
            caption_close: hex(0xc42b1c),
            caption_close_text: Color32::WHITE,
            highlight: hex(0xff3030),
            bleed: hex(0xf03030),
            error: hex(0xf06470),
            warning: hex(0xf0b440),
            code_bg: hex(0x10142e),
            code_gutter: hex(0x10142e),
            code_line: hex(0x1a2048),
            syn_keyword: hex(0x9fadff),
            syn_string: hex(0x86dcb0),
            syn_number: hex(0xcfa8ff),
            syn_comment: hex(0x8188ad),
            syn_function: hex(0x7cd3f2),
            syn_builtin: hex(0xf2a6cf),
            syn_decorator: hex(0xf2c46d),
            diff_added: hex(0x27b385),
            diff_changed: hex(0x6b7cff),
            diff_removed: hex(0xde6576),
            icon_fill: hex(0x2fb4f5),
            track_voice: hex(0x93a0ff),
            track_sound: hex(0xf0a65e),
            track_music: hex(0x4fc7ae),
            track_caption: hex(0xa7acc8),
        }
    }

    /// Light: cool paper chrome, ink-navy text, a calm blue accent.
    pub fn paper() -> Self {
        Tokens {
            dark: false,
            app_bar: hex(0xf5f5fa),
            panel: hex(0xffffff),
            panel_darker: hex(0xf5f5fa),
            input: hex(0xf6f6fa),
            input_border: hex(0xe1e0ec),
            border: hex(0xe5e4ef),
            divider: hex(0xebeaf3),
            text: hex(0x16143c),
            text_dim: hex(0x6c6a8e),
            text_disabled: hex(0xa7a5c0),
            icon: hex(0x23206a),
            hover: hex(0xeceffb),
            tool_active: hex(0xdfe5fb),
            accent: hex(0x3b5bdb),
            accent_strong: hex(0x2b3fc4),
            row_selected: hex(0xe2e7fb),
            pasteboard: hex(0xececf4),
            ruler: hex(0xf5f5fa),
            ruler_tick: hex(0x8a8e9c),
            smart_guide: hex(0xe0389e),
            guide: hex(0x0fa3c2),
            measure_bg: Color32::from_rgba_unmultiplied(17, 22, 58, 230),
            button: hex(0xffffff),
            radius: 7,
            text_strong: hex(0x13113a),
            tab_strip: hex(0xf5f5fa),
            button_border: hex(0xdcdbe8),
            track: hex(0xd3d2e2),
            selection: hex(0x3b5bdb),
            anchor_selected: hex(0x3b5bdb),
            flyout_active: hex(0x2b3fc4),
            font_size: 13.0,
            caption_close: hex(0xc42b1c),
            caption_close_text: Color32::WHITE,
            highlight: hex(0xff3030),
            bleed: hex(0xf03030),
            error: hex(0xc8323f),
            warning: hex(0xb86e00),
            code_bg: hex(0xffffff),
            code_gutter: hex(0xffffff),
            code_line: hex(0xf5f6fb),
            syn_keyword: hex(0x3346c8),
            syn_string: hex(0x18794e),
            syn_number: hex(0x8a3fd1),
            syn_comment: hex(0x646979),
            syn_function: hex(0x0b6e99),
            syn_builtin: hex(0xa63d7a),
            syn_decorator: hex(0xa15c00),
            diff_added: hex(0x1fa67a),
            diff_changed: hex(0x3b5bdb),
            diff_removed: hex(0xd0566b),
            icon_fill: hex(0x1eaaf3),
            track_voice: hex(0x4757d6),
            track_sound: hex(0xc4701f),
            track_music: hex(0x1f8f7a),
            track_caption: hex(0x7d8199),
        }
    }

    pub fn get(ctx: &egui::Context) -> Tokens {
        ctx.data(|d| d.get_temp::<Tokens>(egui::Id::NULL)).unwrap_or_else(Tokens::ink)
    }
    pub fn cr(&self) -> CornerRadius {
        CornerRadius::same(self.radius)
    }
}

const fn hex(s: u32) -> Color32 {
    Color32::from_rgb((s >> 16) as u8, (s >> 8) as u8, s as u8)
}

pub const FONT_UI: &str = "ui";
pub const FONT_UI_SEMIBOLD: &str = "ui-semibold";
pub const FONT_MONO: &str = "mono";
pub const FONT_SERIF: &str = "serif";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_UI_SEMIBOLD.into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_MONO.into()))
}

/// The serif (Source Serif 4), for the Home screen's section titles.
pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_SERIF.into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |f: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        f.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(&mut fonts, "SourceSans3", include_bytes!("../../../assets/fonts/SourceSans3-Regular.ttf"));
    add(&mut fonts, "SourceSans3-Semibold", include_bytes!("../../../assets/fonts/SourceSans3-Semibold.ttf"));
    add(&mut fonts, "JetBrainsMono", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"));
    add(&mut fonts, "SourceSerif4", include_bytes!("../../../assets/fonts/SourceSerif4-Regular.ttf"));
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = vec!["SourceSans3".to_string()];
    prop.extend(fallback.clone());
    fonts.families.insert(FontFamily::Proportional, prop);
    let mut semi = vec!["SourceSans3-Semibold".to_string()];
    semi.extend(fallback.clone());
    fonts.families.insert(FontFamily::Name(FONT_UI_SEMIBOLD.into()), semi);
    let mut ui = vec!["SourceSans3".to_string()];
    ui.extend(fallback.clone());
    fonts.families.insert(FontFamily::Name(FONT_UI.into()), ui);
    let mut serif = vec!["SourceSerif4".to_string()];
    serif.extend(fallback.clone());
    fonts.families.insert(FontFamily::Name(FONT_SERIF.into()), serif);
    let mut mono = vec!["JetBrainsMono".to_string()];
    mono.extend(fallback);
    fonts.families.insert(FontFamily::Name(FONT_MONO.into()), mono);
    ctx.set_fonts(fonts);
}

/// Apply the dark or light tokens to egui. Both of egui's themes get the same style and the
/// theme is pinned to the resolved one, so egui never shows its stock style (it would when the
/// system appearance flips under `ThemePreference::System`).
pub fn apply(ctx: &egui::Context, dark: bool) {
    let t = Tokens::for_dark(dark);
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, t));
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.panel;
    v.window_fill = t.panel;
    v.extreme_bg_color = t.input;
    v.faint_bg_color = t.panel_darker;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = if t.dark { t.accent.gamma_multiply(0.45) } else { t.accent.gamma_multiply(0.25) };
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.hyperlink_color = t.accent;
    v.override_text_color = Some(t.text);
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if t.dark { 120 } else { 28 }) };
    v.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if t.dark { 140 } else { 36 }) };
    let w = &mut v.widgets;
    for (wv, fill) in [
        (&mut w.noninteractive, t.panel),
        (&mut w.inactive, t.button),
        (&mut w.hovered, t.hover),
        (&mut w.active, t.tool_active),
        (&mut w.open, t.hover),
    ] {
        wv.bg_fill = fill;
        wv.weak_bg_fill = fill;
        wv.corner_radius = t.cr();
        wv.fg_stroke = Stroke::new(1.0, t.text);
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.divider);
    // egui paints a slider's rail (and its resting handle) in the inactive fill. Buttons, combo
    // boxes and fields use the weak fill, so the rail gets a colour of its own that shows on the
    // panel.
    w.inactive.bg_fill = t.track;
    // A hairline keeps checkboxes and buttons visible where their fill is close to the panel.
    w.inactive.bg_stroke = Stroke::new(1.0, t.button_border);
    w.hovered.bg_stroke = Stroke::new(1.0, t.input_border);
    w.active.bg_stroke = Stroke::new(1.0, t.accent);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(6.0, 2.0);
        s.spacing.interact_size = egui::vec2(24.0, 24.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.slider_width = 120.0;
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Heading, FontId::new(15.0, FontFamily::Name(FONT_UI_SEMIBOLD.into()))),
            (TextStyle::Monospace, FontId::new(11.5, FontFamily::Name(FONT_MONO.into()))),
        ]
        .into();
        s.animation_time = 0.08;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_roundtrip() {
        for b in Brightness::ALL {
            assert_eq!(Brightness::parse(b.id()), Some(b));
            assert_eq!(Brightness::parse(b.label()), Some(b));
            let json = serde_json::to_string(&b).unwrap();
            assert_eq!(serde_json::from_str::<Brightness>(&json).unwrap(), b);
        }
        assert!(!Tokens::for_dark(false).dark);
        assert!(Tokens::for_dark(true).dark);
    }

    #[test]
    fn older_brightness_levels_carry_over() {
        assert_eq!(Brightness::from_saved("dark"), Brightness::Dark);
        assert_eq!(Brightness::from_saved("mediumDark"), Brightness::Dark);
        assert_eq!(Brightness::from_saved("Medium Dark"), Brightness::Dark);
        assert_eq!(Brightness::from_saved("light"), Brightness::Light);
        assert_eq!(Brightness::from_saved("mediumLight"), Brightness::Light);
        assert_eq!(Brightness::from_saved("purple"), Brightness::System);
        // The UI state file saved the enum's variant names.
        assert_eq!(serde_json::from_str::<Brightness>("\"MediumDark\"").unwrap(), Brightness::Dark);
        assert_eq!(serde_json::from_str::<Brightness>("\"MediumLight\"").unwrap(), Brightness::Light);
        assert_eq!(serde_json::from_str::<Brightness>("42").unwrap(), Brightness::System);
        assert_eq!(Brightness::default(), Brightness::System);
    }

    #[test]
    fn system_follows_the_os_and_falls_back_to_dark() {
        assert!(Brightness::System.is_dark(None));
        assert!(Brightness::System.is_dark(Some(egui::Theme::Dark)));
        assert!(!Brightness::System.is_dark(Some(egui::Theme::Light)));
        assert!(Brightness::Dark.is_dark(Some(egui::Theme::Light)));
        assert!(!Brightness::Light.is_dark(Some(egui::Theme::Dark)));
    }

    /// WCAG 2 contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        fn lum(c: Color32) -> f32 {
            let ch = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        }
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn palettes_have_readable_text() {
        for t in [Tokens::paper(), Tokens::ink()] {
            for bg in [t.panel, t.panel_darker, t.app_bar, t.input] {
                assert!(contrast(t.text, bg) >= 7.0, "text {:?} on {bg:?}: {}", t.text, contrast(t.text, bg));
                assert!(contrast(t.text_dim, bg) >= 4.5, "dim text {:?} on {bg:?}: {}", t.text_dim, contrast(t.text_dim, bg));
            }
            // Selected rows and the active tool keep their labels readable.
            for bg in [t.row_selected, t.tool_active, t.hover] {
                assert!(contrast(t.text, bg) >= 7.0, "text on {bg:?}: {}", contrast(t.text, bg));
            }
            // White labels on the primary button.
            assert!(contrast(Color32::WHITE, t.accent_strong) >= 4.5, "button label: {}", contrast(Color32::WHITE, t.accent_strong));
        }
    }

    #[test]
    fn change_highlights_show_on_white_paper_and_differ() {
        for t in [Tokens::paper(), Tokens::ink()] {
            let all = [t.diff_added, t.diff_changed, t.diff_removed];
            for c in all {
                assert!(contrast(c, Color32::WHITE) >= 2.5, "{c:?}: {}", contrast(c, Color32::WHITE));
            }
            assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
        }
    }

    #[test]
    fn syntax_colours_are_readable_in_the_code_editor() {
        for t in [Tokens::paper(), Tokens::ink()] {
            let syntax = [t.text, t.syn_keyword, t.syn_string, t.syn_number, t.syn_comment, t.syn_function, t.syn_builtin, t.syn_decorator, t.error];
            for bg in [t.code_bg, t.code_line, t.code_gutter] {
                for c in syntax {
                    assert!(contrast(c, bg) >= 4.5, "{c:?} on {bg:?}: {}", contrast(c, bg));
                }
            }
            // The line numbers (dim) stay readable in the gutter.
            assert!(contrast(t.text_dim, t.code_gutter) >= 4.5);
        }
    }

    /// Prints the contrast ratios (`cargo test -p splinx-ui-egui contrast_report -- --nocapture --ignored`).
    #[test]
    #[ignore]
    fn contrast_report() {
        for (name, t) in [("paper", Tokens::paper()), ("ink", Tokens::ink())] {
            println!(
                "{name}: text/panel {:.2}, dim/panel {:.2}, text/app_bar {:.2}, dim/app_bar {:.2}, white/accent_strong {:.2}",
                contrast(t.text, t.panel),
                contrast(t.text_dim, t.panel),
                contrast(t.text, t.app_bar),
                contrast(t.text_dim, t.app_bar),
                contrast(Color32::WHITE, t.accent_strong)
            );
        }
    }

    /// Every slider (the Script panel's scrubber, the Parameters strip, panels) shows its rail in
    /// both themes: egui draws it in the inactive widget fill, which must stand off the panels.
    #[test]
    fn slider_rails_show_on_the_panels() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            apply(&ctx, dark);
            let t = Tokens::get(&ctx);
            let v = ctx.global_style().visuals.clone();
            let rail = v.widgets.inactive.bg_fill;
            for bg in [t.panel, t.panel_darker, t.input] {
                assert!(contrast(rail, bg) >= 1.3, "dark {dark}: rail {rail:?} on {bg:?}: {}", contrast(rail, bg));
            }
            // Buttons and fields keep their own fill.
            assert_eq!(v.widgets.inactive.weak_bg_fill, t.button);
        }
    }

    #[test]
    fn apply_styles_both_egui_themes() {
        let ctx = egui::Context::default();
        apply(&ctx, false);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals.panel_fill, Tokens::paper().panel);
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals.panel_fill, Tokens::paper().panel);
        apply(&ctx, true);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals.panel_fill, Tokens::ink().panel);
        assert_eq!(Tokens::get(&ctx).panel, Tokens::ink().panel);
    }
}
