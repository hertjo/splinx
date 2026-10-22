//! Palette cards: when the agent's `propose_palette` tool comes back, the chat shows its swatch
//! card (the PNG the tool wrote) with the role / hex / RGB table under it, outside the folded tool
//! activity, so the user sees the proposal the agent then asks about (`ask_user`: Use this
//! palette?). The table is the tool's Markdown, drawn by the answer renderer (colour chips
//! included); the card image is decoded once and kept as a texture.

use std::sync::Arc;

use egui::{CornerRadius, Margin, RichText, Stroke, TextureHandle, Ui};
use serde_json::Value;

use super::md_view::{self, MdCache};
use super::transcript::Tool;
use crate::theme::{self, Tokens};

/// A proposed palette as the chat shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaletteCard {
    /// The tool call it came from (one card per call).
    pub tool: String,
    /// The organisation (the card's title).
    pub name: String,
    /// `light` or `dark`.
    pub mode: String,
    /// The swatch card PNG, when the tool wrote one.
    pub card: Option<String>,
    /// The role / hex / RGB table (Markdown), with notes and sources.
    pub markdown: String,
}

/// Whether a tool call is `propose_palette`.
pub fn is_palette_tool(name: Option<&str>, title: &str) -> bool {
    [name.unwrap_or(title), title].into_iter().any(|n| super::canvas::splinx_tool(n) == Some("propose_palette"))
}

/// After tool call `id` changed: a finished `propose_palette` call gets its palette card (once).
pub fn follow(rt: &mut super::transcript::Runtime, id: &str) {
    use super::transcript::Entry;
    if !rt.palette_tools.contains(id) || rt.entries.iter().any(|e| matches!(e, Entry::Palette(p) if p.tool == id)) {
        return;
    }
    let card = rt.entries.iter().rev().find_map(|e| match e {
        Entry::Tool(t) if t.id == id => from_tool(t),
        _ => None,
    });
    if let Some(c) = card {
        rt.push(Entry::Palette(Box::new(c)));
    }
}

/// The first JSON object in a tool's output (its text may follow or precede an `[image]` line).
fn first_object(out: &str) -> Option<Value> {
    let start = out.find('{')?;
    serde_json::Deserializer::from_str(&out[start..]).into_iter::<Value>().next()?.ok().filter(Value::is_object)
}

/// The card for a finished `propose_palette` call, from its output (`None` until it completed
/// with a palette).
pub fn from_tool(t: &Tool) -> Option<PaletteCard> {
    if t.status != "completed" {
        return None;
    }
    let info = first_object(t.output.as_deref()?)?;
    let palette = info.get("palette").filter(|p| p.is_object())?;
    let s = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
    let mut markdown = s(info.get("markdown"));
    if markdown.trim().is_empty() {
        markdown = table_from_json(palette);
    }
    Some(PaletteCard {
        tool: t.id.clone(),
        name: Some(s(palette.get("brand"))).filter(|n| !n.is_empty()).unwrap_or_else(|| s(palette.get("name"))),
        mode: s(palette.get("theme")),
        card: info.get("card").and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string),
        markdown,
    })
}

/// A role / hex / RGB table from the palette JSON's `rgb` map, for output without the Markdown.
fn table_from_json(p: &Value) -> String {
    let mut out = String::from("| Role | Hex | RGB |\n|---|---|---|\n");
    let Some(rgb) = p.get("rgb").and_then(Value::as_object) else { return String::new() };
    for (role, c) in rgb {
        let v: Vec<u8> = c.as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x.min(255) as u8).collect()).unwrap_or_default();
        if let [r, g, b] = v[..] {
            out.push_str(&format!("| {role} | `#{r:02X}{g:02X}{b:02X}` | {r}, {g}, {b} |\n"));
        }
    }
    out
}

/// The card's image as a texture, decoded once per path (`None`: missing or not an image).
fn texture(ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
    let id = egui::Id::new(("agent-palette-card", path));
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        return t;
    }
    let tex = std::fs::read(path).ok().and_then(|b| image::load_from_memory(&b).ok()).map(|img| {
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        ctx.load_texture(format!("palette:{path}"), color, egui::TextureOptions::LINEAR)
    });
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// Draw a palette card: a title, the swatch card (fitted to the width, at most its own size at
/// 2× pixels) and the table.
pub fn draw(ui: &mut Ui, i: usize, c: &PaletteCard, md: &mut MdCache, env: &mut md_view::Env) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = match (c.name.is_empty(), c.mode.is_empty()) {
                (false, false) => format!("Proposed palette: {} ({})", c.name, c.mode),
                (false, true) => format!("Proposed palette: {}", c.name),
                _ => "Proposed palette".to_string(),
            };
            ui.label(RichText::new(title).font(theme::semibold(12.5)).color(t.text_strong));
            ui.add_space(6.0);
            if let Some(tex) = c.card.as_deref().and_then(|p| texture(ui.ctx(), p)) {
                let px = tex.size_vec2() / 2.0;
                let fit = (ui.available_width() / px.x).min(1.0);
                ui.add(egui::Image::new(&tex).fit_to_exact_size(px * fit).corner_radius(CornerRadius::same(6)));
                ui.add_space(6.0);
            }
            if !c.markdown.trim().is_empty() {
                let blocks: Arc<Vec<super::markdown::Block>> = md_view::blocks(ui.ctx(), md, i, &c.markdown);
                md_view::show(ui, &blocks, i, env, 0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(status: &str, output: &str) -> Tool {
        Tool {
            id: "t1".into(),
            title: "mcp__splinx__propose_palette".into(),
            kind: "other".into(),
            status: status.into(),
            output: Some(output.into()),
            ..Default::default()
        }
    }

    const OUT: &str = r##"{
  "palette": {"brand": "MIT CSAIL", "theme": "light", "main": "#A31F34", "rgb": {"main": [163, 31, 52], "bg": [255, 255, 255]}},
  "markdown": "**MIT CSAIL** (light)\n\n| Role | Hex | RGB | Used for |\n|---|---|---|---|\n| main | `#A31F34` | 163, 31, 52 | key words |\n",
  "json": "/tmp/p/palette.json",
  "card": "/tmp/p/card.png",
  "next": "ask_user"
}
[image]"##;

    #[test]
    fn a_finished_call_becomes_a_card() {
        let c = from_tool(&tool("completed", OUT)).expect("a card");
        assert_eq!((c.tool.as_str(), c.name.as_str(), c.mode.as_str(), c.card.as_deref()), ("t1", "MIT CSAIL", "light", Some("/tmp/p/card.png")));
        assert!(c.markdown.contains("| main | `#A31F34` |"));
        let blocks = super::super::markdown::parse(&c.markdown);
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, super::super::markdown::Block::Table { rows, .. } if rows[0][1][0].style.swatch == Some([163, 31, 52]))),
            "the table's hex gets a chip: {blocks:?}"
        );
        // The image first, then the text: found all the same.
        let c2 = from_tool(&tool("completed", &format!("[image]\n{OUT}"))).unwrap();
        assert_eq!(c2.card, c.card);
    }

    #[test]
    fn only_finished_palette_calls_with_a_palette() {
        assert!(from_tool(&tool("in_progress", OUT)).is_none());
        assert!(from_tool(&tool("failed", "the palette failed")).is_none());
        assert!(from_tool(&tool("completed", "not json")).is_none());
        assert!(from_tool(&tool("completed", "{\"x\": 1}")).is_none());
        assert!(is_palette_tool(Some("splinx/propose_palette"), "Propose palette"));
        assert!(is_palette_tool(None, "mcp__splinx__propose_palette"));
        assert!(!is_palette_tool(Some("mcp__splinx__screenshot"), "Screenshot"));
        assert!(!is_palette_tool(Some("mcp__other__propose_palette"), "propose_palette"), "another server's tool");
    }

    #[test]
    fn without_markdown_the_table_comes_from_the_rgb_values() {
        let out = r#"{"palette": {"name": "brand", "rgb": {"main": [163, 31, 52], "bad": [1, 2]}}}"#;
        let c = from_tool(&tool("completed", out)).unwrap();
        assert_eq!(c.markdown, "| Role | Hex | RGB |\n|---|---|---|\n| main | `#A31F34` | 163, 31, 52 |\n");
        assert_eq!((c.name.as_str(), c.card), ("brand", None));
    }

    #[test]
    fn a_finished_call_gets_one_card_after_it_saved_with_the_chat() {
        use super::super::transcript::{Entry, Runtime};
        let mut rt = Runtime::default();
        rt.push(Entry::Tool(tool("in_progress", "")));
        rt.palette_tools.insert("t1".into());
        follow(&mut rt, "t1");
        assert_eq!(rt.entries.len(), 1, "not finished yet");
        if let Entry::Tool(t) = &mut rt.entries[0] {
            *t = tool("completed", OUT);
        }
        follow(&mut rt, "t1");
        follow(&mut rt, "t1");
        assert_eq!(rt.entries.len(), 2, "one card per call");
        let Entry::Palette(c) = rt.entries[1].clone() else { panic!("{:?}", rt.entries[1]) };
        assert_eq!(c.name, "MIT CSAIL");
        assert_eq!(rt.entries[1].to_json()["kind"], "palette");
        // Another tool's output never makes a card.
        rt.push(Entry::Tool(Tool { id: "t2".into(), ..tool("completed", OUT) }));
        follow(&mut rt, "t2");
        assert_eq!(rt.entries.len(), 3);
        // Saved and loaded with the chat (as JSON), and replayed for a new session.
        let saved = super::super::history::save_entries(&rt.entries);
        let text = serde_json::to_string(&saved).unwrap();
        let back = super::super::history::load_entries(serde_json::from_str(&text).unwrap());
        let Entry::Palette(b) = &back[1] else { panic!("{back:?}") };
        assert_eq!((b.name.as_str(), b.card.as_deref(), b.markdown.as_str()), (c.name.as_str(), c.card.as_deref(), c.markdown.as_str()));
        assert!(super::super::history::replay(&back).contains("(proposed palette: MIT CSAIL)"));
    }

    #[test]
    fn the_card_image_is_decoded_once() {
        let dir = std::env::temp_dir().join(format!("splinx-palette-card-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("card.png");
        image::RgbaImage::from_pixel(8, 4, image::Rgba([163, 31, 52, 255])).save(&path).unwrap();
        let ctx = egui::Context::default();
        let p = path.to_string_lossy().into_owned();
        let tex = texture(&ctx, &p).expect("decoded");
        assert_eq!(tex.size(), [8, 4]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(texture(&ctx, &p).map(|t| t.id()), Some(tex.id()), "kept, not read again");
        assert!(texture(&ctx, "/no/such/card.png").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
