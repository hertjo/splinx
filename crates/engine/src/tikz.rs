//! TikZ figures compiled to PDF for `file.importTikz` ([`crate::cmd::place`]).
//!
//! The code is wrapped in a standalone document ([`TikzSource::document`]) unless it is one
//! already, compiled with tectonic and kept on disk as `tikz-<hash>.pdf` in the LaTeX cache folder
//! (the equations' folder, [`crate::storage::TEX`]), named by a hash of the whole document. The PDF
//! is then read by the PDF importer, which keeps what the page draws: fills, strokes, dashes, caps
//! and joins, opacity, blend modes, clipping, shadings and glyph outlines.
//!
//! [`TikzCompiler`] remembers results in memory and is shared (`Arc`) with the threads that compile
//! in the background: the desktop app never runs LaTeX on its UI thread (see
//! [`crate::Session::tex_blocking`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub use crate::cmd::place::tikz::{figure_art, preview_png};

/// The figure `file.importTikz` params ask for (`code`, or a file's; `preamble`, `libraries`).
pub fn source_of(p: &serde_json::Value) -> Result<TikzSource, String> {
    crate::cmd::place::tikz::tikz_source(p, "file.importTikz").map_err(|e| e.to_string())
}

/// The longest TikZ source accepted (bytes).
pub const MAX_CODE: usize = 1 << 20;

/// The packages every wrapped figure loads.
const PACKAGES: &str = "\\usepackage{amsmath,amssymb}";

/// The TikZ libraries every wrapped figure loads: those most figures use, so pasted code works
/// without its preamble. Loading one costs a few milliseconds.
pub const LIBRARIES: &[&str] = &[
    "arrows",
    "arrows.meta",
    "calc",
    "positioning",
    "shapes.geometric",
    "shapes.misc",
    "shapes.arrows",
    "decorations.pathreplacing",
    "decorations.pathmorphing",
    "decorations.markings",
    "patterns",
    "fit",
    "backgrounds",
    "matrix",
    "intersections",
    "angles",
    "quotes",
    "shadows",
    "chains",
];

/// Preamble commands a pasted snippet may carry before its picture: moved to the preamble.
const PREAMBLE_COMMANDS: &[&str] = &["\\usepackage", "\\usetikzlibrary", "\\usepgfplotslibrary", "\\pgfplotsset{compat"];

/// What to compile: TikZ code (a picture, a picture's commands or a whole document), extra
/// preamble lines and extra TikZ libraries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TikzSource {
    pub code: String,
    pub preamble: String,
    pub libraries: Vec<String>,
}

/// A document to compile and where the user's code and preamble are in it (for error lines).
#[derive(Clone, Debug, PartialEq)]
pub struct Wrapped {
    pub text: String,
    /// The document line (1-based) of the code's first line.
    pub code_line: usize,
    /// The document lines (1-based, inclusive) of the user's preamble, when it has one.
    pub preamble_lines: Option<(usize, usize)>,
}

impl TikzSource {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into(), ..Default::default() }
    }

    /// Is the code a whole LaTeX document (used as it is)?
    pub fn is_document(&self) -> bool {
        self.code.contains("\\documentclass")
    }

    /// The document to compile (see the module docs): a whole document as it is; otherwise
    /// `standalone` with the common packages, the TikZ libraries, pgfplots and tikz-cd when the code
    /// uses them, the preamble lines the code carries, then the user's preamble; code without a
    /// `tikzpicture` (or `tikzcd`) is put in one.
    pub fn document(&self) -> Wrapped {
        if self.is_document() {
            return Wrapped { text: self.code.clone(), code_line: 1, preamble_lines: None };
        }
        let mut head = vec!["\\documentclass[tikz,border=0pt]{standalone}".to_string(), PACKAGES.to_string()];
        let uses = |s: &str| self.code.contains(s) || self.preamble.contains(s);
        if ["\\begin{axis}", "\\addplot", "pgfplots", "axis}"].iter().any(|s| uses(s)) {
            if !uses("{pgfplots}") {
                head.push("\\usepackage{pgfplots}".into());
            }
            if !uses("compat=") {
                head.push("\\pgfplotsset{compat=1.18}".into());
            }
        }
        if uses("tikzcd") && !uses("{tikz-cd}") {
            head.push("\\usepackage{tikz-cd}".into());
        }
        let mut libs: Vec<&str> = LIBRARIES.to_vec();
        for l in &self.libraries {
            let l = l.trim();
            if !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && !libs.contains(&l) {
                libs.push(l);
            }
        }
        head.push(format!("\\usetikzlibrary{{{}}}", libs.join(",")));
        // The code's own preamble lines (before its picture) go to the preamble; blank lines keep
        // their place so error lines still count from the code's start.
        let start = ["\\begin{tikzpicture}", "\\begin{tikzcd}"].iter().filter_map(|m| self.code.find(m)).min().unwrap_or(self.code.len());
        let mut body = String::with_capacity(self.code.len() + 64);
        let mut offset = 0;
        for line in self.code.split_inclusive('\n') {
            let t = line.trim_start();
            if offset < start && PREAMBLE_COMMANDS.iter().any(|c| t.starts_with(c)) {
                head.push(line.trim_end().to_string());
                body.push_str(if line.ends_with('\n') { "\n" } else { "" });
            } else {
                body.push_str(line);
            }
            offset += line.len();
        }
        let mut preamble_lines = None;
        let user = self.preamble.trim_end();
        if !user.is_empty() {
            let first = head.iter().map(|h| h.lines().count().max(1)).sum::<usize>() + 1;
            head.push(user.to_string());
            preamble_lines = Some((first, first + user.lines().count().max(1) - 1));
        }
        let picture = start < self.code.len();
        let mut text = head.join("\n");
        text.push_str("\n\\begin{document}\n");
        if !picture {
            text.push_str("\\begin{tikzpicture}\n");
        }
        let code_line = text.lines().count() + 1;
        text.push_str(body.trim_end_matches(['\n', '\r']));
        text.push('\n');
        if !picture {
            text.push_str("\\end{tikzpicture}\n");
        }
        text.push_str("\\end{document}\n");
        Wrapped { text, code_line, preamble_lines }
    }

    /// The name of its PDF in the cache: a hash of the document compiled.
    pub fn cache_name(&self) -> String {
        format!("tikz-{}", &crate::tex::sha1_hex(self.document().text.as_bytes())[..16])
    }
}

/// Why a figure didn't compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TikzFailure {
    /// LaTeX rejected the code (its first error, on the user's line). The same code fails again.
    Latex(String),
    /// The tools are missing or failed to run; trying again later may work.
    Tool(String),
}

impl TikzFailure {
    pub fn message(&self) -> &str {
        match self {
            TikzFailure::Latex(m) | TikzFailure::Tool(m) => m,
        }
    }
}

/// LaTeX's first error, its line counted in the user's code (or preamble): `line 3: Undefined
/// control sequence (\drw (0,0) circle (1);)`.
pub fn tikz_error(output: &str, src: &TikzSource, wrapped: &Wrapped) -> String {
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    // `error: name.tex:5: Undefined control sequence` (tectonic) or `! …` with `l.5 …` (a TeX log).
    let mut found: Option<(Option<usize>, String)> = None;
    for (i, l) in lines.iter().enumerate() {
        if let Some(rest) = l.strip_prefix("error: ")
            && let Some(p) = rest.find(".tex:")
        {
            let after = &rest[p + 5..];
            if let Some(c) = after.find(": ")
                && let Ok(n) = after[..c].parse::<usize>()
            {
                let mut msg = after[c + 2..].trim().trim_start_matches(['!', ' ']).trim_end_matches('.').to_string();
                // tectonic splits a long message over lines: keep the rest of its sentence.
                for more in lines.iter().skip(i + 1).take(3) {
                    if more.trim().is_empty() || more.starts_with("error:") || more.starts_with("note:") || more.starts_with("warning:") {
                        break;
                    }
                    msg.push(' ');
                    msg.push_str(more.trim().trim_end_matches('.'));
                }
                found = Some((Some(n), msg));
                break;
            }
        }
        if let Some(msg) = l.strip_prefix("! ") {
            let n = lines.iter().skip(i + 1).take(8).find_map(|x| x.trim().strip_prefix("l.")).and_then(|x| {
                let d: String = x.chars().take_while(char::is_ascii_digit).collect();
                d.parse().ok()
            });
            found = Some((n, msg.trim().trim_end_matches('.').to_string()));
            break;
        }
    }
    let Some((n, msg)) = found else { return crate::tex::first_error(output) };
    let Some(n) = n else { return msg };
    let doc_line = wrapped.text.lines().nth(n.saturating_sub(1)).unwrap_or_default().trim();
    let quote = |s: &str| {
        let short: String = s.chars().take(80).collect();
        if short.is_empty() {
            String::new()
        } else if short.len() < s.len() {
            format!(" ({short}…)")
        } else {
            format!(" ({short})")
        }
    };
    // TeX may report a preamble line's error (a missing package) on the line after it.
    if let Some((a, b)) = wrapped.preamble_lines
        && (a..wrapped.code_line).contains(&n)
    {
        let k = n.min(b);
        let line = wrapped.text.lines().nth(k - 1).unwrap_or_default().trim();
        return format!("preamble line {}: {msg}{}", k - a + 1, quote(line));
    }
    let code_lines = src.code.lines().count().max(1);
    if n >= wrapped.code_line && n < wrapped.code_line + code_lines {
        return format!("line {}: {msg}{}", n - wrapped.code_line + 1, quote(doc_line));
    }
    if n > wrapped.code_line {
        // Reported after the code (a path left open runs into the closing `\end{tikzpicture}`).
        return format!("line {code_lines}: {msg}");
    }
    msg
}

/// Compiles a figure's document to PDF bytes. Blocking.
pub trait TikzRunner: Send + Sync {
    fn pdf(&self, src: &TikzSource) -> Result<Vec<u8>, TikzFailure>;
}

/// Most results kept in memory; the oldest half goes when it fills up.
const MEMO_MAX: usize = 256;

/// A compiled figure (its PDF) or why it didn't compile.
pub type Compiled = Result<Arc<Vec<u8>>, TikzFailure>;

type Memo = (HashMap<TikzSource, Compiled>, Vec<TikzSource>);

/// Compiles with a [`TikzRunner`] and remembers the results (see the module docs).
pub struct TikzCompiler {
    runner: Option<Arc<dyn TikzRunner>>,
    memo: Mutex<Memo>,
}

impl Default for TikzCompiler {
    /// Tectonic on the desktop, nothing on the web.
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::new(Some(Arc::new(TectonicTikz::default())))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::new(None)
        }
    }
}

impl TikzCompiler {
    pub fn new(runner: Option<Arc<dyn TikzRunner>>) -> Self {
        Self { runner, memo: Mutex::default() }
    }

    /// Can it compile at all (false on the web)?
    pub fn available(&self) -> bool {
        self.runner.is_some()
    }

    fn memo(&self) -> std::sync::MutexGuard<'_, Memo> {
        // A thread that panicked while holding the lock left a consistent map: keep using it.
        self.memo.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The last result for `src` in this process, a tool failure included. Never runs LaTeX.
    pub fn cached(&self, src: &TikzSource) -> Option<Compiled> {
        self.memo().0.get(src).cloned()
    }

    /// Compile `src` (blocking: LaTeX takes seconds), or return what's remembered. A tool failure
    /// is remembered for [`TikzCompiler::cached`] but tried again here.
    pub fn compile(&self, src: &TikzSource) -> Compiled {
        if let Some(r) = self.cached(src).filter(|r| !matches!(r, Err(TikzFailure::Tool(_)))) {
            return r;
        }
        let r = match &self.runner {
            Some(runner) => runner.pdf(src).map(Arc::new),
            None => Err(TikzFailure::Tool("TikZ figures can't be compiled here (LaTeX runs in the desktop app)".into())),
        };
        let mut m = self.memo();
        if m.0.len() >= MEMO_MAX {
            let old: Vec<TikzSource> = m.1.drain(..MEMO_MAX / 2).collect();
            for k in old {
                m.0.remove(&k);
            }
        }
        if m.0.insert(src.clone(), r.clone()).is_none() {
            m.1.push(src.clone());
        }
        r
    }
}

/// Compiles with the `tectonic` command, caching the PDF on disk (desktop).
#[cfg(not(target_arch = "wasm32"))]
pub struct TectonicTikz {
    pub cache: std::path::PathBuf,
    /// The longest a compilation may take before it is stopped.
    pub timeout: std::time::Duration,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for TectonicTikz {
    fn default() -> Self {
        // No home folder at all: the temporary folder (still a cache shared with scripts).
        let cache = crate::storage::cache_dir(crate::storage::TEX).unwrap_or_else(|| std::env::temp_dir().join("splinx-tex"));
        Self { cache, timeout: std::time::Duration::from_secs(120) }
    }
}

/// A child's output pipe read to the end on a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
fn drain(r: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut s);
        }
        s
    })
}

#[cfg(not(target_arch = "wasm32"))]
impl TikzRunner for TectonicTikz {
    fn pdf(&self, src: &TikzSource) -> Result<Vec<u8>, TikzFailure> {
        use std::process::{Command, Stdio};
        use std::sync::atomic::{AtomicU64, Ordering};
        static RUN: AtomicU64 = AtomicU64::new(0);
        let tool = |e: std::io::Error| TikzFailure::Tool(e.to_string());
        let wrapped = src.document();
        let name = src.cache_name();
        let pdf = self.cache.join(format!("{name}.pdf"));
        // A whole PDF only (a writer that crashed leaves none: entries are published by renaming).
        if let Ok(bytes) = std::fs::read(&pdf)
            && bytes.starts_with(b"%PDF")
            && bytes[bytes.len().saturating_sub(64)..].windows(5).any(|w| w == b"%%EOF")
        {
            crate::storage::touch(&pdf);
            return Ok(bytes);
        }
        let tectonic = crate::search_path::find_tool("tectonic")
            .map_err(|e| TikzFailure::Tool(format!("LaTeX isn't installed: TikZ figures need tectonic. {e}")))?;
        // Tectonic gets the same PATH it was found on.
        let path = crate::search_path::child_path();
        // A folder of its own per run: another process may compile the same figure now.
        let dir = self.cache.join(format!("{name}-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).map_err(tool)?;
        let cleanup = || {
            // Leftovers only cost disk space: ignore failures.
            let _ = std::fs::remove_dir_all(&dir);
        };
        let tex = dir.join("figure.tex");
        if let Err(e) = std::fs::write(&tex, &wrapped.text) {
            cleanup();
            return Err(tool(e));
        }
        let child = Command::new(&tectonic)
            .args(["-X", "compile", "--untrusted"])
            .arg(&tex)
            .current_dir(&dir)
            .env("PATH", &path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                cleanup();
                return Err(TikzFailure::Tool(format!("couldn't run tectonic: {e}")));
            }
        };
        // The output is read on threads (a full pipe would stall LaTeX) while this waits with a deadline.
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let start = std::time::Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Ok(s),
                Ok(None) if start.elapsed() > self.timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(TikzFailure::Latex(format!("LaTeX took longer than {} s and was stopped", self.timeout.as_secs())));
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(15)),
                Err(e) => break Err(TikzFailure::Tool(format!("couldn't run tectonic: {e}"))),
            }
        };
        let output =
            format!("{}\n{}", String::from_utf8_lossy(&err.join().unwrap_or_default()), String::from_utf8_lossy(&out.join().unwrap_or_default()));
        let status = match status {
            Ok(s) => s,
            Err(f) => {
                cleanup();
                return Err(f);
            }
        };
        let made = dir.join("figure.pdf");
        if !status.success() || !made.is_file() {
            cleanup();
            return Err(TikzFailure::Latex(tikz_error(&output, src, &wrapped)));
        }
        let bytes = std::fs::read(&made).map_err(tool);
        // Kept for next time (and other processes), published with one rename so readers see all of
        // it or nothing. A failed rename (Windows, while another process reads the entry) only loses that.
        if bytes.is_ok() && std::fs::rename(&made, &pdf).is_ok() {
            crate::storage::note_write(&self.cache, crate::storage::cap(crate::storage::TEX));
        }
        cleanup();
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_a_picture_its_commands_and_keeps_a_document() {
        let pic = TikzSource::new("\\begin{tikzpicture}\n\\draw (0,0) -- (1,1);\n\\end{tikzpicture}");
        let w = pic.document();
        assert!(w.text.starts_with("\\documentclass[tikz,border=0pt]{standalone}\n"));
        assert!(w.text.contains("\\usetikzlibrary{arrows,arrows.meta,calc,"));
        assert!(!w.text.contains("pgfplots") && !w.text.contains("tikz-cd"));
        assert_eq!(w.text.lines().nth(w.code_line - 1), Some("\\begin{tikzpicture}"));
        assert_eq!(w.text.matches("\\begin{tikzpicture}").count(), 1);
        // Bare commands get a picture.
        let bare = TikzSource::new("\\draw (0,0) circle (1);").document();
        assert_eq!(bare.text.lines().nth(bare.code_line - 2), Some("\\begin{tikzpicture}"));
        assert_eq!(bare.text.lines().nth(bare.code_line - 1), Some("\\draw (0,0) circle (1);"));
        // A whole document is used as it is.
        let doc = TikzSource::new("\\documentclass{standalone}\n\\begin{document}x\\end{document}");
        assert_eq!(doc.document().text, doc.code);
        assert_eq!(doc.document().code_line, 1);
        // pgfplots and tikz-cd when used; preamble lines of the snippet move up, keeping the line count.
        let plot = TikzSource {
            code: "\\usetikzlibrary{3d}\n\\begin{tikzpicture}\\begin{axis}\\addplot {x};\\end{axis}\\end{tikzpicture}".into(),
            preamble: "\\newcommand{\\R}{\\mathbb{R}}".into(),
            libraries: vec!["spy".into(), "bad}lib".into()],
        };
        let w = plot.document();
        assert!(w.text.contains("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}"));
        assert!(w.text.contains(",spy}") && !w.text.contains("bad}lib"));
        let head = w.text.split("\\begin{document}").next().unwrap();
        assert!(head.contains("\\usetikzlibrary{3d}") && head.contains("\\newcommand{\\R}"));
        assert_eq!(w.text.lines().nth(w.code_line), Some("\\begin{tikzpicture}\\begin{axis}\\addplot {x};\\end{axis}\\end{tikzpicture}"));
        let (a, b) = w.preamble_lines.unwrap();
        assert_eq!(a, b);
        assert_eq!(w.text.lines().nth(a - 1), Some("\\newcommand{\\R}{\\mathbb{R}}"));
        assert!(TikzSource::new("\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}").document().text.contains("\\usepackage{tikz-cd}"));
        assert_ne!(pic.cache_name(), plot.cache_name());
        assert!(pic.cache_name().starts_with("tikz-") && pic.cache_name().len() == 21);
    }

    #[test]
    fn errors_name_the_users_line() {
        let src = TikzSource::new("\\begin{tikzpicture}\n\\drw (0,0) circle (1);\n\\end{tikzpicture}");
        let w = src.document();
        let n = w.code_line + 1;
        let out =
            format!("note: Running TeX ...\nerror: figure.tex:{n}: Undefined control sequence\nerror: halted on potentially-recoverable error\n");
        assert_eq!(tikz_error(&out, &src, &w), "line 2: Undefined control sequence (\\drw (0,0) circle (1);)");
        let log =
            format!("! Package tikz Error: Giving up on this path. Did you forget a semicolon?.\n\nl.{} \\end{{tikzpicture}}\n", w.code_line + 2);
        assert_eq!(
            tikz_error(&log, &src, &w),
            "line 3: Package tikz Error: Giving up on this path. Did you forget a semicolon? (\\end{tikzpicture})"
        );
        let with_pre = TikzSource { preamble: "\\usepackage{nosuch}".into(), ..src.clone() };
        let w = with_pre.document();
        let (a, _) = w.preamble_lines.unwrap();
        let out = format!("error: figure.tex:{}: ! LaTeX Error: File `nosuch.sty' not found.", a + 1);
        assert_eq!(tikz_error(&out, &with_pre, &w), "preamble line 1: LaTeX Error: File `nosuch.sty' not found (\\usepackage{nosuch})");
    }

    struct Fake;
    impl TikzRunner for Fake {
        fn pdf(&self, src: &TikzSource) -> Result<Vec<u8>, TikzFailure> {
            match src.code.as_str() {
                "bad" => Err(TikzFailure::Latex("line 1: no".into())),
                "tool" => Err(TikzFailure::Tool("missing".into())),
                _ => Ok(b"%PDF".to_vec()),
            }
        }
    }

    #[test]
    fn remembers_results_and_retries_tool_failures() {
        let c = TikzCompiler::new(Some(Arc::new(Fake)));
        let ok = TikzSource::new("ok");
        assert!(c.cached(&ok).is_none());
        assert!(c.compile(&ok).is_ok());
        assert!(c.cached(&ok).is_some_and(|r| r.is_ok()));
        let bad = TikzSource::new("bad");
        assert!(c.compile(&bad).is_err() && matches!(c.cached(&bad), Some(Err(TikzFailure::Latex(_)))));
        let tool = TikzSource::new("tool");
        assert!(c.compile(&tool).is_err());
        assert!(matches!(c.cached(&tool), Some(Err(TikzFailure::Tool(_)))));
        assert!(TikzCompiler::new(None).compile(&ok).is_err());
    }
}
