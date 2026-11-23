//! Motion that follows the sound (`anim.audioEnvelope`, `anim.audioToKeys`): the document's sound measured into
//! levels over time, read by `amp()` in expressions or written as keys.
//!
//! The levels are the RMS of each 20 ms of a track relative to its loudest 20 ms (0 to 1), kept with the animation
//! so expressions read them at any frame without touching the audio. The engine measures what it can mix on its
//! own: the document's sound effects (`sound`, which is also `all` then), or a sound file. In the app the whole
//! mix is measured: `voice`, `sound`, `music` and `all`, as heard.

use serde_json::{Value, json};
use splinx_doc::animation::{Prop, SoundLevels};

use super::*;

/// Levels per second.
pub const LEVEL_RATE: f64 = 50.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "anim.audioEnvelope",
            "Read Sound Levels",
            [],
            None,
            "{file?: a sound file to measure, name?: the track name amp() reads it by (the file's name without extension), levels?: [{track, rate, levels, peakDb}] (already measured: the app passes its whole mix)} measure how loud the document's sound is over time and keep it with the animation for amp(\"track\") in expressions: without a file, the document's sound effects as `sound` and `all` (in the app: `voice`, `sound`, `music` and `all`, as heard); run again after the sound changes (one undo step) → {tracks: [{track, seconds, peakDb}]}",
            has_doc,
            envelope
        ),
        cmd!(
            "anim.audioToKeys",
            "Sound to Keyframes",
            [],
            None,
            "{ids?: [id] (the selection), prop: a number property (scale, opacity, y, effect:…), track?: all|voice|sound|music|a measured file's name (all), min?: the value when silent (the property's value as drawn: 0 offset, scale 1, opacity 100), max?: the value at the loudest (min + 1 for scale, + 100 for opacity, + 50 otherwise), smooth?: s averaged before each frame (0.1), from?, to?: s (the timeline), tolerance?} write the sound's level as keys: min + (max − min) × amp at every frame, reduced to as few linear keys as stay within the tolerance (anim.bake); measures the sound first when its levels aren't kept yet → {tracks: [{id, prop, samples, keys, maxError}]}",
            has_doc,
            to_keys
        ),
    ]
}

/// The levels of `audio` (mixed to mono) as track `name`.
pub fn measure(name: &str, audio: &splinx_audio::Audio) -> SoundLevels {
    let n = audio.channels.first().map_or(0, Vec::len);
    let k = audio.channels.len().max(1) as f32;
    let mono: Vec<f32> = (0..n).map(|i| audio.channels.iter().map(|c| c[i]).sum::<f32>() / k).collect();
    SoundLevels::measure(name, &mono, audio.rate, LEVEL_RATE)
}

/// Keep `levels` with the document's animation, replacing those of the same tracks (one undo step).
fn keep(s: &mut Session, levels: Vec<SoundLevels>) -> Result<Value> {
    let report: Vec<Value> = levels
        .iter()
        .map(|l| json!({"track": l.track, "seconds": l.levels.len() as f64 / l.rate, "peakDb": (l.peak_db * 10.0).round() / 10.0}))
        .collect();
    s.edit("Read Sound Levels", |d, _| {
        let a = d.animation.get_or_insert_with(Default::default);
        for l in levels {
            a.levels.retain(|x| x.track != l.track);
            a.levels.push(l);
        }
        Ok(())
    })?;
    Ok(json!({"tracks": report}))
}

fn envelope(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.audioEnvelope";
    if let Some(given) = p.get("levels").filter(|v| !v.is_null()) {
        let levels: Vec<SoundLevels> = serde_json::from_value(given.clone()).map_err(|e| bad(C, format!("levels: {e}")))?;
        return keep(s, levels);
    }
    if let Some(file) = p.get("file").and_then(Value::as_str) {
        let path = std::path::Path::new(file);
        let name = p
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "file".into());
        #[cfg(not(target_arch = "wasm32"))]
        let audio = splinx_audio::decode::decode_file(path, None).map_err(|e| bad(C, e))?;
        #[cfg(target_arch = "wasm32")]
        let audio: splinx_audio::Audio = return Err(bad(C, "sound files are read in the desktop app"));
        return keep(s, vec![measure(&name, &audio)]);
    }
    let doc = s.doc()?.doc.clone();
    let end = doc.animation.as_deref().map_or(5.0, |a| a.duration);
    let mix = super::anim_sound::mixdown(&doc, 0.0, end)
        .map_err(|e| bad(C, e))?
        .ok_or_else(|| bad(C, "the document has no sound effects to measure: add some, or pass file"))?;
    let sound = measure("sound", &mix);
    let all = SoundLevels { track: "all".into(), ..sound.clone() };
    keep(s, vec![sound, all])
}

fn to_keys(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "anim.audioToKeys";
    let ids = super::animation::targets(s, C, p)?;
    let name = p.get("prop").and_then(Value::as_str).ok_or_else(|| bad(C, "prop: the number property to key"))?;
    let prop =
        Prop::parse(name).filter(|pr| !pr.is_color() && !pr.is_shape()).ok_or_else(|| bad(C, format!("prop `{name}` is not a number property")))?;
    let track = p.get("track").and_then(Value::as_str).unwrap_or("all").to_string();
    let has =
        |s: &Session| s.doc().ok().and_then(|st| st.doc.animation.as_deref().map(|a| a.levels.iter().any(|l| l.track == track))).unwrap_or(false);
    // levels handed in (the app's whole mix) are the sound as it is now
    let given = p.get("levels").filter(|l| !l.is_null());
    if given.is_some() || !has(s) {
        let q = given.map_or(json!({}), |l| json!({"levels": l}));
        envelope(s, &q)?;
        if !has(s) {
            return Err(bad(C, format!("no sound levels for track {track}: anim.audioEnvelope measures them")));
        }
    }
    let doc = s.doc()?.doc.clone();
    let a = doc.animation.as_deref().cloned().unwrap_or_default();
    let levels = a.levels.iter().find(|l| l.track == track).cloned().ok_or_else(|| bad(C, "no levels"))?;
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    let (from, to) = (num("from").unwrap_or(0.0).max(0.0), num("to").unwrap_or(a.duration));
    if to <= from {
        return Err(bad(C, "to must be after from"));
    }
    let smooth = num("smooth").unwrap_or(0.1).max(0.0);
    // the property's units as anim.setKey takes them: opacity in percent, scale as a factor
    let (rest, span) = match prop {
        Prop::Opacity => (100.0, 100.0),
        Prop::Scale | Prop::ScaleX | Prop::ScaleY => (1.0, 1.0),
        _ => (0.0, 50.0),
    };
    let lo = num("min").unwrap_or(if prop == Prop::Opacity { 0.0 } else { rest });
    let hi = num("max").unwrap_or(if prop == Prop::Opacity { 100.0 } else { lo + span });
    let n = ((to - from) * a.fps).ceil().max(1.0) as usize;
    let samples: Vec<Value> = (0..=n)
        .map(|k| {
            let t = (from + k as f64 / a.fps).min(to);
            json!([t, lo + (hi - lo) * levels.smoothed(t, smooth)])
        })
        .collect();
    let mut tracks = vec![];
    for id in ids {
        let mut q = json!({"ids": [id.0], "prop": prop.name(), "samples": samples});
        if let Some(tol) = p.get("tolerance") {
            q["tolerance"] = tol.clone();
        }
        let r = s.execute("anim.bake", &q)?;
        tracks.extend(r["tracks"].as_array().cloned().unwrap_or_default());
    }
    Ok(json!({"tracks": tracks}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    /// A chime at 1 s: amp() is silent before it, loud as it rings, and anim.audioToKeys writes that as keys.
    #[test]
    fn expressions_and_keys_follow_the_sound() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 80, "y": 80, "width": 40, "height": 40})).unwrap()["id"].as_u64().unwrap();
        s.execute("anim.settings", &json!({"duration": 3})).unwrap();
        assert!(s.execute("anim.audioEnvelope", &json!({})).is_err(), "no sound yet");
        s.execute("anim.sound", &json!({"sound": "impact", "t": 1.0})).unwrap();
        let r = s.execute("anim.audioEnvelope", &json!({})).unwrap();
        let tracks: Vec<&str> = r["tracks"].as_array().unwrap().iter().map(|t| t["track"].as_str().unwrap()).collect();
        assert_eq!(tracks, ["sound", "all"]);
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "scale", "expr": "1 + amp()"})).unwrap();
        let v = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": "scale", "t": t})).unwrap().as_f64().unwrap();
        assert!((v(&mut s, 0.5) - 1.0).abs() < 1e-9, "silent before the hit");
        assert!(v(&mut s, 1.03) > 1.5, "loud as it hits: {}", v(&mut s, 1.03));
        s.execute("anim.setExpression", &json!({"ids": [id], "prop": "scale", "expr": null})).unwrap();
        let r = s.execute("anim.audioToKeys", &json!({"ids": [id], "prop": "opacity", "smooth": 0})).unwrap();
        let keys = r["tracks"][0]["keys"].as_u64().unwrap();
        assert!((3..60).contains(&keys), "a few keys: {r}");
        let o = |s: &mut Session, t: f64| s.execute("anim.valueAt", &json!({"id": id, "prop": "opacity", "t": t})).unwrap().as_f64().unwrap();
        assert!(o(&mut s, 0.5) < 1.0 && o(&mut s, 1.03) > 50.0);
    }
}
