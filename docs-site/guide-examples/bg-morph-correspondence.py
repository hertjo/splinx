import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import resample, _align_closed

# A square (4 segments, starting at its top-left corner) and a circle (4 segments, starting on the right), both
# resampled to 16 segments of equal arc length. The lines join the points that become each other: on the left
# with the circle's start rotated to the best alignment, on the right three steps off it.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
K = 0.5523

def line(p, q):
    p, q = np.array(p, float), np.array(q, float)
    return [p, p + (q - p) / 3, p + 2 * (q - p) / 3, q]

def square(r):
    c = [(-r, -r), (r, -r), (r, r), (-r, r)]
    return np.array([line(c[i], c[(i + 1) % 4]) for i in range(4)])

def circle(r):
    a = [(r, 0), (0, r), (-r, 0), (0, -r)]
    segs = []
    for i in range(4):
        p, q = np.array(a[i], float), np.array(a[(i + 1) % 4], float)
        segs.append([p, p + K * np.array([-p[1], p[0]]) / 1.0 * 1, q + K * np.array([q[1], -q[0]]), q])
    return np.array(segs)

def outline(segs, c):
    t = np.linspace(0, 1, 12)[:, None]
    pts = [((1 - t) ** 3 * s[0] + 3 * (1 - t) ** 2 * t * s[1] + 3 * (1 - t) * t ** 2 * s[2] + t ** 3 * s[3]) for s in segs]
    return [tuple(p + c) for p in np.concatenate(pts)]

A = resample(square(52), 16)
B0 = resample(circle(80), 16)
B = _align_closed(A, B0)
Boff = np.roll(B, 3, axis=0)

with sx.doc("bg-morph-correspondence", 640, 250):
    for cx, b, title in [(160, B, "aligned: least total distance"), (480, Boff, "three steps off")]:
        c = np.array([cx, 108])
        sx.poly(outline(b, c), closed=True, fill=None, stroke=ORANGE, width=1.4)
        sx.poly(outline(A, c), closed=True, fill="#EEF1FB", stroke=BLUE, width=1.4)
        for i in range(16):
            p, q = A[i, 0] + c, b[i, 0] + c
            sx.line(p[0], p[1], q[0], q[1], stroke=DIM, width=0.8)
            sx.circle(p[0], p[1], 2.2, fill=BLUE, stroke=None)
            sx.circle(q[0], q[1], 2.2, fill=ORANGE, stroke=None)
        s0, t0 = A[0, 0] + c, b[0, 0] + c
        sx.circle(s0[0], s0[1], 4, fill=None, stroke=INK, width=1.2)
        sx.circle(t0[0], t0[1], 4, fill=None, stroke=INK, width=1.2)
        sx.text(title, cx, 228, 13, DIM, anchor="center")
