import numpy as np
from splinx import draw as sx

# A dash pattern of 12 on, 10 off on two closed paths. Top row, exact: the pattern runs on from the start and
# the corners fall wherever they fall. Bottom row, fitted to corners as Splinx fits it: every run between
# corners holds a whole number of periods, k = round(run / period), stretched or squeezed to fit, and starts
# and ends in the middle of a dash, so each corner sits in the middle of one dash.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
PAT = [12.0, 10.0]

def walk(pts, s0, s1):
    """The polyline pts between arc lengths s0 and s1 (pts closed by repeating the first point)."""
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(pts, axis=0).T))]
    keep = [s0] + [x for x in d if s0 < x < s1] + [s1]
    return [(np.interp(s, d, pts[:, 0]), np.interp(s, d, pts[:, 1])) for s in keep]

def exact(pts):
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(pts, axis=0).T))]
    out, s, i = [], 0.0, 0
    while s < d[-1]:
        e = min(s + PAT[i % 2], d[-1])
        if i % 2 == 0:
            out.append(walk(pts, s, e))
        s, i = e, i + 1
    return out

def fitted(pts):
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(pts, axis=0).T))]
    period = sum(PAT)
    marks = []  # (start, end) of dash pieces in arc length
    for a, b in zip(d[:-1], d[1:]):
        run = b - a
        k = max(round(run / period), 1)
        sc = run / (k * period)
        on, off = PAT[0] * sc, PAT[1] * sc
        s = a
        marks.append((s, s + on / 2))
        s += on / 2 + off
        for _ in range(k - 1):
            marks.append((s, s + on))
            s += on + off
        marks.append((s, b))
    # join the half dashes either side of each corner (and across the start of the closed path)
    merged = [list(marks[0])]
    for a, b in marks[1:]:
        if abs(a - merged[-1][1]) < 1e-9:
            merged[-1][1] = b
        else:
            merged.append([a, b])
    out = [walk(pts, a, b) for a, b in merged[1:-1]]
    # the last dash runs on through the start into the first one
    out.append(walk(pts, merged[-1][0], d[-1]) + walk(pts, 0.0, merged[0][1])[1:])
    return out

def shapes(ox, oy):
    rect = np.array([(0, 0), (215, 0), (215, 110), (0, 110), (0, 0)], float) + (ox, oy)
    tri = np.array([(0, 110), (108.0, 0), (219.0, 110), (0, 110)], float) + (ox + 250, oy)
    return rect, tri

with sx.doc("bg-dash-fit", 640, 330):
    for row, (fn, label) in enumerate([(exact, "exact lengths: corners fall anywhere"),
                                       (fitted, "fitted to corners: a dash centred on every corner")]):
        oy = 20 + row * 160
        for shape in shapes(110, oy):
            for seg in fn(shape):
                sx.poly(seg, stroke=BLUE, width=4, cap="butt")
            for p in shape[:-1]:
                sx.dot(p[0], p[1], 2.4, col=ORANGE)
        sx.text(label, 110, oy + 138, 13, DIM)
