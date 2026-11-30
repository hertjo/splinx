//! The mix rendered offline, exactly as it plays: stems (voice, music, effects and the mix) for an editor, and the
//! soundtrack of a video export. Rendering runs in the background; nothing waits on the user interface's thread.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_audio::Audio;
use splinx_audio::mix::{Program, Track};

use crate::SplinxApp;

/// The program as it plays now (master gain included), once every sound of the timeline is loaded.
pub fn program(app: &SplinxApp) -> Result<Arc<Program>, String> {
    let a = &app.narration.audio;
    let rate = a.rate();
    for c in &app.narration.asm.clips {
        if let Some(k) = c.key(rate)
            && !matches!(a.loads.get(&k), Some(super::audio::Load::Ready(_)))
        {
            return Err(format!("{} is still loading: try again in a moment", c.label));
        }
    }
    let p = a.program.clone().ok_or("no sound to render: play the timeline once, or add narration")?;
    let mut q = (*p).clone();
    q.master = splinx_audio::amplitude(a.master_db as f32);
    Ok(Arc::new(q))
}

/// Each track rendered on its own (narration, sound, music) over the whole program at the tracks' levels (a muted
/// one silent; solo is for listening only), stereo interleaved.
pub fn stems(p: &Program, gains: [f32; 3]) -> [Vec<f32>; 3] {
    p.stems(0, p.end as usize, gains)
}

/// The tracks' gains from their levels and mutes (solo ignored: it is for listening).
pub fn track_gains(n: &splinx_doc::narration::Narration) -> [f32; 3] {
    let mut g = [1.0f32; 3];
    for (i, tr) in Track::ALL.iter().enumerate() {
        let lvl = n.tracks.get(tr.id()).unwrap_or_default();
        g[i] = if lvl.mute { 0.0 } else { splinx_audio::amplitude(lvl.db as f32) };
    }
    g
}

fn stereo(rate: u32, x: &[f32]) -> Audio {
    let (l, r): (Vec<f32>, Vec<f32>) = x.chunks(2).map(|f| (f[0], f[1])).unzip();
    Audio::stereo(rate, l, r)
}

/// The mix of `stems`, kept under `ceiling` dBTP; returns it and the limiter's deepest gain reduction (dB).
pub fn mix_of(stems: &[Vec<f32>; 3], rate: u32, ceiling: f64) -> (Vec<f32>, f64) {
    let mut m: Vec<f32> = (0..stems[0].len()).map(|i| stems[0][i] + stems[1][i] + stems[2][i]).collect();
    let r = splinx_audio::loudness::limit(&mut m, rate, ceiling);
    (m, r)
}

/// `narration.stems`: write `voice.wav`, `effects.wav`, `music.wav` and `mix.wav` (48 kHz 32-bit float stereo, all
/// the same length and aligned at 0) into `folder`, in the background.
pub fn write_stems(app: &mut SplinxApp, folder: &str) -> Result<Value, String> {
    let p = program(app)?;
    let ceiling = app.narration.asm.narration.mix.ceiling;
    let gains = track_gains(&app.narration.asm.narration);
    let dir = std::path::PathBuf::from(folder);
    let names = ["voice.wav", "effects.wav", "music.wav", "mix.wav"];
    let files: Vec<String> = names.iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let out = files.clone();
        std::thread::Builder::new()
            .name("splinx-stems".into())
            .spawn(move || {
                let r = (|| -> Result<f64, String> {
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    let s = stems(&p, gains);
                    let (m, reduced) = mix_of(&s, p.rate, ceiling);
                    for (k, x) in [&s[Track::Narration.index()], &s[Track::Sound.index()], &s[Track::Music.index()], &m].iter().enumerate() {
                        std::fs::write(&out[k], splinx_audio::decode::wav_f32(&stereo(p.rate, x)))
                            .map_err(|e| format!("couldn't write {}: {e}", out[k]))?;
                    }
                    Ok(reduced)
                })();
                let _ = tx.send(r);
            })
            .map_err(|e| e.to_string())?;
        app.narration.stems = Some(rx);
    }
    // the web build writes no files: the mix settings go unused there
    #[cfg(target_arch = "wasm32")]
    let _ = (&p, ceiling, &gains);
    Ok(json!({"files": files, "writing": true}))
}

/// Write the soundtrack of a video export to `path` in the background (written to a `.part` file, then renamed:
/// the export waits for the name to appear).
pub fn write_mixdown(app: &SplinxApp, path: &str) -> Result<(), String> {
    let p = program(app)?;
    let ceiling = app.narration.asm.narration.mix.ceiling;
    let gains = track_gains(&app.narration.asm.narration);
    let path = path.to_string();
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::Builder::new()
        .name("splinx-mixdown".into())
        .spawn(move || {
            let s = stems(&p, gains);
            let (m, _) = mix_of(&s, p.rate, ceiling);
            let part = format!("{path}.part");
            if std::fs::write(&part, splinx_audio::decode::wav_f32(&stereo(p.rate, &m))).is_ok() {
                let _ = std::fs::rename(&part, &path);
            }
        })
        .map_err(|e| e.to_string())?;
    #[cfg(target_arch = "wasm32")]
    let _ = (p, ceiling, path, gains);
    Ok(())
}

/// How loud each track is over time, as heard (`voice`, `sound`, `music`, and the mix as `all`), for
/// `anim.audioEnvelope`: the tracks that make a sound.
pub fn sound_levels(app: &SplinxApp) -> Result<Vec<splinx_doc::animation::SoundLevels>, String> {
    let p = program(app)?;
    let s = stems(&p, track_gains(&app.narration.asm.narration));
    let (m, _) = mix_of(&s, p.rate, app.narration.asm.narration.mix.ceiling);
    let named = [("voice", &s[Track::Narration.index()]), ("sound", &s[Track::Sound.index()]), ("music", &s[Track::Music.index()]), ("all", &m)];
    Ok(named
        .into_iter()
        .map(|(name, x)| splinx_engine::cmd::anim_audio::measure(name, &stereo(p.rate, x)))
        .filter(|l| l.levels.iter().any(|v| *v > 0))
        .collect())
}

/// Write the soundtrack to `path` now, on this thread (a native `anim.export` waits for it anyway): the mix as it
/// plays, under the ceiling.
pub fn write_mixdown_now(app: &SplinxApp, path: &str) -> Result<f64, String> {
    let p = program(app)?;
    let (m, _) = mix_of(&stems(&p, track_gains(&app.narration.asm.narration)), p.rate, app.narration.asm.narration.mix.ceiling);
    let a = stereo(p.rate, &m);
    std::fs::write(path, splinx_audio::decode::wav_f32(&a)).map_err(|e| format!("can't write the soundtrack: {e}"))?;
    Ok(a.seconds())
}

/// `narration.loudness`: the whole mix's loudness (as heard: master gain included), a clip's, and the target.
pub fn loudness(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    let a = &app.narration.audio;
    let mix = &app.narration.asm.narration.mix;
    let lufs = |v: f64| if v.is_finite() { json!((v * 10.0).round() / 10.0) } else { Value::Null };
    if let Some(src) = super::source_of(p) {
        let c = app.narration.asm.clip(src).ok_or("no such clip")?;
        let k = c.key(a.rate()).ok_or("the clip has no sound yet")?;
        let Some(super::audio::Load::Ready(l)) = a.loads.get(&k) else { return Err("its sound isn't loaded yet".into()) };
        let gain =
            if c.track == Track::Narration && mix.normalize && l.loudness.is_finite() { (mix.speech - l.loudness).clamp(-24.0, 24.0) } else { 0.0 };
        return Ok(
            json!({"integrated": lufs(l.loudness), "truePeak": lufs(l.true_peak), "normalizedBy": (gain * 10.0).round() / 10.0, "speechTarget": mix.speech}),
        );
    }
    let m = a.mix_loudness;
    Ok(json!({
        "measuring": a.measuring(),
        "integrated": m.map(|l| lufs(l.integrated + a.master_db)),
        "truePeak": m.map(|l| lufs(l.true_peak + a.master_db)),
        "loudestShortTerm": m.map(|l| lufs(l.short_term_max + a.master_db)),
        "unmastered": m.map(|l| lufs(l.integrated)),
        "masterGain": (a.master_db * 10.0).round() / 10.0,
        "target": mix.target,
        "ceiling": mix.ceiling,
        "playing": a.transport.as_ref().filter(|_| a.driving).map(|t| {
            let [mo, st, i] = t.loudness();
            json!({"momentary": lufs(f64::from(mo)), "shortTerm": lufs(f64::from(st)), "integrated": lufs(f64::from(i))})
        }),
    }))
}
