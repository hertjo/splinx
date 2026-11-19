//! Safe Mode: start without plug-ins after a launch that stopped while one was loading.
//!
//! While a plug-in module loads ([`crate::registry::load_file`]), the host keeps a small marker file
//! naming it in the folder the app gives ([`start_launch`]); the marker goes once the load returns,
//! whether it worked or failed with an error. A launch that stops in the middle of a load (a crash)
//! leaves the marker behind, and the next launch finds it: it turns Safe Mode on, so that no
//! plug-in loads or runs in this session, and remembers which plug-in was loading ([`crashed`]).
//! The marker is removed then, so the launch after that starts normally again unless the user
//! keeps Safe Mode on with `--safe-mode`.
//!
//! While Safe Mode is on, [`crate::Plugin::load`] and every run fail with [`crate::Error::SafeMode`]
//! and live-effect plug-ins leave their objects as drawn. [`set`] turns it off for the session
//! (Object › Plug-ins › Turn Plug-ins On).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The marker's file name.
pub const MARKER: &str = "loading-plugin.txt";
/// Longest marker read, in bytes.
const MAX_MARKER_BYTES: u64 = 4096;

static ON: AtomicBool = AtomicBool::new(false);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static CRASHED: Mutex<Option<String>> = Mutex::new(None);

/// Is Safe Mode on?
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Turns Safe Mode on or off for this session.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The plug-in that was loading when the previous launch stopped, if that is why Safe Mode is on.
pub fn crashed() -> Option<String> {
    CRASHED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// At launch: keep markers in `dir`, and turn Safe Mode on when `forced` (`--safe-mode`) or when
/// the previous launch left a marker (it stopped while a plug-in was loading). Returns the
/// plug-in that was loading then.
pub fn start_launch(dir: &Path, forced: bool) -> Option<String> {
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.to_path_buf());
    let marker = dir.join(MARKER);
    let left = read_marker(&marker);
    if left.is_some() {
        let _ = std::fs::remove_file(&marker);
    }
    *CRASHED.lock().unwrap_or_else(|e| e.into_inner()) = left.clone();
    set(forced || left.is_some());
    left
}

fn read_marker(p: &Path) -> Option<String> {
    let meta = std::fs::metadata(p).ok()?;
    if !meta.is_file() {
        return None;
    }
    if meta.len() > MAX_MARKER_BYTES {
        return Some("an unknown plug-in".into());
    }
    let text = std::fs::read_to_string(p).ok()?;
    let name: String = text.trim().chars().filter(|c| !c.is_control()).take(256).collect();
    Some(if name.is_empty() { "an unknown plug-in".into() } else { name })
}

/// Runs `load` with the marker naming `item` in place, so a crash inside it is remembered.
pub fn while_loading<T>(item: &str, load: impl FnOnce() -> T) -> T {
    let dir = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let marker = dir.as_ref().map(|d| d.join(MARKER));
    if let Some(m) = &marker {
        if let Some(d) = m.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(m, item.chars().take(256).collect::<String>());
    }
    let out = load();
    if let Some(m) = &marker {
        let _ = std::fs::remove_file(m);
    }
    out
}
