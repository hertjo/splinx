# Preferences waiting for a feature

Some preferences in Splinx's registry (`crates/engine/src/cmd/prefscmds.rs`) control a feature
that isn't built yet. They are **hidden**: listed in `HIDDEN_PREFS` with the feature they need,
left out of Edit › Preferences, `prefs.list`, `prefs.get` without a key and the generated
Preferences reference. Their stored key and default stay, so saved preferences and scripts that
set them by key keep working.

When a feature below lands:

1. Remove its rows from `HIDDEN_PREFS` (and the `// Hidden until …` comments on their
   `PREF_SPECS` rows).
2. Wire each preference into the feature, as described under "Wiring", with a test that changing
   the preference changes the behaviour.
3. Add the preference's sentence to `MEANINGS` in `docs-site/scripts/reference_more.py`, then
   regenerate the reference (`python3 docs-site/scripts/reference_more.py`).

Sizes are rough: **S** about a day, **M** a few days, **L** a week or more.

## East Asian and Indic type

| Page › label | Key | Meant to control |
|---|---|---|
| Type › Show East Asian Options | `showEastAsianOptions` | Shows the East Asian options in the Character, Paragraph and OpenType panels. |
| Type › Show Indic Options | `showIndicOptions` | Shows the Indic options (the Indic composers, matra handling) in the type panels. |
| Units › East Asian Type | `unitsAsianType` | The unit of East Asian type sizes (Q and H as well as points). |

- **Feature first:** the East Asian set of type controls (tsume, aki, mojikumi, kinsoku sets,
  warichu, Japanese composer) and the Indic composer options in the type panels and in
  `text.setRangeStyle`. For units: Q and H (0.25 mm) as `Unit`s, plus a "measure" for East Asian
  type lengths.
- **Size:** L for the East Asian controls, M for the Indic options, S for the units once the
  controls exist.
- **Wiring:** the Character and Paragraph panels show their East Asian and Indic sections only when
  the preference is on. `Measure::AsianType` reads `unitsAsianType` in `units.rs`, and the panels'
  East Asian size fields use it.

## Localised font names

| Page › label | Key | Meant to control |
|---|---|---|
| Type › Show Font Names in English | `fontNamesInEnglish` | Off: font menus show a family's name in its own script (游明朝 rather than Yu Mincho). |

- **Feature first:** the font database (`crates/text/src/fontdb.rs`) keeps every localised family
  name it reads, but only for lookup. It needs a display name per family and language, exposed to
  `font_menu.rs`.
- **Size:** S–M.
- **Wiring:** `font_menu.rs` labels each family with its native name when the preference is off.
  Fonts are still applied by their English family name.

## Auto-size area type

| Page › label | Key | Meant to control |
|---|---|---|
| Type › Auto Size New Area Type | `autoSizeAreaType` | New area type frames grow and shrink in height with their text. |

- **Feature first:** an auto-size flag on area type (`TextKind::Area`), kept by `text.areaOptions`.
  Layout must refit the frame height after every edit.
- **Size:** M.
- **Wiring:** the Type tool's area type, and `text.createInPath {mode: area}`, start with the flag
  set when the preference is on.

## Glyph checks while typing

| Page › label | Key | Meant to control |
|---|---|---|
| Type › Enable Missing Glyph Protection | `missingGlyphProtection` | A character the font lacks isn't typed in that font: it keeps a font that has it. |
| Type › Highlight Alternate Glyphs | `highlightAlternateGlyphs` | Characters with OpenType alternates are marked on the canvas. |

- **Feature first:** coverage queries per font at typing time (`splinx_text`), and a list of
  OpenType alternates (`salt`, `swsh`, `ss01`…) per glyph with a canvas overlay to mark them.
- **Size:** M each.
- **Wiring:** the Type tool's insert path checks coverage when `missingGlyphProtection` is on. The
  canvas draws the alternates overlay when `highlightAlternateGlyphs` is on, like
  `highlight_substitutions`.

## Hyphenation dictionaries

| Page › label | Key | Meant to control |
|---|---|---|
| Hyphenation › Default Language | `hyphenationLanguage` | The language whose rules hyphenate text that has no language of its own. |

- **Feature first:** hyphenation by language. Today `crates/text/src/hyphen.rs` is one English
  heuristic. It needs pattern-based hyphenation (Liang patterns under a permissive licence) for
  each listed language, and a language attribute on text runs.
- **Size:** M (the engine) plus S per language.
- **Wiring:** layout picks the patterns of a run's language, else `hyphenationLanguage`.

## XML IDs for objects

| Page › label | Key | Meant to control |
|---|---|---|
| Units › Identify Objects By | `identifyObjectsBy` | Whether objects are named by their object name or by an XML ID in the Variables panel and data-driven exports. |

- **Feature first:** an XML ID on each node (unique, valid XML names), and the Variables panel /
  data-driven graphics that name objects with it.
- **Size:** L (the Variables feature).
- **Wiring:** the Variables panel and its exports name objects by `xmlId` or by name, as the
  preference says. SVG export's object IDs could follow it too.

## Smart Guides: construction and spacing guides

| Page › label | Key | Meant to control |
|---|---|---|
| Smart Guides › Construction Guides | `constructionGuides` | While drawing, guides run from nearby anchors at fixed angles, and the pointer snaps onto them. |
| Smart Guides › Angles | `constructionAngles` | The angles those guides are drawn at (90° & 45°, 30°, …). |
| Smart Guides › Spacing Guides | `spacingGuides` | While moving, guides show where an object would sit equally spaced between others, and snap it there. |

- **Feature first:** in `crates/tools/src/guides.rs`, angle targets: lines through recent or
  nearby anchors at the chosen angles, which `snap_draw` projects onto. And gap targets: the
  spacing between neighbouring objects along each axis, matched while `snap_rect` moves a
  selection.
- **Size:** M each.
- **Wiring:** both read their preference through `ToolPrefs` (as `alignment_guides` does) and draw
  in the Smart Guide colour.

## Scratch disks

| Page › label | Key | Meant to control |
|---|---|---|
| Performance & Storage › Scratch Disks › Primary | `scratchPrimary` | The first disk temporary data is written to. |
| Performance & Storage › Scratch Disks › Secondary | `scratchSecondary` | The disk used when the first is full. |

- **Feature first:** one temporary-data location for the whole app. Today the Script panel's run
  folders, export frames and recovery data each pick their own folder (`temp_sweep.rs` lists
  them). They need a single `Session::scratch_dir()`, with a fallback when the disk is full.
- **Size:** M.
- **Wiring:** `scratch_dir()` reads both preferences, and the temp sweep at launch covers both
  locations.

## Multiple document windows

| Page › label | Key | Meant to control |
|---|---|---|
| User Interface › Open Documents As Tabs | `openDocumentsAsTabs` | Off: each document opens in a window of its own. |

- **Feature first:** documents in separate OS windows (egui viewports per document, with input
  routing and per-window canvases). This must work on macOS, Windows and Linux, and keep tabs on
  the web.
- **Size:** L.
- **Wiring:** `file.new` and `file.open` open a tab or a new viewport, as the preference says.

## Animated zoom

| Page › label | Key | Meant to control |
|---|---|---|
| Performance › Animated Zoom | `animatedZoom` | Zoom In, Zoom Out and the Zoom tool glide to the new zoom, rather than jumping to it. |

- **Feature first:** a view animation in the canvas: a target zoom and centre, eased over a few
  frames, that the zoom commands set.
- **Size:** S–M.
- **Wiring:** with the preference on, `view.zoomIn`, `view.zoomOut`, `view.setZoom` and the Zoom
  tool set the target instead of the view.

## Linked EPS

| Page › label | Key | Meant to control |
|---|---|---|
| File Handling › Use Low Resolution Proxy for Linked EPS | `lowResProxyEps` | Linked EPS files show their embedded low-resolution preview, not a full render. |

- **Feature first:** placing EPS as a link (today an EPS is imported as art). The link needs a
  render of the PostScript, and the file's TIFF or WMF preview as a proxy, like linked images'
  previews (`crates/doc/src/links.rs`).
- **Size:** M.
- **Wiring:** the renderer draws the proxy when the preference is on, as linked images draw
  `is_proxy()` bytes.

## Legacy vector clipboard

| Page › label | Key | Meant to control |
|---|---|---|
| Clipboard Handling › Legacy vector clipboard (no transparency) | `copyAicb` | Copy also puts the legacy vector clipboard format on the clipboard. |
| Clipboard Handling › Legacy vector clipboard | `aicbMode` | What that format keeps: the paths, or the appearance and overprints. |

- **Feature first:** a writer for the legacy PostScript-based vector clipboard flavour. It could be
  built on the EPS writer with flattening. It also needs registering that flavour with the system
  clipboard on each platform.
- **Size:** M.
- **Wiring:** `clipboard/flavours.rs` adds the flavour when `copyAicb` is on, written as
  `aicbMode` says.

## Rich black

| Page › label | Key | Meant to control |
|---|---|---|
| Appearance of Black › On Screen | `blackOnScreen` | Shows 100% K as it prints (a dark grey), or every black as a rich, deep black. |
| Appearance of Black › Printing / Exporting | `blackOutput` | The same choice for RGB exports and printing to RGB devices. |

- **Feature first:** a "rich black" option in the CMYK → RGB conversion (`splinx_color::cms`, the
  renderer's ink lookup in `crates/render/src/ink.rs`). It maps pure black ink to RGB black and
  scales the dark tones in between. It must reach every display and RGB export path.
- **Size:** M.
- **Wiring:** a `RenderOptions` flag from `blackOnScreen` for the canvas (which redraws on
  change). The RGB encoders and print take `blackOutput`.

## Physical zoom

| Page › label | Key | Meant to control |
|---|---|---|
| General › Display Print Size at 100% Zoom | `displayPrintSize` | 100% zoom shows art at its printed size on this screen (an inch on paper is an inch on the screen). |

- **Feature first:** the screen's physical pixel density, read through the windowing layer on every
  platform (it isn't exposed to egui today), with a fallback to 72 ppi.
- **Size:** S–M.
- **Wiring:** the canvas's zoom is multiplied by `screen_ppi / 72` when the preference is on. Zoom
  readouts keep showing 100%.

## Touch workspace

| Page › label | Key | Meant to control |
|---|---|---|
| Devices › Enable Touch Workspace | `touchWorkspace` | Switches to a touch-friendly workspace (larger controls, a reduced toolset) on touch screens. |

- **Feature first:** a touch workspace layout, and detection of a touch-only device.
- **Size:** L.
- **Wiring:** `workspaces.rs` switches to the touch workspace when the preference is on and a touch
  screen is the only pointer.
