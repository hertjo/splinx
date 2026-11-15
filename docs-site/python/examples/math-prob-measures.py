# Examples for splinx.math.prob.measures. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Cloud
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
shapes = [("moons", sp.Cloud.moons(500, seed=1)), ("ring", sp.Cloud.ring(500, seed=2)),
          ("crescent", sp.Cloud.crescent(500, seed=3)), ("spiral", sp.Cloud.spiral(500, seed=4))]
with sx.doc("math-prob-measures-Cloud", 480, 150):
    sx.background(t.bg)
    for i, (name, c) in enumerate(shapes):
        P = sx.Plot(10 + 117 * i, 22, 110, 110, (-2.2, 2.2), (-2.2, 2.2))
        sp.particles(P, c.x, r=1.0, color=[t.sky, t.violet, t.lilac, t.sky][i])
        sx.text(name, P.x0 + 55, 14, 9, t.soft, anchor="center")
        m = c.mean  # the weighted mean of the atoms
        sp.particles(P, [m], r=2.6, color=t.ink)

# %% GMM
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
g = sp.GMM([0.5, 0.3, 0.2], [[-1.2, 0.6], [1.3, 0.8], [0.2, -1.2]], [0.25, 0.15, 0.1])
with sx.doc("math-prob-measures-GMM", 480, 240):
    sx.background(t.bg)
    L = sx.Plot(10, 25, 210, 210, (-3, 3), (-3, 3))
    R = sx.Plot(260, 25, 210, 210, (-3, 3), (-3, 3))
    sp.density(L, g, levels=8)                                   # the exact pdf as bands
    sp.particles(L, g.sample(600, seed=1), r=0.9, color=t.lilac)
    X, Y = np.meshgrid(np.linspace(-2.7, 2.7, 15), np.linspace(-2.7, 2.7, 15))
    S = g.score(np.stack([X, Y], -1))                            # ∇ log p, exact
    R.quiver(X, Y, S[..., 0], S[..., 1], compress="tanh", cap=12, colors=[t.ghost, t.violet, t.sky])
    sx.text("density and samples", L.x0 + 4, 14, 9, t.soft)
    sx.text(r"score  ∇ log p", R.x0 + 4, 14, 9, t.soft)
