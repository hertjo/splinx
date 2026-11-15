import numpy as np
from splinx import draw as sx

# The ray tracer's bounding volume hierarchy, built in two dimensions with the same rules: binned centroids (12 bins
# per axis), the surface area heuristic (in 2D the box's perimeter stands in for its area), leaves of at most two
# triangles. One ray walks it nearest child first and stops looking past its closest hit: the blue boxes are the
# ones it opens, the orange triangles the only ones it tests.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LEAF, BINS = 2, 12
rng = np.random.default_rng(7)

# small triangles in three clusters, as the parts of a scene are
tris = []
for (cx, cy, n, s) in [(110, 70, 14, 46), (300, 150, 16, 52), (470, 70, 12, 40)]:
    for _ in range(n):
        c = np.array([cx, cy]) + rng.normal(0, s * 0.55, 2)
        a = rng.uniform(0, 2 * np.pi)
        r = rng.uniform(6, 11)
        tris.append(np.array([c + r * np.array([np.cos(a + k * 2.1 + rng.uniform(-.3, .3)), np.sin(a + k * 2.1)]) for k in range(3)]))
tris = np.array(tris)

def box(pts):
    return pts.min(0), pts.max(0)

def half_perimeter(lo, hi):
    d = hi - lo
    return 0.0 if d[0] < 0 else d[0] + d[1]

nodes = []  # (lo, hi, children or None, items)

def split(items, depth):
    pts = tris[items].reshape(-1, 2)
    lo, hi = box(pts)
    me = len(nodes)
    nodes.append([lo, hi, None, items, depth])
    n = len(items)
    if n <= LEAF:
        return me
    cents = tris[items].mean(1)
    best = None
    for axis in range(2):
        a, b = cents[:, axis].min(), cents[:, axis].max()
        if b - a < 1e-9:
            continue
        bins = np.minimum(((cents[:, axis] - a) / (b - a) * BINS).astype(int), BINS - 1)
        for cut in range(1, BINS):
            L, R = items[bins < cut], items[bins >= cut]
            if len(L) == 0 or len(R) == 0:
                continue
            cost = half_perimeter(*box(tris[L].reshape(-1, 2))) * len(L) + half_perimeter(*box(tris[R].reshape(-1, 2))) * len(R)
            if best is None or cost < best[0]:
                best = (cost, L, R)
    leaf_cost = half_perimeter(lo, hi) * n
    if best is None or (best[0] >= leaf_cost and n <= 4 * LEAF):
        return me
    l = split(best[1], depth + 1)
    r = split(best[2], depth + 1)
    nodes[me][2] = (l, r)
    return me

split(np.arange(len(tris)), 0)

def slab(lo, hi, o, d, tmax):
    with np.errstate(divide="ignore", invalid="ignore"):
        t1, t2 = (lo - o) / d, (hi - o) / d
    tn, tf = np.minimum(t1, t2).max(), np.maximum(t1, t2).min()
    return tn if tn <= tf and tf >= 0 and tn <= tmax else None

def hit_tri(t, o, d):
    best = None
    for k in range(3):
        p, q = t[k], t[(k + 1) % 3]
        e = q - p
        den = d[0] * e[1] - d[1] * e[0]
        if abs(den) < 1e-12:
            continue
        w = p - o
        s = (w[0] * e[1] - w[1] * e[0]) / den
        u = (w[0] * d[1] - w[1] * d[0]) / den
        if s > 0 and 0 <= u <= 1 and (best is None or s < best):
            best = s
    return best

o = np.array([10.0, 110.0]); d = np.array([1.0, -0.1]); d /= np.linalg.norm(d)
far = 1e9
opened, tested, hit = set(), set(), None
stack = [(0, slab(nodes[0][0], nodes[0][1], o, d, far))]
while stack:
    at, tin = stack.pop()
    if tin is None or tin > far:
        continue
    opened.add(at)
    lo, hi, kids, items, _ = nodes[at]
    if kids is None:
        for i in items:
            tested.add(int(i))
            s = hit_tri(tris[i], o, d)
            if s is not None and s < far:
                far, hit = s, int(i)
        continue
    hits = [(k, slab(nodes[k][0], nodes[k][1], o, d, far)) for k in kids]
    hits = [h for h in hits if h[1] is not None]
    hits.sort(key=lambda h: -h[1])  # nearer pushed last
    stack.extend(hits)

with sx.doc("bg-rt-bvh", 640, 236):
    for k, (lo, hi, kids, items, depth) in enumerate(nodes):
        pad = 3.0 - 0.5 * min(depth, 4)
        col, w = (BLUE, 1.1) if k in opened else ("#C9CCD8", 0.7)
        sx.rect(lo[0] - pad, lo[1] - pad, hi[0] - lo[0] + 2 * pad, hi[1] - lo[1] + 2 * pad, fill=None, stroke=col, width=w)  # lint-ok: nested boxes
    for i, t in enumerate(tris):
        fill = ORANGE if i in tested else "#DADCE6"
        sx.poly([tuple(p) for p in t], closed=True, fill=fill, stroke=None)
    end = o + d * far
    sx.line(o[0], o[1], end[0], end[1], stroke=INK, width=1.3)  # lint-ok: the ray crosses the boxes it opens
    sx.circle(end[0], end[1], 3, fill=INK, stroke=None)
    sx.circle(o[0], o[1], 3, fill=INK, stroke=None)
    sx.text(f"{len(tested)} of {len(tris)} triangles tested", 590, 222, 13, DIM, anchor="right")
