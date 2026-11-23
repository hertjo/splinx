//! The host calls of plug-in API level 2: what a module may import from module `splinx`, each
//! behind a permission ([`IMPORTS`]).
//!
//! - `progress`: `sx_progress(permille)` reports how far a run has got (0 to 1000),
//!   `sx_cancelled() -> 0|1` tells it the user asked it to stop, `sx_log(ptr, len)` writes a log
//!   line (UTF-8).
//! - `settings`: `sx_settings_get(key_ptr, key_len, out_ptr, out_cap) -> len` and
//!   `sx_settings_set(key_ptr, key_len, value_ptr, value_len) -> 0` (a `value_len` of -1 deletes);
//! - `cache`: `sx_cache_get` and `sx_cache_set`, the same for its cache ([`crate::storage`]).
//!
//! A `get` returns the value's length and copies it when it fits in `out_cap` bytes (call again
//! with a larger buffer otherwise); -1 means no such key. Every error is a negative number: -2 a
//! bad key or a block outside memory, -3 a limit reached. Nothing a module passes can panic the
//! host.
//!
//! Enforcement: [`check_declared`] refuses, when a module loads, an import the host doesn't offer
//! and one whose permission the manifest doesn't list; the linker of each run ([`linker`]) defines
//! only the imports whose permission was granted, and [`check_granted`] names the missing grant
//! before anything runs. A plug-in can't reach a host call it was not granted.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use wasmi::{Caller, Engine, Extern, Linker, Module, StoreLimits};

use crate::permissions::Permission;
use crate::storage::{self, Area};
use crate::{Error, Result};

/// The module plug-ins import host calls from.
pub const MODULE: &str = "splinx";
/// Most log lines one run keeps.
pub const MAX_LOG_LINES: usize = 1000;
/// Longest log line kept, in characters.
pub const MAX_LOG_LINE: usize = 1000;
/// Most settings or cache calls one run may make.
pub const MAX_STORAGE_CALLS: u32 = 100_000;

/// One host call: its name and the permission it needs.
pub struct Import {
    pub name: &'static str,
    pub permission: Permission,
}

/// Every host call this host offers.
pub const IMPORTS: [Import; 7] = [
    Import { name: "sx_progress", permission: Permission::Progress },
    Import { name: "sx_cancelled", permission: Permission::Progress },
    Import { name: "sx_log", permission: Permission::Progress },
    Import { name: "sx_settings_get", permission: Permission::Settings },
    Import { name: "sx_settings_set", permission: Permission::Settings },
    Import { name: "sx_cache_get", permission: Permission::Cache },
    Import { name: "sx_cache_set", permission: Permission::Cache },
];

/// What the app sees of a run, and how it stops it: progress, Cancel and the log.
#[derive(Debug)]
pub struct RunControl {
    cancel: AtomicBool,
    /// Progress in thousandths; `u32::MAX` while none was reported.
    progress: AtomicU32,
    log: Mutex<Vec<String>>,
}

impl Default for RunControl {
    fn default() -> Self {
        Self { cancel: AtomicBool::new(false), progress: AtomicU32::new(u32::MAX), log: Mutex::new(vec![]) }
    }
}

impl RunControl {
    /// Asks the run to stop: `sx_cancelled` returns 1 from now on, and the host stops the run at
    /// its next budget slice ([`Error::Cancelled`]).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    /// The last progress reported, 0 to 1.
    pub fn progress(&self) -> Option<f64> {
        let v = self.progress.load(Ordering::Relaxed);
        (v != u32::MAX).then(|| f64::from(v) / 1000.0)
    }
    /// The log lines written so far.
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// What a store carries: its memory limits and, for a run, the plug-in and its control.
pub(crate) struct Host {
    pub limits: StoreLimits,
    pub id: String,
    pub control: Option<Arc<RunControl>>,
    pub storage_calls: u32,
}

impl Host {
    pub fn new(limits: StoreLimits, id: &str, control: Option<Arc<RunControl>>) -> Self {
        Self { limits, id: id.to_string(), control, storage_calls: 0 }
    }
}

/// The permission import `name` of module `module` needs, if the host offers it.
fn offered(module: &str, name: &str) -> Option<Permission> {
    (module == MODULE).then(|| IMPORTS.iter().find(|i| i.name == name).map(|i| i.permission)).flatten()
}

/// At load: every import must be a host call, and before the manifest is read that is all that
/// can be checked.
pub(crate) fn check_offered(module: &Module) -> Result<()> {
    for imp in module.imports() {
        if offered(imp.module(), imp.name()).is_none() {
            return Err(Error::Abi(format!(
                "the module imports `{}.{}`, which the host doesn't offer: plug-ins get only the `{MODULE}` host calls (no WASI, files or network)",
                imp.module(),
                imp.name()
            )));
        }
    }
    Ok(())
}

/// The host-call permissions `module` needs, in import order without repeats.
pub(crate) fn needed(module: &Module) -> Vec<(String, Permission)> {
    let mut out: Vec<(String, Permission)> = vec![];
    for imp in module.imports() {
        if let Some(p) = offered(imp.module(), imp.name())
            && !out.iter().any(|(_, q)| *q == p)
        {
            out.push((imp.name().to_string(), p));
        }
    }
    out
}

/// After the manifest is read: each import's permission must be one the manifest asks for.
pub(crate) fn check_declared(module: &Module, requested: &[Permission]) -> Result<()> {
    match needed(module).into_iter().find(|(_, p)| !requested.contains(p)) {
        Some((name, p)) => {
            Err(Error::Manifest(format!("the module imports `{name}`, which needs permission `{}`: list it in `permissions`", p.name())))
        }
        None => Ok(()),
    }
}

/// Before a run: each import's permission must have been granted.
pub(crate) fn check_granted(module: &Module, id: &str, granted: &[Permission]) -> Result<()> {
    match needed(module).into_iter().find(|(_, p)| !granted.contains(p)) {
        Some((name, p)) => Err(Error::Permission(format!("`{id}` was not granted `{}`, which its import `{name}` needs", p.name()))),
        None => Ok(()),
    }
}

/// The module's memory, from inside a host call.
fn memory(caller: &Caller<'_, Host>) -> Option<wasmi::Memory> {
    caller.get_export("memory").and_then(Extern::into_memory)
}

/// `len` bytes at `ptr` of the module's memory, copied out.
fn read(caller: &Caller<'_, Host>, ptr: i32, len: i32) -> Option<Vec<u8>> {
    let (ptr, len) = (usize::try_from(ptr).ok()?, usize::try_from(len).ok()?);
    let mem = memory(caller)?;
    mem.data(caller).get(ptr..ptr.checked_add(len)?).map(<[u8]>::to_vec)
}

/// `get` for `area`: see the module docs.
fn storage_get(caller: &mut Caller<'_, Host>, area: Area, kp: i32, kl: i32, op: i32, oc: i32) -> i32 {
    if !count(caller) {
        return -3;
    }
    let Some(key) = read(caller, kp, kl).and_then(|k| String::from_utf8(k).ok()) else { return -2 };
    let id = caller.data().id.clone();
    let Some(value) = storage::get(&id, area, &key) else { return -1 };
    let bytes = value.as_bytes();
    let Ok(len) = i32::try_from(bytes.len()) else { return -3 };
    if len <= oc {
        let (Ok(op), Some(mem)) = (usize::try_from(op), memory(caller)) else { return -2 };
        let Some(dst) = op.checked_add(bytes.len()).and_then(|end| mem.data_mut(&mut *caller).get_mut(op..end)) else { return -2 };
        dst.copy_from_slice(bytes);
    }
    len
}

/// `set` for `area`: see the module docs.
fn storage_set(caller: &mut Caller<'_, Host>, area: Area, kp: i32, kl: i32, vp: i32, vl: i32) -> i32 {
    if !count(caller) {
        return -3;
    }
    let Some(key) = read(caller, kp, kl).and_then(|k| String::from_utf8(k).ok()) else { return -2 };
    let value = match vl {
        -1 => None,
        _ => match read(caller, vp, vl).map(String::from_utf8) {
            Some(Ok(v)) => Some(v),
            _ => return -2,
        },
    };
    let id = caller.data().id.clone();
    match storage::set(&id, area, &key, value.as_deref()) {
        Ok(()) => 0,
        Err(Error::Params(_)) => -2,
        Err(_) => -3,
    }
}

fn count(caller: &mut Caller<'_, Host>) -> bool {
    let h = caller.data_mut();
    h.storage_calls += 1;
    h.storage_calls <= MAX_STORAGE_CALLS
}

/// A linker for a run: the host calls whose permission is in `granted`, and nothing else. With
/// `stubs` (loading a module, before its grant is known) every host call is defined but does
/// nothing, so the module can start and report its manifest.
pub(crate) fn linker(engine: &Engine, granted: &[Permission], stubs: bool) -> Linker<Host> {
    let mut l = Linker::<Host>::new(engine);
    let has = |p: Permission| stubs || granted.contains(&p);
    // Definitions can't clash (each name is defined once), so the results carry no error.
    if has(Permission::Progress) {
        let _ = l.func_wrap(MODULE, "sx_progress", move |caller: Caller<'_, Host>, permille: i32| {
            if let (false, Some(c)) = (stubs, &caller.data().control) {
                c.progress.store(permille.clamp(0, 1000) as u32, Ordering::Relaxed);
            }
        });
        let _ = l.func_wrap(MODULE, "sx_cancelled", move |caller: Caller<'_, Host>| -> i32 {
            i32::from(!stubs && caller.data().control.as_ref().is_some_and(|c| c.cancelled()))
        });
        let _ = l.func_wrap(MODULE, "sx_log", move |caller: Caller<'_, Host>, ptr: i32, len: i32| {
            if stubs {
                return;
            }
            let Some(c) = caller.data().control.clone() else { return };
            let line = match read(&caller, ptr, len.min(4 * MAX_LOG_LINE as i32)) {
                Some(b) => String::from_utf8_lossy(&b).chars().map(|ch| if ch.is_control() { ' ' } else { ch }).take(MAX_LOG_LINE).collect(),
                None => "(log text outside memory)".to_string(),
            };
            let mut log = c.log.lock().unwrap_or_else(|e| e.into_inner());
            if log.len() < MAX_LOG_LINES {
                log.push(line);
            }
        });
    }
    for (area, perm, get, set) in [
        (Area::Settings, Permission::Settings, "sx_settings_get", "sx_settings_set"),
        (Area::Cache, Permission::Cache, "sx_cache_get", "sx_cache_set"),
    ] {
        if !has(perm) {
            continue;
        }
        let _ = l.func_wrap(MODULE, get, move |mut caller: Caller<'_, Host>, kp: i32, kl: i32, op: i32, oc: i32| -> i32 {
            if stubs { -1 } else { storage_get(&mut caller, area, kp, kl, op, oc) }
        });
        let _ = l.func_wrap(MODULE, set, move |mut caller: Caller<'_, Host>, kp: i32, kl: i32, vp: i32, vl: i32| -> i32 {
            if stubs { -3 } else { storage_set(&mut caller, area, kp, kl, vp, vl) }
        });
    }
    l
}
