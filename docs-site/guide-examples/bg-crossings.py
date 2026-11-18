import numpy as np
from splinx import draw as sx

# A closed Bézier curve that crosses itself: the Lissajous figure x = sin 3t, y = sin 2t, as 16 cubic segments whose
# handles follow its derivative. (a) The crossing search, run here as the engine runs it: every pair of segments is
# halved while the control boxes of the two pieces overlap. The boxes it keeps (grey, darker for deeper halvings)
# close in on the crossings, which the engine reports (orange, from path.crossings). (b) The crossings divide the
# curve into stretches. Clicking one with the Trim at Crossings tool removes it (dashed): the engine's trimmed path
# (path.trimAtCrossings) is drawn in ink.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
N = 16


def curve(cx, cy, s):
    t = np.linspace(0, 2 * np.pi, N, endpoint=False)
    dt = 2 * np.pi / N
    P = np.c_[cx + s * np.sin(3 * t), cy + 0.8 * s * np.sin(2 * t)]
    D = np.c_[3 * s * np.cos(3 * t), 1.6 * s * np.cos(2 * t)] * dt / 3
    segs = [np.array([P[i], P[i] + D[i], P[(i + 1) % N] - D[(i + 1) % N], P[(i + 1) % N]]) for i in range(N)]
    d = f"M{P[0][0]:.4f},{P[0][1]:.4f} " + " ".join(
        f"C{b[1][0]:.4f},{b[1][1]:.4f} {b[2][0]:.4f},{b[2][1]:.4f} {b[3][0]:.4f},{b[3][1]:.4f}" for b in segs) + " Z"
    return d, segs


def split(b, t=0.5):
    p01, p12, p23 = (1 - t) * b[0] + t * b[1], (1 - t) * b[1] + t * b[2], (1 - t) * b[2] + t * b[3]
    a, c = (1 - t) * p01 + t * p12, (1 - t) * p12 + t * p23
    m = (1 - t) * a + t * c
    return np.array([b[0], p01, a, m]), np.array([m, c, p23, b[3]])


def box(b):
    return b[:, 0].min(), b[:, 1].min(), b[:, 0].max(), b[:, 1].max()


def overlap(r, s):
    return r[0] <= s[2] and s[0] <= r[2] and r[1] <= s[3] and s[1] <= r[3]


def kept_boxes(segs, depth=7):
    """The boxes of the pieces the halving keeps, by depth: pairs of segments that don't share an anchor."""
    out = {}
    n = len(segs)
    for i in range(n):
        for j in range(i + 1, n):
            if j == i + 1 or (i == 0 and j == n - 1):
                continue
            stack = [(segs[i], segs[j], 0)]
            while stack:
                a, b, k = stack.pop()
                ra, rb = box(a), box(b)
                if not overlap(ra, rb):
                    continue
                if k >= 1:
                    out.setdefault(k, set()).update({tuple(np.round(ra, 3)), tuple(np.round(rb, 3))})
                if k < depth:
                    a1, a2 = split(a)
                    b1, b2 = split(b)
                    stack += [(a1, b1, k + 1), (a1, b2, k + 1), (a2, b1, k + 1), (a2, b2, k + 1)]
    return out


with sx.doc("bg-crossings", 660, 270):
    # (a) the search
    d, segs = curve(165.0, 125.0, 120.0)
    shape = lambda: sx.path_data(d)  # noqa: E731
    boxes = kept_boxes(segs)
    shades = {1: "#D3D8EE", 2: "#C2C9EC", 3: "#AEB8E8", 4: "#97A5E4", 5: "#7F90E0", 6: "#6276DD", 7: "#3B5BDB"}
    for k in sorted(boxes):
        for x0, y0, x1, y1 in boxes[k]:
            sx.rect(x0, y0, x1 - x0, y1 - y0, fill="#EEF1FB" if k >= 6 else None, stroke=shades[k],
                    width=0.6 if k < 5 else 0.8)
    sx.path_data(d, fill=None, stroke=INK, width=1.4)
    found = sx.crossings(shape)
    for x, y in found:
        sx.dot(x, y, 3.0, col=ORANGE)
    words = {5: "five", 6: "six", 7: "seven", 8: "eight", 9: "nine"}
    sx.text(f"(a) the boxes the search keeps: {words.get(len(found), len(found))} crossings", 165, 260, 13, DIM, anchor="center")

    # (b) the stretches between the crossings, in alternating shades, and the one a click removes
    d2, segs2 = curve(495.0, 125.0, 120.0)
    shape2 = lambda: sx.path_data(d2)  # noqa: E731
    at = tuple(split(segs2[2])[0][3])
    cuts = sx.crossings(shape2)
    # The curve sampled densely, cut at the samples nearest each crossing (each is passed twice).
    u = np.linspace(0, 1, 240, endpoint=False)[:, None]
    P = np.vstack([((1 - u) ** 3) * b[0] + 3 * ((1 - u) ** 2) * u * b[1] + 3 * (1 - u) * u * u * b[2] + u ** 3 * b[3]
                   for b in segs2])
    idx = []
    for c in cuts:
        dist = np.hypot(*(P - c).T)
        first = int(np.argmin(dist))
        far = np.abs((np.arange(len(P)) - first + len(P) // 2) % len(P) - len(P) // 2) > 40
        second = int(np.argmin(np.where(far, dist, np.inf)))
        idx += [first, second]
    idx = sorted(idx)
    hit = int(np.argmin(np.hypot(*(P - np.array(at)).T)))
    # what the engine leaves after the click (ink), over the dashed stretch it removed
    sx.path_data(d2, fill=None, stroke=ORANGE, width=1.4, dash=[3, 3])
    for piece in sx.trim_at_crossings(shape2, at=at, tolerance=6):
        sx.path_data(piece, fill=None, stroke=INK, width=1.6)
    # every other stretch it keeps in a lighter shade, to show where the stretches begin and end
    near = lambda q: cuts[int(np.argmin([np.hypot(*(np.array(c) - q)) for c in cuts]))]  # noqa: E731
    for k in range(len(idx)):
        a0, a1 = idx[k], idx[(k + 1) % len(idx)]
        run = np.arange(a0, a1 + 1) if a1 > a0 else np.r_[np.arange(a0, len(P)), np.arange(0, a1 + 1)]
        if hit in run or k % 2:
            continue
        sx.poly(np.vstack([near(P[a0]), P[run], near(P[a1])]), stroke="#8D9CE2", width=1.6)
    for x, y in cuts:
        sx.dot(x, y, 3.0, col=ORANGE)
    sx.circle(at[0], at[1], 6, fill=None, stroke=ORANGE, width=1.1)
    sx.text("click", at[0], at[1] + 24, 12, ORANGE, anchor="center")
    sx.text("(b) the stretches; one clicked away", 495, 260, 13, DIM, anchor="center")
