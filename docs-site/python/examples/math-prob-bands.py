# Examples for splinx.math.prob.bands. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% density
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
g = sp.GMM.ring(8, radius=2.0, std=0.3)
with sx.doc("math-prob-bands-density", 480, 240):
    sx.background(t.bg)
    L = sx.Plot(10, 25, 210, 210, (-3, 3), (-3, 3))
    R = sx.Plot(260, 25, 210, 210, (-3, 3), (-3, 3))
    sp.density(L, g, levels=8, mode="bands")                       # a mixture: nested vector bands
    flower = lambda X, Y: np.exp(-(np.hypot(X, Y) - 1.8) ** 2 / 0.15) * (1.2 + np.cos(3 * np.arctan2(Y, X)))
    sp.density(R, flower, levels=6)                               # any f(X, Y), evaluated on a grid
    sx.text("GMM, 8 bands", L.x0 + 4, 14, 9, t.soft)
    sx.text("a function f(x, y)", R.x0 + 4, 14, 9, t.soft)

# %% density_levels
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
g = sp.GMM([0.6, 0.4], [[-1.0], [1.4]], [0.25, 0.12])
xs = np.linspace(-3, 3, 300)
p = g.pdf(xs)
P = sx.Plot(40, 20, 400, 180, (-3, 3), (0, 1.05 * p.max()))
with sx.doc("math-prob-bands-density_levels", 480, 230):
    sx.background(t.bg)
    for lev in sp.density_levels(p.max(), levels=8, gamma=1.6):    # more levels in the tails
        P.line([-3, 3], [lev, lev], col=t.violet, w=0.6, dash=[3, 3])
    P.line(xs, p, col=t.sky, w=1.6)
    P.frame(xt="auto", yt="auto", xl="$x$", yl="$p(x)$")

# %% density_raster
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
g = sp.GMM.ring(5, radius=1.6, std=0.7)
with sx.doc("math-prob-bands-density_raster", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    F, xs, ys = g.grid(P, n=160)               # F[i, j] at (xs[j], ys[i]), row 0 at the bottom
    sp.density_raster(P, F)                    # one smooth image on the density ramp

# %% particles
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
g = sp.GMM.ring(6, radius=2.0, std=0.35)
X, k = g.sample(4000, seed=1, labels=True)
with sx.doc("math-prob-bands-particles", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    sp.particles(P, X, r=0.8, groups=k % 2, colors=[t.sky, t.violet])   # 4000 dots, two paths

# %% trails
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(300, std=1.2, seed=2).x
spin = lambda x, t_: np.c_[-x[:, 1], x[:, 0]] - 0.3 * x            # an inward spiral
paths = sp.integrate(x0, spin, 0.0, np.linspace(0, 3, 61))          # (T, N, 2)
with sx.doc("math-prob-bands-trails", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    sp.trails(P, paths, k=40, length=20, color=t.sky, width=0.8)     # the last 20 steps up to step 40
    sp.particles(P, paths[40], r=1.2, color=t.lilac)
