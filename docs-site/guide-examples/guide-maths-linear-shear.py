import os

from splinx import draw as sx
import splinx.math as sm

# A shear of the plane, natively: one Linear Map effect with t keyed from the identity to [[1, 1], [0, 1]] and back.
# The grid slides along its horizontal lines, î stays where it is, ĵ leans over to (1, 1); the unit cell keeps its
# area (det 1) and the one eigenline, the x axis, stays put.
W, H = 960, 540
with sx.doc("guide-maths-linear-shear", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    P = sx.Plot(0, 0, W, H, (-6.4, 6.4), (-3.6, 3.6))
    L = sm.linear_plane(P, [[1, 1], [0, 1]], t=0, eigen=True, label_size=15, line_width=1.2, arrow_width=2.6)
    L.key("t", 0.6, 0.0, ease="smooth")
    L.key("t", 2.8, 1.0)
    L.key("t", 4.2, 1.0, ease="smooth")
    L.key("t", 6.4, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=7, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-shear.mp4"), scale=2, audio=False)
