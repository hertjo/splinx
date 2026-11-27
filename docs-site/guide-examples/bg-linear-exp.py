import numpy as np

from splinx import draw as sx
import splinx.math as sm
from splinx.math import linalg

# Figure style v2: frames and values on one t axis, short labels only; the maths is in the caption.
# L = log M for M = [[0.5, -1.5], [1.5, 0.5]]: the flow e^{tL} natively at five moments, with the path of the point
# (1, 0) so far; below, ln|e^{tL} x| and the angle turned, both straight lines in t (ln r · t and θ t), beside the
# straight path's for comparison.
INK, DIM, FAINT, ORANGE, BLUE, TEAL = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#3B5BDB", "#0C8599"
M = np.array([[0.5, -1.5], [1.5, 0.5]])
L = linalg.logm(M)
TS = [0, 0.25, 0.5, 0.75, 1]
X0, W = 170, 640
X = lambda t: X0 + t * W
FW, FH = 116, 104
ts = np.linspace(0, 1, 200)
orbit = np.array([linalg.expm(L * t) @ [1.0, 0.0] for t in ts])
lin = np.array([((1 - t) * np.eye(2) + t * M) @ [1.0, 0.0] for t in ts])

with sx.doc("bg-linear-exp", 880, 540):
    top = 20
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        P = sx.Plot(X(t) - FW / 2, top, FW, FH, (-2.2, 2.2), (-1.9, 1.9))
        sm.linear_plane(P, M, t=t, path="exp", circle=True, cell=False, det=False, labels=False, minor=1,
                        line_width=0.6, arrow_width=1.3)
        k = max(2, int(t * (len(ts) - 1)) + 1)
        sx.poly(list(zip(P.X(orbit[:k, 0]), P.Y(orbit[:k, 1]))), stroke=ORANGE, width=1.4, fill=None)
    # ln |x(t)|
    top, h = 175, 140
    lo, hi = -0.25, 0.6
    Y = lambda v: top + h - (v - lo) / (hi - lo) * h
    for v in (0, 0.25, 0.5):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=FAINT if v else DIM, width=0.6 if v else 0.9)
        sx.text(f"{v:g}".replace("-", "−"), X0 - 10, Y(v), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ts), Y(np.log(np.hypot(*orbit.T))))), stroke=ORANGE, width=2.0, fill=None)
    sx.poly(list(zip(X(ts), Y(np.log(np.hypot(*lin.T))))), stroke=DIM, width=1.4, fill=None, dash=[4, 3])
    sx.text("ln |x|", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    sx.text("exp", X(1) - 30, Y(np.log(np.hypot(*orbit[-1]))) - 12, 11, ORANGE)
    sx.text("linear", X(0.42), Y(np.log(np.hypot(*lin[84]))) + 16, 11, DIM)
    # the angle turned
    top2, h2 = 350, 140
    Y2 = lambda a: top2 + h2 - a / 80 * h2
    for a in (0, 40, 80):
        sx.line(X0, Y2(a), X0 + W, Y2(a), stroke=FAINT, width=0.6)
        sx.text(f"{a}°", X0 - 10, Y2(a), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ts), Y2(np.degrees(np.arctan2(orbit[:, 1], orbit[:, 0]))))), stroke=TEAL, width=2.0, fill=None)
    sx.poly(list(zip(X(ts), Y2(np.degrees(np.arctan2(lin[:, 1], lin[:, 0]))))), stroke=DIM, width=1.4, fill=None, dash=[4, 3])
    sx.text("angle", X0 - FW / 2 - 12, top2 + h2 / 2, 12, INK, anchor="right", valign="middle")
    for t in TS:
        sx.line(X(t), top2 + h2, X(t), top2 + h2 + 4, stroke=INK, width=0.8)
        sx.text(f"{t:g}", X(t), top2 + h2 + 16, 11, DIM, anchor="center")
        sx.line(X(t), 20 + FH + 4, X(t), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("t", X0 + W + 12, top2 + h2 + 4, 12, INK)
