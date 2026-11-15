import numpy as np
from splinx import draw as sx

# Curves through the points (0, 0), (60, 20), (100, 200), (160, 215) and (255, 255), out of 255. Solid: the
# engine's curve (curve_at in crates/effects/src/adjust.rs), a cubic Hermite piece between neighbouring points
# with tangents the harmonic mean of the neighbouring slopes (zero where they differ in sign) and the end
# intervals' slopes at the ends. Dashed, for comparison: the natural cubic spline through the same points, which
# overshoots and falls between 100 and 160 (clamped to 0..1, as a tone curve is).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
PTS = [(0, 0), (60, 20), (100, 200), (160, 215), (255, 255)]
P = [(x / 255, y / 255) for x, y in PTS]


def curve_at(pts, x):
    if x <= pts[0][0]:
        return pts[0][1]
    if x >= pts[-1][0]:
        return pts[-1][1]
    n = len(pts)
    slope = lambda i: (pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0])

    def tangent(i):
        if i == 0:
            return slope(0)
        if i + 1 >= n:
            return slope(n - 2)
        a, b = slope(i - 1), slope(i)
        return 0.0 if a * b <= 0 else 2 * a * b / (a + b)

    k = next(i for i in range(n - 1) if pts[i][0] <= x <= pts[i + 1][0])
    (x0, y0), (x1, y1) = pts[k], pts[k + 1]
    h = x1 - x0
    t = (x - x0) / h
    m0, m1 = tangent(k) * h, tangent(k + 1) * h
    return (2 * t**3 - 3 * t**2 + 1) * y0 + (t**3 - 2 * t**2 + t) * m0 + (-2 * t**3 + 3 * t**2) * y1 + (t**3 - t**2) * m1


def natural(pts, xs):
    x, y = np.array(pts).T
    n = len(x)
    h = np.diff(x)
    A = np.zeros((n, n))
    r = np.zeros(n)
    A[0, 0] = A[-1, -1] = 1
    for i in range(1, n - 1):
        A[i, i - 1], A[i, i], A[i, i + 1] = h[i - 1], 2 * (h[i - 1] + h[i]), h[i]
        r[i] = 6 * ((y[i + 1] - y[i]) / h[i] - (y[i] - y[i - 1]) / h[i - 1])
    M = np.linalg.solve(A, r)
    out = []
    for v in xs:
        i = min(np.searchsorted(x, v, side="right") - 1, n - 2)
        a, b = x[i + 1] - v, v - x[i]
        out.append(M[i] * a**3 / (6 * h[i]) + M[i + 1] * b**3 / (6 * h[i]) + (y[i] / h[i] - M[i] * h[i] / 6) * a
                   + (y[i + 1] / h[i] - M[i + 1] * h[i] / 6) * b)
    return np.array(out)


with sx.doc("bg-fx-curves", 640, 260):
    x0, y0, S = 190, 222, 200
    X = lambda v: x0 + S * v
    Y = lambda v: y0 - S * v
    sx.rect(x0, y0 - S, S, S, fill=None, stroke=DIM, width=0.8)
    xs = np.linspace(0, 1, 500)
    sx.poly(np.c_[X(xs), Y(np.clip(natural(P, xs), 0, 1))], stroke=DIM, width=1.3, dash=[5, 3])
    sx.poly(np.c_[X(xs), Y(np.array([curve_at(P, v) for v in xs]))], stroke=BLUE, width=2.0)
    for x, y in P:
        sx.circle(X(x), Y(y), 4, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    sx.tex(r"$v$", X(0.5), y0 + 22, 15, DIM, anchor="center")
    sx.tex(r"$v'$", x0 - 12, Y(0.5), 15, DIM, anchor="right", valign="middle")
    sx.text("monotone cubic", X(1) + 22, Y(0.62), 14, BLUE)
    sx.text("(the engine's curve)", X(1) + 22, Y(0.62) + 19, 14, BLUE)
    sx.text("natural cubic spline", X(1) + 22, Y(0.4), 14, DIM)
    sx.text("(overshoots)", X(1) + 22, Y(0.4) + 19, 14, DIM)
