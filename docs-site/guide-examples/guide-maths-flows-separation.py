import os

from splinx import draw as sx
import splinx.math as sm

# Two Lorenz trajectories that start 1e-9 apart: one curve for most of the clip, then two (left); their distance on
# a log scale against time, rising along the dashed line of the Lyapunov exponent until it levels off (right).
W, H = 960, 540
with sx.doc("guide-maths-flows-separation", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    s = sx.session()
    sm.attractor("lorenz", pair=1e-9, start=(-8.0, 7.0, 27.0), origin=(250, 270), unit=6.5, fade=0.25, trail=6.0,
                 rotate_x=-14, rotate_z=20, line_width=1.3, rate=2.0)
    sm.separation_plot((560, 130, 360, 260), delta=(1e-9, 0, 0), t1=30, label_size=11, rate=2.0)
    s.ex("anim.settings", duration=15.5, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-flows-separation.mp4"), scale=2, audio=False)
