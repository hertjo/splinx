import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine

# One densely sampled path (left) simplified by the engine's own Simplify at three tolerances. The anchor counts
# are the engine's; the faint line is the original under each result.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
u = np.linspace(0, 1, 120)
base = np.c_[u * 130, 60 - 34 * np.sin(u * 2 * np.pi * 1.3) * np.exp(-u * 0.6) + 5 * np.sin(u * 17)]


def d_of(P):
    return "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in P)


def anchors(node):
    out = []
    for sp in node["kind"]["path"]["subpaths"]:
        A = sp["anchors"]
        out.append(A)
    return out[0]


def curve(A, n=24):
    P = []
    for a, b in zip(A, A[1:]):
        c = [np.array(a["p"]), np.array(a.get("out", a["p"])), np.array(b.get("in", b["p"])), np.array(b["p"])]
        t = np.linspace(0, 1, n)[:, None]
        P.append((1 - t) ** 3 * c[0] + 3 * (1 - t) ** 2 * t * c[1] + 3 * (1 - t) * t ** 2 * c[2] + t ** 3 * c[3])
    return np.concatenate(P)


s = _engine()
r = s.ex("file.new", width=200, height=200)
results = []
try:
    for tol in (0.2, 1.0, 4.0):
        pid = s.ex("path.create", d=d_of(base))["id"]
        s.ex("select.set", ids=[pid])
        s.ex("object.path.simplify", tolerance=tol)
        results.append((tol, anchors(s.ex("document.node", id=pid))))
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-simplify-tolerance", 640, 190):
    cols = [20, 175, 330, 485]
    o = np.array([cols[0], 40])
    sx.poly(base + o, stroke=INK, width=1.2, fill=None)
    for p in base + o:
        sx.dot(p[0], p[1], 1.3, INK)
    sx.text(f"{len(base)} points", cols[0] + 65, 170, 13, DIM, anchor="center")
    for x, (tol, A) in zip(cols[1:], results):
        o = np.array([x, 40])
        sx.poly(base + o, stroke="#D5D8E5", width=2.4, fill=None)
        sx.poly(curve(A) + o, stroke=BLUE, width=1.4, fill=None)
        for a in A:
            sx.dot(a["p"][0] + o[0], a["p"][1] + o[1], 2.6, ORANGE)
        sx.text(f"{tol:g} pt: {len(A)} anchors", x + 65, 170, 13, DIM, anchor="center")
