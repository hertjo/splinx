# Asset attribution

Every non-code asset in this repository (icons, images, fonts, example art, colour profiles, presets) is listed here with its author, source and licence. `cargo xtask assets` (part of `cargo xtask ci`) fails if an asset file is missing from this table.

**Policy (mandatory):** Splinx contains **no Adobe iconography, images, artwork, presets, swatch/brush/symbol/pattern libraries or ICC profiles**. Every asset is either original work by Splinx contributors, or third-party material under an open licence (OSI open source, public domain / CC0, or Creative Commons that allows redistribution), and it is attributed below. Screenshots of Adobe software are never committed.

**Exception: third-party brand marks identifying integrations.** The Agent panel shows the marks of the coding agents it can run (`assets/brands/`), so people recognise them. These files are trademarks of their respective owners. They are not open-licensed and not covered by Splinx's MIT licence. The files are kept as published. The panel draws their shapes unchanged as one-colour glyphs in the interface's text colour, the way the owners' own one-colour versions look. They are used under each owner's brand guidelines only to identify the integration, never as Splinx branding and never more prominently than Splinx's own name. Each one is listed in the table below with its owner and the official source it was downloaded from. Nothing else may be added under this exception. If an owner asks, the mark is removed.

Generated-in-code art is original and has no file to list. This covers the default swatches, brushes, symbols, patterns, graphic styles, image-trace presets and the vector tool cursors (`crates/ui-egui/src/cursors.rs`).

**Font files beyond the bundled fonts listed below are never committed here.** Chinese, Japanese and Korean text (documents and UI) uses the installed system fonts; no CJK font is bundled or embedded.

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/app-icon/LICENSE.txt` | (licence/readme text) | Splinx | MIT |  |
| `assets/app-icon/README.md` | (licence/readme text) | Splinx | MIT |  |
| `assets/app-icon/splinx_logo.py` | Johannes Herter | Vectorizer for the owner-provided logo design | MIT |  |
| `assets/app-icon/hicolor/128x128/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/16x16/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/24x24/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/256x256/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/32x32/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/48x48/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/512x512/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/64x64/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/scalable/apps/app.splinx.Splinx.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-1024.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-macos-512.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-small.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-mark-128.png` | Johannes Herter | Render of `assets/app-icon/splinx-small.svg` (resvg), the in-app brand mark | MIT (`assets/app-icon/LICENSE.txt`) | Brand mark in the app bar and About box |
| `assets/app-icon/splinx.icns` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx.ico` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/dictionaries/en_US.aff` | Kevin Atkinson and the SCOWL contributors (Hunspell affix file by Kevin Atkinson, based on László Németh's) | https://github.com/LibreOffice/dictionaries/tree/master/en (SCOWL 2020.12.07, http://wordlist.sourceforge.net) | SCOWL licence, permissive (`assets/dictionaries/README_en_US.txt`) | English (USA) spelling dictionary, bundled with the spell checker |
| `assets/dictionaries/en_US.dic` | Kevin Atkinson and the SCOWL contributors | https://github.com/LibreOffice/dictionaries/tree/master/en (SCOWL 2020.12.07, http://wordlist.sourceforge.net) | SCOWL licence, permissive (`assets/dictionaries/README_en_US.txt`) | English (USA) spelling dictionary, bundled with the spell checker |
| `assets/dictionaries/README_en_US.txt` | (licence/readme text) | https://github.com/LibreOffice/dictionaries/tree/master/en | SCOWL licence | Copyright and permission notices of the en_US dictionary |
| `assets/fonts/Inter-Medium.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/Inter-Regular.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/Inter-SemiBold.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/JetBrainsMono-Regular.ttf` | The JetBrains Mono Project Authors | https://github.com/JetBrains/JetBrainsMono | OFL-1.1 (`assets/fonts/OFL-JetBrainsMono.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Bold.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-It.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Regular.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Semibold.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSerif4-Regular.ttf` | Frank Grießhammer / Adobe (released as open source) | https://github.com/adobe-fonts/source-serif | OFL-1.1 (`assets/fonts/OFL-SourceSerif4.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/OFL-Inter.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-JetBrainsMono.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-SourceSans3.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-SourceSerif4.txt` | (licence text) | upstream project | — |  |
| `assets/icons/LICENSE-lucide.txt` | (licence text) | upstream project | — |  |
| `assets/icons/align-center-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-center-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-end-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-end-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-center.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-end.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-start.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-start-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-start-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-center.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-end.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-start.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/arrow-left-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/arrow-up-down.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/blend.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/brush.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chart-column.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-down.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-left.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevrons-left.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevrons-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/circle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/clipboard-paste.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/cloud.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/combine.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/copy.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/arrow-up.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/at-sign.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/check.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/chevron-up.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/code.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/file-text.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/message-square-plus.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/mouse-pointer-2.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/panel-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/picture-in-picture-2.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/square-terminal.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-actions.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-bottom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-hcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-top.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-al-vcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-align.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-alignto-artboard.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-alignto-key.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-alignto-selection.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-anchor.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-appearance.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-arc.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-arrow-down.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-arrow-extend.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-arrow-tip.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-arrow-up.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-artboard-options.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-artboards.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-bibliography.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-blend.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-bloat.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-cap-butt.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-cap-round.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-cap-square.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-center-hide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-center-show.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-clear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-color-guide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-crystallize.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-cube.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dash-align.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dash-exact.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dir-off.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dir-on.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-direct.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-bottom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-hcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-hspace.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-top.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-vcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-dist-vspace.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-draw-behind.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-draw-inside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-draw-normal.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-ellipse.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-fill-none.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-flare.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-folder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-free-transform.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-fx.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-gamut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-freeform.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-linear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-radial.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-stroke-across.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-stroke-along.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-stroke-within.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-gradient.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-graphic-styles.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grid-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-group-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-join-bevel.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-join-miter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-join-round.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-join.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-knife.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-line-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-line.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-list-bullet.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-list-indent.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-list-number.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-list-outdent.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-list-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-live-bucket.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-live-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-mask-none.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-measure.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-mesh.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-mirror-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-moon.svg` | Splinx contributors | Original work, drawn for Splinx | MIT | Dark theme (the top bar's theme toggle) |
| `assets/icons/sx-new-fill.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-new-item.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-new-stroke.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-options.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-justify-all.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-justify-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-justify-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-justify-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-para-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-path-eraser.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pathfinder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pen-add.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pen-delete.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-perspective.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-crop.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-divide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-exclude.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-intersect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-merge.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-minus-back.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-minus-front.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-outline.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-trim.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pf-unite.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-place-symbol.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-polar-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-polygon.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-pucker.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-puppet.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rearrange.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rect-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rect-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-reference-point.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-remove-brush.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-reshape.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-reverse.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rotate-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rounded-rect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rule-evenodd.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-rule-nonzero.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-scallop.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-screen-mode.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-selection.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-shape-builder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-shear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-smooth.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-split-columns.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-split-rows.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-stroke-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-stroke-inside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-stroke-outside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-stroke.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-swap.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-swatch-kinds.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-symbol-sprayer.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-touch-type.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-transform-panel.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-transparency.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-twirl.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-type-area.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-type-path.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-type-vertical.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-width-profile.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-width.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-fit-width.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-narration.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-snap.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-common-tangents.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-tangent-circle.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-trim-crossings.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-wrinkle.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-zoom-large.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-zoom-small.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/ellipsis.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eraser.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eye-off.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eye.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/file-plus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/flip-horizontal-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/flip-vertical-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/folder-open.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/frame.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/grid-3x3.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/group.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/hand.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/hexagon.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/history.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/house.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/image.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/info.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/lasso.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/layers.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/layout-grid.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/library.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/link-2-off.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/link.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/external-link.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) | Help → app page link |
| `assets/icons/git-branch.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Help → GitHub link |
| `assets/icons/globe.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Help → website link |
| `assets/icons/lock-open.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/lock.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/map.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/maximize-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/menu.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/minus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/monitor.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/move-diagonal-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/move.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/paint-bucket.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/paintbrush.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/palette.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pen-tool.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pencil.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pilcrow.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pin.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pipette.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/plus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/printer.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/redo-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-3d.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-ccw.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-cw.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/ruler.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/save.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/scaling.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/scissors.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/search.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/settings.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/shapes.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/share-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/slice.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/sparkles.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spline-pointer.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spline.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spray-can.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/square-dashed.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/square.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-exclude.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-intersect.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-subtract.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-unite.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squircle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/star.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/sun.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/swatch-book.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/text-cursor-input.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/tornado.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/trash-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/triangle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/type.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/undo-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/ungroup.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/wand-sparkles.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/waves.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/x.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/zoom-in.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/audio-lines.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-anchor.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-arc.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-artboard.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-assistant.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-atom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-attach.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-blend.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-bloat.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-blob-brush.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-brush.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-chart.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-connector.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-crystallize.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-cube.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-curvature.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-direct.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-ellipse.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-equation.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-eraser.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-export.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-eyedropper.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-file.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-flare.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-free-transform.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-gradient.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-group-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-hand.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-image.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-join.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-keyframe.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-knife.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-lasso.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-layers.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-layout.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-line.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-line-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-live-bucket.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-live-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-magic-wand.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-measure.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-mesh.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-mic.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-mirror-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-path-eraser.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-pen.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-pen-add.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-pen-delete.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-pencil.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-perspective.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-physics.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-play.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-point.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-polar-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-polygon.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-print-tiling.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-pucker.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-puppet.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rect-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rect-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-reflect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-reshape.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rotate.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rotate-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-rounded-rect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-scale.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-scallop.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-scissors.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-search.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-shape-builder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-shaper.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-shear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-slice.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-sliders.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-smooth.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-spiral.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-star.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-symbol-sprayer.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-table.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-timeline.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-touch-type.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-twirl.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-type.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-type-area.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-type-path.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-type-vertical.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-undo.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-warp.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-width.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-wrinkle.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/dt-zoom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/mic.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-check-layout.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-conic.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/sx-grad-diamond.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/volume-2.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/volume-x.svg` | Splinx contributors | Original work, drawn for Splinx | MIT |  |
| `assets/icons/workflow.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `docs/images/readme-banner.svg` | Splinx contributors | Original composition rendered by Splinx with `clients/python/examples/readme_banner.py`, using the existing Splinx mark and LaTeX glyph outlines | MIT | Hopf fibers, a branching cobordism with a computed heat field, an Enneper minimal surface, and a trefoil on a torus; equations and gradient-flow annotations describe the plotted objects |
| `docs/images/readme-banner.png` | Splinx contributors | PNG rendering of the same original banner, rasterized from its SVG with resvg on a transparent canvas | MIT | Raster preview of `readme-banner.svg` |
| `docs/images/splinx-build.webp` | Johannes Herter | Screen recording of Splinx itself building the app icon (control-channel driven), encoded with cwebp/webpmux | MIT |  |
| `docs/images/readme-packs.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_packs.py` (1440 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/readme-math.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_math.py` (1280 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/readme-hero-split.webp` | Johannes Herter | Two panels, 40 s at 15 fps, 998 × 290, encoded with img2webp. Left: the Splinx window filmed headlessly by the docs film harness (`crates/ui-egui/src/tests_film.rs`) while a scene builds the SVD figure through the UI (grid tool, line and ellipse tools, File › Place of `assets/app-icon/splinx-small.svg`, Linear Map dialog, Timeline keys, Insert Equation, Render Video) and then pastes `docs-site/guide-examples/hero-svd.py` into the Script panel, runs it and plays it; sped up 1.6× to 63× by segment. Right: `docs-site/guide-examples/hero-svd.py` rendered by Splinx at 1920 × 1080 and scaled down | MIT |  |
| `docs/images/readme-python-rose.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_rose.py` (pdftocairo at 144 dpi) | MIT |  |
| `docs/images/readme/alexander-horned-sphere.webp` | Johannes Herter | Rendered by Splinx: `docs/images/alexander-horned-sphere.webp` (`clients/python/examples/alexander.py`), cropped and scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/calabi-yau-quintic.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx: `docs/images/talk-calabi-yau-quintic.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/torus-fibration.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx: `docs/images/talk-torus-fibration.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/schrodinger-bridge.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx: `docs/images/talk-schrodinger-bridge.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/ode-vs-sde-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx: `docs/images/talk-ode-vs-sde-3d.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/relu-regions.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx: `docs/images/talk-relu-regions.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/splat-fly.webp` | Johannes Herter (render); Dany Bittel (capture) | Rendered by Splinx from the cluster-fly Gaussian Splatting capture (https://github.com/danybittel/splats): `docs/images/splat-fly.webp`, scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | CC BY 4.0 (capture); MIT (render) | Credit Dany Bittel wherever it is shown; same capture as `docs-site/guide-examples/assets/cluster-fly.ply` |
| `docs/images/readme/protein-folding.webp` | Johannes Herter | Rendered by Splinx: `docs/images/chem-protein-folding.webp` (`clients/python/examples/chem/protein_folding.py`), cropped and scaled to 560 × 316 px with Pillow, frames thinned and encoded as a looping WebP | MIT |  |
| `docs/images/readme/raytracing-materials.webp` | Johannes Herter | Rendered by Splinx: `docs/images/raytracing-materials.webp`, scaled to 560 px wide with Pillow and saved as WebP | MIT |  |
| `docs/images/readme/raytraced-still-life.webp` | Johannes Herter | Rendered by Splinx: `docs/images/raytraced-still-life.webp` (`clients/python/examples/three/raytracing_still_life.py`), cropped, scaled to 560 px wide with Pillow and saved as WebP | MIT |  |
| `docs/images/readme/raytraced-turntable.webp` | Johannes Herter | Rendered by Splinx from `docs/images/raytracing-turntable.mp4`, cut, sped up and scaled to 560 px with ffmpeg, encoded as a looping WebP with img2webp | MIT |  |
| `docs/images/readme/desk-hologram.webp` | Johannes Herter | Part of `docs-site/public/media/guide/3d-import-blender-desk.mp4` (rendered in Blender Cycles), cut, sped up and scaled to 560 px with ffmpeg, encoded as a looping WebP with img2webp | MIT for the render; third-party parts keep their licences | Same credits as `3d-import-blender-desk.mp4` below |
| `docs/images/splinx-scripting.webp` | Johannes Herter | Screen recording of Splinx itself, control-channel driven (a short Riemann-sphere script after `clients/python/examples/math/riemann_sphere.py` typed into the Script panel, run, and its timeline played zoomed in), sped up, encoded with cwebp/webpmux | MIT |  |
| `docs/images/splinx-scripting.mp4` | Johannes Herter | The same recording as H.264 video (ffmpeg) | MIT |  |
| `docs/images/deck-view.png` | Johannes Herter | Screenshot of Splinx itself showing the Deck view with the owner's lecture deck on integration on manifolds (drawn with Splinx and `sx.deck`) | MIT | The ETH Zürich logo on the slide belongs to ETH Zürich and is shown as part of the owner's lecture slide |
| `docs/images/click-to-source.webp` | Johannes Herter | Screen recording of Splinx itself, control-channel driven (the figure drawn by `clients/python/examples/maurer_rose.py` in the Script panel; selecting shapes and moving the editor's cursor), encoded with img2webp | MIT |  |
| `docs/images/live-equations.webp` | Johannes Herter | Screen recording of Splinx itself, control-channel driven (the scene drawn by `clients/python/examples/klein_heat.py`; inline editing, Equation Settings and the Edit Equation window), played about 4x faster, encoded with cwebp/webpmux | MIT |  |
| `docs/images/splinx-build.mp4` | Johannes Herter | The same recording as H.264 video (ffmpeg) | MIT |  |
| `docs/images/trace-whiteboard.png` | Johannes Herter | Owner's whiteboard photo next to its Image Trace result (Splinx, `Whiteboard and Scan` preset), composed with Pillow on night panels with a zoom inset of the formula | MIT |  |
| `docs/images/trace-landscape.png` | Johannes Herter | Owner's landscape illustration next to its Image Trace result (Splinx, `16 Colors` preset), composed with Pillow on night panels with a zoom inset of the pine tips | MIT |  |
| `docs/images/dusk-poster.png` | Splinx contributors | Rendered by Splinx from `examples/dusk-poster.splinx` | MIT |  |
| `examples/dusk-poster.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT |  |
| `examples/dusk-poster.svg` | Splinx contributors | SVG export of the above | MIT |  |
| `docs/images/fig-plot.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/fig-charts.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/fig-surface.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/fig-orbit.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` (encoded with img2webp) | MIT |  |
| `docs/images/fig-fourier-portrait.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/fourier_portrait.py` from a photo provided by the owner (1120 px frames at 15 fps encoded with cwebp and webpmux) | MIT |  |
| `docs/images/fig-transitions.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_transitions.py` (1440 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/fig-vector.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/fig-themes.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/fig-splats.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT |  |
| `docs/images/alexander-horned-sphere.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/alexander.py` (RES=3.2; 1440 px frames encoded with img2webp) | MIT |  |
| `docs/images/network-forward-pass.webp` | Johannes Herter | Rendered by Splinx from an animation script by the author (kept outside this repository) | MIT |  |
| `docs/images/app-hero.png` | Johannes Herter | Screenshot of Splinx itself showing the figure drawn by `clients/python/examples/readme_hero.py` | MIT |  |
| `docs/images/app-nodal.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/app-score3d.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/app-curl3d.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/app-growth.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/app-tube.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/app-dynamics.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT |  |
| `docs/images/talk-noise-to-data.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-ode-vs-sde-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-data-density-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-flow-grid.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-bridge-density-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-bridge-paths-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-schrodinger-bridge.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-langevin.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-torus-fibration.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-torus-degeneration.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-torus-vanishing-paths.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-calabi-yau-quintic.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-flow-matching-field.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-duoprism-flow.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-eddy-field.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-burgers-shock.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-shock-rarefaction-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-rk-stability-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-relu-regions.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/talk-network-to-blocks.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT |  |
| `docs/images/chem-protein-folding.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/chem/protein_folding.py` (1080 px frames at 10 fps encoded with img2webp) | MIT |  |
| `docs/images/chem-diels-alder-world.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/chem/diels_alder_world_reactions.py` (1080 px frames at 10 fps encoded with img2webp) | MIT |  |
| `examples/neon-drive.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT |  |
| `examples/ribbons.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT |  |
| `examples/feature-sheet.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT |  |
| `examples/perspective-city.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT |  |
| `assets/brands/claude-spark-clay.svg` | Anthropic PBC (trademark) | Anthropic press kit, https://www.anthropic.com/press-kit (https://www-cdn.anthropic.com/ae59ca4ca194dac9c9dc3bc78c5829468cb0e8af.zip, `Claude logos/3 Claude Spark/SVG/Claude Spark - Clay.svg`) | Trademark of Anthropic, not open-licensed | Third-party brand mark (see the exception above); its shape is drawn unchanged as a one-colour glyph in the UI's text colour, to identify the Claude Code integration |
| `assets/brands/claude-code-logo-one-color.svg` | Anthropic PBC (trademark) | Anthropic press kit, https://www.anthropic.com/press-kit (same archive, `Claude logos/2 Claude Code logo/SVG/Claude Code logo - One-color.svg`) | Trademark of Anthropic, not open-licensed | Third-party brand mark; the official one-colour lockup, drawn in the UI's text colour in the empty chat |
| `assets/brands/openai-blossom-white.svg` | OpenAI (trademark) | OpenAI brand guidelines, https://openai.com/brand/ (https://cdn.openai.com/brand/openai-logos.zip, `SVGs/OAI_OpenAI-Blossom_White.svg`) | Trademark of OpenAI, not open-licensed; used under the guidelines' Marks usage terms | Third-party brand mark; the official monochrome Blossom, drawn in the UI's text colour (white on dark, near-black on light) to identify the Codex integration |
| `docs/images/agent-panel.webp` | Johannes Herter | Screen recording of the Agent panel in Splinx (screenshots by the control channel, sped up where nothing happens, encoded with img2webp; the opening figure is `clients/python/examples/math/domain_coloring.py`) | MIT | Shows the Claude Code mark identifying the integration (a trademark of Anthropic, see the brand-mark exception above) |
| `docs/images/splinx-3d-materials.webp` | Johannes Herter | Screen recording of Splinx (3D and Materials), encoded with img2webp | MIT |  |
| `docs/images/splinx-3d-materials.mp4` | Johannes Herter | Screen recording of Splinx (3D and Materials) | MIT |  |
| `docs/images/agent-panel.mp4` | Johannes Herter | The same recording as H.264 video (ffmpeg) | MIT | Same brand-mark note as the WebP above |

## Documentation site media (`docs-site/public/media/`)

The pictures, clips and sound examples of the documentation site are generated, not drawn by hand: one row covers
the whole folder (`cargo xtask assets` accepts a listed folder, a path ending in `/`, for every file below it).

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `docs-site/public/media/` | Johannes Herter | Made by Splinx itself through the docs-site scripts: `scripts/reference.py` (command reference figures, `ref/`), `scripts/python_reference.py` (Python library examples, `py/`), `scripts/guide_examples.py` (guide, background and tutorial figures from `guide-examples/*.py`, `guide/`), `scripts/scene.sh` + `scripts/film.py` (app clips filmed from `scenes/*.json`, `*.mp4` with `-dark` variants and `.webp` posters), `scripts/equation_clips.py` (the Equation steps clips, rendered headlessly), `scripts/audio_examples.py` (sound examples, `audio/`, `voices/`, `pronounce/`); `showcase/` and `agent/` hold re-encodings of Splinx figures and animations (several also in `docs/images/` above) and stills of Agent panel sessions | MIT | Third-party material inside them keeps its own licence and is credited where it is shown: the cluster-fly splat capture by Dany Bittel (CC BY 4.0, `guide/3d-splats-*`, `showcase/splat-specimen-loop.*`); the glTF sample models Avocado, WaterBottle and BoomBox (Microsoft) and Lantern (sbtron, Frank Galligan), CC0 1.0, from the Khronos glTF-Sample-Assets repository (`guide/3d-import-samples.webp`); LJ Speech recordings (public domain), Kokoro-82M voice output (Apache 2.0) and the soundfonts of the narration score (Salamander Grand Piano, CC BY 3.0; FluidR3 Mono GM, MIT), listed per file in `docs-site/public/media/audio/SOURCES.md`; the `pronounce/<term>/recording.m4a` takes are a person's own recordings made for these pages (`$SX_PRONOUNCE_SRC` in `scripts/audio_examples.py`). Agent panel clips show the brand marks of `assets/brands/` (see the exception above). |
| `docs-site/public/media/guide/3d-import-blender-desk.mp4` | Johannes Herter | A desk scene built and rendered in Blender (Cycles), re-encoded with ffmpeg for the Import from Blender guide; the laptop's screen is the Splinx app in dark mode, filmed headless, and the points above the desk come from Splinx's zeta function figures | MIT for the render; third-party parts keep their licences (Notes) | Poly Haven assets, all CC0 1.0 (https://polyhaven.com/license): Qwantani Dusk 2 (Pure Sky) HDRI by Greg Zaal and Jarod Guest (https://polyhaven.com/a/qwantani_dusk_2_puresky); Herringbone Parquet texture by Jenelle van Heerden and Sergej Majboroda (https://polyhaven.com/a/herringbone_parquet); Mid Century Lounge Chair model by Kuutti Siitonen (https://polyhaven.com/a/mid_century_lounge_chair); Potted Plant 01 model by Rico Cilliers (https://polyhaven.com/a/potted_plant_01); Potted Plant 04 model by James Ray Cock (https://polyhaven.com/a/potted_plant_04); American Walnut Veneer texture by Jenelle van Heerden (https://polyhaven.com/a/american_walnut_veneer); Clay Plaster texture by Amal Kumar (https://polyhaven.com/a/clay_plaster). Night backplate seen through the windows: "City of lights" by Luca Bravo (2017), Midtown Manhattan from Rockefeller Center, CC0 1.0, https://commons.wikimedia.org/wiki/File:City_of_lights_(Unsplash).jpg (from https://unsplash.com/photos/NQDRHOqCXUA), with illuminated store signs painted out, scaled and blurred by depth of field. All other objects, the rain and the papers are modelled in the scene's own scripts; the mug shows the Splinx mark |
| `docs-site/public/media/guide/3d-import-blender-desk.webp` | Johannes Herter | Poster frame (frame 300) of the video above | MIT for the render; third-party parts keep their licences | Same credits as the video above |
| `docs-site/public/media/guide/3d-desk-scene-build.mp4` | Johannes Herter | Screen capture of Blender's own window (Blender is GPL software; its interface is shown as captured) while a script replays the desk scene's construction object by object, ending on a crossfade to the Cycles render of frame 890; encoded with ffmpeg | MIT for the capture and render; third-party parts keep their licences | The scene's assets are the ones credited for `3d-import-blender-desk.mp4` above |
| `docs-site/public/media/guide/3d-desk-scene-build.webp` | Johannes Herter | Poster frame of the video above | MIT for the capture and render; third-party parts keep their licences | Same credits as the video above |
| `docs-site/public/media/guide/3d-desk-scene-build-short.mp4` | Johannes Herter | The video above at eight times the speed, its ending at normal speed (ffmpeg) | MIT for the capture and render; third-party parts keep their licences | Same credits as the video above |
| `docs-site/public/media/guide/3d-desk-scene-build-short.webp` | Johannes Herter | Poster frame of the short video | MIT for the capture and render; third-party parts keep their licences | Same credits as the video above |
| `docs-site/guide-examples/assets/still-life.glb`, `docs-site/guide-examples/assets/still-life-blender.jpg`, `docs-site/public/media/guide/3d-import-still-life-blender.mp4` | Johannes Herter | A still life built headless in Blender by `docs-site/scripts/blender_still_life.py` (orrery, nautilus shell and stand, Klein bottle, carafe, books, spheres, velvet cloth and table modelled there), written by Blender's glTF exporter, and its Cycles renders | MIT | Third-party material inside, all CC0 1.0 from Poly Haven: the models Food Pomegranate 01 (Oliver Harries), Lemon (Kuutti Siitonen), Magnifying Glass 01 (Nazar Borodavka) and Pocket Watch (PierreB3D); the textures Wood Table 001 (Dimitrios Savva, Rico Cilliers), Velour Velvet (colormass, Rico Cilliers), Marble 01 and Brown Leather (Rob Tuytel), the velvet, green leather and black stone recoloured from them; and the Reading Room HDRI (Greg Zaal), which lights the Blender renders. The planet, shell and page textures are generated by the script. https://polyhaven.com/license |
| `docs-site/guide-examples/assets/bookmark.glb` | Johannes Herter | A bookmark ribbon skinned to four bones and a drop of water with two shape keys, built headless in Blender by `docs-site/scripts/blender_bookmark.py` in the still life's space and written by Blender's glTF exporter: the guide's skinning and shape-key examples | MIT | Modelled by the script; no third-party material |
| `docs-site/guide-examples/assets/cluster-fly.ply` | Dany Bittel | A 3D Gaussian Splatting capture of a cluster fly, https://github.com/danybittel/splats (https://danybittel.ch) | CC BY 4.0 | Used by the splat examples and the 3D › Splats guide figures; credit Dany Bittel wherever it is shown |
| `docs-site/scenes/assets/stanford-bunny.obj` | Stanford University Computer Graphics Laboratory | The Stanford Bunny from the Stanford 3D Scanning Repository (https://graphics.stanford.edu/data/3Dscanrep/), as an OBJ from https://github.com/alecjacobson/common-3d-test-models | Free to use with credit (the repository's terms; no formal licence) | Used by the docs' scene captures; `sm.stanford_bunny()` downloads the same file instead of bundling it |
| `docs-site/guide-examples/assets/reading_room_1k.hdr` | Greg Zaal, Poly Haven | The Reading Room HDRI at 1k, the surroundings of the still life's ray-traced Splinx renders | CC0 1.0 | https://polyhaven.com/a/reading_room |
| `docs-site/public/logos/blender-logo.png` | Blender Foundation | The Blender logo (the 256 px icon from the official logo kit, https://download.blender.org/branding/blender_logo_kit.zip), unmodified, marking the Blender side of the docs' comparison sliders | Used to refer to Blender under the Blender Foundation's logo usage guidelines (https://www.blender.org/about/logo/) | The Blender logo is a trademark of the Blender Foundation |

## Documentation site: fonts, marks and sample files

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `docs-site/public/fonts/` | The font authors listed for `assets/fonts/` above | Byte-for-byte copies of `assets/fonts/Inter-Medium.ttf`, `Inter-Regular.ttf`, `Inter-SemiBold.ttf`, `JetBrainsMono-Regular.ttf` and `SourceSerif4-Regular.ttf`, served to the docs site | OFL-1.1 (`assets/fonts/OFL-Inter.txt`, `OFL-JetBrainsMono.txt`, `OFL-SourceSerif4.txt`) | Open-source typefaces |
| `docs-site/public/splinx-mark.png` | Johannes Herter | Copy of `assets/app-icon/splinx-mark-128.png` | MIT (`assets/app-icon/LICENSE.txt`) | The docs site's header mark |
| `docs-site/src/app/icon.png` | Johannes Herter | Copy of `assets/app-icon/splinx-mark-128.png` | MIT (`assets/app-icon/LICENSE.txt`) | The docs site's favicon |
| `docs-site/public/og.png` | Johannes Herter | The docs site's link preview (1200 × 630): a singular value decomposition figure beside the Splinx mark | MIT |  |
| `docs-site/figs/files-and-export-tikz.pdf` | Splinx contributors | Rendered by Splinx from `docs-site/guide-examples/files-and-export-tikz.py` (the Transformer TikZ example imported) | MIT |  |
| `docs-site/scenes/assets/klein-bottle.ply` | Splinx contributors | A Klein bottle of 5,760 vertices computed from its parametric formula, placed in the Detail views clip | MIT |  |
| `docs-site/scenes/assets/cells.png` | Splinx contributors | A generated picture of glowing cells (no photograph), placed in the Images clips | MIT |  |
| `docs-site/scenes/assets/acp-sample/` | Splinx contributors | The sample agent sessions filmed for the AI agent pages: documents, PDFs and the growth-curve plot those sessions make with Splinx | MIT |  |
| `docs-site/scenes/pronounce-owner-hermite.wav`, `docs-site/guide-examples/assets/pronounce-hermite.wav`, `docs-site/guide-examples/assets/pronounce-llama.wav` | Johannes Herter | The owner's own recordings of the words, made for the Pronunciation pages | MIT |  |
| `clients/python/tests/data/pronounce-gpt.wav`, `clients/python/tests/data/pronounce-hermite.wav`, `clients/python/tests/data/pronounce-kubectl.wav`, `clients/python/tests/data/pronounce-llama.wav`, `clients/python/tests/data/pronounce-nguyen.wav`, `clients/python/tests/data/pronounce-sql.wav` | Johannes Herter | The owner's own recordings of the words, the test data of the pronunciation recogniser (`clients/python/tests/test_phonemes.py`) | MIT |  |
