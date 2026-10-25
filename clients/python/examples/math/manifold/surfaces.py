"""Two scenes. A Möbius band with its two "sides" coloured apart: a small frame (tangent and normal) slides once
round the core and comes back with its normal reversed, so the band has one side only. Then two metrics on the
plane, each drawn as a field of unit ellipses, blended across an overlap by a partition of unity: every ellipse in
between is still an ellipse.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/surfaces.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
band = mf.ParamSurface.moebius(1.0, 0.38)
X, Y, Z = band.grid(220, 24)
u = np.linspace(0, 2 * np.pi, 600)
pts, e1, e2, nrm = band.frame_along(u, 0 * u)
s = sx.Value(0.0)


def moebius():
    S = sx.Scene3D(300, 250, az=-70, el=32, box=((-1.4, 1.4), (-1.4, 1.4), (-0.6, 0.6)), aspect=(1, 1, 0.45),
                   ox=90, oy=10)
    S.surface(X, Y, Z, two_sided=(t.sky, t.violet), shade=0.45, smooth=(1, 1))
    S.place("band")
    k = int(np.clip(s(), 0, 1) * (len(u) - 1))
    trail = pts[: k + 1]
    S.lines([(trail[:, 0], trail[:, 1], trail[:, 2])], t.ink, w=1.4)
    for j in range(0, k + 1, 60):
        S.arrows([pts[j]], vectors=[0.3 * nrm[j]], color=t.lilac, width=1.0, tip=5, render="vector")
    S.arrows([pts[k], pts[k]], vectors=[0.35 * e1[k], 0.35 * nrm[k]], color=t.ink, width=1.6, tip=7, render="vector")


P = sx.Plot(40, 15, 400, 240, (-2.5, 2.5), (-1.5, 1.5))
g1 = lambda x, y: np.broadcast_to(np.eye(2), np.shape(x) + (2, 2))  # noqa: E731
g2 = lambda x, y: np.broadcast_to([[3.0, 1.2], [1.2, 1.0]], np.shape(x) + (2, 2))  # noqa: E731
pu = mf.PartitionOfUnity.interval([-1.6, 1.6], 2.4)
mix = sx.Value(0.0)


def metrics():
    def g(x, y):
        w = np.nan_to_num(pu.weights(x))
        return mf.blend_metrics([g1(x, y), g2(x, y)], w * mix() + np.c_[np.ones(1), np.zeros(1)][0] * (1 - mix()))
    mf.tissot(P, g, n=13, color=t.sky)


sx.background(t.bg)
sx.add(moebius)
sx.play(s.to(1.0), duration=5.0, ease="in_out")
sx.wait(0.6)
sx.remove(moebius)
sx.add(metrics)
sx.play(mix.to(1.0), duration=2.5, ease="in_out")
sx.wait(0.8)
sx.Anim("surfaces", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
