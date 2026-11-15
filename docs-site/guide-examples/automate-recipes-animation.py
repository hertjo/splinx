import numpy as np
from splinx import draw as sx

x = np.linspace(0, 1, 200)


def scene(t):
    """Heat spreading along a rod: the first three Fourier modes decaying at their own rates."""
    u = sum(np.exp(-(k * np.pi) ** 2 * 0.08 * t) * np.sin(k * np.pi * x) / k for k in (1, 3, 5))
    P = sx.Plot(40, 20, 340, 130, (0, 1), (0, 1.1))
    P.frame(xt=[(0, "0"), (0.5, "0.5"), (1, "1")], yt=[(0, "0"), (1, "1")], grid=False)
    P.area(x, 0 * x, u, "#E8590C", op=20)
    P.line(x, u, col="#E8590C", w=1.8)
    sx.text(f"t = {2 * t:.1f} s", 370, 30, 10, color="#16143C", anchor="right")


anim = sx.Anim("automate-recipes-animation", 400, 175, scene=scene, duration=4, fps=24)
anim.mp4(scale=2)            # an MP4 at twice the size in points: 800 x 350 px
