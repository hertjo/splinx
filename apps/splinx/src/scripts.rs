//! Running the Script panel's Python scripts (`splinx_ui_egui::script`): the Python the panel
//! found (`crate::python_finder`; else `$SPLINX_PYTHON`, the `scriptPython` preference or
//! `python3`) runs the script with `SPLINX_PORT` set to the app's control port and
//! `SPLINX_LIVE=1`, the `splinx` package on its `PYTHONPATH`. In uv mode
//! `uv run --no-project --with numpy --with pillow python <script>` runs it (uv provides the
//! packages). Its `PATH` is `splinx_engine::search_path::child_path` (the inherited one plus
//! Homebrew, TeX and per-user tool folders: an app opened from the Finder has a short PATH, and
//! scripts run `tectonic`). Its output streams back line by line; Stop kills it and everything it started
//! (a video's render workers and their engines): the script leads a process group of its own (on Windows, its
//! process tree).

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use splinx_ui_egui::{Interpreter, PythonCommand, ScriptEvent, ScriptJob, ScriptRun};

/// Bytes of one output line kept (the rest of a longer line is dropped).
const MAX_LINE: u64 = 64 * 1024;

/// Start `job`.
pub fn run(job: &ScriptJob) -> Result<ScriptRun, String> {
    let (n, dir) = run_dir();
    let path = match script_file(job, &dir) {
        Ok(p) => p,
        Err(e) => {
            run_ended(n, &dir);
            return Err(e);
        }
    };
    // The run's scratch folder (export frames): removed when the run ends, however it ends.
    let scratch = dir.join("tmp");
    let cwd = working_dir(job.path.as_deref());
    let interpreter = job.interpreter.clone().unwrap_or_else(|| {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let likely = crate::python_finder::likely(env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).as_deref(), env("VIRTUAL_ENV").as_deref());
        unprobed(&job.python, std::env::var("SPLINX_PYTHON").ok(), likely)
    });
    let package = package_dir(&job.python_path, std::env::current_exe().ok().as_deref());
    let script_dir = path.parent().map(Path::to_path_buf);
    let pythonpath = python_path(package.as_deref(), script_dir.as_deref(), std::env::var_os("PYTHONPATH"));
    let (program, args) = command_line(&interpreter, &path);
    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .current_dir(&cwd)
        .env("SPLINX_PORT", job.port.to_string())
        .env("SPLINX_LIVE", "1")
        .env("PATH", splinx_engine::search_path::child_path())
        .env("PYTHONUNBUFFERED", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("SPLINX_TMP", &scratch)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(pp) = pythonpath {
        cmd.env("PYTHONPATH", pp);
    }
    // Export mode: the script runs headless and renders the export (`SPLINX_EXPORT`); an inherited
    // export never reaches an ordinary run.
    match &job.export {
        Some(spec) => {
            cmd.env("SPLINX_EXPORT", spec).env_remove("SPLINX_LIVE").env_remove("SPLINX_PORT");
        }
        None => {
            cmd.env_remove("SPLINX_EXPORT");
        }
    }
    // What the package renders headless (an export's frames, a script's own videos and contact sheets) runs in
    // the engine next to the app when there is one: an installed app has no splinx-cli on the PATH.
    if let (Some(cli), None) = (bundled_cli(), std::env::var_os("SPLINX_CLI")) {
        cmd.env("SPLINX_CLI", cli);
    }
    // A quick preview asked for this run (`script.run {quick: true}`).
    if let Some(q) = &job.quick {
        cmd.env("SPLINX_QUICK", q);
    }
    // The Parameters strip's values; never ones inherited from the app's own environment.
    match &job.params {
        Some(p) => cmd.env("SPLINX_PARAMS", p),
        None => cmd.env_remove("SPLINX_PARAMS"),
    };
    // The pronunciations of the Narration panel (the document's and the global ones), for sx.voiceover.
    match &job.lexicon {
        Some(l) => cmd.env("SPLINX_LEXICON", l),
        None => cmd.env_remove("SPLINX_LEXICON"),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window flashing up for the script.
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // A process group of its own: Stop reaches what the script started (render workers and their engines).
        cmd.process_group(0);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            run_ended(n, &dir);
            return Err(format!("can't run {program}: {e} (set Preferences › Performance & Storage › Python Interpreter)"));
        }
    };
    let (tx, rx) = channel();
    let readers = [
        child.stdout.take().map(|o| reader(o, tx.clone(), ScriptEvent::Stdout)),
        child.stderr.take().map(|e| reader(e, tx.clone(), ScriptEvent::Stderr)),
    ];
    let child = Arc::new(Mutex::new(child));
    let waiting = Arc::clone(&child);
    std::thread::spawn(move || {
        let code = wait(&waiting);
        // Every line before the end.
        for r in readers.into_iter().flatten() {
            let _ = r.join();
        }
        // Best effort (a file still open on Windows): the next launch sweeps what's left.
        let _ = std::fs::remove_dir_all(&scratch);
        // A run of a saved script leaves no folder (fails, harmlessly, while it holds a copy).
        let _ = std::fs::remove_dir(&dir);
        run_ended(n, &dir);
        // The panel may be gone (the app quitting): nobody to tell.
        let _ = tx.send(ScriptEvent::Exit(code));
    });
    let stop = move || {
        if let Ok(mut c) = child.lock() {
            kill_tree(&mut c);
        }
    };
    Ok(ScriptRun { path: path.to_string_lossy().to_string(), events: rx, stop: Box::new(stop) })
}

/// How `job`'s Python runs code of another kind (`-c …`): the program, the arguments before the
/// code and the environment a run adds (the package on `PYTHONPATH`, the extended `PATH`). No
/// script folder is on the `PYTHONPATH`: the code isn't the script.
pub fn python_command(job: &ScriptJob) -> PythonCommand {
    let interpreter = job.interpreter.clone().unwrap_or_else(|| python(&job.python, std::env::var("SPLINX_PYTHON").ok()));
    let package = package_dir(&job.python_path, std::env::current_exe().ok().as_deref());
    let (program, mut args) = command_line(&interpreter, Path::new(""));
    // The empty script path command_line put last.
    args.pop();
    let mut env = vec![
        ("PATH".to_string(), splinx_engine::search_path::child_path().to_string_lossy().into_owned()),
        ("PYTHONIOENCODING".to_string(), "utf-8".to_string()),
    ];
    if let Some(pp) = python_path(package.as_deref(), None, std::env::var_os("PYTHONPATH")) {
        env.push(("PYTHONPATH".to_string(), pp.to_string_lossy().into_owned()));
    }
    PythonCommand { program, args: args.into_iter().map(|a| a.to_string_lossy().into_owned()).collect(), env }
}

/// End the script and every process it started. A video renders in parallel workers, each with a headless
/// engine; killing only the script left them rendering on, orphaned. On Unix the script leads its own process
/// group, so the group goes (also when the script itself has already ended and left workers behind); on Windows,
/// its process tree.
fn kill_tree(c: &mut Child) {
    #[cfg(unix)]
    {
        // kill(1) with a negative pid signals the process group the script leads (no unsafe libc call); by its full
        // path, so an app started with a short PATH still reaches the script under uv (killing uv alone orphans it)
        let group = format!("-{}", c.id());
        let killed = ["/bin/kill", "kill"]
            .into_iter()
            .any(|k| Command::new(k).args(["-KILL", "--", &group]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()));
        if !killed {
            eprintln!("splinx: couldn't end the script's process group {group}");
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let _ = Command::new("taskkill").args(["/PID", &c.id().to_string(), "/T", "/F"]).creation_flags(0x0800_0000).output();
    }
    // Already ended: nothing to kill.
    let _ = c.kill();
}

/// Poll the child until it ends (polling keeps the lock free for Stop). Its exit code; none when a
/// signal ended it or it can't be waited for.
fn wait(child: &Mutex<Child>) -> Option<i32> {
    loop {
        let status = match child.lock() {
            Ok(mut c) => c.try_wait(),
            Err(_) => return None,
        };
        match status {
            Ok(Some(s)) => return s.code(),
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return None,
        }
    }
}

/// A thread sending each line of `stream` as `wrap(line)`.
fn reader(stream: impl Read + Send + 'static, tx: Sender<ScriptEvent>, wrap: fn(String) -> ScriptEvent) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut r = BufReader::new(stream);
        let mut buf = vec![];
        loop {
            buf.clear();
            match r.by_ref().take(MAX_LINE).read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    // A line longer than the cap: skip to its end.
                    if buf.last() != Some(&b'\n') && buf.len() as u64 >= MAX_LINE {
                        let mut rest = vec![];
                        let _ = r.read_until(b'\n', &mut rest);
                    }
                    let line = String::from_utf8_lossy(&buf).trim_end_matches(['\n', '\r']).to_string();
                    if tx.send(wrap(line)).is_err() {
                        break;
                    }
                }
            }
        }
    })
}

/// Run folders kept: the last runs' copies of unsaved scripts stay a while (the output names them).
const RUNS_KEPT: u64 = 8;

/// A folder per run, `splinx-scripts-<pid>/<n>` in the temporary folder (not created here): an
/// unsaved script's copy and the run's scratch folder go in it. The folder of the run
/// [`RUNS_KEPT`] runs ago goes; the app's next launch removes the rest once this process is gone
/// (`splinx_engine::temp_sweep`).
/// A run still going keeps its folder (its script copy, the frames of an export) however many runs
/// start meanwhile; it goes when the run ends ([`run_ended`]).
fn run_dir() -> (u64, PathBuf) {
    let (n, prune) = {
        let mut runs = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let n = runs.next;
        runs.next += 1;
        runs.live.insert(n);
        (n, n.checked_sub(RUNS_KEPT).filter(|old| !runs.live.contains(old)))
    };
    if let Some(old) = prune {
        // Best effort: what's left is swept at the next launch.
        let _ = std::fs::remove_dir_all(runs_base().join(old.to_string()));
    }
    (n, runs_base().join(n.to_string()))
}

/// Run `n` (in `dir`) ended: its folder goes now when [`RUNS_KEPT`] runs started since.
fn run_ended(n: u64, dir: &Path) {
    let old = {
        let mut runs = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        runs.live.remove(&n);
        runs.next > n + RUNS_KEPT
    };
    if old {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The runs of this process: the next run's number and those still going.
struct Runs {
    next: u64,
    live: std::collections::BTreeSet<u64>,
}

static RUNS: Mutex<Runs> = Mutex::new(Runs { next: 0, live: std::collections::BTreeSet::new() });

fn runs_base() -> PathBuf {
    std::env::temp_dir().join(format!("splinx-scripts-{}", std::process::id()))
}

/// The file Python runs: the script's own when it holds the editor's text, else a copy of the text
/// in the run's folder `dir`, named like the script.
fn script_file(job: &ScriptJob, dir: &Path) -> Result<PathBuf, String> {
    if let Some(p) = job.path.as_deref().filter(|_| job.saved) {
        return Ok(PathBuf::from(p));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("can't write the script to {}: {e}", dir.display()))?;
    let name = job.path.as_deref().and_then(|p| Path::new(p).file_name()).map_or_else(|| OsString::from("untitled.py"), |n| n.to_os_string());
    let file = dir.join(name);
    std::fs::write(&file, job.text.as_bytes()).map_err(|e| format!("can't write the script to {}: {e}", file.display()))?;
    Ok(file)
}

/// Where the script runs: its folder, else the home folder.
fn working_dir(path: Option<&str>) -> PathBuf {
    path.and_then(|p| Path::new(p).parent())
        .filter(|d| !d.as_os_str().is_empty() && d.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir)
}

/// The Python to run when none was found for the job: `$SPLINX_PYTHON`, else the preference
/// (`uv`: uv mode), else `python3`.
fn python(pref: &str, env: Option<String>) -> Interpreter {
    if let Some(e) = env.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        return Interpreter::Python(e);
    }
    match pref.trim() {
        "" => Interpreter::Python("python3".into()),
        p if p.eq_ignore_ascii_case("uv") => Interpreter::Uv("uv".into()),
        p => Interpreter::Python(p.into()),
    }
}

/// The Python a run takes when the search hasn't answered yet: [`python`], but with the Auto preference
/// (`python3` or empty) a known environment (`likely`, [`crate::python_finder::likely`]) instead of whatever
/// `python3` is on the PATH, which often lacks numpy.
fn unprobed(pref: &str, env: Option<String>, likely: Option<PathBuf>) -> Interpreter {
    let chosen = env.as_deref().is_some_and(|e| !e.trim().is_empty());
    match (likely, chosen) {
        (Some(l), false) if splinx_ui_egui::script::python_is_auto(pref) => Interpreter::Python(l.to_string_lossy().to_string()),
        _ => python(pref, env),
    }
}

/// The program and arguments that run `script` with `interpreter`.
fn command_line(interpreter: &Interpreter, script: &Path) -> (String, Vec<OsString>) {
    match interpreter {
        Interpreter::Python(p) => (p.clone(), vec![script.as_os_str().to_os_string()]),
        Interpreter::Uv(uv) => {
            let mut args: Vec<OsString> = ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"].map(OsString::from).to_vec();
            args.push(script.as_os_str().to_os_string());
            (uv.clone(), args)
        }
    }
}

/// The folder holding the `splinx` package: the `scriptPythonPath` preference, else
/// `clients/python` two folders above the app's binary (a build in the repository's `target/`),
/// else the repository this app was built from.
/// `splinx-cli` next to this app's executable (inside the macOS bundle too), if it is there.
fn bundled_cli() -> Option<PathBuf> {
    let name = if cfg!(windows) { "splinx-cli.exe" } else { "splinx-cli" };
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(name))).filter(|c| c.is_file())
}

fn package_dir(pref: &str, exe: Option<&Path>) -> Option<PathBuf> {
    if !pref.trim().is_empty() {
        return Some(PathBuf::from(pref.trim()));
    }
    let has_package = |p: &Path| p.join("splinx").is_dir();
    // a build in the repository (target/<profile>/splinx), then an installed app: the package the installers
    // bundle (macOS Splinx.app/Contents/Resources/python, Linux <prefix>/share/splinx/python, beside the
    // Windows .exe), then the source tree it was built from
    let installed = |e: &Path| {
        let d = e.parent()?;
        [d.join("../../clients/python"), d.join("../Resources/python"), d.join("../share/splinx/python"), d.join("python")]
            .into_iter()
            .find(|p| has_package(p))
    };
    let built = Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python"))).filter(|p| has_package(p));
    exe.and_then(installed).or(built).map(|p| p.canonicalize().unwrap_or(p))
}

/// `PYTHONPATH`: the package, the script's folder, then what it was.
fn python_path(package: Option<&Path>, script_dir: Option<&Path>, old: Option<OsString>) -> Option<OsString> {
    let mut parts: Vec<PathBuf> = package.into_iter().chain(script_dir).map(Path::to_path_buf).collect();
    if let Some(old) = old {
        parts.extend(std::env::split_paths(&old));
    }
    if parts.is_empty() {
        return None;
    }
    std::env::join_paths(parts).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(text: &str, path: Option<&str>, saved: bool) -> ScriptJob {
        ScriptJob {
            text: text.into(),
            path: path.map(str::to_string),
            saved,
            port: 1,
            python: "python3".into(),
            python_path: String::new(),
            interpreter: None,
            params: None,
            export: None,
            quick: None,
            lexicon: None,
        }
    }

    #[test]
    fn before_the_search_answers_auto_takes_a_known_environment() {
        let py = |s: &str| Interpreter::Python(s.into());
        let venv = Some(PathBuf::from("/home/me/.cache/splinx-venv/bin/python3"));
        assert_eq!(unprobed("python3", None, venv.clone()), py("/home/me/.cache/splinx-venv/bin/python3"));
        assert_eq!(unprobed("", None, venv.clone()), py("/home/me/.cache/splinx-venv/bin/python3"));
        assert_eq!(unprobed("python3", None, None), py("python3"));
        // a chosen Python, $SPLINX_PYTHON and uv stay as they are
        assert_eq!(unprobed("/opt/py/bin/python", None, venv.clone()), py("/opt/py/bin/python"));
        assert_eq!(unprobed("python3", Some("/venv/bin/python".into()), venv.clone()), py("/venv/bin/python"));
        assert_eq!(unprobed("uv", None, venv), Interpreter::Uv("uv".into()));
        let dir = std::env::temp_dir().join(format!("splinx-likely-{}", std::process::id()));
        let bin = if cfg!(windows) { dir.join(".cache/splinx-venv/Scripts/python.exe") } else { dir.join(".cache/splinx-venv/bin/python3") };
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, "").unwrap();
        assert_eq!(crate::python_finder::likely(Some(&dir), None), Some(bin.clone()));
        assert_eq!(crate::python_finder::likely(Some(&dir.join("nobody")), None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_environment_wins_over_the_preference() {
        let py = |s: &str| Interpreter::Python(s.into());
        assert_eq!(python("python3", None), py("python3"));
        assert_eq!(python("/opt/py/bin/python", None), py("/opt/py/bin/python"));
        assert_eq!(python("python3", Some("/venv/bin/python".into())), py("/venv/bin/python"));
        assert_eq!(python("", Some("  ".into())), py("python3"));
        assert_eq!(python(" uv ", None), Interpreter::Uv("uv".into()));
    }

    #[test]
    fn python_code_runs_like_scripts() {
        let mut j = job("", None, false);
        j.interpreter = Some(Interpreter::Uv("/opt/homebrew/bin/uv".into()));
        j.python_path = "/pkg".into();
        let c = python_command(&j);
        assert_eq!(c.program, "/opt/homebrew/bin/uv");
        assert_eq!(c.args, ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python"]);
        let pp = c.env.iter().find(|(k, _)| k == "PYTHONPATH").map(|(_, v)| v.clone()).unwrap();
        assert!(pp.starts_with("/pkg"), "{pp}");
        assert!(c.env.iter().any(|(k, _)| k == "PATH"));
        j.interpreter = Some(Interpreter::Python("/venv/bin/python3".into()));
        let c = python_command(&j);
        assert_eq!((c.program.as_str(), c.args.len()), ("/venv/bin/python3", 0));
    }

    #[test]
    fn uv_mode_provides_numpy_and_pillow() {
        let script = Path::new("/tmp/sx/fig.py");
        let (program, args) = command_line(&Interpreter::Uv("/opt/homebrew/bin/uv".into()), script);
        assert_eq!(program, "/opt/homebrew/bin/uv");
        assert_eq!(args, ["run", "--no-project", "--with", "numpy", "--with", "pillow", "python", "/tmp/sx/fig.py"].map(OsString::from));
        let (program, args) = command_line(&Interpreter::Python("/venv/bin/python3".into()), script);
        assert_eq!((program.as_str(), args), ("/venv/bin/python3", vec![OsString::from("/tmp/sx/fig.py")]));
    }

    /// A found interpreter wins over the preference (a fake one that prints its arguments).
    #[cfg(unix)]
    #[test]
    fn the_found_interpreter_runs_the_script() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("sx-found-py-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("uv");
        std::fs::write(&fake, "#!/bin/sh\necho \"$@\"\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut j = job("print(1)\n", None, false);
        j.python = "/no/such/python".into();
        j.interpreter = Some(Interpreter::Uv(fake.to_string_lossy().to_string()));
        let run = run(&j).unwrap();
        let mut out = vec![];
        while let Ok(e) = run.events.recv_timeout(Duration::from_secs(20)) {
            let end = matches!(e, ScriptEvent::Exit(_));
            out.push(e);
            if end {
                break;
            }
        }
        let line = format!("run --no-project --with numpy --with pillow python {}", run.path);
        assert!(out.contains(&ScriptEvent::Stdout(line)), "{out:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The script gets the extended PATH: the inherited one first, then the usual tool folders.
    #[cfg(unix)]
    #[test]
    fn a_script_gets_the_extended_path() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("sx-path-py-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("python");
        std::fs::write(&fake, "#!/bin/sh\necho \"PATH=$PATH\"\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut j = job("print(1)\n", None, false);
        j.interpreter = Some(Interpreter::Python(fake.to_string_lossy().to_string()));
        let run = run(&j).unwrap();
        let mut path = None;
        while let Ok(e) = run.events.recv_timeout(Duration::from_secs(20)) {
            match e {
                ScriptEvent::Stdout(l) if l.starts_with("PATH=") => path = Some(l["PATH=".len()..].to_string()),
                ScriptEvent::Exit(_) => break,
                _ => {}
            }
        }
        let got: Vec<PathBuf> = std::env::split_paths(&path.expect("the script printed its PATH")).collect();
        let mut inherited: Vec<PathBuf> = vec![];
        for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            if !d.as_os_str().is_empty() && !inherited.contains(&d) {
                inherited.push(d);
            }
        }
        assert!(got.starts_with(&inherited), "{got:?}");
        let home = std::env::var_os("HOME").map(PathBuf::from);
        for d in splinx_engine::search_path::common_dirs(home.as_deref()).into_iter().filter(|d| d.is_dir()) {
            assert!(got.contains(&d), "{} missing from {got:?}", d.display());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_package_is_found_next_to_the_build() {
        // This repository's clients/python, from the binary's folder or where it was built.
        let dir = package_dir("", Some(Path::new("/nowhere/target/release/splinx"))).unwrap();
        assert!(dir.join("splinx").join("draw.py").is_file(), "{}", dir.display());
        assert_eq!(package_dir(" /opt/sx ", None), Some(PathBuf::from("/opt/sx")));
        let pp = python_path(Some(Path::new("/a")), Some(Path::new("/b")), Some(OsString::from("/c"))).unwrap();
        assert_eq!(std::env::split_paths(&pp).collect::<Vec<_>>(), [PathBuf::from("/a"), PathBuf::from("/b"), PathBuf::from("/c")]);
        assert_eq!(python_path(None, None, None), None);
    }

    #[test]
    fn an_installed_app_finds_the_package_it_bundles() {
        // the installers' layouts: macOS Splinx.app/Contents/{MacOS,Resources/python}, Linux usr/{bin,share/splinx/python},
        // Windows splinx.exe beside python\
        let root = std::env::temp_dir().join(format!("splinx-bundle-{}", std::process::id()));
        for (exe, pkg) in [
            ("Splinx.app/Contents/MacOS/Splinx", "Splinx.app/Contents/Resources/python"),
            ("usr/bin/splinx", "usr/share/splinx/python"),
            ("win/splinx.exe", "win/python"),
        ] {
            let pkg = root.join(pkg);
            std::fs::create_dir_all(pkg.join("splinx")).unwrap();
            std::fs::create_dir_all(root.join(exe).parent().unwrap()).unwrap();
            let found = package_dir("", Some(&root.join(exe))).unwrap();
            assert_eq!(found, pkg.canonicalize().unwrap(), "{exe}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unsaved_text_runs_from_a_copy_named_like_the_script() {
        let (n, dir) = run_dir();
        let f = script_file(&job("print(1)\n", Some("/somewhere/fig.py"), false), &dir).unwrap();
        assert_eq!(f.file_name().unwrap(), "fig.py");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "print(1)\n");
        assert_eq!(script_file(&job("x", Some("/somewhere/fig.py"), true), &dir).unwrap(), PathBuf::from("/somewhere/fig.py"));
        assert_eq!(script_file(&job("x", None, false), &dir).unwrap().file_name().unwrap(), "untitled.py");
        run_ended(n, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(working_dir(Some("/no/such/folder/fig.py")).is_dir(), "falls back to the home folder");
    }

    /// End to end with the system's Python (skipped where there is none).
    #[test]
    fn a_script_streams_its_output_and_exit_code() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let text =
            "import os, sys\nprint('port', os.environ['SPLINX_PORT'], os.environ['SPLINX_LIVE'])\nprint('oops', file=sys.stderr)\nsys.exit(3)\n";
        let mut j = job(text, None, false);
        j.port = 4321;
        let run = run(&j).unwrap();
        let mut events = vec![];
        while let Ok(e) = run.events.recv_timeout(Duration::from_secs(20)) {
            let end = matches!(e, ScriptEvent::Exit(_));
            events.push(e);
            if end {
                break;
            }
        }
        assert!(events.contains(&ScriptEvent::Stdout("port 4321 1".into())), "{events:?}");
        assert!(events.contains(&ScriptEvent::Stderr("oops".into())), "{events:?}");
        assert_eq!(events.last(), Some(&ScriptEvent::Exit(Some(3))));
    }

    /// Export mode: `SPLINX_EXPORT` set, the live-mode variables gone.
    #[cfg(unix)]
    #[test]
    fn an_export_runs_headless_with_its_spec() {
        let text = "import os\nprint('export', os.environ.get('SPLINX_EXPORT', '-'), os.environ.get('SPLINX_LIVE', '-'), os.environ.get('SPLINX_PORT', '-'))\n";
        let mut j = job(text, None, false);
        j.export = Some(r#"{"format":"mp4"}"#.into());
        let run = run(&j).unwrap();
        let mut out = String::new();
        while let Ok(e) = run.events.recv_timeout(std::time::Duration::from_secs(20)) {
            match e {
                ScriptEvent::Stdout(l) => out.push_str(&l),
                ScriptEvent::Exit(_) => break,
                ScriptEvent::Stderr(_) => {}
            }
        }
        assert_eq!(out.trim(), r#"export {"format":"mp4"} - -"#);
    }

    /// The Parameters strip's values reach the script; an inherited `SPLINX_PARAMS` never does.
    #[test]
    fn parameter_values_reach_the_script() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let text = "import os\nprint('params', os.environ.get('SPLINX_PARAMS', '-'))\n";
        let lines = |params: Option<&str>| {
            let mut j = job(text, None, false);
            j.params = params.map(str::to_string);
            let run = run(&j).unwrap();
            let mut out = vec![];
            while let Ok(e) = run.events.recv_timeout(Duration::from_secs(20)) {
                let end = matches!(e, ScriptEvent::Exit(_));
                out.push(e);
                if end {
                    break;
                }
            }
            out
        };
        let out = lines(Some(r#"{"waves":8}"#));
        assert!(out.contains(&ScriptEvent::Stdout(r#"params {"waves":8}"#.into())), "{out:?}");
        let out = lines(None);
        assert!(out.contains(&ScriptEvent::Stdout("params -".into())), "{out:?}");
    }

    /// A quick preview asked for one run reaches it as `SPLINX_QUICK`.
    #[test]
    fn a_quick_run_gets_splinx_quick() {
        if Command::new("python3").arg("--version").output().is_err() || std::env::var_os("SPLINX_QUICK").is_some() {
            return;
        }
        let text = "import os\nprint('quick', os.environ.get('SPLINX_QUICK', '-'))\n";
        for (quick, want) in [(Some("1"), "quick 1"), (None, "quick -")] {
            let mut j = job(text, None, false);
            j.quick = quick.map(str::to_string);
            let run = run(&j).unwrap();
            let mut out = vec![];
            while let Ok(e) = run.events.recv_timeout(Duration::from_secs(20)) {
                let end = matches!(e, ScriptEvent::Exit(_));
                out.push(e);
                if end {
                    break;
                }
            }
            assert!(out.contains(&ScriptEvent::Stdout(want.into())), "{out:?}");
        }
    }

    #[test]
    fn stop_kills_a_running_script() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let mut run = run(&job("import time\nprint('started', flush=True)\ntime.sleep(60)\n", None, false)).unwrap();
        assert_eq!(run.events.recv_timeout(Duration::from_secs(20)).unwrap(), ScriptEvent::Stdout("started".into()));
        (run.stop)();
        let end = run.events.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(end, ScriptEvent::Exit(c) if c != Some(0)), "{end:?}");
    }

    #[cfg(unix)]
    #[test]
    fn stop_also_ends_what_the_script_started() {
        // a script that starts a long-running child (as a video's render workers start engines), then waits
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let code = "import subprocess, time\np = subprocess.Popen(['sleep', '60'])\nprint(p.pid, flush=True)\ntime.sleep(60)\n";
        let mut run = run(&job(code, None, false)).unwrap();
        let ScriptEvent::Stdout(line) = run.events.recv_timeout(Duration::from_secs(20)).unwrap() else { panic!("no pid") };
        let pid: i32 = line.trim().parse().unwrap();
        (run.stop)();
        finish(&run);
        // the child is gone too (no orphan left sleeping), within a moment
        let alive = |pid: i32| Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            !alive(pid)
        });
        assert!(gone, "the script's child {pid} outlived Stop");
    }

    /// The uv on this machine, if any.
    fn uv() -> Option<String> {
        ["/opt/homebrew/bin/uv", "/usr/local/bin/uv"].into_iter().find(|p| Path::new(p).is_file()).map(str::to_string)
    }

    #[cfg(unix)]
    #[test]
    fn stop_ends_a_busy_script_run_through_uv() {
        // uv mode (`uv run --with numpy --with pillow python …`): Python runs as uv's child; a script stuck in a busy
        // loop must still end when stopped (three such runs once kept going for hours after Stop)
        let Some(uv) = uv() else { return };
        let mut j = job("import os\nprint(os.getpid(), flush=True)\nwhile True:\n    pass\n", None, false);
        j.interpreter = Some(Interpreter::Uv(uv));
        let mut run = run(&j).unwrap();
        let pid = loop {
            match run.events.recv_timeout(Duration::from_secs(120)).unwrap() {
                // uv may write its own lines (an install note) to stdout before the script's first one
                ScriptEvent::Stdout(l) => {
                    if let Ok(pid) = l.trim().parse::<i32>() {
                        break pid;
                    }
                }
                ScriptEvent::Exit(c) => panic!("ended before printing: {c:?}"),
                ScriptEvent::Stderr(_) => {}
            }
        };
        (run.stop)();
        finish(&run);
        let alive = |pid: i32| Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        let gone = (0..150).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            !alive(pid)
        });
        if !gone {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
        assert!(gone, "the script's Python {pid} outlived Stop under uv");
    }

    /// The run folders of `n` finished runs: at most [`RUNS_KEPT`], none with a scratch folder left.
    fn run_folders() -> Vec<PathBuf> {
        std::fs::read_dir(runs_base()).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default()
    }

    /// Runs until `Exit`.
    fn finish(run: &ScriptRun) -> ScriptEvent {
        loop {
            let e = run.events.recv_timeout(Duration::from_secs(30)).unwrap();
            if matches!(e, ScriptEvent::Exit(_)) {
                return e;
            }
        }
    }

    #[test]
    fn many_runs_leave_a_few_copies_and_no_scratch() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let script = "import os\nd = os.environ['SPLINX_TMP']\nos.makedirs(d, exist_ok=True)\nopen(os.path.join(d, 'frame.png'), 'w').write('x')\n";
        for _ in 0..12 {
            let r = run(&job(script, None, false)).unwrap();
            assert_eq!(finish(&r), ScriptEvent::Exit(Some(0)));
        }
        // the folders of finished runs (other tests run scripts meanwhile, whose folders stay while they go)
        let finished = || {
            let folders = run_folders();
            let runs = RUNS.lock().unwrap();
            let done = |f: &PathBuf| f.file_name().and_then(|n| n.to_str()?.parse::<u64>().ok()).is_some_and(|m| !runs.live.contains(&m));
            folders.into_iter().filter(done).collect::<Vec<_>>()
        };
        // a run that just ended may still be removing its folder
        let mut folders = finished();
        for _ in 0..50 {
            if folders.len() as u64 <= RUNS_KEPT {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            folders = finished();
        }
        assert!(folders.len() as u64 <= RUNS_KEPT, "{folders:?}");
        assert!(folders.iter().all(|f| !f.join("tmp").exists()), "every run's scratch folder went with it");
    }

    /// A run still going keeps its folder while more than [`RUNS_KEPT`] runs start and end (tests running in
    /// parallel once lost their script copies this way: Python found no file and ended with code 2).
    #[test]
    fn a_run_keeps_its_folder_while_others_start() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let script = "import os, time\nprint(os.environ['SPLINX_TMP'], flush=True)\ntime.sleep(60)\n";
        let mut long = run(&job(script, None, false)).unwrap();
        let tmp = loop {
            match long.events.recv_timeout(Duration::from_secs(30)).unwrap() {
                ScriptEvent::Stdout(l) => break PathBuf::from(l.trim()),
                ScriptEvent::Exit(c) => panic!("ended before printing: {c:?}"),
                ScriptEvent::Stderr(_) => {}
            }
        };
        let folder = tmp.parent().unwrap().to_path_buf();
        for _ in 0..=RUNS_KEPT {
            let r = run(&job("pass\n", None, false)).unwrap();
            finish(&r);
        }
        assert!(Path::new(&long.path).is_file(), "the running script's copy is gone");
        (long.stop)();
        finish(&long);
        assert!(!folder.exists(), "{folder:?} outlived its run");
    }

    #[test]
    fn a_stopped_run_leaves_no_scratch() {
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let script = "import os, time\nd = os.environ['SPLINX_TMP']\nos.makedirs(d, exist_ok=True)\n\
                      open(os.path.join(d, 'frame.png'), 'w').write('x')\nprint(d, flush=True)\ntime.sleep(60)\n";
        let mut r = run(&job(script, None, false)).unwrap();
        let ScriptEvent::Stdout(d) = r.events.recv_timeout(Duration::from_secs(20)).unwrap() else { panic!() };
        assert!(Path::new(&d).join("frame.png").is_file());
        (r.stop)();
        finish(&r);
        assert!(!Path::new(&d).exists(), "killed exports leave no frames behind");
    }
}
