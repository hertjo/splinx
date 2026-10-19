"""Marks on a derivation: underline, strike out, a backdrop, a blink, on a labelled complex plane.

Run from the app's Script panel to watch it on the timeline, or: python examples/geo/marks.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

P = sx.Plot(230, 20, 140, 140, (-2, 2), (-2, 2))
z = sx.Value(0.0)
plane = lambda: P.complex_plane(col="#D9D6E0", axes="#6B6878")
pt = lambda: sx.circle(*P.P([np.cos(z())], [np.sin(z())])[0], 4, fill="#E8862A", stroke=None)
a = lambda: sx.tex(r"$(a+b)^2 = a^2 + b^2$", 20, 60, 15)
b = lambda: sx.tex(r"$(a+b)^2 = a^2 + 2ab + b^2$", 20, 120, 15)
key = lambda: sx.part(b, "2ab")
bb = lambda: sx.tex(r"$(a+b)^2 = a^2 + 2ab + b^2$", 20, 120, 15, colors={"2ab": "#3B5BDB"})

sx.add(plane, pt, a)
sx.play(sx.Create(lambda: sx.cross(a)), z.to(1.5), duration=1)
sx.play(sx.Write(b), z.to(3), duration=1.5)
sx.play(sx.Create(lambda: sx.underline(b, gap=4, color="#3B5BDB")), z.to(4.5), duration=0.8)
sx.play(sx.Blink(pt, n=2), z.to(6.28), duration=1.4)
sx.wait(0.5)
sx.Anim("marks", 390, 180, fps=30).mp4()   # from the app's Script panel: also its timeline
