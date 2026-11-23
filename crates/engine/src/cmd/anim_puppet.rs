//! Live puppet pins (`anim.puppet`): pins on an outline that bend it as rigidly as possible, the drawn outline kept.
//!
//! The pins are a live effect on the object ([`puppet::ID`]): each sits at a point of the object's box (fractions)
//! and is moved by `dx`, `dy` points, keyable as `effect:distort.puppet:/pins/<i>/dx` and `/dy`. This command speaks
//! page points: it places pins where they are given (or automatic ones at the centre and the end of each limb), moves
//! one so it lands on a point (keyed at `t`, or as its rest offset), adds and removes pins and reads where they are.
//! One undo step.

use serde_json::{Map, Value, json};
use splinx_doc::animation::{AnimValue, Animation, Prop};
use splinx_doc::orient::OrientedBox;
use splinx_doc::{Document, NodeId};
use splinx_geom::Point;
use splinx_render::effects::puppet;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "anim.puppet",
        "Puppet Pins",
        ["Object"],
        None,
        "{ids?: [id] (the selection), pins?: [[x, y]] page points | \"auto\" (place these pins, replacing any; the first call without pins places automatic ones at the centre and the end of each limb), add?: [x, y] (one more pin), pin?: index with to: [x, y] (move that pin so it lands there: keyed at t when t is given, else its rest offset), t?: s (also the time the points are read at), ease?: of that key, removePin?: index, resolution?: mesh cells across (20, 6–60), expand?: pt (3), remove?: true} live puppet pins: an Effect › Motion › Puppet Pins live effect bends the outline as rigidly as possible so each pin lands where it is moved; the drawn outline stays as it is. Each pin's dx and dy are keyable (effect:distort.puppet:/pins/0/dx) (one undo step) → {puppets: [{id, pins: [{x, y (where it sits), at: [x, y] (where it is now), keyed}]}]}",
        has_doc,
        puppet_cmd
    )]
}

const KEYS: [&str; 11] = ["ids", "pins", "add", "pin", "to", "t", "removePin", "resolution", "expand", "remove", "ease"];
const C: &str = "anim.puppet";

/// The track of pin `i`'s `dx` or `dy`.
fn pin_prop(i: usize, axis: &str) -> Prop {
    Prop::Effect { effect: puppet::ID.into(), param: format!("/pins/{i}/{axis}") }
}

/// The pin index of a puppet track (`/pins/<i>/dx|dy`).
fn pin_of(prop: &Prop) -> Option<(usize, &str)> {
    let Prop::Effect { effect, param } = prop else { return None };
    if effect != puppet::ID {
        return None;
    }
    let mut parts = param.strip_prefix("/pins/")?.split('/');
    let i = parts.next()?.parse().ok()?;
    let axis = parts.next()?;
    Some((i, axis))
}

fn point(p: &Value, key: &str) -> Result<Option<Point>> {
    match p.get(key) {
        None => Ok(None),
        Some(v) => {
            let a = v.as_array().filter(|a| a.len() == 2).and_then(|a| Some(Point::new(a[0].as_f64()?, a[1].as_f64()?)));
            a.filter(|q| q.x.is_finite() && q.y.is_finite()).map(Some).ok_or_else(|| bad(C, format!("{key}: a page point [x, y]")))
        }
    }
}

fn index(p: &Value, key: &str) -> Result<Option<usize>> {
    match p.get(key) {
        None => Ok(None),
        Some(v) => v.as_u64().map(|i| Some(i as usize)).ok_or_else(|| bad(C, format!("{key}: a pin index (0, 1, …)"))),
    }
}

/// `id` as it is at `t` (the rest pose without a time or animation).
fn posed(doc: &Document, id: NodeId, t: Option<f64>) -> Option<splinx_doc::Node> {
    match (t, doc.animation.as_deref()) {
        (Some(t), Some(a)) => a.frame(doc, t).node(id).cloned(),
        _ => doc.node(id).cloned(),
    }
}

/// A pin at page point `q` in the object's own box `f`, moved by `d` (page points).
fn pin_at(q: Point, f: &OrientedBox, d: splinx_geom::Vec2) -> Value {
    let (x, y) = puppet::fractions(f, q);
    let o = puppet::offset(f, d);
    json!({"x": x, "y": y, "dx": o.x, "dy": o.y})
}

fn puppet_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(k) = p.as_object().and_then(|o| o.keys().find(|k| !KEYS.contains(&k.as_str()))) {
        return Err(bad(C, format!("unknown parameter {k} ({})", KEYS.join(", "))));
    }
    let ids = super::animation::targets(s, C, p)?;
    let t = match p.get("t") {
        None => None,
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(C, "t: a time in seconds (≥ 0)"))?),
    };
    let ease = match p.get("ease").and_then(Value::as_str) {
        None => None,
        Some(e) => Some(splinx_doc::animation::Ease::parse(e).ok_or_else(|| bad(C, format!("ease `{e}`: linear, smooth, in, out, hold, …")))?),
    };
    let remove = p.get("remove").and_then(Value::as_bool) == Some(true);
    let auto = p.get("pins").and_then(Value::as_str) == Some("auto");
    let given: Option<Vec<Point>> = match p.get("pins") {
        None => None,
        Some(Value::String(s)) if s == "auto" => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|v| v.as_array().filter(|a| a.len() == 2).and_then(|a| Some(Point::new(a[0].as_f64()?, a[1].as_f64()?))))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad(C, "pins: page points [[x, y], …] or \"auto\""))?,
        ),
        Some(_) => return Err(bad(C, "pins: page points [[x, y], …] or \"auto\"")),
    };
    let add = point(p, "add")?;
    let pin = index(p, "pin")?;
    let to = point(p, "to")?;
    let remove_pin = index(p, "removePin")?;
    if pin.is_some() != to.is_some() {
        return Err(bad(C, "pin and to go together: the pin's index and the page point it moves to"));
    }
    let mut settings = Map::new();
    for (k, lo, hi) in [("resolution", 6.0, 60.0), ("expand", 0.0, 1e4)] {
        if let Some(v) = p.get(k) {
            let x = v.as_f64().filter(|x| (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("{k}: {lo}–{hi}")))?;
            settings.insert(k.into(), json!(x));
        }
    }
    let changes = remove || auto || given.is_some() || add.is_some() || pin.is_some() || remove_pin.is_some() || !settings.is_empty();
    // what each object needs, worked out on the document as it is
    let mut plans = vec![];
    {
        let st = s.doc()?;
        let doc = &st.doc;
        for id in &ids {
            let n = doc.node(*id).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
            if !matches!(n.kind, splinx_doc::NodeKind::Path { .. } | splinx_doc::NodeKind::Compound { .. }) {
                return Err(bad(C, format!("object {} is not a path or compound path: puppet pins bend outlines", id.0)));
            }
            let has = n.appearance.effects.iter().any(|e| e.visible && e.id == puppet::ID);
            let fx = n.appearance.effects.iter().rev().find(|e| e.id == puppet::ID).map(|e| e.params.clone());
            let params = splinx_render::effects::merged_params(puppet::ID, &{
                let mut m = fx.clone().unwrap_or(json!({}));
                if let Value::Object(o) = &mut m {
                    o.extend(settings.clone());
                }
                m
            });
            let shown = posed(doc, *id, t).ok_or_else(|| bad(C, format!("no object {}", id.0)))?;
            let b = puppet::frame_of(&shown).ok_or_else(|| bad(C, format!("object {} has no outline", id.0)))?;
            let mut pins: Vec<Value> = params.get("pins").and_then(Value::as_array).cloned().unwrap_or_default();
            let mut place = given.clone();
            if auto || (place.is_none() && !has && !remove) {
                let rest = doc.node(*id).cloned().unwrap_or_else(|| shown.clone());
                let rb = puppet::frame_of(&rest).unwrap_or(b);
                let pts = puppet::auto_pins(&rest, &params);
                // the same places on the object as it is shown at t
                place = Some(
                    pts.into_iter()
                        .map(|q| {
                            let (x, y) = puppet::fractions(&rb, q);
                            puppet::PuppetPin { x, y, dx: 0.0, dy: 0.0 }.rest_on(&b)
                        })
                        .collect(),
                );
            }
            let replaced = place.is_some();
            if let Some(pts) = &place {
                if let Some(q) = pts.iter().find(|q| !puppet::on_mesh(&shown, &params, **q)) {
                    return Err(bad(C, format!("pin at {:.1}, {:.1} is off object {} (pins go on the artwork)", q.x, q.y, id.0)));
                }
                pins = pts.iter().map(|q| pin_at(*q, &b, splinx_geom::Vec2::ZERO)).collect();
            }
            if let Some(q) = add {
                // on art the pins already bend: the pin goes on the art's own spot that shows at q, moved to q
                // (the pins as they are at t, unless this call places new ones)
                let now = shown.appearance.effects.iter().rev().find(|e| e.visible && e.id == puppet::ID).and_then(|e| e.params.get("pins").cloned());
                let mut current = params.clone();
                current["pins"] = match now {
                    Some(v) if place.is_none() => v,
                    _ => Value::Array(pins.clone()),
                };
                let on = puppet::unbent(&shown, &current, q)
                    .ok_or_else(|| bad(C, format!("pin at {:.1}, {:.1} is off object {} (pins go on the artwork)", q.x, q.y, id.0)))?;
                pins.push(pin_at(on, &b, q - on));
            }
            let keyed = |i: usize| {
                doc.animation.as_deref().is_some_and(|a| {
                    ["dx", "dy"].iter().any(|ax| a.track(*id, &pin_prop(i, ax)).is_some_and(|tr| !tr.keys.is_empty() || tr.expr.is_some()))
                })
            };
            let mut key = None;
            if let (Some(i), Some(q)) = (pin, to) {
                let cur = puppet::pins(&json!({"pins": pins}));
                let pp = cur.get(i).ok_or_else(|| bad(C, format!("object {} has no pin {i} ({} pins)", id.0, cur.len())))?;
                let o = puppet::offset(&b, q - pp.rest_on(&b));
                let (dx, dy) = (o.x, o.y);
                match t {
                    Some(t) => key = Some((i, t, dx, dy)),
                    None if keyed(i) && !replaced => {
                        return Err(bad(C, format!("pin {i} of object {} is keyed: give t to key where it is then", id.0)));
                    }
                    None => {
                        pins[i]["dx"] = json!(dx);
                        pins[i]["dy"] = json!(dy);
                    }
                }
            }
            if let Some(i) = remove_pin {
                if i >= pins.len() {
                    return Err(bad(C, format!("object {} has no pin {i} ({} pins)", id.0, pins.len())));
                }
                pins.remove(i);
            }
            plans.push((*id, pins, replaced, key));
        }
    }
    if changes || plans.iter().any(|pl| pl.2) {
        let settings = settings.clone();
        s.edit("Puppet Pins", |d, _| {
            for (id, pins, replaced, key) in &plans {
                let Some(n) = d.node_mut(*id) else { continue };
                let fx = &mut n.appearance.effects;
                if remove {
                    fx.retain(|e| e.id != puppet::ID);
                } else {
                    let i = match fx.iter().rposition(|e| e.id == puppet::ID) {
                        Some(i) => i,
                        None => {
                            fx.push(
                                splinx_render::effects::new_effect(puppet::ID, &json!({})).ok_or_else(|| bad(C, "the puppet effect is missing"))?,
                            );
                            fx.len() - 1
                        }
                    };
                    if let Value::Object(m) = &mut fx[i].params {
                        m.extend(settings.clone());
                        m.insert("pins".into(), Value::Array(pins.clone()));
                    }
                    fx[i].visible = true;
                }
                if let Some(a) = d.animation.as_deref_mut()
                    && (remove || *replaced)
                {
                    a.tracks.retain(|tr| !(tr.node == *id && pin_of(&tr.prop).is_some()));
                }
                if let (Some(r), Some(a)) = (remove_pin, d.animation.as_deref_mut()) {
                    a.tracks.retain(|tr| !(tr.node == *id && pin_of(&tr.prop).is_some_and(|(i, _)| i == r)));
                    for tr in a.tracks.iter_mut().filter(|tr| tr.node == *id) {
                        if let Some((i, axis)) = pin_of(&tr.prop).map(|(i, ax)| (i, ax.to_string()))
                            && i > r
                        {
                            tr.prop = pin_prop(i - 1, &axis);
                        }
                    }
                }
                if let Some((i, t, dx, dy)) = key {
                    let a = d.animation.get_or_insert_with(|| Box::new(Animation::default()));
                    a.track_mut(*id, &pin_prop(*i, "dx")).set(*t, AnimValue::Number(*dx), ease);
                    a.track_mut(*id, &pin_prop(*i, "dy")).set(*t, AnimValue::Number(*dy), ease);
                }
            }
            Ok(())
        })?;
    }
    // where the pins are now
    let st = s.doc()?;
    let mut out = vec![];
    for id in &ids {
        let Some(shown) = posed(&st.doc, *id, t) else { continue };
        let Some(e) = shown.appearance.effects.iter().rev().find(|e| e.visible && e.id == puppet::ID) else { continue };
        let Some(b) = st.doc.node(*id).and_then(|_| puppet::frame_of(&shown)) else { continue };
        let anim = st.doc.animation.as_deref();
        let pins: Vec<Value> = puppet::pins(&e.params)
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let (r, at) = (q.rest_on(&b), q.at_on(&b));
                let keyed = anim.is_some_and(|a| ["dx", "dy"].iter().any(|ax| a.track(*id, &pin_prop(i, ax)).is_some()));
                json!({"x": round(r.x), "y": round(r.y), "at": [round(at.x), round(at.y)], "keyed": keyed})
            })
            .collect();
        out.push(json!({"id": id.0, "pins": pins}));
    }
    Ok(json!({"puppets": out}))
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;
    use splinx_doc::NodeId;

    /// The outline's anchors as the frame at `t` draws them.
    fn drawn(s: &Session, id: u64, t: f64) -> Vec<kurbo::Point> {
        let doc = s.doc().unwrap().doc.clone();
        let f = match doc.animation.as_deref() {
            Some(a) => a.frame(&doc, t),
            None => (*doc).clone(),
        };
        let n = f.node(NodeId(id)).unwrap();
        let splinx_doc::NodeKind::Path { path, .. } = &n.kind else { panic!("a path") };
        let b = splinx_render::effects::puppet::box_of(n).unwrap();
        let out = splinx_render::effects::apply_geometry_with(&n.appearance.effects, path, b, &splinx_render::effects::GeomContext::of(n));
        out.subpaths.into_iter().flat_map(|sp| sp.anchors.into_iter().map(|a| a.p)).collect()
    }

    /// Two pins on a bar: keying the right one up bends the bar's right end up at that time while the left end
    /// stays; the rest outline is untouched, and the frame before the keys is the drawn bar.
    #[test]
    fn a_keyed_pin_bends_the_bar_live() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 50, "y": 90, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        assert!(s.execute("anim.puppet", &json!({"ids": [id], "pinz": []})).is_err(), "unknown parameter");
        assert!(s.execute("anim.puppet", &json!({"ids": [id], "pins": [[10, 10]]})).is_err(), "off the art");
        let r = s.execute("anim.puppet", &json!({"ids": [id], "pins": [[60, 100], [200, 100], [340, 100]]})).unwrap();
        assert_eq!(r["puppets"][0]["pins"].as_array().unwrap().len(), 3);
        assert_eq!(r["puppets"][0]["pins"][2]["at"], json!([340.0, 100.0]));
        let rest = drawn(&s, id, 0.0);
        s.execute("anim.puppet", &json!({"ids": [id], "pin": 2, "to": [340, 100], "t": 0})).unwrap();
        let r = s.execute("anim.puppet", &json!({"ids": [id], "pin": 2, "to": [330, 40], "t": 1})).unwrap();
        assert!(r["puppets"][0]["pins"][2]["keyed"].as_bool().unwrap());
        let bent = drawn(&s, id, 1.0);
        let max_x = bent.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let right_top = bent.iter().filter(|p| p.x > max_x - 15.0).map(|p| p.y).fold(f64::MAX, f64::min);
        let left = bent.iter().filter(|p| p.x < 80.0).map(|p| p.y).fold(f64::MAX, f64::min);
        assert!((right_top - 30.0).abs() < 12.0, "the right end goes up ({right_top})");
        assert!((left - 90.0).abs() < 4.0, "the left end stays ({left})");
        let start = drawn(&s, id, 0.0);
        let far = rest.iter().zip(&start).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
        assert!(far < 1e-6, "at 0 s the drawn bar ({far})");
        // the document keeps the rectangle
        let doc = s.doc().unwrap().doc.clone();
        let splinx_doc::NodeKind::Path { path, .. } = &doc.node(NodeId(id)).unwrap().kind else { panic!() };
        assert_eq!(path.subpaths[0].anchors.len(), 4);
        // without t a keyed pin is refused; read at 1 s says where it is
        assert!(s.execute("anim.puppet", &json!({"ids": [id], "pin": 2, "to": [300, 60]})).is_err());
        let r = s.execute("anim.puppet", &json!({"ids": [id], "t": 1})).unwrap();
        let at = &r["puppets"][0]["pins"][2]["at"];
        assert!((at[0].as_f64().unwrap() - 330.0).abs() < 1e-6 && (at[1].as_f64().unwrap() - 40.0).abs() < 1e-6, "{at}");
        // removing the middle pin renumbers the keyed one
        s.execute("anim.puppet", &json!({"ids": [id], "removePin": 1})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let props: Vec<String> = doc.animation.as_deref().unwrap().tracks.iter().map(|tr| tr.prop.name()).collect();
        assert!(props.contains(&"effect:distort.puppet:/pins/1/dx".to_string()), "{props:?}");
        s.execute("anim.puppet", &json!({"ids": [id], "remove": true})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        assert!(doc.node(NodeId(id)).unwrap().appearance.effects.is_empty());
        assert!(doc.animation.as_deref().unwrap().tracks.is_empty());
    }

    /// Without pins the first call places automatic ones (the centre and the ends of a long bar).
    #[test]
    fn automatic_pins_sit_on_the_art() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 50, "y": 90, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("anim.puppet", &json!({"ids": [id]})).unwrap();
        let pins = r["puppets"][0]["pins"].as_array().unwrap_or_else(|| panic!("{r}"));
        assert!(pins.len() >= 3, "{pins:?}");
        assert!(pins.iter().all(|q| (40.0..=360.0).contains(&q["x"].as_f64().unwrap())));
    }

    /// Pins follow the object's own transform: a bar turned a quarter turn bends exactly as the upright bar does,
    /// turned; its pins read where they are on the turned bar; a pin added on bent art lands where it is clicked.
    #[test]
    fn pins_turn_with_the_object() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 50, "y": 190, "width": 300, "height": 20})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.puppet", &json!({"ids": [id], "pins": [[60, 200], [340, 200]]})).unwrap();
        s.execute("anim.puppet", &json!({"ids": [id], "pin": 1, "to": [340, 200], "t": 0})).unwrap();
        s.execute("anim.puppet", &json!({"ids": [id], "pin": 1, "to": [330, 140], "t": 1})).unwrap();
        let upright = drawn(&s, id, 1.0);
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "rotation", "t": 0, "value": 90})).unwrap();
        let turned = drawn(&s, id, 1.0);
        // a positive angle turns counter-clockwise on the page (y down), about the bar's centre
        let quarter = kurbo::Affine::translate((200.0, 200.0))
            * kurbo::Affine::rotate(-std::f64::consts::FRAC_PI_2)
            * kurbo::Affine::translate((-200.0, -200.0));
        assert_eq!(upright.len(), turned.len());
        let far = upright.iter().zip(&turned).map(|(a, b)| (quarter * *a).distance(*b)).fold(0.0, f64::max);
        assert!(far < 1e-3, "the turned bar bends as the upright one, turned ({far})");
        let r = s.execute("anim.puppet", &json!({"ids": [id], "t": 1})).unwrap();
        let at = &r["puppets"][0]["pins"][1]["at"];
        let want = quarter * kurbo::Point::new(330.0, 140.0);
        assert!((at[0].as_f64().unwrap() - want.x).abs() < 1e-3 && (at[1].as_f64().unwrap() - want.y).abs() < 1e-3, "{at} vs {want:?}");
        // moving a pin on the turned bar lands it where it is asked to
        let r = s.execute("anim.puppet", &json!({"ids": [id], "pin": 1, "to": [150, 60], "t": 1})).unwrap();
        assert_eq!(r["puppets"][0]["pins"][1]["at"], json!([150.0, 60.0]), "{r}");
        // a pin added on the bent bar sits where it was clicked, and the bend barely changes there
        let q = kurbo::Point::new(152.0, 61.0);
        let r = s.execute("anim.puppet", &json!({"ids": [id], "add": [q.x, q.y], "t": 1})).unwrap();
        let added = &r["puppets"][0]["pins"][2]["at"];
        assert!((added[0].as_f64().unwrap() - q.x).abs() < 1e-3 && (added[1].as_f64().unwrap() - q.y).abs() < 1e-3, "{added}");
        assert!(s.execute("anim.puppet", &json!({"ids": [id], "add": [5, 5], "t": 1})).is_err(), "off the art");
    }
}
