# Examples for splinx.plot.axes. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% NumberLine
from splinx import draw as sx

with sx.doc("plot-axes-numberline", 340, 120):
    L = sx.NumberLine(30, 70, 280, (-3, 3), step=1, tip=True)
    L()                                      # draw it
    for v, col in [(-2.5, "#E8862A"), (0.75, "#3B5BDB"), (2.0, "#16143C")]:
        x, y = L.n2p(v)                      # number -> point on the line
        sx.circle(x, y, 4.5, fill=col, stroke=None)
        sx.tex(f"${v:g}$", x, y - 12, 9, col, anchor="center")
    sx.text("L.n2p(v) places a value on the line", 170, 26, 10, "#6C6A8E", anchor="center")

# %% polar
import numpy as np
from splinx import draw as sx
from splinx.plot.axes import polar

with sx.doc("plot-axes-polar", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-1.2, 1.2), (-1.2, 1.2))
    polar(P, rings=4, spokes=12, rmax=1.0, labels=True)   # rings, spokes and angle labels
    t = np.linspace(0, 2 * np.pi, 600)
    r = np.cos(3 * t)                                     # a three-petalled rose r = cos 3θ
    P.line(r * np.cos(t), r * np.sin(t), "#3B5BDB", 1.6)

# %% implicit
from splinx import draw as sx
from splinx.plot.axes import implicit

with sx.doc("plot-axes-implicit", 300, 262):
    P = sx.Plot(30, 15, 250, 200, (-2, 2), (-1.6, 1.6))
    P.frame(xt="auto", yt="auto", grid=True)
    for c, col in [(-0.3, "#9FD3F5"), (0.0, "#3B5BDB"), (0.5, "#16143C")]:
        implicit(P, lambda X, Y: Y**2 - X**3 + X, level=c, col=col, w=1.6)   # y² = x³ − x + c
    sx.tex(r"$y^2 - x^3 + x = c,\ c \in \{-0.3, 0, 0.5\}$", 155, 252, 9, anchor="center")

# %% contour_lines
import numpy as np
from splinx import draw as sx
from splinx.plot.axes import contour_lines

xs = np.linspace(-2, 2, 80)
ys = np.linspace(-2, 2, 80)
X, Y = np.meshgrid(xs, ys)
F = np.exp(-((X - 0.6) ** 2 + Y**2)) + np.exp(-((X + 0.7) ** 2 + (Y - 0.4) ** 2) * 1.5)

with sx.doc("plot-axes-contour-lines", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-2, 2), (-2, 2))
    P.frame(grid=False, box=True)
    for k, lev in enumerate([0.15, 0.35, 0.55, 0.75, 0.95]):
        for C in contour_lines(F, xs, ys, level=lev):     # polylines in data coordinates
            C = np.asarray(C)
            P.line(C[:, 0], C[:, 1], ["#C9C6FF", "#9C9AE8", "#6B67EE", "#3B5BDB", "#16143C"][k], 1.2)
