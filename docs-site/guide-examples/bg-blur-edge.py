import numpy as np
from splinx import draw as sx

# A hard edge blurred as Splinx blurs shadows and glows: three box blurs whose widths come from the radius
# (sigma = radius / 2). The shadow starts inside the shape and fades out by the radius: at one radius past
# the edge about 2 % of it is left. The bell of the same sigma is drawn faintly under it.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
RADIUS = 16.0
sigma = RADIUS / 2

def gauss_boxes(sigma, n=3):
    w_ideal = np.sqrt(12 * sigma * sigma / n + 1)
    wl = int(np.floor(w_ideal))
    if wl % 2 == 0:
        wl -= 1
    wu = wl + 2
    m = round((12 * sigma * sigma - n * wl * wl - 4 * n * wl - 3 * n) / (-4 * wl - 4))
    return [((wl if i < m else wu) - 1) // 2 for i in range(n)]

x = np.arange(-60, 61)
a = (x < 0).astype(float)
for r in gauss_boxes(sigma):
    k = np.ones(2 * r + 1) / (2 * r + 1)
    a = np.convolve(np.pad(a, r, mode="edge"), k, mode="valid")
from math import erf
g = np.array([0.5 * (1 - erf(v / (sigma * np.sqrt(2)))) for v in x])

with sx.doc("bg-blur-edge", 640, 220):
    x0, y0, w, h = 50, 20, 540, 140
    X = lambda v: x0 + w * (v + 60) / 120
    Y = lambda v: y0 + h * (1 - v)
    sx.rect(X(-60), y0, X(0) - X(-60), h, fill="#EEF1FB", stroke=None)
    sx.line(X(-60), Y(0), X(60), Y(0), stroke=DIM, width=0.8)
    sx.line(X(0), y0 - 6, X(0), Y(0) + 6, stroke=INK, width=1.0)
    for v in (-RADIUS, RADIUS):
        sx.line(X(v), y0, X(v), Y(0), stroke=DIM, width=0.8, dash=[3, 3])
    sx.poly([(X(v), Y(c)) for v, c in zip(x, g)], stroke=ORANGE, width=3.0, opacity=35)
    sx.poly([(X(v + 0.5), Y(c)) for v, c in zip(x, a)], stroke=BLUE, width=1.6)
    sx.text("inside the shape", X(-30), Y(0) + 22, 13, DIM, anchor="center")
    sx.text("outside", X(38), Y(0) + 22, 13, DIM, anchor="center")
    sx.text("edge", X(0), Y(0) + 22, 13, INK, anchor="center")
    sx.text("− radius", X(-RADIUS), Y(0) + 42, 13, DIM, anchor="center")
    sx.text("+ radius", X(RADIUS), Y(0) + 42, 13, DIM, anchor="center")
    sx.text("shadow opacity", X(30), Y(1) + 14, 13, DIM)
