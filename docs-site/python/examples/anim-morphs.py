# Examples for splinx.anim.morphs. Each cell starts with "# %% <name>" and runs on its own; the figure or video it
# writes is shown.

# %% morph
from splinx import draw as sx

sq = lambda: sx.rect(110, 40, 80, 80, radius=4, fill="#3B5BDB", stroke=None)
star = lambda: sx.star(150, 80, 50, fill="#E8862A", stroke=None)


def scene(t):                                               # a scene as a function of t: draw the in-between
    sx.morph(sq, star, min(1.0, max(0.0, 1.6 * t - 0.3)))


sx.Anim("morph", 300, 160, scene=scene, duration=2.0, fps=12).mp4()

# %% Morph
from splinx import draw as sx
from splinx.anim.morphs import Morph

a = lambda: sx.circle(40, 60, 30, fill="#3B5BDB", stroke=None)
b = lambda: sx.poly([(10, 90), (40, 30), (70, 90)], closed=True, fill="#E8862A", stroke=None)
m = Morph(a, b)                                             # the correspondence, computed once
with sx.doc("morph-strip", 420, 130):
    for k, s in enumerate([0, 0.25, 0.5, 0.75, 1]):
        sx.Drawing(m.items(s)).shifted(80 * k, 0)()        # the in-between at s, moved along the strip
        sx.text(f"s = {s:g}", 40 + 80 * k, 115, 10, "#6C6A8E", anchor="center")

# %% key
from splinx import draw as sx


def before():
    with sx.key("sun"):
        sx.circle(70, 80, 30, fill="#E8862A", stroke=None)
    with sx.key("moon"):
        sx.circle(230, 80, 20, fill="#3B5BDB", stroke=None)


def after():                                                # drawn in the other order: keys still pair them
    with sx.key("moon"):
        sx.circle(70, 80, 20, fill="#3B5BDB", stroke=None)
    with sx.key("sun"):
        sx.circle(230, 80, 30, fill="#E8862A", stroke=None)


sx.add(before)
sx.wait(0.3)
sx.play(sx.Transform(before, after, arc=90), duration=1.6)
sx.wait(0.4)
sx.Anim("key", 300, 160, fps=12).mp4()

# %% capture
from splinx import draw as sx


def label():
    sx.rect(20, 20, 140, 60, radius=8, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    sx.tex(r"$x^2+1$", 90, 58, 20, anchor="center")


d = sx.capture(label)                                       # the shapes it draws, nothing sent to the engine
with sx.doc("capture", 330, 110):
    d()                                                     # a Drawing draws itself when called
    sx.text(f"{len(d.items)} shapes", 90, 100, 10, "#6C6A8E", anchor="center")
    for it in d.items:                                      # each shape's box, on a copy to the right
        x0, y0, x1, y1 = it.bbox()
        sx.rect(x0 + 150, y0, x1 - x0, y1 - y0, fill=None, stroke="#E8862A", width=0.6)

# %% Drawing
from splinx import draw as sx
from splinx.anim.morphs import Drawing

star = sx.capture(lambda: sx.star(40, 50, 24, fill="#3B5BDB", stroke=None))
row = Drawing([it for k in range(5) for it in star.shifted(60 * k, 0).items])   # moved copies, as one Drawing
with sx.doc("drawing", 330, 110):
    row()                                                   # calling a Drawing draws it
    x0, y0, x1, y1 = row.bbox()
    sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke="#E8862A", width=0.8, dash=[3, 2])
    sx.text(f"{len(row.items)} items, bbox {x1 - x0:.0f} x {y1 - y0:.0f} pt", (x0 + x1) / 2, y1 + 18, 9,
            "#6C6A8E", anchor="center")

# %% Item
import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import Drawing, Item

segs = np.array([[[20, 80], [20, 20], [100, 20], [100, 80]],          # one subpath of two cubic segments
                 [[100, 80], [100, 120], [20, 120], [20, 80]]], float)
look = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 1.5, "dash": None, "cap": "butt", "opacity": 100}
it = Item([(segs, True)], look)
with sx.doc("item", 300, 140):
    Drawing([it, it.transformed(np.array([[0.6, 0, 150], [0, 0.6, 30]]))])()   # an item and a scaled copy
    for p in it.points():
        sx.circle(*p, 2.5, fill="#E8862A", stroke=None)
    sx.text("item.transformed(M)", 200, 120, 9, "#6C6A8E", anchor="center")

# %% lerp_color
from splinx import draw as sx

a, b = "#3B5BDB", "#F6D58A"
with sx.doc("lerp-color", 320, 90):
    for k in range(11):
        sx.rect(20 + 26 * k, 20, 24, 40, fill=sx.lerp_color(a, b, k / 10), stroke=None)   # mixed in OKLab
    sx.text("lerp_color(a, b, t), t = 0 … 1", 160, 78, 10, "#6C6A8E", anchor="center")

# %% parse_path
from splinx import draw as sx
from splinx.anim.morphs import Drawing, Item, parse_path

d = "M 20 100 C 40 20 120 20 140 100 Q 190 150 240 60 L 280 100"
subs = parse_path(d)                                        # [(segments (n, 4, 2), closed)]
segs = subs[0][0]
look = {"fill": None, "stroke": "#3B5BDB", "width": 2, "dash": None, "cap": "round", "opacity": 100}
with sx.doc("parse-path", 300, 140):
    Drawing([Item(subs, look)])()
    for s in segs:                                          # each cubic's control polygon
        sx.poly(s, stroke="#C9CCDA", width=0.7, dash=[2, 2])
        sx.circle(*s[0], 3, fill="#E8862A", stroke=None)
        sx.circle(*s[1], 2, fill="#9FD3F5", stroke=None)
        sx.circle(*s[2], 2, fill="#9FD3F5", stroke=None)
    sx.text(f"{len(segs)} cubic segments", 150, 132, 10, "#6C6A8E", anchor="center")

# %% path_d
import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import path_d

t = np.linspace(0, 2 * np.pi, 7)[:-1]
pts = np.c_[150 + 40 * np.cos(t), 55 + 40 * np.sin(t)]
segs = np.stack([pts, pts + (np.roll(pts, -1, 0) - pts) / 3, pts + 2 * (np.roll(pts, -1, 0) - pts) / 3,
                 np.roll(pts, -1, 0)], 1)                   # a hexagon as six straight cubics
d = path_d([(segs, True)], digits=0)                        # back to SVG path data
with sx.doc("path-d", 300, 160):
    sx.poly(pts, closed=True, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    for k in range(0, len(d), 48):
        sx.text(d[k:k + 48], 150, 112 + 12 * (k // 48), 8, "#16143C", anchor="center", font="Menlo")

# %% partial
import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import Drawing, Item, parse_path, partial

segs = parse_path("M 10 60 C 30 0 60 0 70 40 C 80 80 110 80 120 20")[0][0]
look = {"fill": None, "stroke": "#3B5BDB", "width": 2.5, "dash": None, "cap": "round", "opacity": 100}
with sx.doc("partial", 470, 110):
    for k, p in enumerate([0.25, 0.5, 0.75, 1.0]):
        ghost = Item([(segs, False)], dict(look, stroke="#E5E3EC"))
        part = Item([(partial(segs, p), False)], look)      # the first fraction p, by arc length
        Drawing([ghost, part]).shifted(115 * k, 10)()
        sx.text(f"p = {p:g}", 65 + 115 * k, 104, 10, "#6C6A8E", anchor="center")

# %% resample
from splinx import draw as sx
from splinx.anim.morphs import Drawing, Item, parse_path, resample

segs = parse_path("M 20 90 C 20 10 140 10 140 90")[0][0]
look = {"fill": None, "stroke": "#3B5BDB", "width": 1.5, "dash": None, "cap": "round", "opacity": 100}
with sx.doc("resample", 340, 120):
    for k, m in enumerate([1, 8]):
        s = resample(segs, m)                               # the same curve as m segments of about equal length
        Drawing([Item([(s, False)], look)]).shifted(170 * k, 0)()
        for q in s:
            sx.circle(q[0][0] + 170 * k, q[0][1], 3, fill="#E8862A", stroke=None)
        sx.circle(s[-1][3][0] + 170 * k, s[-1][3][1], 3, fill="#E8862A", stroke=None)
        sx.text(f"{m} segment{'s' if m > 1 else ''}", 80 + 170 * k, 110, 10, "#6C6A8E", anchor="center")
