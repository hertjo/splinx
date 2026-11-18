import numpy as np
from splinx import draw as sx

# A shadow on the floor, in the section through the light: each corner p of the solid slides along l, the direction
# towards the light, to the plane n . q = c, q = p - l (n . p - c) / (n . l). The floor lies d below the solid's lowest
# point. (a) A steep light: the cast corners (orange) span the shadow (dark band), the union of the cast faces.
# (b) A grazing light casts far: Bounds ends the floor at a square about the foot f of the solid's centre, here half
# as wide as the cast shadow would be, and the shadow is cut there (dashed: the part cut away).
INK, DIM, BLUE, ORANGE, PAPER, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#EEF1FB", "#B9BDCB"


def section(cx, top, angle, light_deg, half, label):
    # the solid: a square turned by `angle`, its section corners (y down)
    a = np.radians(angle)
    sq = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]]) * 30.0
    P = sq @ np.array([[np.cos(a), np.sin(a)], [-np.sin(a), np.cos(a)]]) + [cx, top + 46]
    floor = P[:, 1].max() + 44.0                       # d = 44 below the lowest point
    n = np.array([0.0, -1.0])                            # the floor's normal, up towards the solid
    l = np.array([-np.cos(np.radians(light_deg)), -np.sin(np.radians(light_deg))])  # up and to the left
    c = n @ [0, floor]
    cast = np.array([p - l * (n @ p - c) / (n @ l) for p in P])
    foot = np.array([P[:, 0].mean(), floor])
    lo, hi = cast[:, 0].min(), cast[:, 0].max()
    # the floor and its bounds
    reach = max(foot[0] + half + 14, cast[:, 0].max() + 10)
    sx.line(foot[0] - half - 14, floor, reach, floor, stroke=GREY, width=1.0)
    sx.line(foot[0] - half, floor, foot[0] + half, floor, stroke=INK, width=1.0)
    for e in (-half, half):
        sx.line(foot[0] + e, floor - 5, foot[0] + e, floor + 5, stroke=INK, width=1.0)
    # rays from the corners that bound the shadow
    for p, q in zip(P, cast):
        sx.line(*p, *q, stroke=ORANGE, width=0.8, dash=[1.6, 2.2])
    kept = (max(lo, foot[0] - half), min(hi, foot[0] + half))
    if lo < kept[0]:
        sx.line(lo, floor, kept[0], floor, stroke=DIM, width=3.2, dash=[3, 2.4])
    if hi > kept[1]:
        sx.line(kept[1], floor, hi, floor, stroke=DIM, width=3.2, dash=[3, 2.4])
    sx.line(kept[0], floor, kept[1], floor, stroke=INK, width=4.2)
    sx.poly(P, closed=True, fill=PAPER, stroke=BLUE, width=1.4)
    for q in cast:
        sx.circle(q[0], floor, 2.6, fill=ORANGE, stroke=None)  # lint-ok: cast corners on the floor
    # the light's direction, the normal, the foot and d
    base = P[np.argmin(P[:, 0])] + [-6, -20]
    sx.arrow(base, base + 34 * l, INK, w=1.0, head=4.5)
    sx.tex(r"$\mathbf{l}$", *(base + 34 * l + [-12, 2]), 14, INK)
    sx.arrow((foot[0], floor), (foot[0], floor - 26), BLUE, w=1.0, head=4.5)
    sx.tex(r"$\mathbf{n}$", foot[0] - 14, floor - 18, 14, BLUE)
    sx.circle(foot[0], floor, 2.2, fill=INK, stroke=None)  # lint-ok: the foot on the floor
    sx.tex(r"$f$", foot[0] + 5, floor + 17, 13, INK)
    low = P[np.argmax(P[:, 1])]
    xd = P[:, 0].min() - 14
    sx.line(xd, low[1], xd, floor, stroke=DIM, width=0.8)
    sx.line(xd - 3, low[1], xd + 3, low[1], stroke=DIM, width=0.8)
    sx.tex(r"$d$", xd - 11, (low[1] + floor) / 2 + 5, 13, DIM)
    sx.line(xd, low[1], low[0], low[1], stroke=DIM, width=0.5, dash=[1.5, 2])
    sx.text(label, foot[0] + (60 if foot[0] > 300 else 0), 216, 13, DIM, anchor="center")


with sx.doc("bg-shadow-cast", 690, 232):
    section(128, 40, 18, 66, 105, "(a) a steep light")
    section(400, 40, 18, 26, 110, "(b) a grazing light, cut at the bounds")
