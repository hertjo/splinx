import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: frames and values on one t axis, short labels only; the maths is in the caption.
# A free point B is dragged along x from 1 to 3 while A stays at (-1.5, 0): the circle about A through B, the
# midpoint M of A and B, and the apex X where the two circles meet, worked out again for every frame. Below: B's x,
# M's x and X's height against t, all from the same one-pass evaluation.
INK, DIM, FAINT, SKY, VIOLET, LILAC, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#1EAAF3", "#6B67EE", "#8C88F0", "#E8590C"
TS = [0, 1 / 3, 2 / 3, 1]
X0, W = 170, 640
X = lambda t: X0 + t * W
FW, FH = 132, 112
OBJ = {
    "A": {"kind": "point", "x": -1.5, "y": 0},
    "B": {"kind": "point", "x": 1.0, "y": 0},
    "ca": {"kind": "circle", "of": ["A", "B"]},
    "cb": {"kind": "circle", "of": ["B", "A"]},
    "M": {"kind": "midpoint", "of": ["A", "B"]},
    "X": {"kind": "intersect", "of": ["ca", "cb"], "which": 0},
    "ab": {"kind": "segment", "of": ["A", "B"]},
    "tri": {"kind": "polygon", "of": ["A", "B", "X"]},
}
bx = lambda t: 1.0 + 2.0 * t

with sx.doc("bg-construct-follow", 880, 440):
    top = 16
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        o = {**OBJ, "B": {"kind": "point", "x": bx(t), "y": 0}}
        P = sx.Plot(X(t) - FW / 2, top, FW, FH, (-6.2, 6.2), (-5.26, 5.26))
        sm.construction(P, o, theme="light", background=False, labels=False, line_width=0.9, point_size=2.2)
    top, h = 178, 200
    ts = np.linspace(0, 1, 200)
    vals = [sm.construction_eval({**OBJ, "B": {"kind": "point", "x": bx(t), "y": 0}}) for t in ts]
    series = {"B x": [v["B"][0] for v in vals], "M x": [v["M"][0] for v in vals], "X y": [v["X"][1] for v in vals],
              "A x": [v["A"][0] for v in vals]}
    lo, hi = -2.0, 4.0
    Y = lambda v: top + h - (v - lo) / (hi - lo) * h
    for v in (-1, 0, 1, 2, 3, 4):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    for name, col in (("A x", DIM), ("B x", ORANGE), ("M x", SKY), ("X y", VIOLET)):
        ys = series[name]
        sx.poly(list(zip(X(ts), [Y(v) for v in ys])), stroke=col, width=2.0, fill=None)
        sx.text(name, X0 + W + 8, Y(ys[-1]), 12, col, valign="middle")
    sx.text("value", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        sx.line(X(t), top + h, X(t), top + h + 4, stroke=INK, width=0.8)
        sx.text(f"{t:.2f}".rstrip("0").rstrip("."), X(t), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(t), 16 + FH + 4, X(t), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 12, top + h + 4, 12, INK)
