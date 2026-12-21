//! The menu bar (Illustrator's menu tree) and UI-level commands.
//!
//! Items bound to a command id run through [`SplinxApp::run`]. Items not implemented yet are
//! listed (disabled, with their shortcut) so the full surface is visible and discoverable; the
//! parity tracker drives them to "done".

use serde::Serialize;
use serde_json::{Value, json};

use splinx_engine::cmd::fileio::SaveMode;

use crate::SplinxApp;
use crate::io;
use crate::state::{DockTab, ICON_PANELS, next_zoom};
use crate::theme::{self, Brightness, Tokens};
use crate::widgets;

#[derive(Clone, Debug)]
pub enum Item {
    /// (label, command id, params)
    Cmd(&'static str, &'static str, Value),
    /// Not implemented yet: its label only. An item without a command never shows a shortcut (its
    /// keys do nothing).
    Todo(&'static str),
    Sub(&'static str, Vec<Item>),
    Sep,
    /// Section header (disabled label, e.g. "Vector Effects").
    Header(&'static str),
}

fn c(label: &'static str, id: &'static str) -> Item {
    Item::Cmd(label, id, Value::Null)
}
fn cp(label: &'static str, id: &'static str, p: Value) -> Item {
    Item::Cmd(label, id, p)
}
fn sub(label: &'static str, items: Vec<Item>) -> Item {
    Item::Sub(label, items)
}
use Item::Sep;

/// Where Help › Splinx Help… (F1) goes: the documentation site.
pub const DOCS_URL: &str = "https://splinx-docs.vercel.app/docs";

/// UI-level commands: (id, label, shortcut, params doc).
pub const UI_COMMANDS: &[(&str, &str, &str, &str)] = &[
    (
        "app.language",
        "Interface Language",
        "",
        "{lang: auto|<code>} the interface language, persisted as the `interfaceLanguage` preference (`auto` follows the system locale; the interface is English only for now, so the one code is en)",
    ),
    ("file.open", "Open…", "Cmd+O", "{path?}"),
    (
        "deck.open",
        "Open Deck…",
        "",
        "{path?} open a deck (an sx.deck folder with deck.json; its deck.json; or its built PDF build/<slug>.pdf) in the Deck view: its slides from the built PDF, animations playing in place; no path: the open dialog → deck.status",
    ),
    ("deck.close", "Close Deck", "", "{} close the deck open in the Deck view"),
    ("deck.show", "Show Deck", "", "{on?: bool} show the Deck view (or the documents again); toggles when omitted"),
    (
        "deck.goto",
        "Go to Slide",
        "",
        "{slide, play?: bool} show that slide (1-based) of the open deck; play: play its animation from the previous stop → deck.status",
    ),
    (
        "deck.next",
        "Next Slide",
        "",
        "{} the deck's next press: finish the animation playing, else the next slide (playing its animation) → deck.status",
    ),
    ("deck.back", "Previous Slide", "", "{} the deck's slide before, as it ends → deck.status"),
    (
        "deck.edit",
        "Edit Slide",
        "",
        "{slide?} edit the slide shown (or that one): an animation slide opens its script in the Script panel (Run renders it into the deck again and rebuilds), a text slide opens the main .tex at its frame in the Deck view's editor",
    ),
    ("deck.save", "Save Deck Source", "", "{} save the Deck view's editor (the main .tex); a rebuild follows"),
    (
        "deck.rebuild",
        "Rebuild Deck",
        "",
        "{animations?: [base]} rebuild in the background: the animations whose script changed (or those named) with Anim.beamer, then the PDF (python -m splinx deck build DIR --only pdf); the pages that changed redraw, the slide shown stays; a LaTeX error shows inline (deck.status buildError)",
    ),
    (
        "deck.present",
        "Present Deck",
        "",
        "{on?: bool, presenter?: bool, resetTimer?: bool} present the open deck full screen from the slide shown (F5 in the Deck view; Esc leaves, B blanks); presenter: the presenter view (current and next slide, notes, timer; S switches, R resets the timer) or the audience's",
    ),
    (
        "deck.notes",
        "Slide Notes",
        "",
        "{slide?, all?: bool} the speaker notes of the slide shown (or that one, 1-based) → {slide, slides: [first, last], title, notes}; all: every slide's → {slides: […]}",
    ),
    (
        "deck.setNotes",
        "Set Slide Notes",
        "",
        "{slide?, notes} set the speaker notes of the slide shown (or that one): plain text, written into its frame in the source as Beamer's \\note (\"\" removes them); undoable with deck.undo",
    ),
    (
        "deck.moveSlide",
        "Move Slide",
        "",
        "{slide?, to? | by?} move the frame of the slide shown (or that one) to where the frame of slide `to` is, or `by` frames (−1 up, 1 down; ⌥↑ ⌥↓ in the Deck view): its lines move in the source, the view shows the new order at once and rebuilds; undoable with deck.undo",
    ),
    ("deck.undo", "Undo Deck Change", "", "{} undo the deck's last change of notes or slide order (⌘Z in the Deck view)"),
    ("deck.redo", "Redo Deck Change", "", "{} redo the deck change last undone (⇧⌘Z in the Deck view)"),
    (
        "deck.sheet",
        "Deck Contact Sheet",
        "",
        "{slides?: [first, last], cols?, width?} the deck's slides side by side in one PNG → {pngBase64, width, height, slides: [{slide, title, animation}]}",
    ),
    (
        "deck.status",
        "Deck Status",
        "",
        "{} the open deck: dir, title, pdf, slides, current (1-based), frame {title, line, slides}, playing, animations [{slides, base, frames, fps, keyframes, script}]",
    ),
    (
        "file.save",
        "Save",
        "Cmd+S",
        "{path?, format?, options?, svg?: {…SVG options}} = document.save, written through the app (a document saved as SVG, PDF or .ai, or opened from one Save can write back, saves as that again, with the same options); with no path known (never saved, converted) the Save As panel asks first",
    ),
    (
        "file.place",
        "Place…",
        "Cmd+Shift+P",
        "{path? | paths?} no file: pick files, then the Place dialog (Link, Template, Replace); paths: that dialog for them; path (or name+dataBase64, …file.place params): file.place, centred in the view (a PDF with several pages or a password and no page opens the Place PDF dialog first)",
    ),
    ("file.openRecent1", "Open Recent File 1", "", "{}"),
    ("file.openRecent2", "Open Recent File 2", "", "{}"),
    ("file.openRecent3", "Open Recent File 3", "", "{}"),
    ("file.openRecent4", "Open Recent File 4", "", "{}"),
    ("file.openRecent5", "Open Recent File 5", "", "{}"),
    ("file.openRecent6", "Open Recent File 6", "", "{}"),
    ("file.openRecent7", "Open Recent File 7", "", "{}"),
    ("file.openRecent8", "Open Recent File 8", "", "{}"),
    ("file.openRecent9", "Open Recent File 9", "", "{}"),
    ("file.openRecent10", "Open Recent File 10", "", "{}"),
    ("view.goto1", "Saved View 1", "", "{pane?} go to the 1. saved view"),
    ("view.goto2", "Saved View 2", "", "{pane?} go to the 2. saved view"),
    ("view.goto3", "Saved View 3", "", "{pane?} go to the 3. saved view"),
    ("view.goto4", "Saved View 4", "", "{pane?} go to the 4. saved view"),
    ("view.goto5", "Saved View 5", "", "{pane?} go to the 5. saved view"),
    ("view.goto6", "Saved View 6", "", "{pane?} go to the 6. saved view"),
    ("view.goto7", "Saved View 7", "", "{pane?} go to the 7. saved view"),
    ("view.goto8", "Saved View 8", "", "{pane?} go to the 8. saved view"),
    ("view.goto9", "Saved View 9", "", "{pane?} go to the 9. saved view"),
    ("view.goto10", "Saved View 10", "", "{pane?} go to the 10. saved view"),
    ("select.recall1", "Saved Selection 1", "", "{} select the 1. saved selection"),
    ("select.recall2", "Saved Selection 2", "", "{} select the 2. saved selection"),
    ("select.recall3", "Saved Selection 3", "", "{} select the 3. saved selection"),
    ("select.recall4", "Saved Selection 4", "", "{} select the 4. saved selection"),
    ("select.recall5", "Saved Selection 5", "", "{} select the 5. saved selection"),
    ("select.recall6", "Saved Selection 6", "", "{} select the 6. saved selection"),
    ("select.recall7", "Saved Selection 7", "", "{} select the 7. saved selection"),
    ("select.recall8", "Saved Selection 8", "", "{} select the 8. saved selection"),
    ("select.recall9", "Saved Selection 9", "", "{} select the 9. saved selection"),
    ("select.recall10", "Saved Selection 10", "", "{} select the 10. saved selection"),
    ("select.recall11", "Saved Selection 11", "", "{} select the 11. saved selection"),
    ("select.recall12", "Saved Selection 12", "", "{} select the 12. saved selection"),
    ("select.recall13", "Saved Selection 13", "", "{} select the 13. saved selection"),
    ("select.recall14", "Saved Selection 14", "", "{} select the 14. saved selection"),
    ("select.recall15", "Saved Selection 15", "", "{} select the 15. saved selection"),
    ("select.recall16", "Saved Selection 16", "", "{} select the 16. saved selection"),
    ("select.recall17", "Saved Selection 17", "", "{} select the 17. saved selection"),
    ("select.recall18", "Saved Selection 18", "", "{} select the 18. saved selection"),
    ("select.recall19", "Saved Selection 19", "", "{} select the 19. saved selection"),
    ("select.recall20", "Saved Selection 20", "", "{} select the 20. saved selection"),
    ("select.recall21", "Saved Selection 21", "", "{} select the 21. saved selection"),
    ("select.recall22", "Saved Selection 22", "", "{} select the 22. saved selection"),
    ("select.recall23", "Saved Selection 23", "", "{} select the 23. saved selection"),
    ("select.recall24", "Saved Selection 24", "", "{} select the 24. saved selection"),
    ("select.recall25", "Saved Selection 25", "", "{} select the 25. saved selection"),
    ("type.recentFont1", "Recent Font 1", "", "{} apply the 1. most recently used font"),
    ("type.recentFont2", "Recent Font 2", "", "{} apply the 2. most recently used font"),
    ("type.recentFont3", "Recent Font 3", "", "{} apply the 3. most recently used font"),
    ("type.recentFont4", "Recent Font 4", "", "{} apply the 4. most recently used font"),
    ("type.recentFont5", "Recent Font 5", "", "{} apply the 5. most recently used font"),
    ("type.recentFont6", "Recent Font 6", "", "{} apply the 6. most recently used font"),
    ("type.recentFont7", "Recent Font 7", "", "{} apply the 7. most recently used font"),
    ("type.recentFont8", "Recent Font 8", "", "{} apply the 8. most recently used font"),
    ("type.recentFont9", "Recent Font 9", "", "{} apply the 9. most recently used font"),
    ("type.recentFont10", "Recent Font 10", "", "{} apply the 10. most recently used font"),
    ("type.recentFont11", "Recent Font 11", "", "{} apply the 11. most recently used font"),
    ("type.recentFont12", "Recent Font 12", "", "{} apply the 12. most recently used font"),
    ("type.recentFont13", "Recent Font 13", "", "{} apply the 13. most recently used font"),
    ("type.recentFont14", "Recent Font 14", "", "{} apply the 14. most recently used font"),
    ("type.recentFont15", "Recent Font 15", "", "{} apply the 15. most recently used font"),
    (
        "type.increaseSize",
        "Increase Font Size",
        "Cmd+Shift+.",
        "{} make the type (the selected text while typing, else the selected text objects) larger by the Size/Leading preference (text.nudgeStyle)",
    ),
    ("type.decreaseSize", "Decrease Font Size", "Cmd+Shift+,", "{} make the type smaller by the Size/Leading preference (text.nudgeStyle)"),
    ("file.clearRecent", "Clear Recent Files", "", "{}"),
    ("type.findFont", "Find Font…", "", "{} open the Find Font dialog (engine: text.fonts / text.replaceFont / select.font)"),
    ("file.recentFiles", "Recent Files", "", "{} → [path…] most recent first"),
    (
        "file.export.svg",
        "Export As SVG…",
        "",
        "{} opens SVG Options; with params = document.export {path?, svg?: {…SVG options}, range?…} (a .svgz path writes it gzipped)",
    ),
    ("file.export.png", "Export As PNG…", "", "{path?, …document.export options}; no path: pick the file, then PNG Options"),
    (
        "file.export.lottie",
        "Export As Lottie…",
        "",
        "{path?, …anim.exportLottie options} the keyframe animation as Lottie JSON for web and app players; no path: pick the file",
    ),
    (
        "file.export.tikz",
        "Export As TikZ…",
        "",
        "{path?, …file.exportTikz options (standalone, units, decimals, selectedOnly)} the artboard (selectedOnly: the selection) as TikZ code in a .tex file; no path: pick the file (the web downloads it); the images it includes are written next to it",
    ),
    (
        "file.exportForScreens",
        "Export for Screens…",
        "Cmd+Alt+E",
        "{} opens the dialog (on the document's last settings); with params = document.exportForScreens (no folder on the web: downloads the files or the zip; openLocation: shows the first file in the file manager)",
    ),
    ("file.documentSetup", "Document Setup…", "Cmd+Alt+P", "{}"),
    ("file.newDialog", "New…", "Cmd+N", "{} opens the New Document dialog"),
    ("app.home", "Home", "", "{} shows the Home screen (new file presets, Open) over the open documents; choosing a document tab returns to it"),
    (
        "edit.preferences",
        "Preferences…",
        "Cmd+K",
        "{category?, focus?: a preference key} open Preferences (at that preference's field, given the keyboard; engine: prefs.get / prefs.set / prefs.list)",
    ),
    ("edit.keyboardShortcuts", "Keyboard Shortcuts…", "Cmd+Alt+Shift+K", "{}"),
    ("shortcuts.set", "Set Keyboard Shortcut", "", "{id: command id or tool:<id>, shortcut: \"Cmd+Shift+K\" | \"\" (none) | null (default), force?}"),
    ("shortcuts.list", "List Keyboard Shortcuts", "", "{query?} → [{id, label, group, shortcut, default, overridden}]"),
    ("shortcuts.conflicts", "Keyboard Shortcut Conflicts", "", "{} → [{shortcut, ids}]"),
    ("shortcuts.reset", "Reset Keyboard Shortcuts", "", "{}"),
    (
        "shortcuts.preset",
        "Keyboard Shortcut Set",
        "",
        "{name: \"Splinx Defaults\"} (names of earlier versions, such as \"Classic Defaults\", are accepted)",
    ),
    ("shortcuts.export", "Export Keyboard Shortcuts…", "", "{path?}"),
    ("shortcuts.import", "Import Keyboard Shortcuts…", "", "{path? | data?}"),
    ("view.outline", "Outline", "Cmd+Y", "{pane?} toggle Outline/Preview (in a split view, of the active pane, or of `pane`)"),
    ("view.pixelPreview", "Pixel Preview", "Cmd+Alt+Y", "{}"),
    ("view.trimView", "Trim View", "", "{} toggle: hide everything outside the artboards"),
    ("view.cornerWidget", "Hide Corner Widget", "", "{} toggle the live corner widgets"),
    ("view.snapToPixel", "Snap to Pixel", "", "{} toggle: drawing and moving land on whole pixels"),
    ("view.textThreads", "Hide Text Threads", "Cmd+Shift+Y", "{} toggle the thread lines between threaded text frames"),
    ("view.gradientAnnotator", "Hide Gradient Annotator", "Cmd+Alt+G", "{} toggle the Gradient tool's annotator"),
    ("type.hiddenCharacters", "Show Hidden Characters", "Cmd+Alt+I", "{} toggle markers for spaces, paragraph ends and story ends"),
    ("effect.last", "Last Effect…", "Cmd+Alt+Shift+E", "{} open the dialog of the last effect applied"),
    ("view.zoomIn", "Zoom In", "Cmd+=", "{pane?}"),
    ("view.zoomOut", "Zoom Out", "Cmd+-", "{pane?}"),
    ("view.fitArtboard", "Fit Artboard in Window", "Cmd+0", "{pane?}"),
    ("view.fitAll", "Fit All in Window", "Cmd+Alt+0", "{pane?}"),
    ("view.actualSize", "Actual Size", "Cmd+1", "{pane?}"),
    ("view.zoomSelection", "Zoom to Selection", "", "{pane?} fit the view on the selection, with a margin → {zoom}"),
    ("view.setZoom", "Set Zoom", "", "{zoom: percent, center?: [x,y], pane?}"),
    (
        "view.split",
        "Split View",
        "",
        "{mode?: off|horizontal|vertical, ratio?: 0.15..0.85, active?: 0|1, detail?: bool} two canvases on the same document in this window, each with its own zoom, scroll, rotation and Outline/Preview, sharing the document, selection and undo: horizontal = side by side, vertical = stacked, off = one canvas (the active pane's view stays). ratio: the first (left or top) pane's share; active: the pane view commands and shortcuts act on; detail: zoom pane 1 to the selection (a split opens that way). The view commands take `pane` (0|1, left|right, top|bottom, overview|detail, active, other) to act on one pane → {mode, ratio, active, panes: [{pane, zoom, center, rotation, outline, rect}]}",
    ),
    ("view.split.sideBySide", "Side by Side", "Cmd+\\", "{} split the canvas into two panes side by side; again: one canvas → view.split's result"),
    (
        "view.split.stacked",
        "Stacked",
        "Cmd+Shift+\\",
        "{} split the canvas into two panes, one above the other; again: one canvas → view.split's result",
    ),
    ("view.split.single", "Single", "", "{} one canvas again, keeping the active pane's view → view.split's result"),
    ("view.split.nextPane", "Next Pane", "Cmd+Alt+\\", "{} make the other pane of the split view the active one → view.split's result"),
    (
        "view.goToArtboard",
        "Go to Artboard",
        "",
        "{index: 0-based number | \"first\" | \"previous\" | \"next\" | \"last\", pane?} make that artboard the status bar navigator's (the one Fit Artboard in Window and Actual Size show) and fit it in the window → {index}",
    ),
    ("view.edges", "Hide Edges", "Cmd+H", "{}"),
    ("view.artboards", "Hide Artboards", "Cmd+Shift+H", "{}"),
    ("view.rulers", "Show Rulers", "Cmd+R", "{}"),
    (
        "view.globalRulers",
        "Change to Global Rulers",
        "Cmd+Alt+R",
        "{} switch the rulers between artboard rulers (0 at the active artboard's top-left corner, the default) and global rulers (0 at the canvas origin); the menu item names the other kind",
    ),
    (
        "view.videoRulers",
        "Show Video Rulers",
        "",
        "{} show or hide each artboard's video safe areas: action-safe (90 % of the frame), title-safe (80 %) and centre marks (artboard.safeAreas gives the same rectangles)",
    ),
    ("view.boundingBox", "Hide Bounding Box", "Cmd+Shift+B", "{}"),
    ("view.guides", "Hide Guides", "Cmd+;", "{}"),
    ("view.smartGuides", "Smart Guides", "Cmd+U", "{}"),
    ("view.grid", "Show Grid", "Cmd+'", "{}"),
    ("view.snapToGrid", "Snap to Grid", "Cmd+Shift+'", "{}"),
    ("view.snapToPoint", "Snap to Point", "Cmd+Alt+'", "{}"),
    (
        "view.snapToGlyph",
        "Snap to Glyph",
        "",
        "{} with Smart Guides on, drawing and moving also snap to type: each line's baseline, x-height, cap height, ascender and descender, and each glyph's bounds (text.glyphGuides lists them); toggles",
    ),
    ("view.presentation", "Presentation Mode", "Shift+F", "{}"),
    ("view.screenMode", "Screen Mode", "F", "{mode?: 0..2} (no param cycles)"),
    ("view.rotateReset", "Reset Rotate View", "Cmd+Shift+1", "{pane?}"),
    ("window.control", "Control", "", "{}"),
    ("window.toolbar", "Tools", "", "{}"),
    ("window.toolbarColumns", "Toolbar: Single/Double Column", "", "{}"),
    ("window.toolbarAdvanced", "Toolbar: Advanced / Basic", "", "{}"),
    ("window.taskBar", "Contextual Task Bar", "", "{}"),
    (
        "window.toolDock",
        "Tool Dock",
        "",
        "{on?: bool} the tools float in a dock at the bottom of the canvas (true) or stand in the column at the left (false); toggles when omitted",
    ),
    ("window.iconColumn", "Panel Icons", "", "{on?: bool} show the column of panel icons beside the Inspector; toggles when omitted"),
    (
        "window.compactMenu",
        "Compact Menu",
        "",
        "{on?: bool} without a native menu bar, put the menus behind one menu button in the top bar; toggles when omitted",
    ),
    (
        "window.quietChrome",
        "Quiet Status Bar",
        "",
        "{on?: bool} a slim, dim status bar with the tool hint, and document tabs only while several documents are open; toggles when omitted",
    ),
    ("window.dock", "Panels", "Tab", "{} show/hide all panels"),
    ("window.panel", "Show Panel", "", "{panel: id} e.g. layers, swatches, stroke (case-insensitive; display labels like \"Layers\" work too)"),
    (
        "window.collapseDock",
        "Collapse Panels to Icons",
        "",
        "{collapsed?: bool} collapse the dock's Properties | Layers | Libraries group to icons (true), expand it (false) or toggle (omitted), as the double arrow at the top of the dock does; returns the new state",
    ),
    (
        "window.brightness",
        "Theme",
        "",
        "{brightness: system|light|dark} (system follows the light or dark appearance of the operating system; the older levels mediumDark and mediumLight read as dark and light)",
    ),
    (
        "window.workspace",
        "Workspace",
        "",
        "{name} switch workspace (Studio, Classic, Essentials Classic, Painting, …; Essentials, the old name of Classic, works too)",
    ),
    ("window.workspace.reset", "Reset Essentials", "", "{} reset the current workspace"),
    ("window.workspace.new", "New Workspace…", "", "{name?} save the current layout"),
    ("window.workspace.manage", "Manage Workspaces…", "", "{}"),
    ("window.workspace.delete", "Delete Workspace", "", "{name}"),
    ("window.workspace.rename", "Rename Workspace", "", "{name, to}"),
    ("window.workspace.list", "List Workspaces", "", "{}"),
    ("window.nextDocument", "Next Document", "Cmd+Alt+Right", "{} make the next open document (tab) the current one, wrapping around → {index}"),
    (
        "window.previousDocument",
        "Previous Document",
        "Cmd+Alt+Left",
        "{} make the previous open document (tab) the current one, wrapping around → {index}",
    ),
    (
        "timeline.show",
        "Timeline",
        "Alt+Cmd+T",
        "{on?: bool, keep?: bool} show or hide the Timeline under the canvas: the document's keyframe animation (anim.*) at a playhead, the canvas showing that moment; toggles when omitted. Hidden, the canvas shows the document at rest, or with keep: true still the frame at the playhead (expression values and all; a view only, edits reach the rest pose) until the Timeline shows again",
    ),
    ("timeline.seek", "Move Playhead", "", "{t: s} move the Timeline's playhead (opens it); the canvas shows the document then"),
    (
        "timeline.play",
        "Play Animation",
        "",
        "{on?: bool} play or pause the keyframe animation from the playhead (from the start when at the end) → playing",
    ),
    (
        "timeline.record",
        "Record Keyframes",
        "",
        "{on?: bool} Record: moving, turning, scaling, fading or recolouring objects on the canvas (or by command) at the playhead sets keys instead of changing the drawing → on; toggles when omitted",
    ),
    (
        "timeline.status",
        "Timeline Status",
        "",
        "{} → {open, t, playing, record, view: [from, to] the seconds shown across the rows, snap, workArea: [from, to] or null, sound: the sound lanes shown (narration, sound, music), audioClock: playback follows the sound}",
    ),
    (
        "timeline.view",
        "Zoom Timeline",
        "",
        "{from?: s, to?: s, fit?: bool (the whole timeline), row?: the first row shown (more than 12 rows scroll)} zoom the Timeline's rows to show from..to (kept inside the timeline, at least four frames), as Cmd + scroll over the rows does; no params → the view → {from, to, fit, row}",
    ),
    (
        "timeline.selectKeys",
        "Select Keyframes",
        "",
        "{keys?: [{id, prop, t}], all?: bool, add?: bool} select keyframes on the Timeline (box select and Shift-click do it by hand); they move, nudge (, and .), copy, delete and take eases together → {selected, keys}",
    ),
    (
        "timeline.copyKeys",
        "Copy Keyframes",
        "",
        "{} copy the Timeline's selected keyframes (anim.copyKeys); ⌘C over the Timeline → {copied, objects, span}",
    ),
    (
        "timeline.pasteKeys",
        "Paste Keyframes",
        "",
        "{} paste the copied keyframes at the playhead onto the selected objects, else onto those they came from (anim.pasteKeys); they become the selection; ⌘V over the Timeline → {pasted, keys}",
    ),
    (
        "timeline.camera",
        "View Through Camera",
        "",
        "{on?: bool} while the Timeline plays, the canvas shows the page through the document camera (anim.camera.*), as rendered frames do; paused, it shows the page and the camera's frame; toggles when omitted → on",
    ),
    (
        "timeline.onion",
        "Onion Skin",
        "",
        "{on?: bool, before?: 0–10 ghosts (2), after?: 0–10 (2), step?: frames between ghosts (3), tint?: bool (past blue, future green; true), fade?: bool (fainter with distance; true)} paused, the canvas shows ghosts of the animated objects before and after the playhead under them, to judge spacing and arcs while keying (a view only: frames and exports never have them; anim.onion renders the same picture); toggles when omitted (settings alone leave it as it is) → {on, before, after, step, tint, fade}",
    ),
    (
        "timeline.sketch",
        "Motion Sketch",
        "",
        "{on?: bool} arm Motion Sketch for the one selected object: a drag on the canvas plays the Timeline from the playhead and records the pointer; let go, the drag becomes position keys (anim.sketch, within 3 pt); Esc cancels; toggles when omitted → on",
    ),
    (
        "timeline.cache",
        "Frame Cache",
        "",
        "{on?: bool (true), budget?: MB (16–16384; 512), clear?: true} the Timeline's frame cache: rendered frames of the canvas's view over the work area, drawn ahead of the playhead in the background so playback shows each frame as a picture already drawn; edits, zoom or panning empty it; its frames show as a green line along the ruler; no params → {on, frames, ranges: [[from, to] s], mb, budget}",
    ),
    (
        "timeline.search",
        "Search Timeline Rows",
        "",
        "{text?: words | null} show only the Timeline rows whose object or property name holds the words (an object that matches keeps all its rows), as the search field above the rows does; null closes the search; no params → the search → {text}",
    ),
    (
        "timeline.snap",
        "Snap in Timeline",
        "",
        "{on?: bool} dragged keys, markers, work area ends and the playhead snap to keys, markers, spoken words, the playhead and the work area within 7 pt (else to frames); toggles when omitted → on",
    ),
    ("agent.panel", "Agent", "Cmd+E", "{on?: bool} show or hide the Agent panel, a chat with a coding agent (desktop); toggles when omitted"),
    ("agent.float", "Float Agent Panel", "", "{on?: bool} float the Agent panel over the window, or dock it at the right edge; toggles when omitted"),
    ("agent.new", "New Agent Chat", "", "{} start a new, empty chat in the Agent panel"),
    ("agent.setInput", "Set Agent Input", "", "{text} put text in the Agent panel's input box"),
    (
        "agent.rewind",
        "Edit Agent Message",
        "",
        "{index: an entry of agent.status (a message of yours, or an answer: back to the message it answers), resend?: bool} take the chat back to just before that message: with resend it is asked again (Retry), else its text and attachments go back in the input to edit and send (Edit); the agent starts a new session that gets the conversation before it → {entries}",
    ),
    (
        "agent.placeMedia",
        "Place Agent Picture",
        "",
        "{path} place a picture the agent made on the canvas, embedded, scaled down to fit the artboard when larger, selected",
    ),
    (
        "agent.point",
        "Point at the Canvas",
        "",
        "{on?: bool} or {x0, y0, x1, y1: document points} point the agent at part of the canvas: with a box, its picture (the box marked) and what is in it go with the next message; else the canvas waits for a box to be dragged (Esc cancels) → on, or {pointed}",
    ),
    ("agent.changes", "Agent Changes", "", "{} what the agent's turns changed → {changes: [{id, documents: [titles], undone}]}"),
    (
        "agent.undoTurn",
        "Undo Agent Changes",
        "",
        "{id: agent.changes} put the documents a turn changed back as they were before it (one undo step each)",
    ),
    ("agent.redoTurn", "Redo Agent Changes", "", "{id: agent.changes} put back the agent's version of the documents a turn changed"),
    (
        "agent.compare",
        "Compare Agent Changes",
        "",
        "{id: agent.changes, document?: n, on?: bool} show the documents a turn changed before and after, a slider between (Esc closes)",
    ),
    (
        "agent.branch",
        "Branch Agent Chat",
        "",
        "{index: an entry of agent.status} a new chat with the conversation up to and including that entry (the chat you were in stays in the history as it was); its next message continues from there → {entries}",
    ),
    ("agent.send", "Send to Agent", "", "{text?} send text (default: what the input box holds) to the agent → {entries}"),
    (
        "agent.status",
        "Agent Status",
        "",
        "{} the Agent panel: {open, floating, agent, command, model, workingDir, input, entries: [{kind, text, …}], activity: {expandAll, groups: [{start, end, live, open, summary, failed}]}}",
    ),
    (
        "agent.use",
        "Choose Agent",
        "",
        "{agent: claude|codex|custom, command?} the agent the Agent panel talks to (Claude Code or Codex through their ACP adapters, or a command that speaks ACP; command sets the custom one) → {agent, command}",
    ),
    (
        "agent.model",
        "Choose Agent Model",
        "",
        "{model} the model the Agent panel asks the current agent for (a value of its model option), remembered per agent",
    ),
    (
        "agent.permission",
        "Answer Agent Permission",
        "",
        "{request, option: once|workspace|deny} answer the agent's permission request: allow once, allow for this workspace (remembered for the working folder), or deny (denied for the rest of the turn)",
    ),
    (
        "agent.permissions",
        "Agent Workspace Permissions",
        "",
        "{forget?: bool} what was allowed for the agent's working folder → {folder, allowed: [keys]}; forget: true forgets it → {folder, forgotten}",
    ),
    ("agent.stop", "Stop Agent", "", "{} stop the agent's turn under way"),
    (
        "agent.voice.listen",
        "Talk to the Agent",
        "",
        "{on?: true, send?: false} start listening (dictation into the Agent panel's input), or with on: false stop and transcribe, sending the text when send",
    ),
    ("agent.voice.cancel", "Cancel Dictation", "", "{} stop listening and throw the recording away"),
    ("agent.voice.speak", "Speak Replies", "", "{on?} read the agent's replies aloud as they stream in (toggles without on) → on"),
    ("agent.voice.hush", "Stop Speaking", "", "{} stop reading the reply aloud"),
    ("agent.voice.say", "Say", "", "{text} say text (Markdown: only its prose) in the reading voice"),
    (
        "agent.voice.status",
        "Voice Status",
        "",
        "{} → {listening, transcribing, speaking, error, dictation, voice, speak, sendOnRelease, keys: {wispr, openai, elevenlabs: \"env\"|\"saved\"|null}}",
    ),
    (
        "agent.voice.settings",
        "Voice Settings",
        "",
        "{dictation?: \"local\"|\"wispr\"|\"wispr-app\"|\"openai\"|\"elevenlabs\", localModel?: \"fast\"|\"good\"|\"best\", voice?: \"system\"|\"openai\"|\"elevenlabs\", systemVoice?, openaiVoice?, openaiListenModel?, openaiTtsModel?, elevenlabsVoice?, elevenlabsModel?, speed?: 0.5–2, sendOnRelease?, speak?, words?: comma-separated} change the voice settings → the status",
    ),
    (
        "agent.voice.download",
        "Download Speech Model",
        "",
        "{model?: \"fast\"|\"good\"|\"best\" (the chosen one)} download a local Whisper model for dictation on this computer (agent.voice.status reports its progress) → {model}",
    ),
    ("agent.voice.cancelDownload", "Stop Speech Model Download", "", "{} stop the model download under way"),
    (
        "agent.voice.setKey",
        "Save Voice API Key",
        "",
        "{service: \"wispr\"|\"openai\"|\"elevenlabs\", key} save a speech service's API key (empty: forget it; an environment variable wins)",
    ),
    ("ui.voiceSettings", "Voice Settings…", "", "{} the Voice Settings dialog: dictation engine, voice, speed, API keys, test"),
    (
        "agent.ask",
        "Ask the User",
        "",
        "{questions: [{header?, question, options: [{label, description?}], multiSelect?}], timeout?: seconds} show 1–4 structured questions as a card in the Agent panel (the ask_user MCP tool) → {id}; agent.askStatus reads the answers",
    ),
    (
        "agent.askStatus",
        "Agent Question Status",
        "",
        "{id} an agent.ask card → {state: open|answered|skipped|cancelled|expired, answers?: [{header, question, answer, selected, other}], summary?}",
    ),
    (
        "agent.signIn",
        "Sign In to Agent",
        "",
        "{method?, terminal?: bool, cancel?: bool} sign the chosen agent in its own way: a method the agent runs itself goes through ACP authenticate (Codex: the browser opens), a terminal one (Claude Code: claude auth login) runs in the panel's terminal, where a pasted code goes from the input; the session then starts again and the message that needed the login is sent again. terminal: open Terminal with the agent's login instead; cancel: stop a sign-in under way. Splinx never reads, stores or shows credentials → {method, kind}",
    ),
    ("agent.signOut", "Sign Out of Agent", "", "{} run the chosen agent's own logout (ACP logout) → {started}"),
    (
        "agent.authStatus",
        "Agent Sign-In Status",
        "",
        "{refresh?: bool} who the chosen agent says is signed in (refresh asks it again in the background) → {state: checking|signedIn|apiKey|signedOut|unknown, label, email, methods, logout, signingIn, terminal}",
    ),
    ("agent.retry", "Retry Agent", "", "{} start the agent's session again and resend the last message (after signing in) → {resent}"),
    (
        "agent.answer",
        "Answer Agent Question",
        "",
        "{id?, answers?: {question: label | [labels] | text}, skip?: bool} submit the Agent panel's open question card (default: the newest); answers set it first, a question named by its index, header or text, text that isn't a label being the Other… answer; skip goes on without answering → {id, answer}",
    ),
    (
        "agent.shell",
        "Run Shell Command",
        "",
        "{command} run a shell command in the Agent panel's working folder (like typing !command): its output streams into the chat (ANSI colours) and goes with the next message to the agent → {id}",
    ),
    ("agent.shell.stop", "Stop Shell Command", "", "{id?} stop a running shell command of the Agent panel (default: all) → {stopped}"),
    (
        "agent.history",
        "Agent Chat History",
        "",
        "{} past Agent panel chats, newest first → {chats: [{id, title, agent, created, updated, messages}], current, kept}",
    ),
    (
        "agent.history.open",
        "Open Agent Chat",
        "",
        "{id} show a past chat again; the next message starts a new agent session with the earlier conversation attached",
    ),
    ("agent.history.delete", "Delete Agent Chat", "", "{id} delete a past chat"),
    ("agent.history.clear", "Clear Agent Chat History", "", "{} delete every past chat"),
    (
        "agent.account",
        "Agent Sign-In",
        "",
        "{mode?: account|apiKey} how the chosen agent signs in: its own login (account, the default: ANTHROPIC_API_KEY / ANTHROPIC_AUTH_TOKEN, or OPENAI_API_KEY / CODEX_API_KEY for Codex, are removed from its environment) or the API key in the environment Splinx was started in (passed through; never stored or shown); toggles when omitted → {agent, mode, keyInEnvironment}",
    ),
    (
        "agent.attach",
        "Attach Context",
        "",
        "{what: document|selection|script, on?} attach the active document, the selection or the Script panel's script to the Agent panel's next message (a chip; toggles when on is omitted; @document, @selection, @script in the text work too) → {chips}",
    ),
    (
        "agent.canvas",
        "Agent Canvas Tools",
        "",
        "{on?} hand new agent sessions Splinx's own MCP server, so the agent can read and (asking first) change the open document; toggles when omitted",
    ),
    (
        "agent.nodePath",
        "Agent Node.js Path",
        "",
        "{path?} where npx is for the agents' adapters (the file, the node next to it or its folder; checked), for when it isn't found on the PATH or in the usual Node version managers' folders (nvm, fnm, Volta, asdf, mise, n, Homebrew); \"\" goes back to finding it → {path, npx, error}",
    ),
    (
        "agent.workingDir",
        "Agent Working Folder",
        "",
        "{path?} the folder agent sessions and ! commands work in; \"\" or null: the agent workspace (Splinx's support folder › Agent Workspace, with its CLAUDE.md, AGENTS.md and skills, written from the house style when a session starts); omitted: unchanged. The next message starts a new session there → {workingDir, workspace, style}",
    ),
    (
        "agent.mode",
        "Agent Mode",
        "",
        "{mode} switch the running agent's session mode (one of the modes it offers, e.g. ask before edits or plan only)",
    ),
    (
        "script.export",
        "Export Animation",
        "",
        "{format?: mp4|gif|webp|frames|mov (ProRes 4444 with alpha)|webm (VP9 with alpha), preset?: 1080p|4k|mp4-1080p|mp4-4k|gif|webp|frames|mov|webm, width?: px, fps?, bg?: document|transparent|#rrggbb (default transparent for mov and webm, else document), path?, captions?: track (default: a subtitle track, closed captions) | burn (open captions drawn on the frames in the caption style: narration.caption.style) | none} export the animation the Script panel's timeline shows: the panel's script runs again in the background in export mode (SPLINX_EXPORT; the script isn't edited) at full frame rate and resolution (width / the animation's width = scale; default 1080p MP4 at the animation's fps to ~/Desktop/<name>.mp4) → {id, path, state}; script.export.status follows it",
    ),
    (
        "script.export.status",
        "Animation Export Status",
        "",
        "{id?} the export under way or the last one → {state: running|done|failed|cancelled|idle, frames, total, path, size, width, height, fps, duration, seconds, error?}",
    ),
    ("script.export.cancel", "Cancel Animation Export", "", "{} stop the export under way → {cancelled}"),
    (
        "script.export.dialog",
        "Export Animation…",
        "",
        "{} open the Export Animation dialog (MP4 1080p / 4K, GIF, WebP, PNG frames; frame rate, background, file) for the timeline's animation",
    ),
    (
        "agent.group",
        "Show Agent Activity",
        "",
        "{index, open?} open or close the Agent panel's folded group of tool activity (tool calls, approvals, reasoning) holding chat entry index; toggles when open is omitted; kept with the chat → {start, open}",
    ),
    (
        "agent.expandAll",
        "Expand All Agent Activity",
        "",
        "{on?} show every group of tool activity in the Agent panel's chat (on) or fold them all to their summary rows; toggles when omitted; kept with the chat → {on}",
    ),
    (
        "agent.demo",
        "Agent Panel Sample",
        "",
        "{questions?: bool, activity?: bool} fill the Agent panel with a sample conversation (every kind of entry; questions: ending in a question card; activity: tool calls folded into summary rows), for previews",
    ),
    (
        "script.new",
        "New Script",
        "",
        "{discard?: bool} the Script panel starts a new, unsaved script; with unsaved changes it asks first (returns {confirm}) unless discard is true",
    ),
    (
        "script.open",
        "Open Script…",
        "",
        "{path?, discard?: bool, tab?: bool} open a Python file in the Script panel. With tab set, open a second tab and keep the first buffer",
    ),
    (
        "script.closeTab",
        "Close Script Tab",
        "",
        "{discard?: bool} close the selected script tab. Ask before discarding edits unless discard is true.",
    ),
    ("script.tabs", "List Script Tabs", "", "List open Python scripts and the selected index"),
    ("script.switch", "Switch Script Tab", "", "{index: 0|1} activate the selected Python script and its figure"),
    (
        "script.runFile",
        "Other Script…",
        "Cmd+F12",
        "{path?, discard?: bool} File › Scripts › Other Script…: open a Python file in the Script panel and run it at once (script.open, then script.run); no path: the open dialog (cancelled: nothing runs); with unsaved changes in the panel it asks first (returns {confirm}) unless discard is true → {path, lines, running, port}",
    ),
    (
        "script.save",
        "Save Script",
        "",
        "{path?} save the Script panel's script (to path, else its file, else the save dialog); with Live on it runs too",
    ),
    (
        "script.run",
        "Run Script",
        "Cmd+Enter",
        "{quick?: false (a quick preview for this run: SPLINX_QUICK=1, every 3rd frame recorded, rasters at half resolution)} run the Script panel's script with Python against this app (desktop): it draws into a document named after the figure, replaced on every run; starts the control server on a free localhost port when none runs; returns {running, path, port} (the shortcut works while the panel shows or its editor has the keyboard)",
    ),
    ("script.stop", "Stop Script", "", "{} stop the running script (kills its process)"),
    ("script.live", "Live Run", "", "{on?: bool} run the script on save and when typing pauses (~0.8 s); toggles when omitted"),
    (
        "script.wrap",
        "Wrap Long Lines",
        "",
        "{on?: bool} the Script panel's editor wraps lines longer than the panel is wide onto the next row (the line numbers stay per line); off, long lines run on and the editor scrolls sideways; toggles when omitted",
    ),
    ("script.goto", "Go to Line", "", "{line} put the Script panel's editor on that line (1-based) and show it"),
    (
        "threeD.exportFile",
        "Export 3D…",
        "",
        "{path?, format?, units?, turned?} the selected 3D solids and scenes as a glTF (.glb, .gltf) or OBJ file for other 3D apps (threeD.export); without a path, a save dialog asks for one (the browser downloads a .glb)",
    ),
    (
        "threeD.renderVideo",
        "Render Video…",
        "",
        "{seconds?: 6 (the keyframes' length), fps?: 24 (theirs), motion?: \"keys\"|\"turn\"|\"drift\"|\"both\" (keys when the document has keyframes; else drift when a scene has smoke, else turn), degrees?: 360, resolution?: \"720p\"|\"1080p\"|\"1440p\"|\"4k\" (1080p; or ppi), samples?, gpu?: true, motionBlur?: 0–1 (keyframes: the open shutter as a share of the frame time, as anim.export; 0, none), blurSamples?: (16), format?: \"mp4\"|\"gif\"|\"webp\" (from the path's extension, else mp4), path?} the page as it moves: its keyframes (the Timeline's animation) and its 3D solids and scenes (the selected ones, else all) turned round and/or their smoke drifting, every frame rendered (ray tracing on the GPU where there is one) into the Script panel's Timeline and a file (default on the Desktop; needs ffmpeg); past 1,000 frames (up to two hours at 30 fps) straight into the file as they are drawn, no Timeline; the status bar shows the time left",
    ),
    ("threeD.cancelVideo", "Stop Video Render", "", "{} stop the video rendering after the frame it is on"),
    (
        "ui.variablesImport",
        "Import Data Sets…",
        "",
        "{path?} Window › Document › Variables › Import…: read data sets from a CSV, TSV or XML file (variables.import); no path: the open dialog",
    ),
    (
        "ui.variablesExport",
        "Export Data Sets…",
        "",
        "{path?} Window › Document › Variables › Export…: write the variables and data sets as XML or CSV (variables.export); no path: the save dialog",
    ),
    (
        "ui.variablesBatch",
        "Batch Export Data Sets…",
        "",
        "{folder?, format?: \"pdf\"} Window › Document › Variables › Batch Export…: one file per data set into a folder (variables.batch); no folder: the folder dialog",
    ),
    (
        "threeD.materials",
        "Materials…",
        "",
        "{} Effect › 3D and Materials › Materials…: the 3D and Materials panel opened at the selection's material (preset, material, roughness…); a selection without a 3D effect first becomes a ray-traced plane (threeD.setKind plane), the flat art as a lit surface that takes a material",
    ),
    (
        "ui.clipControls",
        "Clip Controls…",
        "",
        "{} the Clip Controls dialog for the selected clip instance: its controls with this instance's values, and adding a control from an object inside the clip (anim.clip.control, anim.clip.set)",
    ),
    (
        "ui.renderQueue",
        "Render Queue…",
        "",
        "{} the Render Queue dialog: outputs of the document's animation from render presets (1080p, 4K, vertical, square, GIF, Lottie, PNG sequence with alpha, transparent WebM, saved ones), queued and rendered one after another (anim.queue.*)",
    ),
    ("ui.renderVideoDialog", "Render 3D Video…", "", "{} the Render 3D Video dialog: length, frame rate, motion, resolution, quality, GPU"),
    ("script.setText", "Set Script Text", "", "{text} replace the Script panel's script (an edit: unsaved, and Live runs it)"),
    ("script.clearOutput", "Clear Output", "", "{} empty the Script panel's output console"),
    ("script.text", "Script Text", "", "{} the Script panel's script → {text, name, path, dirty, live, lines}"),
    (
        "script.python",
        "Script Python",
        "",
        "{} how the Script panel's scripts run Python (desktop): {program, args (before the script or `-c code`), env (added to the environment: PYTHONPATH with the splinx package, PATH), python (which one), findingPython}",
    ),
    (
        "script.sourceOf",
        "Show Source Line",
        "Cmd+Alt+L",
        "{id?, goto?: bool} where the script drew an object (default: the selection) → {id, line, lines, file, run, current} or null; `lines` are the script's lines in its call chain, innermost first; `current`: drawn by the Script panel's last run, whose lines the editor shows; with goto (default true) the editor bands and scrolls to them",
    ),
    (
        "script.objectsOf",
        "Objects of Script Line",
        "",
        "{line?, select?: bool} the objects in the active document that the Script panel's last run drew at line (default: the editor's cursor line), or that code called from it drew → {line, ids, count}; select: true selects them",
    ),
    (
        "script.showChanges",
        "Show Changes",
        "",
        "{on?: bool} keep the canvas's highlights of what the last run changed (added, changed and removed objects) until the next run instead of fading them out after ~2.5 s; toggles when omitted",
    ),
    (
        "script.compare",
        "Compare with Previous Run",
        "",
        "{on?: bool} draw the document as it was before the last run instead of now (the document itself is untouched; the Script toolbar's Previous button does it while held); toggles when omitted",
    ),
    (
        "script.status",
        "Script Status",
        "",
        "{} → {state: idle|findingPython|running|finished|failed|stopped, seconds, exitCode, error, path, ran, dirty, live, port, output: [{text, stderr, lines}], markers: [{line, error}], python: {kind, program, label, ready, source, uv}, findingPython, missingModule: {module, package, command}, changes: {document, unchanged, changed, added, removed, summary, outlined, more} (what the last run changed in the document it drew), showChanges, comparing, params: [{name, kind, value, default, min, max, step, options, label}] (the Parameters strip: each declared parameter with the value its control shows), timeline: {name, frames, recorded, recording, frame, t, seconds, fps, duration, loop, cyclic, playing} or null}",
    ),
    (
        "script.params",
        "Script Parameters",
        "",
        "{params: [{name, kind: number|int|bool|choice|color, value, default, min?, max?, step?, options?, label?}]} sent by a running script (sx.slider, sx.checkbox, sx.param, sx.color in live mode): the parameters it declares, shown as controls in the Script panel's Parameters strip (sliders, switches, dropdowns, colour wells); at most 64, names unique → {count}",
    ),
    (
        "script.param.set",
        "Set Script Parameter",
        "",
        "{name, value} set a declared parameter (clamped into a slider's range, rounded for int; a choice must be one of the options, a colour \"#rrggbb\"); the value is kept for this script and the script runs again with it in SPLINX_PARAMS (at most ~10 runs a second, a slow run under way is cancelled) → {name, value, rerun}",
    ),
    (
        "script.param.reset",
        "Reset Script Parameters",
        "",
        "{name?} forget the value set for one parameter (default: all of this script's) and run the script again with its defaults → {reset}",
    ),
    (
        "script.timeline.begin",
        "Begin Script Timeline",
        "",
        "{name, frames: 1..5400, fps?, duration?, loop?, segments?: [{label, start, end}], slides?: [{label, start, end, loop?}] (seconds)} sent by a running animation script (sx.Anim in live mode) before it draws its frames into the active document → {frames}",
    ),
    (
        "script.timeline.frame",
        "Keep Script Timeline Frame",
        "",
        "{frame: 1-based, clear?} keep the active document's art as that frame of the timeline (shared, no copy); clear: then empty the document for the next frame → {frame, recorded}",
    ),
    (
        "script.timeline.clear",
        "Clear Script Timeline Frame",
        "",
        "{} empty the recording's document for the next frame (sent first in each frame's batch, so the canvas never shows an empty page; nothing to clear, or a rerecording: does nothing) → {}",
    ),
    (
        "script.timeline.end",
        "End Script Timeline",
        "",
        "{check?: {issues: [{message, frames}], clean}} the animation drew its last frame: the timeline shows the frame shown before; check is the package's layout report per frame, kept for script.timeline.review → {frames}",
    ),
    (
        "script.timeline.sheet",
        "Script Timeline Contact Sheet",
        "",
        "{frames?: n (default 8, at most 24, evenly spaced, first and last included) | [frame…] (1-based), scale?: pixels a point (default: tiles of about 320 px), cols?} the recorded frames side by side, each under its frame number and time, rendered off screen (the frame shown doesn't change) → {pngBase64, width, height, frames: [{frame, t, seconds, segment}], of}",
    ),
    (
        "script.timeline.review",
        "Review Script Timeline",
        "",
        "{compareTo?: {path} | {frame}, of?: frame} the recorded animation looked at without playing it: the layout check's issues per frame range (from the package), one-frame flicker (a frame whose 8-pixel tiles differ from both neighbours far more than the neighbours differ from each other, on small renders) and, with compareTo, frame `of` (default the last) against a PNG/JPEG or another frame → {name, frames, recorded, fps, duration, check, flicker: [{frame, tiles}], compare?: {max, mean, differingPixels (%), diffPngBase64, reference, of}}",
    ),
    (
        "script.timeline.seek",
        "Show Script Timeline Frame",
        "",
        "{frame? (1-based) | t? (0..1) | segment? (1-based) | slide? (1-based: its last frame; while presenting, that slide)} show that frame of the animation in its document (instant: the kept art, no re-run; no undo step) and pause → {frame, t, slide}",
    ),
    (
        "script.present",
        "Present",
        "F5",
        "{on?, slide?: 1-based (held), step?: \"next\"|\"back\"|\"first\"|\"last\"|\"blank\"} Present mode: the Script panel's animation full screen, panels hidden, one slide (sx.slide) at a time: each plays on → / Space / PageDown / a click and holds its last frame (a looping slide plays its span while held); ← / PageUp back to the slide before's end, Home / End, digits + Enter, B blanks, Esc or F5 leave (default: toggle) → {presenting, status: {slide, slides, phase: ready|playing|held, blank}}",
    ),
    (
        "script.timeline.play",
        "Play Script Timeline",
        "",
        "{on?} play or pause the animation with its sound (narration, sounds, music: the audio is the clock the frames follow) (default: toggle) → {playing}",
    ),
    (
        "narration.status",
        "Narration Status",
        "",
        "{} the timeline's narration and sounds as placed (output seconds, the holds included) → {length, animation, held, clips: [{source: {line: id} | {script: n}, track: narration|sound|music, label, start, end, tempo, words, wpm (words a minute as placed: check pacing), voice, status: made|making|stale|failed, error, measured (end − start is the made sound's real length), path, pinned: {kind, index}, overflow, lost, anchor: {word, text, lost} (anchored on a word), timed (its word timing is known), fromScript}], captions: [{start, end, text, source, cue (index within its line), edited (by hand), cps (reading speed), tooFast (over the style's maxCps)}], captionStyle, music, segments: [{label, start, end, held}], playhead, playing, selected, making, device, speakers, tracksOpen, solo, loop}",
    ),
    (
        "narration.voices",
        "Narration Voices",
        "",
        "{} the voices lines can use → {neural: [{id, description}] (af_/am_ American, bf_/bm_ British, then other languages; af_heart is the default), system: [name] (the computer's own; listed in the background, listingSystem while it runs), default, narrator: {voice, rate}}. Give two speakers in a dialogue different voices (narration.narrator for the main one, voice on each other line)",
    ),
    (
        "narration.generate",
        "Make Narration",
        "",
        "{ids?: [line id] (default: every line)} make the lines' sounds now (in the background, with the Script panel's Python and the voices of sx.voiceover; a line made before comes from the speech cache; lines that failed are tried again) → {queued, making}",
    ),
    (
        "narration.select",
        "Select Narration Line",
        "",
        "{line?: id | script?: n (1-based, narration.status)} select a line: its card in the Narration panel and its clip on the tracks (neither: none) → {selected}",
    ),
    (
        "narration.words",
        "Narration Word Timing",
        "",
        "{line: id | script: n} when each written word of a line is spoken, in output seconds (exact for the neural voice; found by forced alignment for system voices and recordings) → {words: [{index, text, start, end, spoken (what a respelled word is read as)}], timed, anchor}. Use the index with narration.anchor",
    ),
    (
        "narration.lexicon.test",
        "Hear Pronunciation",
        "",
        "{text, voice?, ipa?} hear a word or sentence read through the pronunciations in force (the document's, then the global ones; default: the narrator's voice); ipa: read text with these phonemes first → {queued}",
    ),
    (
        "narration.lexicon.record",
        "Record Pronunciation",
        "",
        "{written, scope?: document|global, path?: a sound file, again?: true} learn how a word is said from a recording: listens to the microphone (narration.inputs picks it) and stops after the word and a moment of silence (or narration.lexicon.stop); with path, recognises that file instead; again: another take of the word under review, the readings then ranked on all its takes (up to 5) together. The readings are ranked locally (splinx.anim.phonemes; the recogniser downloads once, 318 MB); then narration.lexicon.review offers the best three → {recording, take | recognising}",
    ),
    (
        "narration.lexicon.stop",
        "Stop Recording Pronunciation",
        "",
        "{keep?: true} stop listening now: the recording is written and recognised (keep false: thrown away) → {kept, seconds}",
    ),
    (
        "narration.lexicon.review",
        "Review Pronunciation",
        "",
        "{choose?: a choice's number (from 0), ipa?: edit the phonemes, respell?: how it sounds in ordinary letters (\"sequel\"; its phonemes become the first choice, chosen, when ready), play?: recording|voice, choice?: with play voice, hear that choice} the word being learned → {stage: idle|recording|recognising|review, written, scope, ipa (to keep), choices [{ipa, source: default|letters|fr-fr|de|es|it|heard|guided|typed, fit (nats, 0 = fits best)}], suggested, heard (the recogniser alone), default (the voice's own reading), takes, respell, respelling, seconds, file, level?, error?}",
    ),
    (
        "narration.lexicon.keep",
        "Keep Pronunciation",
        "",
        "{ipa?} add the reviewed word as an entry {written, ipa, source: \"recording\", file, seconds} (in its scope) and read it aloud → {lexicon | global}",
    ),
    ("narration.lexicon.discard", "Discard Pronunciation", "", "{} drop the word being learned (a recording under way stops) → {discarded}"),
    (
        "narration.caption.export",
        "Export Captions",
        "",
        "{path?: .srt | .vtt (none: the text is returned), format?: srt|vtt (default from the path), words?: bool (WebVTT: each word's timestamp inline, for word highlight or paint-on players)} the captions as subtitle files at their exact output times (the holds included) → {path | text, format, cues}",
    ),
    (
        "narration.record.start",
        "Record Take",
        "",
        "{id: line, countIn?: true} record a take of a line from the microphone (narration.inputs picks it): the teleprompter shows the line, a 3-2-1 count-in, the input level; narration.record.stop keeps it → {recording, countIn}",
    ),
    (
        "narration.record.stop",
        "Stop Recording",
        "",
        "{keep?: true} stop recording: keep the take (written as a 48 kHz 32-bit float WAV in the document's takes folder, added to the line and made the one heard) or throw it away → {kept, seconds}",
    ),
    (
        "narration.record.status",
        "Recording Status",
        "",
        "{} → {recording: {line, phase: countIn|recording, seconds, level} | null, saving, device, countIn, error}",
    ),
    (
        "narration.inputs",
        "Microphones",
        "",
        "{use?: a name | \"\" (the default), refresh?} the inputs takes can be recorded from → {inputs, default, using}",
    ),
    (
        "narration.loudness",
        "Loudness",
        "",
        "{line?: id | script?: n | effect?: id (one clip; none: the whole mix)} loudness to EBU R128: the mix's integrated LUFS and true peak as heard and exported (master gain to the target included), its unmastered reading, the loudest short-term; while playing, momentary / short-term / integrated of what plays; a clip's own reading and how far it is normalised to the speech loudness → {integrated, truePeak, …}",
    ),
    (
        "narration.stems",
        "Export Stems",
        "",
        "{folder} write voice.wav, effects.wav, music.wav and mix.wav (48 kHz 32-bit float stereo, aligned, equal length; the stems add up to the mix before its true-peak limiter) in the background → {files, writing}",
    ),
    (
        "narration.plan",
        "Narration Plan",
        "",
        "{wpm?: 165} read this first when writing narration: the animation's scenes and segments in output time, each one's room in words at that rate (`words`), what is pinned there and whether the script speaks there already, and the lines' lengths → {scenes, segments: [{index, label, start, end, seconds, held, words, pinned, scriptVoiceover}], lines, narrator, advice}",
    ),
    (
        "narration.review",
        "Review Narration",
        "",
        "{} check a narration like an editor would, after its lines are made: lines not made or failed, lines past their segment (overflow), two voices at once, rates outside 140–190 words a minute, lost pins and anchors, captions read too fast, long silences, a music bed less than 10 dB under the voice or not ducked, the mix off its loudness target, too much holding → {ok, issues: [{kind, source, what, fix}], summary}",
    ),
    (
        "narration.script.edit",
        "Edit Script Voiceover",
        "",
        "{script: n (1-based, narration.status), text?, voice?: name | null, rate?: words a minute | null} change a sx.voiceover line of the script from the panel: the call the last run recorded is edited in the Script panel's text (only that argument; quotes and layout kept); refused when the script changed there since it ran → {written, line, fields}; run the script to hear it",
    ),
    (
        "narration.script.move",
        "Move Line into Script",
        "",
        "{id: a panel line} write the line into the script as a `with sx.voiceover(text=…):` block around the statement of the segment it is pinned to (with sx.at_word when anchored on a word) and remove it from the panel → {moved, line}; run the script to hear it",
    ),
    (
        "narration.chapters",
        "Chapters",
        "",
        "{} the video's chapters as exports write them (MP4/MOV/WebM chapter metadata and a WebVTT chapters file): the ones named with narration.chapter.add, else the animation's scenes → {chapters: [{id (null: a scene), start, end, title}], from: named|scenes}",
    ),
    (
        "narration.effects",
        "Sound Effects Library",
        "",
        "{} the built-in effects for narration.effect.add → {builtin: [{sound, label, for, seconds}]}",
    ),
    ("narration.play", "Play Narration Line", "", "{line: id | script: n} play one line from its start to its end, with the animation → {from, to}"),
    ("narration.tracks", "Audio Tracks", "", "{on?} show or hide the audio tracks under the canvas (default: toggle) → {open}"),
    (
        "narration.view",
        "Tracks View",
        "",
        "{fit?: true, zoom?: points a second (0.5–4000; from about 45 a clip shows its words), scroll?: s at the left edge, snap?: bool (snap drags to segment boundaries), height?: points, collapse?: {narration|sound|music|captions: bool}, captions?: bool (draw the captions over the canvas at the playhead, in their style), show?: captions|pronunciation|mix (scroll the Narration panel to that section)} the tracks' view → {zoom, scroll, snap, height, collapsed, captions}",
    ),
    (
        "narration.solo",
        "Solo Track",
        "",
        "{track: narration|sound|music, on?} hear only the soloed tracks while listening (exports ignore solo) → {track, solo}",
    ),
    ("narration.loop", "Loop Range", "", "{from, to: output seconds} loop that range while playing (and turn looping on); {} clears it → {loop}"),
    ("script.timeline.loop", "Loop Script Timeline", "", "{on?} wrap around at the end when playing (default: toggle) → {loop}"),
    (
        "script.timeline.speed",
        "Script Timeline Speed",
        "",
        "{speed} play the animation at speed × real time (0.05 to 8; 1: real time; faster skips frames, slower holds them), going on from the moment shown → {speed}",
    ),
    ("tool.select", "Select Tool", "", "{tool: id} (see tools)"),
    (
        "tool.setOption",
        "Tool Option",
        "",
        "{key, value} | {values: {key: value…}}, tool?: id (default: the active tool) → the tool's options (`{}` reads them). The options a tool keeps (Liquify brush and tool options, Mirror & Cut, Puppet Warp, drawing tools…) last across tool switches and are saved with the preferences; another tool's are stored for when it is chosen",
    ),
    (
        "effect.dialog",
        "Effect…",
        "",
        "{effect: id, index?: int (edit that applied effect in place, prefilled; OK runs effect.setParams), item?: appearance item index|null (the fill/stroke whose effects, null the object's; default: the Appearance panel's active item)} open the effect's dialog with live preview; without `index`, an effect already in that list first opens `effectExists` (confirm edits it, discard adds another) → {pending: \"effectExists\"}",
    ),
    ("ui.paramDialog", "Command Dialog", "", "{command, label?, params} open a parameter dialog for any command"),
    (
        "ui.recolorDialog",
        "Recolor Artwork…",
        "",
        "{colors?: n (an n-colour job: n rows, Scale Tints) | [colour] (new colours to assign, in order; with no art selected and no group they are the rows, and OK saves them as a new colour group, field `groupName`: the Color Guide's Edit or Apply Colors), library?: id or name, or \"document\" (Limit to Library; \"\" the first library), group?: colour group (Edit or Apply Color Group: OK rewrites the group with the new colours and recolours the selected art, if any)} open Recolor Artwork (dialog `recolor`; engine: recolor.reduce / recolor.apply)",
    ),
    ("effect.applyLast", "Apply Last Effect", "Cmd+Shift+E", "{}"),
    (
        "file.export.pdf",
        "Save as PDF…",
        "",
        "{} opens the Save PDF dialog; with params = document.exportPdf options written to path (asked when missing; viewAfterSaving opens the file) → {path, bytes, warnings}",
    ),
    ("help.about", "About Splinx", "", "{}"),
    ("help.commandPalette", "Search Commands…", "Cmd+Shift+/", "{}"),
    (
        "ui.recoverySettings",
        "Data Recovery Settings…",
        "",
        "{} open Preferences at File Handling › Data Recovery › Folder; while no folder is set (and so no recovery copies are kept) the item reads No Recovery Folder: Choose One…, the only one in File › Data Recovery",
    ),
    ("help.docs", "Splinx Help…", "F1", "{} open the Splinx documentation in the system browser → {url}"),
    ("app.quit", "Quit Splinx", "Cmd+Q", "{}"),
    (
        "ui.swatchOptions",
        "Swatch Options…",
        "",
        "{name} edit a swatch: Swatch Options for a colour (dialog `swatchOptions`, engine: swatch.edit) or a gradient (the same dialog with `name` only; it shows the gradient), pattern editing for a pattern",
    ),
    (
        "ui.newSwatch",
        "New Swatch…",
        "",
        "{spot?, group?: colour group name} open New Swatch for the active fill or stroke (dialog `newSwatch`, engine: swatch.new)",
    ),
    (
        "ui.newColorGroup",
        "New Color Group…",
        "",
        "{swatches?: [names]} open New Color Group, from those swatches or the selected artwork (dialog `newColorGroup`, engine: swatch.newGroup)",
    ),
    (
        "ui.colorPicker",
        "Color Picker…",
        "",
        "{stroke?: bool (default: the active proxy), color?: \"#rrggbb\"|[r,g,b]|{c,m,y,k}|{gray} (default: the proxy's colour)} open the Color Picker (fields: hex or color, channel, webOnly, swatches); OK runs paint.setFill / paint.setStroke",
    ),
    (
        "ui.graphicStyleOptions",
        "Graphic Style Options…",
        "",
        "{name?} open Graphic Style Options (dialog `graphicStyleOptions`, field `name`): for style `name` OK renames it (graphicStyle.rename); without, OK makes a new style of that name from the selection (graphicStyle.new)",
    ),
    (
        "tool.options",
        "Tool Options…",
        "",
        "{tool: id} what double-clicking a tool button opens: hand → fits the artboard in the window (view.fitArtboard), zoom → 100% (view.actualSize), rotate|scale|reflect|shear → that Object › Transform dialog (dialog `rotate`, `scale`, `reflect` or `shear`; error `nothing selected` without a selection), gradient → the Gradient panel (window.panel), eyedropper → Eyedropper Options (dialog `eyedropperOptions`, fields sampleSize, pickUp, apply; OK runs eyedropper.setOptions), printTiling → resets the print tiling (print.tiling.set {reset: true}), warp|twirl|pucker|bloat|scallop|crystallize|wrinkle → that tool's Tool Options (dialog `liquifyOptions`, fields tool, width, height, angle, intensity %, usePressure, detail, simplify, simplifyOn, rate, complexity, horizontal %, vertical %, affectAnchors, affectIn, affectOut, showBrush; OK runs tool.setOption {tool, values})",
    ),
    (
        "ui.colorGuideOptions",
        "Color Guide Options…",
        "",
        "{} open Color Guide Options (dialog `colorGuideOptions`, fields `steps` 1–20 and `amount` 0–100): OK sets the Color Guide panel's variation grid (read back with `ui.inspect`: ui.color_guide; engine: color.harmony)",
    ),
    (
        "ui.graphDesign",
        "Design…",
        "",
        "{} open Graph Design (dialog `graphDesign`: `selected`, `name`, `slide`, `action` = new|rename|slide|delete): designs are art saved for graph columns and markers (engine: graph.design, graph.design.edit)",
    ),
    (
        "ui.graphColumn",
        "Column…",
        "",
        "{} open Graph Column for the selected column or bar graph (or the series selected in it) (dialog `graphColumn`: `design` (\"\" = none), `style` vertical|uniform|repeat|sliding, `unit`, `chop`); OK runs graph.column",
    ),
    (
        "ui.graphMarker",
        "Marker…",
        "",
        "{} open Graph Marker for the selected line or scatter graph (or series) (dialog `graphMarker`: `design`); OK runs graph.marker",
    ),
    (
        "ui.onPathOptions",
        "Options…",
        "",
        "{} open Objects on Path Options for the selected Objects on Path group (dialog `onPathOptions`, fields `auto`, `spacing` pt, `start` pt, `offset` pt, `align`, `rotate` degrees, `preview`): previews live, OK runs object.onPath.options as one undo step",
    ),
    (
        "ui.gapOptions",
        "Gap Options…",
        "",
        "{} open Live Paint Gap Options for the selected Live Paint group (dialog `gapOptions`, fields `detect`, `stops` small|medium|large|custom, `custom` pt, `preview`, `action` = closeGaps): previews live, OK runs livePaint.gapOptions as one undo step",
    ),
    (
        "ui.checkSpelling",
        "Check Spelling…",
        "Cmd+I",
        "{} open Check Spelling (dialog `checkSpelling`): the misspelled and repeated words of the selected text and equations (else the document) one at a time, with suggestions; fields `changeTo`, `scope`, `language`, the options, and `action` = ignore|ignoreAll|change|changeAll|add|recheck (engine: spell.check, spell.change, spell.changeAll, spell.ignore, spell.dictionary)",
    ),
    (
        "ui.customDictionary",
        "Edit Custom Dictionary…",
        "",
        "{} open Edit Custom Dictionary (dialog `customDictionary`, fields `word`, `selected`, `action` = add|change|remove): the user's words spell checking accepts (engine: spell.dictionary)",
    ),
    (
        "ui.colorBalanceDialog",
        "Adjust Color Balance…",
        "",
        "{} open Adjust Colors for the selection (dialog `colorBalance`, fields `mode` gray|rgb|cmyk|global, channels r g b / c m y k / gray / tint (global) −100..100, `convert`, `fill`, `stroke`, `preview`): previews live, OK runs edit.colors.adjustBalance as one undo step",
    ),
    (
        "ui.saturateDialog",
        "Saturate…",
        "",
        "{} open Saturate for the selection (dialog `saturate`, fields `intensity` −100..100, `preview`): previews live, OK runs edit.colors.saturate as one undo step",
    ),
    (
        "window.swatchLibrary",
        "Swatch Library",
        "",
        "{library: id or name (see swatch.library.list) | null (close)} open the read-only library panel on a swatch library (UI state `library_panel`); clicking a swatch there runs swatch.library.add with apply → {open, name, count}",
    ),
    (
        "window.swatchLibrary.other",
        "Other Library…",
        "",
        "{path?} (default: pick a file) load a .sxswatches or .gpl library, or another document's swatches (engine: swatch.library.load), and open it in the library panel",
    ),
    (
        "ui.saveSwatchLibrary",
        "Save Swatch Library…",
        "",
        "{names?: [the swatches selected in the Swatches panel]} open Save Swatch Library (dialog `saveSwatchLibrary`: name, format: sxswatches|gpl|css, user: save to the user library folder, selectedOnly); OK runs swatch.library.save",
    ),
    ("window.userSwatchLibrary1", "User Swatch Library 1", "", "{} open the 1. User Defined swatch library (swatch.library.list, category user)"),
    ("window.userSwatchLibrary2", "User Swatch Library 2", "", "{} open the 2. User Defined swatch library"),
    ("window.userSwatchLibrary3", "User Swatch Library 3", "", "{} open the 3. User Defined swatch library"),
    ("window.userSwatchLibrary4", "User Swatch Library 4", "", "{} open the 4. User Defined swatch library"),
    ("window.userSwatchLibrary5", "User Swatch Library 5", "", "{} open the 5. User Defined swatch library"),
    ("window.userSwatchLibrary6", "User Swatch Library 6", "", "{} open the 6. User Defined swatch library"),
    ("window.userSwatchLibrary7", "User Swatch Library 7", "", "{} open the 7. User Defined swatch library"),
    ("window.userSwatchLibrary8", "User Swatch Library 8", "", "{} open the 8. User Defined swatch library"),
    ("window.userSwatchLibrary9", "User Swatch Library 9", "", "{} open the 9. User Defined swatch library"),
    ("window.userSwatchLibrary10", "User Swatch Library 10", "", "{} open the 10. User Defined swatch library"),
    (
        "ui.mergeGraphicStyles",
        "Merge Graphic Styles…",
        "",
        "{names: [two or more styles]} open Graphic Style Options (dialog `graphicStyleOptions`, field `name`) to name the style OK merges from them (graphicStyle.merge)",
    ),
    (
        "ui.layerOptions",
        "Options for Selection…",
        "",
        "{ids?|id?} open Layer Options for Layers panel rows (default: the highlighted rows, else the current layer), filled in from the first: dialog `layerOptions`, fields name, color (a preset name such as \"Light Blue\" or #rrggbb), template, locked, visible, printable, preview, dimImages (bool), dimPercent (0–100); an object's row has name, visible and locked. OK runs layer.setProps (one undo step)",
    ),
    (
        "ui.newLayer",
        "New Layer Options…",
        "",
        "{sublayer?: bool} open Layer Options for a new layer (or a sublayer of the current layer), named and coloured as it would be: dialog `layerOptions` with mode new|newSublayer; OK runs layer.new or layer.newSublayer with the fields",
    ),
    (
        "ui.layersPanelOptions",
        "Panel Options…",
        "",
        "{} open the Layers panel's Panel Options: dialog `layersPanelOptions`, fields layersOnly, rowSize (small|medium|large|other), otherSize (12–100 pt), thumbLayers, thumbGroups, thumbObjects; OK applies them (kept with the UI state)",
    ),
    (
        "ui.layersExpand",
        "Expand Layers Panel Rows",
        "",
        "{ids?: [id…] (default: every row that holds others), open?: bool (default true)} open or close rows of the Layers panel, as clicking their triangles does → {count}",
    ),
    (
        "ui.tileEdgeColor",
        "Tile Edge Color…",
        "",
        "{} open Tile Edge Color (dialog `tileEdgeColor`, field `color`: #rrggbb or a preset name such as \"Light Blue\"); OK sets the preference patternTileEdgeColor (prefs.set), the colour of the tile edge and swatch bounds in pattern editing mode",
    ),
    (
        "ui.flattenTransparencyDialog",
        "Flatten Transparency…",
        "",
        "{} open Flatten Transparency for the selection (dialog `flattenTransparency`, fields `preset` (a preset name: setting it loads its options), balance 0..100, lineArtPpi, gradientPpi 1..2400, textToOutlines, strokesToOutlines, clipComplexRegions, antiAlias, preserveAlpha, preserveOverprints, `preview` (off at first)): OK runs object.flattenTransparency with those options as one undo step",
    ),
    (
        "ui.flattenerPresetsDialog",
        "Transparency Flattener Presets…",
        "",
        "{selected?: preset name} open the presets manager (dialog `flattenerPresets`, fields `selected`, then the selected preset's `name` and option keys: setting them on a saved preset saves it, a new `name` renames it; built-in presets don't change). New, Delete, Import… and Export… run flattener.presets.save / delete / import / export",
    ),
    (
        "ui.flattenerPreview",
        "Flattener Preview",
        "",
        "{highlight?: none|rasterizedRegions|transparentObjects|allAffected|expandedPatterns|outlinedStrokes|outlinedText|allRasterized, overprints?: preserve|simulate|discard, preset?: name (loads its options), options?: {option keys, over the preset's}, showOptions?} set the Flattener Preview panel (ui.inspect: ui.flattener_preview), show it and refresh its snapshot → what flattener.preview answers for it",
    ),
    (
        "window.brushLibrary",
        "Brush Library",
        "",
        "{library: id or name | null} open a brush library in the library panel (null closes it); a click on a brush adds it to the Brushes panel and applies it to the selected paths",
    ),
    (
        "window.brushLibrary.other",
        "Other Library…",
        "",
        "{path?} (default: pick a file) load a .sxbrushes library, or another document's brushes, and open it in the library panel",
    ),
    (
        "ui.saveBrushLibrary",
        "Save Brush Library…",
        "",
        "{names?} open Save Brush Library (dialog `saveBrushLibrary`: name, user, selectedOnly); OK runs brush.saveLibrary",
    ),
    (
        "window.symbolLibrary",
        "Symbol Library",
        "",
        "{library: id or name | null} open a symbol library in the library panel (null closes it); a click on a symbol adds it to the Symbols panel and places an instance",
    ),
    (
        "window.symbolLibrary.other",
        "Other Library…",
        "",
        "{path?} (default: pick a file) load a .sxsymbols library, or another document's symbols, and open it in the library panel",
    ),
    (
        "ui.saveSymbolLibrary",
        "Save Symbol Library…",
        "",
        "{names?} open Save Symbol Library (dialog `saveSymbolLibrary`); OK runs symbol.saveLibrary",
    ),
    (
        "window.graphicStyleLibrary",
        "Graphic Style Library",
        "",
        "{library: id or name (see graphicStyle.libraries) | null (close)} open the read-only library panel on a graphic style library (UI state `library_panel`, kind graphicStyles); clicking a style there runs graphicStyle.addFromLibrary with apply (Alt: add) → {open, name, count}",
    ),
    (
        "window.graphicStyleLibrary.other",
        "Other Library…",
        "",
        "{path?} (default: pick a file) load a .sxstyles library, or another document's graphic styles (engine: graphicStyle.loadLibrary), and open it in the library panel",
    ),
    (
        "ui.saveGraphicStyleLibrary",
        "Save Graphic Style Library…",
        "",
        "{names?: [the styles selected in the Graphic Styles panel]} open Save Graphic Style Library (dialog `saveGraphicStyleLibrary`: name, user: save to the user library folder, selectedOnly); OK runs graphicStyle.saveLibrary",
    ),
    (
        "window.userGraphicStyleLibrary1",
        "User Graphic Style Library 1",
        "",
        "{} open the 1. User Defined graphic style library (graphicStyle.libraries, category user)",
    ),
    ("window.userGraphicStyleLibrary2", "User Graphic Style Library 2", "", "{} open the 2. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary3", "User Graphic Style Library 3", "", "{} open the 3. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary4", "User Graphic Style Library 4", "", "{} open the 4. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary5", "User Graphic Style Library 5", "", "{} open the 5. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary6", "User Graphic Style Library 6", "", "{} open the 6. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary7", "User Graphic Style Library 7", "", "{} open the 7. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary8", "User Graphic Style Library 8", "", "{} open the 8. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary9", "User Graphic Style Library 9", "", "{} open the 9. User Defined graphic style library"),
    ("window.userGraphicStyleLibrary10", "User Graphic Style Library 10", "", "{} open the 10. User Defined graphic style library"),
    (
        "ui.expandDialog",
        "Expand…",
        "",
        "{} open Expand for the selection (dialog `expand`, fields object, fill, stroke (all on; one the selection has nothing for is disabled, see object.expand.info), gradient: objects|mesh, steps 1..1000 (255)): OK runs object.expand with them as one undo step",
    ),
    (
        "attributes.openUrl",
        "Browser",
        "",
        "{url?} open url, else the selection's URL (attributes.info), in the web browser (the Attributes panel's Browser button) → {url}",
    ),
    (
        "ui.spotColors",
        "Spot Colors…",
        "",
        "{} open Spot Colors (dialog `spotColors`, field `useLab`: true shows and separates Lab spot colours from their Lab values, false from their CMYK equivalents); OK runs swatch.spotOptions as one undo step",
    ),
    (
        "ui.menuDialog",
        "Menu Dialog",
        "",
        "{command: object.move|object.rotate|object.scale|object.reflect|object.shear|object.transformEach|path.average|object.path.offsetPath|object.path.simplify|object.path.splitIntoGrid|object.vectorHalftone|object.envelope.makeWithWarp|object.envelope.resetWithWarp|object.envelope.makeWithMesh|object.envelope.resetWithMesh|object.envelope.options} open the dialog that command's menu item opens (dialog kind: move, rotate, scale, reflect, shear, transformEach, …, vectorHalftone, envelopeWarp, envelopeMesh, envelopeOptions; Scale and Transform Each have `corners` and `strokes`, from the preferences, which OK updates; the envelope dialogs start from the selected envelope, Make opens as Reset (`reset: true`) while one is selected)",
    ),
    (
        "ui.widthPointEdit",
        "Width Point Edit…",
        "",
        "{id, index} open Width Point Edit for width point `index` of path `id` (dialog `widthPoint`: side1, side2 (pt), linked, adjustAdjoining; double-clicking a width point with the Width tool opens it too): OK runs stroke.widthPoint.set, discard: true (the Delete button) stroke.widthPoint.remove",
    ),
    (
        "ui.colorGuideLimit",
        "Limit Color Guide to Library",
        "",
        "{library: swatch library id or name (see swatch.library.list) | \"document\" (the document's swatches) | \"\" or null (no limit)} limit the Color Guide panel's colours to that library: every harmony colour and variation snaps to its nearest colour, as color.harmony {limitTo} answers (ui.inspect: ui.color_guide_limit) → {limitTo, name}",
    ),
    (
        "ui.savePdfDialog",
        "Save PDF Dialog",
        "",
        "{path?, preset?, range?, …document.exportPdf options} open the Save PDF dialog with these options (fields = the options, sections are objects; OK writes path, else asks)",
    ),
    (
        "file.exportAs",
        "Export As…",
        "",
        "{format?, useArtboards?, range?} opens Export As (then the format's options); with {path, …document.export options} writes the file(s) → {path, warnings, files?}",
    ),
    (
        "ui.fileInfoDialog",
        "File Info Dialog",
        "",
        "{} open File Info (dialog `fileInfo`: the file.info fields, plus __keyword, keywords typed but not added yet); OK runs file.info. The File Info… menu item opens it too",
    ),
    (
        "ui.equationEdit",
        "Edit Equation",
        "",
        "{id?, place?: canvas|inspector} edit a live equation's LaTeX source (the selected one by default) in a field next to it on the canvas (or the Inspector's): it typesets again ~0.35 s after typing pauses, in the background (the canvas keeps the last good render; a LaTeX error shows under the field); Enter or a click elsewhere keeps it as one undo step, Esc puts it back. Double-click an equation (or Enter with it selected) does the same. ui.inspect: equations.editor",
    ),
    (
        "ui.insertCitation",
        "Insert Citation…",
        "",
        "{} the Insert Citation dialog (dialog `insertCitation`: query, keys) at the Type tool's caret, else at the end of the selected text: search the bibliography's works by author, year or title and tick the ones to cite; Insert runs text.insertCitation",
    ),
    (
        "ui.insertFootnote",
        "Insert Footnote…",
        "",
        "{} the Insert Footnote dialog (dialog `footnote`: note) at the Type tool's caret, else at the end of the selected text; OK runs text.insertFootnote",
    ),
    (
        "ui.editField",
        "Edit Citation or Footnote…",
        "",
        "{} the citation or footnote at the Type tool's caret in its dialog (insertCitation or footnote, with edit: true); OK runs text.editField",
    ),
    (
        "ui.equationInsert",
        "Insert Equation",
        "",
        "{latex?: \"$x^2$\", x?, y?: the view's centre, size?: 24, color?} a new live equation, then its editor",
    ),
    (
        "object.editTikz",
        "Edit TikZ…",
        "",
        "{id?: a TikZ figure (default: the selected one)} the Import TikZ dialog on a placed figure's code: Update compiles it again and replaces the figure in place (file.importTikz with replace) → {dialog, replace}",
    ),
    (
        "equation.editor",
        "Edit Equation in Window",
        "",
        "{id?, open?: true, live?: bool, text?, render?: bool, apply?: bool, cancel?: bool} the Edit Equation window on a live equation (the one being edited, else the selected one): a multi-line source on the left, the typeset preview on the right (scaled to fit). live: typeset as you type (the default, kept with the preferences) or only on render (the Render button, ⌘↩); text replaces the source as typing would; apply keeps it as one undo step, cancel puts it back, open: false hides the window and keeps editing. The inline field's expand button and ⌘⇧↩ open it too → {editor, live}",
    ),
    (
        "equation.editStep",
        "Edit Equation Step…",
        "",
        "{id?, t: the step's time} the Edit Equation window on one step of an equation's derivation (the selected equation by default): the playhead goes to the step and the canvas shows the source as it is typed; equation.editor {text, render, apply, cancel} drive it as for the equation's own source; Apply sets the step's latex (equation.stepOptions) as one undo step. Double-clicking a step's chip on the Timeline opens it too → {id, t}",
    ),
    (
        "equation.pairs",
        "Pairs…",
        "",
        "{id?, t: the step's time} the Pairs window of one step of an equation's derivation: the step before above, this step below, a line between every two glyphs that become each other (coloured by the reason: tag or hint, term, sign, fold, order); click a glyph above then one below to pair them, ⌥-click above to strike it out (\\cancel in the step before), ⇧-click to make a glyph fade; each change is kept as the step's hints (equation.stepOptions) in one undo step; the slider scrubs the transition on the canvas → {id, t, a, b}",
    ),
    (
        "ui.equationSettingsDialog",
        "Equation Settings Dialog",
        "",
        "{} open Equation Settings (dialog `equationSettings`: font, preamble); OK typesets every equation in the background (progress in the status bar; ui.inspect: equations.settings), then applies equation.preamble as one undo step. The Type › Equation Settings… menu item opens it too",
    ),
    (
        "ui.rasterEffectsSettingsDialog",
        "Document Raster Effects Settings Dialog",
        "",
        "{} open Document Raster Effects Settings (dialog `rasterEffectsSettings`: the document.rasterEffectsSettings fields); OK runs it. The menu item opens it too",
    ),
    (
        "ui.pdfPresetsDialog",
        "PDF Presets…",
        "",
        "{selected?: preset name} open Edit → PDF Presets (dialog `pdfPresets`, field `selected`): the built-in presets (read-only) and the saved ones, with the selected one's description and settings. New… and Edit… open the preset editor (ui.pdfPresetDialog); Delete, Import… and Export… run pdf.preset.delete / import / export",
    ),
    (
        "ui.pdfPresetDialog",
        "PDF Preset",
        "",
        "{name?: a saved preset to edit | preset?: the preset a new one starts from (default Splinx Default)} open the preset editor (dialog `pdfPreset`: the Save PDF dialog's option fields plus `name` and `description`); OK runs pdf.preset.save and returns to PDF Presets",
    ),
    ("file.openRecent11", "Open Recent File 11", "", "{}"),
    ("file.openRecent12", "Open Recent File 12", "", "{}"),
    ("file.openRecent13", "Open Recent File 13", "", "{}"),
    ("file.openRecent14", "Open Recent File 14", "", "{}"),
    ("file.openRecent15", "Open Recent File 15", "", "{}"),
    ("file.openRecent16", "Open Recent File 16", "", "{}"),
    ("file.openRecent17", "Open Recent File 17", "", "{}"),
    ("file.openRecent18", "Open Recent File 18", "", "{}"),
    ("file.openRecent19", "Open Recent File 19", "", "{}"),
    ("file.openRecent20", "Open Recent File 20", "", "{}"),
    ("file.openRecent21", "Open Recent File 21", "", "{}"),
    ("file.openRecent22", "Open Recent File 22", "", "{}"),
    ("file.openRecent23", "Open Recent File 23", "", "{}"),
    ("file.openRecent24", "Open Recent File 24", "", "{}"),
    ("file.openRecent25", "Open Recent File 25", "", "{}"),
    ("file.openRecent26", "Open Recent File 26", "", "{}"),
    ("file.openRecent27", "Open Recent File 27", "", "{}"),
    ("file.openRecent28", "Open Recent File 28", "", "{}"),
    ("file.openRecent29", "Open Recent File 29", "", "{}"),
    ("file.openRecent30", "Open Recent File 30", "", "{}"),
    ("file.reveal", "Show in Folder", "", "{} show the document's file in the system file manager (desktop) → {path}"),
    (
        "ui.dxfOptionsDialog",
        "DXF Options Dialog",
        "",
        "{path?, useArtboards?, range?, …document.exportDxf options} open DXF Options (dialog `dxfOptions`: fields = these options over the ones used last); OK checks them, remembers them and writes path (else asks). Export As… → DXF opens it too",
    ),
    (
        "links.editOriginal",
        "Edit Original",
        "",
        "{id?} open the file of linked image `id` (default: the selected linked image) in the system's default app for its type (Links panel, Edit › Edit Original) → {path}; edits saved there show after links.update",
    ),
    (
        "links.reveal",
        "Show in Folder",
        "",
        "{id?} show the file of linked image `id` (default: the selected linked image) in the system's file manager → {path}",
    ),
    (
        "ui.placementOptionsDialog",
        "Placement Options…",
        "",
        "{ids?} open Placement Options for images `ids` (default: the selected ones; dialog `placementOptions`: ids, preserve, align, clip, see links.placementOptions); OK runs links.placementOptions",
    ),
    (
        "ui.packageDialog",
        "Package…",
        "Cmd+Alt+Shift+P",
        "{} open Package for the saved document (dialog `package`: folder, name, copyLinks, linksFolder, relink, copyFonts, report; a document never saved asks to Save As first); OK saves unsaved changes, runs file.package (the web downloads the zip) and offers file.showPackage",
    ),
    ("file.showPackage", "Show Package", "", "{folder} show a package folder (file.package's folder) in the file manager → {folder}"),
    (
        "docInfo.save",
        "Save Document Info…",
        "",
        "{path?, selectionOnly?} write Document Info's text report (document.info {format: \"text\"}) to path, else a picked file (the web downloads it) → {path}",
    ),
    (
        "ui.epsOptionsDialog",
        "EPS Options Dialog",
        "",
        "{path?, useArtboards?, range?, …document.exportEps options} open EPS Options (dialog `epsOptions`: fields = these options over the ones used last); OK checks them, remembers them and writes path (else asks). Export As… → EPS opens it too",
    ),
    (
        "file.saveForWeb",
        "Save for Web (Legacy)…",
        "Cmd+Alt+Shift+S",
        "{} open Save for Web (dialog `saveForWeb`: fields = the webExport.settings settings, `preset` loads a preset, __view: original|optimized|2up|4up, __zoom, __kbps; Save… remembers the settings and writes the files, Done only remembers them); with settings = document.exportForWeb, written to path, else a picked file (the web downloads the files) → {path, files, bytes}",
    ),
    (
        "file.saveForWeb.browser",
        "Preview in Browser",
        "",
        "{…document.exportForWeb settings} write the HTML page and its images to a temporary folder and open the page in the default browser (desktop) → {path}",
    ),
    (
        "file.exportSelection",
        "Export Selection…",
        "",
        "{multiple?: true} collect the selected objects as assets (assets.add: one per object; false: one of them all) and open Export for Screens on its Assets tab with them checked → {assets: [asset id…]}; document.exportSelection exports the selection in one go instead",
    ),
    (
        "css.copy",
        "Copy Selected Style",
        "",
        "{scope?: selection|all (default selection), …css.selection options} copy the CSS of the selection (css.selection; all: css.generate) to the clipboard (CSS Properties panel) → {css, rules: n}",
    ),
    (
        "css.exportFile",
        "Export CSS…",
        "",
        "{path?, scope?: selection|all (default selection), …css.selection options} css.export written to path, else a picked file (the web downloads it), with the pictures of rasterized art next to it (CSS Properties panel: Export Selected CSS…, Export All…) → {path, rules, images: [path…]}",
    ),
    (
        "file.print",
        "Print…",
        "Cmd+P",
        "{} open the Print dialog (dialog `print`: the print.setup settings, preset (setting it loads that print preset; Save Preset… saves them as one), printer, toFile; Print keeps the settings with the document and prints, Done (discard: true) only keeps them); with params {settings? (over the document's), printer? (print.printers name; \"\" the default), toFile?, path?, format?: pdf|postscript, level?, flattenerPreset? (as engine file.print)} print without it: the print-ready PDF (engine file.print) goes to the printer → {pages, printer, printed: true, warnings}; with toFile, a path or no printing here (no print service) it is saved as a PDF at path (else a picked file, the web downloads it) → {path, pages, printed: false, warnings}; a PostScript file (format postscript, or a .ps path) is always saved that way",
    ),
    (
        "print.printers",
        "Printers",
        "",
        "{} → {printers: [{name, default}] (the system's printers), service (printing is available; else Print saves a PDF), setup (print.printerSetup can open the printer settings)}",
    ),
    ("print.printerSetup", "Printer Setup…", "", "{printer?} open the system's settings of the printer (the Print dialog's Setup…; desktop)"),
    (
        "ui.printPresetsDialog",
        "Print Presets…",
        "",
        "{selected?: preset name} open Edit → Print Presets (dialog `printPresets`, field `selected`): [Default] (protected) and the saved presets, with how the selected one differs from [Default]. New… and Edit… open the preset editor (ui.printPresetDialog); Delete, Import… and Export… run print.presets.delete / import / export",
    ),
    (
        "ui.printPresetDialog",
        "Print Preset",
        "",
        "{name?: a saved preset to edit | preset?: the preset a new one starts from (default [Default])} open the preset editor (dialog `printPreset`: the Print dialog's settings fields plus `name`); OK runs print.presets.save and returns to Print Presets",
    ),
    (
        "plugin.dialog",
        "Plug-in…",
        "",
        "{id: an object filter plug-in (plugin.list), params?: {…}} Object › Plug-ins: run the filter at once when it takes no parameters or params are given (plugin.run), else open its dialog (dialog `plugin`: a field per parameter, `__plugin` the id, live preview; OK runs plugin.run as one undo step)",
    ),
    (
        "ui.installPlugin",
        "Install Plug-in…",
        "",
        "{path?: a .wasm file} install a WebAssembly plug-in (plugin.install); without a path pick one (the web opens the browser's file picker; File › Open of a .wasm installs it too)",
    ),
    (
        "ui.perspectiveGridDialog",
        "Define Perspective Grid…",
        "",
        "{} open View › Perspective Grid › Define Grid (dialog `perspectiveGrid`, prefilled from the grid: the fields of perspective.grid.define); OK runs perspective.grid.define",
    ),
    (
        "ui.perspectivePresetsDialog",
        "Perspective Grid Presets…",
        "",
        "{selected?} open Edit › Perspective Grid Presets (dialog `perspectiveGridPresets`, field `selected`): New… and Edit… open the preset editor (dialog `perspectiveGrid` with `__mode` edit), whose OK runs perspective.presets.save and comes back; Delete, Import… and Export… run perspective.presets.*",
    ),
    (
        "ui.savePerspectivePreset",
        "Save Grid as Preset…",
        "",
        "{} open View › Perspective Grid › Save Grid as Preset (dialog `perspectiveGrid` with `__mode` save, `name` a new preset name): OK runs perspective.presets.save with the fields",
    ),
    (
        "ui.perspectiveUserPreset1.1",
        "One Point Perspective Preset 1",
        "",
        "{} apply the 1. saved 1-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset1.2",
        "One Point Perspective Preset 2",
        "",
        "{} apply the 2. saved 1-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset1.3",
        "One Point Perspective Preset 3",
        "",
        "{} apply the 3. saved 1-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset1.4",
        "One Point Perspective Preset 4",
        "",
        "{} apply the 4. saved 1-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset1.5",
        "One Point Perspective Preset 5",
        "",
        "{} apply the 5. saved 1-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset2.1",
        "Two Point Perspective Preset 1",
        "",
        "{} apply the 1. saved 2-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset2.2",
        "Two Point Perspective Preset 2",
        "",
        "{} apply the 2. saved 2-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset2.3",
        "Two Point Perspective Preset 3",
        "",
        "{} apply the 3. saved 2-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset2.4",
        "Two Point Perspective Preset 4",
        "",
        "{} apply the 4. saved 2-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset2.5",
        "Two Point Perspective Preset 5",
        "",
        "{} apply the 5. saved 2-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset3.1",
        "Three Point Perspective Preset 1",
        "",
        "{} apply the 1. saved 3-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset3.2",
        "Three Point Perspective Preset 2",
        "",
        "{} apply the 2. saved 3-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset3.3",
        "Three Point Perspective Preset 3",
        "",
        "{} apply the 3. saved 3-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset3.4",
        "Three Point Perspective Preset 4",
        "",
        "{} apply the 4. saved 3-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.perspectiveUserPreset3.5",
        "Three Point Perspective Preset 5",
        "",
        "{} apply the 5. saved 3-point perspective grid preset (perspective.grid.preset)",
    ),
    (
        "ui.blendOptions",
        "Blend Options…",
        "",
        "{} open Blend Options (Object › Blend › Blend Options…, the Blend tool's double-click, Alt-click and toolbar button; dialog `blendOptions`: spacing smooth|steps|distance, steps, distance (pt), orientation page|path, preview) on the selected blend's options, previewed live: OK runs object.blend.options as one undo step; with no blend selected it sets what new blends start with",
    ),
    (
        "ui.perspectivePlane",
        "Perspective Plane Options…",
        "",
        "{plane?: left|right|ground (default: the active plane)} open the plane's options, as double-clicking its plane widget does (dialog `perspectivePlane`: location (pt along the plane's normal), objects: none|move|copy): OK runs perspective.plane.move",
    ),
];

/// Canonical panel id for `window.panel`: the dock tabs (`properties`, `layers`, `libraries`)
/// and every `ICON_PANELS` id, matched case-insensitively. Each icon panel's display label
/// is accepted too, so `"Layers"` and `"Swatches"` work the way agents write them.
fn normalize_panel(input: &str) -> Option<&'static str> {
    let name = input.trim();
    if name.eq_ignore_ascii_case("properties") || name.eq_ignore_ascii_case("inspector") {
        return Some("properties");
    }
    if name.eq_ignore_ascii_case("layers") {
        return Some("layers");
    }
    if name.eq_ignore_ascii_case("libraries") || name.eq_ignore_ascii_case("insert") {
        return Some("libraries");
    }
    if name.eq_ignore_ascii_case("script") {
        return Some("script");
    }
    if name.eq_ignore_ascii_case("narration") {
        return Some("narration");
    }
    for &(id, label, _) in ICON_PANELS.iter() {
        if name.eq_ignore_ascii_case(id) || name.eq_ignore_ascii_case(label) {
            return Some(id);
        }
    }
    None
}

/// Handle a UI command. `None` = not a UI command (the engine handles it).
pub fn run_ui_command(app: &mut SplinxApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if let Some(r) = crate::panels::brush_symbol_libraries::run_ui_command(app, id, p) {
        return Some(r);
    }
    if id == "app.language" {
        let lang = p.get("lang").and_then(Value::as_str).unwrap_or("");
        let value = if lang.eq_ignore_ascii_case("auto") {
            "auto".to_string()
        } else if let Some(l) = crate::i18n::Lang::from_code(lang) {
            l.code().to_string()
        } else {
            let codes: Vec<&str> = std::iter::once("auto").chain(crate::i18n::Lang::all().map(|l| l.code())).collect();
            return Some(Err(format!("lang must be one of {}", codes.join(", "))));
        };
        return Some(app.run("prefs.set", json!({"key": "interfaceLanguage", "value": value})).map(|_| json!(value)));
    }
    if let Some(r) = crate::split::command(app, id, p)
        .or_else(|| crate::script::command(app, id, p))
        .or_else(|| crate::layout_check::command(app, id, p))
        .or_else(|| crate::agent::command(app, id, p))
        .or_else(|| crate::deck::command(app, id, p))
        .or_else(|| crate::video::command(app, id, p))
        .or_else(|| crate::timeline::command(app, id, p))
        .or_else(|| crate::narration::command(app, id, p))
        .or_else(|| crate::three_export::command(app, id, p))
        .or_else(|| crate::panels::variables::command(app, id, p))
    {
        return Some(r);
    }
    if let Some(r) = crate::panels::character::intercept_text_command(app, id) {
        return Some(r);
    }
    if let Some(r) = crate::shortcut_editor::run_command(app, id, p).or_else(|| crate::workspaces::run_command(app, id, p)) {
        return Some(r);
    }
    let s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
    let flag = |b: &mut bool| {
        *b = !*b;
        Ok(json!(*b))
    };
    let r = match id {
        "file.newDialog" => {
            crate::dialogs::open_new_document(app);
            Ok(Value::Null)
        }
        "app.home" => {
            app.ui.home = Some(home_key(app));
            Ok(Value::Null)
        }
        "file.open" => match s("path") {
            Some(path) => io::open_path(app, &path).map(|_| Value::Null),
            None => io::open_dialog(app).map(|_| Value::Null),
        },
        // Saves write through the app (save panel, download); with no path known the panel and the
        // format's options dialog ask first.
        "file.save" => io::save(app, SaveMode::Save, p, true),
        "file.saveAs" => io::save(app, SaveMode::SaveAs, p, true),
        "file.saveCopy" => io::save(app, SaveMode::Copy, p, true),
        "file.saveAsTemplate" => io::save(app, SaveMode::Template, p, true),
        "document.exportSelection" => {
            io::save_command_output(app, id, "png", if p.is_object() { p.clone() } else { json!({}) }).map(|p| json!({"path": p}))
        }
        // Bytes sent by an agent go straight to the engine; a path or nothing opens it here.
        "file.newFromTemplate" if p.get("dataBase64").is_none() => io::new_from_template(app, s("path")),
        "file.revert" if p.get("confirmed").and_then(Value::as_bool) != Some(true) => io::ask_revert(app),
        "file.reveal" => io::reveal(app),
        id if id.starts_with("file.openRecent") => match recent_slot(app, id).cloned() {
            Some(path) => io::open_path(app, &path).map(|_| Value::Null),
            None => Err("no such recent file".into()),
        },
        "type.findFont" => {
            crate::find_font::open(app);
            Ok(Value::Null)
        }
        "file.clearRecent" => {
            app.ui.recent_files.clear();
            Ok(Value::Null)
        }
        "file.recentFiles" => Ok(json!(io::recent_files(app))),
        "file.place" => crate::place::run(app, p),
        "file.importTikz" => crate::place::import_tikz(app, p),
        // From the menu (no file given): a file chooser for splat captures, then placed as File ›
        // Place places them.
        "splats.import" if ["path", "dataBase64", "key"].iter().all(|k| p.get(*k).is_none_or(Value::is_null)) => crate::place::import_splats(app),
        // From the menu (no file given): a file chooser for glTF scenes.
        "threeD.importScene" if ["path", "dataBase64", "into"].iter().all(|k| p.get(*k).is_none_or(Value::is_null)) => crate::place::import_gltf(app),
        "object.editTikz" => crate::tikz::edit_command(app, p),
        // From the menu (no file given): a file chooser for an SVG file with filters.
        "svgFilter.import" if ["path", "svg"].iter().all(|k| p.get(*k).is_none_or(Value::is_null)) => import_svg_filters(app),
        "file.place.queue" => crate::place::queue(app, p),
        "file.export.svg" if p.as_object().is_none_or(|o| o.is_empty()) => {
            crate::dialogs::svg_options::open(app, crate::dialogs::svg_options::Mode::Export, None);
            Ok(Value::Null)
        }
        "file.export.svg" => io::export(app, Some("svg"), s("path"), p),
        "file.exportForScreens" if p.as_object().is_none_or(|o| o.is_empty()) => {
            crate::dialogs::open_export_for_screens(app);
            Ok(Value::Null)
        }
        "file.exportForScreens" => io::export_for_screens(app, p.clone()),
        "file.export.png" if s("path").is_none() => io::target_path(app, None, "png").and_then(|path| {
            let f = splinx_engine::cmd::fileio::format("png").ok_or("no PNG encoder")?;
            let mut params = if p.is_object() { p.clone() } else { json!({}) };
            params["format"] = json!("png");
            params["path"] = json!(path);
            crate::dialogs::open_raster_options(app, f, params);
            Ok(Value::Null)
        }),
        "file.export.png" => io::export(app, Some("png"), s("path"), p),
        "file.export.lottie" => io::target_path(app, s("path"), "json").and_then(|path| {
            let mut params = if p.is_object() { p.clone() } else { json!({}) };
            params["path"] = json!(path);
            app.run("anim.exportLottie", params)
        }),
        "file.export.tikz" => io::export(app, Some("tikz"), s("path"), p),
        "file.documentSetup" => crate::dialogs::open_document_setup(app),
        "edit.preferences" => match s("focus") {
            Some(key) => {
                let Some(spec) = splinx_engine::cmd::prefscmds::spec(&key) else { return Some(Err(format!("no preference {key}"))) };
                crate::prefs_dialog::open(app, Some(spec.category));
                if let Some(d) = app.ui.dialog.as_mut() {
                    d.fields.insert("__focus".into(), json!(key));
                }
                Ok(Value::Null)
            }
            None => {
                crate::prefs_dialog::open(app, s("category").as_deref());
                Ok(Value::Null)
            }
        },
        // Edit → Color Settings… / Assign Profile… (no params): show the colour-management panel.
        "edit.colorSettings" | "edit.assignProfile" if p.as_object().is_none_or(|o| o.is_empty()) => {
            app.ui.open_panel = Some("separations".into());
            app.ui.dock = true;
            app.session.execute(id, p).map_err(|e| e.to_string())
        }
        "view.outline" => flag(&mut app.ui.view.outline),
        "view.pixelPreview" => flag(&mut app.ui.view.pixel_preview),
        "view.trimView" => flag(&mut app.ui.view.trim_view),
        "view.cornerWidget" => flag(&mut app.ui.view.corner_widgets),
        // New View: the engine stores the current zoom, centre and rotation under the given name.
        "view.saved.new" if p.get("zoom").is_none() => {
            let Some(v) = app.view().copied() else { return Some(Err("no document".into())) };
            let mut params = if p.is_object() { p.clone() } else { json!({}) };
            params["center"] = json!([v.center.x, v.center.y]);
            params["zoom"] = json!(v.zoom);
            params["rotation"] = json!(v.rotation);
            app.session.execute(id, &params).map_err(|e| e.to_string())
        }
        id if id.starts_with("view.goto") => {
            let n: usize = id["view.goto".len()..].parse().unwrap_or(0);
            let saved = app.session.active().and_then(|d| n.checked_sub(1).and_then(|i| d.doc.views.get(i)).cloned());
            match (saved, app.view_mut()) {
                (Some(sv), Some(v)) => {
                    v.center = sv.center;
                    v.zoom = sv.zoom;
                    v.rotation = sv.rotation;
                    Ok(json!({ "name": sv.name }))
                }
                _ => Err("no such view".into()),
            }
        }
        id if saved_selection_slot(id).is_some() => match saved_selection_name(app, id) {
            Some(name) => app.run("select.recall", json!({ "name": name })),
            None => Err("no such saved selection".into()),
        },
        "view.snapToPixel" => flag(&mut app.ui.view.snap_to_pixel),
        "view.textThreads" => flag(&mut app.ui.view.text_threads),
        "type.hiddenCharacters" => flag(&mut app.ui.view.hidden_chars),
        "view.gradientAnnotator" => flag(&mut app.ui.view.gradient_annotator),
        "effect.last" => match app.last_effect.clone() {
            Some((e, params)) => {
                let label = splinx_effects::effect_info(&e).map(|i| i.label.trim_end_matches('…').to_string()).unwrap_or_else(|| e.clone());
                let mut fields = params.as_object().cloned().unwrap_or_default();
                fields.insert("__effect".into(), json!(e));
                fields.insert("__label".into(), json!(label));
                fields.insert("preview".into(), json!(true));
                app.ui.dialog = Some(crate::state::Dialog { kind: "effect".into(), fields });
                Ok(Value::Null)
            }
            None => Err("no effect applied yet".into()),
        },
        "type.increaseSize" | "type.decreaseSize" => {
            let steps = if id == "type.increaseSize" { 1 } else { -1 };
            crate::panels::character::nudge(app, "size", steps)
        }
        id if id.starts_with("type.recentFont") => {
            let n: usize = id["type.recentFont".len()..].parse().unwrap_or(0);
            match n.checked_sub(1).and_then(|i| recent_fonts(app).get(i)).cloned() {
                Some(font) => app.run("text.setStyle", json!({ "font": font })),
                None => Err("no such recent font".into()),
            }
        }
        "view.edges" => flag(&mut app.ui.view.edges),
        "view.artboards" => flag(&mut app.ui.view.artboards),
        "view.rulers" => flag(&mut app.ui.view.rulers),
        "view.globalRulers" => flag(&mut app.ui.view.global_rulers),
        "view.videoRulers" => flag(&mut app.ui.view.video_rulers),
        "view.boundingBox" => flag(&mut app.ui.view.bounding_box),
        "view.guides" => flag(&mut app.ui.view.guides),
        "view.smartGuides" => flag(&mut app.ui.view.smart_guides),
        "view.grid" => flag(&mut app.ui.view.grid),
        "view.snapToGrid" => flag(&mut app.ui.view.snap_to_grid),
        "view.snapToPoint" => flag(&mut app.ui.view.snap_to_point),
        "view.snapToGlyph" => flag(&mut app.ui.view.snap_to_glyph),
        "view.zoomIn" | "view.zoomOut" => {
            let up = id == "view.zoomIn";
            // Selection & Anchor Display › Zoom to Selection: around the selection's centre.
            let around = app.session.prefs.zoom_to_selection.then(|| selection_centre(app)).flatten();
            match app.view_mut() {
                Some(v) => {
                    v.zoom = next_zoom(v.zoom, up);
                    if let Some(c) = around {
                        v.center = c;
                    }
                    Ok(json!({"zoom": v.zoom * 100.0}))
                }
                None => Err("no document".into()),
            }
        }
        "view.setZoom" => {
            let z = p.get("zoom").and_then(Value::as_f64).unwrap_or(100.0) / 100.0;
            let center =
                p.get("center").and_then(Value::as_array).and_then(|a| Some(splinx_geom::Point::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?)));
            match app.view_mut() {
                Some(v) => {
                    v.zoom = z.clamp(0.0313, 640.0);
                    v.fitted = true;
                    if let Some(c) = center {
                        v.center = c;
                    }
                    Ok(Value::Null)
                }
                None => Err("no document".into()),
            }
        }
        "view.fitArtboard" | "view.fitAll" | "view.actualSize" => {
            crate::canvas::fit(app, id);
            Ok(Value::Null)
        }
        "view.goToArtboard" => go_to_artboard(app, p),
        "view.presentation" => {
            app.ui.screen_mode = if app.ui.screen_mode == 3 { 0 } else { 3 };
            Ok(json!(app.ui.screen_mode))
        }
        "view.screenMode" => {
            let before = app.ui.screen_mode;
            app.ui.screen_mode = match p.get("mode").and_then(Value::as_u64) {
                Some(m) => m.min(3) as u8,
                None => (app.ui.screen_mode + 1) % 3,
            };
            // The full-screen modes take the whole screen (the window goes full screen); Normal
            // gives it back.
            let full = |m: u8| matches!(m, 1 | 2);
            if full(before) != full(app.ui.screen_mode) {
                app.pending_fullscreen = Some(full(app.ui.screen_mode));
            }
            Ok(json!(app.ui.screen_mode))
        }
        "view.rotateReset" => {
            if let Some(v) = app.view_mut() {
                v.rotation = 0.0;
            }
            Ok(Value::Null)
        }
        "window.control" => flag(&mut app.ui.control_bar),
        "window.toolbar" => flag(&mut app.ui.toolbar),
        "window.toolbarColumns" => flag(&mut app.ui.toolbar_double),
        "window.toolbarAdvanced" => flag(&mut app.ui.toolbar_advanced),
        "window.taskBar" => flag(&mut app.ui.task_bar),
        "window.toolDock" | "window.iconColumn" | "window.compactMenu" | "window.quietChrome" => {
            let field = match id {
                "window.toolDock" => &mut app.ui.tool_dock,
                "window.iconColumn" => &mut app.ui.icon_column,
                "window.compactMenu" => &mut app.ui.compact_menu,
                _ => &mut app.ui.quiet_chrome,
            };
            match p.get("on") {
                None | Some(Value::Null) => *field = !*field,
                Some(Value::Bool(b)) => *field = *b,
                Some(_) => return Some(Err("on must be true or false".into())),
            }
            let on = *field;
            if id == "window.toolDock" && on {
                app.ui.toolbar = true;
            }
            app.ui.flyout = None;
            Ok(json!(on))
        }
        "window.dock" => {
            let on = !(app.ui.dock && app.ui.toolbar);
            app.ui.dock = on;
            app.ui.toolbar = on;
            app.ui.control_bar = on;
            Ok(json!(on))
        }
        "window.collapseDock" => {
            let collapsed = match p.get("collapsed") {
                None | Some(Value::Null) => !app.ui.dock_collapsed,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Some(Err("collapsed must be true or false".into())),
            };
            crate::dock::set_collapsed(app, collapsed);
            Ok(json!(collapsed))
        }
        "window.panel" => {
            let raw = s("panel").unwrap_or_default();
            // Canonical id (case-insensitive; display labels work too), then the
            // dock tab it names, if any.
            let canonical = normalize_panel(&raw);
            let tab = canonical.and_then(DockTab::from_id);
            match (canonical, tab) {
                // A collapsed dock pops the panel out of its icon, like the icon panels.
                (Some(p), Some(tab)) if app.ui.dock_collapsed => {
                    app.ui.dock_tab = tab;
                    app.ui.open_panel = if app.ui.open_panel.as_deref() == Some(p) { None } else { Some(p.to_string()) };
                    app.ui.dock = true;
                    Ok(json!({"open": app.ui.open_panel}))
                }
                (Some(_), Some(tab)) => {
                    app.ui.dock_tab = tab;
                    Ok(Value::Null)
                }
                (Some(p), None) => {
                    app.ui.open_panel = if app.ui.open_panel.as_deref() == Some(p) { None } else { Some(p.to_string()) };
                    app.ui.dock = true;
                    Ok(json!({"open": app.ui.open_panel}))
                }
                (None, _) => Err(format!("unknown panel `{raw}`")),
            }
        }
        "window.brightness" => match s("brightness").as_deref().and_then(Brightness::parse) {
            Some(b) => {
                app.ui.brightness = b;
                app.session.prefs.ui_brightness = b.id().into();
                app.canvas.key = None;
                Ok(json!(b.id()))
            }
            None => Err("brightness must be system|light|dark".into()),
        },
        "window.nextDocument" | "window.previousDocument" => {
            let n = app.session.documents().len();
            if n == 0 {
                return Some(Err("no document is open".into()));
            }
            // From the Home screen the current document's tab is the starting point too.
            let cur = app.session.active_index().unwrap_or(0).min(n - 1);
            let i = if id == "window.nextDocument" { (cur + 1) % n } else { (cur + n - 1) % n };
            app.ui.home = None;
            app.session.set_active(i);
            Ok(json!({ "index": i }))
        }
        "tool.select" => match s("tool") {
            Some(t) if splinx_tools::tool_info(&t).is_some() => {
                app.select_tool(&t);
                Ok(json!({"tool": app.session.tool_id()}))
            }
            Some(t) => Err(format!("unknown tool `{t}`")),
            None => Err("missing `tool`".into()),
        },
        "tool.setOption" => app.session.set_tool_option_cmd(p),
        // a 3D effect from the menu: applied, and edited where its controls are (the 3D and Materials panel, with
        // its trackball, light ball, materials and render), not as a list of numbers. Extrude & Bevel, Revolve,
        // Inflate and Rotate switch a solid that is 3D already to that kind (threeD.setKind) instead of stacking a
        // second 3D effect on it.
        "effect.dialog"
            if p.get("item").is_none()
                && p.get("effect").and_then(Value::as_str).is_some_and(|e| splinx_effects::is_three_d(e) && e != splinx_effects::THREE_D_SPLATS) =>
        {
            let fx = p.get("effect").and_then(Value::as_str).unwrap_or_default();
            let kind =
                [splinx_effects::THREE_D_ROTATE, splinx_effects::THREE_D_EXTRUDE, splinx_effects::THREE_D_REVOLVE, splinx_effects::THREE_D_INFLATE]
                    .contains(&fx);
            match kind {
                true => app.run("threeD.setKind", json!({"kind": fx})),
                false => app.run("effect.apply", json!({"effect": fx})),
            }
            .and_then(|_| app.run("window.panel", json!({"panel": crate::panels::three_d::ID})))
        }
        "threeD.materials" => {
            let three_d = |app: &SplinxApp| {
                crate::panels::first_selected(app).is_some_and(|n| n.appearance.effects.iter().any(|e| splinx_effects::is_three_d(&e.id)))
            };
            let made = match three_d(app) {
                true => Ok(Value::Null),
                false => app.run("threeD.setKind", json!({"kind": "plane", "params": {"render": "raytraced", "quality": "draft"}})),
            };
            made.and_then(|_| {
                app.ui.three_d_materials = true;
                app.run("window.panel", json!({"panel": crate::panels::three_d::ID}))
            })
        }
        // Puppet Pins from the Effect menu: automatic pins on the selection (dragged on the canvas)
        "effect.dialog" if p.get("item").is_none() && p.get("effect").and_then(Value::as_str) == Some(splinx_effects::puppet::ID) => {
            app.run("anim.puppet", json!({}))
        }
        "effect.dialog" => crate::dialogs::open_effect_dialog(app, p),
        "ui.recolorDialog" => crate::dialogs::recolor::open(app, p),
        "ui.paramDialog" => {
            let cmd = s("command").unwrap_or_default();
            let mut fields = p.get("params").and_then(Value::as_object).cloned().unwrap_or_default();
            fields.insert("__command".into(), json!(cmd));
            fields.insert("__label".into(), json!(s("label").unwrap_or(cmd.clone())));
            app.ui.dialog = Some(crate::state::Dialog { kind: "command".into(), fields });
            Ok(Value::Null)
        }
        "effect.applyLast" => match app.last_effect.clone() {
            Some((e, params)) => app.run("effect.apply", json!({"effect": e, "params": params})),
            None => Err("no effect applied yet".into()),
        },
        "file.export.pdf" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::open_save_pdf(app, &json!({})),
        "file.export.pdf" => io::export_pdf(app, p.clone()),
        "help.about" => {
            app.ui.about = true;
            Ok(Value::Null)
        }
        "ui.recoverySettings" => app.run("edit.preferences", json!({ "focus": "recoveryFolder" })),
        "help.docs" => {
            app.open_url(DOCS_URL);
            Ok(json!({ "url": DOCS_URL }))
        }
        "help.commandPalette" => {
            app.ui.palette_open = !app.ui.palette_open;
            app.ui.palette_query.clear();
            Ok(Value::Null)
        }
        // Closing asks Save / Don't Save / Cancel for modified documents first (`unsaved`).
        "file.close" => {
            let i = p.get("index").and_then(Value::as_u64).map(|i| i as usize).or(app.session.active_index())?;
            crate::unsaved::close(app, i)
        }
        "file.closeAll" => crate::unsaved::close_all(app, "closeAll"),
        "app.quit" => crate::unsaved::close_all(app, "quit"),
        "ui.swatchOptions" => match s("name") {
            Some(name) => crate::dialogs::swatch_options::open(app, &name),
            None => Err("missing `name`".into()),
        },
        "ui.newSwatch" => crate::dialogs::new_swatch::open(app, p.get("spot").and_then(Value::as_bool).unwrap_or(false), s("group").as_deref()),
        "ui.newColorGroup" => {
            let names = p.get("swatches").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
            crate::dialogs::new_color_group::open(app, names.unwrap_or_default())
        }
        "ui.colorPicker" => crate::dialogs::open_color_picker(app, p),
        "ui.graphicStyleOptions" => crate::dialogs::graphic_style_options::open(app, s("name").as_deref()),
        "tool.options" => crate::toolbar::open_options(app, &s("tool").unwrap_or_default()),
        "ui.colorGuideOptions" => {
            crate::dialogs::color_guide_options::open(app);
            Ok(Value::Null)
        }
        "ui.colorBalanceDialog" => {
            crate::dialogs::color_balance::open(app);
            Ok(Value::Null)
        }
        "ui.graphDesign" => crate::dialogs::graph_design::open(app, crate::dialogs::graph_design::DESIGN),
        "ui.graphColumn" => crate::dialogs::graph_design::open(app, crate::dialogs::graph_design::COLUMN),
        "ui.graphMarker" => crate::dialogs::graph_design::open(app, crate::dialogs::graph_design::MARKER),
        "ui.gapOptions" => crate::dialogs::gap_options::open(app),
        "ui.onPathOptions" => crate::dialogs::onpath_options::open(app),
        "ui.checkSpelling" => {
            crate::dialogs::spelling::open(app);
            Ok(Value::Null)
        }
        "ui.customDictionary" => {
            crate::dialogs::spelling::open_dictionary(app);
            Ok(Value::Null)
        }
        "ui.saturateDialog" => {
            crate::dialogs::saturate::open(app);
            Ok(Value::Null)
        }
        "ui.renderVideoDialog" => {
            crate::dialogs::render_video::open(app);
            Ok(Value::Null)
        }
        "ui.renderQueue" => {
            crate::dialogs::render_queue::open(app);
            Ok(Value::Null)
        }
        "ui.clipControls" => {
            crate::dialogs::clip_controls::open(app);
            Ok(Value::Null)
        }
        "ui.voiceSettings" => {
            crate::dialogs::voice_settings::open(app);
            Ok(Value::Null)
        }
        "window.swatchLibrary" => crate::panels::swatches::open_library(app, p),
        "window.swatchLibrary.other" => crate::panels::swatches::other_library(app, s("path")),
        "ui.saveSwatchLibrary" => {
            let names = p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
            crate::dialogs::save_swatch_library::open(app, names.unwrap_or_default())
        }
        id if id.starts_with(crate::panels::swatches::USER_SLOT) => match crate::panels::swatches::user_library(app, id) {
            Some(l) => crate::panels::swatches::open_library(app, &json!({ "library": l.id })),
            None => Err("no such user library".into()),
        },
        "ui.mergeGraphicStyles" => {
            let names = p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
            crate::dialogs::graphic_style_options::open_merge(app, names.unwrap_or_default())
        }
        "ui.tileEdgeColor" => crate::dialogs::tile_edge_color::open(app),
        "ui.layerOptions" => crate::dialogs::layer_options::open(app, p),
        "ui.newLayer" => crate::dialogs::layer_options::open_new(app, p),
        "ui.layersPanelOptions" => crate::dialogs::layers_panel_options::open(app),
        "ui.layersExpand" => crate::panels::layers::expand(app, p),
        "ui.flattenTransparencyDialog" => {
            crate::dialogs::flatten::open(app);
            Ok(Value::Null)
        }
        "ui.flattenerPresetsDialog" => {
            crate::dialogs::flattener_presets::open(app, s("selected").as_deref());
            Ok(Value::Null)
        }
        "ui.flattenerPreview" => crate::panels::flattener_preview::command(app, p),
        "window.graphicStyleLibrary" => crate::panels::graphic_styles::open_library(app, p),
        "window.graphicStyleLibrary.other" => crate::panels::graphic_styles::other_library(app, s("path")),
        "ui.saveGraphicStyleLibrary" => {
            let names = p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
            crate::dialogs::save_style_library::open(app, names.unwrap_or_default())
        }
        id if id.starts_with(crate::panels::graphic_styles::USER_SLOT) => match crate::panels::graphic_styles::user_library(app, id) {
            Some(l) => crate::panels::graphic_styles::open_library(app, &json!({ "library": l.id })),
            None => Err("no such user library".into()),
        },
        "ui.expandDialog" => crate::dialogs::expand::open(app),
        "attributes.openUrl" => crate::panels::attributes::open_url(app, p),
        "ui.spotColors" => crate::dialogs::spot_colors::open(app),
        "ui.menuDialog" => match s("command").as_deref() {
            Some(c) if crate::dialogs::envelope::opens(c) => crate::dialogs::envelope::open(app, c),
            c => match c.and_then(menu_dialog) {
                Some((kind, fields)) => {
                    app.ui.dialog = Some(crate::state::Dialog::new(kind, fields));
                    Ok(Value::Null)
                }
                None => Err("`command` must be a command whose menu item opens a dialog (see ui.menuDialog)".into()),
            },
        },
        "ui.widthPointEdit" => crate::dialogs::width_point::open(app, p),
        "ui.colorGuideLimit" => crate::panels::color_guide::set_limit(app, p),
        "ui.savePdfDialog" => crate::dialogs::open_save_pdf(app, p),
        "file.exportAs" if s("path").is_none() => {
            crate::dialogs::open_export_as(app, s("format").as_deref(), p);
            Ok(Value::Null)
        }
        "file.exportAs" => io::export(app, s("format").as_deref(), s("path"), p),
        "ui.fileInfoDialog" => crate::dialogs::file_info::open(app),
        "ui.equationSettingsDialog" => crate::dialogs::equation_settings::open(app),
        "ui.insertCitation" => crate::dialogs::citation::open_cite(app),
        "ui.insertFootnote" => crate::dialogs::citation::open_footnote(app),
        "ui.editField" => crate::dialogs::citation::open_edit(app),
        "equation.editor" => crate::equations::editor_command(app, p),
        "equation.pairs" => crate::eqsteps_pairs::open_pairs(app, p),
        "equation.editStep" => {
            let ctx = app.equations.ctx.clone().unwrap_or_default();
            match p.get("t").and_then(Value::as_f64) {
                Some(t) => crate::equations::open_step_editor(app, &ctx, p.get("id").and_then(Value::as_u64), t),
                None => Err("`t` (the step's time) is required".to_string()),
            }
        }
        "ui.equationEdit" | "ui.equationInsert" => {
            let ctx = app.equations.ctx.clone().unwrap_or_default();
            if id == "ui.equationInsert" {
                crate::equations::insert(app, &ctx, p)
            } else {
                let place =
                    if s("place").as_deref() == Some("inspector") { crate::equations::Place::Inspector } else { crate::equations::Place::Canvas };
                crate::equations::open_editor(app, &ctx, p.get("id").and_then(Value::as_u64), place)
            }
        }
        "ui.rasterEffectsSettingsDialog" => crate::dialogs::raster_effects::open(app),
        "ui.pdfPresetsDialog" => {
            crate::dialogs::pdf_presets::open(app, s("selected").as_deref());
            Ok(Value::Null)
        }
        "ui.pdfPresetDialog" => crate::dialogs::open_pdf_preset(app, p),
        // Save for Office Documents…: its dialog; with options, pick the file (or write `path`).
        "document.exportForOffice" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::office_export::open(app),
        "document.exportForOffice" => io::save_command_output(app, id, "png", p.clone()).map(|path| json!({ "path": path })),
        "ui.dxfOptionsDialog" if app.session.active().is_none() => Err("no document".into()),
        "ui.dxfOptionsDialog" => {
            crate::dialogs::dxf_options::open(app, p);
            Ok(Value::Null)
        }
        "links.editOriginal" => crate::panels::links::open_file(app, p, false),
        "links.reveal" => crate::panels::links::open_file(app, p, true),
        "ui.placementOptionsDialog" => crate::dialogs::placement_options::open(app, p),
        "ui.packageDialog" => crate::dialogs::package::open(app),
        "file.showPackage" => crate::dialogs::package::show_package(app, p),
        "docInfo.save" => crate::panels::doc_info::save_report(app, p),
        // Slice Options… and Divide Slices…: their dialogs, on the selected slices.
        "object.slice.options" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::slices::open_options(app),
        "object.slice.divide" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::slices::open_divide(app),
        "ui.epsOptionsDialog" if app.session.active().is_none() => Err("no document".into()),
        "ui.epsOptionsDialog" => {
            crate::dialogs::eps_options::open(app, p);
            Ok(Value::Null)
        }
        // Save for Web: its dialog; with settings, write the files.
        "file.saveForWeb" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::save_for_web::open(app),
        "file.saveForWeb" => crate::dialogs::save_for_web::save(app, p.clone()),
        "file.saveForWeb.browser" => crate::dialogs::save_for_web::browser_preview(app, p),
        // File → Export Selection…: the selection becomes assets, shown checked on Export for
        // Screens' Assets tab.
        "file.exportSelection" => app.run("assets.add", json!({ "multiple": p.get("multiple").and_then(Value::as_bool).unwrap_or(true) })).map(|r| {
            let ids: Vec<u64> = r["assets"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
            crate::dialogs::open_export_for_screens_assets(app, Some(&ids));
            json!({ "assets": ids })
        }),
        "css.copy" => crate::panels::css_properties::copy(app, p),
        "css.exportFile" => crate::panels::css_properties::export_file(app, p),
        // File → Print…: its dialog; with params, print (or save the job as a PDF) without it.
        "file.print" if p.as_object().is_none_or(|o| o.is_empty()) => crate::dialogs::print::open(app),
        "file.print" => crate::print::run(app, p),
        "print.printers" => Ok(crate::print::printers(app)),
        "print.printerSetup" => {
            let printer = s("printer").filter(|n| !n.is_empty());
            match app.services.print.as_mut() {
                Some(service) => service.setup(printer.as_deref()).map(|_| Value::Null),
                None => Err("printing isn't available here".into()),
            }
        }
        "ui.printPresetsDialog" => {
            crate::dialogs::print_presets::open(app, s("selected").as_deref());
            Ok(Value::Null)
        }
        "ui.printPresetDialog" => crate::dialogs::print::open_preset(app, p),
        "plugin.dialog" => crate::dialogs::plugin::open(app, p),
        "ui.installPlugin" => io::install_plugin(app, s("path")),
        "ui.perspectiveGridDialog" => crate::dialogs::perspective_grid::open(app),
        "ui.perspectivePresetsDialog" => {
            crate::dialogs::perspective_presets::open(app, s("selected").as_deref());
            Ok(Value::Null)
        }
        "ui.savePerspectivePreset" => crate::dialogs::perspective_grid::open_save(app),
        id if id.starts_with(crate::dialogs::perspective_presets::SLOT) => match crate::dialogs::perspective_presets::slot_preset(app, id) {
            Some(name) => app.run("perspective.grid.preset", json!({ "name": name })),
            None => Err("no such perspective grid preset".into()),
        },
        "ui.blendOptions" => crate::dialogs::blend_options::open(app),
        "ui.perspectivePlane" => crate::dialogs::perspective_plane::open(app, p),
        _ => return None,
    };
    Some(r)
}

/// `view.goToArtboard`: make artboard `index` (a number, or first / previous / next / last from
/// the current one) the navigator's, and fit it in the window.
fn go_to_artboard(app: &mut SplinxApp, p: &Value) -> Result<Value, String> {
    let n = app.session.active().map(|d| d.doc.artboards.len()).ok_or("no document open")?;
    let last = n.checked_sub(1).ok_or("the document has no artboards")?;
    let current = app.view().map_or(0, |v| v.artboard).min(last);
    let to = match p.get("index") {
        Some(Value::String(s)) => match s.as_str() {
            "first" => 0,
            "previous" => current.saturating_sub(1),
            "next" => current + 1,
            "last" => last,
            other => return Err(format!("index must be a number or first, previous, next or last, not `{other}`")),
        },
        Some(v) => v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("index must be a number or first, previous, next or last")?,
        None => return Err("missing index".into()),
    }
    .min(last);
    if let Some(v) = app.view_mut() {
        v.artboard = to;
    }
    crate::canvas::fit(app, "view.fitArtboard");
    Ok(json!({ "index": to }))
}

/// Checked state for toggle items.
pub fn checked(app: &SplinxApp, id: &str, p: &Value) -> Option<bool> {
    if let Some(c) = crate::agent::checked(app, id) {
        return Some(c);
    }
    if id == "app.language" {
        let lang = p.get("lang").and_then(Value::as_str).unwrap_or("");
        let pref = app.session.prefs.interface_language.as_str();
        return Some(if lang.eq_ignore_ascii_case("auto") {
            crate::i18n::Lang::from_code(pref).is_none()
        } else {
            crate::i18n::Lang::from_code(pref).is_some_and(|l| l.code().eq_ignore_ascii_case(lang))
        });
    }
    let v = &app.ui.view;
    Some(match id {
        "type.orientation.vertical" | "type.orientation.horizontal" => {
            let st = app.session.active()?;
            let t = st.selection.objects.iter().find_map(|id| match st.doc.node(*id).map(|n| &n.kind) {
                Some(splinx_engine::doc::NodeKind::Text(t)) => Some(t),
                _ => None,
            })?;
            t.vertical == (id == "type.orientation.vertical")
        }
        "view.outline" => v.outline,
        "view.split.sideBySide" => app.split.mode == crate::split::Mode::Horizontal,
        "view.split.stacked" => app.split.mode == crate::split::Mode::Vertical,
        "view.split.single" => !app.split.on(),
        "spell.auto" => app.session.prefs.auto_spell_check,
        "view.pixelPreview" => v.pixel_preview,
        "view.trimView" => v.trim_view,
        "view.snapToPixel" => v.snap_to_pixel,
        // Type on a Path effect of the selected path type.
        "type.pathOptions" if p.get("effect").is_some() => {
            let st = app.session.active()?;
            let t = st.selection.objects.iter().find_map(|id| match st.doc.node(*id).map(|n| &n.kind) {
                Some(splinx_engine::doc::NodeKind::Text(t)) if matches!(t.kind, splinx_engine::doc::TextKind::OnPath { .. }) => Some(t),
                _ => None,
            })?;
            p.get("effect").and_then(Value::as_str) == Some(t.path_effect.id())
        }
        "view.smartGuides" => v.smart_guides,
        "view.grid" => v.grid,
        "view.snapToGrid" => v.snap_to_grid,
        "view.snapToPoint" => v.snap_to_point,
        "view.snapToGlyph" => v.snap_to_glyph,
        "type.opticalMargin" => app.session.active().is_some_and(|d| {
            d.selection
                .objects
                .first()
                .and_then(|id| d.doc.node(*id))
                .is_some_and(|n| matches!(&n.kind, splinx_doc::NodeKind::Text(t) if t.para.optical_margin))
        }),
        "view.rulers" => v.rulers,
        "window.control" => app.ui.control_bar,
        "window.toolbar" => app.ui.toolbar,
        "window.toolbarAdvanced" => app.ui.toolbar_advanced,
        "window.taskBar" => app.ui.task_bar,
        "window.toolDock" => app.ui.tool_dock,
        "window.iconColumn" => app.ui.icon_column,
        "window.compactMenu" => app.ui.compact_menu,
        "window.quietChrome" => app.ui.quiet_chrome,
        "window.panel" => {
            let panel = p.get("panel").and_then(Value::as_str).unwrap_or("");
            let canonical = normalize_panel(panel);
            match canonical.and_then(DockTab::from_id) {
                Some(tab) if !app.ui.dock_collapsed => app.ui.dock_tab == tab,
                _ => canonical.is_some_and(|id| app.ui.open_panel.as_deref() == Some(id)),
            }
        }
        "window.collapseDock" => app.ui.dock_collapsed,
        "script.live" => app.ui.script.live,
        "script.wrap" => app.ui.script.wrap,
        "script.showChanges" => app.ui.script.show_changes,
        "script.compare" => app.script.changes.compare,
        "window.workspace" => p.get("name").and_then(Value::as_str) == Some(app.ui.workspace.as_str()),
        "window.brightness" => p.get("brightness").and_then(Value::as_str).and_then(Brightness::parse) == Some(app.ui.brightness),
        "view.slices.lock" => app.session.slices_locked(),
        "object.slice.clipToArtboard" => app.session.active().is_some_and(|d| d.doc.slices_clip_to_artboard),
        "view.proofColors" => splinx_render::proof::view().proof_colors,
        "view.overprintPreview" => splinx_render::proof::view().overprint,
        "view.proofSetup" => p.get("target").and_then(Value::as_str) == Some(splinx_render::proof::view().setup.target.id().as_str()),
        "perspective.grid.snap" => perspective_grid(app)?.snap,
        "perspective.grid.lockStation" => perspective_grid(app)?.lock_station,
        "file.documentColorMode" | "object.convertDocumentColorMode" => {
            let cmyk = app.session.active().is_some_and(|d| d.doc.color_mode == splinx_engine::doc::ColorMode::Cmyk);
            p.get("mode").and_then(Value::as_str) == Some(if cmyk { "cmyk" } else { "rgb" })
        }
        _ => return None,
    })
}

/// The active document's perspective grid (View → Perspective Grid toggles).
fn perspective_grid(app: &SplinxApp) -> Option<splinx_tools::distort::perspective::PerspectiveGrid> {
    app.session.active().map(|d| splinx_tools::distort::perspective::PerspectiveGrid::current(&d.doc))
}

/// Label for toggles whose text flips (Outline/Preview, Hide/Show …).
pub fn dynamic_label(app: &SplinxApp, id: &str, label: &str) -> String {
    let v = &app.ui.view;
    match id {
        "view.outline" => if v.outline { "Preview" } else { "Outline" }.into(),
        "select.globalEdit" if app.session.active().is_some_and(|d| d.global_edit.is_some()) => "Stop Global Edit".into(),
        "window.workspace.reset" => format!("Reset {}", app.ui.workspace),
        // The empty state of File › Data Recovery: nowhere to keep copies, so say so (and offer the fix).
        "ui.recoverySettings" if splinx_engine::cmd::recovery::store(&app.session).is_none() => "No Recovery Folder: Choose One…".into(),
        "view.edges" => if v.edges { "Hide Edges" } else { "Show Edges" }.into(),
        "view.cornerWidget" => if v.corner_widgets { "Hide Corner Widget" } else { "Show Corner Widget" }.into(),
        "view.textThreads" => if v.text_threads { "Hide Text Threads" } else { "Show Text Threads" }.into(),
        "type.hiddenCharacters" => if v.hidden_chars { "Hide Hidden Characters" } else { "Show Hidden Characters" }.into(),
        "view.gradientAnnotator" => if v.gradient_annotator { "Hide Gradient Annotator" } else { "Show Gradient Annotator" }.into(),
        "effect.last" => match &app.last_effect {
            Some((e, _)) => format!("Last Effect: {}", splinx_effects::effect_info(e).map(|i| i.label).unwrap_or(e.as_str())),
            None => label.into(),
        },
        id if id.starts_with("type.recentFont") => {
            let n: usize = id["type.recentFont".len()..].parse().unwrap_or(0);
            n.checked_sub(1).and_then(|i| recent_fonts(app).get(i)).cloned().unwrap_or_else(|| "—".into())
        }
        id if id.starts_with("view.goto") => {
            let n: usize = id["view.goto".len()..].parse().unwrap_or(0);
            app.session.active().and_then(|d| n.checked_sub(1).and_then(|i| d.doc.views.get(i)).map(|v| v.name.clone())).unwrap_or_else(|| "—".into())
        }
        id if saved_selection_slot(id).is_some() => saved_selection_name(app, id).unwrap_or_else(|| "—".into()),
        "view.artboards" => if v.artboards { "Hide Artboards" } else { "Show Artboards" }.into(),
        "view.rulers" => if v.rulers { "Hide Rulers" } else { "Show Rulers" }.into(),
        "view.globalRulers" => if v.global_rulers { "Change to Artboard Rulers" } else { "Change to Global Rulers" }.into(),
        "view.videoRulers" => if v.video_rulers { "Hide Video Rulers" } else { "Show Video Rulers" }.into(),
        "view.boundingBox" => if v.bounding_box { "Hide Bounding Box" } else { "Show Bounding Box" }.into(),
        "view.transparencyGrid" => {
            if app.session.active().is_some_and(|d| d.transparency_grid) { "Hide Transparency Grid" } else { "Show Transparency Grid" }.into()
        }
        "view.guides" => if v.guides { "Hide Guides" } else { "Show Guides" }.into(),
        "view.grid" => if v.grid { "Hide Grid" } else { "Show Grid" }.into(),
        "view.guides.lock" => if app.session.guides_locked() { "Unlock Guides" } else { "Lock Guides" }.into(),
        "view.slices.hide" => if app.session.slices_hidden() { "Show Slices" } else { "Hide Slices" }.into(),
        "view.printTiling" => if app.session.active().is_some_and(|d| d.print_tiling) { "Hide Print Tiling" } else { "Show Print Tiling" }.into(),
        id if id.starts_with("file.openRecent") => recent_slot(app, id)
            .map(|p| std::path::Path::new(p).file_name().map_or(p.clone(), |f| f.to_string_lossy().to_string()))
            .unwrap_or_else(|| "—".into()),
        // Edit Contents reads Edit Envelope while an envelope's contents are being edited.
        "object.envelope.editContents" => {
            let editing = app.session.active().is_some_and(|st| {
                st.selection
                    .objects
                    .first()
                    .and_then(|id| splinx_doc::live::envelope_of(&st.doc, *id))
                    .is_some_and(|e| matches!(e.kind, splinx_doc::NodeKind::Envelope { editing: true, .. }))
            });
            if editing { "Edit Envelope" } else { "Edit Contents" }.into()
        }
        "edit.undo" => app.session.active().and_then(|d| d.history.undo.last()).map(|h| format!("Undo {}", h.label)).unwrap_or_else(|| "Undo".into()),
        "edit.redo" => app.session.active().and_then(|d| d.history.redo.last()).map(|h| format!("Redo {}", h.label)).unwrap_or_else(|| "Redo".into()),
        id if id.starts_with(crate::panels::swatches::USER_SLOT) => {
            crate::panels::swatches::user_library(app, id).map_or_else(|| "—".into(), |l| l.name)
        }
        id if id.starts_with(crate::panels::graphic_styles::USER_SLOT) => {
            crate::panels::graphic_styles::user_library(app, id).map_or_else(|| "—".into(), |l| l.name)
        }
        id if id.starts_with(crate::dialogs::perspective_presets::SLOT) => {
            crate::dialogs::perspective_presets::slot_preset(app, id).unwrap_or_else(|| "—".into())
        }
        "perspective.grid.show" => if perspective_grid(app).is_some_and(|g| g.visible) { "Hide Grid" } else { "Show Grid" }.into(),
        "perspective.grid.rulers" => if perspective_grid(app).is_some_and(|g| g.rulers) { "Hide Rulers" } else { "Show Rulers" }.into(),
        "perspective.grid.lock" => if perspective_grid(app).is_some_and(|g| g.locked) { "Unlock Grid" } else { "Lock Grid" }.into(),
        _ => label.into(),
    }
}

/// Does the menu item `id` show a name that is user, file or system data rather than an interface
/// label: a recent file, a saved view, a font, a user library or preset, a custom workspace, a
/// plug-in? Such names are shown as they are, never translated (a workspace the user calls
/// "Layers" stays "Layers").
fn shows_a_name(id: &str, label: &str) -> bool {
    const SLOTS: [&str; 6] = [
        "file.openRecent",
        "view.goto",
        "type.recentFont",
        crate::panels::swatches::USER_SLOT,
        crate::panels::graphic_styles::USER_SLOT,
        crate::dialogs::perspective_presets::SLOT,
    ];
    SLOTS.iter().any(|s| id.starts_with(s))
        || saved_selection_slot(id).is_some()
        || matches!(id, "text.setStyle" | "plugin.dialog")
        || (id == "window.workspace" && !crate::workspaces::is_builtin(label))
        || (matches!(id, "effect.apply" | "effect.dialog") && splinx_effects::plugin_effects().iter().any(|e| e.label == label))
}

/// The label of a menu item as drawn: [`dynamic_label`] in the UI language. Labels assembled
/// around a name (Undo *Move*, Reset *Essentials*, Last Effect: *Drop Shadow*) are translated as
/// templates so the name can move; names that are user data (files, views, fonts, custom
/// workspaces, plug-ins: [`shows_a_name`]) pass through.
pub fn display_label(app: &SplinxApp, id: &str, label: &str) -> String {
    let lang = crate::i18n::current();
    let fmt = crate::i18n::fmt;
    match id {
        "edit.undo" | "edit.redo" => {
            let last = app.session.active().and_then(|d| if id == "edit.undo" { d.history.undo.last() } else { d.history.redo.last() });
            match last {
                Some(h) if id == "edit.undo" => fmt(tl!("Undo {name}"), &[("name", tl!(&h.label))]),
                Some(h) => fmt(tl!("Redo {name}"), &[("name", tl!(&h.label))]),
                None => tl!(if id == "edit.undo" { "Undo" } else { "Redo" }).to_string(),
            }
        }
        "window.workspace.reset" => {
            let name = &app.ui.workspace;
            fmt(tl!("Reset {name}"), &[("name", if crate::workspaces::is_builtin(name) { tl!(name) } else { name })])
        }
        "effect.last" => match &app.last_effect {
            Some((e, _)) => {
                let name = splinx_effects::effect_info(e).map(|i| i.label).unwrap_or(e.as_str());
                fmt(tl!("Last Effect: {name}"), &[("name", tl!(name))])
            }
            None => crate::i18n::tr_id(lang, id, label).to_string(),
        },
        _ => {
            let shown = dynamic_label(app, id, label);
            if shows_a_name(id, &shown) { shown } else { crate::i18n::tr_id(lang, id, &shown).to_string() }
        }
    }
}

/// Menu slots that are left out while they have nothing to show (unused saved views, recent files,
/// User Defined swatch and graphic style libraries).
fn hidden_when_disabled(id: &str) -> bool {
    id.starts_with("view.goto")
        || saved_selection_slot(id).is_some()
        || id.starts_with("file.openRecent")
        || id.starts_with(crate::panels::swatches::USER_SLOT)
        || id.starts_with(crate::panels::graphic_styles::USER_SLOT)
        || id.starts_with(crate::dialogs::perspective_presets::SLOT)
        || id.starts_with("type.recentFont")
}

/// Menu items another item stands in for right now: Envelope Distort's Reset with Warp and Reset
/// with Mesh take the place of Make with Warp and Make with Mesh while an envelope is selected; the
/// Data Recovery settings item stands in for its clean-up commands while there is no folder.
fn swapped_out(app: &SplinxApp, id: &str) -> bool {
    // Without a recovery folder there is nothing to clean up: Data Recovery Settings… says so.
    if id == "file.recovery.clean" {
        return splinx_engine::cmd::recovery::store(&app.session).is_none();
    }
    let reset = match id {
        "object.envelope.makeWithWarp" | "object.envelope.makeWithMesh" => false,
        "object.envelope.resetWithWarp" | "object.envelope.resetWithMesh" => true,
        _ => return false,
    };
    enabled(app, "object.envelope.release") != reset
}

/// File → Open Recent Files slots (Preferences → File Handling shows 0–30 of them).
const RECENT_IDS: [&str; io::MAX_RECENT_FILES] = [
    "file.openRecent1",
    "file.openRecent2",
    "file.openRecent3",
    "file.openRecent4",
    "file.openRecent5",
    "file.openRecent6",
    "file.openRecent7",
    "file.openRecent8",
    "file.openRecent9",
    "file.openRecent10",
    "file.openRecent11",
    "file.openRecent12",
    "file.openRecent13",
    "file.openRecent14",
    "file.openRecent15",
    "file.openRecent16",
    "file.openRecent17",
    "file.openRecent18",
    "file.openRecent19",
    "file.openRecent20",
    "file.openRecent21",
    "file.openRecent22",
    "file.openRecent23",
    "file.openRecent24",
    "file.openRecent25",
    "file.openRecent26",
    "file.openRecent27",
    "file.openRecent28",
    "file.openRecent29",
    "file.openRecent30",
];

/// The saved selection a `select.recallN` slot names (none past the document's last).
fn saved_selection_name(app: &SplinxApp, id: &str) -> Option<String> {
    let n = saved_selection_slot(id)?.checked_sub(1)?;
    app.session.active()?.doc.saved_selections.get(n).map(|x| x.name.clone())
}

/// The recent file a `file.openRecentN` slot names (none past the preference's count).
fn recent_slot<'a>(app: &'a SplinxApp, id: &str) -> Option<&'a String> {
    let n: usize = id.strip_prefix("file.openRecent")?.parse().ok()?;
    io::recent_files(app).get(n.checked_sub(1)?)
}

/// A menu slot hidden while it is empty ([`hidden_when_disabled`]) rather than shown disabled (the
/// native menu leaves it out).
pub fn hidden_slot(app: &SplinxApp, id: &str) -> bool {
    hidden_when_disabled(id) && !enabled(app, id)
}

/// How many saved-view, recent-file and User Defined library slots are listed: a menu that can't
/// hide items (the native one) is rebuilt when this changes.
pub fn listed_slots(app: &SplinxApp) -> usize {
    use splinx_engine::cmd::{stylelib, swatchlib};
    let user = |libs: Vec<swatchlib::LibraryInfo>| libs.iter().filter(|l| l.category == "user").count().min(10);
    let views = app.session.active().map_or(0, |d| d.doc.views.len().min(10));
    views
        + app.session.active().map_or(0, |d| d.doc.saved_selections.len().min(SAVED_SELECTION_IDS.len()))
        + io::recent_files(app).len().min(RECENT_IDS.len())
        + recent_fonts(app).len()
        + user(swatchlib::libraries(&app.session))
        + user(stylelib::libraries(&app.session))
        + crate::dialogs::perspective_presets::listed_slots(app)
}

/// Changes whenever a plug-in is installed or removed: Object › Plug-ins and Effect › Plug-ins
/// list them, so a menu built once (the native one) is rebuilt.
pub fn plugin_revision() -> u64 {
    splinx_plugins::registry::revision()
}

/// View → Perspective Grid → One/Two/Three Point Perspective: the saved-preset slots of each type.
const PERSPECTIVE_SLOTS: [[&str; crate::dialogs::perspective_presets::SLOTS]; 3] = [
    [
        "ui.perspectiveUserPreset1.1",
        "ui.perspectiveUserPreset1.2",
        "ui.perspectiveUserPreset1.3",
        "ui.perspectiveUserPreset1.4",
        "ui.perspectiveUserPreset1.5",
    ],
    [
        "ui.perspectiveUserPreset2.1",
        "ui.perspectiveUserPreset2.2",
        "ui.perspectiveUserPreset2.3",
        "ui.perspectiveUserPreset2.4",
        "ui.perspectiveUserPreset2.5",
    ],
    [
        "ui.perspectiveUserPreset3.1",
        "ui.perspectiveUserPreset3.2",
        "ui.perspectiveUserPreset3.3",
        "ui.perspectiveUserPreset3.4",
        "ui.perspectiveUserPreset3.5",
    ],
];

/// Select → saved selections: the n-th saved selection of the active document.
const SAVED_SELECTION_IDS: [&str; 25] = [
    "select.recall1",
    "select.recall2",
    "select.recall3",
    "select.recall4",
    "select.recall5",
    "select.recall6",
    "select.recall7",
    "select.recall8",
    "select.recall9",
    "select.recall10",
    "select.recall11",
    "select.recall12",
    "select.recall13",
    "select.recall14",
    "select.recall15",
    "select.recall16",
    "select.recall17",
    "select.recall18",
    "select.recall19",
    "select.recall20",
    "select.recall21",
    "select.recall22",
    "select.recall23",
    "select.recall24",
    "select.recall25",
];

/// The 1-based slot a `select.recallN` id stands for.
fn saved_selection_slot(id: &str) -> Option<usize> {
    id.strip_prefix("select.recall")?.parse().ok()
}

/// Type → Recent Fonts slots.
const RECENT_FONT_IDS: [&str; MAX_RECENT_FONTS] = [
    "type.recentFont1",
    "type.recentFont2",
    "type.recentFont3",
    "type.recentFont4",
    "type.recentFont5",
    "type.recentFont6",
    "type.recentFont7",
    "type.recentFont8",
    "type.recentFont9",
    "type.recentFont10",
    "type.recentFont11",
    "type.recentFont12",
    "type.recentFont13",
    "type.recentFont14",
    "type.recentFont15",
];

/// The most recent fonts kept (Type › Number of Recent Fonts goes up to this many).
pub const MAX_RECENT_FONTS: usize = 15;

/// The recent fonts Type › Recent Fonts lists: as many as Type › Number of Recent Fonts says.
pub(crate) fn recent_fonts(app: &SplinxApp) -> &[String] {
    let r = &app.ui.recent_fonts;
    &r[..r.len().min(app.session.prefs.recent_fonts_count as usize)]
}

/// Effective shortcut of a command: the user's override (Edit → Keyboard Shortcuts) or the default.
pub fn shortcut_of(id: &str) -> Option<&'static str> {
    crate::shortcut_editor::command_shortcut(id)
}

/// Is a command currently enabled?
/// Commands that would act on the text being typed, held back while an IME composes in the Type
/// tool (its marked text isn't committed yet): Undo/Redo — the native menu takes ⌘Z ahead of the
/// IME —, the clipboard and the selection.
pub(crate) fn waits_for_ime(app: &SplinxApp, id: &str) -> bool {
    app.session.tool_composing()
        && (matches!(
            id,
            "edit.undo" | "edit.redo" | "edit.cut" | "edit.copy" | "edit.clear" | "edit.duplicate" | "select.all" | "select.none" | "select.inverse"
        ) || id.starts_with("edit.paste"))
}

pub fn enabled(app: &SplinxApp, id: &str) -> bool {
    if waits_for_ime(app, id) {
        return false;
    }
    if let Some(e) = crate::script::enabled(app, id).or_else(|| crate::agent::enabled(app, id)) {
        return e;
    }
    if crate::deck::redirect(app, id).is_some() {
        return true;
    }
    if let Some(c) = splinx_engine::find_command(id) {
        // The system clipboard's contents can be pasted with an empty internal clipboard.
        return (c.enabled)(&app.session).is_ok() || app.system_paste && id.starts_with("edit.paste");
    }
    match id {
        // Save is off for a clean document that already has its own file.
        "file.save" => app.session.active().is_some_and(|d| d.path.is_none() || d.converted || d.is_dirty()),
        "file.reveal" => app.services.reveal.is_some() && app.session.active().is_some_and(|d| d.path.is_some()),
        "file.place"
        | "file.export.svg"
        | "file.export.png"
        | "file.export.tikz"
        | "file.exportAs"
        | "file.exportForScreens"
        | "file.documentSetup"
        | "view.zoomIn"
        | "view.zoomOut"
        | "view.fitArtboard"
        | "view.fitAll"
        | "view.actualSize" => app.session.active().is_some(),
        "window.nextDocument" | "window.previousDocument" => app.session.documents().len() > 1,
        "view.split.nextPane" => app.split.on(),
        "view.zoomSelection" => app.session.active().is_some_and(|d| !d.selection.objects.is_empty()),
        id if id.starts_with("file.openRecent") => recent_slot(app, id).is_some(),
        "file.clearRecent" => !app.ui.recent_files.is_empty(),
        id if id.starts_with("type.recentFont") => {
            id["type.recentFont".len()..].parse::<usize>().is_ok_and(|n| n >= 1 && n <= recent_fonts(app).len()) && app.session.active().is_some()
        }
        id if saved_selection_slot(id).is_some() => saved_selection_name(app, id).is_some(),
        id if id.starts_with("view.goto") => {
            id["view.goto".len()..].parse::<usize>().is_ok_and(|n| n >= 1 && app.session.active().is_some_and(|d| n <= d.doc.views.len()))
        }
        "effect.dialog" | "ui.recolorDialog" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "effect.applyLast" | "effect.last" => app.last_effect.is_some() && app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "file.export.pdf" | "ui.savePdfDialog" | "ui.fileInfoDialog" | "ui.rasterEffectsSettingsDialog" => app.session.active().is_some(),
        "file.export.lottie" => app.session.active().is_some_and(|d| d.doc.animation.is_some()),
        "ui.equationSettingsDialog" | "ui.equationInsert" => app.session.active().is_some(),
        "ui.insertCitation" | "ui.insertFootnote" | "ui.editField" => crate::dialogs::citation::place(app).is_some(),
        "ui.equationEdit" => crate::equations::selected(app).is_some(),
        "equation.editor" => app.equations.editor.is_some() || crate::equations::selected(app).is_some(),
        "equation.editStep" | "equation.pairs" => crate::equations::selected(app).is_some(),
        "object.editTikz" => crate::tikz::selected_figure(app).is_some(),
        "ui.swatchOptions" | "ui.newSwatch" | "ui.newColorGroup" => app.session.active().is_some(),
        "ui.graphicStyleOptions" => app.session.active().is_some(),
        "ui.colorBalanceDialog" | "ui.saturateDialog" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "ui.graphDesign" => app.session.active().is_some(),
        "ui.graphColumn" | "ui.graphMarker" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "object.onPath.release" | "object.onPath.detach" | "ui.onPathOptions" => {
            app.session.active().is_some_and(|d| d.selection.objects.iter().any(|id| splinx_engine::cmd::onpath_group(&d.doc, *id).is_some()))
        }
        "ui.gapOptions" => app
            .session
            .active()
            .is_some_and(|d| d.selection.objects.iter().any(|id| d.doc.node(*id).is_some_and(splinx_tools::builder::is_live_paint))),
        "ui.checkSpelling" => app.session.active().is_some(),
        "ui.renderVideoDialog" => app.session.active().is_some() && !app.video.busy(),
        "ui.renderQueue" => app.session.active().and_then(|d| d.doc.animation.as_deref()).is_some_and(|a| a.moves()),
        "ui.clipControls" => crate::dialogs::clip_controls::selected_instance(app).is_some(),
        "threeD.cancelVideo" => app.video.busy(),
        "threeD.materials" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "ui.saveSwatchLibrary" => app.session.active().is_some(),
        id if id.starts_with(crate::panels::swatches::USER_SLOT) => crate::panels::swatches::user_library(app, id).is_some(),
        "ui.flattenTransparencyDialog" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "ui.saveGraphicStyleLibrary" => app.session.active().is_some(),
        id if id.starts_with(crate::panels::graphic_styles::USER_SLOT) => crate::panels::graphic_styles::user_library(app, id).is_some(),
        "ui.expandDialog" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "ui.spotColors" => app.session.active().is_some(),
        "ui.menuDialog" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "ui.dxfOptionsDialog" => app.session.active().is_some(),
        "links.editOriginal" | "links.reveal" => selected_image(app, |im| im.link.is_some()),
        "ui.placementOptionsDialog" => selected_image(app, |_| true),
        "ui.packageDialog" | "docInfo.save" => app.session.active().is_some(),
        "ui.epsOptionsDialog" => app.session.active().is_some(),
        "file.saveForWeb" | "file.saveForWeb.browser" => app.session.active().is_some(),
        "file.exportSelection" => app.session.active().is_some_and(|d| !d.selection.is_empty()),
        "css.copy" | "css.exportFile" => app.session.active().is_some(),
        "print.printerSetup" => app.services.print.as_ref().is_some_and(|s| s.has_setup()),
        "plugin.dialog" => app.session.active().is_some(),
        "ui.perspectiveGridDialog" | "ui.savePerspectivePreset" => app.session.active().is_some(),
        id if id.starts_with(crate::dialogs::perspective_presets::SLOT) => {
            app.session.active().is_some() && crate::dialogs::perspective_presets::slot_preset(app, id).is_some()
        }
        "ui.perspectivePlane" => app.session.active().is_some(),
        _ => true,
    }
}

/// Is an image `keep` accepts selected?
fn selected_image(app: &SplinxApp, keep: impl Fn(&splinx_doc::ImageObject) -> bool) -> bool {
    app.session.active().is_some_and(|st| {
        st.selection.objects.iter().any(|id| st.doc.node(*id).is_some_and(|n| matches!(&n.kind, splinx_doc::NodeKind::Image(im) if keep(im))))
    })
}

pub fn menu_tree() -> Vec<(&'static str, Vec<Item>)> {
    let panel = |label: &'static str, id: &'static str| cp(label, "window.panel", json!({ "panel": id }));
    vec![
        (
            "Splinx",
            vec![
                c("About Splinx", "help.about"),
                Sep,
                c("Settings…", "edit.preferences"),
                Sep,
                sub("Theme", Brightness::ALL.iter().map(|b| cp(b.label(), "window.brightness", json!({"brightness": b.id()}))).collect()),
                Sep,
                c("Quit Splinx", "app.quit"),
            ],
        ),
        (
            "File",
            vec![
                c("New…", "file.newDialog"),
                c("New from Template…", "file.newFromTemplate"),
                c("Open…", "file.open"),
                c("Open Deck…", "deck.open"),
                sub("Open Recent Files", {
                    let mut v: Vec<Item> = RECENT_IDS.iter().map(|id| c("Recent File", id)).collect();
                    v.push(Sep);
                    v.push(c("Clear Recent Files", "file.clearRecent"));
                    v
                }),
                c("Show in Folder", "file.reveal"),
                Sep,
                c("Close", "file.close"),
                c("Close All", "file.closeAll"),
                c("Save", "file.save"),
                c("Save As…", "file.saveAs"),
                c("Save a Copy…", "file.saveCopy"),
                c("Save as Template…", "file.saveAsTemplate"),
                cp("Save to My Templates…", "template.save", json!({"name": "My template"})),
                c("Save as PDF…", "file.export.pdf"),
                c("Save for Office Documents…", "document.exportForOffice"),
                c("Revert", "file.revert"),
                sub(
                    "Data Recovery",
                    vec![
                        c("Clean Up Recovery Data", "file.recovery.clean"),
                        cp("Remove All Recovery Data Left Behind", "file.recovery.clean", json!({"all": true})),
                        Sep,
                        c("Data Recovery Settings…", "ui.recoverySettings"),
                    ],
                ),
                Sep,
                c("Place…", "file.place"),
                c("Import TikZ…", "file.importTikz"),
                c("Import Gaussian Splats…", "splats.import"),
                c("Import 3D Scene…", "threeD.importScene"),
                Sep,
                sub(
                    "Export",
                    vec![
                        c("Export for Screens…", "file.exportForScreens"),
                        c("Export As…", "file.exportAs"),
                        c("Export As SVG…", "file.export.svg"),
                        c("Export As PNG…", "file.export.png"),
                        c("Export As Lottie…", "file.export.lottie"),
                        c("Export As TikZ…", "file.export.tikz"),
                        cp("Export Selection As TikZ…", "file.export.tikz", json!({"selectedOnly": true})),
                        c("Save for Web (Legacy)…", "file.saveForWeb"),
                    ],
                ),
                c("Export Selection…", "file.exportSelection"),
                c("Export Animation…", "script.export.dialog"),
                c("Export 3D…", "threeD.exportFile"),
                c("Render 3D Video…", "ui.renderVideoDialog"),
                c("Render Queue…", "ui.renderQueue"),
                Sep,
                c("Package…", "ui.packageDialog"),
                sub("Scripts", vec![c("Other Script…", "script.runFile")]),
                Sep,
                c("Document Setup…", "file.documentSetup"),
                sub(
                    "Document Color Mode",
                    vec![
                        cp("CMYK Color", "file.documentColorMode", json!({"mode": "cmyk"})),
                        cp("RGB Color", "file.documentColorMode", json!({"mode": "rgb"})),
                    ],
                ),
                c("File Info…", "file.info"),
                Sep,
                c("Print…", "file.print"),
            ],
        ),
        (
            "Edit",
            vec![
                c("Undo", "edit.undo"),
                c("Redo", "edit.redo"),
                Sep,
                c("Cut", "edit.cut"),
                c("Copy", "edit.copy"),
                c("Paste", "edit.paste"),
                c("Paste in Front", "edit.pasteInFront"),
                c("Paste in Back", "edit.pasteInBack"),
                c("Paste in Place", "edit.pasteInPlace"),
                c("Paste on All Artboards", "edit.pasteOnAllArtboards"),
                c("Paste without Formatting", "edit.pasteWithoutFormatting"),
                c("Clear", "edit.clear"),
                Sep,
                cp("Find and Replace…", "edit.findReplace", json!({"find": "", "replace": "", "matchCase": false, "wholeWord": false})),
                c("Find Next", "edit.findNext"),
                sub(
                    "Spelling",
                    vec![
                        c("Auto Spell Check", "spell.auto"),
                        c("Check Spelling…", "ui.checkSpelling"),
                        c("Edit Custom Dictionary…", "ui.customDictionary"),
                    ],
                ),
                Sep,
                sub(
                    "Edit Colors",
                    vec![
                        c("Recolor Artwork…", "ui.recolorDialog"),
                        sub(
                            "Recolor with Preset",
                            vec![
                                cp("1 Color Job…", "ui.recolorDialog", json!({"colors": 1})),
                                cp("2 Color Job…", "ui.recolorDialog", json!({"colors": 2})),
                                cp("3 Color Job…", "ui.recolorDialog", json!({"colors": 3})),
                                cp("Color Library…", "ui.recolorDialog", json!({"library": ""})),
                            ],
                        ),
                        c("Adjust Color Balance…", "ui.colorBalanceDialog"),
                        c("Blend Front to Back", "edit.colors.blendFrontToBack"),
                        c("Blend Horizontally", "edit.colors.blendHorizontally"),
                        c("Blend Vertically", "edit.colors.blendVertically"),
                        c("Convert to CMYK", "edit.colors.toCMYK"),
                        c("Convert to Grayscale", "edit.colors.toGrayscale"),
                        c("Convert to RGB", "edit.colors.toRGB"),
                        c("Invert Colors", "edit.colors.invert"),
                        cp(
                            "Overprint Black…",
                            "edit.colors.overprintBlack",
                            json!({"remove": false, "percentage": 100, "fill": true, "stroke": true, "includeCmyBlacks": false, "includeSpotBlacks": false}),
                        ),
                        c("Saturate…", "ui.saturateDialog"),
                    ],
                ),
                c("Edit Original", "links.editOriginal"),
                Sep,
                c("Transparency Flattener Presets…", "ui.flattenerPresetsDialog"),
                c("Print Presets…", "ui.printPresetsDialog"),
                c("PDF Presets…", "ui.pdfPresetsDialog"),
                c("Perspective Grid Presets…", "ui.perspectivePresetsDialog"),
                Sep,
                c("Color Settings…", "edit.colorSettings"),
                c("Assign Profile…", "edit.assignProfile"),
                Sep,
                c("Keyboard Shortcuts…", "edit.keyboardShortcuts"),
                c("Preferences…", "edit.preferences"),
            ],
        ),
        (
            "Object",
            vec![
                sub("Transform", transform_items()),
                sub("Arrange", arrange_items()),
                sub(
                    "Align",
                    vec![
                        cp("Horizontal Align Left", "object.align", json!({"horizontal": "left"})),
                        cp("Horizontal Align Center", "object.align", json!({"horizontal": "center"})),
                        cp("Horizontal Align Right", "object.align", json!({"horizontal": "right"})),
                        cp("Vertical Align Top", "object.align", json!({"vertical": "top"})),
                        cp("Vertical Align Center", "object.align", json!({"vertical": "center"})),
                        cp("Vertical Align Bottom", "object.align", json!({"vertical": "bottom"})),
                    ],
                ),
                Sep,
                c("Group", "object.group"),
                c("Ungroup", "object.ungroup"),
                c("Edit TikZ…", "object.editTikz"),
                sub(
                    "Lock",
                    vec![c("Selection", "object.lock"), c("All Artwork Above", "object.lock.above"), c("Other Layers", "object.lock.otherLayers")],
                ),
                c("Unlock All", "object.unlockAll"),
                sub(
                    "Hide",
                    vec![c("Selection", "object.hide"), c("All Artwork Above", "object.hide.above"), c("Other Layers", "object.hide.otherLayers")],
                ),
                c("Show All", "object.showAll"),
                Sep,
                c("Expand…", "ui.expandDialog"),
                c("Expand Appearance", "effect.expandAppearance"),
                c("Expand as Wireframes", "threeD.expandWireframes"),
                c("Crop Image", "object.cropImage"),
                c("Rasterize…", "object.rasterize"),
                cp("Create Gradient Mesh…", "object.mesh.create", json!({"rows": 4, "cols": 4, "appearance": "flat", "highlight": 100})),
                c("Expand Gradient Mesh", "object.mesh.expand"),
                cp(
                    "Create Object Mosaic…",
                    "object.createObjectMosaic",
                    json!({"columns": 10, "rows": 10, "spacingX": 0, "spacingY": 0, "gray": false, "deleteRaster": false}),
                ),
                c("Vector Halftone…", "object.vectorHalftone"),
                c("Create Trim Marks", "object.createTrimMarks"),
                c("Flatten Transparency…", "ui.flattenTransparencyDialog"),
                Sep,
                c("Make Pixel Perfect", "object.makePixelPerfect"),
                Sep,
                sub(
                    "Slice",
                    vec![
                        c("Make", "object.slice.make"),
                        c("Release", "object.slice.release"),
                        c("Create from Guides", "object.slice.fromGuides"),
                        c("Create from Selection", "object.slice.fromSelection"),
                        Sep,
                        c("Duplicate Slice", "object.slice.duplicate"),
                        c("Combine Slices", "object.slice.combine"),
                        c("Divide Slices…", "object.slice.divide"),
                        Sep,
                        c("Delete All", "object.slice.deleteAll"),
                        c("Slice Options…", "object.slice.options"),
                        c("Clip to Artboard", "object.slice.clipToArtboard"),
                    ],
                ),
                Sep,
                sub(
                    "Path",
                    vec![
                        c("Join", "path.join"),
                        c("Average…", "path.average"),
                        Sep,
                        c("Outline Stroke", "object.path.outlineStroke"),
                        c("Offset Path…", "object.path.offsetPath"),
                        c("Reverse Path Direction", "path.reverse"),
                        Sep,
                        c("Simplify…", "object.path.simplify"),
                        c("Add Anchor Points", "object.path.addAnchorPoints"),
                        c("Remove Anchor Points", "path.removeAnchors"),
                        c("Divide Objects Below", "object.path.divideObjectsBelow"),
                        c("Split Into Grid…", "object.path.splitIntoGrid"),
                        Sep,
                        cp("Clean Up…", "object.path.cleanUp", json!({"strayPoints": true, "unpaintedObjects": true, "emptyTextPaths": true})),
                    ],
                ),
                sub("Shape", vec![c("Convert to Shape", "object.shape.convertToShape"), c("Expand Shape", "object.expandShape")]),
                sub(
                    "Pattern",
                    vec![c("Make", "object.pattern.make"), c("Edit Pattern", "object.pattern.edit"), c("Tile Edge Color…", "ui.tileEdgeColor")],
                ),
                sub(
                    "Repeat",
                    vec![
                        c("Radial", "object.repeat.radial"),
                        c("Grid", "object.repeat.grid"),
                        c("Mirror", "object.repeat.mirror"),
                        Sep,
                        c("Release", "object.repeat.release"),
                        c("Expand", "object.repeat.expand"),
                        c("Options…", "object.repeat.options"),
                    ],
                ),
                sub(
                    "Objects on Path",
                    vec![
                        c("Attach", "object.onPath.attach"),
                        c("Options…", "ui.onPathOptions"),
                        Sep,
                        c("Detach", "object.onPath.detach"),
                        c("Release", "object.onPath.release"),
                    ],
                ),
                sub(
                    "Blend",
                    vec![
                        c("Make", "object.blend.make"),
                        c("Release", "object.blend.release"),
                        Sep,
                        c("Blend Options…", "object.blend.options"),
                        Sep,
                        c("Expand", "object.blend.expand"),
                        Sep,
                        c("Replace Spine", "object.blend.replaceSpine"),
                        c("Reverse Spine", "object.blend.reverseSpine"),
                        c("Reverse Front to Back", "object.blend.reverseFrontToBack"),
                    ],
                ),
                sub(
                    "Envelope Distort",
                    vec![
                        // While an envelope is selected, Reset takes Make's place (`swapped_out`).
                        c("Make with Warp…", "object.envelope.makeWithWarp"),
                        c("Reset with Warp…", "object.envelope.resetWithWarp"),
                        c("Make with Mesh…", "object.envelope.makeWithMesh"),
                        c("Reset with Mesh…", "object.envelope.resetWithMesh"),
                        c("Make with Top Object", "object.envelope.makeWithTopObject"),
                        Sep,
                        c("Release", "object.envelope.release"),
                        c("Envelope Options…", "object.envelope.options"),
                        c("Expand", "object.envelope.expand"),
                        Sep,
                        c("Edit Contents", "object.envelope.editContents"),
                    ],
                ),
                sub(
                    "Perspective",
                    vec![
                        c("Attach to Active Plane", "perspective.attach"),
                        c("Release with Perspective", "perspective.release"),
                        c("Move Plane to Match Object", "perspective.plane.matchObject"),
                        c("Edit Text", "perspective.editText"),
                    ],
                ),
                sub(
                    "Live Paint",
                    vec![
                        c("Make", "livePaint.make"),
                        c("Merge", "livePaint.merge"),
                        c("Release", "livePaint.release"),
                        Sep,
                        c("Gap Options…", "ui.gapOptions"),
                        Sep,
                        c("Expand", "livePaint.expand"),
                    ],
                ),
                sub(
                    "Image Trace",
                    vec![
                        cp("Make…", "imageTrace.make", json!({"preset": "Black and White Logo"})),
                        cp("Make and Expand…", "imageTrace.makeAndExpand", json!({"preset": "6 Colors"})),
                        c("Release", "imageTrace.release"),
                        c("Expand", "imageTrace.expand"),
                    ],
                ),
                sub(
                    "Text Wrap",
                    vec![
                        c("Make", "object.textWrap.make"),
                        c("Release", "object.textWrap.release"),
                        c("Text Wrap Options…", "object.textWrap.options"),
                    ],
                ),
                Sep,
                sub(
                    "Clipping Mask",
                    vec![
                        c("Make", "object.clippingMask.make"),
                        c("Release", "object.clippingMask.release"),
                        c("Edit Contents", "object.clippingMask.editContents"),
                        c("Edit Clipping Path", "object.clippingMask.editMask"),
                    ],
                ),
                sub("Compound Path", vec![c("Make", "object.compoundPath.make"), c("Release", "object.compoundPath.release")]),
                sub(
                    "Artboards",
                    vec![
                        c("Convert to Artboards", "artboard.convertToArtboards"),
                        cp("Rearrange All Artboards…", "artboard.rearrange", rearrange_defaults()),
                        Sep,
                        c("Fit to Artwork Bounds", "artboard.fitToArt"),
                        c("Fit to Selected Art", "artboard.fitToSelection"),
                    ],
                ),
                sub(
                    "Graph",
                    vec![
                        c("Type…", "graph.setType"),
                        c("Data…", "graph.setData"),
                        c("Design…", "ui.graphDesign"),
                        c("Column…", "ui.graphColumn"),
                        c("Marker…", "ui.graphMarker"),
                    ],
                ),
                sub(
                    "Collect for Export",
                    vec![
                        cp("As Single Asset", "assets.add", json!({"multiple": false})),
                        cp("As Multiple Assets", "assets.add", json!({"multiple": true})),
                    ],
                ),
                Sep,
                sub("Plug-ins", crate::dialogs::plugin::object_menu()),
            ],
        ),
        (
            "Type",
            vec![
                sub("Font", font_items()),
                sub("Recent Fonts", RECENT_FONT_IDS.iter().map(|id| c("Recent Font", id)).collect()),
                sub("Size", TYPE_SIZES.iter().map(|(l, n)| cp(l, "text.setStyle", json!({ "size": n }))).collect()),
                Sep,
                panel("Glyphs", "glyphs"),
                sub("Insert Special Character", insert_items(INSERT_SPECIAL)),
                sub("Insert Whitespace Character", insert_items(INSERT_WHITESPACE)),
                sub("Insert Break Character", insert_items(INSERT_BREAK)),
                Sep,
                c("Convert To Area Type", "type.convertToAreaType"),
                c("Convert To Point Type", "type.convertToPointType"),
                c("Area Type Options…", "text.areaOptions"),
                sub(
                    "Type on a Path",
                    vec![
                        cp("Rainbow", "type.pathOptions", json!({"effect": "rainbow"})),
                        cp("Skew", "type.pathOptions", json!({"effect": "skew"})),
                        cp("3D Ribbon", "type.pathOptions", json!({"effect": "3dRibbon"})),
                        cp("Stair Step", "type.pathOptions", json!({"effect": "stairStep"})),
                        cp("Gravity", "type.pathOptions", json!({"effect": "gravity"})),
                        Sep,
                        cp("Type on a Path Options…", "type.pathOptions", json!({"start": 0})),
                    ],
                ),
                sub(
                    "Threaded Text",
                    vec![
                        c("Create", "text.thread.create"),
                        c("Release Selection", "text.thread.releaseSelection"),
                        c("Remove Threading", "text.thread.remove"),
                    ],
                ),
                c("Fit Headline", "text.fitHeadline"),
                Sep,
                c("Insert Equation", "ui.equationInsert"),
                c("Edit Equation", "ui.equationEdit"),
                c("Edit Equation in Window", "equation.editor"),
                c("Equation Settings…", "equation.preamble"),
                Sep,
                c("Insert Citation…", "ui.insertCitation"),
                c("Insert Footnote…", "ui.insertFootnote"),
                c("Edit Citation or Footnote…", "ui.editField"),
                c("Insert Bibliography", "bib.insertList"),
                panel("Bibliography", crate::panels::bibliography::ID),
                sub(
                    "Lists",
                    vec![
                        c("Bulleted List", "text.list.bullets"),
                        c("Numbered List", "text.list.numbers"),
                        c("No List", "text.list.none"),
                        Sep,
                        c("Increase List Level", "text.list.indent"),
                        c("Decrease List Level", "text.list.outdent"),
                        Sep,
                        c("Restart Numbering", "text.list.restart"),
                        c("Continue Numbering", "text.list.continue"),
                    ],
                ),
                Sep,
                c("Find Font…", "type.findFont"),
                sub(
                    "Change Case",
                    vec![
                        cp("UPPERCASE", "type.changeCase", json!({"case": "upper"})),
                        cp("lowercase", "type.changeCase", json!({"case": "lower"})),
                        cp("Title Case", "type.changeCase", json!({"case": "title"})),
                        cp("Sentence case", "type.changeCase", json!({"case": "sentence"})),
                    ],
                ),
                cp("Smart Punctuation…", "type.smartPunctuation", json!({"quotes": true, "dashes": true, "ellipsis": true, "scope": "selection"})),
                Sep,
                c("Create Outlines", "type.createOutlines"),
                c("Optical Margin Alignment", "type.opticalMargin"),
                Sep,
                c("Fill with Placeholder Text", "type.fillPlaceholder"),
                Sep,
                c("Show Hidden Characters", "type.hiddenCharacters"),
                sub("Type Orientation", vec![c("Horizontal", "type.orientation.horizontal"), c("Vertical", "type.orientation.vertical")]),
            ],
        ),
        ("Select", {
            let mut v = vec![
                c("All", "select.all"),
                c("All on Active Artboard", "select.allOnArtboard"),
                c("Deselect", "select.none"),
                c("Reselect", "select.reselect"),
                Sep,
                c("Inverse", "select.inverse"),
                Sep,
                c("Next Object Above", "select.nextAbove"),
                c("Next Object Below", "select.nextBelow"),
                Sep,
                sub(
                    "Same",
                    vec![
                        c("Appearance", "select.same.appearance"),
                        c("Appearance Attribute", "select.same.appearanceAttribute"),
                        c("Blending Mode", "select.same.blendingMode"),
                        c("Fill & Stroke", "select.same.fillAndStroke"),
                        c("Fill Color", "select.same.fillColor"),
                        c("Opacity", "select.same.opacity"),
                        c("Stroke Color", "select.same.strokeColor"),
                        c("Stroke Weight", "select.same.strokeWeight"),
                        c("Graphic Style", "select.same.graphicStyle"),
                        c("Shape", "select.same.shapeType"),
                        c("Symbol Instance", "select.same.symbolInstance"),
                        Sep,
                        c("Font Family", "select.same.fontFamily"),
                        c("Font Family & Style", "select.same.fontFamilyStyle"),
                        c("Font Family, Style & Size", "select.same.fontFamilyStyleSize"),
                        c("Font Size", "select.same.fontSize"),
                        c("Text Fill Color", "select.same.textFillColor"),
                        c("Text Stroke Color", "select.same.textStrokeColor"),
                    ],
                ),
                sub(
                    "Object",
                    vec![
                        c("All on Same Layers", "select.object.allOnSameLayers"),
                        c("Direction Handles", "select.object.directionHandles"),
                        Sep,
                        c("Brush Strokes", "select.object.brushStrokes"),
                        c("Bristle Brush Strokes", "select.object.bristleBrushStrokes"),
                        c("Clipping Masks", "select.object.clippingMasks"),
                        c("Slices", "select.object.slices"),
                        c("Stray Points", "select.object.strayPoints"),
                        c("Open Paths", "select.object.openPaths"),
                        Sep,
                        c("All Text Objects", "select.object.textObjects"),
                        c("Point Text Objects", "select.object.pointText"),
                        c("Area Text Objects", "select.object.areaText"),
                    ],
                ),
                c("Start Global Edit", "select.globalEdit"),
                Sep,
                c("Save Selection…", "select.save"),
                c("Edit Selection…", "select.editSaved"),
                Sep,
            ];
            v.extend(SAVED_SELECTION_IDS.iter().map(|id| c("Saved Selection", id)));
            v
        }),
        ("Effect", effect_menu()),
        (
            "View",
            vec![
                c("Outline", "view.outline"),
                c("Overprint Preview", "view.overprintPreview"),
                c("Pixel Preview", "view.pixelPreview"),
                c("Trim View", "view.trimView"),
                c("Presentation Mode", "view.presentation"),
                c("Present", "script.present"),
                sub(
                    "Screen Mode",
                    vec![
                        cp("Normal Screen Mode", "view.screenMode", json!({"mode": 0})),
                        cp("Full Screen Mode with Menu Bar", "view.screenMode", json!({"mode": 1})),
                        cp("Full Screen Mode", "view.screenMode", json!({"mode": 2})),
                    ],
                ),
                Sep,
                sub(
                    "Proof Setup",
                    vec![
                        cp("Working CMYK", "view.proofSetup", json!({"target": "workingCmyk", "proof": true})),
                        cp("Legacy Macintosh RGB (Gamma 1.8)", "view.proofSetup", json!({"target": "legacyMacRgb", "proof": true})),
                        cp("Internet Standard RGB (sRGB)", "view.proofSetup", json!({"target": "srgb", "proof": true})),
                        cp("Monitor RGB", "view.proofSetup", json!({"target": "monitorRgb", "proof": true})),
                        cp("Color blindness – Protanopia-type", "view.proofSetup", json!({"target": "protanopia", "proof": true})),
                        cp("Color blindness – Deuteranopia-type", "view.proofSetup", json!({"target": "deuteranopia", "proof": true})),
                        cp("Customize…", "window.panel", json!({"panel": "separations"})),
                    ],
                ),
                c("Proof Colors", "view.proofColors"),
                Sep,
                c("Check Layout", "document.checkLayout"),
                Sep,
                c("Zoom In", "view.zoomIn"),
                c("Zoom Out", "view.zoomOut"),
                c("Fit Artboard in Window", "view.fitArtboard"),
                c("Fit All in Window", "view.fitAll"),
                c("Zoom to Selection", "view.zoomSelection"),
                c("Actual Size", "view.actualSize"),
                Sep,
                c("Reset Rotate View", "view.rotateReset"),
                Sep,
                c("Hide Edges", "view.edges"),
                c("Hide Artboards", "view.artboards"),
                c("Show Print Tiling", "view.printTiling"),
                c("Hide Slices", "view.slices.hide"),
                c("Lock Slices", "view.slices.lock"),
                Sep,
                sub(
                    "Rulers",
                    vec![
                        c("Show Rulers", "view.rulers"),
                        c("Change to Global Rulers", "view.globalRulers"),
                        c("Show Video Rulers", "view.videoRulers"),
                    ],
                ),
                c("Hide Bounding Box", "view.boundingBox"),
                c("Show Transparency Grid", "view.transparencyGrid"),
                c("Hide Text Threads", "view.textThreads"),
                c("Hide Gradient Annotator", "view.gradientAnnotator"),
                c("Hide Corner Widget", "view.cornerWidget"),
                Sep,
                sub(
                    "Guides",
                    vec![
                        c("Hide Guides", "view.guides"),
                        c("Lock Guides", "view.guides.lock"),
                        c("Make Guides", "view.guides.make"),
                        c("Release Guides", "view.guides.release"),
                        c("Clear Guides", "view.guides.clear"),
                    ],
                ),
                c("Smart Guides", "view.smartGuides"),
                sub(
                    "Perspective Grid",
                    vec![
                        c("Show Grid", "perspective.grid.show"),
                        c("Show Rulers", "perspective.grid.rulers"),
                        c("Snap to Grid", "perspective.grid.snap"),
                        c("Lock Grid", "perspective.grid.lock"),
                        c("Lock Station Point", "perspective.grid.lockStation"),
                        Sep,
                        c("Define Grid…", "ui.perspectiveGridDialog"),
                        sub("One Point Perspective", crate::dialogs::perspective_presets::menu(1, PERSPECTIVE_SLOTS[0])),
                        sub("Two Point Perspective", crate::dialogs::perspective_presets::menu(2, PERSPECTIVE_SLOTS[1])),
                        sub("Three Point Perspective", crate::dialogs::perspective_presets::menu(3, PERSPECTIVE_SLOTS[2])),
                        Sep,
                        c("Save Grid as Preset…", "ui.savePerspectivePreset"),
                    ],
                ),
                c("Show Grid", "view.grid"),
                c("Snap to Grid", "view.snapToGrid"),
                c("Snap to Pixel", "view.snapToPixel"),
                c("Snap to Point", "view.snapToPoint"),
                c("Snap to Glyph", "view.snapToGlyph"),
                Sep,
                c("New View…", "view.saved.new"),
                c("Edit Views…", "view.saved.edit"),
                Sep,
                c("Saved View 1", "view.goto1"),
                c("Saved View 2", "view.goto2"),
                c("Saved View 3", "view.goto3"),
                c("Saved View 4", "view.goto4"),
                c("Saved View 5", "view.goto5"),
                c("Saved View 6", "view.goto6"),
                c("Saved View 7", "view.goto7"),
                c("Saved View 8", "view.goto8"),
                c("Saved View 9", "view.goto9"),
                c("Saved View 10", "view.goto10"),
            ],
        ),
        (
            "Window",
            vec![
                // A second view of the document: in this window, as two panes (crate::split).
                sub(
                    "Split View",
                    vec![
                        c("Side by Side", "view.split.sideBySide"),
                        c("Stacked", "view.split.stacked"),
                        c("Single", "view.split.single"),
                        Sep,
                        c("Next Pane", "view.split.nextPane"),
                        c("Zoom to Selection", "view.zoomSelection"),
                    ],
                ),
                c("Next Document", "window.nextDocument"),
                c("Previous Document", "window.previousDocument"),
                sub("Workspace", crate::workspaces::menu_items()),
                // The bars and the menu: which parts of the window show.
                sub(
                    "Interface",
                    vec![
                        c("Control", "window.control"),
                        c("Contextual Task Bar", "window.taskBar"),
                        c("Tools", "window.toolbar"),
                        sub("Toolbars", vec![c("Advanced", "window.toolbarAdvanced"), c("Single / Double Column", "window.toolbarColumns")]),
                        c("Tool Dock", "window.toolDock"),
                        c("Panel Icons", "window.iconColumn"),
                        c("Compact Menu", "window.compactMenu"),
                        c("Quiet Status Bar", "window.quietChrome"),
                    ],
                ),
                Sep,
                // The panels used most stay at the top level; the others are grouped below, so the
                // whole menu fits a 640 pt window without scrolling. Script, a submenu too, comes
                // last: the pointer reaches the items above it without passing over it.
                panel("Inspector", "properties"),
                panel("Layers", "layers"),
                c("Agent", "agent.panel"),
                c("Timeline", "timeline.show"),
                panel("Narration", "narration"),
                c("Audio Tracks", "narration.tracks"),
                panel("3D and Materials", crate::panels::three_d::ID),
                Sep,
                sub(
                    "Color and Paint",
                    vec![
                        panel("Appearance", "appearance"),
                        panel("Brushes", "brushes"),
                        panel("Color", "color"),
                        panel("Color Guide", "colorGuide"),
                        panel("Color Themes", "colorThemes"),
                        panel("Gradient", "gradient"),
                        panel("Graphic Styles", "graphicStyles"),
                        panel("Pattern Options", "patternOptions"),
                        panel("Stroke", "stroke"),
                        panel("Swatches", "swatches"),
                        panel("Symbols", "symbols"),
                        panel("Transparency", "transparency"),
                    ],
                ),
                sub(
                    "Type",
                    vec![
                        panel("Character", "character"),
                        panel("Character Styles", "charStyles"),
                        panel("Glyphs", "glyphs"),
                        panel("OpenType", "openType"),
                        panel("Paragraph", "paragraph"),
                        panel("Paragraph Styles", "paraStyles"),
                        panel("Tabs", "tabs"),
                    ],
                ),
                sub(
                    "Arrange and Shape",
                    vec![
                        panel("Align", "align"),
                        panel("Artboards", "artboards"),
                        panel("Image Trace", "imageTrace"),
                        panel("Magic Wand", "magicWand"),
                        panel("Pathfinder", "pathfinder"),
                        panel("Transform", "transform"),
                        panel("UV Map", crate::panels::uv_map::ID),
                    ],
                ),
                sub(
                    "Document",
                    vec![
                        panel("Actions", "actions"),
                        panel("Asset Export", crate::panels::asset_export::ID),
                        panel("Attributes", "attributes"),
                        panel("Bibliography", crate::panels::bibliography::ID),
                        panel("CSS Properties", crate::panels::css_properties::ID),
                        panel("Document Info", "docInfo"),
                        panel("Flattener Preview", crate::panels::flattener_preview::ID),
                        panel("History", "history"),
                        panel("Info", "info"),
                        panel("Insert", "libraries"),
                        panel("Links", crate::panels::links::ID),
                        panel("Navigator", "navigator"),
                        panel("Separations Preview", "separations"),
                        panel("SVG Interactivity", crate::panels::svg_interactivity::ID),
                        panel("Variables", crate::panels::variables::ID),
                    ],
                ),
                sub(
                    "Libraries",
                    vec![
                        sub("Brush Libraries", crate::panels::brush_symbol_libraries::brush_window_menu()),
                        sub("Graphic Style Libraries", crate::panels::graphic_styles::window_menu()),
                        sub("Swatch Libraries", crate::panels::swatches::window_menu()),
                        sub("Symbol Libraries", crate::panels::brush_symbol_libraries::symbol_window_menu()),
                    ],
                ),
                sub(
                    "Script",
                    vec![
                        panel("Script Panel", "script"),
                        Sep,
                        c("New Script", "script.new"),
                        c("Open Script…", "script.open"),
                        c("Save Script", "script.save"),
                        Sep,
                        c("Run Script", "script.run"),
                        c("Stop Script", "script.stop"),
                        c("Live Run", "script.live"),
                        c("Wrap Long Lines", "script.wrap"),
                        c("Show Changes", "script.showChanges"),
                        c("Compare with Previous Run", "script.compare"),
                        c("Show Source Line", "script.sourceOf"),
                    ],
                ),
            ],
        ),
        ("Help", vec![c("Search Commands…", "help.commandPalette"), c("Splinx Help…", "help.docs"), Sep, c("About Splinx", "help.about")]),
    ]
}

/// Object → Transform (also in the canvas context menu).
fn transform_items() -> Vec<Item> {
    vec![
        c("Transform Again", "object.transformAgain"),
        Sep,
        c("Move…", "object.move"),
        c("Rotate…", "object.rotate"),
        c("Reflect…", "object.reflect"),
        c("Scale…", "object.scale"),
        c("Shear…", "object.shear"),
        Sep,
        c("Transform Each…", "object.transformEach"),
        Sep,
        c("Reset Bounding Box", "object.resetBoundingBox"),
    ]
}

/// Object → Arrange (also in the canvas context menu).
fn arrange_items() -> Vec<Item> {
    vec![
        c("Bring to Front", "object.arrange.bringToFront"),
        c("Bring Forward", "object.arrange.bringForward"),
        c("Send Backward", "object.arrange.sendBackward"),
        c("Send to Back", "object.arrange.sendToBack"),
        Sep,
        c("Send to Current Layer", "object.arrange.sendToCurrentLayer"),
    ]
}

/// The canvas context menu (right-click): what applies to the selection, or to the view when
/// nothing is selected. Commands that can't run now are left out rather than greyed out.
pub fn context_items(app: &SplinxApp) -> Vec<Item> {
    use splinx_doc::NodeKind;
    let Some(st) = app.session.active() else { return vec![] };
    let roots: Vec<&splinx_doc::Node> = st.selection.objects.iter().filter_map(|id| st.doc.node(*id)).collect();
    let any = |f: fn(&NodeKind) -> bool| roots.iter().any(|n| f(&n.kind));
    let several = roots.len() >= 2;
    let mut v = vec![c("Undo", "edit.undo"), c("Redo", "edit.redo"), Sep];
    if st.isolation.is_some() {
        v.extend([c("Exit Isolation Mode", "object.exitIsolation"), Sep]);
    }
    if roots.is_empty() {
        v.extend([
            c("Paste", "edit.paste"),
            Sep,
            c("Zoom In", "view.zoomIn"),
            c("Zoom Out", "view.zoomOut"),
            c("Fit Artboard in Window", "view.fitArtboard"),
            Sep,
            c("Show Rulers", "view.rulers"),
            c("Show Grid", "view.grid"),
            c("Hide Guides", "view.guides"),
            c("Lock Guides", "view.guides.lock"),
            Sep,
            c("Select All", "select.all"),
        ]);
    } else {
        v.extend([c("Cut", "edit.cut"), c("Copy", "edit.copy"), c("Paste", "edit.paste"), Sep]);
        if let [one] = roots.as_slice()
            && one.is_container()
        {
            v.push(c("Isolate Selected Group", "object.isolate"));
        }
        if several {
            v.push(c("Group", "object.group"));
        }
        if any(|k| matches!(k, NodeKind::Group { clip: false, .. })) {
            v.push(c("Ungroup", "object.ungroup"));
        }
        let paths = any(|k| matches!(k, NodeKind::Path { .. }));
        if paths {
            v.extend([c("Join", "path.join"), c("Average…", "path.average")]);
        }
        if !st.selection.anchors.is_empty() {
            v.push(c("Remove Anchor Points", "path.removeAnchors"));
        }
        if several {
            v.push(c("Make Clipping Mask", "object.clippingMask.make"));
        }
        if any(|k| matches!(k, NodeKind::Group { clip: true, .. })) {
            v.push(c("Release Clipping Mask", "object.clippingMask.release"));
        }
        if several && paths {
            v.push(c("Make Compound Path", "object.compoundPath.make"));
        }
        if any(|k| matches!(k, NodeKind::Compound { .. })) {
            v.push(c("Release Compound Path", "object.compoundPath.release"));
        }
        v.extend([
            c("Make Guides", "view.guides.make"),
            Sep,
            sub("Transform", transform_items()),
            sub("Arrange", arrange_items()),
            sub(
                "Select",
                vec![c("Next Object Above", "select.nextAbove"), c("Next Object Below", "select.nextBelow"), Sep, c("Deselect", "select.none")],
            ),
            Sep,
            c("Export Selection…", "file.exportSelection"),
            Sep,
            c("Show Source Line", "script.sourceOf"),
        ]);
    }
    prune(app, v)
}

/// `items` without the commands that can't run now (Undo and Redo stay, greyed out), submenus
/// left empty, and separators that no longer separate anything.
fn prune(app: &SplinxApp, items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    for it in items {
        let it = match it {
            Item::Sub(l, children) => Item::Sub(l, prune(app, children)),
            it => it,
        };
        let keep = match &it {
            Item::Cmd(_, id, _) => matches!(*id, "edit.undo" | "edit.redo") || enabled(app, id),
            Item::Sub(_, children) => !children.is_empty(),
            Item::Sep => out.last().is_some_and(|l| !matches!(l, Item::Sep)),
            _ => true,
        };
        if keep {
            out.push(it);
        }
    }
    if matches!(out.last(), Some(Item::Sep)) {
        out.pop();
    }
    out
}

/// The canvas context menu's popup; the item clicked goes in `clicked`, for [`invoke`].
pub fn context_menu_body(app: &SplinxApp, ui: &mut egui::Ui, clicked: &mut Option<(String, Value)>) {
    widgets::menu_scroll(ui, |ui| {
        ui.set_min_width(200.0);
        // Its toggles already say what they do (Show Rulers, Hide Guides): no check-mark gutter.
        render_items(app, ui, &context_items(app), false, clicked);
    });
}

/// Render the menu bar.
/// The in-window menu bar. Returns where its titles end (x): the bar itself takes the full width.
pub fn menu_bar(app: &mut SplinxApp, ui: &mut egui::Ui) -> f32 {
    let t = Tokens::get(ui.ctx());
    let mut clicked: Option<(String, Value)> = None;
    let tree = menu_tree();
    let end = egui::MenuBar::new()
        .ui(ui, |ui| {
            let mut titles = Vec::with_capacity(tree.len());
            for (i, (title, items)) in tree.iter().enumerate() {
                let text = if i == 0 {
                    egui::RichText::new(tl!(title)).font(theme::semibold(13.0)).color(t.text)
                } else {
                    egui::RichText::new(tl!(title)).size(13.0).color(t.text)
                };
                titles.push(ui.menu_button(text, |ui| menu_body(app, ui, items, &mut clicked)).response);
            }
            switch_on_hover(ui.ctx(), &titles);
            ui.cursor().min.x
        })
        .inner;
    if let Some((id, p)) = clicked {
        invoke(app, &id, p);
    }
    end
}

/// The compact menu (`window.compactMenu`): one menu button whose popup lists the menu bar's
/// titles, each opening its menu to the side. Returns the button's response.
pub fn compact_menu(app: &mut SplinxApp, ui: &mut egui::Ui) -> egui::Response {
    let mut clicked: Option<(String, Value)> = None;
    let resp = widgets::icon_button(ui, "menu", tl!("Menu"), false, 28.0);
    let tree = menu_tree();
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(200.0);
        for (title, items) in &tree {
            ui.menu_button(tl!(title), |ui| menu_body(app, ui, items, &mut clicked));
        }
    });
    if let Some((id, p)) = clicked {
        invoke(app, &id, p);
    }
    resp
}

/// Whether the pointer at `p` is really over the menu title `title`: inside it, and with no
/// popup above it (a tall menu that egui moves up can cover the bar; hovering that menu must
/// not switch to the title under it).
fn pointer_reaches_title(ctx: &egui::Context, title: &egui::Response, p: egui::Pos2) -> bool {
    title.interact_rect.contains(p) && ctx.layer_id_at(p) == Some(title.layer_id)
}

/// Like a native menu bar: while one top-level menu is open, moving the pointer onto another
/// title opens that menu instead (egui alone needs a click on each title).
fn switch_on_hover(ctx: &egui::Context, titles: &[egui::Response]) {
    let ids: Vec<egui::Id> = titles.iter().map(egui::Popup::default_response_id).collect();
    let Some(open) = ids.iter().position(|id| egui::Popup::is_id_open(ctx, *id)) else {
        return;
    };
    // `Response::hovered` is false while a menu's popup is open, so hit-test the titles here.
    let Some(p) = ctx.pointer_hover_pos() else {
        return;
    };
    // Only a moving pointer switches: one resting on a title leaves the open menu alone.
    if ctx.input(|i| i.pointer.delta() == egui::Vec2::ZERO) {
        return;
    }
    let Some(i) = titles.iter().position(|title| pointer_reaches_title(ctx, title, p)) else {
        return;
    };
    if i != open
        && let Some(id) = ids.get(i)
    {
        egui::Popup::open_id(ctx, *id);
        ctx.request_repaint();
    }
}

/// A top-level menu's popup: as wide as its widest item (label plus shortcut), at least 230 pt;
/// it scrolls when it is taller than the window.
fn menu_body(app: &SplinxApp, ui: &mut egui::Ui, items: &[Item], clicked: &mut Option<(String, Value)>) {
    widgets::menu_scroll(ui, |ui| {
        ui.set_min_width(230.0);
        render_items(app, ui, items, true, clicked);
    });
}

/// `items` as menu buttons; with `checks`, items that can be on or off show a check mark (or the
/// room for one).
fn render_items(app: &SplinxApp, ui: &mut egui::Ui, items: &[Item], checks: bool, clicked: &mut Option<(String, Value)>) {
    let t = Tokens::get(ui.ctx());
    for it in items {
        match it {
            Item::Sep => {
                ui.separator();
            }
            Item::Header(h) => {
                ui.label(egui::RichText::new(tl!(h)).size(11.0).color(t.text_dim));
            }
            Item::Sub(label, children) => {
                ui.menu_button(tl!(label), |ui| {
                    widgets::menu_scroll(ui, |ui| {
                        ui.set_min_width(200.0);
                        render_items(app, ui, children, checks, clicked);
                    });
                });
            }
            Item::Todo(label) => {
                ui.add_enabled_ui(false, |ui| {
                    ui.add(egui::Button::new(tl!(label)));
                })
                .response
                .on_disabled_hover_text(tl!("Coming soon — tracked in the parity plan"));
            }
            Item::Cmd(label, id, p) => {
                let en = enabled(app, id);
                // Unused saved-view and recent-file slots are hidden (only the real ones are listed).
                if (!en && hidden_when_disabled(id)) || swapped_out(app, id) {
                    continue;
                }
                let label = display_label(app, id, label);
                let sc = item_shortcut(id, p).map(pretty_shortcut).unwrap_or_default();
                let chk = checks.then(|| checked(app, id, p)).flatten();
                let text = match chk {
                    Some(true) => format!("✓  {label}"),
                    Some(false) => format!("     {label}"),
                    None => label,
                };
                let r = ui.add_enabled(en, egui::Button::new(text).shortcut_text(sc));
                // Type → Font: each family's sample beside its name (Enable in-menu font previews).
                if *id == "text.setStyle"
                    && app.session.prefs.font_preview
                    && let Some(family) = p.get("font").and_then(Value::as_str)
                {
                    crate::font_menu::menu_item_sample(ui, r.rect, family);
                }
                if r.clicked() {
                    *clicked = Some(click_target(label_of(it), id, p));
                    ui.close();
                }
            }
        }
    }
}

/// The centre of the selected objects' bounds (none without a selection).
fn selection_centre(app: &SplinxApp) -> Option<splinx_geom::Point> {
    let st = app.session.active()?;
    if st.selection.objects.is_empty() {
        return None;
    }
    app.session.transform_box(&st.selection.objects).map(|b| b.center())
}

/// What the Home screen remembers when it opens (`app.home`): the active document and the
/// document count. When either changes, the Home screen gives way to the document.
pub(crate) fn home_key(app: &SplinxApp) -> (Option<u64>, usize) {
    (app.session.active().map(|d| d.uid), app.session.documents().len())
}

fn label_of(it: &Item) -> &'static str {
    match it {
        Item::Cmd(l, _, _) => l,
        _ => "",
    }
}

/// What a menu click runs: items whose label ends with "…" and that carry default params open a
/// generic parameter dialog (fields = the defaults) instead of running immediately.
pub fn click_target(label: &str, id: &str, p: &Value) -> (String, Value) {
    let dialog = label.ends_with('…')
        && p.as_object().is_some_and(|o| !o.is_empty())
        && !matches!(id, "effect.dialog" | "window.panel" | "window.brightness" | "view.screenMode" | "plugin.dialog");
    if dialog {
        return ("ui.paramDialog".into(), json!({"command": id, "label": label.trim_end_matches('…'), "params": p}));
    }
    (id.to_string(), if p.is_null() { json!({}) } else { p.clone() })
}

/// Rearrange All Artboards' defaults (Object › Artboards and the Artboards panel's menu): two
/// columns 20 pt apart, filled row by row, the artwork moving with its artboard.
fn rearrange_defaults() -> Value {
    json!({"columns": 2, "spacing": 20, "byColumn": false, "moveArtwork": true})
}

/// `ui.paramDialog` params opening Rearrange All Artboards.
pub(crate) fn rearrange_params() -> Value {
    json!({"command": "artboard.rearrange", "label": "Rearrange All Artboards", "params": rearrange_defaults()})
}

/// The dialog (kind, fields) the menu item of command `id` opens, as the reference app's does.
pub(crate) fn menu_dialog(id: &str) -> Option<(&'static str, Value)> {
    Some(match id {
        "object.move" => ("move", json!({"dx": "0 pt", "dy": "0 pt"})),
        "object.rotate" => ("rotate", json!({"angle": 0})),
        "object.scale" => ("scale", json!({"sx": 100, "sy": 100, "uniform": true})),
        "object.transformEach" => (crate::dialogs::transform_each::KIND, crate::dialogs::transform_each::fields()),
        "object.reflect" => ("reflect", json!({"axis": "vertical"})),
        "object.shear" => ("shear", json!({"angle": 0, "axis": "horizontal"})),
        "path.average" => ("average", json!({"axis": "both"})),
        "object.path.offsetPath" => ("offsetPath", json!({"offset": "10 pt", "joins": "miter", "miterLimit": 4})),
        "object.path.simplify" => ("simplify", json!({"tolerance": "1 pt"})),
        "object.path.splitIntoGrid" => ("splitIntoGrid", json!({"rows": 2, "columns": 2, "gutter": "12 pt"})),
        "object.vectorHalftone" => (crate::dialogs::halftone::KIND, crate::dialogs::halftone::fields()),
        _ => return None,
    })
}

/// Invoke a menu/command id with UI side effects (dialogs for "…" commands that need input).
pub fn invoke(app: &mut SplinxApp, id: &str, p: Value) {
    // ⌘S from the system menu bar while the Script panel's editor has the keyboard saves the script.
    let id = if id == "file.save" && app.script.focused { "script.save" } else { id };
    // ⌘Z in the Deck view undoes the deck's own changes (notes, slide order).
    let id = crate::deck::redirect(app, id).unwrap_or(id);
    // ⌘C and ⌘V over the Timeline copy and paste its keys
    let id = crate::timeline::redirect(app, id).unwrap_or(id);
    if waits_for_ime(app, id) {
        return;
    }
    if let Some((kind, fields)) = menu_dialog(id)
        && p.as_object().is_none_or(|o| o.is_empty())
    {
        app.ui.dialog = Some(crate::state::Dialog::new(kind, fields));
        return;
    }
    // Envelope Distort: Warp Options, Envelope Mesh and Envelope Options, from the selection.
    if crate::dialogs::envelope::opens(id) && p.as_object().is_none_or(|o| o.is_empty()) {
        if let Err(e) = crate::dialogs::envelope::open(app, id) {
            app.status(e);
        }
        return;
    }
    // Repeat Options: a dialog with the selected repeat's current values.
    if id == "object.repeat.options"
        && p.as_object().is_none_or(|o| o.is_empty())
        && let Some(fields) = crate::panels::pattern_options::repeat_fields(app)
    {
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Repeat Options", "params": fields}));
        return;
    }
    // Frame with Camera: with the Timeline open, a camera key at the playhead
    if matches!(id, "camera.frame" | "camera.focus") && p.as_object().is_none_or(|o| o.is_empty()) && app.timeline.open {
        let t = app.timeline.t;
        if let Err(e) = app.run(id, json!({"t": t})) {
            app.status(e);
        }
        return;
    }
    // Place in 3D…: a dialog with the selected object's depth and whether it faces the camera.
    if id == "object.place3d" && p.as_object().is_none_or(|o| o.is_empty()) {
        let place = crate::panels::first_selected(app).and_then(|n| n.place3d).unwrap_or_default();
        let fields = json!({"z": place.z, "face": place.face});
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Place in 3D", "params": fields}));
        return;
    }
    // Clip Controls…: the selected instance's controls, and adding one
    if id == "anim.clip.set" && p.as_object().is_none_or(|o| o.is_empty()) {
        crate::dialogs::clip_controls::open(app);
        return;
    }
    // Particles…: the main numbers of a new emitter
    if id == "anim.particles" && p.as_object().is_none_or(|o| o.is_empty()) {
        let fields =
            json!({"shape": "dot", "rate": 20.0, "speed": 120.0, "direction": 90.0, "spread": 30.0, "gravity": 0.0, "life": 2.0, "size": 8.0});
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Particles", "params": fields}));
        return;
    }
    // Wobble…: the kind and the speed
    if id == "anim.wobble" && p.as_object().is_none_or(|o| o.is_empty()) {
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Wobble", "params": {"kind": "roughen", "speed": 2.0}}));
        return;
    }
    // Clip Clock…: a dialog with the selected instance's start, rate and loop.
    if id == "anim.clip.clock" && p.as_object().is_none_or(|o| o.is_empty()) {
        let c = crate::panels::first_selected(app).and_then(|n| n.clip).unwrap_or_default();
        let fields = json!({"offset": c.offset, "rate": c.rate, "loop": c.looping.unwrap_or(false)});
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Clip Clock", "params": fields}));
        return;
    }
    // Area Type Options: a dialog with the selected area type's current values.
    if id == "text.areaOptions" && p.as_object().is_none_or(|o| o.is_empty()) {
        match app.session.execute(id, &json!({})) {
            Ok(fields) => {
                let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Area Type Options", "params": fields}));
            }
            Err(e) => app.status(e.to_string()),
        }
        return;
    }
    // Object → Graph → Type… / Data…: dialogs with the selected graph's current values.
    if matches!(id, "graph.setType" | "graph.setData") && p.as_object().is_none_or(|o| o.is_empty()) {
        match app.session.execute(id, &json!({})) {
            Ok(v) => {
                let (label, fields) = if id == "graph.setData" { ("Graph Data", json!({"csv": v["csv"]})) } else { ("Graph Type", v) };
                let _ = app.run("ui.paramDialog", json!({"command": id, "label": label, "params": fields}));
            }
            Err(e) => app.status(e.to_string()),
        }
        return;
    }
    // New View… / Edit Views…: name dialogs.
    if id == "view.saved.new" && p.as_object().is_none_or(|o| o.is_empty()) {
        let n = app.session.active().map_or(0, |d| d.doc.views.len()) + 1;
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "New View", "params": {"name": format!("View {n}")}}));
        return;
    }
    if id == "view.saved.edit" && p.as_object().is_none_or(|o| o.is_empty()) {
        let first = app.session.active().and_then(|d| d.doc.views.first().map(|v| v.name.clone()));
        match first {
            Some(name) => {
                let _ = app
                    .run("ui.paramDialog", json!({"command": id, "label": "Edit Views", "params": {"name": name, "newName": "", "delete": false}}));
            }
            None => app.status("No saved views (View → New View…)"),
        }
        return;
    }
    // Save Selection…: a name dialog, starting from the first free "Selection N".
    if id == "select.save" && p.as_object().is_none_or(|o| o.is_empty()) {
        let taken = app.session.execute("select.savedList", &json!({})).ok().unwrap_or_default();
        let taken: Vec<&str> = taken.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let name = (1..).map(|i| format!("Selection {i}")).find(|n| !taken.contains(&n.as_str())).unwrap_or_default();
        let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Save Selection", "params": {"name": name}}));
        return;
    }
    // Edit Selection…: the saved selections in a list, to rename or delete.
    if id == "select.editSaved" && p.as_object().is_none_or(|o| o.is_empty()) {
        if let Err(e) = crate::dialogs::edit_selection::open(app) {
            app.status(e);
        }
        return;
    }
    // Equation Settings: its dialog.
    if id == "equation.preamble" && p.as_object().is_none_or(|o| o.is_empty()) {
        if let Err(e) = crate::dialogs::equation_settings::open(app) {
            app.status(e);
        }
        return;
    }
    // Document Raster Effects Settings and File Info: their dialogs.
    if matches!(id, "document.rasterEffectsSettings" | "file.info") && p.as_object().is_none_or(|o| o.is_empty()) {
        let r = if id == "file.info" { crate::dialogs::file_info::open(app) } else { crate::dialogs::raster_effects::open(app) };
        if let Err(e) = r {
            app.status(e);
        }
        return;
    }
    // Rasterize…: its options, starting from the document's raster effects settings.
    if id == "object.rasterize" && p.as_object().is_none_or(|o| o.is_empty()) {
        match app.session.execute("document.rasterEffectsSettings", &json!({})) {
            Ok(v) => {
                let params = json!({"ppi": v["resolution"], "colorModel": v["colorModel"], "background": v["background"], "antiAlias": if v["antiAlias"] == true { "art" } else { "none" }, "clippingMask": v["clippingMask"], "addAround": v["addAround"]});
                let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Rasterize", "params": params}));
            }
            Err(e) => app.status(e.to_string()),
        }
        return;
    }
    // Text Wrap Options: a dialog with the selected wrap object's current values.
    if id == "object.textWrap.options" && p.as_object().is_none_or(|o| o.is_empty()) {
        match app.session.execute(id, &json!({})) {
            Ok(fields) => {
                let _ = app.run("ui.paramDialog", json!({"command": id, "label": "Text Wrap Options", "params": fields}));
            }
            Err(e) => app.status(e.to_string()),
        }
        return;
    }
    // Blend Options…: its dialog, on the selected blend's options.
    if id == "object.blend.options" && p.as_object().is_none_or(|o| o.is_empty()) {
        if let Err(e) = crate::dialogs::blend_options::open(app) {
            app.status(e);
        }
        return;
    }
    // Expand…: its dialog.
    if id == "object.expand" && p.as_object().is_none_or(|o| o.is_empty()) {
        if let Err(e) = crate::dialogs::expand::open(app) {
            app.status(e);
        }
        return;
    }
    if let Err(e) = app.run(id, p) {
        app.status(e);
    } else if matches!(id, "object.pattern.make" | "object.pattern.edit") {
        app.ui.open_panel = Some("patternOptions".into());
    }
}

/// `Cmd+Shift+]` → `⇧⌘]` on macOS, `Ctrl+Shift+]` elsewhere.
pub fn pretty_shortcut(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    if cfg!(target_os = "macos") {
        let mut mods = String::new();
        let parts: Vec<&str> = s.split('+').collect();
        let (key, ms): (&str, &[&str]) = if s.ends_with("++") {
            ("+", parts.get(..parts.len().saturating_sub(2)).unwrap_or_default())
        } else {
            parts.split_last().map_or(("", &[][..]), |(k, rest)| (*k, rest))
        };
        for m in ["Ctrl", "Alt", "Shift", "Cmd"] {
            if ms.contains(&m) {
                mods.push_str(match m {
                    "Ctrl" => "⌃",
                    "Alt" => "⌥",
                    "Shift" => "⇧",
                    _ => "⌘",
                });
            }
        }
        let key = if key == "Enter" { "↩" } else { key };
        format!("{mods}{key}")
    } else {
        s.replace("Cmd", "Ctrl")
    }
}

#[derive(Serialize)]
pub struct MenuEntry {
    pub path: Vec<String>,
    pub label: String,
    pub command: Option<String>,
    pub params: Value,
    pub enabled: bool,
    pub shortcut: String,
}

/// Flattened menu for `ui.menu.list`.
pub fn menu_entries(app: &SplinxApp) -> Vec<MenuEntry> {
    let mut out = vec![];
    for (title, items) in menu_tree() {
        flatten(app, vec![title.to_string()], &items, &mut out);
    }
    out
}

/// Flattened canvas context menu for `ui.contextMenu.list` (paths are its submenus).
pub fn context_entries(app: &SplinxApp) -> Vec<MenuEntry> {
    let mut out = vec![];
    flatten(app, vec![], &context_items(app), &mut out);
    out
}

fn flatten(app: &SplinxApp, path: Vec<String>, items: &[Item], out: &mut Vec<MenuEntry>) {
    for it in items {
        match it {
            Item::Cmd(_, id, _) if (hidden_when_disabled(id) && !enabled(app, id)) || swapped_out(app, id) => {}
            Item::Cmd(l, id, p) => out.push(MenuEntry {
                path: path.clone(),
                label: dynamic_label(app, id, l),
                command: Some(id.to_string()),
                params: p.clone(),
                enabled: enabled(app, id),
                shortcut: item_shortcut(id, p).or_else(|| shortcut_of(id)).unwrap_or("").to_string(),
            }),
            Item::Todo(l) => out.push(MenuEntry {
                path: path.clone(),
                label: l.to_string(),
                command: None,
                params: Value::Null,
                enabled: false,
                shortcut: String::new(),
            }),
            Item::Sub(l, ch) => {
                let mut p = path.clone();
                p.push(l.to_string());
                flatten(app, p, ch, out);
            }
            _ => {}
        }
    }
}

/// Type → Size presets.
const TYPE_SIZES: [(&str, u32); 14] = [
    ("6 pt", 6),
    ("8 pt", 8),
    ("9 pt", 9),
    ("10 pt", 10),
    ("11 pt", 11),
    ("12 pt", 12),
    ("14 pt", 14),
    ("18 pt", 18),
    ("24 pt", 24),
    ("30 pt", 30),
    ("36 pt", 36),
    ("48 pt", 48),
    ("60 pt", 60),
    ("72 pt", 72),
];

const INSERT_SPECIAL: &[(&str, &str)] = &[
    ("Bullet", "bullet"),
    ("Copyright Symbol", "copyright"),
    ("Ellipsis", "ellipsis"),
    ("Paragraph Symbol", "paragraph"),
    ("Registered Trademark Symbol", "registered"),
    ("Section Symbol", "section"),
    ("Trademark Symbol", "trademark"),
    ("Em Dash", "emDash"),
    ("En Dash", "enDash"),
    ("Discretionary Hyphen", "discretionaryHyphen"),
    ("Nonbreaking Hyphen", "nonBreakingHyphen"),
    ("Double Left Quotation Marks", "doubleLeftQuote"),
    ("Double Right Quotation Marks", "doubleRightQuote"),
    ("Single Left Quotation Mark", "singleLeftQuote"),
    ("Single Right Quotation Mark", "singleRightQuote"),
];
const INSERT_WHITESPACE: &[(&str, &str)] = &[
    ("Em Space", "emSpace"),
    ("En Space", "enSpace"),
    ("Hair Space", "hairSpace"),
    ("Sixth Space", "sixthSpace"),
    ("Thin Space", "thinSpace"),
    ("Nonbreaking Space", "nonBreakingSpace"),
    ("Figure Space", "figureSpace"),
    ("Punctuation Space", "punctuationSpace"),
    ("Third Space", "thirdSpace"),
    ("Quarter Space", "quarterSpace"),
];
const INSERT_BREAK: &[(&str, &str)] = &[("Forced Line Break", "forcedLineBreak"), ("Tab", "tab")];

fn insert_items(list: &[(&'static str, &'static str)]) -> Vec<Item> {
    list.iter().map(|(l, c)| cp(l, "type.insert", json!({ "char": c }))).collect()
}

/// Type → Font: one item per available family, the installed fonts included. Built again only when
/// the fonts change (the menu tree is built every frame); labels are interned once each, so
/// rebuilding doesn't allocate forever.
fn font_items() -> Vec<Item> {
    static NAMES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    static ITEMS: std::sync::Mutex<(u64, Vec<Item>)> = std::sync::Mutex::new((u64::MAX, Vec::new()));
    let db = splinx_text::FontDb::global();
    // Read first: fonts that load meanwhile make the next frame build the list again.
    let generation = db.generation();
    let fams = db.menu_family_list();
    let (Ok(mut names), Ok(mut items)) = (NAMES.lock(), ITEMS.lock()) else { return vec![] };
    if items.0 != generation {
        let list = fams
            .iter()
            .map(|f| {
                let label: &'static str = match names.get(f.as_str()) {
                    Some(n) => n,
                    None => {
                        let n: &'static str = Box::leak(f.clone().into_boxed_str());
                        names.insert(n);
                        n
                    }
                };
                cp(label, "text.setStyle", json!({ "font": label }))
            })
            .collect();
        *items = (generation, list);
    }
    items.1.clone()
}

/// Effect › SVG Filters › Import SVG Filter… from the menu: an SVG file picked, its filters added.
fn import_svg_filters(app: &mut SplinxApp) -> Result<Value, String> {
    let path = io::pick_open(app, &crate::FilePick { filters: vec![("SVG", &["svg"])], ..Default::default() })?;
    let r = app.run("svgFilter.import", json!({ "path": path }))?;
    let n = r["added"].as_array().map_or(0, Vec::len);
    app.status(format!("Imported {n} SVG filter(s)"));
    Ok(r)
}

/// The Effect menu, built from the effects catalogue (vector effects), plus raster effects.
fn effect_menu() -> Vec<Item> {
    let cat = splinx_effects::effect_catalog();
    let mut out = vec![
        c("Apply Last Effect", "effect.applyLast"),
        c("Last Effect…", "effect.last"),
        Sep,
        c("Document Raster Effects Settings…", "document.rasterEffectsSettings"),
        Sep,
        Item::Header("Vector Effects"),
    ];
    // Submenus (and Crop Marks, an item of its own) in the reference app's order.
    let order = [
        "3D and Materials",
        "Color Adjustments",
        "Convert to Shape",
        "Crop Marks",
        "Distort & Transform",
        "Mathematics",
        "Motion",
        "Path",
        "Pathfinder",
        "Stylize",
        "SVG Filters",
        "Warp",
        "Blur",
    ];
    let top_level = |e: &splinx_effects::EffectInfo| e.menu == ["Effect"] && order.contains(&e.label);
    for sub_name in order {
        if let Some(e) = cat.iter().find(|e| top_level(e) && e.label == sub_name) {
            out.push(Item::Cmd(e.label, "effect.apply", json!({ "effect": e.id })));
            continue;
        }
        let items: Vec<Item> = cat
            .iter()
            .filter(|e| e.menu.last().copied() == Some(sub_name))
            .map(|e| match e.defaults.as_object().is_some_and(|o| o.is_empty()) {
                // No options (Effect → Pathfinder): apply directly, like Illustrator.
                true => Item::Cmd(e.label, "effect.apply", json!({ "effect": e.id })),
                false => Item::Cmd(e.label, "effect.dialog", json!({ "effect": e.id })),
            })
            .collect();
        if sub_name == "Blur" {
            // Live-effect plug-ins close the vector effects.
            out.extend(crate::dialogs::plugin::effect_menu());
            if !items.is_empty() {
                out.push(Sep);
                out.push(Item::Header("Raster Effects"));
                out.push(sub(sub_name, items));
            }
            continue;
        }
        if sub_name == "SVG Filters" {
            // Apply SVG Filter… (the dialog), Import SVG Filter…, then each default filter, applied as it is.
            let mut list = items;
            list.push(c("Import SVG Filter…", "svgFilter.import"));
            list.push(Sep);
            list.extend(splinx_effects::svg_filter::DEFAULT_FILTERS.iter().map(|f| cp(f.name, "svgFilter.apply", json!({ "name": f.name }))));
            out.push(sub(sub_name, list));
            continue;
        }
        if items.is_empty() {
            continue;
        }
        if sub_name == "3D and Materials" {
            // the kinds (and models, splats, scenes), then the panel opened at the material
            let mut list = items;
            list.push(Sep);
            list.push(c("Materials…", "threeD.materials"));
            out.push(sub(sub_name, list));
        } else {
            out.push(sub(sub_name, items));
        }
    }
    // Anything not placed above (future effects) still shows up.
    for e in cat.iter().filter(|e| !top_level(e) && !e.menu.last().is_some_and(|m| order.contains(m))) {
        out.push(Item::Cmd(e.label, "effect.dialog", json!({ "effect": e.id })));
    }
    out
}

/// The shortcut a menu item shows: its command's (items without params), or a panel's for the
/// Window menu's `window.panel {panel}` items.
pub fn item_shortcut(id: &str, p: &Value) -> Option<&'static str> {
    match (id, p.get("panel").and_then(Value::as_str)) {
        ("window.panel", Some(panel)) => crate::shortcut_editor::panel_shortcut(panel),
        _ if p.is_null() => shortcut_of(id),
        _ => None,
    }
}

/// Labels only the canvas context menu ([`context_items`]) shows, so the catalog tests can insist
/// every one of them is translated (a test checks the list against the menu).
pub const CONTEXT_LABELS: &[&str] = &[
    "Isolate Selected Group",
    "Exit Isolation Mode",
    "Make Clipping Mask",
    "Release Clipping Mask",
    "Make Compound Path",
    "Release Compound Path",
    "Select All",
];

/// The labels [`dynamic_label`] can show in place of an item's own (Show/Hide pairs and the like),
/// so the catalog tests can insist every one of them is translated.
pub const DYNAMIC_LABELS: &[&str] = &[
    "Preview",
    "Outline",
    "Hide Edges",
    "Show Edges",
    "Hide Corner Widget",
    "Show Corner Widget",
    "Hide Text Threads",
    "Show Text Threads",
    "Hide Hidden Characters",
    "Show Hidden Characters",
    "Hide Gradient Annotator",
    "Show Gradient Annotator",
    "Hide Artboards",
    "Show Artboards",
    "Hide Rulers",
    "Show Rulers",
    "Hide Bounding Box",
    "Show Bounding Box",
    "Hide Transparency Grid",
    "Show Transparency Grid",
    "Hide Guides",
    "Show Guides",
    "Hide Grid",
    "Show Grid",
    "Unlock Guides",
    "Lock Guides",
    "Show Slices",
    "Hide Slices",
    "Hide Print Tiling",
    "Show Print Tiling",
    "Edit Envelope",
    "Edit Contents",
    "Undo",
    "Redo",
    "Unlock Grid",
    "Lock Grid",
];

/// Every English string the menus, the command palette, the panel registry, the toolbar and the
/// Preferences dialog can show: what a complete language catalog has to cover. Names that are user
/// data (fonts, recent files, saved views, libraries) and the point sizes are left out.
pub fn menu_strings() -> std::collections::BTreeSet<String> {
    use std::collections::BTreeSet;
    fn user_data(id: &str) -> bool {
        hidden_when_disabled(id) || id.starts_with("type.recentFont")
    }
    fn walk(items: &[Item], under: &str, out: &mut BTreeSet<String>) {
        for it in items {
            match it {
                Item::Cmd(l, id, _) => {
                    let size = l.strip_suffix(" pt").is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
                    if !user_data(id) && !size && *l != "—" {
                        out.insert(l.to_string());
                    }
                }
                Item::Todo(l) | Item::Header(l) => {
                    out.insert(l.to_string());
                }
                Item::Sub(l, children) => {
                    out.insert(l.to_string());
                    // Type › Font lists the installed families: names, not UI text.
                    if !(under == "Type" && *l == "Font") {
                        walk(children, l, out);
                    }
                }
                Item::Sep => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    for (title, items) in menu_tree() {
        out.insert(title.to_string());
        walk(&items, title, &mut out);
    }
    out.extend(DYNAMIC_LABELS.iter().map(|s| s.to_string()));
    out.extend(CONTEXT_LABELS.iter().map(|s| s.to_string()));
    out.extend(UI_COMMANDS.iter().map(|c| c.1.to_string()));
    for c in splinx_engine::cmd::command_specs() {
        out.insert(c.label.to_string());
        out.extend(c.menu.iter().map(|m| m.to_string()));
    }
    out.extend(ICON_PANELS.iter().map(|p| p.1.to_string()));
    out.extend(["Properties", "Layers", "Libraries", "Script"].map(str::to_string));
    out.extend(splinx_tools::catalog::all_tools().map(|t| t.label.to_string()));
    out.extend(crate::toolbar::BASIC.iter().map(|c| c.0.to_string()));
    out.extend(splinx_color::BlendMode::ALL.iter().map(|m| m.label().to_string()));
    out.extend(splinx_effects::effect_catalog().iter().map(|e| e.label.to_string()));
    out.extend(splinx_engine::cmd::prefscmds::PREF_CATEGORIES.iter().map(|c| c.to_string()));
    for sp in splinx_engine::cmd::prefscmds::PREF_SPECS {
        out.insert(sp.label.to_string());
        if !sp.section.is_empty() {
            out.insert(sp.section.to_string());
        }
        if let splinx_engine::cmd::prefscmds::PrefKind::Choice(opts) = sp.kind {
            out.extend(opts.iter().map(|o| o.1.to_string()));
        }
    }
    out.extend(crate::prefs_dialog::UI_FIELDS.iter().map(|f| f.2.to_string()));
    out.extend(crate::dialogs::button_labels().into_iter().map(str::to_string));
    out.extend(crate::chrome::hint_strings().into_iter().map(str::to_string));
    out.remove("");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One headless frame of the in-window menu bar; returns its titles (left to right) as
    /// (rect, id of the title's popup).
    fn bar_frame(app: &mut SplinxApp, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<(egui::Rect, egui::Id)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 700.0));
        let mut layer = None;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            layer = Some(ui.layer_id());
            menu_bar(app, ui);
        });
        out.textures_delta.clear();
        let layer = layer.unwrap();
        let mut titles: Vec<(egui::Rect, egui::Id)> = ctx.viewport(|vp| {
            vp.prev_pass
                .widgets
                .get_layer(layer)
                .filter(|w| w.sense.senses_click() && w.rect.top() < 30.0)
                // `egui::Popup::default_response_id` of the title's response.
                .map(|w| (w.rect, w.id.with("popup")))
                .collect()
        });
        titles.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
        titles
    }

    fn open_titles(ctx: &egui::Context, titles: &[(egui::Rect, egui::Id)]) -> Vec<usize> {
        (0..titles.len()).filter(|&i| egui::Popup::is_id_open(ctx, titles[i].1)).collect()
    }

    #[test]
    fn hovering_another_title_switches_the_open_menu() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, Default::default());
        bar_frame(&mut app, &ctx, vec![]);
        let titles = bar_frame(&mut app, &ctx, vec![]);
        assert_eq!(titles.len(), menu_tree().len());
        // 0 is the app menu, then File, Edit, Object.
        let (file, edit, object) = (titles[1].0.center(), titles[2].0.center(), titles[3].0.center());
        let frames = |app: &mut SplinxApp, events: Vec<egui::Event>| {
            let mut t = bar_frame(app, &ctx, events);
            for _ in 0..2 {
                t = bar_frame(app, &ctx, vec![]);
            }
            t
        };
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };

        // Nothing open: hovering a title opens nothing.
        let t = frames(&mut app, vec![egui::Event::PointerMoved(edit)]);
        assert!(open_titles(&ctx, &t).is_empty());

        // Click File, then move onto Edit and on to Object: each opens in turn, alone.
        frames(&mut app, vec![egui::Event::PointerMoved(file)]);
        frames(&mut app, vec![button(file, true)]);
        let t = frames(&mut app, vec![button(file, false)]);
        assert_eq!(open_titles(&ctx, &t), vec![1], "a click opens File");
        let t = frames(&mut app, vec![egui::Event::PointerMoved(edit)]);
        assert_eq!(open_titles(&ctx, &t), vec![2], "hovering Edit opens it and closes File");
        let t = frames(&mut app, vec![egui::Event::PointerMoved(object)]);
        assert_eq!(open_titles(&ctx, &t), vec![3], "hovering Object opens it and closes Edit");

        // A pointer resting on a title doesn't switch: File opened another way (the keyboard)
        // stays open while the pointer stays still over Object.
        egui::Popup::open_id(&ctx, t[1].1);
        let t = frames(&mut app, vec![]);
        assert_eq!(open_titles(&ctx, &t), vec![1], "a still pointer leaves the open menu alone");
    }

    #[test]
    fn a_popup_covering_a_title_does_not_switch_menus() {
        let ctx = egui::Context::default();
        let p = egui::pos2(90.0, 12.0);
        let mut reaches = (true, false);
        // The popup becomes hit-testable once egui has laid it out: draw a few frames.
        for _ in 0..3 {
            let raw =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx().clone();
                let covered = ui.interact(egui::Rect::from_center_size(p, egui::vec2(80.0, 24.0)), egui::Id::new("covered"), egui::Sense::click());
                let q = p + egui::vec2(0.0, 100.0);
                let free = ui.interact(egui::Rect::from_center_size(q, egui::vec2(80.0, 24.0)), egui::Id::new("free"), egui::Sense::click());
                egui::Area::new(egui::Id::new("popup")).order(egui::Order::Foreground).fixed_pos(p - egui::vec2(10.0, 10.0)).show(&ctx, |ui| {
                    ui.allocate_space(egui::vec2(20.0, 20.0));
                });
                reaches = (pointer_reaches_title(&ctx, &covered, p), pointer_reaches_title(&ctx, &free, q));
            });
            out.textures_delta.clear();
        }
        assert_eq!(reaches, (false, true));
    }

    #[test]
    fn names_in_menus_are_not_interface_labels() {
        for (id, label) in [
            ("file.openRecent1", "Layers.svg"),
            ("view.goto2", "Layers"),
            ("type.recentFont1", "Regular"),
            ("text.setStyle", "Black"),
            ("window.workspace", "Layers"),
            ("plugin.dialog", "Group"),
            ("window.userSwatchLibrary3", "Default"),
        ] {
            assert!(shows_a_name(id, label), "{id} {label}");
        }
        for (id, label) in [("object.group", "Group"), ("window.workspace", "Classic"), ("effect.apply", "Drop Shadow")] {
            assert!(!shows_a_name(id, label), "{id} {label}");
        }
    }

    #[test]
    fn last_effect_dialog_and_view_toggles() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        assert!(!enabled(&app, "effect.last"));
        app.last_effect = Some(("distort.roughen".into(), json!({"size": 9})));
        assert!(enabled(&app, "effect.last"));
        assert_eq!(dynamic_label(&app, "effect.last", "Last Effect…"), "Last Effect: Roughen…");
        app.run("effect.last", json!({})).unwrap();
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!((d.kind.as_str(), d.str("__effect"), d.f64("size", 0.0)), ("effect", "distort.roughen".to_string(), 9.0));
        for (id, on, off) in [
            ("view.textThreads", "Hide Text Threads", "Show Text Threads"),
            ("view.gradientAnnotator", "Hide Gradient Annotator", "Show Gradient Annotator"),
            ("type.hiddenCharacters", "Show Hidden Characters", "Hide Hidden Characters"),
        ] {
            assert_eq!(dynamic_label(&app, id, ""), on);
            app.run(id, json!({})).unwrap();
            assert_eq!(dynamic_label(&app, id, ""), off);
        }
    }

    #[test]
    fn panel_ids_are_case_insensitive_and_labels_work() {
        assert_eq!(normalize_panel("layers"), Some("layers"));
        assert_eq!(normalize_panel("Layers"), Some("layers"));
        assert_eq!(normalize_panel("LAYERS"), Some("layers"));
        assert_eq!(normalize_panel("Swatches"), Some("swatches"));
        assert_eq!(normalize_panel("swatches"), Some("swatches"));
        assert_eq!(normalize_panel("Color Guide"), Some("colorGuide"));
        assert_eq!(normalize_panel("colorguide"), Some("colorGuide"));
        assert_eq!(normalize_panel("  Stroke  "), Some("stroke"));
        assert_eq!(normalize_panel("nope"), None);

        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("window.panel", json!({"panel": "Layers"})).unwrap();
        assert_eq!(app.ui.dock_tab, crate::state::DockTab::Layers);
        app.run("window.panel", json!({"panel": "Swatches"})).unwrap();
        assert_eq!(app.ui.open_panel.as_deref(), Some("swatches"));
        assert!(checked(&app, "window.panel", &json!({"panel": "Swatches"})).unwrap());
        assert!(app.run("window.panel", json!({"panel": "nope"})).is_err());
        // A collapsed dock pops the panel out of its icon, by canonical id.
        app.ui.dock_collapsed = true;
        app.run("window.panel", json!({"panel": "Layers"})).unwrap();
        assert_eq!(app.ui.open_panel.as_deref(), Some("layers"));
        assert!(checked(&app, "window.panel", &json!({"panel": "Layers"})).unwrap());
        app.ui.dock_collapsed = false;
    }

    #[test]
    fn saved_views_store_and_restore_the_view() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        {
            let v = app.view_mut().unwrap();
            v.zoom = 3.0;
            v.center = splinx_geom::Point::new(120.0, 80.0);
        }
        app.run("view.saved.new", json!({"name": "Detail"})).unwrap();
        assert!(enabled(&app, "view.goto1") && !enabled(&app, "view.goto2"));
        assert_eq!(dynamic_label(&app, "view.goto1", ""), "Detail");
        app.view_mut().unwrap().zoom = 0.5;
        app.run("view.goto1", json!({})).unwrap();
        let v = app.view().unwrap();
        assert_eq!((v.zoom, v.center.x, v.center.y), (3.0, 120.0, 80.0));
        // Unused slots stay out of the menu listing agents see.
        assert!(!menu_entries(&app).iter().any(|e| e.command.as_deref() == Some("view.goto2")));
    }

    fn app_with_a_rectangle() -> SplinxApp {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
        app
    }

    #[test]
    fn save_selection_asks_for_a_name() {
        let mut app = app_with_a_rectangle();
        invoke(&mut app, "select.save", json!({}));
        let d = app.ui.dialog.clone().expect("Save Selection dialog");
        assert_eq!(
            (d.kind.as_str(), d.str("__command"), d.str("__label"), d.str("name")),
            ("command", "select.save".into(), "Save Selection".into(), "Selection 1".into())
        );
        // OK saves under the name typed.
        let mut d = d;
        d.fields.insert("name".into(), json!("Logo"));
        app.ui.dialog = Some(d);
        crate::dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.run("select.savedList", json!({})).unwrap(), json!(["Logo"]));
        // The next one starts from the first free name.
        invoke(&mut app, "select.save", json!({}));
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.str("name")), Some("Selection 1".into()));
    }

    #[test]
    fn saved_selections_are_listed_at_the_bottom_of_the_select_menu() {
        let mut app = app_with_a_rectangle();
        app.run("shape.ellipse", json!({"x": 40, "y": 0, "width": 10, "height": 10})).unwrap();
        // Nothing saved: no slot is listed or enabled.
        assert!(!enabled(&app, "select.recall1"));
        assert!(!menu_entries(&app).iter().any(|e| e.command.as_deref() == Some("select.recall1")));
        app.run("select.save", json!({"name": "Ellipse"})).unwrap();
        app.run("select.none", json!({})).unwrap();
        app.run("select.all", json!({})).unwrap();
        app.run("select.save", json!({"name": "Everything"})).unwrap();
        assert!(enabled(&app, "select.recall1") && enabled(&app, "select.recall2") && !enabled(&app, "select.recall3"));
        assert_eq!(dynamic_label(&app, "select.recall2", "Saved Selection"), "Everything");
        // A name is shown as it is, not translated.
        assert_eq!(display_label(&app, "select.recall2", "Saved Selection"), "Everything");
        assert!(menu_entries(&app).iter().any(|e| e.command.as_deref() == Some("select.recall2")));
        assert!(!menu_entries(&app).iter().any(|e| e.command.as_deref() == Some("select.recall3")));
        // Choosing one selects its objects again.
        app.run("select.none", json!({})).unwrap();
        let r = app.run("select.recall2", json!({})).unwrap();
        assert!(r["count"].as_u64().unwrap() >= 1);
        assert_eq!(app.session.active().unwrap().selection.len(), 2);
        // The native menu is rebuilt when the number of slots changes.
        let listed = listed_slots(&app);
        app.run("select.editSaved", json!({"name": "Ellipse", "delete": true})).unwrap();
        assert_eq!(listed_slots(&app), listed - 1);
        assert!(!enabled(&app, "select.recall2"));
    }

    #[test]
    fn edit_selection_opens_its_dialog_on_the_saved_selections() {
        let mut app = app_with_a_rectangle();
        // Nothing saved yet: the item is off, and invoking it (palette, shortcut) only says so.
        assert!(!enabled(&app, "select.editSaved"));
        invoke(&mut app, "select.editSaved", json!({}));
        assert!(app.ui.dialog.is_none());
        assert!(app.ui.status.contains("No saved selections"), "{}", app.ui.status);
        app.run("select.save", json!({"name": "Logo"})).unwrap();
        assert!(enabled(&app, "select.editSaved"));
        invoke(&mut app, "select.editSaved", json!({}));
        let d = app.ui.dialog.clone().expect("Edit Selection dialog");
        assert_eq!((d.kind.as_str(), d.str("orig0"), d.str("name0")), (crate::dialogs::edit_selection::KIND, "Logo".into(), "Logo".into()));
    }

    #[test]
    fn recent_fonts_and_corner_widget_toggle() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let fams = splinx_text::FontDb::global().families();
        let (a, b) = (fams[0].clone(), fams[fams.len() - 1].clone());
        app.run("text.create", json!({"x": 10, "y": 10, "text": "Hi"})).unwrap();
        app.run("text.setStyle", json!({"font": a})).unwrap();
        app.run("text.setStyle", json!({"font": b})).unwrap();
        assert_eq!(app.ui.recent_fonts, vec![b.clone(), a.clone()]);
        assert_eq!(dynamic_label(&app, "type.recentFont2", "Recent Font"), a);
        assert!(enabled(&app, "type.recentFont2") && !enabled(&app, "type.recentFont3"));
        app.run("type.recentFont2", json!({})).unwrap();
        assert_eq!(app.ui.recent_fonts[0], a);
        assert_eq!(dynamic_label(&app, "view.cornerWidget", ""), "Hide Corner Widget");
        app.run("view.cornerWidget", json!({})).unwrap();
        assert_eq!(dynamic_label(&app, "view.cornerWidget", ""), "Show Corner Widget");
    }

    #[test]
    fn recent_files_track_opens_and_saves() {
        let dir = splinx_testkit::temp_dir("recent");
        let mut app = SplinxApp::new(
            splinx_engine::Session::new(),
            crate::Services {
                read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))),
                write: Some(Box::new(|p: &str, b: &[u8]| std::fs::write(p, b).map_err(|e| e.to_string()))),
                ..Default::default()
            },
        );
        app.run("file.new", json!({"width": 100, "height": 100})).unwrap();
        let (a, b) = (dir.join("a.splinx"), dir.join("b.splinx"));
        for p in [&a, &b, &a] {
            app.run("file.saveAs", json!({"path": p.to_string_lossy()})).unwrap();
        }
        assert_eq!(app.ui.recent_files, [a.to_string_lossy(), b.to_string_lossy()]);
        assert_eq!(dynamic_label(&app, "file.openRecent2", ""), "b.splinx");
        assert!(enabled(&app, "file.openRecent2") && !enabled(&app, "file.openRecent3"));
        app.run("file.openRecent2", json!({})).unwrap();
        assert_eq!(app.session.documents().len(), 2);
        assert_eq!(app.ui.recent_files[0], b.to_string_lossy(), "reopening moves it to the top");
        app.run("file.clearRecent", json!({})).unwrap();
        assert!(app.ui.recent_files.is_empty() && app.run("file.openRecent1", json!({})).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_bound_menu_command_exists() {
        fn walk(items: &[Item], bad: &mut Vec<String>) {
            for it in items {
                match it {
                    Item::Cmd(_, id, _)
                        if splinx_engine::find_command(id).is_none()
                            && !UI_COMMANDS.iter().any(|c| c.0 == *id)
                            && !id.starts_with("object.path.")
                            && *id != "type.createOutlines" =>
                    {
                        bad.push(id.to_string());
                    }
                    Item::Sub(_, ch) => walk(ch, bad),
                    _ => {}
                }
            }
        }
        let mut bad = vec![];
        for (_, items) in menu_tree() {
            walk(&items, &mut bad);
        }
        assert!(bad.is_empty(), "menu items bound to unknown commands: {bad:?}");
    }

    #[test]
    fn shortcut_pretty() {
        if cfg!(target_os = "macos") {
            assert_eq!(pretty_shortcut("Cmd+Shift+]"), "⇧⌘]");
            assert_eq!(pretty_shortcut("Cmd+Alt+2"), "⌥⌘2");
        }
        assert_eq!(pretty_shortcut(""), "");
    }

    #[test]
    fn expand_appearance_is_an_object_menu_item_only() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let paths: Vec<Vec<String>> =
            menu_entries(&app).into_iter().filter(|e| e.command.as_deref() == Some("effect.expandAppearance")).map(|e| e.path).collect();
        assert_eq!(paths, [vec!["Object".to_string()]]);
    }

    #[test]
    fn menus_are_as_wide_as_their_items() {
        // Items size the popup to the widest label and shortcut instead of the widest a menu may be.
        let app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
        let tree = menu_tree();
        let (_, file) = tree.iter().find(|(t, _)| *t == "File").unwrap();
        let id = egui::Id::new("test-menu");
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::Area::new(id).show(ui.ctx(), |ui| {
                    egui::containers::menu::menu_style(ui.style_mut());
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| menu_body(&app, ui, file, &mut None));
                });
            });
            out.textures_delta.clear();
        }
        let w = ctx.memory(|m| m.area_rect(id)).unwrap().width();
        assert!((230.0..340.0).contains(&w), "File menu is {w} pt wide");
    }

    #[test]
    fn long_menus_scroll_inside_a_short_window() {
        // The Object menu is taller than a 600 pt window: it stops above the bottom edge and
        // scrolls instead of running off screen.
        let app = SplinxApp::new(splinx_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let tree = menu_tree();
        let (_, window) = tree.iter().find(|(t, _)| *t == "Object").unwrap();
        let id = egui::Id::new("test-long-menu");
        let rect = |height: f32| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, height));
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    egui::Area::new(id).fixed_pos(egui::pos2(300.0, 30.0)).show(ui.ctx(), |ui| {
                        egui::containers::menu::menu_style(ui.style_mut());
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| menu_body(&app, ui, window, &mut None));
                    });
                });
                out.textures_delta.clear();
            }
            ctx.memory(|m| m.area_rect(id)).unwrap()
        };
        let short = rect(600.0);
        assert!(short.bottom() <= 600.0, "Object menu ends at {} in a 600 pt window", short.bottom());
        // With room to spare it shows whole, taller than the short window allowed.
        let tall = rect(3000.0);
        assert!(tall.height() > short.height() + 100.0, "{} vs {}", tall.height(), short.height());
        assert!(tall.bottom() < 3000.0);
    }

    #[test]
    fn zoom_to_selection_zooms_around_the_selection() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 800, "height": 600})).unwrap();
        app.run("shape.rectangle", json!({"x": 600, "y": 400, "width": 100, "height": 100})).unwrap();
        let centre = |app: &SplinxApp| app.view().unwrap().center;
        let before = centre(&app);
        app.run("prefs.set", json!({"key": "zoomToSelection", "value": false})).unwrap();
        app.run("view.zoomIn", json!({})).unwrap();
        assert_eq!(centre(&app), before, "off: around the view's centre");
        app.run("prefs.set", json!({"key": "zoomToSelection", "value": true})).unwrap();
        app.run("view.zoomIn", json!({})).unwrap();
        assert_eq!(centre(&app), splinx_geom::Point::new(650.0, 450.0), "on: around the selection");
    }

    #[test]
    fn number_of_recent_fonts_is_how_many_the_menu_lists() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        app.ui.recent_fonts = (1..=15).map(|i| format!("Font {i}")).collect();
        // The default: 10.
        assert_eq!(recent_fonts(&app).len(), 10);
        assert!(enabled(&app, "type.recentFont10") && !enabled(&app, "type.recentFont11") && hidden_slot(&app, "type.recentFont11"));
        app.run("prefs.set", json!({"key": "recentFontsCount", "value": 15})).unwrap();
        assert!(enabled(&app, "type.recentFont15"));
        assert_eq!(dynamic_label(&app, "type.recentFont15", "Recent Font"), "Font 15");
        app.run("prefs.set", json!({"key": "recentFontsCount", "value": 3})).unwrap();
        assert!(!enabled(&app, "type.recentFont4"));
        assert!(app.run("type.recentFont4", json!({})).is_err());
    }

    #[test]
    fn the_type_size_shortcuts_change_size_by_the_increment() {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        app.run("text.create", json!({"x": 10, "y": 50, "text": "Size", "size": 12})).unwrap();
        assert_eq!(crate::shortcut_editor::command_for_key("Cmd+Shift+."), Some("type.increaseSize"));
        app.run("prefs.set", json!({"key": "typeSizeIncrement", "value": 3})).unwrap();
        app.run("type.increaseSize", json!({})).unwrap();
        let size = |app: &SplinxApp| match &app.session.active().unwrap().doc.layers[0].children().unwrap()[0].kind {
            splinx_doc::NodeKind::Text(t) => t.first_style().size,
            _ => 0.0,
        };
        assert_eq!(size(&app), 15.0);
        app.run("type.decreaseSize", json!({})).unwrap();
        assert_eq!(size(&app), 12.0);
    }
}
