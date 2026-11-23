//! `plugin.*` commands: sandboxed WebAssembly plug-ins (`splinx-plugins`).
//!
//! Plug-ins are installed per process (`plugin.install`, or every `*.wasm` in the Additional
//! Plug-ins Folder preference) and listed with `plugin.list` / `plugin.info`. Object filters run
//! with `plugin.run` on the selected paths and compound paths (one undo step, transactional: a
//! plug-in that fails leaves the document untouched); live-effect plug-ins are applied like any
//! effect (`effect.apply {effect: "plugin.<id>"}`) and drawn by `splinx-effects`; importers read
//! the files of their extensions (`document.open`, `plugin.import`).
//!
//! Permissions (API level 2): a plug-in gets only what it was granted (`plugin.install {grant}`,
//! `plugin.grant`). Without `doc.read` a filter is handed no objects, and without `doc.write` its
//! output may not change the document; the host calls (progress, settings, cache) are refused by
//! the plug-in host itself. In Safe Mode (`plugin.safeMode`) nothing loads or runs.

use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use splinx_plugins::objects::OutObject;
use splinx_plugins::{Kind, Permission, Plugin, RunControl, RunOptions, effect, import, objects, permissions, registry, safe_mode, storage};

use super::*;

/// What a plug-in error looks like to the user.
fn err(e: splinx_plugins::Error) -> EngineError {
    EngineError::Other(e.to_string())
}

/// JSON description of an installed plug-in.
pub fn describe(p: &Plugin) -> Value {
    let m = p.manifest();
    let names = |v: Vec<Permission>| v.into_iter().map(Permission::name).collect::<Vec<_>>();
    let mut v = json!({
        "id": m.id, "name": m.name, "version": m.version, "kind": m.kind.name(), "author": m.author, "description": m.description,
        "params": m.params_doc(), "paramsSchema": serde_json::to_value(m).ok().and_then(|v| v.get("params").cloned()),
        "size": p.size(), "source": p.source(),
        "api": m.api, "permissions": names(m.requested()), "granted": names(p.granted()), "hostCalls": names(p.imports()),
    });
    if m.kind == Kind::Effect {
        v["effect"] = json!(effect::effect_id(&m.id));
    }
    if !m.commands.is_empty() {
        v["commands"] = json!(m.commands.iter().map(|c| json!({"id": c.id, "name": c.name})).collect::<Vec<_>>());
    }
    if m.kind == Kind::Importer {
        v["extensions"] = json!(m.extensions);
    }
    v
}

/// The run in progress (`plugin.cancel` stops it), and the log of the last run of each plug-in.
static CURRENT: Mutex<Option<Arc<RunControl>>> = Mutex::new(None);
static LOGS: Mutex<Vec<(String, Vec<String>)>> = Mutex::new(Vec::new());

/// Runs `f` watched by a fresh [`RunControl`] that `plugin.cancel` can reach; keeps its log.
fn watched<T>(id: &str, f: impl FnOnce(&RunOptions) -> splinx_plugins::Result<T>) -> (splinx_plugins::Result<T>, Arc<RunControl>) {
    let control = Arc::new(RunControl::default());
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(control.clone());
    let r = f(&RunOptions { control: Some(control.clone()), limits: None });
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let mut logs = LOGS.lock().unwrap_or_else(|e| e.into_inner());
    logs.retain(|(k, _)| k != id);
    logs.push((id.to_string(), control.log()));
    if logs.len() > 64 {
        logs.remove(0);
    }
    (r, control)
}

/// The grant `p["grant"]` names, if given.
fn grant_param(cmd: &str, p: &Value) -> Result<Option<Vec<Permission>>> {
    match p.get("grant").filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => {
            let names: Vec<String> = v
                .as_array()
                .ok_or_else(|| bad(cmd, "`grant` must be a list of permission names"))?
                .iter()
                .map(|n| n.as_str().map(str::to_string).ok_or_else(|| bad(cmd, "`grant` must be a list of permission names")))
                .collect::<Result<_>>()?;
            permissions::parse_list(&names).map(Some).map_err(|e| bad(cmd, e.to_string()))
        }
    }
}

/// Is `o` an output object that changes nothing: an input object listed with no new values?
fn unchanged(o: &OutObject) -> bool {
    o.id.is_some() && *o == OutObject { id: o.id, ..Default::default() }
}

/// The plug-in's own parameters from command params: `params` if given, else the top-level keys
/// minus the ones the command itself uses.
fn plugin_params(p: &Value) -> Value {
    if let Some(v) = p.get("params") {
        return v.clone();
    }
    match p {
        Value::Object(m) => {
            Value::Object(m.iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "ids")).map(|(k, v)| (k.clone(), v.clone())).collect())
        }
        _ => Value::Object(Map::new()),
    }
}

fn plugin_by_id(cmd: &str, p: &Value) -> Result<Arc<Plugin>> {
    let id = str_param(p, "id").ok_or_else(|| bad(cmd, "missing `id` (see plugin.list)"))?;
    registry::get(id).ok_or_else(|| err(splinx_plugins::Error::NotFound(id.into())))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.run";
    let plugin = plugin_by_id(C, p)?;
    let m = plugin.manifest();
    match m.kind {
        Kind::Filter => {}
        Kind::Effect => {
            return Err(bad(C, format!("`{}` is a live effect: apply it with effect.apply {{\"effect\": \"{}\"}}", m.id, effect::effect_id(&m.id))));
        }
        Kind::Importer => return Err(bad(C, format!("`{}` is an importer: open a file with it (plugin.import)", m.id))),
    }
    let command = match str_param(p, "command") {
        Some(c) if m.commands.iter().any(|k| k.id == c) => Some(c),
        Some(c) => return Err(bad(C, format!("`{}` has no command `{c}`", m.id))),
        None => None,
    };
    // Bad parameters fail before anything runs.
    let mut params = Value::Object(m.resolve_params(&plugin_params(p)).map_err(|e| bad(C, e.to_string()))?);
    let st = s.doc()?;
    let selected = ids_param(p, "ids").unwrap_or_else(|| st.selection.objects.clone());
    // Without `doc.read` the plug-in is handed no objects.
    let inputs = if plugin.has(Permission::DocRead) { objects::filter_targets(&st.doc, &selected) } else { vec![] };
    let parent = st.insertion_parent();
    let bounds = st.doc.bounds_of(&inputs, false);
    let board = bounds.and_then(|b| st.doc.artboard_at(b.center())).and_then(|i| st.doc.artboards.get(i)).or(st.doc.artboards.first());
    let rect = |r: splinx_geom::Rect| json!([r.x0, r.y0, r.x1, r.y1]);
    params["_context"] = json!({"mode": "filter", "bounds": bounds.map(rect), "artboard": board.map(|a| rect(a.rect)), "command": command});
    let input = objects::encode_input(&st.doc, &inputs);
    let params = serde_json::to_vec(&params).map_err(|e| bad(C, e.to_string()))?;
    let (out, control) = watched(&m.id, |o| registry::run(&plugin, &input, &params, o));
    let out = objects::decode(&out.map_err(err)?).map_err(err)?;
    let log = control.log();
    // Without `doc.write` the output may only hand every object back unchanged.
    if !plugin.has(Permission::DocWrite) {
        let same = out.len() == inputs.len() && out.iter().all(unchanged);
        if !same {
            return Err(err(splinx_plugins::Error::Permission(format!("`{}` was not granted `doc.write`: it can't change the document", m.id))));
        }
        return Ok(json!({"plugin": m.id, "ids": inputs.iter().map(|i| i.0).collect::<Vec<_>>(), "log": log}));
    }
    let label = command.and_then(|c| m.commands.iter().find(|k| k.id == c)).map_or(m.name.as_str(), |k| k.name.as_str());
    let ids = s.edit(label.trim_end_matches('…'), |d, sel| {
        let ids = objects::apply_output(d, &inputs, out, parent).map_err(err)?;
        sel.set(ids.iter().copied());
        Ok(ids)
    })?;
    Ok(json!({"plugin": m.id, "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>(), "log": log}))
}

/// Largest base64 payload `plugin.install` accepts (the module limit, encoded).
const MAX_DATA_CHARS: usize = (32 << 20) / 3 * 4 + 4;

/// The `.wasm` extension plug-in files have (File › Open installs them).
pub const EXTS: &[&str] = &["wasm"];

fn install(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.install";
    let plugin = match (str_param(p, "path").filter(|s| !s.is_empty()), str_param(p, "dataBase64")) {
        (_, Some(data)) => {
            if data.len() > MAX_DATA_CHARS {
                return Err(bad(C, "`dataBase64` is larger than the module limit"));
            }
            let bytes = splinx_format::base64_decode(data).ok_or_else(|| bad(C, "`dataBase64` is not valid base64"))?;
            let plugin = Plugin::load(&bytes, splinx_plugins::Limits::default()).map_err(err)?;
            match str_param(p, "name") {
                Some(name) => plugin.with_source(name),
                None => plugin,
            }
        }
        (Some(path), None) => load_path(path)?,
        (None, None) => return Err(bad(C, "give `path` (a .wasm file) or `dataBase64` (the module)")),
    };
    if !p.get("replace").and_then(Value::as_bool).unwrap_or(true) && registry::get(plugin.id()).is_some() {
        return Err(bad(C, format!("a plug-in with id {:?} is already installed", plugin.id())));
    }
    let installed = match grant_param(C, p)? {
        Some(g) => registry::install_granted(plugin, &g),
        None => registry::install(plugin),
    };
    Ok(describe(&*installed.map_err(err)?))
}

/// A module named by `path` or `dataBase64`, loaded but not installed.
fn module_param(cmd: &str, p: &Value) -> Result<Plugin> {
    if safe_mode::on() {
        return Err(err(splinx_plugins::Error::SafeMode));
    }
    match (str_param(p, "path").filter(|s| !s.is_empty()), str_param(p, "dataBase64")) {
        (_, Some(data)) => {
            if data.len() > MAX_DATA_CHARS {
                return Err(bad(cmd, "`dataBase64` is larger than the module limit"));
            }
            let bytes = splinx_format::base64_decode(data).ok_or_else(|| bad(cmd, "`dataBase64` is not valid base64"))?;
            Plugin::load(&bytes, splinx_plugins::Limits::default()).map_err(err)
        }
        (Some(path), None) => load_path(path),
        (None, None) => Err(bad(cmd, "give `path` (a .wasm file) or `dataBase64` (the module)")),
    }
}

fn inspect(_: &mut Session, p: &Value) -> Result<Value> {
    let plugin = module_param("plugin.inspect", p)?;
    let m = plugin.manifest();
    let mut v = describe(&plugin);
    v["asks"] = json!(
        m.requested()
            .into_iter()
            .map(|q| json!({"permission": q.name(), "description": q.describe(), "required": Permission::required(m.kind).contains(&q)}))
            .collect::<Vec<_>>()
    );
    v["installed"] = json!(registry::get(&m.id).is_some());
    Ok(v)
}

fn grant(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.grant";
    let id = str_param(p, "id").ok_or_else(|| bad(C, "missing `id`"))?;
    let g = grant_param(C, p)?.ok_or_else(|| bad(C, "missing `grant` (a list of permission names; [] takes everything back)"))?;
    Ok(describe(&*registry::set_grant(id, &g).map_err(err)?))
}

fn cancel(_: &mut Session, _: &Value) -> Result<Value> {
    let current = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(c) = &current {
        c.cancel();
    }
    Ok(json!({"cancelled": current.is_some()}))
}

fn log(_: &mut Session, p: &Value) -> Result<Value> {
    let id = str_param(p, "id").ok_or_else(|| bad("plugin.log", "missing `id`"))?;
    let logs = LOGS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(json!({"id": id, "log": logs.iter().find(|(k, _)| k == id).map(|(_, l)| l.clone()).unwrap_or_default()}))
}

fn data(_: &mut Session, p: &Value) -> Result<Value> {
    let plugin = plugin_by_id("plugin.data", p)?;
    let id = plugin.id();
    Ok(
        json!({"id": id, "settings": storage::list(id, storage::Area::Settings), "cache": storage::list(id, storage::Area::Cache).keys().collect::<Vec<_>>()}),
    )
}

fn clear_data(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.clearData";
    let plugin = plugin_by_id(C, p)?;
    let what = str_param(p, "what").unwrap_or("cache");
    let areas: &[storage::Area] = match what {
        "cache" => &[storage::Area::Cache],
        "settings" => &[storage::Area::Settings],
        "all" => &[storage::Area::Settings, storage::Area::Cache],
        w => return Err(bad(C, format!("what `{w}`: cache, settings or all"))),
    };
    let cleared: usize = areas.iter().map(|a| storage::clear(plugin.id(), *a)).sum();
    Ok(json!({"id": plugin.id(), "cleared": cleared}))
}

fn safe_mode_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(on) = p.get("on").and_then(Value::as_bool) {
        safe_mode::set(on);
        if !on {
            // Load the plug-ins folder now that plug-ins may run.
            *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
            sync_prefs(s);
        }
    }
    Ok(json!({"on": safe_mode::on(), "crashed": safe_mode::crashed()}))
}

/// The app's launch: plug-in data (settings, cache, grants) lives in `dir`, and Safe Mode is on
/// when `forced` (`--safe-mode`) or when the previous launch stopped while a plug-in was loading.
/// Returns that plug-in. Call it before the preferences load the plug-ins folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_launch(dir: &std::path::Path, forced: bool) -> Option<String> {
    storage::set_root(Some(dir.to_path_buf()));
    safe_mode::start_launch(dir, forced)
}

/// `--safe-mode` without a folder for plug-in data (runs without preferences).
pub fn force_safe_mode(on: bool) {
    if on {
        safe_mode::set(true);
    }
}

/// The importer `p["importer"]` names, else the one for `name`'s extension.
pub(crate) fn importer_for(name: &str, p: &Value) -> Option<Arc<Plugin>> {
    match str_param(p, "importer") {
        Some(id) => registry::get(id.strip_prefix("plugin.").unwrap_or(id)).filter(|q| q.manifest().kind == Kind::Importer),
        None => name.rsplit_once('.').and_then(|(_, e)| import::for_extension(e)),
    }
}

/// Opens file `name` (`bytes`) with importer `plugin` as a new document → document.open's result.
pub(crate) fn import_document(s: &mut Session, plugin: &Plugin, name: &str, bytes: &[u8]) -> Result<Value> {
    let (r, _) = watched(plugin.id(), |o| import::run(plugin, name, bytes, o));
    let imported = r.map_err(err)?;
    let mut doc = splinx_doc::Document::new(612.0, 792.0);
    let layer = doc.layers[0].id;
    let ids = objects::apply_output(&mut doc, &[], imported.objects, Some(layer)).map_err(err)?;
    let (w, h) = imported.size.or_else(|| doc.bounds_of(&ids, false).map(|b| (b.x1.max(1.0), b.y1.max(1.0)))).unwrap_or((612.0, 792.0));
    if let Some(a) = doc.artboards.first_mut() {
        a.rect = splinx_geom::Rect::new(0.0, 0.0, w, h);
    }
    let base = std::path::Path::new(name).file_stem().map_or_else(|| name.to_string(), |f| f.to_string_lossy().to_string());
    doc.title = base;
    let index = s.add_document(doc, None);
    let uid = s.documents()[index].uid;
    let title = s.documents()[index].title();
    Ok(json!({"index": index, "doc": uid, "title": title, "format": format!("plugin.{}", plugin.id()), "objects": ids.len(), "warnings": []}))
}

fn import_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.import";
    let src = super::fileio::load::source(p, C)?;
    let plugin = match str_param(p, "id") {
        Some(id) => registry::get(id).ok_or_else(|| err(splinx_plugins::Error::NotFound(id.into())))?,
        None => importer_for(src.name, p).ok_or_else(|| bad(C, "no importer plug-in reads this file (pass `id`, see plugin.list)"))?,
    };
    let name = src.name.to_string();
    import_document(s, &plugin, &name, &src.bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_path(path: &str) -> Result<Plugin> {
    registry::load_file(std::path::Path::new(path), splinx_plugins::Limits::default()).map_err(err)
}

#[cfg(target_arch = "wasm32")]
fn load_path(_: &str) -> Result<Plugin> {
    Err(EngineError::Other("installing from a path is not available on the web; pass the module as `dataBase64`".into()))
}

/// The plug-in folder last loaded from the preferences, and what happened.
static FOLDER: Mutex<Option<(String, Value)>> = Mutex::new(None);

/// Loads the Additional Plug-ins Folder preference (`*.wasm`) when it is set and has changed since
/// the last load. Runs whenever preferences are applied (startup, `prefs.set`). Native only.
pub(crate) fn sync_prefs(s: &Session) {
    let folder = s.prefs.plugins_folder.trim();
    if folder.is_empty() {
        return;
    }
    let mut last = FOLDER.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_some_and(|(f, _)| f == folder) {
        return;
    }
    *last = Some((folder.to_string(), load_folder(folder)));
}

#[cfg(not(target_arch = "wasm32"))]
fn load_folder(folder: &str) -> Value {
    match registry::load_folder(std::path::Path::new(folder)) {
        Ok(r) => {
            json!({"folder": folder, "loaded": r.loaded, "failed": r.failed.iter().map(|(f, e)| json!({"file": f, "error": e})).collect::<Vec<_>>()})
        }
        Err(e) => json!({"folder": folder, "error": e.to_string()}),
    }
}

#[cfg(target_arch = "wasm32")]
fn load_folder(folder: &str) -> Value {
    json!({"folder": folder, "error": "plug-in folders are not available on the web"})
}

fn reload(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "plugin.reload";
    let folder = match p.get("path") {
        Some(v) => v.as_str().map(str::trim).filter(|f| !f.is_empty()).ok_or_else(|| bad(C, "`path` must be a folder"))?.to_string(),
        None => s.prefs.plugins_folder.trim().to_string(),
    };
    if folder.is_empty() {
        return Err(bad(C, "no folder: pass `path` or set Preferences › Performance & Storage › Additional Plug-ins Folder"));
    }
    let report = load_folder(&folder);
    if let Some(e) = report.get("error").and_then(Value::as_str) {
        return Err(EngineError::Other(e.to_string()));
    }
    *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = Some((folder, report.clone()));
    Ok(report)
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let folder = FOLDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, r)| r.clone());
    Ok(json!({"plugins": registry::list().iter().map(|p| describe(p)).collect::<Vec<_>>(), "folder": folder, "safeMode": safe_mode::on()}))
}

fn info(_: &mut Session, p: &Value) -> Result<Value> {
    let plugin = plugin_by_id("plugin.info", p)?;
    let mut v = describe(&plugin);
    v["manifest"] = serde_json::to_value(plugin.manifest()).unwrap_or(Value::Null);
    v["defaults"] = Value::Object(plugin.manifest().defaults());
    v["lastError"] = json!(effect::last_error(plugin.id()));
    Ok(v)
}

fn remove(_: &mut Session, p: &Value) -> Result<Value> {
    let id = str_param(p, "id").ok_or_else(|| bad("plugin.remove", "missing `id`"))?;
    if registry::remove(id) { Ok(json!({"removed": id})) } else { Err(err(splinx_plugins::Error::NotFound(id.into()))) }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "plugin.list",
            "List Plug-ins",
            [],
            None,
            "{} → {plugins: [{id, name, version, kind: \"filter\"|\"effect\"|\"importer\", author, description, params (doc), paramsSchema, effect? (the effect id of a live effect: plugin.<id>), size, source, api: 1|2, permissions: [asked for], granted: [granted], hostCalls: [the permissions its host calls need], commands?: [{id, name}] (a filter's menu commands), extensions?: [an importer's]}], folder: the Additional Plug-ins Folder load report {folder, loaded, failed: [{file, error}]} | null, safeMode: bool}",
            always,
            list
        ),
        cmd!(
            query "plugin.info",
            "Plug-in Info",
            [],
            None,
            "{id} → plugin.list's entry plus {manifest, defaults, lastError (a live effect's last failure, null)}",
            always,
            info
        ),
        cmd!(
            "plugin.run",
            "Run Plug-in",
            [],
            None,
            "{id, command?: one of its menu commands (plugin.list), params?: {…} (the plug-in's parameters; or give them as top-level keys; missing ones take their defaults, see plugin.info), ids?: [..] (default: the selection)} run an object filter on the selected paths and compound paths (inside selected groups and layers too; hidden, locked, guide and clipping paths are left out): it may change, delete or add objects, as one undo step; the result is selected. With nothing selected it gets no objects (generators add theirs to the current layer). Without the doc.read permission it is handed no objects; without doc.write its output may not change the document. plugin.cancel stops it → {plugin, ids, log: [lines it wrote]}",
            has_doc,
            run
        ),
        cmd!(
            query "plugin.install",
            "Install Plug-in",
            [],
            None,
            "{path: a .wasm file (desktop) | dataBase64: the module (+ name?: shown as its source), replace?: bool (true: a plug-in with the same id is replaced), grant?: [permission names it asks for (plugin.inspect): doc.read, doc.write, import.read, progress, settings, cache] (default: the document permissions it asks for and no host calls)} validate and install a WebAssembly plug-in for this session, granted exactly that (refused in Safe Mode) → its plugin.list entry",
            always,
            install
        ),
        cmd!(
            query "plugin.inspect",
            "Inspect Plug-in",
            [],
            None,
            "{path | dataBase64} load a plug-in without installing it → its plugin.list entry plus {asks: [{permission, description, required}] (what the install prompt lists), installed: bool}",
            always,
            inspect
        ),
        cmd!(
            query "plugin.grant",
            "Plug-in Permissions",
            [],
            None,
            "{id, grant: [permission names]} grant an installed plug-in exactly these permissions (each one it asks for; [] takes all back but what its kind needs); kept for the next launch → its plugin.list entry",
            always,
            grant
        ),
        cmd!(query "plugin.cancel", "Cancel Plug-in", [], None, "{} stop the plug-in run in progress → {cancelled: bool}", always, cancel),
        cmd!(query "plugin.log", "Plug-in Log", [], None, "{id} the log lines its last run wrote (the progress permission) → {id, log}", always, log),
        cmd!(
            query "plugin.data",
            "Plug-in Data",
            [],
            None,
            "{id} the settings it keeps and its cache keys (the settings and cache permissions) → {id, settings: {key: value}, cache: [key]}",
            always,
            data
        ),
        cmd!(
            query "plugin.clearData",
            "Clear Plug-in Data",
            [],
            None,
            "{id, what?: \"cache\"|\"settings\"|\"all\" (cache)} clear a plug-in's cache or settings → {id, cleared: keys}",
            always,
            clear_data
        ),
        cmd!(
            query "plugin.safeMode",
            "Safe Mode",
            [],
            None,
            "{on?: bool} Safe Mode: no plug-in loads or runs. A launch after one that stopped while a plug-in was loading starts in it (crashed: that plug-in), as does `splinx --safe-mode`; on: false loads the plug-ins folder again → {on, crashed}",
            always,
            safe_mode_cmd
        ),
        cmd!(
            "plugin.import",
            "Import with Plug-in",
            [],
            None,
            "{path | name + dataBase64, id?: the importer (default: the one for the file's extension)} open a file with an importer plug-in as a new document (document.open does this for the extensions importers list) → {index, doc, title, format: plugin.<id>, objects}",
            always,
            import_cmd
        ),
        cmd!(query "plugin.remove", "Remove Plug-in", [], None, "{id} uninstall a plug-in (its live effects then leave the geometry as it is) → {removed}", always, remove),
        cmd!(
            query "plugin.reload",
            "Reload Plug-ins",
            ["Object", "Plug-ins"],
            None,
            "{path?: a folder (default: the Additional Plug-ins Folder preference)} install every *.wasm in it (desktop; a bad module is reported and skipped) → {folder, loaded: [id], failed: [{file, error}]}",
            always,
            reload
        ),
    ]
}
