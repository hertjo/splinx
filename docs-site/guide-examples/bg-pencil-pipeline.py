import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine

# The Pencil's steps on one stroke, at its default fidelity of 1.5 pt: the raw samples; the samples kept once those
# closer than 0.3 x fidelity to the last kept one are dropped, with a corner where the hand turned by more than about
# 100 degrees; the Catmull-Rom spline through the kept samples; and the engine's path.freehand result.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FID = 1.5
rng = np.random.default_rng(3)
# a stroke: a slow start (dense samples), a loop of a wave, a sharp turn back, and a fast tail
t1 = np.linspace(0, 1, 110) ** 1.8
a = np.c_[10 + 160 * t1, 75 - 50 * np.sin(t1 * np.pi * 1.3)]
t2 = np.linspace(0, 1, 18)[1:]
b = np.c_[a[-1, 0] + (250 - a[-1, 0]) * t2, a[-1, 1] + (135 - a[-1, 1]) * t2]
t3 = np.linspace(0, 1, 16)[1:]
c = np.c_[250 - 30 * t3 - 10 * np.sin(t3 * np.pi), 135 - 125 * t3]
raw = np.concatenate([a, b, c])
raw = raw + rng.normal(0, 0.12, raw.shape)

# step 2: drop jitter, mark corners (draw2::fit_freehand)
mn = max(FID * 0.3, 0.05)
kept = [raw[0]]
for p in raw[1:]:
    if np.hypot(*(p - kept[-1])) >= mn:
        kept.append(p)
kept[-1] = raw[-1]
kept = np.array(kept)
n = len(kept)
corner = [False] * n
for i in range(1, n - 1):
    u, v = kept[i] - kept[i - 1], kept[i + 1] - kept[i]
    corner[i] = u @ v / max(np.hypot(*u) * np.hypot(*v), 1e-12) < -0.2

# step 3: Catmull-Rom through the kept samples
hin, hout = kept.copy(), kept.copy()
for i in range(1, n - 1):
    if not corner[i]:
        t = (kept[i + 1] - kept[i - 1]) / 6
        hin[i], hout[i] = kept[i] - t, kept[i] + t


def seg(c0, c1, c2, c3, m=8):
    u = np.linspace(0, 1, m)[:, None]
    return (1 - u) ** 3 * c0 + 3 * (1 - u) ** 2 * u * c1 + 3 * (1 - u) * u ** 2 * c2 + u ** 3 * c3


spline = np.concatenate([seg(kept[i], hout[i], hin[i + 1], kept[i + 1]) for i in range(n - 1)])

# step 4: the engine's Pencil
s = _engine()
r = s.ex("file.new", width=400, height=200)
try:
    pid = s.ex("path.freehand", points=raw.tolist(), fidelity=FID)["id"]
    A = s.ex("document.node", id=pid)["kind"]["path"]["subpaths"][0]["anchors"]
finally:
    s.ex("file.close", index=r["index"])
fit = np.concatenate([seg(np.array(p["p"]), np.array(p.get("out", p["p"])), np.array(q.get("in", q["p"])), np.array(q["p"]), 30)
                      for p, q in zip(A, A[1:])])

with sx.doc("bg-pencil-pipeline", 640, 370):
    panels = [(0, 0), (330, 0), (0, 180), (330, 180)]
    o = [np.array(p, float) + (8, 8) for p in panels]
    for p in raw:
        sx.dot(*(p + o[0]), 1.2, INK)
    sx.text(f"1. raw samples: {len(raw)}", o[0][0] + 150, o[0][1] + 168, 13, DIM, anchor="center")
    for i, p in enumerate(kept):
        if corner[i]:
            q = p + o[1]
            sx.rect(q[0] - 3.5, q[1] - 3.5, 7, 7, fill=ORANGE, stroke=None)
        else:
            sx.dot(*(p + o[1]), 1.4, INK)
    sx.text(f"2. kept: {n}, corners: {sum(corner)}", o[1][0] + 150, o[1][1] + 168, 13, DIM, anchor="center")
    sx.poly(spline + o[2], stroke=BLUE, width=1.4, fill=None)
    sx.text(f"3. spline through them: {n} anchors", o[2][0] + 150, o[2][1] + 168, 13, DIM, anchor="center")
    sx.poly(raw + o[3], stroke="#D5D8E5", width=2.6, fill=None)
    sx.poly(fit + o[3], stroke=BLUE, width=1.6, fill=None)
    for p in A:
        sx.dot(p["p"][0] + o[3][0], p["p"][1] + o[3][1], 2.8, ORANGE)
    sx.text(f"4. fitted within 1.5 pt: {len(A)} anchors", o[3][0] + 150, o[3][1] + 168, 13, DIM, anchor="center")
