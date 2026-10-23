"""Forms and flows, in three scenes. A 2-form drawn as tiles is dragged by a swirling source: tiles grow where
div X > 0 (L_X ω = div X · ω). A loop is deformed and sweeps a ribbon tinted by dα; the change of ∫α equals the
integral of dα over the ribbon. The cube lemma: a zero-mean density, its column integrals, the balanced density
and its antiderivative.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/flows.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(105, 5, 270, 260, (-2.1, 2.1), (-2.0, 2.0))
field = lambda x, y: (-y + 0.25 * x, x + 0.25 * y)  # noqa: E731
drag = mf.FormTransport(P, field, lambda x, y: np.cos(x) * np.cos(y), n=11, T=1.6, window=(-1.2, 1.2, -1.2, 1.2))
alpha = lambda x, y: (-y * np.cos(x), x + 0.4 * x * x * y)  # noqa: E731


def Hm(s, tt):
    a = 2 * np.pi * s
    r = 0.6 + 0.8 * tt + 0.25 * np.cos(3 * a) * tt
    return r * np.cos(a) + 0.2 * tt, r * np.sin(a)


rib = mf.SweptRibbon(P, Hm, alpha)
readout = lambda: sx.tex(rf"${rib.difference():+.3f} = {rib.swept():+.3f}$", 390, 135, 10, t.ink)  # noqa: E731
f = lambda x, y: np.exp(-((x - .35) ** 2 + (y - .6) ** 2) / .01) - np.exp(-((x - .65) ** 2 + (y - .35) ** 2) / .012)  # noqa: E731
cube = mf.CubeLemma(sx.Plot(140, 10, 200, 200, (0, 1), (0, 1)), f)

sx.background(t.bg)
sx.add(drag)
sx.play(drag.run(), duration=4.0)
sx.remove(drag)
sx.add(rib, readout)
sx.play(rib.sweep(1), duration=3.0, ease="in_out")
sx.wait(0.5)
sx.remove(rib, readout)
sx.add(cube)
for s in (1, 2, 3):
    sx.play(cube.to(s), duration=1.6, ease="in_out")
sx.wait(0.5)
sx.Anim("flows", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
