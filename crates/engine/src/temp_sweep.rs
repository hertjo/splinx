//! Splinx's leftovers in the temporary folder: what a process that quit or was killed couldn't
//! remove itself (the Script panel's per-run folders, export frames, sign-in helpers). At launch the
//! app removes, on a background thread, the entries named with one of Splinx's own [`PREFIXES`]
//! whose process is gone, or that are older than [`MAX_AGE`]. Nothing else in the temporary folder
//! is ever touched, and links are removed as links (never followed).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Names of Splinx's own temporary entries, each followed by the process id that made it
/// (`splinx-scripts-<pid>`, `splinx-export-<pid>-…`), else by something random.
pub const PREFIXES: &[&str] = &[
    // The Script panel's per-run folders (apps/splinx/src/scripts.rs).
    "splinx-scripts-",
    // Export frame folders (clients/python/splinx/scratch.py).
    "splinx-export-",
    // Agent chat folders tests make.
    "splinx-agent-history-",
    // The agent sign-in helper (crates/ui-egui/src/agent/signin.rs).
    "splinx-sign-in-",
    // MCP window captures and profile copies (crates/mcp).
    "splinx-window-",
    "splinx-profile-",
];

/// Entries older than this go even when their process can't be checked (or its id was reused).
pub const MAX_AGE: Duration = Duration::from_secs(24 * 3600);

/// What [`sweep`] removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub removed: Vec<PathBuf>,
    /// Entries that couldn't be removed (in use on Windows): tried again next launch.
    pub failed: usize,
}

/// The process id after `prefix` in `name` (`splinx-scripts-123`, `splinx-export-123-x`,
/// `splinx-window-123.png`, `splinx-sign-in-<agent>-123.command`), if there is one.
pub fn pid_in(name: &str, prefix: &str) -> Option<u32> {
    let rest = name.strip_prefix(prefix)?;
    let rest = rest.split('.').next().unwrap_or(rest);
    // The sign-in helper puts the agent's name first: the id is the last number.
    let parts: Vec<&str> = rest.split('-').collect();
    let pick = if prefix == "splinx-sign-in-" { parts.last() } else { parts.first() };
    pick.filter(|p| !p.is_empty() && p.len() <= 10 && p.chars().all(|c| c.is_ascii_digit())).and_then(|p| p.parse().ok())
}

/// Remove the stale entries of Splinx in `tmp` (see the module docs). `live`: the running process
/// ids, None when they couldn't be listed (then only age counts). `me`: this process (never
/// swept). `now`: the time to measure ages against.
pub fn sweep(tmp: &Path, live: Option<&HashSet<u32>>, me: u32, now: SystemTime) -> Swept {
    let mut out = Swept::default();
    let Ok(entries) = std::fs::read_dir(tmp) else { return out };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(prefix) = PREFIXES.iter().find(|p| name.starts_with(**p)) else { continue };
        let pid = pid_in(&name, prefix);
        if pid == Some(me) {
            continue;
        }
        // The entry itself, not what a link points to.
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        let old = meta.modified().ok().and_then(|m| now.duration_since(m).ok()).is_some_and(|age| age > MAX_AGE);
        let dead = matches!((pid, live), (Some(p), Some(l)) if !l.contains(&p));
        if !(old || dead) {
            continue;
        }
        let path = e.path();
        // remove_dir_all removes links inside without following them.
        let r = if meta.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        match r {
            Ok(()) => out.removed.push(path),
            Err(_) => out.failed += 1,
        }
    }
    out
}

/// The ids of the running processes: `ps` on macOS and Linux, `tasklist` on Windows (one call).
/// None when they can't be listed.
pub fn live_pids() -> Option<HashSet<u32>> {
    let mut cmd = if cfg!(windows) {
        let mut c = std::process::Command::new("tasklist");
        c.args(["/FO", "CSV", "/NH"]);
        c
    } else {
        let mut c = std::process::Command::new("ps");
        c.args(["-A", "-o", "pid="]);
        c
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window flashing up.
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let pids: HashSet<u32> = if cfg!(windows) { parse_tasklist(&text) } else { text.split_whitespace().filter_map(|t| t.parse().ok()).collect() };
    // An empty list means the listing didn't work (this process is running).
    (!pids.is_empty()).then_some(pids)
}

/// `"name.exe","1234","Console","1","10,000 K"` lines → the ids.
fn parse_tasklist(text: &str) -> HashSet<u32> {
    text.lines().filter_map(|l| l.split("\",\"").nth(1)).filter_map(|p| p.trim_matches('"').parse().ok()).collect()
}

/// Once per launch: after `delay` (startup has the machine to itself), [`sweep`] the temporary
/// folder on a background thread.
pub fn sweep_later(delay: Duration) {
    // No thread: the leftovers wait for the next launch.
    let _ = std::thread::Builder::new().name("splinx-temp-sweep".into()).spawn(move || {
        std::thread::sleep(delay);
        let live = live_pids();
        let _ = sweep(&std::env::temp_dir(), live.as_ref(), std::process::id(), SystemTime::now());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sx-tempsweep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn process_ids_are_read_from_the_names() {
        assert_eq!(pid_in("splinx-scripts-123", "splinx-scripts-"), Some(123));
        assert_eq!(pid_in("splinx-export-77-abc_d", "splinx-export-"), Some(77));
        assert_eq!(pid_in("splinx-window-9.png", "splinx-window-"), Some(9));
        assert_eq!(pid_in("splinx-sign-in-codex-4521.command", "splinx-sign-in-"), Some(4521));
        assert_eq!(pid_in("splinx-agent-history-1a2b3c", "splinx-agent-history-"), None);
        assert_eq!(pid_in("splinx-scripts-", "splinx-scripts-"), None);
    }

    #[test]
    fn dead_processes_and_old_entries_go_nothing_else() {
        let tmp = scratch("sweep");
        let mk = |n: &str| {
            let p = tmp.join(n);
            std::fs::create_dir_all(p.join("0")).unwrap();
            std::fs::write(p.join("0/x.py"), "x").unwrap();
            p
        };
        let dead = mk("splinx-scripts-999999");
        let alive = mk("splinx-scripts-4242");
        let mine = mk(&format!("splinx-scripts-{}", std::process::id()));
        let export = mk("splinx-export-999999-abc");
        let history = mk("splinx-agent-history-abc123");
        let other = mk("someone-elses-999999");
        let lookalike = mk("splinxish-999999");
        std::fs::write(tmp.join("splinx-window-999999.png"), "png").unwrap();
        let live: HashSet<u32> = [4242, std::process::id()].into();
        let now = SystemTime::now();
        let s = sweep(&tmp, Some(&live), std::process::id(), now);
        assert!(!dead.exists() && !export.exists() && !tmp.join("splinx-window-999999.png").exists());
        assert!(alive.exists() && mine.exists() && history.exists(), "running processes and young entries stay");
        assert!(other.exists() && lookalike.exists(), "never anything without Splinx's prefix");
        assert_eq!((s.removed.len(), s.failed), (3, 0));
        // A day later: the old ones go too (a reused id, an id-less name), never this process's.
        let later = now + MAX_AGE + Duration::from_secs(60);
        sweep(&tmp, Some(&live), std::process::id(), later);
        assert!(!alive.exists() && !history.exists());
        assert!(mine.exists() && other.exists() && lookalike.exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn without_a_process_list_only_age_counts() {
        let tmp = scratch("noplist");
        std::fs::create_dir_all(tmp.join("splinx-scripts-999999")).unwrap();
        let now = SystemTime::now();
        assert!(sweep(&tmp, None, 1, now).removed.is_empty());
        assert_eq!(sweep(&tmp, None, 1, now + MAX_AGE * 2).removed.len(), 1);
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_removed_never_followed() {
        let tmp = scratch("links");
        let outside = scratch("links-target");
        std::fs::write(outside.join("keep.txt"), "keep").unwrap();
        std::os::unix::fs::symlink(&outside, tmp.join("splinx-scripts-999999")).unwrap();
        let inner = tmp.join("splinx-export-999999-x");
        std::fs::create_dir_all(&inner).unwrap();
        std::os::unix::fs::symlink(&outside, inner.join("link")).unwrap();
        let s = sweep(&tmp, Some(&HashSet::from([1])), 2, SystemTime::now());
        assert_eq!(s.removed.len(), 2);
        assert_eq!(std::fs::read_to_string(outside.join("keep.txt")).unwrap(), "keep");
        std::fs::remove_dir_all(&tmp).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn this_process_is_listed_as_running() {
        if let Some(l) = live_pids() {
            assert!(l.contains(&std::process::id()));
        }
        let t = "\"System Idle Process\",\"0\",\"Services\",\"0\",\"8 K\"\r\n\"splinx.exe\",\"4321\",\"Console\",\"1\",\"10,000 K\"\r\n";
        assert_eq!(parse_tasklist(t), HashSet::from([0, 4321]));
    }
}
