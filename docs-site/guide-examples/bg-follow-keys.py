import math
import numpy as np
from splinx import draw as sx

# Follow Path as anim.followPath writes it: the route flattened, n + 1 keys at equal shares of its length, linear in
# between, so the object travels the chords. Left: n = 4 (the least it writes); right: the default n, one key
# about every four frames, here 3 s at 30 fps. The triangles show the rotation keys of "turning with it".
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
CTRL = np.array([[0, 140], [40, -40], [200, 260], [250, 40]], float)


def route():
    t = np.linspace(0, 1, 2000)[:, None]
    P = (1 - t) ** 3 * CTRL[0] + 3 * (1 - t) ** 2 * t * CTRL[1] + 3 * (1 - t) * t ** 2 * CTRL[2] + t ** 3 * CTRL[3]
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(P, axis=0).T))]
    return P, d


def along(P, d, s):
    i = int(min(max(np.searchsorted(d, s), 1), len(P) - 1))
    f = (s - d[i - 1]) / max(d[i] - d[i - 1], 1e-12)
    v = P[i] - P[i - 1]
    return P[i - 1] + v * f, math.atan2(v[1], v[0])


P, d = route()
with sx.doc("bg-follow-keys", 660, 194):
    for ox, n, title in ((40, 4, "five keys, the fewest it writes"), (370, 23, "a key every four frames (3 s at 30 fps)")):
        o = np.array([ox, 10.0])
        sx.poly([tuple(p + o) for p in P[::10]], stroke="#C9CCDA", width=5, cap="round")
        keys = [along(P, d, d[-1] * k / n) for k in range(n + 1)]
        sx.poly([tuple(p + o) for p, _ in keys], stroke=BLUE, width=1.4)
        for k, (p, a) in enumerate(keys):
            sx.dot(*(p + o), 2.6, col=BLUE)
            if n == 4 or k % 5 == 0:
                tri = [(9, 0), (-5, -5), (-5, 5)]
                c, s = math.cos(a), math.sin(a)
                sx.poly([(p[0] + o[0] + c * x - s * y, p[1] + o[1] + s * x + c * y) for x, y in tri], closed=True,
                        fill=ORANGE, stroke=None, opacity=85)
        sx.text(title, ox + 125, 184, 13, DIM, anchor="center")
