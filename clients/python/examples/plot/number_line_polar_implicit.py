"""A number line with a riding dot, a polar grid with a rose, and an implicit curve that changes shape.

Run from the app's Script panel to watch it on the timeline, or: python examples/plot/number_line_polar_implicit.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

x = sx.Value(-2.0)
c = sx.Value(-0.6)
L = sx.NumberLine(20, 190, 340, (-3, 3), step=1, tip=True)
P = sx.Plot(20, 15, 150, 150, (-1.2, 1.2), (-1.2, 1.2))
Q = sx.Plot(210, 15, 150, 150, (-2, 2), (-2, 2))
t = np.linspace(0, 2 * np.pi, 600)
rose = lambda: P.line(np.cos(3 * t) * np.cos(t), np.cos(3 * t) * np.sin(t), "#0500B5", 1.6)
dot = lambda: sx.circle(*L.n2p(x()), 5, fill="#E8862A", stroke=None)
tag = lambda: sx.decimal(x(), *(L.n2p(x()) + [0, -10]), 9, digits=2, anchor="center")
grid = lambda: Q.plane(0.5, 0.5, col="#D9D6E0", w=0.5)
curve = lambda: Q.implicit(lambda X, Y: Y ** 2 - X ** 3 + X - c(), col="#3B5BDB", w=1.8, n=120)
label = lambda: sx.decimal(c(), 360, 30, 9, digits=2, prefix=r"$y^2 = x^3 - x + $", anchor="right")

sx.add(L, lambda: P.polar(rings=3, spokes=12), grid)
sx.play(sx.Create(rose), duration=1.5)
sx.add(dot, tag, curve, label)
sx.play(x.to(2.5), c.to(0.8), duration=3)
sx.play(x.to(-2.0), c.to(-0.6), duration=2)
sx.Anim("axes", 380, 215, fps=30).mp4()   # from the app's Script panel: also its timeline
