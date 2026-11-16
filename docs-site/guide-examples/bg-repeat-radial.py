import numpy as np
from splinx import draw as sx
from splinx.client import Session

# Two radial repeats of one small shape, made and expanded by the engine: eight instances round a full circle,
# a step of 360°/8, and five instances from 0° to 180°, a step of 180°/(5 − 1), so that both ends of the arc
# get an instance. The first instance is filled orange.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"


def leaf(cx, cy, rx=7.0, ry=17.0):
    kx, ky = 0.5523 * rx, 0.5523 * ry
    return (f"M{cx},{cy - ry} C{cx + kx},{cy - ry} {cx + rx},{cy - ky} {cx + rx},{cy} "
            f"C{cx + rx},{cy + ky} {cx + kx},{cy + ry} {cx},{cy + ry} C{cx - kx},{cy + ry} {cx - rx},{cy + ky} {cx - rx},{cy} "
            f"C{cx - rx},{cy - ky} {cx - kx},{cy - ry} {cx},{cy - ry} Z")


def instances(opts):
    s = Session()
    s.sources = False
    r = s.ex("file.new", width=640, height=300)
    try:
        a = s.ex("path.create", d=leaf(0, -70), closed=True)["id"]
        s.ex("select.set", ids=[a])
        rep = s.ex("object.repeat.radial", instances=opts["instances"], radius=70)["id"]
        s.ex("select.set", ids=[rep])
        s.ex("object.repeat.options", **opts)
        g = s.ex("object.repeat.expand")["ids"][0]
        node = s.ex("document.node", id=g)
    finally:
        s.ex("file.close", index=r["index"])
        s.close()
    out = []
    for inst in node["kind"]["children"]:
        while "path" not in inst["kind"]:
            inst = inst["kind"]["children"][0]
        sp = inst["kind"]["path"]["subpaths"][0]["anchors"]
        pts = []
        for a, b in zip(sp, sp[1:] + sp[:1]):
            p0, p1, p2, p3 = (np.array(v, float) for v in (a["p"], a.get("out", a["p"]), b.get("in", b["p"]), b["p"]))
            t = np.linspace(0, 1, 16)[:, None]
            pts.append((1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t ** 2 * p2 + t ** 3 * p3)
        out.append(np.concatenate(pts))
    return out


full = instances({"instances": 8, "center": [0, 0]})
half = instances({"instances": 5, "center": [0, 0], "startAngle": 0, "endAngle": 180})

with sx.doc("bg-repeat-radial", 640, 260):
    for cx, shapes, lab in [(165, full, r"360^\circ / 8 = 45^\circ"), (475, half, r"180^\circ / (5 - 1) = 45^\circ")]:
        c = np.array([cx, 112.0])
        a = np.linspace(0, 2 * np.pi, 120)
        sx.poly(np.c_[cx + 70 * np.cos(a), 112 + 70 * np.sin(a)], closed=True, fill=None, stroke=DIM, width=0.7, dash=[3, 3])
        for i, P in enumerate(shapes):
            sx.poly(P + c, closed=True, fill=ORANGE if i == 0 else "#EEF1FB", stroke=BLUE, width=1.1)
        sx.dot(cx, 112, 2.6, col=INK)
        sx.tex(f"${lab}$", cx, 240, 15, INK, anchor="center")
