"""Integrals two ways. Darboux sums: the upper rectangles (violet, the sup on each cell) and the lower ones (sky, the
inf) close in on the area as every cell splits in two, L rising and U falling. Then the fundamental theorem: the
signed area from 0 to x (sky above the axis, violet below) is traced as F(x) on the right, whose tangent (lilac)
always has slope f(x).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/ftc_darboux.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
R = sx.Plot(30, 24, 420, 216, (-0.2, 3.4), (-0.15, 1.4))
P = sx.Plot(16, 30, 220, 196, (-0.2, 6.6), (-1.4, 1.4))
Q = sx.Plot(256, 30, 210, 196, (-0.2, 6.6), (-0.4, 3.4))


def g(x):
    return 0.5 + 0.35 * np.sin(2 * x) + 0.1 * x


def f(x):
    return np.sin(x) + 0.25


def axes(*plots):
    def draw():
        for p in plots:
            segs = [[(p.X(p.xa), p.Y(0)), (p.X(p.xb), p.Y(0))]]
            if p is not R:
                segs.append([(p.X(0), p.Y(p.ya)), (p.X(0), p.Y(p.yb))])
            sx.multi(segs, stroke=t.major, width=0.8)
    return draw


D = sm.Darboux(R, g, 0.0, 3.2, n=2)
acc = sm.Accumulation(P, f, a=0.0, panel=Q)
first, second = axes(R), axes(P, Q)

sx.background(t.bg)
sx.add(first, D)
sx.wait(0.6)
for _ in range(5):
    sx.play(D.refine(), duration=1.0)
    sx.wait(0.3)
sx.wait(0.6)
sx.play(sx.FadeOut(D), sx.FadeOut(first), duration=0.6)
sx.play(sx.FadeIn(second), sx.FadeIn(acc), duration=0.6)
sx.play(acc.sweep(6.4), duration=6.0, ease="linear")
sx.wait(1.0)
sx.Anim("ftc_darboux", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
