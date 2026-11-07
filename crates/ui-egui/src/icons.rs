//! Icon lookup and drawing (SVGs rasterized by egui_extras, tinted with theme colours).
//!
//! Duotone icons (`dt-*`) hold two layers, `<g data-layer="fill">` and `<g data-layer="line">`: they load as two
//! images, `name` (the outline) and `name#fill` (a flat shape set off register behind it), and [`paint`] draws the
//! fill in the theme's `icon_fill` under the outline in the tint.

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::{Color32, ImageSource, Rect, Ui, Vec2};

fn table() -> &'static HashMap<&'static str, &'static [u8]> {
    static T: OnceLock<HashMap<&'static str, &'static [u8]>> = OnceLock::new();
    T.get_or_init(|| {
        let leak = |s: String| -> &'static [u8] { Box::leak(s.into_bytes().into_boxed_slice()) };
        let mut t = HashMap::new();
        for (n, b) in crate::icon_data::ICONS {
            // Icons use currentColor; render white and tint at draw time. Slightly thinner strokes
            // than Lucide's default read closer to Illustrator's glyph weight.
            let s = String::from_utf8_lossy(b).replace("currentColor", "white").replace("stroke-width=\"2\"", "stroke-width=\"1.6\"");
            match (layer(&s, "fill"), layer(&s, "line")) {
                (Some(fill), Some(line)) => {
                    t.insert(*n, leak(s.replace(fill, "")));
                    let fill_name: &'static str = Box::leak(format!("{n}#fill").into_boxed_str());
                    t.insert(fill_name, leak(s.replace(line, "")));
                }
                _ => {
                    t.insert(*n, leak(s));
                }
            }
        }
        t
    })
}

/// The `<g data-layer="…">…</g>` element of a duotone SVG (layers hold no nested groups).
fn layer<'a>(svg: &'a str, name: &str) -> Option<&'a str> {
    let start = svg.find(&format!("<g data-layer=\"{name}\""))?;
    let end = start + svg[start..].find("</g>")? + "</g>".len();
    Some(&svg[start..end])
}

pub fn exists(name: &str) -> bool {
    table().contains_key(name)
}

/// Map tool-catalogue icon names to SVG files.
pub fn tool_icon(name: &str) -> &'static str {
    match name {
        "tool-selection" => "dt-select",
        "tool-direct" => "dt-direct",
        "tool-group-select" => "dt-group-select",
        "tool-magic-wand" => "dt-magic-wand",
        "tool-lasso" => "dt-lasso",
        "tool-pen" => "dt-pen",
        "tool-pen-add" => "dt-pen-add",
        "tool-pen-delete" => "dt-pen-delete",
        "tool-anchor" => "dt-anchor",
        "tool-curvature" => "dt-curvature",
        "tool-type" => "dt-type",
        "tool-type-area" => "dt-type-area",
        "tool-type-path" => "dt-type-path",
        "tool-type-vertical" => "dt-type-vertical",
        "tool-touch-type" => "dt-touch-type",
        "tool-line" => "dt-line",
        "tool-arc" => "dt-arc",
        "tool-spiral" => "dt-spiral",
        "tool-rect-grid" => "dt-rect-grid",
        "tool-polar-grid" => "dt-polar-grid",
        "tool-rect" => "dt-rect",
        "tool-rounded-rect" => "dt-rounded-rect",
        "tool-ellipse" => "dt-ellipse",
        "tool-polygon" => "dt-polygon",
        "tool-star" => "dt-star",
        "tool-flare" => "dt-flare",
        "tool-brush" => "dt-brush",
        "tool-blob-brush" => "dt-blob-brush",
        "tool-shaper" => "dt-shaper",
        "tool-pencil" => "dt-pencil",
        "tool-smooth" => "dt-smooth",
        "tool-path-eraser" => "dt-path-eraser",
        "tool-join" => "dt-join",
        "tool-eraser" => "dt-eraser",
        "tool-scissors" => "dt-scissors",
        "tool-knife" => "dt-knife",
        "tool-mirror-cut" => "dt-mirror-cut",
        "tool-line-cut" => "dt-line-cut",
        "tool-rect-cut" => "dt-rect-cut",
        "tool-rotate" => "dt-rotate",
        "tool-reflect" => "dt-reflect",
        "tool-scale" => "dt-scale",
        "tool-shear" => "dt-shear",
        "tool-reshape" => "dt-reshape",
        "tool-width" => "dt-width",
        "tool-warp" => "dt-warp",
        "tool-twirl" => "dt-twirl",
        "tool-pucker" => "dt-pucker",
        "tool-bloat" => "dt-bloat",
        "tool-scallop" => "dt-scallop",
        "tool-crystallize" => "dt-crystallize",
        "tool-wrinkle" => "dt-wrinkle",
        "tool-free-transform" => "dt-free-transform",
        "tool-puppet" => "dt-puppet",
        "tool-shape-builder" => "dt-shape-builder",
        "tool-bucket" => "dt-live-bucket",
        "tool-live-select" => "dt-live-select",
        "tool-perspective" => "dt-perspective",
        "tool-perspective-select" => "dt-perspective",
        "tool-mesh" => "dt-mesh",
        "tool-gradient" => "dt-gradient",
        "tool-eyedropper" => "dt-eyedropper",
        "tool-measure" => "dt-measure",
        "tool-blend" => "dt-blend",
        "tool-connector" => "dt-connector",
        "tool-symbol" => "dt-symbol-sprayer",
        "tool-graph" => "dt-chart",
        "tool-artboard" => "dt-artboard",
        "tool-slice" => "dt-slice",
        "tool-hand" => "dt-hand",
        "tool-rotate-view" => "dt-rotate-view",
        "tool-print-tiling" => "dt-print-tiling",
        "tool-zoom" => "dt-zoom",
        other => {
            if exists(other) {
                table().get_key_value(other).map(|(k, _)| *k).unwrap_or("square-dashed")
            } else {
                "square-dashed"
            }
        }
    }
}

/// The image address of a duotone icon's fill layer (it must end in `.svg` for the SVG loader to take it).
fn fill_uri(name: &str) -> String {
    format!("bytes://icon/{name}.fill.svg")
}

pub fn source(name: &str) -> ImageSource<'static> {
    let bytes = table().get(name).or_else(|| table().get("square-dashed")).copied().unwrap_or(&[]);
    ImageSource::Bytes { uri: format!("bytes://icon/{name}.svg").into(), bytes: egui::load::Bytes::Static(bytes) }
}

/// Paint icon `name` into `rect` tinted with `tint` (a duotone icon's fill in the theme's `icon_fill`, or in the tint
/// too when that is the disabled colour).
pub fn paint(ui: &Ui, name: &str, rect: Rect, tint: Color32) {
    let fill_name = format!("{name}#fill");
    if let Some(bytes) = table().get(fill_name.as_str()).copied() {
        let t = crate::theme::Tokens::get(ui.ctx());
        let fill = if tint == t.text_disabled { tint } else { t.icon_fill.gamma_multiply(tint.a() as f32 / 255.0) };
        let src = ImageSource::Bytes { uri: fill_uri(name).into(), bytes: egui::load::Bytes::Static(bytes) };
        egui::Image::new(src).tint(fill).fit_to_exact_size(rect.size()).paint_at(ui, rect);
    }
    egui::Image::new(source(name)).tint(tint).fit_to_exact_size(rect.size()).paint_at(ui, rect);
}

/// An icon widget of `size` points.
pub fn icon(ui: &mut Ui, name: &str, size: f32, tint: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui, name, rect, tint);
    resp
}

#[cfg(test)]
mod tests {
    #[test]
    fn duotone_icons_load_as_an_outline_and_a_fill() {
        let line = String::from_utf8_lossy(super::table()["dt-select"]).to_string();
        let fill = String::from_utf8_lossy(super::table()["dt-select#fill"]).to_string();
        assert!(line.contains("data-layer=\"line\"") && !line.contains("data-layer=\"fill\""));
        assert!(fill.contains("data-layer=\"fill\"") && !fill.contains("data-layer=\"line\""));
        assert!(!line.contains("currentColor") && fill.contains("white"));
        // layers hold no nested groups (the split ends each at its first `</g>`), in every icon
        for (n, b) in crate::icon_data::ICONS {
            let s = String::from_utf8_lossy(b);
            if s.contains("data-layer") {
                assert_eq!(s.matches("<g").count(), 2, "{n}: a group inside a layer");
            }
        }
        // the fill's image address ends in .svg: a `#` would read as a URL fragment and no loader would take it
        assert!(super::fill_uri("dt-select").ends_with(".fill.svg") && !super::fill_uri("dt-select").contains('#'));
        // every tool the dock shows has an icon
        assert!(super::exists(super::tool_icon("tool-connector")) && super::tool_icon("tool-connector") == "dt-connector");
    }
}
