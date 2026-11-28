//! `anim.exportLottie`: the document's animation as a Lottie JSON file ([`crate::lottie`]).

use serde_json::{Value, json};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "anim.exportLottie",
        "Export Lottie",
        [],
        None,
        "{path: file .json, from?: s (the work area's start, else 0), to?: s (the work area's end, else the animation's end), fps?: (the animation's), artboard?: index (0)} write the keyframe animation as Lottie JSON (Bodymovin 5) for web and app players: motion, opacity, colours, stroke widths, Trim Path and step and radial repeats as Lottie keys with the document's eases (expressions, parents and followed paths baked to keys, checked frame by frame), parenting as parented layers, clips as precompositions with remapped time, type as outlines, the document camera as null layers per depth, echo trails as delayed copies of a precomposition, particles sampled frame by frame (left out past 60000 particle drawings, with a warning), equation steps as vectors (a layer per glyph with keyed motion, path keys where an outline morphs, trim paths for cancel strikes); whatever else changes shape is written frame by frame → {path, bytes, layers, keyed, frameByFrame, precomps, echoes, particles, warnings, frames}",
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
        "frameByFrame": sum.frame_by_frame, "precomps": sum.precomps, "echoes": sum.echoes, "particles": sum.particles,
        "warnings": sum.warnings,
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

    fn export(s: &mut Session, name: &str) -> (Value, Value) {
        let dir = std::env::temp_dir().join(format!("splinx-lottie-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.json");
        let r = s.execute("anim.exportLottie", &json!({"path": path.to_str().unwrap()})).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        (v, r)
    }

    /// A property's value at its last key (or its fixed value).
    fn last(p: &Value) -> Vec<f64> {
        let k = if p["a"] == 1 { p["k"].as_array().unwrap().last().unwrap()["s"].clone() } else { p["k"].clone() };
        match k {
            Value::Array(a) => a.iter().map(|x| x.as_f64().unwrap()).collect(),
            x => vec![x.as_f64().unwrap()],
        }
    }

    /// The document camera: a null per depth, keyed with its view (zoom 2 at the page, the parallax size
    /// 1500 / (500 + 500) at depth 500), every top layer hanging from its depth's null, the attached title from none.
    #[test]
    fn the_document_camera_is_a_null_per_depth() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 90, "y": 40, "width": 20, "height": 20})).unwrap();
        let far = s.execute("shape.ellipse", &json!({"x": 20, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let title = s.execute("shape.rectangle", &json!({"x": 10, "y": 5, "width": 60, "height": 10})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 0})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 1, "x": 150, "y": 50, "zoom": 2})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [far], "depth": 500})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [title], "attached": true})).unwrap();
        let (v, _) = export(&mut s, "camera");
        let layers = v["layers"].as_array().unwrap();
        let null = |nm: &str| layers.iter().find(|l| l["ty"] == 3 && l["nm"] == nm).unwrap_or_else(|| panic!("{nm}: {v}"));
        let (page, deep) = (null("Camera"), null("Camera at depth 500"));
        let s0 = last(&page["ks"]["s"]);
        assert!((s0[0] - 200.0).abs() < 0.05, "zoom 2: {s0:?}");
        let s1 = last(&deep["ks"]["s"]);
        assert!((s1[0] - 150.0).abs() < 0.05, "parallax: {s1:?}");
        // the page's view takes the camera's centre (150, 50) to the artboard's (100, 50)
        let p = last(&page["ks"]["p"]);
        assert!((p[0] - (100.0 - 2.0 * 150.0)).abs() < 0.05 && (p[1] - (50.0 - 2.0 * 50.0)).abs() < 0.05, "{p:?}");
        let art: Vec<&Value> = layers.iter().filter(|l| l["ty"] == 4).collect();
        assert!(art.iter().any(|l| l["parent"] == page["ind"]), "art on the page");
        assert!(art.iter().any(|l| l["parent"] == deep["ind"]), "art at depth");
        assert!(art.iter().any(|l| l.get("parent").is_none()), "the attached title");
        assert!(
            !v.to_string().contains("Camera Frame") || art.iter().all(|l| !l["nm"].as_str().unwrap().contains("Camera")),
            "the frame isn't drawn"
        );
    }

    /// An echo trail: the object in a precomposition, one layer per copy under it, each its delay behind at its
    /// copy's opacity (50, 35, 24.5 %).
    #[test]
    fn echo_trails_are_delayed_copies() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 10, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 150})).unwrap();
        s.execute("anim.echo", &json!({"ids": [id], "copies": 3, "interval": 0.1})).unwrap();
        let (v, r) = export(&mut s, "echo");
        assert_eq!(r["echoes"], 1, "{r}");
        let asset =
            v["assets"].as_array().unwrap().iter().find(|a| a["id"].as_str().unwrap().starts_with("echo_")).expect("the echo's precomposition");
        assert!(!asset["layers"].as_array().unwrap().is_empty());
        let layers = v["layers"].as_array().unwrap();
        let copies: Vec<(usize, &Value)> = layers.iter().enumerate().filter(|(_, l)| l["ty"] == 0 && l["refId"] == asset["id"]).collect();
        assert_eq!(copies.len(), 3);
        // in when the copy's delay has passed (0.1, 0.2, 0.3 s at 30 fps), its time that far behind
        let st: Vec<f64> = copies.iter().map(|(_, l)| l["ip"].as_f64().unwrap()).collect();
        let tm = &copies[0].1["tm"];
        assert_eq!(tm["a"], 1, "{tm}");
        assert!((tm["k"].as_array().unwrap().last().unwrap()["s"][0].as_f64().unwrap() - 0.9).abs() < 1e-6, "{tm}");
        let o: Vec<f64> = copies.iter().map(|(_, l)| l["ks"]["o"]["k"].as_f64().unwrap()).collect();
        // Lottie lists the top first: the nearest copy, then the farther ones
        assert!(st.iter().zip([3.0, 6.0, 9.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{st:?}");
        assert!(o.iter().zip([50.0, 35.0, 24.5]).all(|(a, b)| (a - b).abs() < 1e-6), "{o:?}");
        let art = layers.iter().position(|l| l["ty"] == 4).unwrap();
        assert!(art < copies[0].0, "the object over its echoes");
    }

    /// Keyed echo settings are followed frame by frame: an opacity keyed from 0 to 80 % fades the copies in, a
    /// count keyed from 1 to 3 shows the far copies only once it reaches them; the object stays keyed, not frame by
    /// frame.
    #[test]
    fn keyed_echo_settings_are_followed() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 10, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 150})).unwrap();
        s.execute("anim.echo", &json!({"ids": [id], "copies": 1, "interval": 0.1, "opacity": 0, "decay": 100})).unwrap();
        for (prop, a, b) in [("effect:motion.echo:/opacity", 0.0, 80.0), ("effect:motion.echo:/copies", 1.0, 3.0)] {
            s.execute("anim.setKey", &json!({"ids": [id], "prop": prop, "t": 0, "value": a, "ease": "linear"})).unwrap();
            s.execute("anim.setKey", &json!({"ids": [id], "prop": prop, "t": 1, "value": b, "ease": "linear"})).unwrap();
        }
        let (v, r) = export(&mut s, "echo-keyed");
        assert_eq!(r["frameByFrame"], 0, "keyed echo numbers don't make the object frame by frame: {r}");
        let layers = v["layers"].as_array().unwrap();
        let copies: Vec<&Value> = layers.iter().filter(|l| l["ty"] == 0 && l["nm"].as_str().is_some_and(|n| n.contains("echo"))).collect();
        assert_eq!(copies.len(), 3, "as many layers as the most copies");
        // opacity per frame: the nearest copy at the keyed opacity, from 0 to 80 %
        let near = copies[0];
        assert_eq!(near["ks"]["o"]["a"], 1, "{}", near["ks"]["o"]);
        let o = last(&near["ks"]["o"])[0];
        assert!((o - 80.0).abs() < 0.5, "{o}");
        // the farthest copy shows only once the count reaches 3 (at the end), then at 80 %
        let far = copies[2];
        let keys = far["ks"]["o"]["k"].as_array().unwrap();
        assert!(keys.first().unwrap()["s"][0].as_f64().unwrap() < 1e-9, "hidden at the start: {}", far["ks"]["o"]);
        assert!((last(&far["ks"]["o"])[0] - 80.0).abs() < 0.5, "{}", far["ks"]["o"]);
    }

    /// An object with a camera depth of its own inside a moving group: its art hangs from a copy of the group's
    /// motion null that hangs from its own depth's camera null, not from the group's depth.
    #[test]
    fn an_object_keeps_its_own_depth_inside_a_moving_group() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let near = s.execute("shape.rectangle", &json!({"x": 90, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let far = s.execute("shape.ellipse", &json!({"x": 20, "y": 40, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("select.set", &json!({"ids": [near, far]})).unwrap();
        let g = s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g], "prop": "y", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g], "prop": "y", "t": 1, "value": 30})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 0})).unwrap();
        s.execute("anim.camera.key", &json!({"t": 1, "x": 150, "y": 50, "zoom": 2})).unwrap();
        s.execute("anim.camera.depth", &json!({"ids": [far], "depth": 500})).unwrap();
        let (v, _) = export(&mut s, "camera-group");
        let layers = v["layers"].as_array().unwrap();
        let by_ind = |i: &Value| layers.iter().find(|l| l["ind"] == *i).unwrap_or_else(|| panic!("no layer {i}"));
        let null = |nm: &str| layers.iter().find(|l| l["ty"] == 3 && l["nm"] == nm).unwrap_or_else(|| panic!("{nm}: {v}"));
        let (page, deep) = (null("Camera"), null("Camera at depth 500"));
        // the camera null each art layer ends up under, through its motion nulls
        let top = |l: &Value| -> Value {
            let mut at = l.clone();
            while let Some(p) = at.get("parent") {
                at = by_ind(p).clone();
                if at["nm"].as_str().is_some_and(|n| n.starts_with("Camera")) {
                    return at["ind"].clone();
                }
            }
            Value::Null
        };
        let art: Vec<&Value> = layers.iter().filter(|l| l["ty"] == 4).collect();
        assert_eq!(art.len(), 2, "one layer per depth");
        let tops: Vec<Value> = art.iter().map(|l| top(l)).collect();
        assert!(tops.contains(&page["ind"]) && tops.contains(&deep["ind"]), "{tops:?}");
        // both still move with the group: each is under a motion null keyed down 30 pt
        for l in &art {
            let motion = by_ind(&l["parent"]);
            assert_eq!(motion["ty"], 3);
            assert_eq!(motion["ks"]["p"]["a"], 1, "{motion}");
        }
    }

    /// Particles: sampled at every frame (layers shown only on their frames), the hidden emitter not drawn; too many
    /// particle drawings are left out with a warning.
    #[test]
    fn particles_are_sampled_per_frame_or_left_out_with_a_warning() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let id = s
            .execute("shape.ellipse", &json!({"x": 95, "y": 80, "width": 10, "height": 10, "appearance": {"fill": "#3B5BDB", "stroke": null}}))
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 30})).unwrap();
        s.execute("anim.particles", &json!({"ids": [id], "rate": 10, "life": 0.5, "lifeVar": 0})).unwrap();
        let (v, r) = export(&mut s, "particles");
        assert_eq!((r["particles"].clone(), r["warnings"].clone()), (json!(1), json!([])), "{r}");
        let layers = v["layers"].as_array().unwrap();
        let parts: Vec<&Value> = layers.iter().filter(|l| l["nm"].as_str().unwrap().contains("particles")).collect();
        assert_eq!(parts.len(), 31, "a layer per frame");
        assert!(parts.iter().all(|l| l["op"].as_f64().unwrap() - l["ip"].as_f64().unwrap() == 1.0), "one frame each");
        assert_eq!(layers.len(), 31, "the emitter itself is hidden in frames");
        s.execute("anim.particles", &json!({"ids": [id], "rate": 5000, "life": 10})).unwrap();
        let (_, r) = export(&mut s, "particles-heavy");
        assert_eq!(r["particles"], 0, "{r}");
        assert!(r["warnings"][0].as_str().unwrap().contains("left out"), "{r}");
    }

    /// Equation steps as vectors (real tools, skipped without them): held steps are layers of outlines, a transition a
    /// layer per glyph with keyed position and opacity, the slash that becomes a fraction bar a keyed path, the cancel
    /// strikes trim paths that draw on; nothing frame by frame.
    #[test]
    fn equation_steps_are_glyph_layers_with_keyed_motion() {
        if crate::tex::find_tool("tectonic").is_none() || crate::tex::find_tool("pdftocairo").is_none() {
            return;
        }
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 120})).unwrap();
        let a = r"\frac{\cancel{2}x}{\cancel{2}} = a/b";
        let id = s.execute("equation.create", &json!({"latex": a, "x": 30, "y": 70, "size": 24})).unwrap()["id"].as_u64().unwrap();
        s.execute(
            "equation.steps",
            &json!({"id": id, "steps": [{"latex": a, "t": 0}, {"latex": "x = a/b", "t": 1.5, "duration": 1}, {"latex": r"x = \frac{a}{b}", "t": 3, "duration": 1}]}),
        )
        .unwrap();
        s.execute("anim.settings", &json!({"duration": 3, "fps": 12})).unwrap();
        let (v, r) = export(&mut s, "eqsteps");
        assert_eq!(r["frameByFrame"], 0, "{r}");
        let layers = v["layers"].as_array().unwrap();
        let named = |part: &str| layers.iter().filter(|l| l["nm"].as_str().unwrap_or("").contains(part)).collect::<Vec<_>>();
        assert_eq!(named("step").len(), 3, "the three held steps");
        let glyphs = named("glyph");
        assert!(glyphs.len() >= 3, "a layer per glyph in the transition");
        assert!(glyphs.iter().any(|l| l["ks"]["p"]["a"] == 1), "moving glyphs have position keys");
        assert!(glyphs.iter().all(|l| l["ip"].as_f64().unwrap() >= 5.0), "transition layers live in it");
        let text = serde_json::to_string(&v).unwrap();
        assert!(text.contains("\"ty\":\"tm\""), "cancel strikes draw on with trim paths");
        let morph = named("morph");
        let all: Vec<&str> = layers.iter().map(|l| l["nm"].as_str().unwrap_or("")).collect();
        assert_eq!(morph.len(), 1, "the slash becomes the bar: {all:?}");
        assert_eq!(morph[0]["shapes"][0]["ks"]["a"], 1, "a keyed path");
    }
}
