import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. A triangle whose apex C runs along a line above AB: the three angles α, β, γ as measured by the
# construction (stacked bands) and their sum, worked out from coordinates each time: flat at 180 to about 1e-13.
INK, DIM, FAINT, SKY, VIOLET, LILAC = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#8C88F0"
TS = [0, 1 / 3, 2 / 3, 1]
X0, W = 170, 640
X = lambda t: X0 + t * W
FW, FH = 132, 104


def objs(t):
    return {"A": {"kind": "point", "x": -2, "y": -1}, "B": {"kind": "point", "x": 2, "y": -1},
            "C": {"kind": "point", "x": -3 + 6 * t, "y": 1.6},
            "tri": {"kind": "polygon", "of": ["A", "B", "C"], "style": {"fill": SKY}},
            "a": {"kind": "angle", "of": ["B", "A", "C"], "style": {"stroke": SKY, "radius": 12}},
            "b": {"kind": "angle", "of": ["C", "B", "A"], "style": {"stroke": VIOLET, "radius": 12, "arcs": 2}},
            "g": {"kind": "angle", "of": ["A", "C", "B"], "style": {"stroke": LILAC, "radius": 12, "arcs": 3}},
            "sum": {"kind": "calc", "expr": "a + b + g", "style": {"label": False}}}


with sx.doc("bg-construct-exact", 880, 400):
    top = 16
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        P = sx.Plot(X(t) - FW / 2, top, FW, FH, (-3.6, 3.6), (-1.6, 2.2))
        sm.construction(P, objs(t), theme="light", background=False, labels=False, line_width=0.9, point_size=2.0)
    top, h = 140, 200
    ts = np.linspace(0, 1, 240)
    vals = [sm.construction_eval(objs(t)) for t in ts]
    a = np.array([v["a"]["degrees"] for v in vals])
    b = np.array([v["b"]["degrees"] for v in vals])
    g = np.array([v["g"]["degrees"] for v in vals])
    s = np.array([v["sum"] for v in vals])
    Y = lambda v: top + h - v / 200 * h
    for v in (0, 60, 120, 180):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text(f"{v}°", X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    base = np.zeros_like(ts)
    for arr, col, name in ((a, SKY, "α"), (b, VIOLET, "β"), (g, LILAC, "γ")):
        upper = base + arr
        sx.poly(list(zip(X(ts), Y(base))) + list(zip(X(ts[::-1]), Y(upper[::-1]))), closed=True, fill=col, stroke=None, opacity=35)
        sx.text(name, X0 + W + 8, Y((base[-1] + upper[-1]) / 2), 13, col, valign="middle")
        base = upper
    sx.poly(list(zip(X(ts), Y(s))), stroke=INK, width=2.0, fill=None)
    sx.text("sum", X0 + W + 8, Y(186), 12, INK, valign="middle")
    sx.text(f"max |sum − 180| = {np.max(np.abs(s - 180)):.0e}", X0 + W, top + h + 34, 11, DIM, anchor="right")
    sx.text("angle", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        sx.line(X(t), top + h, X(t), top + h + 4, stroke=INK, width=0.8)
        sx.text(f"{t:.2f}".rstrip("0").rstrip("."), X(t), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(t), 16 + FH + 4, X(t), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 12, top + h + 18, 12, INK)
