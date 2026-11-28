import os

from splinx import draw as sx
import splinx.math as sm

# The damped pendulum's phase portrait: stream lines by speed, dashed nullclines, stable spirals (filled) and saddles
# (crossed) with their eigenvectors and separatrices; two trajectories grow, then the damping is keyed to 0 and the
# spirals open into centres.
W, H = 960, 540
with sx.doc("guide-maths-flows-portrait", W, H):
    P = sx.Plot(0, 0, W, H, (-7.5, 7.5), (-4.22, 4.22))
    V = sm.vector_field(P, preset="pendulum", eigen=True, trajectories=[(-6.0, 2.9), (0.4, 3.2)], duration=24,
                        spacing=17, line_width=1.2)
    V.grow("Trajectory 1", at=0.5, duration=3.0)
    V.grow("Trajectory 2", at=1.0, duration=3.0)
    V.key("damping", 4.5, 0.25, ease="smooth")
    V.key("damping", 7.0, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=8.5, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-flows-portrait.mp4"), scale=2, audio=False)
