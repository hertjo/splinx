//! Reading a reply aloud as it streams in: sentences go to a thread that makes each one's sound (the computer's voice
//! or a cloud's) and queues it to play, the next made while the last plays. [`Speaker::stop`] silences it at once and
//! drops what was still to come (sound made for an earlier reply is thrown away when it arrives).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use crate::audio::PlayQueue;
use crate::text::Sentences;
use crate::{Pcm, Talk};

enum Job {
    /// Say this, for reply number `turn`.
    Say(u64, String),
}

/// A voice reading replies.
pub struct Speaker {
    tx: Sender<Job>,
    queue: PlayQueue,
    sentences: Sentences,
    /// The reply being read, counted (bumped by [`Speaker::stop`]).
    turn: Arc<AtomicU64>,
    /// The sentence playing or about to (for a caption), and the last error.
    pub status: Arc<Mutex<Status>>,
}

/// What a [`Speaker`] is doing.
#[derive(Clone, Debug, Default)]
pub struct Status {
    /// The sentence being said (empty when quiet).
    pub saying: String,
    /// Sentences waiting to be made.
    pub waiting: usize,
    pub error: Option<String>,
}

impl Speaker {
    /// A speaker in `talk`'s voice playing into `queue`.
    pub fn new(talk: Talk, queue: PlayQueue) -> Speaker {
        let (tx, rx) = channel();
        let turn = Arc::new(AtomicU64::new(0));
        let status = Arc::new(Mutex::new(Status::default()));
        let (g, st, q) = (turn.clone(), status.clone(), queue.clone());
        std::thread::Builder::new().name("splinx-voice".into()).spawn(move || run(talk, rx, q, g, st)).ok();
        Speaker { tx, queue, sentences: Sentences::new(), turn, status }
    }

    /// Feed a streamed piece of the reply; finished sentences are spoken.
    pub fn feed(&mut self, chunk: &str) {
        for s in self.sentences.push(chunk) {
            self.say(&s);
        }
    }

    /// The reply ended: speak what's left.
    pub fn finish(&mut self) {
        for s in self.sentences.finish() {
            self.say(&s);
        }
    }

    /// Say `text` (already prose).
    pub fn say(&self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if let Ok(mut s) = self.status.lock() {
            s.waiting += 1;
        }
        let _ = self.tx.send(Job::Say(self.turn.load(Ordering::Relaxed), text.to_string()));
    }

    /// Stop talking now; what was still to come is dropped.
    pub fn stop(&mut self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
        self.sentences = Sentences::new();
        self.queue.clear();
        if let Ok(mut s) = self.status.lock() {
            s.saying.clear();
            s.waiting = 0;
        }
    }

    /// Is it talking (or about to)?
    pub fn busy(&self) -> bool {
        self.queue.pending() > 0.02 || self.status.lock().is_ok_and(|s| s.waiting > 0)
    }

    /// How loud it is now (0–1).
    pub fn level(&self) -> f32 {
        self.queue.level()
    }
}

/// The sound of `text` in `talk`'s voice.
pub fn synth(talk: &Talk, text: &str) -> Result<Pcm, String> {
    match talk {
        Talk::System { voice, rate } => crate::system::speak(text, voice, *rate),
        _ => crate::cloud::speak(talk, text),
    }
}

fn run(talk: Talk, rx: Receiver<Job>, queue: PlayQueue, turn: Arc<AtomicU64>, status: Arc<Mutex<Status>>) {
    while let Ok(Job::Say(g, text)) = rx.recv() {
        let stale = |g: u64| g != turn.load(Ordering::Relaxed);
        if stale(g) {
            continue;
        }
        let made = synth(&talk, &text);
        if stale(g) {
            continue;
        }
        if let Ok(mut s) = status.lock() {
            s.waiting = s.waiting.saturating_sub(1);
            match made {
                Ok(pcm) => {
                    s.saying = text;
                    s.error = None;
                    // a breath between sentences
                    let mut pcm = pcm;
                    pcm.samples.extend(std::iter::repeat_n(0.0, (pcm.rate / 8) as usize));
                    queue.push(&pcm);
                }
                Err(e) => s.error = Some(e),
            }
        }
    }
}
