import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import resample, _align_closed

# The in-betweens of the square and the circle at s = 0, 1/4, 1/2, 3/4, 1, each point blended on a straight
# line about the shapes' centres: aligned (top) and three steps off (bottom), where the outline twists.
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
    return np.array([[np.array(a[i], float), np.array(a[i], float) + K * np.array([-a[i][1], a[i][0]]),
                      np.array(a[(i + 1) % 4], float) + K * np.array([a[(i + 1) % 4][1], -a[(i + 1) % 4][0]]),
                      np.array(a[(i + 1) % 4], float)] for i in range(4)])

def outline(segs, c):
    t = np.linspace(0, 1, 12)[:, None]
    pts = [((1 - t) ** 3 * s[0] + 3 * (1 - t) ** 2 * t * s[1] + 3 * (1 - t) * t ** 2 * s[2] + t ** 3 * s[3]) for s in segs]
    return [tuple(p + c) for p in np.concatenate(pts)]

def mix(a, b):
    return "#%02X%02X%02X" % tuple(round((1 - a) * x + a * y) for x, y in zip((59, 91, 219), (232, 89, 12)))

A = resample(square(26), 16)
B = _align_closed(A, resample(circle(32), 16))
rows = [(62, B, "aligned"), (162, np.roll(B, 3, axis=0), "three steps off")]

with sx.doc("bg-morph-twist", 670, 230):
    for y, b, label in rows:
        sx.text(label, 20, y + 4, 13, DIM)
        for k, s in enumerate([0, 0.25, 0.5, 0.75, 1]):
            c = np.array([190 + 105 * k, y])
            sx.poly(outline((1 - s) * A + s * b, c), closed=True, fill=mix(s, s), stroke=None)
    for k, s in enumerate(["0", "1/4", "1/2", "3/4", "1"]):
        sx.tex(f"$s = {s}$", 190 + 105 * k, 222, 13, INK, anchor="center")
