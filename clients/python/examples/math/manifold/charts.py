"""Two stereographic charts of the sphere side by side: each window shows its own grid and the other chart's grid
bent by the transition map x ↦ x/|x|². A point and a small square cell travel in the north chart; the image cell in
the south chart is turned inside out (the Jacobian −1/|x|⁴ is negative), and it swells and shrinks with |x|.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/charts.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
A = mf.Atlas([mf.stereographic(1, color=t.sky), mf.stereographic(-1, color=t.violet)])
PA = sx.Plot(20, 25, 210, 210, (-2.2, 2.2), (-2.2, 2.2))
PB = sx.Plot(250, 25, 210, 210, (-2.2, 2.2), (-2.2, 2.2))
cp = mf.ChartPair(PA, PB, A, 0, 1, point=(1.4, 0.2), cell=0.28)
readout = lambda: sx.tex(rf"$\det D(\varphi_S\circ\varphi_N^{{-1}}) = {cp.det():.2f}$", 240, 258, 10, t.ink,  # noqa: E731
                         "center")

sx.background(t.bg)
sx.add(cp, readout)
for k in range(1, 7):
    a = 0.2 + k * np.pi / 3
    r = 1.4 if k % 2 else 0.75
    sx.play(cp.move((r * np.cos(a), r * np.sin(a))), duration=1.2, ease="in_out")
sx.wait(0.6)
sx.Anim("charts", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
