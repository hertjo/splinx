//! TikZ export for every TikZ path (`file.exportTikz`, `document.export {format: tikz}`, File ›
//! Export › Export As TikZ…): the options parsed from the params, the region written (an
//! artboard, or the selection's bounds), and the images it includes, written next to the file.
//! The writer is [`crate::tikz_export`].

use serde::Deserialize;
use serde_json::{Value, json};
use splinx_doc::Document;

use super::super::*;
use super::{ArtboardPick, Encoded, FormatOption};
use crate::tikz_export::{self, TikzOptions, TikzUnit};

const C: &str = "file.exportTikz";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "file.exportTikz",
        "Export As TikZ…",
        [],
        None,
        "{path? (.tex or .tikz), standalone?: true (a complete standalone LaTeX document; false: the tikzpicture alone, with the preamble it needs in a comment), units?: cm (default)|pt (PostScript points, as in the document), decimals?: 2 for cm, 1 for pt (0–6), selectedOnly?: false (the selected objects, the origin at their bounds; else the artboard, its bounding box the picture's), artboard?: 0 | range?: \"2\"} write the figure as TikZ code people can read and edit: paths as coordinates with -- and .. controls .. (curves as their cubic Béziers), closed with cycle, compound paths as one path (even odd rule), rectangles, circles and ellipses as TikZ's own; fills and strokes with \\definecolor'd colours named after their swatches (else by hue: blue1), line width, dashes, caps, joins, opacity, blend modes and arrows.meta tips; groups as scopes (clip groups clip), type as nodes in its size, weight and colour, live equations as $…$ nodes; y up from the region's bottom-left corner. Approximations come back in warnings: two-colour gradients become shadings, other gradients and patterns their middle colour, meshes their outline in their average colour; images are \\includegraphics of PNG or JPEG files written next to the file (linked); effects and opacity masks are left out → {path, bytes, warnings, linked?: [image files]}; no path → {text, bytes, warnings, linked?: [{name, dataBase64}]}. Same as document.export {format: tikz}; file.importTikz reads the file back",
        has_doc,
        export_tikz
    )]
}

/// The TikZ options `document.formats` lists.
pub(super) const OPTIONS: &[FormatOption] = &[
    super::ARTBOARD,
    super::ARTBOARDS,
    super::RANGE,
    FormatOption {
        name: "standalone",
        ty: "boolean",
        default: "true",
        description: "a complete standalone LaTeX document (false: the tikzpicture alone, its preamble in a comment)",
    },
    FormatOption { name: "units", ty: "string", default: "\"cm\"", description: "cm, or pt (PostScript points, the document's unit)" },
    FormatOption { name: "decimals", ty: "integer", default: "null", description: "decimals of coordinates, 0–6 (default 2 for cm, 1 for pt)" },
    FormatOption {
        name: "selectedOnly",
        ty: "boolean",
        default: "false",
        description: "only the selected objects, the origin at their bounds' bottom-left corner",
    },
];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Params {
    #[serde(flatten)]
    boards: ArtboardPick,
    standalone: Option<bool>,
    units: Option<String>,
    decimals: Option<i64>,
    selected_only: Option<bool>,
    use_artboards: Option<bool>,
}

/// The writer's options for `doc` from `p` (the region: the chosen artboard, or with
/// `selectedOnly` the bounds of the art, which is then only the selection; Export As's
/// `useArtboards: false` also writes the bounds of the art).
fn parse(doc: &Document, p: &Value) -> Result<TikzOptions> {
    let q: Params = if p.is_object() { Params::deserialize(p).map_err(|e| bad(C, format!("TikZ options: {e}")))? } else { Params::default() };
    let unit = match q.units.as_deref() {
        None => TikzUnit::Cm,
        Some(u) => TikzUnit::parse(u).ok_or_else(|| bad(C, format!("units `{u}`: cm or pt")))?,
    };
    let decimals = match q.decimals {
        None => unit.default_decimals(),
        Some(d @ 0..=6) => d as u8,
        Some(d) => return Err(bad(C, format!("decimals must be 0–6, not {d}"))),
    };
    let art = q.selected_only.unwrap_or(false) || q.use_artboards == Some(false) || doc.artboards.is_empty();
    let (region, artboard, region_label) = if art {
        let b = splinx_render::encode::art_bounds(doc).ok_or_else(|| bad(C, "nothing to export: no visible art"))?;
        let label = if q.selected_only.unwrap_or(false) { "the selection" } else { "the art" };
        (b, false, label.to_string())
    } else {
        let i = q.boards.one(doc.artboards.len()).map_err(|e| bad(C, e))?;
        let a = &doc.artboards[i];
        (a.rect, true, format!("artboard \"{}\"", a.name))
    };
    Ok(TikzOptions { unit, decimals, standalone: q.standalone.unwrap_or(true), region, artboard, region_label })
}

/// Check the TikZ options in `p` without exporting.
pub fn check(doc: &Document, p: &Value) -> std::result::Result<(), String> {
    parse(doc, p).map(|_| ()).map_err(|e| e.to_string())
}

/// Encode `doc` as TikZ: the `.tex` file and the images it includes.
pub(super) fn encode(doc: &Document, p: &Value) -> Result<Encoded> {
    let o = parse(doc, p)?;
    let out = tikz_export::write(doc, &o);
    let linked = out.images.into_iter().map(|(name, bytes)| splinx_svg::LinkedImage { name, bytes }).collect();
    Ok(Encoded { linked, warnings: out.warnings, ..Encoded::one(out.text.into_bytes()) })
}

/// `file.exportTikz`: `document.export {format: tikz}`; without a path, the code as text.
fn export_tikz(s: &mut Session, p: &Value) -> Result<Value> {
    let mut q = if p.is_object() { p.clone() } else { json!({}) };
    q["format"] = json!("tikz");
    if str_param(p, "path").is_some() {
        return super::export::export(s, &q);
    }
    let doc = &*super::export_source(s.doc()?, &q)?;
    let enc = encode_all_tikz(doc, &q)?;
    let text = enc.files.first().map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let mut out = json!({ "text": text, "bytes": text.len(), "warnings": enc.warnings });
    if !enc.linked.is_empty() {
        out["linked"] = enc.linked.iter().map(|l| json!({ "name": l.name, "dataBase64": splinx_format::base64_encode(&l.bytes) })).collect();
    }
    Ok(out)
}

fn encode_all_tikz(doc: &Document, p: &Value) -> Result<Encoded> {
    super::encode_all(doc, "tikz", p)
}
