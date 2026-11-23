//! Onion skin as a picture (`anim.onion`): one frame with ghosts of the moving objects before and after it.
//!
//! The app shows the same ghosts on the canvas while paused (`timeline.onion`); this renders them for a script or
//! the agent to look at spacing and arcs in one image ([`splinx_doc::animation::Animation::add_onion`]).

use serde_json::{Value, json};
use splinx_doc::animation::Onion;
use splinx_render::{RenderOptions, Renderer};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.onion",
        "Render Onion Skin",
        [],
        None,
        "{path: file .png, t?: s (0), before?: 0–10 ghosts (2), after?: 0–10 (2), step?: frames between ghosts (3), tint?: true (past blue, future green), fade?: true (fainter with distance), scale?: px per pt (2), artboard?: index (0)} the frame at t with ghosts of every moving object before and after it, under it: a still picture of how far things move from frame to frame, to check spacing and arcs (the app shows the same while paused, Timeline › Onion Skin) → {path, width, height, ghosts}",
        has_doc,
        onion
    )]
}

fn onion(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.onion";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(C, "path (a .png file) is required"))?;
    let num = |k: &str, lo: u64, hi: u64, d: u32| -> Result<u32> {
        match p.get(k) {
            None => Ok(d),
            Some(v) => v.as_u64().filter(|n| (lo..=hi).contains(n)).map(|n| n as u32).ok_or_else(|| bad(C, format!("{k}: {lo}–{hi}"))),
        }
    };
    let flag = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(true);
    let o = Onion {
        before: num("before", 0, 10, 2)?,
        after: num("after", 0, 10, 2)?,
        step: num("step", 1, 60, 3)?,
        tint: flag("tint"),
        fade: flag("fade"),
    };
    let doc = s.doc()?.doc.clone();
    let anim = doc.animation.as_deref().cloned().unwrap_or_default();
    let t = p.get("t").and_then(Value::as_f64).unwrap_or(0.0);
    if !t.is_finite() || t < 0.0 {
        return Err(bad(C, "t: a time in seconds (≥ 0)"));
    }
    let scale = p.get("scale").and_then(Value::as_f64).unwrap_or(2.0);
    let idx = p.get("artboard").and_then(Value::as_u64).unwrap_or(0) as usize;
    let rect = doc.artboards.get(idx).map(|ab| ab.rect).ok_or_else(|| bad(C, format!("no artboard {idx}")))?;
    splinx_render::raster_size(rect, scale).map_err(|e| bad(C, e))?;
    let mut out = anim.frame(&doc, t);
    let before = out.layers.iter().map(|l| count(l)).sum::<usize>();
    anim.add_onion(&doc, &mut out, t, &o);
    let ghosts = out.layers.iter().map(|l| count(l)).sum::<usize>() - before;
    let opts = RenderOptions {
        background: Some([255, 255, 255, 255]),
        skip_templates: true,
        hidden: super::anim_render::guides(&doc),
        ..Default::default()
    };
    let img = Renderer::new().render_region_with(&out, rect, scale, &opts);
    let bytes = img.to_png().map_err(|e| bad(C, e))?;
    std::fs::write(path, bytes).map_err(|e| bad(C, format!("{path}: {e}")))?;
    Ok(json!({"path": path, "width": img.width, "height": img.height, "ghosts": ghosts}))
}

/// Nodes in `n`, itself included.
fn count(n: &splinx_doc::Node) -> usize {
    let mut c = 0;
    n.walk(&mut |_| c += 1);
    c
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn a_frame_with_ghosts_before_and_after_is_written() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 60})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 0, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": 1, "value": 180})).unwrap();
        let path = std::env::temp_dir().join(format!("splinx-onion-{}.png", std::process::id()));
        let r = s.execute("anim.onion", &json!({"path": path.to_str().unwrap(), "t": 0.5, "before": 3, "after": 2})).unwrap();
        assert_eq!(r["ghosts"], 5);
        assert!(std::fs::metadata(&path).unwrap().len() > 100);
        let r = s.execute("anim.onion", &json!({"path": path.to_str().unwrap(), "t": 0, "before": 3, "after": 2})).unwrap();
        assert_eq!(r["ghosts"], 2, "nothing before 0 s");
        assert!(s.execute("anim.onion", &json!({"path": path.to_str().unwrap(), "step": 0})).is_err());
        let _ = std::fs::remove_file(path);
    }
}
