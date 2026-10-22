"""A contour integral traced. Walking the circle round the pole at i, the
partial integral I(s) (right, the plane of values) runs from 0 to 2πi·Res = π e^{i}. Then the circle slides down:
nothing changes until it sweeps over i (I jumps by −2πi·Res, to 0), then over −i (to −π e^{−i}).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/contour_integral.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(12, 15, 270, 240, (-2.25, 2.25), (-2.0, 2.0))
Q = sx.Plot(300, 55, 168, 160, (-4.2, 4.2), (-2.0, 6.0))


def f(z):
    return np.exp(z) / (z**2 + 1)


def circle(tt, lam):
    c = 1j * (1 - 2.2 * lam)
    return c + 0.7 * np.exp(2j * np.pi * np.asarray(tt, float))


circle.d = lambda tt, lam: 1.4j * np.pi * np.exp(2j * np.pi * np.asarray(tt, float))
C = sm.ContourIntegral(P, f, circle, panel=Q, poles=[1j, -1j], family=True)


def backdrop():
    sm.domain_color(P, f, brightness=0.7, strength=0.45)
    sx.rect(Q.x0, Q.y0, Q.w, Q.h, fill=t.panel, stroke=t.ghost, width=0.8)


sx.background(t.bg)
sx.add(backdrop, C)
sx.wait(0.6)
sx.play(C.trace(), duration=3.5)
sx.wait(1.0)
sx.play(C.deform(1.0), duration=6.0, ease="linear")
sx.wait(1.0)
sx.Anim("contour_integral", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
