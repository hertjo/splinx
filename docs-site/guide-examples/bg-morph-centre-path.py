import math
import numpy as np
from splinx import draw as sx
from splinx.anim.morphs import _arc_point, _align_closed, resample

# A small square travelling far to become a circle: its centre on a straight line (grey) and, with
# arc="auto", on a 90 degree arc (blue to orange), the outline blended about the centre on the way.
INK, DIM = "#16143C", "#6B6F86"

def mix(s):
    return "#%02X%02X%02X" % tuple(round((1 - s) * x + s * y) for x, y in zip((59, 91, 219), (232, 89, 12)))

K = 0.5523

def _line(p, q):
    p, q = np.array(p, float), np.array(q, float)
    return [p, p + (q - p) / 3, p + 2 * (q - p) / 3, q]

SQ = resample(np.array([_line(c, d) for c, d in zip([(-14, -14), (14, -14), (14, 14), (-14, 14)],
                                                     [(14, -14), (14, 14), (-14, 14), (-14, -14)])]), 16)
_ci = [(17, 0), (0, 17), (-17, 0), (0, -17)]
CI = _align_closed(SQ, resample(np.array([[np.array(_ci[i], float), np.array(_ci[i], float) + K * np.array([-_ci[i][1], _ci[i][0]]),
                                           np.array(_ci[(i + 1) % 4], float) + K * np.array([_ci[(i + 1) % 4][1], -_ci[(i + 1) % 4][0]]),
                                           np.array(_ci[(i + 1) % 4], float)] for i in range(4)]), 16))

def shape(c, s):
    """The real in-between: the aligned outlines blended about the centre, then placed at c."""
    segs = (1 - s) * SQ + s * CI
    t = np.linspace(0, 1, 10)[:, None]
    pts = [((1 - t) ** 3 * g[0] + 3 * (1 - t) ** 2 * t * g[1] + 3 * (1 - t) * t ** 2 * g[2] + t ** 3 * g[3]) for g in segs]
    return [tuple(p + c) for p in np.concatenate(pts)]

a, b = np.array([70.0, 190.0]), np.array([570.0, 190.0])
with sx.doc("bg-morph-centre-path", 640, 230):
    for k in range(7):
        s = k / 6
        p = a + (b - a) * s
        sx.poly(shape(p, s), closed=True, fill=None, stroke="#C9CCDA", width=1.2)
    for k in range(7):
        s = k / 6
        p = _arc_point(a, b, s, 90)
        sx.poly(shape(p, s), closed=True, fill=mix(s), stroke=None, opacity=100 if k in (0, 6) else 75)
    sx.text("straight centre path", 320, 222, 13, DIM, anchor="center")
    top = _arc_point(a, b, 0.5, 90)
    sx.text('arc="auto": 90° after three sizes of travel', 320, top[1] - 26, 13, INK, anchor="center")
