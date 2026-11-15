# Examples for splinx.diagram.paths. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% PathBuilder
from splinx import draw as sx
from splinx.diagram.paths import PathBuilder

# A cubic curve whose four control points are free circles: as the optimiser places them, the curve follows.
D = sx.Penrose(340, 220, seed=6)
P = [D.circle(r=6, fill=c) for c in ("#16143C", "#E8590C", "#E8590C", "#16143C")]
D.ensure("leftOf", P[0], P[3], 200)
D.ensure("above", P[1], P[0], 60)
D.ensure("below", P[2], P[3], 60)
for i, p in enumerate(P):
    for q in P[:i]:
        D.ensure("disjoint", p, q, 50)
hull = D.polyline([lambda p=p: p.center for p in P], stroke="#B8B6CC", stroke_width=1, dash=[4, 3])
curve = D.polyline(lambda: PathBuilder().moveTo(P[0].center).bezierCurveTo(P[1].center, P[2].center, P[3].center)
                   .getPath(), stroke="#3B5BDB", stroke_width=2.5)
D.shapes[:] = [hull, curve, *P]
D.solve()
with sx.doc("diagram-paths-PathBuilder", 340, 220):
    D()

# %% PathData
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad
from splinx.diagram.paths import PathData

# One path of two pieces: a closed triangle through three free points and, as a second open piece, its medians.
D = sx.Penrose(320, 220, seed=2)
V = [D.circle(r=5, fill="#16143C") for _ in range(3)]
for i, v in enumerate(V):
    for w in V[:i]:
        D.ensure("disjoint", v, w, 110)


def triangle():
    a, b, c = (v.center for v in V)
    medians = ad.stack([a, (b + c) * 0.5, b, (a + c) * 0.5, c, (a + b) * 0.5])
    return PathData([(ad.stack([a, b, c]), True), (medians, False)])


shape = D.polyline(triangle, fill="#EEF2FF", stroke="#3B5BDB", stroke_width=1.5)
D.shapes.insert(0, D.shapes.pop())
D.solve()
with sx.doc("diagram-paths-PathData", 320, 220):
    D()
    pieces = shape.pieces()
    sx.text(f"{len(pieces)} pieces: closed {[c for _, c in pieces]}", 160, 212, 10, "#16143C", anchor="center")

# %% Seg
from splinx import draw as sx
from splinx.diagram import ad, paths
from splinx.diagram.paths import Seg

# Two free lines at right angles from one point; the right-angle mark is computed from them as segments (Seg),
# and equal-length ticks are drawn across each.
D = sx.Penrose(300, 220, seed=5)
a = D.line(stroke="#3B5BDB", stroke_width=2)
b = D.line(start=lambda: a.start, stroke="#3B5BDB", stroke_width=2)
D.ensure("perpendicular", a, b)
D.ensure("minSize", a, 50)
D.encourage(lambda: (ad.norm(a.end - a.start) - ad.norm(b.end - b.start)) ** 2)   # equal lengths
D.polyline(lambda: paths.orientedSquare(Seg(a.start, a.end), Seg(b.start, b.end), a.start, 14),
           fill="#FFE8D6", stroke="#E8590C", stroke_width=1.2)
for l in (a, b):
    D.polyline(lambda l=l: paths.ticksOnLine(l.start, l.end, 5, 2, 7), stroke="#16143C", stroke_width=1.2)
D.solve()
with sx.doc("diagram-paths-Seg", 300, 220):
    D()
