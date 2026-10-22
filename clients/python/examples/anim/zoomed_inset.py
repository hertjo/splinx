"""A zoomed inset that moves: a Koch snowflake, a dot running round it and a line of tiny print. The inset's
window grows out of its region, the region pans and zooms in on the dot, then on the print, the window slides
across, and it shrinks back into the region. The inset draws the shapes themselves again (cut to the window),
so every zoom is sharp.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/zoomed_inset.py
(writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

W, H = 480, 270
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"


def koch(P, n):
    for _ in range(n):
        out = []
        for a, b in zip(P, np.roll(P, -1, 0)):
            d = (b - a) / 3
            peak = a + 1.5 * d + np.array([d[1], -d[0]]) * np.sqrt(3) / 2
            out += [a, a + d, peak, a + 2 * d]
        P = np.array(out)
    return P


ang = np.radians(90 + np.arange(3) * 120)
flake = koch(np.c_[140 + 100 * np.cos(ang), 145 - 100 * np.sin(ang)][::-1], 4)
s = sx.Value(0.0)

shape = lambda: sx.poly(flake, closed=True, fill="#14123F", stroke=SOFT, width=0.8)  # noqa: E731
note = lambda: sx.text("small print, sharp at any zoom", 140, 150, 2.6, LILAC, anchor="center")  # noqa: E731


def runner():
    k = int(s() * (len(flake) - 1))
    sx.poly(flake[: k + 1], stroke=SKY, width=1.2)
    sx.circle(*flake[k], 2.2, fill=SKY, stroke=None)


sx.background(BG)
sx.add(lambda: sx.text("zoomed inset", 300, 44, 16, INK, weight="semibold"))
sx.play(sx.Create(shape), duration=1.4)
sx.add(note, runner)
z = sx.inset((60, 60, 100, 100), (300, 64, 160, 160), shown=False)
sx.play(z.show(), s.to(0.1), duration=1.2)
sx.play(z.move(tuple(flake[int(0.35 * (len(flake) - 1))])), z.zoom(6), s.to(0.35), duration=2.2)
sx.play(z.move((140, 149)), z.zoom(14), s.to(0.55), duration=2.0)
sx.wait(0.6)
sx.play(z.window_to((300, 150, 150, 100)), z.zoom(3), z.move((140, 140)), s.to(0.8), duration=1.8)
sx.play(z.hide(), s.to(1.0), duration=1.0)
sx.wait(0.5)
sx.Anim("zoomed_inset", W, H, fps=30).mp4(bg=BG)   # from the app's Script panel: also its timeline
