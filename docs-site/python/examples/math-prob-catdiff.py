# Examples for splinx.math.prob.catdiff. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% WrightFisher
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
alpha = [2.0, 3.0, 1.5]
x0 = sp.Dirichlet([40.0, 2.0, 2.0]).sample(400, seed=1)       # all start near e₁
wf = sp.WrightFisher(alpha, x0, np.linspace(0, 6, 241), seed=2)
labels = ("$e_1$", "$e_2$", "$e_3$")
with sx.doc("math-prob-catdiff-WrightFisher", 480, 220):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 0.5, 6.0]):
        T = sp.Ternary(85 + 155 * i, 125, 115, labels=labels, grid=4)
        if s == 6.0:
            T.bands(wf.stationary.pdf, levels=7, n=40, opacity=70)   # the stationary law Dir(α)
        T()
        T.points(wf.at(s), r=1.0, color=t.lilac)
        sx.tex(r"$t = %g$" % s, 85 + 155 * i, 22, 10, t.soft, anchor="center")

# %% DirichletPath
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
dp = sp.DirichletPath(3)               # Dir(1 + t e_i): uniform at t = 0, at the vertices for large t
with sx.doc("math-prob-catdiff-DirichletPath", 480, 200):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 3.0, 12.0]):
        T = sp.Ternary(80 + 160 * i, 115, 130, grid=0)
        T.bands(lambda p: dp.pdf(p, s), levels=8, n=48, vmax=6.0)
        T()
        x, _ = dp.sample(150, s, seed=1)
        T.points(x, r=0.9, color=t.lilac)
        sx.tex(r"$t = %g$" % s, 80 + 160 * i, 22, 10, t.soft, anchor="center")

# %% CategoricalCTMC
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
q = sp.CategoricalCTMC(3, "uniform", rate=1.0)             # jumps to a uniformly random category
p0 = np.eye(3)                                             # start in each category for sure
ts = np.linspace(0, 4, 60)
grid = np.linspace(0, 6, 600)
states = q.sample(np.zeros(3, int), grid, seed=1)           # three exact jump paths from category 1
with sx.doc("math-prob-catdiff-CategoricalCTMC", 480, 220):
    sx.background(t.bg)
    T = sp.Ternary(110, 125, 170, labels=("$1$", "$2$", "$3$"), grid=4)
    T()
    for i in range(3):
        T.curve(np.array([q.marginal(p0[i], s) for s in ts]), color=[t.sky, t.violet, t.lilac][i])  # to uniform
    T.points([[1 / 3, 1 / 3, 1 / 3]], r=2.4, color=t.ink)
    P = sx.Plot(260, 40, 200, 140, (0, 6), (-0.4, 2.4))
    for k, col in enumerate([t.sky, t.violet, t.lilac]):
        P.line(grid, states[:, k] + 0.08 * (k - 1), col=col, w=1.0, decimate=False)
    P.frame(xt="auto", yt=[(0, "1"), (1, "2"), (2, "3")], xl="$t$", yl="state")
