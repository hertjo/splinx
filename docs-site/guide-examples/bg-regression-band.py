import numpy as np
from scipy.stats import t as student_t
from splinx import draw as sx

# Twenty points, their least-squares line and its 95 % confidence band, computed as on the page. The band is
# narrowest at the mean of x and opens up as a hyperbola towards the ends; on the right its half-width against x.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

rng = np.random.default_rng(4)
x = rng.uniform(1, 6, 20)
y = 0.8 + 0.6 * x + rng.normal(0, 0.45, 20)
X = np.c_[np.ones_like(x), x]
beta, res, *_ = np.linalg.lstsq(X, y, rcond=None)
s2 = res[0] / (len(x) - 2)
C = s2 * np.linalg.inv(X.T @ X)
g = np.linspace(0, 8, 200)
G = np.c_[np.ones_like(g), g]
half = student_t.ppf(0.975, len(x) - 2) * np.sqrt(np.einsum("ij,jk,ik->i", G, C, G))
fit = beta[0] + beta[1] * g
xm = x.mean()

with sx.doc("bg-regression-band", 660, 250):
    P = sx.Plot(30, 16, 330, 190, (0, 8), (-0.8, 6.5))
    sx.line(P.x0, P.y0 + P.h, P.x0 + P.w, P.y0 + P.h, stroke=DIM, width=0.8)
    P.area(g, fit - half, fit + half, BLUE, op=16)
    P.line(g, fit, col=BLUE, w=1.6)
    P.dots(x, y, r=2.6, col=INK)
    sx.line(P.X(xm), P.y0 + P.h, P.X(xm), P.y0 + 6, stroke=ORANGE, width=0.9, dash=[3, 2])
    sx.tex(r"$\bar x$", P.X(xm), P.y0 + P.h + 20, 13, ORANGE, anchor="center")
    sx.text("fitted line and 95 % band", P.x0 + P.w / 2, 244, 13, DIM, anchor="center")

    Q = sx.Plot(430, 16, 200, 190, (0, 8), (0, 1.05))
    sx.line(Q.x0, Q.y0 + Q.h, Q.x0 + Q.w, Q.y0 + Q.h, stroke=DIM, width=0.8)
    sx.line(Q.x0, Q.y0, Q.x0, Q.y0 + Q.h, stroke=DIM, width=0.8)
    Q.line(g, half, col=BLUE, w=1.6)
    sx.line(Q.X(xm), Q.y0 + Q.h, Q.X(xm), Q.y0 + 6, stroke=ORANGE, width=0.9, dash=[3, 2])
    sx.tex(r"$\bar x$", Q.X(xm), Q.y0 + Q.h + 20, 13, ORANGE, anchor="center")
    sx.tex(r"$t\,\mathrm{se}(x_0)$", Q.x0 + 8, Q.y0 + 14, 13, INK)
    sx.tex(r"$x_0$", Q.x0 + Q.w, Q.y0 + Q.h + 20, 13, DIM, anchor="right")
    sx.text("half-width of the band", Q.x0 + Q.w / 2, 244, 13, DIM, anchor="center")
