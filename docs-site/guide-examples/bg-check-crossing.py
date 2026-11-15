import numpy as np
from splinx import draw as sx
from splinx.check import _seg_hits_box

# Left: a label's box (shaded; dashed, the box shrunk by the tolerance, exaggerated) and four polylines tested against it with the layout check's own test. Two are
# reported (orange): one has a point inside the box, one crosses it with both ends outside. Two pass (grey): one
# misses the corner, one stops short. Right: the orientation test behind the second case. Segment ab crosses the
# edge cd because c and d lie on opposite sides of ab, and a and b on opposite sides of cd.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
box = (110, 80, 230, 130)
lines = {
    "1": np.array([[40, 40], [150, 105]]),                 # ends inside
    "2": np.array([[60, 190], [180, 150], [290, 40]]),     # crosses with every point outside
    "3": np.array([[205, 160], [250, 110]]),               # passes just outside the corner
    "4": np.array([[30, 120], [96, 150]]),                 # stops short
}
tags = {"1": (34, 36, "right"), "2": (52, 196, "right"), "3": (256, 108, "left"), "4": (24, 124, "right")}

with sx.doc("bg-check-crossing", 660, 230):
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], fill="#FDF0E7", stroke=None)
    sx.rect(box[0] + 4, box[1] + 4, box[2] - box[0] - 8, box[3] - box[1] - 8, fill=None, stroke=ORANGE, width=0.7,
            dash=[2, 2])
    sx.text("a label's box", box[0], box[1] - 16, 13, DIM)
    for k, P in lines.items():
        hit = _seg_hits_box(P, box)
        sx.poly([tuple(p) for p in P], stroke=ORANGE if hit else DIM, width=1.6)
        for q in P:
            sx.dot(q[0], q[1], 2.4, col=ORANGE if hit else DIM)
        x, y, an = tags[k]
        sx.text(k, x, y, 13, INK, anchor=an)
    sx.text("reported: 1, 2", 40, 222, 13, ORANGE)
    sx.text("passed: 3, 4", 200, 222, 13, DIM)

    # the orientation test
    a, b = np.array([420.0, 170.0]), np.array([600.0, 60.0])
    c, d = np.array([440.0, 70.0]), np.array([600.0, 170.0])
    sx.poly([tuple(a), tuple(b), tuple(c)], closed=True, fill="#EEF1FB", stroke=None)
    sx.poly([tuple(a), tuple(b), tuple(d)], closed=True, fill="#FDF0E7", stroke=None)
    sx.line(*a, *b, stroke=INK, width=1.6)
    sx.line(*c, *d, stroke=DIM, width=1.2)
    for p, name, dx, dy, an in [(a, "a", -8, 6, "right"), (b, "b", 8, 0, "left"), (c, "c", -8, 0, "right"),
                                (d, "d", 8, 6, "left")]:
        sx.dot(*p, 3, col=INK)
        sx.tex(f"${name}$", p[0] + dx, p[1] + dy, 13, INK, anchor=an)
    sx.tex(r"$o(a, b, c) < 0$", 430, 40, 13, BLUE)
    sx.tex(r"$o(a, b, d) > 0$", 600, 205, 13, ORANGE, anchor="right")
