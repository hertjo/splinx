"""Sinkhorn's annealing between two 1D histograms. Right: the entropic plan as a matrix (sources top to bottom,
targets left to right, their weights on the sides) sharpens from a blur into the monotone staircase of the exact
plan as ε falls. Left: Kantorovich duality — the source potential f (sky) under the parabolas (x − y_j)² − g_j
(violet); the lilac bars are the gaps C_ij − f_i − g_j on the plan's heaviest atoms, closing as ε → 0, while the cost
⟨P, C⟩ falls to W₂². The slider sets the final ε.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/sinkhorn_anneal.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
final = 10 ** sx.slider("final ε (log10)", -3.0, -1.0, -2.6)

xs = np.linspace(-2.0, 2.0, 48)
ys = xs + (xs[1] - xs[0]) / 2
a = sp.GMM([0.45, 0.55], [[-1.0], [0.8]], [0.12, 0.18]).pdf(xs)
b = sp.GMM([0.6, 0.4], [[-0.3], [1.4]], [0.25, 0.05]).pdf(ys)
A = sp.SinkhornAnneal(sp.Cloud(xs, a), sp.Cloud(ys, b), eps_hi=2.0, eps_lo=final, stages=40)
P1 = sx.Plot(30, 22, 230, 196, (-2.3, 2.3), (-2.2, 2.4))
pots = sp.KantorovichPotentials(P1, A, parabolas=14, gaps=18)
mat = sp.CouplingMatrix(A.P, 312, 52, 150, 150)


def axis():
    y0 = P1.Y(P1.ya) + 8
    sx.line(P1.x0, y0, P1.x0 + P1.w, y0, stroke=t.major, width=0.7)
    sp.particles(None, np.c_[P1.X(ys), np.full(len(ys), y0)], r=1.3, color=t.violet)


def readout():
    sx.decimal(A.eps(), 312, 232, 10, 3, t.soft, prefix=r"$\varepsilon = $")
    sx.decimal(A.cost(), 312, 250, 10, 3, t.ink, prefix=r"$\langle P, C\rangle = $")
    sx.decimal(A.exact.cost, 400, 250, 10, 3, t.soft, prefix=r"$W_2^2 = $")


sx.background(t.bg)
sx.add(axis, pots, mat, readout)
sx.wait(0.6)
sx.play(A.to(1.0), duration=8.0, ease="in_out")
sx.wait(1.0)
sx.play(A.to(0.45), duration=2.5, ease="in_out")
sx.wait(0.6)
sx.Anim("sinkhorn_anneal", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
