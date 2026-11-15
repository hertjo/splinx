import numpy as np
from splinx import draw as sx

# Make with Top Object: the top path's outline is split at the points nearest its bounding box's corners into four
# sides, each resampled to 65 points by arc length, and the content's box is mapped onto the Coons patch they bound
# (doc/src/live.rs, Coons::eval). Left, the content and its grid; right, the same grid on the patch, the four sides
# in colour.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SIDE = 65


def cubic(c, n=60):
    c = np.array(c, float)
    t = np.linspace(0, 1, n)[:, None]
    return (1 - t) ** 3 * c[0] + 3 * (1 - t) ** 2 * t * c[1] + 3 * (1 - t) * t ** 2 * c[2] + t ** 3 * c[3]


def resample(P, m=SIDE):
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(P, axis=0).T))]
    u = np.linspace(0, s[-1], m)
    return np.c_[np.interp(u, s, P[:, 0]), np.interp(u, s, P[:, 1])]


# the top object: a banner, clockwise from its top-left corner (y down)
top = resample(cubic([(300, 60), (380, 10), (480, 90), (600, 30)]))
right = resample(cubic([(600, 30), (615, 70), (590, 120), (610, 165)]))
bottom = resample(cubic([(320, 190), (420, 150), (500, 230), (610, 165)]))
left = resample(cubic([(300, 60), (285, 100), (330, 150), (320, 190)]))


def sample(side, u):
    s = u * (SIDE - 1)
    i = min(int(np.floor(max(s, 0))), SIDE - 2)
    return side[i] + (side[i + 1] - side[i]) * (s - i)


def coons(u, v):
    t, b, l, r = sample(top, u), sample(bottom, u), sample(left, v), sample(right, v)
    p00, p10, p01, p11 = top[0], top[-1], bottom[0], bottom[-1]
    return ((1 - v) * t + v * b + (1 - u) * l + u * r
            - ((1 - u) * (1 - v) * p00 + u * (1 - v) * p10 + (1 - u) * v * p01 + u * v * p11))


with sx.doc("bg-envelope-coons", 640, 228):
    x0, y0, w, h = 30, 70, 200, 110
    for g in np.linspace(0, 1, 9):
        sx.line(x0 + w * g, y0, x0 + w * g, y0 + h, stroke="#C9CCDA", width=0.8)
        sx.poly(np.array([coons(g, v) for v in np.linspace(0, 1, 40)]), stroke="#C9CCDA", width=0.8, fill=None)
    for g in np.linspace(0, 1, 5):
        sx.line(x0, y0 + h * g, x0 + w, y0 + h * g, stroke="#C9CCDA", width=0.8)
        sx.poly(np.array([coons(u, g) for u in np.linspace(0, 1, 60)]), stroke="#C9CCDA", width=0.8, fill=None)
    sx.rect(x0, y0, w, h, fill=None, stroke=INK, width=1.0)
    sx.tex(r"$u$", x0 + w / 2, y0 - 10, 14, INK, anchor="center")
    sx.tex(r"$v$", x0 - 10, y0 + h / 2 + 5, 14, INK, anchor="right")
    for side, col in [(top, BLUE), (bottom, BLUE), (left, ORANGE), (right, ORANGE)]:
        sx.poly(side, stroke=col, width=1.8, fill=None)
    for p in (top[0], top[-1], bottom[0], bottom[-1]):
        sx.dot(p[0], p[1], 3.0, INK)
    sx.text("content box", x0 + w / 2, 214, 13, DIM, anchor="center")
    sx.text("Coons patch of the top object", 455, 214, 13, DIM, anchor="center")
