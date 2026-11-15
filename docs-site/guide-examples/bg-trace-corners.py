from splinx import draw as sx

# Corner detection as Splinx's tracer does it, on a rasterised D shape (a rectangle with a half disc). The
# pixel boundary is de-staired (run midpoints, run ends kept only at real turns), resampled every 1.5 px, and
# the turning angle at each point is measured between chords reaching 2.5 px back and forward (5 px where
# that sees almost the same turn). Points above the threshold of the Corners setting (75: 45 degrees) are
# corners; the round side stays one smooth section.
# --- a port of Splinx's trace/fit.rs steps used by the figures (destair, resample, turn angles, corners) ---
import numpy as np

WINDOW, SAMPLE = 2.5, 1.5

def crack_loop(mask):
    """The outer boundary of a 4-connected pixel region as crack vertices, clockwise in y-down."""
    h, w = mask.shape
    nxt = {}
    on = lambda x, y: 0 <= x < w and 0 <= y < h and mask[y, x]
    for y in range(h):
        for x in range(w):
            if not mask[y, x]:
                continue
            if not on(x, y - 1): nxt[(x, y)] = (x + 1, y)
            if not on(x + 1, y): nxt[(x + 1, y)] = (x + 1, y + 1)
            if not on(x, y + 1): nxt[(x + 1, y + 1)] = (x, y + 1)
            if not on(x - 1, y): nxt[(x, y + 1)] = (x, y)
    start = min(nxt)
    loop, p = [start], nxt[start]
    while p != start:
        loop.append(p)
        p = nxt[p]
    return loop

def destair(v):
    n0 = len(v)
    t = []
    for i in range(n0):
        a, b, c = v[i - 1], v[i], v[(i + 1) % n0]
        d1, d2 = (b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1])
        if d1[0] * d2[1] - d1[1] * d2[0] != 0:
            t.append(b)
    n = len(t)
    L = lambda i: abs(t[(i + 1) % n][0] - t[i % n][0]) + abs(t[(i + 1) % n][1] - t[i % n][1])
    D = lambda i: (np.sign(t[(i + 1) % n][0] - t[i % n][0]), np.sign(t[(i + 1) % n][1] - t[i % n][1]))
    def turn(i):
        i %= n
        a, b = D((i + n - 1) % n), D(i)
        return np.sign(a[0] * b[1] - a[1] * b[0])
    out = []
    for i in range(n):
        lin, lout = L((i + n - 1) % n), L(i)
        ti = turn(i)
        keep = (lin >= 2 and lout >= 2) or (ti == turn(i + 1) and lin >= 2 and lout <= 2) or (ti == turn(i - 1) and lout >= 2 and lin <= 2)
        if keep:
            out.append((np.array(t[i], float), True))
        a, b = t[i], t[(i + 1) % n]
        out.append((np.array([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]), False))
    return out

def resample(poly, step=SAMPLE):
    pts, flags = [], []
    n = len(poly)
    for i in range(n):
        (a, fa), (b, _) = poly[i], poly[(i + 1) % n]
        pts.append(a); flags.append(fa)
        d = np.linalg.norm(b - a)
        if d > step:
            k = int(np.ceil(d / step))
            for j in range(1, k):
                pts.append(a + (b - a) * j / k); flags.append(False)
    return np.array(pts), flags

def reach(pts, i, dist, fwd):
    n = len(pts); j = i; acc = 0.0
    for _ in range(n // 2):
        k = (j + 1) % n if fwd else (j - 1) % n
        acc += np.linalg.norm(pts[j] - pts[k]); j = k
        if acc >= dist:
            break
    return j

def turn_angles(pts):
    def ang(i, w):
        a, b = pts[reach(pts, i, w, False)], pts[reach(pts, i, w, True)]
        u, v = pts[i] - a, b - pts[i]
        return abs(np.degrees(np.arctan2(u[0] * v[1] - u[1] * v[0], u @ v)))
    out = []
    for i in range(len(pts)):
        near, far = ang(i, WINDOW), ang(i, 2 * WINDOW)
        out.append(far if (far > near and far <= 1.4 * near) else near)
    return np.array(out)

def corners(pts, pix, threshold):
    n = len(pts); ang = turn_angles(pts); blocked = [False] * n; out = []
    def block(i):
        lo, hi = reach(pts, i, WINDOW, False), reach(pts, i, WINDOW, True)
        j = lo
        while True:
            blocked[j] = True
            if j == hi: break
            j = (j + 1) % n
    for i, a in enumerate(ang):
        if pix[i] and a >= threshold and not blocked[i]:
            out.append(i)
    for i in out: block(i)
    for i in sorted([i for i in range(n) if ang[i] >= threshold and not blocked[i]], key=lambda i: (-ang[i], i)):
        if not blocked[i]:
            out.append(i); block(i)
    return sorted(out), ang

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
H, W = 26, 34
yy, xx = np.mgrid[0:H, 0:W] + 0.5
mask = ((xx >= 2) & (xx <= 18) & (yy >= 2) & (yy <= 24)) | (((xx - 18) ** 2 + (yy - 13) ** 2 <= 11.2 ** 2) & (xx > 18))
loop = crack_loop(mask)
poly = destair(loop)
pts, pix = resample(poly)
THRESH = 120 - 100 * 0.75
cs, ang = corners(pts, pix, THRESH)

C, ox, oy = 7.0, 14, 14
P = lambda p: (ox + C * p[0], oy + C * p[1])
with sx.doc("bg-trace-corners", 660, 240):
    for y in range(H):
        for x in range(W):
            if mask[y, x]:
                sx.rect(ox + C * x, oy + C * y, C, C, fill="#EEF1FB", stroke=None)
    sx.poly([P(v) for v in loop], closed=True, stroke=DIM, width=0.8)
    sx.poly([P(p) for p in pts], closed=True, stroke=BLUE, width=1.4)
    for i in cs:
        q = P(pts[i])
        sx.poly([(q[0] + 6 * np.cos(t), q[1] + 6 * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 20, endpoint=False)],
                closed=True, fill=None, stroke=ORANGE, width=2)
    # turning angle along the boundary
    x0, y0, w, h = 300, 14, 340, 170
    X = lambda i: x0 + w * i / (len(pts) - 1)
    Y = lambda a: y0 + h * (1 - a / 100)
    sx.rect(x0, y0, w, h, fill=None, stroke=DIM, width=0.8)
    sx.line(x0, Y(THRESH), x0 + w, Y(THRESH), stroke=ORANGE, width=1.0, dash=[4, 3])
    sx.poly([(X(i), Y(min(a, 100))) for i, a in enumerate(ang)], stroke=BLUE, width=1.2)
    for i in cs:
        sx.dot(X(i), Y(min(ang[i], 100)), 3, col=ORANGE)
    sx.text("turning angle along the boundary", x0, y0 + h + 22, 13, DIM)
    sx.text("threshold 45°", x0 + 40, Y(THRESH) - 8, 13, ORANGE)
    sx.text("90°", x0 - 6, Y(90) + 5, 13, DIM, anchor="right")
    sx.text("0°", x0 - 6, Y(0) + 5, 13, DIM, anchor="right")
