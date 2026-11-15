import math
from splinx import draw as sx

# Point and ask: the picture's long side in pixels, s L, against the long side L of the padded region (log scale),
# with s = min(max(1400 / L, 0.5), 8) pixels per point as the panel computes it. The smallest region is 24 pt (the
# 12 pt margin on both sides of a click). Small boxes are magnified 8 times, large regions reduced to half, and over
# the wide middle range every picture is 1400 pixels long.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, Y0, PW, PH = 80, 220, 500, 180
LMIN, LMAX, YMAX = 20.0, 5000.0, 2600.0

def P(L, y):
    return (X0 + PW * math.log(L / LMIN) / math.log(LMAX / LMIN), Y0 - PH * y / YMAX)

def scale(L):
    return min(max(1400.0 / L, 0.5), 8.0)

with sx.doc("bg-point-scale", 660, 270):
    sx.line(X0, Y0, X0 + PW, Y0, stroke=INK, width=0.9)
    sx.line(X0, Y0, X0, Y0 - PH, stroke=INK, width=0.9)
    for L in (24, 100, 1000, 5000):
        sx.line(P(L, 0)[0], Y0, P(L, 0)[0], Y0 + 4, stroke=INK, width=0.9)
        sx.text(f"{L:,}", P(L, 0)[0], Y0 + 18, 13, DIM, anchor="center")
    sx.text("long side of the padded region, L (points, log scale)", X0 + PW / 2, Y0 + 40, 13, DIM, anchor="center")
    for y in (0, 1400):
        sx.line(X0 - 4, P(LMIN, y)[1], X0, P(LMIN, y)[1], stroke=INK, width=0.9)
        sx.text(f"{y:,}", X0 - 8, P(LMIN, y)[1], 13, DIM, anchor="right", valign="middle")
    sx.text("picture's long side (pixels)", X0 - 8, Y0 - PH - 12, 13, DIM, valign="middle")
    pts = [P(L, scale(L) * L) for L in [24 * (LMAX / 24) ** (i / 600) for i in range(601)]]
    sx.polyline(pts, stroke=BLUE, width=1.8)
    for L in (175, 2800):
        sx.line(*P(L, 0), *P(L, 1400), stroke=DIM, width=0.8, dash=[3, 3])
    mid = lambda a, b: math.sqrt(a * b)
    sx.tex(r"$s = 8$", P(mid(24, 175), 0)[0], P(0 + LMIN, 1700)[1], 13, INK, anchor="center")
    sx.tex(r"$s = 1400 / L$", P(mid(175, 2800), 0)[0], P(LMIN, 1700)[1], 13, BLUE, anchor="center")
    sx.tex(r"$s = 0.5$", P(mid(2800, 5000), 0)[0] + 12, P(LMIN, 700)[1], 13, INK, anchor="center")
    sx.text("magnified", P(mid(24, 175), 0)[0] + 22, P(LMIN, 250)[1], 13, DIM, anchor="center")
    sx.text("always 1,400 px", P(mid(175, 2800), 0)[0], P(LMIN, 900)[1], 13, DIM, anchor="center")
    sx.text("reduced", P(mid(2800, 5000), 0)[0] + 14, P(LMIN, 300)[1], 13, DIM, anchor="center")
