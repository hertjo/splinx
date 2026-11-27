import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: frames and values on one axis, short labels only; the maths is in the caption.
# M = [[1.5, 1], [0.5, 1]]: the unit circle and its ellipse with the singular vectors natively, and a unit vector v at
# five angles with its image; below, |Mv| on the same φ axis, largest (σ₁) along v₁ and smallest (σ₂) along v₂.
INK, DIM, FAINT, ORANGE, BLUE = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#3B5BDB"
M = np.array([[1.5, 1.0], [0.5, 1.0]])
U, S, Vt = np.linalg.svd(M)
p1 = float(np.degrees(np.arctan2(Vt[0, 1], Vt[0, 0]))) % 180
p2 = float(np.degrees(np.arctan2(Vt[1, 1], Vt[1, 0]))) % 180
PH = [0, p1, 90, p2, 180]
X0, W = 170, 640
X = lambda p: X0 + p / 180 * W
FW, FH = 116, 104

with sx.doc("bg-linear-svd", 880, 400):
    top = 20
    sx.text("frames", X0 - FW / 2 - 12, top + FH / 2, 12, INK, anchor="right", valign="middle")
    for p in PH:
        v = (np.cos(np.radians(p)), np.sin(np.radians(p)))
        P = sx.Plot(X(p) - FW / 2, top, FW, FH, (-2.25, 2.25), (-2.02, 2.02))
        L = sm.linear_plane(P, M, svd=True, probe=v, cell=False, det=False, labels=False, basis=False, ghost=False,
                            minor=1, line_width=0.6, arrow_width=1.5)
        # the values are on the curve below: the σ labels and the walk are left out at this size
        hide = [L.parts[k] for k in L.parts if k.endswith(" label") or k == "Probe walk"]
        sx.session().ex("object.hide", ids=hide)
    ph = np.linspace(0, 180, 361)
    vs = np.stack([np.cos(np.radians(ph)), np.sin(np.radians(ph))], 1)
    st = np.hypot(*(vs @ M.T).T)
    top, h = 175, 170
    Y = lambda s: top + h - (s - 0.0) / 2.4 * h
    for s in (0.5, 1, 1.5, 2):
        sx.line(X0, Y(s), X0 + W, Y(s), stroke=FAINT, width=0.6)
        sx.text(f"{s:g}", X0 - 10, Y(s), 11, DIM, anchor="right", valign="middle")
    sx.poly(list(zip(X(ph), Y(st))), stroke=BLUE, width=2.0, fill=None)
    sx.text("|Mv|", X0 - FW / 2 - 12, top + h / 2, 12, INK, anchor="right", valign="middle")
    for p, s, lab, dy in ((p1, S[0], "σ₁", -10), (p2, S[1], "σ₂", 20)):
        sx.circle(X(p), Y(s), 4.2, fill=ORANGE, stroke="#FFFFFF", width=1.2)
        sx.text(f"{lab} = {s:.2f}", X(p), Y(s) + dy, 11, ORANGE, anchor="center")
    for p, lab in zip(PH, ("0°", "v₁", "90°", "v₂", "180°")):
        sx.line(X(p), top + h, X(p), top + h + 4, stroke=INK, width=0.8)
        sx.text(lab, X(p), top + h + 16, 11, DIM, anchor="center")
        sx.line(X(p), 20 + FH + 4, X(p), top, stroke=FAINT, width=0.5, dash=[2, 3])
    sx.text("φ", X0 + W + 12, top + h + 4, 12, INK)
