<p><a href="docs/images/readme-banner.svg"><img src="docs/images/readme-banner.png" alt="Splinx: linked Hopf fibers, a branching cobordism with a computed heat field, an Enneper minimal surface, and the trefoil T(2,3) on a torus, with their corresponding LaTeX formulas" width="100%"></a></p>

<p align="center"><b>A vector illustration app for mathematical figures, written in Rust.</b><br>
Draw by hand, script it from Python, or drive it from an agent: one engine, vector PDFs out.</p>

<p align="center">
<a href="#quick-start">Build from source</a> &nbsp; / &nbsp;
<a href="#figures-from-python">Python</a> &nbsp; / &nbsp;
<a href="#made-in-splinx">Made in Splinx</a> &nbsp; / &nbsp;
<a href="#from-our-talks">Animations</a> &nbsp; / &nbsp;
<a href="#status">Status</a>
</p>

<p><img src="docs/images/splinx-build.webp" alt="Splinx logo drawing animation" width="100%"></p>

<table>
<tr>
<td width="33%" valign="top"><h3>Draw by hand</h3><p>Pen, Direct Selection, Pathfinder, Appearance, Layers and live effects.</p><a href="#the-editor">The editor</a></td>
<td width="34%" valign="top"><h3>Figures from Python</h3><p>Plots, charts, 3D surfaces and LaTeX labels, exported as vector PDFs.</p><a href="#figures-from-python">Drawing API and examples</a></td>
<td width="33%" valign="top"><h3>Automate</h3><p>Every tool and menu item is a command. Run it through JSON, MCP or a headless engine.</p><a href="#automation">Control channels</a></td>
</tr>
</table>

<details>
<summary>About the engine and supported platforms</summary>

Splinx is a desktop vector editor with the workflow of a professional illustration app (Pen, Direct Selection,
Pathfinder, Appearance, Layers, live effects) and an engine built to be scripted. Every menu item and tool is a
command, every command can be sent over a JSON control channel, and a headless engine renders without a window.
On top of that sits [`clients/python`](clients/python), a figure-drawing package for papers, slides and
animations: LaTeX labels as glyph outlines, plots, charts, 3D surfaces and layout checks that report problems as
text.

It runs on macOS, Windows and Linux.

</details>

## Packs

<p align="center"><img src="docs/images/readme-packs.webp" alt="A grid of tiles, one per pack of the Python package, each with a small animation drawn by Splinx: a Bézier curve being edited (Core), an equation whose glyphs fly into its expansion (Animation), a Maurer rose drawing its chords on a polar grid (Plots), a triangle constructed with its circumcircle, incircle, angle marks and Euler line while a vertex glides (Geometry), a turning Klein bottle (3D), a random walk on a graph laid out anew beside the code typing it (Computer science), a flow along stream lines (Physics), the Diels–Alder scheme of cyclopentadiene and maleic anhydride unfolding into 3D, the diene's HOMO and the dienophile's LUMO blooming as lobes on the reactants and the two new bonds lighting up in the bridged adduct (Chemistry) and HIV-1 protease growing as a cartoon, its two chains in two blues, then turning with the drug indinavir in its pocket (Protein structures)" width="100%"></p>

## Made in Splinx

### The Alexander horned sphere

<p align="center"><img src="docs/images/alexander-horned-sphere.webp" alt="The Alexander horned sphere: a wireframe ball grows horns that clasp recursively; the camera zooms into the clasps while the grid fills with a shaded blue surface; a formula block sits top right" width="100%"></p>

### A neural network at work

<p align="center"><img src="docs/images/network-forward-pass.webp" alt="A trained 784–128–10 network classifying three handwritten digits: the pixels of each digit flow into the 784 inputs, the weighted sums and ReLU of one hidden unit are tabulated beside the network, the hidden units light up and move the digit through a 2D view of the hidden space, and the ten outputs pick the digit" width="100%"></p>

## From our talks

Animations from lecture and seminar slides, each drawn frame by frame with Splinx from a short Python script.

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-ode-vs-sde-3d.webp" alt="ODE vs SDE in 3D: the same noise carried to the data by smooth probability-flow paths and by jittery SDE paths" width="100%">
  <p><b>ODE vs SDE in 3D</b><br><sub>the same noise carried to the data by smooth probability-flow paths and by jittery SDE paths</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-fibration.webp" alt="A torus fibration: as b travels around the base circle, its fibre sweeps around the torus" width="100%">
  <p><b>A torus fibration</b><br><sub>as b travels around the base circle, its fibre sweeps around the torus</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-calabi-yau-quintic.webp" alt="A Calabi–Yau slice: a turning view of z₁⁵ + z₂⁵ = 1 with one sheet and its wedge highlighted" width="100%">
  <p><b>A Calabi–Yau slice</b><br><sub>a turning view of z₁⁵ + z₂⁵ = 1 with one sheet and its wedge highlighted</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-flow-matching-field.webp" alt="Flow matching: a vector field over its speed pulls a cloud of points into three targets as t → 1" width="100%">
  <p><b>Flow matching</b><br><sub>a vector field over its speed pulls a cloud of points into three targets as t → 1</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-relu-regions.webp" alt="ReLU networks cut the plane: deeper networks split the input into more linear pieces, up to 881 regions" width="100%">
  <p><b>ReLU networks cut the plane</b><br><sub>deeper networks split the input into more linear pieces, up to 881 regions</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-network-to-blocks.webp" alt="A network of networks: a computation graph built from ReLU blocks with identity paths collapses into a block diagram" width="100%">
  <p><b>A network of networks</b><br><sub>a computation graph built from ReLU blocks with identity paths collapses into a block diagram</sub></p>
</td>
</tr>
</table>

<details>
<summary><b>Diffusion and transport</b> — 4 more animations</summary>

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-bridge-density-3d.webp" alt="Diffusion bridge density: from sharp degraded peaks through a blur to the clean data distribution" width="100%">
  <p><b>Diffusion bridge density</b><br><sub>from sharp degraded peaks through a blur to the clean data distribution</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-bridge-paths-3d.webp" alt="Bridge paths in space-time: hundreds of random paths from degraded samples at t = 1 to restored ones at t = 0" width="100%">
  <p><b>Bridge paths in space-time</b><br><sub>hundreds of random paths from degraded samples at t = 1 to restored ones at t = 0</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-schrodinger-bridge.webp" alt="Schrödinger bridge: free diffusion from two peaks, and the most likely paths that end at an observed distribution" width="100%">
  <p><b>Schrödinger bridge</b><br><sub>free diffusion from two peaks, and the most likely paths that end at an observed distribution</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-langevin.webp" alt="Langevin dynamics: particles spread from one corner over the peaks of a density landscape" width="100%">
  <p><b>Langevin dynamics</b><br><sub>particles spread from one corner over the peaks of a density landscape</sub></p>
</td>
</tr>
</table>

</details>

<details>
<summary><b>Geometry and topology</b> — 4 more animations</summary>

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-degeneration.webp" alt="A degenerating torus: a vanishing cycle shrinks until the torus fibre pinches into a node" width="100%">
  <p><b>A degenerating torus</b><br><sub>a vanishing cycle shrinks until the torus fibre pinches into a node</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-vanishing-paths.webp" alt="Vanishing paths: three paths to the critical values lift to three loops on a punctured torus" width="100%">
  <p><b>Vanishing paths</b><br><sub>three paths to the critical values lift to three loops on a punctured torus</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-duoprism-flow.webp" alt="Flow in a duoprism: streamlines inside a 3D projection of the 4D duoprism triangle × triangle" width="100%">
  <p><b>Flow in a duoprism</b><br><sub>streamlines inside a 3D projection of the 4D duoprism triangle × triangle</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-flow-grid.webp" alt="The flow of an ODE: a square grid bent by a swirling vector field: space warps but never tears or folds" width="100%">
  <p><b>The flow of an ODE</b><br><sub>a square grid bent by a swirling vector field: space warps but never tears or folds</sub></p>
</td>
</tr>
</table>

</details>

<details>
<summary><b>Fields and numerical methods</b> — 4 more animations</summary>

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-eddy-field.webp" alt="An eddy field: particles swirl through a divergence-free field beside a map of its curl" width="100%">
  <p><b>An eddy field</b><br><sub>particles swirl through a divergence-free field beside a map of its curl</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-burgers-shock.webp" alt="Burgers' equation: a smooth bump steepens into a shock, with its characteristics" width="100%">
  <p><b>Burgers' equation</b><br><sub>a smooth bump steepens into a shock, with its characteristics</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-shock-rarefaction-3d.webp" alt="Shock and rarefaction: the two solutions of the Riemann problem as turning space-time surfaces" width="100%">
  <p><b>Shock and rarefaction</b><br><sub>the two solutions of the Riemann problem as turning space-time surfaces</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-rk-stability-3d.webp" alt="Stability of time steppers: Euler, trapezoidal and RK4 stability surfaces as the time step grows" width="100%">
  <p><b>Stability of time steppers</b><br><sub>Euler, trapezoidal and RK4 stability surfaces as the time step grows</sub></p>
</td>
</tr>
</table>

</details>

## Figures from Python

<p><img src="docs/images/fig-plot.png" alt="A damped oscillation with its envelope, a shaded band, sample points, a legend and a small heat map, all labels typeset in LaTeX" width="100%"></p>

<details>
<summary>Python source for the plot</summary>

```python
import numpy as np
from splinx import draw as sx

def figure():
    x = np.linspace(0, 4 * np.pi, 400)
    P = sx.Plot(46, 26, 250, 140, (0, 4 * np.pi), (-1.25, 1.25))
    P.frame(xt=[(k * np.pi, s) for k, s in enumerate(["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"])],
            yt="auto", xl="$t$", yl="$u(t)$")
    P.area(x, -np.exp(-x / 8), np.exp(-x / 8), "#A9C6DD", 45)
    P.line(x, np.exp(-x / 8) * np.cos(2 * x), "#0500b5", 1.4)

sx.single("damped", 440, 200, figure, check=True)    # figs/damped.pdf, plus a layout report
```

</details>

Each frame goes to a headless engine as one batched request, so a figure takes milliseconds, and
`frames(..., workers=N)` renders animations in parallel. Labels are real LaTeX (tectonic, cached), placed as
outlines, so the PDFs need no fonts.

<table>
<tr>
<td width="50%" valign="top">
<h3>Charts</h3>
<img src="docs/images/fig-charts.png" alt="Grouped bars with value labels and a legend, a rotating vector field, a heat map with values and a colour bar, and bars on a cut y axis" width="100%">
<p>Bars with value labels placed for you (above, below, or inside when there's no room), grouped bars, quiver plots,
vector heat maps with values in contrasting ink, colour bars, round tick values (<code>yt="auto"</code>) and cut y axes.</p>
</td>
<td width="50%" valign="top">
<h3>3D surfaces with hidden lines</h3>
<img src="docs/images/fig-surface.png" alt="Two views of a shaded surface with a white mesh and a curve on it; the parts of the curve and mesh behind the bump are hidden" width="100%">
<p><code>sx.Scene3D</code> rasterizes shaded surfaces into a z-buffer but keeps mesh lines, curves and the axis box as vector
paths, cut where they're hidden. Axis labels move clear of their edges at any angle.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<h3>Gaussian splats</h3>
<img src="docs/images/fig-splats.png" alt="Left: two interleaved moons and a blob fitted by fourteen Gaussians, drawn as stacked translucent ellipses with their one-sigma outlines over the data points. Right: elongated soft splats along a trefoil torus knot in a 3D box, oriented along the curve, with a soft shadow on the floor" width="100%">
<p><code>sx.splats</code> draws anisotropic 2D Gaussians as vector contour stacks (layer opacities solved so every ring shows the
Gaussian's alpha, so they stay vector in PDF and SVG) or as a soft raster; <code>Scene3D.splats</code> projects 3D Gaussians
with the camera and draws them far to near.</p>
</td>
<td width="50%" valign="top">
<h3>Light and dark</h3>
<img src="docs/images/fig-themes.png" alt="The same three curves on a white background and on a dark background with lighter colours" width="100%">
<p><code>sx.Palette</code> maps named colours to light and dark variants, and <code>doc(..., svg=True)</code> writes SVGs whose colours
are <code>var(--c-name)</code> and whose ink is <code>currentColor</code>, so one file follows a web page's theme.</p>
</td>
</tr>
</table>

<details>
<summary>Gaussian splat example</summary>

```python
sx.splats(means, covs, colors, opacity=0.8, outline=True)          # (n, 2) pt, (n, 2, 2) pt², hex colours
S = sx.Scene3D(232, 196, -58, 30, box=((-1.5, 1.5), (-1.5, 1.5), (-0.7, 0.7)))
S.splats(means3d, covs3d, colors, style="soft")                    # projected Σ₂ = J Σ₃ Jᵀ, z-buffered
```

</details>

### Animation

One `scene(t)` exports as PDF frames, an MP4, or a web player. Cameras orbit or follow smooth key-frame paths;
`fit="sphere"` keeps the scale fixed while the camera moves.

<p align="center"><img src="docs/images/fig-orbit.webp" alt="The camera orbits the surface while the bump in the middle rises and falls" width="60%"></p>

### Transitions

<p><img src="docs/images/fig-fourier-portrait.webp" alt="A profile portrait drawn as one line by 1,601 rotating vectors: a Fourier series grows term by term, the formula making room for each new term as its vector appears, then the vectors turn, the terms slide together into a single sum, the sum is truncated to N terms while the spectrum of the coefficients and a shrinking error counter show the drawing sharpen, the error turns into Parseval's identity, then every vector draws the full portrait with a magnified view of the tip, a slow-motion close-up of the smallest vectors at the tip and a camera flight, and the series ends as its limit" width="100%"></p>

<p><img src="docs/images/fig-transitions.webp" alt="Euler's formula built up with transitions: the formula is written with its cosine and sine parts coloured and braced, a point turns around the unit circle while its sine is traced beside it and the view zooms in and out, the formula morphs glyph by glyph to e to the i pi equals minus one and then to e to the i pi plus one equals zero, which is circled, and the complex plane turns" width="100%"></p>

### Slides

`sx.slide()` marks where a slide begins; one script then gives the talk four ways: an offline HTML presentation
(`a.web(slides=True)`: arrow keys, PageUp/PageDown for presenter remotes, full screen, progress dots, `?slide=3`), a
PDF with a page per slide (`a.keyframes()`), the frames and `\janim` call for a Beamer deck (`a.beamer("figs")`), and
the app's Present mode (View › Present, F5). Without the app: `python -m splinx slides talk.py --html --pdf --beamer
figs`. Slides marked `loop=True` repeat while they are shown. Example:
[`examples/anim/slides.py`](clients/python/examples/anim/slides.py); details in the
[package README](clients/python/README.md#slides-and-presentations).

### Decks

`sx.deck` makes the whole lecture deck around those figures. `python -m splinx deck new talk --title … --presenter …
--logo lab.svg --palette infer` writes a ready-to-build Beamer project with a lecture theme (`beamerthemesplinx.sty`:
band or rule frame titles, numbered theorem cards, a full-proof layout, a closing figure and a thanks slide, logos,
footers, light or dark, every setting a key) and a sample animation. `python -m splinx deck build talk` makes the PDF,
the handout, a web deck (vector slides, animations as video) and a single offline HTML file. Palettes are derived in
OKLab with WCAG contrast checks: from one colour, from an organisation's brand colours
(`python -m splinx deck palette --brand … --colors …` prints a table and draws a swatch card), from logo images, or by
name. The same palette colours the figures (`sx.deck.use`) and the HTML presentations
(`a.web(slides=True, deck="talk")`). Details are in the [package README](clients/python/README.md#decks-palettes).

In the app, File › Open Deck… (or opening the deck's folder or its built PDF) shows it in the Deck view: a thumbnail
strip and the slide large, → / Space to click through (animations play in place up to each stop), F5 to present,
and E to edit on the spot: an animation's script opens in the Script panel, a text slide's frame in a LaTeX editor
beside the slide. Saving rebuilds the PDF in the background and only the changed slides redraw.

<details>
<summary>Checking a layout without looking at it</summary>

`check=True` reports layout problems as short text, each naming the script line that drew the items:

```
check legend_bug: 3 issues
  overlap: text 'I$^2$SB' and 'conditional diffusion (Pale…' overlap by 4.5 pt (figs.py:42; figs.py:42)
  crossed: text '$f(x)$' is crossed by a line (figs.py:57; line figs.py:51)
  tiny: 7 labels are below 4.5 pt as shown, smallest 3.4 pt: 'I$^2$SB' (figs.py:42)
```

Unchanged animation frames are skipped (`INCREMENTAL`), `sx.sheet()` puts the first, middle and last frame on one
small PNG, and `sx.help()` prints the whole API on one screen. The package is documented in
[`clients/python/README.md`](clients/python/README.md); every image in this README comes from
[`clients/python/examples/readme_figures.py`](clients/python/examples/readme_figures.py).

</details>

## The editor

Pathfinder booleans on exact curves, gradients, live Blends, Repeat, Envelope Distort and live effects, all
editable afterwards, and all reachable from scripts:

<p align="center"><img src="docs/images/fig-vector.png" alt="A Venn diagram whose lens is an exact Pathfinder intersection with a gradient, a radial Repeat of one petal, a 12-step Blend between two curves, and striped bands warped into a flag with a drop shadow" width="100%"></p>

- **Drawing:** Pen, Curvature, Pencil, shapes, Shape Builder, Width tool, brushes, symbols, Perspective Grid.
- **Paint:** swatches, gradients (linear, radial, freeform), Gradient Mesh, Appearance with several fills and
  strokes, transparency and blend modes, live effects (shadows, glows, warps, Roughen, Pathfinder effects).
- **Type:** point, area and path type, character and paragraph styles, threading, OpenType features.
- **Files:** the native `.splinx` format (JSON), SVG, PDF (with PDF/X) and PDF-compatible `.ai`, EPS, DXF,
  EMF/WMF, PSD, PNG/JPEG/WebP/TIFF, Export for Screens, Print and Package.
- **Robust:** unlimited undo with structural sharing, no panics in shipped code (every entry point rolls back
  on a bug), fuzzed importers and property-tested file round trips.
- **Fast:** multithreaded SIMD rendering off the UI thread; 20,000 shapes render in about 27 ms at retina
  resolution.

### Live equations

<p align="center"><img src="docs/images/live-equations.webp" alt="A Klein bottle coloured by a heat kernel with LaTeX annotations in Splinx: a label is double-clicked and edited inline, a typo shows a LaTeX error and is fixed, the title&#39;s size and colour change in the Inspector, a macro is added in Equation Settings and used in a label, a font switch re-typesets every equation, and the heat-kernel expansion is written as an aligned equation in the Edit Equation window with its live preview beside the source" width="100%"></p>

### Agent panel

Chat with a coding agent beside the canvas (⌘E or Window › Agent): Claude Code or Codex through their Agent Client
Protocol adapters, or any ACP command, with their own logins. The agent reads the document and, after you approve
each change, edits it live through Splinx's own MCP tools. Answers render as Markdown with typeset math and
coloured code, tool calls show as cards with diffs, `!command` runs a shell command in a terminal block, and past
chats are kept. Details: [docs/development.md › Agent panel](docs/development.md#agent-panel).

<p align="center"><img src="docs/images/agent-panel.gif" alt="The Agent panel beside the canvas: a request to make the selected star a warm sunset gradient is typed with an @selection chip, Claude Code looks up Splinx's tools, asks to run Set paint with its parameters shown, is allowed once, the star turns into a purple-to-gold gradient and the agent sums up what it did" width="100%"></p>

### Click to source

<p align="center"><img src="docs/images/click-to-source.webp" alt="A Maurer rose drawn by a script in the Script panel: clicking a dot, the rose, the walk, the label and the backdrop on the canvas highlights the script lines that drew them, then moving the cursor down the code outlines on the canvas the shapes each line drew, with the gutter counting them" width="100%"></p>

<details>
<summary>More figures in the editor — six screenshots</summary>

Figures from talk slides open in the editor as ordinary vector art: every curve, label and surface patch can be selected and edited.

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/app-nodal.png" alt="The conic xy = ε as a wireframe, its vanishing cycle shrinking as ε → 0" width="100%">
  <p align="center"><sub>The conic xy = ε as a wireframe, its vanishing cycle shrinking as ε → 0</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/app-score3d.png" alt="A two-peaked density with its score field ∇log q on the floor" width="100%">
  <p align="center"><sub>A two-peaked density with its score field ∇log q on the floor</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/app-curl3d.png" alt="The curl magnitude of a 2D velocity field as a shaded surface" width="100%">
  <p align="center"><sub>The curl magnitude of a 2D velocity field as a shaded surface</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/app-growth.png" alt="Great circles cut the sphere of classifier parameters into one cell per labelling" width="100%">
  <p align="center"><sub>Great circles cut the sphere of classifier parameters into one cell per labelling</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/app-tube.png" alt="Schrödinger-bridge sample paths filling a Gaussian band between two endpoints" width="100%">
  <p align="center"><sub>Schrödinger-bridge sample paths filling a Gaussian band between two endpoints</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/app-dynamics.png" alt="A paper figure: particles on a simplex, hitting times with streamlines, posterior mass" width="100%">
  <p align="center"><sub>A paper figure: particles on a simplex, hitting times with streamlines, posterior mass</sub></p>
</td>
</tr>
</table>

</details>

<details>
<summary><b>Image Trace</b> — a whiteboard photo and a flat-colour landscape, traced</summary>

<p align="center"><img src="docs/images/trace-whiteboard.png" alt="A photo of a whiteboard full of marker maths next to its Image Trace result: a white board with clean vector strokes in the ink colours; below, a zoomed formula in pixels and as vector paths" width="100%"></p>

<p align="center"><img src="docs/images/trace-landscape.png" alt="A flat-colour landscape next to its Image Trace result with smooth layered silhouettes; below, a pine tip zoomed in pixels and as vector paths" width="100%"></p>

</details>

## Quick start

```sh
cargo run --release -p splinx                     # desktop app
cargo run --release -p splinx -- --control 7979        # with the JSON control channel
cargo build --release -p splinx-cli               # headless server, MCP, batch tools
cargo xtask bundle                               # dist/Splinx.app (macOS)
cargo xtask ci                                   # fmt, clippy, tests, layering, wasm
```

Run the Python figure examples:

```sh
cd clients/python
uv run --no-project --with numpy --with pillow python examples/readme_figures.py
```

The Python package finds `splinx-cli` through `$SPLINX_CLI`, the PATH, or this repository's `target/` folder.
LaTeX labels need `tectonic` and `pdftocairo`; MP4 export needs `ffmpeg`. Build options (fonts, graphics
processor) are in [`docs/development.md`](docs/development.md).

**Storage:** Splinx keeps what it can make again (LaTeX labels, molecules, proteins) in the platform's cache folder
(`~/Library/Caches/Splinx`, `%LOCALAPPDATA%\Splinx\cache`, `~/.cache/splinx`; `$SPLINX_CACHE_DIR` moves it).
What it stores where: [`docs/storage.md`](docs/storage.md).

## Automation

| Interface | Usage |
|---|---|
| control channel | `splinx --control 7979`: JSON lines on `127.0.0.1:7979` reach every command, plus screenshots and renders ([`docs/control-protocol.md`](docs/control-protocol.md)) |
| batch | `{"method": "batch", "params": {"calls": [...]}}` runs up to 100,000 calls in one request, each rolled back on its own if it fails |
| appearance on create | shapes take `appearance: {fill, stroke, width, dash, opacity}` in the same call: no selection, no paint state |
| headless server | `splinx-cli serve --stdio` or `--port N`: the engine without a window (0.03 ms per request), one isolated session per connection |
| MCP | `splinx-cli mcp`: the same commands as MCP tools ([`docs/mcp.md`](docs/mcp.md)) |
| batch CLI | `splinx-cli run --in file.splinx --cmd ... --export out.pdf`, `convert`, `info`, `bench`, `perf` |

## Status

In active development. [`ROADMAP.md`](ROADMAP.md) tracks what works, what's missing and what's next. Everyday
vector illustration is close to complete (drawing and path tools, Pathfinder and Shape Builder, paint, gradients,
appearance and transparency, type, files); missing are 3D and Materials in the editor, the raster effect gallery,
Variables, and a pass over every tool's small behaviours.

**Workspace:** `crates/{geom, color, doc, pathops, text, effects, trace, brush, render, svg, pdf, eps, cad,
metafile, format, tools, engine, ui-egui, mcp, testkit}`, `apps/{splinx, splinx-cli, splinx-web}` and
`clients/python`. Contributor rules (clean-room, assets, no panics, quality gates) are in
[`AGENTS.md`](AGENTS.md); every bundled asset is listed with its licence in [`ASSETS.md`](ASSETS.md).

## License

MIT ([LICENSE-MIT](LICENSE-MIT)). Copyright (c) 2026 Johannes Herter. Bundled assets keep their own open licences,
listed in [ASSETS.md](ASSETS.md) and [NOTICE](NOTICE).

<sub>Adobe and Illustrator are trademarks or registered trademarks of Adobe Inc. Splinx is an independent
project, not affiliated with or endorsed by Adobe Inc.; the names describe the workflow it follows.</sub>
