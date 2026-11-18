import math

import numpy as np
from splinx import draw as sx

# The Info panel's distance and angle, computed as the panel does (crates/ui-egui/src/panels/info.rs):
#   d = sqrt((p.x - c.x)^2 + (p.y - c.y)^2), shown with Unit::format (three decimals, trailing zeros dropped);
#   a = atan2(-(p.y - c.y), p.x - c.x) in degrees, shown as {a:.1}°,
# with c the centre of the selection's bounds. Document y points down, so the minus sign makes a grow anticlockwise.
# (a) One pointer: the legs dx and dy, the distance D and the angle A.
# (b) Pointers in all four quadrants around one centre, each with the angle the panel reads; the reading jumps from
#     180° to -180° across the horizontal to the left of c.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LIGHT = "#EEF1FB"


def panel(c, p):
    """What the Info panel prints for centre c and pointer p, both in document points (y down)."""
    d = math.sqrt((p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2)
    a = math.degrees(math.atan2(-(p[1] - c[1]), p[0] - c[0]))
    s = f"{d:.3f}".rstrip("0").rstrip(".")
    return a, d, f"{s} pt", f"{a:.1f}°"


def arc(c, r, a0, a1, **look):
    t = np.radians(np.linspace(a0, a1, 60))
    sx.poly(np.c_[c[0] + r * np.cos(t), c[1] - r * np.sin(t)], **look)


def num(v):
    return f"{v:g}" if v >= 0 else f"-{-v:g}"


with sx.doc("bg-info-angle", 720, 330):
    # (a) one pointer, drawn at 1 pt = 1 pt
    box = (52.0, 158.0, 72.0, 46.0)
    c = np.array([box[0] + box[2] / 2, box[1] + box[3] / 2])
    dx, dy = 144.0, -108.0
    p = c + (dx, dy)
    A, D, Ds, As = panel(c, p)
    sx.rect(*box, fill=LIGHT, stroke=BLUE, width=1.2)
    sx.line(c[0], c[1], p[0], c[1], stroke=INK, width=1.2)          # dx leg
    sx.line(p[0], c[1], p[0], p[1], stroke=INK, width=1.2)          # dy leg
    sx.poly([(p[0] - 8, c[1]), (p[0] - 8, c[1] - 8), (p[0], c[1] - 8)], stroke=DIM, width=0.7)
    sx.line(c[0], c[1], p[0], p[1], stroke=ORANGE, width=1.8)
    arc(c, 46, 0, A, stroke=ORANGE, width=1.1)
    m = math.radians(A / 2)
    sx.tex(r"$A$", c[0] + 60 * math.cos(m), c[1] - 60 * math.sin(m), 15, ORANGE, anchor="center", valign="middle")
    sx.dot(c[0], c[1], 3.2, col=INK)
    sx.circle(p[0], p[1], 4.0, fill=ORANGE, stroke="#FFFFFF", width=1.0)
    sx.tex(r"$c$", c[0] - 8, c[1] + 16, 15, INK, anchor="center")
    sx.tex(r"$p$", p[0] + 10, p[1] + 5, 15, INK)
    u = (p - c) / D
    mid = (c + p) / 2 + 13 * np.array([u[1], -u[0]]) * -1
    sx.tex(r"$D$", mid[0], mid[1], 15, ORANGE, anchor="center", valign="middle")
    sx.tex(f"$dx = x - c_x = {num(dx)}$ pt", (c[0] + p[0]) / 2 + 30, c[1] + 22, 13, INK, anchor="center")
    sx.tex(f"$dy = y - c_y = {num(dy)}$ pt", p[0] + 10, (c[1] + p[1]) / 2 + 5, 13, INK)
    # the document's axes
    o = np.array([28.0, 30.0])
    sx.arrow(tuple(o), (o[0] + 30, o[1]), col=DIM, w=0.9)
    sx.arrow(tuple(o), (o[0], o[1] + 30), col=DIM, w=0.9)
    sx.tex(r"$x$", o[0] + 36, o[1] + 4, 13, DIM)
    sx.text("document axes", o[0] + 26, o[1] + 30, 12, DIM)
    sx.tex(r"$y$", o[0] + 8, o[1] + 32, 13, DIM)
    sx.tex(r"$D = \sqrt{dx^2 + dy^2}$" + f" $= {num(round(D, 3))}$ pt", 40, 266, 13, INK)
    sx.tex(r"$A = \operatorname{atan2}(-dy,\, dx)$" + f" $= {As[:-1]}^\\circ$", 40, 290, 13, INK)

    # (b) pointers all round one centre
    q = np.array([540.0, 140.0])
    R = 58.0
    sx.circle(q[0], q[1], R, fill=None, stroke="#D5D9E8", width=0.8)
    sx.line(q[0] - R - 10, q[1], q[0] + R + 10, q[1], stroke="#D5D9E8", width=0.8)
    sx.line(q[0], q[1] - R - 10, q[0], q[1] + R + 10, stroke="#D5D9E8", width=0.8)
    for ang, lab, off in [(0, r"$0^\circ$", (R + 22, 0)), (90, r"$90^\circ$", (0, -(R + 18))),
                          (-90, r"$-90^\circ$", (0, R + 20))]:
        sx.tex(lab, q[0] + off[0], q[1] + off[1], 12, DIM, anchor="center", valign="middle")
    # the jump across the left horizontal
    sx.line(q[0] - R - 10, q[1], q[0] - R + 6, q[1], stroke=ORANGE, width=1.6)
    sx.tex(r"$180^\circ$", q[0] - R - 16, q[1] - 9, 12, ORANGE, anchor="right", valign="middle")
    sx.tex(r"$-180^\circ$", q[0] - R - 16, q[1] + 10, 12, ORANGE, anchor="right", valign="middle")
    sx.dot(q[0], q[1], 3.0, col=INK)
    sx.tex(r"$c$", q[0] - 9, q[1] + 14, 14, INK, anchor="center")
    for off in [(96.0, -72.0), (-66.0, -66.0), (-100.0, 34.0), (40.0, 90.0)]:
        pt = q + np.array(off) * 0.92
        a, d, ds, as_ = panel((0.0, 0.0), off)
        sx.line(q[0], q[1], pt[0], pt[1], stroke=BLUE, width=1.1)
        sx.circle(pt[0], pt[1], 3.4, fill=ORANGE, stroke="#FFFFFF", width=0.9)
        e = np.array([math.cos(math.radians(a)), -math.sin(math.radians(a))])
        lp = pt + 16 * e
        anchor = "left" if e[0] > 0.3 else ("right" if e[0] < -0.3 else "center")
        sx.tex(f"${as_[:-1]}^\\circ$", lp[0], lp[1], 13, INK, anchor=anchor, valign="middle")
    for ang, lab in [(22.0, r"$A > 0$"), (-22.0, r"$A < 0$")]:
        t = math.radians(ang)
        sx.tex(lab, q[0] + (R + 30) * math.cos(t), q[1] - (R + 30) * math.sin(t), 12, DIM, anchor="center", valign="middle")
    sx.text("(a) one pointer", 160, 320, 13, DIM, anchor="center")
    sx.text("(b) the reading all round the centre", q[0], 320, 13, DIM, anchor="center")
