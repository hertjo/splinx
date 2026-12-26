//! Splinx live effects (Illustrator's Effect menu).
//!
//! Effects live in appearance stacks as [`Effect`] `{id, params, visible}` records. This crate
//! interprets them:
//!
//! - **Geometry effects** (Distort & Transform, Path, Convert to Shape, Round Corners, Scribble,
//!   Warp) rewrite a path: [`apply_geometry`] evaluates them in stack order.
//! - **Raster effects** (Drop Shadow, Inner/Outer Glow, Feather, Gaussian Blur, SVG filters
//!   ([`svg_filter`])) are described by
//!   [`raster_effects`] and painted by the renderer; [`outset`] says how far they reach beyond
//!   the geometry.
//! - **Stroke geometry** ([`stroke`]): arrowheads, dash patterns and width profiles, shared by the
//!   renderer, the exporters and Outline Stroke.
//! - [`effect_catalog`] lists every effect with its menu path, parameter documentation and the
//!   defaults of Illustrator's dialogs. Missing parameters always fall back to those defaults.
//! - [`reshape`] applies geometry effects to type, images, symbol instances and live objects
//!   through their outlines.
//! - [`evaluate_container`] turns a group's or layer's own fills, strokes and geometry effects into
//!   art painting its members (its raster effects then apply to the composite).
//! - [`clip_outline`] is the region a clip group clips to, shared by the renderer and the SVG and
//!   PDF writers.
//! - **Plug-in effects** (`plugin.<plug-in id>`, Effect › Plug-ins) are geometry effects run by an
//!   installed WebAssembly plug-in (`splinx-plugins`); [`effect_info`] describes them like
//!   built-in ones, and an effect whose plug-in isn't installed leaves the geometry as it is.
//! - **Colour adjustments** (Brightness/Contrast, Curves, Levels, Hue/Saturation, Shift to Color,
//!   Temperature/Tint) recolour what an object paints with: [`adjust`] evaluates them for the
//!   renderer and the exporters.
//!
//! Everything is deterministic: "random" effects (Roughen, Tweak, Scribble) use a seeded hash
//! noise (`seed` parameter, default 0).
#![forbid(unsafe_code)]

mod adjust;
pub mod arap;
mod bake;
mod clip;
mod conformal;
mod construction;
mod distort;
mod flow;
mod flow3d;
mod group;
mod linear;
mod linear_space;
mod live;
mod marks;
mod math;
mod phase;
pub mod puppet;
mod raster;
mod reshape;
pub mod selectors;
mod separation;
pub mod stroke;
mod stylize;
pub mod svg_filter;
mod three;
mod trim;
pub mod type_animate;
mod util;
mod warp;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_scale;

use serde_json::{Map, Value, json};
use splinx_doc::{AppearanceItem, Effect, Node, NodeKind, StrokeLayer};
use splinx_geom::{BezPath, FillRule, PathData, Rect};

pub use adjust::{
    ADJUSTMENTS, ColorMap, ImageHook, adjust, adjust_in_document, adjusts_inside, color_map, curve_at, curve_points, has_adjustment, inline_symbols,
    is_adjustment,
};
pub use bake::{StrokeArt, bake_appearance, bake_document, expand_art, expand_leaf, fresh_ids, needs_bake};
pub use clip::clip_outline;
pub use conformal::{CONFORMAL_KEYS, CONFORMAL_MAP, conformal_defaults, conformal_map};
pub use construction::{
    CONSTRUCTION, CONSTRUCTION_DOC, CONSTRUCTION_PART, Figure, KINDS_DOC, construction_defaults, construction_of, def_of, defs_of, part_of, val_json,
    values_json,
};
pub use flow::{FLOW, FLOW_DOC, FLOW_KEYS, FlowJob, flow_defaults, flow_field, flow_image, flow_job, flow_of, has_flow};
pub use flow3d::{FLOW3D, FLOW3D_DOC, FLOW3D_KEYS, flow3d_defaults, flow3d_field, flow3d_of, to_scene};
pub use group::{
    OutlineHook, PATHFINDER_EFFECTS, evaluate_container, has_container_appearance, has_pathfinder, is_pathfinder, member_shapes, paints,
    pathfinder_children,
};
pub use linear::{
    LINEAR_DOC, LINEAR_MAP, LINEAR_PART, MAX_MATRICES, PART_DOC, fmt_num, linear_defaults, linear_map, linear_matrix, mat_of, matrices_of, mode_of,
    part_defaults, target_of,
};
pub use linear_space::{LINEAR_SPACE, SPACE_DOC, mat3_of, space_defaults, space_matrix};
pub use live::{expand_live, expand_live_deep, expanded_live_group, text_outliner};
pub use marks::{CROP_MARKS, crop_marks_art, has_crop_marks};
pub use math::{DOMAIN_COLOR, DOMAIN_KEYS, DomainJob, domain_defaults, domain_image, domain_job, domain_look, domain_of, has_domain};
pub use phase::{
    FIELD, FIELD_DOC, FIELD_KEYS, FIELD_PART, FIELD_PART_DOC, MAX_BANDS, Portrait, field_defaults, field_of, field_part_defaults, field_part_of,
};
pub use raster::{DEPTH_BLUR, MAX_BLUR_LEVELS, RadiusField, RasterFx, blur_levels, level_weight, outset, outset_around, raster_effects};
pub use reshape::{expand_outlined, needs_outline, outline_art, outline_text, reshape};
pub use separation::{SEPARATION_DOC, SEPARATION_KEYS, SEPARATION_PLOT, curve as separation_curve, separation_defaults, separation_field};
/// Writing 3D files (glTF, OBJ) from [`three_d_export_solids`].
pub use splinx_three::{
    ExportOptions as ThreeDExportOptions, ExportSolid as ThreeDExportSolid, to_glb as three_d_to_glb, to_gltf as three_d_to_gltf,
    to_obj as three_d_to_obj,
};
pub use svg_filter::{SVG_FILTER, SvgFilterFx};
pub use three::MAX_FILE_LIGHTS as THREE_D_MAX_FILE_LIGHTS;
pub use three::export_solids as three_d_export_solids;
pub use three::lights_replaced as three_d_lights_replaced;
pub use three::line::{LINE as THREE_D_LINE, MAX_POINTS as THREE_D_LINE_MAX_POINTS};
pub use three::map_art_shapes;
pub use three::renders_wireframe as three_d_renders_wireframe;
pub use three::{
    DETAIL as THREE_D_DETAIL, DETAIL_ZOOM, DetailAnchor, DetailParts, DetailPicture, DetailRegion, detail_image, detail_parts, detail_region,
    is_detail, pick_surface, region_at, surface_near_middle,
};
pub use three::{Deform, register_deform};
pub use three::{
    EXTRUDE as THREE_D_EXTRUDE, INFLATE as THREE_D_INFLATE, MODEL as THREE_D_MODEL, REVOLVE as THREE_D_REVOLVE, ROTATE as THREE_D_ROTATE, RayJob,
    SCENE as THREE_D_SCENE, SPLATS as THREE_D_SPLATS, SPLATS_MIME_PLY, SPLATS_MIME_SPLAT, SplatJob, UvMap, bake_three_d, faces_on_page, has_model,
    has_splats, has_three_d, is_raytraced, is_splats, is_stage, is_three_d, model_size, ray_image, ray_job, ray_job_of, register_model,
    register_splats, solid_triangles, splat_camera, splat_filter, splat_image, splat_job, splat_render_region, splat_reset_view, splats_of,
    three_d_art, uv_map,
};
pub use three::{Lens as SceneLens, member_bounds as scene_member_bounds, member_depth, member_point as scene_member_point, scene_fit, scene_lens};
pub use three::{MaterialPreset, material_preset, material_presets, preset_params};
pub use three::{eye_size as scene_eye_size, has_texture, register_texture};
pub use warp::{WarpStyle, warp_point};

/// Catalogue entry for one effect.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectInfo {
    /// Stable id, e.g. `distort.roughen`.
    pub id: &'static str,
    /// Menu label (with the ellipsis when the effect has a dialog).
    pub label: &'static str,
    /// Effect-menu path, e.g. `["Effect", "Distort & Transform"]`.
    pub menu: &'static [&'static str],
    /// Human/agent-readable parameter documentation.
    pub params: &'static str,
    /// Dialog defaults.
    pub defaults: Value,
    /// Raster (painted) rather than geometry effect.
    pub raster: bool,
    /// The parameters that are distances in points (Scale Strokes & Effects scales them).
    pub lengths: Lengths,
}

/// Which of an effect's parameters are distances in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lengths {
    /// Always distances.
    pub always: &'static [&'static str],
    /// Distances while the effect's `relative` parameter is false (percentages of the object's
    /// size otherwise).
    pub absolute: &'static [&'static str],
}

impl Lengths {
    /// The distance parameters while the effect's `relative` parameter is `relative`.
    pub fn keys(&self, relative: bool) -> impl Iterator<Item = &'static str> + '_ {
        self.always.iter().chain(if relative { &[][..] } else { self.absolute }).copied()
    }
}

/// Is parameter `key` of effect `id` a distance in points while its `relative` parameter is
/// `relative`?
pub fn is_length(id: &str, key: &str, relative: bool) -> bool {
    catalog_index().get(id).is_some_and(|info| info.lengths.keys(relative).any(|k| k == key))
}

/// The distance parameters of effect `id` (none for unknown effects).
fn lengths_of(id: &str) -> Lengths {
    let always = |always| Lengths { always, absolute: &[] };
    match id {
        "convertToShape.rectangle" | "convertToShape.ellipse" => always(&["extraW", "extraH", "width", "height"]),
        "convertToShape.roundedRectangle" => always(&["extraW", "extraH", "width", "height", "radius"]),
        "distort.roughen" | "distort.zigZag" => Lengths { always: &[], absolute: &["size"] },
        "distort.tweak" => Lengths { always: &[], absolute: &["h", "v"] },
        "distort.transform" => always(&["moveH", "moveV"]),
        "path.offsetPath" => always(&["offset"]),
        "path.outlineStroke" => always(&["width"]),
        "stylize.roundCorners" | "stylize.feather" | "blur.gaussian" => always(&["radius"]),
        DEPTH_BLUR => always(&["radius", "min", "max"]),
        "stylize.scribble" => always(&["overlap", "strokeWidth", "spacing", "variation"]),
        "stylize.dropShadow" => always(&["x", "y", "blur"]),
        "stylize.innerGlow" | "stylize.outerGlow" => always(&["blur"]),
        svg_filter::SVG_FILTER => always(&["scale"]),
        three::DETAIL => always(&["edgeWidth", "lineWidth", "labelSize"]),
        three::EXTRUDE => always(&["depth", "bevelWidth", "bevelHeight"]),
        three::REVOLVE => always(&["offset"]),
        three::INFLATE => always(&["depth"]),
        _ => Lengths::default(),
    }
}

const WARP_DOC: &str =
    "{bend: % (-100..100, 50), horizontal: % distortion (0), vertical: % distortion (0), orientation: \"horizontal\"|\"vertical\"}";
const DT: &[&str] = &["Effect", "Distort & Transform"];
const PATH: &[&str] = &["Effect", "Path"];
const SHAPE: &[&str] = &["Effect", "Convert to Shape"];
const STYLIZE: &[&str] = &["Effect", "Stylize"];
const WARP: &[&str] = &["Effect", "Warp"];
const BLUR: &[&str] = &["Effect", "Blur"];
const THREE_D: &[&str] = &["Effect", "3D and Materials"];
const PATHFINDER: &[&str] = &["Effect", "Pathfinder"];
const PLUGINS: &[&str] = &["Effect", "Plug-ins"];
const ADJUST: &[&str] = &["Effect", "Color Adjustments"];
const SVG_FILTERS: &[&str] = &["Effect", "SVG Filters"];
const TYPE: &[&str] = &["Effect", "Type"];
const MOTION: &[&str] = &["Effect", "Motion"];
const MATHEMATICS: &[&str] = &["Effect", "Mathematics"];

/// The warp styles in Illustrator's Style menu order: (id suffix, label).
pub const WARP_STYLES: [(&str, &str); 15] = [
    ("arc", "Arc…"),
    ("arcLower", "Arc Lower…"),
    ("arcUpper", "Arc Upper…"),
    ("arch", "Arch…"),
    ("bulge", "Bulge…"),
    ("shellLower", "Shell Lower…"),
    ("shellUpper", "Shell Upper…"),
    ("flag", "Flag…"),
    ("wave", "Wave…"),
    ("fish", "Fish…"),
    ("rise", "Rise…"),
    ("fisheye", "Fisheye…"),
    ("inflate", "Inflate…"),
    ("squeeze", "Squeeze…"),
    ("twist", "Twist…"),
];

/// Every supported effect with its dialog defaults.
pub fn effect_catalog() -> Vec<EffectInfo> {
    let g = |id, label, menu, params, defaults| EffectInfo { id, label, menu, params, defaults, raster: false, lengths: lengths_of(id) };
    let r = |id, label, menu, params, defaults| EffectInfo { id, label, menu, params, defaults, raster: true, lengths: lengths_of(id) };
    let mut v = vec![
        g(
            "convertToShape.rectangle",
            "Rectangle…",
            SHAPE,
            "{relative: bool (true), extraW: pt (18), extraH: pt (18), width: pt (absolute, 100), height: pt (absolute, 100)}",
            json!({"relative": true, "extraW": 18.0, "extraH": 18.0, "width": 100.0, "height": 100.0}),
        ),
        g(
            "convertToShape.roundedRectangle",
            "Rounded Rectangle…",
            SHAPE,
            "{relative: bool (true), extraW: pt (18), extraH: pt (18), width, height (absolute), radius: pt (9)}",
            json!({"relative": true, "extraW": 18.0, "extraH": 18.0, "width": 100.0, "height": 100.0, "radius": 9.0}),
        ),
        g(
            "convertToShape.ellipse",
            "Ellipse…",
            SHAPE,
            "{relative: bool (true), extraW: pt (18), extraH: pt (18), width, height (absolute)}",
            json!({"relative": true, "extraW": 18.0, "extraH": 18.0, "width": 100.0, "height": 100.0}),
        ),
        g(
            "distort.freeDistort",
            "Free Distort…",
            DT,
            "{corners: [[x,y]×4] new positions of the bounding-box corners TL, TR, BR, BL in unit box coordinates (identity [[0,0],[1,0],[1,1],[0,1]])}",
            json!({"corners": [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]}),
        ),
        g("distort.puckerBloat", "Pucker & Bloat…", DT, "{amount: % (-200 pucker … 200 bloat, default 0)}", json!({"amount": 0.0})),
        g(
            "distort.roughen",
            "Roughen…",
            DT,
            "{size: 0..100 (5), relative: bool (true: % of size; false: pt), detail: per inch 0..100 (10), points: \"smooth\"|\"corner\", seed: int (0), phase: (0; each whole phase a fresh random outline, in between a smooth blend: key it or give it an expression like 2 * t to wobble)}",
            json!({"size": 5.0, "relative": true, "detail": 10.0, "points": "smooth", "seed": 0, "phase": 0.0}),
        ),
        g(
            "distort.transform",
            "Transform…",
            DT,
            "{scaleH: % (100), scaleV: % (100), moveH: pt (0), moveV: pt (0), rotate: deg (0), copies: int (0), reflectX: bool, reflectY: bool}",
            json!({"scaleH": 100.0, "scaleV": 100.0, "moveH": 0.0, "moveV": 0.0, "rotate": 0.0, "copies": 0, "reflectX": false, "reflectY": false}),
        ),
        g(
            "distort.tweak",
            "Tweak…",
            DT,
            "{h: amount (10), v: amount (10), relative: bool (true: % of size), anchors: bool (true), in: bool (true), out: bool (true), seed: int (0)}",
            json!({"h": 10.0, "v": 10.0, "relative": true, "anchors": true, "in": true, "out": true, "seed": 0}),
        ),
        g("distort.twist", "Twist…", DT, "{angle: deg (-3600..3600, 10)}", json!({"angle": 10.0})),
        g(
            "distort.zigZag",
            "Zig Zag…",
            DT,
            "{size: (10), relative: bool (false: pt; true: % of size), ridges: per segment 0..100 (4), points: \"smooth\"|\"corner\", phase: ridges (0; slides the zig zag along the path: key it or give it an expression like 2 * t to make it travel)}",
            json!({"size": 10.0, "relative": false, "ridges": 4, "points": "smooth", "phase": 0.0}),
        ),
        g(
            "path.offsetPath",
            "Offset Path…",
            PATH,
            "{offset: pt (10; negative insets), joins: \"miter\"|\"round\"|\"bevel\", miterLimit: (4)}",
            json!({"offset": 10.0, "joins": "miter", "miterLimit": 4.0}),
        ),
        g(
            "path.trim",
            "Trim Path…",
            PATH,
            "{start: % (0), end: % (100), offset: deg (0; 360 is once round), mode: \"each\" (every subpath trimmed alike)|\"sequence\" (the subpaths one after another as one route)} the part of the path between two fractions of its length; key end from 0 to 100 to draw the path on, or offset for a stretch that runs round a loop",
            json!({"start": 0.0, "end": 100.0, "offset": 0.0, "mode": "each"}),
        ),
        g(
            "type.animate",
            "Animate Text…",
            TYPE,
            "{based: \"characters\"|\"charactersExcludingSpaces\"|\"words\"|\"lines\" (what is counted), selector: \"range\"|\"wiggly\"; range: start: % (0), end: % (100), offset: % (0; key it from -100 to 100 to send a wave through), shape: \"square\"|\"rampUp\"|\"rampDown\"|\"triangle\"|\"round\"|\"smooth\", smoothness: % (100, square edges), easeHigh, easeLow: % (-100..100), amount: % (100; negative turns the change round), order: \"forward\"|\"random\", seed; wiggly: minAmount, maxAmount: % (-100, 100), perSecond (2), correlation: % (50), temporalPhase, spatialPhase: deg, time: s (give it the expression t); the change at full selection: x, y: pt, rotation: deg, scale: % (100), opacity: % (100), fill, stroke: \"#rrggbb\" (none: the letter's own; keyable as effectColor:type.animate:fill), tracking: pt added after each selected letter (0), z: pt towards the viewer (0; drawn E/(E − z) larger about its own middle, E = 1000, the letters after it moved on to make room, nearer letters on top; 300 ≈ 1.43×)} one text animator on type: each letter, word or line moved, turned, scaled, faded, recoloured, spaced and set in depth as much as the selector chooses it, about its own centre on the baseline; several stack. The type is drawn as glyph outlines",
            json!({"based": "characters", "selector": "range", "start": 0.0, "end": 100.0, "offset": 0.0, "shape": "square", "smoothness": 100.0, "easeHigh": 0.0, "easeLow": 0.0, "amount": 100.0, "order": "forward", "seed": 0, "x": 0.0, "y": 0.0, "rotation": 0.0, "scale": 100.0, "opacity": 100.0, "tracking": 0.0, "z": 0.0}),
        ),
        g(
            "path.outlineStroke",
            "Outline Stroke",
            PATH,
            "{width?: pt (defaults to the stroke's weight)} the outline of the stroke the effect is on (on a fill or the object: the top stroke), with its caps, joins, dashes, alignment, width profile and arrowheads",
            json!({}),
        ),
        g(
            puppet::ID,
            "Puppet Pins",
            MOTION,
            "{pins: [{x, y: where the pin sits, fractions 0–1 of the object's box, square to the object's own axes so pins turn with it (0, 0 top left), dx, dy: pt it is moved along those axes (0)}], resolution: grid cells across the longer side (20, 6–60), expand: pt the mesh reaches beyond the outline (3)} the outline bent as rigidly as possible so each pin lands where it is moved; the drawn outline stays as it is. Every dx and dy is keyable (effect:distort.puppet:/pins/0/dx); anim.puppet places pins in page points and keys them",
            json!({"pins": [], "resolution": 20, "expand": 3.0}),
        ),
        g(
            splinx_doc::animation::PARTICLES,
            "Particles…",
            MOTION,
            "{shape: \"dot\" (round, the object's fill) | \"copy\" (copies of the object) | \"symbol\" (instances of `symbol`; a clip plays from each particle's birth), symbol: name, from: \"point\" (the object's centre) | \"box\" (anywhere in its box), rate: per s (20), speed: pt/s (120), speedVar: % (20), direction: deg (90 up, counter-clockwise from the right), spread: deg (30, the whole cone), gravity: pt/s² down (0), life: s (2), lifeVar: % (20), spin: deg/s at most, either way (0), size, sizeEnd: pt (8; a dot's diameter, else the larger side), opacity, opacityEnd: % (100, 0), seed: int (0), prewarm: s (0: the animation starts as if the object had been emitting this long), emitter: bool (false: the object itself is hidden in frames)} the object sends out vector particles while the Timeline plays (frames, rendered frames, video; the canvas too, at the playhead's time). Each particle is worked out from the time alone (seeded), so any frame draws on its own; every number is keyable, the rate integrated over time and the rest taken at each particle's birth",
            splinx_doc::animation::particle_defaults(),
        ),
        g(DOMAIN_COLOR, "Domain Coloring…", MATHEMATICS, math::DOMAIN_DOC, domain_defaults()),
        g(FLOW, "Flowing Particles…", MATHEMATICS, FLOW_DOC, flow_defaults()),
        g(CONFORMAL_MAP, "Conformal Map…", MATHEMATICS, conformal::CONFORMAL_DOC, conformal_defaults()),
        g(LINEAR_MAP, "Linear Map…", MATHEMATICS, LINEAR_DOC, linear_defaults()),
        g(LINEAR_PART, "Linear Map Part…", MATHEMATICS, PART_DOC, part_defaults()),
        g(LINEAR_SPACE, "Linear Map of Space…", MATHEMATICS, SPACE_DOC, space_defaults()),
        g(CONSTRUCTION, "Construction…", MATHEMATICS, construction::CONSTRUCTION_DOC, construction_defaults()),
        g(CONSTRUCTION_PART, "Construction Part…", MATHEMATICS, construction::PART_DOC, construction::part_defaults()),
        g(FIELD, "Vector Field…", MATHEMATICS, FIELD_DOC, field_defaults()),
        g(FIELD_PART, "Vector Field Part…", MATHEMATICS, FIELD_PART_DOC, field_part_defaults()),
        g(FLOW3D, "Flow in Space…", MATHEMATICS, FLOW3D_DOC, flow3d_defaults()),
        g(SEPARATION_PLOT, "Separation Plot…", MATHEMATICS, SEPARATION_DOC, separation_defaults()),
        g(
            splinx_doc::animation::ECHO,
            "Echo…",
            MOTION,
            "{copies: 0–32 (4), interval: s between copies (0.06), opacity: % of the object's, the nearest copy (50), decay: % of the copy in front, each further one (70)} copies of the object as it was moments before, trailing behind it while it moves on the Timeline (playback, rendered frames and video); the effect draws nothing on a still object. Every number is keyable",
            json!({"copies": 4, "interval": 0.06, "opacity": 50.0, "decay": 70.0}),
        ),
        g("stylize.roundCorners", "Round Corners…", STYLIZE, "{radius: pt (10)}", json!({"radius": 10.0})),
        g(
            "stylize.scribble",
            "Scribble…",
            STYLIZE,
            "{angle: deg (30), overlap: pt (0), strokeWidth: pt (3), curviness: % (5), spacing: pt (5), variation: pt (0.5), seed: int (0)} (simplified: a single hatching scribble outlined to a filled shape)",
            json!({"angle": 30.0, "overlap": 0.0, "strokeWidth": 3.0, "curviness": 5.0, "spacing": 5.0, "variation": 0.5, "seed": 0}),
        ),
        r(
            "stylize.dropShadow",
            "Drop Shadow…",
            STYLIZE,
            "{mode: blend mode (\"multiply\"), opacity: % (75), x: pt (7), y: pt (7), blur: pt (5), color: \"#rrggbb\" (\"#000000\")}",
            json!({"mode": "multiply", "opacity": 75.0, "x": 7.0, "y": 7.0, "blur": 5.0, "color": "#000000"}),
        ),
        r(
            "stylize.innerGlow",
            "Inner Glow…",
            STYLIZE,
            "{mode: blend mode (\"screen\"), opacity: % (75), blur: pt (5), color: \"#rrggbb\" (\"#ffffff\"), source: \"edge\"|\"center\"}",
            json!({"mode": "screen", "opacity": 75.0, "blur": 5.0, "color": "#ffffff", "source": "edge"}),
        ),
        r(
            "stylize.outerGlow",
            "Outer Glow…",
            STYLIZE,
            "{mode: blend mode (\"screen\"), opacity: % (75), blur: pt (5), color: \"#rrggbb\" (\"#ffff00\")}",
            json!({"mode": "screen", "opacity": 75.0, "blur": 5.0, "color": "#ffff00"}),
        ),
        r("stylize.feather", "Feather…", STYLIZE, "{radius: pt (5)}", json!({"radius": 5.0})),
        r("blur.gaussian", "Gaussian Blur…", BLUR, "{radius: pt (5)}", json!({"radius": 5.0})),
        r(
            svg_filter::SVG_FILTER,
            "Apply SVG Filter…",
            SVG_FILTERS,
            "{name: a default filter (svgFilter.list: \"Soft Blur\", \"Drop Shadow\", \"Glow\", \"Bevel\", \"Rough Edges\", \"Grayscale\"…) or the document's (\"Soft Blur\"), xml?: one SVG <filter> element (the code drawn; default: the filter called name), scale: pt per filter user unit (1), origin?: [x, y] pt (where the filter's user space starts; [0, 0])} the SVG filter run on the object's pixels: all Filter Effects primitives but feImage (drawn transparent); kernelUnitLength defaults to one user unit",
            json!({"name": "Soft Blur", "scale": 1.0}),
        ),
    ];
    v.extend([
        g(
            "adjust.brightnessContrast",
            "Brightness/Contrast…",
            ADJUST,
            "{brightness: -100..100 (0; bends the tones, black and white stay), contrast: -100..100 (0)} recolours the object's fills, strokes, type, meshes and embedded images (each colour keeps its model)",
            json!({"brightness": 0.0, "contrast": 0.0}),
        ),
        g(
            "adjust.curves",
            "Curves…",
            ADJUST,
            "{points: \"x,y x,y …\" or [[x, y], …] (input, output 0..255; a smooth monotone curve through them, flat past the ends; \"0,0 128,128 255,255\"), channel: \"rgb\"|\"red\"|\"green\"|\"blue\" (\"rgb\")} recolours as Brightness/Contrast does",
            json!({"points": "0,0 128,128 255,255", "channel": "rgb"}),
        ),
        g(
            "adjust.hueSaturation",
            "Hue/Saturation…",
            ADJUST,
            "{hue: deg -180..180 (0), saturation: -100..100 (0), lightness: -100..100 (0), colorize: bool (false; true: every colour takes hue `hue` (0..360) at saturation (100 + saturation) / 2 %)} recolours as Brightness/Contrast does",
            json!({"hue": 0.0, "saturation": 0.0, "lightness": 0.0, "colorize": false}),
        ),
        g(
            "adjust.levels",
            "Levels…",
            ADJUST,
            "{inputBlack: 0..255 (0), inputWhite: 0..255 (255), gamma: 0.1..10 (1; above 1 lightens the midtones), outputBlack: 0..255 (0), outputWhite: 0..255 (255), channel: \"rgb\"|\"red\"|\"green\"|\"blue\" (\"rgb\")} recolours as Brightness/Contrast does",
            json!({"inputBlack": 0.0, "inputWhite": 255.0, "gamma": 1.0, "outputBlack": 0.0, "outputWhite": 255.0, "channel": "rgb"}),
        ),
        g(
            "adjust.shiftToColor",
            "Shift to Color…",
            ADJUST,
            "{color: \"#rrggbb\" (\"#ff8000\"), amount: 0..100 % (50), preserveLightness: bool (true: colours take the target's hue and saturation and keep their lightness; false: they mix with it)} recolours as Brightness/Contrast does",
            json!({"color": "#ff8000", "amount": 50.0, "preserveLightness": true}),
        ),
        g(
            "adjust.temperatureTint",
            "Temperature/Tint…",
            ADJUST,
            "{temperature: -100 (cooler) .. 100 (warmer) (0), tint: -100 (greener) .. 100 (more magenta) (0)} recolours as Brightness/Contrast does",
            json!({"temperature": 0.0, "tint": 0.0}),
        ),
    ]);
    for (suffix, label) in WARP_STYLES {
        let id: &'static str = match suffix {
            "arc" => "warp.arc",
            "arcLower" => "warp.arcLower",
            "arcUpper" => "warp.arcUpper",
            "arch" => "warp.arch",
            "bulge" => "warp.bulge",
            "shellLower" => "warp.shellLower",
            "shellUpper" => "warp.shellUpper",
            "flag" => "warp.flag",
            "wave" => "warp.wave",
            "fish" => "warp.fish",
            "rise" => "warp.rise",
            "fisheye" => "warp.fisheye",
            "inflate" => "warp.inflate",
            "squeeze" => "warp.squeeze",
            _ => "warp.twist",
        };
        v.push(g(id, label, WARP, WARP_DOC, json!({"bend": 50.0, "horizontal": 0.0, "vertical": 0.0, "orientation": "horizontal"})));
    }
    for (id, label, _) in PATHFINDER_EFFECTS {
        v.push(g(id, label, PATHFINDER, "{} (groups and layers: live Pathfinder over the members)", json!({})));
    }
    v.push(g(
        three::EXTRUDE,
        "Extrude & Bevel…",
        THREE_D,
        "{depth: pt (50), cap: bool (true: closed ends; false: a hollow tube), bevel: \"none\"|\"classic\"|\"round\"|\"cove\"|\"steps\" (none) on both caps' edges, bevelWidth: pt (4), bevelHeight: pt (4), rotateX, rotateY, rotateZ, spin: ° (the solid turned about its own vertical axis before the camera's turn: a turntable), spinAxis: \"vertical\"|\"page\" (vertical; page: about the page's normal, for solids resting on the page), perspective, smooth: bool (true: curved surfaces shaded smoothly), material: \"plastic\"|\"matte\"|\"metal\"|\"glass\"|\"jelly\"|\"water\" (plastic; water: still, clear water), opacity: % (the body's opacity for glass, jelly and water; default 14, 72, 22), roughness: % (unset: plastic and metal as glossy as the lighting's highlight, glass, water and jelly smooth; 0: mirror-polished, 100: fully rough; frosted glass and water, brushed or satin metal, matt plastic), subsurface: % (0; plastic and matte: how much of the light that enters scatters inside and leaves elsewhere, for wax, jade, marble, skin, milk, soap; ray traced, with a soft translucent look in vector), scatterDistance: pt (10: how far light goes inside before it scatters away; larger is more translucent), emission: 0..1000 (0: how brightly the solid glows in its own colour; 1: as bright as white paper in full light; more glows and, ray traced, lights the scene round it: neon, lamps, screens), dispersion: % (0; glass, water and jelly, ray traced: how much white light splits into its colours, rainbow edges and caustics; 20 about crown glass, 100 a diamond's fire), detail: {pattern: \"noise\"|\"brushed\"|\"hammered\"|\"wood\", scale: pt (6), bump: % (50), roughness: % (0: how much the roughness varies, high parts worn glossier), color: % (0: how much darker the low parts are), angle: ° (0: brushed streaks along x)} (ray traced: fine surface detail, bumps catching the light, no unwrapping needed), simulation: melt: bool (false; true melts the solid into a simulated liquid that falls and pours), time: s (seconds into the simulation: since the melt or the drop), gravity: pt/s² (700), box: [[x, y]…] (an outline in object space the water is poured into), boxZ: pt, shelfX0, shelfX1, shelfY, floorY: pt (where the water lands and pours off), waterVolume: 0.5..4 (1: as much water as the shape; more swells as it melts), mixing: 0..20 (1: how fast the colours of solids melting together blend where their waters meet; 0: they never blend), dropHeight: pt (a jelly falls from this height and bounces), offsetZ: pt (0; moves the solid towards the viewer), pivotX, pivotY, pivotZ, pivotSize: pt (optional: turn about this point instead of the solid's centre; solids sharing a pivot turn as one), ambient, lightAngle, lightHeight, lights: \"standard\"|\"studio\"|\"soft\"|\"dramatic\" (standard: the key light alone; studio adds a cool fill and a rim light), lightColor: #rrggbb (white), shadow: bool (false: a soft shadow on the wall behind; scenes: shadows), shadowDistance: pt (30), shadowDarkness: % (45), shadowPosition: \"behind\"|\"below\" (behind: on the wall behind; below: on the floor under the solid, square to its own vertical axis), shadowBounds: % (100, 10..400: the plane ends at a square about the foot of the solid\'s centre, four times its largest size across at 100), lightSoftness: % (unset: the blur follows the solid\'s height above the plane; 0: hard-edged; up to 100: blurred more, in proportion to the solid\'s size and shadowDistance), lightIntensity, highlight, highlightSize, maps: [{art: [{d, fill, opacity?}], island: \"front\"|\"back\"|\"sides\"|\"surface\"|\"all\" (front), x, y: pt, scale (1), rotate: °, align: \"art\"|\"center\", shade: bool (true)} | {checker: {size: pt (20), colors: [#rrggbb, #rrggbb]}, island}] (art mapped onto the faces through their UVs), unwrap: \"auto\"|\"smart\"|\"box\"|\"spherical\"|\"cylindrical\"|\"planar\" (auto: as built), render: \"vector\"|\"wireframe\"|\"raytraced\" (vector; wireframe: the edges of the faces as lines, wireEdges: \"all\"|\"outline\" (all; outline: the outline where the surface turns away, creases sharper than wireCrease: ° (30) and open borders), wireHidden: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), wireColor: #rrggbb (the object\'s stroke colour, else black), wireWidth: pt (0.5); raytraced: a photographic render with real shadows, reflections and refraction, drawn as pixels that sharpen while the view is still), quality: \"draft\"|\"good\"|\"best\" (good: how long a ray-traced render refines), samples: 1..4096 (exact samples per pixel, instead of the quality's), denoise: bool (true: smooth the noise while samples are few), caustics: bool (true: light focused by glass, water and metal, from photons traced from the lights), environment: {preset: \"studio\"|\"sunset\"|\"day\"|\"overcast\"|\"night\" or file: a Radiance .hdr path, rotate: °, strength: % (100), keepLights: bool (false: the surrounding replaces the lights, and the light settings then change nothing)} (ray traced: lit and reflected by a whole surrounding), aperture: pt (0: depth of field, how much the lens blurs: what lies one scene size off the focus spreads over this many points; vector scenes blur each member with the live Gaussian blur), focus: pt (0: the depth that stays sharp, from the centre, + towards the viewer), blades: 0..16 (0: a round aperture; 5–9: out-of-focus highlights take the iris's polygon, as through a real lens), fog: {density: % (30: of the light lost across the scene's size), color: #rrggbb (the tint of the light it scatters), forward: % (30: how strongly light scatters onward, beams bright towards the light), smoke: \"none\"|\"wisps\"|\"plume\"|\"layers\" (none: an even haze; wisps: drifting tendrils; plume: a column rising from the floor; layers: mist lying low; the density varies, densest at `density`), smokeCover: % (50: how much of the air it fills), smokeScale: % of the scene (30: the size of its swirls), smokeDetail: 1–6 (4: octaves of noise), smokeTime: s (0: how far it has drifted; animate it to make it move), inside: bool (false; true: held inside the solids standing on the floor, smoke or fog in a glass tank)} (ray traced: haze in the air, glows round lights and light rays through gaps; it fills the scene's bounds, so give the scene a floor and a backdrop)} the outline pushed back into a lit solid, drawn as shaded vector faces",
        json!({"depth": 50.0, "cap": true, "bevel": "none", "bevelWidth": 4.0, "bevelHeight": 4.0, "rotateX": -18.0, "rotateY": -26.0, "rotateZ": 8.0, "perspective": 0.0, "smooth": true, "material": "plastic", "ambient": 50.0, "lightAngle": 130.0, "lightHeight": 45.0, "lightIntensity": 100.0, "highlight": 60.0, "highlightSize": 90.0}),
    ));
    v.push(g(
        three::REVOLVE,
        "Revolve…",
        THREE_D,
        "{angle: ° (360), from: \"left\"|\"right\" edge the axis runs along (left), offset: pt (0, the axis's distance from that edge), segments: 3..360 (64), rotateX, rotateY, rotateZ, spin: ° (the solid turned about its own vertical axis before the camera's turn: a turntable), spinAxis: \"vertical\"|\"page\" (vertical; page: about the page's normal, for solids resting on the page), perspective, smooth: bool (true: curved surfaces shaded smoothly), material: \"plastic\"|\"matte\"|\"metal\"|\"glass\"|\"jelly\"|\"water\" (plastic; water: still, clear water), opacity: % (the body's opacity for glass, jelly and water; default 14, 72, 22), roughness: % (unset: plastic and metal as glossy as the lighting's highlight, glass, water and jelly smooth; 0: mirror-polished, 100: fully rough; frosted glass and water, brushed or satin metal, matt plastic), subsurface: % (0; plastic and matte: how much of the light that enters scatters inside and leaves elsewhere, for wax, jade, marble, skin, milk, soap; ray traced, with a soft translucent look in vector), scatterDistance: pt (10: how far light goes inside before it scatters away; larger is more translucent), emission: 0..1000 (0: how brightly the solid glows in its own colour; 1: as bright as white paper in full light; more glows and, ray traced, lights the scene round it: neon, lamps, screens), dispersion: % (0; glass, water and jelly, ray traced: how much white light splits into its colours, rainbow edges and caustics; 20 about crown glass, 100 a diamond's fire), detail: {pattern: \"noise\"|\"brushed\"|\"hammered\"|\"wood\", scale: pt (6), bump: % (50), roughness: % (0: how much the roughness varies, high parts worn glossier), color: % (0: how much darker the low parts are), angle: ° (0: brushed streaks along x)} (ray traced: fine surface detail, bumps catching the light, no unwrapping needed), simulation: melt: bool (false; true melts the solid into a simulated liquid that falls and pours), time: s (seconds into the simulation: since the melt or the drop), gravity: pt/s² (700), box: [[x, y]…] (an outline in object space the water is poured into), boxZ: pt, shelfX0, shelfX1, shelfY, floorY: pt (where the water lands and pours off), waterVolume: 0.5..4 (1: as much water as the shape; more swells as it melts), mixing: 0..20 (1: how fast the colours of solids melting together blend where their waters meet; 0: they never blend), dropHeight: pt (a jelly falls from this height and bounces), offsetZ: pt (0; moves the solid towards the viewer), pivotX, pivotY, pivotZ, pivotSize: pt (optional: turn about this point instead of the solid's centre; solids sharing a pivot turn as one), ambient, lightAngle, lightHeight, lights: \"standard\"|\"studio\"|\"soft\"|\"dramatic\" (standard: the key light alone; studio adds a cool fill and a rim light), lightColor: #rrggbb (white), shadow: bool (false: a soft shadow on the wall behind; scenes: shadows), shadowDistance: pt (30), shadowDarkness: % (45), shadowPosition: \"behind\"|\"below\" (behind: on the wall behind; below: on the floor under the solid, square to its own vertical axis), shadowBounds: % (100, 10..400: the plane ends at a square about the foot of the solid\'s centre, four times its largest size across at 100), lightSoftness: % (unset: the blur follows the solid\'s height above the plane; 0: hard-edged; up to 100: blurred more, in proportion to the solid\'s size and shadowDistance), lightIntensity, highlight, highlightSize, maps: [{art: [{d, fill, opacity?}], island: \"front\"|\"back\"|\"sides\"|\"surface\"|\"all\" (front), x, y: pt, scale (1), rotate: °, align: \"art\"|\"center\", shade: bool (true)} | {checker: {size: pt (20), colors: [#rrggbb, #rrggbb]}, island}] (art mapped onto the faces through their UVs), unwrap: \"auto\"|\"smart\"|\"box\"|\"spherical\"|\"cylindrical\"|\"planar\" (auto: as built), render: \"vector\"|\"wireframe\"|\"raytraced\" (vector; wireframe: the edges of the faces as lines, wireEdges: \"all\"|\"outline\" (all; outline: the outline where the surface turns away, creases sharper than wireCrease: ° (30) and open borders), wireHidden: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), wireColor: #rrggbb (the object\'s stroke colour, else black), wireWidth: pt (0.5); raytraced: a photographic render with real shadows, reflections and refraction, drawn as pixels that sharpen while the view is still), quality: \"draft\"|\"good\"|\"best\" (good: how long a ray-traced render refines), samples: 1..4096 (exact samples per pixel, instead of the quality's), denoise: bool (true: smooth the noise while samples are few), caustics: bool (true: light focused by glass, water and metal, from photons traced from the lights), environment: {preset: \"studio\"|\"sunset\"|\"day\"|\"overcast\"|\"night\" or file: a Radiance .hdr path, rotate: °, strength: % (100), keepLights: bool (false: the surrounding replaces the lights, and the light settings then change nothing)} (ray traced: lit and reflected by a whole surrounding), aperture: pt (0: depth of field, how much the lens blurs: what lies one scene size off the focus spreads over this many points; vector scenes blur each member with the live Gaussian blur), focus: pt (0: the depth that stays sharp, from the centre, + towards the viewer), blades: 0..16 (0: a round aperture; 5–9: out-of-focus highlights take the iris's polygon, as through a real lens), fog: {density: % (30: of the light lost across the scene's size), color: #rrggbb (the tint of the light it scatters), forward: % (30: how strongly light scatters onward, beams bright towards the light), smoke: \"none\"|\"wisps\"|\"plume\"|\"layers\" (none: an even haze; wisps: drifting tendrils; plume: a column rising from the floor; layers: mist lying low; the density varies, densest at `density`), smokeCover: % (50: how much of the air it fills), smokeScale: % of the scene (30: the size of its swirls), smokeDetail: 1–6 (4: octaves of noise), smokeTime: s (0: how far it has drifted; animate it to make it move), inside: bool (false; true: held inside the solids standing on the floor, smoke or fog in a glass tank)} (ray traced: haze in the air, glows round lights and light rays through gaps; it fills the scene's bounds, so give the scene a floor and a backdrop)} the outline swept round a vertical axis into a lit solid",
        json!({"angle": 360.0, "from": "left", "offset": 0.0, "segments": 64, "rotateX": -18.0, "rotateY": -26.0, "rotateZ": 8.0, "perspective": 0.0, "smooth": true, "material": "plastic", "ambient": 50.0, "lightAngle": 130.0, "lightHeight": 45.0, "lightIntensity": 100.0, "highlight": 60.0, "highlightSize": 90.0}),
    ));
    v.push(g(
        three::MODEL,
        "3D Model…",
        THREE_D,
        "{key: the model file's key in the document's blobs (File › Place an OBJ or PLY), detail: triangles (8000, 100..20000; the model simplified to at most this many; ray traced: all of it up to 500000 unless art is mapped onto it, or this many), unwrap: \"auto\"|\"smart\"|\"box\"|\"spherical\"|\"cylindrical\"|\"planar\" (auto: the file's own UVs, else smart), maps, rotateX, rotateY, rotateZ, spin: ° (the solid turned about its own vertical axis before the camera's turn: a turntable), spinAxis: \"vertical\"|\"page\" (vertical; page: about the page's normal, for solids resting on the page), perspective, smooth: bool (true), material, opacity, offsetZ, pivotX, pivotY, pivotZ, pivotSize, ambient, lightAngle, lightHeight, lights, lightColor, shadow, shadowDistance, shadowDarkness, lightIntensity, highlight, highlightSize, render, quality, samples, denoise, caustics; an imported scene's member (threeD.importScene) is anchored instead of fitted: unit: pt per file unit (its size and place kept, its origin at the frame's centre), axes: \"stage\"|\"page\" (how the file's y-up axes lie in the scene: stage y up → z up; page y up → up the page), turnX, turnY, turnZ: ° (turned about the scene's axes, x first), scaleX, scaleY, scaleZ (1), open: bool (false; true draws both sides of a surface that doesn't close), texture: {image: a texture key in the document's blobs, width, height: px, wrap: [\"repeat\"|\"clamp\"|\"mirror\", …]} (an image laid on the surface through the file's texture coordinates, multiplying its colour), source: the member's path of names in the file} an imported 3D model fitted inside the object's bounds (its colour the object's fill), drawn as shaded vector faces",
        json!({"detail": 8000, "rotateX": -18.0, "rotateY": -26.0, "rotateZ": 0.0, "perspective": 0.0, "smooth": true, "material": "plastic", "ambient": 50.0, "lightAngle": 130.0, "lightHeight": 45.0, "lightIntensity": 100.0, "highlight": 60.0, "highlightSize": 90.0}),
    ));
    v.push(g(
        three::DETAIL,
        "Detail View…",
        THREE_D,
        "{source: id of the 3D object it shows (a solid, a model or a scene; threeD.detail makes one with its frame), zoom: 1..200 (6: how many times enlarged; the region shown is the frame reduced that many times), anchor: {member?: id, face, bary: [u, v, w], faces, at} | null (a point of the source's surface the region stays on as the source turns; threeD.detailRegion pins it) or atX, atY: the region's centre from the source's centre, in shares of its size (0, 0), look: \"mesh\"|\"shaded\"|\"source\" (mesh: the faces with their edges; shaded: the faces alone; both vector, coloured by the source's own lights and, when it is ray traced, its ray tracer; source: drawn as the source is, ray traced when it is), edgeColor: #rrggbb (white), edgeWidth: pt (0.75, at any zoom), outline: bool (true: the region outlined on the source; dashed while the surface point is out of sight), leaders: bool (true: two lines from the outline to the frame), halo: bool (true: white under the outline and the leaders), lineColor: #rrggbb, lineWidth: pt (the outline's and leaders' stroke; unset: the frame's own), label: true|false|text (true: the zoom, ×6), labelSize: pt (12)} a frame showing a magnified part of another 3D object, drawn from that object as it is now: turn it, light it or play its animation and the detail follows in the same frame. The frame's fill lies behind the picture, its stroke is the border",
        json!({"zoom": 6.0, "atX": 0.0, "atY": 0.0, "look": "mesh", "edgeColor": "#ffffff", "edgeWidth": 0.75, "outline": true, "leaders": true, "halo": true, "lineWidth": null, "label": true, "labelSize": 12.0}),
    ));
    v.push(g(
        three::INFLATE,
        "Inflate…",
        THREE_D,
        "{depth: pt (20, how far each side rises), bothSides: bool (true; false keeps the back flat), resolution: 8..96 (40 cells across), rotateX, rotateY, rotateZ, spin: ° (the solid turned about its own vertical axis before the camera's turn: a turntable), spinAxis: \"vertical\"|\"page\" (vertical; page: about the page's normal, for solids resting on the page), perspective, smooth: bool (true: curved surfaces shaded smoothly), material: \"plastic\"|\"matte\"|\"metal\"|\"glass\"|\"jelly\"|\"water\" (plastic; water: still, clear water), opacity: % (the body's opacity for glass, jelly and water; default 14, 72, 22), roughness: % (unset: plastic and metal as glossy as the lighting's highlight, glass, water and jelly smooth; 0: mirror-polished, 100: fully rough; frosted glass and water, brushed or satin metal, matt plastic), subsurface: % (0; plastic and matte: how much of the light that enters scatters inside and leaves elsewhere, for wax, jade, marble, skin, milk, soap; ray traced, with a soft translucent look in vector), scatterDistance: pt (10: how far light goes inside before it scatters away; larger is more translucent), emission: 0..1000 (0: how brightly the solid glows in its own colour; 1: as bright as white paper in full light; more glows and, ray traced, lights the scene round it: neon, lamps, screens), dispersion: % (0; glass, water and jelly, ray traced: how much white light splits into its colours, rainbow edges and caustics; 20 about crown glass, 100 a diamond's fire), detail: {pattern: \"noise\"|\"brushed\"|\"hammered\"|\"wood\", scale: pt (6), bump: % (50), roughness: % (0: how much the roughness varies, high parts worn glossier), color: % (0: how much darker the low parts are), angle: ° (0: brushed streaks along x)} (ray traced: fine surface detail, bumps catching the light, no unwrapping needed), simulation: melt: bool (false; true melts the solid into a simulated liquid that falls and pours), time: s (seconds into the simulation: since the melt or the drop), gravity: pt/s² (700), box: [[x, y]…] (an outline in object space the water is poured into), boxZ: pt, shelfX0, shelfX1, shelfY, floorY: pt (where the water lands and pours off), waterVolume: 0.5..4 (1: as much water as the shape; more swells as it melts), mixing: 0..20 (1: how fast the colours of solids melting together blend where their waters meet; 0: they never blend), dropHeight: pt (a jelly falls from this height and bounces), offsetZ: pt (0; moves the solid towards the viewer), pivotX, pivotY, pivotZ, pivotSize: pt (optional: turn about this point instead of the solid's centre; solids sharing a pivot turn as one), ambient, lightAngle, lightHeight, lights: \"standard\"|\"studio\"|\"soft\"|\"dramatic\" (standard: the key light alone; studio adds a cool fill and a rim light), lightColor: #rrggbb (white), shadow: bool (false: a soft shadow on the wall behind; scenes: shadows), shadowDistance: pt (30), shadowDarkness: % (45), shadowPosition: \"behind\"|\"below\" (behind: on the wall behind; below: on the floor under the solid, square to its own vertical axis), shadowBounds: % (100, 10..400: the plane ends at a square about the foot of the solid\'s centre, four times its largest size across at 100), lightSoftness: % (unset: the blur follows the solid\'s height above the plane; 0: hard-edged; up to 100: blurred more, in proportion to the solid\'s size and shadowDistance), lightIntensity, highlight, highlightSize, maps: [{art: [{d, fill, opacity?}], island: \"front\"|\"back\"|\"sides\"|\"surface\"|\"all\" (front), x, y: pt, scale (1), rotate: °, align: \"art\"|\"center\", shade: bool (true)} | {checker: {size: pt (20), colors: [#rrggbb, #rrggbb]}, island}] (art mapped onto the faces through their UVs), unwrap: \"auto\"|\"smart\"|\"box\"|\"spherical\"|\"cylindrical\"|\"planar\" (auto: as built), render: \"vector\"|\"wireframe\"|\"raytraced\" (vector; wireframe: the edges of the faces as lines, wireEdges: \"all\"|\"outline\" (all; outline: the outline where the surface turns away, creases sharper than wireCrease: ° (30) and open borders), wireHidden: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), wireColor: #rrggbb (the object\'s stroke colour, else black), wireWidth: pt (0.5); raytraced: a photographic render with real shadows, reflections and refraction, drawn as pixels that sharpen while the view is still), quality: \"draft\"|\"good\"|\"best\" (good: how long a ray-traced render refines), samples: 1..4096 (exact samples per pixel, instead of the quality's), denoise: bool (true: smooth the noise while samples are few), caustics: bool (true: light focused by glass, water and metal, from photons traced from the lights), environment: {preset: \"studio\"|\"sunset\"|\"day\"|\"overcast\"|\"night\" or file: a Radiance .hdr path, rotate: °, strength: % (100), keepLights: bool (false: the surrounding replaces the lights, and the light settings then change nothing)} (ray traced: lit and reflected by a whole surrounding), aperture: pt (0: depth of field, how much the lens blurs: what lies one scene size off the focus spreads over this many points; vector scenes blur each member with the live Gaussian blur), focus: pt (0: the depth that stays sharp, from the centre, + towards the viewer), blades: 0..16 (0: a round aperture; 5–9: out-of-focus highlights take the iris's polygon, as through a real lens), fog: {density: % (30: of the light lost across the scene's size), color: #rrggbb (the tint of the light it scatters), forward: % (30: how strongly light scatters onward, beams bright towards the light), smoke: \"none\"|\"wisps\"|\"plume\"|\"layers\" (none: an even haze; wisps: drifting tendrils; plume: a column rising from the floor; layers: mist lying low; the density varies, densest at `density`), smokeCover: % (50: how much of the air it fills), smokeScale: % of the scene (30: the size of its swirls), smokeDetail: 1–6 (4: octaves of noise), smokeTime: s (0: how far it has drifted; animate it to make it move), inside: bool (false; true: held inside the solids standing on the floor, smoke or fog in a glass tank)} (ray traced: haze in the air, glows round lights and light rays through gaps; it fills the scene's bounds, so give the scene a floor and a backdrop)} the outline puffed up into a cushion",
        json!({"depth": 20.0, "bothSides": true, "resolution": 40, "rotateX": -18.0, "rotateY": -26.0, "rotateZ": 8.0, "perspective": 0.0, "smooth": true, "material": "plastic", "ambient": 50.0, "lightAngle": 130.0, "lightHeight": 45.0, "lightIntensity": 100.0, "highlight": 60.0, "highlightSize": 90.0}),
    ));
    v.push(g(
        three::ROTATE,
        "Rotate…",
        THREE_D,
        "{rotateX, rotateY, rotateZ: ° (-18, -26, 8), perspective: ° (0), render: \"vector\"|\"wireframe\"|\"raytraced\" (vector: the art itself turned, keeping its fills and strokes; wireframe: the outline\'s edges as lines, wireEdges: \"all\"|\"outline\" (all; outline: the outline where the surface turns away, creases sharper than wireCrease: ° (30) and open borders), wireHidden: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), wireColor: #rrggbb (the object\'s stroke colour, else black), wireWidth: pt (0.5); raytraced: a flat surface of the art's outline in its fill colour, lit, with material, roughness, emission, maps, environment and the other ray-tracing options of Extrude & Bevel)} the art turned in space without depth (the 3D panel's Plane)",
        json!({"rotateX": -18.0, "rotateY": -26.0, "rotateZ": 8.0, "perspective": 0.0}),
    ));
    v.push(g(
        three::SPLATS,
        "Gaussian Splats…",
        THREE_D,
        "{key: the scene's blob (a 3D Gaussian Splatting .ply or .splat, placed with splats.import style \"live\"), rotateX: ° the camera's elevation above the scene's horizon (−89.9…89.9), rotateY: ° its azimuth about the scene's up, distance: from the target to the eye (scene units), target: [x, y, z] what the camera looks at, fov: ° vertical field of view (50), up: [x, y, z] the scene's up ([0, −1, 0], the 3DGS/COLMAP convention), orthographic: bool, crop: {min: [x,y,z], max: [x,y,z]} or null (keep only the splats centred inside: scene coordinates), minOpacity: % (0: drop splats fainter than this), dropLargest: % (0: off; drop this share of the splats, the biggest: the soft blobs a capture leaves in the sky and round its edges), captureView: {rotateX, rotateY, distance, target, fov, keep?: [\"distance\"|\"target\"] (given to the import, so kept by a reset)} (the view it was placed with, for the 3D panel's Reset to Captured View), captureCrop: {min, max} (the box it was cropped to when placed: the panel scales the crop about it)} a live 3D Gaussian splat scene drawn in the object's frame through an orbit camera, re-rendered at the output's resolution as the camera or the clean-up change (the canvas's orbit puck and the 3D panel turn it; animate it by setting these from a script); exports bake it to an image",
        json!({"rotateX": 0.0, "rotateY": 0.0, "distance": 5.0, "fov": 50.0, "minOpacity": 0.0, "dropLargest": 0.0}),
    ));
    v.push(g(
        three::SCENE,
        "Scene…",
        THREE_D,
        "{stage: bool (true for new scenes: the page is a floor the solids stand on, from offsetZ up with their front face on top, and rotateZ, the turn, orbits the camera round the floor's vertical before rotateX tilts it back; false, scenes made before: solids run into the page and rotateZ spins the picture after the tilt), rotateX: ° the tilt, rotateY, rotateZ: ° the turn, spin: ° (the solid turned about its own vertical axis before the camera's turn: a turntable), spinAxis: \"vertical\"|\"page\" (vertical; page: about the page's normal, for solids resting on the page), perspective, ambient, lightAngle, lightHeight, lights: \"standard\"|\"studio\"|\"soft\"|\"dramatic\" (standard: the key light alone; studio adds a cool fill and a rim light), lightColor: #rrggbb (white), shadow: bool (false: a soft shadow on the wall behind; scenes: shadows), shadowDistance: pt (30), shadowDarkness: % (45), shadowPosition: \"behind\"|\"below\" (behind: on the wall behind; below: on the floor under the solid, square to its own vertical axis), shadowBounds: % (100, 10..400: the plane ends at a square about the foot of the solid\'s centre, four times its largest size across at 100), lightSoftness: % (unset: the blur follows the solid\'s height above the plane; 0: hard-edged; up to 100: blurred more, in proportion to the solid\'s size and shadowDistance), lightIntensity, highlight, highlightSize, lights, lightColor, fileLights: [{angle: °, height: °, color: #rrggbb, intensity: % (50)}] (up to 8 more lights fixed to the view like the key light, each from its own angle and height with its colour and strength: an imported file's other lights), shadows: bool (true: solids in front of the largest front face shadow it), shadowDarkness: % (45), render: \"vector\"|\"wireframe\"|\"raytraced\" (wireframe: every solid\'s edges as lines, nearer solids hiding farther ones\', wireEdges: \"all\"|\"outline\" (all; outline: the outline where the surface turns away, creases sharper than wireCrease: ° (30) and open borders), wireHidden: \"show\"|\"hide\"|\"dash\" (show: hidden edges drawn like the others; hide: left out; dash: dashed), wireColor: #rrggbb (the object\'s stroke colour, else black), wireWidth: pt (0.5); raytraced: the whole scene ray traced together, solids shadowing and reflecting one another, flat art as matte sheets; shadow: the page behind catches their shadows), quality: \"draft\"|\"good\"|\"best\", samples, denoise, caustics, environment: {preset: \"studio\"|\"sunset\"|\"day\"|\"overcast\"|\"night\" or file: a Radiance .hdr path, rotate: °, strength: % (100), keepLights: bool (false: the surrounding replaces the lights, and the light settings then change nothing)} (ray traced: lit and reflected by a whole surrounding), aperture: pt (0: depth of field, how much the lens blurs: what lies one scene size off the focus spreads over this many points; vector scenes blur each member with the live Gaussian blur), focus: pt (0: the depth that stays sharp, from the centre, + towards the viewer), blades: 0..16 (0: a round aperture; 5–9: out-of-focus highlights take the iris's polygon, as through a real lens), fog: {density: % (30: of the light lost across the scene's size), color: #rrggbb (the tint of the light it scatters), forward: % (30: how strongly light scatters onward, beams bright towards the light), smoke: \"none\"|\"wisps\"|\"plume\"|\"layers\" (none: an even haze; wisps: drifting tendrils; plume: a column rising from the floor; layers: mist lying low; the density varies, densest at `density`), smokeCover: % (50: how much of the air it fills), smokeScale: % of the scene (30: the size of its swirls), smokeDetail: 1–6 (4: octaves of noise), smokeTime: s (0: how far it has drifted; animate it to make it move), inside: bool (false; true: held inside the solids standing on the floor, smoke or fog in a glass tank)} (ray traced: haze in the air, glows round lights and light rays through gaps; it fills the scene's bounds, so give the scene a floor and a backdrop), pour: {at: [x, y, z], dir: [x, y, z] (down), radius: pt (8), speed: pt/s (120), start, stop: s (0, 1.5), spacing: pt (3.5), color: #rrggbb}, or a list of them (ray traced: water poured in 3D into the scene, simulated with position-based fluids against its solids; the pours and the scene's melting solids are one water that meets and mixes), time: s (where the water is: the pours' and melting solids' time), spacing: pt (3.5: the water's particles when nothing is poured), gravity: pt/s² (700), boolean: \"none\"|\"union\"|\"subtract\"|\"intersect\" (none; the scene's closed solids combined into one solid: union merges them, subtract cuts the others out of the backmost, intersect keeps what they all fill; the result takes the backmost solid's material and colour, faces keep their UVs), targetX, targetY, targetZ: pt (the point the camera looks at and turns about; unset: the centre of the members), zoom: % (100: as the scene is drawn; 200 shows half as much, twice as large), viewX, viewY: pt (where on the page the target is shown; unset: the centre of the members), eyeDistance: pt (with perspective: the eye this far from the target, whatever the scene's size; an imported camera's view; unset: far enough that the scene fills the field of view) (all keyable: a camera that pans, zooms and orbits; camera.frame fits members into view)} on a group: its members' 3D solids (and its flat art, turned) share this camera and light, turn about the centre of them all, and nearer solids cover farther ones",
        json!({"rotateX": -18.0, "rotateY": -26.0, "rotateZ": 8.0, "perspective": 0.0, "ambient": 50.0, "lightAngle": 130.0, "lightHeight": 45.0, "lightIntensity": 100.0, "highlight": 60.0, "highlightSize": 90.0, "zoom": 100.0}),
    ));
    v.push(g(
        three::line::LINE,
        "Line in Space…",
        THREE_D,
        "{points: [[x, y, z], …] (scene points: x, y on the page, z off it, as Place in 3D sets; fewer than two: the path's own anchor points), z: pt (0, the depth of the path's points when points gives none)} an open path whose points each have a depth: in a 3D scene it is projected through the scene's camera point by point and drawn among the members by the mean depth of its points, its strokes keeping their width on the page; outside a scene it is the flat polyline through the points. Every number is keyable (effect:threeD.line:/points/1/2), so an expression can make an end follow a moving member; shape.line3d makes one",
        json!({"points": [], "z": 0.0}),
    ));
    v.push(g(
        CROP_MARKS,
        "Crop Marks",
        &["Effect"],
        "{style?: \"roman\"|\"japanese\" (default: the japaneseCropMarks preference when applied)} trim marks in [Registration] around the object's bounds, following it",
        json!({}),
    ));
    v
}

/// The catalogue built once, indexed by id (lookups run per effect per rendered frame).
fn catalog_index() -> &'static std::collections::HashMap<&'static str, EffectInfo> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&'static str, EffectInfo>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| effect_catalog().into_iter().map(|e| (e.id, e)).collect())
}

/// Catalogue entry for `id` (built-in, or an installed plug-in effect).
pub fn effect_info(id: &str) -> Option<EffectInfo> {
    catalog_index().get(id).cloned().or_else(|| plugin_info(id))
}

/// The catalogue entry of the installed effect plug-in with effect id `id` (`plugin.<id>`).
fn plugin_info(id: &str) -> Option<EffectInfo> {
    use splinx_plugins::registry::intern;
    let p = splinx_plugins::effect::installed(id)?;
    let m = p.manifest();
    let dots = if m.params.is_empty() || m.name.ends_with('…') { "" } else { "…" };
    Some(EffectInfo {
        id: intern(id),
        label: intern(&format!("{}{dots}", m.name)),
        menu: PLUGINS,
        params: intern(&m.params_doc()),
        defaults: Value::Object(m.defaults()),
        raster: false,
        lengths: Lengths::default(),
    })
}

/// The installed effect plug-ins as catalogue entries (Effect › Plug-ins), by plug-in id.
pub fn plugin_effects() -> Vec<EffectInfo> {
    splinx_plugins::registry::list().iter().filter_map(|p| plugin_info(&splinx_plugins::effect::effect_id(p.id()))).collect()
}

/// Dialog defaults for `id` (`None` for unknown effects).
pub fn default_params(id: &str) -> Option<Value> {
    match catalog_index().get(id) {
        Some(e) => Some(e.defaults.clone()),
        None => plugin_info(id).map(|e| e.defaults),
    }
}

/// `params` layered over the defaults of `id` (unknown keys are kept).
pub fn merged_params(id: &str, params: &Value) -> Value {
    let mut out = match catalog_index().get(id).map(|e| &e.defaults) {
        Some(Value::Object(m)) => m.clone(),
        Some(_) => Map::new(),
        None => splinx_plugins::effect::installed(id).map(|p| p.manifest().defaults()).unwrap_or_default(),
    };
    if let Value::Object(p) = params {
        for (k, v) in p {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}

/// A new effect record with default parameters (overridden by `params`).
pub fn new_effect(id: &str, params: &Value) -> Option<Effect> {
    if !catalog_index().contains_key(id) {
        splinx_plugins::effect::installed(id)?;
    }
    let mut merged = merged_params(id, params);
    // a new 3D scene is a stage (solids stand on the page, the turn orbits), seen from above and turned a little;
    // documents made before keep their view
    if id == three::SCENE
        && params.get("stage").is_none()
        && let Value::Object(m) = &mut merged
    {
        m.insert("stage".into(), Value::Bool(true));
        for (k, v) in [("rotateX", 55.0), ("rotateY", 0.0), ("rotateZ", 20.0)] {
            if params.get(k).is_none() {
                m.insert(k.into(), serde_json::json!(v));
            }
        }
    }
    Some(Effect { id: id.to_string(), params: merged, visible: true })
}

/// Scale the distance parameters of `e` by `s` (Scale Strokes & Effects; see
/// [`EffectInfo::lengths`]). A distance left at its default is written out scaled; one the
/// effect doesn't have (Outline Stroke's weight following its stroke) stays absent.
pub fn scale_effect(e: &mut Effect, s: f64) {
    let Some(info) = catalog_index().get(e.id.as_str()) else { return };
    let merged = merged_params(&e.id, &e.params);
    let relative = util::flag(&merged, "relative", false);
    for k in info.lengths.keys(relative) {
        let v = util::num(&merged, k, f64::NAN);
        if v.is_finite() {
            if !e.params.is_object() {
                e.params = Value::Object(Map::new());
            }
            e.params[k] = json!(v * s);
        }
    }
}

/// Is `id` a raster (painted) effect?
pub fn is_raster(id: &str) -> bool {
    matches!(
        id,
        "stylize.dropShadow" | "stylize.innerGlow" | "stylize.outerGlow" | "stylize.feather" | "blur.gaussian" | DEPTH_BLUR | svg_filter::SVG_FILTER
    )
}

/// Does `id` change geometry? (Crop Marks adds art of its own instead, [`crop_marks_art`]; colour
/// adjustments recolour, [`adjust`].) Plug-in effects do, installed or not (a missing plug-in
/// leaves the geometry as it is).
pub fn is_geometry(id: &str) -> bool {
    !is_raster(id)
        && !is_pathfinder(id)
        && !is_adjustment(id)
        && id != CROP_MARKS
        && id != splinx_doc::animation::ECHO
        && id != splinx_doc::animation::PARTICLES
        && id != DOMAIN_COLOR
        && id != FLOW
        && id != LINEAR_SPACE
        && !is_three_d(id)
        && (catalog_index().contains_key(id) || splinx_plugins::effect::plugin_id(id).is_some())
}

/// Any visible geometry effect in the list?
pub fn has_geometry(effects: &[Effect]) -> bool {
    effects.iter().any(|e| e.visible && is_geometry(&e.id))
}

/// Context the geometry effects may need from the object's appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GeomContext<'a> {
    /// The stroke `path.outlineStroke` outlines (its weight, caps, joins, dashes, alignment,
    /// profile and arrowheads): the stroke the effect sits on, else the object's top painted
    /// stroke. `None` outlines a plain 1 pt stroke.
    pub stroke: Option<&'a StrokeLayer>,
    /// The object's fill rule (inside and outside alignment).
    pub rule: FillRule,
    /// The angle of the object's own axes ([`Node::bbox_angle`], counter-clockwise degrees): puppet pins sit on the
    /// object's box square to them, so they turn with the object.
    pub angle: f64,
    /// The parameters of the object's Linear Map Part effect: what it draws under a group's Linear Map.
    pub part: Option<&'a Value>,
}

impl<'a> GeomContext<'a> {
    /// The context of `n`'s object-level effects.
    pub fn of(n: &'a Node) -> Self {
        let rule = match &n.kind {
            NodeKind::Path { rule, .. } | NodeKind::Compound { rule, .. } => *rule,
            _ => FillRule::NonZero,
        };
        let part = n.appearance.effects.iter().rev().find(|e| e.visible && e.id == LINEAR_PART).map(|e| &e.params);
        Self { stroke: n.appearance.stroke().filter(|s| !s.paint.is_none() && s.width > 0.0), rule, angle: n.bbox_angle, part }
    }

    /// The context of the effects on `item`, one of the same object's appearance items: a
    /// stroke's own effects outline that stroke.
    pub fn item(self, item: &'a AppearanceItem) -> Self {
        match item {
            AppearanceItem::Stroke(s) => Self { stroke: Some(s), ..self },
            AppearanceItem::Fill(_) => self,
        }
    }
}

/// Evaluate the visible geometry effects of `effects` on `path`, in order. `bounds` is the
/// reference box of the first effect (usually the object's geometric bounds); each later effect
/// uses the bounds of its input. Raster and unknown effects are skipped.
pub fn apply_geometry(effects: &[Effect], path: &PathData, bounds: Rect) -> PathData {
    apply_geometry_with(effects, path, bounds, &GeomContext::default())
}

/// [`apply_geometry`] with an explicit [`GeomContext`].
pub fn apply_geometry_with(effects: &[Effect], path: &PathData, bounds: Rect, ctx: &GeomContext) -> PathData {
    let mut cur = path.clone();
    let mut b = bounds;
    let mut first = true;
    for e in effects.iter().filter(|e| e.visible && is_geometry(&e.id)) {
        if !first {
            b = cur.bounds().unwrap_or(b);
        }
        first = false;
        if cur.is_empty() {
            break;
        }
        let p = merged_params(&e.id, &e.params);
        cur = apply_one(&e.id, &p, &cur, b, ctx);
    }
    cur
}

/// Convenience wrapper on kurbo paths.
pub fn apply_geometry_bez(effects: &[Effect], path: &BezPath, bounds: Rect, ctx: &GeomContext) -> BezPath {
    apply_geometry_with(effects, &PathData::from_bezpath(path), bounds, ctx).to_bezpath()
}

pub(crate) fn apply_one(id: &str, p: &Value, path: &PathData, b: Rect, ctx: &GeomContext) -> PathData {
    use util::*;
    if let Some(plugin) = splinx_plugins::effect::plugin_id(id) {
        return splinx_plugins::effect::apply(plugin, p, path, b, ctx.rule).unwrap_or_else(|| path.clone());
    }
    match id {
        "distort.freeDistort" => distort::free_distort(path, b, p),
        "distort.puckerBloat" => distort::pucker_bloat(path, b, num(p, "amount", 0.0)),
        "distort.roughen" => distort::roughen(path, b, p),
        "distort.transform" => distort::transform(path, b, p),
        "distort.tweak" => distort::tweak(path, b, p),
        "distort.twist" => distort::twist(path, b, num(p, "angle", 10.0)),
        "distort.zigZag" => distort::zig_zag(path, b, p),
        puppet::ID => puppet::puppet(path, b, p, ctx.angle),
        "path.offsetPath" => {
            let off = num(p, "offset", 10.0).clamp(-1e5, 1e5);
            if off.abs() < 1e-9 {
                return path.clone();
            }
            splinx_pathops::offset_path(path, off, join(p, "joins"), num(p, "miterLimit", 4.0).clamp(1.0, 500.0))
        }
        "path.trim" => trim::trim(path, p),
        CONFORMAL_MAP => conformal::conformal_map(path, b, p),
        LINEAR_MAP => linear::linear_map(path, b, p, ctx.part),
        // a part is drawn by its group's Linear Map; on its own it changes nothing
        LINEAR_PART => path.clone(),
        CONSTRUCTION => construction::construction(path, b, p, None),
        // a part is drawn by its group's Construction; on its own it changes nothing
        CONSTRUCTION_PART => path.clone(),
        FIELD => phase::field(path, b, p, None),
        // a part is drawn by its group's Vector Field; on its own it changes nothing
        FIELD_PART => path.clone(),
        FLOW3D => flow3d::flat(path, p),
        SEPARATION_PLOT => separation::separation_plot(path, b, p),
        three::line::LINE => three::line::flat(path, p),
        // a text animator moves the glyphs of type (see `type_animate`); on other art it changes nothing
        type_animate::ID => path.clone(),
        "path.outlineStroke" => {
            let fallback;
            let base = match ctx.stroke {
                Some(s) => s,
                None => {
                    fallback = StrokeLayer::new(splinx_doc::color::Paint::None, 1.0);
                    &fallback
                }
            };
            let st = match p.get("width").and_then(Value::as_f64) {
                Some(w) => std::borrow::Cow::Owned(StrokeLayer { width: w, ..base.clone() }),
                None => std::borrow::Cow::Borrowed(base),
            };
            if st.width.is_nan() || st.width <= 0.0 {
                return path.clone();
            }
            stroke::outline_region(path, ctx.rule, &st)
        }
        "convertToShape.rectangle" | "convertToShape.roundedRectangle" | "convertToShape.ellipse" => stylize::convert_to_shape(id, b, p),
        "stylize.roundCorners" => stylize::round_corners(path, num(p, "radius", 10.0)),
        "stylize.scribble" => stylize::scribble(path, b, p),
        _ => match id.strip_prefix("warp.").and_then(WarpStyle::from_id) {
            Some(style) => warp::warp(path, b, style, p),
            None => path.clone(),
        },
    }
}
