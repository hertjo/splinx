//! macOS privacy (TCC) blocks behind a failed script run.
//!
//! macOS can deny Splinx (and the Python it starts) access to `~/Desktop`, `~/Documents` and
//! `~/Downloads` until the user allows it. A script then fails with `[Errno 1] Operation not
//! permitted` on a path there (its own file, a `sys.path` entry), or ends with
//! `No module named 'splinx'` because the package folder can't be read. The Script panel explains
//! that instead of leaving the cryptic error ([`from_output`], [`unreadable`]).
//!
//! The output is untrusted text: the checks only search it and cap what they read.

use std::path::Path;

/// The folders macOS guards per app.
pub const PROTECTED: &[&str] = &["Desktop", "Documents", "Downloads"];

/// Full Disk Access in System Settings.
pub const FULL_DISK_ACCESS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
/// Files and Folders in System Settings.
pub const FILES_AND_FOLDERS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";

/// Output lines longer than this are searched only this far.
const MAX_SCAN: usize = 4096;

/// The protected folder (`"Desktop"`, …) `path` lies in under the home folder `home`, if any.
/// A path written with `~/` counts too.
pub fn protected_folder(path: &str, home: &str) -> Option<&'static str> {
    let home = home.trim_end_matches('/');
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix(home).filter(|_| !home.is_empty()).and_then(|r| r.strip_prefix('/')))?;
    let first = rest.split('/').next().unwrap_or("");
    PROTECTED.iter().copied().find(|f| *f == first)
}

/// The protected folder an output line says access to was denied in: the line reports
/// "Operation not permitted" (EPERM, what a privacy block gives) and names a path in one of
/// [`PROTECTED`] under `home`.
pub fn from_output(line: &str, home: &str) -> Option<&'static str> {
    let end = (0..=line.len().min(MAX_SCAN)).rev().find(|i| line.is_char_boundary(*i)).unwrap_or(0);
    let line = line.get(..end).unwrap_or("");
    if !line.contains("Operation not permitted") {
        return None;
    }
    // Paths start at `/` or `~/` (after a space, quote or bracket) and end at a quote, bracket, comma or colon.
    for (i, _) in line.match_indices(['/', '~']) {
        let before = line.get(..i).and_then(|s| s.chars().next_back());
        if before.is_some_and(|c| !(c.is_whitespace() || matches!(c, '\'' | '"' | '(' | '[' | ':' | '='))) {
            continue;
        }
        let path = line.get(i..).unwrap_or("");
        let path = path.split(['\'', '"', ')', ']', ',', ':']).next().unwrap_or("");
        if let Some(f) = protected_folder(path, home) {
            return Some(f);
        }
    }
    None
}

/// The first of `paths` in a protected folder under `home` that `probe` can't read for lack of
/// permission, with that folder. `probe` reads a path (the file or folder itself).
pub fn unreadable<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    home: &str,
    mut probe: impl FnMut(&Path) -> std::io::Result<()>,
) -> Option<&'static str> {
    paths.into_iter().filter(|p| !p.is_empty()).find_map(|p| {
        let folder = protected_folder(p, home)?;
        let path = match p.strip_prefix("~/") {
            Some(rest) => Path::new(home).join(rest),
            None => Path::new(p).to_path_buf(),
        };
        match probe(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Some(folder),
            _ => None,
        }
    })
}

/// Read `path` the way Python would: list a folder, open a file.
pub fn probe(path: &Path) -> std::io::Result<()> {
    if path.is_dir() { std::fs::read_dir(path).map(|_| ()) } else { std::fs::File::open(path).map(|_| ()) }
}

/// The home folder, or empty when unknown.
pub fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    const HOME: &str = "/Users/ada";

    #[test]
    fn folders_under_home_are_protected() {
        assert_eq!(protected_folder("/Users/ada/Desktop/fig.py", HOME), Some("Desktop"));
        assert_eq!(protected_folder("/Users/ada/Documents", HOME), Some("Documents"));
        assert_eq!(protected_folder("~/Downloads/x/y.py", HOME), Some("Downloads"));
        assert_eq!(protected_folder("/Users/ada/Desktop/fig.py", "/Users/ada/"), Some("Desktop"));
        assert_eq!(protected_folder("/Users/ada/Projects/fig.py", HOME), None);
        assert_eq!(protected_folder("/Users/adam/Desktop/fig.py", HOME), None);
        assert_eq!(protected_folder("/Users/ada/DesktopX/fig.py", HOME), None);
        assert_eq!(protected_folder("/tmp/Desktop/fig.py", HOME), None);
        assert_eq!(protected_folder("/Desktop/fig.py", ""), None);
    }

    #[test]
    fn eperm_on_a_protected_path_is_a_privacy_block() {
        let cases = [
            "PermissionError: [Errno 1] Operation not permitted: '/Users/ada/Desktop/splinx/clients/python'",
            "/usr/bin/python3: can't open file '/Users/ada/Documents/fig.py': [Errno 1] Operation not permitted",
            "OSError: [Errno 1] Operation not permitted: \"/Users/ada/Downloads/data.csv\"",
            "ls: /Users/ada/Desktop: Operation not permitted",
            "Operation not permitted (~/Desktop/fig.py)",
        ];
        let want = ["Desktop", "Documents", "Downloads", "Desktop", "Desktop"];
        for (line, want) in cases.iter().zip(want) {
            assert_eq!(from_output(line, HOME), Some(want), "{line}");
        }
    }

    #[test]
    fn other_errors_are_not() {
        for line in [
            "PermissionError: [Errno 13] Permission denied: '/etc/shadow'",
            "PermissionError: [Errno 1] Operation not permitted: '/Library/x'",
            "FileNotFoundError: [Errno 2] No such file or directory: '/Users/ada/Desktop/fig.py'",
            "Operation not permitted: '/Users/ada/Projects/fig.py'",
            "Operation not permitted: 'a/Users/ada/Desktop/x'",
            "",
        ] {
            assert_eq!(from_output(line, HOME), None, "{line}");
        }
        // Junk never panics.
        let junk = "é/".repeat(5000) + "Operation not permitted";
        assert_eq!(from_output(&junk, HOME), None);
    }

    #[test]
    fn unreadable_protected_paths_are_found() {
        let denied = |p: &Path| if p.starts_with("/Users/ada/Desktop") { Err(Error::from(ErrorKind::PermissionDenied)) } else { Ok(()) };
        assert_eq!(unreadable(["/Users/ada/Desktop/fig.py"], HOME, denied), Some("Desktop"));
        assert_eq!(unreadable(["", "/Users/ada/Projects/x", "~/Desktop/pkg"], HOME, denied), Some("Desktop"));
        // Readable, outside the protected folders, or missing (not a permission problem).
        assert_eq!(unreadable(["/Users/ada/Documents/fig.py"], HOME, denied), None);
        assert_eq!(unreadable(["/tmp/fig.py"], HOME, |_| Err(Error::from(ErrorKind::PermissionDenied))), None);
        assert_eq!(unreadable(["/Users/ada/Desktop/gone.py"], HOME, |_| Err(Error::from(ErrorKind::NotFound))), None);
    }

    #[test]
    fn probe_reads_files_and_folders() {
        let dir = std::env::temp_dir();
        assert!(probe(&dir).is_ok());
        assert!(probe(&dir.join("splinx-no-such-file-here")).is_err());
    }
}
