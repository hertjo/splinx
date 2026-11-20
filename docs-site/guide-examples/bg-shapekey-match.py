import math

from splinx import draw as sx
from splinx.anim.morphs import parse_path, path_d
from splinx.client import Session

# A smooth blob (six anchors, starting at the bottom) and a five-pointed star (ten anchors, starting at its top
# point), matched by the engine's shape-key correspondence (anim.morph): both get the same anchors, spread by arc
# length, and the star is turned to the offset of least cost (a) or kept as drawn, first anchor to first anchor (b).
# Grey lines join the anchors that become each other; the in-betweens below are the engine's own (rigid, bend 50).
INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#B5B3C6"


def blob_d(r=46.0):
    radii = [1.0, 0.82, 1.08, 0.9, 1.04, 0.86]
    pts = [(r * radii[k] * math.sin(2 * math.pi * k / 6), r * radii[k] * math.cos(2 * math.pi * k / 6)) for k in range(6)]
    n, d = len(pts), []
    for i in range(n):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[(i + 1) % n], pts[(i + 2) % n]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        d.append(f"C{c1[0]:.2f} {c1[1]:.2f} {c2[0]:.2f} {c2[1]:.2f} {p2[0]:.2f} {p2[1]:.2f}")
    return f"M{pts[0][0]:.2f} {pts[0][1]:.2f} " + " ".join(d) + " Z"


def star_d(r=50.0):
    pts = [((r if k % 2 == 0 else r * 0.45) * math.sin(math.pi * k / 5), -(r if k % 2 == 0 else r * 0.45) * math.cos(math.pi * k / 5)) for k in range(10)]
    return "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + " Z"


def moved(d, dx, dy, k=1.0):
    return path_d([(seg * k + [dx, dy], closed) for seg, closed in parse_path(d)])


def anchors(d):
    return [tuple(seg[:, 0][i]) for seg, _ in parse_path(d) for i in range(len(seg))]


s = Session()
try:
    s.ex("file.new", width=100, height=100)
    good = s.ex("anim.morph", **{"from": blob_d(), "to": star_d(), "at": [0, 0.25, 0.5, 0.75, 1]})
    bad = s.ex("anim.morph", **{"from": blob_d(), "to": star_d(), "at": [0, 0.25, 0.5, 0.75, 1], "firstVertex": True})
finally:
    s.close()

with sx.doc("bg-shapekey-match", 700, 330):
    ses = sx.session()
    for col, (tag, m) in enumerate((("(a)", good), ("(b)", bad))):
        x0 = 350 * col
        sx.text(tag, x0 + 20, 24, 13, INK)
        ax, bx, cy = x0 + 95, x0 + 255, 98
        for (pa, pb) in zip(anchors(m["from"]), anchors(m["to"])):
            sx.line(pa[0] + ax, pa[1] + cy, pb[0] + bx, pb[1] + cy, stroke=GREY, width=0.7)
        ses.queue("path.create", d=moved(m["from"], ax, cy), appearance={"fill": None, "stroke": BLUE, "width": 1.8})
        ses.queue("path.create", d=moved(m["to"], bx, cy), appearance={"fill": None, "stroke": ORANGE, "width": 1.8})
        (a0, b0) = anchors(m["from"])[0], anchors(m["to"])[0]
        sx.circle(a0[0] + ax, a0[1] + cy, 3.2, fill=INK, stroke=None)
        sx.circle(b0[0] + bx, b0[1] + cy, 3.2, fill=INK, stroke=None)
        sx.text(f"{m['anchors']} anchors, {m['crossings']} crossings", x0 + 175, 176, 11, DIM, anchor="center")
        for k, d in enumerate(m["shapes"]):
            ses.queue("path.create", d=moved(d, x0 + 55 + 60 * k, 250, 0.48), appearance={"fill": BLUE, "stroke": None})
        for k, u in enumerate(("0", "¼", "½", "¾", "1")):
            sx.text(u, x0 + 55 + 60 * k, 300, 10, DIM, anchor="center")
