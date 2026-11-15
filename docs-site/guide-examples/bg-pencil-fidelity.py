import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine

# One hand-drawn stroke given to the engine's path.freehand at three fidelities: the anchor counts and curves are
# the engine's. The faint line under each result is the raw stroke.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
rng = np.random.default_rng(7)
t = np.linspace(0, 1, 140)
raw = np.c_[8 + 175 * t, 75 - 45 * np.sin(t * 2 * np.pi * 1.1) * (1 - 0.3 * t) + 6 * np.sin(t * 23)]
raw = raw + rng.normal(0, 0.45, raw.shape)


def seg(c0, c1, c2, c3, m=30):
    u = np.linspace(0, 1, m)[:, None]
    return (1 - u) ** 3 * c0 + 3 * (1 - u) ** 2 * u * c1 + 3 * (1 - u) * u ** 2 * c2 + u ** 3 * c3


s = _engine()
r = s.ex("file.new", width=400, height=200)
out = []
try:
    for fid in (0.5, 1.5, 5.0):
        pid = s.ex("path.freehand", points=raw.tolist(), fidelity=fid)["id"]
        out.append((fid, s.ex("document.node", id=pid)["kind"]["path"]["subpaths"][0]["anchors"]))
finally:
    s.ex("file.close", index=r["index"])

with sx.doc("bg-pencil-fidelity", 640, 190):
    for k, (fid, A) in enumerate(out):
        o = np.array([12 + 212 * k, 10.0])
        sx.poly(raw + o, stroke="#D5D8E5", width=2.6, fill=None)
        curve = np.concatenate([seg(np.array(p["p"]), np.array(p.get("out", p["p"])), np.array(q.get("in", q["p"])),
                                    np.array(q["p"])) for p, q in zip(A, A[1:])])
        sx.poly(curve + o, stroke=BLUE, width=1.5, fill=None)
        for p in A:
            sx.dot(p["p"][0] + o[0], p["p"][1] + o[1], 2.6, ORANGE)
        sx.text(f"fidelity {fid:g} pt: {len(A)} anchors", o[0] + 95, 176, 13, DIM, anchor="center")
