import numpy as np
from splinx import draw as sx

# A trefoil knot diagram, its over and under crossings made with the Trim at Crossings tool. (1) How it is built:
# the curve, drawn as one closed path, crosses itself three times (orange). At each crossing two short cutting lines
# (dashed) cross the strand that goes under, a little either side of the crossing; two clicks remove the bits of
# that strand between them, left here as faint dashed ghosts. Going round the curve, the crossings alternate over
# and under. (2) The knot, once the cutting lines are deleted.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FAINT = "#B9BCCB"
N, GAP, HALF = 24, 9.0, 4.5


def trefoil(cx, cy, s):
    """The trefoil as N cubic segments whose handles follow its derivative, and points sampled along it."""
    t = np.linspace(0, 2 * np.pi, N, endpoint=False)
    f = lambda t: np.c_[np.sin(t) + 2 * np.sin(2 * t), -(np.cos(t) - 2 * np.cos(2 * t))]  # noqa: E731
    df = lambda t: np.c_[np.cos(t) + 4 * np.cos(2 * t), np.sin(t) - 4 * np.sin(2 * t)]  # noqa: E731
    P, D = np.array([cx, cy]) + s * f(t), s * df(t) * (2 * np.pi / N) / 3
    segs = [np.array([P[i], P[i] + D[i], P[(i + 1) % N] - D[(i + 1) % N], P[(i + 1) % N]]) for i in range(N)]
    d = f"M{P[0][0]:.4f},{P[0][1]:.4f} " + " ".join(
        f"C{b[1][0]:.4f},{b[1][1]:.4f} {b[2][0]:.4f},{b[2][1]:.4f} {b[3][0]:.4f},{b[3][1]:.4f}" for b in segs) + " Z"
    u = np.linspace(0, 1, 120, endpoint=False)[:, None]
    S = np.vstack([(1 - u) ** 3 * b[0] + 3 * (1 - u) ** 2 * u * b[1] + 3 * (1 - u) * u * u * b[2] + u ** 3 * b[3] for b in segs])
    return d, S


def at(S, i, step):
    """The point `step` pt along the sampled curve from sample i (backwards for a negative step)."""
    j, run = i, 0.0
    while run < abs(step):
        k = (j + (1 if step > 0 else -1)) % len(S)
        run += np.hypot(*(S[k] - S[j]))
        j = k
    return S[j], j


def build(cx, cy, s):
    d, S = trefoil(cx, cy, s)
    curve = lambda: sx.path_data(d)  # noqa: E731
    crossings = sx.crossings(curve)
    visits = []
    for c in crossings:
        dist = np.hypot(*(S - c).T)
        i = int(np.argmin(dist))
        far = np.abs((np.arange(len(S)) - i + len(S) // 2) % len(S) - len(S) // 2) > 30
        visits += [(i, c), (int(np.argmin(np.where(far, dist, np.inf))), c)]
    visits.sort()
    unders = visits[1::2]                                   # every other visit goes under
    cutters, clicks, ghosts = [], [], []
    for i, c in unders:
        for sign in (1, -1):
            p, j = at(S, i, sign * GAP)
            tng = S[(j + 1) % len(S)] - S[j - 1]
            n = np.array([-tng[1], tng[0]]) / np.hypot(*tng)
            cutters.append((tuple(p - HALF * n), tuple(p + HALF * n)))
            q, _ = at(S, i, sign * GAP / 2)
            clicks.append(tuple(q))
            lo, hi = sorted((i, j))
            ghosts.append(S[lo:hi + 1] if hi - lo < len(S) // 2 else np.vstack([S[hi:], S[:lo + 1]]))
    shapes = [curve] + [lambda a=a, b=b: sx.line(a, b) for a, b in cutters]
    for q in clicks:
        left = sx.trim_at_crossings(*shapes, at=q, tolerance=2)
        shapes = [lambda e=e: sx.path_data(e) for e in left]
    cut_ends = [np.array(a) for a, _ in cutters] + [np.array(b) for _, b in cutters]
    pieces = [e for e in left if min(np.hypot(*(np.array([float(v) for v in e[1:].split()[0].split(",")]) - z)) for z in cut_ends) > 0.01]
    return d, crossings, cutters, ghosts, pieces


with sx.doc("drawing-trim-knot", 660, 262):
    # (1) how it is built
    d, crossings, cutters, ghosts, pieces = build(170, 128, 32)
    for g in ghosts:
        sx.poly(g, stroke=FAINT, width=1.4, dash=[2, 2])
    for e in pieces:
        sx.path_data(e, fill=None, stroke=INK, width=1.6)
    for a, b in cutters:
        sx.line(a, b, stroke=BLUE, width=1.0, dash=[2, 1.5])
    for x, y in crossings:
        sx.dot(x, y, 2.4, col=ORANGE)
    sx.text("(1) cutting lines and the bits clicked away", 170, 252, 12, DIM, anchor="center")

    # (2) the knot
    d, crossings, cutters, ghosts, pieces = build(490, 128, 32)
    for e in pieces:
        sx.path_data(e, fill=None, stroke=INK, width=4.0)
    sx.text("(2) the trefoil", 490, 252, 12, DIM, anchor="center")
