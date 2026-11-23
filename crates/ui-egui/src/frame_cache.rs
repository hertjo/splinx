//! The Timeline's frame cache: rendered frames of the animation kept over the work area, so playback shows each frame
//! as a picture already drawn instead of posing and drawing it while it plays.
//!
//! A background thread renders the frames ahead of the playhead (from it to the work area's end, then from the
//! start), for the canvas's current view, at the frame rate, until the memory budget is full. Playing or scrubbing
//! onto a cached frame shows it at the cost of a texture upload. Any edit, a new view (zoom, pan, window size) or
//! other settings empties the cache and rendering starts again from the playhead. The ruler shows the cached frames
//! as a green line along its foot.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use splinx_doc::Document;
use splinx_geom::Affine;
use splinx_render::{RenderOptions, Rendered, Renderer};

use crate::CacheKey;

/// What the cached frames were drawn for: the document at rest (its identity), the view and render settings (the
/// canvas's cache key without the frame), and the frame rate.
#[derive(Clone, PartialEq)]
pub struct Source {
    pub rest: usize,
    pub view: CacheKey,
    pub fps_bits: u64,
}

struct Job {
    generation: u64,
    doc: Arc<Document>,
    frames: Vec<i64>,
    fps: f64,
    w: u32,
    h: u32,
    view: Affine,
    opts: RenderOptions,
}

/// The cache and its worker.
pub struct FrameCache {
    /// Rendering ahead is on (Timeline › right-click the cache line; `timeline.cache`).
    pub on: bool,
    /// The memory the frames may take, in bytes.
    pub budget: usize,
    source: Option<Source>,
    frames: BTreeMap<i64, Arc<Rendered>>,
    bytes: usize,
    /// The frames asked of the worker since the source last changed.
    asked: std::collections::HashSet<i64>,
    generation: Arc<AtomicU64>,
    tx: Option<Sender<Job>>,
    rx: Option<Receiver<(u64, i64, Rendered)>>,
}

impl Default for FrameCache {
    fn default() -> Self {
        FrameCache {
            on: true,
            budget: 512 << 20,
            source: None,
            frames: BTreeMap::new(),
            bytes: 0,
            asked: Default::default(),
            generation: Arc::new(AtomicU64::new(0)),
            tx: None,
            rx: None,
        }
    }
}

impl FrameCache {
    /// The frames held, in order.
    pub fn cached(&self) -> impl Iterator<Item = i64> + '_ {
        self.frames.keys().copied()
    }

    /// How many frames are held and the memory they take.
    pub fn size(&self) -> (usize, usize) {
        (self.frames.len(), self.bytes)
    }

    /// Empty it (the worker drops what it is doing).
    pub fn clear(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.frames.clear();
        self.bytes = 0;
        self.asked.clear();
        self.source = None;
    }

    /// Frame `k`'s picture when it was drawn for `source`.
    pub fn get(&self, source: &Source, k: i64) -> Option<Arc<Rendered>> {
        (self.source.as_ref() == Some(source)).then(|| self.frames.get(&k).cloned()).flatten()
    }

    /// Take in what the worker finished.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let now = self.generation.load(Ordering::Relaxed);
        let mut got = false;
        while let Ok((g, k, img)) = rx.try_recv() {
            if g == now {
                self.bytes += img.pixels.len();
                self.frames.insert(k, Arc::new(img));
                got = true;
            }
        }
        got
    }

    /// Ask for the frames from `now` to the end of `range` (then from its start) for `source`, as many as the budget
    /// holds; a new source empties the cache first. `doc` is the document at rest, with its animation.
    #[allow(clippy::too_many_arguments)]
    pub fn fill(
        &mut self,
        ctx: &egui::Context,
        source: Source,
        doc: Arc<Document>,
        fps: f64,
        range: (f64, f64),
        now: f64,
        size: (u32, u32),
        view: Affine,
        opts: RenderOptions,
    ) {
        if !self.on || cfg!(target_arch = "wasm32") {
            return;
        }
        self.poll();
        if self.source.as_ref() != Some(&source) {
            self.clear();
            self.source = Some(source);
        }
        let per = (size.0 as usize * size.1 as usize * 4).max(1);
        let room = self.budget / per;
        let (a, b) = ((range.0 * fps).ceil() as i64, ((range.1 * fps).floor() as i64).max((range.0 * fps).ceil() as i64));
        let here = ((now * fps).round() as i64).clamp(a, b);
        let order: Vec<i64> = (here..=b).chain(a..here).take(room).collect();
        // over budget (the window grew or the playhead jumped): keep the frames that come next
        if self.bytes > self.budget {
            let keep: std::collections::HashSet<i64> = order.iter().copied().collect();
            self.frames.retain(|k, _| keep.contains(k));
            self.asked.retain(|k| keep.contains(k));
            self.bytes = self.frames.values().map(|f| f.pixels.len()).sum();
        }
        let wanted: Vec<i64> = order.into_iter().filter(|k| !self.frames.contains_key(k) && !self.asked.contains(k)).collect();
        if wanted.is_empty() {
            return;
        }
        if self.tx.is_none() {
            let (tx, jobs) = channel::<Job>();
            let (done, rx) = channel();
            let generation = self.generation.clone();
            let ctx = ctx.clone();
            let spawned = std::thread::Builder::new().name("splinx-frame-cache".into()).spawn(move || {
                let mut r = Renderer::new();
                let mut poses = splinx_doc::posecache::PoseCache::new();
                while let Ok(job) = jobs.recv() {
                    let Some(anim) = job.doc.animation.as_deref() else { continue };
                    for k in &job.frames {
                        if generation.load(Ordering::Relaxed) != job.generation {
                            break;
                        }
                        let posed = poses.pose(anim, &job.doc, *k as f64 / job.fps).doc;
                        let img = r.render(&posed, job.w, job.h, job.view, &job.opts);
                        if done.send((job.generation, *k, img)).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }
            });
            if spawned.is_err() {
                self.on = false;
                return;
            }
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
        self.asked.extend(wanted.iter().copied());
        let opts = RenderOptions { progressive: false, progressive_gpu: false, ..opts };
        let job = Job { generation: self.generation.load(Ordering::Relaxed), doc, frames: wanted, fps, w: size.0, h: size.1, view, opts };
        if let Some(tx) = &self.tx
            && tx.send(job).is_err()
        {
            self.tx = None;
            self.rx = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use splinx_engine::Session;

    /// The worker renders the frames ahead of the playhead; each is the posed document drawn as the canvas would;
    /// an edit (a new source) empties the cache.
    #[test]
    fn frames_render_ahead_and_match_a_direct_render() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 120, "height": 60})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 0, "y": 20, "width": 20, "height": 20})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"prop": "x", "t": 1, "value": 100})).unwrap();
        let doc = s.active().unwrap().doc.clone();
        let ctx = egui::Context::default();
        let key = CacheKey {
            doc: 1,
            revision: 0,
            zoom: 1.0,
            cx: 60.0,
            cy: 30.0,
            w: 120,
            h: 60,
            outline: false,
            trim: false,
            ppp: 1.0,
            hidden: vec![],
            rot: 0.0,
            compare: false,
            refine: 0,
            anim: 0,
            pixel: None,
        };
        let src = Source { rest: Arc::as_ptr(&doc) as usize, view: key.clone(), fps_bits: 10f64.to_bits() };
        let view = Affine::translate((60.0, 30.0)) * Affine::translate((-60.0, -30.0));
        let mut c = FrameCache { budget: 120 * 60 * 4 * 6, ..Default::default() };
        c.fill(&ctx, src.clone(), doc.clone(), 10.0, (0.0, 1.0), 0.5, (120, 60), view, RenderOptions::default());
        let t0 = std::time::Instant::now();
        while c.size().0 < 6 && t0.elapsed().as_secs() < 20 {
            c.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // the budget holds six frames: from the playhead (frame 5) to the end, then from the start
        assert_eq!(c.cached().collect::<Vec<_>>(), vec![5, 6, 7, 8, 9, 10]);
        let anim = doc.animation.as_deref().unwrap();
        let posed = splinx_doc::posecache::PoseCache::new().pose(anim, &doc, 0.7).doc;
        let direct =
            Renderer::new().render(&posed, 120, 60, view, &RenderOptions { progressive: false, progressive_gpu: false, ..Default::default() });
        assert!(c.get(&src, 7).is_some_and(|f| f.pixels == direct.pixels), "frame 7 is the document at 0.7 s");
        let other = Source { rest: 0, ..src.clone() };
        assert!(c.get(&other, 7).is_none());
        c.fill(&ctx, other, doc, 10.0, (0.0, 1.0), 0.5, (120, 60), view, RenderOptions::default());
        assert_eq!(c.size().0, 0, "a new source starts over");
    }
}
