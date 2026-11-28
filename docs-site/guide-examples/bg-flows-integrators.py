import math

import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. Left: the van der Pol oscillator (μ = 5) integrated by adaptive RK45 at tol 1e-8: x against t on
# top, the accepted step sizes below on a log scale, on the same time axis: steps shrink where x turns fast.
# Right: RK4's error after one period of x'' = −x against the step h, on log axes: a line of slope 4.
INK, DIM, FAINT, SKY, VIOLET, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#E8590C"

with sx.doc("bg-flows-integrators", 960, 420):
    t, pts = sm.field_integrate("[y, mu*(1 - x^2)*y - x]", (2.0, 0.0), t1=24.0, method="rk45", tol=1e-8, mu=5.0)
    h = np.diff(t)
    X0, W = 80, 500
    X = lambda v: X0 + v / 24.0 * W
    # x(t)
    top, hh = 30, 140
    Yx = lambda v: top + hh / 2 - v / 2.4 * hh / 2
    for v in (-2, 0, 2):
        sx.line(X0, Yx(v), X0 + W, Yx(v), stroke=DIM if v == 0 else FAINT, width=0.8 if v == 0 else 0.6)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 8, Yx(v), 11, DIM, anchor="right", valign="middle")
    sx.poly([(X(a), Yx(b)) for a, b in zip(t, pts[:, 0])], stroke=SKY, width=2.0, fill=None)
    sx.text("x", X0 - 44, top + hh / 2, 12, INK, anchor="right", valign="middle")
    # step sizes
    top2, h2 = 200, 150
    lo, hi = -3.0, 0.0
    Yh = lambda v: top2 + h2 - (math.log10(v) - lo) / (hi - lo) * h2
    for k in (-3, -2, -1, 0):
        sx.line(X0, Yh(10.0 ** k), X0 + W, Yh(10.0 ** k), stroke=FAINT, width=0.6)
        sx.text(f"1e{k}", X0 - 8, Yh(10.0 ** k), 11, DIM, anchor="right", valign="middle")
    sx.poly([(X(a), Yh(min(max(b, 1e-3), 1.0))) for a, b in zip(t[1:], h)], stroke=VIOLET, width=1.6, fill=None)
    sx.text("step", X0 - 44, top2 + h2 / 2, 12, INK, anchor="right", valign="middle")
    for v in range(0, 25, 4):
        sx.line(X(v), top2 + h2, X(v), top2 + h2 + 4, stroke=INK, width=0.8)
        sx.text(f"{v}", X(v), top2 + h2 + 16, 11, DIM, anchor="center")
        sx.line(X(v), top + hh, X(v), top2, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 10, top2 + h2 + 4, 12, INK)
    sx.text(f"{len(h)} steps", X0 + W, top2 - 8, 11, VIOLET, anchor="right")
    # RK4 order
    PX, PY, PW, PH = 700, 40, 220, 300
    hs = [0.4, 0.2, 0.1, 0.05, 0.025]
    errs = []
    for s in hs:
        n = round(2 * math.pi / s)
        _, q = sm.field_integrate("[y, -x]", (1.0, 0.0), t1=2 * math.pi, dt=2 * math.pi / n)
        errs.append(math.hypot(q[-1][0] - 1.0, q[-1][1]))
    lx0, lx1, ly0, ly1 = math.log10(0.02), math.log10(0.5), -9.0, -1.0
    U = lambda v: PX + (math.log10(v) - lx0) / (lx1 - lx0) * PW
    V = lambda v: PY + PH - (math.log10(v) - ly0) / (ly1 - ly0) * PH
    for k in (-9, -7, -5, -3, -1):
        sx.line(PX, V(10.0 ** k), PX + PW, V(10.0 ** k), stroke=FAINT, width=0.6)
        sx.text(f"1e{k}", PX - 8, V(10.0 ** k), 11, DIM, anchor="right", valign="middle")
    for v in (0.025, 0.1, 0.4):
        sx.line(U(v), PY + PH, U(v), PY + PH + 4, stroke=INK, width=0.8)
        sx.text(f"{v:g}", U(v), PY + PH + 16, 11, DIM, anchor="center")
    ref = [(U(s), V(errs[0] * (s / hs[0]) ** 4)) for s in (0.4, 0.025)]
    sx.poly(ref, stroke=ORANGE, width=1.0, fill=None, dash=[4, 3])
    sx.text("slope 4", ref[1][0] + 4, ref[1][1] + 14, 11, ORANGE)
    sx.poly([(U(s), V(e)) for s, e in zip(hs, errs)], stroke=SKY, width=2.0, fill=None)
    for s, e in zip(hs, errs):
        sx.circle(U(s), V(e), 3.6, fill=SKY, stroke="#FFFFFF", width=1.0)
    sx.text("error", PX - 44, PY + PH / 2, 12, INK, anchor="right", valign="middle")
    sx.text("h", PX + PW + 10, PY + PH + 4, 12, INK)
