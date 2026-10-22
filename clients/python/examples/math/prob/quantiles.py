"""Optimal transport on a line is sorting: the quantile functions F⁻¹ (sky) and G⁻¹ (violet) of two samples,
the region between them shaded — its area is W₁. The dashed curve mixes them, (1 − t) F⁻¹ + t G⁻¹: the
displacement interpolation, which in one dimension is just the quantile mix.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/quantiles.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(60, 24, 380, 210, (0, 1), (-2.6, 2.6))
x = sp.GMM([0.5, 0.5], [[-1.3], [0.9]], [0.12, 0.25]).sample(40, seed=1)[:, 0]
y = sp.GMM([0.7, 0.3], [[-0.2], [1.6]], [0.3, 0.05]).sample(30, seed=2)[:, 0]
q = sp.QuantileView(P, x, y)


def frame():
    sx.multi([[(P.x0, P.Y(0)), (P.x0 + P.w, P.Y(0))], [(P.x0, P.y0), (P.x0, P.y0 + P.h)]], stroke=t.major, width=0.7)
    sx.tex("$s$", P.x0 + P.w + 6, P.Y(0) + 4, 10, t.soft)
    sx.decimal(q.distance(), P.x0 + 8, P.y0 + 10, 11, 3, t.ink, prefix=r"$W_1 = $")


sx.background(t.bg)
sx.add(frame, q)
sx.wait(0.8)
sx.play(q.to(1.0), duration=3.5, ease="in_out")
sx.wait(0.4)
sx.play(q.to(0.0), duration=2.0, ease="in_out")
sx.wait(0.4)
sx.Anim("quantiles", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
