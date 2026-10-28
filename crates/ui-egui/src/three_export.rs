//! File › Export › Export 3D…: the selected 3D solids and scenes written as a glTF or OBJ file for other 3D apps (the
//! engine's `threeD.export`), the file picked in a save dialog; in the browser, downloaded as a `.glb`.

use serde_json::{Value, json};

use crate::{FilePick, SplinxApp};

/// The command, when `id` is it.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    (id == "threeD.exportFile").then(|| export(app, p))
}

/// The save dialog's types, glTF binary first (the default).
const FILTERS: [(&str, &[&str]); 3] = [("glTF binary", &["glb"]), ("glTF", &["gltf"]), ("Wavefront OBJ", &["obj"])];

fn export(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let mut params = p.clone();
    if !params.is_object() {
        params = json!({});
    }
    let stem = app.session.doc().ok().map(|d| d.title()).unwrap_or_else(|| "Untitled".into());
    let stem = stem.rsplit_once('.').map_or(stem.as_str(), |(a, _)| a).to_string();
    if params.get("path").is_none() {
        if let Some(pick) = app.services.pick_save.as_mut() {
            let path = pick(&FilePick { name: format!("{stem}.glb"), folder: None, filters: FILTERS.to_vec() }).ok_or("cancelled")?;
            params["path"] = json!(path);
        } else if app.services.download.is_some() {
            // the browser: no file system, the file is downloaded
            let r = app.run("threeD.export", json!({"format": "glb", "units": params.get("units").cloned().unwrap_or(json!("m"))}))?;
            let bytes = r["dataBase64"].as_str().and_then(splinx_format::base64_decode).ok_or("the export returned unreadable data")?;
            if let Some(download) = app.services.download.as_mut() {
                download(&format!("{stem}.glb"), &bytes);
            }
            return Ok(json!({"downloaded": format!("{stem}.glb"), "solids": r["solids"], "triangles": r["triangles"]}));
        }
    }
    let r = app.run("threeD.export", params)?;
    let solids = r["solids"].as_u64().unwrap_or(0);
    app.status(format!(
        "Exported {solids} 3D {} to {}",
        if solids == 1 { "solid" } else { "solids" },
        r["path"].as_str().unwrap_or("the file")
    ));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use splinx_engine::Session;

    use crate::SplinxApp;

    #[test]
    fn export_3d_asks_for_a_file_and_writes_it() {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 300})).unwrap();
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 60})).unwrap();
        app.run("effect.apply", json!({"effect": "threeD.extrude"})).unwrap();
        let path = std::env::temp_dir().join(format!("splinx-export-3d-{}.glb", std::process::id()));
        let picked = path.to_string_lossy().to_string();
        app.services.pick_save = Some(Box::new(move |pick: &crate::FilePick| {
            assert!(pick.name.ends_with(".glb") && pick.filters[0].1 == ["glb"]);
            Some(picked.clone())
        }));
        let r = app.run("threeD.exportFile", json!({})).unwrap();
        assert_eq!(r["solids"], 1);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"glTF");
        let _ = std::fs::remove_file(&path);
        // cancelled: nothing written, an error the caller can show
        app.services.pick_save = Some(Box::new(|_: &crate::FilePick| None));
        assert_eq!(app.run("threeD.exportFile", json!({})).unwrap_err(), "cancelled");
    }
}
