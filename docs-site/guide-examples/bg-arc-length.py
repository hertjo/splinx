import numpy as np
from splinx import draw as sx

# The same Bézier segment sampled at equal steps of its parameter u (left) and at equal steps of arc length s
# (right). Where a handle is short the parameter crowds its points; arc length spaces them evenly.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
P = np.array([(0, 160), (0, 160), (230, -100), (260, 150)], float)

def bez(t):
    t = np.asarray(t)[:, None]
    s = 1 - t
    return s ** 3 * P[0] + 3 * s * s * t * P[1] + 3 * s * t * t * P[2] + t ** 3 * P[3]

fine = np.linspace(0, 1, 4001)
pts = bez(fine)
arc = np.r_[0, np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))]
n = 13
even_u = bez(np.linspace(0, 1, n))
even_s = bez(np.interp(np.linspace(0, arc[-1], n), arc, fine))

with sx.doc("bg-arc-length", 660, 220):
    for ox, marks, var, col in ((40, even_u, "$u$", INK), (370, even_s, "$s$", ORANGE)):
        sx.poly(pts[::20] + (ox, 20), stroke=BLUE, width=1.4)
        for p in marks:
            sx.dot(p[0] + ox, p[1] + 20, 3.2, col=col)
        w = sx.text("equal steps of ", ox + 120, 206, 13, DIM, anchor="right")
        sx.tex(var, ox + 122, 206, 13, DIM)
