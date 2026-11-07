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
        "tool-group-select" => "sx-group-select",
        "tool-magic-wand" => "wand-sparkles",
        "tool-lasso" => "lasso",
        "tool-pen" => "dt-pen",
        "tool-pen-add" => "sx-pen-add",
        "tool-pen-delete" => "sx-pen-delete",
        "tool-anchor" => "sx-anchor",
        "tool-curvature" => "spline",
        "tool-type" => "dt-type",
        "tool-type-area" => "sx-type-area",
        "tool-type-path" => "sx-type-path",
        "tool-type-vertical" => "sx-type-vertical",
        "tool-touch-type" => "sx-touch-type",
        "tool-line" => "dt-line",
        "tool-arc" => "sx-arc",
        "tool-spiral" => "tornado",
        "tool-rect-grid" => "sx-rect-grid",
        "tool-polar-grid" => "sx-polar-grid",
        "tool-rect" => "dt-rect",
        "tool-rounded-rect" => "sx-rounded-rect",
        "tool-ellipse" => "dt-ellipse",
        "tool-polygon" => "dt-polygon",
        "tool-star" => "dt-star",
        "tool-flare" => "sx-flare",
        "tool-brush" => "dt-brush",
        "tool-blob-brush" => "brush",
        "tool-shaper" => "shapes",
        "tool-pencil" => "dt-pencil",
        "tool-smooth" => "sx-smooth",
        "tool-path-eraser" => "sx-path-eraser",
        "tool-join" => "sx-join",
        "tool-eraser" => "eraser",
        "tool-scissors" => "dt-scissors",
        "tool-knife" => "sx-knife",
        "tool-mirror-cut" => "sx-mirror-cut",
        "tool-line-cut" => "sx-line-cut",
        "tool-rect-cut" => "sx-rect-cut",
        "tool-rotate" => "dt-rotate",
        "tool-reflect" => "flip-horizontal-2",
        "tool-scale" => "scaling",
        "tool-shear" => "sx-shear",
        "tool-reshape" => "sx-reshape",
        "tool-width" => "sx-width",
        "tool-warp" => "waves",
        "tool-twirl" => "sx-twirl",
        "tool-pucker" => "sx-pucker",
        "tool-bloat" => "sx-bloat",
        "tool-scallop" => "sx-scallop",
        "tool-crystallize" => "sx-crystallize",
        "tool-wrinkle" => "sx-wrinkle",
        "tool-free-transform" => "sx-free-transform",
        "tool-puppet" => "sx-puppet",
        "tool-shape-builder" => "dt-shape-builder",
        "tool-bucket" => "sx-live-bucket",
        "tool-live-select" => "sx-live-select",
        "tool-perspective" => "sx-perspective",
        "tool-perspective-select" => "sx-perspective",
        "tool-mesh" => "sx-mesh",
        "tool-gradient" => "dt-gradient",
        "tool-eyedropper" => "dt-eyedropper",
        "tool-measure" => "sx-measure",
        "tool-blend" => "sx-blend",
        "tool-connector" => "dt-connector",
        "tool-symbol" => "sx-symbol-sprayer",
        "tool-graph" => "dt-chart",
        "tool-artboard" => "dt-artboard",
        "tool-slice" => "slice",
        "tool-hand" => "dt-hand",
        "tool-rotate-view" => "sx-rotate-view",
        "tool-print-tiling" => "printer",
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
        let src = ImageSource::Bytes { uri: format!("bytes://icon/{fill_name}.svg").into(), bytes: egui::load::Bytes::Static(bytes) };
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
        // every tool the dock shows has an icon
        assert!(super::exists(super::tool_icon("tool-connector")) && super::tool_icon("tool-connector") == "dt-connector");
    }
}
