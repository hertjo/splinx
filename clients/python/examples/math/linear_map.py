"""A linear map of the plane: the grid bends under [[2, 1], [1, 1]] (no holes: the preimage of the window is
covered), î and ĵ follow, the unit cell keeps area det = 1; a rotation composes on top, then a reflection flips the
orientation (the cell turns violet) and the plane goes home.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/linear_map.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P)

sx.background(t.bg)
sx.add(L)
sx.wait(0.5)
sx.play(L.to([[2, 1], [1, 1]]), duration=2.5)
sx.wait(0.6)
sx.play(L.apply([[0, -1], [1, 0]], mode="polar"), duration=1.8)   # a rigid quarter turn
sx.wait(0.4)
sx.play(L.to([[1, 0.5], [0.5, -1]]), duration=2.2)
sx.wait(0.6)
sx.play(L.reset(), duration=2.0)
sx.wait(0.5)
sx.Anim("linear_map", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
