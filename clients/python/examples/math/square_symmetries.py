"""The eight symmetries of a square, D₄: the four rotations turn the "F" in place, the four reflections flip it over
across a mirror. Then their Cayley table fills in: row g, column h holds g ∘ h, and every element appears once in
every row and column.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/square_symmetries.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
D = sm.Dihedral(4)
T = D.table()
C, S = np.array([220.0, 290.0]), 95.0
F = np.array([(-0.35, -0.6), (-0.15, -0.6), (-0.15, -0.05), (0.25, -0.05), (0.25, 0.12), (-0.15, 0.12),
              (-0.15, 0.42), (0.38, 0.42), (0.38, 0.6), (-0.35, 0.6)])   # an "F": no symmetry of its own
SQ = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)], float)
g = sx.Value(0.0)      # which element (integer part) and how far (fraction)
fill = sx.Value(0.0)   # how much of the table is shown


def square():
    # between k − 1 and k the F moves to element k; at k (and while held there) it shows k fully
    k = min(int(np.ceil(g() - 1e-9)), D.order - 1)
    u = 1.0 if k == 0 else float(np.clip(g() - (k - 1), 0.0, 1.0))
    M = D.motion(k, sx.ease("smooth")(u))
    page = lambda P: np.c_[C[0] + S * P[:, 0], C[1] - S * P[:, 1]]  # noqa: E731
    sx.poly(page(SQ), True, fill=t.panel, stroke=t.soft, width=1.4)
    for a in range(4):  # the mirrors, faint
        ang = a * np.pi / 4
        d = np.array([np.cos(ang), np.sin(ang)]) * 1.25
        sx.line(*page(np.array([-d, d])).ravel(), stroke=t.ghost, width=0.8, dash=[3, 3])
    sx.poly(page(F @ M.T), True, fill=t.sky if k < 4 else t.violet, stroke=None, glow=True)
    sx.tex(f"${D.tex_names[k]}$", C[0], C[1] + S + 60, 28, t.ink, "center")


def table():
    x0, y0, cell = 480, 52, 50
    n = D.order
    shown = int(fill() * n * n)
    for j in range(n):
        sx.tex(f"${D.tex_names[j]}$", x0 + cell * (j + 1) + cell / 2, y0 + 30, 15, t.lilac, "center")
        sx.tex(f"${D.tex_names[j]}$", x0 + cell / 2, y0 + cell * (j + 1) + 32, 15, t.lilac, "center")
    for idx in range(shown):
        i, j = divmod(idx, n)
        v = T[i, j]
        x, y = x0 + cell * (j + 1), y0 + cell * (i + 1)
        sx.rect(x + 3, y + 3, cell - 6, cell - 6, radius=6, fill=t.sky if v < 4 else t.violet, stroke=None, opacity=30)
        sx.tex(f"${D.tex_names[v]}$", x + cell / 2, y + 32, 15, t.ink, "center")
    sx.tex(r"$g \circ h$", x0 + cell / 2, y0 + 30, 15, t.soft, "center")


sx.background(t.bg)
sx.add(square, table)
for k in range(1, D.order):
    sx.play(g.to(float(k)), duration=1.3, ease="linear", label=D.names[k])
    sx.wait(0.25)
sx.play(fill.to(1.0), duration=6, ease="linear", label="the table")
sx.wait(1.5)
sx.Anim("square_symmetries", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
