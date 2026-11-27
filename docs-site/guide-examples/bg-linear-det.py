import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: frames and values on one t axis, short labels only; the maths is in the caption.
# From I to M = [[1, 1.5], [1, 0.5]] (det -1) on the straight path: the unit cell (sky while det > 0, violet after)
# and the turning arrow in it at four moments; below, det((1 - t) I + t M) = 1 - t/2 - 3t²/2 with its zero at t = 2/3.
INK, DIM, FAINT, ORANGE, SKY, VIOLET = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#1EAAF3", "#6B67EE"
M = [[1, 1.5], [1, 0.5]]
TS = [0, 1 / 3, 2 / 3, 1]
X0, W = 170, 640
X = lambda t: X0 + t * W
FW, FH = 116, 104

with sx.doc("bg-linear-det", 880, 430):
    top = 20
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        P = sx.Plot(X(t) - FW / 2, top, FW, FH, (-0.6, 2.8), (-0.8, 2.25))
        sm.linear_plane(P, M, t=t, path="linear", orientation=True, det=False, labels=False, minor=1,
                        line_width=0.7, arrow_width=1.4)
    top, h = 175, 190
    lo, hi = -1.1, 1.1
    Y = lambda v: top + h - (v - lo) / (hi - lo) * h
    ts = np.linspace(0, 1, 300)
    d = 1 - ts / 2 - 1.5 * ts ** 2
    # the signed area, shaded by its sign
    for i in range(len(ts) - 1):
        col = SKY if d[i] >= 0 else VIOLET
        sx.poly([(X(ts[i]), Y(0)), (X(ts[i]), Y(d[i])), (X(ts[i + 1]), Y(d[i + 1])), (X(ts[i + 1]), Y(0))], closed=True,
                fill=col, stroke=None, opacity=22)
    for v in (-1, 0, 1):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ts), Y(d))), stroke=INK, width=2.0, fill=None)
    sx.circle(X(2 / 3), Y(0), 4.5, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    sx.text("det = 0", X(2 / 3) + 10, Y(0) - 10, 11, ORANGE)
    sx.text("det", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    for t, lab in zip(TS, ("0", "1/3", "2/3", "1")):
        sx.line(X(t), top + h, X(t), top + h + 4, stroke=INK, width=0.8)
        sx.text(lab, X(t), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(t), 20 + FH + 4, X(t), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 12, top + h + 4, 12, INK)
