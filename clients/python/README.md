# splinx (Python)

Draw figures with Splinx from Python: a client for the control protocol and a drawing API.

```python
import numpy as np
from splinx import draw as sx

sx.OUT = "figs"

def frame(k):
    x = np.linspace(0, 1, 400)
    sx.poly(np.c_[20 + 260 * x, 80 - 40 * np.sin(6 * x + k / 4)], stroke="#0500b5", width=1.5, fill=None)
    sx.tex(rf"$t = {k / 24:.2f}$", 20, 20, 9)

sx.frames("wave", 24, 300, 160, frame, workers=4)   # figs/wave-1.pdf … wave-24.pdf
```

## How it talks to Splinx

- `Session()` starts `splinx-cli serve --stdio`: a headless engine of its own (no window, no frame waits). It
  finds the binary through `$SPLINX_CLI`, the PATH, or this repository's `target/release` / `target/debug`.
- `Session.connect(7980)` talks to a running desktop app (`splinx --control 7980`) to watch a figure appear.
- Drawing calls are queued and sent as one `batch` per frame. Every shape carries its own `appearance`
  (fill, stroke, width, dash, opacity), so the engine keeps no selection or paint state.
- `frames(..., workers=N)` renders frames in N forked processes, each with its own engine.
- A failing call raises `SplinxError` with the command, its params and the line of your script that drew it.

The package is a core (`splinx.draw`: documents, shapes, look, LaTeX, layout) and packs — `splinx.anim`,
`splinx.plot`, `splinx.geo`, `splinx.three`, `splinx.cs`, `splinx.physics`, `splinx.chem` — whose names are all `sx.<name>` as well
but whose code is imported only when one of them is first used: `from splinx import draw as sx` takes about 3 ms of
its own (numpy, about 22 ms, comes first).

On a test figure (a curve, 300 dots, 12 circles, two LaTeX labels, 3 frames) the old helpers took 3.3 s through
the desktop app; this package takes 0.05 s headless, with pixel-identical PDFs.

## Running from the app (the Script panel)

The desktop app's Script tab (Window › Script) edits and runs a script with this package against the app itself:
press Run (⌘↩) and the figure appears in a document of the app. The app runs the first Python it finds that imports
numpy and Pillow (an active virtualenv, `~/.cache/splinx-venv`, uv, then `python3`; Preferences › Script Panel ›
Python Interpreter picks another, `uv` runs scripts through uv) with:

- `SPLINX_PORT`: its control port. `sx.session()` connects to it (`Session.connect(port)`) instead of starting a
  headless engine; this works from any shell too (`SPLINX_PORT=7980 python fig.py` draws in a running
  `splinx --control 7980`).
- `SPLINX_LIVE=1`: live mode (`sx.live()`). `sx.single` and `sx.doc` draw into the app's open document named after
  the figure, deleting what it held (its view and zoom stay), and leave it open without unsaved changes (the script and
  the PDF keep it, so quitting doesn't ask about it and Data Recovery keeps no copy), so each run updates the figure in
  place instead of opening another document; a new size replaces the document. The PDF is written as usual, and
  never skipped as unchanged. `sx.frames` still closes its frame documents.

In live mode `sx.tex` labels are live equations in the app (`equation.create`, with the outlines this package
typeset and its preamble): they keep their LaTeX source, so double-clicking one in the app edits it there, and Type ›
Equation Settings changes the font or macros of all of them at once. Outside live mode (headless runs, PDFs, frames)
labels are plain glyph outlines as before.

Every object a script draws in the app remembers the line of the script that drew it, and the script's lines
that called the code that drew it (`source` on its create request, see `docs/control-protocol.md`). A drawing
captured for a transition keeps the line that drew it first. Finding the line costs about 2 µs a shape (the
stack is walked with each file classified once). `SPLINX_SOURCE=1` sends sources from a headless engine too.

Errors and `sx.check()` reports name your script's lines (`failed at fig.py:12`, `(fig.py:42)`); the panel turns
them into links to those lines.

### Parameters

```python
k = sx.slider("k", 0, 1, default=0.5)          # number slider from 0 to 1 (step= optional)
waves = sx.slider("waves", 1, 12, default=3, step=1)  # int slider (an int step and int bounds)
grid = sx.checkbox("grid", True)               # on/off switch
curve = sx.param("curve", ["sin", "cos"])      # dropdown, the first option is the default
ink = sx.color("ink", "#3b5bdb")               # colour well
damping = sx.param("damping", 0.12, 0, 0.5)    # the general form: the kind follows the default
```

A parameter is its default, or the value `$SPLINX_PARAMS` gives it: a JSON object `{"waves": 5}` (or the path of
a JSON file holding one); `splinx.params.set_overrides({...})` does the same from Python. Values outside a slider's
range are clamped, ones of the wrong type ignored. From the Script panel the script reports what it declares
(`script.params`, one request before its next one) and the panel shows a Parameters strip with a control for each
(a slider with its value, a switch, a dropdown, a colour well); dragging one runs the script again with the new
value (at most ~10 runs a second), kept per script. Removing a declaration removes its control on the next clean
run; Reset goes back to the defaults.

## The drawing API

The names match the figure helpers it replaces, so a script ports by changing its import:

| | |
|---|---|
| documents | `doc(name, W, H)`, `single(name, W, H, draw)`, `frames(name, n, W, H, draw, workers=1)` |
| look | `paint(fill, stroke, weight, dash, cap)` sets the default; `style(**kw)` is a `with` block; every primitive takes `fill=`, `stroke=`, `width=`, `dash=`, `cap=`, `opacity=` |
| shapes | `poly(P, closed)`, `multi(paths)`, `circle(x, y, r)`, `rect(x, y, w, h)`, `dots(P, r, col)`, `arrow(a, b, both, bend, tip)`, `image(rgb, x, y, w, h, smooth=False)` |
| more shapes | `polygon(x, y, r, n)`, `star(x, y, r, n, inner)`, `ellipse(x, y, rx, ry)`, `arc(x, y, r, start, end)`, `sector(x, y, r, start, end, inner)`, `annulus(x, y, r, inner)`, `angle(vertex, a, b, r, label)` (degrees anticlockwise from 3 o'clock; a right angle gets a square) |
| text | `tex(latex, x, y, size, color, anchor, bg)` (glyph outlines through tectonic; `tex.set_preamble` for fonts and macros; live equations in the app in live mode), `texw(latex, size)` |
| graphs | `Graph(vertices, edges, x, y, w, h, layout, directed, labels)`: laid out `circular`, `spring` (forces), `tree` (levels from a root), `grid`, `shell`, `random` or by hand; callable, with `vertex(v)`, `edge(a, b)`, `pos` and `relayout(kind)` (morph between layouts with `Transform`) |
| code | `code(src, x, y, size, language="python", numbers=True, panel=True)`: source with syntax colours (one monospace LaTeX block; `THEME` colours by token kind), one shape per glyph when animated (`Type`, `Write`) |
| SVG art | `svg(path or text, x, y, w, h)`: a drawing function of an SVG's shapes (read by the engine's SVG import on its headless engine; fill, stroke, width, opacity kept; scaled into place), animatable like any drawing |
| booleans | `union(a, b, …)`, `intersection`, `difference` (the first minus the rest), `exclusion`: drawing functions of the exact result (the engine's Pathfinder on a headless engine of its own, cached by content), with the usual look keywords |
| matrices and tables | `matrix(rows, x, y, size, brackets)` (entries tagged: `entry(fn, i, j)` gives one, morphs pair them by position), `Table(rows, x, y, size, col_labels, row_labels, lines)` (callable; `grid`, `cell(i, j)`, `cells()`, `box(i, j)` to draw or animate its parts) |
| plots | `Plot(x0, y0, w, h, xlim, ylim)` with `frame`, `line`, `lines`, `steps`, `area`, `dots`, `heat`, `text`, `streamlines` (evenly spaced stream lines of a vector field), `complex_plane` (the plane with 1, 2 … and i, 2i … on its axes), `polar` (a polar grid), `implicit` (the curve f(x, y) = 0, marching squares); `legend`; `cmap` |
| number lines | `NumberLine(x0, y, length, (a, b), step, numbers, tip, vertical)`: callable (draws itself), `n2p(v)` / `p2n(p)` map numbers to points and back |
| handles | primitives return a `Pending`; `opacity(handle, pct)` changes a queued shape for free; `handle.id` sends the queue and returns the new object's id |

## Packs

The core (`splinx.draw`: documents, look, shapes, LaTeX, layout, annotations, the layout check, palettes,
parameters, SVG art) is extended by packs, subpackages whose names are all `sx.<name>` too and which load only when
one of their names is first used. `sx.help("<pack>")` prints a pack's sheet.

| pack | what | sections |
|---|---|---|
| `splinx.anim` | the timeline, transitions, morphs, camera moves, values that drive drawings; exports (PDF frames, MP4, GIF, WebP, a web player, the app's timeline) | [Animations](#animations-one-scene-three-exports), [Transitions](#transitions) and its subsections |
| `splinx.plot` | number lines, polar and complex planes, implicit curves, cut axes, colour bars, nice ticks, matrices and tables | [Charts](#charts), the drawing API table (plots, number lines, matrices and tables) |
| `splinx.geo` | regular polygons, stars, ellipses, arcs, sectors, rings, angle marks, exact booleans | the drawing API table (more shapes, booleans) |
| `splinx.three` | `Scene3D`: shaded surfaces and solids, hidden lines, camera paths and orbits; Gaussian splats | [3D surfaces](#3d-surfaces-with-hidden-lines), [Gaussian splats](#gaussian-splats) |
| `splinx.cs` | syntax-coloured code blocks, graphs (networks) with layouts | the drawing API table (code, graphs) |
| `splinx.physics` | vector fields, evenly spaced stream lines, a flow along them | [Flow along a vector field](#flow-along-a-vector-field) |
| `splinx.chem` | molecules by name, PubChem CID or SMILES; XYZ, SDF / MOL and PDB files; selections; 3D ball and stick, space filling, sticks, wireframe; molecular surfaces, .cube files and orbitals (hydrogen-like, Hückel); proteins from the PDB | [Chemistry](#chemistry) |
| `splinx.math` | `import splinx.math as sm` (or `sx.math`): adaptive function plots cut at poles, linear maps of the plane and space, eigenlines, animated matrices, complex analysis; dark lecture palette | [Math](#math) |

Every pack has short runnable demos in `examples/<pack>/`; [`examples/README.md`](examples/README.md) lists all
examples by pack.

## Checking a layout without looking at it

`sx.check(scale=1.0, min_pt=4.5, lines=True)` (inside a draw function), `single(..., check=True)` and
`frames(..., check=True)` report layout problems as short text, from what the drawing calls recorded:

```
check legend_bug: 4 issues
  overlap: text 'I$^2$SB' and 'conditional diffusion (Pale…' overlap by 4.5 pt (figs.py:42; figs.py:42)
  ...
  tiny: 7 labels are below 4.5 pt as shown, smallest 3.4 pt: 'I$^2$SB' (figs.py:42)
```

`overlap` (labels on labels), `off-canvas` (a label or image past an edge), `crossed` (a line or curve through a
label), `tiny` (labels below `min_pt` at the shown size `scale`, e.g. `0.6` for a figure shown at 60 %) and `empty`.
Every message names the script lines that drew the items. For animations each distinct issue is printed once with
the frames it occurs in (`[frames 3-5]`). Pass options as a dict: `check={"scale": 0.6}`.

## Redrawing only what changed, and looking at it cheaply

- **Incremental frames** (`sx.INCREMENTAL = True`, the default): each frame's queued drawing calls are hashed before
  anything is sent; a frame that hashes the same as when its PDF was written is skipped (the hash includes the
  package version and the engine binary). 72 frames: 14.2 s the first time, 0.1 s unchanged, 0.8 s with one frame
  changed. Frames that place images or read a result back are always drawn. Per call: `doc(..., incremental=False)`.
- **`sx.sheet(name, frames=None, dpi=60, cols=None)`**: one small PNG of chosen frames (default first, middle, last),
  each with a `frame k` header, saved as `<OUT>/<name>-sheet.png`. Far fewer tokens than opening the frames.
- **Quiet output**: one line per call (`wrote anim: 72 frames (1 drawn, 71 unchanged, 0.8s, 4 workers)`);
  `sx.QUIET = True` silences it.

## Text in ordinary fonts

`sx.text` sets text in any bundled or installed font (Manim's `Text`, beside `sx.tex` for LaTeX, Manim's
`MathTex`). The engine's own type engine lays it out (shaping, kerning, ligatures, fallback fonts for missing
glyphs) and it is drawn as glyph outlines. It therefore animates like LaTeX: `sx.Write` traces the glyphs,
`sx.FadeIn(…, lag=…)` and `sx.Type` go glyph by glyph, and `sx.Transform` pairs the same glyphs between two
texts (an anagram's letters fly to their new places).

```python
w = sx.text("Gradient flow", 20, 40, 18, "#ECE9FF", font="Inter", weight="semibold")   # → width; y = baseline
sx.text("caption", 240, 200, 11, anchor="center", valign="middle", font="Source Serif 4", italic=True)
b = sx.textbox("Gradient flow", 18, font="Inter")      # {w, h, ascent, descent}: measure, then place
sx.fonts(); sx.fonts("Inter")                          # families there are; one family's styles
sx.add_font("fonts/PressStart2P.ttf")                  # a font that isn't installed → ["Press Start 2P"]
```

- `weight` is "thin" … "black" or 100–900, matched to the family's nearest style, or pass `style=` with an exact
  style name. `italic=True` picks an italic style.
- `tracking` is in 1/1000 em. `features` takes OpenType features (`["smcp", "-liga"]`). `"\n"` starts a new line.
- `maxw` shrinks the text to fit, and `bg` puts a plate behind it.
- Metrics are the font's: `ascent` and `descent` are its line metrics, and `w` is the advance width. The layout
  check (`sx.check()`) sees the box.
- Inter, Source Serif 4, Source Sans 3 and JetBrains Mono are bundled; any installed family works too.
- A font that isn't installed: `sx.add_font(path)` takes a font file or a folder of them and returns the family
  names; `font=` also takes the path of a font file directly. It lasts for the process, nothing is installed.
- The layout comes from a headless engine of its own and is cached per string and style. Drawing the same label
  every frame then costs one path transform (a cached lookup takes about 1 µs; a new string takes ~5 ms, plus the
  engine's start once).

`examples/anim/plain_text.py`: a title written in Inter SemiBold, an anagram morph in Source Serif 4, a line typed
in JetBrains Mono.

## Help on one screen, and LaTeX that fails clearly

- `sx.help()` prints the core of the drawing API, its conventions, its gotchas and the list of packs in under 100
  lines; `sx.help("anim")` (or `"plot"`, `"geo"`, `"three"`, `"cs"`, `"physics"`, `"chem"`) prints one pack's sheet,
  `sx.help("all")` everything, `sx.help(obj)` one signature and docstring. A test keeps the sheets in step with
  `draw.__all__`.
- Labels escape `%` and `#` for you (a bare `%` used to cut the rest of a label off), and a label LaTeX can't
  typeset raises `LatexError: LaTeX can't typeset '$x^{2$': Missing } inserted` instead of a page of log.

## Palettes and theme-aware SVG

```python
pal = sx.Palette.load("design/palette.json")   # flat {name: hex}, or ink/paper + accents {name: {light, dark}}
sx.use_palette(pal)
with sx.doc("banner", 1500, 205, svg=True):    # banner.pdf and banner.svg
    sx.poly(P, stroke=pal.navy, width=1.5, fill=None)
```

In the SVG, palette colours become `style="fill:var(--c-navy)"` and the ink becomes `currentColor`, so a drawing
placed in a web page follows its light / dark theme. `pal.dark()` gives the dark values.

The house style agents work with (Preferences › Agent Style in the app, `style.json` in Splinx's support folder)
is readable too: `sx.style_profile()` has its `palette`, `backgrounds`, `fonts`, `avoid` and `rules`, and
`sx.Palette.profile()` its colours by name (`pal.navy`, `pal.night`). `$SPLINX_STYLE` (a file) or
`$SPLINX_SUPPORT_DIR` (a folder) picks another one.

## Animations: one scene, three exports

```python
def scene(t):                       # t in [0, 1): a loop
    sx.poly(curve(t), stroke="#0500b5", width=1.6, fill=None)

a = sx.Anim("wave", 300, 160, scene, duration=4, fps=30)
a.frames(workers=4)                 # wave-1.pdf … wave-120.pdf for slides
a.mp4(scale=2, workers=4)           # wave.mp4, rendered by the engine
a.web(keyframes=24)                 # wave.html + wave.json: a canvas player
a.gif(); a.webp(quality=80)         # wave.gif (one palette for all frames), wave.webp (lossy or lossless)
a.mov(); a.webm(); a.pngs()         # with an alpha channel: ProRes 4444, VP9 WebM, RGBA PNG frames
```

**Transparent video.** `a.mov()` writes ProRes 4444 with alpha (`yuva444p10le`, `profile="4444xq"` for the higher
rate), for laying an animation over footage in Final Cut, Premiere, Resolve or After Effects; `a.webm(crf=30)` writes
VP9 with alpha (`yuva420p`), which browsers play transparent in a `<video>`; `a.pngs()` writes RGBA PNG frames. They
are transparent unless `bg="#rrggbb"`, and a backdrop from `sx.background` is left out of a transparent export, so a
script can keep its dark preview background (`keep_background=True` keeps it). The app's Export dialog
offers them too ("ProRes 4444 with alpha", "WebM with alpha", transparent by default), as do `$SPLINX_EXPORT`
(`"format": "mov"|"webm"`) and `python -m splinx export script.py --format mov --out clip.mov`. Needs ffmpeg
(`prores_ks`, `libvpx-vp9`).

The web player records the drawing calls, not pixels: static shapes are stored once, shapes whose path keeps its
structure store only their numbers per key frame and are interpolated at the display's frame rate (24 key frames
play smoothly at 120 Hz), and opacity changes are interpolated too. It redraws at the device pixel ratio, pauses
off screen, and `wave.html?t=0.25` shows a single moment (a poster).

### The timeline in the Script panel

Run from the app's Script panel, an animation draws every frame into the app's document named after it
(`a.preview()`, which `frames()`, `mp4()` and `web()` call first there; at most 5400 frames, default `duration × fps`; a longer animation previews fewer frames over the same duration, its exports keep every frame)
and the panel keeps each one for its Timeline strip: play / pause, loop, a scrubber over the frames and the frame
counter with the time. Scrubbing shows that frame at once, without running the script again; a re-run (an edit, a
parameter) records the frames anew and stays on the moment shown. A script that only wants the timeline calls
`a.preview()` alone; outside the panel it does nothing. A sequence (see Transitions) previews the same way and
also sends its segments (`segments: [{label, start, end}]` in `script.timeline.begin`), which the strip shows as
labelled spans under the scrubber (click one to see where it starts); while a morph runs its
glyphs are paths, and at rest its labels are live equations again.

**Quick previews.** To check a layout fast, `SPLINX_QUICK=1` in the environment (or `sx.quick()` in the script)
makes `a.preview()` record only every 3rd moment over the same duration, so the timeline plays in real time but
choppier. Rasters (domain colourings, the Riemann sphere, `Scene3D` images) are drawn at half resolution, and the
script's own exports (`mp4()`, `gif()`, `web()`, …) write nothing. The timeline's spans are labelled "quick" and
`script.timeline.begin` gets `quick: {stride, scale, full_frames}`. `SPLINX_QUICK=4` sets the stride,
`SPLINX_QUICK=stride=4,scale=0.25` both, and `sx.quick(False)` turns it off. When the layout is right, run once
without it.

### Checking an animation without the app

`python -m splinx render` runs an animation script as it is on a headless engine (it never connects to a running
app) and writes chosen frames as PNGs and/or one contact sheet of them, labelled with frame and time:

```sh
python -m splinx render script.py --frames 1,120,240 --out stills/   # stills/<name>-00120.png …
python -m splinx render script.py --sheet sheet.png                  # 12 frames spread evenly, in a grid
python -m splinx render script.py --frames 1-240:20,last --sheet s.png --scale 0.5 --cols 4
```

Frames are 1-based (`last`, `-1` and ranges with a step work); `--count N` spreads N frames evenly; `--name` picks
the `sx.Anim` when a script has several; `--args …` passes arguments on. The script's `preview()` (which `mp4()`,
`gif()`, `frames()` and `web()` call first) renders the frames through the export mode above, so its own exports
write nothing. `SPLINX_HEADLESS=1 python script.py` does the same with defaults: `<OUT>/<name>-sheet.png`.

`python -m splinx profile` times the frames the same way, one after another on one headless engine, and prints
where the time goes: **python** (the scene building its drawing), **engine** (the requests carrying it and the
engine running them), **raster** (rendering pixels and the PNG), the objects each frame leaves (**shapes**) and its
round trips, as mean / p50 / p95 / max and the slowest frames:

```sh
python -m splinx profile script.py --count 60          # 60 frames spread evenly (default: every frame)
python -m splinx profile script.py --frames 600-720 --json timings.json --no-raster
```

In Python: `p = a.profile(count=60)` for an `sx.Anim`, or `p = sx.profile("script.py", count=60)`; `print(p)` is
the table and `p.frames` the per-frame numbers. Nothing is timed unless asked for: exports aren't slowed down.

Low level: `s = Session(); s.queue(command, **params)`, `s.flush()`, `s.ex(command, **params)`, `s.call(method, params)`.

## Slides and presentations

`sx.slide(label=None, loop=False)` (also `sx.next_slide`) marks where a slide begins in a sequence; what plays before
the first mark is slide 1. In a presentation each slide plays on a click and then holds its last frame; a slide marked
`loop=True` instead plays its span over and over while it is shown (an idle animation: make it end where it
began). One script gives every form of the talk:

```python
sx.slide("eigenvectors")
sx.play(L.show_eigen(), duration=1.5)
sx.slide("displacement", loop=True)
sx.play(mc.to(1.0), duration=2.6); sx.play(mc.to(0.0), duration=2.6)

a = sx.Anim("talk", 480, 270, fps=25)
a.slides                          # [{label, start, end, start_frame, hold_frame, loop}]
a.web(slides=True)                # talk.html: one offline file, a presentation
a.keyframes()                     # talk-keyframes.pdf: a page per slide (its held moment)
a.beamer("figs")                  # figs/talk-1.pdf … talk-n.pdf, talk.slides.json, talk-slides.tex
```

- **HTML** (`web(slides=True)`): → / Space / PageDown / a click play the next slide (one still playing finishes at
  once), ← / PageUp go back to the previous slide's end, Home to the start, End to the last slide, a number then
  Enter to that slide, F full screen, B blanks the screen; progress dots, `talk.html?slide=3` opens on slide 3.
  Raster images (`sx.image`: a domain colouring, a density) are embedded once each (`max_images_mb`, default 40).
- **PDF** (`keyframes(path=None, which="ends"|"starts"|[seconds], per_slide=False)`): one PDF, an artboard a page;
  a looping slide's page shows the middle of its loop. `per_slide=True` writes `<name>-slide-k.pdf` instead.
- **Beamer** (`beamer(dir, base=None, width=r"\linewidth", fps=None, height=False, overlays="boundaries")`): the
  frames a `\janim` macro steps through, named as it includes them, and `<base>-slides.tex` with the call to
  `\input` inside a frame, e.g. `\janim[\linewidth]{figs/talk}{505}{25 stops=78,123,278,360}{1,78,123,278,360,433,505}`:
  the key frames are the slide boundaries (`overlays="slides"`: overlay k is slide k; the other list is in the file
  as a comment), `stops=` tells a deck's web build where to pause, `height=True` or a length uses `\janimh`.
- **Without the app**: `python -m splinx slides talk.py --html --pdf --beamer deck/figs` runs the script headless and
  writes all three (`--overlays`, `--height`, `--base`, `--out`, `--name`, `--args …`).
- **In the app**: run the script in the Script panel; the timeline strip marks where each slide ends, and
  View › Present (F5) shows the slides full screen with the same keys (Esc leaves; presenter remotes work).

A five-slide example (a matrix, its eigenvectors, the SVD, an optimal transport plan and McCann's interpolation):
[`examples/anim/slides.py`](examples/anim/slides.py).

## Decks: palettes

`sx.deck` makes slide decks. A deck's colours are a **palette** of roles: `bg`, `ink`, `muted`, `hair`, `main` (key
words, bullets, rules, theorem cards), `title`, `accent`, `band` (the header background), `header` (its text) and
`figure` (series colours for plots).

```python
p = sx.deck.palette()                                  # default: Splinx's lecture colours (dark)
p = sx.deck.palette(main="#B94700", theme="light")     # derived from one colour
p = sx.deck.palette("forest")                          # named: sx.deck.PALETTES
p = sx.deck.palette("infer", logos=["logo.svg"])       # inferred from logo images
p.check()                                              # WCAG contrast of each text / background pair
p.preview("palette.pdf")                               # a printable swatch sheet (PNG or PDF)
with sx.deck.use(p):                                   # figures drawn inside match the deck
    ...
```

- **Derived** (`main=`): the palette is built in OKLCh around main's hue: neutrals tinted towards it, a dark title
  (light theme) or a pale one (dark), a split-complementary accent (light) or an analogous one (dark), a header band
  of 20 % main. Text roles are then lightened or darkened, hue kept, until they pass WCAG contrast (body text 7:1,
  key words, titles and headers 4.5:1, captions and accents 3:1); `p.notes` lists what moved (`fix=False` keeps
  the colours as given).
- **Inferred** (`"infer"`): the logos' opaque pixels (PNG / JPEG / WebP with Pillow; SVG and PDF rendered by
  `splinx-cli convert` or poppler, an SVG's written colours as a fallback) are clustered by weighted k-means in
  OKLab, white paper left out (`sx.deck.logo_colors(paths)` → `[(hex, weight)]`). The heaviest colourful cluster that
  can carry text on the slide becomes main, a second colour at least 35° of hue away the accent; a black or grey
  logo gives a monochrome deck. Without logos it derives from `main=`, else it is the default palette.
- **Named**: `splinx` (the default: bg `#08072A`, ink `#ECE9FF`, muted `#9C9AE8`, main `#1EAAF3`, accent `#6B67EE`,
  title `#C9C6FF`), `lilac` (the same colours on paper), `ember`, `forest`, `crimson`, `navy`, `mono`, `teal`
  (light), `slate`, `plum` (dark). Every one passes the checks.
- Other forms: a list `[main, accent, title]`, a dict of roles (the rest derived from its main), a saved
  `palette.json` (`p.save(path)`), with `main=`, `title=`, `accent=`, `header=`, `bg=`, `ink=` overriding after.
  `p.tex()` is the Beamer theme's `\splinxset{…}`, `p.css()` CSS variables, `p.as_palette()` a `sx.Palette`.
- **Figures that match**: `sx.deck.use(p)` sets `sx.INK` / `MUTED` / `HAIR`, the default colour arguments of the
  primitives and plot methods, the math pack's roles (`bg`, `ink`, `soft`, `sky` = main, `violet` = accent,
  `lilac` = title, the grid) and the palette themed SVGs map to; `with` restores the look after
  (`sx.deck.current()` is the palette in use).
- **For agents**: everything above is plain Python with JSON-able results (`p.to_dict()`, `p.check()`,
  `sx.deck.logo_colors(...)`), so a panel agent can call `sx.deck.palette("infer", logos=[...]).to_dict()` in a
  script and read the roles back.

## Decks: brand palettes and swatch cards

When a deck is for an organisation, start from its official brand colours (from its brand-guideline pages):

```python
p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT CSAIL",
                          sources=["https://…/brand/colors"], mode="light")   # or "dark"
p.card("palette.png")          # a 900 × 260 swatch card in the palette's own colours (.svg too)
print(p.markdown())            # role | hex | RGB | used for, the adjustments and the sources
p.to_json("palette.json")      # every role with hex, plus "rgb": {role: [r, g, b]}
```

The first colour is the primary: it becomes the title, the frame-title text and `main`, and tints the header band.
The others become `accent1`… in order, and missing accents are filled in OKLCh at the hues farthest from those already
used. The neutrals (`ink`, `muted`, `grid`, a dark background) are tinted towards the primary. Text must pass WCAG
contrast (ink 7:1, title / main / header 4.5:1, muted and accents 3:1). A colour that fails is made lighter or darker
with its hue kept, and `p.notes` reports each change. The same colours always give the same palette. Roles on the card:
`bg`, `ink`, `title`, `header`, `band`, `main`, `accent1`–`accent3`, `muted`, `grid`. Only colours are used: logos
are never fetched.

From the command line:

```sh
python -m splinx deck palette --brand "MIT CSAIL" --colors "#A31F34,#8A8B8C" --source URL \
    --mode light --card palette.png --json palette.json          # prints the Markdown table
python -m splinx deck palette --infer logo.svg --preview sheet.pdf   # or --main "#…", --name forest
```

## Decks: the Beamer theme

`sx.deck.theme_file()` is `beamerthemesplinx.sty`, a lecture theme for Beamer (`sx.deck.install_theme(dir)` copies
it into a deck). `\usetheme[style=band|rule, fonts=palatino|lmodern|sans|fira|system, mode=light|dark]{splinx}`,
then everything else through `\splinxset{…}`:

- colours (hex without `#`, usually `p.tex()` of a palette): `main`, `title`, `accent`, `ink`, `muted`, `hair`, `bg`,
  `band` (default `main!20!bg`), `header`, `theme=light|dark`;
- text: `venue` (or `event`), `date`, `short title`, `affiliation`, `footer name`, `footer=auto|none|{text}`
  (auto: presenter • short title • affiliation), `slide numbers=n/N|n|none`, `progress` (a thin bar),
  `section slides`, `section numbers`, `dense` (one size smaller, as lecture decks carry more text);
- logos (comma lists of PDF / PNG / JPEG): `header logos`, `header logo side=right|left`, `title logos`,
  `footer logos`, `logo height`, `title logo height`; `title art`, `title art height`; `qr={url}` (a QR code on the
  title and thanks slides);
- `cards=bar|boxed|minimal`, `bullets=square|round`, `names={theorem=Satz, …}` (card and slide names),
  `main font` / `mono font` (`fonts=system`, XeTeX or LuaTeX; a missing font falls back to TeX Gyre Pagella).

It provides numbered cards sharing one counter (`theorem`, `lemma`, `proposition`, `corollary`, `definition`,
`example`, `remark`: "Theorem 3 (name)"), free-titled `thmcard`, `defcard`, `proofcard`, `ideacard`, `codecard`
(listings in the palette), the full-proof layout (`prooflayout`, `derivation`, `\stepnode`, `fitframe`),
`\tocframe`, `\closingslide[caption]{figure}` (a big closing figure), `\thanksslide[contact]`, `\key`, `\muted`,
`\refnote`, and the animation machinery: `\janim` / `\janimh` (what `Anim.beamer` writes), `\jframes`, `\animfps`,
`\webdensemode` (a web build shows every frame), `<job>.pagemap` and `<job>.anim` for the web build. No font files
are bundled: Palatino is newpxtext / newpxmath (TeX Gyre Pagella, GUST font licence), Latin Modern (GUST) and Fira
Sans (OFL) come from the TeX distribution.

## Decks: a new deck

```python
sx.deck.new("talk", title="Flow Matching", subtitle="From ODEs to image generators", presenter="Ada Lovelace",
            affiliation="The Lab", event="Course 6.S184", date="February 2026",
            logo=["~/logos/lab.pdf"], logo_mark="~/logos/lab-mark.pdf", palette="infer")
```

```sh
python -m splinx deck new talk --title "Flow Matching" --presenter "Ada Lovelace" --logo ~/logos/lab.svg \
    --palette infer --toc --qr-to-web --web-url https://example.org/talk
python -m splinx deck new talk --palette-json palette.json   # a palette from deck palette / brand_palette
```

It writes a ready-to-build project: `main.tex` (title, the one-idea slide with a sample animation, numbered cards, the
full-proof layout, a closing figure, a thanks slide), `preamble.tex` (the theme with every setting), the theme
itself, `palette.json`, `deck.json` (the build's settings), `figs/intro.py` (the sample: `sx.slide` marks and
`Anim.beamer`, in the deck's colours through `sx.deck.use`, rendered right away when the engine is available),
`logos/` (SVG converted to PDF with `splinx-cli convert`), a `Makefile`, `build.py` and `.gitignore`. Every option and
its default is in `sx.deck.OPTIONS` (the CLI flags are the same names with dashes; booleans also as `--no-…`):
title, subtitle, short_title, presenter, affiliation, event, date; logo (paths, or `{path, where}`), logo_mark,
logo_position (`header-right`, `header-left`, `footer-right`, `title-only`), copy_logos; palette, palette_json,
main_color, title_color, header_color, theme (`dark` / `light`); aspect (`16:9`, `4:3`, `16:10`, `3:2`, `5:4`),
fonts (or `{"main": …, "mono": …}`), style (`band` / `rule`), font_size, dense; slide_numbers (`True`, `False`,
`"n/N"`, `"n"`), section_slides, section_numbers, progress, footer, toc, closing, thanks, contact, bibliography,
cards, bullets, title_art; handout, web, web_url, qr_to_web; language (`en`, `de`, `fr`, `es`, `it`); sample,
render_sample, slides, overwrite. Logos are only ever the files you give.

### Your content in the template

A talk is always a deck from the template: the title slide, the header band, the logos, the fonts, the footer and
the slide numbers are the theme's, and only the content and the palette change. `slides=` replaces the sample
content with yours, so a two-slide deck is one call:

```python
sx.deck.new("talk", title="Spirals on the Riemann Sphere", presenter="Ada Lovelace", affiliation="The University",
            palette_json="palette.json",                     # propose_palette / brand_palette(...).to_json
            slides=[{"title": "A loxodromic flow", "animation": "spiral.py"}])
sx.deck.add_animation("talk", "more.py", slide_title="On the sphere")    # later: one more animation frame
sx.deck.add_frame("talk", "Why", body=["one point", "another"], figure="figs/static.pdf")
```

Each spec is a frame title or `{title, body, figure, animation, base, section}`: `body` is text (LaTeX allowed) or
a list of bullet points, `figure` a PDF or PNG, and `animation` an `sx.Anim` or the path of its script (the Script
panel's preview script works as it is). The animation is rendered into `figs/` with `Anim.beamer` and its frame
`\input`s `figs/<base>-slides.tex`, the `\janim` line: each `sx.slide` is a click in the PDF and a video in the web
deck. Draw it with the deck's palette (`sx.deck.use("talk/palette.json")`) and without a title of its own. With
`slides=`, the sample animation and the closing and thanks slides are left out unless you ask for them. On the
command line, `--slides` takes a JSON list or a `.json` file. New frames go above a marker line in `main.tex`, before
any closing, thanks or references slides.

## Decks: building

```sh
python -m splinx deck build talk                   # everything deck.json asks for, into talk/build/
python -m splinx deck build talk --only pdf        # pdf | handout | web | animated (repeatable)
python -m splinx deck build talk --animated-pdf --workers 2 --max-mb 90
```

(`sx.deck.build("talk", only=None, out=None, workers=None, animated_pdf=False, offline=None, max_mb=None,
video_height=2160, fonts=None)` from Python; `make` or `python build.py` inside the deck.)

- `build/<slug>.pdf`: one page per overlay, compiled with tectonic (latexmk with XeLaTeX if tectonic is missing).
- `build/<slug>-handout.pdf`: Beamer's `handout` option, one page per frame, with animations at their last frame.
- `build/web/`: the web deck, built from `main-web.tex`, which defines `\webdensemode` so every `\janim` shows all
  its frames. Static pages become vector SVGs (`pdftocairo`) and each animation becomes one MP4 (`ffmpeg`, BT.709,
  2160 px high by default). Dense animations play at their `\animfps` rate and pause at their `stops=`. Sparse ones
  hold 0.65 s per step with 0.2 s cross-fades, and `loop` ones play on arrival. It also writes `manifest.json` and
  `cover.png`. Slides and videos are cached by the content fingerprint of their pages (`tmp/webcache`), so a rebuild
  only redraws what changed.
- `build/<slug>.html`: the web deck in one offline file, with a click-through viewer (Present / P for full screen)
  in the palette's colours. It stays under 90 MB by embedding the largest videos re-encoded at 1440p, then 1080p
  (cached in `~/.cache/splinx/offline`). The fonts are the system's; `--font-serif` / `--font-mono` embed `.woff2`
  files you may share.
- `build/<slug>-animated.pdf` (`--animated-pdf`): each animation times itself in full-screen readers (Acrobat, Skim,
  Okular, pdfpc).

The web build needs poppler, ffmpeg and pikepdf (`pip install splinx[deck]`). If one is missing, that output is
skipped with a message and the rest still builds.

## Decks: animations in the deck's look

The same palette drives the figures and the HTML presentation of an animation:

```python
sx.deck.use(sx.deck.palette("talk/palette.json"))      # figures: ink, grids, math roles in the deck's colours
a = sx.Anim("talk", 480, 270, fps=25)
a.web(slides=True, deck="talk")                         # styled like the Beamer deck made in talk/
a.web(slides=True, deck={"palette": "forest", "title": "Flow Matching", "presenter": "Ada", "logo": "mark.png"})
```

`deck=` takes `True` (the palette in use), a deck folder (`sx.deck.new`: its title, presenter, palette and logos), a
palette, or a dict (`palette`, `title`, `subtitle`, `presenter`, `affiliation`, `event`, `date`, `logo`,
`title_logo`, `numbers`, `header`, `footer`). The presentation opens on a title slide, then shows each slide inside
a 16:9 frame with a header bar in the palette's band colour (the slide's label and the logo), the footer and
"k / N", on the palette's background. ← on the first slide returns to the title. From the command line:
`python -m splinx slides talk.py --html --deck talk/` (or `--deck forest`). This player draws its own title slide and
header to approximate the deck. A talk's HTML comes from `deck build`, which shows the template's real pages.

## Transitions

(Examples: `examples/morph_demo.py`, three classic equation morphs; `examples/readme_transitions.py`, the README's
Euler's formula animation; `examples/fourier_portrait.py photo.png`, a photo drawn as one line by rotating vectors.)

A sequence plays animations one after another on a timeline; `sx.Anim(name, W, H)` without a scene plays the
default one, for as long as it lasts, without looping:

```python
dot = lambda: sx.circle(40, 80, 12, fill="#0500b5", stroke=None)
sx.add(dot)                                             # on screen from the start
sx.play(sx.Animate(lambda u: sx.rect(80, 68, 24 + 160 * u, 24, fill="#6b67ee", stroke=None)), duration=1.5)
sx.wait(0.5)                                            # hold the picture
a = sx.Anim("bar", 300, 160)                            # duration 2 s: the sequence's
a.mp4(); a.web(); a.frames()                            # every export, and the Script panel's timeline
```

- `sx.add(fn, z=0)` / `sx.remove(fn)` show or hide drawing functions from that moment on, drawn by `z` (higher
  over lower, whenever added; animations of a drawing keep its `z`), then in the order added. `sx.background(color)`
  puts a backdrop under everything.
- `sx.play(*animations, duration=1, ease="smooth", lag=0, label=None)` runs animations together; `lag` starts each
  a fraction of its length after the previous one. `sx.wait(seconds)` holds. Each play and wait is a labelled
  segment (`sequence.segments`: `[{label, start, end}]` in seconds).
- `sx.Animate(lambda u: …)` draws anything as a function of the eased progress `u` (0 → 1), and leaves its last
  moment on screen (`persist=False`: it disappears).
- Easings (`ease=`): `linear`, `smooth` (in and out, the default), `in`, `out`, `in_out`, `back` (overshoots),
  `elastic`, `there_and_back` (0 → 1 → 0), `there_and_back_with_pause`, `rush_into` (arrives at full speed),
  `rush_from` (leaves at full speed), `slow_into`, `double_smooth`, `running_start` (backs up first),
  `not_quite_there` (stops at 70 %), `wiggle` (back and forth, ends where it began), `lingering` (arrives at 80 %),
  `exponential_decay`, the classic families `in_`, `out_` and `in_out_` × `sine`, `quad`, `cubic`, `quart`,
  `quint`, `expo`, `circ`, `back`, `elastic`, `bounce` (`in_out_bounce`…), or any function of u;
  `sx.ease(name)(u)` evaluates one and `sx.squish(ease, a, b)` runs one between progress a and b only.
- `q = sx.Sequence()` is a timeline of its own (`q.play`, `q.wait`, …; `sx.Anim(name, W, H, q)`);
  `sx.sequence(reset=True)` starts the default one afresh.

### Camera moves

```python
sx.camera(center=(120, 80), zoom=3, duration=2)            # fly in on a detail
sx.play(sx.Transform(A, B), sx.CameraMove(zoom=1, rotation=-15), duration=1.5)   # alongside a morph
sx.camera(center="canvas", zoom=1, rotation=0, duration=0) # back to the whole canvas at once
```

The view of a sequence has a centre (the point shown in the middle of the canvas; `"canvas"`: the canvas centre), a
zoom and a rotation (degrees the picture turns clockwise). `sx.camera(…, duration)`
moves it, keeping what isn't given (`None`); the zoom changes geometrically, so each doubling takes as long. While the
view isn't the plain one, every frame is captured and redrawn through it, so stroke widths scale with the zoom;
placed images can't be (`frames()` and `mp4()` say so). In a scene written as a function of t,
`with sx.view(center, zoom, rotation):` draws a block through a camera. The layout check sees labels where the
camera shows them, so `frames(check=True)` reports a label that a zoom pushes past an edge.

`sx.inset(region, window)` shows part of the picture enlarged in a window of its own (picture in picture) from
that moment on: every frame draws the region `(x0, y0, x1, y1)` again, scaled into the window `(x, y, w, h)` and
cut to it, with a frame, the region outlined and lines joining their corners (`color`, `fill`, `lines=False`);
`sx.remove(it)` takes it off.

3D figures take part in the same timeline through their own camera:

```python
def figure(cam):                                   # a Scene3D seen from cam
    S = sx.Scene3D(300, 220, camera=cam, box=((-2, 2), (-2, 2), (0, 1)), fit="sphere")
    S.surface(X, Y, Z); S.floor(); S.place(); S.mesh(X, Y, Z)

sx.play(sx.Camera3D(figure, [(0, sx.Camera(-60, 20)), (1, sx.Camera(30, 45, 1.3))]), duration=3)
sx.play(sx.Camera3D(figure, lambda u: sx.orbit(u, az0=30, el=45, zoom=1.3)), sx.Write(title), duration=4)
```

`sx.Camera3D(draw, path)` draws `draw(camera)` with the camera on `path`: key cameras with times in [0, 1] of
the play (passed through smoothly, easing in and out) or a function of u such as `sx.orbit`. Its last picture
stays on screen, and the next `Camera3D` of the same function takes over from it. It draws directly, so the shaded
surface image works in `frames()` and `mp4()` (not in `web()`, which can't record images).

### Equations

```python
A = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 80, 28, anchor="center")
B = lambda: sx.tex(r"$c^2 = a^2 + b^2$", 150, 80, 28, anchor="center")
sx.add(A)
sx.play(sx.Transform(A, B, arc=-40), duration=1.5)
```

Captured LaTeX labels are one shape per glyph, and a morph between labels pairs glyphs, not shapes in drawing
order: glyphs that keep their order stay together (a longest common subsequence, identical glyphs first, then
glyphs of the same shape at another size, such as an exponent 2 that becomes a coefficient), glyphs that moved
fly to their new places, and the rest fade out or in. In an expansion, a term that appears more often than before
is copied out of the original (`(a+b)^2 → a^2 + 2ab + b^2`: both a's come out of the one a), and terms that
merge fly into one (`unmatched="fade"` turns this off). Glyphs are told apart by their outlines, so this works
across labels typeset separately and for any font.

To pair parts that differ, tag them: `\morphid{name}{…}` in both sources (it typesets its contents unchanged,
in braces) or `sx.Transform(A, B, match={"x": "z"})`, which tags every occurrence of `x` in the first label and
`z` in the second. Tagged parts pair glyph by glyph; extra glyphs split from or merge into their neighbours.

### Arcs

```python
A = lambda: sx.tex(r"$x^2 + 2x = 3$", 150, 80, 28, anchor="center")
B = lambda: sx.tex(r"$x^2 = 3 - 2x$", 150, 80, 28, anchor="center")
sx.play(sx.Transform(A, B, match={"2x": "2x"}, arc={"2x": 140, "*": 40}), duration=1.6)
sx.play(sx.MoveTo(label, to=(260, 40), arc=-60))
```

`arc=` turns the path of every piece's centre into a circular arc through that many degrees: pieces moving right
bulge one way and pieces moving left the other, so terms that trade places pass each other instead of colliding,
and short moves bulge little. A dict sets it per piece, by key (`sx.key`), `\morphid` tag or `match=` part, with
`"*"` for the rest. `sx.MoveTo(fn, to=(x, y))` (or `by=(dx, dy)`) moves a drawing so its centre, or the point of
its box named by `anchor` (`"top left"`, `"right"`…), lands there, straight or on an arc; it stays there.

### Appearing, disappearing, writing, moving

```python
title = lambda: sx.tex(r"$e^{i\pi} + 1 = 0$", 150, 90, 28, anchor="center")
curve = lambda: sx.poly(P, stroke="#0500b5", width=1.6, fill=None)
sx.play(sx.Write(title), duration=2)                    # traced, then filled
sx.play(sx.FadeIn(curve, shift=(0, 12)))                 # rises 12 pt into place while it fades in
sx.play(sx.Indicate(title))                              # a brief highlight
sx.play(sx.MoveAlongPath(dot, P), duration=2)            # follows the curve
sx.play(sx.FadeOut(title, scale=0.8), duration=0.6)      # shrinks a little as it goes; off the screen after
```

`sx.MoveAlongPath(fn, path, rotate=False)` moves a drawing so its centre follows `path` (points, a function
`u ↦ (x, y)`, or a drawing function whose first outline is the track) at even speed, and leaves it at the end;
`rotate=True` turns it as the direction of travel turns (from the direction at the start). `sx.Indicate(fn, scale=1.2, color=…)` is a brief
highlight: the drawing swells and takes on the colour, then goes back. Later animations of a moved drawing
start where it is.

Highlights that leave nothing behind: `sx.PassingFlash(fn, color, width, length=0.25)` runs a stretch of light
along a drawing's outlines, `sx.Wiggle(fn, angle=8, scale=1.1, n=4)` shakes it in place, `sx.Flash(target)` sends a
burst of rays out from a point (or a drawing's centre), `sx.Broadcast(target, n=4, radius=60)` spreads rings from
it, `sx.FocusOn(target)` closes a spotlight in on it, and `sx.Circumscribe(fn, shape="circle")` traces an ellipse
instead of a box.

`sx.Transform(a, b, copy=True)` leaves `a` where it is and turns a copy of it into `b` (a term carried down to
the next line of a derivation). `sx.CrossFade(a, b)` fades one out and the other in, for drawings too different to
morph. `sx.Circumscribe(fn, color, pad)` traces a box around a drawing and lets it fade: a highlight that leaves
nothing behind.

`sx.Rotate(fn, angle=90, about="center")` turns a drawing by that many degrees (clockwise on the page) about its
centre, a point of its box or any point, and `sx.Scale(fn, k)` scales it; both leave it as they end, so later
animations start from there. A spin at even speed is `sx.Rotate(fn, 720, ease="linear")`.

`sx.Grow(fn, about="center")` grows a drawing out of a point to its full size: its centre, an edge or corner of
its box (`"left"`, `"bottom"`, `"top right"`…), `"start"` (where its first outline begins) or a point `(x, y)`;
`angle=` also turns it into place. `sx.GrowArrow(fn)` grows an arrow out of its tail, `sx.SpinIn(fn, angle=180)`
spins a drawing in out of nothing, and `sx.Shrink(fn)` shrinks one into a point and takes it off the screen.

`sx.Create(fn, lag=0)` draws every outline from its start to its end, filled as it goes (all shapes together, or
shape after shape with `lag`); `sx.Uncreate(fn)` and `sx.Unwrite(fn)` run `Create` and `Write` backwards, the last
shape first, and take the drawing off the screen.

`sx.Write` draws shape after shape (`lag`: how far each starts after the previous, a fraction of its own time;
default about a fifth). Each outline is traced along its length, a stroked shape in its stroke, a filled one in its
fill colour (`width` pt wide, by default from its size); then its fill fades in and the tracing line fades out.
`sx.FadeIn(fn, shift, scale)` starts `shift` away and at `scale` × its size; `sx.FadeOut` ends there. These
capture the drawing like a morph does, so they work on shapes and LaTeX but not on placed images. A captured
LaTeX label is one shape per glyph (and per rule, such as a fraction bar), so `sx.Write` writes it letter by
letter.

### Composing animations

```python
glyphs_in = sx.FadeIn(title, shift=(0, 10), lag=0.3)          # glyph after glyph, each rising into place
sx.play(sx.Lagged(*[sx.FadeIn(d, scale=0.5) for d in dots]), duration=2)   # a wave of animations
sx.play(sx.Chain(sx.Write(A), sx.Transform(A, B), sx.Indicate(B), weights=[2, 2, 1]), duration=4)
sx.play(sx.Together(sx.Chain(sx.FadeIn(x), sx.FadeOut(x)), sx.Wave(title)), duration=2)
```

`sx.Swap(a, b, arc=90)` makes two drawings trade places, passing each other on arcs, and `sx.Cycle(*fns)` moves
each to where the next one is. `sx.Type(fn)` types a label glyph by glyph behind a caret. `sx.ChangeSpeed(anim,
{0: 1, 0.4: 0.2, 0.6: 0.2, 1: 1})` plays an animation at changing relative speeds through its play (here slowing
down in the middle), still from its start to its end.

Inside one play, `sx.Together(*anims, lag=0)` runs animations side by side (`lag` staggers them: each starts that
fraction of its own length after the previous, all ending together), `sx.Lagged` is the same with a stagger of a
quarter by default, and `sx.Chain(*anims, weights=None)` runs them one after another, each starting from what the
previous left (`weights`: their shares of the play). They nest. `sx.FadeIn` and `sx.FadeOut` take `lag=` to go
shape by shape (a label glyph by glyph), and `sx.Wave(fn, amplitude=6)` sends a ripple across a drawing.

### Narration and sound

```python
with sx.voiceover("vo/01-circle.m4a", "A circle: every point at distance r from the centre.") as d:
    sx.play(sx.Create(circle), duration=d * 0.6)     # the line's length in seconds, to time the block by
    sx.play(sx.GrowArrow(radius))                    # the sequence waits until the line has been spoken
sx.sound("sfx/click.wav", volume=0.6)                # a sound from now; what follows starts now too
sx.Anim("circle", 960, 540, audio={"path": "music.m4a", "volume": 0.3})   # a soundtrack under all of it
```

A voiceover plays from where the sequence is, the animations inside its `with` block run while it speaks, and
the sequence then holds until the clip has ended (nothing is added when the animations outlast it), so the
picture follows the narration. MP4, MOV and WebM exports mix every voiceover, sound and soundtrack into their
audio track at their times; `seq.sounds` and `a.sounds` list them (`start`, `end`, `text`). GIF and WebP have
no sound, and the app's timeline plays silently.

No recording yet? `with sx.voiceover(text="…"):` has the computer's own voice say the line (macOS `say`,
Windows' speech synthesizer, `espeak-ng` on Linux; `sx.narrator(voice=, rate=)` picks the voice and words a
minute): a draft to time and hear the whole explainer by. Each line is made once and cached; pass the recorded
file later and the animation follows its timing.

The voiceovers' `text` makes the captions (`a.captions`: two lines of up to 42 characters a cue, timed by their
share of the line): MP4, MOV and WebM exports carry them as a subtitle track a player can turn on, `a.srt()` and
`a.vtt()` write them for a video site, and `sx.Anim(…, captions=True)` draws them on the frames instead.

### Glow, shadow and blur

```python
P.line(t, x, col="#1EAAF3", w=2, glow=True)            # a halo in the curve's own colour
sx.arrow(a, b, "#B9A7FF", 1.6, glow="#ECEAF6")          # or a colour of its own
sx.circle(x, y, 6, fill="#FFFFFF", stroke=None, glow=14) # or a size in pt
sx.rect(x, y, w, h, fill="#6B67EE", shadow=True)       # a soft drop shadow
sx.poly(P, stroke="#2B2D7C", blur=3)                   # out of focus, behind the subject
```

Every shape (`poly`, `multi`, `line`, `polyline`, `circle`, `rect`), `Plot.line` and `sx.arrow` take `glow=`,
`shadow=` and `blur=`: live effects set in the same call, so they cost no extra round trip and show in the app, in
PDF and in every video frame. A glow takes the shape's colour (its stroke, else its fill) and grows with the line
width and the canvas; on a dark `sx.background` it adds light (`screen`), on a light one it blends normally.
`{"color", "size", "opacity", "mode"}` sets it all. Glow the subject, not everything.

Any other live effect goes in `effects=`, applied before the glow, shadow and blur:

```python
sx.circle(x, y, 60, stroke="#1EAAF3", fill=None, effects=[sx.effect("distort.roughen", size=4)])  # hand-drawn
sx.line(x0, y, x1, y, stroke="#B9A7FF", effects=[("distort.zigZag", {"size": 12, "ridges": 9, "points": "smooth"})])
sx.multi(grid_lines, stroke="#C9C6FF", effects=[("warp.flag", {"bend": 50})])                       # a waving grid
sx.poly(blob, True, fill="#1EAAF3", effects=[("stylize.scribble", {"angle": 45, "strokeWidth": 1.6})])
```

The ids are those `effect.list` gives (roughen, zig-zag, pucker & bloat, twist, tweak, the warps, scribble, round
corners, feather…); missing params take the effect's defaults, and animating a parameter animates the effect.

### Layout

```python
box = lambda: sx.rect(0, 0, 60, 40, fill="#B9C3F7", stroke=None)
a, b, c = sx.arrange(box, box, box, direction="right", buff=12, at=(150, 80))   # a row centred at (150, 80)
label = sx.next_to(lambda: sx.tex("area", 0, 0, 9), a, "below", buff=4)          # under the first box
sx.add(a, b, c, label)
sx.play(sx.Rotate(b, 45))
```

`sx.group`, `sx.shift`, `sx.scale`, `sx.rotate`, `sx.move_to`, `sx.next_to`, `sx.align_to`, `sx.to_edge`,
`sx.arrange` and `sx.grid` take drawing functions and return drawing functions that draw them moved into place, so
the results are shown, animated and placed again like any drawing. Positions are worked out when they are drawn,
from the boxes of what they are placed against: a label placed next to a moving point follows it. They are drawn
as outlines (in the app, a label placed this way is not a live equation).

### Values that drive drawings

```python
x = sx.Value(0.5)                                         # a number the animations change
P = sx.Plot(40, 20, 240, 130, (0, 3), (-1.2, 1.2))
curve = lambda: P.line(xs, np.sin(2 * xs), "#0500b5", 1.5)
def tangent():                                            # redrawn from x() every frame
    a = x(); s = 2 * np.cos(2 * a)
    P.line([a - 0.4, a + 0.4], [np.sin(2 * a) - 0.4 * s, np.sin(2 * a) + 0.4 * s], "#1EAAF3", 1.2)
    P.dots([a], [np.sin(2 * a)], 2.5)
    sx.decimal(s, 280, 30, 11, digits=3, prefix=r"$f'(x) = $", anchor="right")
sx.add(curve, tangent)
sx.play(x.to(2.6), duration=3)
```

`sx.Value(v)` holds a number (or a point, an array). `sx.play(x.to(target))` moves it over the play with the
play's easing (inside `sx.Lagged` or `sx.Chain` too); any drawing function on screen that reads `x()` is drawn
from it in every frame, so points ride along curves, tangents turn and labels follow. Every frame works the values
out from the start of the sequence, so frames are independent and scrubbing back works. Animations that capture a
drawing (fades, writing, morphs) capture one that reads values as it is when they start (`sx.FadeIn`, `sx.Write` and
the target of `sx.Transform`: as it is when they end), so a counter fades out showing the number it had reached.

`sx.decimal(value, x, y, size, digits=2, prefix="", suffix="", sign=False, anchor="left")` typesets a number fast
enough to change every frame: its characters are typeset once each (cached) and set side by side, and the LaTeX
`prefix` and `suffix` once per label.

### Plots in motion

```python
P = sx.Plot(40, 20, 260, 140, (0, 2), (0, 4.2))
xs = np.linspace(0, 2, 200)
S = sx.Value(0)
sx.add(lambda: P.frame(xt="auto", yt="auto"))
sx.play(sx.PlotLine(P, xs, xs ** 2, "#0500b5", 1.6), duration=1.5)              # drawn left to right
sx.play(sx.Riemann(P, lambda x: x ** 2, 0, 2, ns=(2, 4, 8, 16, 32), value=S), duration=5)
sx.add(lambda: sx.decimal(S(), 290, 30, 11, digits=4, prefix=r"$S_n = $", anchor="right"))
sx.play(sx.PlotArea(P, xs, 0, xs ** 2, "#1EAAF3", 30, how="rise"))            # the exact area rises
```

`sx.PlotLine(P, xs, ys, …)` draws a graph of a `Plot` from left to right; `sx.PlotArea(P, xs, lo, hi, …)` fills an
area, sweeping from the left (`how="sweep"`) or rising from `lo` (`"rise"`). `P.riemann(f, a, b, n, rule)` draws
the rectangles of a Riemann sum (left, mid or right points) and returns the sum; `sx.Riemann(P, f, a, b, ns)` raises
the first ones from the axis and then splits each rectangle into those of the next n (a morph by key), with
`value=` following the sum. They leave their final drawing on screen.

### Flow along a vector field

```python
P = sx.Plot(20, 20, 260, 260, (-2, 2), (-2, 2))
f = lambda x, y: (y, -x - 0.3 * y)                     # a damped oscillator's phase plane
sx.add(lambda: P.streamlines(f, density=1.2, col="#B9C3F7"))
sx.play(sx.Flow(P, f, cycles=3), duration=6, ease="linear")
```

`P.streamlines(f, density)` traces evenly spaced stream lines of `f(x, y) → (u, v)` (seeded on a grid, each
stopping where it meets another); `sx.Flow(P, f, length, cycles)` runs fading streaks along them, every line at
its own phase.

### Warping grids and drawings

```python
P = sx.Plot(20, 20, 260, 260, (-2, 2), (-2, 2))
grid = lambda: P.plane(0.5, 0.5)                                 # lines of many points: they can bend
sx.add(grid)
sx.play(sx.ApplyMatrix(grid, [[1, 1], [0, 1]], P), duration=2)   # a shear, every point on a straight line
sx.play(sx.ApplyComplex(grid, lambda z: z ** 2 / 2, P), duration=3)
sx.play(sx.Homotopy(curve, lambda x, y, t: (x, y + 0.3 * np.sin(4 * x + 6 * t)), P), duration=2)
```

`sx.Warp(fn, map, P=None)` moves every point p of a drawing to `map(p)` (numpy arrays in and out), each on a
straight line over the play; curves are first split into segments of about 3 pt (`step=`), so straight lines bend
smoothly. With a `Plot` the map works in its data coordinates (y up), else in pt. `sx.ApplyMatrix(fn, M, P)` (2×2,
or 2×3 with a shift, about the data origin), `sx.ApplyComplex(fn, f, P)` (`x + iy ↦ f(z)`) and `sx.Homotopy(fn,
h, P)` (`h(x, y, t)`, t eased from 0 to 1) are the usual cases. The warped drawing stays. `P.plane(dx, dy)` draws a
coordinate grid whose lines can bend.

### Annotations

```python
eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 70, 28, anchor="center", colors={"c": "#0500b5"})
sx.add(eq)
sx.play(sx.Write(lambda: sx.brace(sx.part(eq, "c"), "bottom", r"hypotenuse")))
sx.play(sx.FadeIn(lambda: sx.surround(eq, pad=5)))
sx.play(x.to(1), sx.TracedPath(lambda: P.P([x()], [f(x())])[0], "#1EAAF3"), duration=3)   # a trail
```

- `sx.tex(..., colors={"x": "#0500b5"})` colours every occurrence of those LaTeX parts (a part is wrapped in
  braces, so give whole terms); they are also tags, so morphs pair them and `sx.part(fn, "x")` gives their glyphs
  (as does a `\morphid` tag). In the app such a label is drawn as outlines rather than a live equation.
- `sx.brace(target, side, label)` draws a curly brace along a side of a target with a LaTeX label beyond its tip;
  `sx.surround(target, pad)` a rounded box around it. A target is a box `(x0, y0, x1, y1)`, a `Drawing` or a drawing
  function (measured without drawing). Animate them like any drawing (`sx.Write`, `sx.FadeIn`).
- `sx.underline(target)`, `sx.cross(target)` (struck out) and `sx.backdrop(target)` (a filled box to put behind a
  label over busy art) mark targets the same way; `sx.Blink(fn, n=2)` makes a drawing blink.
- `sx.TracedPath(point, color, fade=None)` leaves a trail behind a moving point (`point()` reads values), from the
  start of its play to the moment shown, or only the last `fade` seconds of it.

### Morphs

```python
square = lambda: sx.rect(40, 40, 80, 80, fill="#0500b5", stroke=None)
circle = lambda: sx.circle(220, 80, 45, fill="#0500b5", stroke=None)
sx.add(square)
sx.play(sx.Transform(square, circle, arc=-60), duration=1.5)   # replaces square; circle stays
sx.morph(square, circle, 0.5)                                  # or: the in-between at t, in any scene
```

`sx.Transform(a, b)` turns one drawing into another; `a` and `b` are drawing functions (or `sx.capture(fn)`
results). Each drawing is captured as its shapes, as cubic Bézier outlines (nothing reaches the engine), and the
shapes are paired in drawing order:

- within a pair, subpaths are paired by kind (open or closed; for fills, outline or hole) and position, and a
  subpath without a partner grows out of (or shrinks into) a point, so a disc becomes a ring by opening a hole;
- each pair is resampled to the same number of segments, spread by arc length (the curves are only split, so
  both ends are exact), and closed outlines are rotated, and turned round when drawn the other way, so their
  points line up with the least travel;
- the in-between blends the outlines about their centres while the centre travels a straight line, or an arc
  turning `arc` degrees; easings that overshoot (`back`, `elastic`) carry the shape past its end and back;
- fills and strokes change colour in OKLab, a perceptual colour space (blue to yellow stays vivid half way, black
  to white passes an even mid grey), widths and opacity linearly; a fill or stroke only one end has fades in or
  out on its own (`sx.lerp_color(a, b, t)` mixes two hex colours the same way);
- shapes without a partner fade out or in.

Shapes pair in drawing order unless they carry a key: shapes drawn inside `with sx.key("name"):` pair with the
shapes of that key in the other drawing, wherever they come in it. A shape left without a partner does what
`unmatched=` says: `"fade"` where it is, `"scale"` down to (or up from) its centre while fading, or `"morph"`
into (out of) the nearest shape of its key on the other side, so one shape splits into several, or several merge
into one. By default shapes morph within a key both drawings have and fade otherwise.

```python
def before():
    with sx.key("bar"):
        sx.rect(40, 40, 120, 30, fill="#0500b5", stroke=None)
def after():
    with sx.key("bar"):                                   # one bar splits into three
        for k in range(3):
            sx.rect(40 + 44 * k, 90, 32, 30, fill="#6b67ee", stroke=None)
sx.play(sx.Transform(before, after))
```

`sx.morph(a, b, t)` caches the correspondence by the drawings' content, so it costs little per frame. A captured
`Drawing` is callable (it draws itself again) and has `bbox()`, `shifted(dx, dy)` and `transformed(M)`.

## Charts

```python
P = sx.Plot(40, 30, 200, 120, (-0.6, 3.6), (0, 10))
P.frame(xt=[(k, f"$M_{k}$") for k in range(4)], yt="auto", grid="y")   # yt="auto": sx.nice_ticks
P.bars(range(4), [3.2, 7.5, 9.9, 1.25], group=(0, 2), col="#0500b5")   # value labels above, below or inside
P.bars(range(4), [2.0, 5.5, 8.1, 0.4], group=(1, 2), col="#6b67ee")
scale = Q.quiver(X, Y, U, V)              # arrows; returns the scale so every frame can share it
R.cells(M, 0, 10, fmt="{:.1f}", gap=1)    # vector heat map with values in contrasting ink
sx.colorbar(x, y, 8, 110, 0, 10, label="$v$")
B = sx.Broken(x, y, 140, 120, (-0.6, 3.6), [(0, 10), (90, 110)], ratios=[2, 1])   # cut y axis
B.frame(xt=..., yl="count"); B.bars(range(4), [4, 8.5, 102, 6])
```

`Broken` stacks one `Plot` per y range with break marks between them; its drawing methods draw into every part,
clipped, and y ticks right at a cut are left out. Every label these helpers place is recorded for `sx.check()`.

## 3D surfaces with hidden lines

`sx.Scene3D` draws a surface plot whose shading is a raster but whose lines stay vector: surfaces go into a
z-buffer and are placed as one image, and mesh lines, curves, points and the axis box are cut into the pieces the
z-buffer says are visible.

```python
S = sx.Scene3D(260, 200, az=-55, el=28, box=((-2, 2), (-2, 2), (0, 1)))
S.surface(X, Y, Z)                  # colours from sx.SEQ over z, or colors=(n, m, 3)
S.floor(); S.place()                # back faces of the box, then the shaded image
S.mesh(X, Y, Z, every=(4, 4))       # grid lines, hidden parts left out
S.lines([(xs, ys, zs)], "#0500b5", 1.4)
S.axes_labels("$x$", "$y$", "$u$")  # pushed clear of their edges; none for an axis seen end-on
S.sphere((0, 0, 0.5), 0.4)          # shaded solids: sphere, torus, cylinder (top_r: a frustum), cone, cuboid
```

Camera moves: `Scene3D(..., camera=sx.orbit(t, turns=1, bob=8), fit="sphere")` turns around the z axis and loops
seamlessly; `sx.camera_path([(0, sx.Camera(-60, 20)), (0.5, sx.Camera(0, 45, 1.4)), (1, …)], t)` passes through key
cameras smoothly, easing in and out. `fit="sphere"` keeps the scale fixed while the camera moves. Use it with
`frames`, `Anim.frames` or `Anim.mp4`; `Anim.web()` can't record images, so there only line drawings work (no
`place()`). It needs only numpy.

### 3D axes with ticks

`sx.ThreeDAxes(W, H, x_range=(-3, 3, 1), y_range=…, z_range=…, camera=…)` is a `Scene3D` whose box is the ranges,
one unit as long on every axis; after `place()`, `S.axes()` draws Manim's ThreeDAxes: axis lines through `origin`
with cone tips, tick marks at the ranges' steps (or `step=`, `ticks={"x": [...]}`), numbers (`fmt`), the axis names
at the tips and optional grid planes (`planes="xy"`, `("xy", "xz")` or `{"xy": -2}` for a floor).

```python
S = sx.ThreeDAxes(400, 280, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2.5, 2.5, 1), camera=cam)
S.sphere((0, 0, 0), 1.2)
S.place()
S.axes(planes="xy", color="#ECE9FF", grid_color="#3A3878", size=7.5)
```

The z-buffer decides what shows: axis and grid lines are cut where a surface hides them, and ticks, numbers and
names whose point is hidden are left out. Numbers and names are billboards (upright, facing the viewer, sized in
pt) beside their axis on the side away from the other two axes. They are kept nearest first, only where they are
clear of the labels already kept and of the other axes, so a crowded view thins out instead of piling up, and
they are drawn far to near (`backing="#08072A"` puts a plate behind each). An axis seen end-on gets no ticks,
numbers or name. `text=` takes another label function, e.g. a plain font.

`examples/three/axes3d.py`: the axes through a sphere with a helix around it, under a moving camera.

### 3D arrows

`S.arrow(start, end)` and `S.arrows(starts, ends | vectors=…)` draw arrows with a round shaft and a cone tip
(Manim's `Arrow3D` / `Vector`), shaded by the same camera-fixed light as the solids. Thickness and tip are in pt, so
an arrow looks the same whatever the box's units; one too short for its tip shrinks with it. By default they go
into the z-buffer (before `place()`), all arrows in one vectorized pass, so they hide and are hidden by surfaces,
solids and each other per pixel; `render="vector"` (after `place()`) draws each as its projected silhouette
(shaft, cone, the cone's base when it points away), far to near, crisp at any zoom (2–3 shapes an arrow).

```python
S.arrow((0, 0, 0), (1, 1, 0.5), color="#1EAAF3", width=1.6, tip=7, tip_width=5)
S.arrows(P, vectors=V, color=["#1EAAF3", "#9C9AE8", …])     # (n, 3) each; one colour or one per arrow
S.field(lambda X, Y, Z: (-Y, X, 0.3 * Z), n=4)               # a 3D vector field: 4×4×4 arrows coloured by length
```

`examples/three/arrows3d.py`: a field of 64 arrows around a sphere under an orbiting camera (about 30 ms of python
for the arrows and 3 shapes a frame: the image, the floor, the background).

## Gaussian splats

```python
sx.splats(means, covs, colors, opacity=0.8, style="contours", levels=7, extent=3.0, outline=True)
sx.splats(means, covs, colors, style="soft", res=3)          # one RGBA raster, placed as an image
S.splats(means3d, covs3d, colors, style="soft")              # in a Scene3D, after S.place()
```

Means are in pt (document coordinates); `covs` is a sigma, `(n, 3)` rows `(sx, sy, rho)` or `(n, 2, 2)`;
`colors` hex strings or `(n, 3)` RGB; `opacity` the peak alpha (0..1, scalar or per splat). Splats draw back to
front, largest first unless `order=` gives the indices.

- **`style="contours"`** (vector, for PDF, SVG and screen): each splat is `levels` filled iso-density ellipses
  from `extent` σ in to 0.35 σ, drawn outside-in, whose opacities are solved so that the composited alpha in each
  ring equals `opacity · exp(-r̄²/2)` at its mid radius: `o_k = 1 - (1 - A_k) / (1 - A_{k-1})`. `outline=True`
  strokes the 1σ contour in the splat colour (a number: that contour). The engine's radial gradients are circular,
  so this style doesn't use them.
- **`style="soft"`** (raster): every splat composited back to front, `alpha = opacity · exp(-½ dᵀΣ⁻¹d)` cut at
  `extent` σ, into one RGBA image over their bounding box at `res` px per pt.
- **`Scene3D.splats`** projects the means with the camera and the covariances exactly (the projection is linear:
  `Σ₂ = J Σ₃ Jᵀ`, `J` the 2×3 map from data to panel pt), sorts far to near and hands over. `style="soft"` skips
  pixels behind surfaces already in the z-buffer (by the splat mean's depth); contour splats whose mean is hidden
  are left out, the others aren't cut.
- **For web pages**: `splinx.splats.svg_splat(cx, cy, cov, color, opacity, id)` returns a `<radialGradient>`
  whose `gradientTransform` encodes Σ plus a `<rect>` filled with it (browsers render elliptical gradients
  exactly); `splinx.splats.levels(opacity, levels, extent)` returns the contour style's `(radius, opacity)` table
  for other writers. `S.project_splats(means3d, covs3d)` gives the projected means, covariances and depths.

## Math

`splinx.math` (`import splinx.math as sm`, or `sx.math`) is mathematics on a dark lecture palette, in vector paths
that stay within a few milliseconds a frame:

```python
import splinx.math as sm
P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
A = sm.Matrix([[1, 0], [0, 1]], 40, 135, size=20)
L = sm.LinearMap(P, A)                      # the plane follows the matrix as its entries animate
sx.add(L, A)
sx.play(A.to([[2, 1], [1, 1]]))             # entries tick; the grid bends, det = 1 throughout
for step in sm.Matrix([[2, 1], [1, 1]], 40, 220).inverse():
    sx.play(step)                           # Gauss–Jordan on [A | I], each row operation's arithmetic shown
```

Adaptive function plots cut at poles (`sm.fplot`), linear maps of the plane (`LinearMap`, `LinearPlane`,
`MatrixPath`) and of space (`LinearSpace3D`), eigenlines and probes (`eigen2`, `EigenProbe`), `MatVec`,
`ChangeOfBasis`, animated matrices (`Matrix`: ticking values, highlights, row operations, RREF, inverses, transposes,
shape changes, glyph morphs), products and determinants played out (`MatMul`, `Determinant`) and factorisations on
the plane (`EigenDecomposition`, `SVD`; for det < 0 the default SVD's U is a reflection whose step folds through
a flat plane, `signed=True` keeps U a rotation and puts the reflection in Σ = diag(σ₁, −σ₂), played as a stretch
and a mirror cut). `sx.help("math")` lists it all; [`examples/math/`](examples/math/) has a
demo of each.

Conventions: the pack keeps the name `splinx.math` (inside it `import math` is the standard library, and it hands
itself over to the real `math` if a script beside it ever imports it under that name); it draws in the dark lecture
palette (bg `#08072A`, ink `#ECE9FF`, soft `#9C9AE8`, sky `#1EAAF3`, violet `#6B67EE`, lilac `#C9C6FF`, no orange or
red), overridable with `sm.math_theme(...)`; sky marks positive orientation and determinants, violet negative ones;
`MatrixPath` and the maps' animations default (`"auto"`) to turning rigidly (the exp path) when the move is a
rotation, to the straight path when it stays invertible and doesn't shrink the plane on the way (shears, stretches),
and to the polar path (rotation and stretch, never singular between matrices of the same orientation, never
shrinking) otherwise, saying why in `path.note`; an explicit `mode=` always wins. A `Matrix` driving a map blends
entry by entry by default; `M.to(B, path="polar")` moves it along that path instead (a rotation turns, a flip folds
across one line), its entries ticking to the matrix shown.

Complex analysis: `ConformalGrid` bends a grid under a complex function (refined once to 0.25 pt, cut at poles and
branch cuts, clipped to the window) with right-angle marks that stay square wherever f′ ≠ 0 and open to the true angle
at critical points (`G.to(lambda z: z**2, path=sm.power_path(2))`: the angle at 0 doubles evenly);
`ApplyConformal` bends any drawing the same way. `domain_color(P, f)` paints a phase portrait (phase on the cyclic
loop sky → lilac → violet → deep, arg 0 sky; modulus as contour lines |f| = 2^k by default, `modulus="shade"` or
None) as one smooth raster, cheap enough to redraw every frame; `mode="vector"` gives crisp phase sectors for stills
and PDFs (wedges cut from a quadtree triangle mesh by nested half-plane clips, painted one over another so no
hairline shows between neighbours), and `phase_net` the isochromatic rays and modulus lines as vector lines.
The Riemann sphere (`RiemannSphere`, `SphereMap`) is traced per pixel with the phase colours of f, ∞ included, and
`LiftToSphere` raises the plane onto it, every point sliding along its projection ray; `MobiusFlow` runs elliptic,
hyperbolic and loxodromic flows. Conventions: stereographic projection from N = (0, 0, 1) onto the equatorial plane
(0 at the south pole, the unit circle the equator, ∞ at N); the phase loop runs sky → lilac → violet → deep
counter-clockwise with arg 0 (the positive reals) sky; modulus as contour lines by default.
Contour integrals (`contour_integral`: the trapezoid rule on closed curves, converging exponentially; `residue`,
`winding_number`) and `ContourIntegral`, which traces I(s) in a panel as the contour is walked, ending at 2πi Σ Res,
and jumps by 2πi·Res when a deforming contour sweeps over a pole.

Calculus (`sx.help("math-calculus")`): `derivative` (the complex step, exact to rounding, or a 5-point stencil with a
Richardson step where f won't take complex numbers), `Tangent` (a secant turning into the tangent as h → 0, with
its slope), and `EpsilonDelta` (the ε band, the δ band with δ(ε) computed, "no δ" at a jump, and a lens that
follows the bands in, redrawn at its own scale). `taylor_coeffs` takes the Cauchy integral by FFT on circles that
stay inside the disc of analyticity (each coefficient from the circle with the least rounding: eˣ gives 1/k! to the
last digits), `convergence_radius` reads R from the nearest pole or the coefficients, `TaylorSeries` adds terms one
by one with the interval of convergence shaded, and `PowerSeriesDisc` shows why it ends there: the poles in the
complex plane, with T_n's colouring settling inside the disc and swirling outside. `integrate` is adaptive Gauss–Legendre;
`Accumulation` draws the signed area from a to x (sky above the axis, violet below) and traces F(x) in a second plot
with its tangent of slope f(x); `darboux` / `Darboux` give lower and upper sums on `Plot.riemann`'s keyed
rectangles, every cell splitting in two as they refine. Series: `PartialSums` hops along a number line (forwards
in sky, back in violet, the limit ticked) and `GeometricSquares` fills a square with 1/2 + 1/4 + … (or shares it
in three colours with 1/4 + 1/16 + …). Two variables: `level_sets` (grouped into a few paths, cached),
`gradient_field`, `GradientFlow` (rk4 descent or ascent paths, or Langevin dynamics with `noise`, precomputed by
`flow_paths` so hundreds of particles stay cheap; a `field` may be any object with a score, as `sm.prob.GMM`),
`planar` (a function of points as a function of x and y) and `surface_with_levels` (a `Scene3D` surface with its
contours lifted and projected onto the floor).

Probability and transport live in the subpackage `splinx.math.prob` (`import splinx.math.prob as sp`, or `sm.prob`;
`sx.help("math-prob")`), loaded when first used, every name also `sx.<name>`. Measures: `Cloud` (weighted point
clouds, with moons, rings, crescents, blobs and spirals) and `GMM` (Gaussian mixtures with exact pdf, score ∇ log p,
samples, affine maps and added noise). Densities are drawn as vector iso-bands by default (`sp.density`: nested
superlevel sets cut from a triangulated grid, painted lowest first, so no seam shows and they look the same in PDF,
HTML and video; heavy live frames switch to one smooth raster), on a ramp from the background through deep, violet
and sky to lilac (`sm.density_colors`). `sp.particles` draws thousands of samples as tiny round-capped strokes (one
path per colour), `sp.trails` the last steps of precomputed paths. Random draws come from `sp.substream(seed, key)`,
the same in every frame, export worker and run. The iso-bands and a vectorised quiver (`P.quiver(…, compress="tanh",
colors=[…])`) live in the plot pack (`sx.iso_bands`) for any field.
Optimal transport: `ot_exact` solves exactly — the assignment problem (Jonker–Volgenant) for uniform clouds of equal
size, the network simplex otherwise — and returns dual potentials that certify the plan (u_i + v_j ≤ C_ij, equal on
its support, Σ a u + Σ b v = cost); `sinkhorn` gives entropic plans in the log domain with ε-scaling and keeps the
annealing for animation; `wasserstein`, the exact 1D `wp_1d`, and the Gaussian closed forms (`w2_gaussian`,
`brenier_gaussian`, `gaussian_geodesic`). The cost is |x − y|^p with p = 2 by default (so `plan.cost` is W₂²).
Plans are drawn as `CouplingLines` (one line per atom, at most six opacity classes by log mass, so at most six paths)
and `McCann` (displacement interpolation: atoms at (1 − t) x + t y, t = 0 the source, colour mixed sky → violet).
`CouplingMatrix` shows a plan as cells on the density ramp (merged into runs and painted nested, so a 64 × 64 plan is
about ten paths) with its marginals; `SinkhornAnneal` precomputes Sinkhorn's ε-annealing so frames only interpolate,
and `KantorovichPotentials` draws 1D duality: f under the parabolas (x − y_j)² − g_j, with the gaps on the support
closing as ε → 0. `QuantileView` shows OT on a line as sorting (quantile functions, the area between them W₁), and
`GaussianBrenier` the optimal map between Gaussians (ellipses, samples on T(x) = Ax + b, the geodesic ellipse,
costs of other maps, an exact empirical plan for comparison).
On graphs, `beckmann(G, mu, nu)` solves Beckmann's problem — the cheapest flux J along the edges with divergence
μ − ν — exactly: optimal transport for the shortest-path metric, each atom routed along a shortest path, so
Σ w|J| = W₁, with a 1-Lipschitz potential as the certificate (`method="entropic"` routes the Sinkhorn plan instead:
admissible, spread out, dearer). `BeckmannFlow` draws it (widths ∝ |J| in at most six classes, chevrons, sources sky,
sinks violet, a conservation readout) and `MassPackets` sends mass along its routes. Graphs: `TransportGraph`,
`grid_graph`, `knn_graph`, `complete_graph` (the simplex's skeleton), `path_graph`.
The simplex: `Ternary` draws Δ² (vertex k is the point mass e_k) with grid lines, densities as nested vector bands
on a refined triangle mesh (`sx.mesh_band_paths` bands any triangulated domain), points and curves; `Dirichlet`
has its exact density, moments and samples. `Tetrahedron` shows Δ³ turning (vector, painted back to front) with a
sweeping slice {p₄ = c}; `ProductSimplex` draws the square Δ¹ × Δ¹, the prism Δ² × Δ¹ and the duoprism Δ² × Δ² in the
layouts of the coarse-to-fine Beckmann paper, with the product skeleton. Fisher–Rao geometry: `fisher_rao`
(2 arccos Σ √(p q)), its geodesics (the great-circle arc between √p and √q, squared back), `hellinger` (the chord),
`sqrt_lift`, and `Ternary(geometry="fisher_rao")`, whose grid is curved. Diffusion on categories: `WrightFisher`
(stationary Dirichlet), `DirichletPath` (Dirichlet flow matching), `CategoricalCTMC` (uniform or absorbing into a
mask state, with exact transition matrices and jump samples), all on the seeded integrator `integrate` (Euler–Maruyama
or Heun, any state-dependent noise, a shared Brownian table so an SDE and its ODE can use the same draws).
Diffusion models (`sx.help("math-diffusion")`; t = 0 data, t = 1 noise): `Schedule` (VP linear or cosine, VE
geometric) and `Diffusion`, whose data are a Gaussian mixture so every marginal, score and probability-flow velocity
is exact; `ForwardNoising` draws coherent particles x_t = α x₀ + σ ε over the marginal's bands. Mixtures with
isotropic components (kernel fits of point clouds) take a fast path. `ReverseSDE` and `ProbabilityFlow` generate from
the same draws of p₁ with the exact score (jittery against smooth paths, the same marginals), `ScoreField` shows
∇log p_t as compressed arrows and `DensityEvolution` the bands of p_t. Flow matching (t = 0 noise, t = 1 data):
`FlowMatching` gives the exact marginal velocity for Gaussian-mixture targets, `ot_pairs` minibatch OT couplings,
`RectifiedFlow` reflow with a kernel estimate of the velocity (approximate, and labelled so), `straightness` and
`path_energy`, and `FlowPaths` draws the paths. Bridges: `brownian_bridge`, `SchrodingerBridge` (entropic OT with
ε = 2σ² for a Brownian reference, joined by Brownian bridges; it tightens into the OT plan as σ → 0) and `I2SBToy`
(degraded observations restored by bridges to draws of the exact posterior, in place of a trained network).
Three flagships put it together: [`flagship_mit.py`](examples/math/prob/flagship_mit.py) (noise and back),
[`flagship_dartmouth.py`](examples/math/prob/flagship_dartmouth.py) (transport on simplices, coarse to fine) and
[`flagship_eth.py`](examples/math/prob/flagship_eth.py) (restoring from an observation). Every example stays under
20 ms of Python a frame (p95, 480 × 270).
Coarse-to-fine Beckmann transport (J. Herter, "Discrete Beckmann Transport on Products of Simplices"), exactly as in
the paper: a `HierarchicalCode` writes each word as a vertex of a product of simplices, each level interpolating on its
own schedule (1 − t)^{a_k}; `DBTMField` evaluates the exact autonomous field (Prop. 3.3, in the form b = a_k M (p̄ − x)
of Lemma 3.6) on a time grid, integrates its flow (midpoint steps, re-projected onto the affine hull, absorbed within
0.02 of a vertex), and gives the commitment times t*_k (Thm. 4.5), the flow times ς*_k and per-level posteriors and
entropies; `CoarseToFine` replays prior particles on a `ProductSimplex` (violet once the cluster is resolved, sky once
the word is) and `CommitmentPlot` draws the posterior entropy of each level with t*_k. Only what the paper proves is
claimed (docstrings cite the propositions); the graph tool above is classical Beckmann and separate from it.

## Chemistry

```python
from splinx import chem
caffeine = chem.molecule("caffeine")                       # bundled: water, benzene, caffeine
caffeine.draw(20, 20, 200)                                 # ball and stick; double bonds drawn double
aspirin = chem.molecule("aspirin")                         # from PubChem once, then from the cache
aspirin.draw(240, 20, 200, style="sticks", labels="heavy")
caffeine.draw(460, 20, 200, highlight=caffeine.select("N"), camera=sx.orbit(t))
```

`chem.molecule` takes a name, `cid=2244`, `smiles="CC(=O)Oc1ccccc1C(=O)O"` or a file (`.xyz`, `.sdf` / `.mol`,
`.pdb`). Names are looked up in the bundled molecules, then the cache (`chem` in the cache folder, see
[Storage](../../docs/storage.md), or `$SPLINX_CHEM_CACHE`), then PubChem's public REST API: the 3D conformer with its bond orders, or the 2D structure
with a warning when there is none. Offline, a molecule that isn't cached raises a `ConnectionError` saying so.
`chem.from_smiles` embeds a SMILES in 3D locally if RDKit is installed. XYZ files with several frames read as a
list of molecules; their bonds come from distances (closer than the covalent radii plus 0.4 Å).

`m.atoms`, `m.bonds`, `m.orders` and `m.formula()` describe a molecule; `m.select("N")`, `m.select("heavy")`,
`m.select(ring=True)` or indices pick atoms for `highlight=` and `labels=`. `style` is `"ball-and-stick"`,
`"spacefill"`, `"sticks"` or `"wireframe"`; `color={"C": "#333366"}` overrides the element colours. The drawing is
vector shapes sorted back to front, so `sx.FadeIn(lambda: caffeine.draw(…))` works and
`sx.Camera3D(lambda cam: caffeine.draw(…, camera=cam), lambda u: sx.orbit(u))` turns it;
`render="image"` draws true shaded spheres and cylinders into a `Scene3D` z-buffer instead.

```python
caffeine.draw(20, 20, 200, style="skeletal")               # the textbook drawing: corners, N and O letters
U = chem.Unfold(caffeine, 240, 20, 200)                    # ... unfolding into the 3D molecule
sx.add(U.flat); sx.wait(1); sx.play(U, duration=3)
sx.play(U.orbit(turns=1), duration=4, ease="linear")
```

`style="skeletal"` draws the 2D structure as in a textbook (carbons as corners, heteroatoms as letters with their
hydrogens, hydrogens on carbon left out, a ring's double bonds with their second line inside the ring);
`"structural"` writes every atom out. The 2D coordinates are PubChem's depiction, fetched and cached with the 3D
conformer, or the conformer projected onto its best plane. `chem.Unfold` first turns the conformer (rigidly) to lie
as close as possible to the drawing, so atoms move as little as they can; then the drawing inflates: atoms rise out
of the plane, lines thicken into sticks, corners and letters become balls, hydrogens grow out of their atoms and
ink turns into the element colours, while the camera tilts back. `reverse=True` (or `chem.to_2d`) folds it flat.

```python
helicene = chem.molecule("hexahelicene")                   # can't be drawn flat: redrawn from its 3D shape
helicene.draw(20, 20, 200, style="skeletal")
chem.molecule("strychnine").draw(240, 20, 200, style="skeletal")   # wedges and hashes at its stereocentres
```

Molecules that can't be drawn flat get what textbooks do. A depiction with atoms on top of each other, rings
overlapping or many crossing bonds (PubChem draws hexahelicene's end rings over its first ones) is drawn again from
the conformer: projected onto its best plane, then relaxed so rings are regular and bonds one length, keeping which
part lies over which. Where two bonds cross, the one further back (by the conformer's depth) is broken around the
one in front, as in a knot diagram; in a helix, cage or bridged ring the bonds further back are drawn a little
thinner and dimmer. Stereocentres get solid and hashed wedges, narrow at the stereocentre: the record's own when it
has them (a wedged hydrogen is then written out), else one per stereocentre from the conformer's handedness. The
unfolding starts from exactly this drawing; gaps close, wedges and hashes widen into sticks as the molecule rises.
`chem.layout` has the pieces (`layout_problems`, `relaxed_layout`, `crossings`, `stereo_bonds`).

```python
sn2 = chem.textbook("sn2").place(20, 40, 560)
sn2.play()                                                  # ends on the whole scheme
U = sn2.unfold(size=130)                                    # its products unfold from exactly that picture
sx.play(U, duration=3); sx.play(U.orbit(turns=1), duration=6, ease="linear")
d = chem.drawing(caffeine, 20, 20, 200, lone_pairs=True)    # a placed 2D drawing, as schemes draw molecules
sx.add(d); sx.play(d.unfold(), duration=3)
```

Every textbook-style 2D drawing — `chem.drawing(m, x, y, size)`, a scheme's molecules (`rxn.product(i).drawing()`,
`rxn.reactant(i).drawing()`) and the textbook reactions — is one `chem.Drawing2D`: atom positions on the page,
bonds with their orders, wedges and hashes, letters with written-out hydrogens, charges, lone pairs, colours and
line widths, drawn by one renderer. `chem.Unfold.from_drawing(d)` (or `d.unfold()`, `rxn.product(i).unfold()`)
unfolds a drawing already on screen: its first frame is exactly that drawing, at its scale. The conformer is turned
rigidly onto the drawing as it lies (never mirrored), the drawing's lines thicken into sticks while its letters,
lone pairs and lines fade, written-out hydrogens move to their places in 3D, charges become small signs by their
atoms (`charges="fade"`: gone), and an ion alone becomes one ball. `rxn.unfold(which="products")` (`"reactants"`,
`"all"`) turns every chosen molecule in place while the plus signs, the arrow and its conditions fade
(`keep_scheme=True`: they stay); a textbook reaction's `unfold` starts from the scheme its `play` ends on, so there
is no cut. A skeletal `chem.draw` returns a scene whose `.unfold()` starts from exactly that picture as well;
`size=` zooms the 3D molecules to fill that many pt. `examples/chem/sn2_to_3d.py` plays SN2, unfolds the products
and turns them.

### A world of molecules

```python
U = rxn.unfold(which="all", size=170)                       # a scheme into 3D, as above
sx.play(U, duration=3)
world, eye0 = chem.World.from_unfold(U, W, H)               # its last picture exactly, as a world
for p in places:                                            # a crowd, fading in
    world.add(chem.molecule("caffeine"), at=p, turn=chem.turn((0, 0, 1), 30), opacity=0)
world.stars(600, radius=400); world.floor(z=-30, extent=180)
keys = [(0, eye0), (0.3, chem.Eye((0, 60, 0), -60, 25, 5, 200)), (1, chem.Eye((8, 3, 2), 60, 20, 45, 30))]
sx.remove(U.figure)
sx.play(sx.Animate(lambda u: world.draw(0, 0, W, H, chem.eye_path(keys, u))), duration=20, ease="linear")
```

`chem.World` holds many molecules in one space (`world.add(m, at=, turn=, scale=, opacity=)` returns an item whose
`at`, `turn`, `scale` and `opacity` can change every frame) with a field of tiny atoms (`stars`) and a faint floor
grid (`floor`), drawn back to front across all molecules. `chem.Eye(target, az, el, scale, distance)` sees it:
`scale` pt per Å at the target, `distance=None` orthographic, else in perspective from that many Å, so a camera can
fly through the crowd and pass close to one molecule; `chem.eye_path(keys, u)` passes smoothly through key eyes,
blending the perspective through 1 / distance (orthographic into perspective without a jump). Molecules further
behind the target fade into the background (`fog=(start, end)` Å, `haze`), atoms right in front of the eye fade out
(`near`), and molecules small on screen are drawn as a few compound shapes, one per colour and shade (level of
detail): 170 molecules with stars and floor stay around a thousand shapes a frame. `World.from_unfold(U, W, H)`
turns an unfolding's molecules into the world's first items and returns the orthographic eye that draws exactly
its last frame, so the world starts with no cut. `examples/chem/diels_alder_world.py`: cyclopentadiene and maleic
anhydride, drawn by hand (`m.with_drawing`), react to the endo adduct; the scheme unfolds and the camera flies
through a crowd of the three molecules, past the product's cage.

`chem.reaction3d(rxn)` is the reaction in 3D, atom for atom (by `rxn.mapping`): each reactant's conformer is turned
onto the atoms it becomes in the product, so the reactants meet in the orientation the product implies (the
Diels–Alder endo adduct: the anhydride's C=O groups under the diene). `r.positions(u)` drifts them together from
`apart` Å until the forming bonds are `contact` Å long (u = `meet`), then moves the atoms into the product (u =
`done`); `r.sticks(u)` grows the bonds that form and slides double bonds into single ones (a fractional order),
`r.molecule_at(u)` is the picture at u as a molecule.

`world.add_reaction(r, at=, phase=, period=, every=, repeat=, spin=, drift=)` puts the reaction into a world,
happening over and over: cycle k starts at `phase + k × every` s, runs u from 0 to 1 in `period` s and fades in and
out at its ends (`at` may list one place per cycle, so it fires somewhere else each time). Many items can share one
`r`; `world.draw(x, y, W, H, eye, t=t)` sets them all to time t. Far reactions are a few grouped shapes, like far
molecules. `examples/chem/diels_alder_world_reactions.py`: after the unfold, the Diels–Alder fires all
through the world at staggered times (64 pairs, three places each) and the camera passes close to one pair as it
reacts, endo, before settling on the product's cage.

`chem.trajectory(path)` reads many frames of one molecule: a multi-frame XYZ, a multi-model PDB (MODEL / ENDMDL,
CONECT bonds) or a multi-record SDF (its bonds and orders), a list of molecules or an array of frames with
`elements=`; numpy only. Bonds are perceived once from frame 0, so the bond graph stays the same in every frame.
`tr.frame(i)` is a frame as a Molecule, `tr.positions(u)` the atoms at any u (a cubic through every frame, or
`interp="linear"`), `align=True` turns every frame onto frame 0 (Kabsch over the heavy atoms) to take out the
tumbling, `smooth=σ` (frames) takes out the fastest jitter and `loop=True` runs the last frame back into the first.
`tr.place(x, y, size, camera=…)` then `sx.play(tr, duration=8)` plays it at a fixed framing (no breathing, no
jumps; linear in time), and `world.add(tr, period=8, bounce=True)` plays it over and over in a `chem.World`.
`examples/chem/butane_md.py`: n-butane hopping between anti and gauche, from a short Langevin dynamics run of a
small classical force field computed in the script (550 K, 9 ps at a third of a picosecond per second), next to the
torsion energy curve and the histogram of the angles visited.

### Surfaces and volumetric data

```python
vdw = chem.surface(caffeine, "vdw")                         # smooth union of van der Waals spheres
sas = chem.surface(caffeine, "sas", probe=1.4)              # solvent accessible
rho = chem.surface(caffeine, "density", level=0.002)        # promolecular density, e/bohr³
orb = chem.cube("homo.cube")                                # a Gaussian .cube file → Volume
lobes = orb.isosurface(orb.enclosing(0.9))                  # + and − lobes enclosing 90 % of ψ²
```

`chem.surface` returns a `Surface`: closed meshes (`s.parts`, each a `Mesh` and a sign: ±1 for an orbital's lobes, 0
for a molecular surface), with `s.area()` and `s.volume()`. The meshes come from `sx.isosurface` (marching
tetrahedra in numpy, smoothed, normals from the field's gradient). The van der Waals surface is the level 1 of a sum
of Gaussian blobs, each exactly 1 at its atom's van der Waals radius, so a lone atom is its sphere and the crevices
between atoms fill smoothly instead of meeting in creases; the solvent-accessible surface grows every radius by the
probe's. The promolecular density sums free atoms' densities, each occupied shell a Slater-type orbital with
Slater's-rules exponents: no bonding or polarisation, a picture of where the electrons are rather than a computed
density; its 0.002 e/bohr³ surface sits close to the van der Waals one. `chem.cube(path)` reads a Gaussian cube file
(the grid in Å, its atoms as `v.molecule`); `v.isosurface(level)` gives the + lobes at +level and the − lobes at
−level, `v.enclosing(0.9)` the level enclosing 90 % of ψ², and `chem.write_cube` writes one.

```python
world = chem.World()
mol = world.add(caffeine)
world.add_surface(vdw, follow=mol)                         # moves and turns with the molecule
world.draw(0, 0, 960, 540, chem.Eye(target=tuple(caffeine.coords.mean(0)), scale=40))
vdw.draw(20, 20, 300, camera=sx.Camera(-60, 20))            # or alone in a square, with its molecule
```

`world.add_surface(s, follow=item)` draws a surface translucent among the molecules: each closed part is a handful
of compound shapes — its silhouette (only the side facing the eye: the region where the normals face it, cut
smoothly through the triangles, so the outline is smooth), nested highlight bands where the Lambert term passes
fixed steps, and a lighter rim along the outline — rather than a shape per triangle. Each part is placed in the
depth order where the fewest atoms and bonds it overlaps end up on the wrong side of its front (atoms inside a lobe
show through it, atoms in front of it cover it). Parts small on screen use a decimated mesh (triangles about 8 pt
across), so the cost stays flat as a surface recedes. Lobes are `#1EAAF3` (+) and `#9C9AE8` (−) unless `colors=`
says otherwise; `opacity`, `alpha` (the body), `bands` and `rim` set the look.

### Orbitals

```python
o = chem.orbital("3d_xy")                                  # hydrogen-like; or chem.orbital(3, 2, -2), Z=1
lobes = o.surface()                                        # ± lobes enclosing 90 % of ψ²
h = chem.huckel(chem.molecule("butadiene"))                 # Hückel π orbitals
h.homo.energy, h.lumo.energy                               # 'α + 0.618β', 'α − 0.618β'
world.add_surface(h.homo.surface(), follow=world.add(h.molecule))
```

`chem.orbital` is an exact hydrogen-like orbital (real spherical harmonics, radial functions with generalized
Laguerre polynomials; names like `"2p_z"`, `"3d_x2-y2"`, `"3d_z2"` or `(n, l, m)`), sampled on a box holding 99.95 %
of it; `o.surface()` is its lobes at the |ψ| enclosing 90 % of ψ² (`fraction=`), `o.nodes()` its radial and angular
node counts. `chem.huckel(m)` is the simplest model of a planar conjugated π system: one p orbital per π atom
(found from the bond orders: atoms in double or aromatic bonds, plus O / N / S lone pairs next to them), no overlap
between them, α on each atom and β between bonded neighbours only. `h.mos` (lowest energy first) have energies
α + xβ (`mo.x`: ethene ±1, butadiene ±1.618 and ±0.618, benzene 2, 1, 1, −1, −1, −2; β < 0), orthonormal
`coefficients`, an occupation from the π electron count, and `nodes` (π bonds whose coefficients change sign);
`h.homo` and `h.lumo`. Heteroatoms use the textbook parameters α + hβ and kβ (carbonyl O h = 1, k = 1; ring or ether O
h = 2, k = 0.8; pyridine N h = 0.5; pyrrole N h = 1.5, k = 0.8). For maleic anhydride that is the C=C, both C=O and
the ring O between them — a reasonable picture of its LUMO (opposite signs on the C=C carbons, nothing on the ring
O), not a calculation. `mo.surface()` adds a Slater 2p orbital per π atom along the local normal of the π system
with the Hückel coefficients and returns its lobes (`mo.flipped()` changes the overall sign, a convention).

`examples/chem/diels_alder_orbitals.py`: cyclopentadiene's HOMO above maleic anhydride's LUMO, drifting together
in the endo orientation along `chem.reaction3d`'s approach; at both termini the facing lobes share a colour and the
region where ψ_HOMO · ψ_LUMO > 0 lights up between them (in-phase overlap at both ends: the [4 + 2] cycloaddition is
symmetry-allowed), then the lobes fade as the σ bonds form. No text, palette colours only.

### Proteins

```python
p = chem.protein("1UBQ")                                   # RCSB's mmCIF once, then the cache; or a .cif / .pdb file
p.chains, len(p), p.sequence()["A"][:10]                   # ['A'], 76, 'MQIFVKTLTG'
"".join(p.ss[:20])                                          # 'EEEEEEECCEEEEEEEECCC': H, G (3₁₀), E, C
hiv = chem.protein("1HSG")                                  # HIV-1 protease with indinavir
hiv.ligands                                                 # [Ligand('MK1', 'B', 902, 45 atoms)]
pocket = hiv.select("byres (protein and within 4.5 of ligand)")   # atom indices; hiv.pocket() its residues
```

`chem.protein` reads a structure from the Protein Data Bank by its ID (RCSB's mmCIF, else the PDB file, kept in
`chem/pdb` in the cache folder) or from a file (`.cif`, `.pdb`, gzipped or not), in numpy only: the first model (or
`model=`), the first of alternate locations, chains and residues in author numbering, the amino-acid chain split at
breaks (`p.segments`), hetero groups that are neither polymer nor water as `p.ligands` (each with its atoms as a
Molecule), and waters. Secondary structure comes from the file's own records (`HELIX` / `SHEET`, `_struct_conf` /
`_struct_sheet_range`); without them it is assigned from the backbone's hydrogen bonds as DSSP does (the
electrostatic N–H···O=C energy with hydrogens placed along the bisector, α and 3₁₀ helices from consecutive turns,
strands from bridge ladders; no π helices, turns, bends or bulge rules, so element ends can differ from DSSP's by a
residue). `p.assign_ss()` assigns it anyway; `p.ss_source` says which. Selections are a small language: `chain A`,
`resi 10-20` (or `5+8+10-12`), `resn HIS+LYS`, `name CA`, `element N`, `protein`, `ligand`, `water`, `backbone`,
`sidechain`, `helix`, `strand`, `coil`, `all`, `within 4.5 of …`, `byres …`, with `and`, `or`, `not` and brackets.

```python
p.draw(20, 20, 400, camera=sx.Camera(-60, 20), color="ss")  # the cartoon; "chain", "rainbow" or f(residue) too
sx.play(p.grow(20, 20, 400, camera=lambda u: sx.Camera(-80 + 60 * u, 20)), duration=8)   # built from N to C
it = world.add(p)                                           # in a chem.World: it.upto, it.at, it.turn per frame
```

`p.draw` is the textbook cartoon. The backbone is a Catmull–Rom spline through the Cα atoms (through neighbour
averages in strands, which irons out the pleat); its ribbons are turned by guide vectors from each residue's C=O,
made perpendicular to the curve and flipped when they point against the previous one, so a ribbon never makes a
half twist (in a helix the broad face looks out from the axis, in a sheet it lies in the sheet). Helices are flat
ribbons (`helix="tube"`: round tubes), strands broad arrows ending in an arrowhead at their C-terminal residue,
loops thin tubes, the cross-sections changing smoothly between them; 3₁₀ helices are drawn as helices, helices
under three and strands under two residues as loops. Colours: `"ss"` (helix `#1EAAF3`, strand `#6B67EE`, loop
`#C9C6FF`), `"chain"`, `"rainbow"` (N → C, blues to violet), one colour, a dict by code or a function of the residue.

It is drawn as vectors without a shape per triangle: the closed ribbon mesh is one piece per residue; each frame the
triangles facing away are dropped, the rest are cut along the light into a few nested bands (plus a shade and a dark
rim along the outline), and every band of every piece is outlined into one subpath. Pieces are depth-sorted (with
the atoms of a World), and pieces that do not overlap on screen share their compound shapes: ubiquitin at 600 pt is
about 75 shapes and 13 ms of Python per frame, 8 ms at 300 pt. Fewer spline samples (and, for big proteins or small
pictures, several residues per piece and fewer bands) are used when residues are small on screen; GroEL–GroES
(8015 residues) at 600 pt takes about 250 ms.

```python
hiv.draw(20, 20, 400, color="chain", sticks=hiv.pocket(), labels="resn ASP and resi 25",
         extent=14, center=hiv.ligands[0].molecule.coords.mean(0))   # into the binding pocket
p.draw(20, 20, 400, surface="vdw", highlight=[47], labels=[47])    # Lys48, under a translucent skin
```

Ligands are drawn in ball and stick with light carbons (`ligands=True`: every hetero group but crystallisation
additives such as sulfate or glycerol; or a list of them), the side chains of `sticks=` (a query or residue indices,
e.g. `p.pocket(cutoff=4.5)`: the residues within 4.5 Å of the ligand) as sticks, each residue an item of its own so
it is depth-sorted with the cartoon; all of them move with the cartoon in a World (`item.ligand_items`,
`item.stick_items`). `highlight=` colours residues in ink, `labels=` names them ("Lys48", or "A:Asp25" with several
chains) beside their Cα. `surface="vdw"` / `"sas"` (or `p.surface(kind)`, kept once made) is the molecular surface of
the protein's heavy atoms, smooth and coarse enough for a protein (soft Gaussian blobs, κ = 1.2, on a 1 Å grid under
5000 atoms, 1.5 Å under 20000, else 2 Å; cavities under 2 % of the outer area left out), drawn translucent over the
cartoon (lavender, `alpha=0.2`, two bands, no rim; any `World.add_surface` look can be passed). Ubiquitin's is 40 k
triangles made in 0.06 s and adds about 11 ms per frame at 600 pt; HIV protease's (1600 atoms) 91 k in 0.16 s;
GroEL–GroES's (58 000 atoms) 0.7 M in 2.4 s.

`examples/chem/protein_cartoon.py`: ubiquitin built as a cartoon from its N terminus to its C terminus, the strands'
arrows and the helices taking shape as the chain reaches them, then turning once before its translucent surface
fades in. No text, palette colours only.

### Reactions

```python
rxn = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ")
rxn.draw(20, 40, 560)                                      # reactants + … → products, one bond length
sn2 = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"], above="H₂O")
sn2.draw(20, 160, 560, lone_pairs=True)                    # charges from the records, lone pairs as dots
chem.reaction("acetic acid + ethanol <=> ethyl acetate + water", above="H₂SO₄", below="Δ, 2 h")
```

`chem.reaction` takes lists of molecules (or names), or one string `"A + B -> C + D"` whose names
`chem.molecule` resolves. The arrow is `->` (→), `<=>` (⇌, two half-headed arrows) or `=>` (⇒, a
retrosynthetic step); `above` / `below` are its conditions, with unicode sub- and superscripts, Greek letters and
formula digits set as LaTeX (`"H2SO4"` and `"H₂SO₄"` both give H₂SO₄; anything with `$` or `\` is kept as LaTeX).
`rxn.draw(x, y, width)` lays the scheme out on one line in the textbook way: every molecule skeletal at one bond
length (`bond=` pt, else from the width, at most width / 15, the scheme centred), centred on the arrow's line,
plus signs and the arrow spaced in bond lengths, the arrow long enough for its conditions. Heteroatoms are letters
in their colours with their hydrogens (H₂O and HO⁻ written H first), formal charges come from the SDF records
(`m.charges`, `m.charge`), `lone_pairs=True` draws each heteroatom's lone pairs as dots on the free sides of its
letter. Double bonds follow the journal style: a ring's second line inside the ring, a chain's on the side of its
neighbours, centred when they balance (C=O). `show="reactants"` (or `"products"`, or some of
`("reactants", "arrow", "products")`) draws parts; `rxn.before` and `rxn.after` are fixed drawing functions of the
reactants and of the whole scheme, for `sx.add` and transitions. Bundled for offline use: hydroxide,
bromomethane, methanol, bromide, butadiene (drawn s-cis), ethylene, cyclohexene, acetic acid, ethanol and ethyl
acetate.

```python
rxn = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ").place(20, 40, 560)
sx.add(rxn.before)                                         # the reactants
sx.play(rxn.animate(), duration=5)                         # the ring closes in place, then moves across
rxn.mapping, rxn.changes()                                 # which atom becomes which; bonds broken / formed
```

`rxn.animate()` morphs the reactants into the products. Atoms are paired by `rxn.mapping`
(`{(reactant, atom): (product, atom)}`): by element along the bond graphs, a greedy common-substructure growth
from every seed pair, keeping the pairing that changes the fewest bonds and improving it by swapping atoms of one
element; hydrogens follow their heavy atoms; `chem.reaction(…, mapping={(0, 0): (1, 0)})` fixes pairs by hand (an
isotope label, say). `rxn.changes()` lists the bonds broken, formed and changed in order. Each product is turned
(in 30° steps, mirrored when that fits better and it has no wedges) to lie like the reactant atoms it is made of,
so atoms travel the least. The play is choreographed the way a lecture animates a reaction. First the reaction
happens in place, left of the arrow: the reactants slide together (pieces whose bonds all stay move rigidly,
turning as one; pieces that would run into each other arc apart, one over, the other under) while the bonds that
break shrink back to their atoms, the bonds that form grow out of theirs, a double bond's second line slides into
the first (or out of it), letters whose hydrogens or charge change cross-fade, lone pairs used up fade and atoms
without a partner drift off: the transformation itself is what the eye sees. Then the product rises into a lane
below the arrow (above it when the conditions are written below; `lane=` chooses), glides past the arrow while it
draws in and its conditions fade in, and settles into its place; the reactants come back in theirs once it has
left (`keep=False`: they don't, and the play ends on `rxn.result`), so no letter is ever drawn twice at one spot
and no frame has a label overlapping another or a line through one (every frame is tested with `sx.check`).
`arrow=False` starts with the arrow drawn. The first and last frames are exactly the still drawings; a frame takes
a few milliseconds.

```python
sn2 = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"]).place(20, 60, 560, lone_pairs=True)
oh, mebr = sn2.reactant(0), sn2.reactant(1)
attack = chem.curly(oh.lone_pair(0), mebr.atom(1))          # O's lone pair → C
leave = chem.curly(mebr.bond(1, 0), mebr.atom(0))           # the C–Br bond's pair → Br
sx.add(sn2.before); sx.play(attack.animate(), leave.animate())
```

`chem.curly(from_, to)` draws an electron-pushing arrow on a placed reaction: from a lone pair
(`m.lone_pair(i)`, or `m.lone_pair(i, k)` for the k-th as drawn; without k the pair giving the cleanest arrow), a
bond (`m.bond(i, j)`, from its middle) or an atom, to an atom (stopping just short of its letter or corner), a
bond's middle, or a pair of atoms `(a, b)`: the place between them where a bond forms (the Diels–Alder arrows
point there). It is a smooth cubic Bézier bulging away from the molecules, made rounder or flipped to the other
side when it would cross a letter, a charge or a plus sign. `kind="pair"` (default) has a full head,
`kind="single"` a one-barbed fish-hook for one electron; `side=±1` forces the side, `bend` scales the bulge,
`color` and `width` (default the bond width) change the look. The arrow is a drawing function, so `sx.Create`,
`sx.Write` and `sx.FadeOut` take it; `arrow.animate()` draws it in from the tail with its head riding at the tip.
`rxn.place(…, lone_pairs=[oh.atom(0)])` shows lone pairs only on the atoms named.

```python
sn2 = chem.textbook("sn2").place(20, 40, 560)               # bundled, with its curly arrows
sn2.play()                                                 # arrows, a hold, then the reaction
```

`chem.textbook(name)` gives a bundled textbook reaction with its mechanism (no network): `"sn2"` (hydroxide comes
in from the back of bromomethane's carbon, opposite the bromine; the transition state is held in brackets with ‡,
its breaking and forming bonds dashed and δ− on O and Br; the C–H bonds flip like an umbrella, the Walden
inversion, a wedge and a hash changing sides), `"diels-alder"` (three arrows round the forming ring: ethylene's
π bond to C1, C1=C2's π bond into C2–C3, C3=C4's π bond to the far ethylene carbon), `"acid-base"` (hydroxide
takes acetic acid's proton) and `"esterification"` (the Fischer scheme, mapped as the labelling experiments
found: the ester's oxygen is the alcohol's). A `Mechanism` has `.reaction`, `.arrows`, `place` / `draw` (the
arrows on the reactants) and `play(arrows=0.8, hold=1.6, react=5)`, which adds the reactants, each arrow drawn
in, a hold to read them, and the reaction to the animation. `rxn.animate(ts=True)` holds any reaction's
transition state this way. `place(…, plus=False)` draws the reactants side by side without a plus sign
(partners in a mechanism) and `hydrogens=[m.atom(i)]` writes hydrogens out with their bonds (the proton an acid
gives up). `examples/chem/sn2.py`, `diels_alder.py` and `acid_base.py` play them; `mech.unfold()` turns the
scheme they end on into 3D (`sn2_to_3d.py`).

## Tests

```sh
cd clients/python
uv run --no-project --with pytest --with numpy --with pillow python -m pytest -q tests
```

They run against a real headless engine (build `splinx-cli` first).
