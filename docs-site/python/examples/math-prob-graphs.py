# Examples for splinx.math.prob.graphs. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% TransportGraph
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
pos = [(0, 0), (2, 0), (4, 0), (0, 2), (2, 2.6), (4, 2), (1, 4), (3, 4)]
edges = [(0, 1), (1, 2), (0, 3), (1, 4), (2, 5), (3, 4), (4, 5), (3, 6), (4, 6), (4, 7), (5, 7), (6, 7)]
G = sp.TransportGraph(pos, edges)  # lengths: the drawn Euclidean lengths
route = G.path(0, 7)
d = G.distances()[0, 7]

W, H = 360, 260
with sx.doc("math-prob-graphs-TransportGraph", W, H):
    sx.background(t.bg)
    P = sx.Plot(40, 30, 280, 200, (-0.5, 4.5), (-0.5, 4.5))
    Z = np.c_[P.X(G.pos[:, 0]), P.Y(G.pos[:, 1])]
    sx.multi([Z[[a, b]] for a, b in G.edges], stroke=t.major, width=1.2, fill=None)
    sx.poly(Z[route], stroke=t.sky, width=3, fill=None)
    sx.dots(Z, 4, t.ink)
    for v, z in enumerate(Z):  # each number on the side facing away from its edges
        nb = [b if a == v else a for a, b in G.edges if v in (a, b)]
        out = sum((z - Z[w]) / np.linalg.norm(z - Z[w]) for w in nb)
        x, y = z + 12 * out / np.linalg.norm(out)
        sx.text(str(v), float(x), float(y), 9, t.soft, anchor="center", valign="middle")
    sx.tex(r"shortest path $0 \to 7$: length $%.2f$" % d, 40, 250, 10, t.sky)

# %% grid_graph
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
G = sp.grid_graph(9, 5)
mu, nu = np.zeros(G.V), np.zeros(G.V)
mu[0], nu[G.V - 1] = 1.0, 1.0  # one unit from the bottom-left corner to the top-right one
res = sp.beckmann(G, mu, nu)

W, H = 400, 240
with sx.doc("math-prob-graphs-grid_graph", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 340, 180, (-0.5, 8.5), (-0.5, 4.5))
    sp.BeckmannFlow(P, res, max_width=4)()
    sx.dots(np.c_[P.X(G.pos[:, 0]), P.Y(G.pos[:, 1])], 1.6, t.soft)
    sx.tex(r"$9 \times 5$ grid, $W_1 = %g$ (Manhattan distance)" % res.W1, 30, 228, 10, t.ink)

# %% complete_graph
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
G = sp.complete_graph(5)  # the 1-skeleton of the simplex: every edge has length 1
mu = np.array([1.0, 0, 0, 0, 0])
nu = np.full(5, 0.2)
res = sp.beckmann(G, mu, nu)

W, H = 300, 260
with sx.doc("math-prob-graphs-complete_graph", W, H):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 220, 210, (-1.25, 1.25), (-1.2, 1.25))
    sp.BeckmannFlow(P, res, max_width=5)()
    sx.tex(r"$K_5$: mass $1$ at $e_1$ spread evenly, $W_1 = %.1f$" % res.W1, 150, 250, 10, t.ink, "center")

# %% path_graph
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
G = sp.path_graph(12)
x = np.arange(12)
mu = np.exp(-0.5 * ((x - 2.5) / 1.2) ** 2); mu /= mu.sum()
nu = np.exp(-0.5 * ((x - 8.0) / 1.6) ** 2); nu /= nu.sum()
res = sp.beckmann(G, mu, nu)  # on a line the flux is the difference of the cumulative masses

W, H = 420, 220
with sx.doc("math-prob-graphs-path_graph", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 360, 150, (-0.5, 11.5), (-0.2, 1.0))
    for k in range(12):
        sx.rect(float(P.X(k - 0.3)), float(P.Y(3 * mu[k])), float(P.X(0) - P.X(-0.28)), float(P.Y(0) - P.Y(3 * mu[k])), fill=t.sky, opacity=70)
        sx.rect(float(P.X(k + 0.02)), float(P.Y(3 * nu[k])), float(P.X(0) - P.X(-0.28)), float(P.Y(0) - P.Y(3 * nu[k])), fill=t.violet, opacity=70)
    Pf = sx.Plot(30, 180, 360, 20, (-0.5, 11.5), (-1, 1))
    sp.BeckmannFlow(Pf, res, max_width=7, nodes=False)()
    sx.tex(r"$\sum_e |J_e| = W_1 = %.3f$, from quantiles: $%.3f$" % (res.cost, sp.wp_1d(x, x, 1, mu, nu)),
           30, 22, 10, t.ink)

# %% knn_graph
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
pts = np.random.default_rng(3).uniform([0, 0], [6, 3], (60, 2))
G = sp.knn_graph(pts, k=4)

W, H = 420, 230
with sx.doc("math-prob-graphs-knn_graph", W, H):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 380, 190, (-0.1, 6.1), (-0.1, 3.1))
    Z = np.c_[P.X(G.pos[:, 0]), P.Y(G.pos[:, 1])]
    sx.multi([Z[[a, b]] for a, b in G.edges], stroke=t.soft, width=0.8, fill=None)
    sx.dots(Z, 2.6, t.sky)
    sx.text(f"60 nodes, each joined to its 4 nearest: {G.E} edges", 20, 224, 10, t.ink)

# %% beckmann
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
res = sp.beckmann(G, mu, nu)

W, H = 460, 260
with sx.doc("math-prob-graphs-beckmann", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 55, 400, 195, (-0.5, 14.5), (-0.5, 7.0))
    flow = sp.BeckmannFlow(P, res, max_width=6)
    flow()
    flow.readout(30, 22)()

# %% BeckmannResult
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp
from splinx.math.theme import density_colors

t = sm.math_theme()
G = sp.grid_graph(10, 6)
mu, nu = np.zeros(G.V), np.zeros(G.V)
mu[[11, 21, 22]] = [0.4, 0.3, 0.3]
nu[[47, 38, 58]] = [0.5, 0.25, 0.25]
res = sp.beckmann(G, mu, nu)  # a BeckmannResult
phi = res.phi  # the 1-Lipschitz potential certifying the optimum

W, H = 420, 270
with sx.doc("math-prob-graphs-BeckmannResult", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 360, 200, (-0.5, 9.5), (-0.5, 5.5))
    sp.BeckmannFlow(P, res, max_width=5, nodes=False)()
    q = (phi - phi.min()) / np.ptp(phi)
    for v in range(G.V):
        sx.circle(float(P.X(G.pos[v, 0])), float(P.Y(G.pos[v, 1])), 4, fill=density_colors(0.2 + 0.8 * q[v]),
                  stroke=t.ink if mu[v] or nu[v] else None, width=1)
    sx.tex(r"node colour: $\varphi$;  cost $= %.2f$, $W_1 = %.2f$, $\sum \varphi(\mu - \nu) = %.2f$"
           % (res.cost, res.W1, phi @ (mu - nu)), 30, 22, 10, t.ink)
    sx.text(f"{len(res.routes)} routes, conservation error {res.conservation_error():.0e}", 30, 256, 9, t.soft)

# %% divergence
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
G = sp.grid_graph(4, 3)
idx = G.edge_index()
J = np.zeros(G.E)
for a, b in [(0, 1), (1, 5), (5, 4), (4, 0)]:  # a loop: divergence-free
    k, s = idx[(a, b)]; J[k] += s
for a, b in [(6, 7), (7, 11)]:  # a path: a source at 6, a sink at 11
    k, s = idx[(a, b)]; J[k] += 2 * s
div = sp.divergence(G, J)

W, H = 400, 270
with sx.doc("math-prob-graphs-divergence", W, H):
    sx.background(t.bg)
    P = sx.Plot(40, 40, 320, 200, (-0.4, 3.4), (-0.4, 2.4))
    Z = np.c_[P.X(G.pos[:, 0]), P.Y(G.pos[:, 1])]
    sx.multi([Z[[a, b]] for a, b in G.edges], stroke=t.ghost, width=1, fill=None)
    for k in np.flatnonzero(J):
        a, b = G.edges[k] if J[k] > 0 else G.edges[k][::-1]
        u = (Z[b] - Z[a]) / np.linalg.norm(Z[b] - Z[a])
        sx.arrow(tuple(Z[a] + 14 * u), tuple(Z[b] - 14 * u), col=t.lilac, w=0.8 + 0.8 * abs(J[k]), head=6)
    for v, (x, y) in enumerate(Z):
        col = t.sky if div[v] > 0 else t.violet if div[v] < 0 else t.panel
        sx.circle(float(x), float(y), 11, fill=col, stroke=t.soft, width=0.8)
        sx.text("%+g" % div[v] if div[v] else "0", float(x), float(y) + 3.5, 9, t.ink, anchor="center", bg=col)
    sx.text("divergence (out − in) at every node", 40, 24, 10, t.ink)
