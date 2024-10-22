# Asset attribution

Every non-code asset in this repository (icons, images, fonts, example art, colour profiles, presets) is listed here with its author, source and licence. `cargo xtask assets` (part of `cargo xtask ci`) fails if an asset file is missing from this table.

**Policy (mandatory):** Jonzier contains **no Adobe iconography, images, artwork, presets, swatch/brush/symbol/pattern libraries or ICC profiles**. Every asset is either original work by Jonzier contributors, or third-party material under an open licence (OSI open source, public domain / CC0, or Creative Commons that allows redistribution), and it is attributed below. Screenshots of Adobe software are never committed. The one exception is the Jonzier name, wordmark and logos in `docs/brand/`: Jonzier trademarks, not open source, usable only under [`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt).

Generated-in-code art is original and has no file to list. This covers the default swatches, brushes, symbols, patterns, graphic styles, image-trace presets and the vector tool cursors (`crates/ui-egui/src/cursors.rs`).

**Font files are never committed here.** Fonts shared by the sibling apps live in [hertjo/extra-fonts](https://github.com/hertjo/extra-fonts) (rules: house-rules [`standards/fonts.md`](https://github.com/hertjo/house-rules/blob/main/standards/fonts.md)). The small Latin UI/document fonts below predate that rule and stay.

**Optional build input: extra-fonts.** Builds made with `EXTRA_FONTS_DIR=<extra-fonts checkout>` (all official releases) embed the Japanese fonts listed in its [`ATTRIBUTION.md`](https://github.com/hertjo/extra-fonts/blob/main/ATTRIBUTION.md): BIZ UDPGothic Regular and Bold, Shippori Mincho Regular and BIZ UDMincho Regular (web builds: BIZ UDPGothic Regular only), all under the SIL Open Font License 1.1. They are not files in this repository; release packages carry each one's `OFL-<family>.txt`. Builds without `EXTRA_FONTS_DIR` embed none of them.

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `docs/brand/jonzier-logo-white.png` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-logo-white.svg` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-logo.png` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-logo.svg` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-mark-black.png` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-mark-black.svg` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-mark.png` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `docs/brand/jonzier-mark.svg` | Johannes Herter (project owner) | https://github.com/hertjo/jonzier | Jonzier trademark, see docs/brand/LICENSE-brand.txt (not open source) | Used in README only; not shipped in the app |
| `assets/app-icon/LICENSE.txt` | (licence/readme text) | Jonzier | MIT OR Apache-2.0 |  |
| `assets/app-icon/README.md` | (licence/readme text) | Jonzier | MIT OR Apache-2.0 |  |
| `assets/app-icon/hicolor/128x128/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/16x16/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/24x24/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/256x256/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/32x32/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/48x48/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/512x512/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/64x64/apps/app.jonzier.jonzier.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/hicolor/scalable/apps/app.jonzier.jonzier.svg` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier-1024.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier-macos-512.png` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier-small.svg` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier.icns` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier.ico` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
| `assets/app-icon/jonzier.svg` | Project owner (Johannes Herter) | Original artwork drawn in Jonzier for Jonzier, vectorised and rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | App icon (engraved dragon) |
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
| `assets/icons/dc-actions.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-bottom.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-hcenter.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-left.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-right.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-top.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-vcenter.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-align.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-artboard.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-key.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-selection.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-anchor.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-appearance.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arc.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-down.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-extend.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-tip.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-up.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-artboard-options.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-artboards.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-blend.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-bloat.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-butt.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-round.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-square.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-center-hide.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-center-show.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-clear.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-color-guide.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-crystallize.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cube.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dash-align.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dash-exact.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dir-off.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dir-on.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-direct.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-bottom.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-hcenter.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-hspace.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-left.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-right.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-top.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-vcenter.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-vspace.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-behind.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-inside.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-normal.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-ellipse.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-fill-none.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-flare.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-folder.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-free-transform.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-fx.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-gamut.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-freeform.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-linear.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-radial.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-across.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-along.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-within.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-gradient.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graphic-styles.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grid-view.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-group-select.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-bevel.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-miter.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-round.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-knife.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-line-cut.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-line.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-list-view.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-live-bucket.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-live-select.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mask-none.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-measure.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mesh.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mirror-cut.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-fill.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-item.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-stroke.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-options.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-center.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-all.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-center.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-left.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-right.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-left.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-right.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-path-eraser.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pathfinder.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pen-add.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pen-delete.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-perspective.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-crop.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-divide.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-exclude.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-intersect.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-merge.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-minus-back.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-minus-front.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-outline.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-trim.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-unite.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-place-symbol.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-polar-grid.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-polygon.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pucker.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-puppet.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rearrange.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rect-cut.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rect-grid.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reference-point.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-remove-brush.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reshape.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reverse.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rotate-view.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rounded-rect.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rule-evenodd.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rule-nonzero.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-scallop.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-screen-mode.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-selection.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-shape-builder.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-shear.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-smooth.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-center.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-inside.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-outside.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-swap.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-swatch-kinds.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-sprayer.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-touch-type.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-transform-panel.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-transparency.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-twirl.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-area.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-path.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-vertical.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-width-profile.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-width.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-wrinkle.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-zoom-large.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
| `assets/icons/dc-zoom-small.svg` | Jonzier contributors | Original work, drawn for Jonzier | MIT OR Apache-2.0 |  |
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
| `assets/icons/message-circle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | GitHub button and Help → GitHub link |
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
| `docs/images/dusk-poster.png` | Jonzier contributors | Rendered by Jonzier from `examples/dusk-poster.jonzier` | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.jonzier` | Jonzier contributors | Original artwork built through the Jonzier command API | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.svg` | Jonzier contributors | SVG export of the above | MIT OR Apache-2.0 |  |
| `docs/images/shot-1-neon.png` | Jonzier contributors | Screenshot of Jonzier itself (Jonzier/Lucide UI icons only), editing `examples/neon-drive.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/shot-2-ribbons.png` | Jonzier contributors | Screenshot of Jonzier itself, editing `examples/ribbons.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/shot-3-sheet.png` | Jonzier contributors | Screenshot of Jonzier itself, editing `examples/feature-sheet.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/shot-4-bezier.png` | Jonzier contributors | Screenshot of Jonzier itself, editing `examples/feature-sheet.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/shot-5-perspective.png` | Jonzier contributors | Screenshot of Jonzier itself, editing `examples/perspective-city.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/art-neon-drive.png` | Jonzier contributors | Rendered by Jonzier from `examples/neon-drive.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/art-ribbons.png` | Jonzier contributors | Rendered by Jonzier from `examples/ribbons.jonzier` | MIT OR Apache-2.0 |  |
| `docs/images/art-pathfinder.png` | Jonzier contributors | Rendered by Jonzier from `examples/feature-sheet.jonzier` (artboard 1) | MIT OR Apache-2.0 |  |
| `docs/images/art-mesh.png` | Jonzier contributors | Rendered by Jonzier from `examples/feature-sheet.jonzier` (artboard 2) | MIT OR Apache-2.0 |  |
| `docs/images/art-repeat.png` | Jonzier contributors | Rendered by Jonzier from `examples/feature-sheet.jonzier` (artboard 3) | MIT OR Apache-2.0 |  |
| `docs/images/art-envelope.png` | Jonzier contributors | Rendered by Jonzier from `examples/feature-sheet.jonzier` (artboard 4) | MIT OR Apache-2.0 |  |
| `examples/neon-drive.jonzier` | Jonzier contributors | Original artwork built through the Jonzier command API | MIT OR Apache-2.0 |  |
| `examples/ribbons.jonzier` | Jonzier contributors | Original artwork built through the Jonzier command API | MIT OR Apache-2.0 |  |
| `examples/feature-sheet.jonzier` | Jonzier contributors | Original artwork built through the Jonzier command API | MIT OR Apache-2.0 |  |
| `examples/perspective-city.jonzier` | Jonzier contributors | Original artwork built through the Jonzier command API | MIT OR Apache-2.0 |  |
