import numpy as np
from splinx import draw as sx
from splinx.client import Session

# A blend of two discs with five steps, its spine bent upwards by one added point. The engine places step k at
# arc length t_k L along the spine, with t_k = k / (n + 1); the figure draws the blend's own expanded steps and
# its spine as the engine reports them, and marks the share t_k under each step.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R = 15


def disc_d(cx, cy, r):
    k = 0.5523 * r
    return (f"M{cx + r},{cy} C{cx + r},{cy + k} {cx + k},{cy + r} {cx},{cy + r} "
            f"C{cx - k},{cy + r} {cx - r},{cy + k} {cx - r},{cy} C{cx - r},{cy - k} {cx - k},{cy - r} {cx},{cy - r} "
            f"C{cx + k},{cy - r} {cx + r},{cy - k} {cx + r},{cy} Z")


def cubic(p0, p1, p2, p3, n=40):
    t = np.linspace(0, 1, n)[:, None]
    return (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t ** 2 * p2 + t ** 3 * p3


def colour(node):
    for it in node["appearance"]["items"]:
        if it["kind"] == "fill":
            c = it["paint"]["color"]
            return "#%02X%02X%02X" % tuple(round(c[k] * 255) for k in "rgb")


def centre(node):
    P = np.array([a["p"] for sp in node["kind"]["path"]["subpaths"] for a in sp["anchors"]])
    return (P.min(0) + P.max(0)) / 2


s = Session()
s.sources = False
r = s.ex("file.new", width=640, height=260)
try:
    ids = []
    for (cx, cy), col in [((70, 190), BLUE), ((570, 190), ORANGE)]:
        i = s.ex("path.create", d=disc_d(cx, cy, R), closed=True)["id"]
        s.ex("select.set", ids=[i])
        s.ex("paint.setFill", color=col)
        ids.append(i)
    s.ex("select.set", ids=ids)
    b = s.ex("object.blend.make", steps=5, orientation="page")["id"]
    s.ex("select.set", ids=[b])
    k = s.ex("object.blend.spine.addAnchor", id=b, x=320, y=190)["anchor"]
    s.ex("object.blend.spine.moveAnchor", id=b, anchor=k, x=300, y=50)
    s.ex("object.blend.spine.moveAnchor", id=b, anchor=k, handle="out", x=420, y=50)
    spine = s.ex("object.blend.info")["spine"]["anchors"]
    g = s.ex("object.blend.expand")["ids"][0]
    steps = s.ex("document.node", id=g)["kind"]["children"]
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-blend-spine", 640, 260):
    pts = []
    for a, c in zip(spine, spine[1:]):
        p0, p3 = np.array([a["x"], a["y"]]), np.array([c["x"], c["y"]])
        pts.append(cubic(p0, np.array(a["out"]), np.array(c["in"]), p3))
    sx.poly(np.concatenate(pts), stroke=DIM, width=1.0, dash=[4, 3])
    n = len(steps) - 2
    for j, node in enumerate(steps):
        c = centre(node)
        sx.circle(c[0], c[1], R, fill=colour(node), stroke=INK, width=0.8)
        lab = "0" if j == 0 else ("1" if j == n + 1 else rf"t_{j} = {j}/{n + 1}")
        sx.tex(f"${lab}$", c[0], c[1] + R + 26, 15, INK if 0 < j <= n else DIM, anchor="center")
    sx.text("key A", 70, 252, 14, DIM, anchor="center")
    sx.text("key B", 570, 252, 14, DIM, anchor="center")
