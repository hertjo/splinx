//! The deck's pictures, drawn off the UI thread: PDF pages (the slide large, the thumbnails) and
//! animation frames (`figs/<base>-k.pdf`), each imported with the PDF importer and rendered by
//! the document renderer at the pixel size it is shown at, then kept as a texture.
//!
//! The UI says each frame what it wants ([`Pages::want`], most wanted first); two worker threads
//! take the most wanted job left. Pictures already made stay until a rebuild replaces them, so the
//! view never waits: a slide not drawn yet shows its thumbnail (or the old picture) scaled.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

use splinx_doc::Document;
use splinx_geom::{Affine, Rect};
use splinx_render::{RenderOptions, Renderer};

/// What a picture shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum What {
    /// A page of the deck's PDF (0-based).
    Page(usize),
    /// Frame `k` (1-based) of animation `anim`, on `bg` (the slide's colour under it).
    Frame { anim: usize, k: usize, bg: [u8; 3] },
    /// Where animation `anim` sits on page `page` (no picture: [`Done::region`]).
    Region { page: usize, anim: usize },
}

/// A picture at a width in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub what: What,
    pub width: u32,
}

/// What the workers read: the PDF's bytes and the animations' frame files.
#[derive(Clone, Default)]
pub struct Source {
    pub pdf: Arc<Vec<u8>>,
    /// Per animation: its frames' path prefix and size in points.
    pub anims: Vec<(PathBuf, f64, f64)>,
    /// Bumped by every rebuild: pictures of an older one are stale.
    pub generation: u64,
    /// The PDF page each slide shows while slides moved since the build (empty: slide `i` is
    /// page `i`).
    pub order: Arc<Vec<usize>>,
}

impl Source {
    /// The PDF page of slide `n`.
    pub fn page(&self, n: usize) -> usize {
        self.order.get(n).copied().unwrap_or(n)
    }
}

/// A finished job.
pub struct Done {
    pub key: Key,
    pub generation: u64,
    pub image: Option<egui::ColorImage>,
    /// [`What::Region`]: the animation's box on the page (points, y down) and the slide's colour
    /// beside it.
    pub region: Option<(Rect, [u8; 3])>,
    pub error: Option<String>,
    pub ms: f64,
}

struct Queue {
    jobs: Vec<Key>,
    busy: HashSet<Key>,
    source: Source,
    quit: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;
/// Imported pages a worker keeps: (generation, page, document).
type Docs = Mutex<Vec<(u64, What, Arc<Document>)>>;
/// Where an animation sits on a page and the slide's colour beside it.
pub type Region = Option<(Rect, [u8; 3])>;

/// Workers rendering.
const WORKERS: usize = 2;
/// Imported pages kept for rendering again at another size.
const DOCS_KEPT: usize = 24;
/// Widest picture made (pixels).
pub const MAX_WIDTH: u32 = 4096;

/// The pictures made and the workers making them.
pub struct Pages {
    shared: Shared,
    rx: Receiver<Done>,
    /// Pictures by what they show and width, with the generation they were made for.
    pub textures: HashMap<Key, (egui::TextureHandle, u64)>,
    pub regions: HashMap<usize, Option<(Rect, [u8; 3])>>,
    /// The last error a job met (shown unobtrusively).
    pub error: Option<String>,
    /// Pictures made, and the time the first slide took (ms), for the status.
    pub made: usize,
    pub times: Vec<f64>,
    generation: u64,
}

impl Pages {
    pub fn new(ctx: &egui::Context, source: Source) -> Self {
        let generation = source.generation;
        let shared: Shared = Arc::new((Mutex::new(Queue { jobs: vec![], busy: HashSet::new(), source, quit: false }), Condvar::new()));
        let (tx, rx) = channel();
        // The web has no threads to draw on (and no folders to open decks from).
        let workers = if cfg!(target_arch = "wasm32") { 0 } else { WORKERS };
        for i in 0..workers {
            let shared = shared.clone();
            let tx = tx.clone();
            let ctx = ctx.clone();
            let docs: Arc<Docs> = Arc::default();
            let _ = std::thread::Builder::new().name(format!("splinx-deck-{i}")).spawn(move || work(&shared, &tx, &ctx, &docs));
        }
        Self { shared, rx, textures: HashMap::new(), regions: HashMap::new(), error: None, made: 0, times: vec![], generation }
    }

    /// A new PDF (a rebuild): pictures made so far stay until their new ones arrive.
    pub fn set_source(&mut self, mut source: Source) {
        self.generation += 1;
        source.generation = self.generation;
        self.regions.clear();
        if let Ok(mut q) = self.shared.0.lock() {
            q.source = source;
            q.jobs.clear();
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The slides moved (`from[new] = old`; `order`: each slide's PDF page now): the pictures
    /// move with them, nothing is drawn again. Jobs under way are for the old places, so they are
    /// dropped.
    pub fn permute(&mut self, from: &[usize], order: Arc<Vec<usize>>) {
        let mut to = vec![usize::MAX; from.len()];
        for (new, &old) in from.iter().enumerate() {
            if let Some(t) = to.get_mut(old) {
                *t = new;
            }
        }
        let moved = |i: usize| to.get(i).copied().filter(|&n| n != usize::MAX);
        self.generation += 1;
        let g = self.generation;
        let textures = std::mem::take(&mut self.textures);
        for (mut k, (tex, _)) in textures {
            if let What::Page(i) = k.what {
                let Some(n) = moved(i) else { continue };
                k.what = What::Page(n);
            }
            self.textures.insert(k, (tex, g));
        }
        let regions = std::mem::take(&mut self.regions);
        self.regions = regions.into_iter().filter_map(|(p, r)| moved(p).map(|n| (n, r))).collect();
        if let Ok(mut q) = self.shared.0.lock() {
            q.source.order = order;
            q.source.generation = g;
            q.jobs.clear();
        }
    }

    /// The jobs wanted now, most wanted first (replacing those still waiting).
    pub fn want(&mut self, keys: Vec<Key>) {
        let generation = self.generation;
        let missing = |k: &Key| match &k.what {
            What::Region { page, .. } => !self.regions.contains_key(page),
            _ => self.textures.get(k).is_none_or(|(_, g)| *g != generation),
        };
        let mut jobs: Vec<Key> = keys.into_iter().filter(missing).collect();
        let mut seen = HashSet::new();
        jobs.retain(|k| seen.insert(k.clone()));
        if let Ok(mut q) = self.shared.0.lock() {
            jobs.retain(|k| !q.busy.contains(k));
            q.jobs = jobs;
            if !q.jobs.is_empty() {
                self.shared.1.notify_all();
            }
        }
    }

    /// Nothing waiting or being made.
    pub fn idle(&self) -> bool {
        self.shared.0.lock().map(|q| q.jobs.is_empty() && q.busy.is_empty()).unwrap_or(true)
    }

    /// Take the finished jobs (call once per frame).
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(d) = self.rx.try_recv() {
            if d.generation != self.generation {
                continue;
            }
            if let Some(e) = d.error {
                self.error = Some(e);
            }
            if let What::Region { page, .. } = d.key.what {
                self.regions.insert(page, d.region);
                continue;
            }
            let Some(img) = d.image else { continue };
            self.made += 1;
            if self.times.len() < 64 {
                self.times.push(d.ms);
            }
            let name = format!("deck-{:?}-{}", d.key.what, d.key.width);
            match self.textures.get_mut(&d.key) {
                Some((tex, g)) => {
                    tex.set(img, egui::TextureOptions::LINEAR);
                    *g = d.generation;
                }
                None => {
                    let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
                    self.textures.insert(d.key, (tex, d.generation));
                }
            }
        }
    }

    /// The picture of `what` closest to `width` wide (any width; the current generation first).
    pub fn best(&self, what: &What, width: u32) -> Option<&egui::TextureHandle> {
        self.textures
            .iter()
            .filter(|(k, _)| k.what == *what)
            .min_by_key(|(k, (_, g))| (u8::from(*g != self.generation), k.width.abs_diff(width)))
            .map(|(_, (t, _))| t)
    }

    /// The picture of `what` at exactly `width`, made for the current PDF.
    pub fn exact(&self, what: &What, width: u32) -> Option<&egui::TextureHandle> {
        self.textures.get(&Key { what: what.clone(), width }).filter(|(_, g)| *g == self.generation).map(|(t, _)| t)
    }

    /// Pictures still right after a rebuild (`same` says which) count as made for it.
    pub fn carry(&mut self, same: impl Fn(&What) -> bool) {
        let g = self.generation;
        for (k, (_, made)) in self.textures.iter_mut() {
            if same(&k.what) {
                *made = g;
            }
        }
    }

    /// Drop pictures for which `keep` is false.
    pub fn retain(&mut self, mut keep: impl FnMut(&Key) -> bool) {
        self.textures.retain(|k, _| keep(k));
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.0.lock() {
            q.quit = true;
            q.jobs.clear();
        }
        self.shared.1.notify_all();
    }
}

fn work(shared: &Shared, tx: &Sender<Done>, ctx: &egui::Context, docs: &Docs) {
    let mut renderer = Renderer::new();
    loop {
        let (key, source) = {
            let Ok(mut q) = shared.0.lock() else { return };
            loop {
                if q.quit {
                    return;
                }
                if !q.jobs.is_empty() {
                    break;
                }
                q = match shared.1.wait(q) {
                    Ok(q) => q,
                    Err(_) => return,
                };
            }
            let key = q.jobs.remove(0);
            q.busy.insert(key.clone());
            (key, q.source.clone())
        };
        let t0 = crate::now_ms();
        let done = match splinx_engine::guard::catch_panic(|| make(&mut renderer, &key, &source, docs)) {
            Ok(Ok((image, region))) => Done { key: key.clone(), generation: source.generation, image, region, error: None, ms: 0.0 },
            Ok(Err(e)) | Err(e) => Done { key: key.clone(), generation: source.generation, image: None, region: None, error: Some(e), ms: 0.0 },
        };
        let done = Done { ms: crate::now_ms() - t0, ..done };
        if let Ok(mut q) = shared.0.lock() {
            q.busy.remove(&key);
        }
        if tx.send(done).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

type Made = (Option<egui::ColorImage>, Option<(Rect, [u8; 3])>);

fn make(r: &mut Renderer, key: &Key, src: &Source, docs: &Docs) -> Result<Made, String> {
    match &key.what {
        What::Page(n) => {
            let doc = page_doc(src, src.page(*n), docs)?;
            Ok((Some(render(r, &doc, key.width, [255, 255, 255])?), None))
        }
        What::Frame { anim, k, bg } => {
            let (prefix, ..) = src.anims.get(*anim).ok_or("no such animation")?;
            let mut path = prefix.clone().into_os_string();
            path.push(format!("-{k}.pdf"));
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", PathBuf::from(&path).display()))?;
            let doc = import(&bytes, 0)?;
            Ok((Some(render(r, &doc, key.width, *bg)?), None))
        }
        What::Region { page: n, anim } => {
            let Some((_, w, h)) = src.anims.get(*anim).cloned() else { return Ok((None, None)) };
            let n = &src.page(*n);
            let rects = splinx_pdf::clip_rects(&src.pdf, *n).map_err(|e| e.to_string())?;
            let aspect = w / h.max(1e-6);
            let best = rects
                .into_iter()
                .filter(|r| r.width() > 4.0 && r.height() > 4.0 && ((r.width() / r.height()) / aspect - 1.0).abs() < 0.03)
                .max_by(|a, b| a.area().total_cmp(&b.area()));
            let Some(rect) = best else { return Ok((None, None)) };
            // The slide's colour just left of the animation (a small render of the page).
            let doc = page_doc(src, *n, docs)?;
            let ab = doc.artboards.first().map(|a| a.rect).ok_or("the page has no size")?;
            let img = render(r, &doc, 160, [255, 255, 255])?;
            let s = f64::from(img.size[0] as u32) / ab.width().max(1.0);
            let x = ((rect.x0 - 3.0).max(0.0) * s).floor() as usize;
            let y = (rect.center().y * s).floor() as usize;
            let px = img.pixels.get(y.min(img.size[1].saturating_sub(1)) * img.size[0] + x.min(img.size[0].saturating_sub(1)));
            let bg = px.map_or([255, 255, 255], |c| [c.r(), c.g(), c.b()]);
            Ok((None, Some((rect, bg))))
        }
    }
}

/// Page `n` imported (kept for the next size asked for).
fn page_doc(src: &Source, n: usize, docs: &Docs) -> Result<Arc<Document>, String> {
    if let Ok(d) = docs.lock()
        && let Some((.., doc)) = d.iter().find(|(g, w, _)| *g == src.generation && *w == What::Page(n))
    {
        return Ok(doc.clone());
    }
    let doc = Arc::new(import(&src.pdf, n)?);
    if let Ok(mut d) = docs.lock() {
        d.retain(|(g, ..)| *g == src.generation);
        d.push((src.generation, What::Page(n), doc.clone()));
        if d.len() > DOCS_KEPT {
            d.remove(0);
        }
    }
    Ok(doc)
}

/// Page `n` of a PDF as a document (text as outlines: the deck's fonts needn't be installed).
pub fn import(bytes: &[u8], n: usize) -> Result<Document, String> {
    let opts = splinx_pdf::ImportOptions { pages: Some(vec![n]), text_as: splinx_pdf::TextAs::Outlines, layers: false, ..Default::default() };
    splinx_pdf::import_with_report(bytes, &opts).map(|r| r.document).map_err(|e| e.to_string())
}

/// The document's first artboard `width` pixels wide on `bg`.
pub fn render(r: &mut Renderer, doc: &Document, width: u32, bg: [u8; 3]) -> Result<egui::ColorImage, String> {
    let ab = doc.artboards.first().map(|a| a.rect).ok_or("the page has no size")?;
    let ab = if ab.width() > 0.0 && ab.height() > 0.0 { ab } else { Rect::new(0.0, 0.0, 1.0, 1.0) };
    let width = width.clamp(8, MAX_WIDTH);
    let s = f64::from(width) / ab.width();
    let height = (ab.height() * s).round().clamp(1.0, f64::from(MAX_WIDTH)) as u32;
    let view = Affine::scale(s) * Affine::translate((-ab.x0, -ab.y0));
    let opts = RenderOptions { background: Some([bg[0], bg[1], bg[2], 255]), artboards: false, skip_templates: true, ..Default::default() };
    let img = r.render(doc, width, height, view, &opts);
    let (w, h) = (img.width as usize, img.height as usize);
    if img.pixels.len() < w * h * 4 {
        return Err("the renderer returned too few pixels".into());
    }
    Ok(egui::ColorImage::from_rgba_premultiplied([w, h], &img.pixels[..w * h * 4]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page PDF with a red square on white.
    pub fn pdf(w: f64, h: f64) -> Vec<u8> {
        let mut d = Document::new(w, h);
        let layer = d.default_layer().unwrap();
        let mut n = splinx_doc::Node::path(
            splinx_doc::NodeId(0),
            splinx_geom::shapes::rectangle(Rect::new(w / 4.0, h / 4.0, w * 0.75, h * 0.75)),
            splinx_doc::Appearance::basic(splinx_color::Paint::solid(splinx_color::Color::rgb(1.0, 0.0, 0.0)), splinx_color::Paint::None, 0.0),
        );
        n.id = d.alloc_id();
        d.insert(Some(layer), 0, n).unwrap();
        splinx_pdf::export(&d, &splinx_pdf::PdfOptions::default()).unwrap()
    }

    #[test]
    fn a_page_renders_at_the_width_asked() {
        let bytes = pdf(160.0, 90.0);
        let doc = import(&bytes, 0).unwrap();
        let img = render(&mut Renderer::new(), &doc, 320, [255, 255, 255]).unwrap();
        assert_eq!(img.size, [320, 180]);
        let at = |x: usize, y: usize| img.pixels[y * 320 + x];
        assert_eq!(at(5, 5), egui::Color32::WHITE);
        assert_eq!(at(160, 90), egui::Color32::from_rgb(255, 0, 0));
        assert!(import(&bytes, 3).is_err());
    }

    #[test]
    fn workers_make_what_is_wanted_most_first() {
        let ctx = egui::Context::default();
        let src = Source { pdf: Arc::new(pdf(160.0, 90.0)), anims: vec![], generation: 0, order: Arc::default() };
        let mut pages = Pages::new(&ctx, src);
        let big = Key { what: What::Page(0), width: 400 };
        let small = Key { what: What::Page(0), width: 100 };
        pages.want(vec![big.clone(), small.clone(), big.clone(), Key { what: What::Page(7), width: 100 }]);
        for _ in 0..400 {
            pages.poll(&ctx);
            if pages.idle() && pages.textures.len() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        pages.poll(&ctx);
        assert!(pages.exact(&What::Page(0), 400).is_some() && pages.exact(&What::Page(0), 100).is_some());
        assert!(pages.error.as_deref().is_some_and(|e| e.contains("page 8")), "a missing page is an error, not a crash: {:?}", pages.error);
        assert_eq!(pages.best(&What::Page(0), 120).unwrap().size(), [100, 56]);
        // A rebuild: the old pictures stay as stand-ins, not as the current ones.
        pages.set_source(Source { pdf: Arc::new(pdf(160.0, 90.0)), anims: vec![], generation: 0, order: Arc::default() });
        assert!(pages.exact(&What::Page(0), 400).is_none());
        assert!(pages.best(&What::Page(0), 400).is_some());
    }
}
