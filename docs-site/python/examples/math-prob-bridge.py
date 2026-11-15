# Examples for splinx.math.prob.bridge. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% brownian_bridge
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
ts = np.linspace(0, 1, 201)
a, b = np.zeros((10, 1)), np.full((10, 1), 1.0)
X = sp.brownian_bridge(a, b, ts, sigma=0.6, seed=1)       # pinned at 0 (t = 0) and 1 (t = 1)
P = sx.Plot(40, 20, 400, 180, (0, 1), (-1.0, 2.0))
with sx.doc("math-prob-bridge-brownian_bridge", 480, 230):
    sx.background(t.bg)
    sd = 0.6 * np.sqrt(ts * (1 - ts))                       # ± one standard deviation
    P.area(ts, ts - sd, ts + sd, t.ghost, op=70)
    for i in range(X.shape[1]):
        P.line(ts, X[:, i, 0], col=t.violet, w=0.7)
    P.line(ts, ts, col=t.sky, w=1.4, dash=[4, 3])
    P.frame(xt="auto", yt="auto", xl="$t$", yl="$X_t$")

# %% SchrodingerBridge
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.crescent(50, 1.0, center=(-1.8, 0.0), seed=4)
nu = sp.Cloud.ring(50, 0.9, 0.04, center=(1.8, 0.0), seed=5)
sb = sp.SchrodingerBridge(mu, nu, sigma_max=0.6, sigma_min=0.05, stages=12)
with sx.doc("math-prob-bridge-SchrodingerBridge", 480, 200):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 1.0]):                      # s = 0: σ_max, s = 1: σ_min
        P = sx.Plot(10 + 240 * i, 25, 220, 165, (-3.2, 3.2), (-2.4, 2.4))
        sb.s._now = s
        sb.bridges(P, n=16, opacity=70)()                    # Brownian bridges between the plan's pairs
        sp.particles(P, mu.x, r=1.6, color=t.sky)
        sp.particles(P, nu.x, r=1.6, color=t.violet)
        sx.tex(r"$\sigma = %.2f$" % sb.sigma(), P.x0 + 4, 16, 10, t.soft)

# %% I2SBToy
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
clean = sp.GMM([0.4, 0.3, 0.3], [[-1.5, 0.9], [1.5, 0.9], [0.0, -1.4]], 0.03)
toy = sp.I2SBToy(clean, tau=0.4, sigma=0.2)
x, y = toy.degrade(200, seed=2)                 # clean draws and their noisy observations
x0 = toy.posterior_sample(y, seed=3)            # exact posterior draws p(x₀ | y)
ts = np.linspace(1.0, 0.0, 41)
br = toy.paths(y, x0, ts, seed=4)               # bridges from y back to x₀
with sx.doc("math-prob-bridge-I2SBToy", 260, 270):
    sx.background(t.bg)
    P = sx.Plot(15, 25, 230, 230, (-2.6, 2.6), (-2.6, 2.6))
    sp.density(P, clean, levels=5, n=64, opacity=60)
    sp.trails(P, br, 40, length=40, color=t.soft, width=0.5, opacity=60, every=3)
    sp.particles(P, y, r=1.2, color=t.sky)
    sp.particles(P, x0, r=1.2, color=t.lilac)
    sx.text("observations (sky) restored to posterior draws", P.x0, 14, 8, t.soft)

# %% path_length
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
ts = np.linspace(0, 1, 101)
a = np.zeros((20, 2)) + [-2.0, 0.0]
b = np.zeros((20, 2)) + [2.0, 0.0]
with sx.doc("math-prob-bridge-path_length", 480, 200):
    sx.background(t.bg)
    for i, s in enumerate([0.15, 0.6]):
        P = sx.Plot(10 + 240 * i, 30, 220, 160, (-2.6, 2.6), (-1.9, 1.9))
        X = sp.brownian_bridge(a, b, ts, sigma=s, seed=1)
        sx.multi([np.c_[P.X(X[:, k, 0]), P.Y(X[:, k, 1])] for k in range(X.shape[1])],
                 stroke=t.violet, width=0.6, fill=None, opacity=70)
        sx.tex(r"$\sigma = %g$: mean length $%.1f$" % (s, sp.path_length(X)), P.x0 + 4, 18, 10, t.soft)
