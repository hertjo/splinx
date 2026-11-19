//! The process-wide set of installed plug-ins.
//!
//! Plug-ins are installed per process, not per document: live effects are drawn from every open
//! document (and from scratch sessions such as previews), and they must find the same plug-ins.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::{Error, Limits, Permission, Plugin, Result, RunOptions, safe_mode};

static PLUGINS: RwLock<BTreeMap<String, Arc<Plugin>>> = RwLock::new(BTreeMap::new());
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Installs `plugin` with the grant it has, replacing one with the same id. Refused in Safe Mode.
pub fn install(plugin: Plugin) -> Result<Arc<Plugin>> {
    if safe_mode::on() {
        return Err(Error::SafeMode);
    }
    Ok(install_unchecked(plugin))
}

/// Installs `plugin` granted exactly `grant` (see [`Plugin::grant`]), and remembers the grant.
pub fn install_granted(plugin: Plugin, grant: &[Permission]) -> Result<Arc<Plugin>> {
    plugin.grant(grant)?;
    let p = install(plugin)?;
    crate::storage::save_grant(p.id(), &p.granted());
    Ok(p)
}

/// Changes what installed plug-in `id` is granted.
pub fn set_grant(id: &str, grant: &[Permission]) -> Result<Arc<Plugin>> {
    let p = get(id).ok_or_else(|| Error::NotFound(id.into()))?;
    p.grant(grant)?;
    crate::storage::save_grant(id, &p.granted());
    REVISION.fetch_add(1, Ordering::Relaxed);
    Ok(p)
}

/// Runs installed `plugin` (not in Safe Mode).
pub fn run(plugin: &Plugin, input: &[u8], params: &[u8], opts: &RunOptions) -> Result<Vec<u8>> {
    if safe_mode::on() {
        return Err(Error::SafeMode);
    }
    plugin.run_with(input, params, opts)
}

fn install_unchecked(mut plugin: Plugin) -> Arc<Plugin> {
    plugin.set_serial(REVISION.fetch_add(1, Ordering::Relaxed) + 1);
    let p = Arc::new(plugin);
    PLUGINS.write().unwrap_or_else(|e| e.into_inner()).insert(p.id().to_string(), p.clone());
    p
}

/// Loads `bytes` with the default limits and installs the plug-in.
pub fn install_bytes(bytes: &[u8]) -> Result<Arc<Plugin>> {
    if safe_mode::on() {
        return Err(Error::SafeMode);
    }
    install(Plugin::load(bytes, Limits::default())?)
}

pub fn get(id: &str) -> Option<Arc<Plugin>> {
    PLUGINS.read().unwrap_or_else(|e| e.into_inner()).get(id).cloned()
}

/// Installed plug-ins, sorted by id.
pub fn list() -> Vec<Arc<Plugin>> {
    PLUGINS.read().unwrap_or_else(|e| e.into_inner()).values().cloned().collect()
}

/// Uninstalls `id`; false if it wasn't installed.
pub fn remove(id: &str) -> bool {
    let gone = PLUGINS.write().unwrap_or_else(|e| e.into_inner()).remove(id).is_some();
    if gone {
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
    gone
}

/// Changes whenever a plug-in is installed or removed (for caches such as menus).
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

/// `s` as a `&'static str`, for catalogues that hold static strings (effect and menu labels). Each
/// distinct string is stored once, so memory stays bounded by the plug-ins ever installed.
pub fn intern(s: &str) -> &'static str {
    static SET: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut set = SET.lock().unwrap_or_else(|e| e.into_inner());
    let set = set.get_or_insert_with(HashSet::new);
    if let Some(v) = set.get(s) {
        return v;
    }
    let v: &'static str = Box::leak(s.to_string().into_boxed_str());
    set.insert(v);
    v
}

/// Reads a `.wasm` file (refusing anything that isn't a regular file or exceeds the module limit)
/// and loads it.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_file(path: &std::path::Path, limits: Limits) -> Result<Plugin> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
    if !meta.is_file() {
        return Err(Error::Io(format!("{} is not a file", path.display())));
    }
    if meta.len() > limits.max_module_bytes as u64 {
        return Err(Error::Module(format!("{} is {} bytes (limit {})", path.display(), meta.len(), limits.max_module_bytes)));
    }
    if safe_mode::on() {
        return Err(Error::SafeMode);
    }
    let f = std::fs::File::open(path).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
    let mut bytes = Vec::new();
    f.take(limits.max_module_bytes as u64 + 1).read_to_end(&mut bytes).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
    // A crash inside the load leaves a marker, and the next launch starts in Safe Mode.
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
    Ok(safe_mode::while_loading(&name, || Plugin::load(&bytes, limits))?.with_source(path.display().to_string()))
}

/// What [`load_folder`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderReport {
    /// Ids of the plug-ins installed.
    pub loaded: Vec<String>,
    /// `(file, error)` for each `.wasm` that failed to load.
    pub failed: Vec<(String, String)>,
}

/// Installs every `*.wasm` directly in `dir` (not recursive), in file-name order. A bad module is
/// reported and skipped; the others still load.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_folder(dir: &std::path::Path) -> Result<FolderReport> {
    if safe_mode::on() {
        return Err(Error::SafeMode);
    }
    let rd = std::fs::read_dir(dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
    let mut files: Vec<std::path::PathBuf> =
        rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wasm"))).collect();
    files.sort();
    files.truncate(1000);
    let mut report = FolderReport::default();
    for f in files {
        match load_file(&f, Limits::default()) {
            Ok(p) => {
                // What the user granted it before; host calls stay off until they are granted.
                if let Some(g) = crate::storage::saved_grant(p.id()) {
                    let requested = p.manifest().requested();
                    let g: Vec<Permission> = g.into_iter().filter(|q| requested.contains(q)).collect();
                    let _ = p.grant(&g);
                }
                report.loaded.push(install_unchecked(p).id().to_string())
            }
            Err(e) => report.failed.push((f.display().to_string(), e.to_string())),
        }
    }
    Ok(report)
}
