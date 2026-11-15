# Examples for splinx.math.manifold.stokes. Each cell starts with "# %% <name>" and runs on its own.

# %% line_integral
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (2 * x * y, x * x)  # noqa: E731   exact: d(x²y), so only the end points count
s = np.linspace(0, 1, 200)
paths = [(np.c_[-1 + 2 * s, -0.6 + 1.6 * s], t.sky),
         (np.c_[-1 + 2 * s, -0.6 + 1.6 * s + 0.5 * np.sin(np.pi * s)], t.violet),
         (np.c_[-1 + 2 * s ** 2, -0.6 + 1.6 * s - 0.7 * np.sin(2 * np.pi * s)], t.lilac)]
with sx.doc("manifold-line-integral", 360, 230):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 220, 190, (-1.3, 1.3), (-1.2, 1.55))
    mf.covector_strokes(P, alpha, n=11, k=3, color=t.soft, opacity=60)
    for k, (L, col) in enumerate(paths):
        P.line(L[:, 0], L[:, 1], col=col, w=1.6, decimate=False)
        sx.tex(rf"$\int\alpha = {mf.line_integral(alpha, L):.4f}$", 255, 70 + 30 * k, 10, col)
    for x, y in ((-1, -0.6), (1, 1.0)):
        sx.dot(float(P.X(x)), float(P.Y(y)), 3, t.ink)
    sx.tex(r"$\alpha = d(x^2 y)$: the same for every path", 180, 222, 10, t.ink, "center")

# %% oriented_boundary
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
th = np.linspace(0, 2 * np.pi, 300, endpoint=False)
outer = np.c_[1.3 * np.cos(th) * (1 + 0.12 * np.cos(3 * th)), 1.0 * np.sin(th) * (1 + 0.12 * np.cos(3 * th))]
hole = np.c_[0.5 * np.cos(-th) + 0.15, 0.42 * np.sin(-th)]     # clockwise
with sx.doc("manifold-oriented-boundary", 320, 240):
    sx.background(t.bg)
    P = sx.Plot(15, 10, 290, 210, (-1.9, 1.9), (-1.38, 1.38))
    sx.poly(P.P(*outer.T), True, fill=t.deep, stroke=None)
    sx.poly(P.P(*hole.T), True, fill=t.bg, stroke=None)
    mf.oriented_boundary(P, [outer, hole], arrows=6, normal_length=0.25)
    sx.text("outer boundary anticlockwise, hole clockwise; normals point out of the region", 160, 232, 8.5, t.soft,
            anchor="center")

# %% CellCirculation
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(10, 5, 230, 230, (-1.5, 1.5), (-1.5, 1.5))


def blob(u, v):
    r = u * (1 + 0.17 * np.cos(3 * v + 0.4) + 0.09 * np.sin(2 * v))
    return r * np.cos(v), r * np.sin(v)


alpha = lambda x, y: (-y * np.cos(x), x + np.sin(2 * y) * x * x)  # noqa: E731
cells = mf.CellCirculation(P, blob, nu=4, nv=14, curl=lambda x, y: mf.curl2(alpha, x, y))
per_cell, boundary = cells.circulations(alpha)
note = lambda: sx.tex(rf"$\sum$ cells $= {per_cell.sum():.3f}$, $\oint_{{\partial M}} = {boundary:.3f}$", 250, 120, 9, t.ink)  # noqa: E731
sx.background(t.bg)
sx.add(cells, note)
sx.play(cells.grow(1), duration=1.2, ease="in_out")
sx.play(cells.cancel(1), duration=1.2, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-cell-circulation", 400, 240, fps=20).mp4()

# %% ColumnCollapse
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(20, 10, 300, 200, (-3.0, 1.0), (-1.5, 1.5))
f = lambda x, y: np.exp(-((x + 0.6) ** 2 / 0.8 + y * y / 0.5)) * np.cos(2 * y)  # noqa: E731
col = mf.ColumnCollapse(P, f, x_edge=0.0, rows=12)
sx.background(t.bg)
sx.add(col)
sx.play(col.sweep(1), duration=2.4, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-column-collapse", 340, 220, fps=20).mp4()

# %% Planimeter
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(10, 10, 220, 220, (-1.5, 1.5), (-1.5, 1.5))
th = np.linspace(0, 2 * np.pi, 300)
r = 1 + 0.17 * np.cos(3 * th + 0.4) + 0.09 * np.sin(2 * th)
pl = mf.Planimeter(P, np.c_[r * np.cos(th), r * np.sin(th)], origin=(0.9, -0.9))
readout = lambda: sx.tex(rf"$\tfrac12\oint x\,dy-y\,dx = {pl.area():.3f}$", 240, 120, 10, t.ink)  # noqa: E731
sx.background(t.bg)
sx.add(pl, readout)
sx.play(pl.trace(1), duration=2.5)
sx.wait(0.3)
sx.Anim("manifold-planimeter", 400, 240, fps=20).mp4()
