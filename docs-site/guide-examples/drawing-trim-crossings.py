import numpy as np
from splinx import draw as sx

INK, DIM, FAINT = "#16143C", "#6B6F86", "#B9BCCB"
# Three circles, each centred on a corner of an equilateral triangle and passing through the other two corners
# (left). Clicking away the three outer stretches of each circle with the Trim at Crossings tool leaves the curved
# triangle where all three overlap (right). Here each click is a call to sx.trim_at_crossings.
s = 58.0


def corners(cx, cy):
    return [np.array([cx, cy]) + s / np.sqrt(3) * np.array([np.cos(a), np.sin(a)]) for a in np.radians([-90, 30, 150])]


with sx.doc("drawing-trim-crossings", 400, 230):
    for c in corners(100, 112):
        sx.circle(c[0], c[1], s, fill=None, stroke=INK, width=1.2)

    mid = np.array([300.0, 112.0])
    paths = sx.trim_at_crossings(*[lambda c=c: sx.circle(c[0], c[1], s) for c in corners(*mid)], at=(0, 0), tolerance=0)
    for c in corners(*mid):
        out = np.arctan2(*(c - mid)[::-1])
        for turn in (-120, 0, 120):                    # a point on each outer stretch of this circle
            p = c + s * np.array([np.cos(out + np.radians(turn)), np.sin(out + np.radians(turn))])
            paths = sx.trim_at_crossings(*[lambda d=d: sx.path_data(d) for d in paths], at=tuple(p), tolerance=1)
    for c in corners(*mid):
        sx.circle(c[0], c[1], s, fill=None, stroke=FAINT, width=0.8, dash=[2, 2])
    for d in paths:
        sx.path_data(d, fill=None, stroke=INK, width=1.6)
    sx.text("three circles", 100, 222, 10, DIM, anchor="center")
    sx.text("after nine clicks", 300, 222, 10, DIM, anchor="center")
