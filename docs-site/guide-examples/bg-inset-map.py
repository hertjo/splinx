import numpy as np
from splinx import draw as sx
from splinx.anim.insets import Inset, _connectors
from splinx.math.sampling import clip_polyline

# A region of a drawing (left box) shown in a window (right box) through p -> k p + o, with k and o from
# Inset.matrix. The region is taller than the window's shape, so its height sets k and its image (shaded) sits
# centred with bands left and right, where the content beside the region shows too. Of the four lines joining corresponding corners, the two that cross neither box are kept
# (solid); the other two are dotted. A point p and its image are marked.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
xs = np.linspace(20, 300, 600)
ys = 210 - 150 * np.exp(-((xs - 150) / 9) ** 2) - 22 * np.exp(-((xs - 128) / 6) ** 2) - 6 * np.sin(xs / 7)
curve = np.c_[xs, ys]
region = (108, 160, 176, 214)
window = (390, 46, 210, 120)
z = Inset(region, window)
k, off = z.matrix()
wx, wy, ww, wh = window
box = (wx, wy, wx + ww, wy + wh)

with sx.doc("bg-inset-map", 660, 280):
    sx.poly([tuple(p) for p in curve], stroke=INK, width=1.2)
    sx.line(20, 222, 300, 222, stroke=DIM, width=0.8)
    # the corner lines: kept and rejected
    r = region
    kept = _connectors(r, box)
    cr = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
    cw = [(box[0], box[1]), (box[2], box[1]), (box[2], box[3]), (box[0], box[3])]
    for a, b in zip(cr, cw):
        if [tuple(a), tuple(b)] in [[tuple(map(float, p)) for p in s] for s in kept]:
            sx.line(*a, *b, stroke=BLUE, width=0.9)
        else:
            sx.line(*a, *b, stroke=DIM, width=0.7, dash=[1.5, 2.5])
    sx.rect(r[0], r[1], r[2] - r[0], r[3] - r[1], fill=None, stroke=BLUE, width=1.2)
    # the window: the region's area in it, the curve through the map, cut to the window
    sx.rect(wx, wy, ww, wh, fill="#FFFFFF", stroke=None)
    a0 = np.array([r[0], r[1]]) * k + off
    a1 = np.array([r[2], r[3]]) * k + off
    sx.rect(a0[0], a0[1], a1[0] - a0[0], a1[1] - a0[1], fill="#EEF1FB", stroke=None)
    for run in clip_polyline(curve * k + off, box):
        sx.poly([tuple(p) for p in run], stroke=INK, width=1.2 * k)
    sx.rect(wx, wy, ww, wh, fill=None, stroke=BLUE, width=1.6)
    # a point and its image
    p = np.array([128.0, float(np.interp(128, xs, ys))])
    q = p * k + off
    sx.dot(*p, 3.2, col=ORANGE)
    sx.dot(*q, 4.0, col=ORANGE)
    sx.tex("$p$", p[0] - 8, p[1] - 4, 13, ORANGE, anchor="right")
    sx.tex(r"$k\,p + o$", q[0] - 8, q[1] - 6, 13, ORANGE, anchor="right")
    sx.text("region", r[0], r[3] + 30, 13, BLUE)
    sx.text("window", wx, wy - 10, 13, BLUE)
    sx.tex(f"$k = \\min\\!\\left(\\frac{{{ww:g}}}{{{r[2] - r[0]:g}}},\\ \\frac{{{wh:g}}}{{{r[3] - r[1]:g}}}\\right) = {k:.2f}$",
           wx, wy + wh + 64, 13, INK)
