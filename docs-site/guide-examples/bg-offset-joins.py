import math
from splinx import draw as sx

# One corner of a stroke of half-width d and the three ways of filling the wedge its offset edges leave open on
# the outside of the turn: an arc of radius d, a straight bevel, and a miter whose tip lies d / cos(theta/2) out.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
D, TURN = 20.0, math.radians(100)

def corner(cx, kind):
    C = (cx + 40, 150.0)
    d1 = (1.0, 0.0)
    d2 = (math.cos(TURN), -math.sin(TURN))
    A = (C[0] - 110, C[1])
    B = (C[0] + 110 * d2[0], C[1] + 110 * d2[1])
    # outward normals: away from the side the path turns to
    n1, n2 = (0.0, D), (-d2[1] * D, d2[0] * D)
    if n2[0] * d1[0] + n2[1] * d1[1] < 0:
        n2 = (-n2[0], -n2[1])
    off = lambda p, n, k=1: (p[0] + k * n[0], p[1] + k * n[1])
    bis = ((n1[0] + n2[0]) / 2, (n1[1] + n2[1]) / 2)
    bl = math.hypot(*bis)
    reach = D / math.cos(TURN / 2)
    tip = (C[0] + bis[0] / bl * reach, C[1] + bis[1] / bl * reach)
    inner = (C[0] - bis[0] / bl * reach, C[1] - bis[1] / bl * reach)
    a1, a2 = math.atan2(n1[1], n1[0]), math.atan2(n2[1], n2[0])
    if kind == "round":
        steps = 24
        if a2 - a1 > math.pi:
            a2 -= 2 * math.pi
        if a1 - a2 > math.pi:
            a2 += 2 * math.pi
        join = [(C[0] + D * math.cos(a1 + (a2 - a1) * k / steps), C[1] + D * math.sin(a1 + (a2 - a1) * k / steps))
                for k in range(steps + 1)]
    elif kind == "bevel":
        join = [off(C, n1), off(C, n2)]
    else:
        join = [off(C, n1), tip, off(C, n2)]
    band = [off(A, n1), *join, off(B, n2), off(B, n2, -1), inner, off(A, n1, -1)]
    sx.poly(band, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
    sx.poly([C, *join], closed=True, fill="#FDF0E7", stroke=ORANGE, width=1.4)
    sx.poly([A, C, B], stroke=INK, width=1.2)
    sx.dot(C[0], C[1], 2.6, col=INK)
    sx.text(kind, cx - 5, 204, 13, DIM, anchor="center")
    return C, n1, n2, d1, d2, tip, reach

with sx.doc("bg-offset-joins", 660, 220):
    C, n1, *_ = corner(90, "round")
    sx.line(C[0], C[1], C[0] + n1[0], C[1] + n1[1], stroke=INK, width=0.9, dash=[2, 2])
    sx.tex("$d$", C[0] - 9, C[1] + 15, 13, INK, anchor="right", valign="middle")
    corner(300, "bevel")
    C, n1, n2, d1, d2, tip, reach = corner(510, "miter")
    sx.line(C[0], C[1], tip[0], tip[1], stroke=INK, width=0.9, dash=[2, 2])
    sx.tex(r"$\dfrac{d}{\cos(\theta/2)}$", tip[0] + 12, tip[1] + 2, 13, INK, valign="middle")
    # the turning angle: the incoming direction carried on, against the outgoing one
    sx.line(C[0], C[1], C[0] + 44, C[1], stroke=DIM, width=0.9, dash=[3, 2])
    sx.arc(C[0], C[1], 30, 0, math.degrees(TURN), stroke=INK, width=0.9)
    mid = math.radians(28)
    sx.tex(r"$\theta$", C[0] + 38 * math.cos(mid), C[1] - 38 * math.sin(mid), 13, INK, anchor="left", valign="middle")
