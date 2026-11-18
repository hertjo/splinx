import numpy as np
from splinx import draw as sx

# Which edges a line drawing keeps, on a torus (a circle revolved about an axis beside it, in 40 steps), drawn by the
# engine's own wireframe. (a) Every edge, the hidden ones left out. (b) The outline: only edges between a face turned
# towards the eye and one turned away (n . v changes sign), creases sharper than 30 degrees and open borders; the
# hidden parts are dashed. (c) Why: a ring of 16 faces in cross-section, each face's normal n against the view
# direction v. Faces with n . v > 0 (blue) are seen, the others (grey) face away; the outline runs through the two
# corners where the sign changes (orange). The view direction v is drawn in the page.
INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#B9BDCB"

with sx.doc("bg-wire-outline", 680, 226):
    for k, (edges, hidden, label) in enumerate((("all", "hide", "(a) every edge"), ("outline", "dash", "(b) the outline"))):
        x = 110 + 224 * k  # the axis
        ring = sx.circle(x + 52, 112, 34, fill="#DDE3F7")
        torus = sx.revolve(ring, offset=18, axis="left", segments=40, turn=(-38, 0, 0))
        sx.expand_wireframes(torus, edges=edges, hidden=hidden, color=INK, width=0.8 if edges == "all" else 1.3)
        sx.text(label, x, 212, 13, DIM, anchor="center")
    # (c) the sign of n . v round a ring of faces
    cx, cy, r, n = 568, 112, 62, 16
    v = np.array([np.sin(np.radians(-30)), np.cos(np.radians(-30))])  # towards the eye, drawn in the page
    ang = 2 * np.pi * (np.arange(n) + 0.5) / n
    P = np.c_[cx + r * np.cos(ang), cy + r * np.sin(ang)]
    for i in range(n):
        a, b = P[i], P[(i + 1) % n]
        mid = (a + b) / 2
        nrm = (mid - [cx, cy]) / np.linalg.norm(mid - [cx, cy])
        seen = nrm @ v > 0
        sx.line(*a, *b, stroke=BLUE if seen else GREY, width=2.4 if seen else 1.4)
        if i % 2 == 0:
            sx.arrow(mid + 3 * nrm, mid + 17 * nrm, BLUE if seen else GREY, w=0.8, head=3.4)
    for i in range(n):
        m0 = (P[i - 1] + P[i]) / 2 - [cx, cy]
        m1 = (P[i] + P[(i + 1) % n]) / 2 - [cx, cy]
        if (m0 @ v > 0) != (m1 @ v > 0):
            sx.circle(*P[i], 3.6, fill=ORANGE, stroke=None)  # lint-ok: the outline corner on the ring
    tip = np.array([cx, cy]) + 34 * v
    sx.arrow((cx, cy), tip, INK, w=1.1, head=5)
    sx.tex("$v$", tip[0] + 9, tip[1] + 4, 14, INK)
    sx.text("(c) the sign of n · v", cx, 212, 13, DIM, anchor="center")
