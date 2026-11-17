//! The captions over the canvas: the cue at the playhead in the document's caption style, drawn over the
//! narration's artboard as the export burns them in, so the look is judged where it will be seen.
//!
//! - **Pop-on**: the cue appears whole and is replaced by the next; with **word highlight**, the word being spoken
//!   is in the highlight colour, those said before it in the text colour, those to come dimmed.
//! - **Roll-up**: caption lines scroll up as their words arrive, the last two in view; the newest line slides in.
//! - **Paint-on**: the cue's words appear one by one as they are spoken, in place (the line doesn't shift).
//!
//! Without word timing a cue's words share its time by their characters.

use egui::{Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, pos2, vec2};
use splinx_doc::captions::{Cue, Highlight, Mode, Placement, Style};

use super::assemble::CueOut;
use crate::SplinxApp;

/// Lines in view in roll-up.
pub const ROLL_LINES: usize = 2;
/// Seconds a roll-up line takes to slide up.
const ROLL_SLIDE: f64 = 0.18;

/// Draw the captions at the playhead over the narration's artboard (when shown, on its document).
pub fn captions(app: &SplinxApp, painter: &Painter, xf: &crate::canvas::Xf) {
    let asm = &app.narration.asm;
    if !app.narration.view.captions || asm.cues.is_empty() {
        return;
    }
    let Some(st) = app.session.active() else { return };
    if asm.doc != Some(st.uid) || !app.script.timeline.ready() {
        return;
    }
    let Some(ab) = st.doc.artboards.first() else { return };
    let r = ab.rect;
    let (a, b) = (xf.to_screen(splinx_geom::Point::new(r.x0, r.y0)), xf.to_screen(splinx_geom::Point::new(r.x1, r.y1)));
    let frame = Rect::from_two_pos(a, b);
    let t = super::playhead(app);
    draw(painter, frame, &asm.cues, t, &asm.narration.captions.style);
}

fn color(hex: &str, fallback: Color32) -> Color32 {
    splinx_color::Color::from_hex(hex)
        .map(|c| {
            let [r, g, b, _] = c.to_rgba8(1.0);
            Color32::from_rgb(r, g, b)
        })
        .unwrap_or(fallback)
}

/// One word to draw: its text, when it starts to be said (output seconds).
#[derive(Clone, Debug)]
struct W {
    text: String,
    start: f64,
}

/// A cue's lines as timed words (the cue's own timing, else shared by characters).
fn lines_of(c: &Cue) -> Vec<Vec<W>> {
    let n = c.text.split_whitespace().count();
    let timed = c.words.len() == n;
    let total: usize = c.text.split_whitespace().map(|w| w.chars().count() + 1).sum::<usize>().max(1);
    let mut k = 0;
    let mut acc = 0usize;
    c.text
        .split('\n')
        .map(|line| {
            line.split_whitespace()
                .map(|w| {
                    let a = if timed {
                        c.words[k].start
                    } else {
                        let a = c.start + (c.end - c.start) * acc as f64 / total as f64;
                        acc += w.chars().count() + 1;
                        a
                    };
                    k += 1;
                    W { text: w.to_string(), start: a }
                })
                .collect()
        })
        .collect()
}

/// What shows at `t`: lines of words, each word with its colour (None: not shown yet, but its room kept), and how
/// far the block has slid (roll-up: 0 … 1 of a line).
/// Lines of words, each with its colour (None: its room kept, not drawn).
type Shown = Vec<Vec<(String, Option<Color32>)>>;

fn shown(cues: &[CueOut], t: f64, style: &Style, text: Color32, hi: Color32) -> (Shown, f32) {
    let dim = text.gamma_multiply(0.55);
    match style.mode {
        Mode::PopOn | Mode::PaintOn => {
            let Some(q) = cues.iter().find(|c| c.cue.start <= t && t < c.cue.end) else { return (Vec::new(), 0.0) };
            let lines = lines_of(&q.cue);
            let all: Vec<&W> = lines.iter().flatten().collect();
            // the word being spoken: the last started (through the pause after it)
            let cur = all.iter().rposition(|w| w.start <= t);
            let mut k = 0;
            let out = lines
                .iter()
                .map(|l| {
                    l.iter()
                        .map(|w| {
                            let i = k;
                            k += 1;
                            let c = match style.mode {
                                Mode::PaintOn => (w.start <= t).then_some(text),
                                _ if style.highlight == Highlight::Word => Some(match cur {
                                    Some(c) if c == i => hi,
                                    Some(c) if i < c => text,
                                    _ => dim,
                                }),
                                _ => Some(text),
                            };
                            (w.text.clone(), c)
                        })
                        .collect()
                })
                .collect();
            (out, 0.0)
        }
        Mode::RollUp => {
            // every caption line in order, the ones begun by `t`; a pause longer than the cue's end + 1 s clears them
            let mut begun: Vec<(f64, Vec<W>)> = Vec::new();
            let mut last_end = f64::NEG_INFINITY;
            for q in cues.iter().filter(|c| c.cue.start <= t) {
                if q.cue.start > last_end + 1.0 {
                    begun.clear();
                }
                last_end = last_end.max(q.cue.end);
                for l in lines_of(&q.cue) {
                    if let Some(first) = l.first().map(|w| w.start)
                        && first <= t
                    {
                        begun.push((first, l));
                    }
                }
            }
            if t > last_end + 1.0 {
                return (Vec::new(), 0.0);
            }
            let from = begun.len().saturating_sub(ROLL_LINES);
            let newest = begun.last().map_or(f64::NEG_INFINITY, |l| l.0);
            let slide = (((t - newest) / ROLL_SLIDE).clamp(0.0, 1.0)) as f32;
            let lines = begun[from..].iter().map(|(_, l)| l.iter().map(|w| (w.text.clone(), (w.start <= t).then_some(text))).collect()).collect();
            (lines, if begun.len() > 1 { 1.0 - slide } else { 0.0 })
        }
    }
}

/// Draw the captions shown at `t` in `frame` (screen points), in `style`.
pub fn draw(painter: &Painter, frame: Rect, cues: &[CueOut], t: f64, style: &Style) {
    if frame.height() < 20.0 || !t.is_finite() {
        return;
    }
    let text = color(&style.color, Color32::WHITE);
    let hi = color(&style.highlight_color, Color32::from_rgb(124, 140, 255));
    let (lines, slide) = shown(cues, t, style, text, hi);
    if lines.is_empty() {
        return;
    }
    let size = (style.size as f32 * frame.height()).max(6.0);
    let family = match style.font.as_deref().map(str::to_lowercase) {
        Some(f) if f.contains("mono") || f.contains("menlo") || f.contains("courier") => FontFamily::Monospace,
        _ => FontFamily::Proportional,
    };
    let font = FontId::new(size, family);
    let lead = size * 1.25;
    let space = painter.layout_no_wrap(" ".into(), font.clone(), text).size().x;
    // each line's words laid out (the room of words not shown yet kept, so nothing shifts)
    let laid: Vec<Vec<(std::sync::Arc<egui::Galley>, Option<Color32>)>> =
        lines.iter().map(|l| l.iter().map(|(w, c)| (painter.layout_no_wrap(w.clone(), font.clone(), c.unwrap_or(text)), *c)).collect()).collect();
    let width = |l: &[(std::sync::Arc<egui::Galley>, Option<Color32>)]| {
        l.iter().map(|(g, _)| g.size().x).sum::<f32>() + space * l.len().saturating_sub(1) as f32
    };
    let block_w = laid.iter().map(|l| width(l)).fold(0.0, f32::max);
    let block_h = lead * (laid.len() as f32 - 1.0) + size * 1.15;
    let pad = vec2(size * 0.55, size * 0.32);
    let cy = frame.top() + style.position as f32 * frame.height();
    let top = (cy - block_h / 2.0).clamp(frame.top() + pad.y, (frame.bottom() - block_h - pad.y).max(frame.top()));
    let lower_third = style.placement == Placement::LowerThird;
    let left = if lower_third { frame.left() + frame.width() * 0.06 } else { frame.center().x - block_w / 2.0 };
    let clip = painter.with_clip_rect(frame.intersect(painter.clip_rect()));
    if style.plate {
        let plate = Rect::from_min_size(pos2(left, top), vec2(block_w, block_h)).expand2(pad);
        clip.rect_filled(plate, CornerRadius::same((size * 0.3).min(255.0) as u8), color(&style.plate_color, Color32::BLACK).gamma_multiply(0.78));
    }
    for (i, l) in laid.iter().enumerate() {
        let y = top + i as f32 * lead + slide * lead;
        let mut x = if lower_third { left } else { frame.center().x - width(l) / 2.0 };
        for (g, c) in l {
            let w = g.size().x;
            if let Some(c) = c {
                clip.galley(Pos2::new(x, y), g.clone(), *c);
            }
            x += w + space;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::narration::Source;
    use splinx_doc::captions::Word;

    fn cue(text: &str, start: f64, per: f64) -> CueOut {
        let words: Vec<Word> = text
            .split_whitespace()
            .enumerate()
            .map(|(i, w)| Word { text: w.into(), start: start + i as f64 * per, end: start + i as f64 * per + per * 0.8 })
            .collect();
        let end = words.last().map_or(start, |w| w.end);
        CueOut { cue: Cue { start, end, text: text.into(), words }, source: Source::Line(1), index: 0, edited: false }
    }

    #[test]
    fn each_display_mode_shows_what_it_should() {
        let cues = vec![cue("The forward process\nadds a little noise.", 0.0, 0.4), cue("Then a little more.", 3.0, 0.4)];
        let (w, h) = (Color32::WHITE, Color32::RED);
        // pop-on with word highlight: the third word lit, the ones before plain, the rest dimmed
        let st = Style { highlight: Highlight::Word, ..Style::default() };
        let (l, _) = shown(&cues, 0.85, &st, w, h);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0][2].1, Some(h));
        assert_eq!(l[0][0].1, Some(w));
        assert_eq!(l[1][0].1, Some(w.gamma_multiply(0.55)));
        // paint-on: words not said yet are hidden (their room kept)
        let st = Style { mode: Mode::PaintOn, ..Style::default() };
        let (l, _) = shown(&cues, 0.85, &st, w, h);
        assert_eq!(l[0].iter().filter(|x| x.1.is_some()).count(), 3);
        assert!(l[1].iter().all(|x| x.1.is_none()));
        // roll-up: the lines begun so far, the last two; the newest slides in
        let st = Style { mode: Mode::RollUp, ..Style::default() };
        let (l, slide) = shown(&cues, 3.05, &st, w, h);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1][0].0, "Then");
        assert!(slide > 0.0 && slide < 1.0);
        // between cues nothing shows in pop-on
        assert!(shown(&cues, 2.95, &Style::default(), w, h).0.is_empty());
    }
}
