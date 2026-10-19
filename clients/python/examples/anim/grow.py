"""Grow, GrowArrow, SpinIn and Shrink.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/grow.py (writes figs/*.mp4).
"""
from splinx import draw as sx

dot = lambda: sx.circle(60, 70, 30, fill="#3B5BDB", stroke=None)
bar = lambda: sx.rect(120, 40, 90, 60, radius=8, fill="#E8862A", stroke=None)
star = lambda: sx.poly([(300 + 40 * c, 70 + 40 * s) for c, s in
                        [(0, -1), (0.22, -0.31), (0.95, -0.31), (0.36, 0.12), (0.59, 0.81), (0, 0.38),
                         (-0.59, 0.81), (-0.36, 0.12), (-0.95, -0.31), (-0.22, -0.31)]], closed=True,
                       fill="#0500B5", stroke=None)
arrow = lambda: sx.arrow((40, 160), (330, 160), col="#1B2A4A", w=2, head=10)

sx.play(sx.Grow(dot), duration=0.8)
sx.play(sx.Grow(bar, about="left"), duration=0.8)
sx.play(sx.SpinIn(star), duration=1)
sx.play(sx.GrowArrow(arrow), duration=1)
sx.wait(0.7)
sx.play(sx.Shrink(dot), sx.Shrink(bar, about="bottom right"), sx.Shrink(star, angle=180), sx.Shrink(arrow, about="right"),
        duration=1, lag=0.2)
sx.wait(0.3)
sx.Anim("grow", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
