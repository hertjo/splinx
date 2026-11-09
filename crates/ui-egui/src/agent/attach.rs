//! Files and pictures sent along with a message: dropped on the agent panel, pasted (a screenshot), picked, or a
//! snapshot of the canvas. They wait in a tray above the input, go with the next message (pictures as images the
//! agent sees, other files as links it reads) and show in the message itself, a picture opening large on a click.
//! In the transcript an attachment is a chip `file:{path}`, saved with the chat like the context chips.

use std::path::{Path, PathBuf};

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::SplinxApp;
use crate::icons;
use crate::theme::{self, Tokens};

/// At most this many files go with one message.
pub const MAX: usize = 10;
/// A picture is scaled down to fit this many pixels on its longer side before it goes (agents take ~1.5 MP).
const MAX_SIDE: u32 = 2000;
/// The chip prefix of an attachment in a message.
pub const CHIP: &str = "file:";

/// Where pasted pictures and canvas snapshots are kept: `Attachments` in the Splinx support folder.
pub fn dir() -> Option<PathBuf> {
    splinx_engine::agent_workspace::support_dir().map(|d| d.join("Attachments"))
}

pub fn is_image(path: &str) -> bool {
    matches!(ext(path).as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff")
}

fn ext(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub fn name_of(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}

/// Attach the file at `path` (once; at most [`MAX`]).
pub fn add(app: &mut SplinxApp, path: &str) -> Result<(), String> {
    if !Path::new(path).is_file() {
        return Err(format!("{} is not a file", name_of(path)));
    }
    if app.agent.files.iter().any(|f| f == path) {
        return Ok(());
    }
    if app.agent.files.len() >= MAX {
        return Err(format!("At most {MAX} files go with one message"));
    }
    app.agent.files.push(path.to_string());
    app.agent.focus_input = true;
    Ok(())
}

/// Keep `bytes` (a picture without a file: pasted, dropped from a browser) as `{stem}-{time}.{ext}` and attach it.
pub fn add_bytes(app: &mut SplinxApp, stem: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    let dir = dir().ok_or("no support folder to keep the picture in")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir.join(format!("{stem}-{stamp}.{ext}")).to_string_lossy().to_string();
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    add(app, &path)?;
    Ok(path)
}

/// A picture on the system clipboard (a screenshot taken to the clipboard), attached. False when there is none.
pub fn paste(app: &mut SplinxApp) -> bool {
    let Some(cb) = app.services.system_clipboard.as_mut() else { return false };
    let Some(f) = cb.read(&["image/*"]) else { return false };
    let ext = f.mime.strip_prefix("image/").unwrap_or("png").to_string();
    match add_bytes(app, "Pasted", &ext, &f.data) {
        Ok(_) => true,
        Err(e) => {
            app.status(e);
            false
        }
    }
}

/// What the canvas shows (the selection when there is one, else the artboard) as a picture, attached.
pub fn snapshot(app: &mut SplinxApp) -> Result<String, String> {
    let dir = dir().ok_or("no support folder to keep the snapshot in")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let selected = app.session.active().is_some_and(|d| !d.selection.is_empty());
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir.join(format!("{}-{stamp}.png", if selected { "Selection" } else { "Canvas" })).to_string_lossy().to_string();
    app.session
        .execute("document.export", &serde_json::json!({"path": path, "format": "png", "selectedOnly": selected, "scale": 2}))
        .map_err(|e| e.to_string())?;
    add(app, &path)?;
    Ok(path)
}

/// Pick files to attach.
pub fn pick(app: &mut SplinxApp) {
    if let Some(path) = crate::io::pick_open(app, &crate::FilePick::default()).ok()
        && let Err(e) = add(app, &path)
    {
        app.status(e);
    }
}

/// The prompt parts of `paths`: pictures as images (scaled to fit [`MAX_SIDE`], in a format agents read), other
/// files as links.
pub fn parts(paths: &[String]) -> Vec<splinx_agent::PromptPart> {
    paths
        .iter()
        .filter_map(|p| {
            let uri = format!("file://{p}");
            if is_image(p) {
                let (mime, data) = image_payload(p)?;
                Some(splinx_agent::PromptPart::Image { mime, data_base64: splinx_format::base64_encode(&data), uri: Some(uri) })
            } else {
                Some(splinx_agent::PromptPart::Link { name: name_of(p), uri, mime: mime_of(p) })
            }
        })
        .collect()
}

fn mime_of(path: &str) -> Option<String> {
    Some(
        match ext(path).as_str() {
            "pdf" => "application/pdf",
            "csv" => "text/csv",
            "json" => "application/json",
            "txt" | "md" => "text/plain",
            "svg" => "image/svg+xml",
            "py" => "text/x-python",
            _ => return None,
        }
        .into(),
    )
}

/// A picture's bytes as an agent takes them: PNG, JPEG, GIF and WebP as they are when small enough, anything else
/// (or larger) re-encoded as PNG fitted into [`MAX_SIDE`].
fn image_payload(path: &str) -> Option<(String, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let e = ext(path);
    let native = match e.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    };
    let img = image::load_from_memory(&bytes).ok()?;
    let fits = img.width() <= MAX_SIDE && img.height() <= MAX_SIDE && bytes.len() < 3_500_000;
    if let (Some(m), true) = (native, fits) {
        return Some((m.into(), bytes));
    }
    let img = if fits { img } else { img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3) };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(("image/png".into(), out.into_inner()))
}

fn size_label(path: &str) -> String {
    let n = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) as f64;
    if n >= 1e6 { format!("{:.1} MB", n / 1e6) } else { format!("{} KB", (n / 1e3).ceil() as u64) }
}

/// The icon a file's card shows.
fn file_icon(path: &str) -> &'static str {
    match ext(path).as_str() {
        "csv" | "xlsx" | "tsv" => "dt-table",
        "py" | "rs" | "js" | "ts" | "json" => "code",
        "svg" | "splinx" | "ai" | "eps" => "pen-tool",
        _ => "dt-file",
    }
}

/// A picture's texture, decoded once at up to `px` pixels on its longer side (thumbnails 512, the large view 2048),
/// with its width over its height; None while it can't be read.
fn texture(ctx: &egui::Context, path: &str, px: u32) -> Option<(egui::TextureHandle, f32)> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    type Thumbs = Arc<Mutex<HashMap<(String, u32), Option<(egui::TextureHandle, f32)>>>>;
    // kept with the context (its textures belong to it)
    let cache: Thumbs = ctx.data_mut(|d| d.get_temp_mut_or_default::<Thumbs>(egui::Id::new("agent-attach-thumbs")).clone());
    let key = (path.to_string(), px);
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let made = image::open(path).ok().map(|img| {
        let img = if img.width().max(img.height()) > px { img.thumbnail(px, px) } else { img };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let aspect = rgba.width() as f32 / rgba.height().max(1) as f32;
        let tex =
            ctx.load_texture(format!("attach-{path}-{px}"), egui::ColorImage::from_rgba_unmultiplied(size, &rgba), egui::TextureOptions::LINEAR);
        (tex, aspect)
    });
    if let Ok(mut c) = cache.lock() {
        if c.len() > 64 {
            c.clear();
        }
        c.insert(key, made.clone());
    }
    made
}

/// A picture covering `r` (cropped to its shape, centred), its corners rounded.
pub(crate) fn picture(ui: &Ui, path: &str, r: Rect, rounding: u8) {
    let Some((tex, a)) = texture(ui.ctx(), path, 512) else {
        icons::paint(ui, "dt-image", Rect::from_center_size(r.center(), vec2(20.0, 20.0)), Tokens::get(ui.ctx()).text_disabled);
        return;
    };
    // the part of the picture that covers `r`
    let ra = r.width() / r.height().max(1.0);
    let uv = if a > ra {
        let w = ra / a;
        Rect::from_min_max(egui::pos2((1.0 - w) / 2.0, 0.0), egui::pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = a / ra;
        Rect::from_min_max(egui::pos2(0.0, (1.0 - h) / 2.0), egui::pos2(1.0, (1.0 + h) / 2.0))
    };
    egui::Image::new((tex.id(), r.size())).uv(uv).corner_radius(CornerRadius::same(rounding)).paint_at(ui, r);
}

/// The tray above the input: a card per attachment, each removable. Returns the attachment to remove, if any.
pub fn tray(app: &mut SplinxApp, ui: &mut Ui) {
    if app.agent.files.is_empty() {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let mut remove = None;
    let mut open = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (i, path) in app.agent.files.iter().enumerate() {
            let image = is_image(path);
            let size = if image { vec2(64.0, 64.0) } else { vec2(176.0, 52.0) };
            let (r, resp) = ui.allocate_exact_size(size, Sense::click());
            let p = ui.painter();
            if image {
                p.rect_filled(r, CornerRadius::same(10), t.panel_darker);
                picture(ui, path, r, 10);
            } else {
                p.rect_filled(r, CornerRadius::same(10), if resp.hovered() { t.hover } else { t.panel_darker });
                let badge = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(36.0, 36.0));
                p.rect_filled(badge, CornerRadius::same(8), t.tool_active);
                icons::paint(ui, file_icon(path), badge.shrink(9.0), t.accent);
                let w = r.width() - 60.0;
                let name = ui.painter().layout(name_of(path), theme::semibold(12.0), t.text_strong, w);
                let name_row = egui::pos2(badge.right() + 8.0, r.top() + 9.0);
                p.with_clip_rect(Rect::from_min_size(name_row, vec2(w, 16.0))).galley(name_row, name, t.text_strong);
                p.text(
                    egui::pos2(badge.right() + 8.0, r.bottom() - 11.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{} · {}", ext(path).to_uppercase(), size_label(path)),
                    egui::FontId::proportional(10.5),
                    t.text_dim,
                );
            }
            p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, if resp.hovered() { t.accent } else { t.divider }), StrokeKind::Inside);
            // remove: a small round × on the corner while hovered
            let hovered = ui.rect_contains_pointer(r.expand(6.0));
            if hovered {
                let x = Rect::from_center_size(r.right_top() + vec2(-4.0, 4.0), vec2(18.0, 18.0));
                let xr = ui.interact(x, ui.id().with(("attach-x", i)), Sense::click());
                ui.painter().circle_filled(x.center(), 9.0, if xr.hovered() { t.text_strong } else { Color32::from_rgb(0x1B, 0x1E, 0x3C) });
                icons::paint(ui, "x", x.shrink(5.0), Color32::WHITE);
                if xr.clicked() {
                    remove = Some(i);
                    continue;
                }
            }
            if resp.clicked() && image {
                open = Some(path.clone());
            }
            resp.on_hover_text(format!("{}  ·  {}", name_of(path), size_label(path)));
        }
    });
    if let Some(i) = remove {
        app.agent.files.remove(i);
    }
    if open.is_some() {
        app.agent.preview = open;
    }
    ui.add_space(6.0);
}

/// The attachments of a sent message, in its bubble's column: pictures as thumbnails (a grid when several), files
/// as cards. Returns a picture clicked (to open large).
pub fn in_message(ui: &mut Ui, paths: &[&str], width: f32) -> Option<String> {
    let t = Tokens::get(ui.ctx());
    let mut open = None;
    let pictures: Vec<&str> = paths.iter().copied().filter(|p| is_image(p)).collect();
    let files: Vec<&str> = paths.iter().copied().filter(|p| !is_image(p)).collect();
    if !pictures.is_empty() {
        // one picture large; several in a grid of squares
        let (cols, side) = match pictures.len() {
            1 => (1, (width * 0.7).min(260.0)),
            2 => (2, ((width * 0.7).min(260.0) - 6.0) / 2.0),
            _ => (3, ((width * 0.75).min(300.0) - 12.0) / 3.0),
        };
        let one = pictures.len() == 1;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min).with_main_wrap(true), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.set_max_width(cols as f32 * (side + 6.0));
            // laid out right to left: the last first, so they read in the order they were attached
            for (i, p) in pictures.iter().enumerate().rev() {
                // a single picture keeps its shape (up to 4 : 3 tall)
                let size = if one {
                    let a = image_aspect(ui, p).unwrap_or(4.0 / 3.0).clamp(0.75, 3.0);
                    vec2(side, side / a)
                } else {
                    vec2(side, side)
                };
                let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(12), t.panel_darker);
                if Path::new(p).exists() {
                    picture(ui, p, r, 12);
                } else {
                    icons::paint(ui, "dt-image", Rect::from_center_size(r.center(), vec2(22.0, 22.0)), t.text_disabled);
                }
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(12),
                    Stroke::new(1.0, if resp.hovered() { t.accent } else { t.divider }),
                    StrokeKind::Inside,
                );
                if resp.on_hover_text(name_of(p)).clicked() {
                    open = Some(p.to_string());
                }
                let _ = i;
            }
        });
        ui.add_space(4.0);
    }
    for p in files {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(200.0_f32.min(width * 0.85), 44.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(10), t.panel_darker);
            ui.painter().rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, t.divider), StrokeKind::Inside);
            let badge = Rect::from_min_size(r.min + vec2(7.0, 7.0), vec2(30.0, 30.0));
            ui.painter().rect_filled(badge, CornerRadius::same(7), t.tool_active);
            icons::paint(ui, file_icon(p), badge.shrink(8.0), t.accent);
            let w = r.width() - 52.0;
            let name = ui.painter().layout(name_of(p), theme::semibold(11.5), t.text_strong, w);
            let at = egui::pos2(badge.right() + 8.0, r.top() + 7.0);
            ui.painter().with_clip_rect(Rect::from_min_size(at, vec2(w, 15.0))).galley(at, name, t.text_strong);
            ui.painter().text(
                egui::pos2(badge.right() + 8.0, r.bottom() - 10.0),
                egui::Align2::LEFT_CENTER,
                ext(p).to_uppercase(),
                egui::FontId::proportional(10.0),
                t.text_dim,
            );
        });
        ui.add_space(4.0);
    }
    open
}

/// A picture's width over its height, once it has loaded.
pub(crate) fn image_aspect(ui: &Ui, path: &str) -> Option<f32> {
    texture(ui.ctx(), path, 512).map(|(_, a)| a)
}

/// The picture opened large over the window, until a click or Esc.
pub fn preview(app: &mut SplinxApp, ctx: &egui::Context) {
    let Some(path) = app.agent.preview.clone() else { return };
    let screen = ctx.content_rect();
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::new("agent-preview")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(8, 10, 30, 210));
        let a = image_aspect(ui, &path).unwrap_or(4.0 / 3.0);
        let area = r.shrink2(vec2(r.width() * 0.08, r.height() * 0.1));
        let size = if area.width() / area.height() > a { vec2(area.height() * a, area.height()) } else { vec2(area.width(), area.width() / a) };
        let pic = Rect::from_center_size(area.center(), size);
        ui.painter().add(
            egui::epaint::Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(120) }
                .as_shape(pic, CornerRadius::same(14)),
        );
        if let Some((tex, _)) = texture(ui.ctx(), &path, 2048) {
            egui::Image::new((tex.id(), pic.size())).corner_radius(CornerRadius::same(14)).paint_at(ui, pic);
        }
        ui.painter().text(
            egui::pos2(r.center().x, pic.bottom() + 22.0),
            egui::Align2::CENTER_CENTER,
            name_of(&path),
            egui::FontId::proportional(13.0),
            Color32::from_white_alpha(220),
        );
        close |= resp.clicked();
    });
    if close {
        app.agent.preview = None;
    }
}

/// While files are dragged over the window, the agent panel `r` shows it takes them.
pub fn drop_hint(ui: &Ui, r: Rect) {
    if !ui.input(|i| !i.raw.hovered_files.is_empty()) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let over = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| r.contains(p));
    let inner = r.shrink(10.0);
    egui::Area::new(egui::Id::new("agent-drop")).order(egui::Order::Foreground).fixed_pos(inner.min).interactable(false).show(ui.ctx(), |ui| {
        let (inner, _) = ui.allocate_exact_size(inner.size(), Sense::hover());
        let p = ui.painter();
        p.rect_filled(inner, CornerRadius::same(14), t.panel.gamma_multiply(0.94));
        p.rect_filled(
            inner,
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), if over { 34 } else { 14 }),
        );
        p.rect_stroke(inner, CornerRadius::same(14), Stroke::new(if over { 2.0 } else { 1.2 }, t.accent), StrokeKind::Inside);
        let c = inner.center();
        icons::paint(ui, "dt-attach", Rect::from_center_size(c - vec2(0.0, 24.0), vec2(34.0, 34.0)), t.accent);
        let p = ui.painter();
        p.text(c + vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, tl!("Drop to attach"), theme::semibold(15.0), t.text_strong);
        p.text(
            c + vec2(0.0, 32.0),
            egui::Align2::CENTER_CENTER,
            tl!("Images, screenshots, PDFs, data and code"),
            egui::FontId::proportional(12.0),
            t.text_dim,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("sx-attach-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name).to_string_lossy().to_string()
    }

    #[test]
    fn a_big_picture_is_scaled_to_fit_and_other_files_go_as_links() {
        let big = temp("wide.bmp");
        image::RgbaImage::from_pixel(3000, 1000, image::Rgba([40, 80, 200, 255])).save(&big).unwrap();
        let notes = temp("notes.md");
        std::fs::write(&notes, "# notes").unwrap();
        let parts = parts(&[big.clone(), notes.clone()]);
        match &parts[0] {
            splinx_agent::PromptPart::Image { mime, data_base64, uri } => {
                assert_eq!(mime, "image/png", "a BMP goes as PNG");
                assert_eq!(uri.as_deref(), Some(format!("file://{big}").as_str()));
                let bytes = splinx_format::base64_decode(data_base64).unwrap();
                let img = image::load_from_memory(&bytes).unwrap();
                assert_eq!((img.width(), img.height()), (2000, 667));
            }
            p => panic!("{p:?}"),
        }
        assert!(matches!(&parts[1], splinx_agent::PromptPart::Link { name, .. } if name == "notes.md"));
    }

    #[test]
    fn attached_files_go_with_the_message_and_stay_in_it() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let shot = temp("shot.png");
        image::RgbaImage::from_pixel(40, 30, image::Rgba([255, 255, 255, 255])).save(&shot).unwrap();
        add(&mut app, &shot).unwrap();
        add(&mut app, &shot).unwrap();
        assert_eq!(app.agent.files.len(), 1, "once");
        assert!(add(&mut app, "/no/such/file.png").is_err());
        // a picture alone can be sent (no text)
        let _ = super::super::send(&mut app, String::new());
        assert!(app.agent.files.is_empty(), "taken by the message");
        let chips = app.agent.entries.iter().find_map(|e| match e {
            super::super::Entry::User { chips, .. } => Some(chips.clone()),
            _ => None,
        });
        assert_eq!(chips, Some(vec![format!("{CHIP}{shot}")]));
    }
}
