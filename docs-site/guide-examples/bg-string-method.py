import numpy as np
from splinx import draw as sx

# The string method on the Müller–Brown potential, as in the contour example: 40 points start on the straight line
# between the two minima and are moved downhill and re-spaced evenly. Shown after 0, 8, 30 and 3000 steps.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
A, a, b, c = [-200, -100, -170, 15], [-1, -1, -6.5, 0.7], [0, 0, 11, 0.6], [-10, -10, -6.5, 0.7]
X0, Y0 = [1, 0, -0.5, -1], [0, 0.5, 1.5, 1]

def V(x, y):
    return sum(Ak * np.exp(ak * (x - xk) ** 2 + bk * (x - xk) * (y - yk) + ck * (y - yk) ** 2)
               for Ak, ak, bk, ck, xk, yk in zip(A, a, b, c, X0, Y0))

def grad(p, h=1e-5):
    return np.c_[(V(p[:, 0] + h, p[:, 1]) - V(p[:, 0] - h, p[:, 1])) / (2 * h),
                 (V(p[:, 0], p[:, 1] + h) - V(p[:, 0], p[:, 1] - h)) / (2 * h)]

path = np.linspace([-0.558, 1.442], [0.623, 0.028], 40)
snaps = {0: path.copy()}
for k in range(1, 3001):
    path[1:-1] -= 2e-4 * grad(path[1:-1])
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(path, axis=0).T))]
    path = np.c_[np.interp(np.linspace(0, s[-1], 40), s, path[:, 0]), np.interp(np.linspace(0, s[-1], 40), s, path[:, 1])]
    if k in (8, 30, 3000):
        snaps[k] = path.copy()

levels = np.arange(-150, 101, 25)
fills = ["#%02X%02X%02X" % tuple(cv) for cv in sx.cmap(levels, -150, 100, [(0, "#9AAEF0"), (1, "#FFFFFF")])]

with sx.doc("bg-string-method", 660, 230):
    for i, (k, p) in enumerate(snaps.items()):
        P = sx.Plot(14 + 162 * i, 10, 148, 160, (-1.5, 1.2), (-0.3, 2.0))
        sx.iso_bands(P, lambda x, y: np.minimum(V(x, y), 100), levels, fills, n=140)
        sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=DIM, width=0.6)
        P.line(p[:, 0], p[:, 1], col=ORANGE, w=1.2)
        P.dots(p[1:-1, 0], p[1:-1, 1], r=1.6, col=ORANGE)
        P.dots(p[[0, -1], 0], p[[0, -1], 1], r=3.0, col=INK)
        e = V(p[:, 0], p[:, 1]).max()
        sx.text(f"{k} steps", P.x0 + P.w / 2, 192, 13, INK, anchor="center")
        sx.tex(f"$\\max V = {e:.0f}$", P.x0 + P.w / 2, 214, 13, DIM, anchor="center")
