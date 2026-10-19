"""Swap and Cycle trade places on arcs, Type writes a line behind a caret, ChangeSpeed slows a dot mid-way.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/swap_type_speed.py (writes figs/*.mp4).
"""
from splinx import draw as sx

a = lambda: sx.tex(r"$a$", 60, 60, 28, anchor="center", color="#3B5BDB")
plus = lambda: sx.tex(r"$+$", 100, 60, 28, anchor="center")
b = lambda: sx.tex(r"$b$", 140, 60, 28, anchor="center", color="#E8862A")
cols = ["#3B5BDB", "#E8862A", "#0500B5", "#1B2A4A"]
ring = [(lambda k=k: sx.circle(290 + 40 * [0, 1, 0, -1][k], 55 + 40 * [-1, 0, 1, 0][k], 9, fill=cols[k], stroke=None))
        for k in range(4)]
line = lambda: sx.tex(r"\textsf{typed one glyph at a time}", 30, 150, 14)
x = sx.Value(30.0)
dot = lambda: sx.circle(x(), 185, 6, fill="#E8862A", stroke=None)
track = lambda: sx.poly([(30, 185), (350, 185)], stroke="#D9D6E0", width=1)

sx.add(a, plus, b, *ring, track, dot)
sx.play(sx.Swap(a, b), sx.Cycle(*ring), duration=1.4)
sx.play(sx.Type(line), duration=1.6)
sx.play(sx.ChangeSpeed(x.to(350), {0: 1, 0.45: 0.05, 0.55: 0.05, 1: 1}), duration=2)
sx.play(sx.Swap(a, b), sx.Cycle(*ring), x.to(30), duration=1.2)
sx.Anim("swap", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
