# Examples for splinx.three.iso. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% isosurface
import numpy as np
from splinx import draw as sx
import splinx.math as sm

# three metaballs: the level set of a sum of blobs
x = np.linspace(-2, 2, 48)
X, Y, Z = np.meshgrid(x, x, x, indexing="ij")
blobs = [(-0.7, 0, 0), (0.7, 0.2, 0), (0, -0.4, 0.8)]
F = sum(np.exp(-2.2 * ((X - a) ** 2 + (Y - b) ** 2 + (Z - c) ** 2)) for a, b, c in blobs)
mesh = sx.isosurface(F, 0.45, origin=(-2, -2, -2), spacing=x[1] - x[0])   # a Mesh

with sx.doc("three-iso-isosurface", 300, 240):
    S = sx.Scene3D(300, 240, az=-55, el=25, box=((-1.5, 1.5), (-1.5, 1.5), (-0.8, 1.6)), aspect=(1, 1, 0.8))
    S.floor()
    sm.draw_mesh(S, mesh.V, mesh.F, material="plastic", place=False)
    S.place()
    sx.text(f"{len(mesh.F)} triangles", 10, 232, 8, "#6C6A8E")

# %% Grid
import numpy as np
from splinx import draw as sx
import splinx.math as sm

# a gyroid sampled on a grid, then cut at two levels
g = sx.Grid.of(lambda X, Y, Z: np.sin(X) * np.cos(Y) + np.sin(Y) * np.cos(Z) + np.sin(Z) * np.cos(X),
               (-np.pi, -np.pi, -np.pi), (np.pi, np.pi, np.pi), spacing=0.15)
with sx.doc("three-iso-grid", 420, 214):
    for k, level in enumerate([0.0, 0.8]):
        m = g.isosurface(level)
        S = sx.Scene3D(200, 180, az=-50, el=25, box=((-3.2, 3.2),) * 3, aspect=(1, 1, 1), ox=10 + 205 * k)
        sm.draw_mesh(S, m.V, m.F, material="ceramic", place=False)
        S.place(f"gyroid{k}")
        sx.text(f"level {level:g}", 110 + 205 * k, 194, 9, "#6C6A8E", anchor="center")
    sx.text(f"value at the origin: {g(np.zeros((1, 3)))[0]:.2f}", 210, 209, 8, "#6C6A8E", anchor="center")

# %% Mesh
import numpy as np
from splinx import draw as sx
import splinx.math as sm

# an octahedron, built by hand
V = np.array([(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)], float)
F = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
m = sx.Mesh(V, F)

with sx.doc("three-iso-mesh", 300, 220):
    S = sx.Scene3D(200, 200, az=-50, el=20, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1))
    sm.draw_mesh(S, m.V, m.F, material="plastic", place=False)
    S.place()
    for i, s in enumerate([f"area {m.area():.3f}", f"volume {m.volume():.3f}", f"watertight {m.is_watertight()}",
                           f"{len(m.edges())} edges"]):
        sx.text(s, 205, 80 + 16 * i, 9, "#16143C")
