import numpy as np
from splinx import draw as sx
from splinx.chem.bundled import MOLS
from splinx.chem.structures import ELEMENTS, infer_bonds, read_sdf

# Every pair of atoms in caffeine's 3D conformer, by how much their distance exceeds the sum of their covalent
# radii, d - (r_i + r_j), one row per pair of elements. The bonds Splinx infers (blue) are those under the 0.4 A
# margin (dashed); they agree with the bonds the file records.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
m = read_sdf(MOLS["caffeine"])
el, P = list(m.elements), np.asarray(m.coords, float)
bonded = set(map(tuple, infer_bonds(el, P).tolist()))
assert bonded == set(map(tuple, np.sort(np.asarray(m.bonds), 1).tolist()))
r = np.array([ELEMENTS[e][0] for e in el])
ROWS = ["C–C", "C–N", "C–O", "C–H", "other pairs"]

def row(a, b):
    k = "–".join(sorted((a, b), key="CNOH".index))
    return ROWS.index(k) if k in ROWS[:4] else 4

x0, y0, W, RH = 150, 22, 470, 30
lo, hi = -0.5, 3.0
X = lambda v: x0 + W * (v - lo) / (hi - lo)
rng = np.random.default_rng(1)

with sx.doc("bg-bond-margin", 660, 232):
    for k, name in enumerate(ROWS):
        y = y0 + RH * k + RH / 2
        sx.line(X(lo), y, X(hi), y, stroke="#E6E8F0", width=0.6)
        sx.text(name, x0 - 12, y + 4.5, 13, INK, anchor="right")
    for i in range(len(el)):
        for j in range(i + 1, len(el)):
            mgn = float(np.linalg.norm(P[i] - P[j]) - r[i] - r[j])
            if mgn > hi:
                continue
            y = y0 + RH * row(el[i], el[j]) + RH / 2 + rng.uniform(-7, 7)
            on = (i, j) in bonded
            sx.dot(X(mgn), y, 2.4, col=BLUE if on else "#A7ABBE")
    yb = y0 + RH * 5 + 4
    sx.line(X(0.4), y0 - 4, X(0.4), yb, stroke=ORANGE, width=1.2, dash=[4, 2])
    sx.line(X(lo), yb, X(hi), yb, stroke=INK, width=0.9)
    for v in (-0.5, 0, 0.4, 1, 2, 3):
        sx.line(X(v), yb, X(v), yb + 4, stroke=INK, width=0.9)
        sx.tex(f"${v:g}$", X(v), yb + 20, 13, ORANGE if v == 0.4 else INK, anchor="center")
    sx.tex(r"$d - (r_i + r_j)$ in \AA", X(1.5), yb + 40, 13, DIM, anchor="center")
