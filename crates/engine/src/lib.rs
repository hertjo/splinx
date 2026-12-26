//! The Splinx engine façade.
//!
//! Every user-visible action is a command with a stable id (`object.group`, `select.same.fillColor`,
//! `shape.rectangle`…) and JSON parameters. The egui UI, the CLI, the control channel and the MCP
//! server all go through [`Session::execute`]. Tools (pointer gestures) are hosted here too and
//! reduce to commands, so every gesture is journaled and replayable.
#![forbid(unsafe_code)]

/// How an agent works in Splinx (static drawings with the tools; animations, sliders and data-driven
/// figures as Script panel scripts): the MCP server's instructions and the agent panel's system
/// prompt.
pub const AGENT_GUIDE: &str = include_str!("agent_guide.md");
pub mod agent_permissions;
#[cfg(not(target_arch = "wasm32"))]
pub mod agent_workspace;
pub mod cmd;
pub mod guard;
pub mod inspect;
pub mod lottie;
#[cfg(not(target_arch = "wasm32"))]
pub mod search_path;
#[cfg(not(target_arch = "wasm32"))]
pub mod storage;
pub mod target;
#[cfg(not(target_arch = "wasm32"))]
pub mod temp_sweep;
pub mod tex;
pub mod tikz;
pub mod tikz_examples;
pub mod tikz_export;
mod tooling;
pub mod units;

/// The Splinx support folder ([`agent_workspace::support_dir`]), where presets and templates of your own are kept.
/// The web build has no file system for them: none there, so callers fall back to the built-in ones.
pub fn support_dir() -> Option<std::path::PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    return agent_workspace::support_dir();
    #[cfg(target_arch = "wasm32")]
    None
}

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_color::{Color, GradientPaint, Paint};
use splinx_doc::{Document, NodeId, NodeKind, Selection};
use splinx_geom::Affine;
use splinx_tools::{PaintDefaults, Tool};

pub use cmd::EyedropperOptions;
pub use cmd::clipboard::Clipboard;
pub use cmd::distortcmds::perspective_click;
pub use cmd::rasterfx::{export_pdf, flatten_raster_effects};
pub use cmd::{CommandInfo, CommandSpec, command_specs, find_command};
pub use splinx_doc as doc;
pub use splinx_tools as tools;
pub use tooling::{UiRequest, ViewInfo};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no active document")]
    NoDocument,
    #[error("no such object {0}")]
    NoNode(NodeId),
    #[error("{0}")]
    Other(String),
    /// A bug: the command panicked. The document was rolled back to its state before the command.
    #[error("internal error in `{cmd}`: {msg} (the document was left as it was before; please report this bug)")]
    Internal { cmd: String, msg: String },
}

impl From<splinx_doc::DocError> for EngineError {
    fn from(e: splinx_doc::DocError) -> Self {
        EngineError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

/// Create commands that take an `appearance` param ([`Session::execute`]).
pub const STYLED_ON_CREATE: &[&str] = &[
    "shape.rectangle",
    "shape.ellipse",
    "shape.polygon",
    "shape.star",
    "shape.line",
    "shape.spiral",
    "shape.arc",
    "shape.rectangularGrid",
    "shape.polarGrid",
    "path.create",
    "text.create",
];

/// `appearance` is an object with known keys only (checked before the object is created).
fn check_style(style: &Value) -> Result<()> {
    let bad = |msg: String| EngineError::BadParams { cmd: "appearance".into(), msg };
    let Some(st) = style.as_object() else { return Err(bad("`appearance` must be an object".into())) };
    if let Some(k) = st.keys().find(|k| !STYLE_KEYS.contains(&k.as_str())) {
        return Err(bad(format!("unknown appearance key `{k}` (known: {})", STYLE_KEYS.join(", "))));
    }
    if let Some(fx) = st.get("effects") {
        let ok = fx.as_array().is_some_and(|a| {
            a.iter().all(|e| {
                e.get("effect").and_then(Value::as_str).is_some_and(|id| splinx_render::effects::effect_info(id).is_some())
                    && e.get("params").is_none_or(|p| p.is_object())
            })
        });
        if !ok {
            return Err(bad("`effects` must be a list of {effect: id (see effect.list), params?: {…}}".into()));
        }
    }
    Ok(())
}

/// The keys a create command's `appearance` takes.
pub const STYLE_KEYS: &[&str] = &[
    "fill",
    "stroke",
    "width",
    "cap",
    "join",
    "dash",
    "dashOffset",
    "miterLimit",
    "align",
    "startArrow",
    "endArrow",
    "profile",
    "opacity",
    "blend",
    "effects",
];

/// About how many bytes [`Session::journal`] keeps.
pub const JOURNAL_BUDGET: usize = 32 << 20;

/// About the bytes `v` takes in memory (its numbers, strings and the containers around them).
fn approx_bytes(v: &Value) -> usize {
    match v {
        Value::String(s) => 24 + s.len(),
        Value::Array(a) => 24 + a.iter().map(approx_bytes).sum::<usize>(),
        Value::Object(o) => 48 + o.iter().map(|(k, v)| 32 + k.len() + approx_bytes(v)).sum::<usize>(),
        _ => 16,
    }
}

/// One undo step.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Selection,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    pub undo: Vec<HistoryEntry>,
    pub redo: Vec<HistoryEntry>,
    /// Maximum undo depth (Illustrator has no hard limit; snapshots are cheap here).
    pub limit: usize,
}

/// An in-progress drag: the snapshot the previews are applied to.
#[derive(Clone, Debug)]
pub struct Interaction {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Selection,
    pub preview: Option<(String, Value)>,
    /// Per-document state restored on cancel (current layer, isolation, the highlighted Layers
    /// panel rows, Select › Reselect's command): a failed batch step must not leave a later
    /// command acting on what it changed, since the journal doesn't record the failed batch.
    pub active_layer: Option<NodeId>,
    pub isolation: Option<NodeId>,
    pub layer_rows: Vec<NodeId>,
    pub last_selection_cmd: Option<(String, Value)>,
    /// The perspective transform the previews make (`perspective.transform` params): Transform
    /// Again repeats it once the drag is committed.
    pub perspective_again: Option<Value>,
}

/// A transaction in one document ([`Session::begin_transaction`]): the document as the
/// transaction found it, which everything it changes becomes one undo step against.
#[derive(Clone, Debug)]
pub struct Transaction {
    /// The undo step's label when one command made all the edits (else the transaction's own).
    label: String,
    doc: Arc<Document>,
    selection: Selection,
    /// Restored with the document when the transaction is rolled back (as [`Interaction`]'s).
    active_layer: Option<NodeId>,
    isolation: Option<NodeId>,
    layer_rows: Vec<NodeId>,
    last_selection_cmd: Option<(String, Value)>,
    /// The top-level commands that edited the document, and the last one's number.
    commands: usize,
    last_command: u64,
    /// The document may hold text wrap objects: area type is re-wrapped after each edit (else
    /// once, when the transaction ends). `None` until the first edit looks.
    wrap: Option<bool>,
    /// Does the document have live fields (citations, footnotes, generated text, numbered lists)?
    /// Found once per transaction, as for text wrap; the commit looks again.
    fields: Option<bool>,
    /// Does the document hold Objects on Path groups / connectors? Found once per transaction (a walk of the whole
    /// document after every edit made large batches slow), set when an edit selects one; the commit looks again.
    on_path: Option<bool>,
    connectors: Option<bool>,
    /// Does it hold detail views ([`splinx_doc::three_link`])? Found and set as for connectors.
    linked: Option<bool>,
}

/// Per-document editing state.
#[derive(Clone, Debug)]
pub struct DocState {
    pub doc: Arc<Document>,
    pub selection: Selection,
    pub history: History,
    pub path: Option<String>,
    /// Increments on every change (also selection and view-only changes); UIs re-render when it
    /// moves. Not a dirty flag: see [`DocState::is_dirty`].
    pub revision: u64,
    /// The document as last saved (or opened). Structural sharing makes "unchanged" a pointer
    /// comparison, and undoing back to the saved state counts as clean.
    saved_doc: Arc<Document>,
    /// The layer new art goes into (the "current layer" in the Layers panel).
    pub active_layer: Option<NodeId>,
    /// The rows highlighted in the Layers panel (layers, sublayers, groups or objects, in the order
    /// they were clicked): what the panel's Duplicate, Delete, Merge, Options… and similar act on.
    /// Panel state, not art selection: not saved, not undoable (`layer.setCurrent`,
    /// `layer.highlight`).
    pub layer_rows: Vec<NodeId>,
    /// Isolation mode container.
    pub isolation: Option<NodeId>,
    pub interaction: Option<Interaction>,
    /// For Object → Transform → Transform Again (⌘D).
    pub last_transform: Option<(Affine, bool)>,
    /// Selection saved by Select → Reselect.
    pub last_selection_cmd: Option<(String, Value)>,
    /// Process-unique id of this open document (tab indices shift when tabs close).
    pub uid: u64,
    /// View Opacity Mask (Alt-click the mask thumbnail): the masked object whose mask the canvas
    /// shows alone, in greyscale, while that mask is edited (see [`DocState::shown_mask`]).
    pub mask_view: Option<NodeId>,
    /// View → Show Transparency Grid, per document (view state: not saved, not undoable).
    pub transparency_grid: bool,
    /// The format Save writes ([`cmd::fileio::SAVE_FORMATS`]): the one the document was opened
    /// from or last saved as.
    pub format: &'static str,
    /// That format's options as last saved (SVG options for SVG, the Save PDF settings for PDF;
    /// empty for native files): Save reuses them and `file.formatOptions` reads them back.
    pub save_options: serde_json::Map<String, Value>,
    /// Opened from an older native file (an older format version): the title says
    /// "[Converted]" and Save asks for a new name instead of overwriting it.
    pub converted: bool,
    /// The view saved into native files (`Document::last_view`); the UI keeps it current before a
    /// save and restores it when the document opens.
    pub view: Option<splinx_doc::SavedView>,
    /// Restored by Data Recovery: the title says "[Recovered]" and Save asks where to save it
    /// (suggesting `path`, the file it was copied from) instead of overwriting that file.
    pub recovered: bool,
    /// The document's Data Recovery copy, once one was written ([`cmd::recovery`]).
    pub recovery: Option<cmd::recovery::RecoveryCopy>,
    /// View → Show Print Tiling, per document (view state: not saved, not undoable).
    pub print_tiling: bool,
    /// Transform Again after a perspective move or scale (Perspective Selection tool): the
    /// `perspective.transform` params it repeats. `None` once an ordinary transform follows.
    pub last_perspective: Option<Value>,
    /// The transaction open in this document ([`Session::begin_transaction`]), once it edited
    /// (or a command of it ran here).
    pub(crate) txn: Option<Transaction>,
    /// Select → Global Edit: the object edited together with its copies ([`cmd::globaledit`]);
    /// view state, not saved or undoable.
    pub global_edit: Option<cmd::globaledit::GlobalEdit>,
}

static NEXT_DOC_UID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl DocState {
    pub fn new(mut doc: Document, path: Option<String>) -> Self {
        let active_layer = doc.default_layer();
        // The saved view lives here while the document is open (saves write it back).
        let view = doc.last_view.take();
        let doc = Arc::new(doc);
        Self {
            saved_doc: doc.clone(),
            doc,
            selection: Selection::default(),
            history: History { limit: 500, ..Default::default() },
            path,
            revision: 1,
            active_layer,
            layer_rows: vec![],
            isolation: None,
            interaction: None,
            last_transform: None,
            last_selection_cmd: None,
            uid: NEXT_DOC_UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            mask_view: None,
            transparency_grid: false,
            format: "splinx",
            save_options: Default::default(),
            converted: false,
            view,
            recovered: false,
            recovery: None,
            print_tiling: false,
            last_perspective: None,
            txn: None,
            global_edit: None,
        }
    }
    /// A transaction is open in this document ([`Session::begin_transaction`]).
    pub fn in_transaction(&self) -> bool {
        self.txn.is_some()
    }
    /// The document as the open transaction found it (`None` outside one, or before it acted here).
    pub fn transaction_start(&self) -> Option<&Arc<Document>> {
        self.txn.as_ref().map(|t| &t.doc)
    }
    /// Start this document's part of the open transaction: remember it as it is now.
    fn open_txn(&mut self) {
        if self.txn.is_none() {
            self.txn = Some(Transaction {
                label: String::new(),
                doc: self.doc.clone(),
                selection: self.selection.clone(),
                active_layer: self.active_layer,
                isolation: self.isolation,
                layer_rows: self.layer_rows.clone(),
                last_selection_cmd: self.last_selection_cmd.clone(),
                commands: 0,
                last_command: 0,
                wrap: None,
                fields: None,
                on_path: None,
                connectors: None,
                linked: None,
            });
        }
    }
    /// Keep what the transaction changed in this document as one undo step: labelled after the
    /// command when one command made every edit, else `label`.
    fn commit_txn(&mut self, label: &str) {
        let Some(t) = self.txn.take() else { return };
        if Arc::ptr_eq(&t.doc, &self.doc) {
            return;
        }
        // Fields a command of the transaction made (none were there when it started) are set now.
        if t.fields != Some(true) && cmd::fields::needed(&self.doc) {
            cmd::fields::refresh(Arc::make_mut(&mut self.doc));
            self.revision += 1;
        }
        // Text wrap objects made by an edit that didn't select them: area type wraps now.
        if t.wrap != Some(true) && cmd::textwrap::needs_refresh(&self.doc) {
            cmd::textwrap::refresh(Arc::make_mut(&mut self.doc));
            self.revision += 1;
        }
        // Objects on Path and connectors made by an edit that didn't select them: placed now.
        if t.on_path != Some(true) && splinx_doc::onpath::any(&self.doc) {
            splinx_doc::onpath::refresh(Arc::make_mut(&mut self.doc));
            self.revision += 1;
        }
        if t.connectors != Some(true) && splinx_doc::connector::any(&self.doc) {
            cmd::connectors::refresh(Arc::make_mut(&mut self.doc));
            self.revision += 1;
        }
        if t.linked != Some(true) && splinx_doc::three_link::any(&self.doc) {
            splinx_doc::three_link::refresh(Arc::make_mut(&mut self.doc));
            self.revision += 1;
        }
        let label = if t.commands == 1 && !t.label.is_empty() { t.label } else { label.to_string() };
        self.history.undo.push(HistoryEntry { label, doc: t.doc, selection: t.selection });
        if self.history.undo.len() > self.history.limit {
            let over = self.history.undo.len() - self.history.limit;
            self.history.undo.drain(..over);
        }
        self.history.redo.clear();
    }
    /// Put the document back as the open transaction found it.
    fn rollback_txn(&mut self) {
        let Some(t) = self.txn.take() else { return };
        self.doc = t.doc;
        self.selection = t.selection;
        self.active_layer = t.active_layer;
        self.isolation = t.isolation;
        self.layer_rows = t.layer_rows;
        self.last_selection_cmd = t.last_selection_cmd;
        self.revision += 1;
    }
    /// One edit inside a transaction, on the document in place: no copy of it is taken first
    /// (with the transaction's copy held, the first edit copies the layers it touches once, and
    /// later edits find them unshared). So an edit that fails can't be undone on its own: the
    /// caller takes the transaction back to its start ([`Session::break_transaction`]).
    fn edit_in_txn<T>(&mut self, label: &str, command: u64, f: impl FnOnce(&mut Document, &mut Selection) -> Result<T>) -> Result<T> {
        self.open_txn();
        let doc = Arc::make_mut(&mut self.doc);
        let result = f(doc, &mut self.selection).and_then(|v| {
            // Global Edit: the source's copies follow it (from where the transaction started).
            if let (Some(ge), Some(t)) = (self.global_edit.as_mut(), self.txn.as_ref()) {
                cmd::globaledit::propagate(&t.doc, doc, ge);
            }
            let Some(t) = self.txn.as_mut() else { return Ok(v) };
            if *t.fields.get_or_insert_with(|| cmd::fields::needed(doc)) {
                cmd::fields::refresh(doc);
            }
            // Text Wrap: re-wrap area type after each edit when the document has wrap objects, or
            // an edit just made some (they are selected); else once when the transaction ends.
            let wrap = *t.wrap.get_or_insert_with(|| cmd::textwrap::needs_refresh(doc));
            if wrap || self.selection.objects.iter().any(|id| doc.node_recent(*id).is_some_and(cmd::textwrap::has_wrap_state)) {
                t.wrap = Some(true);
                cmd::textwrap::refresh(doc);
            }
            if doc.mask_edit.is_some() {
                cmd::maskedit::sync(doc);
            }
            // Threaded text re-flows the frames changed since the transaction started.
            if !doc.text_threads.is_empty() {
                cmd::threads::reflow(&t.doc, doc);
            }
            // Objects on Path go back on their paths, and connectors follow the objects they join: after each edit
            // when the document has some, or an edit just made some (they are selected); else once when the
            // transaction ends.
            let selected = |doc: &Document, has: fn(&splinx_doc::Node) -> bool| {
                self.selection.objects.iter().any(|id| {
                    doc.node_recent(*id).is_some_and(|n| {
                        let mut found = false;
                        n.walk(&mut |d| found |= has(d));
                        found
                    })
                })
            };
            if *t.on_path.get_or_insert_with(|| splinx_doc::onpath::any(doc)) || selected(doc, |n| n.on_path.is_some()) {
                t.on_path = Some(true);
                splinx_doc::onpath::refresh(doc);
            }
            if *t.connectors.get_or_insert_with(|| splinx_doc::connector::any(doc)) || selected(doc, |n| n.connector.is_some()) {
                t.connectors = Some(true);
                cmd::connectors::refresh(doc);
            }
            if *t.linked.get_or_insert_with(|| splinx_doc::three_link::any(doc)) || selected(doc, splinx_doc::three_link::is_linked) {
                t.linked = Some(true);
                splinx_doc::three_link::refresh(doc);
            }
            if !doc.assets.is_empty() {
                doc.prune_assets();
            }
            if doc_sane(doc, &self.selection) {
                Ok(v)
            } else {
                Err(EngineError::Other("result would exceed the canvas (coordinates out of range)".into()))
            }
        });
        match result {
            Ok(v) => {
                self.selection.prune(&self.doc);
                self.revision += 1;
                self.history.redo.clear();
                if let Some(t) = self.txn.as_mut()
                    && t.last_command != command
                {
                    t.last_command = command;
                    t.commands += 1;
                    if t.commands == 1 {
                        t.label = label.to_string();
                    }
                }
                Ok(v)
            }
            Err(e) => Err(e),
        }
    }
    /// Unsaved changes: the document differs from the saved one (selection changes don't count).
    pub fn is_dirty(&self) -> bool {
        !Arc::ptr_eq(&self.doc, &self.saved_doc)
    }
    /// Record the current document as saved.
    pub fn mark_saved(&mut self) {
        self.saved_doc = self.doc.clone();
    }
    /// Record `snapshot` (the document as a background save took it) as saved: edits made since
    /// keep the document modified.
    pub fn mark_saved_as(&mut self, snapshot: &Arc<Document>) {
        self.saved_doc = snapshot.clone();
    }
    /// Keep what interaction `it` (taken from this document) changed, as one undo step.
    pub(crate) fn keep_interaction(&mut self, it: Interaction) {
        if self.txn.is_some() {
            // Part of the open transaction's undo step.
            self.revision += 1;
        } else if !Arc::ptr_eq(&it.doc, &self.doc) {
            self.history.undo.push(HistoryEntry { label: it.label, doc: it.doc, selection: it.selection });
            self.history.redo.clear();
            self.revision += 1;
        }
    }
    /// End the interaction in progress, undoing what it changed.
    pub(crate) fn undo_interaction(&mut self) {
        if let Some(it) = self.interaction.take() {
            self.doc = it.doc;
            self.selection = it.selection;
            self.active_layer = it.active_layer;
            self.isolation = it.isolation;
            self.layer_rows = it.layer_rows;
            self.last_selection_cmd = it.last_selection_cmd;
            self.revision += 1;
        }
    }
    /// Count the document as modified, as if never saved (a document restored by Data Recovery).
    pub fn mark_unsaved(&mut self) {
        self.saved_doc = Arc::new(Document::new(1.0, 1.0));
    }
    pub fn title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.doc.title.clone());
        if self.converted {
            format!("{} [Converted]", cmd::fileio::file_stem(&name))
        } else if self.recovered {
            format!("{} [Recovered]", cmd::fileio::file_stem(&name))
        } else {
            name
        }
    }
    /// Where new art is inserted: the isolation container, else the active layer.
    /// The current layer, if the remembered id still names a layer (ids are reused after undo).
    pub fn current_layer(&self) -> Option<NodeId> {
        self.active_layer.filter(|l| self.doc.node(*l).is_some_and(|n| n.is_layer()))
    }
    pub fn insertion_parent(&self) -> Option<NodeId> {
        // Ids are reused after undo (the id counter is part of the document), so a remembered
        // layer or isolated group must still be one: a pasted group must never land in a path.
        if let Some(i) = self.isolation
            && self.doc.node(i).is_some_and(|n| matches!(n.kind, NodeKind::Group { .. } | NodeKind::Layer { .. }))
        {
            return Some(i);
        }
        // A sublayer takes new art only while it and the layers around it are shown and unlocked.
        self.active_layer.filter(|l| self.doc.node(*l).is_some_and(|n| n.is_layer()) && self.doc.is_editable(*l)).or_else(|| self.doc.default_layer())
    }
    /// The highlighted Layers panel rows that still exist (ids are reused after undo, so a
    /// remembered row must still be in the document).
    pub fn highlighted_rows(&self) -> Vec<NodeId> {
        self.layer_rows.iter().copied().filter(|id| self.doc.node(*id).is_some()).collect()
    }
    /// The object whose opacity mask View Opacity Mask shows ([`DocState::mask_view`]): only while
    /// its mask is being edited, so leaving editing by any route (undo, deleting the object) ends it.
    pub fn shown_mask(&self) -> Option<NodeId> {
        self.mask_view.filter(|id| self.doc.mask_edit.is_some_and(|m| m.object == *id))
    }
}

/// Coordinates beyond this (points) are rejected: ~1,400 m, far past Illustrator's large canvas.
pub const MAX_COORD: f64 = 4.0e6;

/// `(command, param)` pairs the journal records only so a replay reproduces the original run
/// (dates from the clock: `cmd::clock_date`); an action leaves them out
/// ([`Session::journal_for_action`]).
const REPLAY_ONLY: [(&str, &str); 3] = [("file.new", "created"), ("document.save", "modified"), ("file.saveAs", "modified")];

/// `p`, the params of command `id`, without its [`REPLAY_ONLY`] values (a batch: its steps').
fn strip_replay_only(id: &str, p: &mut Value) {
    let strip = |id: &str, p: &mut Value| {
        if let Value::Object(m) = p {
            m.retain(|k, _| !REPLAY_ONLY.iter().any(|&(c, key)| c == id && key == k));
        }
    };
    strip(id, p);
    // Batches don't nest: one level of steps.
    if id == "command.batch"
        && let Some(Value::Array(steps)) = p.get_mut("commands")
    {
        for step in steps {
            let id = step.get("command").and_then(Value::as_str).unwrap_or_default().to_string();
            if let Some(p) = step.get_mut("params") {
                strip(&id, p);
            }
        }
    }
}

/// Cheap sanity check after an edit: artboards and the objects just touched (the selection) must
/// have finite, in-range geometry, so saved files always reload and renderers never see NaN/∞.
fn doc_sane(d: &Document, sel: &Selection) -> bool {
    let ok = |r: splinx_geom::Rect| [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD);
    d.artboards.iter().all(|a| ok(a.rect)) && sel.objects.iter().all(|id| d.node_recent(*id).and_then(|n| n.geometric_bounds()).is_none_or(ok))
}

/// Where new art goes (Illustrator's drawing modes, Shift+D cycles).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawMode {
    #[default]
    Normal,
    Behind,
    Inside,
}

/// Application preferences (Edit → Preferences). Every field is reachable through `prefs.get` /
/// `prefs.set {key, value}` (camelCase keys, validated against [`cmd::prefscmds::PREF_SPECS`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    // General
    /// Arrow-key nudge distance (General → Keyboard Increment), points.
    pub keyboard_increment: f64,
    pub constrain_angle: f64,
    pub corner_radius: f64,
    pub disable_auto_add_delete: bool,
    pub use_precise_cursors: bool,
    pub show_tool_tips: bool,
    pub anti_aliased_artwork: bool,
    pub select_same_tint_percent: bool,
    pub show_home_screen: bool,
    pub use_preview_bounds: bool,
    pub display_print_size: bool,
    pub double_click_to_isolate: bool,
    pub transform_pattern_tiles: bool,
    pub scale_corners: bool,
    /// Scale Strokes & Effects.
    pub scale_strokes: bool,
    pub zoom_with_mouse_wheel: bool,
    /// Offset for Paste / duplicate (Illustrator pastes to the view centre; we offset by this).
    pub paste_offset: f64,
    // Selection & Anchor Display
    pub selection_tolerance: f64,
    pub object_selection_by_path_only: bool,
    pub snap_to_point_tolerance: f64,
    pub ctrl_click_selects_behind: bool,
    pub zoom_to_selection: bool,
    pub move_locked_with_artboard: bool,
    pub anchor_size: u32,
    pub handle_style: String,
    pub highlight_anchors_on_hover: bool,
    pub show_handles_multiple_anchors: bool,
    pub hide_corner_widget_above: f64,
    pub pen_rubber_band: bool,
    pub curvature_rubber_band: bool,
    // Type
    pub type_size_increment: f64,
    pub tracking_increment: f64,
    pub baseline_shift_increment: f64,
    pub show_east_asian_options: bool,
    pub show_indic_options: bool,
    pub type_selection_by_path_only: bool,
    pub font_names_in_english: bool,
    pub auto_size_area_type: bool,
    pub font_preview: bool,
    pub font_preview_size: String,
    pub recent_fonts_count: u32,
    pub missing_glyph_protection: bool,
    pub highlight_alternate_glyphs: bool,
    pub placeholder_text: bool,
    /// Edit → Spelling → Auto Spell Check: misspelled words are underlined while text is edited.
    pub auto_spell_check: bool,
    /// The spelling dictionary (`spell.setLanguage`; a code such as `en_US`), also set in Check
    /// Spelling.
    pub spelling_language: String,
    /// Edit → Spelling → Edit Custom Dictionary: the user's words, which spell checking accepts
    /// (`spell.dictionary`). A local library, not a Preferences dialog field: resetting the
    /// preferences keeps it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_words: Vec<String>,
    // Units
    pub units_general: String,
    pub units_stroke: String,
    pub units_type: String,
    pub units_asian_type: String,
    pub numbers_without_units_are_points: bool,
    pub identify_objects_by: String,
    // Guides & Grid
    pub guide_color: String,
    pub guide_style: String,
    pub grid_color: String,
    pub grid_style: String,
    pub gridline_every: f64,
    pub grid_subdivisions: u32,
    pub grids_in_back: bool,
    pub show_pixel_grid: bool,
    // Smart Guides
    pub smart_guide_color: String,
    pub alignment_guides: bool,
    pub object_highlighting: bool,
    pub transform_tools_guides: bool,
    pub construction_guides: bool,
    pub construction_angles: String,
    pub anchor_path_labels: bool,
    pub measurement_labels: bool,
    pub spacing_guides: bool,
    pub snapping_tolerance: f64,
    // Slices
    pub show_slice_numbers: bool,
    pub slice_line_color: String,
    // Hyphenation
    pub hyphenation_language: String,
    pub hyphenation_exceptions: String,
    // Performance & Storage (Plug-ins & Scratch Disks)
    pub plugins_folder: String,
    pub scratch_primary: String,
    pub scratch_secondary: String,
    /// The Python the Script panel runs scripts with: a command name on the PATH or a path; `uv`
    /// runs them through uv (`uv run --with numpy --with pillow`); empty (or `python3`, the
    /// default of earlier versions): Auto, the first Python found that imports numpy and Pillow.
    /// `$SPLINX_PYTHON` wins when set.
    pub script_python: String,
    /// The folder holding the `splinx` Python package, put on the scripts' `PYTHONPATH` (empty:
    /// the package next to the app, as the desktop app finds it).
    pub script_python_path: String,
    // User Interface
    pub ui_brightness: String,
    pub canvas_color: String,
    pub auto_collapse_icon_panels: bool,
    pub open_documents_as_tabs: bool,
    pub large_tabs: bool,
    pub ui_scaling: f64,
    pub scale_cursor_with_ui: bool,
    /// UI language: `auto` (follow the system locale) or a language code such as `en`.
    /// The list of languages belongs to the shell (`ui-egui` i18n); an unknown code reads as `auto`.
    pub interface_language: String,
    // Performance
    pub gpu_performance: bool,
    pub animated_zoom: bool,
    /// Which graphics processor the desktop app asks for at startup (it takes effect after a
    /// restart): `powerSaving` (the integrated GPU on hybrid-graphics laptops) or `highPerformance`
    /// (the discrete one). The canvas is rasterized on the CPU and only composited on the GPU, so
    /// the integrated GPU is plenty; presenting from the discrete GPU through the integrated one
    /// made some hybrid laptops flicker (#306). Single-GPU machines are unaffected.
    pub gpu_preference: String,
    pub history_states: u32,
    pub real_time_drawing: bool,
    /// Performance › Show Frame Timings: the status bar shows how long the last frame took to
    /// render and lay out, and the frame rate (a readout for tracking down slow documents).
    pub show_frame_timings: bool,
    /// Rasterizer worker threads; -1 = automatic.
    pub render_threads: i32,
    // File Handling
    pub background_save: bool,
    pub background_export: bool,
    pub autosave_recovery: bool,
    pub autosave_interval: u32,
    pub recovery_folder: String,
    pub recovery_off_for_complex: bool,
    /// Data Recovery copies a crash left behind are removed after this many days
    /// (`file.recovery.clean`, run at launch).
    pub recovery_keep_days: u32,
    /// …and the oldest of them while together they take more than this many MB.
    pub recovery_max_size: u32,
    pub recent_files_count: u32,
    pub low_res_proxy_eps: bool,
    pub anti_aliased_bitmaps: bool,
    pub update_links: String,
    // Clipboard Handling
    pub copy_as_svg: bool,
    pub copy_as_pdf: bool,
    pub copy_aicb: bool,
    pub aicb_mode: String,
    pub paste_text_formatting: String,
    // Appearance of Black
    pub black_on_screen: String,
    pub black_output: String,
    // Devices
    pub touch_workspace: bool,
    pub touch_gestures: bool,
    // Graphic Styles panel
    /// Override Character Color: a graphic style applied to type replaces its characters' fill
    /// and stroke with the style's fills and strokes.
    pub override_char_color: bool,
    // Pattern editing
    /// Object → Pattern → Tile Edge Color (`#rrggbb`): the tile edge and swatch bounds in pattern
    /// editing mode.
    pub pattern_tile_edge_color: String,
    /// Eyedropper Options (`eyedropper.setOptions`; a preference group, see
    /// [`cmd::prefscmds::PREF_GROUPS`]).
    pub eyedropper: EyedropperOptions,
    /// Edit → Transparency Flattener Presets: the user's presets (the built-in ones aren't stored).
    /// Not a `prefs.set` key or group (resetting the preferences keeps them): `flattener.presets.*`
    /// edit it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flattener_presets: Vec<cmd::FlattenerPreset>,
    /// Width profiles saved to the Stroke panel's Profile list (`stroke.widthProfile.*`). Not a
    /// Preferences dialog field, so it has no [`cmd::prefscmds::PREF_SPECS`] row.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub width_profiles: Vec<splinx_doc::SavedProfile>,
    /// General → Use Japanese Crop Marks: the style of Create Trim Marks and Effect → Crop Marks.
    pub japanese_crop_marks: bool,
    /// Appearance panel → New Art Has Basic Appearance (on): new art takes one fill and stroke;
    /// off, the whole appearance of the last selection (`appearance.setNewArtBasic`).
    pub new_art_basic: bool,
    /// The Color Themes panel's saved themes (`colorTheme.*`): a local library, not a Preferences
    /// dialog field, so it has no [`cmd::prefscmds::PREF_SPECS`] row and resetting keeps it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub color_themes: Vec<cmd::colortheme::ColorTheme>,
    /// New Document → Saved: the user's document presets (`file.newPresets.save`). A local
    /// library, not a Preferences dialog field: resetting the preferences keeps it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub new_doc_presets: Vec<cmd::newdoc::DocSettings>,
    /// New Document → Recent: the settings of the last documents made (newest first).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_new_docs: Vec<cmd::newdoc::DocSettings>,
    /// Edit → PDF Presets: the user's presets (the built-in ones aren't stored). A local library,
    /// not a Preferences dialog field: resetting the preferences keeps it; `pdf.preset.*` edit it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pdf_presets: Vec<splinx_pdf::PdfPreset>,
    // File Handling (continued)
    /// Where Save as Template and New from Template start ("" = `Documents/Splinx Templates`).
    pub templates_folder: String,
    /// Open older native files as "<name> [Converted]" so Save asks for a new name.
    pub append_converted: bool,
    /// File Handling → Use Compression: native saves are gzip-compressed (`document.save
    /// {compress}` overrides it).
    pub use_compression: bool,
    /// Save for Web: the user's presets (the built-in ones aren't stored). A local library, not a
    /// Preferences dialog field: resetting the preferences keeps it; `webExport.presets.*` edit it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub web_export_presets: Vec<cmd::webexport::WebPreset>,
    /// Save for Web: the settings the dialog opens on (`webExport.settings`); none until set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_export_settings: Option<cmd::webexport::WebSettings>,
    /// Edit → Print Presets: the user's presets ([Default] isn't stored). A local library, not a
    /// Preferences dialog field: resetting the preferences keeps it; `print.presets.*` edit it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub print_presets: Vec<cmd::printpresets::PrintPreset>,
    /// Constrain Width and Height Proportions: the link between W and H in the Transform panel,
    /// the Properties panel and the Control bar (their size fields pass `proportional` to
    /// `object.setBounds`).
    pub constrain_proportions: bool,
    /// The tools' persistent options by store (a tool id, or a store a family shares: `liquify`
    /// holds the Liquify tools' Global Brush Dimensions), see [`splinx_tools::settings`]:
    /// kept across tool switches and saved with the preferences. Not a Preferences dialog field:
    /// resetting the preferences keeps them; `tool.setOption` edits them.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tool_settings: std::collections::BTreeMap<String, serde_json::Map<String, Value>>,
    /// View → Perspective Grid presets: the user's (the built-in ones aren't stored). A local
    /// library, not a Preferences dialog field: resetting the preferences keeps it;
    /// `perspective.presets.*` edit it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub perspective_presets: Vec<splinx_tools::distort::perspective::GridDefinition>,
    /// Blend Options set with no blend selected: what new blends start with
    /// (`object.blend.options`; none: Smooth Color, Align to Page). A tool setting, not a
    /// Preferences dialog field: it has no [`cmd::prefscmds::PREF_SPECS`] row and resetting the
    /// preferences keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_options: Option<splinx_doc::live::BlendDefaults>,
    /// Perspective Grid Options (double-click the Perspective Grid tool): whether the Plane
    /// Switching Widget shows and where (`perspective.widget.options`).
    pub perspective_widget: splinx_tools::distort::perspective::widget::WidgetOptions,
}

impl Default for Prefs {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            keyboard_increment: 1.0,
            constrain_angle: 0.0,
            corner_radius: 12.0,
            disable_auto_add_delete: false,
            use_precise_cursors: false,
            show_tool_tips: true,
            anti_aliased_artwork: true,
            select_same_tint_percent: false,
            show_home_screen: true,
            use_preview_bounds: false,
            display_print_size: false,
            double_click_to_isolate: true,
            transform_pattern_tiles: false,
            scale_corners: false,
            scale_strokes: false,
            zoom_with_mouse_wheel: false,
            paste_offset: 10.0,
            selection_tolerance: 3.0,
            object_selection_by_path_only: false,
            snap_to_point_tolerance: 2.0,
            ctrl_click_selects_behind: true,
            zoom_to_selection: true,
            move_locked_with_artboard: false,
            anchor_size: 3,
            handle_style: s("solid"),
            highlight_anchors_on_hover: true,
            show_handles_multiple_anchors: true,
            hide_corner_widget_above: 177.0,
            pen_rubber_band: true,
            curvature_rubber_band: true,
            type_size_increment: 2.0,
            tracking_increment: 20.0,
            baseline_shift_increment: 2.0,
            show_east_asian_options: false,
            show_indic_options: false,
            type_selection_by_path_only: false,
            font_names_in_english: true,
            auto_size_area_type: false,
            font_preview: true,
            font_preview_size: s("medium"),
            recent_fonts_count: 10,
            missing_glyph_protection: true,
            highlight_alternate_glyphs: true,
            // Off: Splinx's Type tool has always started new type empty.
            placeholder_text: false,
            auto_spell_check: false,
            spelling_language: s("en_US"),
            custom_words: vec![],
            units_general: s("points"),
            units_stroke: s("points"),
            units_type: s("points"),
            units_asian_type: s("points"),
            numbers_without_units_are_points: true,
            identify_objects_by: s("objectName"),
            guide_color: s("#4affff"),
            guide_style: s("lines"),
            grid_color: s("#c8c8c8"),
            grid_style: s("lines"),
            gridline_every: 72.0,
            grid_subdivisions: 8,
            grids_in_back: true,
            show_pixel_grid: true,
            smart_guide_color: s("#ff4af0"),
            alignment_guides: true,
            object_highlighting: true,
            transform_tools_guides: true,
            construction_guides: true,
            construction_angles: s("90° & 45° Angles"),
            anchor_path_labels: true,
            measurement_labels: true,
            spacing_guides: true,
            snapping_tolerance: 4.0,
            show_slice_numbers: true,
            slice_line_color: s("#ff3f3f"),
            hyphenation_language: s("English: USA"),
            hyphenation_exceptions: String::new(),
            plugins_folder: String::new(),
            scratch_primary: s("Startup"),
            scratch_secondary: s("None"),
            script_python: String::new(),
            script_python_path: String::new(),
            ui_brightness: s("system"),
            canvas_color: s("matchUi"),
            auto_collapse_icon_panels: false,
            open_documents_as_tabs: true,
            large_tabs: false,
            ui_scaling: 1.0,
            scale_cursor_with_ui: false,
            interface_language: s("auto"),
            gpu_performance: true,
            animated_zoom: true,
            gpu_preference: s("powerSaving"),
            history_states: 500,
            real_time_drawing: true,
            show_frame_timings: false,
            render_threads: -1,
            background_save: true,
            background_export: true,
            autosave_recovery: true,
            autosave_interval: 2,
            recovery_folder: String::new(),
            recovery_off_for_complex: false,
            recovery_keep_days: 7,
            recovery_max_size: 2048,
            recent_files_count: 20,
            low_res_proxy_eps: false,
            anti_aliased_bitmaps: false,
            update_links: s("askWhenModified"),
            copy_as_svg: true,
            copy_as_pdf: false,
            copy_aicb: false,
            aicb_mode: s("preserveAppearance"),
            paste_text_formatting: s("keep"),
            black_on_screen: s("accurate"),
            black_output: s("accurate"),
            touch_workspace: true,
            touch_gestures: true,
            override_char_color: true,
            pattern_tile_edge_color: {
                let [r, g, b] = splinx_doc::LAYER_COLORS[0].1;
                Color::rgb8(r, g, b).to_hex()
            },
            eyedropper: Default::default(),
            flattener_presets: vec![],
            width_profiles: vec![],
            japanese_crop_marks: false,
            new_art_basic: true,
            color_themes: vec![],
            new_doc_presets: vec![],
            recent_new_docs: vec![],
            pdf_presets: vec![],
            templates_folder: String::new(),
            append_converted: true,
            use_compression: false,
            web_export_presets: vec![],
            web_export_settings: None,
            print_presets: vec![],
            constrain_proportions: false,
            tool_settings: Default::default(),
            perspective_presets: vec![],
            blend_options: None,
            perspective_widget: Default::default(),
        }
    }
}

pub struct Session {
    docs: Vec<DocState>,
    active: Option<usize>,
    pub prefs: Prefs,
    /// Fill/stroke for new art (the toolbar proxy).
    pub paint: PaintDefaults,
    /// Which proxy is in front (true = Fill, false = Stroke) — the X key toggles.
    pub fill_active: bool,
    /// Internal clipboard: the copied objects and the document resources they use.
    pub clipboard: Clipboard,
    /// Keyframes copied with `anim.copyKeys`, for `anim.pasteKeys`.
    pub key_clip: Option<cmd::anim_keys::KeyClip>,
    /// Where saved animation presets live (`None`: the support folder's animation-presets).
    pub preset_dir: Option<std::path::PathBuf>,
    /// The render queue (`anim.queue.*`): outputs waiting to render, and those rendered.
    pub render_queue: Vec<cmd::anim_queue::QueueItem>,
    /// The render queue running on its own thread (`anim.queue.run {background: true}`).
    pub(crate) queue_run: Option<cmd::anim_queue::QueueRun>,
    /// Progress and cancel for the renders this session runs (set on a render queue's worker session).
    pub render_watch: Option<std::sync::Arc<cmd::anim_render::RenderWatch>>,
    /// Executed commands (for actions and debugging): the latest ones, about [`JOURNAL_BUDGET`] bytes of
    /// them (a script's frames each journal all they draw; a long animation would otherwise keep them all).
    /// Add with [`Session::journal_push`]; [`Session::journal_len`] counts the dropped ones too.
    pub journal: Vec<(String, Value)>,
    /// Entries dropped from the front of [`Session::journal`], and the approximate bytes it holds.
    journal_dropped: usize,
    journal_bytes: usize,
    pub(crate) tool: Box<dyn Tool>,
    pub(crate) last_view: ViewInfo,
    depth: u32,
    /// Set when the active tool panicked (see [`guard`]); reported by the next tool event.
    tool_panic: Option<EngineError>,
    /// Draw Normal / Behind / Inside (toolbar drawing modes).
    pub draw_mode: DrawMode,
    /// The path new art is drawn inside (Draw Inside).
    pub draw_inside: Option<NodeId>,
    untitled_counter: u32,
    /// Session-level state of the menu commands (saved selections, guide lock).
    pub(crate) menu: cmd::menucmds::MenuState,
    /// The selected gradient stop (`gradient.selectStop`) and whose gradient it was selected on,
    /// shared by the Gradient tool's annotator, the Gradient and Color panels and agents: read it
    /// with [`Session::selected_stop`].
    pub(crate) gradient_stop: Option<(usize, cmd::gradient::StopOwner)>,
    /// The Appearance panel's active fill/stroke row (`appearance.setActiveItem`); not saved. Read
    /// it through [`Session::appearance_item`], which drops it once the selection changes.
    pub(crate) active_appearance_item: Option<cmd::appearance::ActiveItem>,
    /// The last solid colour applied (the toolbar's Color button; `,` applies it again).
    pub last_solid: Color,
    /// The last gradient applied (the toolbar's Gradient button; `.` applies it again).
    pub last_gradient: GradientPaint,
    /// Recently applied solid colours, newest first (the Recent Colors rows), fed by every paint
    /// command whichever frontend runs it.
    pub recent_colors: Vec<Color>,
    /// A paint applied by a live preview: remembered when the interaction commits.
    pub(crate) pending_paint: Option<Paint>,
    /// User Defined and loaded swatch libraries (Window → Libraries → Swatch Libraries); not saved.
    pub swatch_libraries: cmd::swatchlib::Libraries,
    /// The selected freeform gradient point (`paint.freeform.selectPoint`) and whose gradient it
    /// was selected on: read it with [`Session::selected_freeform_point`].
    pub(crate) freeform_point: Option<(usize, cmd::gradient::StopOwner)>,
    /// User Defined and loaded graphic style libraries (Window → Libraries → Graphic Style Libraries); not saved.
    pub style_libraries: cmd::stylelib::Libraries,
    /// User Defined and loaded brush libraries (Window → Libraries → Brush Libraries); not saved.
    pub brush_libraries: cmd::brushsymlib::BrushLibraries,
    /// User Defined and loaded symbol libraries (Window → Libraries → Symbol Libraries); not saved.
    pub symbol_libraries: cmd::brushsymlib::SymbolLibraries,
    /// Spell checking: words ignored this session and the dictionaries read from files; not saved.
    pub spell: cmd::spell::SpellState,
    /// URLs recently given in the Attributes panel (`attributes.set {url}`), newest first; not saved.
    pub recent_urls: Vec<String>,
    /// Parameters the running top-level command resolved from the preferences or the clock, added
    /// to its journal entry so a replay does the same ([`Session::note_journal`]).
    journal_note: serde_json::Map<String, Value>,
    /// The depth of the command whose values [`Session::note_journal`] keeps: 1 (the top-level
    /// command), or a step's while a batch runs it ([`Session::execute_step`]).
    note_depth: u32,
    /// While `command.batch` runs: the documents its steps closed or replaced (Revert), which an
    /// error brings back; `None` otherwise.
    pub(crate) batch_stash: Option<Vec<DocState>>,
    /// Script sources shared by the objects they drew ([`Session::execute_sourced`]).
    pub(crate) sources: cmd::source::Interned,
    /// Where Data Recovery keeps its copies ([`cmd::recovery`]).
    pub recovery: cmd::recovery::Recovery,
    /// While the active tool's actions run: their commands aren't "a command from outside the
    /// tool" ([`Session::after_command`]).
    pub(crate) in_tool_actions: bool,
    /// Envelope Options with no envelope selected: the options and fidelity new envelopes get
    /// (`None`: the reference app's defaults, fidelity 50); not saved.
    pub(crate) envelope_defaults: Option<(splinx_doc::live::EnvelopeOptions, f64)>,
    /// The Liquify stroke the last live preview applied, which the next sample of the drag goes on
    /// from ([`cmd::distortcmds::LiquifyStroke`]).
    pub(crate) liquify_stroke: Option<Box<cmd::distortcmds::LiquifyStroke>>,
    /// A press on the Plane Switching Widget is under way: its drag and release are the widget's.
    pub(crate) plane_widget_press: bool,
    /// Typesets live equations ([`tex`]); shared with the threads that typeset in the background.
    pub typesetter: std::sync::Arc<tex::Typesetter>,
    /// Equation commands may run LaTeX themselves when its result isn't known yet (headless
    /// sessions). The desktop app turns it off and typesets in the background first: a command
    /// that would have to wait fails instead of freezing the window.
    pub tex_blocking: bool,
    /// Compiles TikZ figures (`file.importTikz`, [`tikz`]); shared with the threads that compile in
    /// the background. Blocks only where `tex_blocking` allows.
    pub tikz: std::sync::Arc<tikz::TikzCompiler>,
    /// The open transaction ([`Session::begin_transaction`]).
    txn: Option<TxnState>,
    /// Numbers the top-level commands (a transaction's undo step is named after its command when
    /// only one edited).
    command_seq: u64,
}

/// An open transaction: its undo step's label, and whether an edit in it failed (it was then
/// rolled back and can't go on).
#[derive(Debug)]
struct TxnState {
    label: String,
    broken: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        // an animation's frames join connectors where their ends are drawn (3D scene members through the camera)
        splinx_doc::connector::set_frame_ends(cmd::connectors::frame_end);
        // what a 3D object that follows another takes of settings the other leaves at their defaults
        splinx_doc::three_link::set_defaults(splinx_render::effects::merged_params);
        Self {
            docs: vec![],
            active: None,
            prefs: Prefs::default(),
            paint: PaintDefaults::default(),
            fill_active: true,
            clipboard: Clipboard::default(),
            key_clip: None,
            preset_dir: None,
            render_queue: Vec::new(),
            queue_run: None,
            render_watch: None,
            journal: vec![],
            journal_dropped: 0,
            journal_bytes: 0,
            tool: splinx_tools::create("selection"),
            last_view: ViewInfo::default(),
            depth: 0,
            tool_panic: None,
            draw_mode: DrawMode::Normal,
            draw_inside: None,
            untitled_counter: 0,
            menu: Default::default(),
            gradient_stop: None,
            active_appearance_item: None,
            last_solid: Color::WHITE,
            last_gradient: GradientPaint::new(Default::default()),
            recent_colors: vec![],
            pending_paint: None,
            swatch_libraries: Default::default(),
            freeform_point: None,
            style_libraries: Default::default(),
            brush_libraries: Default::default(),
            symbol_libraries: Default::default(),
            spell: Default::default(),
            recent_urls: vec![],
            journal_note: Default::default(),
            note_depth: 1,
            batch_stash: None,
            sources: Default::default(),
            recovery: Default::default(),
            in_tool_actions: false,
            envelope_defaults: None,
            liquify_stroke: None,
            plane_widget_press: false,
            typesetter: Default::default(),
            tex_blocking: true,
            tikz: Default::default(),
            txn: None,
            command_seq: 0,
        }
    }

    pub fn documents(&self) -> &[DocState] {
        &self.docs
    }
    /// The open document with [`DocState::uid`] `uid` (it may have closed since it was looked up).
    pub fn document_mut(&mut self, uid: u64) -> Option<&mut DocState> {
        self.docs.iter_mut().find(|d| d.uid == uid)
    }
    pub fn active_index(&self) -> Option<usize> {
        self.active
    }
    pub fn active(&self) -> Option<&DocState> {
        self.active.and_then(|i| self.docs.get(i))
    }
    pub fn active_mut(&mut self) -> Option<&mut DocState> {
        self.active.and_then(|i| self.docs.get_mut(i))
    }
    pub fn doc(&self) -> Result<&DocState> {
        self.active().ok_or(EngineError::NoDocument)
    }
    pub fn doc_mut(&mut self) -> Result<&mut DocState> {
        self.active_mut().ok_or(EngineError::NoDocument)
    }
    /// Finish the tool's pending work in the current document and give it fresh state, so nothing
    /// (e.g. uncommitted typing) leaks into the document we are switching to.
    fn reset_tool_for_doc_switch(&mut self) {
        if self.active.is_none() {
            return;
        }
        let view = self.last_view;
        let acts = self.with_tool_cx(view, |t, cx| t.deactivate(cx));
        let _ = self.apply_actions(acts);
        // A batch leaves its interaction open in the document it leaves, to keep or roll back with
        // the rest of the batch; anything else in progress (a drag) is cancelled.
        if self.batch_stash.is_none() {
            let _ = self.cancel_interaction();
        }
        self.keep_tool_settings();
        self.tool = self.make_tool(self.tool.id());
    }
    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.docs.len() {
            if self.active != Some(index) {
                self.reset_tool_for_doc_switch();
            }
            self.active = Some(index);
            true
        } else {
            false
        }
    }
    /// The name [`Session::next_untitled`] gives next (New Document's Name field).
    pub fn peek_untitled(&self) -> String {
        format!("Untitled-{}", self.untitled_counter + 1)
    }
    pub fn next_untitled(&mut self) -> String {
        self.untitled_counter += 1;
        format!("Untitled-{}", self.untitled_counter)
    }
    /// Text layout bounds are a cache (not saved): compute them for a document just read, or
    /// selection boxes and hit testing would use the rough estimate until each text is edited.
    fn refresh_text_bounds(doc: &mut Document) {
        let mut texts = vec![];
        let mut families = std::collections::BTreeSet::new();
        doc.walk(|n| {
            if let NodeKind::Text(t) = &n.kind {
                texts.push(n.id);
                families.extend(t.runs.iter().map(|r| r.style.font_family.clone()));
            }
        });
        // Type in a font the app doesn't have: maybe one a TikZ figure fetched (Latin Modern, from
        // tectonic's bundle) in an earlier session. Those are added before the type is laid out.
        if families.iter().any(|f| !splinx_text::FontDb::global().has_family(f)) {
            tikz::register_cached_fonts();
        }
        for id in texts {
            if let Some(NodeKind::Text(t)) = doc.node_mut(id).map(|n| &mut n.kind)
                && t.cached_bounds.is_none()
            {
                cmd::typecmd::refresh_bounds(t);
            }
        }
    }
    /// Add a document and make it active.
    pub fn add_document(&mut self, mut doc: Document, path: Option<String>) -> usize {
        Self::refresh_text_bounds(&mut doc);
        splinx_doc::three_link::refresh(&mut doc);
        // The grid is the preferences' (Guides & Grid), whatever the file kept.
        doc.grid.spacing = self.prefs.gridline_every;
        doc.grid.subdivisions = self.prefs.grid_subdivisions;
        self.reset_tool_for_doc_switch();
        let mut st = DocState::new(doc, path);
        st.history.limit = self.prefs.history_states as usize;
        self.docs.push(st);
        let i = self.docs.len() - 1;
        self.active = Some(i);
        i
    }
    /// Replace the document in tab `index` (File → Revert): new content, cleared history and
    /// selection, saved state. The tab keeps its place, path, format and view.
    pub fn replace_document(&mut self, index: usize, mut doc: Document) -> bool {
        if index >= self.docs.len() {
            return false;
        }
        Self::refresh_text_bounds(&mut doc);
        splinx_doc::three_link::refresh(&mut doc);
        if self.active == Some(index) {
            // Pending tool work (typing, a drag) belongs to the content being thrown away.
            self.reset_tool_for_doc_switch();
        }
        let old = &self.docs[index];
        let mut st = DocState::new(doc, old.path.clone());
        st.history.limit = old.history.limit;
        // Same open document (caches keyed by uid stay valid); a new revision redraws it.
        st.uid = old.uid;
        st.revision = old.revision + 1;
        st.format = old.format;
        st.save_options = old.save_options.clone();
        st.converted = old.converted;
        st.view = old.view.clone();
        let old = std::mem::replace(&mut self.docs[index], st);
        if let Some(stash) = &mut self.batch_stash {
            stash.push(old);
        }
        true
    }
    pub fn close_document(&mut self, index: usize) -> bool {
        if index >= self.docs.len() {
            return false;
        }
        self.reset_tool_for_doc_switch();
        // Closed (saved or discarded): nothing left to recover.
        let uid = self.docs[index].uid;
        cmd::recovery::forget(self, uid);
        let old = self.docs.remove(index);
        if let Some(stash) = &mut self.batch_stash {
            stash.push(old);
        }
        self.active = if self.docs.is_empty() { None } else { Some(index.min(self.docs.len() - 1)) };
        true
    }

    /// Execute a command by id. This is THE entry point for every frontend.
    /// The 3D models in the active document's blobs made known to the 3D effects, which draw models by
    /// their blob's key: a document just opened, or art pasted or placed into it, may carry model files
    /// they haven't read yet. (A model file that can't be read leaves its solid empty.)
    fn sync_models(&self) {
        let Some(d) = self.active() else { return };
        for (key, blob) in d.doc.images.iter().filter(|(_, b)| b.mime.starts_with("model/")) {
            if !splinx_render::effects::has_model(key) {
                let _ = splinx_render::effects::register_model(key, &blob.bytes);
            }
        }
        // the textures of imported 3D models, decoded for the ray tracer (vector drawings show the blob as an image)
        for (key, blob) in d.doc.images.iter().filter(|(k, _)| k.starts_with(cmd::three_import::TEXTURE_PREFIX)) {
            if !splinx_render::effects::has_texture(key) {
                // an unreadable texture leaves the traced surface its plain colour
                let _ = cmd::three_import::register_texture(key, &blob.bytes);
            }
        }
        // what bends imported members (morph targets, skins)
        for (key, blob) in d.doc.images.iter().filter(|(k, _)| k.starts_with(cmd::three_import::DEFORM_PREFIX)) {
            // unreadable: the member shows its stored shape
            let _ = splinx_render::effects::register_deform(key, &blob.bytes);
        }
        // and the live Gaussian splat scenes
        for (key, blob) in d.doc.images.iter().filter(|(_, b)| b.mime.starts_with("splats/")) {
            if !splinx_render::effects::has_splats(key) {
                let _ = splinx_render::effects::register_splats(key, &blob.mime, &blob.bytes);
            }
        }
    }

    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value> {
        let spec = find_command(id).ok_or_else(|| EngineError::UnknownCommand(id.to_string()))?;
        if let Err(why) = (spec.enabled)(self) {
            // Acting on the selection, but told which objects: those, without selecting them first.
            let addressed = why == cmd::NOTHING_SELECTED && cmd::names_its_targets(spec, params);
            if !addressed {
                return Err(EngineError::Disabled(id.to_string(), why));
            }
        }
        // Only top-level commands are journaled (commands that call other commands would otherwise
        // be recorded twice and replay differently).
        if self.depth == 0 {
            self.journal_note.clear();
            self.note_depth = 1;
            self.batch_stash = None;
            self.command_seq += 1;
        }
        let style = params.get("appearance").filter(|v| !v.is_null() && STYLED_ON_CREATE.contains(&id));
        if let Some(style) = style {
            check_style(style)?;
        }
        let undo_before = style.and_then(|_| self.active().map(|d| d.history.undo.len()));
        // A command acting on the selection, told which objects (`ids`): it acts on those, whatever is selected. They
        // are its selection while it runs; afterwards the selection is as it was, unless the command chose a new one.
        let named = self.address_ids(spec, params);
        let r = if self.depth == 0 { self.run_guarded(id, |s| (spec.run)(s, params)) } else { self.run_nested(|s| (spec.run)(s, params)) };
        if let Some((before, during)) = named
            && let Some(st) = self.active_mut()
            && st.selection == during
        {
            st.selection = before;
            let doc = st.doc.clone();
            st.selection.prune(&doc);
        }
        let r = r?;
        if let Some(style) = style {
            // A styled object is the script's explicit choice: it doesn't become the paint
            // defaults or the look of the next object drawn.
            let paint = self.paint.clone();
            let styled = self.style_new_object(&r, style, undo_before);
            self.paint = paint;
            styled?;
        } else if self.depth == 0 {
            self.inherit_new_art();
        }
        if self.depth == 0 {
            self.sync_models();
        }
        if spec.journal && self.depth == 0 && self.active().is_none_or(|d| d.interaction.is_none()) {
            let p = self.noted(params);
            self.journal_push((id.to_string(), p));
        }
        if self.depth == 0 {
            self.after_command();
        }
        Ok(r)
    }

    /// For a command that acts on the selection and is given `ids` (objects of the active document): make them the
    /// selection, and return the selection before and the one set.
    fn address_ids(&mut self, spec: &CommandSpec, params: &Value) -> Option<(Selection, Selection)> {
        if !std::ptr::fn_addr_eq(spec.enabled, cmd::has_selection as cmd::Enabled) || !cmd::names_its_targets(spec, params) {
            return None;
        }
        let ids: Vec<NodeId> = params.get("ids")?.as_array()?.iter().map(|v| v.as_u64().map(NodeId)).collect::<Option<_>>()?;
        let st = self.active_mut()?;
        if ids.is_empty() || ids.iter().any(|i| st.doc.node(*i).is_none()) {
            return None;
        }
        let before = st.selection.clone();
        st.selection.set(ids);
        Some((before, st.selection.clone()))
    }

    /// Give the object a create command just made the look in its `appearance` param, as one undo step
    /// with its creation: `fill` / `stroke` (a colour, `"none"`/`null`, or a `paint.setFill` object)
    /// run `paint.setFill` / `paint.setStroke`, the stroke options run `stroke.set` and `opacity` /
    /// `blend` run `transparency.set`, each on the new object only (the paint defaults stay as they
    /// are). Scripts draw a styled shape in one call instead of selecting it and setting four
    /// panels. A style that fails takes the new object back out and returns the error.
    fn style_new_object(&mut self, created: &Value, style: &Value, undo_before: Option<usize>) -> Result<()> {
        check_style(style)?;
        let Some(st) = style.as_object() else { return Ok(()) };
        let Some(id) = created.get("id").and_then(Value::as_u64) else { return Ok(()) };
        let paint = |v: &Value| -> Value {
            let mut p = match v {
                Value::Null => json!({"none": true}),
                Value::String(c) if c == "none" => json!({"none": true}),
                Value::String(c) => json!({"color": c}),
                Value::Object(_) => v.clone(),
                other => json!({"color": other}),
            };
            p["ids"] = json!([id]);
            p
        };
        let mut steps: Vec<(&str, Value)> = vec![];
        if let Some(v) = st.get("fill") {
            steps.push(("paint.setFill", paint(v)));
        }
        if let Some(v) = st.get("stroke") {
            steps.push(("paint.setStroke", paint(v)));
        }
        let pick = |pairs: &[(&str, &str)]| -> Option<Value> {
            let mut m = serde_json::Map::new();
            for (from, to) in pairs {
                if let Some(v) = st.get(*from) {
                    m.insert((*to).to_string(), v.clone());
                }
            }
            (!m.is_empty()).then(|| {
                m.insert("ids".into(), json!([id]));
                Value::Object(m)
            })
        };
        if let Some(p) = pick(&[
            ("width", "weight"),
            ("cap", "cap"),
            ("join", "join"),
            ("dash", "dash"),
            ("dashOffset", "dashOffset"),
            ("miterLimit", "miterLimit"),
            ("align", "align"),
            ("startArrow", "startArrow"),
            ("endArrow", "endArrow"),
            ("profile", "profile"),
        ]) {
            steps.push(("stroke.set", p));
        }
        if let Some(p) = pick(&[("opacity", "opacity"), ("blend", "blend")]) {
            steps.push(("transparency.set", p));
        }
        // live effects (a glow, a shadow, a blur…) on the whole object, in order
        for e in st.get("effects").and_then(Value::as_array).into_iter().flatten() {
            steps.push((
                "effect.apply",
                json!({"effect": e["effect"], "params": e.get("params").cloned().unwrap_or(json!({})), "item": null, "ids": [id]}),
            ));
        }
        if steps.is_empty() {
            return Ok(());
        }
        // The creation's undo entry already holds the document as it was before the object: drop
        // the entries the style steps add, so one undo removes the styled object.
        let mark = self.active().map_or(0, |d| d.history.undo.len());
        let created_entry = undo_before.is_some_and(|b| mark > b);
        let limit = self.doc_mut()?.history.limit;
        self.doc_mut()?.history.limit = usize::MAX;
        let mut failure = None;
        for (cmd, p) in steps {
            if let Err(e) = self.run_nested(|s| s.execute(cmd, &p)) {
                failure = Some(e);
                break;
            }
        }
        let st = self.doc_mut()?;
        st.history.undo.truncate(mark);
        st.history.limit = limit;
        while st.history.undo.len() > limit {
            st.history.undo.remove(0);
        }
        if let Some(e) = failure {
            if st.txn.is_some() {
                // In a transaction the new object has no undo step of its own to take back: the
                // transaction goes back to its start instead.
                self.break_transaction();
                return Err(e);
            }
            if created_entry && let Some(entry) = st.history.undo.pop() {
                st.doc = entry.doc;
                st.selection = entry.selection;
                st.revision += 1;
            }
            return Err(e);
        }
        Ok(())
    }

    /// Record `key: value` in the running top-level command's journal entry (or its interaction's
    /// preview, or its step in a batch) unless its params give `key`: a value it resolved from the
    /// preferences or the clock.
    pub fn note_journal(&mut self, key: &str, value: Value) {
        if self.depth == self.note_depth {
            self.journal_note.insert(key.to_string(), value);
        }
    }

    /// Run `id` as a step of the running command, which journals its steps (`command.batch`):
    /// → the step's result and its params with what it noted ([`Session::note_journal`]), for the
    /// step in the running command's journal entry.
    pub(crate) fn execute_step(&mut self, id: &str, params: &Value) -> Result<(Value, Value)> {
        let outer = (std::mem::take(&mut self.journal_note), self.note_depth);
        self.note_depth = self.depth + 1;
        let r = self.execute(id, params);
        let noted = self.noted(params);
        (self.journal_note, self.note_depth) = outer;
        Ok((r?, noted))
    }

    /// Journal `entry`, dropping the oldest entries once the journal holds over [`JOURNAL_BUDGET`] bytes.
    pub fn journal_push(&mut self, entry: (String, Value)) {
        self.journal_bytes += entry.0.len() + approx_bytes(&entry.1);
        self.journal.push(entry);
        if self.journal_bytes > JOURNAL_BUDGET && self.journal.len() > 1 {
            // down to three quarters of the budget at once (not an entry at a time: dropping shifts the rest)
            let mut n = 0;
            while self.journal_bytes > JOURNAL_BUDGET / 4 * 3 && n + 1 < self.journal.len() {
                let (id, p) = &self.journal[n];
                self.journal_bytes = self.journal_bytes.saturating_sub(id.len() + approx_bytes(p));
                n += 1;
            }
            self.journal.drain(..n);
            self.journal_dropped += n;
        }
    }

    /// Entries ever journaled (those dropped included): where an action recording starts, for
    /// [`Session::journal_for_action`].
    pub fn journal_len(&self) -> usize {
        self.journal_dropped + self.journal.len()
    }

    /// The journal from entry `start` (counted as [`Session::journal_len`] does) on, as an action records it:
    /// without the params that only pin a replay to the original run ([`REPLAY_ONLY`]), so playing the action
    /// later acts now. Entries already dropped (a recording over a long animation script) are left out.
    pub fn journal_for_action(&self, start: usize) -> Vec<(String, Value)> {
        self.journal
            .iter()
            .skip(start.saturating_sub(self.journal_dropped))
            .cloned()
            .map(|(id, mut p)| {
                strip_replay_only(&id, &mut p);
                (id, p)
            })
            .collect()
    }

    /// `params` with the noted values added (see [`Session::note_journal`]).
    fn noted(&mut self, params: &Value) -> Value {
        let mut note = std::mem::take(&mut self.journal_note);
        match params {
            // The params' own values win.
            Value::Object(m) if !note.is_empty() => {
                note.extend(m.clone());
                Value::Object(note)
            }
            Value::Null if !note.is_empty() => Value::Object(note),
            _ => params.clone(),
        }
    }

    fn run_nested(&mut self, f: impl FnOnce(&mut Self) -> Result<Value>) -> Result<Value> {
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    /// A top-level command: a panic (a bug) becomes [`EngineError::Internal`] and the active
    /// document goes back to how it was before the command, instead of crashing the frontend.
    fn run_guarded(&mut self, id: &str, f: impl FnOnce(&mut Self) -> Result<Value>) -> Result<Value> {
        // In a transaction its own copy of the document is the one a panic goes back to: a copy
        // per command would make the next edit copy the document again.
        let txn = self.txn.is_some();
        if txn && let Some(st) = self.active_mut().filter(|d| d.interaction.is_none()) {
            st.open_txn();
        }
        let snapshot = self.active().map(|d| (d.uid, d.txn.is_none().then(|| d.doc.clone()), d.selection.clone(), d.interaction.clone()));
        let active = self.active;
        match guard::catch_panic(|| self.run_nested(f)) {
            Ok(r) => r,
            Err(msg) => {
                self.depth = 0;
                self.journal_note.clear();
                if txn {
                    self.rollback_transaction_docs();
                }
                if let Some((uid, doc, selection, interaction)) = snapshot
                    && let Some(st) = self.docs.iter_mut().find(|d| d.uid == uid)
                {
                    if let Some(doc) = doc {
                        st.doc = doc;
                        st.selection = selection;
                    }
                    st.interaction = interaction;
                    st.revision += 1;
                }
                if active.is_some_and(|i| i < self.docs.len()) {
                    self.active = active;
                }
                Err(EngineError::Internal { cmd: id.to_string(), msg })
            }
        }
    }

    /// Run `f` on a mutable copy of the active document. Outside an interaction this records one
    /// undo step labelled `label`; inside one it just mutates (the interaction commits later).
    ///
    /// In a transaction ([`Session::begin_transaction`]) it records no undo step (the transaction
    /// makes one) and edits the document in place, without copying it first: an edit that fails
    /// then takes the document back to where the transaction started.
    pub fn edit<T>(&mut self, label: &str, f: impl FnOnce(&mut Document, &mut Selection) -> Result<T>) -> Result<T> {
        let in_txn = self.txn.is_some();
        let command = self.command_seq;
        let st = self.doc_mut()?;
        // A drag in progress keeps its own snapshot (its previews start from it).
        if in_txn && st.interaction.is_none() {
            return st.edit_in_txn(label, command, f).inspect_err(|_| self.break_transaction());
        }
        let before = st.doc.clone();
        let before_sel = st.selection.clone();
        let doc = Arc::make_mut(&mut st.doc);
        let result = match f(doc, &mut st.selection) {
            Ok(v) => {
                // Global Edit: the source's copies follow it, in this same edit.
                if let Some(ge) = st.global_edit.as_mut() {
                    cmd::globaledit::propagate(&before, Arc::make_mut(&mut st.doc), ge);
                    if ge.matches.is_empty() {
                        st.global_edit = None;
                    }
                }
                // Live fields: citation labels, footnotes, reference lists, list numbers (before
                // text wrap: footnotes are wrap objects).
                if cmd::fields::needed(&st.doc) {
                    cmd::fields::refresh(Arc::make_mut(&mut st.doc));
                }
                // Text Wrap: area type follows its wrap objects; then threads re-flow.
                cmd::textwrap::refresh(Arc::make_mut(&mut st.doc));
                // Opacity-mask editing: the mask follows its art on the editing layer.
                if st.doc.mask_edit.is_some() {
                    cmd::maskedit::sync(Arc::make_mut(&mut st.doc));
                }
                // Threaded text re-flows when any of its frames changed.
                if !st.doc.text_threads.is_empty() {
                    cmd::threads::reflow(&before, Arc::make_mut(&mut st.doc));
                }
                // Objects on Path go back on their paths.
                let follow = splinx_doc::three_link::followers(&st.doc);
                if follow.on_path {
                    splinx_doc::onpath::refresh(Arc::make_mut(&mut st.doc));
                }
                // Connectors follow the objects they join.
                if follow.connectors {
                    cmd::connectors::refresh(Arc::make_mut(&mut st.doc));
                }
                // Detail views are drawn from their sources as this edit leaves them.
                if follow.linked {
                    splinx_doc::three_link::refresh(Arc::make_mut(&mut st.doc));
                }
                // Asset Export: assets let go of deleted art.
                if !st.doc.assets.is_empty() {
                    Arc::make_mut(&mut st.doc).prune_assets();
                }
                if doc_sane(&st.doc, &st.selection) {
                    Ok(v)
                } else {
                    Err(EngineError::Other("result would exceed the canvas (coordinates out of range)".into()))
                }
            }
            Err(e) => Err(e),
        };
        match result {
            Ok(v) => {
                st.selection.prune(&st.doc);
                st.revision += 1;
                if st.interaction.is_none() && st.txn.is_none() {
                    st.history.undo.push(HistoryEntry { label: label.to_string(), doc: before, selection: before_sel });
                    if st.history.undo.len() > st.history.limit {
                        st.history.undo.remove(0);
                    }
                    st.history.redo.clear();
                }
                Ok(v)
            }
            Err(e) => {
                st.doc = before;
                st.selection = before_sel;
                Err(e)
            }
        }
    }

    /// Change only the selection (not an undo step).
    pub fn select(&mut self, f: impl FnOnce(&Document, &mut Selection)) -> Result<()> {
        self.active_appearance_item = None;
        let st = self.doc_mut()?;
        let before = st.selection.objects.clone();
        f(&st.doc, &mut st.selection);
        st.selection.prune(&st.doc);
        // Selecting art makes its layer (or sublayer) the current one, as in the Layers panel of
        // the reference app: new art then goes beside it.
        if st.selection.objects != before
            && let Some(layer) = st.selection.objects.last().and_then(|id| st.doc.layer_containing(*id)).filter(|l| st.doc.is_editable(*l))
            && st.active_layer != Some(layer)
        {
            st.active_layer = Some(layer);
            st.layer_rows.clear();
        }
        st.revision += 1;
        // Puppet Warp pins belong to the art they were placed on: another selection starts afresh.
        if st.doc.puppet.as_ref().is_some_and(|p| p.ids != st.selection.objects) {
            cmd::distortcmds::drop_puppet_pins(st);
        }
        Ok(())
    }

    // ---------- interactions (live drags) ----------

    pub fn begin_interaction(&mut self, label: &str) -> Result<()> {
        let st = self.doc_mut()?;
        if st.interaction.is_some() {
            return Ok(());
        }
        st.interaction = Some(Interaction {
            label: label.to_string(),
            doc: st.doc.clone(),
            selection: st.selection.clone(),
            preview: None,
            active_layer: st.active_layer,
            isolation: st.isolation,
            layer_rows: st.layer_rows.clone(),
            last_selection_cmd: st.last_selection_cmd.clone(),
            perspective_again: None,
        });
        Ok(())
    }

    /// Re-apply `cmd` on top of the interaction snapshot (replacing the previous preview).
    pub fn preview(&mut self, cmd: &str, params: &Value) -> Result<Value> {
        {
            let st = self.doc_mut()?;
            let Some(it) = &st.interaction else { return Err(EngineError::Other("no interaction in progress".into())) };
            st.doc = it.doc.clone();
            st.selection = it.selection.clone();
        }
        let rw = cmd::distortcmds::perspective_rewrite(self, cmd, params);
        let (cmd, params) = rw.as_ref().map_or((cmd, params), |(c, p)| (c.as_str(), p));
        let r = self.execute(cmd, params);
        let params = self.noted(params);
        let st = self.doc_mut()?;
        if let Some(it) = &mut st.interaction {
            it.preview = Some((cmd.to_string(), params));
        }
        r
    }

    pub fn commit_interaction(&mut self) -> Result<()> {
        self.remember_pending_paint();
        let st = self.doc_mut()?;
        let Some(mut it) = st.interaction.take() else { return Ok(()) };
        let Some(preview) = it.preview.take() else { return Ok(()) };
        let perspective_again = it.perspective_again.take();
        st.keep_interaction(it);
        if preview.0 == "object.transform" {
            let m = cmd::matrix_param(&preview.1, "matrix");
            let copy = preview.1.get("copy").and_then(Value::as_bool).unwrap_or(false);
            if let Some(m) = m {
                st.last_transform = Some((m, copy));
                st.last_perspective = None;
            }
        }
        if perspective_again.is_some() {
            st.last_perspective = perspective_again;
        }
        self.journal_push(preview);
        Ok(())
    }

    /// Remember the paint a live preview applied (as its interaction is kept).
    pub(crate) fn remember_pending_paint(&mut self) {
        if let Some(p) = self.pending_paint.take() {
            self.remember_paint_now(&p);
        }
    }

    pub fn cancel_interaction(&mut self) -> Result<()> {
        self.pending_paint = None;
        self.doc_mut()?.undo_interaction();
        Ok(())
    }

    pub fn in_interaction(&self) -> bool {
        self.active().is_some_and(|d| d.interaction.is_some())
    }

    // ---------- transactions (batches) ----------

    /// Open a transaction (a control-channel `batch`): until [`Session::end_transaction`], what the
    /// commands change in each document becomes ONE undo step there, taken back by one Undo. It is
    /// labelled after the command when only one command edited that document, else `label`.
    ///
    /// Edits in a transaction work on the document in place: each document is remembered once,
    /// when the transaction first acts on it, instead of being copied by every edit (and its undo
    /// step), so N edits cost O(N) rather than O(N × objects). The price: an edit that fails can't
    /// be taken back alone. Commands refused before they change anything (unknown, unavailable,
    /// bad parameters: nearly every failure) fail alone, as outside a transaction. An edit that
    /// fails while changing a document (or a create whose `appearance` can't be applied) instead
    /// takes every document back to where the transaction found it: see
    /// [`Session::transaction_broken`].
    ///
    /// Selection, the revision counter, the dirty flag and the journal behave as they do outside
    /// one. A drag in progress keeps its own snapshot (its document's edits are the drag's). Returns
    /// `false`, doing nothing, when a transaction is already open (the outer one goes on).
    pub fn begin_transaction(&mut self, label: &str) -> bool {
        if self.txn.is_some() {
            return false;
        }
        self.txn = Some(TxnState { label: label.to_string(), broken: false });
        true
    }

    /// A transaction is open.
    pub fn in_transaction(&self) -> bool {
        self.txn.is_some()
    }

    /// An edit in the open transaction failed while changing a document: every document is back
    /// where the transaction found it, and the transaction should end now
    /// ([`Session::end_transaction`] then records nothing).
    pub fn transaction_broken(&self) -> bool {
        self.txn.as_ref().is_some_and(|t| t.broken)
    }

    /// Close the open transaction: each document it changed gets its one undo step (a broken
    /// transaction is rolled back instead).
    pub fn end_transaction(&mut self) {
        let Some(t) = self.txn.take() else { return };
        if t.broken {
            self.rollback_transaction_docs();
            return;
        }
        for st in &mut self.docs {
            st.commit_txn(&t.label);
        }
    }

    /// Close the open transaction, putting every document back as it found it.
    pub fn rollback_transaction(&mut self) {
        if self.txn.take().is_some() {
            self.rollback_transaction_docs();
        }
    }

    fn rollback_transaction_docs(&mut self) {
        for st in &mut self.docs {
            st.rollback_txn();
        }
    }

    /// An edit failed while changing a document in the open transaction: roll every document back
    /// and mark the transaction broken.
    fn break_transaction(&mut self) {
        if let Some(t) = &mut self.txn {
            t.broken = true;
            self.rollback_transaction_docs();
        }
    }

    /// Record what the open transaction changed in the active document so far as its undo step now,
    /// before something that works on the history itself (Undo, Redo); later edits start a new one.
    pub(crate) fn commit_active_txn(&mut self) {
        let Some(label) = self.txn.as_ref().map(|t| t.label.clone()) else { return };
        if let Some(st) = self.active_mut() {
            st.commit_txn(&label);
        }
    }

    /// Commands with enablement (for menus, palette, MCP `list_commands`).
    pub fn commands(&self) -> Vec<CommandInfo> {
        command_specs().iter().map(|c| c.info(self)).collect()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_adjust;
#[cfg(test)]
mod tests_appearance;
#[cfg(test)]
mod tests_assets;
#[cfg(test)]
mod tests_attributes;
#[cfg(test)]
mod tests_bboxrotate;
#[cfg(test)]
mod tests_blendfidelity;
#[cfg(test)]
mod tests_blendopts;
#[cfg(test)]
mod tests_blendspine;
#[cfg(test)]
mod tests_brushsym;
#[cfg(test)]
mod tests_build;
#[cfg(test)]
mod tests_charstroke;
#[cfg(test)]
mod tests_clip;
#[cfg(test)]
mod tests_clipboard;
#[cfg(test)]
mod tests_clipflavours;
#[cfg(test)]
mod tests_clippaint;
#[cfg(test)]
mod tests_cmdsplit;
#[cfg(test)]
mod tests_cmykflatten;
#[cfg(test)]
mod tests_colorguide;
#[cfg(test)]
mod tests_colorguidelib;
#[cfg(test)]
mod tests_colormgmt;
#[cfg(test)]
mod tests_colorthemes;
#[cfg(test)]
mod tests_containers;
#[cfg(test)]
mod tests_createappearance;
#[cfg(test)]
mod tests_css;
#[cfg(test)]
mod tests_cut;
#[cfg(test)]
mod tests_dashalign;
#[cfg(test)]
mod tests_distort;
#[cfg(test)]
mod tests_docsetup;
#[cfg(test)]
mod tests_draw2;
#[cfg(test)]
mod tests_editcolors;
#[cfg(test)]
mod tests_effectedit;
#[cfg(test)]
mod tests_emptytype;
#[cfg(test)]
mod tests_envelope;
#[cfg(test)]
mod tests_envelope_distort;
#[cfg(test)]
mod tests_envelope_edit;
#[cfg(test)]
mod tests_expand;
#[cfg(test)]
mod tests_eyedropper;
#[cfg(test)]
mod tests_file;
#[cfg(test)]
mod tests_fileinfo;
#[cfg(test)]
mod tests_finish;
#[cfg(test)]
mod tests_flatpresets;
#[cfg(test)]
mod tests_flatpreview;
#[cfg(test)]
mod tests_flatten;
#[cfg(test)]
mod tests_focal;
#[cfg(test)]
mod tests_fontlist;
#[cfg(test)]
mod tests_freeform;
#[cfg(test)]
mod tests_gradient;
#[cfg(test)]
mod tests_gradpanel;
#[cfg(test)]
mod tests_halftone;
#[cfg(test)]
mod tests_journal;
#[cfg(test)]
mod tests_knockout;
#[cfg(test)]
mod tests_labspots;
#[cfg(test)]
mod tests_layerclip;
#[cfg(test)]
mod tests_layers;
#[cfg(test)]
mod tests_layoutcheck;
#[cfg(test)]
mod tests_linked_stops;
#[cfg(test)]
mod tests_links;
#[cfg(test)]
mod tests_linkspanel;
#[cfg(test)]
mod tests_liquify;
#[cfg(test)]
mod tests_live;
#[cfg(test)]
mod tests_maskview;
#[cfg(test)]
mod tests_menucmds;
#[cfg(test)]
mod tests_models;
#[cfg(test)]
mod tests_narration;
#[cfg(test)]
mod tests_nativefile;
#[cfg(test)]
mod tests_newart;
#[cfg(test)]
mod tests_newdoc;
#[cfg(test)]
mod tests_objexpand;
#[cfg(test)]
mod tests_opacitymask;
#[cfg(test)]
mod tests_outlinestroke;
#[cfg(test)]
mod tests_overprint;
#[cfg(test)]
mod tests_package;
#[cfg(test)]
mod tests_paintproxy;
#[cfg(test)]
mod tests_panelcmds;
#[cfg(test)]
mod tests_pathops;
#[cfg(test)]
mod tests_pattern;
#[cfg(test)]
mod tests_pdffidelity;
#[cfg(test)]
mod tests_pdfmarks;
#[cfg(test)]
mod tests_pdfpresets;
#[cfg(test)]
mod tests_pdfraster;
#[cfg(test)]
mod tests_persp_planes;
#[cfg(test)]
mod tests_persp_select;
#[cfg(test)]
mod tests_persp_text;
#[cfg(test)]
mod tests_perspgrid;
#[cfg(test)]
mod tests_place;
#[cfg(test)]
mod tests_plugins;
#[cfg(test)]
mod tests_prefs;
#[cfg(test)]
mod tests_prefwire;
#[cfg(test)]
mod tests_previewbounds;
#[cfg(test)]
mod tests_print;
#[cfg(test)]
mod tests_printadvanced;
#[cfg(test)]
mod tests_printpresets;
#[cfg(test)]
mod tests_printpreview;
#[cfg(test)]
mod tests_printps;
#[cfg(test)]
mod tests_printtiling;
#[cfg(test)]
mod tests_proxyitems;
#[cfg(test)]
mod tests_puppetwarp;
#[cfg(test)]
mod tests_rastersettings;
#[cfg(test)]
mod tests_recolor;
#[cfg(test)]
mod tests_recovery;
#[cfg(test)]
mod tests_registration;
#[cfg(test)]
mod tests_save;
#[cfg(test)]
mod tests_saveoptions;
#[cfg(test)]
mod tests_scalestrokes;
#[cfg(test)]
mod tests_slices;
#[cfg(test)]
mod tests_splats;
#[cfg(test)]
mod tests_strokegeom;
#[cfg(test)]
mod tests_strokegradient;
#[cfg(test)]
mod tests_strokereach;
#[cfg(test)]
mod tests_strokeux;
#[cfg(test)]
mod tests_stylelib;
#[cfg(test)]
mod tests_stylepanel;
#[cfg(test)]
mod tests_styles;
#[cfg(test)]
mod tests_swatchcmds;
#[cfg(test)]
mod tests_swatches;
#[cfg(test)]
mod tests_swatchlib;
#[cfg(test)]
mod tests_targeting;
#[cfg(test)]
mod tests_textedit;
#[cfg(test)]
mod tests_textimport;
#[cfg(test)]
mod tests_tikz;
#[cfg(test)]
mod tests_tileedge;
#[cfg(test)]
mod tests_tints;
#[cfg(test)]
mod tests_toolsettings;
#[cfg(test)]
mod tests_transaction;
#[cfg(test)]
mod tests_transparencygrid;
#[cfg(test)]
mod tests_typearea;
#[cfg(test)]
mod tests_units;
#[cfg(test)]
mod tests_webexport;
#[cfg(test)]
mod tests_widthpoints;
#[cfg(test)]
mod tests_widthprofiles;
#[cfg(test)]
mod tests_widthtool;
#[cfg(test)]
mod tests_xform;
