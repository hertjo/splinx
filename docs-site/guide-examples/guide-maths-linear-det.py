import os

from splinx import draw as sx
import splinx.math as sm

# The determinant through 0, natively: from I to M = [[1, 1.5], [1, 0.5]] (det -1) on the straight path. The unit cell
# (sky) flattens to a segment at t = 2/3, where det = 0, and opens again violet: the plane has been turned over, and
# the arrow in the cell now turns clockwise. The readout follows det.
W, H = 960, 540
with sx.doc("guide-maths-linear-det", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    P = sx.Plot(0, 0, W, H, (-4.6, 6.0), (-2.4, 3.56))
    L = sm.linear_plane(P, [[1, 1.5], [1, 0.5]], t=0, path="linear", orientation=True, label_size=18,
                        line_width=1.2, arrow_width=2.8)
    L.key("t", 0.6, 0.0, ease="smooth")
    L.key("t", 3.6, 1.0)
    L.key("t", 5.0, 1.0, ease="smooth")
    L.key("t", 8.0, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=8.6, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-det.mp4"), scale=2, audio=False)
