"""Easings: each dot runs the same 2 s with a different easing.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/easings.py (writes figs/*.mp4).
"""
from splinx import draw as sx

NAMES = ["linear", "smooth", "rush_into", "rush_from", "running_start", "double_smooth",
         "out_bounce", "out_elastic", "in_out_back", "wiggle", "there_and_back_with_pause", "lingering"]
W, H, X0, X1 = 460, 30 + 26 * len(NAMES), 170, 440
vals = [sx.Value(0) for _ in NAMES]


def row(i, name, v):
    def draw():
        y = 26 + 26 * i
        sx.poly([(X0, y), (X1, y)], stroke="#D9D6E0", width=0.8)
        sx.tex(rf"\texttt{{{name.replace('_', chr(92) + '_')}}}", X0 - 10, y + 3, 8, anchor="right")
        sx.circle(X0 + (X1 - X0) * v(), y, 6, fill="#3B5BDB" if i % 2 else "#E8862A", stroke=None)
    return draw


sx.add(*[row(i, n, v) for i, (n, v) in enumerate(zip(NAMES, vals))])
sx.wait(0.4)
sx.play(*[v.to(1, ease=n) for v, n in zip(vals, NAMES)], duration=2.2, ease="linear")
sx.wait(0.6)
sx.play(*[v.to(0, ease=n) for v, n in zip(vals, NAMES)], duration=2.2, ease="linear")
sx.wait(0.4)
sx.Anim("easings", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
