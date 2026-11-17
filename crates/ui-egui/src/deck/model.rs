//! A deck folder as the viewer reads it (no TeX run): `deck.json`, the presentation PDF
//! (`build/<slug>.pdf`), the theme's page map (`<job>.pagemap`: "page frame anim" per page), the
//! frames of `main.tex` and of the files it `\input`s (where each one's source is) and the
//! animations the frames show
//! (`figs/<base>.slides.json` from `Anim.beamer`: frame count, rate, key frames, the script).
//!
//! An animation frame of the presentation PDF has one page per key frame of its `\janim` call:
//! arriving on its k-th page plays the animation's frames from key k − 1 (frame 1 for the
//! first) to key k and holds there, like the web build stopping at its slide stops.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Pages of a deck read, at most (a page map or PDF claiming more is cut there).
pub const MAX_PAGES: usize = 5000;
/// Bytes of a `main.tex`, page map or manifest read, at most.
const MAX_TEXT: u64 = 8 << 20;
/// `\input`s followed into files that `\input` more, at most; files and lines read in all.
const MAX_INPUT_DEPTH: usize = 8;
const MAX_INPUT_FILES: usize = 500;
const MAX_SOURCE_LINES: usize = 500_000;

/// One page of the presentation PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The Beamer frame it belongs to (index into [`Deck::frames`]).
    pub frame: usize,
    /// Its overlay within the frame (0-based).
    pub overlay: usize,
}

/// A Beamer frame: its pages and its source.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Its first page (0-based) and how many pages it has.
    pub first: usize,
    pub pages: usize,
    /// The file its source is in (the main file or one it `\input`s), the 1-based line of its
    /// `\begin{frame}` there, and of its `\end{frame}`.
    pub file: Option<PathBuf>,
    pub line: Option<usize>,
    pub end_line: Option<usize>,
    /// Its title as the source writes it (may hold TeX).
    pub title: String,
    /// The animation it shows (index into [`Deck::anims`]), when the page map marks it as one.
    pub anim: Option<usize>,
    /// Its speaker notes (the `\note`s in its source, as plain text).
    pub notes: String,
    /// Its source among the frames [`sources`] reads (the numbered ones when the page map is used).
    pub src: Option<usize>,
    /// Its source is a `\begin{frame}` (which can hold notes), not one of the theme's own slides.
    pub is_frame: bool,
}

/// An animation rendered into the deck by `Anim.beamer`.
#[derive(Clone, Debug, PartialEq)]
pub struct Anim {
    /// Its file name base (`step1`: `figs/step1-1.pdf` …).
    pub base: String,
    /// The frames' path without `-k.pdf` (`<deck>/figs/step1`).
    pub prefix: PathBuf,
    pub frames: usize,
    pub fps: f64,
    /// The frames the PDF's overlays show, 1-based, ascending.
    pub keyframes: Vec<usize>,
    /// Its size in points (the frames' page size).
    pub width: f64,
    pub height: f64,
    /// The script that draws it (`figs/<base>.py`, or the one naming the animation).
    pub script: Option<PathBuf>,
}

impl Anim {
    /// The PDF of frame `k` (1-based).
    pub fn frame_path(&self, k: usize) -> PathBuf {
        let mut s = self.prefix.clone().into_os_string();
        s.push(format!("-{k}.pdf"));
        PathBuf::from(s)
    }
}

/// A deck: its folder, its files and how its pages map to frames, sources and animations.
#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub dir: PathBuf,
    pub title: String,
    pub slug: String,
    /// The main TeX file's name (`main.tex`).
    pub main: String,
    /// The presentation PDF shown (`build/<slug>.pdf`, else `<job>.pdf`); may not exist yet.
    pub pdf: PathBuf,
    pub pages: Vec<Page>,
    pub frames: Vec<Frame>,
    pub anims: Vec<Anim>,
    /// The pages come from the build's page map (which numbers only the numbered frames), not
    /// guessed from the source.
    pub mapped: bool,
}

/// What the Edit button does on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum EditTarget {
    /// An animation's script.
    Script(PathBuf),
    /// A TeX file of the deck (the main file or one it `\input`s) at a 1-based line.
    Tex(PathBuf, usize),
}

impl Deck {
    pub fn tex_path(&self) -> PathBuf {
        self.dir.join(&self.main)
    }

    /// The animation page `page` shows, and the frames (1-based, `from` < `to`) arriving there
    /// plays; `None` for a static page (or an animation page whose overlay holds still).
    pub fn segment(&self, page: usize) -> Option<(usize, usize, usize)> {
        let p = self.pages.get(page)?;
        let f = self.frames.get(p.frame)?;
        let a = f.anim?;
        let anim = self.anims.get(a)?;
        if anim.keyframes.len() != f.pages {
            return None;
        }
        let to = *anim.keyframes.get(p.overlay)?;
        let from = if p.overlay == 0 { 1 } else { *anim.keyframes.get(p.overlay - 1)? };
        (from < to && to <= anim.frames).then_some((a, from, to))
    }

    /// The animation a page belongs to (any of its overlays).
    pub fn anim_of(&self, page: usize) -> Option<usize> {
        self.frames.get(self.pages.get(page)?.frame)?.anim
    }

    /// Where Edit goes from page `page`: the animation's script, else the frame's source line.
    pub fn edit_target(&self, page: usize) -> Option<EditTarget> {
        let f = self.frames.get(self.pages.get(page)?.frame)?;
        if let Some(script) = f.anim.and_then(|a| self.anims.get(a)).and_then(|a| a.script.clone()) {
            return Some(EditTarget::Script(script));
        }
        match (&f.file, f.line) {
            (Some(file), Some(line)) => Some(EditTarget::Tex(file.clone(), line)),
            _ => Some(EditTarget::Tex(self.tex_path(), 1)),
        }
    }

    /// The page shown for a 1-based line of the TeX file `file` (the first page of the frame
    /// holding it).
    pub fn page_of_line(&self, file: &Path, line: usize) -> Option<usize> {
        self.frames
            .iter()
            .find(|f| f.file.as_deref() == Some(file) && f.line.is_some_and(|a| a <= line) && f.end_line.is_none_or(|b| line <= b))
            .map(|f| f.first)
    }
}

fn read_text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_TEXT {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// The deck folder `path` names: the folder itself (with a `deck.json` or a main `.tex`), its
/// `deck.json`, or its presentation PDF (`build/<slug>.pdf` or `<job>.pdf` beside `deck.json`).
pub fn deck_dir(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        return (path.join("deck.json").is_file() || beamer_main(path).is_some()).then(|| path.to_path_buf());
    }
    let name = path.file_name()?.to_str()?;
    let parent = path.parent()?;
    if name == "deck.json" {
        return Some(parent.to_path_buf());
    }
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".pdf") || lower.ends_with("-handout.pdf") || lower.ends_with("-notes.pdf") {
        return None;
    }
    let stem = &name[..name.len() - 4];
    // build/<slug>.pdf
    if parent.file_name().and_then(|n| n.to_str()) == Some("build")
        && let Some(dir) = parent.parent()
        && dir.join("deck.json").is_file()
    {
        let cfg = config(dir);
        return (cfg.1 == stem).then(|| dir.to_path_buf());
    }
    // <job>.pdf next to deck.json, or next to its Beamer source
    if parent.join("deck.json").is_file() || beamer_main(parent).is_some() {
        let main = config(parent).2;
        return (main.strip_suffix(".tex") == Some(stem)).then(|| parent.to_path_buf());
    }
    None
}

/// A folder without `deck.json`: its Beamer source (`main.tex`, else the only `.tex` with a
/// `\documentclass…{beamer}` and a PDF beside it), e.g. `Anim.beamer`'s example lecture.
pub fn beamer_main(dir: &Path) -> Option<String> {
    let is_beamer = |p: &Path| read_text(p).is_some_and(|t| t.contains("{beamer}") && t.contains("\\begin{document}"));
    if is_beamer(&dir.join("main.tex")) {
        return Some("main.tex".into());
    }
    let mut found = vec![];
    for e in std::fs::read_dir(dir).ok()?.filter_map(Result::ok).take(500) {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "tex") && p.with_extension("pdf").is_file() && is_beamer(&p) {
            found.push(p.file_name()?.to_str()?.to_string());
        }
    }
    found.sort();
    // Variants the build writes (`-handout`, `-web`) aren't the deck.
    found.retain(|n| !n.ends_with("-handout.tex") && !n.ends_with("-notes.tex") && !n.ends_with("-web.tex") && !n.ends_with("-web-handout.tex"));
    (found.len() == 1).then(|| found.remove(0))
}

/// (title, slug, main) from `deck.json` (defaults as `deck build` has them).
fn config(dir: &Path) -> (String, String, String) {
    let cfg: Value = read_text(&dir.join("deck.json")).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("deck").to_string();
    let slug = cfg["slug"].as_str().map(str::to_string).unwrap_or_else(|| slugify(&folder));
    let title = cfg["title"].as_str().filter(|t| !t.trim().is_empty()).map(str::to_string);
    let main = match cfg["main"].as_str().filter(|m| m.ends_with(".tex") && !m.contains("..")) {
        Some(m) => m.to_string(),
        None if cfg.is_null() => beamer_main(dir).unwrap_or_else(|| "main.tex".into()),
        None => "main.tex".into(),
    };
    // Without deck.json: the source's \\title, else the folder's name.
    let title = title.or_else(|| {
        let tex = read_text(&dir.join(&main))?;
        let at = tex.find("\\title")?;
        let t = group(tex.get(at + "\\title".len()..)?)?.trim().to_string();
        (!t.is_empty() && !t.contains('\\')).then_some(t)
    });
    (title.unwrap_or(folder), slug, main)
}

/// `deck build`'s slug of a folder name.
fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "deck".into() } else { out }
}

/// The page map's lines: (page, frame number, anim) in order.
pub fn parse_pagemap(text: &str) -> Vec<(usize, usize, bool)> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let page = w.next()?.parse().ok()?;
            let frame = w.next()?.parse().ok()?;
            let anim = w.next()? == "1";
            Some((page, frame, anim))
        })
        .take(MAX_PAGES)
        .collect()
}

/// A frame's source: its file, its lines there, title and text. `numbered` is false for a frame
/// that doesn't count (`noframenumbering`): the page map gives its pages the previous frame's number.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSrc {
    pub file: PathBuf,
    pub line: usize,
    pub end_line: Option<usize>,
    pub title: String,
    pub text: String,
    pub numbered: bool,
    /// Its speaker notes ([`super::source::notes_of`]).
    pub notes: String,
}

impl FrameSrc {
    /// A `\begin{frame}` (not a slide the theme makes).
    pub fn is_frame(&self) -> bool {
        self.text.trim_start().starts_with("\\begin{frame}")
    }
}

/// A line of the document with its `\input`s spliced in (comments dropped): the file it is in
/// (index into the files read) and its 1-based line there.
#[derive(Clone, Debug, PartialEq)]
struct SrcLine {
    file: usize,
    line: usize,
    text: String,
}

/// The `\input{…}` / `\include{…}` calls in a line (comments dropped): each one's name and the
/// byte offset just past it.
fn inputs(line: &str) -> Vec<(&str, usize)> {
    let mut out = vec![];
    let mut from = 0;
    while let Some(at) = line[from..].find('\\').map(|i| from + i) {
        let rest = &line[at + 1..];
        let cmd = ["input", "include"]
            .into_iter()
            .find(|c| rest.starts_with(c) && !rest[c.len()..].chars().next().is_some_and(|ch| ch.is_ascii_alphabetic()));
        from = at + 1;
        let Some(cmd) = cmd else { continue };
        let after = &rest[cmd.len()..];
        let Some(name) = group(after) else { continue };
        // past the closing brace
        let skipped = after.len() - after.trim_start().len();
        let end = at + 1 + cmd.len() + skipped + name.len() + 2;
        out.push((name.trim(), end));
        from = end;
    }
    out
}

/// The file `\input{name}` reads: relative to the deck folder (as TeX runs there), else to the
/// including file's folder; `.tex` added when the name has no extension.
fn resolve_input(dir: &Path, including: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('#') || name.contains('\\') {
        return None;
    }
    let join = |base: &Path| name.split('/').filter(|c| !c.is_empty() && *c != ".").fold(base.to_path_buf(), |p, c| p.join(c));
    let bases: Vec<PathBuf> = if Path::new(name).is_absolute() {
        vec![PathBuf::from(name)]
    } else {
        let mut b = vec![join(dir)];
        if let Some(parent) = including.parent().filter(|p| *p != dir) {
            b.push(join(parent));
        }
        b
    };
    let has_ext = Path::new(name).extension().is_some();
    for base in bases {
        let mut tex = base.clone().into_os_string();
        tex.push(".tex");
        let candidates = if has_ext { vec![base] } else { vec![PathBuf::from(tex), base] };
        if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}

/// The lines of `path` with the files it `\input`s spliced in where they're read, recursively (a
/// missing or unreadable file is left out).
fn expand_into(dir: &Path, path: &Path, depth: usize, files: &mut Vec<PathBuf>, stack: &mut Vec<PathBuf>, out: &mut Vec<SrcLine>) {
    let Some(text) = read_text(path) else { return };
    let file = files.len();
    files.push(path.to_path_buf());
    stack.push(path.to_path_buf());
    for (i, raw) in text.lines().enumerate() {
        if out.len() >= MAX_SOURCE_LINES {
            break;
        }
        let line = uncomment(raw);
        let mut from = 0;
        for (name, end) in inputs(line) {
            out.push(SrcLine { file, line: i + 1, text: line[from..end].to_string() });
            from = end;
            if depth < MAX_INPUT_DEPTH
                && files.len() < MAX_INPUT_FILES
                && let Some(p) = resolve_input(dir, path, name)
                && !stack.contains(&p)
            {
                expand_into(dir, &p, depth + 1, files, stack, out);
            }
        }
        out.push(SrcLine { file, line: i + 1, text: line[from..].to_string() });
    }
    stack.pop();
}

/// Whether the deck's theme or preamble makes a frame at each `\section` (and `\subsection`):
/// its last `\AtBeginSection{…}` holds a frame (the Splinx theme's, unless `section slides=false`).
fn section_frames(dir: &Path, preamble: &str) -> (bool, bool) {
    // The theme first: the preamble loads it, then may set the hook again.
    let mut texts = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut stys: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension().is_some_and(|x| x == "sty") && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("beamertheme"))
            })
            .collect();
        stys.sort();
        texts.extend(stys.iter().take(20).filter_map(|p| read_text(p)).map(|t| t.lines().map(uncomment).collect::<Vec<_>>().join("\n")));
    }
    texts.push(preamble.to_string());
    let makes = |hook: &str| {
        let last = texts.iter().flat_map(|t| t.match_indices(hook).filter_map(|(at, _)| group(options(t.get(at + hook.len()..)?).1))).last();
        last.is_some_and(|body| body.contains("\\begin{frame}") || body.contains("\\frame"))
    };
    let squashed: String = preamble.chars().filter(|c| !c.is_whitespace()).collect();
    let off = squashed.contains("sectionslides=false");
    (makes("\\AtBeginSection") && !off, makes("\\AtBeginSubsection") && !off)
}

/// The frames of the deck's main file `main` in `dir` and of the files it `\input`s, in document
/// order, each with its own file and lines.
pub fn read_frames(dir: &Path, main: &str) -> Vec<FrameSrc> {
    let (mut files, mut out) = (vec![], vec![]);
    expand_into(dir, &dir.join(main), 0, &mut files, &mut vec![], &mut out);
    let preamble: String = out.iter().take_while(|l| !l.text.contains("\\begin{document}")).map(|l| format!("{}\n", l.text)).collect();
    let sections = section_frames(dir, &preamble);
    parse_lines(&out, &files, sections)
}

/// `line` without its TeX comment.
fn uncomment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'%' => return &line[..i],
            _ => i += 1,
        }
    }
    line
}

/// The text of the first `{…}` group at the start of `s` (after spaces), balanced.
fn group(s: &str) -> Option<&str> {
    let s = s.trim_start();
    let rest = s.strip_prefix('{')?;
    let mut depth = 1usize;
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return rest.get(..i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The frames of a Beamer source, in order: `\begin{frame}` … `\end{frame}` after
/// `\begin{document}` (outside comments), and the frames the Splinx theme's macros make.
pub fn parse_frames(tex: &str) -> Vec<FrameSrc> {
    let lines: Vec<SrcLine> = tex.lines().enumerate().map(|(i, l)| SrcLine { file: 0, line: i + 1, text: uncomment(l).to_string() }).collect();
    parse_lines(&lines, &[PathBuf::new()], (false, false))
}

/// Where `line` calls the macro `name` (not one whose name only starts so).
fn calls(line: &str, name: &str) -> Option<usize> {
    line.match_indices(name)
        .find(|(at, _)| !line[at + name.len()..].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '@'))
        .map(|(at, _)| at)
}

/// `rest` past its `<…>` and `[…]` options (as many as there are): the options and what follows.
fn options(mut rest: &str) -> (String, &str) {
    let mut opts = String::new();
    loop {
        let t = rest.trim_start();
        let Some((a, b)) = [('<', '>'), ('[', ']')].into_iter().find(|(a, _)| t.starts_with(*a)) else { return (opts, rest) };
        match t[a.len_utf8()..].split_once(b) {
            Some((o, r)) => {
                opts.push_str(o);
                opts.push(',');
                rest = r;
            }
            None => return (opts, ""),
        }
    }
}

/// The frames in `lines` (see [`parse_frames`]); `sections`: whether each `\section` /
/// `\subsection` makes a frame.
fn parse_lines(lines: &[SrcLine], files: &[PathBuf], sections: (bool, bool)) -> Vec<FrameSrc> {
    let mut out: Vec<FrameSrc> = vec![];
    let mut in_doc = !lines.iter().any(|l| l.text.contains("\\begin{document}"));
    let mut open: Option<(usize, FrameSrc)> = None;
    let path = |f: usize| files.get(f).cloned().unwrap_or_default();
    for l in lines {
        let line = l.text.as_str();
        if !in_doc {
            in_doc = line.contains("\\begin{document}");
            continue;
        }
        if let Some((file, f)) = open.as_mut() {
            f.text.push_str(line);
            f.text.push('\n');
            if f.title.is_empty()
                && let Some(at) = line.find("\\frametitle")
            {
                f.title = group(&line[at + "\\frametitle".len()..]).unwrap_or_default().to_string();
            }
            if line.contains("\\end{frame}") {
                // (an end in another file than its begin: no end line)
                f.end_line = (l.file == *file).then_some(l.line);
                out.extend(open.take().map(|(_, f)| f));
            }
            continue;
        }
        let one = |title: String, numbered: bool| FrameSrc {
            file: path(l.file),
            line: l.line,
            end_line: Some(l.line),
            title,
            text: format!("{line}\n"),
            numbered,
            notes: String::new(),
        };
        if let Some(at) = line.find("\\begin{frame}") {
            // \begin{frame}<…>[…]{Title}{Subtitle}
            let (opts, rest) = options(&line[at + "\\begin{frame}".len()..]);
            let title = group(rest).unwrap_or_default().to_string();
            let numbered = !opts.contains("noframenumbering");
            let mut f = FrameSrc {
                file: path(l.file),
                line: l.line,
                end_line: None,
                title,
                text: format!("{}\n", &line[at..]),
                numbered,
                notes: String::new(),
            };
            if f.text.contains("\\end{frame}") {
                f.end_line = Some(l.line);
                out.push(f);
            } else {
                open = Some((l.file, f));
            }
        } else if let Some(at) = calls(line, "\\tocframe") {
            let (opts, _) = options(&line[at + "\\tocframe".len()..]);
            let title = opts.trim_end_matches(',');
            out.push(one(if title.is_empty() { "Contents".into() } else { title.to_string() }, true));
        } else if calls(line, "\\closingslide").is_some() || calls(line, "\\thanksslide").is_some() {
            out.push(one(String::new(), false));
        } else if let Some((at, name)) = [("\\section", sections.0), ("\\subsection", sections.1)]
            .into_iter()
            .filter(|(_, on)| *on)
            .find_map(|(name, _)| calls(line, name).map(|at| (at, name)))
        {
            // \section[short]{Title} (\section* makes none)
            let rest = &line[at + name.len()..];
            if !rest.trim_start().starts_with('*') {
                let (_, rest) = options(rest);
                out.push(one(group(rest).unwrap_or_default().to_string(), true));
            }
        }
        if out.len() >= MAX_PAGES || line.contains("\\end{document}") {
            break;
        }
    }
    out.extend(open.map(|(_, f)| f));
    for f in out.iter_mut().filter(|f| f.text.contains("\\note")) {
        f.notes = super::source::notes_of(&f.text);
    }
    out
}

/// The frames of the deck's source the page map numbers (all of them when the pages are guessed),
/// each with the index into all of them it has.
pub fn sources(dir: &Path, main: &str, mapped: bool) -> (Vec<FrameSrc>, Vec<usize>) {
    let all = read_frames(dir, main);
    let idx = (0..all.len()).filter(|&i| !mapped || all[i].numbered).collect();
    (all, idx)
}

/// The animations `Anim.beamer` wrote into `figs/` (and the deck folder): their manifests.
pub fn read_anims(dir: &Path) -> Vec<Anim> {
    let mut out = vec![];
    for folder in [dir.join("figs"), dir.to_path_buf()] {
        let Ok(rd) = std::fs::read_dir(&folder) else { continue };
        let mut names: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.to_string_lossy().ends_with(".slides.json")).collect();
        names.sort();
        for path in names.into_iter().take(500) {
            let Some(m) = read_text(&path).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let Some(base) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".slides.json")).map(str::to_string) else {
                continue;
            };
            let frames = m["frames"].as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=100_000).contains(n));
            let Some(frames) = frames else { continue };
            let mut keyframes: Vec<usize> = m["keyframes"]
                .as_array()
                .map(|a| a.iter().filter_map(|k| k.as_u64().and_then(|k| usize::try_from(k).ok())).collect())
                .unwrap_or_default();
            keyframes.retain(|k| (1..=frames).contains(k));
            if keyframes.is_empty() {
                keyframes.push(frames);
            }
            let fps = m["fps"].as_f64().filter(|f| f.is_finite() && *f > 0.0).unwrap_or(30.0).min(240.0);
            let size = |k: &str| m[k].as_f64().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
            let prefix = folder.join(&base);
            let script = find_script(dir, &folder, &base);
            out.push(Anim { base, prefix, frames, fps, keyframes, width: size("width"), height: size("height"), script });
        }
    }
    out
}

/// The script of animation `base`: `<folder>/<base>.py`, else a script in the folder or the deck
/// that names the animation (`-slides.tex` says which: "(Splinx: name)").
fn find_script(dir: &Path, folder: &Path, base: &str) -> Option<PathBuf> {
    let direct = folder.join(format!("{base}.py"));
    if direct.is_file() {
        return Some(direct);
    }
    let tex = read_text(&folder.join(format!("{base}-slides.tex")))?;
    let name = tex.split_once("(Splinx: ")?.1.split_once(')')?.0.trim().to_string();
    if name.is_empty() {
        return None;
    }
    for d in [folder, dir] {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut scripts: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "py")).collect();
        scripts.sort();
        for s in scripts.into_iter().take(200) {
            if read_text(&s).is_some_and(|t| t.contains(&format!("\"{name}\"")) || t.contains(&format!("'{name}'"))) {
                return Some(s);
            }
        }
    }
    None
}

/// Which of `anims` a frame's source shows: one whose path, base or `-slides` file it names, with
/// as many key frames as the frame has pages when several match.
pub fn match_anim(src: &str, anims: &[Anim], pages: usize) -> Option<usize> {
    let names = |a: &Anim| {
        let b = &a.base;
        [format!("/{b}-slides"), format!("/{b}}}"), format!("{{{b}}}"), format!("{{{b}-slides}}")]
    };
    let hits: Vec<usize> = anims.iter().enumerate().filter(|(_, a)| names(a).iter().any(|n| src.contains(n.as_str()))).map(|(i, _)| i).collect();
    hits.iter().copied().find(|&i| anims.get(i).is_some_and(|a| a.keyframes.len() == pages)).or_else(|| hits.first().copied())
}

/// The presentation PDF of the deck in `dir`: `build/<slug>.pdf`, else `<job>.pdf` beside the
/// main file (that one may not exist yet).
pub fn pdf_path(dir: &Path) -> PathBuf {
    let (_, slug, main) = config(dir);
    let built = dir.join("build").join(format!("{slug}.pdf"));
    if built.is_file() { built } else { dir.join(format!("{}.pdf", main.strip_suffix(".tex").unwrap_or(&main))) }
}

/// A page map from the source: each frame one page, an animation's as many as its key frames;
/// none unless that makes `n` pages.
fn guess_map(srcs: &[FrameSrc], anims: &[Anim], n: usize) -> Vec<(usize, usize, bool)> {
    let mut map = vec![];
    for (i, s) in srcs.iter().enumerate() {
        let anim = match_anim(&s.text, anims, 0);
        let pages = anim.and_then(|a| anims.get(a)).map_or(1, |a| a.keyframes.len().max(1));
        for _ in 0..pages {
            if map.len() > n {
                return vec![];
            }
            map.push((map.len() + 1, i + 1, anim.is_some()));
        }
    }
    if map.len() == n { map } else { vec![] }
}

/// Read the deck in `dir` with `page_count` pages in its PDF (none: as the page map says).
pub fn load(dir: &Path, page_count: Option<usize>) -> Deck {
    let (title, slug, main) = config(dir);
    let job = main.strip_suffix(".tex").unwrap_or(&main).to_string();
    let pdf = pdf_path(dir);
    let map = read_text(&dir.join(format!("{job}.pagemap"))).map(|t| parse_pagemap(&t)).unwrap_or_default();
    let all = read_frames(dir, &main);
    let anims = read_anims(dir);
    let n = page_count.unwrap_or(map.len()).min(MAX_PAGES);
    // The page map only describes the PDF it was written with; without one, the frames' pages are
    // guessed from the source when the count adds up (an animation: a page per key frame; any other
    // frame: one page).
    let mapped = map.len() == n;
    let (map, srcs): (_, Vec<&FrameSrc>) = if mapped {
        // The page map numbers frames as Beamer does: a `noframenumbering` one shares the number
        // before it (its pages count with that frame's).
        (map, all.iter().filter(|s| s.numbered).collect())
    } else {
        (guess_map(&all, &anims, n), all.iter().collect())
    };
    let mut pages = Vec::with_capacity(n);
    let mut frames: Vec<Frame> = vec![];
    let mut last: Option<usize> = None;
    let mut src_of: Vec<Option<&FrameSrc>> = vec![];
    for i in 0..n {
        let (number, anim) = match map.get(i) {
            Some(&(_, f, a)) => (Some(f), a),
            None => (None, false),
        };
        // A new frame where the frame number changes (without a map: every page).
        let new = number.is_none() || number != last;
        last = number;
        if new {
            // The frame numbered n is the n-th one of the source (without a map: page by page).
            let at = number.map_or(frames.len(), |f| f.saturating_sub(1));
            let src = srcs.get(at).copied();
            let notes = src.map(|s| s.notes.clone()).unwrap_or_default();
            let is_frame = src.is_some_and(FrameSrc::is_frame);
            src_of.push(src);
            frames.push(Frame {
                first: i,
                pages: 0,
                file: src.map(|s| s.file.clone()),
                line: src.map(|s| s.line),
                end_line: src.and_then(|s| s.end_line),
                title: src.map(|s| s.title.clone()).unwrap_or_default(),
                anim: anim.then_some(usize::MAX),
                notes,
                src: src.is_some().then_some(at),
                is_frame,
            });
        }
        let index = frames.len().saturating_sub(1);
        let Some(f) = frames.last_mut() else { continue };
        pages.push(Page { frame: index, overlay: f.pages });
        f.pages += 1;
        if anim {
            f.anim = Some(usize::MAX);
        }
    }
    for (i, f) in frames.iter_mut().enumerate() {
        if f.anim.is_some() {
            f.anim = src_of.get(i).copied().flatten().and_then(|s| match_anim(&s.text, &anims, f.pages));
        }
    }
    Deck { dir: dir.to_path_buf(), title, slug, main, pdf, pages, frames, anims, mapped }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEX: &str = r"\documentclass{beamer}
\begin{frame}{Not a frame: before the document}\end{frame}
\begin{document}
\begin{frame}[plain]
  \titlepage
\end{frame}
% \begin{frame}{commented out}
\begin{frame}{Intro {with} braces}
  text 50\% % comment \begin{frame}
\end{frame}
\begin{frame}
  \frametitle{Step 1}
  \stepcols{body}{step1}
\end{frame}
\begin{frame}{Direct} \input{figs/step2-slides} \end{frame}
\end{document}
";

    fn anim(base: &str, keys: &[usize]) -> Anim {
        Anim {
            base: base.into(),
            prefix: PathBuf::from(format!("/d/figs/{base}")),
            frames: 100,
            fps: 20.0,
            keyframes: keys.to_vec(),
            width: 480.0,
            height: 290.0,
            script: Some(PathBuf::from(format!("/d/figs/{base}.py"))),
        }
    }

    #[test]
    fn frames_are_read_from_the_source() {
        let f = parse_frames(TEX);
        let lines: Vec<(usize, Option<usize>, &str)> = f.iter().map(|f| (f.line, f.end_line, f.title.as_str())).collect();
        assert_eq!(lines, [(4, Some(6), ""), (8, Some(10), "Intro {with} braces"), (11, Some(14), "Step 1"), (15, Some(15), "Direct")]);
        assert!(f[2].text.contains("{step1}"));
        assert_eq!(uncomment(r"50\% off % note"), r"50\% off ");
    }

    #[test]
    fn the_page_map_and_animations_make_the_pages() {
        assert_eq!(parse_pagemap("1 1 0\n2 2 0\nbad\n3 3 1\n"), [(1, 1, false), (2, 2, false), (3, 3, true)]);
        let anims = vec![anim("step2", &[30, 100]), anim("step1", &[10, 40, 100])];
        let srcs = parse_frames(TEX);
        assert_eq!(match_anim(&srcs[2].text, &anims, 3), Some(1), "through a macro's argument");
        assert_eq!(match_anim(&srcs[3].text, &anims, 2), Some(0), "an \\input of its -slides file");
        assert_eq!(match_anim(&srcs[1].text, &anims, 1), None);
    }

    /// The deck on disk: page map, frames, animations, segments and edit targets.
    #[test]
    fn a_deck_folder_loads() {
        let dir = std::env::temp_dir().join(format!("sx-deck-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("figs")).unwrap();
        std::fs::create_dir_all(dir.join("build")).unwrap();
        std::fs::write(dir.join("deck.json"), r#"{"slug": "talk", "title": "A talk"}"#).unwrap();
        std::fs::write(dir.join("main.tex"), TEX).unwrap();
        std::fs::write(dir.join("main.pagemap"), "1 1 0\n2 2 0\n3 3 1\n4 3 1\n5 3 1\n6 4 1\n7 4 1\n").unwrap();
        std::fs::write(dir.join("build/talk.pdf"), b"%PDF").unwrap();
        std::fs::write(dir.join("figs/step1.slides.json"), r#"{"frames": 100, "fps": 20, "keyframes": [10, 40, 100], "width": 480, "height": 290}"#)
            .unwrap();
        std::fs::write(dir.join("figs/step1.py"), "x = 1").unwrap();
        std::fs::write(dir.join("figs/step2.slides.json"), r#"{"frames": 60, "fps": 30, "keyframes": [1, 60]}"#).unwrap();
        std::fs::write(dir.join("figs/step2-slides.tex"), "% figs/step2: 60 frames (Splinx: wave_two); \\input this file\n").unwrap();
        std::fs::write(dir.join("figs/other.py"), "sx.Anim(\"wave_two\", 10, 10)").unwrap();
        assert_eq!(deck_dir(&dir), Some(dir.clone()));
        assert_eq!(deck_dir(&dir.join("deck.json")), Some(dir.clone()));
        assert_eq!(deck_dir(&dir.join("build/talk.pdf")), Some(dir.clone()));
        assert_eq!(deck_dir(&dir.join("main.pdf")), Some(dir.clone()));
        assert_eq!(deck_dir(&dir.join("build/talk-handout.pdf")), None, "the handout opens as a document");
        assert_eq!(deck_dir(&dir.join("build/other.pdf")), None);
        assert_eq!(deck_dir(&dir.join("figs")), None);

        let d = load(&dir, Some(7));
        assert_eq!((d.title.as_str(), d.slug.as_str()), ("A talk", "talk"));
        assert_eq!(d.pdf, dir.join("build/talk.pdf"));
        assert_eq!(d.frames.len(), 4);
        assert_eq!(d.frames.iter().map(|f| (f.first, f.pages)).collect::<Vec<_>>(), [(0, 1), (1, 1), (2, 3), (5, 2)]);
        let step1 = d.anims.iter().position(|a| a.base == "step1").unwrap();
        let step2 = d.anims.iter().position(|a| a.base == "step2").unwrap();
        assert_eq!((d.frames[2].anim, d.frames[3].anim), (Some(step1), Some(step2)));
        assert_eq!(d.anims[step2].script, Some(dir.join("figs/other.py")), "found by the animation's name");
        // Arriving on each overlay plays up to its key frame.
        assert_eq!(d.segment(1), None, "a text slide");
        assert_eq!(d.segment(2), Some((step1, 1, 10)));
        assert_eq!(d.segment(3), Some((step1, 10, 40)));
        assert_eq!(d.segment(4), Some((step1, 40, 100)));
        assert_eq!(d.segment(5), None, "overlay 1 = frame 1 holds still");
        assert_eq!(d.segment(6), Some((step2, 1, 60)));
        assert_eq!(d.anims[step1].frame_path(7), dir.join("figs/step1-7.pdf"));
        // Edit: the script on an animation slide, the frame's line on a text slide.
        assert_eq!(d.edit_target(3), Some(EditTarget::Script(dir.join("figs/step1.py"))));
        assert_eq!(d.edit_target(1), Some(EditTarget::Tex(dir.join("main.tex"), 8)));
        assert_eq!(d.edit_target(0), Some(EditTarget::Tex(dir.join("main.tex"), 4)));
        assert_eq!(d.page_of_line(&dir.join("main.tex"), 9), Some(1));
        assert_eq!(d.page_of_line(&dir.join("main.tex"), 12), Some(2));
        assert_eq!(d.page_of_line(&dir.join("other.tex"), 12), None);
        // Without a page map, the source's frames when they add up to the PDF's pages.
        std::fs::remove_file(dir.join("main.pagemap")).unwrap();
        let d = load(&dir, Some(7));
        assert_eq!(
            d.frames.iter().map(|f| (f.first, f.pages, f.anim.is_some())).collect::<Vec<_>>(),
            [(0, 1, false), (1, 1, false), (2, 3, true), (5, 2, true)]
        );
        assert_eq!(d.segment(3), Some((step1, 10, 40)));
        // A PDF they don't describe: one frame per page, nothing animated.
        let d = load(&dir, Some(3));
        assert_eq!(d.frames.len(), 3);
        assert!(d.frames.iter().all(|f| f.anim.is_none()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A Beamer folder without deck.json (as `Anim.beamer`'s example has it) opens too.
    #[test]
    fn a_beamer_folder_without_deck_json() {
        let dir = std::env::temp_dir().join(format!("sx-deck-beamer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.tex"), "just notes").unwrap();
        std::fs::write(dir.join("lecture.tex"), "\\documentclass{beamer}\n\\begin{document}\n\\begin{frame}x\\end{frame}\n\\end{document}\n")
            .unwrap();
        assert_eq!(deck_dir(&dir), None, "no PDF yet");
        std::fs::write(dir.join("lecture.pdf"), b"%PDF").unwrap();
        assert_eq!(beamer_main(&dir).as_deref(), Some("lecture.tex"));
        assert_eq!(deck_dir(&dir), Some(dir.clone()));
        assert_eq!(deck_dir(&dir.join("lecture.pdf")), Some(dir.clone()));
        let d = load(&dir, Some(1));
        assert_eq!((d.main.as_str(), d.pdf.clone()), ("lecture.tex", dir.join("lecture.pdf")));
        assert_eq!(d.frames[0].line, Some(3));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A temporary deck folder holding `files` (relative paths with `/`).
    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sx-deck-inputs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (rel, text) in files {
            let path = rel.split('/').fold(dir.clone(), |p, c| p.join(c));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    const MANIFEST: &str = r#"{"frames": 50, "fps": 25, "keyframes": [20, 50], "width": 480, "height": 290}"#;

    /// Frames in a file the main one `\input`s: found with their own file and lines, the
    /// animation a macro names matched, Edit going to that file.
    #[test]
    fn frames_in_input_files() {
        let dir = folder(
            "input",
            &[
                (
                    "main.tex",
                    "\\documentclass{beamer}\n\\input{preamble}\n\\begin{document}\n\\begin{frame}[plain]\\titlepage\\end{frame}\n\\input{slides/x}\n\\end{document}\n",
                ),
                ("preamble.tex", "\\newcommand{\\anim}[2]{\\input{figs/#1-slides}}\n"),
                (
                    "slides/x.tex",
                    "% slides\n\\begin{frame}{Text}\n  Hello\n\\end{frame}\n\n\\begin{frame}{Moving}\n  \\anim{a05}{0.76\\linewidth}\n\\end{frame}\n",
                ),
                ("figs/a05.slides.json", MANIFEST),
                ("figs/a05.py", "x = 1"),
                ("main.pagemap", "1 1 0\n2 2 0\n3 3 1\n4 3 1\n"),
            ],
        );
        let x = dir.join("slides").join("x.tex");
        let srcs = read_frames(&dir, "main.tex");
        let got: Vec<(PathBuf, usize, Option<usize>, &str)> = srcs.iter().map(|f| (f.file.clone(), f.line, f.end_line, f.title.as_str())).collect();
        assert_eq!(got, [(dir.join("main.tex"), 4, Some(4), ""), (x.clone(), 2, Some(4), "Text"), (x.clone(), 6, Some(8), "Moving")]);
        let d = load(&dir, Some(4));
        assert_eq!(d.frames.len(), 3);
        assert_eq!(d.frames[2].anim, Some(0), "\\anim{{a05}} in the input file");
        assert_eq!(d.segment(2), Some((0, 1, 20)));
        assert_eq!(d.edit_target(1), Some(EditTarget::Tex(x.clone(), 2)));
        assert_eq!(d.edit_target(2), Some(EditTarget::Script(dir.join("figs").join("a05.py"))));
        assert_eq!(d.page_of_line(&x, 7), Some(2));
        assert_eq!(d.page_of_line(&dir.join("main.tex"), 7), None);
        // Without the page map, the pages are guessed from the expanded source.
        std::fs::remove_file(dir.join("main.pagemap")).unwrap();
        let d = load(&dir, Some(4));
        assert_eq!(d.frames.iter().map(|f| (f.first, f.pages, f.anim)).collect::<Vec<_>>(), [(0, 1, None), (1, 1, None), (2, 2, Some(0))]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Inputs inside inputs (with or without `.tex`, `\include` too), one in the middle of a line;
    /// a missing file or one that inputs itself is left out.
    #[test]
    fn nested_and_missing_inputs() {
        let dir = folder(
            "nested",
            &[
                (
                    "main.tex",
                    "\\documentclass{beamer}\n\\begin{document}\n\\input{missing/file}\n\\include{parts/a}\n\\input{loop.tex}\n\\end{document}\n",
                ),
                ("parts/a.tex", "\\begin{frame}{A}\\end{frame}\n\\input{parts/b}\n"),
                ("parts/b.tex", "\\begin{frame}{B} \\input{parts/c} \\end{frame}\n"),
                ("parts/c.tex", "\\anim{deep}{3cm}\n"),
                ("loop.tex", "\\begin{frame}{Loop}\\end{frame}\n\\input{loop}\n"),
                ("figs/deep.slides.json", MANIFEST),
            ],
        );
        let srcs = read_frames(&dir, "main.tex");
        let b = dir.join("parts").join("b.tex");
        let got: Vec<(&str, PathBuf, usize, Option<usize>)> = srcs.iter().map(|f| (f.title.as_str(), f.file.clone(), f.line, f.end_line)).collect();
        assert_eq!(got, [("A", dir.join("parts").join("a.tex"), 1, Some(1)), ("B", b, 1, Some(1)), ("Loop", dir.join("loop.tex"), 1, Some(1))]);
        assert!(srcs[1].text.contains("{deep}"), "{}", srcs[1].text);
        let anims = read_anims(&dir);
        assert_eq!(match_anim(&srcs[1].text, &anims, 2), Some(0));
        // No main file at all: no frames, no panic.
        assert!(read_frames(&dir, "nothing.tex").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The Splinx theme's frames that aren't `\begin{frame}`s: \tocframe, a section slide per
    /// \section (not \section*), \closingslide (unnumbered: its pages share the frame before).
    #[test]
    fn theme_frames_keep_the_page_map_in_step() {
        let sty = "\\AtBeginSection[]{\\ifsplinx@sections\n  \\begin{frame}[plain]\\insertsectionhead\\end{frame}\\fi}\n";
        let main = "\\documentclass{beamer}\n\\usetheme{splinx}\n\\begin{document}\n\\begin{frame}\\titlepage\\end{frame}\n\\tocframe\n\\input{slides/s1}\n\\end{document}\n";
        let s1 = "\\section{First}\n\\begin{frame}{Moving}\\anim{a05}{3cm}\\end{frame}\n\\section*{Summary}\n\\begin{frame}{End}\\end{frame}\n\\closingslide[Thanks]{figs/hero}\n";
        let dir = folder(
            "theme",
            &[
                ("beamerthemesplinx.sty", sty),
                ("main.tex", main),
                ("slides/s1.tex", s1),
                ("figs/a05.slides.json", MANIFEST),
                ("main.pagemap", "1 1 0\n2 2 0\n3 3 0\n4 4 1\n5 4 1\n6 5 0\n7 5 0\n"),
            ],
        );
        let srcs = read_frames(&dir, "main.tex");
        let got: Vec<(&str, bool)> = srcs.iter().map(|f| (f.title.as_str(), f.numbered)).collect();
        assert_eq!(got, [("", true), ("Contents", true), ("First", true), ("Moving", true), ("End", true), ("", false)]);
        let d = load(&dir, Some(7));
        assert_eq!(
            d.frames.iter().map(|f| (f.title.as_str(), f.pages, f.anim)).collect::<Vec<_>>(),
            [("", 1, None), ("Contents", 1, None), ("First", 1, None), ("Moving", 2, Some(0)), ("End", 2, None)]
        );
        // Section slides switched off: no frame per \section.
        std::fs::write(dir.join("main.tex"), main.replace("\\usetheme{splinx}", "\\usetheme{splinx}\n\\splinxset{section slides=false}")).unwrap();
        assert!(read_frames(&dir, "main.tex").iter().all(|f| f.title != "First"));
        // Or the preamble setting the hook again, without a frame.
        std::fs::write(dir.join("main.tex"), main.replace("\\usetheme{splinx}", "\\usetheme{splinx}\n\\AtBeginSection[]{}")).unwrap();
        assert!(read_frames(&dir, "main.tex").iter().all(|f| f.title != "First"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A lecture deck with its frames in `\input` files, read-only: every page the page map marks
    /// as animated finds its animation. `cargo test -p splinx-ui-egui real_lecture -- --ignored`
    /// (`SPLINX_DECK_INPUTS=<deck>`, else ~/Desktop/diffgeo-lectures/lecture-1).
    #[test]
    #[ignore = "reads a deck outside the repository"]
    fn a_real_lecture_deck_finds_its_animations() {
        let dir = match std::env::var_os("SPLINX_DECK_INPUTS") {
            Some(d) => PathBuf::from(d),
            None => {
                let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else { return };
                PathBuf::from(home).join("Desktop").join("diffgeo-lectures").join("lecture-1")
            }
        };
        let Some(map) = read_text(&dir.join("main.pagemap")).map(|t| parse_pagemap(&t)) else { return };
        let d = load(&dir, None);
        let anim_pages = map.iter().filter(|p| p.2).count();
        let found_pages: usize = d.frames.iter().filter(|f| f.anim.is_some()).map(|f| f.pages).sum();
        println!("{} frames, {anim_pages} animation pages in the map, {found_pages} with an animation found", d.frames.len());
        assert!(anim_pages > 0);
        assert_eq!(found_pages, anim_pages, "every page the map marks as animated has its animation");
        for f in d.frames.iter().filter(|f| f.anim.is_some()) {
            assert!(f.file.as_ref().is_some_and(|p| p.starts_with(dir.join("slides"))), "{f:?}");
        }
    }
}
