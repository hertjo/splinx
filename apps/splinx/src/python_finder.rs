//! Finding the Python the Script panel runs scripts with (`Services::find_python`).
//!
//! `$SPLINX_PYTHON` wins; an explicit `scriptPython` preference is used as it is (`uv` runs scripts
//! through uv). Otherwise (Auto: the preference empty, or `python3`, the default of earlier
//! versions) the first suitable candidate in this order: an active virtualenv
//! (`$VIRTUAL_ENV/bin/python3`), `~/.cache/splinx-venv/bin/python3`, uv (it provides numpy and
//! Pillow itself), `python3` on the PATH, then `/opt/homebrew/bin/python3`,
//! `/usr/local/bin/python3` and `/usr/bin/python3`. "The PATH" is
//! `splinx_engine::search_path::child_path`: the inherited one plus Homebrew, TeX and per-user
//! tool folders and the login shell's PATH (an app opened from the Finder has a short PATH). A Python is suitable when `python -c "import numpy, PIL"` exits 0 within a few seconds.
//! When none is, the first Python that exists runs scripts all the same (the panel says numpy is
//! missing, and how to install it).
//!
//! The probes run on a thread of their own: the frame never waits for them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use splinx_ui_egui::{Interpreter, PythonInfo};

/// How long a probe may take (a first numpy import on a cold disk takes a few seconds).
const PROBE_TIMEOUT: Duration = Duration::from_secs(8);

/// What the search looks at: the process's environment, or a made-up one in tests.
#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub home: Option<PathBuf>,
    /// `$VIRTUAL_ENV`.
    pub virtual_env: Option<PathBuf>,
    /// `$PATH`.
    pub path: Option<OsString>,
    /// `$SPLINX_PYTHON`.
    pub env_python: Option<String>,
    /// Pythons tried after the one on the PATH.
    pub fixed: Vec<PathBuf>,
    /// Where uv is looked for besides the PATH.
    pub uv_fixed: Vec<PathBuf>,
    pub timeout: Duration,
}

impl Probe {
    /// This process's environment.
    pub fn from_env() -> Self {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
        let fixed = if cfg!(windows) {
            vec![]
        } else {
            ["/opt/homebrew/bin/python3", "/usr/local/bin/python3", "/usr/bin/python3"].map(PathBuf::from).to_vec()
        };
        let mut uv_fixed = vec![];
        if let Some(h) = &home {
            uv_fixed.push(h.join(".local/bin").join(exe("uv")));
            uv_fixed.push(h.join(".cargo/bin").join(exe("uv")));
        }
        if !cfg!(windows) {
            uv_fixed.extend(["/opt/homebrew/bin/uv", "/usr/local/bin/uv"].map(PathBuf::from));
        }
        Self {
            home,
            virtual_env: std::env::var_os("VIRTUAL_ENV").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()),
            path: Some(splinx_engine::search_path::child_path()),
            env_python: std::env::var("SPLINX_PYTHON").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            fixed,
            uv_fixed,
            timeout: PROBE_TIMEOUT,
        }
    }
}

/// `name` with the platform's executable suffix.
fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

/// A virtual environment's Python.
fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) { venv.join("Scripts").join("python.exe") } else { venv.join("bin").join("python3") }
}

/// The command name of Python on the PATH.
fn path_python() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

/// Where `name` is on `path` (a name with a folder in it is taken as a path).
pub fn which(name: &str, path: Option<&OsString>) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.components().count() > 1 || p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let names = if cfg!(windows) && p.extension().is_none() { vec![exe(name), name.to_string()] } else { vec![name.to_string()] };
    std::env::split_paths(path?).filter(|d| !d.as_os_str().is_empty()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|c| c.is_file())
}

/// One place a Python may be.
#[derive(Clone, Debug, PartialEq)]
pub enum Candidate {
    Python { program: PathBuf, source: &'static str },
    Uv { program: PathBuf },
}

/// The candidates for Auto, in order, the ones that exist only (each program once).
pub fn candidates(p: &Probe) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = vec![];
    let mut seen: Vec<PathBuf> = vec![];
    let mut push = |c: Candidate, out: &mut Vec<Candidate>| {
        let program = match &c {
            Candidate::Python { program, .. } | Candidate::Uv { program } => program.clone(),
        };
        if !program.is_file() {
            return;
        }
        let key = program.canonicalize().unwrap_or_else(|_| program.clone());
        if !seen.contains(&key) {
            seen.push(key);
            out.push(c);
        }
    };
    if let Some(v) = &p.virtual_env {
        push(Candidate::Python { program: venv_python(v), source: "virtualenv" }, &mut out);
    }
    if let Some(h) = &p.home {
        push(Candidate::Python { program: venv_python(&h.join(".cache").join("splinx-venv")), source: "auto" }, &mut out);
    }
    if let Some(uv) = find_uv(p) {
        push(Candidate::Uv { program: uv }, &mut out);
    }
    if let Some(py) = which(path_python(), p.path.as_ref()) {
        push(Candidate::Python { program: py, source: "auto" }, &mut out);
    }
    for f in &p.fixed {
        push(Candidate::Python { program: f.clone(), source: "auto" }, &mut out);
    }
    out
}

/// The Python a run takes before the search has answered (no probe, nothing started): the active virtualenv's, else
/// `~/.cache/splinx-venv`'s (the environment with numpy, Pillow and the voice), when it exists.
pub fn likely(home: Option<&Path>, virtual_env: Option<&Path>) -> Option<PathBuf> {
    let venvs = [virtual_env.map(Path::to_path_buf), home.map(|h| h.join(".cache").join("splinx-venv"))];
    venvs.into_iter().flatten().map(|v| venv_python(&v)).find(|p| p.is_file())
}

/// uv: on the PATH, else where its installers put it.
pub fn find_uv(p: &Probe) -> Option<PathBuf> {
    which(&exe("uv"), p.path.as_ref()).or_else(|| p.uv_fixed.iter().find(|f| f.is_file()).cloned())
}

/// Whether `program` imports numpy and Pillow (exits 0 within `timeout`; killed after it).
pub fn has_modules(program: &Path, timeout: Duration) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(["-c", "import numpy, PIL"])
        .env("PATH", splinx_engine::search_path::child_path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(mut child) = cmd.spawn() else { return false };
    let end = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                // Too slow (or can't be waited for): not this one. It may have ended meanwhile.
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// What the panel calls `program`: a virtual environment by its folder, else the path, the home
/// folder as `~`.
pub fn label(program: &Path, home: Option<&Path>) -> String {
    // `<venv>/bin/python3` → `<venv>`.
    let bin = program.parent();
    let venv =
        bin.filter(|b| b.file_name().is_some_and(|n| n == "bin" || n == "Scripts")).and_then(Path::parent).filter(|v| v.join("pyvenv.cfg").is_file());
    let shown = venv.unwrap_or(program);
    match home.and_then(|h| shown.strip_prefix(h).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
        _ => shown.to_string_lossy().to_string(),
    }
}

/// The Python for the `scriptPython` preference `pref`.
pub fn find(pref: &str, p: &Probe) -> PythonInfo {
    let uv = find_uv(p).map(|u| u.to_string_lossy().to_string());
    let python = |program: &str, source: &str| {
        let resolved = which(program, p.path.as_ref());
        let ready = resolved.as_deref().is_some_and(|r| has_modules(r, p.timeout));
        let shown = resolved.as_deref().map_or_else(|| program.to_string(), |r| label(r, p.home.as_deref()));
        let program = resolved.map_or_else(|| program.to_string(), |r| r.to_string_lossy().to_string());
        PythonInfo { interpreter: Interpreter::Python(program), label: shown, ready, source: source.into(), uv: uv.clone() }
    };
    if let Some(env) = &p.env_python {
        return python(env, "$SPLINX_PYTHON");
    }
    let pref = pref.trim();
    if pref.eq_ignore_ascii_case("uv") {
        return match &uv {
            Some(u) => {
                PythonInfo { interpreter: Interpreter::Uv(u.clone()), label: "uv".into(), ready: true, source: "preference".into(), uv: uv.clone() }
            }
            // Not installed: run it by name (the run says it can't be found).
            None => PythonInfo { interpreter: Interpreter::Uv("uv".into()), label: "uv".into(), ready: false, source: "preference".into(), uv: None },
        };
    }
    if !splinx_ui_egui::script::python_is_auto(pref) {
        return python(pref, "preference");
    }
    let mut first: Option<(PathBuf, &'static str)> = None;
    for c in candidates(p) {
        match c {
            Candidate::Uv { program } => {
                let u = program.to_string_lossy().to_string();
                return PythonInfo { interpreter: Interpreter::Uv(u.clone()), label: "uv".into(), ready: true, source: "auto".into(), uv: Some(u) };
            }
            Candidate::Python { program, source } => {
                if has_modules(&program, p.timeout) {
                    let shown = label(&program, p.home.as_deref());
                    return PythonInfo {
                        interpreter: Interpreter::Python(program.to_string_lossy().to_string()),
                        label: shown,
                        ready: true,
                        source: source.into(),
                        uv: uv.clone(),
                    };
                }
                first.get_or_insert((program, source));
            }
        }
    }
    // None has numpy: the first that exists runs scripts that don't need it.
    match first {
        Some((program, _)) => PythonInfo {
            label: label(&program, p.home.as_deref()),
            interpreter: Interpreter::Python(program.to_string_lossy().to_string()),
            ready: false,
            source: "fallback".into(),
            uv,
        },
        None => python(path_python(), "fallback"),
    }
}

/// Look for the Python on a thread of its own; the answer arrives on the receiver.
pub fn spawn_find(pref: &str) -> Receiver<PythonInfo> {
    let (tx, rx) = channel();
    let pref = pref.to_string();
    std::thread::spawn(move || {
        // The panel may be gone (the app quitting): nobody to tell.
        let _ = tx.send(find(&pref, &Probe::from_env()));
    });
    rx
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    /// A temporary folder that goes away with the test.
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("sx-pyfind-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// A fake interpreter at `path` that exits with `code` (whatever it is asked).
    fn fake(path: &Path, code: i32) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn probe(root: &Path) -> Probe {
        Probe {
            home: Some(root.join("home")),
            virtual_env: None,
            path: Some(std::env::join_paths([root.join("bin")]).unwrap()),
            env_python: None,
            fixed: vec![root.join("opt/python3"), root.join("usr/python3")],
            uv_fixed: vec![],
            timeout: Duration::from_secs(5),
        }
    }

    fn program(i: &PythonInfo) -> String {
        match &i.interpreter {
            Interpreter::Python(p) | Interpreter::Uv(p) => p.clone(),
        }
    }

    #[test]
    fn candidates_come_in_order_and_once() {
        let d = dir("order");
        let r = &d.0;
        let mut p = probe(r);
        p.virtual_env = Some(r.join("venv"));
        fake(&r.join("venv/bin/python3"), 1);
        fake(&r.join("home/.cache/splinx-venv/bin/python3"), 1);
        fake(&r.join("bin/uv"), 0);
        fake(&r.join("bin/python3"), 1);
        fake(&r.join("usr/python3"), 1);
        // The PATH's python3 again, as a fixed place: tried once.
        p.fixed.push(r.join("bin/python3"));
        let c = candidates(&p);
        let names: Vec<String> = c
            .iter()
            .map(|c| match c {
                Candidate::Python { program, source } => format!("{source}:{}", program.strip_prefix(r).unwrap().display()),
                Candidate::Uv { program } => format!("uv:{}", program.strip_prefix(r).unwrap().display()),
            })
            .collect();
        assert_eq!(
            names,
            ["virtualenv:venv/bin/python3", "auto:home/.cache/splinx-venv/bin/python3", "uv:bin/uv", "auto:bin/python3", "auto:usr/python3"]
        );
    }

    #[test]
    fn the_first_python_with_numpy_wins() {
        let d = dir("first");
        let r = &d.0;
        let p = probe(r);
        // The PATH's Python lacks numpy, a fixed one has it.
        fake(&r.join("bin/python3"), 1);
        fake(&r.join("opt/python3"), 1);
        fake(&r.join("usr/python3"), 0);
        let i = find("", &p);
        assert_eq!(program(&i), r.join("usr/python3").to_string_lossy());
        assert!(i.ready && i.source == "auto" && i.uv.is_none(), "{i:?}");
        // The project's own environment comes before them, named by its folder.
        fake(&r.join("home/.cache/splinx-venv/bin/python3"), 0);
        std::fs::write(r.join("home/.cache/splinx-venv/pyvenv.cfg"), "home = /x\n").unwrap();
        let i = find("python3", &p);
        assert_eq!(program(&i), r.join("home/.cache/splinx-venv/bin/python3").to_string_lossy());
        assert_eq!(i.label, "~/.cache/splinx-venv");
        assert_eq!(i.describe(), "~/.cache/splinx-venv (numpy ✓)");
    }

    #[test]
    fn uv_comes_before_pythons_without_numpy() {
        let d = dir("uv");
        let r = &d.0;
        let p = probe(r);
        fake(&r.join("bin/python3"), 1);
        fake(&r.join("bin/uv"), 0);
        let i = find("", &p);
        assert_eq!(i.interpreter, Interpreter::Uv(r.join("bin/uv").to_string_lossy().to_string()));
        assert!(i.ready);
        // `uv` as the preference.
        let i = find("uv", &p);
        assert!(matches!(i.interpreter, Interpreter::Uv(_)) && i.source == "preference");
    }

    #[test]
    fn without_numpy_anywhere_the_first_python_runs() {
        let d = dir("none");
        let r = &d.0;
        let p = probe(r);
        fake(&r.join("bin/python3"), 1);
        fake(&r.join("opt/python3"), 1);
        let i = find("", &p);
        assert_eq!(program(&i), r.join("bin/python3").to_string_lossy());
        assert!(!i.ready && i.source == "fallback");
        assert_eq!(i.describe(), format!("{} (numpy ✗)", r.join("bin/python3").display()));
        // No Python at all: python3 by name.
        let empty = dir("empty");
        let i = find("", &probe(&empty.0));
        assert_eq!(program(&i), "python3");
        assert!(!i.ready);
    }

    #[test]
    fn the_environment_and_an_explicit_preference_are_used_as_they_are() {
        let d = dir("explicit");
        let r = &d.0;
        let mut p = probe(r);
        fake(&r.join("home/.cache/splinx-venv/bin/python3"), 0);
        fake(&r.join("mine/python"), 1);
        let i = find(&r.join("mine/python").to_string_lossy(), &p);
        assert_eq!(program(&i), r.join("mine/python").to_string_lossy());
        assert!(!i.ready && i.source == "preference", "the user's choice, even without numpy");
        p.env_python = Some(r.join("home/.cache/splinx-venv/bin/python3").to_string_lossy().to_string());
        let i = find(&r.join("mine/python").to_string_lossy(), &p);
        assert!(i.ready && i.source == "$SPLINX_PYTHON");
    }

    #[test]
    fn a_slow_probe_times_out() {
        let d = dir("slow");
        let slow = d.0.join("slow");
        std::fs::write(&slow, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t0 = Instant::now();
        assert!(!has_modules(&slow, Duration::from_millis(300)));
        assert!(t0.elapsed() < Duration::from_secs(10));
        assert!(!has_modules(&d.0.join("missing"), Duration::from_secs(1)));
    }

    #[test]
    fn labels_shorten_the_home_folder() {
        assert_eq!(label(Path::new("/Users/me/bin/python3"), Some(Path::new("/Users/me"))), "~/bin/python3");
        assert_eq!(label(Path::new("/opt/homebrew/bin/python3"), Some(Path::new("/Users/me"))), "/opt/homebrew/bin/python3");
        assert_eq!(label(Path::new("/usr/bin/python3"), None), "/usr/bin/python3");
    }

    /// The search runs off the calling thread and answers once.
    #[test]
    fn spawned_searches_answer() {
        let rx = spawn_find("/no/such/python");
        // ($SPLINX_PYTHON, when the tests run with it, wins over the preference.)
        assert!(rx.recv_timeout(Duration::from_secs(30)).is_ok());
    }
}
