# Asset attribution

Every non-code asset in this repository (icons, images, fonts, example art, colour profiles, presets) is listed here with its author, source and licence. `cargo xtask assets` (part of `cargo xtask ci`) fails if an asset file is missing from this table.

**Policy (mandatory):** Splinx contains **no Adobe iconography, images, artwork, presets, swatch/brush/symbol/pattern libraries or ICC profiles**. Every asset is either original work by Splinx contributors, or third-party material under an open licence (OSI open source, public domain / CC0, or Creative Commons that allows redistribution), and it is attributed below. Screenshots of Adobe software are never committed.

Generated-in-code art is original and has no file to list. This covers the default swatches, brushes, symbols, patterns, graphic styles, image-trace presets and the vector tool cursors (`crates/ui-egui/src/cursors.rs`).

**Font files beyond the bundled fonts listed below are never committed here.** Chinese, Japanese and Korean text (documents and UI) uses the installed system fonts; no CJK font is bundled or embedded.

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/app-icon/LICENSE.txt` | (licence/readme text) | Splinx | MIT OR Apache-2.0 |  |
| `assets/app-icon/README.md` | (licence/readme text) | Splinx | MIT OR Apache-2.0 |  |
| `assets/app-icon/splinx_logo.py` | Johannes Herter | Vectorizer for the owner-provided logo design | MIT OR Apache-2.0 |  |
| `assets/app-icon/hicolor/128x128/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/16x16/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/24x24/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/256x256/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/32x32/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/48x48/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/512x512/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/64x64/apps/app.splinx.Splinx.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/hicolor/scalable/apps/app.splinx.Splinx.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-1024.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-macos-512.png` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-small.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx-mark-128.png` | Johannes Herter | Render of `assets/app-icon/splinx-small.svg` (resvg), the in-app brand mark | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | Brand mark in the app bar and About box |
| `assets/app-icon/splinx.icns` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx.ico` | Johannes Herter | Rendered from `assets/app-icon/splinx.svg` / `splinx-small.svg` (owner-provided design, vectorized in this repo) by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
| `assets/app-icon/splinx.svg` | Johannes Herter | Owner-provided design, vectorized in this repo by `assets/app-icon/splinx_logo.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (the Sphinx of Giza, its haunch a mesh grid dissolving into flying tiles) |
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
| `assets/icons/jz-actions.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-bottom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-hcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-top.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-al-vcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-align.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-alignto-artboard.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-alignto-key.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-alignto-selection.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-anchor.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-appearance.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-arc.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-arrow-down.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-arrow-extend.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-arrow-tip.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-arrow-up.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-artboard-options.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-artboards.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-blend.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-bloat.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-cap-butt.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-cap-round.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-cap-square.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-center-hide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-center-show.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-clear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-color-guide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-crystallize.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-cube.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dash-align.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dash-exact.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dir-off.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dir-on.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-direct.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-bottom.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-hcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-hspace.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-top.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-vcenter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-dist-vspace.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-draw-behind.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-draw-inside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-draw-normal.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-ellipse.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-fill-none.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-flare.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-folder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-free-transform.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-fx.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-gamut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-freeform.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-linear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-radial.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-stroke-across.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-stroke-along.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grad-stroke-within.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-gradient.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-graphic-styles.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-grid-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-group-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-join-bevel.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-join-miter.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-join-round.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-join.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-knife.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-line-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-line.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-list-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-live-bucket.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-live-select.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-mask-none.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-measure.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-mesh.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-mirror-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-moon.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 | Dark theme (the top bar's theme toggle) |
| `assets/icons/jz-new-fill.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-new-item.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-new-stroke.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-options.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-justify-all.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-justify-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-justify-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-justify-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-left.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-para-right.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-path-eraser.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pathfinder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pen-add.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pen-delete.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-perspective.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-crop.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-divide.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-exclude.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-intersect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-merge.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-minus-back.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-minus-front.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-outline.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-trim.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pf-unite.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-place-symbol.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-polar-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-polygon.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-pucker.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-puppet.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rearrange.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rect-cut.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rect-grid.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-reference-point.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-remove-brush.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-reshape.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-reverse.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rotate-view.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rounded-rect.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rule-evenodd.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-rule-nonzero.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-scallop.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-screen-mode.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-selection.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-shape-builder.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-shear.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-smooth.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-stroke-center.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-stroke-inside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-stroke-outside.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-stroke.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-swap.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-swatch-kinds.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-symbol-sprayer.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-touch-type.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-transform-panel.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-transparency.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-twirl.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-type-area.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-type-path.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-type-vertical.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-width-profile.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-width.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-wrinkle.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-zoom-large.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
| `assets/icons/jz-zoom-small.svg` | Splinx contributors | Original work, drawn for Splinx | MIT OR Apache-2.0 |  |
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
| `docs/images/splinx-build.webp` | Johannes Herter | Screen recording of Splinx itself building the app icon (control-channel driven), encoded with cwebp/webpmux | MIT OR Apache-2.0 |  |
| `docs/images/splinx-build.mp4` | Johannes Herter | The same recording as H.264 video (ffmpeg) | MIT OR Apache-2.0 |  |
| `docs/images/dusk-poster.png` | Splinx contributors | Rendered by Splinx from `examples/dusk-poster.splinx` | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.svg` | Splinx contributors | SVG export of the above | MIT OR Apache-2.0 |  |
| `docs/images/fig-plot.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/fig-charts.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/fig-surface.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/fig-orbit.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` (encoded with img2webp) | MIT OR Apache-2.0 |  |
| `docs/images/fig-vector.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/fig-themes.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/fig-splats.png` | Johannes Herter | Rendered by Splinx with `clients/python/examples/readme_figures.py` | MIT OR Apache-2.0 |  |
| `docs/images/alexander-horned-sphere.webp` | Johannes Herter | Rendered by Splinx with `clients/python/examples/alexander.py` (RES=3.2; 1440 px frames encoded with img2webp) | MIT OR Apache-2.0 |  |
| `docs/images/app-hero.png` | Johannes Herter | Screenshot of Splinx itself showing the figure drawn by `clients/python/examples/readme_hero.py` | MIT OR Apache-2.0 |  |
| `docs/images/app-nodal.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/app-score3d.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/app-curl3d.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/app-growth.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/app-tube.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/app-dynamics.png` | Johannes Herter | Screenshot of Splinx itself, showing a figure from the owner's talk slides (drawn with Splinx) | MIT OR Apache-2.0 |  |
| `docs/images/talk-noise-to-data.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-ode-vs-sde-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-data-density-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-flow-grid.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-bridge-density-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-bridge-paths-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-schrodinger-bridge.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-langevin.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-torus-fibration.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-torus-degeneration.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-torus-vanishing-paths.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-calabi-yau-quintic.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-flow-matching-field.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-duoprism-flow.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-eddy-field.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-burgers-shock.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-shock-rarefaction-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-rk-stability-3d.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-relu-regions.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `docs/images/talk-network-to-blocks.webp` | Johannes Herter | Animation from the owner's talk slides, drawn with Splinx (1080 px frames encoded with cwebp and webpmux) | MIT OR Apache-2.0 |  |
| `examples/neon-drive.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT OR Apache-2.0 |  |
| `examples/ribbons.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT OR Apache-2.0 |  |
| `examples/feature-sheet.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT OR Apache-2.0 |  |
| `examples/perspective-city.splinx` | Splinx contributors | Original artwork built through the Splinx command API | MIT OR Apache-2.0 |  |
