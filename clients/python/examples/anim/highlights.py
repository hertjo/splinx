"""Highlights: a passing flash, a wiggle, a burst, broadcast rings, a spotlight and a circled formula.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/highlights.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 300)
curve = lambda: sx.poly(np.c_[30 + 120 * t / (2 * np.pi), 70 - 35 * np.sin(2 * t)], stroke="#0500B5", width=2)
box = lambda: sx.rect(200, 40, 60, 60, radius=6, fill="#B9C3F7", stroke="#3B5BDB", width=1.5)
dot = lambda: sx.circle(320, 70, 8, fill="#E8862A", stroke=None)
eq = lambda: sx.tex(r"$\nabla \cdot E = \rho / \varepsilon_0$", 190, 170, 20, anchor="center")

sx.add(curve, box, dot, eq)
sx.wait(0.3)
sx.play(sx.PassingFlash(curve, color="#E8862A", width=4), duration=1.2)
sx.play(sx.Wiggle(box), duration=1)
sx.play(sx.Flash(dot, n=12, radius=26), duration=0.7)
sx.play(sx.Broadcast(dot, radius=50), duration=1.4)
sx.play(sx.FocusOn(eq), duration=0.9)
sx.play(sx.Circumscribe(eq, shape="circle", color="#E8862A"), duration=1.3)
sx.wait(0.3)
sx.Anim("highlights", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
