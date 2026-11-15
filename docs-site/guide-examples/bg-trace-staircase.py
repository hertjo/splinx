import math
import numpy as np
from splinx import draw as sx

# The crack boundary of a region of pixels is a staircase. Each straight run is replaced by its midpoint (orange):
# for a digital straight line (left) the midpoints are exactly collinear, and for a curved edge (right) they lie on
# the curve the pixels approximate, which the Bézier fit then follows (blue).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
C = 16

def region(ox, oy, heights, cols_total, rows_total):
    """Columns of filled pixels standing on the bottom row; oy is the bottom edge."""
    for i in range(cols_total + 1):
        sx.line(ox + i * C, oy, ox + i * C, oy - rows_total * C, stroke="#D9DCE8", width=0.6)
    for j in range(rows_total + 1):
        sx.line(ox, oy - j * C, ox + cols_total * C, oy - j * C, stroke="#D9DCE8", width=0.6)
    for i, h in enumerate(heights):
        if h:
            sx.rect(ox + i * C, oy - h * C, C, h * C, fill="#EEF1FB", stroke=None)

def staircase(heights, drop=False):
    """The top boundary as unit steps from the left, in cell units (y up), then grouped into straight runs."""
    pts = [(0, heights[0])]
    for i, h in enumerate(heights):
        if pts[-1][1] != h:
            pts.append((i, h))
        pts.append((i + 1, h))
    if drop:
        pts.append((len(heights), 0))
    # merge into maximal runs of one direction
    runs, start = [], pts[0]
    for a, b, c in zip(pts, pts[1:], pts[2:] + [None]):
        d1 = (np.sign(b[0] - a[0]), np.sign(b[1] - a[1]))
        d2 = None if c is None else (np.sign(c[0] - b[0]), np.sign(c[1] - b[1]))
        if d1 != d2:
            runs.append((start, b))
            start = b
    return pts, runs

def draw(ox, oy, heights, cols_total, rows_total, fit, drop=False):
    region(ox, oy, heights, cols_total, rows_total)
    pts, runs = staircase(heights, drop)
    P = lambda p: (ox + p[0] * C, oy - p[1] * C)
    sx.poly([P(p) for p in pts], stroke=INK, width=1.2)
    mids = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in runs]
    fit([P(m) for m in mids])
    for m in mids:
        q = P(m)
        sx.dot(q[0], q[1], 2.8, col=ORANGE)

with sx.doc("bg-trace-staircase", 640, 210):
    # a digital straight line of slope 1/3
    hs = [1 + i // 3 for i in range(12)]
    def straight(m):
        sx.line(m[0], m[-1], stroke=BLUE, width=1.4)
    draw(50, 170, hs, 12, 6, straight)
    sx.text("a straight edge", 50 + 6 * C, 206, 13, DIM, anchor="center")

    # a quarter disc
    r = 8.4
    hs2 = [int(sum(1 for j in range(10) if (i + 0.5) ** 2 + (j + 0.5) ** 2 < r * r)) for i in range(10)]
    hs2 = [h for h in hs2 if h]
    def curved(m):
        # Catmull-Rom through the midpoints, as cubic pieces
        m = np.array(m, float)
        out = []
        for k in range(len(m) - 1):
            p0, p1, p2, p3 = m[max(k - 1, 0)], m[k], m[k + 1], m[min(k + 2, len(m) - 1)]
            for t in np.linspace(0, 1, 16, endpoint=False):
                out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                                  + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
        out.append(m[-1])
        sx.poly(out, stroke=BLUE, width=1.4)
    draw(430, 186, hs2, 10, 10, curved, drop=True)
    sx.text("a curved edge", 430 + 5 * C, 206, 13, DIM, anchor="center")
