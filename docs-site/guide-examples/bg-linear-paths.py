import numpy as np

from splinx import draw as sx
import splinx.math as sm
from splinx.math import linalg

# Figure style v2: frames and values on one t axis, short labels only; the maths is in the caption.
# M = [[0.5, -1.5], [1.5, 0.5]], a rotation by 71.6° with a stretch of 1.58. Row "linear": the plane natively at five
# moments of (1 - t) I + t M; row "polar": the same moments on the polar path (the turn by angle, the stretch blended).
# Bottom: det along both paths on the same t axis.
INK, DIM, FAINT, ORANGE, BLUE, PLUM = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#3B5BDB", "#7048E8"
M = [[0.5, -1.5], [1.5, 0.5]]
TS = [0, 0.25, 0.5, 0.75, 1]
X0, W = 170, 640
X = lambda t: X0 + t * W
FW, FH = 116, 88

with sx.doc("bg-linear-paths", 880, 560):
    for row, (mode, name, col) in enumerate((("linear", "linear", ORANGE), ("polar", "polar", BLUE))):
        top = 20 + row * (FH + 22)
        sx.text(name, X0 - FW / 2 - 12, top + FH / 2, 12, col, anchor="right", valign="middle")
        for t in TS:
            x = X(t) - FW / 2
            P = sx.Plot(x, top, FW, FH, (-2.4, 2.4), (-1.8, 1.8))
            sm.linear_plane(P, M, t=t, path=mode, circle=True, det=False, labels=False, minor=1, line_width=0.7,
                            arrow_width=1.4)
    # det along both paths
    top, h = 300, 200
    lo, hi = 0.0, 2.6
    Y = lambda v: top + h - (v - lo) / (hi - lo) * h
    for v in (0, 1, 2):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT, width=0.6)
        sx.text(str(v), X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    ts = np.linspace(0, 1, 200)
    for mode, col in (("linear", ORANGE), ("polar", BLUE)):
        p = linalg.MatrixPath(M, mode)
        d = [np.linalg.det(p(t)) for t in ts]
        sx.poly(list(zip(X(ts), Y(np.array(d)))), stroke=col, width=2.2, fill=None)
        k = int(np.argmin(d)) if mode == "linear" else None
        if k is not None:
            sx.circle(X(ts[k]), Y(d[k]), 4, fill=col, stroke="#FFFFFF", width=1.2)
    sx.text("det", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    sx.text("linear", X(0.5), Y(np.linalg.det(linalg.MatrixPath(M, "linear")(0.5))) + 30, 11, ORANGE)
    sx.text("polar", X(0.3), Y(np.linalg.det(linalg.MatrixPath(M, "polar")(0.3))) - 12, 11, BLUE)
    for t in TS:
        sx.line(X(t), top + h, X(t), top + h + 4, stroke=INK, width=0.8)
        sx.text(f"{t:g}", X(t), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(t), 20 + 2 * (FH + 22) - 18, X(t), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 12, top + h + 4, 12, INK)
