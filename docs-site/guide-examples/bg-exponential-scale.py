import math

import numpy as np
from splinx import draw as sx
from splinx.anim import keys

# A zoom from 1× to 8× over two seconds, keyed linearly, then made exponential by the engine (anim.exponentialScale).
# Panel a: the scale (the engine's keys as dots); panel b: the relative rate d(ln s)/dt, what the eye reads as the
# speed of a zoom, from the engine's values by finite differences.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
T, S1 = 2.0, 8.0

with sx.doc("bg-exponential-scale", 760, 330):
    lin = sx.rect(-500, 0, 10, 10, fill=None, stroke=None)
    exp = sx.rect(-500, 40, 10, 10, fill=None, stroke=None)
    for o in (lin, exp):
        keys.key(o, "scale", 0, 1, ease="linear")
        keys.key(o, "scale", T, S1)
    r = keys.exponential_scale(exp)
    knots = [(k["t"], k["value"]) for k in keys.listing(exp)["tracks"][0]["keys"]]
    ts = np.linspace(0, T, 401)
    sl = np.array([keys.value_at(lin, "scale", t) for t in ts])
    se = np.array([keys.value_at(exp, "scale", t) for t in ts])

    # ---- a: the scale over time ----
    sx.text("a", 20, 24, 14, INK, weight="bold")
    A = sx.Plot(70, 40, 270, 230, (0, T), (0, 8.4))
    A.frame(xt=[(k, f"${k:g}$") for k in (0, 0.5, 1, 1.5, 2)], yt=[(v, f"${v}$") for v in (1, 2, 4, 6, 8)],
            xl="$t$ (s)", yl="scale", size=9)
    A.line(ts, sl, DIM, 1.4)
    A.line(ts, se, BLUE, 1.6)
    for t, v in knots:
        sx.circle(float(A.X(t)), float(A.Y(v)), 2.2, fill=BLUE, stroke=None)
    sx.text("linear keys", float(A.X(0.95)), float(A.Y(4.9)), 9.5, DIM, anchor="right", bg="#FFFFFF")
    sx.text(f"exponential: {r['keys']} linear keys", float(A.X(1.05)), float(A.Y(1.6)), 9.5, BLUE, bg="#FFFFFF")

    # ---- b: the zoom's speed as the eye sees it ----
    sx.text("b", 400, 24, 14, INK, weight="bold")
    B = sx.Plot(450, 40, 270, 230, (0, T), (0, 3.8))
    B.frame(xt=[(k, f"${k:g}$") for k in (0, 0.5, 1, 1.5, 2)], yt=[(v, f"${v}$") for v in (0, 1, 2, 3)],
            xl="$t$ (s)", yl=r"$\mathrm{d}\ln s / \mathrm{d}t$ (1/s)", size=9)
    rate = lambda s: np.gradient(np.log(s), ts)
    B.line(ts[2:-2], rate(sl)[2:-2], DIM, 1.4)
    B.line(ts[2:-2], rate(se)[2:-2], BLUE, 1.6)
    sx.tex(r"linear: $\dfrac{7}{1 + 3.5\,t}$, slowing down", float(B.X(0.55)), float(B.Y(2.5)), 9.5, DIM, bg="#FFFFFF")
    sx.tex(rf"exponential: $\ln 8 / 2 = {math.log(S1) / T:.2f}$, steady", float(B.X(0.62)), float(B.Y(1.45)), 9.5, BLUE, bg="#FFFFFF")
