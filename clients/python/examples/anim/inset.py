"""A magnifying inset: a point traces a curve with fine detail; the inset shows the detail enlarged.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/inset.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 1500)
X = 110 + 80 * np.cos(t) + 6 * np.cos(17 * t)
Y = 105 + 80 * np.sin(t) + 6 * np.sin(17 * t)
s = sx.Value(0.0)
curve = lambda: sx.poly(np.c_[X, Y], stroke="#0500B5", width=1.0)


def dot():
    k = int(s() * (len(t) - 1))
    sx.poly(np.c_[X[: k + 1], Y[: k + 1]], stroke="#E8862A", width=1.6)
    sx.circle(X[k], Y[k], 2.5, fill="#E8862A", stroke=None)


sx.add(curve, dot)
sx.play(sx.Create(curve), duration=1)
sx.inset((165, 45, 205, 85), (240, 30, 130, 130))
sx.play(s.to(1), duration=6, ease="linear")
sx.Anim("inset", 380, 210, fps=30).mp4()   # from the app's Script panel: also its timeline
