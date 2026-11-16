//! TikZ figures: a group placed by File › Import TikZ keeps the code it was compiled from, so it
//! can be edited and compiled again in place (Object › Edit TikZ…, a double-click).
//!
//! Compiling happens above this crate (the engine's `tikz` module); this one only holds the
//! source and the figure's frame. [`TikzFigure::xf`] maps the figure's own space (TeX points,
//! y down, the origin at the top-left corner of TikZ's bounding box) into the document: moving,
//! scaling or rotating the group moves it along, so a new version lands where the old one was.

use serde::{Deserialize, Serialize};
use splinx_geom::{Affine, Point};

/// How the figure's text came in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TikzLabels {
    /// Plain labels as editable type, maths as live equations (the rest as outlines).
    #[default]
    Text,
    /// Every glyph as an outline.
    Outlines,
}

impl TikzLabels {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "text" | "editable" | "editabletext" => Some(Self::Text),
            "outlines" | "outline" | "paths" => Some(Self::Outlines),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Outlines => "outlines",
        }
    }
}

/// The source of a placed TikZ figure and where it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TikzFigure {
    /// The TikZ code as given: a picture, its commands, or a whole document.
    pub code: String,
    /// Extra preamble lines.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preamble: String,
    /// Extra TikZ libraries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub libraries: Vec<String>,
    /// The folder of the file it came from (relative `\input` and data files are found there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub labels: TikzLabels,
    /// The figure's natural size (TeX points).
    pub size: (f64, f64),
    /// Figure space into the document (see the module docs).
    pub xf: Affine,
}

impl TikzFigure {
    /// The figure's centre in the document.
    pub fn center(&self) -> Point {
        self.xf * Point::new(self.size.0 / 2.0, self.size.1 / 2.0)
    }
    /// The figure's top-left corner (of its own box) in the document.
    pub fn top_left(&self) -> Point {
        self.xf * Point::ZERO
    }
    /// The linear part of [`TikzFigure::xf`] (scale, rotation, shear).
    pub fn linear(&self) -> Affine {
        let [a, b, c, d, _, _] = self.xf.as_coeffs();
        Affine::new([a, b, c, d, 0.0, 0.0])
    }
}
