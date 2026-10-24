"""A phase portrait in motion: f(z) = (z − c)(z + c)²(z − i/2) / (z − 1.6 + 0.6i) painted by the phase of its values
(sky → lilac → violet → deep), modulus lines |f| = 2^k on top. As c goes once round a circle the simple zero and
the double zero swirl about each other: the colours wind once round c, twice round −c, and backwards round the pole.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/domain_coloring.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-2.4, 2.4), (-1.35, 1.35))
a = sx.Value(0.0)


def f(z):
    c = 0.9 * np.exp(1j * a())
    return (z - c) * (z + c) ** 2 * (z - 0.5j) / (z - 1.6 + 0.6j)


sx.background(t.bg)
sx.add(lambda: sm.domain_color(P, f))
sx.wait(0.5)
sx.play(a.to(2 * np.pi), duration=8, ease="linear")
sx.wait(0.5)
sx.Anim("domain_coloring", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
