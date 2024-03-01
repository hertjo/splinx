<p align="center">
  <a href="https://github.com/hertjo/jonzier">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/brand/jonzier-logo-white.svg">
      <img alt="Jonzier" src="docs/brand/jonzier-logo.svg" width="200">
    </picture>
  </a>
</p>


<h1 align="center">Jonzier</h1>

<p align="center">
  <b>Vector illustration; an open-source, clean-room reimplementation of Adobe Illustrator, rebuilt in pure Rust.</b>
</p>

<p align="center">
  A fast, open-source, clean-room take on the Adobe Illustrator workflow. It runs natively on
  macOS, Windows, Linux and FreeBSD, and in the browser via WebAssembly. Built by Johannes Herter.
</p>

<p align="center">
  <img alt="Status: in active development" src="https://img.shields.io/badge/status-in%20active%20development-e8573f">
  <img alt="Written in pure Rust" src="https://img.shields.io/badge/pure-Rust-b83a24?logo=rust&logoColor=white">
  <img alt="Runs on macOS, Windows, Linux, FreeBSD and the web" src="https://img.shields.io/badge/runs%20on-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux%20%C2%B7%20FreeBSD%20%C2%B7%20Web-555555">
  <img alt="MCP server for agents" src="https://img.shields.io/badge/agents-MCP%20server-555555">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-555555">
</p>

<p align="center">
  <a href="https://github.com/hertjo/jonzier"><img alt="Join the Jonzier community on GitHub" src="https://img.shields.io/badge/Join%20us%20on%20GitHub-5865F2?style=for-the-badge&logo=github&logoColor=white" height="40"></a>
</p>

<p align="center">
  <a href="https://github.com/hertjo/jonzier"><b>Jonzier on github.com/hertjo/jonzier</b></a> ·
  <a href="https://github.com/hertjo/jonzier">Jonzier</a> ·
  <a href="https://github.com/hertjo/jonzier">All sibling apps</a>
</p>

<br>

<p align="center">
  <img src="docs/images/shot-1-neon.png" alt="Jonzier editing the Neon Drive poster: the title is selected, the Appearance panel shows the settings of its live Outer Glow, and the Properties panel shows its character settings" width="100%">
  <br><sub><b>Neon Drive</b>: a Pathfinder-cut sun, live Outer Glow on the type and grid, and clipping masks · <code>examples/neon-drive.jonzier</code></sub>
</p>

> [!NOTE]
> **Jonzier is a community of artists from all walks of life.** Digital, generative, music,
> games &mdash; if you make things, you're one of us. **[Come say hi on GitHub](https://github.com/hertjo/jonzier).**

<p align="center">
  <a href="#a-look-around">A look around</a> ·
  <a href="#made-in-jonzier">Made in Jonzier</a> ·
  <a href="#why-jonzier">Why Jonzier</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#status">Status</a> ·
  <a href="#the-sibling-apps">The sibling apps</a> ·
  <a href="#license-and-credits">License</a>
</p>

## A look around

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-2-ribbons.png" alt="Three live blend ribbons clipped to the artboard, one selected with its key paths showing; the Layers panel lists the clip group, the blends and the selected blend's two key paths" width="100%">
  <p align="center"><sub><b>Live Blends and Layers</b>: editable key paths, smooth colour, every object a row</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-4-bezier.png" alt="Direct Selection tool showing anchor points and Bézier handles on a crescent built with Pathfinder, with the contextual task bar below it" width="100%">
  <p align="center"><sub><b>Pen and Direct Selection</b>: real Bézier anchors and handles, plus a contextual task bar</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-5-perspective.png" alt="Two lit building facades drawn on the left and right planes of a two-point perspective grid at sunset, with the Perspective Selection tool and the Plane Switching Widget" width="100%">
  <p align="center"><sub><b>Perspective Grid</b>: art attached to its planes stays editable in perspective · <code>examples/perspective-city.jonzier</code></sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-3-sheet.png" alt="Four artboards in the light UI theme: Pathfinder, Gradient Mesh, radial Repeat and Envelope Distort" width="100%">
  <p align="center"><sub><b>Multiple artboards, light theme</b>: Pathfinder · Gradient Mesh · live radial Repeat · Envelope Distort · <code>examples/feature-sheet.jonzier</code></sub></p>
</td>
</tr>
</table>

## Made in Jonzier

Every piece below was built entirely through Jonzier's command API, the same one the MCP server
exposes to agents, and exported by Jonzier's own renderer. The source files are in
[`examples/`](examples).

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-neon-drive.png" alt="Neon Drive synthwave poster: a striped orange sun setting between purple mountains over a glowing pink grid" width="100%">
  <p align="center"><sub><b>Neon Drive</b>: synthwave poster with glowing type and grid</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/dusk-poster.png" alt="Dusk poster: a gradient sky with stars and birds, a glowing sun behind layered purple mountains and pine trees" width="100%">
  <p align="center"><sub><b>Dusk</b>: gradient sky, glowing sun, layered mountains</sub></p>
</td>
</tr>
<tr>
<td colspan="2" valign="top">
  <img src="docs/images/art-ribbons.png" alt="Live Blends: three wide ribbons blending yellow to pink and teal to purple, crossing over a dark background" width="100%">
  <p align="center"><sub><b>Live Blends</b>: 70 steps, smooth colour, editable spines</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-repeat.png" alt="Radial Repeat mandala: teal petals around a coral center, ringed by yellow dots" width="100%">
  <p align="center"><sub><b>Radial Repeat</b>: a live mandala</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/art-envelope.png" alt="Envelope Distort: rainbow stripes and the word WARP bent into a waving flag" width="100%">
  <p align="center"><sub><b>Envelope Distort</b>: striped type warped into a flag</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-mesh.png" alt="Gradient Mesh: three softly shaded purple, pink and cyan spheres on a dark background" width="100%">
  <p align="center"><sub><b>Gradient Mesh</b>: shaded spheres</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/art-pathfinder.png" alt="Pathfinder: a purple gradient crescent moon and three orange stars on a peach background" width="100%">
  <p align="center"><sub><b>Pathfinder</b>: a crescent and stars from exact booleans</sub></p>
</td>
</tr>
</table>

## Why Jonzier

- **Familiar.** Illustrator's layout, tools, menus, panels and shortcuts: the Pen, Direct Selection,
  Pathfinder, Smart Guides, Appearance, Swatches, Layers and more. You already know how to use it.
- **Fast.** Multithreaded SIMD rendering off the UI thread. 20,000 shapes render in about 27 ms at
  full retina resolution while the interface stays at 120 fps.
- **Robust.** Exact curve booleans (no "cannot perform operation"), unlimited undo via structural
  sharing, and property-tested file round trips.
- **Open.** A documented native format (`.jonzier`, JSON), first-class SVG, PDF (and
  PDF-compatible `.ai`) import and export, PNG/JPEG/WebP export, Export for Screens, and SVGZ,
  templates, GIF, TIFF and BMP on open.
- **Agent-native.** Every menu item, tool gesture, panel and dialog can be driven over a JSON
  control channel and an **MCP server**, so agents can draw, edit and export the
  way a person does.
- **Everywhere.** One codebase for the desktop apps and the same UI in the browser.

## Quick start

```sh
cargo run --release -p jonzier                          # desktop app
cargo run --release -p jonzier -- examples/dusk-poster.jonzier
cargo run --release -p jonzier -- --control 7979        # + JSON control channel
cargo run --release -p jonzier-cli -- mcp               # MCP server (stdio)
cargo run --release -p jonzier-cli -- run --in examples/ribbons.jonzier --export out.pdf   # headless batch
cargo run --release -p jonzier-cli -- bench examples/neon-drive.jonzier                   # render timing
cargo xtask bundle                                        # dist/Jonzier.app (macOS)
cd apps/jonzier-web && trunk build --release            # web build → dist/web
cargo xtask ci                                            # fmt, clippy, tests, layering, wasm, vendor names
```

Japanese fonts come from [hertjo/extra-fonts](https://github.com/hertjo/extra-fonts), an optional
build input (releases always use it): `EXTRA_FONTS_DIR="$PWD/../extra-fonts" cargo run --release -p jonzier` (an absolute path).
Without it, Japanese text uses the installed system fonts. See [`docs/development.md`](docs/development.md#fonts-extra-fonts-optional-build-input).

On laptops with two graphics processors, Jonzier uses the power-saving (integrated) one by default.
To use the discrete one, choose **Preferences › Performance › Graphics Processor › High Performance**
and restart, or start the app with `WGPU_POWER_PREF=high` (see [`docs/development.md`](docs/development.md#desktop-graphics-processor)).

### Use it from agents

Register the MCP server with your MCP client:

```sh
mcp add jonzier -- /path/to/jonzier-cli mcp
```

The details are in [`docs/mcp.md`](docs/mcp.md) and [`docs/control-protocol.md`](docs/control-protocol.md).

## Status

Jonzier is under active development. [**ROADMAP.md**](ROADMAP.md) covers what ships today, the
milestones, and honest time-to-parity estimates.

**Where we are (2026-10-06):** roughly 69–75% of Illustrator's features exist and work, and about 40–55% of
"a power user can't tell the difference". Everyday vector illustration is close to usable: drawing and path tools,
Pathfinder and Shape Builder, paint, gradients, appearance and transparency, type with styles and threading, and
files (SVG, PDF and PDF-compatible `.ai` with PDF/X, EPS, DXF, EMF/WMF, raster formats and PSD, Print, Package). The scores are
self-assessed, so the [honest assessment](ROADMAP.md#honest-assessment-2026-10-05) explains how far to trust them.

**What's missing:**
- 3D and Materials;
- the Photoshop-style raster effects (Effect Gallery);
- CJK composition for vertical type (vertical type itself has initial support, with a Japanese interface);
- Variables and scripting;
- an interaction-fidelity pass covering every tool's modifiers and small behaviours;
- packaging for Windows and Linux.

**Where we're going:** next is the interaction-fidelity pass alongside the raster-effects package, then 3D and
advanced type, then hardening and packaging for 1.0. The prioritized list is in
[Where we're lacking](ROADMAP.md#where-were-lacking-in-priority-order).

**Workspace:** `crates/{geom, color, doc, pathops, text, effects, trace, brush, render, svg, pdf, eps, cad, metafile, format, tools, engine, ui-egui, mcp, testkit}`
and `apps/{jonzier, jonzier-cli, jonzier-web}`. The egui frontend is its own crate, so
the UI can be swapped without touching the engine.

Agent and contributor rules (clean-room, the asset policy, no panics in shipped code, quality gates) are in
[`AGENTS.md`](AGENTS.md); [`docs/development.md`](docs/development.md#robustness-jonzier-never-crashes)
explains how Jonzier avoids crashing, and [`docs/releasing.md`](docs/releasing.md) how releases are built,
signed and published. Every bundled asset is listed with its licence in [`ASSETS.md`](ASSETS.md).

## The sibling apps

Jonzier is one of the **sibling apps**: free, open-source creative tools from the
[Jonzier](https://github.com/hertjo/jonzier) team, each written from scratch in Rust and each able to
stand on its own.

| | App | What it's for | Code | Learn more |
|:-:|---|---|---|---|
| <img src="https://raw.githubusercontent.com/hertjo/photoapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.photoapp.png" alt="" width="32" height="32"> | **PhotoApp** | Image editing: layers, masks, type and real PSD files | [GitHub](https://github.com/hertjo/photoapp) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/jonzier/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.jonzier.png" alt="" width="32" height="32"> | **Jonzier** | **Vector illustration · you are here** | [GitHub](https://github.com/hertjo/jonzier) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/filmapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.filmapp.png" alt="" width="32" height="32"> | **FilmApp** | Video editing, color and sound | [GitHub](https://github.com/hertjo/filmapp) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/lightapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.lightapp.png" alt="" width="32" height="32"> | **LightApp** | Photo library and raw development | [GitHub](https://github.com/hertjo/lightapp) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/pdfapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.pdfapp.png" alt="" width="32" height="32"> | **PdfApp** | Reading, organizing and protecting PDFs | [GitHub](https://github.com/hertjo/pdfapp) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/effectapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.effectapp.png" alt="" width="32" height="32"> | **EffectApp** | Motion graphics and visual effects | [GitHub](https://github.com/hertjo/effectapp) | [Website](https://github.com/hertjo/jonzier) |
| <img src="https://raw.githubusercontent.com/hertjo/designapp/main/assets/app-icon/hicolor/64x64/apps/app.jonzier.designapp.png" alt="" width="32" height="32"> | **DesignApp** | Page layout and publishing | [GitHub](https://github.com/hertjo/designapp) | [Website](https://github.com/hertjo/jonzier) |

And [**Jonzier**](https://github.com/hertjo/jonzier) itself, our AI image and video studio for artists who want real control.

<br>

<p align="center">
  <a href="https://github.com/hertjo/jonzier"><img alt="Join the Jonzier community on GitHub" src="https://img.shields.io/badge/Join%20us%20on%20GitHub-5865F2?style=for-the-badge&logo=github&logoColor=white" height="40"></a>
</p>

<h3 align="center">Come make things with us</h3>

<p align="center">
  Our GitHub is where artists of every kind hang out: people who paint, shoot, draw, cut film,
  set type, and people still figuring out what they like to make. Share what you're working on,
  ask for help, tell us what's broken, or tell us what you wish these tools could do.
  Whatever your medium and however long you've been at it, you're welcome here.
</p>

<p align="center">
  <a href="https://github.com/hertjo/jonzier"><b>github.com/hertjo/jonzier</b></a> ·
  <a href="https://github.com/hertjo/jonzier">github.com/hertjo/jonzier</a> ·
  <a href="https://github.com/hertjo/jonzier">The sibling apps</a> ·
  <a href="https://github.com/hertjo/jonzier">Jonzier</a>
</p>

## License and credits

Jonzier is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Copyright (c) 2026 Johannes Herter and the Jonzier contributors. Required notices are in [NOTICE](NOTICE).

Bundled fonts, icons, images and other assets keep their own open licenses; each one is listed
with its author, source and license in [ASSETS.md](ASSETS.md). Release builds also embed the
Japanese fonts of [extra-fonts](https://github.com/hertjo/extra-fonts/blob/main/ATTRIBUTION.md)
(SIL Open Font License 1.1).

The app icon (an engraved dragon on Jonzier red, `#e8573f`) is the owner's original artwork; its
palette and files are in [`assets/app-icon/`](assets/app-icon/README.md).

The Jonzier name, wordmark and logos in [`docs/brand/`](docs/brand/) are trademarks of the
Johannes Herter and are not covered by this license. They may be used only unmodified, and only as
part of this repository and Jonzier, under [`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt).
Forks and modified versions must remove them.

<sub>Adobe, Photoshop, Illustrator, Premiere Pro, Lightroom, Acrobat, After Effects and InDesign are trademarks or registered trademarks of Adobe Inc. in the United States and/or other countries. Jonzier is an independent, open-source project and is not affiliated with, sponsored by or endorsed by Adobe Inc.; these names are used only to describe the workflows it is compatible with.</sub>

<p align="center">
  <a href="https://github.com/hertjo/jonzier"><img alt="Jonzier" src="docs/brand/jonzier-mark.svg" width="28"></a><br>
  <sub>Made by the <a href="https://github.com/hertjo/jonzier">Jonzier</a> team and community.</sub>
</p>
