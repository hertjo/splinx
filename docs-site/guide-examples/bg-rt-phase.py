import numpy as np
from splinx import draw as sx

# The Henyey-Greenstein phase function as a polar plot: light arrives from the left, travelling right; the distance
# of the curve from the centre in each direction is the share scattered that way. Light rays sets g; its default is
# 0.3. Each curve is scaled to its own peak so that the shapes compare.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def hg(cos, g):
    d = 1 + g * g - 2 * g * cos
    return (1 - g * g) / (4 * np.pi * d ** 1.5)

a = np.linspace(0, 2 * np.pi, 361)
gs = [(0.0, "#9AA0B5"), (0.3, BLUE), (0.7, ORANGE)]
cx, cy, R = 300, 110, 92

with sx.doc("bg-rt-phase", 640, 220):
    sx.arrow((40, cy), (cx - R - 8, cy), col=INK, w=1.2)
    sx.text("light arrives", 40, cy - 10, 15, DIM)
    for g, col in gs:
        p = hg(np.cos(a), g)
        r = R * p / p.max()
        sx.poly([(cx + ri * np.cos(ai), cy - ri * np.sin(ai)) for ri, ai in zip(r, a)], closed=True, stroke=col, width=1.6)
    sx.circle(cx, cy, 2.5, fill=INK, stroke=None)
    for i, (g, col) in enumerate(gs):
        y = 66 + 30 * i
        sx.line(470, y, 492, y, stroke=col, width=1.6)
        sx.tex(f"$g = {g:g}$", 502, y, 15, INK, valign="middle")
