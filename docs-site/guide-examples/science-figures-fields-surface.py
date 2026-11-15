import numpy as np
from splinx import draw as sx

# a free-energy surface over two collective variables: three basins in a shallow bowl
BASINS = [((1.0, 0.0), 1.7, 0.30), ((-0.5, 0.87), 1.4, 0.25), ((-0.5, -0.87), 1.1, 0.25)]
def G(x, y):
    return 0.3 * (x ** 2 + y ** 2) - sum(d * np.exp(-((x - a) ** 2 + (y - b) ** 2) / w) for (a, b), d, w in BASINS)
u = np.linspace(-1.8, 1.8, 90)
X, Y = np.meshgrid(u, u)
Z = G(X, Y)
STOPS = [(0, "#1B1F5E"), (0.35, "#3B5BDB"), (0.7, "#74C0FC"), (1, "#F1F3F5")]
lo, hi = -1.8, 2.0

# a path between the two deepest basins, over the ridge between them
s = np.linspace(0, 1, 80)
px, py = 1.0 - 1.5 * s, 0.87 * s + 0.35 * np.sin(np.pi * s)

with sx.doc("science-figures-fields-surface", 470, 250):
    S = sx.Scene3D(290, 250, az=-110, el=45, box=((-1.8, 1.8), (-1.8, 1.8), (lo, hi)), aspect=(1, 1, 0.55))
    S.floor()
    S.surface(X, Y, Z, colors=Z, stops=STOPS, zlim=(lo, hi))
    S.place()
    S.mesh(X, Y, Z, every=(6, 6), col="#FFFFFF", w=0.25)
    S.lines([(px, py, G(px, py) + 0.03)], "#E8590C", 1.6)
    S.axes_labels("$s_1$", "$s_2$", r"$G$")
    S.dots(px[[0, -1]], py[[0, -1]], G(px[[0, -1]], py[[0, -1]]) + 0.03, r=2.4, col="#E8590C")

    # the same surface from above: filled contours, the path and a colour bar
    p = sx.Plot(318, 40, 120, 120, xlim=(-1.8, 1.8), ylim=(-1.8, 1.8))
    lv = np.linspace(lo, hi, 20)
    sx.iso_bands(p, Z, lv, ["#%02X%02X%02X" % tuple(c) for c in sx.cmap(lv, lo, hi, STOPS)])
    p.line(px, py, col="#E8590C", w=1.4)
    p.text(r"$\alpha$", 1.0, 0.0, size=8, col="#FFFFFF", anchor="center", dy=11)
    p.text(r"$\beta$", -0.5, 0.87, size=8, col="#FFFFFF", anchor="center", dy=-6)
    p.frame(xt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid=False,
            box=True, xl="$s_1$", yl="$s_2$")
    sx.colorbar(318, 196, 120, 6, lo, hi, STOPS, ticks=[(-1.5, "$-1.5$"), (0, "$0$"), (1.5, "$1.5$")])
    sx.tex(r"$G$ ($k_\mathrm{B}T$)", 378, 228, 7, anchor="center")
