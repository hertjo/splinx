import numpy as np
from scipy import ndimage
from splinx import draw as sx

# How the two fill rules decide what is inside, from the winding number.
# (a) A pentagram traced as one path, with a ray from a test point to infinity: every crossing of the ray adds +1
#     where the path crosses it anticlockwise about the point and -1 where it crosses clockwise; the sum is the
#     winding number w. The point p in the middle is wound around twice, q outside the star not at all.
# (b) One compound path of three subpaths: the pentagram and a small disc in its middle, both anticlockwise, and a
#     clockwise loop over one leg. Every region carries its winding number, counted on a grid with the same signed
#     crossings. The renderer fills the path once under each rule (path.setFillRule): inside means w != 0 under
#     non-zero, w odd under even-odd (inside() in crates/pathops/src/boolean.rs).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FILL = "#BFCBF4"


def ring(cx, cy, r, n, start=90.0, cw=False):
    """n points on a circle, anticlockwise on the page (y down) unless cw."""
    a = np.radians(start + 360.0 / n * np.arange(n))
    P = np.c_[cx + r * np.cos(a), cy - r * np.sin(a)]
    return P[::-1] if cw else P


def star(cx, cy, R):
    # tips 0, 2, 4, 1, 3: one closed path that turns twice round its middle, anticlockwise on the page
    return ring(cx, cy, R, 5)[[0, 2, 4, 1, 3]]


def winding(subs, X, Y):
    """Signed crossings of the ray to +x from each point (X, Y), anticlockwise on the page counting +1."""
    w = np.zeros(np.shape(X), int)
    for P in subs:
        for a, b in zip(P, np.roll(P, -1, axis=0)):
            left = (b[0] - a[0]) * (a[1] - Y) - (X - a[0]) * (a[1] - b[1])  # in y-up coordinates
            up = (a[1] > Y) & (b[1] <= Y)    # the edge goes up the page across the ray's line
            down = (b[1] > Y) & (a[1] <= Y)
            w += (up & (left > 0)).astype(int) - (down & (left < 0)).astype(int)
    return w


def ray_crossings(P, p):
    """Where the ray to +x from p crosses the closed polygon P, with the sign of each crossing."""
    out = []
    for a, b in zip(P, np.roll(P, -1, axis=0)):
        if (a[1] - p[1]) * (b[1] - p[1]) < 0:
            t = (p[1] - a[1]) / (b[1] - a[1])
            x = a[0] + t * (b[0] - a[0])
            if x > p[0]:
                out.append((x, 1 if b[1] < a[1] else -1, b - a))
    return sorted(out, key=lambda c: c[0])


def arrows(P, ts, size=4.6):
    for a, b in zip(P, np.roll(P, -1, axis=0)):
        u = (b - a) / np.linalg.norm(b - a)
        n = np.array([-u[1], u[0]])
        for t in ts:
            m = a + t * (b - a)
            sx.poly([m + size * u, m - 0.8 * size * u + 0.8 * size * n, m - 0.8 * size * u - 0.8 * size * n],
                    closed=True, fill=INK, stroke=None)


def seg_dist(c, a, b):
    t = np.clip(np.dot(c - a, b - a) / np.dot(b - a, b - a), 0.0, 1.0)
    return float(np.linalg.norm(c - (a + t * (b - a))))


def arrow_at(P, i, size=4.0):
    """An arrowhead on the polygon P at point i, pointing along it."""
    a, b = P[i], P[(i + 1) % len(P)]
    u = (b - a) / np.linalg.norm(b - a)
    n = np.array([-u[1], u[0]])
    m = (a + b) / 2
    sx.poly([m + size * u, m - 0.8 * size * u + 0.8 * size * n, m - 0.8 * size * u - 0.8 * size * n],
            closed=True, fill=INK, stroke=None)


def region_labels(subs, x0, y0, x1, y1, res=0.5, min_px=60):
    """One label point per connected region of equal winding: the point farthest from the region's edge."""
    xs, ys = np.arange(x0, x1, res), np.arange(y0, y1, res)
    X, Y = np.meshgrid(xs, ys)
    W = winding(subs, X, Y)
    out = []
    for v in np.unique(W):
        lab, n = ndimage.label(ndimage.binary_erosion(W == v, iterations=2))
        for k in range(1, n + 1):
            m = lab == k  # eroded first, so regions that meet at a corner stay apart
            edge = m[:4, :].any() or m[-4:, :].any() or m[:, :4].any() or m[:, -4:].any()
            if m.sum() < min_px / res ** 2 or edge:
                continue  # tiny slivers, and the outside, which touches the frame
            d = ndimage.distance_transform_edt(m)
            i, j = np.unravel_index(np.argmax(d), d.shape)
            out.append((int(v), xs[j], ys[i], d[i, j] * res))
    return out


def wtex(v):
    return f"${v}$" if v >= 0 else f"$-{-v}$"


with sx.doc("bg-fill-rings", 720, 312):
    # (a) ray casting
    cx, cy, R = 140.0, 128.0, 104.0
    S = star(cx, cy, R)
    sx.poly(S, closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)
    tests = [("p", np.array([cx - 8.0, cy - 6.0])), ("q", np.array([cx - 4.0, cy + 62.0]))]
    xr = 318.0
    sums = []
    edges = list(zip(S, np.roll(S, -1, axis=0)))
    placed = []
    for name, p in tests:
        cr = ray_crossings(S, p)
        sx.arrow((p[0], p[1]), (xr, p[1]), col=ORANGE, w=1.1, head=5.5)
        for x, s, d in cr:
            sx.circle(x, p[1], 3.0, fill=ORANGE, stroke="#FFFFFF", width=0.8)
            # the sign goes in whichever corner beside the crossing lies farthest from the star's edges
            cands = [(x + ox, p[1] + oy) for ox in (-11.0, 11.0) for oy in (-11.0, 11.0)]
            lx, ly = max(cands, key=lambda c: min([seg_dist(np.array(c), a, b) for a, b in edges]
                                                  + [np.hypot(c[0] - u, c[1] - v) for u, v in placed]))
            placed.append((lx, ly))
            sx.tex("$+1$" if s > 0 else "$-1$", lx, ly, 12, ORANGE, anchor="center", valign="middle")
        sx.circle(p[0], p[1], 3.2, fill=INK, stroke="#FFFFFF", width=0.8)
        sx.tex(f"${name}$", p[0] - 8.0, p[1] + 4.5, 14, INK, anchor="right")
        w = sum(s for _, s, _ in cr)
        assert w == winding([S], np.array(p[0]), np.array(p[1])), "ray sum and winding disagree"
        terms = " + ".join("(+1)" if s > 0 else "(-1)" for _, s, _ in cr)
        sums.append(f"$w({name}) = {terms} = {w}$")
    # the star's direction: on each outer stretch, one arrowhead placed clear of the crossings
    dots = np.array([(x, p[1]) for _, p in tests for x, _, _ in ray_crossings(S, p)] + [p for _, p in tests])
    for a, b in edges:
        for lo, hi in ((0.12, 0.3), (0.7, 0.88)):
            ts = np.linspace(lo, hi, 19)
            t = max(ts, key=lambda t: np.min(np.hypot(*(dots - (a + t * (b - a))).T)))
            u = (b - a) / np.linalg.norm(b - a)
            n = np.array([-u[1], u[0]])
            m = a + t * (b - a)
            sx.poly([m + 4.6 * u, m - 3.7 * u + 3.7 * n, m - 3.7 * u - 3.7 * n], closed=True, fill=INK, stroke=None)
    sx.tex(sums[0], cx, 254, 13, INK, anchor="center")
    sx.tex(sums[1], cx, 276, 13, INK, anchor="center")

    # (b) the same compound path under each rule
    r2 = 86.0
    for k, (rule, word) in enumerate([("nonZero", "non-zero"), ("evenOdd", "even-odd")]):
        bx, by = 430.0 + 194.0 * k, 112.0
        subs = [star(bx, by, r2), ring(bx, by, 11.0, 72),
                ring(bx + 0.62 * r2, by + 0.80 * r2, 0.36 * r2, 72, cw=True)]
        h = sx.multi(subs, closed=True, fill=FILL, stroke=BLUE, width=1.2)
        if rule != "nonZero":
            sx.session().queue("path.setFillRule", rule=rule, ids=[h.id])
        arrows(subs[0], (0.25, 0.75), 4.0)
        loop = subs[2]
        arrow_at(loop, 24)  # the loop runs clockwise
        arrow_at(loop, 44)
        for v, x, y, rad in region_labels(subs, bx - 120, by - 120, bx + 120, by + 130):
            sx.tex(wtex(v), x, y, 12 if rad < 9 else 13, INK, anchor="center", valign="middle")
        sx.text(word, bx, 240, 13, INK, anchor="center")
    sx.text("(a) the winding number by ray casting", cx, 304, 13, DIM, anchor="center")
    sx.text("(b) one compound path under each rule", 527, 304, 13, DIM, anchor="center")
