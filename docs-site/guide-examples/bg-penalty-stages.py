import numpy as np
from splinx import draw as sx
from splinx.diagram.solver import lbfgs, solve

# A disk B of radius 28 that should lie inside a disk A of radius 80, while an objective pulls its centre towards
# a point P 150 pt away. Each stage minimises E = |c_B - P|^2 + mu max(0, g)^2, g = |c_B| + r_B - r_A, with
# Splinx's own L-BFGS, mu growing tenfold from 1 as the solver does, until g is under 0.25 pt.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
RA, RB, P = 80.0, 28.0, np.array([150.0, 0.0])

def energy(x, mu):
    d = x - P
    f, gf = d @ d, 2 * d
    n = max(np.linalg.norm(x), 1e-12)
    g = n + RB - RA
    if g > 0:
        f += mu * g * g
        gf = gf + 2 * mu * g * x / n
    return f, gf

viol = lambda x: max(0.0, float(np.linalg.norm(x)) + RB - RA)
x, stages, mu = np.array([0.0, 0.0]), [], 1.0
while True:
    x, _ = lbfgs(lambda z: energy(z, mu), x)
    stages.append((mu, x.copy(), viol(x)))
    if viol(x) <= 0.25:
        break
    mu *= 10
final, _ = solve(energy, viol, np.array([0.0, 0.0]))
assert np.allclose(final, stages[-1][1], atol=1e-3)

S = 0.52
def ring(cx, cy, r, n=96):
    t = np.linspace(0, 2 * np.pi, n, endpoint=False)
    return np.c_[cx + r * np.cos(t), cy + r * np.sin(t)]

with sx.doc("bg-penalty-stages", 660, 182):
    for k, (mu, xb, v) in enumerate(stages):
        cx, cy = 62 + 162 * k, 82
        sx.poly(ring(cx, cy, RA * S), closed=True, fill="#EEF1FB", stroke=BLUE, width=1.0)
        px = cx + P[0] * S
        sx.line(px - 4, cy - 4, px + 4, cy + 4, stroke=ORANGE, width=1.4)
        sx.line(px - 4, cy + 4, px + 4, cy - 4, stroke=ORANGE, width=1.4)
        bx = cx + xb[0] * S
        sx.poly(ring(bx, cy, RB * S), closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.2, opacity=90)
        sx.tex(r"$\mu = 10^{%d}$" % round(np.log10(mu)), cx + 18, 148, 13, INK, anchor="center")
        sx.text(("%.1f pt outside" if v > 0.25 else "%.1f pt: holds") % v, cx + 18, 168, 13, DIM, anchor="center")
    sx.text("A", 62 - 30, 70, 13, BLUE, anchor="center")
    sx.text("P", 62 + P[0] * S, 66, 13, ORANGE, anchor="center")
