import numpy as np
from splinx import draw as sx

# An outline over a grid of pixels. Each pixel is painted with the share of its square the shape covers. Only the
# pixels the outline crosses (orange) need that computation; between them the pixels are wholly inside or outside.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
NX, NY, C = 24, 8, 22
X0, Y0 = 56, 18
cx, cy, rx, ry = 11.6, 4.1, 9.3, 3.35

def inside(x, y):
    return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 < 1

k = 12
sub = (np.arange(k) + 0.5) / k
with sx.doc("bg-pixel-coverage", 640, 214):
    edges = []
    for j in range(NY):
        for i in range(NX):
            xs, ys = np.meshgrid(i + sub, j + sub)
            a = float(np.mean(inside(xs, ys)))
            if a > 0:
                sx.rect(X0 + i * C, Y0 + j * C, C, C, fill=BLUE, stroke=None, opacity=round(100 * a * 0.55))
            if 0 < a < 1:
                edges.append((i, j))
    for i in range(NX + 1):
        sx.line(X0 + i * C, Y0, X0 + i * C, Y0 + NY * C, stroke="#D9DCE8", width=0.6)
    for j in range(NY + 1):
        sx.line(X0, Y0 + j * C, X0 + NX * C, Y0 + j * C, stroke="#D9DCE8", width=0.6)
    for i, j in edges:
        sx.rect(X0 + i * C + 1, Y0 + j * C + 1, C - 2, C - 2, fill=None, stroke=ORANGE, width=0.8)
    t = np.linspace(0, 2 * np.pi, 200)
    sx.poly(np.c_[X0 + C * (cx + rx * np.cos(t)), Y0 + C * (cy + ry * np.sin(t))], closed=True, stroke=INK, width=1.4)
