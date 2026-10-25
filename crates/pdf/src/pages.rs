//! The pages of a PDF to import: opening with a password, the pages picked, the box each page
//! is cropped to ([`CropTo`]) and [`info`].

use hayro_syntax::object::Dict;
use hayro_syntax::page::Page;
use hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use kurbo::{Affine, Rect};

use crate::{Choice, CropTo, ImportOptions, PdfError};

/// What `info` tells about one page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    /// The page's size in points as viewers show it (its crop box, rotated).
    pub width: f64,
    pub height: f64,
    /// The page's rotation in degrees (0, 90, 180 or 270).
    pub rotation: u16,
    /// Every box but Bounding, in PDF user space (y up), clipped to the media box. A missing
    /// bleed, trim or art box is the crop box.
    pub boxes: Vec<(CropTo, Rect)>,
}

/// The pages of a PDF ([`info`]).
#[derive(Clone, Debug, PartialEq)]
pub struct PdfInfo {
    pub pages: Vec<PageInfo>,
}

/// Is this a PostScript file (plain, or an EPS with a binary header) rather than a PDF?
pub fn is_postscript(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%!PS") || bytes.starts_with(&[0xC5, 0xD0, 0xD3, 0xC6])
}

/// Read a PDF, decrypting it with `password` (none: the empty user password). The permissions
/// password opens a file too.
pub(crate) fn open(bytes: &[u8], password: Option<&str>) -> Result<Pdf, PdfError> {
    if is_postscript(bytes) {
        return Err(PdfError::PostScript);
    }
    let password = password.unwrap_or_default();
    let read = |pw: &str| Pdf::new_with_password(bytes.to_vec(), pw);
    read(password)
        .or_else(|e| match e {
            // The reader takes only the open password of RC4 and 128-bit AES files: the
            // permissions password gives it.
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) if !password.is_empty() => {
                crate::encrypt::user_password(bytes, password).map_or(Err(e), |user| read(&user))
            }
            e => Err(e),
        })
        .map_err(|e| match e {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) if password.is_empty() => PdfError::NeedsPassword,
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => PdfError::WrongPassword,
            e => PdfError::Parse(format!("{e:?}")),
        })
}

/// The pages and their boxes. An encrypted PDF needs its `password`
/// ([`PdfError::NeedsPassword`] / [`PdfError::WrongPassword`]).
pub fn info(bytes: &[u8], password: Option<&str>) -> Result<PdfInfo, PdfError> {
    let pdf = open(bytes, password)?;
    let pages = pdf
        .pages()
        .iter()
        .map(|page| {
            let (w, h) = page.render_dimensions();
            let rotation = match page.rotation() {
                hayro_syntax::page::Rotation::None => 0,
                hayro_syntax::page::Rotation::Horizontal => 90,
                hayro_syntax::page::Rotation::Flipped => 180,
                hayro_syntax::page::Rotation::FlippedHorizontal => 270,
            };
            let boxes = CropTo::ALL.iter().filter(|c| **c != CropTo::Bounding).map(|c| (*c, page_box(page, *c))).collect();
            PageInfo { width: w as f64, height: h as f64, rotation, boxes }
        })
        .collect();
    Ok(PdfInfo { pages })
}

/// The 0-based pages `opts` pick out of `count`.
pub(crate) fn picked(opts: &ImportOptions, count: usize) -> Result<Vec<usize>, PdfError> {
    let mut v = match &opts.pages {
        Some(p) => {
            if let Some(bad) = p.iter().find(|i| **i >= count) {
                return Err(PdfError::BadPage(bad.saturating_add(1), count));
            }
            p.clone()
        }
        None => (0..count).collect(),
    };
    if let Some(m) = opts.max_pages {
        v.truncate(m);
    }
    if v.is_empty() {
        return Err(PdfError::NoPages);
    }
    Ok(v)
}

fn rect(r: hayro_syntax::object::Rect) -> Rect {
    Rect::new(r.x0, r.y0, r.x1, r.y1).abs()
}

/// Box `which` of `page` in PDF user space, clipped to the media box (Bounding: the crop box,
/// which the art's bounds replace after import). A missing or empty box is the crop box.
pub(crate) fn page_box(page: &Page<'_>, which: CropTo) -> Rect {
    let media = rect(page.media_box());
    let crop = rect(page.intersected_crop_box());
    let key: &[u8] = match which {
        CropTo::Bounding | CropTo::Crop => return crop,
        CropTo::Media if media.area() > 0.0 => return media,
        CropTo::Media => return crop,
        CropTo::Bleed => b"BleedBox",
        CropTo::Trim => b"TrimBox",
        CropTo::Art => b"ArtBox",
    };
    page.raw().get::<hayro_syntax::object::Rect>(key).map(|r| rect(r).intersect(media)).filter(|r| r.area() > 0.0).unwrap_or(crop)
}

/// Where `page` draws on its artboard: the page transform (PDF user space → y-down page space
/// with the crop box at the origin, rotation applied) and `which` box in that space (a page with
/// no area gets the size viewers give it).
pub(crate) fn frame(page: &Page<'_>, which: CropTo) -> (Affine, Rect) {
    let init = Affine::new(page.initial_transform(true).as_coeffs());
    let b = init.transform_rect_bbox(page_box(page, which));
    let (w, h) = page.render_dimensions();
    (init, if b.is_finite() && b.area() > 0.0 { b } else { Rect::new(0.0, 0.0, w as f64, h as f64) })
}

/// Does `page` carry an editor's private data (`PieceInfo` keys starting with `AIPrivateData`)?
/// A file saved without PDF compatibility keeps its art there and shows a placeholder page.
pub(crate) fn has_private_data(page: &Page<'_>) -> bool {
    fn walk(d: &Dict<'_>, depth: u32) -> bool {
        depth < 4 && d.keys().any(|k| k.starts_with(b"AIPrivateData") || d.get::<Dict<'_>>(k.as_ref()).is_some_and(|sub| walk(&sub, depth + 1)))
    }
    page.raw().get::<Dict<'_>>(b"PieceInfo").is_some_and(|d| walk(&d, 0))
}

/// Records the rectangles a page clips to (forms clip to their box), in page space.
struct ClipRects(Vec<Rect>);

impl<'a> hayro_interpret::Device<'a> for ClipRects {
    fn set_soft_mask(&mut self, _: Option<hayro_interpret::SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: hayro_interpret::BlendMode) {}
    fn draw_path(&mut self, _: &kurbo::BezPath, _: Affine, _: &hayro_interpret::Paint<'a>, _: &hayro_interpret::PathDrawMode) {}
    fn push_clip_path(&mut self, clip: &hayro_interpret::ClipPath) {
        use kurbo::{PathEl, Shape};
        // A rectangle: a move, three or four lines (and a close), all axis-aligned.
        let els = clip.path.elements();
        let lines = els.iter().filter(|e| matches!(e, PathEl::LineTo(_))).count();
        let simple =
            els.len() <= 6 && (3..=4).contains(&lines) && els.iter().all(|e| matches!(e, PathEl::MoveTo(_) | PathEl::LineTo(_) | PathEl::ClosePath));
        let bb = clip.path.bounding_box();
        let axis = |a: kurbo::Point, b: kurbo::Point| (a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01;
        let pts: Vec<kurbo::Point> = els.iter().filter_map(|e| if let PathEl::MoveTo(p) | PathEl::LineTo(p) = e { Some(*p) } else { None }).collect();
        if simple && bb.is_finite() && bb.area() > 0.0 && pts.windows(2).all(|w| axis(w[0], w[1])) && self.0.len() < 4096 {
            self.0.push(bb);
        }
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<hayro_interpret::SoftMask<'a>>, _: hayro_interpret::BlendMode) {}
    fn draw_glyph(
        &mut self,
        _: &hayro_interpret::font::Glyph<'a>,
        _: Affine,
        _: Affine,
        _: &hayro_interpret::Paint<'a>,
        _: &hayro_interpret::GlyphDrawMode,
    ) {
    }
    fn draw_image(&mut self, _: hayro_interpret::Image<'a, '_>, _: Affine) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// The axis-aligned rectangles page `page` (0-based) clips to, in paint order, in y-down page
/// space with the crop box's corner at the origin (points). Every form XObject (a placed PDF page,
/// e.g. a figure a TeX deck includes) clips to its box, so its placement is among them.
pub fn clip_rects(bytes: &[u8], page: usize) -> Result<Vec<Rect>, PdfError> {
    let pdf = open(bytes, None)?;
    let pages = pdf.pages();
    let p = pages.get(page).ok_or(PdfError::BadPage(page.saturating_add(1), pages.len()))?;
    let (init, frame) = frame(p, CropTo::Crop);
    let xf = Affine::translate((-frame.x0, -frame.y0)) * init;
    let cache = hayro_interpret::InterpreterCache::new();
    let settings = hayro_interpret::InterpreterSettings { render_annotations: false, ..Default::default() };
    let mut ctx = hayro_interpret::Context::new(xf, Rect::new(0.0, 0.0, frame.width(), frame.height()), &cache, pdf.xref(), settings);
    let mut dev = ClipRects(vec![]);
    hayro_interpret::interpret_page(p, &mut ctx, &mut dev);
    Ok(dev.0)
}

/// A fingerprint of each page's content: its content stream and the data of the XObjects
/// (images, placed pages) it uses, nested ones too. Pages with equal fingerprints draw the same
/// (a rebuilt deck redraws only the pages whose fingerprint changed).
pub fn page_fingerprints(bytes: &[u8]) -> Result<Vec<u64>, PdfError> {
    use std::hash::{Hash, Hasher};
    fn xobjects(res: &Dict<'_>, h: &mut std::collections::hash_map::DefaultHasher, depth: u32) {
        let Some(xo) = res.get::<Dict<'_>>(b"XObject") else { return };
        for k in xo.keys().take(4096) {
            k.as_ref().hash(h);
            if let Some(s) = xo.get::<hayro_syntax::object::Stream<'_>>(k.as_ref()) {
                s.raw_data().hash(h);
                if depth < 4
                    && let Some(r) = s.dict().get::<Dict<'_>>(b"Resources")
                {
                    xobjects(&r, h, depth + 1);
                }
            }
        }
    }
    let pdf = open(bytes, None)?;
    Ok(pdf
        .pages()
        .iter()
        .map(|p| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            p.page_stream().unwrap_or_default().hash(&mut h);
            if let Some(res) = p.raw().get::<Dict<'_>>(b"Resources") {
                xobjects(&res, &mut h, 0);
            }
            h.finish()
        })
        .collect())
}
