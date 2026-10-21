"""Transparent video: a lower third (a bar slides in, a title is written, a ring pulses) exported with an alpha
channel, as ProRes 4444 (.mov, for video editors) and VP9 WebM (.webm, for browsers). The dark background is only
for the preview: transparent exports leave sx.background out.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/transparent.py (writes
figs/lower_third.mov and figs/lower_third.webm).
"""
from splinx import draw as sx

W, H = 480, 120

bar = lambda: sx.rect(24, 52, 300, 40, radius=6, fill="#1EAAF3", stroke=None)  # noqa: E731
accent = lambda: sx.rect(24, 52, 8, 40, fill="#ECE9FF", stroke=None)  # noqa: E731
title = lambda: sx.tex(r"\textsf{Gradient flow}", 46, 79, 17, "#08072A")  # noqa: E731
ring = lambda: sx.circle(372, 72, 18, fill=None, stroke="#9C9AE8", width=3)  # noqa: E731

sx.background("#08072A")
sx.play(sx.FadeIn(bar, shift=(-40, 0)), sx.Grow(accent, about="left"), duration=0.6)
sx.play(sx.Write(title), sx.Grow(ring), duration=1.0)
sx.play(sx.Indicate(ring, color="#1EAAF3"), duration=0.8)
sx.wait(0.6)
sx.play(sx.FadeOut(bar, shift=(-40, 0)), sx.FadeOut(title, shift=(-40, 0)), sx.FadeOut(accent), sx.Shrink(ring),
        duration=0.6)

a = sx.Anim("lower_third", W, H, fps=30)
a.mov()     # ProRes 4444 with alpha; from the app's Script panel: also its timeline
a.webm()    # VP9 with alpha
