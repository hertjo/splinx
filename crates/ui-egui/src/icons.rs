//! Icon lookup and drawing (SVGs rasterized by egui_extras, tinted with theme colours).

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::{Color32, ImageSource, Rect, Ui, Vec2};

fn table() -> &'static HashMap<&'static str, &'static [u8]> {
    static T: OnceLock<HashMap<&'static str, &'static [u8]>> = OnceLock::new();
    T.get_or_init(|| {
        crate::icon_data::ICONS
            .iter()
            .map(|(n, b)| {
                // Icons use currentColor; render white and tint at draw time. Slightly thinner strokes
                // than Lucide's default read closer to Illustrator's glyph weight.
                let s = String::from_utf8_lossy(b).replace("currentColor", "white").replace("stroke-width=\"2\"", "stroke-width=\"1.6\"");
                let leaked: &'static [u8] = Box::leak(s.into_bytes().into_boxed_slice());
                (*n, leaked)
            })
            .collect()
    })
}

pub fn exists(name: &str) -> bool {
    table().contains_key(name)
}

/// Map tool-catalogue icon names to SVG files.
pub fn tool_icon(name: &str) -> &'static str {
    match name {
        "tool-selection" => "sx-selection",
        "tool-direct" => "sx-direct",
        "tool-group-select" => "sx-group-select",
        "tool-magic-wand" => "wand-sparkles",
        "tool-lasso" => "lasso",
        "tool-pen" => "pen-tool",
        "tool-pen-add" => "sx-pen-add",
        "tool-pen-delete" => "sx-pen-delete",
        "tool-anchor" => "sx-anchor",
        "tool-curvature" => "spline",
        "tool-type" => "type",
        "tool-type-area" => "sx-type-area",
        "tool-type-path" => "sx-type-path",
        "tool-type-vertical" => "sx-type-vertical",
        "tool-touch-type" => "sx-touch-type",
        "tool-line" => "sx-line",
        "tool-arc" => "sx-arc",
        "tool-spiral" => "tornado",
        "tool-rect-grid" => "sx-rect-grid",
        "tool-polar-grid" => "sx-polar-grid",
        "tool-rect" => "square",
        "tool-rounded-rect" => "sx-rounded-rect",
        "tool-ellipse" => "sx-ellipse",
        "tool-polygon" => "sx-polygon",
        "tool-star" => "star",
        "tool-flare" => "sx-flare",
        "tool-brush" => "paintbrush",
        "tool-blob-brush" => "brush",
        "tool-shaper" => "shapes",
        "tool-pencil" => "pencil",
        "tool-smooth" => "sx-smooth",
        "tool-path-eraser" => "sx-path-eraser",
        "tool-join" => "sx-join",
        "tool-eraser" => "eraser",
        "tool-scissors" => "scissors",
        "tool-knife" => "sx-knife",
        "tool-mirror-cut" => "sx-mirror-cut",
        "tool-line-cut" => "sx-line-cut",
        "tool-rect-cut" => "sx-rect-cut",
        "tool-rotate" => "rotate-ccw",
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
        "tool-shape-builder" => "sx-shape-builder",
        "tool-bucket" => "sx-live-bucket",
        "tool-live-select" => "sx-live-select",
        "tool-perspective" => "sx-perspective",
        "tool-perspective-select" => "sx-perspective",
        "tool-mesh" => "sx-mesh",
        "tool-gradient" => "sx-gradient",
        "tool-eyedropper" => "pipette",
        "tool-measure" => "sx-measure",
        "tool-blend" => "sx-blend",
        "tool-connector" => "workflow",
        "tool-symbol" => "sx-symbol-sprayer",
        "tool-graph" => "chart-column",
        "tool-artboard" => "frame",
        "tool-slice" => "slice",
        "tool-hand" => "hand",
        "tool-rotate-view" => "sx-rotate-view",
        "tool-print-tiling" => "printer",
        "tool-zoom" => "zoom-in",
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

/// Paint icon `name` into `rect` tinted with `tint`.
pub fn paint(ui: &Ui, name: &str, rect: Rect, tint: Color32) {
    egui::Image::new(source(name)).tint(tint).fit_to_exact_size(rect.size()).paint_at(ui, rect);
}

/// An icon widget of `size` points.
pub fn icon(ui: &mut Ui, name: &str, size: f32, tint: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui, name, rect, tint);
    resp
}
