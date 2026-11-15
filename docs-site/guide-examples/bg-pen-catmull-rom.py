import numpy as np
from splinx import draw as sx

# What the Curvature tool computes: at each clicked point a smooth anchor whose handles are parallel to the chord
# from the previous point to the next, a sixth of its length on each side (draw2::catmull_rom); the ends and points
# switched to corners get no handles.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
pts = np.array([(50.0, 210.0), (150.0, 100.0), (270.0, 180.0), (380.0, 80.0), (480.0, 200.0), (590.0, 130.0)])
corner = {4}
n = len(pts)
hin, hout = pts.copy(), pts.copy()
for i in range(1, n - 1):
    if i in corner:
        continue
    t = (pts[i + 1] - pts[i - 1]) / 6
    hin[i], hout[i] = pts[i] - t, pts[i] + t


def bez(c, m=60):
    u = np.linspace(0, 1, m)[:, None]
    return (1 - u) ** 3 * c[0] + 3 * (1 - u) ** 2 * u * c[1] + 3 * (1 - u) * u ** 2 * c[2] + u ** 3 * c[3]


with sx.doc("bg-pen-catmull-rom", 640, 230):
    # the chord that sets the handles of point 2
    a, b = pts[1], pts[3]
    sx.line(a[0], a[1], b[0], b[1], stroke=ORANGE, width=1.0, dash=[4, 3])
    curve = np.concatenate([bez([pts[i], hout[i], hin[i + 1], pts[i + 1]]) for i in range(n - 1)])
    sx.poly(curve, stroke=BLUE, width=2.0, fill=None)
    for i in range(1, n - 1):
        if i in corner:
            continue
        sx.line(hin[i][0], hin[i][1], hout[i][0], hout[i][1], stroke=DIM, width=1.0)
        sx.dot(hin[i][0], hin[i][1], 2.4, DIM)
        sx.dot(hout[i][0], hout[i][1], 2.4, DIM)
    for i, p in enumerate(pts):
        if i in corner or i in (0, n - 1):
            sx.rect(p[0] - 3.5, p[1] - 3.5, 7, 7, fill=INK, stroke=None)
        else:
            sx.dot(p[0], p[1], 3.6, INK)
    sx.tex(r"$\mathbf{p}_{i-1}$", a[0] - 8, a[1] - 8, 14, INK, anchor="right")
    sx.tex(r"$\mathbf{p}_{i}$", pts[2][0], pts[2][1] + 24, 14, INK, anchor="center")
    sx.tex(r"$\mathbf{p}_{i+1}$", b[0] + 10, b[1] - 6, 14, INK, anchor="left")
    sx.tex(r"$\tfrac16(\mathbf{p}_{i+1} - \mathbf{p}_{i-1})$", 265, 70, 14, ORANGE, anchor="center")
    sx.text("corner", pts[4][0] + 10, pts[4][1] + 22, 13, DIM, anchor="left")
