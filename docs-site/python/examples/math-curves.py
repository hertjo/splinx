# Examples for splinx.math.curves. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% SpaceCurve
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
C = sm.SpaceCurve(lambda s: (np.sin(s) + 2 * np.sin(2 * s), np.cos(s) - 2 * np.cos(2 * s), -np.sin(3 * s)))   # a trefoil
ts = np.linspace(0, 2 * np.pi, 400)
kappa = [C.curvature(s) for s in ts]
tau = [C.torsion(s) for s in ts]
with sx.doc("math-curves-SpaceCurve", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(260, 270, az=-55, el=28, box=((-3.3, 3.3),) * 2 + ((-1.4, 1.4),), aspect=(1, 1, 0.45), res=0.25)
    xyz = C.points(ts)
    x, y, _ = S.proj(xyz[:, 0], xyz[:, 1], xyz[:, 2])
    sx.poly(np.c_[x, y], closed=True, stroke=t.sky, width=1.8, fill=None)
    for i, (vals, lab, col, lo, hi) in enumerate([(kappa, r"\kappa", t.sky, 0, 1.4), (tau, r"\tau", t.violet, -1.2, 1.2)]):
        P = sx.Plot(280, 30 + 120 * i, 180, 90, (0, 2 * np.pi), (lo, hi))
        sx.line(P.X(0), P.Y(0), P.X(2 * np.pi), P.Y(0), stroke=t.major, width=0.6)
        P.line(ts, vals, col=col, w=1.4)
        sx.tex(f"${lab}(t)$", 280, 24 + 120 * i, 11, col)

# %% frenet_arrows
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
C = sm.SpaceCurve(lambda s: (np.cos(s), np.sin(s), 0.25 * s))      # a helix
xyz = C.points(np.linspace(0, 4 * np.pi, 400))
with sx.doc("math-curves-frenet_arrows", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, az=-50, el=20, box=((-1.6, 1.6), (-1.6, 1.6), (0, 3.2)), aspect=(1, 1, 1), res=0.25)
    S.lines([(xyz[:, 0], xyz[:, 1], xyz[:, 2])], col=t.deep, w=2.0)
    for s in (1.0, 8.0):
        sm.frenet_arrows(S, C, s, length=0.7)          # T, N, B at three points

# %% osculating_circle
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda s: (2 * np.cos(s), 1.2 * np.sin(s))     # an ellipse
with sx.doc("math-curves-osculating_circle", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(40, 10, 400, 250, (-3.2, 3.2), (-2, 2))
    s = np.linspace(0, 2 * np.pi, 300)
    x, y = f(s)
    sx.poly([(P.X(a), P.Y(b)) for a, b in zip(x, y)], closed=True, stroke=t.ink, width=1.4, fill=None)
    for s0, col in ((0.0, t.sky), (2.5, t.violet)):
        c, r = sm.osculating_circle(f, s0)            # centre and radius of curvature
        sx.circle(P.X(c[0]), P.Y(c[1]), r * P.w / 6.4, fill=None, stroke=col, width=1.2)
        p = f(s0)
        sx.line(P.X(p[0]), P.Y(p[1]), P.X(c[0]), P.Y(c[1]), stroke=col, width=0.8, dash=[3, 2])
        sx.dot(P.X(p[0]), P.Y(p[1]), 2.6, col=col)
        sx.dot(P.X(c[0]), P.Y(c[1]), 2.0, col=col)
        sx.text(f"r = {r:.3f}", P.X(c[0]), P.Y(c[1]) + 16, 9, col, anchor="center")   # under the centre, inside the circle

# %% evolute
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda s: (2 * np.cos(s), np.sin(s))
s = np.linspace(0, 2 * np.pi, 400)
E = sm.evolute(f, s)                     # the centres of curvature: an astroid-like curve
with sx.doc("math-curves-evolute", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(40, 10, 400, 250, (-3.2, 3.2), (-2, 2))
    x, y = f(s)
    for k in range(0, 400, 16):          # normals of the ellipse: they touch the evolute
        sx.line(P.X(x[k]), P.Y(y[k]), P.X(E[k, 0]), P.Y(E[k, 1]), stroke=t.ghost, width=0.7)
    sx.poly([(P.X(a), P.Y(b)) for a, b in zip(x, y)], closed=True, stroke=t.ink, width=1.4, fill=None)
    sx.poly([(P.X(a), P.Y(b)) for a, b in E], closed=True, stroke=t.sky, width=1.6, fill=None)

# %% involute
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda s: (np.cos(s), np.sin(s))                 # the unit circle
s = np.linspace(0, 2 * np.pi, 300)
I = sm.involute(f, s, 0.0)                           # the end of a string unwound from t = 0
with sx.doc("math-curves-involute", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(80, 10, 320, 250, (-5.4, 7.4), (-5.0, 5.0))
    sx.circle(P.X(0), P.Y(0), P.w / 12.8, fill=t.panel, stroke=t.ink, width=1.4)
    sx.polyline([(P.X(a), P.Y(b)) for a, b in I], stroke=t.sky, width=1.6)
    for k in range(25, 300, 40):                     # the taut string, tangent to the circle
        c = f(s[k])
        sx.line(P.X(c[0]), P.Y(c[1]), P.X(I[k, 0]), P.Y(I[k, 1]), stroke=t.violet, width=0.8)

# %% geodesic
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
Rr, rr = 2.0, 0.8
X = lambda u, v: ((Rr + rr * np.cos(v)) * np.cos(u), (Rr + rr * np.cos(v)) * np.sin(u), rr * np.sin(v))   # a torus
paths = [sm.geodesic(X, (0.0, 0.0), (np.cos(a) / Rr, np.sin(a) / rr), length=16.0, steps=500)[1]
         for a in np.linspace(0, np.pi, 6, endpoint=False) + 0.13]
uu, vv = np.meshgrid(np.linspace(0, 2 * np.pi, 72), np.linspace(0, 2 * np.pi, 36))
TX, TY, TZ = X(uu, vv)
with sx.doc("math-curves-geodesic", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, az=-35, el=38, box=((-3, 3), (-3, 3), (-1.2, 1.2)), aspect=(1, 1, 0.4))
    S.surface(TX, TY, TZ, colors=np.full(TX.shape + (3,), [40, 38, 110], float), shade=0.6)
    S.place("torus")
    cols = sm.phase_colors(np.linspace(0, 2 * np.pi, len(paths), endpoint=False))
    for p, col in zip(paths, cols):
        S.lines([(p[:, 0], p[:, 1], p[:, 2])], col=col, w=1.4, eps=0.05)
