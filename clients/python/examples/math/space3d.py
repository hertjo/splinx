"""A linear map of space: the unit cube shears into a parallelepiped (volume det = 1), stretches, then a reflection
turns it inside out (det passes 0 and the cube turns violet) while the camera swings round.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/space3d.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
S = sm.LinearSpace3D(0, 0, W, H, n=2, det=(16, 26), size=12)

sx.background(t.bg)
sx.add(S)
sx.wait(0.4)
sx.play(S.to([[1, 0.8, 0], [0, 1, 0], [0, 0, 1]]), duration=2.0)
sx.wait(0.4)
sx.play(S.apply([[1, 0, 0], [0, 1.4, 0.3], [0, 0, 0.8]]), S.turn(az=-25), duration=2.0)
sx.wait(0.4)
sx.play(S.apply([[1, 0, 0], [0, 1, 0], [0, 0, -1]], mode="linear"), S.turn(az=10, el=28), duration=2.5)
sx.wait(0.6)
sx.play(S.reset(), S.turn(az=-55, el=22), duration=2.2)
sx.wait(0.4)
sx.Anim("space3d", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
