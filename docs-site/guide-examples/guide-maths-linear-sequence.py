import os

from splinx import draw as sx
import splinx.math as sm

# Composition and inverse, step by step, natively: a shear, then a quarter turn of what is there, then both undone
# in turn (math.linearSequence with apply and inverse). The equation on the right shows each matrix; its steps are
# timed to the plane's, so the typeset matrix changes while the grid does.
W, H = 960, 540
with sx.doc("guide-maths-linear-sequence", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    P = sx.Plot(0, 0, 640, H, (-5, 5), (-4.22, 4.22))
    L = sm.linear_plane(P, label_size=15, line_width=1.2, arrow_width=2.6)
    s = sx.session()
    s.ex("math.linearSequence", id=L.id, apply=[[[1, 1], [0, 1]], [[0, -1], [1, 0]]], inverse=True, start=0.6,
         duration=1.6, hold=0.8, equation={"x": 700, "y": 286, "size": 30, "color": "#ECE9FF"})
    s.ex("anim.settings", duration=10.2, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-sequence.mp4"), scale=2, audio=False)
