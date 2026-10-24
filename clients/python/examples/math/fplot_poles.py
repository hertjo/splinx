"""Adaptive function plots with clean cuts: tan x, 1/x and sin(1/x), drawn left to right on the dark palette.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/fplot_poles.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(30, 30, 420, 210, (-6, 6), (-4, 4))
reveal = sx.Value(0.0)


def axes():
    sx.multi([[(P.X(-6), P.Y(0)), (P.X(6), P.Y(0))], [(P.X(0), P.Y(-4)), (P.X(0), P.Y(4))]], stroke=t.major, width=0.8)


def curve(f, color, label, at):
    def draw():
        b = -6 + 12 * reveal()
        if b > -5.99:
            sm.fplot(P, f, -6, b, color=color, width=1.6)
        sx.tex(label, P.X(at[0]), P.Y(at[1]), 11, color, anchor="center")
    return draw


tan = curve(np.tan, t.sky, r"$\tan x$", (-4.9, 3.3))
inv = curve(lambda x: 1 / x, t.violet, r"$1/x$", (4.6, 1.4))
osc = curve(lambda x: np.sin(1 / x), t.lilac, r"$\sin(1/x)$", (3.2, -1.6))

sx.background(t.bg)
sx.add(axes)
for c in (tan, inv, osc):
    sx.add(c)
    sx.play(reveal.to(1.0), duration=2.2, ease="linear")
    sx.wait(0.4)
    sx.play(sx.FadeOut(c), reveal.to(0.0), duration=0.5)
sx.add(tan, inv, osc)
sx.play(reveal.to(1.0), duration=2.0)
sx.wait(1.0)
sx.Anim("fplot_poles", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
