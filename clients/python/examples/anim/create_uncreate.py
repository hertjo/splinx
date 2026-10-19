"""Create, Uncreate, Write and Unwrite.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/create_uncreate.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 400)


def shapes():
    sx.circle(70, 80, 40, fill="#B9C3F7", stroke="#3B5BDB", width=2)
    sx.rect(140, 40, 80, 80, radius=10, fill="#F6D58A", stroke="#E8862A", width=2)
    sx.poly(np.c_[300 + 45 * np.cos(3 * t) * np.cos(t), 80 + 45 * np.cos(3 * t) * np.sin(t)],
            stroke="#0500B5", width=2)


title = lambda: sx.tex(r"$e^{i\pi} + 1 = 0$", 190, 175, 26, anchor="center")

sx.play(sx.Create(shapes, lag=0.4), duration=2)
sx.play(sx.Write(title), duration=1.5)
sx.wait(0.8)
sx.play(sx.Unwrite(title), duration=1)
sx.play(sx.Uncreate(shapes), duration=1.5)
sx.wait(0.3)
sx.Anim("create", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
