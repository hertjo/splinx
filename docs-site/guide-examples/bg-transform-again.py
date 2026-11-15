import numpy as np
from splinx import draw as sx

# Transform Again applies the same matrix M again and again. Left: M rotates by 30 degrees about the dot, so twelve
# applications return to the start. Right: M also scales by 0.9, so the copies spiral in: the k-th sits at
# 0.9^k of the first one's distance, on a logarithmic spiral.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
petal = np.array([(0, 0), (12, -26), (0, -64), (-12, -26)], float)


def rot(deg, k=1.0):
    t = np.radians(deg)
    return k * np.array([[np.cos(t), np.sin(t)], [-np.sin(t), np.cos(t)]])


with sx.doc("bg-transform-again", 640, 228):
    p = np.array([165.0, 118.0])
    M = rot(30)
    X = petal.copy()
    for k in range(12):
        sx.poly(X + p, closed=True, fill=BLUE if k == 0 else "#EEF1FB", stroke=BLUE, width=1.1, opacity=100)
        X = X @ M.T
    sx.dot(p[0], p[1], 2.6, INK)
    sx.tex(r"$M^{12} = I$", p[0], 214, 14, INK, anchor="center")
    q = np.array([470.0, 128.0])
    M = rot(30, 0.9)
    X = petal * 1.05
    tips = []
    for k in range(24):
        sx.poly(X + q, closed=True, fill=ORANGE if k == 0 else "#FDF0E7", stroke=ORANGE, width=1.0)
        tips.append(X[2] + q)
        X = X @ M.T
    sx.poly(np.array(tips), stroke=DIM, width=0.8, fill=None, dash=[2, 2])
    sx.dot(q[0], q[1], 2.6, INK)
    sx.tex(r"$\lVert M^k \mathbf{x} - \mathbf{p} \rVert = 0.9^k \lVert \mathbf{x} - \mathbf{p} \rVert$", q[0], 214, 14, INK, anchor="center")
