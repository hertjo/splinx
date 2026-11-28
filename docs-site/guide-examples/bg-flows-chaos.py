import math

import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. Two Lorenz trajectories from (−8, 7, 27) and a start 1e-9 further along x: their x against t on
# top (one curve until about t = 20, then two), and below, on the same time axis, log10 of the distance between such
# pairs for three offsets (1e-12, 1e-9, 1e-6): parallel lines of slope λ / ln 10 with λ ≈ 0.906, levelling off at
# the attractor's size.
INK, DIM, FAINT, SKY, CORAL, VIOLET, LILAC, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#F07F67", "#6B67EE", "#8C88F0", "#E8590C"
T1 = 30.0
X0, W = 110, 740
X = lambda t: X0 + t / T1 * W

with sx.doc("bg-flows-chaos", 900, 440):
    start = (-8.0, 7.0, 27.0)
    ta, a = sm.field_integrate(preset="lorenz", start=start, t1=T1, dt=0.005, every=4)
    tb, b = sm.field_integrate(preset="lorenz", start=(start[0] + 1e-9, start[1], start[2]), t1=T1, dt=0.005, every=4)
    top, hh = 24, 140
    Yx = lambda v: top + hh / 2 - v / 20.0 * hh / 2
    for v in (-20, 0, 20):
        sx.line(X0, Yx(v), X0 + W, Yx(v), stroke=DIM if v == 0 else FAINT, width=0.8 if v == 0 else 0.6)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 8, Yx(v), 11, DIM, anchor="right", valign="middle")
    sx.poly([(X(t), Yx(v)) for t, v in zip(tb, b[:, 0])], stroke=CORAL, width=1.6, fill=None)
    sx.poly([(X(t), Yx(v)) for t, v in zip(ta, a[:, 0])], stroke=SKY, width=1.6, fill=None)
    sx.text("x", X0 - 50, top + hh / 2, 12, INK, anchor="right", valign="middle")
    sx.text("A", X0 + W + 8, Yx(a[-1, 0]), 11, SKY, valign="middle")
    sx.text("B", X0 + W + 8, Yx(b[-1, 0]), 11, CORAL, valign="middle")
    top2, h2 = 200, 190
    lo, hi = -13.0, 3.0
    Y = lambda v: top2 + h2 - (min(max(v, lo), hi) - lo) / (hi - lo) * h2
    for k in (-12, -9, -6, -3, 0):
        sx.line(X0, Y(k), X0 + W, Y(k), stroke=FAINT, width=0.6)
        sx.text(f"1e{k}", X0 - 8, Y(k), 11, DIM, anchor="right", valign="middle")
    lam = None
    for delta, col in ((1e-12, LILAC), (1e-9, VIOLET), (1e-6, SKY)):
        r = sm.separation("lorenz", delta=(delta, 0, 0), t1=T1, start=start)
        lam = r["lyapunov"]
        pts = [(X(t), Y(v)) for t, v in zip(r["t"], r["log10"]) if v is not None]
        sx.poly(pts, stroke=col, width=1.8, fill=None)
        k = (1e-12, 1e-9, 1e-6).index(delta)
        lx = X0 + 10 + k * 110
        sx.line(lx, Y(2.45), lx + 22, Y(2.45), stroke=col, width=2.0)
        sx.text(f"{delta:.0e}".replace("e-", "e−"), lx + 28, Y(2.45), 11, col, valign="middle")
    slope = lam / math.log(10)
    y0 = -9.0
    t_end = min(T1, (1.5 - y0) / slope)
    sx.line(X(0), Y(y0), X(t_end), Y(y0 + slope * t_end), stroke=ORANGE, width=1.0, dash=[4, 3])
    lx = X0 + 10 + 3 * 110
    sx.line(lx, Y(2.45), lx + 22, Y(2.45), stroke=ORANGE, width=1.0, dash=[4, 3])
    sx.text(f"λ = {lam:.2f}", lx + 28, Y(2.45), 11, ORANGE, valign="middle")
    sx.text("distance", X0 - 50, top2 + h2 / 2, 12, INK, anchor="right", valign="middle")
    for v in range(0, 31, 5):
        sx.line(X(v), top2 + h2, X(v), top2 + h2 + 4, stroke=INK, width=0.8)
        sx.text(f"{v}", X(v), top2 + h2 + 16, 11, DIM, anchor="center")
        sx.line(X(v), top + hh, X(v), top2, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 10, top2 + h2 + 4, 12, INK)
