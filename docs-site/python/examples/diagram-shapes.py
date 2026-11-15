# Examples for splinx.diagram.shapes. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.
# Shapes are made by a diagram (D.circle, D.rect…); their parameters are fixed, free ("?") or formulas of others.

# %% Circle
from splinx import draw as sx

# A fixed hub and five free circles, each touching it and none overlapping another.
D = sx.Penrose(320, 240, seed=3)
hub = D.circle(center=(160, 120), r=40, fill="#3B5BDB", opacity=80)
ring = [D.circle(fill="#DDEFFA", stroke="#3B5BDB", stroke_width=1.4) for _ in range(5)]
for i, c in enumerate(ring):
    D.ensure("touching", hub, c)
    D.ensure("minSize", c, 22)
    for d in ring[:i]:
        D.ensure("disjoint", c, d, 6)
D.solve()
with sx.doc("diagram-shapes-Circle", 320, 240):
    D()

# %% Rect
from splinx import draw as sx

# Three boxes of free width, left to right, each wrapping its label (a Text centred on the box).
D = sx.Penrose(420, 120, seed=1)
boxes = []
for word in ("data", "model", "prediction"):
    R = D.rect(height=40, fill="#EEF2FF", stroke="#3B5BDB", stroke_width=1.3)
    t = D.text(word, center=lambda R=R: R.center, size=13, color="#16143C")
    D.ensure("contains", R, t, 6)
    D.encourage(lambda R=R: R.width, weight=0.5)         # as narrow as the label allows (a formula, read lazily)
    boxes.append(R)
for a, b in zip(boxes, boxes[1:]):
    D.ensure("leftOf", a, b, 36)
    D.encourage(lambda a=a, b=b: (a.center[1] - b.center[1]) ** 2)   # on one line
    arrow = D.arrow(stroke="#16143C", stroke_width=1.2)
    D.encourage("centerArrow", arrow, a, b, 4)
D.solve()
with sx.doc("diagram-shapes-Rect", 420, 120):
    D()

# %% Ellipse
from splinx import draw as sx

# Three dots inside a free ellipse, kept apart; a fourth stays outside it.
D = sx.Penrose(320, 200, seed=2)
E = D.ellipse(fill="#EEF2FF", stroke="#3B5BDB", stroke_width=1.4)
D.ensure("minSize", E, 70)
inside = [D.circle(r=7, fill="#3B5BDB") for _ in range(3)]
for i, p in enumerate(inside):
    D.ensure("contains", E, p, 10)
    for q in inside[:i]:
        D.ensure("disjoint", p, q, 20)
out = D.circle(r=9, fill="#E8590C")
D.ensure("disjoint", E, out, 12)
D.solve()
with sx.doc("diagram-shapes-Ellipse", 320, 200):
    D()

# %% Line
from splinx import draw as sx

# Two lines from one point: the second starts where the first does (a formula) and must be perpendicular to it.
D = sx.Penrose(300, 220, seed=5)
a = D.line(stroke="#3B5BDB", stroke_width=2.5)
b = D.line(start=lambda: a.start, stroke="#E8590C", stroke_width=2.5)
D.ensure("perpendicular", a, b)
D.ensure("minSize", a, 60)
D.ensure("minSize", b, 45)
D.solve()
with sx.doc("diagram-shapes-Line", 300, 220):
    D()
    p = a.num("start")
    sx.circle(p[0], p[1], 4, fill="#16143C")

# %% Arrow
from splinx import draw as sx

# A cycle of three states; each arrow is encouraged to run from one circle to the next, just clear of both.
D = sx.Penrose(320, 220, seed=2)
S = [D.circle(r=26, fill="#EEF2FF", stroke="#3B5BDB", stroke_width=1.4) for _ in range(3)]
for i, s in enumerate(S):
    D.text("ABC"[i], center=lambda s=s: s.center, size=14, color="#16143C")
    for t in S[:i]:
        D.ensure("disjoint", s, t, 56)
for s, t in zip(S, S[1:] + S[:1]):
    A = D.arrow(stroke="#16143C", stroke_width=1.3)
    D.encourage("centerArrow", A, s, t, 5)
D.solve()
with sx.doc("diagram-shapes-Arrow", 320, 220):
    D()

# %% Polygon
import numpy as np
from splinx import draw as sx

# Hexagons of a fixed shape placed at free centres inside a frame, none overlapping.
hexagon = 26 * np.c_[np.cos(np.arange(6) * np.pi / 3), np.sin(np.arange(6) * np.pi / 3)]
D = sx.Penrose(320, 200, seed=1)
frame = D.rect(center=(160, 100), width=300, height=180, fill=None, stroke="#B8B6CC", stroke_width=1)
cells = [D.polygon(hexagon, fill=c, stroke="#16143C", stroke_width=1)
         for c in ("#DDEFFA", "#9FD3F5", "#3B5BDB", "#96E0C2", "#FFE8D6")]
for i, h in enumerate(cells):
    D.ensure("contains", frame, h, 6)
    for g in cells[:i]:
        D.ensure("disjoint", h, g, 8)
D.solve()
with sx.doc("diagram-shapes-Polygon", 320, 200):
    D()

# %% Path
from splinx import draw as sx

# A closed path through the centres of three free circles: it follows them as they are laid out.
D = sx.Penrose(320, 220, seed=4)
V = [D.circle(r=8, fill="#3B5BDB") for _ in range(3)]
for i, v in enumerate(V):
    for w in V[:i]:
        D.ensure("disjoint", v, w, 120)
tri = D.polyline([lambda v=v: v.center for v in V], closed=True, fill="#EEF2FF", stroke="#3B5BDB", stroke_width=1.5)
D.shapes.insert(0, D.shapes.pop())                       # draw the path under the dots
D.solve()
with sx.doc("diagram-shapes-Path", 320, 220):
    D()

# %% Text
from splinx import draw as sx

# Labels placed by the optimiser: each just outside its dot, and clear of the other labels.
D = sx.Penrose(320, 200, seed=1)
names = ["origin", "focus", "vertex", "apex"]
dots = [D.circle(center=c, r=5, fill="#3B5BDB") for c in ((80, 130), (150, 100), (210, 120), (250, 70))]
labels = [D.text(n, size=12, color="#16143C") for n in names]
for i, (d, t) in enumerate(zip(dots, labels)):
    D.encourage("labelNear", t, d, 4)
    for e in dots:
        D.ensure("disjoint", t, e, 2)
    for u in labels[:i]:
        D.ensure("disjoint", t, u, 4)
D.solve()
with sx.doc("diagram-shapes-Text", 320, 200):
    D()

# %% Equation
from splinx import draw as sx

# Two LaTeX formulas in boxes, one above the other, joined by an arrow.
D = sx.Penrose(320, 220, seed=0)
f = D.equation(r"$\nabla \cdot \mathbf{E} = \rho/\varepsilon_0$", size=16, color="#16143C")
g = D.equation(r"$\oint_S \mathbf{E}\cdot d\mathbf{A} = Q/\varepsilon_0$", size=16, color="#16143C")
bf = D.rect(center=lambda: f.center, width=lambda: 2 * f.half()[0] + 20, height=lambda: 2 * f.half()[1] + 12, fill="#EEF2FF",
            stroke="#3B5BDB")
bg = D.rect(center=lambda: g.center, width=lambda: 2 * g.half()[0] + 20, height=lambda: 2 * g.half()[1] + 12, fill="#FFF4E6",
            stroke="#E8590C")
D.shapes[:] = [bf, bg, f, g]                             # boxes first, formulas on top
D.ensure("above", bf, bg, 50)
D.encourage(lambda: (f.center[0] - g.center[0]) ** 2)
A = D.arrow(stroke="#16143C", stroke_width=1.2)
D.encourage("centerArrow", A, bf, bg, 4)
D.solve()
with sx.doc("diagram-shapes-Equation", 320, 220):
    D()

# %% Group
from splinx import draw as sx

# Stripes clipped to a free circle (a Group with a clip), kept apart from a second, plain circle.
D = sx.Penrose(320, 200, seed=2)
lens = D.circle(r=60, stroke="#3B5BDB", stroke_width=1.5)
stripes = [D.line(start=(0, y), end=(320, y + 40), stroke="#3B5BDB", stroke_width=3, on_canvas=False)
           for y in range(-30, 200, 12)]
D.group(stripes, clip=lens)
rim = D.circle(center=lambda: lens.center, r=60, fill=None, stroke="#16143C", stroke_width=1.5)
other = D.circle(r=40, fill="#FFE8D6", stroke="#E8590C", stroke_width=1.5)
D.ensure("disjoint", lens, other, 30)
D.solve()
with sx.doc("diagram-shapes-Group", 320, 200):
    D()

# %% Image
import numpy as np
from PIL import Image as PILImage
from splinx import draw as sx

# A picture (a PNG written here) placed as a free box, beside a caption that must sit under it.
y, x = np.mgrid[0:90, 0:120]
rgb = np.stack([60 + 1.5 * x, 90 + y, 220 - x], -1).clip(0, 255).astype(np.uint8)
PILImage.fromarray(rgb).save("gradient.png")
D = sx.Penrose(300, 200, seed=1)
pic = D.image("gradient.png", width=120, height=90)
cap = D.text("a 120 × 90 picture", size=12, color="#16143C")
D.ensure("below", cap, pic, 8)
D.encourage(lambda: (cap.center[0] - pic.center[0]) ** 2)
D.encourage("nearPt", pic, (150, 80))
D.encourage("near", cap, pic, 14)                        # just under it
D.solve()
with sx.doc("diagram-shapes-Image", 300, 200):
    sx.rect(0, 0, 300, 200, radius=8, stroke="#DDE3F8", width=1)
    D()

# %% Shape
from splinx import draw as sx

# What every shape tells the constraints: its centre, its bounding box and points along its boundary.
D = sx.Penrose(360, 200, seed=3)
shapes = [D.circle(r=40, fill="#EEF2FF", stroke="#3B5BDB"),
          D.rect(width=90, height=60, fill="#EEF2FF", stroke="#3B5BDB"),
          D.ellipse(rx=50, ry=28, fill="#EEF2FF", stroke="#3B5BDB")]
for i, s in enumerate(shapes):
    for t in shapes[:i]:
        D.ensure("disjoint", s, t, 24)
D.solve()
with sx.doc("diagram-shapes-Shape", 360, 218):          # room below the layout for the labels
    D()
    for s in shapes:
        x0, y0, x1, y1 = s.bbox_v().value
        sx.rect(x0, y0, x1 - x0, y1 - y0, stroke="#E8590C", width=0.8, dash=[4, 3])
        for p in s.boundary_v().value:
            sx.circle(p[0], p[1], 2, fill="#3B5BDB")
        c = s.center_v().value
        sx.circle(c[0], c[1], 3, fill="#16143C")
        sx.text(s.kind, c[0], y1 + 14, 10, "#16143C", anchor="center")

# %% FreeInit
from splinx import draw as sx
from splinx.diagram.shapes import FreeInit

# A free radius that starts at 20 (dashed): the circle grows just enough to contain the box.
D = sx.Penrose(300, 200, seed=0)
box = D.rect(center=(150, 100), width=110, height=70, fill="#FFE8D6", stroke="#E8590C")
ring = D.circle(center=(150, 100), r=FreeInit(20), fill=None, stroke="#3B5BDB", stroke_width=2)
D.ensure("contains", ring, box, 4)
D.encourage(lambda: ring.r)                             # as small as allowed
D.solve()
with sx.doc("diagram-shapes-FreeInit", 300, 200):
    D()
    sx.circle(150, 100, 20, stroke="#3B5BDB", width=1, dash=[3, 3])
    sx.text(f"r: 20 → {float(ring.r):.1f}", 150, 192, 11, "#16143C", anchor="center")

# %% is_point
from splinx import draw as sx
from splinx.diagram.shapes import is_point

# Which parameters are points (two free numbers) and which are numbers (one): a free point starts anywhere on the
# canvas, a free size at a modest length.
keys = ["center", "r", "start", "end", "width", "height", "p0", "p3", "rx", "scale"]
with sx.doc("diagram-shapes-is_point", 340, 150):
    for i, k in enumerate(keys):
        x, y = 20 + 160 * (i // 5), 24 + 26 * (i % 5)
        pt = is_point(k)
        if pt:
            sx.circle(x + 6, y - 4, 5, fill="#3B5BDB")
        else:
            sx.line(x, y - 4, x + 12, y - 4, stroke="#E8590C", width=2.5)
        sx.text(f'is_point("{k}") = {pt}', x + 22, y, 11, "#16143C")
