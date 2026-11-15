import numpy as np
from splinx import draw as sx

# DSSP's electrostatic hydrogen-bond energy, as Splinx computes it (q = 0.084 * 332 kcal/mol, distances floored at
# 0.5 A), for an N-H...O=C arrangement with the C=O pointing away from the N and the N-H (1 A) turned by theta from
# the N...O line, against the N...O distance. Below -0.5 kcal/mol (dashed) the pair counts as hydrogen-bonded.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
q = 0.084 * 332.0

def energy(r, th):
    N, H = np.zeros(2), np.array([np.cos(th), np.sin(th)])
    O = np.array([r, 0.0])
    C = O + np.array([1.23, 0.0])
    d = lambda a, b: max(float(np.linalg.norm(a - b)), 0.5)
    return q * (1 / d(O, N) + 1 / d(C, H) - 1 / d(O, H) - 1 / d(C, N))

x0, y0, W, H = 70, 18, 340, 170
lo, hi, elo, ehi = 2.5, 5.5, -6.0, 1.2
X = lambda v: x0 + W * (v - lo) / (hi - lo)
Y = lambda e: y0 + H * (ehi - e) / (ehi - elo)
CURVES = [(0, ORANGE), (30, BLUE), (60, "#9AA8E8")]
rs = np.linspace(lo, hi, 300)

with sx.doc("bg-hbond-energy", 660, 252):
    sx.line(X(lo), Y(elo), X(hi), Y(elo), stroke=INK, width=0.9)
    sx.line(X(lo), Y(elo), X(lo), Y(ehi), stroke=INK, width=0.9)
    sx.line(X(lo), Y(0), X(hi), Y(0), stroke="#E1E3EC", width=0.8)
    sx.line(X(lo), Y(-0.5), X(hi), Y(-0.5), stroke=DIM, width=0.9, dash=[4, 2])
    for th, col in CURVES:
        sx.poly([(X(r), Y(max(energy(r, np.radians(th)), elo))) for r in rs], stroke=col, width=1.6)
    for v in (3, 4, 5):
        sx.line(X(v), Y(elo), X(v), Y(elo) + 4, stroke=INK, width=0.9)
        sx.tex(f"${v}$", X(v), Y(elo) + 20, 13, INK, anchor="center")
    for e in (-6, -4, -2, 0):
        sx.tex(f"${e}$", X(lo) - 8, Y(e), 13, INK, anchor="right", valign="middle")
    sx.tex(r"$r_{ON}$ (\AA)", X(4), Y(elo) + 40, 13, DIM, anchor="center")
    sx.tex(r"$E$ (kcal/mol)", X(lo) + 8, Y(ehi) + 10, 13, DIM)
    sx.tex(r"$-0.5$", X(hi) + 6, Y(-0.5), 13, DIM, valign="middle")
    for k, (th, col) in enumerate(CURVES):
        yy = Y(-3.4 - 0.75 * k)
        sx.line(X(4.2), yy, X(4.45), yy, stroke=col, width=1.6)
        sx.tex(r"$\theta = %d^\circ$" % th, X(4.52), yy, 13, INK, valign="middle")

    # the geometry
    gx, gy, s = 470, 120, 42
    N, Hh = np.array([gx, gy]), np.array([gx + s * np.cos(np.radians(30)), gy - s * np.sin(np.radians(30))])
    O, C = np.array([gx + 2.9 * s, gy]), np.array([gx + 4.13 * s, gy])
    sx.line(gx, gy, O[0], gy, stroke=DIM, width=0.8, dash=[2, 2])
    sx.line(N[0], N[1], Hh[0], Hh[1], stroke=INK, width=1.6)
    sx.line(O[0], O[1], C[0], C[1], stroke=INK, width=1.6)
    for p, name, col in ((N, "N", BLUE), (Hh, "H", INK), (O, "O", ORANGE), (C, "C", INK)):
        sx.poly([(p[0] + 9 * np.cos(a), p[1] + 9 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 32, endpoint=False)],
                closed=True, fill="#FFFFFF", stroke=col, width=1.2)
        sx.text(name, p[0], p[1] + 4.5, 12, col, anchor="center")
    arc = [(gx + 26 * np.cos(-a), gy + 26 * np.sin(-a)) for a in np.linspace(0, np.radians(30), 16)]
    sx.poly(arc, stroke=INK, width=0.8)
    sx.tex(r"$\theta$", gx + 32, gy - 6, 13, INK, valign="middle")
    sx.tex(r"$r_{ON}$", gx + 1.45 * s, gy + 22, 13, INK, anchor="center")
