# Examples for splinx.math.manifold.surfaces. Each cell starts with "# %% <name>" and runs on its own.

# %% ParamSurface
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
band = mf.ParamSurface.moebius(1.0, 0.38)
u = np.linspace(0, 2 * np.pi, 400)
pts, e1, e2, nrm = band.frame_along(u, 0 * u)          # a frame carried once round the core
with sx.doc("manifold-param-surface", 320, 250):
    sx.background(t.bg)
    S = sx.Scene3D(320, 220, az=-70, el=32, box=((-1.4, 1.4), (-1.4, 1.4), (-0.6, 0.6)), aspect=(1, 1, 0.45))
    S.surface(*band.grid(220, 24), two_sided=(t.sky, t.violet), shade=0.45, smooth=(1, 1))
    S.place("band")
    S.lines([(pts[:, 0], pts[:, 1], pts[:, 2])], t.ink, w=1.0)
    S.arrows([pts[0]], vectors=[0.55 * nrm[0]], color=t.ink, width=1.8, tip=7, render="vector")       # start
    S.arrows([pts[-1]], vectors=[0.55 * nrm[-1]], color="#FFB86B", width=1.8, tip=7, render="vector")  # after one turn
    sx.tex(rf"area $= \iint\sqrt{{EG-F^2}}\,du\,dv = {band.area():.3f}$; the normal comes back reversed", 160, 238,
           9, t.ink, "center")

# %% metric_ellipse
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
mats = [np.eye(2), np.array([[4.0, 0.0], [0.0, 1.0]]), np.array([[3.0, 1.2], [1.2, 1.0]])]
with sx.doc("manifold-metric-ellipse", 420, 170):
    sx.background(t.bg)
    for k, G in enumerate(mats):
        P = sx.Plot(15 + 135 * k, 10, 120, 120, (-1.5, 1.5), (-1.5, 1.5))
        sx.line(P.X(-1.5), P.Y(0), P.X(1.5), P.Y(0), stroke=t.grid, width=0.6)
        sx.line(P.X(0), P.Y(-1.5), P.X(0), P.Y(1.5), stroke=t.grid, width=0.6)
        e = mf.metric_ellipse(G, 1.0)
        sx.poly(P.P(e[:, 0], e[:, 1]), True, fill=t.pos, stroke=None, opacity=20)
        sx.poly(P.P(e[:, 0], e[:, 1]), True, fill=None, stroke=t.pos, width=1.2)
        sx.tex(rf"$G = \begin{{pmatrix}} {G[0, 0]:g} & {G[0, 1]:g} \\ {G[1, 0]:g} & {G[1, 1]:g} \end{{pmatrix}}$",
               P.x0 + 60, 155, 9, t.ink, "center")

# %% tissot
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()


def hyperbolic(x, y):
    """The Poincaré disc metric 4 / (1 − |x|²)² · I: ellipses shrink towards the rim."""
    c = 4 / np.maximum(1 - x * x - y * y, 1e-3) ** 2
    return c[..., None, None] * np.eye(2)


with sx.doc("manifold-tissot", 300, 260):
    sx.background(t.bg)
    P = sx.Plot(30, 10, 240, 220, (-1.05, 1.05), (-1.05, 1.05))
    th = np.linspace(0, 2 * np.pi, 200)
    sx.poly(P.P(np.cos(th), np.sin(th)), True, fill=None, stroke=t.soft, width=0.8)
    mf.tissot(P, hyperbolic, n=15, r=0.12, mask=lambda x, y: x * x + y * y < 0.92)
    sx.text("unit circles of the hyperbolic metric on the disc", 150, 250, 9, t.soft, anchor="center")

# %% blend_metrics
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
g1 = lambda x, y: np.broadcast_to(np.eye(2), np.shape(x) + (2, 2))  # noqa: E731
g2 = lambda x, y: np.broadcast_to([[3.0, 1.2], [1.2, 1.0]], np.shape(x) + (2, 2))  # noqa: E731
pu = mf.PartitionOfUnity.interval([-1.6, 1.6], 2.4)
with sx.doc("manifold-blend-metrics", 420, 230):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 380, 190, (-2.5, 1.5 + 1.0), (-1.25, 1.25))
    g = lambda x, y: mf.blend_metrics([g1(x, y), g2(x, y)], np.nan_to_num(pu.weights(x)))  # noqa: E731
    mf.tissot(P, g, n=15, color=t.sky)
    sx.text("Euclidean on the left, a sheared metric on the right, blended by a partition of unity", 210, 220, 9,
            t.soft, anchor="center")
