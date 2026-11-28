import os

from splinx import draw as sx
import splinx.math as sm

# The Lorenz attractor drawing itself in a 3D scene while the camera turns: one trajectory from near the origin,
# its older stretch fading, cut into pieces that take their own places in depth.
W, H = 960, 540
with sx.doc("guide-maths-flows-lorenz", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    A = sm.attractor("lorenz", orbit=14, rotate_x=-14, unit=8.0, fade=0.2, chunks=96, rate=3.0, line_width=1.3)
    s = sx.session()
    s.ex("anim.settings", duration=12.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-flows-lorenz.mp4"), scale=2, audio=False)
