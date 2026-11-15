# Examples for splinx.math.prob.fluxes. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% BeckmannFlow
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
grid = sp.grid_graph(15, 7).pos
G = sp.knn_graph(grid + np.random.default_rng(4).uniform(-0.3, 0.3, grid.shape), k=5)
src = sp.GMM([0.6, 0.4], [[1.5, 1.5], [2.5, 5.0]], [0.5, 0.35]).pdf(G.pos)
dst = sp.GMM([0.55, 0.45], [[12.5, 4.5], [11.5, 1.0]], [0.6, 0.3]).pdf(G.pos)
mu = np.where(src > 0.08 * src.max(), src, 0.0)
nu = np.where(dst > 0.08 * dst.max(), dst, 0.0)
mu, nu = mu / mu.sum(), nu / nu.sum()

W, H = 460, 240
with sx.doc("math-prob-fluxes-BeckmannFlow", W, H):
    sx.background(t.bg)
    for k, method in enumerate(["exact", "entropic"]):
        res = sp.beckmann(G, mu, nu, method=method, eps=None if method == "exact" else 1.5)
        P = sx.Plot(10 + 225 * k, 50, 215, 130, (-0.5, 14.5), (-0.5, 7.0))
        flow = sp.BeckmannFlow(P, res, max_width=4, node_scale=6)  # widths by |J|, chevrons along the flow
        flow()
        sx.text(method, P.x0 + 107, 26, 11, t.ink, anchor="center")
        sx.tex(r"$\sum_e w_e |J_e| = %.2f$" % res.cost, P.x0 + 107, 214, 10, t.soft, "center")

# %% MassPackets
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
grid = sp.grid_graph(12, 6).pos
G = sp.knn_graph(grid + np.random.default_rng(4).uniform(-0.3, 0.3, grid.shape), k=5)
mu = sp.GMM([1.0], [[1.5, 2.5]], [0.6]).pdf(G.pos)
nu = sp.GMM([0.5, 0.5], [[10.0, 4.5], [9.5, 0.5]], [0.4, 0.4]).pdf(G.pos)
mu = np.where(mu > 0.1 * mu.max(), mu, 0); nu = np.where(nu > 0.1 * nu.max(), nu, 0)
res = sp.beckmann(G, mu / mu.sum(), nu / nu.sum())

W, H = 480, 260
P = sx.Plot(20, 20, 440, 220, (-0.5, 11.5), (-0.5, 5.5))
flow = sp.BeckmannFlow(P, res, max_width=5)
packets = sp.MassPackets(P, res, per_route=2, max_routes=30, r=2.8)  # dots travel the routes, size by mass
sx.background(t.bg)
sx.add(flow, packets)
sx.play(packets.run(1.0), duration=3.0, ease="linear")
sx.Anim("math-prob-fluxes-MassPackets", W, H, fps=20).mp4(scale=4 / 3)  # 640 px wide
