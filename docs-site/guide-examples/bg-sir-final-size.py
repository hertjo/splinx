import numpy as np
from splinx import draw as sx

# The final-size equation z = (1 - v)(1 - exp(-R0 z)) for R0 = 2.5, solved graphically: a root is where the curve
# meets the diagonal. (a) No one vaccinated, magnified near the root: the fixed-point iteration from z = 1 (the
# staircase) settles on z = 0.893 within a few steps. (b) The right-hand side for several shares vaccinated: its slope at 0 is R0 (1 - v), so a positive root
# exists only while that slope exceeds 1; at v_c = 1 - 1/R0 = 0.6 the curve is tangent to the diagonal at 0.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
R0 = 2.5
g = lambda z, v: (1 - v) * (1 - np.exp(-R0 * z))
zs = np.linspace(0, 1, 300)


def root(v):
    z = 1.0
    for _ in range(500):
        z = g(z, v)
    return z


def axes(P):
    P.frame(xt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], yt=[(0.5, "$0.5$"), (1, "$1$")], grid=False, size=12)
    P.line(zs, zs, col=DIM, w=0.9, dash=[3, 2])
    sx.tex("$z$", P.x0 + P.w + 6, P.y0 + P.h + 4, 13, DIM)


with sx.doc("bg-sir-final-size", 660, 270):
    L = (0.88, 1.004)
    P = sx.Plot(60, 22, 200, 200, L, L)
    P.frame(xt=[(v, f"${v:g}$") for v in (0.9, 0.95, 1)], yt=[(v, f"${v:g}$") for v in (0.95, 1)], grid=False,
            size=12)
    zz = np.linspace(*L, 200)
    P.line(zz, zz, col=DIM, w=0.9, dash=[3, 2])
    sx.tex("$z$", P.x0 + P.w + 6, P.y0 + P.h + 4, 13, DIM)
    z, pts, its = 1.0, [(1.0, L[0])], [1.0]
    for _ in range(8):
        nz = g(z, 0)
        pts += [(z, nz), (nz, nz)]
        z = nz
        its.append(z)
    sx.polyline([(float(P.X(a)), float(P.Y(b))) for a, b in pts], stroke=ORANGE, width=1.0)
    P.line(zz, g(zz, 0), col=BLUE, w=1.6)
    for k, zk in enumerate(its[:3]):
        P.dots([zk], [zk], r=2.4, col=ORANGE)
        sx.tex(f"$z_{k}$", P.X(zk) - 6, P.Y(zk) - 5, 12, ORANGE, anchor="right")
    z0 = root(0)
    P.dots([z0], [z0], r=3.0, col=INK)
    sx.tex(f"${z0:.3f}$", P.X(z0 + 0.008), P.Y(z0 - 0.009), 12, INK)
    sx.tex(r"$1 - e^{-R_0 z}$", P.X(0.995), P.Y(g(0.995, 0)) + 22, 12, BLUE, anchor="right")
    sx.text("(a) the iteration, magnified", P.x0 + P.w / 2, 262, 13, DIM, anchor="center")

    Q = sx.Plot(400, 22, 200, 200, (0, 1), (0, 1))
    axes(Q)
    for v, col in ((0.0, BLUE), (0.3, "#6F7BD9"), (0.6, ORANGE), (0.75, DIM)):
        Q.line(zs, g(zs, v), col=col, w=1.6 if v in (0.0, 0.6) else 1.3)
        r = root(v)
        if r > 1e-3:
            Q.dots([r], [r], r=3.0, col=col)
        sx.tex(f"$v = {v:g}$", Q.X(1) + 6, Q.Y(g(1, v)) + 4, 12, col)
    sx.text("(b) the share vaccinated v", Q.x0 + Q.w / 2, 262, 13, DIM, anchor="center")
