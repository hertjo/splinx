import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine, _node_d

# Insetting a shape further than the radius of its tight bend. Moving every point d along the normal folds the
# inner curve over itself into a swallowtail (orange); Offset Path's Boolean step and its distance check leave the
# clean inset (blue), computed here by the engine's own Offset Path.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
D = 30.0
# a closed outline: a wide body with a tight rounded bump on top (cubic segments, y down)
segs = [[(60, 250), (60, 170), (150, 150), (240, 150)],
        [(240, 150), (285, 150), (300, 55), (320, 55)],
        [(320, 55), (340, 55), (355, 150), (400, 150)],
        [(400, 150), (490, 150), (580, 170), (580, 250)],
        [(580, 250), (480, 250), (160, 250), (60, 250)]]
segs = [np.array(s, float) for s in segs]


def pts(c, n=200):
    u = np.linspace(0, 1, n)[:, None]
    p = (1 - u) ** 3 * c[0] + 3 * (1 - u) ** 2 * u * c[1] + 3 * (1 - u) * u ** 2 * c[2] + u ** 3 * c[3]
    d = 3 * (1 - u) ** 2 * (c[1] - c[0]) + 6 * (1 - u) * u * (c[2] - c[1]) + 3 * u ** 2 * (c[3] - c[2])
    return p, d


def dpath(ss):
    out = f"M{ss[0][0][0]},{ss[0][0][1]} "
    for c in ss:
        out += "C" + " ".join(f"{x},{y}" for x, y in c[1:]) + " "
    return out + "Z"


s = _engine()
r = s.ex("file.new", width=640, height=300)
try:
    pid = s.ex("path.create", d=dpath(segs), closed=True)["id"]
    s.ex("select.set", ids=[pid])
    res = s.ex("object.path.offsetPath", offset=-D, joins="round")
    inset = " ".join(_node_d(s.ex("document.node", id=i)) for i in res["ids"])
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-offset-inner-loops", 640, 290):
    outline = np.concatenate([pts(c)[0] for c in segs])
    sx.poly(outline, closed=True, fill="#EEF1FB", stroke=INK, width=1.4)
    sx.session().queue("path.create", d=inset, closed=True,
                       appearance={"fill": "#C8D2F5", "stroke": BLUE, "width": 1.6, "join": "round"})
    naive = []
    for c in segs:
        p, d = pts(c)
        n = np.c_[-d[:, 1], d[:, 0]] / np.linalg.norm(d, axis=1)[:, None]
        naive.append(p + D * n)  # the outline runs clockwise on screen, so +n points inwards
    sx.poly(np.concatenate(naive), closed=True, fill=None, stroke=ORANGE, width=1.2, dash=[4, 2])
    sx.text("every point moved by d: loops", 372, 102, 13, ORANGE, anchor="left")
    sx.text("Offset Path", 150, 205, 13, BLUE, anchor="left")
    sx.text("original", 60, 278, 13, INK, anchor="left")
