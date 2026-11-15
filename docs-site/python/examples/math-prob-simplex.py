# Examples for splinx.math.prob.simplex. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Ternary
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
T = sp.Ternary(180, 172, 230, labels=("$e_1$", "$e_2$", "$e_3$"), grid=4, grid_color="#5A58B0")
p = np.array([0.6, 0.3, 0.1])
entropy = lambda q: -(q * np.log(q)).sum(1)  # noqa: E731

W, H = 360, 260
with sx.doc("math-prob-simplex-Ternary", W, H):
    sx.background(t.bg)
    T.bands(entropy, levels=8, n=40)  # a function of p drawn as iso-bands
    T()  # outline, grid and labels
    T.curve(np.array([[1, 0, 0], p, [0, 0, 1]]), color=t.lilac, width=1.2, dash=[3, 2])
    T.points(p[None], r=3.5, color=t.ink)
    sx.tex(r"entropy $-\sum_k p_k \log p_k$ on $\Delta^2$", 16, 22, 10, t.ink)

# %% Dirichlet
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
alphas = [(6, 6, 6), (1, 1, 1), (0.6, 0.6, 0.6), (4, 1.2, 0.6)]

W, H = 480, 160
with sx.doc("math-prob-simplex-Dirichlet", W, H):
    sx.background(t.bg)
    for k, a in enumerate(alphas):
        T = sp.Ternary(60 + 120 * k, 82, 104, grid=0)
        d = sp.Dirichlet(a)
        T.bands(d.pdf, levels=8, n=40)
        T()
        T.points(d.sample(60, seed=k), r=0.9, color=t.ink, opacity=70)
        sx.tex(r"$\alpha = (%g, %g, %g)$" % a, 60 + 120 * k, 140, 9, t.soft, "center")

# %% ProductSimplex
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
W, H = 480, 200
with sx.doc("math-prob-simplex-ProductSimplex", W, H):
    sx.background(t.bg)
    for k, (sizes, name) in enumerate([((2, 2), r"$\Delta^1 \times \Delta^1$"), ((3, 2), r"$\Delta^2 \times \Delta^1$"),
                                       ((3, 3), r"$\Delta^2 \times \Delta^2$")]):
        X = sp.ProductSimplex(sizes, 80 + 160 * k, 95, 52)
        X()  # the 1-skeleton: vertices (i, j), edges where one index changes
        if sizes == (3, 2):
            x = np.c_[sp.Dirichlet([3, 3, 3]).sample(200, seed=1), sp.Dirichlet([1.5, 1.5]).sample(200, seed=2)]
            sp.particles(None, X.pt(x)[0], r=0.9, color=t.sky, opacity=80, clip=False)
        sx.tex(name, 80 + 160 * k, 186, 10, t.ink, "center")

# %% Tetrahedron
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
samples = sp.Dirichlet([2.0, 2.0, 2.0, 2.0]).sample(500, seed=1)


def lit(tet):  # drawn between the back and front faces
    Q, _ = tet.pt(samples)
    near = np.abs(samples[:, 3] - 0.3) < 0.03
    sp.particles(None, Q[~near], r=0.9, color=t.soft, opacity=50, clip=False)
    sp.particles(None, Q[near], r=1.6, color=t.sky, clip=False)


W, H = 320, 270
with sx.doc("math-prob-simplex-Tetrahedron", W, H):
    sx.background(t.bg)
    tet = sp.Tetrahedron(160, 150, 220, az=-20, el=14, labels=("$e_1$", "$e_2$", "$e_3$", "$e_4$"), slice=0.3,
                         points=lit)
    tet()
    sx.tex(r"slice $p_4 = 0.3$ of $\Delta^3$", 16, 22, 10, t.lilac)

# %% View3
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp
from splinx.math.theme import density_colors

t = sm.math_theme()
V = sp.View3(180, 130, 70, az=-35, el=25)
c = np.array([[i, j, k] for i in (-1, 1) for j in (-1, 1) for k in (-1, 1)], float)
edges = [(a, b) for a in range(8) for b in range(a + 1, 8) if np.abs(c[a] - c[b]).sum() == 2]
pts = np.random.default_rng(0).normal(size=(300, 3))
pts /= np.linalg.norm(pts, axis=1, keepdims=True)

W, H = 360, 260
with sx.doc("math-prob-simplex-View3", W, H):
    sx.background(t.bg)
    Q, depth = V.proj(c)
    sx.multi([Q[[a, b]] for a, b in edges], stroke=t.soft, width=1, fill=None)
    S, d = V.proj(pts)
    o = np.argsort(-d)  # far points first
    cols = density_colors(1 - (d[o] - d.min()) / np.ptp(d))
    for (x, y), col in zip(S[o], cols):
        sx.circle(float(x), float(y), 2.2, fill=col)
    sx.text("a cube and points on the sphere, nearer is brighter", 16, 248, 10, t.ink)

# %% barycentric
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
V = np.array([[50.0, 210.0], [310.0, 210.0], [150.0, 40.0]])
x = np.array([170.0, 150.0])
lam = sp.barycentric(x, V)  # area fractions of the opposite sub-triangles

W, H = 360, 250
with sx.doc("math-prob-simplex-barycentric", W, H):
    sx.background(t.bg)
    for k, col in enumerate([t.sky, t.violet, t.lilac]):
        a, b = V[(k + 1) % 3], V[(k + 2) % 3]
        sx.poly(np.array([x, a, b]), closed=True, fill=col, opacity=35, stroke=col, width=0.8)
        m = (x + a + b) / 3 + (16 if k == 2 else 0, 0)  # λ₃ nudged clear of the λ₂ face's corner
        sx.tex(r"$\lambda_%d = %.2f$" % (k + 1, lam[k]), float(m[0]), float(m[1]) + 4, 9, t.ink, "center")
        sx.tex(r"$v_%d$" % (k + 1), float(V[k, 0]) + (-12 if k == 0 else 12 if k == 1 else 0),
               float(V[k, 1]) + (-8 if k == 2 else 14), 10, col, "center")
    sx.dots(x[None], 3, t.ink)
    sx.tex(r"$x = \sum_k \lambda_k v_k$", 230, 60, 11, t.ink)

# %% fisher_rao
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
T = sp.Ternary(180, 172, 230, labels=("$e_1$", "$e_2$", "$e_3$"), grid=0)
p = np.array([0.5, 0.3, 0.2])

W, H = 360, 260
with sx.doc("math-prob-simplex-fisher_rao", W, H):
    sx.background(t.bg)
    T.bands(lambda q: np.exp(-3 * sp.fisher_rao(p, q)), levels=10, n=48, vmax=1.0)  # brightest near p
    T(); T.points(p[None], r=3.5, color=t.ink)
    sx.tex(r"$d_{\mathrm{FR}}(p, q) = 2 \arccos \sum_k \sqrt{p_k q_k}$, bands of equal distance", 16, 22, 10, t.ink)

# %% fisher_rao_geodesic
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
T = sp.Ternary(180, 172, 230, labels=("$e_1$", "$e_2$", "$e_3$"), grid=4)
u = np.linspace(0, 1, 48)
pairs = [([0.7, 0.28, 0.02], [0.02, 0.28, 0.7]), ([0.9, 0.05, 0.05], [0.05, 0.9, 0.05]), ([0.2, 0.05, 0.75], [0.45, 0.45, 0.1])]

W, H = 360, 260
with sx.doc("math-prob-simplex-fisher_rao_geodesic", W, H):
    sx.background(t.bg)
    T()
    for p, q in pairs:
        p, q = np.array(p), np.array(q)
        T.curve(p + (q - p) * u[:, None], color=t.soft, width=1.2, dash=[4, 3])
        T.curve(sp.fisher_rao_geodesic(p, q, u), color=t.sky, width=2)
        T.points(np.array([p, q]), r=3, color=t.ink)
    sx.text("mixture path (dashed) and Fisher–Rao geodesic", 16, 22, 10, t.ink)

# %% hellinger
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
d = sp.Dirichlet([0.8, 0.8, 0.8])
p, q = d.sample(150, seed=1), d.sample(150, seed=2)
h, fr = sp.hellinger(p, q), sp.fisher_rao(p, q)  # one value per pair
x = np.linspace(0, np.pi, 100)

W, H = 400, 240
with sx.doc("math-prob-simplex-hellinger", W, H):
    sx.background(t.bg)
    P = sx.Plot(50, 30, 320, 170, (0, np.pi), (0, 1.05))
    sx.multi([[(P.x0, P.Y(0)), (P.x0 + P.w, P.Y(0))], [(P.x0, P.y0), (P.x0, P.y0 + P.h)]], stroke=t.major, width=0.7)
    sx.poly(np.c_[P.X(x), P.Y(np.sqrt(1 - np.cos(x / 2)))], stroke=t.violet, width=1.4, fill=None)
    sx.dots(np.c_[P.X(fr), P.Y(h)], 2.2, t.sky)
    sx.tex(r"$H = \sqrt{1 - \cos(d_{\mathrm{FR}} / 2)}$: chord versus arc", 60, 40, 10, t.ink)
    sx.tex(r"$d_{\mathrm{FR}}(p, q)$", 330, 222, 9, t.soft, "center")
    sx.tex(r"$H(p, q)$", 14, 34, 9, t.soft)

# %% simplex_lattice
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
T = sp.Ternary(180, 171, 250, labels=("$e_1$", "$e_2$", "$e_3$"), grid=5)
L = sp.simplex_lattice(5)  # every (i, j, k)/5 with i + j + k = 5

W, H = 360, 276
with sx.doc("math-prob-simplex-simplex_lattice", W, H):
    sx.background(t.bg)
    T()
    T.points(L, r=3, color=t.sky)
    for p in L[[3, 7, 12, 16]]:
        x, y = T.pt(p)
        sx.text("(%d, %d, %d)" % tuple(np.round(p * 5)), float(x) + 6, float(y) - 5, 8, t.soft, bg=t.bg)
    sx.text(f"{len(L)} lattice points of the 5-grid", 16, 22, 10, t.ink)

# %% simplex_mesh
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
V, F = sp.simplex_mesh(6)  # 28 vertices, 36 triangles
T = sp.Ternary(180, 171, 250, grid=0)
xy = T.pt(V)

W, H = 360, 276
with sx.doc("math-prob-simplex-simplex_mesh", W, H):
    sx.background(t.bg)
    for k, f in enumerate(F):
        ys = np.sort(xy[f, 1])
        up = abs(ys[2] - ys[1]) < 1e-6  # pointing up: two corners on the bottom edge
        sx.poly(xy[f], closed=True, fill=t.deep if up else t.panel, stroke=t.soft, width=0.6)
    sx.dots(xy, 2, t.ink)
    sx.text(f"{len(V)} vertices, {len(F)} triangles", 16, 22, 10, t.ink)

# %% sqrt_lift
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
V = sp.View3(180, 150, 120, az=35, el=28, camera=True)
p, q = np.array([0.94, 0.03, 0.03]), np.array([0.03, 0.03, 0.94])
u = np.linspace(0, 1, 48)
a = np.linspace(0, np.pi / 2, 40)
arcs = [np.c_[np.cos(a), np.sin(a), 0 * a], np.c_[0 * a, np.cos(a), np.sin(a)], np.c_[np.sin(a), 0 * a, np.cos(a)]]
grid = [sp.sqrt_lift(np.c_[c * (1 - u), (1 - c) * (1 - u), u]) for c in np.linspace(0.1, 0.9, 5)]

W, H = 360, 260
with sx.doc("math-prob-simplex-sqrt_lift", W, H):
    sx.background(t.bg)
    sx.multi([V.proj(c)[0] for c in arcs], stroke=t.soft, width=1, fill=None)
    sx.multi([V.proj(g)[0] for g in grid], stroke=t.major, width=0.6, fill=None)
    sx.poly(V.proj(sp.sqrt_lift(sp.fisher_rao_geodesic(p, q, u)))[0], stroke=t.sky, width=2, fill=None)
    sx.poly(V.proj(sp.sqrt_lift(np.array([p, q])))[0], stroke=t.soft, width=1.2, fill=None, dash=[3, 2.5])
    sx.dots(V.proj(sp.sqrt_lift(np.array([p, q])))[0], 3, t.ink)
    sx.tex(r"$p \mapsto \sqrt{p}$: the simplex on the unit sphere", 16, 22, 10, t.ink)
    sx.tex(r"geodesic: great-circle arc; dashed: Hellinger chord", 16, 248, 9, t.soft)
