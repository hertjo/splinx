import os

from splinx import draw as sx
import splinx.math as sm

# (z^2 - a)/(z^2 + 1) with a keyed from 1 to -1 and back, natively: the two zeros (ringed) slide along the real axis,
# meet at 0 and leave along the imaginary axis; the poles at ±i (crossed) stay. Rings at every doubling of |f|.
with sx.doc("guide-maths-complex-drag", 960, 540):
    d = sm.live_domain((0, 0, 960, 540), "(z^2 - a)/(z^2 + 1)", a=1, span=4.8, marks=True, line_width=1.4)
    d.key("a", 0.4, 1.0, ease="smooth")
    d.key("a", 3.4, -1.0)
    d.key("a", 4.4, -1.0, ease="smooth")
    d.key("a", 7.4, 1.0)
    s = sx.session()
    s.ex("anim.settings", duration=8, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-complex-drag.mp4"), scale=2, audio=False)
