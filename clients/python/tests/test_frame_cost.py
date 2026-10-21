"""What a frame costs in Python, counted rather than timed: work the client must not repeat per shape."""
import json
import re

import numpy as np

from splinx import client
from splinx import draw
from splinx.tex import NUM, xform
from splinx.client import Session, _approx_size, _site


def _here():
    return _site(), _site(chain=False)


def test_the_short_walk_finds_the_same_line():
    full, short = _here()
    assert short[:2] == full[:2]
    assert short[2] is None and full[2] is not None


def test_queueing_encodes_no_json(monkeypatch):
    with Session() as s:
        s.ex("file.new", width=100, height=100)
        calls = []
        real = client.json.dumps
        monkeypatch.setattr(client.json, "dumps", lambda *a, **k: calls.append(1) or real(*a, **k))
        for i in range(50):
            s.queue("path.create", d=f"M{i},0 L{i},10", closed=False, appearance={"fill": None, "stroke": "#000000"})
        assert calls == [], "a queued call is encoded once, when the batch goes"
        s.flush()
        assert len(calls) == 1


def test_the_size_estimate_is_close():
    for params in ({"d": "M1.00,2.00 L3.00,4.00 " * 50, "closed": True, "appearance": {"fill": "#123456", "stroke": None}},
                   {"x": 1.5, "y": 2.25, "width": 10.0, "height": 4.0, "appearance": {"fill": None, "stroke": "#000"}},
                   {"ids": list(range(100)), "opacity": 50}):
        exact = len(json.dumps(params))
        assert 0.5 * exact <= _approx_size(params) <= 2 * exact, params


# ---------------------------------------------------------------- path text: the same as one format per number
def _ref_d(P, closed=False):
    return "M" + " L".join(f"{a:.2f},{b:.2f}" for a, b in np.asarray(P, float)) + (" Z" if closed else "")


def _ref_xform(d, a, b, c, dd, e, f):
    out, toks = [], re.findall(r"[MLCZ]|" + NUM.pattern, d)
    i = 0
    while i < len(toks):
        if toks[i] in "MLCZ":
            out.append(toks[i])
            i += 1
            continue
        x, y = float(toks[i]), float(toks[i + 1])
        out.append(f"{a * x + c * y + e:.3f},{b * x + dd * y + f:.3f}")
        i += 2
    return " ".join(out)


def test_path_text_is_unchanged():
    rng = np.random.default_rng(7)
    for n in (2, 5, 300):
        P = rng.normal(size=(n, 2)) * 10 ** rng.uniform(-3, 4)
        P[0] = (-0.001, 0.004)  # rounds to -0.00
        for closed in (False, True):
            assert draw._d(P, closed) == _ref_d(P, closed)
    d = "M 1.5 2 L -3.25,4e-1 C 1 2 3 4 5 6 Z M.5-.5L7 8Z"
    for m in ((1, 0, 0, 1, 0, 0), (0.37, 0, 0, 0.37, 101.25, -7.5), (2, 0.5, -0.25, 1.5, 3, 4)):
        assert xform(d, *m) == _ref_xform(d, *m)
    assert xform("", 1, 0, 0, 1, 0, 0) == ""


def test_outline_text_is_unchanged():
    from splinx.three.iso import outline_d
    rng = np.random.default_rng(3)
    xy = rng.uniform(0, 300, size=(40, 2))
    order, starts = np.arange(40), np.array([0, 12, 30])
    got = outline_d(xy, order, starts, tol=0, min_area=0)
    xs, ys = np.round(xy[:, 0], 2).tolist(), np.round(xy[:, 1], 2).tolist()
    want = "".join("M" + "L".join(f"{xs[k]:g},{ys[k]:g}" for k in range(s, e)) + "Z"
                   for s, e in ((0, 12), (12, 30), (30, 40)))
    assert got == want


def test_dots_text_is_unchanged(monkeypatch):
    got = []

    class Fake:
        def queue(self, command, **params):
            got.append(params["d"])
    monkeypatch.setattr(draw, "session", lambda: Fake())
    P = np.random.default_rng(5).uniform(-50, 500, size=(450, 2))
    draw.dots(P, r=2.3)
    r, k = 2.3, 0.5523 * 2.3
    segs = [f"M{x + r:.2f},{y:.2f} C{x + r:.2f},{y + k:.2f} {x + k:.2f},{y + r:.2f} {x:.2f},{y + r:.2f} "
            f"C{x - k:.2f},{y + r:.2f} {x - r:.2f},{y + k:.2f} {x - r:.2f},{y:.2f} "
            f"C{x - r:.2f},{y - k:.2f} {x - k:.2f},{y - r:.2f} {x:.2f},{y - r:.2f} "
            f"C{x + k:.2f},{y - r:.2f} {x + r:.2f},{y - k:.2f} {x + r:.2f},{y:.2f} Z" for x, y in P]
    assert got == [" ".join(segs[:400]), " ".join(segs[400:])]


# ---------------------------------------------------------------- marching squares: all cells at once, same segments
def _ref_cells(F, xs, ys):
    """The cell-by-cell marching squares the vectorised one replaces."""
    segs = []

    def cross(p, q, fp, fq):
        t = fp / (fp - fq) if fp != fq else 0.5
        return (p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]))
    for i in range(F.shape[0] - 1):
        for j in range(F.shape[1] - 1):
            c = [(xs[j], ys[i]), (xs[j + 1], ys[i]), (xs[j + 1], ys[i + 1]), (xs[j], ys[i + 1])]
            f = [F[i, j], F[i, j + 1], F[i + 1, j + 1], F[i + 1, j]]
            if not all(np.isfinite(f)):
                continue
            pts = [cross(c[k], c[(k + 1) % 4], f[k], f[(k + 1) % 4]) for k in range(4)
                   if (f[k] > 0) != (f[(k + 1) % 4] > 0)]
            if len(pts) == 2:
                segs.append(pts)
            elif len(pts) == 4:
                if (np.mean(f) > 0) == (f[0] > 0):
                    segs += [[pts[0], pts[3]], [pts[1], pts[2]]]
                else:
                    segs += [[pts[0], pts[1]], [pts[2], pts[3]]]
    return segs


def test_marching_squares_finds_the_same_segments():
    from splinx.plot.axes import _cell_segments
    rng = np.random.default_rng(11)
    xs, ys = np.linspace(-2, 2, 41), np.linspace(-1.5, 1.5, 31)
    X, Y = np.meshgrid(xs, ys)
    noisy = rng.normal(size=X.shape)
    noisy[4, 5], noisy[9, :] = np.nan, np.inf
    for F in (Y ** 2 - X ** 3 + X - 0.3, np.sin(3 * X) * np.cos(3 * Y), X * Y + 1e-3,
              np.where(rng.random(X.shape) > 0.5, 1.0, -1.0), noisy):  # saddles, holes
        want = _ref_cells(F, xs, ys)
        assert want and _cell_segments(F, xs, ys) == want


def _ref_clip(P, x0, y0, x1, y1):
    """The segment-by-segment Liang–Barsky the vectorised one replaces."""
    out, cur = [], []
    for a, b in zip(P[:-1], P[1:]):
        d = b - a
        t0, t1, ok = 0.0, 1.0, True
        for p, q in ((-d[0], a[0] - x0), (d[0], x1 - a[0]), (-d[1], a[1] - y0), (d[1], y1 - a[1])):
            if abs(p) < 1e-12:
                if q < 0:
                    ok = False
                    break
            else:
                r = q / p
                if p < 0:
                    t0 = max(t0, r)
                else:
                    t1 = min(t1, r)
        if not ok or t0 > t1:
            if len(cur) > 1:
                out.append(np.array(cur))
            cur = []
            continue
        A, B = a + t0 * d, a + t1 * d
        if not cur or np.linalg.norm(np.array(cur[-1]) - A) > 1e-6:
            if len(cur) > 1:
                out.append(np.array(cur))
            cur = [A]
        cur.append(B)
        if t1 < 1:
            out.append(np.array(cur))
            cur = []
    if len(cur) > 1:
        out.append(np.array(cur))
    return out


def test_clipping_finds_the_same_pieces():
    rng = np.random.default_rng(4)
    for P in (np.cumsum(rng.normal(size=(400, 2)) * 9, 0) + 100, rng.uniform(-60, 260, (200, 2)),
              np.array([[0, 50], [50, 50], [250, 50], [250, 80], [100, 80]], float),  # along an edge, outside
              np.array([[np.nan, 5], [10, 10], [300, 30], [40, 40]]), np.array([[-10, -10], [-20, -20]], float)):
        want, got = _ref_clip(P, 0, 0, 200, 200), draw._clip(P, 0, 0, 200, 200)
        assert len(got) == len(want)
        assert all(np.array_equal(g, w, equal_nan=True) for g, w in zip(got, want))


# ---------------------------------------------------------------- iso surfaces: same boundary, same interpolation
def test_boundary_and_interpolation_are_unchanged():
    from splinx.three.iso import Grid, boundary, isosurface
    x = np.linspace(-2, 2, 18)
    X, Y, Z = np.meshgrid(x, x, x, indexing="ij")
    g = Grid(np.exp(-(X ** 2 + Y ** 2 + 2 * Z ** 2)), (-2, -2, -2), x[1] - x[0])
    m = isosurface(g, 0.3)
    for F in (m.F, m.F[: len(m.F) // 3], m.F[:0]):
        h = np.asarray(F, np.int64).reshape(-1, 3)[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
        n = np.int64(len(m.V))
        want = h[~np.isin(h[:, 1] * n + h[:, 0], h[:, 0] * n + h[:, 1])]
        assert np.array_equal(boundary(F, len(m.V)), want)
    P = np.random.default_rng(1).uniform(-2.5, 2.5, (500, 3))
    for A in (g.values, np.stack(np.gradient(g.values, *g.spacing), -1)):
        q = (P - g.origin) / g.spacing
        nn = np.array(A.shape[:3])
        i0 = np.clip(np.floor(q).astype(int), 0, nn - 2)
        f = np.clip(q - i0, 0.0, 1.0)
        want = 0.0
        for dx in (0, 1):
            for dy in (0, 1):
                for dz in (0, 1):
                    w = (f[:, 0] if dx else 1 - f[:, 0]) * (f[:, 1] if dy else 1 - f[:, 1]) * (f[:, 2] if dz else 1 - f[:, 2])
                    v = A[i0[:, 0] + dx, i0[:, 1] + dy, i0[:, 2] + dz]
                    want = want + (w[:, None] * v if v.ndim == 2 else w * v)
        assert np.array_equal(g._interp(A, P), want)


# ---------------------------------------------------------------- stream lines: traced on floats, once per field
def _ref_streamlines(P, f, density: float = 1.0, min_length: float = 0.05, step: float = 0.004, max_steps: int = 2000,
                seed_offset: float = 0.5):
    """The numpy-per-step tracing the float one replaces."""
    n = max(4, int(round(30 * density)))
    sx_, sy_ = (P.xb - P.xa), (P.yb - P.ya)
    taken = np.zeros((n, n), bool)

    def cell(p):
        i = int((p[0] - P.xa) / sx_ * n)
        j = int((p[1] - P.ya) / sy_ * n)
        return (min(max(i, 0), n - 1), min(max(j, 0), n - 1))

    def inside(p):
        return P.xa <= p[0] <= P.xb and P.ya <= p[1] <= P.yb

    def vel(p):
        with np.errstate(all="ignore"):
            u, v = f(np.asarray(p[0], float), np.asarray(p[1], float))
        d = np.array([float(u) / sx_, float(v) / sy_])
        L = float(np.hypot(*d))
        if not np.isfinite(L) or L < 1e-12:
            return None
        return d / L

    def trace(p0, sign):
        pts, mine = [], set()
        p = np.array(p0, float)
        for _ in range(max_steps):
            d1 = vel(p)
            if d1 is None:
                break
            mid = p + sign * d1 * step * 0.5 * np.array([sx_, sy_])
            d2 = vel(mid)
            if d2 is None:
                break
            q = p + sign * d2 * step * np.array([sx_, sy_])
            if not inside(q):
                break
            c = cell(q)
            if taken[c] and c not in mine:
                break
            mine.add(c)
            pts.append(q)
            p = q
        return pts, mine

    lines = []
    for j in range(n):
        for i in range(n):
            if taken[i, j]:
                continue
            p0 = np.array([P.xa + (i + seed_offset) / n * sx_, P.ya + (j + seed_offset) / n * sy_])
            if vel(p0) is None:
                continue
            fwd, c1 = trace(p0, 1)
            back, c2 = trace(p0, -1)
            pts = back[::-1] + [p0] + fwd
            if len(pts) < 3:
                continue
            A = np.array(pts)
            L = np.hypot(np.diff(A[:, 0]) / sx_, np.diff(A[:, 1]) / sy_).sum()
            if L < min_length:
                continue
            for c in c1 | c2 | {cell(p0)}:
                taken[c] = True
            lines.append(P.P(A[:, 0], A[:, 1]))
    return lines


def test_stream_lines_are_unchanged_and_traced_once():
    from splinx.physics.flows import streamlines
    P = draw.Plot(20, 10, 340, 190, (-3, 3), (-1.7, 1.7))
    k = [0.25]
    calls = [0]

    def f(x, y):
        calls[0] += 1
        return y, -np.sin(x) - k[0] * y
    for field, dens in ((f, 1.0), (lambda x, y: (x * x - y, x * y - 1), 0.7), (lambda x, y: (np.log(x), y), 0.8)):
        want = _ref_streamlines(P, field, dens)
        got = streamlines(P, field, dens)
        assert len(got) == len(want) and all(np.array_equal(g, w) for g, w in zip(got, want))
    calls[0] = 0
    again = streamlines(P, f, 1.0)
    assert calls[0] == 1, "the same field: one probe, no tracing"
    assert all(np.array_equal(g, w) for g, w in zip(again, _ref_streamlines(P, f, 1.0)))
    k[0] = 0.6  # the field changed: traced again
    calls[0] = 0
    changed = streamlines(P, f, 1.0)
    assert calls[0] > 100
    assert all(np.array_equal(g, w) for g, w in zip(changed, _ref_streamlines(P, f, 1.0)))
