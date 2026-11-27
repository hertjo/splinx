import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2. Two unit circles about A = (0, 0) and B = (d, 0) with d running from 0.4 to 2.4: the first
# intersection (which = 0, left of A → B, sky) and the second (violet). Their heights against d: two branches of
# ±sqrt(1 − d²/4) that meet at the tangency d = 2 and stop there; neither ever jumps to the other.
INK, DIM, FAINT, SKY, VIOLET, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#E8590C"
DS = [0.4, 1.2, 2.0, 2.4]
X0, W = 170, 640
lo_d, hi_d = 0.4, 2.4
X = lambda d: X0 + (d - lo_d) / (hi_d - lo_d) * W
FH = 52


def objs(d):
    return {"A": {"kind": "point", "x": 0, "y": 0}, "B": {"kind": "point", "x": d, "y": 0},
            "ca": {"kind": "circle", "of": ["A"], "r": 1}, "cb": {"kind": "circle", "of": ["B"], "r": 1},
            "P": {"kind": "intersect", "of": ["ca", "cb"], "which": 0, "style": {"fill": SKY, "r": 3.2}},
            "Q": {"kind": "intersect", "of": ["ca", "cb"], "which": 1, "style": {"fill": VIOLET, "r": 3.2}}}


with sx.doc("bg-construct-branches", 880, 390):
    top = 16
    sx.text("frames", X0 - 78, top + 26 + FH / 2, 12, INK, anchor="right", valign="middle")
    for d in DS:
        FW = FH * (d + 2.3) / 2.3
        P = sx.Plot(X(d) - FW / 2, top + 26, FW, FH, (-1.15, d + 1.15), (-1.15, 1.15))
        sm.construction(P, objs(d), theme="light", background=False, labels=False, line_width=0.9, point_size=2.0)
    top, h = 130, 200
    ds = np.linspace(lo_d, hi_d, 400)
    vals = [sm.construction_eval(objs(d)) for d in ds]
    lo, hi = -1.15, 1.15
    Y = lambda v: top + h - (v - lo) / (hi - lo) * h
    for v in (-1, 0, 1):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    for key, col, name in (("P", SKY, "which 0"), ("Q", VIOLET, "which 1")):
        pts = [(X(d), Y(v[key][1])) for d, v in zip(ds, vals) if v[key] is not None]
        sx.poly(pts, stroke=col, width=2.2, fill=None)
        sx.text(name, pts[0][0] + 6, pts[0][1] + (-10 if key == "P" else 16), 11, col)
    sx.circle(X(2.0), Y(0), 4.5, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    sx.text("tangent", X(2.0) + 10, Y(0) - 10, 11, ORANGE)
    sx.text("none", X(2.2), Y(0) - 10, 11, DIM, anchor="center")
    sx.text("y", X0 - 78, top + h / 2, 12, INK, anchor="right", valign="middle")
    for d in DS:
        sx.line(X(d), top + h, X(d), top + h + 4, stroke=INK, width=0.8)
        sx.text(f"{d:g}", X(d), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(d), 16 + 26 + FH + 4, X(d), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("d", X0 + W + 12, top + h + 4, 12, INK)
