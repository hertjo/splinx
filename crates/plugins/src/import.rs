//! Importer plug-ins: a plug-in of kind `importer` reads files of the extensions it lists into a
//! new document.
//!
//! The host hands the importer the file's bytes as they are (at most [`MAX_INPUT_BYTES`]) as its
//! input, and `{"_context": {"mode": "import", "name": …, "extension": …}}` as its parameters. It
//! returns new objects in the form filters return them ([`crate::objects`]): `{"objects": [...]}`
//! (objects without `id`), with an optional `"size": [width, height]` for the document in points,
//! or `{"error": "…"}` to decline.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::objects::{OutObject, decode};
use crate::{Error, Kind, Permission, Plugin, Result, RunOptions, registry};

/// The largest file an importer is given, in bytes (a quarter of a plug-in's memory limit).
pub const MAX_INPUT_BYTES: usize = 128 << 20;

/// The installed importers.
pub fn installed() -> Vec<Arc<Plugin>> {
    registry::list().into_iter().filter(|p| p.manifest().kind == Kind::Importer).collect()
}

/// The installed importer for `extension` (lower case, without the dot): of several, the one whose
/// id sorts first.
pub fn for_extension(extension: &str) -> Option<Arc<Plugin>> {
    let e = extension.trim_start_matches('.').to_ascii_lowercase();
    installed().into_iter().find(|p| p.manifest().extensions.contains(&e))
}

/// What an importer made of a file.
#[derive(Debug)]
pub struct Imported {
    pub objects: Vec<OutObject>,
    /// The document size it asked for, in points.
    pub size: Option<(f64, f64)>,
}

/// Runs importer `plugin` on file `name` (`bytes`).
pub fn run(plugin: &Plugin, name: &str, bytes: &[u8], opts: &RunOptions) -> Result<Imported> {
    if plugin.manifest().kind != Kind::Importer {
        return Err(Error::Params(format!("`{}` is not an importer", plugin.id())));
    }
    if !plugin.has(Permission::ImportRead) {
        return Err(Error::Permission(format!("`{}` was not granted `import.read`", plugin.id())));
    }
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Error::Limit(format!("input size (the file is {} bytes, limit {MAX_INPUT_BYTES})", bytes.len())));
    }
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let params = json!({"_context": {"mode": "import", "name": name, "extension": extension}});
    let params = serde_json::to_vec(&params).map_err(|e| Error::Params(e.to_string()))?;
    let out = registry::run(plugin, bytes, &params, opts)?;
    let objects = decode(&out)?;
    if let Some(o) = objects.iter().position(|o| o.id.is_some()) {
        return Err(Error::Output(format!("objects[{o}]: an importer makes new objects, without `id`")));
    }
    let size = serde_json::from_slice::<Value>(&out).ok().and_then(|v| {
        let a = v.get("size")?.as_array()?;
        let (w, h) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
        (w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0 && w <= 16_000_000.0 && h <= 16_000_000.0).then_some((w, h))
    });
    Ok(Imported { objects, size })
}
