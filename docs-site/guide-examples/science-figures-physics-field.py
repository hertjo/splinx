import numpy as np
from splinx import draw as sx

# two point charges, +2q and −q: field lines, equipotentials and the null point between them
charges = [((-1.0, 0.0), 2.0), ((1.0, 0.0), -1.0)]
def E(x, y):
    u = v = 0.0
    for (cx, cy), q in charges:
        r3 = ((x - cx) ** 2 + (y - cy) ** 2) ** 1.5 + 1e-9
        u, v = u + q * (x - cx) / r3, v + q * (y - cy) / r3
    return u, v
def V(x, y):
    return sum(q / np.hypot(x - cx, y - cy) for (cx, cy), q in charges)

null_x = (np.sqrt(2) + 1) / (np.sqrt(2) - 1)       # where E = 0: 2/(x + 1)² = 1/(x − 1)², beyond the −q
RED, BLUE = "#E03131", "#1971C2"

with sx.doc("science-figures-physics-field", 440, 260):
    p = sx.Plot(30, 18, 380, 220, xlim=(-4, 7.6), ylim=(-3.35, 3.35))
    p.streamlines(E, density=1.25, col="#495057", w=0.6)                 # evenly spaced field lines
    for lv in (-0.6, -0.3, 0.3, 0.6, 1.2, 2.4):
        p.implicit(V, level=lv, col=(RED if lv > 0 else BLUE), w=0.7, n=260, dash=[2.5, 1.5])
    p.implicit(V, level=0.0, col="#7048E8", w=1.0, n=260)                 # the zero equipotential: a sphere
    for (cx, cy), q in charges:
        sx.circle(float(p.X(cx)), float(p.Y(cy)), 7, fill=RED if q > 0 else BLUE, stroke="#FFFFFF", width=1)
        sx.tex("$+2q$" if q > 0 else "$-q$", float(p.X(cx)), float(p.Y(cy)) + 0.3, 6, "#FFFFFF", anchor="center",
               valign="middle")
    sx.circle(float(p.X(null_x)), float(p.Y(0)), 2.6, fill="#FFFFFF", stroke="#212529", width=1)
    p.text(r"$\mathbf{E} = 0$", null_x, 0, size=7, dy=-6, anchor="center", bg="#FFFFFF")
    vlab = lambda: p.text(r"$V = 0$", 5 / 3, 1.6, size=9, col="#7048E8", anchor="center")
    sx.backdrop(vlab, pad=3, opacity=100)      # a white plate keeps the field lines off the label
    vlab()
    sx.rect(30, 18, 380, 220, fill=None, stroke="#212529", width=0.6)
    sx.legend([("field line", "#495057", "line"), (r"$V > 0$", RED, "dash"), (r"$V < 0$", BLUE, "dash")], 120, 252,
              row=True)
