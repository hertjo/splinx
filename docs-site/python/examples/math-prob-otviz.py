# Examples for splinx.math.prob.otviz. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% CouplingLines
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.blobs(60, [(-2.2, 1.0), (-2.2, -1.0)], std=0.3, seed=1)
nu = sp.Cloud.ring(90, 1.1, 0.05, center=(2.0, 0.0), seed=2)
plan = sp.ot_exact(mu, nu)  # unequal sizes: a sparse plan, masses of different sizes

W, H = 440, 240
with sx.doc("math-prob-otviz-CouplingLines", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 0, W, H, (-4.0, 4.0), (-2.2, 2.2))
    sp.CouplingLines(P, plan, color=t.lilac, width=0.8)()  # opacity classes by transported mass
    sp.particles(P, mu.x, r=2, color=t.sky)
    sp.particles(P, nu.x, r=2, color=t.violet)
    sx.text(f"{len(plan.support()[0])} atoms in the plan", 16, 22, 10, t.ink)

# %% McCann
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.crescent(150, 1.2, center=(-2.2, 0.0), seed=4)
nu = sp.Cloud.ring(150, 1.0, 0.05, center=(2.2, 0.0), seed=5)
plan = sp.ot_exact(mu, nu)

W, H = 460, 230
with sx.doc("math-prob-otviz-McCann", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 10, W, 200, (-4.0, 4.0), (-1.75, 1.75))
    for s in (0.0, 0.5, 1.0):  # source, halfway, target; the colour mixes along the way
        sp.McCann(P, plan, t=s, r=1.6, paths=s == 0.0)()  # paths: the straight segments, faint
        sx.tex("$t = %.1f$" % s, float(P.X(-2.2 + 4.4 * s)), 222, 10, t.soft, "center")

# %% CouplingMatrix
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
xs = np.linspace(-2, 2, 32)
a = sp.GMM([0.5, 0.5], [[-1.0], [0.9]], [0.15, 0.2]).pdf(xs)
b = sp.GMM([0.6, 0.4], [[-0.3], [1.4]], [0.25, 0.05]).pdf(xs)
plan = sp.ot_exact(sp.Cloud(xs, a), sp.Cloud(xs, b))  # 1D: a monotone staircase

W, H = 300, 260
with sx.doc("math-prob-otviz-CouplingMatrix", W, H):
    sx.background(t.bg)
    sp.CouplingMatrix(plan, 70, 50, 180, 180)()  # source weights left, target weights on top
    sx.text("sources", 20, 145, 9, t.sky, anchor="center")
    sx.text("targets", 160, 22, 9, t.violet, anchor="center")
    sx.tex(r"$W_2^2 = %.3f$" % plan.cost, 160, 250, 10, t.ink, "center")

# %% SinkhornAnneal
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
xs = np.linspace(-2, 2, 32)
a = sp.GMM([0.5, 0.5], [[-1.0], [0.9]], [0.15, 0.2]).pdf(xs)
b = sp.GMM([0.6, 0.4], [[-0.3], [1.4]], [0.25, 0.05]).pdf(xs)
A = sp.SinkhornAnneal(sp.Cloud(xs, a), sp.Cloud(xs, b), eps_hi=2.0, eps_lo=1e-3, stages=16)

W, H = 470, 200
with sx.doc("math-prob-otviz-SinkhornAnneal", W, H):
    sx.background(t.bg)
    for k, s in enumerate([0.0, 0.4, 0.7, 1.0]):  # positions along the annealing schedule
        x0 = 30 + 112 * k
        sp.CouplingMatrix(lambda s=s: A.P(s), x0, 40, 90, 90)()
        sx.tex(r"$\varepsilon = %.3g$" % A.eps(s), x0 + 45, 152, 9, t.ink, "center")
        sx.tex(r"$\langle P, C\rangle = %.3f$" % A.cost(s), x0 + 45, 168, 8, t.soft, "center")
    sx.tex(r"exact: $W_2^2 = %.3f$" % A.exact.cost, 30, 192, 9, t.soft)

# %% KantorovichPotentials
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x = np.linspace(-1.6, 1.6, 12)
y = np.linspace(-1.2, 1.9, 10)
plan = sp.ot_exact(x[:, None], y[:, None])  # exact potentials: f under every parabola, touching on the plan

W, H = 400, 250
with sx.doc("math-prob-otviz-KantorovichPotentials", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 340, 190, (-2.2, 2.4), (-2.0, 2.0))
    sp.KantorovichPotentials(P, plan, parabolas=10, gaps=12)()  # gaps: zero for exact potentials
    sx.tex(r"$f$ (sky) under $x \mapsto (x - y_j)^2 - g_j$ (violet)", 30, 22, 10, t.ink)
    sx.tex(r"$f_i + g_j \leq C_{ij}$, equal on the plan", 30, 240, 9, t.soft)

# %% QuantileView
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x = sp.GMM([0.5, 0.5], [[-1.3], [0.9]], [0.12, 0.25]).sample(40, seed=1)[:, 0]
y = sp.GMM([0.7, 0.3], [[-0.2], [1.6]], [0.3, 0.05]).sample(30, seed=2)[:, 0]

W, H = 420, 250
with sx.doc("math-prob-otviz-QuantileView", W, H):
    sx.background(t.bg)
    P = sx.Plot(50, 30, 340, 190, (0, 1), (-2.6, 2.6))
    q = sp.QuantileView(P, x, y, t=0.5)  # dashed: the halfway quantile mix
    sx.multi([[(P.x0, P.Y(0)), (P.x0 + P.w, P.Y(0))], [(P.x0, P.y0), (P.x0, P.y0 + P.h)]], stroke=t.major, width=0.7)
    q()
    sx.tex("$s$", P.x0 + P.w + 6, P.Y(0) + 4, 10, t.soft)
    sx.tex(r"$F^{-1}$, $G^{-1}$; shaded area $= W_1 = %.3f$" % q.distance(), 50, 22, 10, t.ink)

# %% GaussianBrenier
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
m1, S1 = np.array([-1.4, -0.1]), np.array([[0.55, 0.18], [0.18, 0.22]])
m2, S2 = np.array([1.4, 0.1]), np.array([[0.15, -0.1], [-0.1, 0.5]])

W, H = 440, 250
with sx.doc("math-prob-otviz-GaussianBrenier", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 10, W, 230, (-3.4, 3.4), (-1.78, 1.78))
    gb = sp.GaussianBrenier(P, m1, S1, m2, S2, n=300, seed=3, t=0.5)  # halfway along the map
    gb()
    sx.tex(r"$W_2^2 = \mathbb{E}\,|T(x) - x|^2 = %.3f$" % gb.w2 ** 2, 16, 22, 10, t.ink)

# %% ellipse_points
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
m, S = np.array([0.0, 0.0]), np.array([[1.0, 0.6], [0.6, 0.6]])
x = np.random.default_rng(1).multivariate_normal(m, S, 400)

W, H = 360, 250
with sx.doc("math-prob-otviz-ellipse_points", W, H):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 320, 230, (-3.5, 3.5), (-2.5, 2.5))
    sp.particles(P, x, r=1.2, color=t.soft, opacity=60)
    for r, col in [(1, t.sky), (2, t.violet), (3, t.lilac)]:
        E = sp.ellipse_points(m, S, r)
        sx.poly(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], stroke=col, width=1.4, fill=None)
        k = np.argmax(E[:, 0] - E[:, 1])  # the label just outside the ring, at its lower right
        sx.tex(r"$%d\sigma$" % r, float(P.X(E[k, 0])) + 3, float(P.Y(E[k, 1])) + 3, 9, col, valign="top", bg=t.bg)

# %% mass_classes
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.blobs(20, [(-2.0, 0.0)], std=0.4, seed=1)
nu = sp.Cloud.blobs(20, [(2.0, 0.6), (2.0, -0.6)], std=0.25, seed=2)
plan = sp.sinkhorn(mu, nu, eps=0.05)
i, j, m = plan.support(1e-2)
cls = sp.mass_classes(m, 4)  # 0 (lightest) … 3 (heaviest), binned in log mass
cols = [t.major, t.violet, t.sky, t.lilac]

W, H = 440, 240
with sx.doc("math-prob-otviz-mass_classes", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 20, W, 200, (-3.3, 3.3), (-1.5, 1.5))
    for c in range(4):
        k = cls == c
        sx.multi([[(P.X(mu.x[a, 0]), P.Y(mu.x[a, 1])), (P.X(nu.x[b, 0]), P.Y(nu.x[b, 1]))]
                  for a, b in zip(i[k], j[k])], stroke=cols[c], width=0.4 + 0.5 * c, fill=None)
        sx.rect(20 + 70 * c, 222, 10, 10, fill=cols[c])
        sx.text(f"class {c}", 34 + 70 * c, 231, 9, t.soft)
    sp.particles(P, mu.x, r=2.2, color=t.sky)
    sp.particles(P, nu.x, r=2.2, color=t.violet)
