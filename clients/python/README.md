# jonzier (Python)

Draw figures with Jonziér from Python: a client for the control protocol and a drawing API.

```python
import numpy as np
from jonzier import draw as jz

jz.OUT = "figs"

def frame(k):
    x = np.linspace(0, 1, 400)
    jz.poly(np.c_[20 + 260 * x, 80 - 40 * np.sin(6 * x + k / 4)], stroke="#0500b5", width=1.5, fill=None)
    jz.tex(rf"$t = {k / 24:.2f}$", 20, 20, 9)

jz.frames("wave", 24, 300, 160, frame, workers=4)   # figs/wave-1.pdf … wave-24.pdf
```

## How it talks to Jonziér

- `Session()` starts `jonzier-cli serve --stdio`: a headless engine of its own (no window, no frame waits). It
  finds the binary through `$JONZIER_CLI`, the PATH, or this repository's `target/release` / `target/debug`.
- `Session.connect(7980)` talks to a running desktop app (`jonzier --control 7980`) to watch a figure appear.
- Drawing calls are queued and sent as one `batch` per frame. Every shape carries its own `appearance`
  (fill, stroke, width, dash, opacity), so the engine keeps no selection or paint state.
- `frames(..., workers=N)` renders frames in N forked processes, each with its own engine.
- A failing call raises `JonzierError` with the command, its params and the line of your script that drew it.

On a test figure (a curve, 300 dots, 12 circles, two LaTeX labels, 3 frames) the old helpers took 3.3 s through
the desktop app; this package takes 0.05 s headless, with pixel-identical PDFs.

## The drawing API

The names match the figure helpers it replaces, so a script ports by changing its import:

| | |
|---|---|
| documents | `doc(name, W, H)`, `single(name, W, H, draw)`, `frames(name, n, W, H, draw, workers=1)` |
| look | `paint(fill, stroke, weight, dash, cap)` sets the default; `style(**kw)` is a `with` block; every primitive takes `fill=`, `stroke=`, `width=`, `dash=`, `cap=`, `opacity=` |
| shapes | `poly(P, closed)`, `multi(paths)`, `circle(x, y, r)`, `rect(x, y, w, h)`, `dots(P, r, col)`, `arrow(a, b)`, `image(rgb, x, y, w, h)` |
| text | `tex(latex, x, y, size, color, anchor, bg)` (glyph outlines through tectonic; `tex.set_preamble` for fonts and macros), `texw(latex, size)` |
| plots | `Plot(x0, y0, w, h, xlim, ylim)` with `frame`, `line`, `lines`, `steps`, `area`, `dots`, `heat`, `text`; `legend`; `cmap` |
| handles | primitives return a `Pending`; `opacity(handle, pct)` changes a queued shape for free; `handle.id` sends the queue and returns the new object's id |

Low level: `s = Session(); s.queue(command, **params)`, `s.flush()`, `s.ex(command, **params)`, `s.call(method, params)`.

## Tests

```sh
cd clients/python
uv run --no-project --with pytest --with numpy --with pillow python -m pytest -q tests
```

They run against a real headless engine (build `jonzier-cli` first).
