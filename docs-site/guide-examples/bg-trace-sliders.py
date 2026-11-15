import numpy as np
from splinx import draw as sx

# What the Paths and Corners controls set, from Splinx's tracer: Paths gives the fitting tolerance
# 0.45 + 1.6 (1 - f) px and 6 + 10 (1 - f) smoothing passes (f = Paths / 100); Corners gives the turning
# angle 120 - 100 c degrees (c = Corners / 100) above which a point is a corner. The defaults are marked.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
x = np.linspace(0, 100, 101)

def frame(x0, y0, w, h, ymax, yt, xlabel, unit):
    X = lambda v: x0 + w * v / 100
    Y = lambda v: y0 + h * (1 - v / ymax)
    sx.rect(x0, y0, w, h, fill=None, stroke=DIM, width=0.8)
    for v in yt:
        sx.text(f"{v:g}{unit}", x0 - 6, Y(v) + 5, 13, DIM, anchor="right")
    for v in (0, 50, 100):
        sx.text(str(v), X(v), y0 + h + 18, 13, DIM, anchor="center")
    sx.text(xlabel, x0 + w / 2, y0 + h + 38, 13, INK, anchor="center")
    return X, Y

with sx.doc("bg-trace-sliders", 640, 210):
    X, Y = frame(60, 16, 220, 130, 2.2, (0, 1, 2), "Paths", " px")
    tol = 0.45 + 1.6 * (1 - x / 100)
    sx.poly([(X(a), Y(b)) for a, b in zip(x, tol)], stroke=BLUE, width=1.6)
    sx.dot(X(50), Y(0.45 + 0.8), 3, col=BLUE)
    sx.text("tolerance", X(56), Y(1.25) - 12, 13, BLUE)
    X2, Y2 = frame(390, 16, 220, 130, 125, (0, 60, 120), "Corners", "°")
    ang = 120 - 100 * x / 100
    sx.poly([(X2(a), Y2(b)) for a, b in zip(x, ang)], stroke=ORANGE, width=1.6)
    sx.dot(X2(75), Y2(45), 3, col=ORANGE)
    sx.text("corner angle", X2(62), Y2(45) + 22, 13, ORANGE, anchor="right")
