# Examples for splinx.math.gp. Each cell starts with "# %% <name>" and runs on its own; the meshes are generated
# in code from a parametrisation.

# %% Sparse
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()
n = 60
i = np.arange(n)
# the 1D Laplacian (2 on the diagonal, −1 beside it) as a coordinate-form sparse matrix; duplicates are summed
A = gp.Sparse(n, np.r_[i, i[1:], i[:-1]], np.r_[i, i[:-1], i[1:]], np.r_[np.full(n, 2.0), -np.ones(n - 1), -np.ones(n - 1)])
x = np.linspace(0, 1, n + 2)[1:-1]
b = np.where(np.abs(x - 0.3) < 0.08, 1.0, 0.0) - np.where(np.abs(x - 0.7) < 0.05, 1.6, 0.0)
u = gp.solve(A, b / (n + 1) ** 2)          # −u″ = b with u = 0 at both ends
with sx.doc("gp-sparse", 420, 210):
    sx.background(t.bg)
    D = A.dense()
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = np.where(D[..., None] > 0, [30, 170, 243], np.where(D[..., None] < 0, [107, 103, 238], [17, 15, 58]))
    img[..., 3] = 255
    sx.image(img, 15, 20, 150, 150, name="spy")
    sx.text(f"{len(A.vals)} of {n * n} entries stored", 90, 190, 9, t.soft, anchor="center")
    P = sx.Plot(200, 25, 200, 140, (0, 1), (u.min() * 1.15, u.max() * 1.3))
    P.line(x, b / np.abs(b).max() * np.abs(u).max(), col=t.soft, w=0.8, decimate=False)
    P.line(x, u, col=t.pos, w=1.8, decimate=False)
    sx.tex(r"$A\,u = b$ solved with gp.solve", 300, 190, 10, t.ink, "center")

# %% laplacian
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob()
L, M = gp.laplacian(V, F), gp.mass(V, F)
Hn = (L @ V) / (2 * M[:, None])                  # the mean curvature normal: ½ M⁻¹ L x
H = np.sign((Hn * sm.vertex_normals(V, F)).sum(1)) * np.linalg.norm(Hn, axis=1)
with sx.doc("gp-laplacian", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, values=H - np.median(H))
    sx.tex(r"$H\,\mathbf{n} = \tfrac12 M^{-1} L\,\mathbf{x}$, from the cotan Laplacian", 150, 248, 10, t.ink, "center")

# %% mass
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(48, 20, 1.0, 0.4)
M = gp.mass(V, F)
with sx.doc("gp-mass", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 190, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, colors=sx.cmap(M, M.min(), M.max(), [(0, "#C9C6FF"), (1, "#1EAAF3")]))
    sx.tex(rf"vertex areas: smaller inside; $\sum M = {M.sum():.3f}$ vs $4\pi^2 Rr = {4 * np.pi ** 2 * 0.4:.3f}$",
           160, 215, 10, t.ink, "center")

# %% gradient
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(48, 20)
u = V[:, 0] + 0.6 * V[:, 2]                         # a function on the vertices
g = gp.gradient(V, F, u)                            # one tangent vector per face
C = V[F].mean(1)
pick = np.arange(0, len(F), 7)
with sx.doc("gp-gradient", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-70, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, values=u)
    S.lines([(np.r_[c[0], c[0] + 0.12 * d[0]], np.r_[c[1], c[1] + 0.12 * d[1]], np.r_[c[2], c[2] + 0.12 * d[2]])
             for c, d in zip(C[pick], g[pick])], t.ink, w=0.8)
    sx.tex(r"$\nabla u$ per triangle for $u = x + 0.6z$", 160, 218, 10, t.ink, "center")

# %% divergence
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob()
# a field flowing from the north pole to the south pole: the surface gradient of the height, reversed
X = -gp.gradient(V, F, V[:, 2])
div = gp.divergence(V, F, X) / gp.mass(V, F)        # integrated divergence over the vertex area
with sx.doc("gp-divergence", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, values=div)
    C, pick = V[F].mean(1), np.arange(0, len(F), 9)
    S.lines([(np.r_[c[0], c[0] + 0.15 * d[0]], np.r_[c[1], c[1] + 0.15 * d[1]], np.r_[c[2], c[2] + 0.15 * d[2]])
             for c, d in zip(C[pick], X[pick])], t.ink, w=0.6)
    sx.text("the field spreads out (sky) in the north, gathers (violet) in the south", 150, 250, 8.5, t.soft,
            anchor="center")

# %% solve
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(64, 24)
L, M = gp.laplacian(V, F), gp.mass(V, F)
f = np.zeros(len(V))
f[np.argmax(V[:, 0])], f[np.argmin(V[:, 0])] = 1.0, -1.0       # a source and a sink
A = L + gp.Sparse.diagonal(M) * 1e-6                            # L is singular (constants); a tiny shift fixes that
u = gp.solve(A, f)
with sx.doc("gp-solve", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, values=u - u.mean())
    sx.tex(r"the potential of a source and a sink: $L\,u = f$", 160, 218, 10, t.ink, "center")

# %% eigenmodes
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(48, 20)
lam, phi = gp.eigenmodes(V, F, 8)                # L φ = λ M φ, λ ascending
with sx.doc("gp-eigenmodes", 440, 170):
    sx.background(t.bg)
    for k, m in enumerate((1, 3, 5, 7)):
        S = sx.Scene3D(110, 130, az=-60, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35),
                       ox=110 * k, oy=5)
        sm.draw_mesh(S, V, F, values=phi[:, m], name=f"mode{m}")
        sx.tex(rf"$\lambda_{m} = {lam[m]:.2f}$", 55 + 110 * k, 155, 10, t.ink, "center")

# %% geodesic_distance
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(80, 32)
src = int(np.argmax(V[:, 0] + V[:, 2]))
d = gp.geodesic_distance(V, F, source=src)
band = 0.55 + 0.45 * np.cos(2 * np.pi * d / 0.25)               # stripes every 0.25
col = sx.cmap(d, 0, d.max(), [(0, "#C9C6FF"), (0.5, "#1EAAF3"), (1, "#1B3F8F")]) * band[:, None]
with sx.doc("gp-geodesic-distance", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-30, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, colors=col)
    S.dots([V[src, 0]], [V[src, 1]], [V[src, 2]], r=3, col="#FFB86B")
    sx.text(f"distance along the surface from one point (farthest {d.max():.2f})", 160, 218, 9, t.soft,
            anchor="center")

# %% HeatMethod
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob()
hm = gp.HeatMethod(V, F)                # factor once ...
src = int(np.argmax(V[:, 0]))
u = hm.heat(src)                        # step 1: heat after a short time
d = hm.distance(src)                    # steps 2 and 3: directions, then one Poisson solve
with sx.doc("gp-heat-method-class", 420, 230):
    sx.background(t.bg)
    for k, (vals, lab) in enumerate(((np.log(np.maximum(u / u.max(), 1e-9)), "log of the heat u"),
                                     (-d, "the distance it gives"))):
        S = sx.Scene3D(210, 200, az=-20, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1), ox=210 * k)
        c = sx.cmap(vals, np.percentile(vals, 2), vals.max(), [(0, "#1B3F8F"), (0.6, "#1EAAF3"), (1, "#ECE9FF")])
        if k:
            c = c * (0.6 + 0.4 * np.cos(2 * np.pi * d / 0.2))[:, None]
        sm.draw_mesh(S, V, F, colors=c, name=f"h{k}")
        sx.text(lab, 105 + 210 * k, 218, 9, t.soft, anchor="center")

# %% heat_method
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(80, 32)
hm = gp.heat_method(V, F)               # factor once, query many sources
sources = [int(np.argmax(V[:, 0])), int(np.argmax(-V[:, 0] + V[:, 2])), int(np.argmax(V[:, 1]))]
d = hm.distance(sources)                # distance to the nearest of them
with sx.doc("gp-heat-method", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    c = sx.cmap(d, 0, d.max(), [(0, "#ECE9FF"), (0.5, "#1EAAF3"), (1, "#1B3F8F")])
    sm.draw_mesh(S, V, F, colors=c * (0.6 + 0.4 * np.cos(2 * np.pi * d / 0.2))[:, None])
    S.dots(V[sources, 0], V[sources, 1], V[sources, 2], r=3, col="#FFB86B")
    sx.text("distance to the nearest of three sources", 160, 218, 9, t.soft, anchor="center")

# %% edge_length
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


with sx.doc("gp-edge-length", 420, 190):
    sx.background(t.bg)
    for k, (nu, nv) in enumerate(((24, 10), (48, 20), (96, 40))):
        V, F = torus(nu, nv)
        S = sx.Scene3D(140, 140, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35),
                       ox=140 * k)
        sm.draw_mesh(S, V, F, name=f"t{k}")
        E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
        S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
        sx.tex(rf"$h = {gp.edge_length(V, F):.3f}$", 70 + 140 * k, 150, 10, t.ink, "center")
    sx.text("the mean edge length sets the heat method's time step t = h²", 210, 178, 9, t.soft, anchor="center")

# %% geodesic_path
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(96, 36)
src = int(np.argmax(V[:, 0] + 2 * V[:, 2]))
d = gp.geodesic_distance(V, F, src)
starts = [int(np.argmax(-V[:, 0] + V[:, 1])), int(np.argmax(-V[:, 0] - V[:, 1])), int(np.argmax(V[:, 1] - V[:, 2]))]
paths = [gp.geodesic_path(V, F, d, s) for s in starts]
with sx.doc("gp-geodesic-path", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=50, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    c = sx.cmap(d, 0, d.max(), [(0, "#ECE9FF"), (0.5, "#9C9AE8"), (1, "#1B3F8F")])
    sm.draw_mesh(S, V, F, colors=c)
    S.lines([(p[:, 0], p[:, 1], p[:, 2]) for p in paths], "#FFB86B", w=1.8)
    S.dots([V[src, 0]], [V[src, 1]], [V[src, 2]], r=3.5, col=t.ink)
    sx.text("shortest paths down the distance to its source", 160, 218, 9, t.soft, anchor="center")

# %% neighbours
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(24, 12)
nb = gp.neighbours(F, len(V))
v0 = int(np.argmax(0.94 * V[:, 0] - 0.34 * V[:, 1] + 1.5 * V[:, 2]))   # facing the camera
ring2 = sorted({w for u in nb[v0] for w in nb[u]} - set(nb[v0]) - {v0})
with sx.doc("gp-neighbours", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-20, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F)
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.3)
    for ids, col, r in ((ring2, t.violet, 2.2), (nb[v0], t.sky, 3.0), ([v0], "#FFB86B", 3.5)):
        S.dots(V[ids, 0], V[ids, 1], V[ids, 2], r=r, col=col)
    sx.text(f"a vertex, its {len(nb[v0])} neighbours (sky) and their neighbours (violet)", 160, 218, 9, t.soft,
            anchor="center")

# %% mean_curvature_flow
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
V = V * (1 + 0.35 * np.exp(-((V - (0.9, 0, 0.3)) ** 2).sum(1) / 0.1))[:, None]     # with a nose
snaps = gp.mean_curvature_flow(V, F, steps=24, keep=4)
with sx.doc("gp-mean-curvature-flow", 440, 170):
    sx.background(t.bg)
    for k, X in enumerate(snaps):
        S = sx.Scene3D(110, 150, az=-50, el=15, box=((-1.5, 1.5),) * 3, aspect=(1, 1, 1), ox=110 * k, zoom=1.5)
        sm.draw_mesh(S, X, F, values=V[:, 2], name=f"s{k}")
    sx.text("conformalized mean curvature flow: the shape relaxes to a round sphere", 220, 160, 9, t.soft,
            anchor="center")

# %% sphere_coordinates
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
round_ = gp.mean_curvature_flow(V, F, steps=16)[-1]
lonlat = gp.sphere_coordinates(round_)                         # (longitude, latitude) of each vertex
with sx.doc("gp-sphere-coordinates", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(40, 15, 300, 160, (-np.pi, np.pi), (-np.pi / 2, np.pi / 2))
    P.frame(xt=[(-np.pi, r"$-\pi$"), (0, "0"), (np.pi, r"$\pi$")], yt=[(-np.pi / 2, r"$-\frac{\pi}{2}$"), (0, "0"),
            (np.pi / 2, r"$\frac{\pi}{2}$")], col=t.soft)
    c = sx.cmap(V[:, 2], V[:, 2].min(), V[:, 2].max(), [(0, "#6B67EE"), (1, "#1EAAF3")])
    for (x, y), cc in zip(lonlat, c):
        sx.dot(float(P.X(x)), float(P.Y(y)), 1.4, "#%02X%02X%02X" % tuple(cc))
    sx.text("every vertex at its longitude and latitude on the rounded mesh", 190, 210, 9, t.soft, anchor="center")

# %% checkerboard
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(64, 32)
round_ = gp.mean_curvature_flow(V, F, steps=16)[-1]
col = gp.checkerboard(gp.sphere_coordinates(round_), cells=(12, 6))
with sx.doc("gp-checkerboard", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=col)
    sx.text("a checkerboard on longitude and latitude, painted back", 150, 250, 9, t.soft, anchor="center")

# %% fill_holes
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
C = V[F].mean(1)
C /= np.linalg.norm(C, axis=1, keepdims=True)
Fo = F[(C[:, 2] < np.cos(0.45)) & (C[:, 0] < np.cos(0.35))]     # two holes cut into it: at the top and the side
V2, F2, n = gp.fill_holes(V, Fo)
with sx.doc("gp-fill-holes", 420, 210):
    sx.background(t.bg)
    for k, (VV, FF) in enumerate(((V, Fo), (V2, F2))):
        S = sx.Scene3D(210, 180, az=-15, el=30, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1), ox=210 * k)
        col = np.tile([150.0, 146, 230], (len(VV), 1))
        if k:
            col[n:] = [255, 184, 107]
        sm.draw_mesh(S, VV, FF, colors=col, name=f"m{k}")
    sx.text("open mesh, χ = %d" % sm.euler_characteristic(V, Fo), 105, 200, 9, t.soft, anchor="center")
    sx.text("holes fanned to a new centre vertex, χ = %d" % sm.euler_characteristic(V2, F2), 315, 200, 9, t.soft,
            anchor="center")

# %% fit_sphere
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()
rng = np.random.default_rng(1)
d = rng.normal(size=(400, 3)) + (0, 0, 2.2)                    # directions crowding round the north pole
d /= np.linalg.norm(d, axis=1, keepdims=True)
X = (0.3, -0.2, 0.1) + 0.9 * d + 0.01 * rng.normal(size=d.shape)
c, r = gp.fit_sphere(X)
with sx.doc("gp-fit-sphere", 320, 250):
    sx.background(t.bg)
    S = sx.Scene3D(320, 220, az=-60, el=15, box=((-1.2, 1.2),) * 3, aspect=(1, 1, 1))
    S.sphere(tuple(c), r, color=t.deep, n=40)
    S.place("fit")
    S.dots(X[:, 0], X[:, 1], X[:, 2], r=1.2, col=t.sky)
    m = X.mean(0)
    S.dots([c[0]], [c[1]], [c[2]], r=3, col="#FFB86B", hidden=False)
    S.dots([m[0]], [m[1]], [m[2]], r=3.5, col="#C084FC", hidden=False)
    sx.text(f"fitted sphere: centre (orange), r = {r:.3f}", 160, 230, 9, t.soft, anchor="center")
    sx.text("the points' mean (violet) leans to where they crowd", 160, 243, 9, t.soft, anchor="center")

# %% stereographic
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(40, 20)
uv = gp.stereographic(gp.mean_curvature_flow(V, F, steps=16)[-1], pole=(0, 0, 1))
with sx.doc("gp-stereographic", 300, 260):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 260, 230, (-3, 3), (-2.65, 2.65))
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    segs = [P.P(uv[e, 0], uv[e, 1]) for e in E if np.abs(uv[e]).max() < 2.4]
    sx.multi(segs, stroke=t.sky, width=0.4, fill=None)
    sx.text("the rounded mesh projected from its north pole: angles kept", 150, 252, 9, t.soft, anchor="center")

# %% conformal_flatten
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
uv = gp.conformal_flatten(V, F, steps=24)               # the whole closed surface on the plane
col = sx.cmap(V[:, 2], V[:, 2].min(), V[:, 2].max(), [(0, "#1B3F8F"), (0.5, "#6B67EE"), (1, "#1EAAF3")])
err = np.degrees(np.median(gp.angle_distortion(V, F, uv)))
with sx.doc("gp-conformal-flatten", 420, 230):
    sx.background(t.bg)
    S = sx.Scene3D(180, 200, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=col)
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
    P = sx.Plot(200, 10, 200, 190, (-2.0, 2.0), (-1.9, 1.9))
    for tri in F:
        if np.abs(uv[tri]).max() < 1.9:
            c = col[tri].mean(0).astype(int)
            sx.poly(P.P(uv[tri, 0], uv[tri, 1]), True, fill="#%02X%02X%02X" % tuple(c), stroke=t.bg, width=0.25)
    sx.text(f"coloured by height; triangles keep their shape (median angle change {err:.1f}°)", 210, 222, 9,
            t.soft, anchor="center")

# %% angle_distortion
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
conf = gp.angle_distortion(V, F, gp.conformal_flatten(V, F, steps=16))
naive = gp.angle_distortion(V, F, gp.sphere_coordinates(V))     # longitude / latitude as a map
with sx.doc("gp-angle-distortion", 380, 220):
    sx.background(t.bg)
    P = sx.Plot(40, 15, 310, 160, (0, 60), (0, 0.5))
    P.frame(xt=[(a, f"${a}^\\circ$") for a in (0, 15, 30, 45, 60)], yt=[(0, "0"), (0.25, "25%"), (0.5, "50%")], col=t.soft)
    bins = np.linspace(0, 60, 31)
    for vals, col, lab, y in ((np.degrees(naive), t.violet, "longitude, latitude", 30), (np.degrees(conf), t.sky,
                              "conformal flattening", 48)):
        h, _ = np.histogram(np.clip(vals, 0, 59.9), bins)
        h = h / len(vals)
        for a, b, v in zip(bins[:-1], bins[1:], h):
            sx.rect(float(P.X(a)) + 0.5, float(P.Y(v)), float(P.X(b) - P.X(a)) - 1, float(P.Y(0) - P.Y(v)), fill=col,
                    stroke=None, opacity=70)
        sx.text(f"{lab}: median {np.median(vals):.1f}°", 200, y, 9, col, bg=t.bg)
    sx.text("largest angle change per triangle", 195, 212, 9, t.soft, anchor="center")

# %% tangent_frames
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(36, 14)
e1, e2, N = gp.tangent_frames(V, F)
pick = np.arange(0, len(V), 3)
with sx.doc("gp-tangent-frames", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, colors=np.tile([90.0, 86, 170], (len(V), 1)))
    for vec, col in ((e1, t.sky), (e2, "#FFB86B")):
        S.lines([(np.r_[p[0], p[0] + 0.1 * v[0]], np.r_[p[1], p[1] + 0.1 * v[1]], np.r_[p[2], p[2] + 0.1 * v[2]])
                 for p, v in zip(V[pick], vec[pick])], col, w=0.9)
    sx.text("per vertex: e1 (sky) along an edge, e2 = N × e1 (orange)", 160, 218, 9, t.soft, anchor="center")

# %% direction_field
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(64, 32)
fld = gp.direction_field(V, F, n=1)                    # the smoothest unit vector field
lines = gp.streamlines(V, F, fld, count=150, steps=24, seed=2)
faces, index = gp.singularities(fld)
with sx.doc("gp-direction-field", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=np.tile([80.0, 76, 160], (len(V), 1)))
    S.lines([(L[:, 0], L[:, 1], L[:, 2]) for L in lines], t.sky, w=0.8)
    C = V[F[faces]].mean(1)
    S.dots(C[:, 0], C[:, 1], C[:, 2], r=3.5, col="#FFB86B")
    sx.text(f"singularities (orange), indices summing to {index.sum():g} = χ", 150, 250, 9, t.soft, anchor="center")

# %% DirectionField
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
fld = gp.direction_field(V, F, n=4)                     # a DirectionField of crosses
pick = np.arange(0, len(V), 2)
s = 0.045
with sx.doc("gp-direction-field-class", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=np.tile([80.0, 76, 160], (len(V), 1)))
    for k, col in ((0, t.sky), (1, t.lilac)):            # fld.vectors: (vertices, n, 3); a cross is ±v0 and ±v1
        d = fld.vectors[pick, k]
        P = V[pick]
        S.lines([(np.r_[p[0] - s * v[0], p[0] + s * v[0]], np.r_[p[1] - s * v[1], p[1] + s * v[1]],
                  np.r_[p[2] - s * v[2], p[2] + s * v[2]]) for p, v in zip(P, d)], col, w=0.7)
    sx.tex(rf"$n = {fld.n}$: crosses, energy $\lambda = {fld.energy:.3f}$", 150, 248, 10, t.ink, "center")

# %% singularities
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(64, 32)
fld = gp.direction_field(V, F, n=4)
faces, index = gp.singularities(fld)
C = V[F[faces]].mean(1)
with sx.doc("gp-singularities", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=25, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=np.tile([80.0, 76, 160], (len(V), 1)))
    for sign, col in ((1, "#FFB86B"), (-1, t.sky)):
        Q = C[np.sign(index) == sign]
        if len(Q):
            S.dots(Q[:, 0], Q[:, 1], Q[:, 2], r=4, col=col)
    sx.text(f"{(index > 0).sum()} of +1/4 (orange), {(index < 0).sum()} of −1/4 (sky): sum {index.sum():g} = χ",
            150, 250, 9, t.soft, anchor="center")

# %% smooth
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(64, 32)
rng = np.random.default_rng(0)
noisy = V + 0.025 * rng.normal(size=V.shape) * sm.vertex_normals(V, F)    # scan-like noise along the normals
clean = gp.smooth(noisy, F, steps=3)
with sx.doc("gp-smooth", 420, 220):
    sx.background(t.bg)
    for k, (X, lab) in enumerate(((noisy, "noisy"), (clean, "after gp.smooth (3 steps)"))):
        S = sx.Scene3D(210, 190, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1), ox=210 * k)
        sm.draw_mesh(S, X, F, material="ceramic", name=f"m{k}")
        sx.text(lab, 105 + 210 * k, 208, 9, t.soft, anchor="center")

# %% streamlines
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(96, 36)
fld = gp.direction_field(V, F, n=1)        # on a torus (χ = 0) the field needs no singularities
lines = gp.streamlines(V, F, fld, count=300, steps=30, seed=1)
with sx.doc("gp-streamlines", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, colors=np.tile([70.0, 66, 150], (len(V), 1)))
    S.lines([(L[:, 0], L[:, 1], L[:, 2]) for L in lines], t.sky, w=0.8)
    sx.text("streamlines of the smoothest vector field", 160, 218, 9, t.soft, anchor="center")

# %% locate
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
s = np.linspace(0, 2 * np.pi, 80)
P = np.c_[0.95 * np.cos(s) * 0.6, 0.95 * np.sin(s) * 0.6, np.full_like(s, 0.75)]     # a ring of points near the top
P /= np.linalg.norm(P, axis=1, keepdims=True)
near = np.argmin(((V[None] - P[:, None]) ** 2).sum(-1), 1)
tri, bary = gp.locate(V, F, P, near)                    # each point: a triangle and barycentric coordinates
Q = gp.on_surface(V, F, (tri, bary))                     # back on the surface
with sx.doc("gp-locate", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=35, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F)
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.2)
    S.lines([(np.r_[Q[:, 0], Q[:1, 0]], np.r_[Q[:, 1], Q[:1, 1]], np.r_[Q[:, 2], Q[:1, 2]])], "#FFB86B", w=1.6)
    S.dots(Q[:, 0], Q[:, 1], Q[:, 2], r=1.6, col="#FFB86B")
    sx.text("points pinned to triangles by barycentric coordinates", 150, 250, 9, t.soft, anchor="center")

# %% on_surface
import numpy as np
from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
t = sm.math_theme()


def blob(nu=64, nv=32):
    """A closed genus-0 mesh: a bumpy sphere from a (θ, φ) parametrisation, with a vertex at each pole."""
    th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, np.pi, nv + 1)[1:-1],
                         indexing="ij")
    r = 1 + 0.2 * np.sin(ph) ** 2 * np.cos(2 * th) + 0.1 * np.sin(ph) ** 3 * np.cos(3 * th) + 0.12 * np.cos(ph) ** 3
    V = np.c_[(r * np.sin(ph) * np.cos(th)).ravel(), (r * np.sin(ph) * np.sin(th)).ravel(), (r * np.cos(ph)).ravel()]
    V = np.r_[V, [[0, 0, 1.12], [0, 0, -0.88]]]
    m, k = nv - 1, np.arange(nu)
    i, j = np.meshgrid(k, np.arange(m - 1), indexing="ij")
    a, b = (i * m + j).ravel(), (((i + 1) % nu) * m + j).ravel()
    F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b],
              np.c_[np.full(nu, nu * m), k * m, (k + 1) % nu * m],
              np.c_[np.full(nu, nu * m + 1), (k + 1) % nu * m + m - 1, k * m + m - 1]]
    return V, F


V, F = blob(48, 24)
s = np.linspace(0, 2 * np.pi, 120)
P = np.c_[np.cos(s) * np.cos(0.5), np.sin(s) * np.cos(0.5), np.full_like(s, np.sin(0.5))] * 1.05
near = np.argmin(((V[None] - P[:, None]) ** 2).sum(-1), 1)
pin = gp.locate(V, F, P, near)
snaps = gp.mean_curvature_flow(V, F, steps=16, keep=3)
with sx.doc("gp-on-surface", 420, 190):
    sx.background(t.bg)
    for k, X in enumerate(snaps):                          # the same pinned curve on every snapshot of the flow
        S = sx.Scene3D(140, 160, az=-60, el=25, box=((-1.4, 1.4),) * 3, aspect=(1, 1, 1), ox=140 * k, zoom=1.25)
        sm.draw_mesh(S, X, F, name=f"m{k}")
        Q = gp.on_surface(X, F, pin)
        S.lines([(Q[:, 0], Q[:, 1], Q[:, 2])], "#FFB86B", w=1.6)
    sx.text("a curve pinned to the triangles rides along as the surface flows", 210, 178, 9, t.soft, anchor="center")
