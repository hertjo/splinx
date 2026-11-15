import math
import numpy as np
from splinx import draw as sx
from splinx.physics.flows import _trace_all

# Evenly spaced field lines of +2q and -q as Splinx traces them (splinx.physics.flows), at density 0.5: the window
# is cut into n x n cells (n = 30 d = 15); lines are seeded at cell centres in order, traced both ways, and stop on
# entering a cell another line already holds. The shaded cells are the ones taken; the dots mark the seeds.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
charges = [((-1.0, 0.0), 2.0), ((1.0, 0.0), -1.0)]

def E(x, y):
    u = v = 0.0
    for (cx, cy), q in charges:
        r3 = ((x - cx) ** 2 + (y - cy) ** 2) ** 1.5 + 1e-9
        u, v = u + q * (x - cx) / r3, v + q * (y - cy) / r3
    return u, v

DENSITY = 0.5
p = sx.Plot(0, 0, 300, 206, xlim=(-4, 4), ylim=(-2.75, 2.75))
lines = _trace_all(p, E, DENSITY, 0.05, 0.004, 2000, 0.5)
n = max(4, int(round(30 * DENSITY)))
cw, ch = (p.xb - p.xa) / n, (p.yb - p.ya) / n

def cells(ls):
    taken = np.zeros((n, n), bool)
    for A in ls:
        for x, y in A:
            taken[min(max(int((x - p.xa) / cw), 0), n - 1), min(max(int((y - p.ya) / ch), 0), n - 1)] = True
    return taken

def seed(A):
    # the seed of a line: the cell centre it passes exactly through
    fx = (A[:, 0] - p.xa) / cw - 0.5
    fy = (A[:, 1] - p.ya) / ch - 0.5
    k = np.flatnonzero((np.abs(fx - np.round(fx)) < 1e-9) & (np.abs(fy - np.round(fy)) < 1e-9))
    return A[k[0]] if len(k) else None

def panel(ox, oy, ls, title):
    X = lambda x: ox + float(p.X(x))
    Y = lambda y: oy + float(p.Y(y))
    taken = cells(ls)
    for i in range(n):
        for j in range(n):
            if taken[i, j]:
                sx.rect(X(p.xa + i * cw), Y(p.ya + (j + 1) * ch), p.w / n, p.h / n, fill="#DCE3F8", stroke=None)
    for i in range(n + 1):
        sx.line(X(p.xa + i * cw), Y(p.yb), X(p.xa + i * cw), Y(p.ya), stroke="#E3E6EF", width=0.5)
        sx.line(X(p.xa), Y(p.ya + i * ch), X(p.xb), Y(p.ya + i * ch), stroke="#E3E6EF", width=0.5)
    for A in ls:
        sx.poly([(X(x), Y(y)) for x, y in A], stroke=BLUE, width=1.1)
    for A in ls:
        s0 = seed(A)
        if s0 is not None:
            sx.dot(X(s0[0]), Y(s0[1]), 2.2, col=ORANGE)
    for (cx, cy), q in charges:
        sx.dot(X(cx), Y(cy), 5, col=INK)
    sx.text(title, ox + p.w / 2, oy + p.h + 24, 16, INK, anchor="center")

with sx.doc("bg-streamline-cells", 660, 290):
    panel(20, 10, lines[:7], "the first 7 lines")
    panel(340, 10, lines, f"all {len(lines)} lines")
    sx.dot(100, 270, 2.6, col=ORANGE)
    sx.text("seed: centre of a free cell", 110, 275, 16, DIM)
    sx.rect(370, 263, 11, 11, fill="#DCE3F8", stroke=None)
    sx.text("cell taken by a line", 388, 275, 16, DIM)
