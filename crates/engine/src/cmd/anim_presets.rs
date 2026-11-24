//! Animation presets (`anim.preset.save`, `anim.preset.apply`, `anim.preset.list`, `anim.preset.remove`): a
//! motion saved once and given to any object at any time.
//!
//! A preset is an object's keys (times relative to its first key), its expressions and the live effects those keys
//! drive, kept as a file in the support folder (`animation-presets/<name>.json`). Applying one writes the keys from
//! a start time on, stretched to a length if one is given, adds the effects an object lacks and sets the
//! expressions. The built-in presets are made for each object as they are applied (a wipe needs the object's
//! bounds, a count its number): pop in, fade in, slide in, draw on, wipe on, typewriter and count up.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use splinx_color::{Color, Paint};
use splinx_doc::animation::{AnimValue, Ease, Key, Prop, Track};
use splinx_doc::{Appearance, Effect, Node, NodeId, NodeKind, OpacityMask};
use splinx_geom::{Rect, shapes};

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.preset.apply",
            "Apply Animation Preset",
            [],
            None,
            "{ids?: [id] (the selection), name: a built-in (popIn, fadeIn, slideIn, drawOn: a path drawn along its length, wipeOn: revealed left to right, typewriter: text letter by letter, countUp: a text's number counted up to) or a saved preset, t?: s where it starts (0; on the Timeline, the playhead), duration?: s (stretch it to this length; the preset's own by default)} give the objects the preset's motion: its keys from t on (keys of those properties already in that stretch are replaced), the live effects it drives that an object lacks, and its expressions (one undo step) → {applied: objects, keys, length}",
            has_doc,
            apply
        ),
        cmd!(
            "anim.preset.save",
            "Save Animation Preset",
            [],
            None,
            "{id?: (the one selected object), name, about?: text, from?: s, to?: s (only keys in that stretch)} save the object's motion as a preset: its keys (outlines excepted) relative to the first of them, its expressions and the live effects they drive, as a file in the support folder's animation-presets; a name taken by a built-in is refused, a saved one is replaced → {name, tracks, keys, length, path}",
            has_doc,
            save
        ),
        cmd!(
            query "anim.preset.list",
            "Animation Presets",
            [],
            None,
            "{} the presets anim.preset.apply takes → {presets: [{name, about, builtin, length?: s (saved ones)}]}",
            always,
            list
        ),
        cmd!(
            "anim.preset.remove",
            "Remove Animation Preset",
            [],
            None,
            "{name} delete a saved preset (built-ins cannot be removed) → {removed}",
            always,
            remove
        ),
    ]
}

/// A saved motion.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub about: String,
    pub tracks: Vec<PresetTrack>,
    /// The live effects its keys drive, added to an object that lacks them.
    pub effects: Vec<Effect>,
}

/// One property's keys (from time 0) and expression.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetTrack {
    pub prop: String,
    pub keys: Vec<Key>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
}

impl Preset {
    /// How long it lasts: its last key's time.
    pub fn length(&self) -> f64 {
        self.tracks.iter().flat_map(|tr| tr.keys.iter().map(|k| k.t)).fold(0.0, f64::max)
    }
}

/// The built-in presets: (name, what it does).
pub const BUILTINS: &[(&str, &str)] = &[
    ("popIn", "Grows from nothing past its full size and settles, fading in"),
    ("fadeIn", "Fades in"),
    ("slideIn", "Slides in from the left, fading in"),
    ("drawOn", "A path drawn along its length (Trim Path)"),
    ("wipeOn", "Revealed from left to right by an opacity mask"),
    ("typewriter", "Text typed on letter by letter"),
    ("countUp", "A number in a text counted up from 0 to its value"),
];

fn key(t: f64, value: AnimValue, ease: Ease) -> Key {
    Key { t, value, ease, path: splinx_doc::animation::CORNER, step: None }
}

fn num(t: f64, v: f64, ease: Ease) -> Key {
    key(t, AnimValue::Number(v), ease)
}

fn track(prop: &str, keys: Vec<Key>) -> PresetTrack {
    PresetTrack { prop: prop.into(), keys, expr: None }
}

/// A text's number split as (before, the number, after, decimals): "Revenue 42.5 %" → ("Revenue ", 42.5, " %", 1).
pub fn split_number(text: &str) -> Option<(String, f64, String, usize)> {
    let b = text.as_bytes();
    let start = b.iter().position(u8::is_ascii_digit)?;
    let mut end = start;
    while end < b.len() && (b[end].is_ascii_digit() || (b[end] == b'.' && b.get(end + 1).is_some_and(u8::is_ascii_digit))) {
        end += 1;
    }
    let digits = &text[start..end];
    let decimals = digits.split_once('.').map_or(0, |(_, d)| d.len());
    Some((text[..start].to_string(), digits.parse().ok()?, text[end..].to_string(), decimals))
}

/// The built-in preset `name` as made for `n` (and the mask rectangle a wipe needs), at the document's frame rate.
pub fn builtin(name: &str, n: &Node, fps: f64) -> std::result::Result<(Preset, Option<Rect>), String> {
    let about = BUILTINS.iter().find(|(b, _)| *b == name).map(|(_, a)| a.to_string()).ok_or_else(|| format!("no built-in preset {name}"))?;
    let mut p = Preset { name: name.into(), about, ..Default::default() };
    let mut mask = None;
    let text = || match &n.kind {
        NodeKind::Text(t) => Ok(t.plain_text()),
        _ => Err(format!("{name} needs a text object")),
    };
    match name {
        "popIn" => {
            p.tracks.push(track("scale", vec![num(0.0, 0.0, Ease::Back(splinx_doc::animation::BACK)), num(0.45, 1.0, Ease::Smooth)]));
            p.tracks.push(track("opacity", vec![num(0.0, 0.0, Ease::Linear), num(0.15, 1.0, Ease::Smooth)]));
        }
        "fadeIn" => p.tracks.push(track("opacity", vec![num(0.0, 0.0, Ease::Smooth), num(0.5, 1.0, Ease::Smooth)])),
        "slideIn" => {
            p.tracks.push(track("x", vec![num(0.0, -60.0, Ease::Out), num(0.6, 0.0, Ease::Smooth)]));
            p.tracks.push(track("opacity", vec![num(0.0, 0.0, Ease::Linear), num(0.3, 1.0, Ease::Smooth)]));
        }
        "drawOn" => {
            if splinx_doc::shapekeys::shape_of(n).is_none() {
                return Err("drawOn needs a path".into());
            }
            p.effects.push(Effect {
                id: "path.trim".into(),
                params: json!({"start": 0.0, "end": 0.0, "offset": 0.0, "mode": "each"}),
                visible: true,
            });
            p.tracks.push(track("effect:path.trim:/end", vec![num(0.0, 0.0, Ease::Smooth), num(1.0, 100.0, Ease::Smooth)]));
        }
        "wipeOn" => {
            let b = n.geometric_bounds().ok_or("wipeOn needs an object with bounds")?;
            let thin = Rect::new(b.x0, b.y0, b.x0 + b.width() * 1e-3, b.y1);
            p.tracks.push(track(
                "maskPath",
                vec![key(0.0, AnimValue::Path(shapes::rectangle(thin)), Ease::Smooth), key(0.8, AnimValue::Path(shapes::rectangle(b)), Ease::Smooth)],
            ));
            mask = Some(b);
        }
        "typewriter" => {
            let chars = text()?.chars().filter(|c| !c.is_whitespace()).count().max(1);
            let len = (0.06 * chars as f64).clamp(0.4, 4.0);
            p.effects.push(Effect {
                id: "type.animate".into(),
                params: json!({"based": "characters", "selector": "range", "start": 0.0, "end": 100.0, "offset": 0.0, "shape": "square", "smoothness": 0.0, "amount": 100.0, "opacity": 0.0}),
                visible: true,
            });
            p.tracks.push(track("effect:type.animate:/start", vec![num(0.0, 0.0, Ease::Linear), num(len, 100.0, Ease::Linear)]));
        }
        "countUp" => {
            let t = text()?;
            let (before, value, after, decimals) = split_number(&t).ok_or("countUp needs a number in the text")?;
            let len = 1.2;
            let steps = ((len * fps.max(1.0)).round() as usize).clamp(2, 120);
            let keys = (0..=steps)
                .map(|i| {
                    let u = i as f64 / steps as f64;
                    // fast, then slowing to the value
                    let v = value * (1.0 - (1.0 - u).powi(3));
                    key(u * len, AnimValue::Text(format!("{before}{v:.decimals$}{after}")), Ease::Hold)
                })
                .collect();
            p.tracks.push(track("text", keys));
        }
        other => return Err(format!("no built-in preset {other}")),
    }
    Ok((p, mask))
}

/// Where saved presets live.
fn dir(s: &Session) -> Option<PathBuf> {
    s.preset_dir.clone().or_else(|| crate::agent_workspace::support_dir().map(|d| d.join("animation-presets")))
}

fn file_name(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect::<String>() + ".json"
}

/// The saved preset `name`, if there is one.
pub fn saved(s: &Session, name: &str) -> Option<Preset> {
    let text = std::fs::read_to_string(dir(s)?.join(file_name(name))).ok()?;
    serde_json::from_str(&text).ok()
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.preset.apply";
    let ids = super::animation::targets(s, C, p)?;
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "name: a preset (anim.preset.list)"))?.to_string();
    let at = p.get("t").and_then(Value::as_f64).unwrap_or(0.0);
    if !at.is_finite() || at < 0.0 {
        return Err(bad(C, "t must be a time in seconds (≥ 0)"));
    }
    let want = p.get("duration").and_then(Value::as_f64);
    if want.is_some_and(|d| !d.is_finite() || d <= 0.0) {
        return Err(bad(C, "duration must be a positive time in seconds"));
    }
    let doc = s.doc()?.doc.clone();
    let fps = doc.animation.as_deref().map_or(30.0, |a| a.fps);
    let user = saved(s, &name);
    let mut plans: Vec<(NodeId, Preset, Option<Rect>)> = vec![];
    for id in &ids {
        let n = doc.node(*id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
        let (preset, mask) = match &user {
            Some(u) => (u.clone(), None),
            None => builtin(&name, n, fps).map_err(|e| bad(C, e))?,
        };
        if mask.is_some() && n.mask.is_some() {
            return Err(bad(C, format!("object {} already has an opacity mask: wipeOn needs its own", id.0)));
        }
        plans.push((*id, preset, mask));
    }
    let mut parsed = vec![];
    for (_, preset, _) in &plans {
        for tr in &preset.tracks {
            parsed.push(Prop::parse(&tr.prop).ok_or_else(|| bad(C, format!("the preset has an unknown property {}", tr.prop)))?);
        }
    }
    let r = s.edit("Apply Animation Preset", |d, _| {
        let mut keys = 0;
        let mut longest: f64 = 0.0;
        for (id, preset, mask) in &plans {
            let len = preset.length();
            let scale = match want {
                Some(w) if len > 1e-9 => w / len,
                _ => 1.0,
            };
            longest = longest.max(len * scale);
            if let Some(b) = mask {
                let mid = d.alloc_id();
                let art = Node::path(mid, shapes::rectangle(*b), Appearance::basic(Paint::solid(Color::WHITE), Paint::None, 0.0));
                if let Some(n) = d.node_mut(*id) {
                    n.mask = Some(Box::new(OpacityMask::new(art, true)));
                }
            }
            if let Some(n) = d.node_mut(*id) {
                for e in &preset.effects {
                    if !n.appearance.effects.iter().any(|x| x.id == e.id) {
                        n.appearance.effects.push(e.clone());
                    }
                }
            }
            let a = d.animation.get_or_insert_with(Default::default);
            for tr in &preset.tracks {
                let Some(prop) = Prop::parse(&tr.prop) else { continue };
                let j = match a.tracks.iter().position(|t| t.node == *id && t.prop == prop) {
                    Some(j) => j,
                    None => {
                        a.tracks.push(Track { node: *id, prop: prop.clone(), keys: vec![], expr: None, morph: None });
                        a.tracks.len() - 1
                    }
                };
                let end = at + len * scale;
                a.tracks[j].keys.retain(|k| k.t < at - 1e-4 || k.t > end + 1e-4);
                for k in &tr.keys {
                    a.tracks[j].set(at + k.t * scale, k.value.clone(), Some(k.ease));
                    keys += 1;
                }
                if tr.expr.is_some() {
                    a.tracks[j].expr = tr.expr.clone();
                }
            }
            a.duration = a.duration.max(at + len * scale).min(600.0);
        }
        Ok((keys, longest))
    })?;
    Ok(json!({"applied": plans.len(), "keys": r.0, "length": r.1}))
}

fn save(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.preset.save";
    let name = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(C, "name is required"))?.to_string();
    if BUILTINS.iter().any(|(b, _)| b.eq_ignore_ascii_case(&name)) {
        return Err(bad(C, format!("{name} is a built-in preset: choose another name")));
    }
    let st = s.doc()?;
    let id = match p.get("id").and_then(Value::as_u64) {
        Some(i) => NodeId(i),
        None => match st.selection.objects.as_slice() {
            [one] => *one,
            _ => return Err(bad(C, "select one object or pass id")),
        },
    };
    let doc = st.doc.clone();
    let n = doc.node(id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
    let a = doc.animation.as_deref().ok_or_else(|| bad(C, "the document has no animation"))?;
    let (from, to) =
        (p.get("from").and_then(Value::as_f64).unwrap_or(f64::NEG_INFINITY), p.get("to").and_then(Value::as_f64).unwrap_or(f64::INFINITY));
    let tracks: Vec<&Track> = a.tracks.iter().filter(|tr| tr.node == id && !matches!(tr.prop, Prop::Path | Prop::MaskPath)).collect();
    let t0 = tracks.iter().flat_map(|tr| tr.keys.iter().map(|k| k.t)).filter(|t| *t >= from && *t <= to).fold(f64::INFINITY, f64::min);
    let mut preset =
        Preset { name: name.clone(), about: p.get("about").and_then(Value::as_str).unwrap_or_default().to_string(), ..Default::default() };
    for tr in tracks {
        let keys: Vec<Key> = tr
            .keys
            .iter()
            .filter(|k| k.t >= from && k.t <= to)
            .map(|k| Key { t: k.t - if t0.is_finite() { t0 } else { 0.0 }, ..k.clone() })
            .collect();
        if keys.is_empty() && tr.expr.is_none() {
            continue;
        }
        preset.tracks.push(PresetTrack { prop: tr.prop.name(), keys, expr: tr.expr.clone() });
        let effect = match &tr.prop {
            Prop::Effect { effect, .. } | Prop::EffectColor { effect, .. } => Some(effect.clone()),
            _ => None,
        };
        if let Some(e) = effect.and_then(|e| n.appearance.effects.iter().find(|x| x.id == e).cloned())
            && !preset.effects.iter().any(|x| x.id == e.id)
        {
            preset.effects.push(e);
        }
    }
    if preset.tracks.is_empty() {
        return Err(bad(C, format!("object {} has no keys or expressions to save", id.0)));
    }
    let folder = dir(s).ok_or_else(|| bad(C, "no support folder to save presets in"))?;
    std::fs::create_dir_all(&folder).map_err(|e| bad(C, format!("{}: {e}", folder.display())))?;
    let path = folder.join(file_name(&name));
    let text = serde_json::to_string_pretty(&preset).map_err(|e| bad(C, e.to_string()))?;
    std::fs::write(&path, text).map_err(|e| bad(C, format!("{}: {e}", path.display())))?;
    let keys: usize = preset.tracks.iter().map(|t| t.keys.len()).sum();
    Ok(json!({"name": name, "tracks": preset.tracks.len(), "keys": keys, "length": preset.length(), "path": path.to_string_lossy()}))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let mut out: Vec<Value> = BUILTINS.iter().map(|(n, a)| json!({"name": n, "about": a, "builtin": true})).collect();
    let mut user: Vec<Preset> = dir(s)
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_str::<Preset>(&std::fs::read_to_string(e.path()).ok()?).ok())
        .collect();
    user.sort_by_key(|p| p.name.to_lowercase());
    out.extend(user.iter().map(|p| json!({"name": p.name, "about": p.about, "builtin": false, "length": p.length()})));
    Ok(json!({"presets": out}))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.preset.remove";
    let name = p.get("name").and_then(Value::as_str).ok_or_else(|| bad(C, "name is required"))?;
    if BUILTINS.iter().any(|(b, _)| *b == name) {
        return Err(bad(C, "built-in presets cannot be removed"));
    }
    let path = dir(s).map(|d| d.join(file_name(name))).filter(|p| p.exists()).ok_or_else(|| bad(C, format!("no saved preset {name}")))?;
    std::fs::remove_file(&path).map_err(|e| bad(C, e.to_string()))?;
    Ok(json!({"removed": name}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn session() -> (Session, std::path::PathBuf) {
        let mut s = Session::new();
        let dir = std::env::temp_dir().join(format!("splinx-presets-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        s.preset_dir = Some(dir.clone());
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        (s, dir)
    }

    #[test]
    fn a_saved_motion_applies_to_another_object_later_and_stretched() {
        let (mut s, dir) = session();
        let a = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "y", "t": 1, "value": -30, "ease": "out"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [a], "prop": "y", "t": 1.5, "value": 0})).unwrap();
        s.execute("anim.setExpression", &json!({"ids": [a], "prop": "rotation", "expr": "5 * sin(tau * t)"})).unwrap();
        let r = s.execute("anim.preset.save", &json!({"id": a, "name": "Hop"})).unwrap();
        assert_eq!((r["tracks"].as_u64(), r["length"].as_f64()), (Some(2), Some(0.5)));
        assert!(s.execute("anim.preset.save", &json!({"id": a, "name": "popIn"})).is_err(), "a built-in's name");
        let b = s.execute("shape.rectangle", &json!({"x": 120, "y": 20, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.preset.apply", &json!({"ids": [b], "name": "Hop", "t": 2, "duration": 1})).unwrap();
        let v = |s: &mut Session, prop: &str, t: f64| s.execute("anim.valueAt", &json!({"id": b, "prop": prop, "t": t})).unwrap().as_f64().unwrap();
        assert_eq!((v(&mut s, "y", 2.0), v(&mut s, "y", 3.0)), (-30.0, 0.0), "from 2 s, stretched to 1 s");
        assert!((v(&mut s, "rotation", 0.25) - 5.0).abs() < 1e-6, "the expression came too");
        let names: Vec<String> = s.execute("anim.preset.list", &json!({})).unwrap()["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"Hop".to_string()) && names.contains(&"countUp".to_string()));
        s.execute("anim.preset.remove", &json!({"name": "Hop"})).unwrap();
        assert!(s.execute("anim.preset.apply", &json!({"ids": [b], "name": "Hop"})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn built_ins_pop_wipe_type_and_count() {
        let (mut s, dir) = session();
        let r = s.execute("shape.rectangle", &json!({"x": 20, "y": 20, "width": 100, "height": 40})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.preset.apply", &json!({"ids": [r], "name": "popIn", "t": 1})).unwrap();
        let v = |s: &mut Session, id: u64, prop: &str, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": prop, "t": t})).unwrap();
        assert_eq!(v(&mut s, r, "scale", 1.0), json!(0.0));
        assert!(v(&mut s, r, "scale", 1.3).as_f64().unwrap() > 1.0, "past full size");
        s.execute("anim.preset.apply", &json!({"ids": [r], "name": "wipeOn"})).unwrap();
        assert!(s.doc().unwrap().doc.node(splinx_doc::NodeId(r)).unwrap().mask.is_some(), "a mask to wipe with");
        assert!(s.execute("anim.preset.apply", &json!({"ids": [r], "name": "wipeOn"})).is_err(), "it has one already");
        assert!(s.execute("anim.preset.apply", &json!({"ids": [r], "name": "typewriter"})).is_err(), "text only");
        let txt = s.execute("text.create", &json!({"x": 20, "y": 150, "text": "Revenue 42.5 %", "size": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.preset.apply", &json!({"ids": [txt], "name": "countUp"})).unwrap();
        assert_eq!(v(&mut s, txt, "text", 0.0), json!("Revenue 0.0 %"));
        assert_eq!(v(&mut s, txt, "text", 5.0), json!("Revenue 42.5 %"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbers_are_found_in_text() {
        assert_eq!(super::split_number("Revenue 42.5 %"), Some(("Revenue ".into(), 42.5, " %".into(), 1)));
        assert_eq!(super::split_number("1200 users"), Some((String::new(), 1200.0, " users".into(), 0)));
        assert_eq!(super::split_number("none"), None);
    }
}
