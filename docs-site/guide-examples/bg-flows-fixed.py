import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. The trace–determinant plane: the parabola τ² = 4Δ splits nodes from spirals, the line Δ = 0 marks
# saddles below it, and τ = 0 centres. The damped pendulum's fixed points as damping runs 0 → 2.5: its saddle at π
# stays at (−c, −1); its rest point at 0 moves along Δ = 1 from a centre (c = 0) through spirals to a node (c > 2).
INK, DIM, FAINT, SKY, VIOLET, LILAC, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#8C88F0", "#E8590C"
X0, Y0, W, H = 110, 30, 640, 360
lo_t, hi_t, lo_d, hi_d = -3.0, 3.0, -1.6, 2.4
X = lambda t: X0 + (t - lo_t) / (hi_t - lo_t) * W
Y = lambda d: Y0 + H - (d - lo_d) / (hi_d - lo_d) * H

with sx.doc("bg-flows-fixed", 880, 450):
    # regions
    ts = np.linspace(lo_t, hi_t, 200)
    upper = [(X(t), Y(min(t * t / 4, hi_d))) for t in ts]
    sx.poly([(X(lo_t), Y(hi_d))] + upper + [(X(hi_t), Y(hi_d))], fill="#EEF0FB", stroke=None, closed=True)
    sx.poly([(X(lo_t), Y(0)), (X(hi_t), Y(0)), (X(hi_t), Y(lo_d)), (X(lo_t), Y(lo_d))], fill="#F6F1EC", stroke=None, closed=True)
    sx.line(X0, Y(0), X0 + W, Y(0), stroke=DIM, width=0.9)
    sx.line(X(0), Y0, X(0), Y0 + H, stroke=DIM, width=0.9)
    for d in (-1, 0, 1, 2):
        sx.line(X0 - 4, Y(d), X0, Y(d), stroke=INK, width=0.8)
        sx.text(f"{d:g}".replace("-", "−"), X0 - 10, Y(d), 11, DIM, anchor="right", valign="middle")
    for t in (-3, -2, -1, 0, 1, 2, 3):
        sx.line(X(t), Y0 + H, X(t), Y0 + H + 4, stroke=INK, width=0.8)
        sx.text(f"{t:g}".replace("-", "−"), X(t), Y0 + H + 16, 11, DIM, anchor="center")
    sx.poly([(X(t), Y(t * t / 4)) for t in ts if t * t / 4 <= hi_d], stroke=INK, width=1.6, fill=None)
    sx.text("τ² = 4Δ", X(2.2), Y(2.2), 11, INK, anchor="right", valign="middle")
    for label, t, d in (("saddle", -1.6, -0.55), ("stable node", -2.45, 0.45), ("stable spiral", -1.0, 1.7),
                        ("unstable spiral", 1.0, 1.7), ("unstable node", 2.45, 0.45)):
        sx.text(label, X(t), Y(d), 11, DIM, anchor="center", valign="middle")
    sx.text("centre", X(0) + 6, Y(2.25), 11, DIM, valign="middle")
    # the pendulum's two kinds of fixed point as damping grows
    cs = np.linspace(0.0, 2.5, 26)
    rest, saddle = [], []
    for c in cs:
        pts = sm.field_fixed_points("[y, -sin(x) - c*y]", (-1.0, -1.0, 4.0, 1.0), c=float(c))["points"]
        for p in pts:
            (rest if abs(p["at"][0]) < 1e-6 else saddle).append((p["trace"], p["det"]))
    sx.poly([(X(t), Y(d)) for t, d in rest], stroke=SKY, width=2.4, fill=None)
    sx.poly([(X(t), Y(d)) for t, d in saddle], stroke=VIOLET, width=2.4, fill=None)
    for (t, d), (t2, d2), c in zip(rest[::5], saddle[::5], cs[::5]):
        sx.circle(X(t), Y(d), 3.4, fill=SKY, stroke="#FFFFFF", width=1.0)
        sx.circle(X(t2), Y(d2), 3.4, fill=VIOLET, stroke="#FFFFFF", width=1.0)
        sx.text(f"c={c:g}", X(t) + 5, Y(d) - 8, 10, SKY)
    sx.text("x = 0", X(rest[-1][0]) - 8, Y(rest[-1][1]) - 12, 11, SKY, anchor="right")
    sx.text("x = π", X(saddle[-1][0]) - 8, Y(saddle[-1][1]) + 16, 11, VIOLET, anchor="right")
    sx.text("Δ = det J", X0 - 52, Y0 + H / 2, 12, INK, anchor="right", valign="middle")
    sx.text("τ = trace J", X0 + W + 12, Y0 + H + 4, 12, INK)
