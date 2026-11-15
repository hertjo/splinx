import numpy as np
from splinx import draw as sx

# One cell of the sampled grid, cut into two triangles along its diagonal, with the field linear on each. The level
# c = 0.5 crosses an edge where the linear interpolation of the two corner values reaches c; the shaded part is
# where the field is at least c. Left a plain cell, right a saddle cell, whose two high corners are opposite: the
# diagonal joins them, so the high region is one piece across the cell rather than two corners.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
C = 0.5

def cell(ox, oy, S, vals, title):
    # corners a (bottom-left), b (bottom-right), c (top-right), d (top-left), y up as on a plot; triangles abc and
    # acd, as _grid_mesh cuts every cell
    P = {"a": (ox, oy + S), "b": (ox + S, oy + S), "c": (ox + S, oy), "d": (ox, oy)}
    for tri in (("a", "b", "c"), ("a", "c", "d")):
        pts = [np.array(P[k], float) for k in tri]
        v = [vals[k] for k in tri]
        # the part of the triangle where the linear field is at least C (clip the polygon by v >= C)
        poly = []
        for i in range(3):
            p, q, vp, vq = pts[i], pts[(i + 1) % 3], v[i], v[(i + 1) % 3]
            if vp >= C:
                poly.append(p)
            if (vp - C) * (vq - C) < 0:
                poly.append(p + (C - vp) / (vq - vp) * (q - p))
        if len(poly) >= 3:
            sx.poly([tuple(x) for x in poly], closed=True, fill="#EEF1FB", stroke=None)
        cross = [pts[i] + (C - v[i]) / (v[(i + 1) % 3] - v[i]) * (pts[(i + 1) % 3] - pts[i])
                 for i in range(3) if (v[i] - C) * (v[(i + 1) % 3] - C) < 0]
        if len(cross) == 2:
            sx.line(*cross[0], *cross[1], stroke=BLUE, width=1.8)
            for x in cross:
                sx.circle(x[0], x[1], 3, fill=BLUE, stroke=None)
    sx.rect(ox, oy, S, S, fill=None, stroke=INK, width=0.9)
    sx.line(ox, oy + S, ox + S, oy, stroke=DIM, width=0.8, dash=[3, 2])
    off = {"d": (-8, -8, "right"), "c": (8, -8, "left"), "b": (8, 20, "left"), "a": (-8, 20, "right")}
    for k, (dx, dy, an) in off.items():
        sx.tex(f"${vals[k]:g}$", P[k][0] + dx, P[k][1] + dy, 13, ORANGE if vals[k] >= C else INK, anchor=an)
    sx.text(title, ox + S / 2, oy + S + 50, 13, DIM, anchor="center")

with sx.doc("bg-triangle-cell", 660, 250):
    cell(110, 34, 150, {"a": 0.3, "b": 0.1, "c": 0.6, "d": 0.9}, "a plain cell")
    cell(420, 34, 150, {"a": 0.8, "b": 0.2, "c": 0.7, "d": 0.3}, "a saddle cell")
