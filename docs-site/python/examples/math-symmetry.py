# Examples for splinx.math.symmetry. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Dihedral
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
D = sm.Dihedral(4)                       # the 8 symmetries of a square
T = D.table()                            # T[i, j] = g_i ∘ g_j
with sx.doc("math-symmetry-Dihedral", 480, 270):
    sx.background(t.bg)
    # each element applied to a flagged square: rotations sky, reflections violet
    sq = np.array([[1, 1], [-1, 1], [-1, -1], [1, -1]]) * 0.7
    flag = np.array([[0.2, 0.2], [0.6, 0.2], [0.2, 0.55]])
    for g in range(8):
        cx, cy = 34 + 54 * (g % 4), 50 + 90 * (g // 4)
        M = D.matrix(g)
        col = t.violet if D.is_reflection(g) else t.sky
        sx.poly([(cx + 22 * p[0], cy - 22 * p[1]) for p in sq @ M.T], closed=True, fill=None, stroke=t.soft, width=0.8)
        sx.poly([(cx + 22 * p[0], cy - 22 * p[1]) for p in flag @ M.T], closed=True, fill=col)
        sx.tex(f"${D.tex_names[g]}$", cx, cy + 36, 10, t.ink, anchor="center")
    # the Cayley table, coloured by element
    x0, y0, c = 262, 34, 23
    for i in range(8):
        for j in range(8):
            g = T[i, j]
            sx.rect(x0 + c * j, y0 + c * i, c - 1, c - 1, fill=t.violet if D.is_reflection(g) else t.deep)
            sx.tex(f"${D.tex_names[g]}$", x0 + c * j + c / 2, y0 + c * i + 15, 8, t.ink, anchor="center")
    sx.text("Cayley table of D4", x0, 24, 9, t.soft)

# %% cayley_graph
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
D = sm.Dihedral(6)
nodes, edges = sm.cayley_graph(D, ["r", "s"])   # rotations outside, reflections inside
with sx.doc("math-symmetry-cayley_graph", 480, 270):
    sx.background(t.bg)
    C, R = np.array([300.0, 135.0]), 112.0
    pos = np.c_[C[0] + R * nodes[:, 0], C[1] - R * nodes[:, 1]]
    for g, h, name in edges:
        p, q = pos[g], pos[h]
        if name == "r":
            sx.arrow(p + (q - p) * 0.2, p + (q - p) * 0.8, col=t.sky, w=1.3)
        elif g < h:
            u = (q - p) / np.hypot(*(q - p))
            sx.line(*(p + 12 * u), *(q - 12 * u), stroke=t.lilac, width=1.1)   # from rim to rim
    for g, p in enumerate(pos):
        sx.circle(*p, 12, fill=t.panel, stroke=t.sky if g < D.n else t.violet, width=1.2)
        sx.tex(f"${D.tex_names[g]}$", p[0], p[1] + 4, 9, t.ink, anchor="center")
    sx.tex(r"Cayley graph of $D_6$", 20, 40, 13, t.ink)
    sx.text("→ r (rotate)", 20, 70, 10, t.sky)
    sx.text("— s (reflect)", 20, 88, 10, t.lilac)

# %% rotation_axes
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
V, F = sm.PLATONIC["cube"]
axes = sm.rotation_axes("cube")         # {4: [...], 3: [...], 2: [...]}
cols = {4: t.sky, 3: t.lilac, 2: t.violet}
with sx.doc("math-symmetry-rotation_axes", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, az=-55, el=22, box=((-1.6, 1.6),) * 3, aspect=(1, 1, 1), res=0.25)
    sm.draw_polyhedron(S, V, F, size=0.75, col=t.deep, opacity=55)
    for k, lst in axes.items():
        for a in lst:
            a = 1.5 * np.asarray(a) / np.linalg.norm(a)
            S.lines([([-a[0], a[0]], [-a[1], a[1]], [-a[2], a[2]])], col=cols[k], w=1.2)
    for i, k in enumerate((4, 3, 2)):
        sx.text(f"{len(axes[k])} × {k}-fold", 20, 40 + 18 * i, 11, cols[k])

# %% rotate_about
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
V, F = sm.PLATONIC["tetrahedron"]
axis = sm.rotation_axes("tetrahedron")[3][0]
with sx.doc("math-symmetry-rotate_about", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, az=-60, el=18, box=((-4, 4), (-1.2, 1.2), (-1.2, 1.2)), aspect=(1, 0.3, 0.3), res=0.25)
    for i, ang in enumerate(np.linspace(0, 2 * np.pi / 3, 4)):
        R = sm.rotate_about(axis, ang)          # Rodrigues: a 3 × 3 rotation
        sm.draw_polyhedron(S, V, F, R=R, center=(-3 + 2 * i, 0, 0), size=0.8, col=t.sky if i in (0, 3) else t.violet)
        x, _, _ = S.proj(-3 + 2 * i, 0, 0)
        sx.text(f"{np.degrees(ang):.0f}°", float(x), 235, 10, t.soft, anchor="center")
    sx.text("turns about a 3-fold axis: 120° gives the same solid", 240, 258, 9, t.soft, anchor="center")

# %% draw_polyhedron
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
names = ["tetrahedron", "cube", "octahedron", "dodecahedron", "icosahedron"]
with sx.doc("math-symmetry-draw_polyhedron", 480, 200):
    sx.background(t.bg)
    S = sx.Scene3D(480, 180, az=-60, el=18, box=((-5.5, 5.5), (-1.2, 1.2), (-1.2, 1.2)), aspect=(1, 0.22, 0.22), res=0.25)
    R = sm.rotate_about([0.3, 1, 0.2], 0.6)
    for i, (name, col) in enumerate(zip(names, [t.sky, t.violet, t.deep, t.violet, t.sky])):
        V, F = sm.PLATONIC[name]
        sm.draw_polyhedron(S, V, F, R=R, center=(-4.4 + 2.2 * i, 0, 0), size=0.85, col=col, w=1.0)
        x, _, _ = S.proj(-4.4 + 2.2 * i, 0, 0)
        sx.text(name, float(x), 185, 9, t.lilac, anchor="center")

# %% wallpaper
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
flag = np.array([(0.06, 0.02), (0.1, 0.02), (0.1, 0.24), (0.3, 0.3), (0.1, 0.36), (0.1, 0.44), (0.06, 0.44)])


def handed(P):
    return np.sign(np.sum(P[:, 0] * np.roll(P[:, 1], -1) - np.roll(P[:, 0], -1) * P[:, 1]))


with sx.doc("math-symmetry-wallpaper", 480, 270):
    sx.background(t.bg)
    for k, name in enumerate(("p4", "pg", "p6m")):
        tiles = sm.wallpaper(name, flag, (4, 4))      # copies of the flag under the group
        mid = np.mean([p.mean(0) for p in tiles], axis=0)
        cx, cy, s = 80 + 160 * k, 125, 48
        for P in tiles:
            Q = np.c_[cx + s * (P[:, 0] - mid[0]), cy - s * (P[:, 1] - mid[1])]
            if np.all(np.abs(Q - [cx, cy]) < 72):
                sx.poly(Q, closed=True, fill=t.sky if handed(P) == handed(flag) else t.violet, stroke=None)
        sx.text(name, cx, 228, 13, t.ink, anchor="center")
    sx.text("violet: mirrored copies", 240, 256, 9, t.soft, anchor="center")
