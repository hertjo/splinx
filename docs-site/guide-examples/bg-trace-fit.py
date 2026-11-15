from splinx import draw as sx

# Schneider fitting as Splinx's tracer runs it, on boundary points of an S-shaped edge (spaced 1.5 px, with
# the half-pixel jitter of a de-staired boundary). Left: one cubic with the end tangents fixed and the
# handle lengths solved by least squares, the points placed by chord length; grey lines join each point to
# where the curve puts it. Middle: after Newton steps that move each parameter to the nearest point of the
# curve. Right: the error is still above the tolerance (1.25 px, Paths 50), so the section is split at its
# worst point with a shared tangent and both halves fitted.
# --- a port of Splinx's Schneider fitting in trace/fit.rs ---
import numpy as np
WINDOW, MAX_SWEEP = 2.5, 120.0

def unit(v):
    l = np.hypot(*v)
    return v / l if l > 1e-12 else None

def bez(c, t):
    t = np.asarray(t, float)[..., None]
    return (1 - t) ** 3 * c[0] + 3 * (1 - t) ** 2 * t * c[1] + 3 * (1 - t) * t ** 2 * c[2] + t ** 3 * c[3]

def generate(d, u, t1, t2):
    p0, p3 = d[0], d[-1]
    C = np.zeros((2, 2)); X = np.zeros(2)
    for p, t in zip(d, u):
        s = 1 - t
        b0, b1, b2, b3 = s ** 3, 3 * t * s * s, 3 * t * t * s, t ** 3
        a1, a2 = t1 * b1, t2 * b2
        C[0, 0] += a1 @ a1; C[0, 1] += a1 @ a2; C[1, 1] += a2 @ a2
        tmp = p - (p0 * (b0 + b1) + p3 * (b2 + b3))
        X[0] += a1 @ tmp; X[1] += a2 @ tmp
    C[1, 0] = C[0, 1]
    det = C[0, 0] * C[1, 1] - C[1, 0] * C[0, 1]
    seg = np.linalg.norm(p3 - p0)
    if abs(det) > 1e-12:
        al, ar = (X[0] * C[1, 1] - C[0, 1] * X[1]) / det, (C[0, 0] * X[1] - C[1, 0] * X[0]) / det
    else:
        al = ar = seg / 3
    eps = 1e-6 * seg
    if not (np.isfinite(al) and np.isfinite(ar)) or al < eps or ar < eps:
        al = ar = seg / 3
    al, ar = min(al, seg), min(ar, seg)
    return np.array([p0, p0 + t1 * al, p3 + t2 * ar, p3])

def max_error(d, u, c):
    e = np.linalg.norm(bez(c, u) - d, axis=1)
    i = int(np.argmax(e)) if e.max() > 0 else len(d) // 2
    return e[i], i

def reparameterize(d, u, c):
    q1 = [(c[1] - c[0]) * 3, (c[2] - c[1]) * 3, (c[3] - c[2]) * 3]
    q2 = [(q1[1] - q1[0]) * 2, (q1[2] - q1[1]) * 2]
    out = u.copy()
    for k, (p, t) in enumerate(zip(d, u)):
        s = 1 - t
        q = bez(c, t)
        d1 = q1[0] * s * s + q1[1] * 2 * s * t + q1[2] * t * t
        d2 = q2[0] * s + q2[1] * t
        f = q - p
        den = d1 @ d1 + f @ d2
        if abs(den) > 1e-12:
            out[k] = np.clip(t - (f @ d1) / den, 0, 1)
    return out

def chord_params(d):
    acc = np.r_[0, np.cumsum(np.linalg.norm(np.diff(d, axis=0), axis=1))]
    return acc / acc[-1]

def fit_one(d, t1, t2, tol, steps=6):
    u = chord_params(d)
    c = generate(d, u, t1, t2)
    err, split = max_error(d, u, c)
    if tol < err < max(tol * 6, 4):
        for _ in range(steps):
            u = reparameterize(d, u, c)
            c2 = generate(d, u, t1, t2)
            e2, s2 = max_error(d, u, c2)
            if e2 < err:
                c, err, split = c2, e2, s2
            if err <= tol:
                break
    return c, err, split

def center_tangent(d, i):
    a = i
    while a > 0 and np.linalg.norm(d[a] - d[i]) < WINDOW: a -= 1
    b = i
    while b + 1 < len(d) and np.linalg.norm(d[b] - d[i]) < WINDOW: b += 1
    return unit(d[b] - d[a])

def sweep_ok(t1, t2):
    e = -t2
    return abs(np.degrees(np.arctan2(t1[0] * e[1] - t1[1] * e[0], t1 @ e))) <= MAX_SWEEP

def fit_cubics(d, t1, t2, tol):
    out, stack = [], [(0, len(d) - 1, t1, t2)]
    while stack:
        a, b, t1, t2 = stack.pop()
        if b <= a: continue
        pts = d[a:b + 1]
        c, err, split = fit_one(pts, t1, t2, tol)
        if (err <= tol and sweep_ok(t1, t2)) or len(pts) <= 3:
            out.append((c, a, b)); continue
        m = len(pts); margin = m // 8 if m > 64 else 1
        s = a + int(np.clip(split, margin, m - 1 - margin))
        tc = center_tangent(d, s)
        stack.append((s, b, tc, t2)); stack.append((a, s, t1, -tc))
    i = 0
    while i + 1 < len(out):
        (c0, a, _), (c1, _, b) = out[i], out[i + 1]
        t1, t2 = unit(c0[1] - c0[0]), unit(c1[2] - c1[3])
        c, err, _ = fit_one(d[a:b + 1], t1, t2, tol)
        if err <= tol and sweep_ok(t1, t2):
            out[i] = (c, a, b); out.pop(i + 1)
        else:
            i += 1
    return out

def end_tangents(d):
    k = 1
    while k + 1 < len(d) and np.linalg.norm(d[k] - d[0]) < WINDOW: k += 1
    t1 = unit(d[k] - d[0])
    k = len(d) - 2
    while k > 0 and np.linalg.norm(d[k] - d[-1]) < WINDOW: k -= 1
    return t1, unit(d[k] - d[-1])

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
s = np.linspace(0, 1, 400)
curve = np.c_[60 * s, 14 * np.sin(2 * np.pi * s) + 10 * s]
arc = np.r_[0, np.cumsum(np.linalg.norm(np.diff(curve, axis=0), axis=1))]
q = np.arange(0, arc[-1], 1.5)
d = np.c_[np.interp(q, arc, curve[:, 0]), np.interp(q, arc, curve[:, 1])]
rng = np.random.default_rng(3)
d[1:-1] += rng.uniform(-0.3, 0.3, d[1:-1].shape)
TOL = 0.45 + 1.6 * (1 - 0.5)
t1, t2 = end_tangents(d)

u0 = chord_params(d)
c0 = generate(d, u0, t1, t2)
u1 = u0.copy(); c1 = c0
for _ in range(6):
    u1 = reparameterize(d, u1, c1)
    c1 = generate(d, u1, t1, t2)
final = fit_cubics(d, t1, t2, TOL)

K = 3.0
def panel(ox, oy, curves, u=None, title=""):
    T = lambda p: (ox + K * p[0], oy - K * p[1])
    if u is not None:
        for p, b in zip(d, bez(curves[0], u)):
            sx.line(*T(p), *T(b), stroke=DIM, width=0.8)
    for c in curves:
        sx.poly([T(p) for p in bez(c, np.linspace(0, 1, 80))], stroke=BLUE, width=1.6)
    for p in d:
        sx.dot(*T(p), 1.6, col=ORANGE)
    sx.text(title, ox + K * 30, 168, 13, DIM, anchor="center")
    return T

with sx.doc("bg-trace-fit", 660, 178):
    e0 = max_error(d, u0, c0)[0]; e1 = max_error(d, u1, c1)[0]
    panel(20, 105, [c0], u0, f"chord lengths: {e0:.1f} px")
    panel(240, 105, [c1], u1, f"Newton steps: {e1:.1f} px")
    T = panel(460, 105, [c for c, _, _ in final], None, f"split: {len(final)} curves")
    for c, a, b in final[1:]:
        sx.poly([(T(c[0])[0] + 5 * np.cos(t), T(c[0])[1] + 5 * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 20, endpoint=False)],
                closed=True, fill=None, stroke=INK, width=1.2)
