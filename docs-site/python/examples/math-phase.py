# Examples for splinx.math.phase. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% phase_portrait
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: (y, x - x ** 3 - 0.3 * y)           # a damped particle in a double well
with sx.doc("math-phase-phase_portrait", 560, 300):
    sx.background(t.bg)
    P = sx.Plot(30, 20, 500, 260, (-2.2, 2.2), (-1.15, 1.15))
    out = sm.phase_portrait(P, f, density=1.6, starts=[(-1.0, 1.05), (1.0, -1.05), (0.05, 0.3)], t=30)
    for fp in out["points"]:
        print(f"({fp.x:+.2f}, {fp.y:+.2f})  {fp.name}")

# %% fixed_points  [no picture]
import numpy as np
import splinx.math as sm

a, b, g, d = 1.0, 0.5, 0.75, 0.25                         # Lotka–Volterra: prey x, predators y
f = lambda x, y: (a * x - b * x * y, d * x * y - g * y)
for fp in sm.fixed_points(f, ((-0.5, 6), (-0.5, 6))):
    print(f"({fp.x:.3f}, {fp.y:.3f})  {fp.name:8s}  eigenvalues {np.round(fp.eigenvalues, 4)}")

# %% FixedPoint  [no picture]
import numpy as np
import splinx.math as sm

fp = sm.fixed_points(lambda x, y: (y, -0.25 * y - np.sin(x)), ((-1, 1), (-1, 1)))[0]
print(fp.name, np.round(fp.xy, 6) + 0.0, "trace", fp.trace, "det", round(fp.det, 6))
print(np.round(fp.J, 6))

# %% classify  [no picture]
import splinx.math as sm

for J in ([[-1, 0], [0, -2]], [[1, 0], [0, -1]], [[0, 1], [-1, 0]], [[-1, 2], [-2, -1]], [[-1, 1], [0, -1]]):
    print(J, "→", sm.classify(J))

# %% jacobian2  [no picture]
import numpy as np
import splinx.math as sm

f = lambda x, y: (np.sin(x) * y, x * x - y)
print(np.round(sm.jacobian2(f, 0.5, 2.0), 6))            # [[y cos x, sin x], [2x, -1]]

# %% nullclines
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: (y - x ** 2 + 1, x + 0.5 * y - 1)       # where the nullclines cross, the flow stops
box = ((-2.2, 2.2), (-1.5, 3.0))
with sx.doc("math-phase-nullclines", 480, 300):
    sx.background(t.bg)
    P = sx.Plot(30, 20, 420, 260, *box)
    P.streamlines(f, density=1.3, col=t.ghost, w=0.6)
    nu, nv = sm.nullclines(f, box)
    sx.multi([P.P(L[:, 0], L[:, 1]) for L in nu], stroke=t.sky, width=1.6)       # u = 0: the flow is vertical
    sx.multi([P.P(L[:, 0], L[:, 1]) for L in nv], stroke=t.violet, width=1.6)    # v = 0: horizontal
    for fp in sm.fixed_points(f, box):
        sm.fixed_point_mark(float(P.X(fp.x)), float(P.Y(fp.y)), fp, r=4)

# %% separatrices
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: (y, x - x ** 3 - 0.3 * y)
box = ((-2.2, 2.2), (-1.15, 1.15))
with sx.doc("math-phase-separatrices", 560, 300):
    sx.background(t.bg)
    P = sx.Plot(30, 20, 500, 260, *box)
    P.streamlines(f, density=1.4, col=t.ghost, w=0.6)
    saddle = [fp for fp in sm.fixed_points(f, box) if fp.kind == "saddle"][0]
    sp = sm.separatrices(f, saddle, box, t=40)
    for path in sp["stable"]:                                  # the borders between the two wells' basins
        P.line(path[:, 0], path[:, 1], col=t.sky, w=1.8)
    for path in sp["unstable"]:                                # where the flow leaves the saddle
        P.line(path[:, 0], path[:, 1], col=t.violet, w=1.8)
    sm.fixed_point_mark(float(P.X(0)), float(P.Y(0)), saddle, r=4)

# %% fixed_point_mark
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
mats = [[[-1, 2], [-2, -1]], [[-1, 0], [0, -2]], [[1, 0], [0, -1]], [[0.4, 2], [-2, 0.4]], [[0, 1], [-1, 0]]]
with sx.doc("math-phase-fixed_point_mark", 480, 120):
    sx.background(t.bg)
    for k, J in enumerate(mats):
        f = lambda x, y, J=np.array(J, float): (J[0, 0] * x + J[0, 1] * y, J[1, 0] * x + J[1, 1] * y)
        fp = sm.fixed_points(f, ((-1, 1), (-1, 1)), n=5)[0]
        P = sx.Plot(14 + k * 94, 10, 80, 80, (-1, 1), (-1, 1))
        P.streamlines(f, density=0.9, col=t.ghost, w=0.5)
        sm.fixed_point_mark(float(P.X(0)), float(P.Y(0)), fp, r=4.5)
        sx.text(fp.name, 54 + k * 94, 108, 8.5, t.soft, anchor="center")
