//! `anim.exportLottie`: the document's animation as a Lottie JSON file ([`crate::lottie`]).

use serde_json::{Value, json};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "anim.exportLottie",
        "Export Lottie",
        [],
        None,
        "{path: file .json, from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end), fps?: (the animation's), artboard?: index (0)} write the keyframe animation as Lottie JSON (Bodymovin 5) for web and app players: motion, opacity, colours, stroke widths, Trim Path and step and radial repeats as Lottie keys with the document's eases (expressions, parents and followed paths baked to keys, checked frame by frame), parenting as parented layers, clips as precompositions with remapped time, type as outlines; whatever else changes shape is written frame by frame → {path, bytes, layers, keyed, frameByFrame, precomps, frames}",
        has_doc,
        export_lottie
    )]
}

pub(super) fn export_lottie(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.exportLottie";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "path (the .json file) is required"))?.to_string();
    let st = s.doc()?;
    let doc = st.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    let fps = num("fps").unwrap_or(a.fps);
    if !(1.0..=120.0).contains(&fps) {
        return Err(bad(C, "fps: 1–120"));
    }
    let (from, to) = (num("from").unwrap_or(a.range().0), num("to").unwrap_or(a.range().1));
    if !(from.is_finite() && to.is_finite() && from >= 0.0 && to > from) {
        return Err(bad(C, "from and to are times in seconds, from < to"));
    }
    if (to - from) * fps > 36_000.0 {
        return Err(bad(C, "at most 36000 frames in one go"));
    }
    let idx = p.get("artboard").and_then(Value::as_u64).unwrap_or(0) as usize;
    let rect = doc.artboards.get(idx).map(|ab| ab.rect).ok_or_else(|| bad(C, format!("no artboard {idx}")))?;
    let name = std::path::Path::new(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("animation").to_string();
    let (json, sum) = crate::lottie::export(&doc, rect, fps, from, to, &name);
    let text = serde_json::to_string(&json).map_err(|e| bad(C, e.to_string()))?;
    std::fs::write(&path, &text).map_err(|e| bad(C, format!("{path}: {e}")))?;
    Ok(json!({
        "path": path, "bytes": text.len(), "layers": sum.layers, "keyed": sum.keyed,
        "frameByFrame": sum.frame_by_frame, "precomps": sum.precomps,
        "frames": json["op"].as_f64().unwrap_or(0.0) as u64 + 1,
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::Session;

    fn lottie(s: &mut Session, name: &str) -> Value {
        let dir = std::env::temp_dir().join(format!("splinx-lottie-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.json");
        s.execute("anim.exportLottie", &json!({"path": path.to_str().unwrap()})).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        v
    }

    /// A smooth move is one eased key; a static object is a shape layer below the moving one's; a wiggle expression
    /// is baked frame by frame; the sizes are whole numbers, as players need.
    #[test]
    fn motion_is_keyed_with_the_documents_eases() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 20, "height": 20})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 10, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "smooth"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 100})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "rotation", "expr": "wiggle(4, 20)"})).unwrap();
        let v = lottie(&mut s, "motion");
        assert_eq!((v["w"].clone(), v["h"].clone(), v["op"].clone()), (json!(200), json!(100), json!(30.0)));
        let layers = v["layers"].as_array().unwrap();
        let null = layers.iter().find(|l| l["ty"] == 3).unwrap();
        let p = null["ks"]["p"]["k"].as_array().unwrap();
        assert_eq!(p.len(), 2, "one smooth key and the end: {p:?}");
        assert_eq!(p[0]["o"]["y"][0], json!(0.0));
        assert_eq!(p[1]["s"], json!([120.0, 50.0]));
        assert!(null["ks"]["r"]["k"].as_array().unwrap().len() > 10, "the wiggle baked");
        // the moving ellipse's art is parented to its null and drawn above the rectangle's layer
        let art = layers.iter().position(|l| l["parent"] == null["ind"]).unwrap();
        let still = layers.iter().position(|l| l["ty"] == 4 && l.get("parent").is_none()).unwrap();
        assert!(art < still, "Lottie lists the top layer first");
    }

    #[test]
    fn trim_paths_and_repeats_are_native() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let line = s.execute("path.create", &json!({"d": "M10 50 L190 50", "appearance": {"fill": null, "stroke": "#000000", "width": 3}})).unwrap()
            ["id"]
            .as_u64()
            .unwrap();
        s.execute("effect.apply", &json!({"ids": [line], "effect": "path.trim", "params": {"end": 0}})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [line], "prop": "effect:path.trim:/end", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [line], "prop": "effect:path.trim:/end", "t": 1, "value": 100})).unwrap();
        s.execute("shape.ellipse", &json!({"x": 10, "y": 70, "width": 10, "height": 10})).unwrap();
        s.execute("object.repeat.step", &json!({"copies": 5, "dx": 20})).unwrap();
        let text = lottie(&mut s, "native").to_string();
        assert!(text.contains(r#""ty":"tm""#) && text.contains(r#""ty":"rp""#), "{text}");
        assert!(!text.contains(r#""ty":"st","nm":"Stroke","c":{"a":0,"k":[0.0,0.0,0.0,1]},"o":{"a":0,"k":100.0},"w":{"a":0,"k":0"#));
    }
}
