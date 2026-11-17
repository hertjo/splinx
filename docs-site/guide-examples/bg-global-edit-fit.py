import math

import numpy as np

from splinx import draw as sx

# The points Global Edit compares, the anchors and handles of an arrowhead, and those of a copy turned by 38°,
# scaled by 1.6 and drawn a little off by hand. The least-squares similarity fit is computed here as the engine
# computes it (complex numbers about the centroids); (b) shows the fitted source on the copy, residuals ×10.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(7)
A = np.array([[0, 0], [-34, -14], [-22, 0], [-34, 14]], float)            # anchors
HI = A + np.array([[-6, -4], [8, -2], [-2, -8], [-2, 6]])                  # handles in
HO = A + np.array([[-6, 4], [-2, 6], [-2, 8], [8, 2]])                     # handles out
X = np.concatenate([A, HI, HO])
ang, k = math.radians(38), 1.6
R = k * np.array([[math.cos(ang), math.sin(ang)], [-math.sin(ang), math.cos(ang)]])   # 38° counter-clockwise, y down
Y = X @ R.T + rng.normal(0, 0.45, X.shape)

x = (X[:, 0] - X[:, 0].mean()) + 1j * (X[:, 1] - X[:, 1].mean())
y = (Y[:, 0] - Y[:, 0].mean()) + 1j * (Y[:, 1] - Y[:, 1].mean())
a = np.sum(np.conj(x) * y) / np.sum(np.abs(x) ** 2)
F = np.stack([(a * x).real, (a * x).imag], 1) + Y.mean(0)                  # the source, fitted onto the copy
eps = math.sqrt(np.sum(np.abs(a * x - y) ** 2) / np.sum(np.abs(y) ** 2))
# drawn about their centroids, enlarged 1.5 times
S = 1.5
F, Y, X = (F - Y.mean(0)) * S, (Y - Y.mean(0)) * S, (X - X.mean(0)) * S


def outline(P, ox, oy, color, width=1.4, dash=None):
    """The closed Bézier outline through anchors P[0:4] with handles P[4:8] (in) and P[8:12] (out)."""
    pts = []
    for i in range(4):
        j = (i + 1) % 4
        p0, c1, c2, p1 = P[i], P[8 + i], P[4 + j], P[j]
        for t in np.linspace(0, 1, 24):
            q = (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * c1 + 3 * (1 - t) * t ** 2 * c2 + t ** 3 * p1
            pts.append((ox + q[0], oy + q[1]))
    sx.poly(np.array(pts), closed=True, fill=None, stroke=color, width=width, dash=dash)


def points(P, ox, oy, color):
    for i in range(4):
        for h in (P[4 + i], P[8 + i]):
            sx.line(ox + P[i][0], oy + P[i][1], ox + h[0], oy + h[1], stroke=color, width=0.6)
            sx.circle(ox + h[0], oy + h[1], 1.8, fill="#FFFFFF", stroke=color, width=0.9)
        sx.circle(ox + P[i][0], oy + P[i][1], 2.4, fill=color, stroke=None)


with sx.doc("bg-global-edit-fit", 560, 200):
    # (a) the source and its copy
    outline(X, 90, 88, BLUE)
    points(X, 90, 88, BLUE)
    outline(Y, 220, 88, ORANGE)
    points(Y, 220, 88, ORANGE)
    sx.text("(a)", 24, 186, 12, INK)
    # (b) the fitted source over the copy; residuals ten times larger
    ox, oy = 420, 88
    outline(Y, ox, oy, ORANGE)
    outline(F, ox, oy, BLUE, width=1.0, dash=[3, 2])
    for p, q in zip(F, Y):
        d = (q - p) * 10 / S
        sx.line(ox + p[0], oy + p[1], ox + p[0] + d[0], oy + p[1] + d[1], stroke=INK, width=0.8)
        sx.circle(ox + p[0], oy + p[1], 1.4, fill=INK, stroke=None)
    sx.text("(b)", 320, 186, 12, INK)
    sx.tex(rf"$|a| = {abs(a):.2f},\ \arg a = {-math.degrees(np.angle(a)):.0f}^\circ,\ \varepsilon = {eps:.3f}$", 545, 186, 11,
           DIM, anchor="right")
