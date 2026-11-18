//! `artboard.safeAreas`: the safe areas of a video frame (View › Rulers › Show Video Rulers). A television or
//! projector may crop the picture's edges, and a viewer's eye stays away from them: action that must be seen stays
//! inside the action-safe area, text inside the smaller title-safe area. Each is the frame scaled about its centre,
//! so a share `s` of the frame keeps an inset of `(1 − s)/2` of the width at the left and right and of the height at
//! the top and bottom.

use serde_json::{Value, json};
use splinx_geom::{Point, Rect};

use super::*;

/// The classic shares of the frame: 90 % action-safe, 80 % title-safe.
pub const ACTION_SAFE: f64 = 90.0;
pub const TITLE_SAFE: f64 = 80.0;

/// The safe areas of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SafeAreas {
    pub action: Rect,
    pub title: Rect,
    pub center: Point,
}

/// `frame` scaled about its centre to `share` per cent of its width and height.
pub fn inset(frame: Rect, share: f64) -> Rect {
    // (100 − share)/200 of each side, multiplied first so whole shares of whole frames stay exact
    let cut = 100.0 - share.clamp(0.0, 100.0);
    let (dx, dy) = (frame.width() * cut / 200.0, frame.height() * cut / 200.0);
    Rect::new(frame.x0 + dx, frame.y0 + dy, frame.x1 - dx, frame.y1 - dy)
}

/// The action-safe and title-safe areas of `frame` at `action` and `title` per cent, and its centre.
pub fn safe_areas(frame: Rect, action: f64, title: f64) -> SafeAreas {
    SafeAreas { action: inset(frame, action), title: inset(frame, title), center: frame.center() }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "artboard.safeAreas",
        "Video Safe Areas",
        [],
        None,
        "{index?: artboard (0), action?: % of the frame (90), title?: % (80)} the safe areas of an artboard as a video frame (View › Rulers › Show Video Rulers draws them): action-safe, where everything that must be seen stays, and title-safe, where text stays; each is the artboard scaled about its centre, so a share s keeps an inset of (1 − s)/2 of the width and height on each side → {index, frame, action, title: {x, y, width, height}, center: [x, y], aspect: width/height}",
        has_doc,
        query
    )]
}

fn rect_json(r: Rect) -> Value {
    json!({"x": r.x0, "y": r.y0, "width": r.width(), "height": r.height()})
}

fn query(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "artboard.safeAreas";
    let d = &s.doc()?.doc;
    let index = p.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
    let ab = d.artboards.get(index).ok_or_else(|| bad(C, format!("no artboard {index} (the document has {})", d.artboards.len())))?;
    let share = |k: &str, default: f64| -> Result<f64> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v.as_f64().filter(|v| (0.0..=100.0).contains(v)).ok_or_else(|| bad(C, format!("`{k}` is a percentage, 0 to 100"))),
        }
    };
    let a = safe_areas(ab.rect, share("action", ACTION_SAFE)?, share("title", TITLE_SAFE)?);
    Ok(json!({
        "index": index,
        "frame": rect_json(ab.rect),
        "action": rect_json(a.action),
        "title": rect_json(a.title),
        "center": [a.center.x, a.center.y],
        "aspect": ab.rect.width() / ab.rect.height().max(1e-9),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Session;

    #[test]
    fn a_full_hd_frame_keeps_its_safe_areas_centred_at_90_and_80_per_cent() {
        let a = safe_areas(Rect::new(0.0, 0.0, 1920.0, 1080.0), ACTION_SAFE, TITLE_SAFE);
        assert_eq!(a.action, Rect::new(96.0, 54.0, 1824.0, 1026.0));
        assert_eq!(a.title, Rect::new(192.0, 108.0, 1728.0, 972.0));
        assert_eq!(a.center, Point::new(960.0, 540.0));
        // same aspect as the frame: scaled, not inset by a fixed margin
        assert!((a.title.width() / a.title.height() - 16.0 / 9.0).abs() < 1e-12);
    }

    #[test]
    fn the_command_reads_an_artboard_and_checks_its_shares() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 1280, "height": 720})).unwrap();
        let r = s.execute("artboard.safeAreas", &json!({})).unwrap();
        assert_eq!(r["action"], json!({"x": 64.0, "y": 36.0, "width": 1152.0, "height": 648.0}));
        assert_eq!(r["title"]["width"], 1024.0);
        assert_eq!(r["center"], json!([640.0, 360.0]));
        let r = s.execute("artboard.safeAreas", &json!({"action": 93, "title": 90})).unwrap();
        assert!((r["action"]["x"].as_f64().unwrap() - 44.8).abs() < 1e-9);
        assert!(s.execute("artboard.safeAreas", &json!({"title": 120})).is_err());
        assert!(s.execute("artboard.safeAreas", &json!({"index": 3})).unwrap_err().to_string().contains("no artboard 3"));
    }
}
