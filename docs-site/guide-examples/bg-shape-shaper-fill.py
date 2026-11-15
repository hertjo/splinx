import numpy as np
from splinx import draw as sx

# The Shaper's two tests for a closed stroke, on ideal shapes: how many corners survive a coarse simplification,
# and how much of its bounding box (dashed) the stroke fills, area / box area. The ranges are those
# geom/recognize.rs accepts.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"


def reg(n, rot=-90):
    a = np.radians(rot + np.arange(n) * 360 / n)
    return np.c_[np.cos(a), np.sin(a)]


def fill_ratio(P):
    x, y = P[:, 0], P[:, 1]
    area = 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))
    return area / ((x.max() - x.min()) * (y.max() - y.min()))


def box(P, cx, cy, s):
    P = P - (P.max(0) + P.min(0)) / 2
    P = P / (P.max(0) - P.min(0)).max() * s
    return P + (cx, cy)


shapes = [(reg(3), "3 corners", "triangle"), (reg(4), "4 corners, 0.4 to 0.62", "diamond"),
          (reg(6, 0), "5 to 8 corners, 0.6 to 0.85", "polygon"), (reg(120), "no clean corners, over 0.6", "ellipse"),
          (reg(4, -45), "4 corners, over 0.86", "rectangle")]
with sx.doc("bg-shape-shaper-fill", 640, 210):
    for k, (P, rule, name) in enumerate(shapes):
        cx = 64 + 128 * k
        Q = box(P, cx, 62, 76)
        lo, hi = Q.min(0), Q.max(0)
        sx.rect(lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1], fill=None, stroke="#C9CCDA", width=0.8, dash=[3, 2])
        sx.poly(Q, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)
        sx.text(f"fill {fill_ratio(P):.2f}", cx, 128, 13, INK, anchor="center")
        sx.text(name, cx, 150, 13, BLUE, anchor="center")
        words = rule.split(", ")
        for j, wd in enumerate(words):
            sx.text(wd, cx, 174 + 18 * j, 13, DIM, anchor="center")
