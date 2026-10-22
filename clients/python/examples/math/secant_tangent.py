"""Secant to tangent, then ε and δ. The secant through x and x + h (violet) turns into the tangent (sky) as h
shrinks, its slope Δy/Δx becoming f′(x); the point slides along with the tangent. Then the limit of a parabola:
as ε shrinks the δ it allows follows (computed, not guessed), and a lens zooms in so the bands keep their size
while the graph straightens into its tangent.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/secant_tangent.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(24, 18, 432, 234, (-1.0, 3.6), (-0.6, 3.0))


def f(x):
    return 0.35 * x**3 - 1.1 * x**2 + 0.9 * x + 1.0


def g(x):
    return 0.5 * x**2 + 0.4


def axes():
    sx.multi([[(P.X(P.xa), P.Y(0)), (P.X(P.xb), P.Y(0))], [(P.X(0), P.Y(P.ya)), (P.X(0), P.Y(P.yb))]],
             stroke=t.major, width=0.8)


tg = sm.Tangent(P, f, x=0.6, h=2.2)
sx.background(t.bg)
sx.add(axes, tg)
sx.wait(0.5)
sx.play(tg.approach(0.0), duration=3.0)
sx.wait(0.4)
sx.play(tg.move(2.6), duration=2.5)
sx.wait(0.4)
sx.play(sx.FadeOut(tg), duration=0.5)

ed = sm.EpsilonDelta(P, g, a=1.2, eps=0.6)
lens = ed.lens((300, 150, 150, 92), shown=False)
sx.add(ed, lens)
sx.wait(0.4)
sx.play(ed.shrink(0.25), duration=1.5)
sx.play(lens.show(), duration=0.8)
sx.play(ed.shrink(0.02), duration=3.5)
sx.wait(1.0)
sx.Anim("secant_tangent", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
