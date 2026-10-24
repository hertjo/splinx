"""The simplex Δ³ and a product of simplices, turning. Four categories make a tetrahedron (vertex k = e_k); a slice
{p₄ = c} — a copy of Δ² scaled by 1 − c — sweeps from the base to the apex, lighting up the Dirichlet samples it
passes. Then the prism Δ² × Δ¹ (a three-way and a two-way choice), its 1-skeleton the product of the two complete
graphs, with samples of Dir(α) × Beta.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/simplex_3d.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
samples = sp.Dirichlet([2.0, 2.0, 2.0, 2.0]).sample(700, seed=1)


def lit(tet):
    c = float(tet.slice())
    Q, _ = tet.pt(samples)
    near = np.abs(samples[:, 3] - c) < 0.035
    sp.particles(None, Q[~near], r=1.0, color=t.soft, opacity=55, clip=False)
    sp.particles(None, Q[near], r=1.7, color=t.sky, clip=False)


tet = sp.Tetrahedron(240, 150, 230, az=-20, el=14, labels=("$e_1$", "$e_2$", "$e_3$", "$e_4$"), slice=0.0, points=lit)

prism = sp.ProductSimplex((3, 2), 240, 140, 92, az=-30, el=38)
x = np.c_[sp.Dirichlet([3.0, 3.0, 3.0]).sample(500, seed=2), sp.Dirichlet([1.5, 1.5]).sample(500, seed=3)]


def prism_points():
    Q, _ = prism.pt(x)
    sp.particles(None, Q, r=1.1, color=t.sky, opacity=85, clip=False)


sx.background(t.bg)
sx.add(tet)
sx.play(tet.turn(200), tet.sweep(1.0), duration=7.0, ease="linear")
sx.play(sx.FadeOut(tet), duration=0.5)
sx.play(sx.FadeIn(prism), sx.FadeIn(prism_points), duration=0.5)
sx.play(prism.turn(160), duration=5.0, ease="in_out")
sx.wait(0.5)
sx.Anim("simplex_3d", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
