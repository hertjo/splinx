import numpy as np
from splinx import draw as sx

# The Info panel's distance and angle for a pointer above and to the right of a selection, computed as the panel
# does (crates/ui-egui/src/panels/info.rs): D = hypot(x - cx, y - cy), A = atan2(-(y - cy), x - cx) in degrees,
# from the centre of the selection's bounds. Document y points down, so the minus sign makes A grow anticlockwise.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
box = (150, 120, 120, 80)  # x, y, w, h
c = np.array([box[0] + box[2] / 2, box[1] + box[3] / 2])
p = np.array([395.0, 70.0])
D = np.hypot(*(p - c))
A = np.degrees(np.arctan2(-(p[1] - c[1]), p[0] - c[0]))

with sx.doc("bg-info-angle", 640, 235):
    sx.rect(*box, fill="#EEF1FB", stroke=BLUE, width=1.2)
    sx.line(c[0], c[1], 520, c[1], stroke=DIM, width=0.8, dash=[3, 3])
    sx.line(c[0], c[1], p[0], p[1], stroke=ORANGE, width=1.6)
    a = np.radians(np.linspace(0, A, 40))
    r = 100
    sx.poly(np.c_[c[0] + r * np.cos(a), c[1] - r * np.sin(a)], stroke=INK, width=1.1)
    sx.dot(c[0], c[1], 3, col=INK)
    sx.circle(p[0], p[1], 4, fill=ORANGE, stroke=None)
    m = np.radians(A / 2)
    sx.tex(r"$A$", c[0] + (r + 14) * np.cos(m), c[1] - (r + 14) * np.sin(m), 15, INK, anchor="center", valign="middle")
    mid = c + 0.7 * (p - c)
    sx.tex(r"$D$", mid[0] - 8, mid[1] - 12, 15, ORANGE, anchor="center", valign="middle")
    sx.tex(r"$c$", c[0] - 10, c[1] + 16, 15, INK, anchor="center", valign="middle")
    sx.tex(r"$p$", p[0] + 14, p[1] - 8, 15, INK, anchor="center", valign="middle")
    sx.text(f"D = {D:.1f} pt", 440, 196, 14, INK)
    sx.text(f"A = {A:.1f}°", 440, 218, 14, INK)
    sx.arrow((40, 150), (40, 190), col=DIM, w=1.0)
    sx.tex(r"$y$", 52, 176, 15, DIM, valign="middle")
