import math

import numpy as np

from splinx import draw as sx

# The points Global Edit compares (anchors and handles of a curved arrowhead), a rotated and enlarged copy with a
# little noise, and the least-squares similarity fit between them, computed here as the engine does.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(3)
# anchors with handles: (anchor, in, out)
A = np.array([[0, 0], [-30, -14], [-20, 0], [-30, 14]], float)
H_IN = A + np.array([[-4, -3], [6, -2], [-2, -6], [-2, 4]])
H_OUT = A + np.array([[-4, 3], [2, 4], [-2, 6], [6, 2]])
X = np.concatenate([A, H_IN, H_OUT])
ang, k, t = math.radians(38), 1.6, np.array([0.0, 0.0])
R = k * np.array([[math.cos(ang), -math.sin(ang)], [math.sin(ang), math.cos(ang)]])
Y = X @ R.T + t + rng.normal(0, 0.35, X.shape)

# complex least squares: a = Σ conj(x) y / Σ |x|² about the centroids
x = (X[:, 0] - X[:, 0].mean()) + 1j * (X[:, 1] - X[:, 1].mean())
y = (Y[:, 0] - Y[:, 0].mean()) + 1j * (Y[:, 1] - Y[:, 1].mean())
a = np.sum(np.conj(x) * y) / np.sum(np.abs(x) ** 2)
fy = a * x
FY = np.stack([fy.real, fy.imag], 1) + Y.mean(0)
misfit = math.sqrt(np.sum(np.abs(fy - y) ** 2) / np.sum(np.abs(y) ** 2))


def draw_set(P, ox, oy, color, s=2.6, hollow_from=4):
    for i, (px, py) in enumerate(P):
        if i < hollow_from:
            sx.circle(ox + px, oy + py, s, fill=color, stroke=None)
        else:
            sx.circle(ox + px, oy + py, s * 0.8, fill="#FFFFFF", stroke=color, width=1.0)


def handles(P, ox, oy, color):
    for i in range(4):
        for h in (P[4 + i], P[8 + i]):
            sx.line(ox + P[i][0], oy + P[i][1], ox + h[0], oy + h[1], stroke=color, width=0.6)


with sx.doc("bg-global-edit-fit", 600, 230):
    # (a) the two point sets
    ox, oy = 150, 105
    handles(X, ox - 70, oy, BLUE)
    draw_set(X, ox - 70, oy, BLUE)
    handles(Y, ox + 30, oy - 10, ORANGE)
    draw_set(Y, ox + 30, oy - 10, ORANGE)
    sx.text("(a)", 30, 210, 12, INK)
    # (b) the fitted points onto the copy, residuals ×100
    ox2, oy2 = 470, 95
    handles(Y, ox2, oy2, ORANGE)
    draw_set(Y, ox2, oy2, ORANGE)
    for p, q in zip(FY, Y):
        d = (q - p) * 100
        sx.line(ox2 + p[0], oy2 + p[1], ox2 + p[0] + d[0], oy2 + p[1] + d[1], stroke=INK, width=0.8)
    sx.text("(b)", 330, 210, 12, INK)
    sx.tex(rf"$|a| = {abs(a):.2f},\ \arg a = {math.degrees(np.angle(a)):.1f}^\circ,\ \varepsilon = {misfit:.4f}$", 470, 200, 11, INK, anchor="center")
