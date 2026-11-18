---
name: splinx-figures
description: Static figures and diagrams in Splinx (plots, geometry, labelled diagrams, data figures, 3D stills). Use when the user asks for a figure, diagram, plot or illustration that does not move.
---

# Static figures in Splinx

## Workflow

1. **Ask** (one question card) only what lacks an obvious default: content, size or aspect, light or dark.
2. **Choose the route.** A few shapes or a small diagram: the drawing tools (draw_shape, draw_path, add_text,
   set_paint, transform; `list_commands` finds any command). Anything with data, repetition, LaTeX, plots, 3D or
   chemistry: a script run with `script_run`.
3. **Call `find_examples`** and adapt the closest example. **Build** in named helpers, one per part (clicking an object in the app jumps to its line):

```python
import numpy as np
from splinx import draw as sx

W, H = 480, 300

def axes():
    P = sx.Plot(48, 24, 400, 230, (0, 6.3), (-1.2, 1.2))
    P.frame(xl=r"$t$", yl=r"$\sin t$", grid=True)
    return P

def figure():
    P = axes()
    xs = np.linspace(0, 6.3, 200)
    P.line(xs, np.sin(xs), "#0500B5", 1.6)

sx.single("sine", W, H, figure, check=True)
```

4. **Check** after building or editing: `check_layout` (the open document's overlaps, off-canvas, crossed or
   covered labels, tiny text, with ids and script lines; `sx.check()` in scripts), fix each, check again; then `screenshot`.

## Layout

- Units are points, y down, origin top-left. Measure before placing: `sx.texw`, `sx.texbox`; place relative to
  other parts with `sx.next_to`, `sx.arrange`, `sx.to_edge`, `sx.grid` instead of hand-tuned offsets.
- `sx.tex` puts the baseline at y; `anchor="center"` centres it.
- Plots: `sx.Plot(x0, y0, w, h, xlim, ylim)`; data coordinates inside are y up. Number lines `sx.NumberLine`,
  matrices `sx.matrix`, tables `sx.Table`, shapes from the geo pack (`sx.polygon`, `sx.angle`, `sx.union`).
- 3D objects that stay editable (a 3D logo, a box, a bottle, a model, textures): `splinx-3d` (`sx.extrude`,
  `sx.revolve`, `sx.model`, `sx.solids`).
- Mathematical 3D (surfaces, graphs of f(x, y), level sets, vector fields): `sx.Scene3D` with `S.surface`, solids
  and `sx.Camera`.

## Checklist

- Palette colours only (CLAUDE.md, House style); the dark backgrounds with light ink, or white with navy ink.
- One stroke width family (hairlines ~0.6 pt for grids, ~1.2–1.8 pt for the subject).
- Emphasis on dark backgrounds: `glow=True` on the subject (any shape, `P.line`, `sx.arrow`) gives a halo in its
  colour; `shadow=True` and `blur=` add depth. One or two glowing things, never everything.
- No labels on labels, nothing off the canvas, nothing below ~7 pt as shown.
- Flowcharts, pipelines, networks: group box and text, join groups with `connector.create`
  (`sx.connect`; elbow, curved, label), then `diagram.layout` (`sx.layout`). No loose arrows.
- A diagram of relations (sets, objects and arrows, labelled parts): declare it with `sx.Penrose` (`python_help("diagram")`):
  shapes with `"?"` parameters, `D.ensure("contains", A, B)`, `D.encourage("near", label, A)`; the optimiser places it.
  First try a bundled domain (Venn/sets, graphs, vectors, geometry, simplicial, trianglemesh, exterior): one line,
  `sx.penrose("sets", "Set A, B\nSubset(B, A)\nAutoLabel All", theme="light")` on a white page; DDG figures:
  `examples/diagram/crane/`.
- Only the figure's own labels: no title or caption unless asked.
- Interactive figures: `sx.slider`, `sx.checkbox`, `sx.color` become controls in the Script panel.
- For an organisation (a talk at a university or company): its brand colours, as in `splinx-slides` (Brand palette).
