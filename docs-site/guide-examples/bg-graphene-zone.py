import numpy as np
from splinx import draw as sx

# |f(k)| = |1 + exp(i k.a1) + exp(i k.a2)| over the k-plane of graphene (bond length 1), so that the bands are
# E = +-t|f|: zero (white) at the six corners K of the hexagonal Brillouin zone, 3 at its centre Gamma. The level
# |f| = 1 (orange) passes through the saddle points M at the middles of the edges, where the van Hove peaks lie.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
a1, a2 = np.array([1.5, np.sqrt(3) / 2]), np.array([1.5, -np.sqrt(3) / 2])

def f(kx, ky):
    return np.abs(1 + np.exp(1j * (kx * a1[0] + ky * a1[1])) + np.exp(1j * (kx * a2[0] + ky * a2[1])))

XL, YL = 4.6, 3.6
n = 360
gx, gy = np.linspace(-XL, XL, n), np.linspace(-YL, YL, int(n * YL / XL))
KX, KY = np.meshgrid(gx, gy)
RK = 4 * np.pi / (3 * np.sqrt(3))
hexagon = [(RK * np.cos(np.radians(30 + 60 * k)), RK * np.sin(np.radians(30 + 60 * k))) for k in range(6)]
STOPS = [(0, "#FFFFFF"), (0.5, "#9DB0EE"), (1, "#22337F")]

with sx.doc("bg-graphene-zone", 660, 300):
    p = sx.Plot(150, 14, 340, 266, xlim=(-XL, XL), ylim=(-YL, YL))
    p.heat(f(KX, KY), 0, 3, STOPS)
    for lv in (0.5, 1.5, 2.0, 2.5):
        p.implicit(f, level=lv, col="#FFFFFF", w=0.5, n=200)
    p.implicit(f, level=1.0, col=ORANGE, w=1.3, n=240)
    sx.poly([(float(p.X(x)), float(p.Y(y))) for x, y in hexagon], closed=True, stroke=INK, width=1.1, fill=None)
    G = (float(p.X(0)), float(p.Y(0)))
    K = (float(p.X(hexagon[0][0])), float(p.Y(hexagon[0][1])))
    M = (float(p.X(2 * np.pi / 3)), float(p.Y(0)))
    for (x, y), lab in ((G, r"$\Gamma$"), (K, "$K$"), (M, "$M$")):
        sx.dot(x, y, 2.6, col=INK)
    sx.tex(r"$\Gamma$", G[0] - 6, G[1] - 6, 13, "#FFFFFF", anchor="right")
    sx.tex("$K$", K[0] + 8, K[1] + 4, 13, INK, valign="middle", bg="#FFFFFF")
    sx.tex("$M$", M[0] + 7, M[1] + 4, 13, INK, valign="middle", bg="#FFFFFF")
    sx.colorbar(512, 40, 8, 200, 0, 3, STOPS, ticks=[(0, "$0$"), (1, "$1$"), (2, "$2$"), (3, "$3$")],
                size=12)
    sx.tex(r"$|f(\mathbf k)|$", 512, 24, 13, INK)
    sx.tex(r"$k_x$", 490, 296, 13, DIM, anchor="right")
    sx.tex(r"$k_y$", 140, 26, 13, DIM, anchor="right")
