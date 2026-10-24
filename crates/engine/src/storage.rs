//! Where Splinx keeps files it can make again (caches): one folder per platform, the one the
//! operating system expects, so its cleaners and backups treat them as caches.
//!
//! - macOS: `~/Library/Caches/Splinx`
//! - Windows: `%LOCALAPPDATA%\Splinx\cache`
//! - Linux and the rest: `$XDG_CACHE_HOME/splinx`, else `~/.cache/splinx`
//!
//! `$SPLINX_CACHE_DIR` replaces the folder; `$SPLINX_TEX_CACHE` and `$SPLINX_CHEM_CACHE` replace
//! one cache each. The Python package (`clients/python/splinx/storage.py`) resolves the same
//! folders, so a label a script typeset is ready in the app and back.
//!
//! Older versions kept every cache in `~/.cache/splinx`. The first time a process asks for a
//! cache, its folder there is moved to the new place (one rename); when that fails, the old folder
//! stays in use, so nothing cached is lost.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Replaces the cache folder (every cache inside it).
pub const CACHE_ENV: &str = "SPLINX_CACHE_DIR";

/// The caches, by folder name: the LaTeX labels, the molecules and proteins.
pub const TEX: &str = "tex";
pub const CHEM: &str = "chem";

/// Which convention the folders follow (a value rather than `cfg!`, so every platform's rules are
/// tested on every platform).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    /// Linux and the other Unix systems (XDG).
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

/// An environment variable, unset when empty.
fn non_empty(var: &dyn Fn(&str) -> Option<OsString>, key: &str) -> Option<PathBuf> {
    var(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The home folder: `HOME`, else (Windows) `USERPROFILE`.
fn home(platform: Platform, var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match platform {
        Platform::Windows => non_empty(var, "USERPROFILE").or_else(|| non_empty(var, "HOME")),
        _ => non_empty(var, "HOME").or_else(|| non_empty(var, "USERPROFILE")),
    }
}

/// The cache folder on `platform` with the environment `var` (see the module docs).
pub fn cache_root_in(platform: Platform, var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = non_empty(var, CACHE_ENV) {
        return Some(dir);
    }
    match platform {
        Platform::MacOs => home(platform, var).map(|h| h.join("Library").join("Caches").join("Splinx")),
        Platform::Windows => non_empty(var, "LOCALAPPDATA")
            .or_else(|| home(platform, var).map(|h| h.join("AppData").join("Local")))
            .map(|d| d.join("Splinx").join("cache")),
        // XDG: a relative XDG_CACHE_HOME is invalid and ignored (checked by hand: `is_absolute`
        // follows the platform the code runs on, not the one asked about).
        Platform::Other => non_empty(var, "XDG_CACHE_HOME")
            .filter(|d| d.to_string_lossy().starts_with('/'))
            .or_else(|| home(platform, var).map(|h| h.join(".cache")))
            .map(|d| d.join("splinx")),
    }
}

/// Where older versions kept the caches (`~/.cache/splinx`); none when `$SPLINX_CACHE_DIR` is set
/// (an explicit folder never takes anything from elsewhere).
pub fn legacy_root_in(platform: Platform, var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if non_empty(var, CACHE_ENV).is_some() {
        return None;
    }
    home(platform, var).map(|h| h.join(".cache").join("splinx"))
}

/// The variable replacing one cache's folder.
fn kind_env(kind: &str) -> Option<&'static str> {
    match kind {
        TEX => Some("SPLINX_TEX_CACHE"),
        CHEM => Some("SPLINX_CHEM_CACHE"),
        _ => None,
    }
}

/// The folder of cache `kind` with the environment `var`, before any migration: its own variable,
/// else `<cache folder>/<kind>`.
pub fn cache_dir_in(platform: Platform, var: &dyn Fn(&str) -> Option<OsString>, kind: &str) -> Option<PathBuf> {
    if let Some(dir) = kind_env(kind).and_then(|k| non_empty(var, k)) {
        return Some(dir);
    }
    cache_root_in(platform, var).map(|r| r.join(kind))
}

/// The process environment.
fn env_var(key: &str) -> Option<OsString> {
    std::env::var_os(key)
}

/// Folders already resolved in this process: the migration runs once per cache, later calls are a
/// lookup.
static RESOLVED: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

/// The cache folder (see the module docs). None without a home folder.
pub fn cache_root() -> Option<PathBuf> {
    cache_root_in(Platform::current(), &env_var)
}

/// The folder of cache `kind` ([`TEX`], [`CHEM`]), moved from `~/.cache/splinx` the first time.
/// Not created: writers create it when they write.
pub fn cache_dir(kind: &str) -> Option<PathBuf> {
    let mut done = RESOLVED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, dir)) = done.iter().find(|(k, _)| k == kind) {
        return Some(dir.clone());
    }
    let platform = Platform::current();
    let dir = if kind_env(kind).and_then(|k| non_empty(&env_var, k)).is_some() {
        cache_dir_in(platform, &env_var, kind)?
    } else {
        let new = cache_dir_in(platform, &env_var, kind)?;
        match legacy_root_in(platform, &env_var) {
            Some(old_root) => {
                let dir = migrate(&old_root.join(kind), &new);
                // The old folder goes once it holds nothing more (fails, harmlessly, while it does).
                let _ = std::fs::remove_dir(&old_root);
                dir
            }
            None => new,
        }
    };
    done.push((kind.to_string(), dir.clone()));
    Some(dir)
}

/// Move the cache folder `old` to `new` → the folder to use: `new`, or `old` when it couldn't be
/// moved (nothing is lost; the next launch tries again). When both exist (another process moved
/// it, an older version wrote to the old place since), what only the old one has is moved over.
pub fn migrate(old: &Path, new: &Path) -> PathBuf {
    if old == new || !old.is_dir() {
        return new.to_path_buf();
    }
    if !new.exists() {
        if let Some(parent) = new.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::rename(old, new).is_ok() {
            return new.to_path_buf();
        }
        // Another process may have moved it at the same time; else (another volume, no
        // permission) keep using the old folder.
        if !new.is_dir() {
            return old.to_path_buf();
        }
    }
    merge(old, new);
    new.to_path_buf()
}

/// Move what's only in `old` into `new` (entries `new` has are newer or the same), then remove
/// `old` if that emptied it. Failures leave files where they are.
fn merge(old: &Path, new: &Path) {
    let Ok(entries) = std::fs::read_dir(old) else { return };
    for e in entries.flatten() {
        let to = new.join(e.file_name());
        if to.exists() {
            // A copy `new` has already: the old one is redundant.
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(e.path());
            }
            continue;
        }
        let _ = std::fs::rename(e.path(), &to);
    }
    let _ = std::fs::remove_dir(old);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let m: HashMap<String, OsString> = pairs.iter().map(|(k, v)| (k.to_string(), OsString::from(v))).collect();
        move |k: &str| m.get(k).cloned()
    }

    #[test]
    fn macos_uses_library_caches() {
        let e = env(&[("HOME", "/Users/me"), ("XDG_CACHE_HOME", "/x")]);
        assert_eq!(cache_root_in(Platform::MacOs, &e), Some(PathBuf::from("/Users/me/Library/Caches/Splinx")));
        assert_eq!(cache_dir_in(Platform::MacOs, &e, TEX), Some(PathBuf::from("/Users/me/Library/Caches/Splinx/tex")));
        assert_eq!(legacy_root_in(Platform::MacOs, &e), Some(PathBuf::from("/Users/me/.cache/splinx")));
    }

    #[test]
    fn windows_uses_local_app_data() {
        let e = env(&[("LOCALAPPDATA", r"C:\Users\me\AppData\Local"), ("USERPROFILE", r"C:\Users\me")]);
        let root = cache_root_in(Platform::Windows, &e).unwrap();
        assert_eq!(root, PathBuf::from(r"C:\Users\me\AppData\Local").join("Splinx").join("cache"));
        assert_eq!(legacy_root_in(Platform::Windows, &e), Some(PathBuf::from(r"C:\Users\me").join(".cache").join("splinx")));
        // Without LOCALAPPDATA: the profile's AppData\Local.
        let e = env(&[("USERPROFILE", r"C:\Users\me")]);
        assert_eq!(
            cache_root_in(Platform::Windows, &e),
            Some(PathBuf::from(r"C:\Users\me").join("AppData").join("Local").join("Splinx").join("cache"))
        );
    }

    #[test]
    fn linux_follows_xdg() {
        let e = env(&[("HOME", "/home/me"), ("XDG_CACHE_HOME", "/home/me/.xdg-cache")]);
        assert_eq!(cache_root_in(Platform::Other, &e), Some(PathBuf::from("/home/me/.xdg-cache/splinx")));
        let e = env(&[("HOME", "/home/me")]);
        assert_eq!(cache_root_in(Platform::Other, &e), Some(PathBuf::from("/home/me/.cache/splinx")));
        // A relative XDG_CACHE_HOME is invalid: ignored.
        let e = env(&[("HOME", "/home/me"), ("XDG_CACHE_HOME", "rel")]);
        assert_eq!(cache_root_in(Platform::Other, &e), Some(PathBuf::from("/home/me/.cache/splinx")));
        // The default is where older versions kept it: nothing to move.
        assert_eq!(legacy_root_in(Platform::Other, &e), cache_root_in(Platform::Other, &e));
    }

    #[test]
    fn overrides_win_and_never_migrate() {
        let e = env(&[("HOME", "/Users/me"), (CACHE_ENV, "/tmp/c")]);
        for p in [Platform::MacOs, Platform::Windows, Platform::Other] {
            assert_eq!(cache_root_in(p, &e), Some(PathBuf::from("/tmp/c")));
            assert_eq!(legacy_root_in(p, &e), None);
        }
        let e = env(&[("HOME", "/Users/me"), ("SPLINX_TEX_CACHE", "/t"), ("SPLINX_CHEM_CACHE", "/c"), ("SPLINX_CACHE_DIR", "")]);
        assert_eq!(cache_dir_in(Platform::MacOs, &e, TEX), Some(PathBuf::from("/t")));
        assert_eq!(cache_dir_in(Platform::MacOs, &e, CHEM), Some(PathBuf::from("/c")));
        assert_eq!(cache_root_in(Platform::MacOs, &env(&[])), None, "no home: no cache folder");
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("splinx-storage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_old_cache_moves_to_the_new_place() {
        let d = scratch("move");
        let (old, new) = (d.join("old/tex"), d.join("Library/Caches/Splinx/tex"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("a.svg"), "a").unwrap();
        assert_eq!(migrate(&old, &new), new);
        assert_eq!(std::fs::read_to_string(new.join("a.svg")).unwrap(), "a");
        assert!(!old.exists());
        // Again (another process, the next launch): nothing to do.
        assert_eq!(migrate(&old, &new), new);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn both_folders_merge_without_losing_entries() {
        let d = scratch("merge");
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("only-old.svg"), "o").unwrap();
        std::fs::write(old.join("both.svg"), "old").unwrap();
        std::fs::write(new.join("both.svg"), "new").unwrap();
        assert_eq!(migrate(&old, &new), new);
        assert_eq!(std::fs::read_to_string(new.join("only-old.svg")).unwrap(), "o");
        assert_eq!(std::fs::read_to_string(new.join("both.svg")).unwrap(), "new");
        assert!(!old.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cant_move_stays_in_use() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("stuck");
        let old = d.join("old");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("a.svg"), "a").unwrap();
        // The new place can't be created: a read-only parent.
        let locked = d.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        let new = locked.join("Splinx/tex");
        let got = migrate(&old, &new);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(got, old, "reads keep coming from the old folder");
        assert!(old.join("a.svg").is_file());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
