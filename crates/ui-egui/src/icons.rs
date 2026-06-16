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
        "tool-selection" => "jz-selection",
        "tool-direct" => "jz-direct",
        "tool-group-select" => "jz-group-select",
        "tool-magic-wand" => "wand-sparkles",
        "tool-lasso" => "lasso",
        "tool-pen" => "pen-tool",
        "tool-pen-add" => "jz-pen-add",
        "tool-pen-delete" => "jz-pen-delete",
        "tool-anchor" => "jz-anchor",
        "tool-curvature" => "spline",
        "tool-type" => "type",
        "tool-type-area" => "jz-type-area",
        "tool-type-path" => "jz-type-path",
        "tool-type-vertical" => "jz-type-vertical",
        "tool-touch-type" => "jz-touch-type",
        "tool-line" => "jz-line",
        "tool-arc" => "jz-arc",
        "tool-spiral" => "tornado",
        "tool-rect-grid" => "jz-rect-grid",
        "tool-polar-grid" => "jz-polar-grid",
        "tool-rect" => "square",
        "tool-rounded-rect" => "jz-rounded-rect",
        "tool-ellipse" => "jz-ellipse",
        "tool-polygon" => "jz-polygon",
        "tool-star" => "star",
        "tool-flare" => "jz-flare",
        "tool-brush" => "paintbrush",
        "tool-blob-brush" => "brush",
        "tool-shaper" => "shapes",
        "tool-pencil" => "pencil",
        "tool-smooth" => "jz-smooth",
        "tool-path-eraser" => "jz-path-eraser",
        "tool-join" => "jz-join",
        "tool-eraser" => "eraser",
        "tool-scissors" => "scissors",
        "tool-knife" => "jz-knife",
        "tool-mirror-cut" => "jz-mirror-cut",
        "tool-line-cut" => "jz-line-cut",
        "tool-rect-cut" => "jz-rect-cut",
        "tool-rotate" => "rotate-ccw",
        "tool-reflect" => "flip-horizontal-2",
        "tool-scale" => "scaling",
        "tool-shear" => "jz-shear",
        "tool-reshape" => "jz-reshape",
        "tool-width" => "jz-width",
        "tool-warp" => "waves",
        "tool-twirl" => "jz-twirl",
        "tool-pucker" => "jz-pucker",
        "tool-bloat" => "jz-bloat",
        "tool-scallop" => "jz-scallop",
        "tool-crystallize" => "jz-crystallize",
        "tool-wrinkle" => "jz-wrinkle",
        "tool-free-transform" => "jz-free-transform",
        "tool-puppet" => "jz-puppet",
        "tool-shape-builder" => "jz-shape-builder",
        "tool-bucket" => "jz-live-bucket",
        "tool-live-select" => "jz-live-select",
        "tool-perspective" => "jz-perspective",
        "tool-perspective-select" => "jz-perspective",
        "tool-mesh" => "jz-mesh",
        "tool-gradient" => "jz-gradient",
        "tool-eyedropper" => "pipette",
        "tool-measure" => "jz-measure",
        "tool-blend" => "jz-blend",
        "tool-symbol" => "jz-symbol-sprayer",
        "tool-graph" => "chart-column",
        "tool-artboard" => "frame",
        "tool-slice" => "slice",
        "tool-hand" => "hand",
        "tool-rotate-view" => "jz-rotate-view",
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
