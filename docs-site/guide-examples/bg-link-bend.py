import numpy as np
from splinx import draw as sx

# The connector of sx.link, with the geometry of splinx.annotate.link: it leaves the equation 5 pt out, square to
# the side facing the target, and arrives 7 pt short of the target, square to it; the inner control points lie
# along those directions at a reach of |end - start| (0.25 + bend / 180). Left: a target beside the equation;
# right: a target above it, which the connector bridges over and comes down onto.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
BENDS = [(0, "#AEB8E6"), (30, BLUE), (90, ORANGE)]

def cubic(P, n=60):
    t = np.linspace(0, 1, n)[:, None]
    return (1 - t) ** 3 * P[0] + 3 * (1 - t) ** 2 * t * P[1] + 3 * (1 - t) * t ** 2 * P[2] + t ** 3 * P[3]

def panel(eq, term_x, box, a, out, end, into, show_ctrl):
    eq, box = [float(v) for v in eq], [float(v) for v in box]
    sx.rect(eq[0], eq[1], eq[2] - eq[0], eq[3] - eq[1], radius=3, fill="#EEF1FB", stroke=None)
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], radius=3, fill="#FDF0E7", stroke=ORANGE, width=1.0)
    for bend, col in BENDS:
        L = float(np.linalg.norm(end - a)) * (0.25 + min(abs(bend), 90.0) / 180.0)
        P = np.array([a, a + out * L, end - into * L, end])
        c = cubic(P)
        sx.poly([tuple(map(float, p)) for p in c[:-4]], stroke=col, width=1.4)
        h = c[-1] - c[-5]
        sx.arrow(tuple(map(float, c[-1] - 6 * h / np.linalg.norm(h))), tuple(map(float, c[-1])), col, 1.4, head=5)
        if bend == show_ctrl:
            sx.poly([tuple(map(float, p)) for p in P], stroke=DIM, width=0.7, dash=[2, 2])
            for p in P[1:3]:
                sx.dot(float(p[0]), float(p[1]), 2.6, col=DIM)

with sx.doc("bg-link-bend", 660, 270):
    # beside: leaves the equation's right side, level with the term; arrives at the target's left side
    eq, box = np.array([30, 60, 150, 92]), np.array([250, 170, 310, 220])
    a = np.array([eq[2] + 5, 76.0])
    end = np.array([box[0] - 7, (box[1] + box[3]) / 2])
    panel(eq, 120, box, a, np.array([1.0, 0.0]), end, np.array([1.0, 0.0]), 30)
    sx.tex(r"$x(t)=A\,e^{-\gamma t}$", 90, 76, 13, INK, anchor="center", valign="middle")
    sx.text("target", 280, 240, 13, DIM, anchor="center")
    # above: leaves upwards above the term, bridges over and comes down onto the target's top
    eq2, box2 = np.array([370, 200, 490, 232]), np.array([560, 100, 640, 140])
    a2 = np.array([450.0, eq2[1] - 5])
    end2 = np.array([(box2[0] + box2[2]) / 2, box2[1] - 7])
    panel(eq2, 450, box2, a2, np.array([0.0, -1.0]), end2, np.array([0.0, 1.0]), 30)
    sx.tex(r"$x(t)=A\,e^{-\gamma t}$", 430, 216, 13, INK, anchor="center", valign="middle")
    sx.text("target", 600, 160, 13, DIM, anchor="center")
    # legend
    for k, (bend, col) in enumerate(BENDS):
        sx.line(40 + 120 * k, 262, 64 + 120 * k, 262, stroke=col, width=1.4)
        sx.text(f"bend {bend}", 70 + 120 * k, 266, 13, INK)
