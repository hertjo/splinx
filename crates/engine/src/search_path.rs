//! The `PATH` child processes get, and finding command-line tools on it (desktop).
//!
//! An app opened from the Finder, the Dock or `open` inherits a short PATH
//! (`/usr/bin:/bin:/usr/sbin:/sbin`) that misses Homebrew, TeX, Node version managers and per-user
//! tool folders, so scripts (and the tools they run, like `tectonic` or `npx`) fail to start.
//! [`child_path`] keeps the inherited PATH and appends, when they exist and aren't on it yet, the
//! active Node of the usual version managers ([`node_dirs`]: nvm, fnm, Volta, asdf, mise, n), the
//! usual tool folders ([`common_dirs`]) and then the user's login shell PATH (on Unix: the shell of
//! the user database, else `$SHELL`, else `/bin/sh`, run as `<shell> -l -c`: a login shell that
//! isn't interactive, so nothing in it waits for a terminal). It runs once per app session, on a
//! thread of its own with a short timeout, and is remembered; until it answers it is left out, so
//! nothing ever waits for it. Not at all when started from a terminal, whose PATH it has already,
//! nor in a process the app started ([`NO_LOGIN_PATH`] is set for those: their PATH is the app's
//! [`child_path`] already). The shell runs in a process group of its own that is killed, whatever it
//! started included, once it answers or times out, and by a watchdog of its own should the process
//! that asked have exited first.
//! Windows keeps its PATH and adds only `%USERPROFILE%\.cargo\bin`.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// How long the login shell may take to print its PATH.
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(3);

/// The usual tool folders for this platform (whether or not they exist).
pub fn common_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        dirs.extend(home.map(|h| h.join(".cargo").join("bin")));
        return dirs;
    }
    if cfg!(target_os = "macos") {
        dirs.extend(["/opt/homebrew/bin", "/opt/homebrew/sbin"].map(PathBuf::from));
    }
    dirs.push(PathBuf::from("/usr/local/bin"));
    if let Some(h) = home {
        dirs.extend([h.join(".cargo/bin"), h.join(".local/bin")]);
    }
    if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/Library/TeX/texbin"));
    } else {
        dirs.extend(["/home/linuxbrew/.linuxbrew/bin", "/usr/local/texlive/bin"].map(PathBuf::from));
    }
    dirs
}

/// The `bin` folders of the Node installs the usual version managers make active, those that exist,
/// in order: nvm (its default alias, else the newest version), fnm (its default alias), Volta,
/// asdf, mise (their shims), then n (`$N_PREFIX/bin`, else its newest cached version). `var` reads
/// an environment variable (`NVM_DIR`, `FNM_DIR`, `VOLTA_HOME`, `ASDF_DATA_DIR`, `MISE_DATA_DIR`,
/// `XDG_DATA_HOME`, `N_PREFIX`); empty values count as unset. None on Windows.
pub fn node_dirs(home: Option<&Path>, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    if cfg!(windows) {
        return vec![];
    }
    let var = |k: &str| var(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let under = |rel: &str| home.map(|h| h.join(rel));
    let data_home = var("XDG_DATA_HOME").or_else(|| under(".local/share"));
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(nvm) = var("NVM_DIR").or_else(|| under(".nvm")) {
        dirs.extend(nvm_bin(&nvm));
    }
    let mut fnm: Vec<PathBuf> = vec![];
    fnm.extend(var("FNM_DIR"));
    fnm.extend(data_home.as_ref().map(|d| d.join("fnm")));
    if cfg!(target_os = "macos") {
        fnm.extend(under("Library/Application Support/fnm"));
    }
    fnm.extend(under(".fnm"));
    dirs.extend(fnm.into_iter().map(|d| d.join("aliases").join("default").join("bin")));
    dirs.extend(var("VOLTA_HOME").or_else(|| under(".volta")).map(|d| d.join("bin")));
    dirs.extend(var("ASDF_DATA_DIR").or_else(|| under(".asdf")).map(|d| d.join("shims")));
    dirs.extend(var("MISE_DATA_DIR").or_else(|| data_home.as_ref().map(|d| d.join("mise"))).map(|d| d.join("shims")));
    let n_prefix = var("N_PREFIX");
    dirs.extend(n_prefix.as_ref().map(|p| p.join("bin")));
    let n_versions = n_prefix.unwrap_or_else(|| PathBuf::from("/usr/local")).join("n/versions/node");
    dirs.extend(node_versions(&n_versions).pop().map(|(_, d)| d.join("bin")));
    let mut out: Vec<PathBuf> = vec![];
    for d in dirs {
        if d.is_dir() && !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// The Node versions installed in `dir` (folders named `v1.2.3` or `1.2.3` with a `bin` inside),
/// oldest first.
fn node_versions(dir: &Path) -> Vec<(Vec<u64>, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(Vec<u64>, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = parse_version(&name)?;
            let path = e.path();
            path.join("bin").is_dir().then_some((version, path))
        })
        .collect();
    out.sort();
    out
}

/// `v24.14.1` or `24.14` as numbers (`None`: not a version).
fn parse_version(s: &str) -> Option<Vec<u64>> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    if s.is_empty() {
        return None;
    }
    s.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// The `bin` folder of nvm's default Node (`$NVM_DIR/alias/default`, followed through other
/// aliases such as `lts/*`; a version prefix like `24` takes the newest matching install); when
/// there is no default or nothing installed matches it, the newest install. `None` when nothing
/// is installed or the default is `system`.
pub fn nvm_bin(nvm_dir: &Path) -> Option<PathBuf> {
    let versions = node_versions(&nvm_dir.join("versions").join("node"));
    let newest = versions.last().map(|(_, d)| d.join("bin"));
    let wanted = match nvm_alias(nvm_dir, "default") {
        Some(w) => w,
        None => return newest,
    };
    match wanted.as_str() {
        "system" => None,
        "node" | "stable" | "latest" | "current" => newest,
        w => match parse_version(w) {
            Some(prefix) => versions.iter().rev().find(|(v, _)| v.starts_with(&prefix)).map(|(_, d)| d.join("bin")).or(newest),
            None => newest,
        },
    }
}

/// What nvm alias `name` stands for, followed through aliases (a few levels at most).
fn nvm_alias(nvm_dir: &Path, name: &str) -> Option<String> {
    let alias = nvm_dir.join("alias");
    let mut value = name.to_string();
    let mut followed = false;
    for _ in 0..8 {
        // Aliases are plain names (`lts/*` included); nothing that climbs out of the folder.
        if value.is_empty() || value.contains("..") || value.starts_with('/') {
            break;
        }
        match std::fs::read_to_string(alias.join(&value)) {
            Ok(next) => {
                value = next.lines().next().unwrap_or_default().trim().to_string();
                followed = true;
            }
            Err(_) => break,
        }
    }
    (followed && !value.is_empty()).then_some(value)
}

/// An environment variable, unless unset or empty.
fn env_var(k: &str) -> Option<OsString> {
    std::env::var_os(k).filter(|v| !v.is_empty())
}

/// `inherited` (in its order, each folder once), then the folders of `extra` and of `login` that
/// exist and aren't there yet.
pub fn compose(inherited: Option<&OsStr>, extra: &[PathBuf], login: Option<&OsStr>) -> OsString {
    let mut out: Vec<PathBuf> = vec![];
    let mut add = |d: PathBuf, must_exist: bool| {
        if d.as_os_str().is_empty() || out.contains(&d) || (must_exist && !d.is_dir()) {
            return;
        }
        out.push(d);
    };
    for d in inherited.map(|p| std::env::split_paths(p).collect::<Vec<_>>()).unwrap_or_default() {
        add(d, false);
    }
    for d in extra {
        add(d.clone(), true);
    }
    for d in login.map(|p| std::env::split_paths(p).collect::<Vec<_>>()).unwrap_or_default() {
        add(d, true);
    }
    // A folder can't hold the separator (split_paths took them apart): joining can't fail. Should
    // it all the same, the inherited PATH is still right.
    std::env::join_paths(out).unwrap_or_else(|_| inherited.map(OsStr::to_os_string).unwrap_or_default())
}

/// The home folder.
fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty()).map(PathBuf::from)
}

static LOGIN_PATH: OnceLock<Option<OsString>> = OnceLock::new();
static LOGIN_STARTED: OnceLock<()> = OnceLock::new();

/// Set (to `1`) for the processes the app starts: their PATH is the app's [`child_path`] already,
/// so they never ask a login shell themselves. Also turns the lookup off by hand.
pub const NO_LOGIN_PATH: &str = "SPLINX_NO_LOGIN_PATH";

/// The environment a process this one starts gets: [`child_path`] as its `PATH`, and
/// [`NO_LOGIN_PATH`], so the login shell is asked once per app session, not once per process.
pub fn child_env() -> [(String, String); 2] {
    [("PATH".into(), child_path().to_string_lossy().into_owned()), (NO_LOGIN_PATH.into(), "1".into())]
}

/// Ask the user's login shell for its PATH on a thread of its own (once per process; Unix only).
/// Skipped when this process has a terminal (it was started from a shell, so its PATH is that
/// shell's already) or was started by the app ([`NO_LOGIN_PATH`]).
pub fn prefetch_login_path() {
    if cfg!(windows) || env_var(NO_LOGIN_PATH).is_some() || has_terminal() {
        return;
    }
    start_login_shell();
}

/// The user's shell: the user database's (getpwuid), else `$SHELL`, else `/bin/sh`.
/// `SPLINX_LOGIN_SHELL` names another one (tests).
#[cfg(unix)]
fn user_shell() -> OsString {
    let db = || {
        let user = nix::unistd::User::from_uid(nix::unistd::Uid::current()).ok().flatten()?;
        user.shell.is_file().then(|| user.shell.into_os_string())
    };
    env_var("SPLINX_LOGIN_SHELL").or_else(db).or_else(|| env_var("SHELL")).unwrap_or_else(|| OsString::from("/bin/sh"))
}

/// Whether this process has a controlling terminal.
fn has_terminal() -> bool {
    cfg!(unix) && std::fs::OpenOptions::new().read(true).open("/dev/tty").is_ok()
}

/// Start the login-shell thread, unless it ran already.
fn start_login_shell() {
    if LOGIN_STARTED.set(()).is_err() {
        return;
    }
    // A thread that can't start only loses the shell's folders.
    // A login shell, not an interactive one: an interactive shell without a terminal may wait
    // for one for good (prompts, plugin managers, `read`), and one shell is all a session starts.
    let _ = std::thread::Builder::new().name("login-path".into()).spawn(|| {
        let _ = LOGIN_PATH.set(login_shell_path(&["-l", "-c"], LOGIN_SHELL_TIMEOUT));
    });
}

/// Marks around the PATH the shell prints: whatever its startup files print is skipped.
const MARK: &str = "__SPLINX_PATH__";
const MARK_END: &str = "__SPLINX_PATH_END__";

/// The PATH in what the shell printed (the last marked one).
fn marked_path(out: &str) -> Option<&str> {
    let rest = out.rsplit_once(MARK)?.1;
    let path = rest.split_once(MARK_END).map_or(rest, |(p, _)| p).trim();
    (!path.is_empty()).then_some(path)
}

/// Runs `"$@"` (the shell) in place of `/bin/sh`, with a watchdog beside it that kills the whole
/// process group `$1` seconds later. The group is the shell's own (see [`login_shell_path`]), so
/// the shell, whatever its startup files started, and the watchdog all end by then, even when the
/// process that asked is gone (a short CLI run that exited, a crash).
const WATCHDOG: &str = r#"(sleep "$1"; kill -9 "-$$") </dev/null >/dev/null 2>&1 &
shift
exec "$@""#;

/// The PATH `<user's shell> <flags> 'printf …'` prints, if it does within `timeout`. The shell and all it
/// started are killed by then (or right after it answers). Unix only.
#[cfg(unix)]
fn login_shell_path(flags: &[&str], timeout: Duration) -> Option<OsString> {
    use std::io::{Read as _, Seek as _};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    static RUN: AtomicU32 = AtomicU32::new(0);
    let shell = user_shell();
    // Output into a file, not a pipe: a pipe whose reader is gone (this process exited) makes the
    // shell's printf raise SIGPIPE, and zsh runs its exit hooks from that signal handler, where a
    // forked hook deadlocks on the stdio lock and both hang for good. The name is gone at once;
    // the open file stays readable through `out`.
    let name = std::env::temp_dir().join(format!("splinx-login-path-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
    let mut out = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&name).ok()?;
    let _ = std::fs::remove_file(&name);
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(WATCHDOG).arg("sh").arg((timeout.as_secs() + 1).to_string()).arg(&shell).args(flags);
    cmd.arg(format!("printf '{MARK}%s{MARK_END}' \"$PATH\""));
    cmd.stdin(Stdio::null()).stdout(Stdio::from(out.try_clone().ok()?)).stderr(Stdio::null());
    // A group of its own, so the whole group can be killed, and it never takes over a terminal.
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd.spawn().ok()?;
    let end = std::time::Instant::now() + timeout;
    let answered = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            _ => break false,
        }
    };
    // The shell, what its startup files left running and the watchdog: all done now.
    kill_group(child.id());
    let _ = child.wait();
    if !answered {
        return None;
    }
    let mut text = String::new();
    out.rewind().ok()?;
    // Startup files may print anything; only the marked part counts.
    let _ = out.read_to_string(&mut text);
    marked_path(&text).map(OsString::from)
}

#[cfg(not(unix))]
fn login_shell_path(_flags: &[&str], _timeout: Duration) -> Option<OsString> {
    None
}

/// Kill process group `pgid` (gone already: nothing happens).
#[cfg(unix)]
fn kill_group(pgid: u32) {
    use std::process::{Command, Stdio};
    let _ = Command::new("/bin/sh")
        .args(["-c", "kill -9 \"-$1\"", "sh", &pgid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The login shell's PATH, when it has answered already (never waits).
pub fn login_path() -> Option<OsString> {
    prefetch_login_path();
    LOGIN_PATH.get().cloned().flatten()
}

/// The PATH for child processes: the inherited one, the usual tool folders, the login shell's.
pub fn child_path() -> OsString {
    let home = home();
    let mut extra = node_dirs(home.as_deref(), &env_var);
    extra.extend(common_dirs(home.as_deref()));
    compose(std::env::var_os("PATH").as_deref(), &extra, login_path().as_deref())
}

/// The file names `name` runs from: on Windows with each executable suffix (Node's `npx` is
/// `npx.cmd`), elsewhere `name` itself.
fn exes(name: &str) -> Vec<String> {
    if cfg!(windows) && Path::new(name).extension().is_none() {
        ["exe", "cmd", "bat"].iter().map(|x| format!("{name}.{x}")).collect()
    } else {
        vec![name.to_string()]
    }
}

/// Where `name` is on `path`.
pub fn find_in(name: &str, path: &OsStr) -> Option<PathBuf> {
    let exes = exes(name);
    std::env::split_paths(path).filter(|d| !d.as_os_str().is_empty()).flat_map(|d| exes.iter().map(move |x| d.join(x))).find(|p| p.is_file())
}

/// A command-line tool: `$SPLINX_<NAME>`, else on [`child_path`]. Missing: an error naming the
/// tool and every folder looked in.
pub fn find_tool(name: &str) -> Result<PathBuf, String> {
    find_tool_in(name, &child_path())
}

/// [`find_tool`] on `path`.
pub fn find_tool_in(name: &str, path: &OsStr) -> Result<PathBuf, String> {
    let var = format!("SPLINX_{}", name.to_ascii_uppercase());
    if let Some(p) = env_var(&var) {
        return Ok(PathBuf::from(p));
    }
    find_in(name, path).ok_or_else(|| {
        let looked: Vec<String> = std::env::split_paths(path).map(|d| d.display().to_string()).collect();
        format!("`{name}` wasn't found (looked in {}; set ${var} to its path)", looked.join(", "))
    })
}

/// The tool `name` (e.g. `npx`) a user-given path means: the tool itself, another file in its
/// folder (`node` for `npx`), or a folder holding it (or a `bin` folder in it). `~/` is the home
/// folder. The error says what is wrong with the path.
pub fn tool_at(path: &str, name: &str) -> Result<PathBuf, String> {
    let given = path.trim();
    if given.is_empty() {
        return Err("No path given".into());
    }
    let p = match (given.strip_prefix("~/"), home()) {
        (Some(rest), Some(h)) => h.join(rest),
        _ => PathBuf::from(given),
    };
    let exes = exes(name);
    let exe = &exes[0];
    let first_in = |dirs: &[PathBuf]| dirs.iter().flat_map(|d| exes.iter().map(move |x| d.join(x))).find(|t| t.is_file());
    if p.is_dir() {
        return first_in(&[p.clone(), p.join("bin")]).ok_or_else(|| format!("{given} has no {exe} in it"));
    }
    if !p.is_file() {
        return Err(format!("{given} doesn't exist"));
    }
    if p.file_name().is_some_and(|f| exes.iter().any(|x| f == OsStr::new(x))) {
        return Ok(p);
    }
    p.parent().and_then(|d| first_in(&[d.to_path_buf()])).ok_or_else(|| format!("there is no {exe} next to {given}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary folder that goes away with the test.
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("sx-searchpath-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn parts(p: &OsStr) -> Vec<PathBuf> {
        std::env::split_paths(p).collect()
    }

    #[test]
    fn the_inherited_path_comes_first_then_new_folders_that_exist() {
        let d = dir("order");
        let (a, b, c) = (d.0.join("a"), d.0.join("b"), d.0.join("c"));
        for x in [&a, &b, &c] {
            std::fs::create_dir_all(x).unwrap();
        }
        let missing = d.0.join("missing");
        let inherited = std::env::join_paths([PathBuf::from("/usr/bin"), b.clone(), PathBuf::from("/usr/bin")]).unwrap();
        let login = std::env::join_paths([c.clone(), a.clone(), d.0.join("gone")]).unwrap();
        let p = compose(Some(&inherited), &[a.clone(), missing, b.clone()], Some(&login));
        // Duplicates once, missing folders skipped, the inherited order kept.
        assert_eq!(parts(&p), [PathBuf::from("/usr/bin"), b, a, c]);
    }

    #[test]
    fn inherited_folders_stay_even_when_missing() {
        let inherited = OsString::from("/no/such/folder");
        assert_eq!(parts(&compose(Some(&inherited), &[PathBuf::from("/no/other")], None)), [PathBuf::from("/no/such/folder")]);
        assert!(compose(None, &[], None).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_folders_include_homebrew_and_tex() {
        let dirs = common_dirs(Some(Path::new("/Users/me")));
        assert_eq!(
            dirs,
            ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin", "/Users/me/.cargo/bin", "/Users/me/.local/bin", "/Library/TeX/texbin"]
                .map(PathBuf::from)
        );
    }

    #[cfg(unix)]
    #[test]
    fn tools_are_found_on_the_path_or_named_in_the_error() {
        use std::os::unix::fs::PermissionsExt as _;
        let d = dir("find");
        let tool = d.0.join("sx-fake-tool");
        std::fs::write(&tool, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths([PathBuf::from("/no/such"), d.0.clone()]).unwrap();
        assert_eq!(find_in("sx-fake-tool", &path), Some(tool));
        assert_eq!(find_in("sx-other-tool", &path), None);
        let e = find_tool("sx-no-such-tool-anywhere").unwrap_err();
        assert!(e.contains("`sx-no-such-tool-anywhere`") && e.contains("SPLINX_SX-NO-SUCH-TOOL-ANYWHERE") && e.contains("/usr/bin"), "{e}");
    }

    #[cfg(unix)]
    #[test]
    fn the_child_path_extends_the_inherited_one() {
        let mut inherited: Vec<PathBuf> = vec![];
        for d in parts(&std::env::var_os("PATH").unwrap_or_default()) {
            if !d.as_os_str().is_empty() && !inherited.contains(&d) {
                inherited.push(d);
            }
        }
        let p = parts(&child_path());
        assert!(p.starts_with(&inherited), "{p:?}");
        for d in common_dirs(home().as_deref()).into_iter().filter(|d| d.is_dir()) {
            assert!(p.contains(&d), "{} missing from {p:?}", d.display());
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_login_shell_prints_its_path() {
        // A shell that can't run gives nothing (and never hangs).
        assert!(login_shell_path(&["-l", "-c"], Duration::from_secs(10)).is_none_or(|p| !p.is_empty()));
    }

    #[test]
    fn processes_the_app_starts_never_ask_the_login_shell_again() {
        let env = child_env();
        assert_eq!(env[0].0, "PATH");
        assert_eq!(env[1], (NO_LOGIN_PATH.to_string(), "1".to_string()));
    }

    /// A login shell that hangs is killed (with what it started) at the timeout, is a login shell
    /// that isn't interactive, and is started once per process however often the PATH is asked
    /// for (the test runs such a process: [`hanging_shell_helper`]).
    #[cfg(unix)]
    #[test]
    fn a_hanging_login_shell_is_killed_and_started_once() {
        use std::os::unix::fs::PermissionsExt as _;
        use std::process::{Command, Stdio};
        let d = dir("hang");
        let log = d.0.join("log");
        // Each start appends its pid, its child's pid and its arguments, then hangs.
        let shell = d.0.join("hanging-shell");
        std::fs::write(&shell, format!("#!/bin/sh\nsleep 600 &\necho \"$$ $! $1 $2\" >> '{}'\nwait\n", log.display())).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "search_path::tests::hanging_shell_helper", "--test-threads=1", "--nocapture"])
            .env("SPLINX_TEST_HANG_HELPER", &d.0)
            .env("SPLINX_LOGIN_SHELL", &shell)
            .env_remove(NO_LOGIN_PATH)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(out.status.success(), "the helper process failed: {}", String::from_utf8_lossy(&out.stdout));
        let text = std::fs::read_to_string(&log).expect("the shell never started");
        let starts: Vec<&str> = text.lines().collect();
        assert_eq!(starts.len(), 1, "started more than once: {text:?}");
        let fields: Vec<&str> = starts[0].split_whitespace().collect();
        assert_eq!(&fields[2..], ["-l", "-c"], "a login shell that isn't interactive");
        let alive =
            |pid: &str| Command::new("/bin/sh").args(["-c", "kill -0 \"$1\"", "sh", pid]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        // The helper waited past the timeout and its own kill; give a busy machine a moment.
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while fields[..2].iter().any(|p| alive(p)) {
            assert!(std::time::Instant::now() < end, "left behind: {:?}", fields[..2].iter().filter(|p| alive(p)).collect::<Vec<_>>());
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The process [`a_hanging_login_shell_is_killed_and_started_once`] runs: asks for the PATH
    /// again and again until past the timeout, then exits. Does nothing in a normal test run.
    #[cfg(unix)]
    #[test]
    fn hanging_shell_helper() {
        if std::env::var_os("SPLINX_TEST_HANG_HELPER").is_none() {
            return;
        }
        let end = std::time::Instant::now() + LOGIN_SHELL_TIMEOUT + Duration::from_secs(1);
        while std::time::Instant::now() < end {
            start_login_shell();
            assert_eq!(login_path(), None, "a hanging shell gives no PATH");
            std::thread::sleep(Duration::from_millis(50));
        }
        // The thread gave up on the shell: nothing found, and asking again starts nothing.
        let waited = std::time::Instant::now() + Duration::from_secs(5);
        while LOGIN_PATH.get().is_none() && std::time::Instant::now() < waited {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(LOGIN_PATH.get(), Some(&None));
        start_login_shell();
        std::thread::sleep(Duration::from_millis(300));
        std::process::exit(0);
    }

    /// A process that starts the login shell and exits at once leaves no shell behind, nor anything
    /// the shell started (the test runs such a process: [`login_shell_helper`]).
    #[cfg(unix)]
    #[test]
    fn no_login_shell_outlives_a_process_that_exits_at_once() {
        use std::os::unix::fs::PermissionsExt as _;
        use std::process::{Command, Stdio};
        let d = dir("orphan");
        let pids = d.0.join("pids");
        // A shell whose startup hangs, with a child of its own (like a `$(…)` in a `.zshrc`).
        let shell = d.0.join("slow-shell");
        std::fs::write(&shell, format!("#!/bin/sh\nsleep 600 &\necho \"$$ $!\" > '{}'\nwait\n", pids.display())).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "search_path::tests::login_shell_helper", "--test-threads=1"])
            .env("SPLINX_TEST_LOGIN_HELPER", &d.0)
            .env("SPLINX_LOGIN_SHELL", &shell)
            .env_remove("SPLINX_NO_LOGIN_PATH")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "the helper process failed: {status}");
        let text = std::fs::read_to_string(&pids).expect("the shell never started");
        let pids: Vec<&str> = text.split_whitespace().collect();
        assert_eq!(pids.len(), 2, "{text:?}");
        let alive =
            |pid: &str| Command::new("/bin/sh").args(["-c", "kill -0 \"$1\"", "sh", pid]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        // The watchdog ends them one second after the timeout; a little slack for a busy machine.
        let end = std::time::Instant::now() + LOGIN_SHELL_TIMEOUT + Duration::from_secs(5);
        while pids.iter().any(|p| alive(p)) {
            assert!(std::time::Instant::now() < end, "left behind: {:?}", pids.iter().filter(|p| alive(p)).collect::<Vec<_>>());
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The process [`no_login_shell_outlives_a_process_that_exits_at_once`] runs: starts the login
    /// shell, waits until it runs, then exits. Does nothing in a normal test run.
    #[cfg(unix)]
    #[test]
    fn login_shell_helper() {
        let Some(dir) = std::env::var_os("SPLINX_TEST_LOGIN_HELPER") else { return };
        start_login_shell();
        let pids = Path::new(&dir).join("pids");
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !std::fs::read_to_string(&pids).is_ok_and(|t| t.ends_with('\n')) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::process::exit(0);
    }

    #[test]
    fn the_marked_path_skips_what_startup_files_print() {
        assert_eq!(marked_path("Welcome!\n__SPLINX_PATH__/a:/b__SPLINX_PATH_END__\x1b]0;bye\x07"), Some("/a:/b"));
        assert_eq!(marked_path("__SPLINX_PATH__/old__SPLINX_PATH_END__ __SPLINX_PATH__/new"), Some("/new"));
        assert_eq!(marked_path("no mark"), None);
        assert_eq!(marked_path("__SPLINX_PATH____SPLINX_PATH_END__"), None);
    }

    /// `rel` under `root` as an installed Node (a `bin` folder with `node` and `npx`).
    fn install(root: &Path, rel: &str) -> PathBuf {
        let bin = root.join(rel).join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for t in ["node", "npx"] {
            std::fs::write(bin.join(t), "#!/bin/sh\n").unwrap();
        }
        bin
    }

    fn no_vars(_: &str) -> Option<OsString> {
        None
    }

    // nvm is a Unix tool (node_dirs looks for nothing on Windows), and its alias names, such as
    // `lts/*`, aren't valid Windows file names.
    #[cfg(unix)]
    #[test]
    fn nvm_follows_its_default_alias() {
        let d = dir("nvm");
        let nvm = d.0.join(".nvm");
        assert_eq!(nvm_bin(&nvm), None, "nothing installed");
        let old = install(&nvm, "versions/node/v22.11.0");
        let mid = install(&nvm, "versions/node/v24.9.0");
        let want = install(&nvm, "versions/node/v24.14.1");
        let newest = install(&nvm, "versions/node/v25.0.0");
        std::fs::create_dir_all(nvm.join("versions/node/v26.0.0")).unwrap(); // no bin: not an install
        std::fs::create_dir_all(nvm.join("versions/node/notes")).unwrap();
        // No default: the newest install.
        assert_eq!(nvm_bin(&nvm), Some(newest.clone()));
        std::fs::create_dir_all(nvm.join("alias/lts")).unwrap();
        let set = |v: &str| std::fs::write(nvm.join("alias/default"), format!("{v}\n")).unwrap();
        set("24");
        assert_eq!(nvm_bin(&nvm), Some(want.clone()), "a major version: its newest install");
        set("v24.9");
        assert_eq!(nvm_bin(&nvm), Some(mid), "a minor version");
        set("v22.11.0");
        assert_eq!(nvm_bin(&nvm), Some(old.clone()), "an exact version");
        set("2");
        assert_eq!(nvm_bin(&nvm), Some(newest.clone()), "24 doesn't match 2: the newest install");
        set("node");
        assert_eq!(nvm_bin(&nvm), Some(newest.clone()));
        // Aliases lead to other aliases.
        std::fs::write(nvm.join("alias/lts/jod"), "v22.11.0").unwrap();
        std::fs::write(nvm.join("alias/lts/*"), "lts/jod").unwrap();
        set("lts/*");
        assert_eq!(nvm_bin(&nvm), Some(old));
        std::fs::write(nvm.join("alias/work"), "24").unwrap();
        set("work");
        assert_eq!(nvm_bin(&nvm), Some(want.clone()));
        set("system");
        assert_eq!(nvm_bin(&nvm), None, "the system's Node: nothing from nvm");
        set("../../etc/passwd");
        assert_eq!(nvm_bin(&nvm), Some(newest));
        // NVM_DIR wins over ~/.nvm.
        set("24");
        let home = d.0.join("home");
        std::fs::create_dir_all(&home).unwrap();
        // N_PREFIX points at an empty folder: a Node installed with n in /usr/local (as on CI
        // runners) would otherwise be found too.
        let nvm_dir = nvm.clone().into_os_string();
        let no_n = d.0.join("no-n").into_os_string();
        let var = move |k: &str| match k {
            "NVM_DIR" => Some(nvm_dir.clone()),
            "N_PREFIX" => Some(no_n.clone()),
            _ => None,
        };
        assert_eq!(node_dirs(Some(&home), &var), [want]);
    }

    #[cfg(unix)]
    #[test]
    fn the_other_version_managers_are_found_and_missing_ones_skipped() {
        let d = dir("managers");
        let home = d.0.join("home");
        std::fs::create_dir_all(&home).unwrap();
        assert!(node_dirs(Some(&home), &no_vars).iter().all(|p| !p.starts_with(&home)), "an empty home has none");
        assert!(node_dirs(None, &no_vars).iter().all(|p| p.starts_with("/usr/local/n")));
        let nvm = install(&home, ".nvm/versions/node/v24.14.1");
        let fnm = install(&home, ".local/share/fnm/aliases/default");
        let volta = home.join(".volta/bin");
        let asdf = home.join(".asdf/shims");
        let mise = home.join(".local/share/mise/shims");
        for p in [&volta, &asdf, &mise] {
            std::fs::create_dir_all(p).unwrap();
        }
        let found: Vec<PathBuf> = node_dirs(Some(&home), &no_vars).into_iter().filter(|p| p.starts_with(&home)).collect();
        assert_eq!(found, [nvm, fnm, volta, asdf.clone(), mise]);
        // Variables move them; n's prefix and its newest cached version count.
        let elsewhere = d.0.join("elsewhere");
        let asdf2 = elsewhere.join("asdf/shims");
        std::fs::create_dir_all(&asdf2).unwrap();
        let n_bin = elsewhere.join("n-prefix/bin");
        std::fs::create_dir_all(&n_bin).unwrap();
        install(&elsewhere, "n-prefix/n/versions/node/20.1.0");
        let n_newest = install(&elsewhere, "n-prefix/n/versions/node/22.3.0");
        let e = elsewhere.clone();
        let var = move |k: &str| match k {
            "ASDF_DATA_DIR" => Some(e.join("asdf").into_os_string()),
            "N_PREFIX" => Some(e.join("n-prefix").into_os_string()),
            "VOLTA_HOME" => Some(OsString::new()),
            _ => None,
        };
        let found = node_dirs(Some(&home), &var);
        assert!(found.contains(&asdf2) && !found.contains(&asdf), "{found:?}");
        assert!(found.contains(&home.join(".volta/bin")), "an empty variable counts as unset");
        assert!(found.ends_with(&[n_bin, n_newest]), "{found:?}");
    }

    #[cfg(unix)]
    #[test]
    fn node_manager_folders_come_after_the_inherited_path_once() {
        let d = dir("compose-node");
        let home = d.0.join("home");
        let nvm = install(&home, ".nvm/versions/node/v24.14.1");
        let volta = home.join(".volta/bin");
        std::fs::create_dir_all(&volta).unwrap();
        let mut extra = node_dirs(Some(&home), &no_vars);
        extra.extend(common_dirs(Some(&home)));
        let inherited = std::env::join_paths([PathBuf::from("/usr/bin"), volta.clone(), PathBuf::from("/bin")]).unwrap();
        let login = std::env::join_paths([nvm.clone(), PathBuf::from("/usr/bin")]).unwrap();
        let p = parts(&compose(Some(&inherited), &extra, Some(&login)));
        assert_eq!(p[..4], [PathBuf::from("/usr/bin"), volta.clone(), PathBuf::from("/bin"), nvm.clone()]);
        assert_eq!(p.iter().filter(|x| **x == nvm || **x == volta || x.as_path() == Path::new("/usr/bin")).count(), 3, "{p:?}");
        assert_eq!(find_in("npx", &compose(Some(&inherited), &extra, None)), Some(nvm.join("npx")));
    }

    #[cfg(unix)]
    #[test]
    fn a_given_tool_path_is_checked() {
        let d = dir("tool-at");
        let bin = install(&d.0, "node");
        let npx = bin.join("npx");
        let s = |p: &Path| p.to_string_lossy().into_owned();
        assert_eq!(tool_at(&s(&npx), "npx"), Ok(npx.clone()));
        assert_eq!(tool_at(&format!("  {}  ", s(&bin.join("node"))), "npx"), Ok(npx.clone()), "node: the npx next to it");
        assert_eq!(tool_at(&s(&bin), "npx"), Ok(npx.clone()), "its folder");
        assert_eq!(tool_at(&s(&d.0.join("node")), "npx"), Ok(npx.clone()), "the install's folder");
        assert!(tool_at("", "npx").is_err());
        assert!(tool_at(&s(&d.0.join("nope")), "npx").unwrap_err().contains("doesn't exist"));
        assert!(tool_at(&s(&d.0), "npx").unwrap_err().contains("no npx"));
        std::fs::write(d.0.join("readme"), "").unwrap();
        assert!(tool_at(&s(&d.0.join("readme")), "npx").unwrap_err().contains("no npx next to"));
    }
}
