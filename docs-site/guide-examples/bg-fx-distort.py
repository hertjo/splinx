import numpy as np
from splinx import draw as sx

# The live effects themselves (distort.puckerBloat, distort.zigZag) on a square, the plain shape
# dashed beneath. Pucker moves the anchors away from the centre and their handles towards it, Bloat the reverse;
# Zig Zag puts `ridges` extra points on each segment and moves the points alternately out and in along the normal.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
H = 46


def square(cx, cy):
    return np.array([[cx - H, cy - H], [cx + H, cy - H], [cx + H, cy + H], [cx - H, cy + H]])


PANELS = [
    (square, ("distort.puckerBloat", {"amount": -60}), "Pucker −60 %"),
    (square, ("distort.puckerBloat", {"amount": 60}), "Bloat 60 %"),
    (square, ("distort.zigZag", {"size": 7, "ridges": 5, "points": "corner"}), "Zig Zag, corner"),
    (square, ("distort.zigZag", {"size": 7, "ridges": 5, "points": "smooth"}), "Zig Zag, smooth"),
]

with sx.doc("bg-fx-distort", 640, 190):
    for k, (shape, fx, lab) in enumerate(PANELS):
        cx, cy = 80 + 160 * k, 82
        P = shape(cx, cy)
        sx.poly(P, closed=True, fill=None, stroke=DIM, width=0.8, dash=[3, 3])
        sx.poly(P, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4, effects=[fx], opacity=85)
        sx.dot(cx, cy, 2.4, col=ORANGE)
        sx.text(lab, cx, 178, 14, INK, anchor="center")
