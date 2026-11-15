from splinx import draw as sx

# One Timeline track evaluated as the engine does (Track::at, Ease::at): four keys, each ease shaping the stretch
# after its key. Before the first key the first value holds, after the last the last (dashed).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"


def bezier(x, x1, y1, x2, y2):
    coord = lambda t, a, b: 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3
    slope = lambda t, a, b: 3 * a * (1 - t) ** 2 + 6 * (b - a) * t * (1 - t) + 3 * (1 - b) * t * t
    t = x
    for _ in range(8):
        err = coord(t, x1, x2) - x
        if abs(err) < 1e-7:
            return coord(t, y1, y2)
        d = slope(t, x1, x2)
        if abs(d) < 1e-6:
            break
        t = min(1.0, max(0.0, t - err / d))
    lo, hi, t = 0.0, 1.0, x
    for _ in range(40):
        if coord(t, x1, x2) < x:
            lo = t
        else:
            hi = t
        t = 0.5 * (lo + hi)
    return coord(t, y1, y2)


EASE = {
    "Smooth": lambda x: x * x * (3 - 2 * x),
    "Overshoot": lambda x: bezier(x, 0.34, 1.56, 0.64, 1.0),
    "Hold": lambda x: 0.0 if x < 1 else 1.0,
    "Linear": lambda x: x,
}
KEYS = [(0.5, 20, "Smooth"), (1.6, 70, "Overshoot"), (2.6, 45, "Hold"), (3.3, 95, "Linear")]


def at(t):
    if t <= KEYS[0][0]:
        return KEYS[0][1]
    i = max(k for k in range(len(KEYS)) if KEYS[k][0] <= t)
    if i + 1 == len(KEYS):
        return KEYS[i][1]
    (ta, va, e), (tb, vb, _) = KEYS[i], KEYS[i + 1]
    return va + (vb - va) * EASE[e](min(1.0, max(0.0, (t - ta) / (tb - ta))))


X0, Y0, UX, UY, T1 = 70, 200, 160, 1.6, 3.8
X = lambda t: X0 + UX * t
Y = lambda v: Y0 - UY * v

with sx.doc("bg-keyframe-track", 700, 230):
    sx.line(X(0), Y0, X(T1), Y0, stroke=INK, width=0.9)
    sx.line(X(0), Y0, X(0), Y(110), stroke=INK, width=0.9)
    for s in range(4):
        sx.line(X(s), Y0, X(s), Y0 + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), Y0 + 20, 13, DIM, anchor="center")
    sx.text("value", X(0) - 10, Y(100), 13, DIM, anchor="right", valign="middle")
    ts = [k / 400 * T1 for k in range(401)]
    first, last = KEYS[0][0], KEYS[-1][0]
    sx.poly([(X(t), Y(at(t))) for t in ts if t <= first], stroke=DIM, width=1.4, dash=[3, 2])
    sx.poly([(X(t), Y(at(t))) for t in ts if t >= last], stroke=DIM, width=1.4, dash=[3, 2])
    for i in range(len(KEYS) - 1):
        ta, tb = KEYS[i][0], KEYS[i + 1][0]
        col = (BLUE, ORANGE, INK)[i]
        if KEYS[i][2] == "Hold":
            sx.line(X(ta), Y(KEYS[i][1]), X(tb), Y(KEYS[i][1]), stroke=col, width=1.8)
            sx.line(X(tb), Y(KEYS[i][1]), X(tb), Y(KEYS[i + 1][1]), stroke=col, width=0.9, dash=[1.5, 2])
        else:
            sx.poly([(X(ta + (tb - ta) * k / 160), Y(at(ta + (tb - ta) * k / 160))) for k in range(161)], stroke=col, width=1.8)
        lx, ly = [(0.78, 58), (2.1, 58), (2.95, 56)][i]
        sx.text(KEYS[i][2], X(lx), Y(ly), 13, col, anchor="center")
    for t, v, _ in KEYS:
        sx.poly([(X(t), Y(v) - 5.5), (X(t) + 5.5, Y(v)), (X(t), Y(v) + 5.5), (X(t) - 5.5, Y(v))], closed=True,
                fill=INK, stroke="#FFFFFF", width=1)
    sx.text("first value held", X(0.32), Y(20) + 18, 13, DIM, anchor="center")
    sx.text("last value held", X(3.36), Y(95) + 20, 13, DIM)
