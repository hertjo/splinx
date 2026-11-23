//! Object › 3D and Materials › Export 3D: the selected 3D solids and scenes written as a 3D file for other apps,
//! glTF 2.0 (`.glb` binary or `.gltf` with its buffer inline) or Wavefront OBJ with its MTL materials
//! (`splinx_three`'s writers, through `splinx_effects`). Solids keep the ray tracer's detail and the turn the page shows.

use serde_json::{Value, json};
use splinx_render::effects;

use super::appearance::appearance_targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "threeD.export",
        "Export 3D",
        [],
        None,
        "{path?, format?: \"glb\" | \"gltf\" | \"obj\" (default: from the path's extension, else glb), units?: \"m\" (default) | \"cm\" | \"mm\" | \"in\" | \"pt\" (1 pt = 0.3528 mm), turned?: true (the turn the page shows; false: as built), ids?: [..] (default: the selection)} write the selected 3D solids and scenes (their solids at the ray tracer's detail, colours and materials: metal, roughness, glass and water transmitting with their index of refraction, glow as emission; a scene's flat art as thin sheets; melted water is left out) as one 3D file for other apps, centred on the origin, +Y up → with path: {path, format, files: [path…] (OBJ also writes <stem>.mtl beside it), solids, triangles}; without: {format, dataBase64, mtl? (OBJ's material library, text), solids, triangles}",
        has_doc,
        export
    )]
}

/// Points per output unit.
fn unit_of(name: &str) -> Option<f64> {
    let mm = 25.4 / 72.0;
    Some(match name {
        "m" => mm / 1000.0,
        "cm" => mm / 10.0,
        "mm" => mm,
        "in" => 1.0 / 72.0,
        "pt" => 1.0,
        _ => return None,
    })
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "threeD.export";
    let path = p.get("path").and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty());
    let ext = path.and_then(|x| x.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    let format = p.get("format").and_then(Value::as_str).map(str::to_ascii_lowercase).or(ext).unwrap_or_else(|| "glb".into());
    if !matches!(format.as_str(), "glb" | "gltf" | "obj") {
        return Err(bad(C, format!("format must be glb, gltf or obj, not {format:?}")));
    }
    let units = p.get("units").and_then(Value::as_str).unwrap_or("m");
    let unit = unit_of(units).ok_or_else(|| bad(C, format!("units must be m, cm, mm, in or pt, not {units:?}")))?;
    let turned = p.get("turned").and_then(Value::as_bool).unwrap_or(true);
    let mut solids = vec![];
    for id in appearance_targets(s, p)? {
        if let Some(n) = s.doc()?.doc.node(id)
            && let Some(mut found) = effects::three_d_export_solids(n)
        {
            if !turned {
                found.iter_mut().for_each(|x| x.turn = None);
            }
            solids.extend(found);
        }
    }
    if solids.is_empty() {
        return Err(bad(C, "select a 3D solid or scene to export (Effect › 3D and Materials)"));
    }
    // centred on the origin: the middle of everything exported, as the page shows it
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for x in &solids {
        for q in x.mesh.faces.iter().flat_map(|f| f.contours.iter().flatten()) {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
    }
    let center = [0, 1, 2].map(|k| if lo[k].is_finite() { (lo[k] + hi[k]) / 2.0 } else { 0.0 });
    let o = effects::ThreeDExportOptions { center, unit };
    let triangles: usize =
        solids.iter().flat_map(|x| x.mesh.faces.iter()).map(|f| f.contours.iter().map(|c| c.len().saturating_sub(2)).sum::<usize>()).sum();
    let count = solids.len();
    match (format.as_str(), path) {
        ("obj", Some(path)) => {
            let stem = path.rsplit_once('.').map_or(path, |(a, _)| a);
            let mtl_path = format!("{stem}.mtl");
            let mtl_name = mtl_path.rsplit(['/', '\\']).next().unwrap_or(&mtl_path).to_string();
            let (obj, mtl) = effects::three_d_to_obj(&solids, &o, &mtl_name);
            fileio::write_file(path, obj.as_bytes())?;
            fileio::write_file(&mtl_path, mtl.as_bytes())?;
            Ok(json!({"path": path, "format": "obj", "files": [path, mtl_path], "solids": count, "triangles": triangles}))
        }
        ("obj", None) => {
            let (obj, mtl) = effects::three_d_to_obj(&solids, &o, "model.mtl");
            Ok(
                json!({"format": "obj", "dataBase64": splinx_format::base64_encode(obj.as_bytes()), "mtl": mtl, "solids": count, "triangles": triangles}),
            )
        }
        (f, path) => {
            let bytes = if f == "gltf" { effects::three_d_to_gltf(&solids, &o).into_bytes() } else { effects::three_d_to_glb(&solids, &o) };
            match path {
                Some(path) => {
                    fileio::write_file(path, &bytes)?;
                    Ok(json!({"path": path, "format": f, "files": [path], "solids": count, "triangles": triangles}))
                }
                None => Ok(json!({"format": f, "dataBase64": splinx_format::base64_encode(&bytes), "solids": count, "triangles": triangles})),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn scene(s: &mut Session) {
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
        s.execute("effect.apply", &json!({"effect": "threeD.extrude", "params": {"depth": 30, "material": "metal", "roughness": 20}})).unwrap();
    }

    #[test]
    fn a_solid_exports_as_glb_gltf_and_obj() {
        let mut s = Session::new();
        scene(&mut s);
        let r = s.execute("threeD.export", &json!({})).unwrap();
        assert_eq!(r["format"], "glb");
        assert_eq!(r["solids"], 1);
        let glb = splinx_format::base64_decode(r["dataBase64"].as_str().unwrap()).unwrap();
        assert_eq!(&glb[0..4], b"glTF");
        let r = s.execute("threeD.export", &json!({"format": "gltf"})).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&splinx_format::base64_decode(r["dataBase64"].as_str().unwrap()).unwrap()).unwrap();
        let m = &doc["materials"][0]["pbrMetallicRoughness"];
        assert_eq!(m["metallicFactor"], 1.0);
        assert!((m["roughnessFactor"].as_f64().unwrap() - 0.2).abs() < 1e-9);
        // OBJ to a file: the material library beside it, named in the OBJ
        let dir = std::env::temp_dir().join(format!("splinx-3d-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("box.obj");
        let r = s.execute("threeD.export", &json!({"path": path.to_string_lossy(), "units": "mm"})).unwrap();
        assert_eq!(r["format"], "obj");
        let obj = std::fs::read_to_string(&path).unwrap();
        assert!(obj.contains("mtllib box.mtl") && obj.lines().any(|l| l.starts_with("f ")));
        assert!(std::fs::read_to_string(dir.join("box.mtl")).unwrap().contains("newmtl"));
        // mm: the 100 pt box is 35.3 mm wide
        let xs: Vec<f64> = obj.lines().filter(|l| l.starts_with("v ")).map(|l| l.split(' ').nth(1).unwrap().parse().unwrap()).collect();
        let w = xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min);
        assert!(w > 20.0 && w < 50.0, "turned, but about 35 mm across: {w}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_3d_selected_is_refused() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 50, "y": 50, "width": 100, "height": 60})).unwrap();
        let e = s.execute("threeD.export", &json!({})).unwrap_err().to_string();
        assert!(e.contains("select a 3D solid"), "{e}");
        scene(&mut s);
        assert!(s.execute("threeD.export", &json!({"format": "stl"})).unwrap_err().to_string().contains("glb, gltf or obj"));
        assert!(s.execute("threeD.export", &json!({"units": "furlong"})).unwrap_err().to_string().contains("units must be"));
    }
}
