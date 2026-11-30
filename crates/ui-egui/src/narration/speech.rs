//! Making the lines' sounds: the same voices and the same cache as `sx.voiceover(text=…)`.
//!
//! Each line's sound is made by the Python package's `splinx.anim.speech.speak` (the neural Kokoro voice when
//! `splinx[voice]` is installed, else the system's), in a background process the Script panel's Python runs: one
//! process takes a batch of lines on its standard input and answers each with the path of its sound in the speech
//! cache. A line made before (by a script or the panel) is found in the cache at once; only new or changed lines
//! are spoken. Nothing runs on the user interface's thread.
//!
//! Sounds are known by the line's signature (its voice, rate and text, [`splinx_doc::narration::Narration::signature`])
//! and the pronunciations in force: editing a line or a pronunciation changes its key, so its old sound no longer
//! counts (stale) and the new one is made.
//!
//! **Word timing.** Each answer carries when each written word is spoken ([`Words`]): exact from the neural voice (its
//! phonemes' durations), found by forced alignment (`splinx-cli align`) for the system's voices and for recordings,
//! which are sent as `align` jobs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;
use splinx_doc::captions::Word;

use crate::script::PythonCommand;

/// The Kokoro v1.0 voices (`<language><f|m>_<name>`): American and British English first.
pub const KOKORO_VOICES: &[&str] = &[
    "af_heart",
    "af_bella",
    "af_nicole",
    "af_aoede",
    "af_kore",
    "af_sarah",
    "af_nova",
    "af_sky",
    "af_alloy",
    "af_jessica",
    "af_river",
    "am_michael",
    "am_fenrir",
    "am_puck",
    "am_echo",
    "am_eric",
    "am_liam",
    "am_onyx",
    "am_santa",
    "am_adam",
    "bf_emma",
    "bf_isabella",
    "bf_alice",
    "bf_lily",
    "bm_george",
    "bm_fable",
    "bm_lewis",
    "bm_daniel",
    "ef_dora",
    "em_alex",
    "ff_siwis",
    "hf_alpha",
    "hm_omega",
    "if_sara",
    "im_nicola",
    "jf_alpha",
    "jm_kumo",
    "pf_dora",
    "pm_alex",
    "zf_xiaobei",
    "zm_yunjian",
];

/// What a Kokoro voice is: "American English, female".
pub fn describe(voice: &str) -> String {
    let mut c = voice.chars();
    let lang = match c.next() {
        Some('a') => "American English",
        Some('b') => "British English",
        Some('e') => "Spanish",
        Some('f') => "French",
        Some('h') => "Hindi",
        Some('i') => "Italian",
        Some('j') => "Japanese",
        Some('p') => "Brazilian Portuguese",
        Some('z') => "Mandarin",
        _ => return tl!("System voice").to_string(),
    };
    let who = match c.next() {
        Some('f') => tl!("female"),
        Some('m') => tl!("male"),
        _ => return tl!("System voice").to_string(),
    };
    format!("{lang}, {who}")
}

/// Is `voice` a Kokoro voice's name?
pub fn is_neural(voice: &str) -> bool {
    KOKORO_VOICES.contains(&voice)
}

/// The Python run for a batch: each standard-input line `{key, text, voice, rate, lexicon}` (or `{key, text, align}`:
/// find the words of `text` in the recording at `align`) answered on standard output with `{key, path, words}` or
/// `{key, error}`.
pub const SPEAK_CODE: &str = r#"
import json, sys
from splinx.anim import speech
for raw in sys.stdin:
    job = json.loads(raw)
    try:
        if job.get("align"):
            path = job["align"]
            ws = job["text"].split()
            times = speech.align(path, ws, job.get("start"), job.get("end")) or []
            words = [{"text": w, "start": a, "end": b} for w, (a, b) in zip(ws, times)]
        else:
            path = speech.speak(job["text"], job.get("voice") or None, job.get("rate"), lexicon=job.get("lexicon"))
            words = speech.words(path)
        print(json.dumps({"key": job["key"], "path": path, "words": words}), flush=True)
    except Exception as e:
        print(json.dumps({"key": job["key"], "error": f"{type(e).__name__}: {e}"}), flush=True)
"#;

/// One line to make.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub key: String,
    pub text: String,
    pub voice: Option<String>,
    pub rate: Option<f64>,
    /// The pronunciations in force (a JSON list; null: the Python's own `$SPLINX_LEXICON`).
    pub lexicon: Value,
    /// A recording to find the words of `text` in (no sound made), and the part of it to look in.
    pub align: Option<String>,
    pub range: Option<(f64, f64)>,
}

impl Job {
    /// A line to speak.
    pub fn speak(key: String, text: String, voice: Option<String>, rate: Option<f64>, lexicon: Value) -> Job {
        Job { key, text, voice, rate, lexicon, align: None, range: None }
    }

    /// Find the words of `text` in the recording at `path`.
    pub fn align(path: &str, text: &str) -> Job {
        Job::align_in(path, text, None)
    }

    /// Find the words of `text` in `range` (seconds) of the recording only: a take's speech after trimming.
    pub fn align_in(path: &str, text: &str, range: Option<(f64, f64)>) -> Job {
        Job {
            key: align_key_in(path, text, range),
            text: text.to_string(),
            voice: None,
            rate: None,
            lexicon: Value::Null,
            align: Some(path.to_string()),
            range,
        }
    }
}

/// The key of a recording's word timing.
pub fn align_key(path: &str, text: &str) -> String {
    align_key_in(path, text, None)
}

/// The key of a recording's word timing within `range`.
pub fn align_key_in(path: &str, text: &str, range: Option<(f64, f64)>) -> String {
    match range {
        Some((a, b)) => format!("align|{path}|{a:.3}-{b:.3}|{text}"),
        None => format!("align|{path}|{text}"),
    }
}

/// When each written word of a sound is spoken (seconds into its file) and, for a respelled word, what was said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub list: Vec<Word>,
    pub spoken: Vec<Option<String>>,
}

impl Words {
    /// From the answer's `[{text, start, end, spoken?}]` (none when empty or malformed).
    pub fn parse(v: &Value) -> Option<Words> {
        let a = v.as_array()?;
        let mut w = Words::default();
        for x in a {
            let text = x.get("text").and_then(Value::as_str)?.to_string();
            let start = x.get("start").and_then(Value::as_f64).filter(|t| t.is_finite())?;
            let end = x.get("end").and_then(Value::as_f64).filter(|t| t.is_finite())?.max(start);
            w.spoken.push(x.get("spoken").and_then(Value::as_str).map(str::to_string));
            w.list.push(Word { text, start, end });
        }
        (!w.list.is_empty()).then_some(w)
    }

    /// The words of `text` (whitespace-separated) are these.
    pub fn fits(&self, text: &str) -> bool {
        text.split_whitespace().count() == self.list.len()
    }
}

/// A worker's answer: the sound's file and its words, or why it failed.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
type Answer = (String, Result<(String, Option<Words>), String>);

/// The lines' sounds: what is made, what is being made, what failed.
#[derive(Default)]
pub struct Speech {
    /// Signature → sound file.
    pub made: HashMap<String, String>,
    /// Signatures being made (or queued).
    pub pending: HashSet<String>,
    /// Signature → why it failed.
    pub failed: HashMap<String, String>,
    /// Signature (or [`align_key`]) → its words' timing.
    pub words: HashMap<String, Arc<Words>>,
    /// Bumped whenever `made` changes.
    pub generation: u64,
    /// The system's voices (listed once, off the user interface's thread).
    pub system_voices: Vec<String>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<Sender<(PythonCommand, Vec<Job>)>>,
    #[cfg(not(target_arch = "wasm32"))]
    results: Option<Receiver<Answer>>,
    #[cfg(not(target_arch = "wasm32"))]
    voices_rx: Option<Receiver<Vec<String>>>,
}

impl Speech {
    /// The state of `key`'s sound: made (its path), being made, failed or stale.
    pub fn status(&self, key: &str) -> (super::assemble::Status, Option<String>) {
        use super::assemble::Status;
        if let Some(p) = self.made.get(key) {
            return (Status::Made, Some(p.clone()));
        }
        if self.pending.contains(key) {
            return (Status::Making, None);
        }
        match self.failed.get(key) {
            Some(e) => (Status::Failed(e.clone()), None),
            None => (Status::Stale, None),
        }
    }

    /// Record a sound made outside the worker (tests, a recording).
    pub fn insert(&mut self, key: &str, path: &str) {
        self.made.insert(key.to_string(), path.to_string());
        self.pending.remove(key);
        self.failed.remove(key);
        self.generation += 1;
    }

    /// Forget `key`'s sound (its file is gone): it is made again.
    pub fn forget(&mut self, key: &str) {
        if self.made.remove(key).is_some() {
            self.generation += 1;
        }
    }

    /// Make these lines (those not made, pending or failed already; `force`: failed ones again too).
    pub fn request(&mut self, jobs: Vec<Job>, python: Option<PythonCommand>, force: bool) -> usize {
        let jobs: Vec<Job> = jobs
            .into_iter()
            .filter(|j| {
                !self.made.contains_key(&j.key)
                    && !self.words.contains_key(&j.key)
                    && !self.pending.contains(&j.key)
                    && (force || !self.failed.contains_key(&j.key))
            })
            .collect();
        if jobs.is_empty() {
            return 0;
        }
        let n = jobs.len();
        for j in &jobs {
            self.failed.remove(&j.key);
            self.pending.insert(j.key.clone());
        }
        match python {
            Some(py) => self.send(py, jobs),
            None => {
                for j in jobs {
                    self.pending.remove(&j.key);
                    self.failed.insert(j.key, tl!("Narration is made with the Script panel's Python, in the desktop app.").to_string());
                }
            }
        }
        n
    }

    #[cfg(target_arch = "wasm32")]
    fn send(&mut self, _py: PythonCommand, jobs: Vec<Job>) {
        for j in jobs {
            self.pending.remove(&j.key);
            self.failed.insert(j.key, tl!("Narration is made in the desktop app.").to_string());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_worker(&mut self) {
        let (tx, rx) = channel::<(PythonCommand, Vec<Job>)>();
        let (rtx, rrx) = channel();
        let spawned = std::thread::Builder::new().name("splinx-narration".into()).spawn(move || worker(rx, rtx));
        if spawned.is_ok() {
            self.worker = Some(tx);
            self.results = Some(rrx);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn send(&mut self, py: PythonCommand, jobs: Vec<Job>) {
        if self.worker.is_none() {
            self.start_worker();
        }
        let mut failed = match &self.worker {
            Some(tx) => tx.send((py.clone(), jobs.clone())).is_err(),
            None => true,
        };
        if failed {
            // the worker ended (it never should): a new one, at once
            self.worker = None;
            self.results = None;
            self.start_worker();
            failed = self.worker.as_ref().is_none_or(|tx| tx.send((py, jobs.clone())).is_err());
        }
        if failed {
            self.worker = None;
            for j in jobs {
                self.pending.remove(&j.key);
                self.failed.insert(j.key, "couldn't start making narration".into());
            }
        }
    }

    /// Take what the worker has made. True when anything changed.
    pub fn poll(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut changed = false;
            if let Some(rx) = &self.results {
                while let Ok((key, r)) = rx.try_recv() {
                    self.pending.remove(&key);
                    match r {
                        Ok((path, words)) => {
                            let found = words.is_some();
                            if let Some(w) = words {
                                self.words.insert(key.clone(), Arc::new(w));
                            }
                            if !key.starts_with("align|") {
                                self.made.insert(key, path);
                            } else if !found {
                                self.failed.insert(key, "couldn't find the words in the recording".into());
                            }
                            self.generation += 1;
                        }
                        Err(e) => {
                            self.failed.insert(key, e);
                        }
                    }
                    changed = true;
                }
            }
            if let Some(rx) = &self.voices_rx
                && let Ok(v) = rx.try_recv()
            {
                self.system_voices = v;
                self.voices_rx = None;
                changed = true;
            }
            changed
        }
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// List the system's voices in the background (once).
    pub fn list_system_voices(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.voices_rx.is_some() || !self.system_voices.is_empty() {
                return;
            }
            let (tx, rx) = channel();
            if std::thread::Builder::new().name("splinx-voices".into()).spawn(move || drop(tx.send(splinx_voice::system::voices()))).is_ok() {
                self.voices_rx = Some(rx);
            }
        }
    }

    /// Busy making lines.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// The worker: one Python process per batch, its answers passed on as they come. Lines that fail because that
/// Python lacks the neural voice's package are tried again with Splinx's own environment
/// ([`super::fallback_python`]) when it is there; still failing, the error says which Python it was.
#[cfg(not(target_arch = "wasm32"))]
fn worker(rx: Receiver<(PythonCommand, Vec<Job>)>, tx: Sender<Answer>) {
    while let Ok((py, mut jobs)) = rx.recv() {
        // everything queued meanwhile goes into the same process
        while let Ok((_, more)) = rx.try_recv() {
            jobs.extend(more);
        }
        let mut answers = run_batch(&py, &jobs);
        let missing: Vec<Job> = jobs
            .iter()
            .filter(|j| answers.iter().any(|(k, r)| k == &j.key && matches!(r, Err(e) if super::lacks_voice_package(e))))
            .cloned()
            .collect();
        if !missing.is_empty() {
            let again = super::fallback_python(&py).map(|fb| run_batch(&fb, &missing)).unwrap_or_default();
            for (key, r) in answers.iter_mut() {
                if !matches!(r, Err(e) if super::lacks_voice_package(e)) {
                    continue;
                }
                *r = match again.iter().find(|(k, _)| k == key) {
                    Some((_, ok @ Ok(_))) => ok.clone(),
                    _ => Err(super::explain_missing_voice(&py)),
                };
            }
        }
        for a in answers {
            if tx.send(a).is_err() {
                return;
            }
        }
    }
}

/// Run `jobs` in one process of `py`: an answer for each job (a job without one fails with Python's last words).
#[cfg(not(target_arch = "wasm32"))]
fn run_batch(py: &PythonCommand, jobs: &[Job]) -> Vec<Answer> {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(&py.program);
    cmd.args(&py.args).arg("-c").arg(SPEAK_CODE).envs(py.env.iter().map(|(k, v)| (k, v)));
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let fail_all = |why: &str| jobs.iter().map(|j| (j.key.clone(), Err(why.to_string()))).collect::<Vec<Answer>>();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail_all(&format!("couldn't run Python ({}): {e}", py.program)),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let mut body = String::new();
        for j in jobs {
            body.push_str(
                &json!({"key": j.key, "text": j.text, "voice": j.voice, "rate": j.rate, "lexicon": j.lexicon, "align": j.align, "start": j.range.map(|r| r.0), "end": j.range.map(|r| r.1)}).to_string(),
            );
            body.push('\n');
        }
        // a failure to write shows as answers missing below
        let _ = stdin.write_all(body.as_bytes());
    }
    let mut answers: Vec<Answer> = Vec::new();
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            let Some(key) = v.get("key").and_then(Value::as_str) else { continue };
            let r = match (v.get("path").and_then(Value::as_str), v.get("error").and_then(Value::as_str)) {
                (Some(p), _) => Ok((p.to_string(), v.get("words").and_then(Words::parse))),
                (None, Some(e)) => Err(e.to_string()),
                _ => Err("no answer".to_string()),
            };
            answers.push((key.to_string(), r));
        }
    }
    let err = child.stderr.take().map(|mut e| {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut e, &mut s);
        s
    });
    let _ = child.wait();
    let why = err.as_deref().and_then(|e| e.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("Python ended without an answer").to_string();
    for j in jobs {
        if !answers.iter().any(|(k, _)| k == &j.key) {
            answers.push((j.key.clone(), Err(why.clone())));
        }
    }
    answers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::narration::assemble::Status;

    #[test]
    fn uv_gets_the_voice_packages_and_a_missing_package_says_which_python() {
        let uv = PythonCommand {
            program: "/opt/homebrew/bin/uv".into(),
            args: ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"].map(String::from).to_vec(),
            env: vec![],
        };
        let v = super::super::with_voice_packages(uv.clone());
        let at = |a: &str| v.args.iter().position(|x| x == a).unwrap();
        assert!(at("kokoro-onnx>=0.6.1") < at("python") && v.args[at("kokoro-onnx>=0.6.1") - 1] == "--with", "{:?}", v.args);
        assert_eq!(v.args.last().map(String::as_str), Some("python"));
        let plain = PythonCommand { program: "/usr/bin/python3".into(), args: vec![], env: vec![] };
        assert_eq!(super::super::with_voice_packages(plain.clone()), plain, "a Python of its own is left as it is");
        assert!(super::super::lacks_voice_package("RuntimeError: the neural voice needs its package: pip install \"splinx[voice]\""));
        assert!(super::super::lacks_voice_package("ModuleNotFoundError: No module named 'onnxruntime'"));
        assert!(!super::super::lacks_voice_package("ModuleNotFoundError: No module named 'splinx'"));
        let why = super::super::explain_missing_voice(&plain);
        assert!(why.contains("/usr/bin/python3") && why.contains("-m pip install \"splinx[voice]\""), "{why}");
        assert!(super::super::explain_missing_voice(&uv).contains("uv (/opt/homebrew/bin/uv)"));
    }

    /// A Python without the voice's package (a shell answering as Python would) fails each line with an error that
    /// names it; asked again, a worker is there to do it.
    #[cfg(unix)]
    #[test]
    fn a_line_without_the_voice_package_names_the_python_and_can_be_tried_again() {
        let answer = r#"cat >/dev/null; echo '{"key": "k1", "error": "RuntimeError: the neural voice needs its package: pip install x"}'"#;
        // the retry with Splinx's own Python environment (when this machine has one) gets an empty cache of its own and
        // no network: it can't find the line already made in the real cache, nor download the voice, so it fails too
        let cache = std::env::temp_dir().join(format!("splinx-voice-test-{}", std::process::id()));
        let env = vec![
            ("SPLINX_CACHE_DIR".to_string(), cache.to_string_lossy().into_owned()),
            ("https_proxy".to_string(), "http://127.0.0.1:9".to_string()),
            ("HTTPS_PROXY".to_string(), "http://127.0.0.1:9".to_string()),
            ("no_proxy".to_string(), String::new()),
            ("NO_PROXY".to_string(), String::new()),
        ];
        let py = PythonCommand { program: "/bin/sh".into(), args: vec!["-c".into(), answer.into(), "sh".into()], env };
        let mut s = Speech::default();
        let job = Job::speak("k1".into(), "Hello.".into(), Some("af_heart".into()), None, Value::Null);
        let settle = |s: &mut Speech| {
            let t0 = std::time::Instant::now();
            while s.pending.contains("k1") && t0.elapsed().as_secs() < 20 {
                std::thread::sleep(std::time::Duration::from_millis(20));
                s.poll();
            }
        };
        assert_eq!(s.request(vec![job.clone()], Some(py.clone()), false), 1);
        settle(&mut s);
        let Status::Failed(e) = s.status("k1").0 else { panic!("{:?}", s.status("k1")) };
        assert!(e.contains("/bin/sh") && e.contains("pip install"), "{e}");
        // Try again: the worker takes it, even after the old one was dropped
        s.worker = None;
        assert_eq!(s.request(vec![job], Some(py), true), 1);
        settle(&mut s);
        assert!(matches!(s.status("k1").0, Status::Failed(_)));
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn sounds_are_known_by_signature_and_failures_are_kept() {
        let mut s = Speech::default();
        let job = |k: &str| Job::speak(k.into(), "x".into(), None, None, Value::Null);
        // no Python: each line fails with a reason, once (asked again, nothing is retried unless forced)
        assert_eq!(s.request(vec![job("a")], None, false), 1);
        assert!(matches!(s.status("a").0, Status::Failed(_)));
        assert_eq!(s.request(vec![job("a")], None, false), 0);
        s.insert("a", "/tmp/a.wav");
        assert_eq!(s.status("a"), (Status::Made, Some("/tmp/a.wav".into())));
        assert_eq!(s.status("b").0, Status::Stale);
        s.forget("a");
        assert_eq!(s.status("a").0, Status::Stale);
        assert_eq!(describe("bm_george"), "British English, male");
        assert!(is_neural("af_heart") && !is_neural("Samantha"));
        // an answer's words: respelled ones keep what was said
        let w = Words::parse(
            &serde_json::json!([{"text": "DDPM", "start": 0.1, "end": 0.6, "spoken": "D D P M"}, {"text": "works.", "start": 0.62, "end": 0.9}]),
        )
        .unwrap_or_default();
        assert_eq!(w.list.len(), 2);
        assert_eq!(w.spoken[0].as_deref(), Some("D D P M"));
        assert!(w.fits("DDPM works.") && !w.fits("DDPM"));
        assert!(Words::parse(&serde_json::json!([{"text": "x"}])).is_none());
        assert_eq!(Job::align("/r.wav", "hi there").key, "align|/r.wav|hi there");
    }
}
