import os

from splinx import draw as sx
import splinx.math as sm

# Comets carried by a vortex that drains into its centre: 6000 particles over faint stream lines, each born at a
# seeded place, so every frame is the same each time it is drawn.
W, H = 960, 540
with sx.doc("guide-maths-flows-vortex", W, H):
    P = sx.Plot(0, 0, W, H, (-3.2, 3.2), (-1.8, 1.8))
    V = sm.vector_field(P, preset="vortex", nullclines=False, separatrices=False, arrows=False, spacing=20,
                        line_width=0.6)
    sm.flow_particles(over=V, count=6000, life=4.0, trail=0.5, size=1.0, tail_width=1.2, blend="add")
    s = sx.session()
    s.ex("anim.settings", duration=8.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-flows-vortex.mp4"), scale=2, audio=False)
