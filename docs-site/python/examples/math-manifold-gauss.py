# Examples for splinx.math.manifold.gauss. Each cell starts with "# %% <name>" and runs on its own.

# %% gauss_curvature
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
s = mf.ParamSurface.torus(1.0, 0.42)
U, V = s.params(120, 60)
K = mf.gauss_curvature(s, U, V)
with sx.doc("manifold-gauss-curvature", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=35, box=((-1.5, 1.5), (-1.5, 1.5), (-0.5, 0.5)), aspect=(1, 1, 0.33))
    S.surface(*s(U, V), colors=sm.curvature_colors(K.ravel()).reshape(U.shape + (3,)), material="matte")
    S.place("torus")
    sx.text("Gaussian curvature of a torus: positive outside, negative inside", 160, 218, 9, t.soft, anchor="center")

# %% total_curvature
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
surfs = [mf.ParamSurface.sphere(1.0), mf.ParamSurface.torus(1.0, 0.4), mf.ParamSurface.peanut()]
with sx.doc("manifold-total-curvature", 420, 200):
    sx.background(t.bg)
    for k, s in enumerate(surfs):
        U, V = s.params(90, 60)
        K = mf.gauss_curvature(s, U, V)
        box = ((-1.45, 1.45), (-1.45, 1.45), (-1.7, 1.7))
        S = sx.Scene3D(140, 150, az=-60, el=25, box=box, aspect=(1, 1, 1.17), ox=140 * k, oy=5)
        S.surface(*s(U, V), colors=sm.curvature_colors(K.ravel(), scale=1.5).reshape(U.shape + (3,)), material="plastic")
        S.place(f"s{k}")
        tot = mf.total_curvature(s, 200, 100)
        sx.tex(rf"$\int K\,dA = {tot / np.pi:.2f}\,\pi$", 70 + 140 * k, 180, 10, t.ink, "center")

# %% normal_patch
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
s = mf.ParamSurface.torus(1.0, 0.42)
patches = [(-0.7, 0.7, t.sky), (np.pi, np.pi, t.violet)]   # outside (K > 0) and inside (K < 0)
with sx.doc("manifold-normal-patch", 420, 220):
    sx.background(t.bg)
    S = sx.Scene3D(210, 190, az=-30, el=55, box=((-1.5, 1.5), (-1.5, 1.5), (-0.6, 0.6)), aspect=(1, 1, 0.4))
    S.surface(*s.grid(100, 40), colors=np.full((100, 40, 3), [60, 58, 140.]), material="matte")
    S.place("torus")
    G = sx.Scene3D(200, 190, az=-30, el=25, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1), ox=215)
    G.sphere((0, 0, 0), 1.0, color=t.deep, n=40)
    G.place("gauss")
    for u0, v0, col in patches:
        pts, nrm = mf.normal_patch(s, u0, v0, 0.8, 0.9, n=10)
        for A, Sc in ((pts, S), (nrm, G)):
            lines = [(A[i, :, 0], A[i, :, 1], A[i, :, 2]) for i in range(10)] + \
                    [(A[:, j, 0], A[:, j, 1], A[:, j, 2]) for j in range(10)]
            Sc.lines(lines, col, w=0.9, hidden=False)
    sx.text("patches of a torus", 105, 210, 9, t.soft, anchor="center")
    sx.text("their normals on the unit sphere", 315, 210, 9, t.soft, anchor="center")

# %% angle_defects
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
# an octahedron subdivided three times, pushed onto the unit sphere, with a bump on top
V = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
F = np.array([[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]])
for _ in range(3):
    E = {}
    def mid(a, b):
        k = (min(a, b), max(a, b))
        if k not in E:
            E[k] = len(V) + len(E)
        return E[k]
    newF = []
    for a, b, c in F:
        ab, bc, ca = mid(a, b), mid(b, c), mid(c, a)
        newF += [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
    V = np.r_[V, np.array([(V[a] + V[b]) / 2 for (a, b) in sorted(E, key=E.get)])]
    F = np.array(newF)
V = V / np.linalg.norm(V, axis=1, keepdims=True)
V = V * (1 + 0.45 * np.exp(-((V - (0, 0, 1)) ** 2).sum(1, keepdims=True) / 0.25))
d = mf.angle_defects(V, F)
with sx.doc("manifold-angle-defects", 300, 250):
    sx.background(t.bg)
    S = sx.Scene3D(300, 210, az=-50, el=20, box=((-1.2, 1.2), (-1.2, 1.2), (-1.1, 1.6)), aspect=(1, 1, 1.125))
    sm.draw_mesh(S, V, F, values=d, material="matte")
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
    sx.tex(rf"$\sum$ defects $= {d.sum():.4f} = 2\pi\chi$, $\chi = {mf.euler_characteristic(V, F)}$", 150, 232, 10,
           t.ink, "center")

# %% euler_characteristic
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()


def grid_mesh(f, nu, nv):
    """A closed mesh of a doubly periodic parametrisation (u, v) in [0, 2π)²."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.stack(f(u, v), -1).reshape(-1, 3)
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = i * nv + j, ((i + 1) % nu) * nv + j, ((i + 1) % nu) * nv + (j + 1) % nv, i * nv + (j + 1) % nv
    return V, np.r_[np.c_[a.ravel(), b.ravel(), c.ravel()], np.c_[a.ravel(), c.ravel(), d.ravel()]]


V, F = grid_mesh(lambda u, v: ((1 + 0.4 * np.cos(v)) * np.cos(u), (1 + 0.4 * np.cos(v)) * np.sin(u), 0.4 * np.sin(v)),
                 28, 12)
nE = len(np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0))
with sx.doc("manifold-euler-characteristic", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 190, az=-60, el=40, box=((-1.5, 1.5), (-1.5, 1.5), (-0.5, 0.5)), aspect=(1, 1, 0.33))
    sm.draw_mesh(S, V, F, material="plastic")
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.3)
    sx.tex(rf"$V - E + F = {len(V)} - {nE} + {len(F)} = {mf.euler_characteristic(V, F)}$", 160, 215, 10, t.ink,
           "center")
