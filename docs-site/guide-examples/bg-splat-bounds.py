import numpy as np
from splinx import draw as sx

# Robust bounds of a capture, from above: the splat centres (dots, the faint ones under 10 % opacity), a few stray
# splats far out, the box round every centre (grey, dashed), the box of the 1 % to 99 % quantiles of the centres at
# least 10 % opaque along each axis (blue), and that box grown by 10 % of its size each way, which Crop: robust keeps
# (orange).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(5)
core = rng.normal(0, 1, (1500, 2)) * [1.3, 0.55]
faint = rng.normal(0, 1, (160, 2)) * [2.6, 1.1]
stray = rng.uniform(-1, 1, (14, 2)) * [7.0, 2.6]
P = np.vstack([core, faint, stray])
op = np.concatenate([rng.uniform(0.3, 1, len(core)), rng.uniform(0.0, 0.08, len(faint)), rng.uniform(0.2, 0.9, len(stray))])
keep = op >= 0.1
lo, hi = np.quantile(P[keep], 0.01, axis=0, method="nearest"), np.quantile(P[keep], 0.99, axis=0, method="nearest")
pad = 0.1 * (hi - lo)
clo, chi = lo - pad, hi + pad
alo, ahi = P.min(0), P.max(0)
S = min(560 / (ahi[0] - alo[0]), 190 / (ahi[1] - alo[1]))
C = np.array([320.0, 106.0]) - S * (alo + ahi) / 2
T = lambda p: (C[0] + S * p[0], C[1] + S * p[1])

def box(a, b, **look):
    (x0, y0), (x1, y1) = T(a), T(b)
    sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, **look)  # lint-ok: nested boxes round the points

with sx.doc("bg-splat-bounds", 640, 260):
    for p, o in zip(P, op):
        x, y = T(p)
        sx.circle(x, y, 1.3, fill=INK if o >= 0.1 else "#C9CCD8", stroke=None)
    box(alo, ahi, stroke="#9AA0B5", width=1.0, dash=[3, 2])
    box(lo, hi, stroke=BLUE, width=1.6)
    box(clo, chi, stroke=ORANGE, width=1.4, dash=[4, 2])
    for i, (col, dash, label) in enumerate([("#9AA0B5", [3, 2], "every centre"), (BLUE, None, "1 % to 99 %"),
                                           (ORANGE, [4, 2], "kept by the crop")]):
        y, x = 238, 60 + 190 * i
        sx.line(x, y, x + 22, y, stroke=col, width=1.5, dash=dash)
        sx.text(label, x + 30, y, 13, INK, valign="middle")
