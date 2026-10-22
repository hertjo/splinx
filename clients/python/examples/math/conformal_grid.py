"""A conformal map bends the grid but keeps its right angles: under z ↦ z^(1+u) the plane fans open along the
negative real axis and closes again at z², every right-angle mark stays square except the one at the critical
point 0, which opens to 180°. Then 1/z: lines through the pole are cut cleanly, the rest become circles.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/conformal_grid.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-2.4, 2.4), (-1.35, 1.35))
G = sm.ConformalGrid(P, domain=(-3.6, -2.4, 3.6, 2.4), marks=[0, 0.5 + 0.5j, -1 + 0.5j, 1 - 0.5j])

sx.background(t.bg)
sx.add(G)
sx.wait(0.6)
sx.play(G.to(lambda z: z**2, path=sm.power_path(2)), duration=3.0)   # the angle at 0 doubles
sx.wait(1.0)
sx.play(G.reset(), duration=1.6)
sx.play(G.to(lambda z: 1 / z), duration=3.0)                         # half way: the Joukowski map (z + 1/z)/2
sx.wait(1.0)
sx.play(G.reset(), duration=1.6)
sx.wait(0.4)
sx.Anim("conformal_grid", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
