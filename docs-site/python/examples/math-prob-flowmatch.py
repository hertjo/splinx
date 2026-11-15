# Examples for splinx.math.prob.flowmatch. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% FlowMatching
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
target = sp.GMM.ring(5, radius=2.0, std=0.2)
fm = sp.FlowMatching(target)                       # source N(0, I) at t = 0, target at t = 1
x0 = sp.Cloud.gaussian(400, seed=1).x
paths = fm.flow(x0, steps=60)                      # the exact marginal velocity, integrated
with sx.doc("math-prob-flowmatch-FlowMatching", 480, 175):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 0.4, 0.7, 1.0]):
        P = sx.Plot(8 + 118 * i, 30, 110, 110, (-3, 3), (-3, 3))
        sp.density(P, fm.marginal(s), levels=6, n=56)              # p_t in closed form
        sp.particles(P, paths[round(s * 60)], r=0.8, color=t.lilac)
        sx.tex(r"$t = %g$" % s, P.x0 + 55, 18, 10, t.soft, anchor="center")

# %% cond_path
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(14, std=0.6, seed=3).x
x1 = sp.Cloud.ring(14, radius=2.2, noise=0.0, seed=4).x
P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
with sx.doc("math-prob-flowmatch-cond_path", 260, 260):
    sx.background(t.bg)
    sx.multi([[(P.X(a[0]), P.Y(a[1])), (P.X(b[0]), P.Y(b[1]))] for a, b in zip(x0, x1)],
             stroke=t.ghost, width=0.8, fill=None)
    xt, v = sp.cond_path(x0, x1, 0.5)                # the point halfway and its velocity x₁ − x₀
    P.quiver(xt[:, 0], xt[:, 1], v[:, 0], v[:, 1], col=t.sky, w=0.9)
    sp.particles(P, x0, r=2.0, color=t.violet)
    sp.particles(P, x1, r=2.0, color=t.lilac)

# %% ot_pairs
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(40, std=0.5, mean=(-2.0, 0.0), seed=1).x
x1 = sp.Cloud.moons(40, noise=0.04, seed=2).affine([[0, -0.7], [0.7, 0]], (1.9, 0.0)).x
pairs = [("independent", (x0, x1)), ("optimal assignment", sp.ot_pairs(x0, x1))]
with sx.doc("math-prob-flowmatch-ot_pairs", 480, 220):
    sx.background(t.bg)
    for i, (name, (a, b)) in enumerate(pairs):
        P = sx.Plot(10 + 240 * i, 25, 220, 180, (-3.2, 3.2), (-2.6, 2.6))
        sx.multi([[(P.X(p[0]), P.Y(p[1])), (P.X(q[0]), P.Y(q[1]))] for p, q in zip(a, b)],
                 stroke=t.soft, width=0.5, fill=None, opacity=60)
        sp.particles(P, a, r=1.5, color=t.sky)
        sp.particles(P, b, r=1.5, color=t.violet)
        sx.text(name, P.x0 + 4, 14, 9, t.soft)

# %% RectifiedFlow
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(150, std=0.6, mean=(-1.8, 0.0), seed=1).x
x1 = sp.Cloud.blobs(150, [[1.8, 1.4], [1.8, -1.4]], std=0.25, seed=2).x
rf = sp.RectifiedFlow(x0, x1, bandwidth=0.3, steps=40)    # round 0: the independent coupling
rf.reflow()                                               # round 1: straighter paths
with sx.doc("math-prob-flowmatch-RectifiedFlow", 480, 220):
    sx.background(t.bg)
    for i, paths in enumerate(rf.history):
        P = sx.Plot(10 + 240 * i, 25, 220, 180, (-3.2, 3.2), (-2.6, 2.6))
        v = sp.FlowPaths(P, paths, show=80, r=1.1)
        v.t._now = 1.0
        v()
        sx.text(f"round {i}: straightness {sp.straightness(paths):.2f}", P.x0 + 4, 14, 9, t.soft)

# %% kernel_velocity
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(200, std=0.5, seed=1).x
x1 = sp.Cloud.ring(200, radius=2.2, seed=2).x
x0, x1 = sp.ot_pairs(x0, x1)
v = sp.kernel_velocity(x0, x1, bandwidth=0.25)            # an estimate of E[x₁ − x₀ | x_t = x]
X, Y = np.meshgrid(np.linspace(-2.6, 2.6, 17), np.linspace(-2.6, 2.6, 17))
V = v(np.c_[X.ravel(), Y.ravel()], 0.5)
with sx.doc("math-prob-flowmatch-kernel_velocity", 260, 270):
    sx.background(t.bg)
    P = sx.Plot(15, 25, 230, 230, (-3, 3), (-3, 3))
    sp.particles(P, 0.5 * (x0 + x1), r=1.0, color=t.ghost)
    P.quiver(X.ravel(), Y.ravel(), V[:, 0], V[:, 1], col=t.sky, w=0.7)
    sx.tex(r"$v(x, t = 0.5)$", P.x0 + 4, 16, 10, t.soft)

# %% straightness
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
fm = sp.FlowMatching(sp.GMM.ring(4, radius=2.0, std=0.15))
x0 = sp.Cloud.gaussian(200, seed=1).x
curved = fm.flow(x0, steps=50)                                             # marginal flow: bent paths
straight = sp.flow_paths_ode(lambda x, s: curved[-1] - x0, x0, steps=50)  # constant velocity: straight
with sx.doc("math-prob-flowmatch-straightness", 480, 220):
    sx.background(t.bg)
    for i, paths in enumerate([curved, straight]):
        P = sx.Plot(10 + 240 * i, 25, 220, 180, (-3.2, 3.2), (-2.6, 2.6))
        v = sp.FlowPaths(P, paths, show=70, r=1.0)
        v.t._now = 1.0
        v()
        sx.tex(r"$S = %.3f$" % sp.straightness(paths), P.x0 + 4, 16, 10, t.soft)

# %% path_energy
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.gaussian(50, std=0.5, mean=(-2.0, 0.0), seed=1).x
x1 = sp.Cloud.ring(50, radius=1.0, center=(1.8, 0.0), seed=2).x
rows = [("independent", x0, x1), ("optimal assignment", *sp.ot_pairs(x0, x1))]
with sx.doc("math-prob-flowmatch-path_energy", 480, 220):
    sx.background(t.bg)
    for i, (name, a, b) in enumerate(rows):
        P = sx.Plot(10 + 240 * i, 30, 220, 180, (-3.2, 3.2), (-2.6, 2.6))
        paths = sp.flow_paths_ode(lambda x, s: b - a, a, steps=20)     # straight paths of the coupling
        sp.FlowPaths(P, paths, show=80, r=0.0)()
        sp.particles(P, a, r=1.4, color=t.sky)
        sp.particles(P, b, r=1.4, color=t.violet)
        sx.text(name, P.x0 + 4, 12, 9, t.soft)
        sx.tex(r"$\int_0^1 \mathbb{E}|\dot x_t|^2\,dt = %.2f$" % sp.path_energy(paths), P.x0 + 4, 26, 9, t.ink)

# %% flow_paths_ode
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x0 = sp.Cloud.blobs(120, [[-1.8, 0.0]], std=0.3, seed=1).x
swirl = lambda x, s: np.c_[-x[:, 1], x[:, 0]] * np.pi          # half a turn over t ∈ [0, 1]
paths = sp.flow_paths_ode(swirl, x0, steps=60)                  # (61, 120, 2), Heun
with sx.doc("math-prob-flowmatch-flow_paths_ode", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    view = sp.FlowPaths(P, paths, show=40, r=1.2)
    view.t._now = 1.0
    view()
    sp.particles(P, x0, r=1.2, color=t.sky)

# %% FlowPaths
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
fm = sp.FlowMatching(sp.GMM.ring(6, radius=2.0, std=0.2))
P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
view = sp.FlowPaths(P, fm.flow(sp.Cloud.gaussian(500, seed=1).x, steps=50), show=60)
sx.background(t.bg)
sx.add(view)                                   # faint paths, particles at view.t coloured sky → violet
sx.play(view.run(1.0), duration=2.5, ease="in_out")
sx.Anim("math-prob-flowmatch-FlowPaths", 260, 260, fps=20).mp4()
