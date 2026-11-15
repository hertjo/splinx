import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine

# Two discs of four anchors each, united by the engine. The sweep cuts both outlines at every crossing and every
# vertical turning point; afterwards the pieces that came from one input curve are joined back into that curve, so
# the result keeps the inputs' own anchors on its boundary plus one anchor at each crossing.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R = 70


def disc_d(cx, cy):
    k = 0.5523 * R
    return (f"M{cx + R},{cy} C{cx + R},{cy + k} {cx + k},{cy + R} {cx},{cy + R} "
            f"C{cx - k},{cy + R} {cx - R},{cy + k} {cx - R},{cy} C{cx - R},{cy - k} {cx - k},{cy - R} {cx},{cy - R} "
            f"C{cx + k},{cy - R} {cx + R},{cy - k} {cx + R},{cy} Z")


def anchors_of(node, out):
    kind = node["kind"]
    if kind.get("type") == "path":
        for sp in kind["path"]["subpaths"]:
            out.append(sp["anchors"])
    for c in kind.get("children", []):
        anchors_of(c, out)


def curve(A):
    P = []
    for a, b in zip(A, A[1:] + A[:1]):
        c = [np.array(a["p"]), np.array(a.get("out", a["p"])), np.array(b.get("in", b["p"])), np.array(b["p"])]
        t = np.linspace(0, 1, 30)[:, None]
        P.append((1 - t) ** 3 * c[0] + 3 * (1 - t) ** 2 * t * c[1] + 3 * (1 - t) * t ** 2 * c[2] + t ** 3 * c[3])
    return np.concatenate(P)


centres = [(150.0, 110.0), (240.0, 110.0)]
s = _engine()
r = s.ex("file.new", width=640, height=300)
try:
    ids = [s.ex("path.create", d=disc_d(*c), closed=True)["id"] for c in centres]
    s.ex("select.set", ids=ids)
    res = s.ex("object.pathfinder.unite")
    subs = []
    for i in res["ids"]:
        anchors_of(s.ex("document.node", id=i), subs)
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-boolean-anchors", 640, 230):
    # left: the inputs with their anchors
    for cx, cy in centres:
        a = np.linspace(0, 2 * np.pi, 120)
        sx.poly(np.c_[cx + R * np.cos(a), cy + R * np.sin(a)], closed=True, fill=None, stroke=BLUE, width=1.3)
        for k in range(4):
            sx.dot(cx + R * np.cos(k * np.pi / 2), cy + R * np.sin(k * np.pi / 2), 3.2, INK)
    sx.text("two discs: 8 anchors", 195, 215, 13, DIM, anchor="center")
    off = np.array([250.0, 0.0])
    n = 0
    for A in subs:
        sx.poly(curve(A) + off, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)
        for a in A:
            p = np.array(a["p"]) + off
            crossing = abs(p[0] - off[0] - 195) < 1
            sx.dot(p[0], p[1], 3.6 if crossing else 3.2, ORANGE if crossing else INK)
            n += 1
    sx.text(f"united: {n} anchors", 445, 215, 13, DIM, anchor="center")
    sx.text("crossing", 445, 24, 13, ORANGE, anchor="center")
