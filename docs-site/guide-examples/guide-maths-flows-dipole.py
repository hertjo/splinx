import os

from splinx import draw as sx
import splinx.math as sm

# The field of two charges: evenly spaced stream lines grow from their seeds, coloured from slow (violet) to fast
# (sky), then short streaks run along them from the positive charge to the negative one.
W, H = 960, 540
with sx.doc("guide-maths-flows-dipole", W, H):
    P = sx.Plot(0, 0, W, H, (-3.2, 3.2), (-1.8, 1.8))
    V = sm.vector_field(P, preset="dipole", nullclines=False, separatrices=False, points=False, streaks=True,
                        spacing=13, arrow_gap=120, draw=0.0, line_width=1.2)
    V.key("draw", 0.3, 0.0, ease="smooth")
    V.key("draw", 2.8, 1.0)
    V.expression("phase", "max(0, t - 2.8) * 70")
    s = sx.session()
    s.ex("anim.settings", duration=7.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-flows-dipole.mp4"), scale=2, audio=False)
