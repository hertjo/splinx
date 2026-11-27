import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: frames and values on one axis, short labels only; the maths is in the caption.
# M = [[2, 1], [1, 2]]: a unit vector v at angle φ (dim) and its image Mv (lilac), natively, at five angles; below, the
# angle from v to Mv and the stretch |Mv| on the same φ axis. The angle is 0 at the eigenvectors, φ = 45° (λ = 3)
# and 135° (λ = 1), where the stretch is the eigenvalue.
INK, DIM, FAINT, ORANGE, BLUE, TEAL = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#3B5BDB", "#0C8599"
M = np.array([[2.0, 1.0], [1.0, 2.0]])
PH = [0, 45, 90, 135, 180]
X0, W = 170, 640
X = lambda p: X0 + p / 180 * W
FW, FH = 116, 104

with sx.doc("bg-linear-eigen", 880, 560):
    top = 20
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for p in PH:
        v = (np.cos(np.radians(p)), np.sin(np.radians(p)))
        P = sx.Plot(X(p) - FW / 2, top, FW, FH, (-3.6, 3.6), (-3.1, 3.1))
        L = sm.linear_plane(P, M, eigen=True, probe=v, cell=False, det=False, basis=False, ghost=False, minor=1,
                            line_width=0.6, arrow_width=1.6)
        # v and Mv only: the eigenvector arrows and λ labels are left out at this size
        hide = [L.parts[k] for k in L.parts if k.startswith(("Eigenvector", "λ labels", "Probe walk"))]
        sx.session().ex("object.hide", ids=hide)
    ph = np.linspace(0, 180, 361)
    vs = np.stack([np.cos(np.radians(ph)), np.sin(np.radians(ph))], 1)
    mv = vs @ M.T
    ang = np.degrees(np.arctan2(vs[:, 0] * mv[:, 1] - vs[:, 1] * mv[:, 0], (vs * mv).sum(1)))
    stretch = np.hypot(mv[:, 0], mv[:, 1])
    # the angle from v to Mv
    top, h = 175, 150
    Y = lambda a: top + h / 2 - a / 40 * h / 2
    for a in (-30, 0, 30):
        sx.line(X0, Y(a), X0 + W, Y(a), stroke=FAINT if a else DIM, width=0.6 if a else 0.9)
        sx.text(f"{a}°".replace("-", "−"), X0 - 10, Y(a), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ph), Y(ang))), stroke=TEAL, width=2.0, fill=None)
    sx.text("angle", X0 - FW / 2 - 12, top + h / 2 - 16, 12, INK, anchor="right", valign="middle")
    # the stretch
    top2, h2 = 360, 140
    Y2 = lambda s: top2 + h2 - (s - 0.5) / 3.0 * h2
    for s in (1, 2, 3):
        sx.line(X0, Y2(s), X0 + W, Y2(s), stroke=FAINT, width=0.6)
        sx.text(str(s), X0 - 10, Y2(s), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ph), Y2(stretch))), stroke=BLUE, width=2.0, fill=None)
    sx.text("|Mv|", X0 - FW / 2 - 12, top2 + h2 / 2, 12, INK, anchor="right", valign="middle")
    for p, lam in ((45, 3), (135, 1)):
        sx.circle(X(p), Y(0), 4.2, fill=ORANGE, stroke="#FFFFFF", width=1.2)
        sx.circle(X(p), Y2(lam), 4.2, fill=ORANGE, stroke="#FFFFFF", width=1.2)
        sx.text(f"λ = {lam}", X(p) + 9, Y2(lam) - 9, 11, ORANGE)
        sx.line(X(p), 20 + FH + 4, X(p), top2 + h2, stroke=ORANGE, width=0.6, opacity=40, dash=[2, 3])
    for p in PH:
        sx.line(X(p), top2 + h2, X(p), top2 + h2 + 4, stroke=INK, width=0.8)
        sx.text(f"{p}°", X(p), top2 + h2 + 16, 11, DIM, anchor="center")
    sx.text("φ", X0 + W + 12, top2 + h2 + 4, 12, INK)
