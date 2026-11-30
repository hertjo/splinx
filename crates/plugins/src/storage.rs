//! A plug-in's own settings and cache (the `settings` and `cache` permissions).
//!
//! Each plug-in has two key-value areas of its own, which no other plug-in can reach: its
//! **settings**, kept between runs and sessions, and its **cache**, which the user can clear at
//! any time (`plugin.clearCache`). Keys are [`valid_key`]s, values UTF-8 text (plug-ins usually
//! store JSON), and both areas are capped ([`MAX_VALUE_BYTES`], [`MAX_SETTINGS_BYTES`],
//! [`MAX_CACHE_BYTES`]). The app sets a folder ([`set_root`]) where each plug-in's areas are saved
//! as `<root>/p-<id>/settings.json` and `cache.json`; without one (tests, the web build) they live
//! in memory for the session.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use crate::{Error, Result};

/// Largest value one key holds, in bytes.
pub const MAX_VALUE_BYTES: usize = 1 << 20;
/// Largest total of a plug-in's settings (keys and values), in bytes.
pub const MAX_SETTINGS_BYTES: usize = 256 << 10;
/// Largest total of a plug-in's cache, in bytes.
pub const MAX_CACHE_BYTES: usize = 16 << 20;

/// One of a plug-in's two areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Settings,
    Cache,
}

impl Area {
    #[cfg(not(target_arch = "wasm32"))]
    fn file(self) -> &'static str {
        match self {
            Area::Settings => "settings.json",
            Area::Cache => "cache.json",
        }
    }
    fn cap(self) -> usize {
        match self {
            Area::Settings => MAX_SETTINGS_BYTES,
            Area::Cache => MAX_CACHE_BYTES,
        }
    }
}

type Map = BTreeMap<String, String>;

static ROOT: RwLock<Option<PathBuf>> = RwLock::new(None);
static AREAS: Mutex<Option<HashMap<(String, Area), Map>>> = Mutex::new(None);

/// Where plug-in data is saved (`None`: in memory only). Areas already read stay as they are.
pub fn set_root(root: Option<PathBuf>) {
    *ROOT.write().unwrap_or_else(|e| e.into_inner()) = root;
}

/// `[A-Za-z0-9._-]{1,128}`.
pub fn valid_key(k: &str) -> bool {
    (1..=128).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

#[cfg(not(target_arch = "wasm32"))]
fn path(id: &str, area: Area) -> Option<PathBuf> {
    // `p-` keeps ids such as ".." from naming a folder outside the root.
    ROOT.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.join(format!("p-{id}")).join(area.file()))
}

fn size(m: &Map) -> usize {
    m.iter().map(|(k, v)| k.len() + v.len()).sum()
}

/// Runs `f` on the area, read from disk the first time.
fn with<T>(id: &str, area: Area, f: impl FnOnce(&mut Map) -> T) -> T {
    let mut all = AREAS.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_with(HashMap::new);
    let m = all.entry((id.to_string(), area)).or_insert_with(|| read(id, area));
    f(m)
}

#[cfg(not(target_arch = "wasm32"))]
fn read(id: &str, area: Area) -> Map {
    let Some(p) = path(id, area) else { return Map::new() };
    // A file larger than the area's cap, or one that isn't a map of strings, counts as empty.
    match std::fs::metadata(&p) {
        Ok(meta) if meta.len() <= (area.cap() * 2) as u64 => {}
        _ => return Map::new(),
    }
    std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Map>(&b).ok()).filter(|m| size(m) <= area.cap()).unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn read(_: &str, _: Area) -> Map {
    Map::new()
}

#[cfg(not(target_arch = "wasm32"))]
fn write(id: &str, area: Area, m: &Map) {
    let Some(p) = path(id, area) else { return };
    if m.is_empty() {
        let _ = std::fs::remove_file(&p);
        return;
    }
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec(m) {
        // Best effort: a failed write keeps the value for this session.
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn write(_: &str, _: Area, _: &Map) {}

/// The value of `key`.
pub fn get(id: &str, area: Area, key: &str) -> Option<String> {
    with(id, area, |m| m.get(key).cloned())
}

/// Sets `key` to `value` (`None` deletes it), refusing a bad key, a value that is too large or
/// one that would take the area over its cap.
pub fn set(id: &str, area: Area, key: &str, value: Option<&str>) -> Result<()> {
    if !valid_key(key) {
        return Err(Error::Params("a settings or cache key is 1-128 characters from A-Z a-z 0-9 . _ -".into()));
    }
    if value.is_some_and(|v| v.len() > MAX_VALUE_BYTES) {
        return Err(Error::Limit(format!("value size (limit {MAX_VALUE_BYTES} bytes)")));
    }
    with(id, area, |m| {
        let old = m.get(key).map_or(0, |v| key.len() + v.len());
        let new = value.map_or(0, |v| key.len() + v.len());
        if size(m) - old + new > area.cap() {
            return Err(Error::Limit(format!("{} size (limit {} bytes)", if area == Area::Settings { "settings" } else { "cache" }, area.cap())));
        }
        match value {
            Some(v) => m.insert(key.to_string(), v.to_string()),
            None => m.remove(key),
        };
        write(id, area, m);
        Ok(())
    })
}

/// Every key and value of the area.
pub fn list(id: &str, area: Area) -> Map {
    with(id, area, |m| m.clone())
}

/// Empties the area → how many keys it had.
pub fn clear(id: &str, area: Area) -> usize {
    with(id, area, |m| {
        let n = m.len();
        m.clear();
        write(id, area, m);
        n
    })
}

/// What the user granted each plug-in, kept with the plug-in data (`<root>/grants.json`) so a
/// plug-in loaded again from the plug-ins folder keeps its grant.
static GRANTS: Mutex<Option<BTreeMap<String, Vec<String>>>> = Mutex::new(None);

#[cfg(not(target_arch = "wasm32"))]
fn grants_path() -> Option<PathBuf> {
    ROOT.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.join("grants.json"))
}

fn with_grants<T>(f: impl FnOnce(&mut BTreeMap<String, Vec<String>>) -> T) -> T {
    let mut g = GRANTS.lock().unwrap_or_else(|e| e.into_inner());
    let g = g.get_or_insert_with(|| {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = grants_path()
            && std::fs::metadata(&p).is_ok_and(|m| m.len() <= 1 << 20)
            && let Some(m) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok())
        {
            return m;
        }
        BTreeMap::new()
    });
    f(g)
}

/// The grant saved for plug-in `id`.
pub fn saved_grant(id: &str) -> Option<Vec<crate::Permission>> {
    with_grants(|g| g.get(id).map(|names| names.iter().filter_map(|n| crate::Permission::parse(n)).collect()))
}

/// Saves the grant of plug-in `id`.
pub fn save_grant(id: &str, grant: &[crate::Permission]) {
    with_grants(|g| {
        g.insert(id.to_string(), grant.iter().map(|p| p.name().to_string()).collect());
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(p), Ok(bytes)) = (grants_path(), serde_json::to_vec_pretty(&*g)) {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, bytes);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_are_separate_capped_and_clearable() {
        let id = "test.storage.areas";
        set(id, Area::Settings, "unit", Some("mm")).unwrap();
        set(id, Area::Cache, "unit", Some("cached")).unwrap();
        assert_eq!(get(id, Area::Settings, "unit").as_deref(), Some("mm"));
        assert_eq!(get("test.storage.other", Area::Settings, "unit"), None, "another plug-in's area");
        assert!(set(id, Area::Settings, "../x", Some("1")).is_err());
        assert!(set(id, Area::Settings, "big", Some(&"x".repeat(MAX_SETTINGS_BYTES))).is_err());
        assert_eq!(clear(id, Area::Cache), 1);
        assert_eq!(get(id, Area::Cache, "unit"), None);
        assert_eq!(get(id, Area::Settings, "unit").as_deref(), Some("mm"), "clearing the cache leaves the settings");
        set(id, Area::Settings, "unit", None).unwrap();
        assert!(list(id, Area::Settings).is_empty());
    }
}
