//! Speaker notes and the order of the slides, changed from the Deck view (the notes strip, a
//! drag in the slide strip, ⌥↑ / ⌥↓) or by command (`deck.setNotes`, `deck.moveSlide`). Each change
//! is written to the deck's LaTeX at once ([`super::source`]) and kept in the deck's own undo
//! history (`deck.undo`, `deck.redo`; ⌘Z and ⇧⌘Z while the Deck view shows).
//!
//! A move shows at once: the slides and their pictures take their new places in the view, then the
//! PDF is rebuilt in the background. Notes don't change the slides, so they need no rebuild.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use super::model::{self, Page};
use super::{DeckView, source};

/// Changes kept for undo.
const KEPT: usize = 100;

/// One change to the deck's source: each file's text before and after, and for a move the frames'
/// new order (`order[new] = old`).
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub label: &'static str,
    pub files: Vec<(PathBuf, String, String)>,
    pub order: Option<Vec<usize>>,
}

/// The notes strip's text for one frame while it is typed in (written on leaving the strip or
/// the slide).
#[derive(Clone, Debug, PartialEq)]
pub struct NotesDraft {
    pub frame: usize,
    pub text: String,
}

/// Write the notes being typed, if they changed.
pub fn commit(v: &mut DeckView) -> Result<(), String> {
    let Some(d) = v.notes_draft.take() else { return Ok(()) };
    if v.deck.frames.get(d.frame).is_some_and(|f| f.notes != d.text.trim()) {
        set_notes(v, d.frame, &d.text)?;
    }
    Ok(())
}

/// The deck's undo and redo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    pub undo: Vec<Change>,
    pub redo: Vec<Change>,
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write `files` (path, text), keeping the source editor in step: a file open there unsaved is
/// left alone (the change is refused before).
fn write(v: &mut DeckView, files: &[(&Path, &str)]) -> Result<(), String> {
    if let Some(e) = v.editor.as_ref().filter(|e| e.dirty() && files.iter().any(|(p, _)| *p == e.path)) {
        return Err(crate::i18n::fmt(
            tl!("{file} has unsaved changes in the editor: save or close it first"),
            &[("file", &e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())],
        ));
    }
    for (path, text) in files {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(e) = v.editor.as_mut().filter(|e| e.path == *path) {
            e.text = (*text).to_string();
            e.saved = (*text).to_string();
        }
    }
    Ok(())
}

fn remember(v: &mut DeckView, c: Change) {
    v.history.undo.push(c);
    if v.history.undo.len() > KEPT {
        v.history.undo.remove(0);
    }
    v.history.redo.clear();
}

/// The frame a slide (0-based page) belongs to.
pub fn frame_of(v: &DeckView, slide: usize) -> Option<usize> {
    v.deck.pages.get(slide).map(|p| p.frame)
}

/// Set frame `frame`'s speaker notes (`deck.setNotes`).
pub fn set_notes(v: &mut DeckView, frame: usize, notes: &str) -> Result<Value, String> {
    let f = v.deck.frames.get(frame).ok_or_else(|| tl!("No such slide").to_string())?;
    let (Some(path), Some(first), Some(last)) = (f.file.clone(), f.line, f.end_line) else {
        return Err(tl!("The slide's source isn't known: rebuild the deck").to_string());
    };
    let before = read(&path)?;
    let after = source::set_notes(&before, first, last, notes)?;
    if after != before {
        write(v, &[(&path, &after)])?;
        remember(v, Change { label: "Notes", files: vec![(path, before, after)], order: None });
        refresh(v);
    }
    let f = &v.deck.frames[frame];
    Ok(json!({"slide": f.first + 1, "notes": f.notes}))
}

/// Frames `0..n` with `from` taken out and put at `to`.
fn reordered(n: usize, from: usize, to: usize) -> Vec<usize> {
    let mut o: Vec<usize> = (0..n).collect();
    let f = o.remove(from);
    o.insert(to.min(n - 1), f);
    o
}

/// Move frame `from` to be frame `to` (both 0-based, in the order shown; `deck.moveSlide`).
pub fn move_frame(v: &mut DeckView, from: usize, to: usize) -> Result<Value, String> {
    let n = v.deck.frames.len();
    if from >= n || to >= n {
        return Err(format!("slide must be 1 to {}", v.count()));
    }
    if from == to {
        return Ok(json!({"moved": false, "slide": v.deck.frames[from].first + 1}));
    }
    let (all, idx) = model::sources(&v.deck.dir, &v.deck.main, v.deck.mapped);
    // A frame's source, checked against what the view knows of it.
    let src = |i: usize| -> Result<usize, String> {
        let f = &v.deck.frames[i];
        let at = f
            .src
            .and_then(|s| idx.get(s).copied())
            .filter(|&a| all.get(a).is_some_and(|s| Some(&s.file) == f.file.as_ref() && Some(s.line) == f.line));
        at.ok_or_else(|| tl!("The slide's source has changed since the deck was built: rebuild it first").to_string())
    };
    // The unnumbered frames (a closing slide) whose pages the page map counts with frame `a`'s.
    let tail = |a: usize| (a + 1..all.len()).take_while(|&j| v.deck.mapped && !all[j].numbered).last();
    let (a, t) = (src(from)?, src(to)?);
    if tail(a).is_some() {
        return Err(tl!("The slide ends with an unnumbered slide after it: move it in the source").to_string());
    }
    let span = |a: usize| -> Result<(PathBuf, usize, usize), String> {
        let s = &all[a];
        let end = s.end_line.ok_or_else(|| tl!("The slide ends in another file than it starts: move it in the source").to_string())?;
        Ok((s.file.clone(), s.line, end))
    };
    let (file, first, last) = span(a)?;
    let (tfile, tfirst, tlast) = span(t)?;
    let text = read(&file)?;
    source::movable(&text, first, last)?;
    let ttext = if tfile == file { text.clone() } else { read(&tfile)? };
    source::movable(&ttext, tfirst, tlast)?;
    // Before the frame it goes to when moving up; after it (and its closing slides) when down.
    let at = if to < from {
        tfirst
    } else {
        let end = tail(t).map_or(Some(tlast), |j| all[j].end_line.filter(|_| all[j].file == tfile));
        end.ok_or_else(|| tl!("The slide ends in another file than it starts: move it in the source").to_string())? + 1
    };
    let bad = || tl!("The slide's lines are not in its file any more: rebuild the deck").to_string();
    let (rest, block) = source::cut_lines(&text, first, last).ok_or_else(bad)?;
    let files = if tfile == file {
        let at = if at > last { at - (last - first + 1) } else { at };
        vec![(file, text, source::insert_lines(&rest, at, &block).ok_or_else(bad)?)]
    } else {
        let tnew = source::insert_lines(&ttext, at, &block).ok_or_else(bad)?;
        vec![(file, text, rest), (tfile, ttext, tnew)]
    };
    let writes: Vec<(&Path, &str)> = files.iter().map(|(p, _, a)| (p.as_path(), a.as_str())).collect();
    write(v, &writes)?;
    let order = reordered(n, from, to);
    permute(v, &order);
    remember(v, Change { label: "Move Slide", files, order: Some(order) });
    refresh(v);
    v.rebuild_at = Some(crate::now_ms() + super::edit::REBUILD_DELAY_MS);
    let f = &v.deck.frames[to];
    Ok(json!({"moved": true, "slide": f.first + 1, "slides": [f.first + 1, f.first + f.pages], "current": v.current + 1}))
}

/// Put the frames in a new order (`order[new] = old`): the pages, their sizes, fingerprints and
/// pictures move with them; the slide shown stays the same slide.
pub fn permute(v: &mut DeckView, order: &[usize]) {
    let old = std::mem::take(&mut v.deck.frames);
    let mut frames = Vec::with_capacity(old.len());
    let mut pages: Vec<Page> = Vec::with_capacity(v.deck.pages.len());
    let mut from: Vec<usize> = Vec::with_capacity(v.deck.pages.len());
    for (k, &i) in order.iter().enumerate() {
        let Some(f) = old.get(i) else { continue };
        let mut f = f.clone();
        for o in 0..f.pages {
            from.push(f.first + o);
            pages.push(Page { frame: k, overlay: o });
        }
        f.first = pages.len() - f.pages;
        frames.push(f);
    }
    let pick = |xs: &[usize]| from.iter().map(|&p| xs.get(p).copied().unwrap_or(p)).collect::<Vec<usize>>();
    v.sizes = from.iter().map(|&p| v.sizes.get(p).copied().unwrap_or((960.0, 540.0))).collect();
    if v.prints.len() >= from.len() {
        v.prints = from.iter().map(|&p| v.prints[p]).collect();
    }
    let order_now = Arc::new(pick(&v.order));
    v.current = from.iter().position(|&p| p == v.current).unwrap_or(0);
    v.deck.frames = frames;
    v.deck.pages = pages;
    v.order = order_now.clone();
    v.play = None;
    v.held = None;
    v.painted = None;
    v.reveal = true;
    v.notes_draft = None;
    if let Some(p) = v.pages.as_mut() {
        p.permute(&from, order_now);
    }
}

/// `order` undone: `inverse(order)[old] = new`.
fn inverse(order: &[usize]) -> Vec<usize> {
    let mut inv = vec![0; order.len()];
    for (new, &old) in order.iter().enumerate() {
        if let Some(x) = inv.get_mut(old) {
            *x = new;
        }
    }
    inv
}

/// Read the frames' sources again after a change: their lines, titles and notes (the source is in
/// the order shown).
pub fn refresh(v: &mut DeckView) {
    let (all, idx) = model::sources(&v.deck.dir, &v.deck.main, v.deck.mapped);
    let mut ids: Vec<usize> = v.deck.frames.iter().filter_map(|f| f.src).collect();
    ids.sort_unstable();
    let mut ids = ids.into_iter();
    for f in v.deck.frames.iter_mut().filter(|f| f.src.is_some()) {
        f.src = ids.next();
        let Some(s) = f.src.and_then(|j| idx.get(j)).and_then(|&a| all.get(a)) else { continue };
        f.file = Some(s.file.clone());
        f.line = Some(s.line);
        f.end_line = s.end_line;
        f.title.clone_from(&s.title);
        f.notes.clone_from(&s.notes);
        f.is_frame = s.is_frame();
    }
}

/// Undo the deck's last change (`deck.undo`), or redo the last undone one (`deck.redo`).
pub fn undo(v: &mut DeckView, redo: bool) -> Result<Value, String> {
    let stack = if redo { &mut v.history.redo } else { &mut v.history.undo };
    let c = stack.pop().ok_or_else(|| if redo { tl!("Nothing to redo in the deck") } else { tl!("Nothing to undo in the deck") }.to_string())?;
    // The files as the change left them (else they changed since, and stay as they are).
    for (p, b, a) in &c.files {
        let want = if redo { b } else { a };
        if read(p)? != *want {
            return Err(crate::i18n::fmt(
                tl!("{file} changed since: the deck's undo can't go back past that"),
                &[("file", &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())],
            ));
        }
    }
    let writes: Vec<(&Path, &str)> = c.files.iter().map(|(p, b, a)| (p.as_path(), if redo { a.as_str() } else { b.as_str() })).collect();
    if let Err(e) = write(v, &writes) {
        let stack = if redo { &mut v.history.redo } else { &mut v.history.undo };
        stack.push(c);
        return Err(e);
    }
    if let Some(order) = &c.order {
        permute(v, &if redo { order.clone() } else { inverse(order) });
        v.rebuild_at = Some(crate::now_ms() + super::edit::REBUILD_DELAY_MS);
    }
    refresh(v);
    let label = c.label;
    if redo {
        v.history.undo.push(c)
    } else {
        v.history.redo.push(c)
    }
    Ok(json!({if redo { "redone" } else { "undone" }: label, "current": v.current + 1}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_and_their_inverse() {
        assert_eq!(reordered(4, 0, 2), [1, 2, 0, 3]);
        assert_eq!(reordered(4, 3, 0), [3, 0, 1, 2]);
        let o = reordered(5, 1, 4);
        let inv = inverse(&o);
        let back: Vec<usize> = (0..5).map(|i| o[inv[i]]).collect();
        assert_eq!(back, [0, 1, 2, 3, 4]);
    }
}
