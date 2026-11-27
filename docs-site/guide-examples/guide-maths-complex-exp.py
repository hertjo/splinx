import math
import os

from splinx import draw as sx
import splinx.math as sm

# The strip -1 <= x <= 1, -π <= y <= π as a grid, bent by exp(z) as t goes from 0 to 1 and back, natively: one Conformal
# Map effect with t keyed. Horizontal lines (violet) become rays from 0, vertical lines (sky) circles round it, the
# strip an annulus from 1/e to e; every crossing stays a right angle.
W, H = 960, 540
k = 75.0                                   # pt per unit
w, h = 2 * k, 2 * math.pi * k
with sx.doc("guide-maths-complex-exp", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    g = sm.conformal_grid((W / 2 - w / 2, H / 2 - h / 2, w, h), "exp(z)", span=2, step=math.pi / 8, minor=1, t=0,
                          clip=False, line_width=1.3)
    g.key("t", 0.6, 0.0, ease="smooth")
    g.key("t", 3.6, 1.0)
    g.key("t", 5.2, 1.0, ease="smooth")
    g.key("t", 7.6, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=8.2, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-complex-exp.mp4"), scale=2, audio=False)
