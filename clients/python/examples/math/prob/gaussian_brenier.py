"""Two ways to push one Gaussian onto another. The target ellipse is the source's image under a stretch and turn
A; moving the samples by x ↦ A x + c gets them there, but at a cost E|Ax + c − x|². The Brenier map T(x) = Bx + b
(B symmetric positive definite) is the optimal one: the samples slide along straight lines with the W₂-geodesic
ellipse (dashed) in between, at the cost W₂². Then an empirical check: 160 samples matched exactly to 160
independent target samples (the assignment problem): each match (white) lies a short step (lilac) from where T
sends that sample.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/gaussian_brenier.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.6, 4.6), (-2.6, 2.6))

m1, S1 = np.array([-1.0, -0.15]), np.array([[0.55, 0.18], [0.18, 0.22]])
th = np.radians(110)
A = np.array([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]]) @ np.diag([1.35, 0.7])
m2 = np.array([1.1, 0.15])
c = m2 - A @ m1
S2 = A @ S1 @ A.T

lin = sp.GaussianBrenier(P, m1, S1, m2, S2, n=500, seed=3, map=(A, c))
opt = sp.GaussianBrenier(P, m1, S1, m2, S2, n=500, seed=3)
show_emp = sx.Value(0.0)


def readouts():
    sx.decimal(lin.cost(), 18, 28, 11, 3, t.soft, prefix=r"$\mathbb{E}\,|Ax + c - x|^2 = $")
    if opt.t() > 0 or show_emp() > 0:
        sx.decimal(opt.w2 ** 2, 18, 46, 11, 3, t.sky, prefix=r"$W_2^2 = \mathbb{E}\,|T(x) - x|^2 = $")


def empirical():
    if show_emp() <= 0:
        return
    x, y = opt.empirical(160)
    Tx = x @ opt.A.T + opt.b
    sx.multi([[a, b] for a, b in zip(P.P(Tx[:, 0], Tx[:, 1]), P.P(y[:, 0], y[:, 1]))], stroke=t.lilac, width=0.9,
             fill=None, opacity=80 * show_emp())
    sp.particles(P, y, r=1.6, color=t.ink, opacity=100 * show_emp())


sx.background(t.bg)
sx.add(lin, readouts)
sx.wait(0.6)
sx.play(lin.to(1.0), duration=3.0, ease="in_out")
sx.wait(0.4)
sx.play(lin.to(0.0), duration=1.2, ease="in_out")
sx.play(sx.FadeOut(lin), sx.FadeIn(opt), duration=0.4)
sx.play(opt.to(1.0), duration=3.0, ease="in_out")
sx.wait(0.4)
sx.add(empirical)
sx.play(show_emp.to(1.0), duration=1.5)
sx.wait(1.2)
sx.Anim("gaussian_brenier", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
