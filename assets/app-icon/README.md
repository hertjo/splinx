# Jonzier app icon

**Creature:** a regal engraved dragon, Jonzier's mascot.

**Style:** an engraving-style portrait in the sibling apps owl template (the FilmApp owl): a tight
head-and-shoulders portrait on a full-bleed field, no frame or roundel, with the body running off the tile.

**Palette** (exactly three colours):

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#0b0b0c` | line work and contour |
| Paper | `#efe9dc` | the figure |
| Jonzier colour | `#e8573f` | the full-bleed field |

**Tile:** `viewBox="0 0 512 512"`, a rounded square with `rx=112`, clipped. The macOS files add Apple's
transparent margin (tile = 824/1024 of the canvas); Windows and Linux use the tile edge to edge.

**Provenance:** the owner's original Jonzier drawing (2880 px, keyed to the palette), vectorised with
house-rules `assets/logo-options/_tools/vectorize_tile.py`. The drawing is kept in house-rules at
`house-rules/assets/app-icons/jonzier/source.png`, not here. `jonzier.svg` is the canonical
artwork. Licence: see `LICENSE.txt`.

## Files

| File | What | Used by |
|---|---|---|
| `jonzier.svg` | master vector (traced at 2048 px, about 700 KB) | source for everything below |
| `jonzier-small.svg` | lighter vector (traced at 1024 px, about 370 KB) | `hicolor/scalable` |
| `jonzier-1024.png` | full tile, 1024 px | docs, store listings |
| `jonzier-macos-512.png` | tile with Apple margin, 512 px | runtime Dock icon (`apps/jonzier/src/main.rs`) |
| `jonzier.icns` | macOS icon set, 16 to 1024 px | `cargo xtask bundle` (`CFBundleIconFile`) |
| `jonzier.ico` | Windows icon, 16 to 256 px | `apps/jonzier/build.rs` (embedded in the `.exe`) |
| `hicolor/<size>/apps/app.jonzier.jonzier.png` | Linux theme icons, 16 to 512 px; the 256 one is also the runtime icon on Windows and Linux, the 128 one the brand mark in the app bar and About box (`crates/ui-egui/src/brand.rs`) | `packaging/linux/app.jonzier.jonzier.desktop` |
| `hicolor/scalable/apps/app.jonzier.jonzier.svg` | Linux scalable icon | as above |

## How it reaches each OS

- **macOS:** the app sets the Dock / app-switcher icon at runtime (`ViewportBuilder::with_icon`); the
  `.app` from `cargo xtask bundle` carries `jonzier.icns`.
- **Windows:** `build.rs` embeds `jonzier.ico` and VERSIONINFO with `winresource` (taskbar, Start
  menu, Explorer, Alt-Tab); the runtime icon covers the title bar.
- **Linux:** install `packaging/linux/app.jonzier.jonzier.desktop` to `share/applications/` and
  `hicolor/` to `share/icons/`. The app sets its Wayland app ID / X11 class to
  `app.jonzier.jonzier`, so the dock matches the window to the launcher.

## Regenerate

Edit or replace `jonzier.svg` (and `jonzier-small.svg`), then run `packaging/icons.sh`
(needs `resvg`; `iconutil` on macOS for the `.icns`). It writes every PNG, the `.ico` (via
`cargo xtask ico`) and the `.icns`.
