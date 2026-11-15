# Examples for splinx.math.sampling. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% sample_function
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-sampling-sample_function", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 440, 220, (-5, 5), (-4, 4))
    pieces = sm.sample_function(np.tan, -5, 5, P)     # [(xs, ys)], cut at the poles, dense where it bends
    for xs, ys in pieces:
        P.line(xs, ys, col=t.sky, w=1.2)            # clipped to the window
        P.dots(xs[np.abs(ys) < 4], ys[np.abs(ys) < 4], r=1.1, col=t.lilac)
    n = sum(len(xs) for xs, _ in pieces)
    sx.text(f"{len(pieces)} pieces, {n} samples", 20, 260, 10, t.soft)

# %% clip_polyline
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
s = np.linspace(0, 6 * np.pi, 600)
pts = np.c_[240 + (20 + 9 * s) * np.cos(s), 135 + (20 + 9 * s) * np.sin(s)]   # a spiral in pt
box = (150, 70, 350, 200)
runs = sm.clip_polyline(pts, box)            # the parts inside the box, cut at the exact crossings
with sx.doc("math-sampling-clip_polyline", 480, 270):
    sx.background(t.bg)
    sx.polyline(pts, stroke=t.ghost, width=1.0)
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], fill=None, stroke=t.soft, width=0.8, dash=[4, 3])
    for r in runs:
        sx.polyline(r, stroke=t.sky, width=1.8)
    sx.text(f"{len(runs)} runs inside", 20, 258, 10, t.soft)

# %% clip_segments
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
rng = np.random.default_rng(3)
A, B = rng.uniform([0, 0], [480, 270], (60, 2)), rng.uniform([0, 0], [480, 270], (60, 2))
box = (140, 60, 340, 210)
keep, t0, t1 = sm.clip_segments(A, B, box)    # Liang–Barsky, all at once
with sx.doc("math-sampling-clip_segments", 480, 270):
    sx.background(t.bg)
    sx.multi([[a, b] for a, b in zip(A, B)], stroke=t.ghost, width=0.8)
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], fill=None, stroke=t.soft, width=0.8, dash=[4, 3])
    d = B - A
    inside = [[A[i] + t0[i] * d[i], A[i] + t1[i] * d[i]] for i in np.flatnonzero(keep)]
    sx.multi(inside, stroke=t.sky, width=1.6)
