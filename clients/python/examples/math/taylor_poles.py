"""Taylor polynomials of 1/(1 + x²) that fail beyond |x| = 1. On the real line nothing explains it: the function is
smooth everywhere. The complex plane does (right): the poles at ±i sit on the unit circle, so the series converges
only in the disc |z| < 1; inside it the colouring of T_n settles to f's, outside it swirls ever faster. The equation
follows along, its terms joining by matching glyphs.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/taylor_poles.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(14, 22, 292, 200, (-2.2, 2.2), (-0.6, 1.6))
Q = sx.Plot(322, 58, 146, 146, (-2.0, 2.0), (-2.0, 2.0))


def f(x):
    return 1 / (1 + x**2)


ts = sm.TaylorSeries(P, f, a=0.0, order=0, poles=[1j, -1j])
disc = sm.PowerSeriesDisc(Q, f, series=ts, poles=[1j, -1j])


def axes():
    sx.multi([[(P.X(P.xa), P.Y(0)), (P.X(P.xb), P.Y(0))], [(P.X(0), P.Y(P.ya)), (P.X(0), P.Y(P.yb))]],
             stroke=t.major, width=0.8)


def eq(n):
    def draw():
        sx.tex(rf"$T_{{{n}}}(x) = {ts.tex(n, terms=5)}$", 14, 252, 11, t.ink)
    return draw


orders = (0, 2, 4, 6, 8, 12, 20, 30)
eqs = {n: eq(n) for n in orders}   # one drawing per order: a transform replaces the one on screen
sx.background(t.bg)
sx.add(axes, ts, disc, eqs[0])
sx.wait(0.6)
for prev, n in zip(orders, orders[1:]):
    sx.play(ts.to(n), sx.TransformMatchingTex(eqs[prev], eqs[n]), duration=1.1)
    sx.wait(0.35)
sx.wait(1.2)
sx.Anim("taylor_poles", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
