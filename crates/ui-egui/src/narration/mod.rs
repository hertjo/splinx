//! Narration: the Narration panel (Window › Narration, a tab next to Script), the audio tracks under the canvas, and
//! the playback that makes the timeline heard.
//!
//! - [`assemble`]: everything on the timeline in output time (the panel's lines, the script's sounds, captions,
//!   segments stretched by holds);
//! - [`speech`]: the lines' sounds made in the background with the script's voices and speech cache;
//! - [`audio`]: decoding, the mix and the transport whose clock drives the frames;
//! - [`tracks`]: the multitrack view under the canvas (segments, narration, sound, music, captions);
//! - [`panel`]: the script-first Narration panel.
//!
//! The model lives in the document ([`splinx_doc::narration`]) and every edit is an engine command (`narration.*`),
//! so it is saved, undone and reachable from scripts and agents. The commands here are the app's own:
//! `narration.status` (each line's sound and place), `narration.generate`, `narration.select`, `narration.play`,
//! `narration.tracks`, `narration.view`, `narration.solo` and `narration.loop`.

pub mod assemble;
pub mod audio;
pub mod lexicon;
pub mod overlay;
pub mod panel;
pub mod pronounce;
pub mod record;
pub mod render;
pub mod review;
pub mod speech;
pub mod sync;
pub mod tracks;

#[cfg(test)]
pub(crate) mod tests;

use std::sync::Arc;

use serde_json::{Map, Value, json};
use splinx_audio::mix::Track;
use splinx_doc::narration::Narration;

use crate::SplinxApp;
pub use assemble::{Assembly, Source, Status};

/// The tracks view's state (not saved with the document).
#[derive(Clone, Debug)]
pub struct View {
    /// The clip selected (also the Narration panel's line).
    pub selected: Option<Source>,
    /// Points per second of timeline, and the second at the left edge.
    pub zoom: f64,
    pub scroll: f64,
    /// Fit the whole timeline on the next frame.
    pub fit: bool,
    /// Snap drags to segment boundaries.
    pub snap: bool,
    /// The tracks are shown under the canvas.
    pub open: bool,
    /// Their height (points), and how far the lanes are scrolled down (points).
    pub height: f32,
    pub vscroll: f32,
    /// Narration, sound, music, captions folded to a thin lane.
    pub collapsed: [bool; 4],
    /// Soloed tracks (monitoring only).
    pub solo: [bool; 3],
    /// A loop range (output seconds) set on the ruler.
    pub loop_range: Option<(f64, f64)>,
    /// The panel scrolls the selected line into view.
    pub reveal: bool,
    /// The captions are drawn over the canvas at the playhead.
    pub captions: bool,
    /// A section of the panel to scroll into view next frame: `captions` or `pronunciation`.
    pub show: Option<String>,
}

impl Default for View {
    fn default() -> Self {
        View {
            selected: None,
            zoom: 40.0,
            scroll: 0.0,
            fit: true,
            snap: true,
            open: true,
            height: tracks::DEFAULT_HEIGHT,
            vscroll: 0.0,
            collapsed: [false; 4],
            solo: [false; 3],
            loop_range: None,
            reveal: false,
            captions: true,
            show: None,
        }
    }
}

/// A pronunciation being typed in the panel.
#[derive(Clone, Debug)]
pub struct LexDraft {
    pub written: String,
    pub spoken: String,
    /// word, regex or latex.
    pub kind: String,
    /// For every document (else this one).
    pub global: bool,
    /// Focus the "how it is said" field next frame.
    pub focus: bool,
}

impl Default for LexDraft {
    fn default() -> Self {
        LexDraft { written: String::new(), spoken: String::new(), kind: "word".into(), global: false, focus: false }
    }
}

/// The app's narration runtime.
#[derive(Default)]
pub struct Runtime {
    pub audio: audio::AudioState,
    pub speech: speech::Speech,
    /// Stems being written: the limiter's deepest gain reduction, or why it failed.
    #[cfg(not(target_arch = "wasm32"))]
    pub stems: Option<std::sync::mpsc::Receiver<Result<f64, String>>>,
    /// Recording takes from the microphone.
    pub record: record::State,
    /// A word being learned from a recording (the Pronunciation section's Record).
    pub learn: pronounce::State,
    /// The global pronunciations (every document's).
    pub lexicon: lexicon::Global,
    /// This frame's timeline.
    pub asm: Arc<Assembly>,
    pub view: View,
    /// The tracks panel's interaction state.
    pub drag: Option<tracks::Drag>,
    /// The panel's edit buffers: (line, text being typed), the new line being typed.
    pub editing: Option<(u64, String)>,
    pub draft: String,
    /// The document the script timeline recorded into last (a new one takes the narration along).
    pub timeline_doc: Option<u64>,
    /// Edits written into the script's voiceovers since the last run (shown on their lines until it runs again).
    pub pending: Pending,
    /// Why writing a script line failed: (its index, the reason).
    pub script_error: Option<(usize, String)>,
    /// The run the pending edits belong to.
    pub pending_run: u64,
    /// A script line's text being edited in the panel: (its index, the text).
    pub script_editing: Option<(usize, String)>,
    /// The ruler's "add a chapter" menu, open at this output second.
    pub chapter_menu: Option<f64>,
    /// A line to play once its sound is ready (a take chosen to compare).
    pub play_after: Option<u64>,
    /// The Pronunciation section's new entry.
    pub lex_draft: LexDraft,
    /// Present mode: the slide playing with sound (its start time, ms) and when its sound ends (output seconds).
    pub present_sound: Option<(f64, f64)>,
    /// A caption cue whose text is being edited on the Captions lane: (its line, its index, the text).
    pub cue_edit: Option<(Source, usize, String)>,
    /// A line held by its grip: (its id, the pointer's y).
    pub reorder: Option<(u64, f32)>,
    /// The clip played on its own (▶ on a line).
    pub playing_clip: Option<Source>,
    /// The voice sample to play once it is made.
    pub preview_want: Option<String>,
    /// A voice being previewed (desktop): its sound playing on its own.
    #[cfg(not(target_arch = "wasm32"))]
    pub preview: Option<splinx_voice::audio::Player>,
}

/// A run that records into a new document (the last one was saved, or closed) takes its narration along: when the
/// new timeline document has none and the one the last run recorded into (same name) has some, it is copied over,
/// so panel lines, takes, captions and chapters survive re-running the script.
fn carry_over(app: &mut SplinxApp) {
    let Some(new) = app.script.timeline.doc else { return };
    if app.narration.timeline_doc == Some(new) {
        return;
    }
    let prev = app.narration.timeline_doc.replace(new);
    let Some(prev) = prev else { return };
    let docs = app.session.documents();
    let (Some(old), Some(cur)) = (docs.iter().find(|d| d.uid == prev), docs.iter().find(|d| d.uid == new)) else { return };
    if cur.doc.narration.is_some() || cur.doc.title != old.doc.title {
        return;
    }
    let Some(n) = old.doc.narration.clone() else { return };
    let entered = app.session.enter_document(&json!(new)).ok();
    let r = app.session.edit("Narration from the last run", |d, _| {
        d.narration = Some(n);
        Ok(())
    });
    if let Some(e) = entered {
        app.session.leave_document(e);
    }
    if r.is_ok() {
        app.status(tl!("The narration came along to this run's document"));
    }
}

/// The pronunciations in force for document narration `n` (its own, then the global ones).
pub fn lexicon_of(app: &SplinxApp, n: &Narration) -> Value {
    lexicon::effective(&n.lexicon, &app.narration.lexicon.entries)
}

/// A line's sound key: its signature and the pronunciations in force.
pub fn line_key(n: &Narration, l: &splinx_doc::narration::Line, lexicon_tag: &str) -> String {
    format!("{}|{lexicon_tag}", n.signature(l))
}

/// The pronunciations a script run reads its voiceovers through (`SPLINX_LEXICON`): the narration document's and
/// the global ones, as JSON; none when there are none.
pub fn script_lexicon(app: &SplinxApp) -> Option<String> {
    let doc = assemble::doc_uid(app).and_then(|u| app.session.documents().iter().find(|d| d.uid == u)).and_then(|d| d.doc.narration.as_deref());
    let entries = lexicon::effective(doc.map_or(&[][..], |n| &n.lexicon), &app.narration.lexicon.entries);
    entries.as_array().is_some_and(|a| !a.is_empty()).then(|| entries.to_string())
}

/// A line's sound key with the pronunciations in force now.
#[cfg(test)]
pub(crate) fn key_of(app: &SplinxApp, n: &Narration, l: &splinx_doc::narration::Line) -> String {
    line_key(n, l, &lexicon::tag(&lexicon_of(app, n)))
}

/// The folder of the narration's document (none: not saved yet).
pub fn doc_dir(app: &SplinxApp) -> Option<std::path::PathBuf> {
    let uid = assemble::doc_uid(app)?;
    let d = app.session.documents().iter().find(|d| d.uid == uid)?;
    std::path::Path::new(d.path.as_deref()?).parent().map(std::path::Path::to_path_buf)
}

/// A take's or recording's file as a path to open: relative ones are in the document's folder.
pub fn resolve(app: &SplinxApp, file: &str) -> String {
    let p = std::path::Path::new(file);
    if p.is_absolute() || file.starts_with("builtin:") {
        return file.to_string();
    }
    match doc_dir(app) {
        Some(d) => d.join(p).to_string_lossy().into_owned(),
        None => file.to_string(),
    }
}

/// Where a line's take is aligned: within its speech once trimming has found it (none inside: the whole file;
/// `None`: not known yet, its cleaned sound still loading).
fn align_range(app: &SplinxApp, l: &splinx_doc::narration::Line, path: &str) -> Option<Option<(f64, f64)>> {
    let Some(c) = l.active_take().map(|t| t.clean).filter(|c| c.trim) else { return Some(None) };
    match app.narration.audio.loads.get(&audio::Key::cleaned(path, app.narration.audio.rate(), 1.0, Some(&c))) {
        Some(audio::Load::Ready(x)) => Some(Some((x.trimmed, x.trimmed + x.seconds))),
        _ => None,
    }
}

/// The made line's sound, its state, its length (seconds) for the layout, its words' timing and its trim.
fn line_state(app: &SplinxApp, n: &Narration, l: &splinx_doc::narration::Line, tag: &str) -> assemble::LineState {
    let key = line_key(n, l, tag);
    // a recording or a take: made already; its words found by alignment (on the file as recorded)
    let (st, path, words) = match l.sound_file() {
        Some(f) => {
            let f = resolve(app, f);
            let w = align_range(app, l, &f).and_then(|r| app.narration.speech.words.get(&speech::align_key_in(&f, l.text.trim(), r)).cloned());
            (Status::Made, Some(f), w)
        }
        None => {
            let (st, path) = app.narration.speech.status(&key);
            (st, path, app.narration.speech.words.get(&key).cloned())
        }
    };
    let clean = l.active_take().map(|t| t.clean);
    let loaded =
        path.as_ref().and_then(|p| match app.narration.audio.loads.get(&audio::Key::cleaned(p, app.narration.audio.rate(), 1.0, clean.as_ref())) {
            Some(audio::Load::Ready(l)) => Some((l.seconds, l.trimmed)),
            _ => None,
        });
    (st, path, loaded.map(|x| x.0), words, loaded.map_or(0.0, |x| x.1))
}

/// Make the sounds of lines not made yet (in the background).
fn make_missing(app: &mut SplinxApp, force: bool, only: Option<&[u64]>) -> usize {
    let Some(n) = assemble::doc_uid(app).and_then(|u| app.session.documents().iter().find(|d| d.uid == u)).and_then(|d| d.doc.narration.clone())
    else {
        return 0;
    };
    app.narration.lexicon.ensure();
    let lex = lexicon_of(app, &n);
    let tag = lexicon::tag(&lex);
    let jobs: Vec<speech::Job> = n
        .lines
        .iter()
        .filter(|l| only.is_none_or(|o| o.contains(&l.id)))
        .filter(|l| !l.text.trim().is_empty())
        .filter_map(|l| match l.sound_file() {
            Some(f) => {
                let f = resolve(app, f);
                // a trimmed take: once its speech is found, aligned within it
                align_range(app, l, &f).map(|r| speech::Job::align_in(&f, l.text.trim(), r))
            }
            None => {
                let voice = n.voice_of(l);
                Some(speech::Job::speak(
                    line_key(&n, l, &tag),
                    l.text.trim().to_string(),
                    (!voice.is_empty()).then(|| voice.to_string()),
                    n.rate_of(l),
                    lex.clone(),
                ))
            }
        })
        .collect();
    let sp = &app.narration.speech;
    let settled = |j: &speech::Job| {
        sp.pending.contains(&j.key)
            || if j.align.is_some() { sp.words.contains_key(&j.key) || sp.failed.contains_key(&j.key) } else { sp.made.contains_key(&j.key) }
    };
    if jobs.iter().all(settled) {
        return 0;
    }
    let py = voice_python(app);
    app.narration.speech.request(jobs, py, force)
}

/// How the Script panel's Python runs (none: no scripts here). A changed `scriptPython` preference counts at once:
/// the Python found for the old one is not used, the preference decides (the host's own rule) and the search for the
/// new one starts, so the next line is made with the Python now chosen.
pub(crate) fn python(app: &mut SplinxApp) -> Option<crate::script::PythonCommand> {
    if crate::script::python_search_due(app) {
        crate::script::start_python_search(app);
    }
    let f = app.services.python_command.as_ref()?;
    let mut job = crate::script::job(app, 0);
    if !crate::script::python_is_current(app) {
        job.interpreter = None;
    }
    Some(f(&job))
}

/// What the neural voice and the phoneme recogniser need beyond numpy: uv adds them as it adds numpy and Pillow.
pub const VOICE_PACKAGES: &[&str] = &["kokoro-onnx>=0.6.1", "onnx", "soundfile", "scipy"];

/// [`python`] for the voice and the recogniser: under uv, with [`VOICE_PACKAGES`] added.
pub(crate) fn voice_python(app: &mut SplinxApp) -> Option<crate::script::PythonCommand> {
    python(app).map(with_voice_packages)
}

/// `uv run --no-project --with numpy … python` with `--with` each of [`VOICE_PACKAGES`] before `python`; another
/// Python as it is.
pub fn with_voice_packages(mut py: crate::script::PythonCommand) -> crate::script::PythonCommand {
    if py.args.iter().any(|a| a == "--no-project")
        && let Some(i) = py.args.iter().rposition(|a| a == "python")
    {
        for p in VOICE_PACKAGES.iter().rev() {
            py.args.insert(i, (*p).to_string());
            py.args.insert(i, "--with".to_string());
        }
    }
    py
}

/// Splinx's own Python environment (`~/.cache/splinx-venv`), with the same environment as `py`: tried when `py`
/// lacks the voice's package. None when it isn't there or is `py` already.
#[cfg(not(target_arch = "wasm32"))]
pub fn fallback_python(py: &crate::script::PythonCommand) -> Option<crate::script::PythonCommand> {
    let dir = splinx_engine::storage::python_env_dir()?;
    let exe = if cfg!(windows) { dir.join("Scripts").join("python.exe") } else { dir.join("bin").join("python3") };
    let program = exe.to_string_lossy().into_owned();
    (exe.is_file() && py.program != program).then(|| crate::script::PythonCommand { program, args: Vec::new(), env: py.env.clone() })
}

/// The web build runs no Python: no fallback there.
#[cfg(target_arch = "wasm32")]
pub fn fallback_python(_py: &crate::script::PythonCommand) -> Option<crate::script::PythonCommand> {
    None
}

/// Whether an error says the Python lacks the neural voice's (or the recogniser's) packages.
pub fn lacks_voice_package(error: &str) -> bool {
    error.contains("needs its package")
        || ["kokoro_onnx", "onnxruntime", "soundfile", "scipy", "phonemizer"].iter().any(|m| error.contains(&format!("No module named '{m}'")))
}

/// The error for a Python without the voice's package: which Python it was and how to fix it.
pub fn explain_missing_voice(py: &crate::script::PythonCommand) -> String {
    let uv = py.args.iter().any(|a| a == "--no-project");
    let who = if uv { format!("uv ({})", py.program) } else { py.program.clone() };
    let fix = if uv {
        tl!("uv couldn't add it (check the network once); or choose a Python that has it in Preferences › Script Panel").to_string()
    } else {
        format!(
            "{} `{} -m pip install \"splinx[voice]\"`, {}",
            tl!("install it with"),
            py.program,
            tl!("or choose a Python that has it in Preferences › Script Panel")
        )
    };
    format!("{} {who}: {fix}", tl!("The neural voice's package (kokoro-onnx) isn't installed for"))
}

/// Per frame: take made sounds and decoded audio, make what is missing, assemble the timeline, feed the mixer.
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    record::poll(app, ctx);
    pronounce::poll(app, ctx);
    carry_over(app);
    // a new run: what was written into the script is what it runs now
    if app.narration.pending_run != app.script.runs {
        app.narration.pending_run = app.script.runs;
        app.narration.pending.clear();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(rx) = &app.narration.stems
        && let Ok(r) = rx.try_recv()
    {
        app.narration.stems = None;
        match r {
            Ok(db) if db < -0.05 => {
                app.status(format!("{} {db:.1} dB {}", tl!("Stems written; the mix's peaks were limited by up to"), tl!("to stay under the ceiling")))
            }
            Ok(_) => app.status(tl!("Stems written: voice, effects, music and the mix")),
            Err(e) => app.status(e),
        }
    }
    let mut changed = app.narration.speech.poll();
    changed |= app.narration.audio.poll_loads();
    changed |= app.narration.audio.poll_loudness();
    make_missing(app, false, None);
    app.narration.lexicon.ensure();
    let tag = assemble::doc_uid(app)
        .and_then(|u| app.session.documents().iter().find(|d| d.uid == u))
        .and_then(|d| d.doc.narration.as_deref())
        .map_or_else(|| lexicon::tag(&lexicon_of(app, &Narration::default())), |n| lexicon::tag(&lexicon_of(app, n)));
    let asm = assemble::assemble(app, &|n, l| line_state(app, n, l, &tag));
    // a sound file gone from the cache: make it again
    let gone: Vec<String> = asm
        .clips
        .iter()
        .filter_map(|c| {
            let p = c.path.as_ref()?;
            let k = audio::Key::cleaned(p, app.narration.audio.rate(), c.tempo, c.clean.as_ref());
            app.narration.audio.failure(&k).filter(|e| e.contains("No such file")).map(|_| p.clone())
        })
        .collect();
    if !gone.is_empty() {
        let keys: Vec<String> = app.narration.speech.made.iter().filter(|(_, p)| gone.contains(p)).map(|(k, _)| k.clone()).collect();
        for k in keys {
            app.narration.speech.forget(&k);
        }
        app.narration.audio.loads.retain(|k, _| !gone.contains(&k.path));
    }
    let active = !asm.clips.is_empty() || app.script.timeline.ready();
    if active {
        let open = app.services.open_audio.as_mut();
        app.narration.audio.ensure_output(open);
        app.narration.audio.update_program(&asm);
        if let Some(t) = &app.narration.audio.transport {
            let tracks = asm.narration.tracks;
            for (i, tr) in Track::ALL.iter().enumerate() {
                let lvl = tracks.get(tr.id()).unwrap_or_default();
                t.set_track(*tr, splinx_audio::amplitude(lvl.db as f32), lvl.mute, app.narration.view.solo[i]);
            }
        }
    }
    app.narration.asm = Arc::new(asm);
    // a take chosen to compare: play the line once its sound is in the program
    if let Some(id) = app.narration.play_after {
        let ready = app.narration.asm.clip(Source::Line(id)).is_some_and(|c| {
            c.status == Status::Made
                && c.key(app.narration.audio.rate()).is_some_and(|k| matches!(app.narration.audio.loads.get(&k), Some(audio::Load::Ready(_))))
        });
        if ready {
            app.narration.play_after = None;
            if let Err(e) = play_clip(app, Source::Line(id)) {
                app.status(e);
            }
        }
    }
    app.narration.audio.pump(crate::now_ms());
    let loading = app.narration.audio.loads.values().any(|l| matches!(l, audio::Load::Loading)) || app.narration.audio.measuring();
    if changed || loading || app.narration.speech.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(if changed { 0 } else { 120 }));
    }
    play_preview(app);
}

/// A voice sample made: play it on its own (desktop).
fn play_preview(app: &mut SplinxApp) {
    let Some(key) = app.narration.preview_want.clone() else { return };
    let (st, path) = app.narration.speech.status(&key);
    match (st, path) {
        (Status::Made, Some(path)) => {
            app.narration.preview_want = None;
            play_file(app, &path);
        }
        (Status::Failed(e), _) => {
            app.narration.preview_want = None;
            app.status(e);
        }
        _ => {}
    }
}

/// Play the sound file at `path` on its own, as a voice sample is (desktop).
pub fn play_file(app: &mut SplinxApp, path: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let decoded = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| splinx_audio::decode::decode(&b));
        match decoded {
            Ok(a) => {
                let mono: Vec<f32> = (0..a.frames())
                    .map(|i| {
                        let (l, r) = a.frame(i);
                        0.5 * (l + r)
                    })
                    .collect();
                match splinx_voice::audio::Player::start() {
                    Ok(p) => {
                        p.queue().push(&splinx_voice::Pcm { rate: a.rate, samples: mono });
                        app.narration.preview = Some(p);
                    }
                    Err(e) => app.status(e),
                }
            }
            Err(e) => app.status(e),
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (app, path);
}

/// What playback shows this frame.
pub enum Drive {
    Frame(usize),
    Ended,
}

/// The script timeline's playback, driven by the audio clock: the frame to show, or that it ended. None: not
/// playing.
pub fn drive(app: &mut SplinxApp) -> Option<Drive> {
    let now = crate::now_ms();
    // the frame shown is the one heard when it reaches the screen: the play clock's lead ahead, in timeline time
    let lead = app.timeline.clock.lead() * app.ui.script.timeline_speed.max(0.01);
    let tl = &app.script.timeline;
    if !tl.ready() || tl.recording {
        if app.narration.audio.driving {
            if let Some(t) = &app.narration.audio.transport {
                t.pause();
            }
            app.narration.audio.driving = false;
        }
        return None;
    }
    let asm = app.narration.asm.clone();
    let open = app.services.open_audio.as_mut();
    let t = app.narration.audio.ensure_output(open);
    t.set_speed(app.ui.script.timeline_speed);
    let range = if tl.looping { Some(app.narration.view.loop_range.unwrap_or((0.0, asm.length))) } else { None };
    t.set_loop(range);
    let playing = tl.playing;
    match (playing, app.narration.audio.driving) {
        (Some((since, from)), false) => {
            // from the frame playback started at, as far on as the time since then
            let speed = app.ui.script.timeline_speed.max(0.01);
            let mut at = asm.frame_time(tl, from) + ((now - since) / 1000.0).max(0.0) * speed;
            match range {
                Some((a, b)) if b > a && at >= b => at = a + (at - a).rem_euclid(b - a),
                Some((a, b)) if at < a || at > b => at = a,
                _ => {}
            }
            app.narration.audio.update_program(&asm);
            t.play_from(at);
            app.narration.audio.take_ended();
            app.narration.audio.driving = true;
        }
        (None, true) => {
            t.pause();
            app.narration.audio.driving = false;
            app.narration.audio.stop_at = None;
            return None;
        }
        (None, false) => return None,
        (Some(_), true) => {}
    }
    app.narration.audio.pump(now);
    if app.narration.audio.take_ended() || !t.playing() {
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = None;
        return Some(Drive::Ended);
    }
    let pos = t.position(now);
    if let Some(stop) = app.narration.audio.stop_at
        && pos >= stop
    {
        t.pause();
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = None;
        return Some(Drive::Ended);
    }
    Some(Drive::Frame(asm.frame_playing(tl, pos + lead)))
}

/// What the tracks' transport (play, loop, the playhead, the ruler) drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plays {
    /// The script timeline's recorded frames (it has them).
    Script,
    /// The active document's keyframe animation, on the Timeline (no script timeline has frames).
    Keys,
    /// Neither: nothing to play.
    Nothing,
}

/// The active document's keyframe animation, when it has one.
fn keyed(app: &SplinxApp) -> Option<&splinx_doc::animation::Animation> {
    app.session.active().and_then(|s| s.doc.animation.as_deref())
}

/// Which timeline the tracks play: a script timeline with frames keeps them; else the document's keyframe animation.
pub fn plays(app: &SplinxApp) -> Plays {
    if app.script.timeline.ready() {
        Plays::Script
    } else if keyed(app).is_some() {
        Plays::Keys
    } else {
        Plays::Nothing
    }
}

/// Is what the tracks drive playing?
pub fn is_playing(app: &SplinxApp) -> bool {
    match plays(app) {
        Plays::Script => app.script.timeline.playing.is_some(),
        Plays::Keys => app.timeline.playing(),
        Plays::Nothing => false,
    }
}

/// Play or pause what the tracks drive.
pub fn toggle_play(app: &mut SplinxApp) -> Result<Value, String> {
    match plays(app) {
        Plays::Script => {
            crate::script_timeline::bring_forward(app);
            app.run("script.timeline.play", json!({}))
        }
        Plays::Keys => app.run("timeline.play", json!({})),
        Plays::Nothing => Err("nothing to play: run a script with a timeline, or set keys on the Timeline".into()),
    }
}

/// Pause whatever plays (the script timeline, the keyframe animation).
pub fn pause(app: &mut SplinxApp) {
    if app.script.timeline.playing.is_some() {
        let _ = app.run("script.timeline.play", json!({"on": false}));
    }
    if app.timeline.playing() {
        let _ = app.run("timeline.play", json!({"on": false}));
    }
}

/// The length the tracks show (output seconds): the assembly's, the whole keyframe animation at least.
pub fn length(app: &SplinxApp) -> f64 {
    let anim = if plays(app) == Plays::Keys { keyed(app).map_or(0.0, |a| a.duration) } else { 0.0 };
    app.narration.asm.length.max(anim)
}

/// The frame rate the tracks count frames at: the keyframe animation's when it plays, else the assembly's.
pub fn fps(app: &SplinxApp) -> f64 {
    match plays(app) {
        Plays::Keys => keyed(app).map_or(app.narration.asm.fps, |a| a.fps),
        _ => app.narration.asm.fps,
    }
}

/// The playhead (output seconds): the transport's while it plays, else the frame shown (the Timeline's playhead
/// for a keyframe animation).
pub fn playhead(app: &SplinxApp) -> f64 {
    let tl = &app.script.timeline;
    if plays(app) == Plays::Keys {
        return app.timeline.t;
    }
    if app.narration.audio.driving
        && let Some(t) = &app.narration.audio.transport
    {
        return t.position(crate::now_ms());
    }
    if tl.ready() {
        return app.narration.asm.frame_time(tl, tl.current);
    }
    app.narration.audio.transport.as_ref().map_or(0.0, |t| t.position(crate::now_ms()))
}

/// Move the playhead to output time `out`: the frame there is shown and, while dragging, a snippet of the sound
/// there plays.
pub fn seek(app: &mut SplinxApp, out: f64, scrub: bool) {
    if plays(app) == Plays::Keys {
        // the Timeline's playhead: its frame shows, its sound follows (a snippet while dragged and paused)
        let out = out.clamp(0.0, length(app));
        app.timeline.open = true;
        crate::timeline::scrub_to(app, out, scrub);
        return;
    }
    let asm = app.narration.asm.clone();
    let out = out.clamp(0.0, asm.length.max(0.0));
    let tl = &app.script.timeline;
    if tl.ready() {
        let k = asm.frame_at(tl, out);
        crate::script_timeline::bring_forward(app);
        if let Err(e) = app.run("script.timeline.seek", json!({"frame": k + 1})) {
            app.status(e);
        }
    }
    let open = app.services.open_audio.as_mut();
    let t = app.narration.audio.ensure_output(open);
    if scrub {
        t.scrub(out);
    } else {
        t.seek(out);
    }
}

/// Play `source`'s clip on its own (from its start to its end, the animation with it).
pub fn play_clip(app: &mut SplinxApp, source: Source) -> Result<Value, String> {
    let asm = app.narration.asm.clone();
    let c = asm.clip(source).ok_or("no such clip")?;
    let (a, b) = (c.start, c.end);
    app.narration.playing_clip = Some(source);
    if app.script.timeline.ready() {
        let k = asm.frame_at(&app.script.timeline, a);
        crate::script_timeline::bring_forward(app);
        app.run("script.timeline.seek", json!({"frame": k + 1}))?;
        app.script.timeline.playing = Some((crate::now_ms(), k));
        app.narration.audio.driving = false;
        app.narration.audio.stop_at = Some(b);
    } else if plays(app) == Plays::Keys {
        // the keyframe animation plays from the line's start and stops at its end
        app.run("timeline.seek", json!({"t": a}))?;
        app.run("timeline.play", json!({"on": true}))?;
        app.narration.audio.stop_at = Some(b);
    } else {
        let open = app.services.open_audio.as_mut();
        let t = app.narration.audio.ensure_output(open);
        t.play_from(a);
    }
    Ok(json!({"from": a, "to": b}))
}

/// Is `source` the clip playing on its own now?
pub fn clip_playing(app: &SplinxApp, source: Source) -> bool {
    app.narration.playing_clip == Some(source)
        && (app.script.timeline.playing.is_some() || app.timeline.playing())
        && app.narration.audio.stop_at.is_some()
}

/// ▶ on a line: play it on its own, or stop it when it is playing.
pub fn toggle_clip(app: &mut SplinxApp, source: Source) {
    let r = if clip_playing(app, source) {
        app.narration.playing_clip = None;
        pause(app);
        Ok(Value::Null)
    } else {
        play_clip(app, source)
    };
    if let Err(e) = r {
        app.status(e);
    }
}

/// Select a clip (and its line in the panel).
pub fn select(app: &mut SplinxApp, source: Option<Source>) {
    app.narration.view.selected = source;
    app.narration.view.reveal = true;
}

/// Run an engine `narration.*` command on the narration's document (the script timeline's).
pub fn run(app: &mut SplinxApp, id: &str, params: Value) -> Result<Value, String> {
    let uid = assemble::doc_uid(app);
    let entered = uid.and_then(|u| app.session.enter_document(&json!(u)).ok());
    let r = app.run(id, params);
    if let Some(e) = entered {
        app.session.leave_document(e);
    }
    r
}

/// A native export of the document whose narration plays on the Timeline carries the app's whole mix (voices,
/// effects, music, ducking, loudness), written for it as a temporary file; `audio` given (a file, or false) is
/// kept. When a sound is still loading, the engine mixes the document's effects on its own.
fn export_sound(app: &SplinxApp, params: &mut Value) {
    let Some(p) = params.as_object_mut() else { return };
    if p.get("audio").is_some_and(|a| a != &Value::Bool(true)) || !crate::timeline_sound::audible(app) {
        return;
    }
    let ext =
        p.get("path").and_then(Value::as_str).and_then(|s| std::path::Path::new(s).extension()).map(|e| e.to_string_lossy().to_ascii_lowercase());
    if matches!(ext.as_deref(), Some("gif" | "json") | None) {
        return;
    }
    let path = std::env::temp_dir().join(format!("splinx-mixdown-{}.wav", crate::now_ms() as u64)).to_string_lossy().into_owned();
    if render::write_mixdown_now(app, &path).is_ok() {
        p.insert("audio".into(), json!(path));
        p.insert("audioTemporary".into(), json!(true));
    }
}

/// Fill in what placing commands need from the timeline (`segments`, `scenes`, `lengths`), and what editing a
/// line's captions needs (its cues now as `current`, its start as `origin`, a script line's text as `scriptText`).
pub fn inject(app: &SplinxApp, id: &str, params: &mut Value) {
    if id == "anim.export" {
        export_sound(app, params);
        return;
    }
    // sound levels for amp(): the whole mix as heard, not only the effects the engine can make
    if matches!(id, "anim.audioEnvelope" | "anim.audioToKeys")
        && crate::timeline_sound::audible(app)
        && let Some(p) = params.as_object_mut()
        && !p.contains_key("file")
        && !p.contains_key("levels")
        && let Ok(levels) = render::sound_levels(app)
        && !levels.is_empty()
    {
        p.insert("levels".into(), serde_json::to_value(levels).unwrap_or(Value::Null));
        return;
    }
    if matches!(id, "narration.caption.edit" | "narration.caption.split" | "narration.caption.merge" | "narration.caption.reflow") {
        let asm = &app.narration.asm;
        let Some(src) = source_of(params) else { return };
        let Some(p) = params.as_object_mut() else { return };
        let Some(c) = asm.clip(src) else { return };
        if !p.contains_key("current") {
            let cues = asm.cues_of(src);
            p.insert("current".into(), serde_json::to_value(cues).unwrap_or(Value::Null));
        }
        p.entry("origin").or_insert(json!(c.start));
        if let (Source::Script(_), Some(t)) = (src, &c.text) {
            p.entry("scriptText").or_insert(json!(t));
        }
        return;
    }
    if !matches!(id, "narration.retime" | "narration.fit" | "narration.layout" | "anim.marker.fromNarration") {
        return;
    }
    let Some(p) = params.as_object_mut() else { return };
    let asm = &app.narration.asm;
    let span = |s: &splinx_doc::narration::Span| json!({"label": s.label, "start": s.start, "end": s.end});
    if !p.contains_key("segments") {
        p.insert("segments".into(), json!(asm.segments.iter().map(span).collect::<Vec<_>>()));
    }
    if !p.contains_key("scenes") {
        p.insert("scenes".into(), json!(asm.scenes.iter().map(span).collect::<Vec<_>>()));
    }
    if !p.contains_key("lengths") {
        let mut m = Map::new();
        for c in &asm.clips {
            if let (Source::Line(id), true) = (c.source, c.measured) {
                m.insert(id.to_string(), json!((c.end - c.start) * c.tempo));
            }
        }
        p.insert("lengths".into(), Value::Object(m));
    }
}

/// Hear `text` read through the pronunciations in force (the narrator's voice unless `voice`): made in the
/// background and played on its own.
pub fn test_speak(app: &mut SplinxApp, text: &str, voice: Option<String>) -> Value {
    test_speak_with(app, text, voice, None)
}

/// [`test_speak`] with `first`, an entry tried before all others (phonemes under review).
pub fn test_speak_with(app: &mut SplinxApp, text: &str, voice: Option<String>, first: Option<Value>) -> Value {
    app.narration.lexicon.ensure();
    let n = app.narration.asm.narration.clone();
    let mut lex = lexicon_of(app, &n);
    if let (Some(e), Some(list)) = (first, lex.as_array_mut()) {
        list.insert(0, e);
    }
    let voice = voice.or_else(|| n.voice.clone()).filter(|v| !v.is_empty());
    let key = format!("test|{}|{text}|{}", voice.as_deref().unwrap_or(""), lexicon::tag(&lex));
    let job = speech::Job::speak(key.clone(), text.to_string(), voice, n.rate, lex);
    let py = voice_python(app);
    app.narration.speech.request(vec![job], py, true);
    app.narration.preview_want = Some(key);
    json!({"queued": true})
}

/// Add or remove a global pronunciation (every document's), kept in the support folder.
fn global_lexicon(app: &mut SplinxApp, id: &str, p: &Value) -> Result<Value, String> {
    app.narration.lexicon.ensure();
    let text = |k: &str, max: usize| {
        p.get(k).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(max).collect::<String>())
    };
    let written = text("written", 200).ok_or("written: the word or phrase as written")?;
    if id == "narration.lexicon.remove" {
        if !app.narration.lexicon.set(None, &written) {
            return Err(format!("no global entry for {written:?}"));
        }
    } else {
        let e = splinx_engine::cmd::narration::respelling_from("narration.lexicon.add", p).map_err(|e| e.to_string())?;
        app.narration.lexicon.set(Some(e), &written);
    }
    app.narration.lexicon.save()?;
    Ok(json!({"global": serde_json::to_value(&app.narration.lexicon.entries).unwrap_or(Value::Null)}))
}

/// `narration.words`: when each word of a line is spoken (output seconds), and what a respelled one is read as.
fn words_json(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    let asm = &app.narration.asm;
    let src = source_of(p).ok_or("line: a line's id, or script: a script sound's number (narration.status)")?;
    let c = asm.clip(src).ok_or("no such line")?;
    let Some(ws) = c.timed_words() else {
        return Ok(
            json!({"words": [], "timed": false, "why": match c.status { Status::Made => "its word timing isn't known yet", _ => "its sound isn't made yet" }}),
        );
    };
    let spoken = c.words.as_ref().map(|w| w.spoken.clone()).unwrap_or_default();
    let list: Vec<Value> = ws
        .iter()
        .enumerate()
        .map(|(i, w)| json!({"index": i, "text": w.text, "start": w.start, "end": w.end, "spoken": spoken.get(i).cloned().flatten()}))
        .collect();
    Ok(json!({"words": list, "timed": true, "anchor": c.anchor.map(|(i, lost)| json!({"word": i, "lost": lost}))}))
}

/// `narration.caption.export`: the captions as SubRip or WebVTT (with word timestamps), at their exact times.
fn caption_export(app: &SplinxApp, p: &Value) -> Result<Value, String> {
    let asm = &app.narration.asm;
    let format = match p.get("format").and_then(Value::as_str) {
        Some(f @ ("srt" | "vtt")) => f.to_string(),
        None => p.get("path").and_then(Value::as_str).filter(|x| x.to_lowercase().ends_with(".srt")).map_or("vtt", |_| "srt").to_string(),
        Some(f) => return Err(format!("format: srt or vtt, not {f:?}")),
    };
    let words = p.get("words").and_then(Value::as_bool).unwrap_or(false);
    let cues: Vec<splinx_doc::captions::Cue> = asm.cues.iter().map(|c| c.cue.clone()).collect();
    let text = splinx_doc::captions::subtitles(&cues, &format, words);
    match p.get("path").and_then(Value::as_str).filter(|x| !x.is_empty()) {
        Some(path) => {
            std::fs::write(path, &text).map_err(|e| format!("couldn't write {path}: {e}"))?;
            Ok(json!({"path": path, "format": format, "cues": cues.len()}))
        }
        None => Ok(json!({"text": text, "format": format, "cues": cues.len()})),
    }
}

/// The panel's edits written into the script, not heard yet: (script sound index) → the fields written.
pub type Pending = std::collections::HashMap<usize, serde_json::Map<String, Value>>;

/// `narration.script.edit`: change a script voiceover's text, voice or rate in the Script panel's source (at the
/// call the last run recorded), refusing when the script changed there since it ran.
pub fn script_edit(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let n = p.get("script").and_then(Value::as_u64).filter(|n| *n >= 1).ok_or("script: a script line's number (narration.status)")? as usize;
    let snd = app.script.timeline.sounds.get(n - 1).ok_or("no such script line")?;
    let line = snd.line.ok_or("the run didn't record where this voiceover is in the script (run it again)")? as usize;
    let ran = app.script.ran_text.clone().ok_or("run the script first: the panel edits the calls of the last run")?;
    let (mut cur, mut was) = (app.ui.script.text.clone(), ran);
    let mut fields = serde_json::Map::new();
    for f in ["text", "voice", "rate"] {
        if let Some(v) = p.get(f) {
            cur = sync::write_back(&cur, &was, line, f, v)?;
            was = sync::write_back(&was, &was, line, f, v)?;
            fields.insert(f.to_string(), v.clone());
        }
    }
    if fields.is_empty() {
        return Err("give text, voice or rate".into());
    }
    app.ui.script.text = cur;
    app.ui.script.dirty = true;
    app.script.edited_at = Some(crate::now_ms());
    app.script.ran_text = Some(was);
    app.narration.pending.entry(n - 1).or_default().extend(fields.clone());
    Ok(
        json!({"written": true, "line": line, "fields": fields, "note": "the Script panel's text was edited at that call: run the script to hear the change"}),
    )
}

/// `narration.script.move`: a panel line becomes a voiceover in the script, around the statement of the segment it
/// is pinned to (or the one it starts in), and leaves the panel.
pub fn script_move(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let id = p.get("id").and_then(Value::as_u64).ok_or("id: a panel line")?;
    let asm = app.narration.asm.clone();
    let line = asm.narration.line(id).ok_or("no such line")?.clone();
    let c = asm.clip(Source::Line(id)).ok_or("the line isn't placed yet")?;
    let seg = match c.pin {
        Some((splinx_doc::narration::PinKind::Segment, i)) => Some(i),
        _ => asm.segments_out.iter().position(|s| s.start <= c.start + 1e-6 && c.start < s.end),
    }
    .ok_or("no segment of the animation to put it at")?;
    let at =
        app.script.timeline.segments.get(seg).and_then(|s| s.line).ok_or("the run didn't record that segment's line in the script (run it again)")?
            as usize;
    if app.script.ran_text.as_deref() != Some(app.ui.script.text.as_str()) {
        return Err("the script changed since it ran: run it again, then move the line".into());
    }
    let word = line.pin.as_ref().and_then(|p| p.word.as_ref()).filter(|w| !w.lost).map(|w| w.text.clone());
    let voice = line.voice.clone();
    let out = sync::insert_voiceover(&app.ui.script.text, at, &line.text, voice.as_deref(), line.rate, word.as_deref())?;
    app.ui.script.text = out;
    app.ui.script.dirty = true;
    app.script.edited_at = Some(crate::now_ms());
    // the lines of the run no longer match the text: further edits wait for the next run
    app.script.ran_text = None;
    run(app, "narration.remove", json!({"ids": [id]}))?;
    Ok(json!({"moved": true, "line": at, "note": "a voiceover block was written into the Script panel at that segment: run the script to hear it"}))
}

pub(crate) fn source_json(s: Source) -> Value {
    match s {
        Source::Line(id) => json!({"line": id}),
        Source::Script(i) => json!({"script": i + 1}),
        Source::Effect(id) => json!({"effect": id}),
    }
}

pub(crate) fn source_of(p: &Value) -> Option<Source> {
    if let Some(e) = p.get("effect").and_then(Value::as_u64) {
        return Some(Source::Effect(e));
    }
    match (p.get("line").or_else(|| p.get("id")).and_then(Value::as_u64), p.get("script").and_then(Value::as_u64)) {
        (Some(id), _) => Some(Source::Line(id)),
        (None, Some(i)) if i >= 1 => Some(Source::Script(i as usize - 1)),
        _ => None,
    }
}

/// `narration.status`.
pub fn status(app: &SplinxApp) -> Value {
    let asm = &app.narration.asm;
    let status_name = |s: &Status| match s {
        Status::Made => "made",
        Status::Making => "making",
        Status::Stale => "stale",
        Status::Failed(_) => "failed",
    };
    let clip = |c: &assemble::Clip| {
        let words = c.text.as_deref().map_or(0, |t| t.split_whitespace().count());
        let seconds = c.end - c.start;
        let voice = match c.source {
            Source::Line(id) => asm.narration.line(id).map(|l| asm.narration.voice_of(l).to_string()),
            Source::Script(_) | Source::Effect(_) => None,
        };
        json!({
            "words": words,
            "wpm": if words > 0 && seconds > 0.0 { json!((words as f64 * 60.0 / seconds * 10.0).round() / 10.0) } else { Value::Null },
            "voice": voice,
            "source": source_json(c.source),
            "track": c.track.id(),
            "label": c.label,
            "start": c.start,
            "end": c.end,
            "tempo": c.tempo,
            "status": status_name(&c.status),
            "error": if let Status::Failed(e) = &c.status { Some(e.clone()) } else { None },
            "measured": c.measured,
            "path": c.path,
            "pinned": c.pin.map(|(k, i)| json!({"kind": if k == splinx_doc::narration::PinKind::Segment { "segment" } else { "scene" }, "index": i + 1})),
            "overflow": c.overflow,
            "lost": c.lost,
            "anchor": c.anchor.map(|(i, lost)| json!({"word": i, "text": c.text.as_deref().and_then(|t| t.split_whitespace().nth(i)), "lost": lost})),
            "timed": c.timed_words().is_some(),
            "fromScript": matches!(c.source, Source::Script(_)),
        })
    };
    json!({
        "doc": asm.doc,
        "length": asm.length,
        "animation": asm.anim_length,
        "held": asm.map.total(),
        "clips": asm.clips.iter().map(clip).collect::<Vec<_>>(),
        "captions": asm.cues.iter().map(|q| {
            let cps = q.cue.cps();
            json!({
                "start": q.cue.start, "end": q.cue.end, "text": q.cue.text, "source": source_json(q.source), "cue": q.index,
                "edited": q.edited, "cps": (cps * 10.0).round() / 10.0, "tooFast": cps > asm.narration.captions.style.max_cps,
            })
        }).collect::<Vec<_>>(),
        "captionStyle": serde_json::to_value(&asm.narration.captions.style).unwrap_or(Value::Null),
        "music": serde_json::to_value(asm.narration.music).unwrap_or(Value::Null),
        "segments": asm.segments_out.iter().map(|s| json!({"label": s.label, "start": s.start, "end": s.end, "held": s.held})).collect::<Vec<_>>(),
        "playhead": playhead(app),
        "playing": app.narration.audio.driving,
        "selected": app.narration.view.selected.map(source_json),
        "making": app.narration.speech.pending.len(),
        "device": app.narration.audio.device,
        "speakers": app.narration.audio.has_device(),
        "tracksOpen": app.narration.view.open,
        "solo": Track::ALL.iter().filter(|t| app.narration.view.solo[t.index()]).map(|t| t.id()).collect::<Vec<_>>(),
        "loop": app.narration.view.loop_range.map(|(a, b)| json!([a, b])),
    })
}

/// The panel's narration for an export: its lines' sounds at their places (`sound`: for a format with sound), the
/// holds, the tracks' levels, the music bed's loop and fade, and the captions (`captions`: `track`, `burn` or
/// `none`) as the timeline shows them (cues with their word timing, hand edits included, and the style). None: no
/// panel narration and nothing that changes the script's own. Lines not made yet are an error: the export would
/// leave them out.
pub fn export_spec(app: &SplinxApp, sound: bool, captions: &str) -> Result<Option<Value>, String> {
    let asm = &app.narration.asm;
    let lines: Vec<&assemble::Clip> = asm.clips.iter().filter(|c| matches!(c.source, Source::Line(_))).collect();
    let n = &asm.narration;
    // the captions as the timeline flows them (also the script's voiceovers'), so the video's match what was seen
    let plain = asm.cues.is_empty() && n.captions.is_default() && n.music == splinx_doc::narration::Music::default() && captions == "track";
    if lines.is_empty() && n.holds.is_empty() && n.tracks.is_default() && plain {
        return Ok(None);
    }
    let lines: Vec<&assemble::Clip> = if sound { lines } else { Vec::new() };
    let missing = lines.iter().filter(|c| c.status != Status::Made).count();
    if missing > 0 {
        return Err(format!("{missing} narration line(s) aren't made yet: wait for them (Window › Narration) or delete them"));
    }
    let clips: Vec<Value> = lines
        .iter()
        .filter_map(|c| Some(json!({"path": c.path.as_ref()?, "start": c.start, "text": c.text, "volume": c.volume, "tempo": c.tempo})))
        .collect();
    let cues: Vec<Value> = asm
        .cues
        .iter()
        .map(|q| {
            let words: Vec<Value> = q.cue.words.iter().map(|w| json!({"text": w.text, "start": w.start, "end": w.end})).collect();
            json!({"start": q.cue.start, "end": q.cue.end, "text": q.cue.text, "words": words})
        })
        .collect();
    // the soundtrack as the app mixes it (ducking, envelopes, cleaned takes, effects, the loudness target):
    // rendered in the background; the export waits for the file
    let mixdown = if sound && !asm.clips.is_empty() {
        match render::program(app) {
            Ok(_) => {
                let path = std::env::temp_dir().join(format!("splinx-mixdown-{}.wav", crate::now_ms() as u64)).to_string_lossy().into_owned();
                render::write_mixdown(app, &path)?;
                Some(path)
            }
            Err(e) if e.contains("loading") => return Err(e),
            Err(_) => None,
        }
    } else {
        None
    };
    Ok(Some(json!({
        "mixdown": mixdown,
        "clips": clips,
        "holds": n.holds.iter().map(|h| json!({"segment": h.segment, "occurrence": h.occurrence, "seconds": h.seconds})).collect::<Vec<_>>(),
        "tracks": serde_json::to_value(n.tracks).unwrap_or(Value::Null),
        "music": serde_json::to_value(n.music).unwrap_or(Value::Null),
        "captions": {"cues": cues, "style": serde_json::to_value(&n.captions.style).unwrap_or(Value::Null), "mode": captions,
            "language": if n.captions.language.is_empty() { "en" } else { n.captions.language.as_str() }},
        "chapters": asm.chapters.iter().map(|c| json!({"start": c.t, "title": c.title})).collect::<Vec<_>>(),
    })))
}

/// The app's `narration.*` commands; `None` for other ids.
pub fn command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    Some(match id {
        "narration.status" => Ok(status(app)),
        "narration.record.start" => match p.get("id").or_else(|| p.get("line")).and_then(Value::as_u64) {
            Some(id) => {
                if let Some(c) = p.get("countIn").and_then(Value::as_bool) {
                    app.narration.record.no_count_in = !c;
                }
                record::start(app, id)
            }
            None => Err("id: the line to record (narration.list)".into()),
        },
        "narration.record.stop" => record::stop(app, p.get("keep").and_then(Value::as_bool).unwrap_or(true)),
        "narration.record.status" => Ok(record::status(app)),
        "narration.loudness" => render::loudness(app, p),
        "narration.plan" => review::plan(app, p),
        "narration.review" => Ok(review::review(app)),
        "narration.script.edit" => script_edit(app, p),
        "narration.script.move" => script_move(app, p),
        "narration.chapters" => {
            let asm = &app.narration.asm;
            let named = !asm.narration.chapters.is_empty();
            let list: Vec<Value> = asm
                .chapters
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let end = asm.chapters.get(i + 1).map_or(asm.length, |n| n.t);
                    json!({"id": c.id, "start": c.t, "end": end, "title": c.title})
                })
                .collect();
            Ok(json!({"chapters": list, "from": if named { "named" } else { "scenes" }}))
        }
        "narration.stems" => match p.get("folder").and_then(Value::as_str).filter(|f| !f.is_empty()) {
            Some(f) => render::write_stems(app, f),
            None => Err("folder: where to write voice.wav, effects.wav, music.wav and mix.wav".into()),
        },
        "narration.effects" => Ok(
            json!({"builtin": splinx_audio::sfx::LIBRARY.iter().map(|(id, label, what)| json!({"sound": format!("builtin:{id}"), "label": label, "for": what, "seconds": splinx_audio::sfx::seconds(id)})).collect::<Vec<_>>()}),
        ),
        "narration.inputs" => {
            if p.get("refresh").and_then(Value::as_bool) == Some(true) {
                app.narration.record.inputs = None;
            }
            let (all, default) = record::inputs(app);
            if let Some(v) = p.get("use") {
                app.narration.record.device = v.as_str().filter(|n| !n.is_empty()).map(str::to_string);
            }
            Ok(json!({"inputs": all, "default": default, "using": app.narration.record.device}))
        }
        "narration.words" => words_json(app, p),
        "narration.lexicon.add" | "narration.lexicon.remove" if p.get("scope").and_then(Value::as_str) == Some("global") => {
            global_lexicon(app, id, p)
        }
        "narration.lexicon.list" => {
            app.narration.lexicon.ensure();
            let all = |v: &[splinx_doc::narration::Respelling]| serde_json::to_value(v).unwrap_or(Value::Null);
            Ok(json!({"lexicon": all(&app.narration.asm.narration.lexicon), "global": all(&app.narration.lexicon.entries)}))
        }
        "narration.lexicon.test" => {
            let Some(text) = p.get("text").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) else {
                return Some(Err("text: the word or sentence to hear".into()));
            };
            let voice = p.get("voice").and_then(Value::as_str).map(str::to_string);
            // with ipa: the text read with those phonemes, before any entry
            let first = p.get("ipa").and_then(Value::as_str).filter(|i| !i.trim().is_empty()).map(|i| json!({"written": text, "ipa": i.trim()}));
            Ok(test_speak_with(app, text, voice, first))
        }
        "narration.lexicon.record" => pronounce::start(app, p),
        "narration.lexicon.stop" => pronounce::stop(app, p.get("keep").and_then(Value::as_bool).unwrap_or(true)),
        "narration.lexicon.review" => pronounce::review(app, p),
        "narration.lexicon.keep" => pronounce::keep(app, p),
        "narration.lexicon.discard" => Ok(pronounce::discard(app)),
        "narration.caption.export" => caption_export(app, p),
        "narration.voices" => {
            app.narration.speech.list_system_voices();
            let neural: Vec<Value> = speech::KOKORO_VOICES.iter().map(|v| json!({"id": v, "description": speech::describe(v)})).collect();
            Ok(json!({
                "neural": neural,
                "system": app.narration.speech.system_voices,
                "listingSystem": app.narration.speech.system_voices.is_empty(),
                "default": "af_heart",
                "narrator": {"voice": app.narration.asm.narration.voice, "rate": app.narration.asm.narration.rate},
            }))
        }
        "narration.generate" => {
            let only: Option<Vec<u64>> = p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect());
            let n = make_missing(app, true, only.as_deref());
            Ok(json!({"queued": n, "making": app.narration.speech.pending.len()}))
        }
        "narration.select" => {
            let s = source_of(p);
            select(app, s);
            Ok(json!({"selected": s.map(source_json)}))
        }
        "narration.play" => match source_of(p) {
            Some(s) => play_clip(app, s),
            None => Err("line: a line's id, or script: a script sound's number (narration.status)".into()),
        },
        "narration.tracks" => {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.narration.view.open);
            app.narration.view.open = on;
            if on {
                app.narration.view.fit = true;
            }
            Ok(json!({"open": on}))
        }
        "narration.view" => {
            let v = &mut app.narration.view;
            if p.get("fit").and_then(Value::as_bool) == Some(true) {
                v.fit = true;
            }
            if let Some(z) = p.get("zoom").and_then(Value::as_f64).filter(|z| z.is_finite()) {
                v.zoom = z.clamp(tracks::MIN_ZOOM, tracks::MAX_ZOOM);
                v.fit = false;
            }
            if let Some(s) = p.get("scroll").and_then(Value::as_f64).filter(|s| s.is_finite()) {
                v.scroll = s.max(0.0);
                v.fit = false;
            }
            if let Some(s) = p.get("snap").and_then(Value::as_bool) {
                v.snap = s;
            }
            if let Some(c) = p.get("captions").and_then(Value::as_bool) {
                v.captions = c;
            }
            match p.get("show").and_then(Value::as_str) {
                Some(s @ ("captions" | "pronunciation" | "mix")) => v.show = Some(s.to_string()),
                Some(s) => return Some(Err(format!("show: captions, pronunciation or mix, not {s:?}"))),
                None => {}
            }
            if let Some(h) = p.get("height").and_then(Value::as_f64).filter(|h| h.is_finite()) {
                v.height = (h as f32).clamp(tracks::MIN_HEIGHT, tracks::MAX_HEIGHT);
            }
            if let Some(c) = p.get("collapse").and_then(Value::as_object) {
                for (k, on) in c {
                    let i = match k.as_str() {
                        "narration" => 0,
                        "sound" => 1,
                        "music" => 2,
                        "captions" => 3,
                        _ => continue,
                    };
                    v.collapsed[i] = on.as_bool().unwrap_or(false);
                }
            }
            Ok(json!({"zoom": v.zoom, "scroll": v.scroll, "snap": v.snap, "height": v.height, "collapsed": v.collapsed, "captions": v.captions}))
        }
        "narration.solo" => match p.get("track").and_then(Value::as_str).and_then(Track::parse) {
            Some(t) => {
                let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.narration.view.solo[t.index()]);
                app.narration.view.solo[t.index()] = on;
                Ok(json!({"track": t.id(), "solo": on}))
            }
            None => Err("track: narration, sound or music".into()),
        },
        "narration.loop" => {
            let range = match (p.get("from").and_then(Value::as_f64), p.get("to").and_then(Value::as_f64)) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() && b > a && a >= 0.0 => Some((a, b)),
                (None, None) => None,
                _ => return Some(Err("from and to: output seconds, from before to (neither: no loop range)".into())),
            };
            app.narration.view.loop_range = range;
            if range.is_some() {
                app.script.timeline.looping = true;
            }
            Ok(json!({"loop": range.map(|(a, b)| json!([a, b]))}))
        }
        _ => return None,
    })
}
