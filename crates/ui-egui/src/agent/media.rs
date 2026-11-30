//! Pictures the agent made: files it wrote or named during a turn (a rendered figure, an exported PNG, a chart it
//! plotted) show under its answer as a gallery. A click opens one large; on hover, Place on canvas puts it in the
//! document.

use std::collections::HashMap;
use std::path::Path;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use super::transcript::Entry;
use crate::icons;
use crate::theme::{self, Tokens};

/// At most this many pictures per turn.
const MAX: usize = 6;

fn picture_ext(p: &str) -> bool {
    let e = Path::new(p).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(e.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp")
}

/// Paths to pictures named in `text`: absolute, home (`~/`) or relative to `cwd`, in quotes, backticks, brackets or
/// a Markdown link.
fn named(text: &str, cwd: &str, out: &mut Vec<String>) {
    let home = std::env::var("HOME").unwrap_or_default();
    for raw in text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '<' | '>' | ',')) {
        let tok = raw.trim_end_matches(['.', ':', ';']);
        if tok.len() < 5 || !picture_ext(tok) {
            continue;
        }
        let path = if let Some(rest) = tok.strip_prefix("~/") {
            format!("{home}/{rest}")
        } else if tok.contains("://") {
            continue;
        } else if tok.starts_with('/') || Path::new(tok).is_absolute() {
            // `C:\…` on Windows
            tok.to_string()
        } else {
            Path::new(cwd).join(tok).to_string_lossy().into_owned()
        };
        if !out.contains(&path) {
            out.push(path);
        }
    }
}

/// For each answer that ends a turn, the pictures the turn made (existing files, newest mention last), skipping the
/// ones the user attached.
pub fn of_turns(entries: &[Entry], cwd: &str) -> HashMap<usize, Vec<String>> {
    let mut out = HashMap::new();
    let mut found: Vec<String> = vec![];
    let mut mine: Vec<String> = vec![];
    for (i, e) in entries.iter().enumerate() {
        match e {
            Entry::User { chips, .. } => {
                found.clear();
                mine = chips.iter().filter_map(|c| c.strip_prefix(super::attach::CHIP)).map(str::to_string).collect();
            }
            Entry::Tool(t) => {
                for (path, _, _) in &t.diffs {
                    if picture_ext(path) && !found.contains(path) {
                        found.push(path.clone());
                    }
                }
                named(&t.title, cwd, &mut found);
                if let Some(input) = &t.input {
                    named(input, cwd, &mut found);
                }
            }
            Entry::Agent { text } => named(text, cwd, &mut found),
            _ => {}
        }
        // the turn's last answer: no other answer follows before the user's next message
        let ends = matches!(e, Entry::Agent { .. })
            && entries[i + 1..].iter().take_while(|m| !matches!(m, Entry::User { .. })).all(|m| !matches!(m, Entry::Agent { .. }));
        if ends {
            let pics: Vec<String> = found.iter().filter(|p| !mine.contains(p) && Path::new(p).is_file()).take(MAX).cloned().collect();
            if !pics.is_empty() {
                out.insert(i, pics);
            }
        }
    }
    out
}

/// The gallery under an answer; returns (picture clicked to open large, picture to place on the canvas).
pub fn gallery(ui: &mut Ui, pics: &[String]) -> (Option<String>, Option<String>) {
    let t = Tokens::get(ui.ctx());
    let (mut open, mut place) = (None, None);
    let w = ui.available_width();
    let (cols, side) = match pics.len() {
        1 => (1, (w * 0.75).min(320.0)),
        2 => (2, ((w - 8.0) / 2.0).min(200.0)),
        _ => (3, ((w - 16.0) / 3.0).min(150.0)),
    };
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        ui.set_max_width(cols as f32 * (side + 8.0));
        for (k, p) in pics.iter().enumerate() {
            // one picture keeps its own shape; several share a row
            let h = if pics.len() == 1 { side / super::attach::image_aspect(ui, p).unwrap_or(1.5).clamp(0.6, 3.0) } else { side * 0.8 };
            let (r, resp) = ui.allocate_exact_size(vec2(side, h + 26.0), Sense::click());
            let pic = Rect::from_min_size(r.min, vec2(side, h));
            ui.painter().rect_filled(pic, CornerRadius::same(10), Color32::WHITE);
            super::attach::picture(ui, p, pic.shrink(1.0), 10);
            ui.painter().rect_stroke(
                pic,
                CornerRadius::same(10),
                Stroke::new(1.0, if resp.hovered() { t.accent } else { t.divider }),
                StrokeKind::Inside,
            );
            // the name under it
            let name = super::attach::name_of(p);
            let g = ui.painter().layout(name, egui::FontId::proportional(11.0), t.text_dim, side);
            ui.painter().with_clip_rect(Rect::from_min_size(egui::pos2(r.left(), pic.bottom() + 6.0), vec2(side, 16.0))).galley(
                egui::pos2(r.left() + 2.0, pic.bottom() + 6.0),
                g,
                t.text_dim,
            );
            // on hover: Place on canvas
            let near = ui.rect_contains_pointer(pic);
            if near {
                let label = tl!("Place on canvas");
                let gl = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(11.5), Color32::WHITE);
                let b = Rect::from_min_size(egui::pos2(pic.left() + 8.0, pic.bottom() - 34.0), vec2(gl.size().x + 34.0, 26.0));
                let br = ui.interact(b, ui.id().with(("media-place", k)), Sense::click());
                ui.painter().add(
                    egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(60) }
                        .as_shape(b, CornerRadius::same(13)),
                );
                ui.painter().rect_filled(b, CornerRadius::same(13), if br.hovered() { t.accent } else { t.accent_strong });
                icons::paint(ui, "plus", Rect::from_center_size(b.left_center() + vec2(14.0, 0.0), vec2(12.0, 12.0)), Color32::WHITE);
                ui.painter().galley(egui::pos2(b.left() + 24.0, b.center().y - gl.size().y / 2.0), gl, Color32::WHITE);
                if br.clicked() {
                    place = Some(p.clone());
                    continue;
                }
            }
            // the file's name, not where it is (agents write to temporary folders)
            if resp.on_hover_text(super::attach::name_of(p)).clicked() {
                open = Some(p.clone());
            }
        }
    });
    (open, place)
}

/// Place the picture at `path` on the canvas (embedded), scaled down to fit the first artboard with a margin when it
/// is larger, and selected.
pub fn place(app: &mut crate::SplinxApp, path: &str) -> Result<serde_json::Value, String> {
    use serde_json::json;
    if app.session.active().is_none() {
        app.run("file.new", json!({"width": 800, "height": 600}))?;
    }
    app.run("file.place", json!({"path": path, "link": false}))?;
    let (bounds, board) = {
        let d = app.session.doc().map_err(|e| e.to_string())?;
        let b = d.selection.objects.iter().filter_map(|id| d.doc.node(*id).and_then(|n| n.geometric_bounds())).reduce(|a, c| a.union(c));
        (b, d.doc.artboards.first().map(|a| a.rect))
    };
    if let (Some(b), Some(a)) = (bounds, board) {
        let k = ((a.width() * 0.9) / b.width().max(1.0)).min((a.height() * 0.9) / b.height().max(1.0));
        if k < 1.0 {
            app.run("object.scale", json!({"sx": k * 100.0, "sy": k * 100.0, "uniform": true}))?;
        }
    }
    Ok(json!({"placed": path}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture's tooltip names the file, without the (temporary) folder it is in.
    #[test]
    fn a_pictures_tooltip_is_its_file_name() {
        use egui_kittest::kittest::Queryable;
        let path = "/var/folders/xy/T/Agent Workspace/run-1/fig.png".to_string();
        let pics = vec![path.clone()];
        let mut fonts = false;
        let mut h = egui_kittest::Harness::new_ui(|ui| {
            if !fonts {
                // the UI fonts take effect from the next frame
                crate::theme::install_fonts(ui.ctx());
                fonts = true;
                return;
            }
            gallery(ui, &pics);
        });
        h.run_steps(2);
        h.hover_at(egui::pos2(60.0, 60.0));
        for _ in 0..12 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        assert!(h.query_by_label("fig.png").is_some(), "the name shows");
        assert!(h.query_by_label(&path).is_none(), "the folder doesn't");
    }

    #[test]
    fn a_turns_pictures_are_the_ones_it_wrote_or_named() {
        let dir = std::env::temp_dir().join(format!("sx-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fig = dir.join("fig.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 255])).save(&fig).unwrap();
        let rel = dir.join("plot.jpg");
        image::RgbImage::from_pixel(4, 4, image::Rgb([0, 0, 0])).save(&rel).unwrap();
        let cwd = dir.to_string_lossy().to_string();
        let entries = vec![
            Entry::User { text: "plot it".into(), chips: vec![] },
            Entry::Agent { text: format!("Saved `{}` and also plot.jpg, see missing.png.", fig.display()) },
        ];
        let m = of_turns(&entries, &cwd);
        assert_eq!(m.get(&1).map(Vec::len), Some(2), "{m:?}");
        // a picture the user attached isn't the agent's
        let mut e2 = entries.clone();
        e2[0] = Entry::User { text: "look".into(), chips: vec![format!("{}{}", super::super::attach::CHIP, fig.display())] };
        assert_eq!(of_turns(&e2, &cwd).get(&1).map(Vec::len), Some(1));
    }
}
