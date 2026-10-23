//! Rebuilding the deck in the background: `python -m splinx deck build DIR --only pdf` (the
//! presentation PDF and its page map), and an animation's frames again from its script with
//! `Anim.beamer` (keeping its `\janim` size, overlays and rate) before that. The UI never waits:
//! the bar shows the step under way, the result arrives on a channel, and a LaTeX failure keeps
//! the excerpt of its log that matters (the error lines and where they are).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use crate::script::PythonCommand;

/// Lines of a failed step's output kept for the excerpt.
const EXCERPT_LINES: usize = 8;
/// Bytes of output read from a step, at most.
const MAX_OUTPUT: usize = 1 << 20;

/// Renders `figs/<base>-k.pdf` again from the script, as `Anim.beamer` did (arguments: the deck,
/// the script, the base).
pub const RERENDER_CODE: &str = r#"import json, os, re, sys
from splinx.headless import run_script
deck, script, base = sys.argv[1:4]
figs = os.path.join(deck, "figs")
mpath = os.path.join(figs, base + ".slides.json")
old = {}
if os.path.exists(mpath):
    with open(mpath) as fh:
        old = json.load(fh)
texp = os.path.join(figs, base + "-slides.tex")
size = None
if os.path.exists(texp):
    with open(texp) as fh:
        m = re.search(r"\\janimh?\[([^\]]*)\]", fh.read())
    size = m.group(1) if m else None
spec = {"format": "slides", "dir": figs, "beamer": figs, "tex_dir": "figs", "base": base,
        "overlays": old.get("overlays", "slides"), "workers": 2}
if old.get("fps"):
    spec["fps"] = old["fps"]
height = "\\janimh" in str(old.get("janim", ""))
if height:
    spec["height"] = size or True
run_script(script, spec, echo=False)
if size and not height and size != "\\linewidth" and os.path.exists(texp):
    with open(texp) as fh:
        src = fh.read()
    with open(texp, "w") as fh:
        fh.write(src.replace("\\janim[\\linewidth]", "\\janim[" + size + "]"))
print("rendered", base)
"#;

/// A step of a rebuild.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// An animation's frames from its script (base, script).
    Frames(String, PathBuf),
    /// The presentation PDF.
    Pdf,
}

/// What a finished step reports.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub step: Step,
    pub ok: bool,
    /// The failure's excerpt (empty when it went well).
    pub excerpt: Vec<String>,
    /// The main file's line the error is on, when the log says.
    pub line: Option<usize>,
    pub secs: f64,
}

/// The rebuild under way: its steps left and the one running.
pub struct Build {
    pub steps: Vec<Step>,
    pub running: Option<(Step, Receiver<Outcome>, f64)>,
}

impl Build {
    pub fn new(steps: Vec<Step>) -> Self {
        Self { steps, running: None }
    }

    /// What the bar says.
    pub fn label(&self) -> String {
        match self.running.as_ref().map(|r| &r.0).or(self.steps.first()) {
            Some(Step::Frames(base, _)) => crate::i18n::fmt(tl!("Rendering {base}…"), &[("base", base)]),
            _ => tl!("Building the PDF…").to_string(),
        }
    }
}

/// The command running a step with `python`.
pub fn command(python: &PythonCommand, dir: &Path, step: &Step) -> Command {
    let mut c = Command::new(&python.program);
    c.args(&python.args);
    match step {
        Step::Pdf => {
            c.args(["-m", "splinx", "deck", "build"]).arg(dir).args(["--only", "pdf"]);
        }
        Step::Frames(base, script) => {
            c.arg("-c").arg(RERENDER_CODE).arg(dir).arg(script).arg(base);
        }
    }
    c.envs(python.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

/// Start a step off the UI thread; its outcome arrives on the receiver (`wake` asks for a frame).
pub fn start(python: &PythonCommand, dir: &Path, step: Step, wake: impl Fn() + Send + 'static) -> Receiver<Outcome> {
    let (tx, rx) = channel();
    if cfg!(target_arch = "wasm32") {
        let _ = tx.send(Outcome { step, ok: false, excerpt: vec![tl!("Decks build in the desktop app.").to_string()], line: None, secs: 0.0 });
        return rx;
    }
    let mut cmd = command(python, dir, &step);
    let main = dir.join("main.tex");
    let spawned = std::thread::Builder::new().name("splinx-deck-build".into()).spawn(move || {
        let t0 = crate::now_ms();
        let outcome = match cmd.output() {
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout[..out.stdout.len().min(MAX_OUTPUT)]).into_owned();
                text.push('\n');
                text.push_str(&String::from_utf8_lossy(&out.stderr[..out.stderr.len().min(MAX_OUTPUT)]));
                let ok = out.status.success();
                let (excerpt, line) = if ok { (vec![], None) } else { excerpt(&text, &main) };
                Outcome { step, ok, excerpt, line, secs: (crate::now_ms() - t0) / 1000.0 }
            }
            Err(e) => Outcome { step, ok: false, excerpt: vec![format!("{}: {e}", tl!("Python couldn't start"))], line: None, secs: 0.0 },
        };
        let _ = tx.send(outcome);
        wake();
    });
    if let Err(e) = spawned {
        let (tx2, rx2) = channel();
        let _ = tx2.send(Outcome { step: Step::Pdf, ok: false, excerpt: vec![e.to_string()], line: None, secs: 0.0 });
        return rx2;
    }
    rx
}

/// The lines of a failed build's output that say what went wrong, and the main file's line it
/// names: TeX's `! …` errors with their `l.<n>` context, tectonic's `error: main.tex:<n>: …`, a
/// Python traceback's last lines; else the output's tail.
pub fn excerpt(out: &str, main: &Path) -> (Vec<String>, Option<usize>) {
    let name = main.file_name().and_then(|n| n.to_str()).unwrap_or("main.tex");
    let lines: Vec<&str> = out.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let mut keep: Vec<String> = vec![];
    let mut line = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let is_error = t.starts_with("! ") || t.starts_with("error:") || t.contains("Error:") || t.starts_with("Traceback");
        if let Some(n) = file_line(t, name) {
            line = line.or(Some(n));
        }
        if t.starts_with("l.")
            && let Some(n) = t[2..].split_whitespace().next().and_then(|n| n.parse().ok())
        {
            line = line.or(Some(n));
        }
        if is_error && keep.len() < EXCERPT_LINES {
            keep.push(t.to_string());
            // TeX's context line after an error.
            if let Some(next) = lines.get(i + 1).filter(|n| n.trim_start().starts_with("l.")) {
                keep.push(next.trim().to_string());
            }
        }
    }
    if keep.is_empty() {
        keep = lines.iter().rev().take(EXCERPT_LINES).rev().map(|l| l.trim().to_string()).collect();
    } else if let Some(last) = lines.last().filter(|l| !keep.iter().any(|k| k == l.trim())) {
        // A traceback ends with its exception.
        if lines.iter().any(|l| l.trim_start().starts_with("Traceback")) {
            keep.push(last.trim().to_string());
        }
    }
    keep.truncate(EXCERPT_LINES + 1);
    (keep, line)
}

/// `main.tex:23:` in a line: 23.
fn file_line(l: &str, name: &str) -> Option<usize> {
    let at = l.find(&format!("{name}:"))?;
    l.get(at + name.len() + 1..)?.split(':').next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_latex_failure_keeps_its_error_and_line() {
        let out = "compiling main.tex\nnote: Running TeX ...\nerror: main.tex:23: Undefined control sequence\n! Undefined control sequence.\nl.23 \\foo\n                {bar}\nerror: halted on potentially-recoverable error as specified\ndeck build: main.tex failed to compile:\n";
        let (ex, line) = excerpt(out, Path::new("/d/main.tex"));
        assert_eq!(line, Some(23));
        assert_eq!(ex[0], "error: main.tex:23: Undefined control sequence");
        assert!(ex.contains(&"! Undefined control sequence.".to_string()) && ex.contains(&"l.23 \\foo".to_string()), "{ex:?}");
        // TeX's own log: the line from l.<n>.
        let (ex, line) = excerpt("! Missing $ inserted.\nl.41 x^2\n", Path::new("main.tex"));
        assert_eq!((ex.len(), line), (2, Some(41)));
        // A Python failure: the traceback and its exception.
        let (ex, line) =
            excerpt("Traceback (most recent call last):\n  File \"s.py\", line 3\nNameError: name 'x' is not defined\n", Path::new("main.tex"));
        assert_eq!(line, None);
        assert!(ex.first().unwrap().starts_with("Traceback") && ex.last().unwrap().starts_with("NameError"), "{ex:?}");
        // Nothing recognisable: the tail.
        let (ex, _) = excerpt(&(0..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"), Path::new("main.tex"));
        assert_eq!(ex.len(), EXCERPT_LINES);
        assert_eq!(ex.last().unwrap(), "line 19");
    }

    #[test]
    fn steps_run_python_in_the_deck() {
        let py = PythonCommand { program: "python3".into(), args: vec!["-X".into(), "utf8".into()], env: vec![("A".into(), "1".into())] };
        let c = command(&py, Path::new("/d"), &Step::Pdf);
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-X", "utf8", "-m", "splinx", "deck", "build", "/d", "--only", "pdf"]);
        assert_eq!(c.get_current_dir(), Some(Path::new("/d")));
        let c = command(&py, Path::new("/d"), &Step::Frames("step1".into(), PathBuf::from("/d/figs/step1.py")));
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(&args[2..3], ["-c"]);
        assert_eq!(&args[4..], ["/d", "/d/figs/step1.py", "step1"]);
    }
}
