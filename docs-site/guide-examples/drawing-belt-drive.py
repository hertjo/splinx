import numpy as np
from splinx import draw as sx

# A serpentine belt drive: a crankshaft pulley, a water pump, an alternator, and an idler that presses on the back
# of the belt. Every straight run is a common tangent of two pulleys (the Common Tangents tool,
# sx.common_tangents): an outer one between two pulleys the belt wraps the same way, an inner one, crossing between
# them, where it meets the idler from the back. Of the two tangents of the right kind the belt takes one; the other
# is left as a faint dashed construction line. Dots mark where the belt meets each pulley; the wrap angles and the
# belt's length come from the touching points.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FAINT, SHAPE = "#B9BCCB", "#E9EBF2"
# (name, x, y, r, side): side +1 where the belt wraps the pulley's outside, -1 where it runs over its back
PULLEYS = [("crank", 150.0, 196.0, 56.0, 1), ("idler", 302.0, 128.0, 20.0, -1), ("alternator", 452.0, 70.0, 27.0, 1),
           ("pump", 540.0, 196.0, 42.0, 1)]
n = len(PULLEYS)


def disc(p):
    return lambda: sx.circle(p[1], p[2], p[3])


def side(t, p):
    """Which side of the run from t.start to t.end pulley p lies on (+1 or -1)."""
    d = np.array(t.end) - np.array(t.start)
    v = np.array(p[1:3]) - np.array(t.start)
    return np.sign(d[0] * v[1] - d[1] * v[0])


candidates = []
for k in range(n):
    a, b = PULLEYS[k], PULLEYS[(k + 1) % n]
    kind = "external" if a[4] == b[4] else "internal"
    candidates.append(sx.common_tangents(disc(a), disc(b), kind=kind))
# The belt runs one way round: each run has its pulleys on the sides their wrap asks for.
for sigma in (1, -1):
    runs = [[t for t in c if side(t, PULLEYS[k]) == sigma * PULLEYS[k][4]
             and side(t, PULLEYS[(k + 1) % n]) == sigma * PULLEYS[(k + 1) % n][4]] for k, c in enumerate(candidates)]
    if all(len(r) == 1 for r in runs):
        break
runs = [r[0] for r in runs]
ghosts = [t for c, r in zip(candidates, runs) for t in c if t != r]


def wrap(k):
    """The arc of pulley k under the belt, from where the run before arrives to where the next one leaves, turning
    the way the belt travels. Returns its points and its angle (radians)."""
    _, x, y, r, _s = PULLEYS[k]
    p, q = np.array(runs[k - 1].end), np.array(runs[k].start)
    travel = p - np.array(runs[k - 1].start)
    a0, a1 = np.arctan2(p[1] - y, p[0] - x), np.arctan2(q[1] - y, q[0] - x)
    ccw = travel @ np.array([-np.sin(a0), np.cos(a0)]) > 0
    sweep = (a1 - a0) % (2 * np.pi) if ccw else -((a0 - a1) % (2 * np.pi))
    t = np.linspace(a0, a0 + sweep, 160)
    return np.c_[x + r * np.cos(t), y + r * np.sin(t)], abs(sweep)


with sx.doc("drawing-belt-drive", 660, 310):
    for t in ghosts:
        sx.line(t.start, t.end, stroke=FAINT, width=0.8, dash=[3, 3])
    for _, x, y, r, _s in PULLEYS:
        sx.circle(x, y, r, fill=SHAPE, stroke=INK, width=1.2)
        sx.circle(x, y, min(7.0, 0.3 * r), fill="#FFFFFF", stroke=INK, width=1.0)
    length = 0.0
    for t in runs:
        sx.line(t.start, t.end, stroke=BLUE, width=2.4)
        length += np.hypot(*(np.array(t.end) - np.array(t.start)))
    for k in range(n):
        pts, angle = wrap(k)
        sx.poly(pts, stroke=BLUE, width=2.4)
        length += angle * PULLEYS[k][3]
    angles = [wrap(k)[1] for k in range(n)]
    for t in runs:
        for p in (t.start, t.end):
            sx.dot(p[0], p[1], 2.6, col=ORANGE)
    where = {"crank": (0, 1), "idler": (0, -1), "alternator": (0, -1), "pump": (0, 1)}
    for k, (name, x, y, r, _s) in enumerate(PULLEYS):
        dx, dy = where[name]
        ty = 278.0 if dy > 0 else y - r - 16
        sx.text(f"{name}, wrap {np.degrees(angles[k]):.0f}°", x, ty, 11, DIM, anchor="center")
    # Going once round the loop the belt turns a full circle: the wraps add up to 360°, the idler's counting back.
    terms = " ".join(("+ " if s_ > 0 else "− ") + f"{np.degrees(a_):.0f}°" for (_, _, _, _, s_), a_ in zip(PULLEYS, angles))
    total = sum(s_ * np.degrees(a_) for (_, _, _, _, s_), a_ in zip(PULLEYS, angles))
    sx.text(f"belt length {length:.0f} pt;  wraps {terms[2:]} = {total:.0f}°", 345, 300, 12, INK, anchor="center")
