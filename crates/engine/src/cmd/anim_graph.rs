//! Shaping motion like a graph editor: Easy Ease (`anim.easyEase`) and roving keys (`anim.rove`).
//!
//! **Easy Ease** gives the stretches next to a key a cubic Bézier that leaves (or arrives) at zero speed: the
//! handle on that side lies flat (`y = 0` leaving, `y = 1` arriving) a share `influence` of the stretch's time
//! long (a third by default), the other handle kept as it was.
//!
//! **Roving** re-times the keys between a journey's first and last so the object moves through them at one
//! constant speed: each key's time is the share of the path's length travelled when it is reached, and every
//! stretch becomes linear. For position the length is the distance in the plane (x and y together); for any other
//! number, how far the value changes.

use serde_json::{Value, json};
use splinx_doc::NodeId;
use splinx_doc::animation::{AnimValue, Animation, Ease, Prop};

use super::animation::targets;
use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.easyEase",
            "Easy Ease",
            [],
            None,
            "{ids?: [id] (the selection), prop?: name (every number property), t?: s (every key), in?: true, out?: true, influence?: % of each stretch's time (33.3)} the motion leaves and arrives at the keys at zero speed: the cubic Bézier handles next to each key lie flat → {changed}",
            has_doc,
            easy_ease
        ),
        cmd!(
            "anim.rove",
            "Rove Across Time",
            [],
            None,
            "{ids?: [id] (the selection), prop?: \"position\" (x and y together, the default) | a number property} re-time the keys between the first and the last so the object moves through them at one constant speed (times by distance travelled, along the curve of its motion path), every stretch linear → {retimed}",
            has_doc,
            rove
        ),
    ]
}

/// A key's ease as Bézier handles `[x1, y1, x2, y2]` (a hold has none).
pub fn handles(e: Ease) -> Option<[f64; 4]> {
    Some(match e {
        Ease::Linear => [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0],
        Ease::Smooth => [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0],
        Ease::In => [1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0],
        Ease::Out => [1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0],
        Ease::Bezier(h) => h,
        Ease::Hold
        | Ease::Back(_)
        | Ease::Elastic { .. }
        | Ease::Bounce
        | Ease::ExpoIn
        | Ease::ExpoOut
        | Ease::ExpoInOut
        | Ease::Spring { .. } => return None,
    })
}

/// The ease the handles `h` describe, as its preset when they are one.
pub fn ease_of_handles(h: [f64; 4]) -> Ease {
    let close = |a: [f64; 4]| a.iter().zip(&h).all(|(p, q)| (p - q).abs() < 1e-9);
    [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out].into_iter().find(|e| handles(*e).is_some_and(close)).unwrap_or(Ease::Bezier(h))
}

fn number_props(a: &Animation, id: NodeId, only: Option<&Prop>) -> Vec<Prop> {
    a.tracks
        .iter()
        .filter(|tr| tr.node == id && only.is_none_or(|p| tr.prop == *p) && tr.keys.iter().all(|k| matches!(k.value, AnimValue::Number(_))))
        .map(|tr| tr.prop.clone())
        .collect()
}

fn easy_ease(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.easyEase";
    let ids = targets(s, C, p)?;
    let prop = match p.get("prop").and_then(Value::as_str) {
        Some(name) => Some(Prop::parse(name).ok_or_else(|| bad(C, format!("prop `{name}`")))?),
        None => None,
    };
    let at = p.get("t").and_then(Value::as_f64);
    let (ease_in, ease_out) = (p.get("in").and_then(Value::as_bool).unwrap_or(true), p.get("out").and_then(Value::as_bool).unwrap_or(true));
    let influence = p.get("influence").and_then(Value::as_f64).unwrap_or(100.0 / 3.0);
    if !(0.1..=100.0).contains(&influence) {
        return Err(bad(C, "influence: 0.1–100 (% of a stretch's time)"));
    }
    let f = influence / 100.0;
    // x or y of a motion path: both, so they keep moving together
    let together = prop.as_ref().and_then(|p| super::animation::path_partner(s, &ids, p));
    let n = s.edit("Easy Ease", |d, _| {
        let Some(a) = d.animation.as_deref_mut() else { return Ok(0) };
        let mut changed = 0;
        for id in &ids {
            let mut props = number_props(a, *id, prop.as_ref());
            // the partner's changes follow and aren't counted
            let counted = props.len();
            if let Some((with, other)) = &together
                && with.contains(id)
            {
                props.push(other.clone());
            }
            for (j, pr) in props.into_iter().enumerate() {
                let tr = a.track_mut(*id, &pr);
                let last = tr.keys.len().saturating_sub(1);
                for k in 0..tr.keys.len() {
                    if at.is_some_and(|t| (tr.keys[k].t - t).abs() > 1e-6) {
                        continue;
                    }
                    // leaving key k: its own stretch's first handle lies flat
                    if ease_out
                        && k < last
                        && let Some(h) = handles(tr.keys[k].ease)
                    {
                        tr.keys[k].ease = ease_of_handles([f, 0.0, h[2], h[3]]);
                        changed += usize::from(j < counted);
                    }
                    // arriving at key k: the stretch before ends flat
                    if ease_in
                        && k > 0
                        && let Some(h) = handles(tr.keys[k - 1].ease)
                    {
                        tr.keys[k - 1].ease = ease_of_handles([h[0], h[1], 1.0 - f, 1.0]);
                        changed += usize::from(j < counted);
                    }
                }
            }
        }
        Ok(changed)
    })?;
    Ok(json!({"changed": n}))
}

fn rove(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.rove";
    let ids = targets(s, C, p)?;
    let props: Vec<Prop> = match p.get("prop").and_then(Value::as_str) {
        None | Some("position") => vec![Prop::X, Prop::Y],
        Some(name) => vec![Prop::parse(name).ok_or_else(|| bad(C, format!("prop `{name}`")))?],
    };
    let n = s.edit("Rove Across Time", |d, _| {
        let Some(a) = d.animation.as_deref_mut() else { return Ok(0) };
        let mut retimed = 0;
        for id in &ids {
            // along a motion path: by the length of its curves, the handles kept
            if props.len() == 2
                && let Some(n) = super::anim_paths::rove_along_path(a, *id)
            {
                retimed += n;
                continue;
            }
            // the journey's key times: every key of the properties, in order
            let mut times: Vec<f64> = props.iter().filter_map(|pr| a.track(*id, pr)).flat_map(|tr| tr.keys.iter().map(|k| k.t)).collect();
            times.sort_by(f64::total_cmp);
            times.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
            if times.len() < 3 {
                continue;
            }
            // where it is at each of them, and how far along the journey
            let at = |pr: &Prop, t: f64| a.track(*id, pr).and_then(|tr| tr.at(t)).and_then(|v| v.number()).unwrap_or(pr.rest());
            let points: Vec<Vec<f64>> = times.iter().map(|t| props.iter().map(|pr| at(pr, *t)).collect()).collect();
            let mut acc = vec![0.0];
            for w in points.windows(2) {
                let d: f64 = w[0].iter().zip(&w[1]).map(|(p, q)| (q - p) * (q - p)).sum::<f64>().sqrt();
                acc.push(acc.last().copied().unwrap_or(0.0) + d);
            }
            let total = *acc.last().unwrap_or(&0.0);
            if total < 1e-9 {
                continue;
            }
            let (t0, t1) = (times[0], times[times.len() - 1]);
            let new_times: Vec<f64> = acc.iter().map(|s| t0 + (t1 - t0) * s / total).collect();
            for (k, pr) in props.iter().enumerate() {
                if a.track(*id, pr).is_none() {
                    continue;
                }
                let tr = a.track_mut(*id, pr);
                tr.keys.clear();
                for (i, t) in new_times.iter().enumerate() {
                    tr.set(*t, AnimValue::Number(points[i][k]), Some(Ease::Linear));
                }
            }
            retimed += times.len() - 2;
        }
        Ok(retimed)
    })?;
    Ok(json!({"retimed": n}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn moving(s: &mut Session) -> u64 {
        s.execute("file.new", &json!({"width": 300, "height": 200})).unwrap();
        let id = s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap()["id"].as_u64().unwrap();
        for (t, x, y) in [(0.0, 0.0, 0.0), (1.0, 30.0, 40.0), (2.0, 60.0, 40.0), (3.0, 60.0, 100.0)] {
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "x", "t": t, "value": x, "ease": "linear"})).unwrap();
            s.execute("anim.setKey", &json!({"ids": [id], "prop": "y", "t": t, "value": y, "ease": "linear"})).unwrap();
        }
        id
    }

    #[test]
    fn easy_ease_lays_the_handles_flat_beside_the_key() {
        let mut s = Session::new();
        let id = moving(&mut s);
        let r = s.execute("anim.easyEase", &json!({"ids": [id], "prop": "x", "t": 1})).unwrap();
        assert_eq!(r["changed"], 2, "the stretch before and the stretch after");
        let l = s.execute("anim.list", &json!({"ids": [id]})).unwrap();
        let x = l["tracks"].as_array().unwrap().iter().find(|t| t["prop"] == "x").unwrap();
        let h = |e: &serde_json::Value| -> Vec<f64> {
            e.as_str().unwrap().trim_start_matches("cubic-bezier(").trim_end_matches(')').split(',').map(|v| v.trim().parse().unwrap()).collect()
        };
        let close = |a: Vec<f64>, b: [f64; 4]| a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-9);
        assert!(close(h(&x["keys"][0]["ease"]), [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]), "arriving flat: {x}");
        assert!(close(h(&x["keys"][1]["ease"]), [1.0 / 3.0, 0.0, 2.0 / 3.0, 2.0 / 3.0]), "leaving flat: {x}");
        // speed zero at the key: the value barely moves right after it
        let v = |t: f64, s: &mut Session| s.execute("anim.valueAt", &json!({"id": id, "prop": "x", "t": t})).unwrap().as_f64().unwrap();
        assert!(v(1.01, &mut s) - v(1.0, &mut s) < 0.01, "flat at the key");
        // every key, both sides: a lone stretch becomes the smooth preset
        s.execute("anim.easyEase", &json!({"ids": [id], "prop": "y"})).unwrap();
        let l = s.execute("anim.list", &json!({"ids": [id]})).unwrap();
        let y = l["tracks"].as_array().unwrap().iter().find(|t| t["prop"] == "y").unwrap();
        assert!(y["keys"].as_array().unwrap()[..3].iter().all(|k| k["ease"] == "smooth"), "{y}");
    }

    #[test]
    fn roving_keys_move_at_one_speed() {
        let mut s = Session::new();
        let id = moving(&mut s);
        // straight pieces (corner keys): stretches of 50, 30 and 60 pt in a second each; roving, 140 pt in 3 s at one speed
        s.execute("anim.motionPath", &json!({"ids": [id], "mode": "corner"})).unwrap();
        assert_eq!(s.execute("anim.rove", &json!({"ids": [id]})).unwrap(), json!({"retimed": 2}));
        let l = s.execute("anim.list", &json!({"ids": [id]})).unwrap();
        let x = l["tracks"].as_array().unwrap().iter().find(|t| t["prop"] == "x").unwrap();
        let times: Vec<f64> = x["keys"].as_array().unwrap().iter().map(|k| k["t"].as_f64().unwrap()).collect();
        let want = [0.0, 3.0 * 50.0 / 140.0, 3.0 * 80.0 / 140.0, 3.0];
        assert!(times.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{times:?}");
        // equal distance in equal time
        let pos = |t: f64, s: &mut Session| {
            let c = s.execute("anim.boundsAt", &json!({"id": id, "t": t})).unwrap()["center"].clone();
            (c[0].as_f64().unwrap(), c[1].as_f64().unwrap())
        };
        let step = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
        let (p0, p1, p2) = (pos(0.3, &mut s), pos(0.6, &mut s), pos(2.4, &mut s));
        let p3 = pos(2.7, &mut s);
        assert!((step(p0, p1) - step(p2, p3)).abs() < 1e-6, "{} vs {}", step(p0, p1), step(p2, p3));
    }
}
