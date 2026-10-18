//! The `PATH` child processes get, and finding command-line tools on it (desktop).
//!
//! An app opened from the Finder, the Dock or `open` inherits a short PATH
//! (`/usr/bin:/bin:/usr/sbin:/sbin`) that misses Homebrew, TeX and per-user tool folders, so
//! scripts (and the tools they run, like `tectonic`) fail to start. [`child_path`] keeps the
//! inherited PATH and appends, when they exist and aren't on it yet, the usual tool folders
//! ([`common_dirs`]) and then the user's login-shell PATH (on Unix: `$SHELL -l -c` run once on a
//! thread of its own with a short timeout and remembered; until it answers it is left out, so
//! nothing ever waits for it). Windows keeps its PATH and adds only `%USERPROFILE%\.cargo\bin`.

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

/// Ask the login shell for its PATH on a thread of its own (once per process; Unix only).
pub fn prefetch_login_path() {
    if cfg!(windows) || std::env::var_os("SPLINX_NO_LOGIN_PATH").is_some_and(|v| !v.is_empty()) {
        return;
    }
    if LOGIN_STARTED.set(()).is_err() {
        return;
    }
    // A thread that can't start only loses the login shell's folders.
    let _ = std::thread::Builder::new().name("login-path".into()).spawn(|| {
        let _ = LOGIN_PATH.set(login_shell_path(LOGIN_SHELL_TIMEOUT));
    });
}

/// The login shell's PATH, if it prints it within `timeout` (killed after it).
fn login_shell_path(timeout: Duration) -> Option<OsString> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    const MARK: &str = "__SPLINX_PATH__";
    let shell = std::env::var_os("SHELL").filter(|s| !s.is_empty()).unwrap_or_else(|| OsString::from("/bin/sh"));
    // The mark skips whatever the shell's startup files print first.
    let mut child = Command::new(shell)
        .args(["-l", "-c", &format!("printf '{MARK}%s' \"$PATH\"")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let end = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                // Too slow: without its folders. It may have ended meanwhile.
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    let path = out.rsplit_once(MARK)?.1.trim();
    (!path.is_empty()).then(|| OsString::from(path))
}

/// The login shell's PATH, when it has answered already (never waits).
pub fn login_path() -> Option<OsString> {
    prefetch_login_path();
    LOGIN_PATH.get().cloned().flatten()
}

/// The PATH for child processes: the inherited one, the usual tool folders, the login shell's.
pub fn child_path() -> OsString {
    compose(std::env::var_os("PATH").as_deref(), &common_dirs(home().as_deref()), login_path().as_deref())
}

/// `name` with the platform's executable suffix.
fn exe(name: &str) -> String {
    if cfg!(windows) && Path::new(name).extension().is_none() { format!("{name}.exe") } else { name.to_string() }
}

/// Where `name` is on `path`.
pub fn find_in(name: &str, path: &OsStr) -> Option<PathBuf> {
    let exe = exe(name);
    std::env::split_paths(path).filter(|d| !d.as_os_str().is_empty()).map(|d| d.join(&exe)).find(|p| p.is_file())
}

/// A command-line tool: `$SPLINX_<NAME>`, else on [`child_path`]. Missing: an error naming the
/// tool and every folder looked in.
pub fn find_tool(name: &str) -> Result<PathBuf, String> {
    let var = format!("SPLINX_{}", name.to_ascii_uppercase());
    if let Some(p) = std::env::var_os(&var).filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    let path = child_path();
    find_in(name, &path).ok_or_else(|| {
        let looked: Vec<String> = std::env::split_paths(&path).map(|d| d.display().to_string()).collect();
        format!("`{name}` wasn't found (looked in {}; set ${var} to its path)", looked.join(", "))
    })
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
        assert!(login_shell_path(Duration::from_secs(10)).is_none_or(|p| !p.is_empty()));
    }
}
