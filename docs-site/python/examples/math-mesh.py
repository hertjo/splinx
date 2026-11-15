# Examples for splinx.math.mesh. Each cell starts with "# %% <name>" and runs on its own; the meshes are generated
# in code from a parametrisation (no downloads).

# %% load_mesh
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V0, F0 = torus(36, 14)
with open("torus.obj", "w") as fh:                 # an OBJ file written here, then read back
    fh.writelines(f"v {x:.6f} {y:.6f} {z:.6f}\n" for x, y, z in V0)
    fh.writelines(f"f {a + 1} {b + 1} {c + 1}\n" for a, b, c in F0)
V, F = sm.load_mesh("torus.obj")                   # centred and scaled into [−1, 1]³
with sx.doc("mesh-load-mesh", 320, 220):
    sx.background(t.bg)
    S = sx.Scene3D(320, 190, az=-60, el=40, box=((-1.05, 1.05), (-1.05, 1.05), (-0.4, 0.4)), aspect=(1, 1, 0.38))
    sm.draw_mesh(S, V, F)
    sx.text(f"torus.obj: {len(V)} vertices, {len(F)} triangles, normalised to the cube [−1, 1]³", 160, 208, 9, t.soft,
            anchor="center")

# %% face_normals
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(24, 12)
N = sm.face_normals(V, F)
C = V[F].mean(1)
with sx.doc("mesh-face-normals", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.4, 1.4),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F)
    S.lines([(np.r_[c[0], c[0] + 0.2 * n[0]], np.r_[c[1], c[1] + 0.2 * n[1]], np.r_[c[2], c[2] + 0.2 * n[2]])
             for c, n in zip(C, N)], t.sky, w=0.7)
    sx.text("one unit normal per triangle, from its centre", 150, 250, 9, t.soft, anchor="center")

# %% vertex_normals
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(24, 12)
N = sm.vertex_normals(V, F)
with sx.doc("mesh-vertex-normals", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.4, 1.4),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F)
    S.lines([(np.r_[p[0], p[0] + 0.2 * n[0]], np.r_[p[1], p[1] + 0.2 * n[1]], np.r_[p[2], p[2] + 0.2 * n[2]])
             for p, n in zip(V, N)], "#FFB86B", w=0.7)
    sx.text("one unit normal per vertex, averaged from its triangles", 150, 250, 9, t.soft, anchor="center")

# %% angle_defect
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(32, 16)
d = sm.angle_defect(V, F)                           # 2π minus the angles round each vertex
with sx.doc("mesh-angle-defect", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, values=d)
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
    sx.tex(rf"angle defects, $\sum = {d.sum():.4f} = 4\pi$", 150, 248, 10, t.ink, "center")

# %% vertex_areas
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(32, 16)
A = sm.vertex_areas(V, F)
with sx.doc("mesh-vertex-areas", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=35, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, colors=sx.cmap(A, 0, A.max(), [(0, "#1B3F8F"), (1, "#C9C6FF")]))
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
    sx.tex(rf"area per vertex: small near the poles; total $= {A.sum():.3f}$", 150, 248, 10, t.ink, "center")

# %% gaussian_curvature
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(64, 28)
K = sm.gaussian_curvature(V, F)
with sx.doc("mesh-gaussian-curvature", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, values=K)
    sx.text("K = angle defect / area: positive outside (sky), negative inside (violet)", 160, 218, 9, t.soft,
            anchor="center")

# %% mean_curvature
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
H = sm.mean_curvature(V, F)
with sx.doc("mesh-mean-curvature", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, V, F, values=H - np.median(H))
    sx.text("mean curvature against its median: bulges sky, dents violet", 150, 250, 9, t.soft, anchor="center")

# %% principal_curvatures
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(64, 28, 1.0, 0.4)
k1, k2 = sm.principal_curvatures(V, F)
v = np.arctan2(V[:, 2], np.hypot(V[:, 0], V[:, 1]) - 1.0)
with sx.doc("mesh-principal-curvatures", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(45, 15, 290, 160, (-np.pi, np.pi), (-2.0, 2.9))
    P.frame(xt=[(-np.pi, r"$-\pi$"), (0, "0"), (np.pi, r"$\pi$")], yt=[(-1.5, "$-1.5$"), (0, "0"), (1, "1"), (2.5, "2.5")],
            col=t.soft)
    s = np.linspace(-np.pi, np.pi, 200)
    P.line(s, np.cos(s) / (1 + 0.4 * np.cos(s)), col=t.soft, w=0.7, dash=[3, 2], decimate=False)
    o = np.argsort(v)
    for vals, col in ((k1, t.sky), (k2, t.violet)):
        for x, y in zip(v[o][::3], vals[o][::3]):
            sx.dot(float(P.X(x)), float(P.Y(y)), 1.6, col)
    sx.tex(r"$\kappa_1$ (sky) $= 1/r$, $\kappa_2$ (violet) against the exact $\cos v/(R + r\cos v)$ (dashed)", 190,
           208, 9, t.ink, "center")

# %% principal_directions
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
d1, d2 = sm.principal_directions(V, F)
pick = np.arange(0, len(V), 2)
s = 0.05
with sx.doc("mesh-principal-directions", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-60, el=45, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35))
    sm.draw_mesh(S, V, F, colors=np.tile([80.0, 76, 160], (len(V), 1)))
    for d, col in ((d1, t.sky), (d2, "#FFB86B")):
        S.lines([(np.r_[p[0] - s * v[0], p[0] + s * v[0]], np.r_[p[1] - s * v[1], p[1] + s * v[1]],
                  np.r_[p[2] - s * v[2], p[2] + s * v[2]]) for p, v in zip(V[pick], d[pick])], col, w=0.8)
    sx.text("directions of most (sky) and least (orange) bending", 160, 218, 9, t.soft, anchor="center")

# %% euler_characteristic
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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




def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


with sx.doc("mesh-euler-characteristic", 420, 200):
    sx.background(t.bg)
    for k, (V, F) in enumerate((blob(24, 12), torus(36, 14))):
        S = sx.Scene3D(210, 170, az=-60, el=35, box=((-1.4, 1.4),) * 3, aspect=(1, 1, 1), ox=210 * k)
        sm.draw_mesh(S, V, F, name=f"m{k}")
        E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
        S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
        sx.tex(rf"$\chi = V - E + F = {sm.euler_characteristic(V, F)}$", 105 + 210 * k, 185, 10, t.ink, "center")

# %% gauss_bonnet
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(32, 16)
rng = np.random.default_rng(3)
shapes = [V, V * (1, 1, 0.5), V + 0.08 * rng.normal(size=V.shape)]    # bend and crumple it: the sum stays
with sx.doc("mesh-gauss-bonnet", 420, 190):
    sx.background(t.bg)
    for k, X in enumerate(shapes):
        S = sx.Scene3D(140, 150, az=-60, el=20, box=((-1.3, 1.3),) * 3, aspect=(1, 1, 1), ox=140 * k)
        sm.draw_mesh(S, X, F, values=sm.angle_defect(X, F), name=f"m{k}")
        total, two_pi_chi = sm.gauss_bonnet(X, F)
        sx.tex(rf"$\sum = {total:.6f}$", 70 + 140 * k, 162, 9, t.ink, "center")
    sx.tex(rf"$2\pi\chi = {two_pi_chi:.6f}$ however the mesh is bent", 210, 182, 10, t.soft, "center")

# %% developability
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
# a sheet with a crease and a bump: flat parts and the straight crease are developable, the bump is not
u, v = np.meshgrid(np.linspace(-1, 1, 41), np.linspace(-1, 1, 41), indexing="ij")
z = 0.35 * np.abs(u) + 0.35 * np.exp(-((u - 0.1) ** 2 + (v - 0.45) ** 2) / 0.06)
V = np.c_[u.ravel(), v.ravel(), z.ravel()]
i, j = np.meshgrid(np.arange(40), np.arange(40), indexing="ij")
a = (i * 41 + j).ravel()
F = np.r_[np.c_[a, a + 41, a + 42], np.c_[a, a + 42, a + 1]]
D = sm.developability(V, F)
with sx.doc("mesh-developability", 320, 230):
    sx.background(t.bg)
    S = sx.Scene3D(320, 200, az=-50, el=35, box=((-1, 1), (-1, 1), (0, 0.8)), aspect=(1, 1, 0.4))
    sm.draw_mesh(S, V, F, colors=sm.curvature_colors(D, stops=(t.violet, "#5D59D6", "#9FF0FF")))
    sx.text("0 (dark) on flat parts and the straight crease; large on the bump", 160, 218, 9,
            t.soft, anchor="center")

# %% developable_flow
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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


V, F = blob(32, 16)
snaps = sm.developable_flow(V, F, iterations=240, step=0.006, keep=3)
with sx.doc("mesh-developable-flow", 440, 180):
    sx.background(t.bg)
    for k, X in enumerate(snaps):
        S = sx.Scene3D(110, 140, az=-60, el=20, box=((-1.3, 1.3),) * 3, aspect=(1, 1, 1), ox=110 * k)
        D = sm.developability(X, F)
        sm.draw_mesh(S, X, F, colors=sm.curvature_colors(D, scale=np.percentile(sm.developability(V, F), 95),
                     stops=(t.violet, "#5D59D6", "#9FF0FF")), name=f"m{k}")
        sx.tex(rf"$\sum = {D.sum():.2f}$", 55 + 110 * k, 150, 9, t.ink, "center")
    sx.text("the flow bends the blob towards flat pieces joined at creases", 220, 172, 9, t.soft, anchor="center")

# %% smooth_values
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
rng = np.random.default_rng(0)
noisy = V + 0.006 * rng.normal(size=V.shape)
K = sm.gaussian_curvature(noisy, F)
with sx.doc("mesh-smooth-values", 420, 220):
    sx.background(t.bg)
    for k, (vals, lab) in enumerate(((K, "K of a noisy mesh"), (sm.smooth_values(noisy, F, K, 6), "the same, smoothed 6 times"))):
        S = sx.Scene3D(210, 190, az=-60, el=20, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1), ox=210 * k)
        sm.draw_mesh(S, noisy, F, values=vals, scale=3.0, name=f"m{k}")   # one colour scale for both
        sx.text(lab, 105 + 210 * k, 208, 9, t.soft, anchor="center")

# %% segment_mesh
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
lab = sm.segment_mesh(V, F, pieces=10)                 # one label per face
pal = np.array([[30, 170, 243], [107, 103, 238], [201, 198, 255], [76, 123, 224], [47, 211, 201], [156, 154, 232],
                [255, 184, 107], [27, 63, 143], [233, 230, 255], [192, 132, 252]], float)
with sx.doc("mesh-segment-mesh", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=25, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    Vf = V[F].reshape(-1, 3)                           # each face its own corners, so colours stay crisp
    sm.draw_mesh(S, Vf, np.arange(len(Vf)).reshape(-1, 3), colors=np.repeat(pal[lab % len(pal)], 3, 0))
    sx.text(f"{lab.max() + 1} patches of similar normal", 150, 250, 9, t.soft, anchor="center")

# %% flatten_patch
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
# a piece of a sphere (a cap): it can't flatten exactly, so the layout stretches a little
th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, 40, endpoint=False), np.linspace(0.08, 1.0, 14), indexing="ij")
V = np.r_[[[0, 0, 1.0]], np.c_[(np.sin(ph) * np.cos(th)).ravel(), (np.sin(ph) * np.sin(th)).ravel(), np.cos(ph).ravel()]]
i, j = np.meshgrid(np.arange(40), np.arange(13), indexing="ij")
a, b = (1 + i * 14 + j).ravel(), (1 + (i + 1) % 40 * 14 + j).ravel()
k = np.arange(40)
F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b], np.c_[np.zeros(40, int), 1 + k * 14, 1 + (k + 1) % 40 * 14]]
U = sm.flatten_patch(V, F)
st = sm.patch_stretch(V, F, U)
with sx.doc("mesh-flatten-patch", 420, 220):
    sx.background(t.bg)
    S = sx.Scene3D(190, 190, az=-60, el=35, box=((-1, 1), (-1, 1), (0.4, 1.05)), aspect=(1, 1, 0.33))
    sm.draw_mesh(S, V, F)
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1), axis=0)
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in E], t.bg, w=0.25)
    P = sx.Plot(210, 15, 190, 180, (-1.1, 1.1), (-1.04, 1.04))
    sx.multi([P.P(U[e, 0], U[e, 1]) for e in E], stroke=t.sky, width=0.4, fill=None)
    sx.text(f"the cap laid flat: area changes by {100 * np.median(st):.1f}% (median)", 210, 212, 9, t.soft,
            anchor="center")

# %% patch_stretch
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, 40, endpoint=False), np.linspace(0.08, 1.2, 16), indexing="ij")
V = np.r_[[[0, 0, 1.0]], np.c_[(np.sin(ph) * np.cos(th)).ravel(), (np.sin(ph) * np.sin(th)).ravel(), np.cos(ph).ravel()]]
i, j = np.meshgrid(np.arange(40), np.arange(15), indexing="ij")
a, b = (1 + i * 16 + j).ravel(), (1 + (i + 1) % 40 * 16 + j).ravel()
k = np.arange(40)
F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b], np.c_[np.zeros(40, int), 1 + k * 16, 1 + (k + 1) % 40 * 16]]
with sx.doc("mesh-patch-stretch", 420, 220):
    sx.background(t.bg)
    for n, (arap, lab) in enumerate(((0, "conformal only"), (8, "with 8 rigid rounds"))):
        U = sm.flatten_patch(V, F, arap=arap)
        st = sm.patch_stretch(V, F, U)
        P = sx.Plot(15 + 205 * n, 10, 190, 180, (-1.3, 1.3), (-1.23, 1.23))
        c = sx.cmap(st, 0, 0.3, [(0, "#1B3F8F"), (0.5, "#1EAAF3"), (1, "#ECE9FF")])
        for tri, cc in zip(F, c):
            sx.poly(P.P(U[tri, 0], U[tri, 1]), True, fill="#%02X%02X%02X" % tuple(cc), stroke=None)
        sx.text(f"{lab}: 95th percentile {100 * np.percentile(st, 95):.0f}%", P.x0 + 95, 208, 9, t.soft, anchor="center")

# %% curvature_colors
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
x = np.linspace(-1, 1, 200)
with sx.doc("mesh-curvature-colors", 360, 120):
    sx.background(t.bg)
    for k, (stops, lab) in enumerate(((None, "default: violet, pale, sky"),
                                      ((t.violet, "#5D59D6", "#9FF0FF"), "custom stops"))):
        c = sm.curvature_colors(x, scale=1.0, stops=stops)
        for xi, cc in zip(x, c):
            sx.rect(30 + (xi + 1) * 150, 20 + 45 * k, 1.6, 22, fill="#%02X%02X%02X" % tuple(cc.astype(int)), stroke=None)
        sx.text(lab, 30, 54 + 45 * k, 8.5, t.soft)
    sx.tex("$-1$", 30, 112, 8, t.soft, "center")
    sx.tex("$0$", 180, 112, 8, t.soft, "center")
    sx.tex("$+1$", 330, 112, 8, t.soft, "center")

# %% draw_mesh
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()


def torus(nu=48, nv=20, R=1.0, r=0.4):
    """A closed torus mesh from its (u, v) parametrisation."""
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0, 2 * np.pi, nv, endpoint=False),
                       indexing="ij")
    V = np.c_[((R + r * np.cos(v)) * np.cos(u)).ravel(), ((R + r * np.cos(v)) * np.sin(u)).ravel(), (r * np.sin(v)).ravel()]
    i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
    a, b, c, d = (i * nv + j).ravel(), ((i + 1) % nu * nv + j).ravel(), ((i + 1) % nu * nv + (j + 1) % nv).ravel(), (i * nv + (j + 1) % nv).ravel()
    return V, np.r_[np.c_[a, b, c], np.c_[a, c, d]]


V, F = torus(64, 28)
with sx.doc("mesh-draw-mesh", 440, 170):
    sx.background(t.bg)
    for k, (kw, lab) in enumerate(((dict(), "default"), (dict(values=V[:, 2]), "values="),
                                   (dict(material="ceramic"), 'material="ceramic"'),
                                   (dict(colors=np.tile([200.0, 160, 90], (len(V), 1)), material="metal"),
                                    'colors=, "metal"'))):
        S = sx.Scene3D(110, 130, az=-60, el=40, box=((-1.45, 1.45), (-1.45, 1.45), (-0.5, 0.5)), aspect=(1, 1, 0.35),
                       ox=110 * k, oy=5)
        sm.draw_mesh(S, V, F, name=f"m{k}", **kw)
        sx.text(lab, 55 + 110 * k, 150, 9, t.soft, anchor="center")

# %% smoothing_flow
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
rng = np.random.default_rng(1)
V = V + 0.04 * rng.normal(size=V.shape)
snaps = sm.smoothing_flow(V, F, iterations=120, keep=3)
with sx.doc("mesh-smoothing-flow", 440, 170):
    sx.background(t.bg)
    for k, X in enumerate(snaps):
        S = sx.Scene3D(110, 140, az=-60, el=20, box=((-1.3, 1.3),) * 3, aspect=(1, 1, 1), ox=110 * k)
        sm.draw_mesh(S, X, F, material="ceramic", name=f"m{k}")
    sx.text("Taubin smoothing: the noise goes first, the shape stays its size", 220, 160, 9, t.soft, anchor="center")

# %% match_shape
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
s = V / np.linalg.norm(V, axis=1, keepdims=True)
cube = s / np.abs(s).max(1, keepdims=True) * 0.85     # points on a cube
B = sm.match_shape(s, cube)                            # the sphere's vertices moved onto the cube
with sx.doc("mesh-match-shape", 440, 170):
    sx.background(t.bg)
    for k, a in enumerate((0, 0.33, 0.67, 1.0)):       # (1 − a)·A + a·match_shape(A, B): a morph with A's triangles
        S = sx.Scene3D(110, 140, az=-50, el=25, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1), ox=110 * k)
        sm.draw_mesh(S, (1 - a) * s + a * B, F, material="ceramic", name=f"m{k}")
    sx.text("a sphere morphing into a cube, keeping its own triangles", 220, 160, 9, t.soft, anchor="center")

# %% Papercraft
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
pc = sm.papercraft(V, F, pieces=8, tolerance=0.15, min_faces=60)
col = pc.colors()                                      # neighbours always differ
with sx.doc("mesh-papercraft-class", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 230, az=-60, el=25, box=((-1.25, 1.25),) * 3, aspect=(1, 1, 1))
    Vf = V[F].reshape(-1, 3)
    sm.draw_mesh(S, Vf, np.arange(len(Vf)).reshape(-1, 3), colors=np.repeat(col[pc.labels], 3, 0))
    S.lines([(V[e, 0], V[e, 1], V[e, 2]) for e in pc.seams], t.ink, w=1.0)
    worst = max(p["stretch"] for p in pc.pieces)
    sx.text(f"{len(pc)} pieces, seams in ink; worst stretch {100 * worst:.0f}%", 150, 250, 9, t.soft, anchor="center")

# %% papercraft
import numpy as np
from splinx import draw as sx
import splinx.math as sm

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
pc = sm.papercraft(V, F, pieces=8, tolerance=0.15, min_faces=60)
col = pc.colors()
W, H = pc.sheet_size
with sx.doc("mesh-papercraft", 360, 300):
    sx.background(t.bg)
    sc = min(330 / W, 260 / H)
    for k, p in enumerate(pc.pieces):                  # each piece's flat layout at its place on the sheet
        U = (p["uv"] + pc.sheet[k]) * sc * (1, -1) + (180, 140)
        c = "#%02X%02X%02X" % tuple(col[k].astype(int))
        sx.multi([U[tri] for tri in p["F"]], True, fill=c, stroke=None)
    sx.text("the cutting sheet: every piece flattened with little stretch", 180, 290, 9, t.soft, anchor="center")

# %% Unfolding
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = (1 + 5 ** 0.5) / 2
V = np.array([[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g], [0, -1, -g], [0, 1, -g],
              [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]], float)
F = np.array([[a, b, c] for a in range(12) for b in range(a + 1, 12) for c in range(b + 1, 12)
              if all(abs(np.linalg.norm(V[p] - V[q]) - 2) < 1e-9 for p, q in ((a, b), (b, c), (a, c)))])
flip = np.einsum("ij,ij->i", np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), V[F].mean(1)) < 0
F[flip] = F[flip][:, ::-1]                             # the icosahedron's 20 faces, turning outwards
U = sm.unfold(V, F, wave=0.6)
pal = np.array([[30, 170, 243], [107, 103, 238], [201, 198, 255], [76, 123, 224]], float)
r = F[U.root]
n = np.cross(V[r[1]] - V[r[0]], V[r[2]] - V[r[0]])
n /= np.linalg.norm(n)                                 # look at the root face's plane, where the net ends up
az, el = np.degrees(np.arctan2(n[1], n[0])) + 25, np.degrees(np.arcsin(n[2])) * 0.5 + 25
with sx.doc("mesh-unfolding", 440, 200):
    sx.background(t.bg)
    for k, s in enumerate((0.0, 0.35, 0.7, 1.0)):      # U.at(t): every face's corners, folded → flat
        S = sx.Scene3D(110, 170, az=az, el=el, box=((-3.5, 3.5),) * 3, aspect=(1, 1, 1), ox=110 * k, zoom=1.2)
        sm.draw_mesh(S, U.at(s), U.F, colors=np.repeat(pal[U.depth % 4], 3, 0), name=f"m{k}")
        sx.tex(f"$t = {s:g}$", 55 + 110 * k, 185, 9, t.ink, "center")

# %% unfold
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = (1 + 5 ** 0.5) / 2
V = np.array([[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g], [0, -1, -g], [0, 1, -g],
              [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]], float)
F = np.array([[a, b, c] for a in range(12) for b in range(a + 1, 12) for c in range(b + 1, 12)
              if all(abs(np.linalg.norm(V[p] - V[q]) - 2) < 1e-9 for p, q in ((a, b), (b, c), (a, c)))])
flip = np.einsum("ij,ij->i", np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), V[F].mean(1)) < 0
F[flip] = F[flip][:, ::-1]
U = sm.unfold(V, F)
net = U.flat().reshape(-1, 3, 2)                       # the net in the root face's plane
with sx.doc("mesh-unfold", 360, 260):
    sx.background(t.bg)
    lo, hi = net.reshape(-1, 2).min(0), net.reshape(-1, 2).max(0)
    sc = min(320 / (hi - lo)[0], 220 / (hi - lo)[1])
    c = ["#1EAAF3", "#6B67EE", "#C9C6FF", "#4C7BE0"]
    for k, tri in enumerate(net):
        P = (tri - (lo + hi) / 2) * sc * (1, -1) + (180, 125)
        sx.poly(P, True, fill=c[U.depth[k] % 4], stroke=t.bg, width=1.0)
    sx.text("an icosahedron's net: each face hinged to its parent, coloured by depth", 180, 250, 9, t.soft,
            anchor="center")

# %% Unroll
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
# half a cylinder: developable, so it rolls flat without stretching
u, v = np.meshgrid(np.linspace(0, np.pi, 25), np.linspace(-1, 1, 11), indexing="ij")
V = np.c_[np.cos(u).ravel(), np.sin(u).ravel(), v.ravel()]
i, j = np.meshgrid(np.arange(24), np.arange(10), indexing="ij")
a = (i * 11 + j).ravel()
F = np.r_[np.c_[a, a + 11, a + 12], np.c_[a, a + 12, a + 1]]
R = sm.unroll(V, F, np.c_[u.ravel(), v.ravel()])       # the exact pattern: arc length × height
with sx.doc("mesh-unroll-class", 440, 180):
    sx.background(t.bg)
    for k, s in enumerate((0.0, 0.33, 0.67, 1.0)):     # R.at(t): vertex positions, surface → pattern
        S = sx.Scene3D(110, 150, az=-70, el=30, box=((-1.8, 1.8),) * 3, aspect=(1, 1, 1), ox=110 * k)
        sm.draw_mesh(S, R.at(s), F, values=u.ravel() - np.pi / 2, name=f"m{k}")
        sx.tex(f"$t = {s:g}$", 55 + 110 * k, 165, 9, t.ink, "center")

# %% unroll
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
# a cap of a sphere rolled onto its flattened pattern
th, ph = np.meshgrid(np.linspace(0, 2 * np.pi, 32, endpoint=False), np.linspace(0.1, 1.3, 10), indexing="ij")
V = np.r_[[[0, 0, 1.0]], np.c_[(np.sin(ph) * np.cos(th)).ravel(), (np.sin(ph) * np.sin(th)).ravel(), np.cos(ph).ravel()]]
i, j = np.meshgrid(np.arange(32), np.arange(9), indexing="ij")
a, b = (1 + i * 10 + j).ravel(), (1 + (i + 1) % 32 * 10 + j).ravel()
k = np.arange(32)
F = np.r_[np.c_[a, a + 1, b + 1], np.c_[a, b + 1, b], np.c_[np.zeros(32, int), 1 + k * 10, 1 + (k + 1) % 32 * 10]]
R = sm.unroll(V, F, sm.flatten_patch(V, F))
with sx.doc("mesh-unroll", 390, 170):
    sx.background(t.bg)
    for n, s in enumerate((0.0, 0.5, 1.0)):
        S = sx.Scene3D(130, 150, az=-60, el=30, box=((-1.3, 1.3), (-1.3, 1.3), (-0.1, 1.2)), aspect=(1, 1, 0.5),
                       ox=130 * n)
        X = R.at(s)
        sm.draw_mesh(S, X, F, values=V[:, 0], name=f"m{n}")
        sx.tex(f"$t = {s:g}$", 65 + 130 * n, 158, 9, t.ink, "center")
