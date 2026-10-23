//! A deck folder as the viewer reads it (no TeX run): `deck.json`, the presentation PDF
//! (`build/<slug>.pdf`), the theme's page map (`<job>.pagemap`: "page frame anim" per page), the
//! frames of `main.tex` (where each one's source starts) and the animations the frames show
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
    /// The 1-based line of its `\begin{frame}` in the main file, and of its `\end{frame}`.
    pub line: Option<usize>,
    pub end_line: Option<usize>,
    /// Its title as the source writes it (may hold TeX).
    pub title: String,
    /// The animation it shows (index into [`Deck::anims`]), when the page map marks it as one.
    pub anim: Option<usize>,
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
}

/// What the Edit button does on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum EditTarget {
    /// An animation's script.
    Script(PathBuf),
    /// The main file at a 1-based line.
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
        Some(EditTarget::Tex(self.tex_path(), f.line.unwrap_or(1)))
    }

    /// The page shown for a 1-based TeX line (the first page of the frame holding it).
    pub fn page_of_line(&self, line: usize) -> Option<usize> {
        self.frames.iter().find(|f| f.line.is_some_and(|a| a <= line) && f.end_line.is_none_or(|b| line <= b)).map(|f| f.first)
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
    if !name.to_ascii_lowercase().ends_with(".pdf") || name.to_ascii_lowercase().ends_with("-handout.pdf") {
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
    found.retain(|n| !n.ends_with("-handout.tex") && !n.ends_with("-web.tex") && !n.ends_with("-web-handout.tex"));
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

/// A frame's source: its lines, title and text.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSrc {
    pub line: usize,
    pub end_line: Option<usize>,
    pub title: String,
    pub text: String,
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
/// `\begin{document}` (outside comments).
pub fn parse_frames(tex: &str) -> Vec<FrameSrc> {
    let mut out: Vec<FrameSrc> = vec![];
    let mut in_doc = !tex.contains("\\begin{document}");
    let mut open: Option<FrameSrc> = None;
    for (i, raw) in tex.lines().enumerate() {
        let line = uncomment(raw);
        if !in_doc {
            in_doc = line.contains("\\begin{document}");
            continue;
        }
        if let Some(f) = open.as_mut() {
            f.text.push_str(line);
            f.text.push('\n');
            if f.title.is_empty()
                && let Some(at) = line.find("\\frametitle")
            {
                f.title = group(&line[at + "\\frametitle".len()..]).unwrap_or_default().to_string();
            }
            if line.contains("\\end{frame}") {
                f.end_line = Some(i + 1);
                out.extend(open.take());
            }
            continue;
        }
        if let Some(at) = line.find("\\begin{frame}") {
            // \begin{frame}<…>[…]{Title}{Subtitle}
            let mut rest = &line[at + "\\begin{frame}".len()..];
            for (a, b) in [('<', '>'), ('[', ']')] {
                if let Some(r) = rest.trim_start().strip_prefix(a) {
                    rest = r.split_once(b).map_or("", |(_, r)| r);
                }
            }
            let title = group(rest).unwrap_or_default().to_string();
            let mut f = FrameSrc { line: i + 1, end_line: None, title, text: format!("{}\n", &line[at..]) };
            if f.text.contains("\\end{frame}") {
                f.end_line = Some(i + 1);
                out.push(f);
            } else {
                open = Some(f);
            }
            if out.len() >= MAX_PAGES {
                break;
            }
        }
        if line.contains("\\end{document}") {
            break;
        }
    }
    out.extend(open);
    out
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
    let srcs = read_text(&dir.join(&main)).map(|t| parse_frames(&t)).unwrap_or_default();
    let anims = read_anims(dir);
    let n = page_count.unwrap_or(map.len()).min(MAX_PAGES);
    // The page map only describes the PDF it was written with; without one, the frames' pages are
    // guessed from the source when the count adds up (an animation: a page per key frame; any other
    // frame: one page).
    let map = if map.len() == n { map } else { guess_map(&srcs, &anims, n) };
    let mut pages = Vec::with_capacity(n);
    let mut frames: Vec<Frame> = vec![];
    let mut last: Option<usize> = None;
    for i in 0..n {
        let (number, anim) = match map.get(i) {
            Some(&(_, f, a)) => (Some(f), a),
            None => (None, false),
        };
        // A new frame where the frame number changes (without a map: every page).
        let new = number.is_none() || number != last;
        last = number;
        if new {
            let src = srcs.get(frames.len());
            frames.push(Frame {
                first: i,
                pages: 0,
                line: src.map(|s| s.line),
                end_line: src.and_then(|s| s.end_line),
                title: src.map(|s| s.title.clone()).unwrap_or_default(),
                anim: anim.then_some(usize::MAX),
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
            f.anim = srcs.get(i).and_then(|s| match_anim(&s.text, &anims, f.pages));
        }
    }
    Deck { dir: dir.to_path_buf(), title, slug, main, pdf, pages, frames, anims }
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
        assert_eq!(d.page_of_line(9), Some(1));
        assert_eq!(d.page_of_line(12), Some(2));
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
}
