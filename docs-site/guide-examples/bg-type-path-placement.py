import re
import numpy as np
from splinx import draw as sx
from splinx.plaintext import textw, _layout

# Type on a path as Splinx places it: each glyph's middle (pen + half its advance) goes to that arc length on the
# path. Rainbow turns the whole glyph to the tangent there; Skew turns only its x axis and keeps its uprights
# vertical. Glyph outlines and advances come from the real layout of the string.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
TEXT, SIZE = "type set along a curve", 22.0
k = SIZE / 10.0

def flatten(d):
    out, cur, start = [], None, None
    toks = re.findall(r"[MCZ]|-?[\d.]+", d)
    i, poly = 0, []
    while i < len(toks):
        t = toks[i]
        if t == "M":
            if poly:
                out.append(poly)
            cur = np.array([float(toks[i + 1]), float(toks[i + 2])])
            poly, i = [cur], i + 3
        elif t == "C":
            P = [cur] + [np.array([float(toks[i + 1 + 2 * j]), float(toks[i + 2 + 2 * j])]) for j in range(3)]
            for u in np.linspace(0, 1, 7)[1:]:
                poly.append((1 - u) ** 3 * P[0] + 3 * (1 - u) ** 2 * u * P[1] + 3 * (1 - u) * u ** 2 * P[2] + u ** 3 * P[3])
            cur, i = P[3], i + 7
        else:
            i += 1
    if poly:
        out.append(poly)
    return out

glyphs = [flatten(d) for d, _ in _layout(TEXT, "Inter", "Regular", 0, None)["paths"]]
chars = [i for i, c in enumerate(TEXT) if c != " "]
pens, advs = [], []
for i in chars:
    a = textw(TEXT[i], SIZE)
    pens.append(textw(TEXT[: i + 1], SIZE) - a)
    advs.append(a)

def bez(P, u):
    u = u[:, None]
    return (1 - u) ** 3 * P[0] + 3 * (1 - u) ** 2 * u * P[1] + 3 * (1 - u) * u ** 2 * P[2] + u ** 3 * P[3]

def placer(P):
    u = np.linspace(0, 1, 2001)
    pts = bez(np.array(P, float), u)
    s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(pts, axis=0).T))])
    def at(L):
        j = min(np.searchsorted(s, L), len(s) - 1)
        j = max(j, 1)
        d = pts[j] - pts[j - 1]
        return pts[j], d / np.hypot(*d)
    return pts, s[-1], at

def draw(P, mode, label):
    pts, total, at = placer(P)
    sx.poly([tuple(p) for p in pts], fill=None, stroke=DIM, width=1.0)
    s0 = (total - textw(TEXT, SIZE)) / 2
    for g, pen, adv in zip(glyphs, pens, advs):
        mid = s0 + pen + adv / 2
        p, t = at(mid)
        polys = []
        for poly in g:
            Q = []
            for q in poly:
                x, y = q[0] * k - (pen + adv / 2), q[1] * k
                if mode == "rainbow":
                    Q.append((p[0] + x * t[0] - y * t[1], p[1] + x * t[1] + y * t[0]))
                else:
                    Q.append((p[0] + x * t[0], p[1] + x * t[1] + y))
            polys.append(Q)
        sx.multi(polys, closed=True, fill=INK, stroke=None)  # lint-ok: glyphs sit on their path
        sx.circle(p[0], p[1], 2.0, fill=ORANGE, stroke=None)  # lint-ok: the dot marks where the glyph's middle lands
    sx.text(label, (P[0][0] + P[3][0]) / 2, 236, 13, DIM, anchor="center")

with sx.doc("bg-type-path-placement", 640, 250):
    draw([(30, 200), (50, 60), (280, 60), (300, 200)], "rainbow", "Rainbow: each glyph turned to the tangent")
    draw([(340, 200), (360, 60), (590, 60), (610, 200)], "skew", "Skew: uprights stay vertical")
