//! Where Splinx keeps files it can make again (caches): one folder per platform, the one the
//! operating system expects, so its cleaners and backups treat them as caches.
//!
//! - macOS: `~/Library/Caches/Splinx`
//! - Windows: `%LOCALAPPDATA%\Splinx\cache`
//! - Linux and the rest: `$XDG_CACHE_HOME/splinx`, else `~/.cache/splinx`
//!
//! `$SPLINX_CACHE_DIR` replaces the folder; `$SPLINX_TEX_CACHE`, `$SPLINX_CHEM_CACHE` and
//! `$SPLINX_COMPUTE_CACHE` replace one cache each. The Python package (`clients/python/splinx/storage.py`) resolves the same
//! folders, so a label a script typeset is ready in the app and back.
//!
//! Older versions kept every cache in `~/.cache/splinx`. The first time a process asks for a
//! cache, its folder there is moved to the new place (one rename); when that fails, the old folder
//! stays in use, so nothing cached is lost.
//!
//! Each cache has a size cap ([`TEX_CAP`], [`CHEM_CAP`], [`COMPUTE_CAP`]). Nothing on the hit path looks at the
//! folder: a hit marks its entry used through its modified time, at most once a day ([`touch`]); a
//! write bumps a counter ([`note_write`]), and the first write of a process and every
//! [`SWEEP_EVERY`]th one, plus once per app launch ([`evict_caches_later`]), evict the least recently used entries on a
//! background thread ([`evict`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Replaces the cache folder (every cache inside it).
pub const CACHE_ENV: &str = "SPLINX_CACHE_DIR";

/// The caches, by folder name: the LaTeX labels, the molecules and proteins, and results of slow
/// computations scripts asked to keep (`sx.cached`).
pub const TEX: &str = "tex";
pub const CHEM: &str = "chem";
pub const COMPUTE: &str = "compute";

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
        COMPUTE => Some("SPLINX_COMPUTE_CACHE"),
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

// ---------------------------------------------------------------- size caps

/// The LaTeX cache's cap: 256 MB (`$SPLINX_TEX_CACHE_MB` changes it).
pub const TEX_CAP: u64 = 256 * MB;
/// The molecule and protein cache's cap: 512 MB (`$SPLINX_CHEM_CACHE_MB` changes it).
pub const CHEM_CAP: u64 = 512 * MB;
/// The computation cache's cap: 1 GB (`$SPLINX_COMPUTE_CACHE_MB` changes it).
pub const COMPUTE_CAP: u64 = 1024 * MB;
const MB: u64 = 1024 * 1024;
/// Eviction stops at this share of the cap, so the next few writes don't start it again.
const LOW_WATER: f64 = 0.9;
/// A hit marks its entry used (its modified time) only when the mark is older than this: recency to
/// the day, and at most one write per entry per day instead of one per hit.
pub const REFRESH_AFTER: Duration = Duration::from_secs(24 * 3600);
/// Files modified this recently are never evicted: a writer may still be using them (a LaTeX run's
/// source while tectonic downloads its bundle).
pub const GRACE: Duration = Duration::from_secs(3600);
/// After the first write of a process, every this many writes look at the cache's size again.
pub const SWEEP_EVERY: u64 = 64;

/// The cap of cache `kind`: its constant, or `$SPLINX_<KIND>_CACHE_MB` (megabytes; 0 or garbage is
/// ignored).
pub fn cap(kind: &str) -> u64 {
    let (env, default) = match kind {
        TEX => ("SPLINX_TEX_CACHE_MB", TEX_CAP),
        CHEM => ("SPLINX_CHEM_CACHE_MB", CHEM_CAP),
        COMPUTE => ("SPLINX_COMPUTE_CACHE_MB", COMPUTE_CAP),
        _ => return TEX_CAP,
    };
    std::env::var(env).ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|v| *v > 0).map_or(default, |v| v.saturating_mul(MB))
}

/// On a cache hit: mark `path` used now when its mark is older than [`REFRESH_AFTER`]. One `stat`
/// per hit; a write at most once a day per entry. Failures (read-only, in use) are ignored: the
/// entry only looks older than it is.
pub fn touch(path: &Path) {
    if let Ok(m) = std::fs::metadata(path) {
        touch_with(path, &m);
    }
}

/// [`touch`] with the entry's metadata at hand (from the open file: no second path lookup).
pub fn touch_with(path: &Path, meta: &std::fs::Metadata) {
    let Ok(modified) = meta.modified() else { return };
    let now = SystemTime::now();
    if now.duration_since(modified).is_ok_and(|age| age > REFRESH_AFTER) {
        // Best effort, see above.
        let _ = std::fs::File::options().write(true).open(path).and_then(|f| f.set_modified(now));
    }
}

/// Writes per cache folder in this process, and the folders being swept now.
static WRITES: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(Vec::new());
static SWEEPING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// After writing an entry into the cache folder `dir` (capped at `cap` bytes): the first write of
/// the process and every [`SWEEP_EVERY`]th one start [`evict`] on a background thread (one per
/// folder at a time). The write itself only bumps a counter.
pub fn note_write(dir: &Path, cap: u64) {
    let n = {
        let mut w = WRITES.lock().unwrap_or_else(|e| e.into_inner());
        match w.iter_mut().find(|(d, _)| d == dir) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                w.push((dir.to_path_buf(), 1));
                1
            }
        }
    };
    if n == 1 || n % SWEEP_EVERY == 0 {
        evict_in_background(dir.to_path_buf(), cap);
    }
}

/// [`evict`] on a thread of its own unless `dir` is being swept already.
pub fn evict_in_background(dir: PathBuf, cap: u64) {
    {
        let mut s = SWEEPING.lock().unwrap_or_else(|e| e.into_inner());
        if s.contains(&dir) {
            return;
        }
        s.push(dir.clone());
    }
    let done = dir.clone();
    let spawned = std::thread::Builder::new().name("splinx-cache-evict".into()).spawn(move || {
        let _ = evict(&dir, cap);
        SWEEPING.lock().unwrap_or_else(|e| e.into_inner()).retain(|d| d != &dir);
    });
    if spawned.is_err() {
        // No thread: nothing runs, so nothing to wait for.
        SWEEPING.lock().unwrap_or_else(|e| e.into_inner()).retain(|d| d != &done);
    }
}

/// Once per launch: after `delay` (startup has the disk to itself), both caches back under their
/// caps, on one background thread.
pub fn evict_caches_later(delay: Duration) {
    // No thread: the caches are swept at the next launch or write instead.
    let _ = std::thread::Builder::new().name("splinx-cache-evict".into()).spawn(move || {
        std::thread::sleep(delay);
        for kind in [TEX, CHEM] {
            if let Some(dir) = cache_dir(kind) {
                let _ = evict(&dir, cap(kind));
            }
        }
    });
}

/// What [`evict`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Evicted {
    /// Bytes in the folder before.
    pub total: u64,
    pub removed: usize,
    pub freed: u64,
}

/// Directory scans per folder (tests check that the hit path never scans).
static SCANS: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(Vec::new());

/// How many times [`evict`] or [`folder_size`] listed `dir` in this process.
pub fn scans(dir: &Path) -> u64 {
    SCANS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, _)| d == dir).map_or(0, |(_, n)| *n)
}

fn count_scan(dir: &Path) {
    let mut s = SCANS.lock().unwrap_or_else(|e| e.into_inner());
    match s.iter_mut().find(|(d, _)| d == dir) {
        Some((_, n)) => *n += 1,
        None => s.push((dir.to_path_buf(), 1)),
    }
}

/// Every file under `dir` (subfolders too, symlinks not followed): path, size, modified time.
fn files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    count_scan(dir);
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file()
                && let Ok(m) = e.metadata()
            {
                out.push((e.path(), m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    out
}

/// Bytes of the files under `dir` (0 when it doesn't exist).
pub fn folder_size(dir: &Path) -> u64 {
    files(dir).iter().map(|(_, n, _)| n).sum()
}

/// Bring the cache folder `dir` under `cap` bytes: when it holds more, remove the least recently
/// used files (oldest modified time first) until it holds [`LOW_WATER`] of the cap. Files newer
/// than [`GRACE`] stay; a file that can't be removed (in use on Windows) is skipped and tried
/// again next time. Readers that lose an entry typeset or fetch it again.
pub fn evict(dir: &Path, cap: u64) -> Evicted {
    let mut all = files(dir);
    let total: u64 = all.iter().map(|(_, n, _)| n).sum();
    let mut done = Evicted { total, ..Default::default() };
    if total <= cap {
        return done;
    }
    let target = (cap as f64 * LOW_WATER) as u64;
    let now = SystemTime::now();
    all.sort_by_key(|(_, _, m)| *m);
    let mut left = total;
    for (path, size, modified) in all {
        if left <= target {
            break;
        }
        if !now.duration_since(modified).is_ok_and(|age| age >= GRACE) {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            left = left.saturating_sub(size);
            done.removed += 1;
            done.freed += size;
        }
    }
    done
}

// ---------------------------------------------------------------- what Splinx keeps (Settings › Storage, `splinx-cli cache`)

/// Something Splinx keeps on disk that can be cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// `tex`, `chem`, `python`, `workspace`.
    pub id: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
    /// Not only a cache (a Python environment someone made, an agent's files): clearing asks first.
    pub confirm: bool,
}

/// The Python environment Auto looks for first (`~/.cache/splinx-venv`, see
/// `apps/splinx/src/python_finder.rs`).
pub fn python_env_dir() -> Option<PathBuf> {
    home(Platform::current(), &env_var).map(|h| h.join(".cache").join("splinx-venv"))
}

/// The agent log's folder (`crates/mcp/src/agent_log`): `$SPLINX_AGENT_LOG_DIR`, else
/// `agent-log` in the support folder (macOS, Windows, or with `$SPLINX_SUPPORT_DIR`), else in
/// `$XDG_DATA_HOME/splinx` or `~/.local/share/splinx`.
pub fn agent_log_dir() -> Option<PathBuf> {
    if let Some(dir) = non_empty(&env_var, "SPLINX_AGENT_LOG_DIR") {
        return Some(dir);
    }
    let data = if cfg!(any(target_os = "macos", windows)) || non_empty(&env_var, "SPLINX_SUPPORT_DIR").is_some() {
        crate::agent_workspace::support_dir()
    } else {
        non_empty(&env_var, "XDG_DATA_HOME").or_else(|| non_empty(&env_var, "HOME").map(|h| h.join(".local/share"))).map(|d| d.join("splinx"))
    };
    data.map(|d| d.join("agent-log"))
}

/// What Splinx keeps that can be cleared: the two caches, the Python environment, the agent
/// workspace and the agent log (none of them read here: [`folder_size`] measures them, off the UI thread).
pub fn items() -> Vec<Item> {
    let mut out = vec![];
    if let Some(p) = cache_dir(TEX) {
        out.push(Item { id: TEX, label: "LaTeX cache", path: p, confirm: false });
    }
    if let Some(p) = cache_dir(CHEM) {
        out.push(Item { id: CHEM, label: "Molecule and protein cache", path: p, confirm: false });
    }
    if let Some(p) = cache_dir(COMPUTE) {
        out.push(Item { id: COMPUTE, label: "Computation cache", path: p, confirm: false });
    }
    if let Some(p) = python_env_dir() {
        out.push(Item { id: "python", label: "Python environment", path: p, confirm: true });
    }
    if let Some(p) = crate::agent_workspace::workspace_dir() {
        out.push(Item { id: "workspace", label: "Agent workspace", path: p, confirm: true });
    }
    if let Some(p) = agent_log_dir() {
        out.push(Item { id: "agent-log", label: "Agent log", path: p, confirm: true });
    }
    out
}

/// Remove what `item` holds → the bytes freed. A cache keeps its (empty) folder; the Python
/// environment goes only when it is one (`pyvenv.cfg`), so a wrong path never deletes anything
/// else. Files that can't be removed (in use on Windows) are skipped.
pub fn clear(item: &Item) -> Result<u64, String> {
    if !item.path.exists() {
        return Ok(0);
    }
    if item.id == "python" && !item.path.join("pyvenv.cfg").is_file() {
        return Err(format!("{} isn't a Python environment: left alone", item.path.display()));
    }
    let mut freed = 0;
    for (path, size, _) in files(&item.path) {
        if std::fs::remove_file(&path).is_ok() {
            freed += size;
        }
    }
    if item.id == TEX || item.id == CHEM {
        // Empty subfolders (chem/pdb) go, the cache folder stays.
        if let Ok(rd) = std::fs::read_dir(&item.path) {
            for e in rd.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    } else {
        // What's left are folders and links: gone with the rest (links aren't followed).
        let _ = std::fs::remove_dir_all(&item.path);
    }
    Ok(freed)
}

/// Bytes as people read them: `0 B`, `812 KB`, `38.4 MB`, `1.2 GB` (powers of 1024).
pub fn human_size(n: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut v = n as f64 / 1024.0;
    let mut unit = UNITS[0];
    for u in &UNITS[1..] {
        if v < 1024.0 {
            break;
        }
        v /= 1024.0;
        unit = u;
    }
    if v < 10.0 { format!("{v:.1} {unit}") } else { format!("{v:.0} {unit}") }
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

    /// A file of `size` bytes last used `age_h` hours ago.
    fn entry(dir: &Path, name: &str, size: usize, age_h: u64) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, vec![b'x'; size]).unwrap();
        let t = SystemTime::now() - Duration::from_secs(age_h * 3600);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
        p
    }

    #[test]
    fn filling_past_the_cap_evicts_the_oldest() {
        let d = scratch("evict");
        std::fs::create_dir_all(d.join("pdb")).unwrap();
        for i in 0..10 {
            entry(&d, &format!("{i}.svg"), 1000, 100 - i);
        }
        entry(&d, "pdb/1ABC.cif", 1000, 200);
        // 11 000 bytes over a 6 000 cap: down to 5 400, the oldest first (the protein, then 0…4).
        let e = evict(&d, 6000);
        assert_eq!((e.total, e.removed, e.freed), (11_000, 6, 6000));
        assert!(!d.join("pdb/1ABC.cif").exists());
        let left: Vec<bool> = (0..10).map(|i| d.join(format!("{i}.svg")).exists()).collect();
        assert_eq!(left, [false, false, false, false, false, true, true, true, true, true]);
        // Under the cap: nothing happens.
        assert_eq!(evict(&d, 6000).removed, 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_hit_refreshes_recency() {
        let d = scratch("touch");
        let old = entry(&d, "old.svg", 1000, 72);
        entry(&d, "newer.svg", 1000, 48);
        touch(&old);
        let fresh = std::fs::metadata(&old).unwrap().modified().unwrap();
        assert!(SystemTime::now().duration_since(fresh).unwrap() < Duration::from_secs(60));
        // The used entry outlives the one written after it.
        evict(&d, 1500);
        assert!(old.exists() && !d.join("newer.svg").exists());
        // A mark younger than a day isn't rewritten (no write per hit).
        let recent = entry(&d, "recent.svg", 10, 2);
        let before = std::fs::metadata(&recent).unwrap().modified().unwrap();
        touch(&recent);
        assert_eq!(std::fs::metadata(&recent).unwrap().modified().unwrap(), before);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn files_being_written_are_never_evicted() {
        let d = scratch("grace");
        entry(&d, "old.svg", 1000, 30);
        let writing = entry(&d, "abc-123-0.tex", 1000, 0);
        let e = evict(&d, 100);
        assert_eq!(e.removed, 1);
        assert!(writing.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn concurrent_writers_and_eviction_leave_only_whole_entries() {
        let d = scratch("concurrent");
        let page = vec![b'p'; 4096];
        let writers: Vec<_> = (0..4)
            .map(|w| {
                let (d, page) = (d.clone(), page.clone());
                std::thread::spawn(move || {
                    for i in 0..50 {
                        // As the caches publish: written aside, renamed into place.
                        let part = d.join(format!("e{w}-{i}.svg.part"));
                        std::fs::write(&part, &page).unwrap();
                        std::fs::rename(&part, d.join(format!("e{w}-{i}.svg"))).unwrap();
                        let t = SystemTime::now() - Duration::from_secs(7200);
                        let _ = std::fs::File::options().write(true).open(d.join(format!("e{w}-{i}.svg"))).and_then(|f| f.set_modified(t));
                    }
                })
            })
            .collect();
        let sweeper = {
            let d = d.clone();
            std::thread::spawn(move || {
                for _ in 0..20 {
                    evict(&d, 64 * 1024);
                }
            })
        };
        for w in writers {
            w.join().unwrap();
        }
        sweeper.join().unwrap();
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            assert_eq!(std::fs::read(e.path()).unwrap(), page, "{:?} is whole", e.path());
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_hit_path_never_scans_the_folder() {
        use crate::tex::{TectonicRunner, TexKey, TexRunner};
        let d = scratch("hits");
        let runner = TectonicRunner { cache: d.clone() };
        let key = TexKey::new("\\documentclass{standalone}\\begin{document}", "x");
        let page = "<svg data-baseline=\"8\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><path d=\"M0 0L1 0L1 1Z\"/></svg>";
        std::fs::write(d.join(format!("{}.svg", key.cache_name())), page).unwrap();
        for _ in 0..200 {
            assert!(runner.svg(&key).is_ok());
        }
        assert_eq!(scans(&d), 0, "hits only read their entry");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn writes_sweep_the_first_time_and_every_nth() {
        let d = scratch("writes");
        for i in 0..10 {
            entry(&d, &format!("{i}.svg"), 1000, 30);
        }
        note_write(&d, 5000);
        // The sweep runs on its own thread.
        let t0 = std::time::Instant::now();
        while scans(&d) == 0 && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        while SWEEPING.lock().unwrap().contains(&d) && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(scans(&d), 1);
        assert!(folder_size(&d) <= 4500);
        for _ in 2..SWEEP_EVERY {
            note_write(&d, 5000);
        }
        assert_eq!(scans(&d), 2, "no sweep between (the folder_size above was the second scan)");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn default_caps() {
        assert_eq!(TEX_CAP, 256 * 1024 * 1024);
        assert_eq!(CHEM_CAP, 512 * 1024 * 1024);
    }

    #[test]
    fn clearing_a_cache_keeps_its_folder() {
        let d = scratch("clear");
        entry(&d, "a.svg", 100, 0);
        std::fs::create_dir_all(d.join("pdb")).unwrap();
        entry(&d, "pdb/1ABC.cif", 300, 0);
        let item = Item { id: CHEM, label: "", path: d.clone(), confirm: false };
        assert_eq!(clear(&item), Ok(400));
        assert!(d.is_dir() && std::fs::read_dir(&d).unwrap().next().is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_a_python_environment_is_removed_as_one() {
        let d = scratch("venv");
        entry(&d, "notes.txt", 10, 0);
        let item = Item { id: "python", label: "", path: d.clone(), confirm: true };
        assert!(clear(&item).is_err());
        assert!(d.join("notes.txt").is_file(), "not a venv: untouched");
        std::fs::write(d.join("pyvenv.cfg"), "home = /x\n").unwrap();
        std::fs::create_dir_all(d.join("bin")).unwrap();
        entry(&d, "bin/python3", 20, 0);
        assert!(clear(&item).unwrap() >= 30);
        assert!(!d.exists());
    }

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(38 * 1024 * 1024 + 400 * 1024), "38 MB");
        assert_eq!(human_size(420 * 1024 * 1024), "420 MB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}
