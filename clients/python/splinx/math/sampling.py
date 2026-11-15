r"""Adaptive sampling of curves, and vectorised clipping of polylines and segments to a window.

The plotting functions of the pack rest on two tasks done well: choosing sample points so a curve looks smooth
at its drawn size without wasting points, and cutting what is drawn to the window. This module provides both,
in numpy, for use directly or by :func:`~splinx.math.calculus.fplot` and the other plots of the pack.

    pieces = sm.sample_function(np.tan, -5, 5, P)      # [(xs, ys)] in data units, cut at the poles
    runs = sm.clip_polyline(pts, (x0, y0, x1, y1))      # the parts of a polyline inside a box

The sampler starts from an even grid and halves every interval whose midpoint strays more than ``tol`` pt from the
chord (all intervals of a level at once, in numpy). An interval that still jumps after the last level is a
discontinuity when one gap accounts for nearly all of its variation (a pole or a step: the curve is cut there),
and an unresolved oscillation otherwise (such as $\sin(1/x)$ near 0: its samples are kept).
"""
from __future__ import annotations

import numpy as np

__all__ = ["sample_function", "clip_polyline", "clip_segments"]


def _eval(f, x):
    with np.errstate(all="ignore"):
        y = np.asarray(f(x), float)
    if y.shape != x.shape:
        y = np.broadcast_to(y, x.shape).astype(float)
    return y


def sample_function(f, a: float, b: float, P=None, tol: float = 0.25, n0: int = 96, depth: int = 12,
                    cap: int = 20000, jump: float | None = None, ylim=None) -> list:
    """Sample the graph of a function adaptively, dense where it bends and cut at poles and jumps.

    Returns points of $y = f(x)$ on $[a, b]$ ($f$ takes numpy arrays) as pieces ``[(xs, ys)]``, also cut where $f$ is
    not finite. ``P`` (a Plot) sets the scale: ``tol`` is in pt on it (without ``P``, in data units of a 300 × 200
    window over $[a, b]$ and ``ylim``). ``jump`` is the screen gap (pt) that counts as a break (default: a third of
    the window height); ``cap`` is the most samples taken."""
    a, b = float(a), float(b)
    if P is not None:
        sx_, sy_ = P.w / (P.xb - P.xa), P.h / (P.yb - P.ya)
        ylo, yhi = P.ya, P.yb
    else:
        ylo, yhi = ylim if ylim is not None else (-1.0, 1.0)
        sx_, sy_ = 300.0 / (b - a), 200.0 / (yhi - ylo)
    span = (yhi - ylo)
    big = 1e3 * span + max(abs(ylo), abs(yhi))  # beyond this, a value is "off to infinity"
    jump_pt = jump if jump is not None else (yhi - ylo) * sy_ / 3.0

    xs = np.linspace(a, b, n0 + 1)
    ys = _eval(f, xs)
    # refine: halve intervals whose midpoint is off the chord (in pt), level by level
    lo_x, hi_x = xs[:-1], xs[1:]
    lo_y, hi_y = ys[:-1], ys[1:]
    keep_x, keep_y = [xs], [ys]
    total = len(xs)
    cand = np.ones(len(lo_x), bool)
    for _ in range(depth):
        if not cand.any() or total > cap:
            break
        la, lb, ya, yb = lo_x[cand], hi_x[cand], lo_y[cand], hi_y[cand]
        m = 0.5 * (la + lb)
        ym = _eval(f, m)
        keep_x.append(m)
        keep_y.append(ym)
        total += len(m)
        cy = np.clip(ym, -big, big)
        chord = 0.5 * (np.clip(ya, -big, big) + np.clip(yb, -big, big))
        dev = np.abs(cy - chord) * sy_
        finite = np.isfinite(ym) & np.isfinite(ya) & np.isfinite(yb)
        # visible part only: both ends far outside the window on the same side needs no detail
        out = ((ya > yhi + span) & (yb > yhi + span) & (ym > yhi + span)) | \
              ((ya < ylo - span) & (yb < ylo - span) & (ym < ylo - span))
        need = ((dev > tol) | ~finite) & ~out
        need &= (lb - la) * sx_ > 1e-3
        lo_x = np.concatenate([la[need], m[need]])
        hi_x = np.concatenate([m[need], lb[need]])
        lo_y = np.concatenate([ya[need], ym[need]])
        hi_y = np.concatenate([ym[need], yb[need]])
        cand = np.ones(len(lo_x), bool)
    X = np.concatenate(keep_x)
    Y = np.concatenate(keep_y)
    order = np.argsort(X, kind="stable")
    X, Y = X[order], Y[order]
    X, idx = np.unique(X, return_index=True)
    Y = Y[idx]
    return _cut(f, X, Y, sy_, jump_pt, big)


def _cut(f, X, Y, sy_, jump_pt, big) -> list:
    finite = np.isfinite(Y)
    breaks = np.zeros(len(X) - 1, bool) if len(X) > 1 else np.zeros(0, bool)
    if len(X) > 1:
        Yc = np.clip(np.where(finite, Y, 0.0), -big, big)
        gap = np.abs(np.diff(Yc)) * sy_
        breaks |= ~(finite[:-1] & finite[1:])
        sus = np.flatnonzero((gap > jump_pt) & finite[:-1] & finite[1:])
        if len(sus):
            # look inside each suspicious interval: one gap carrying the whole variation is a break
            k = 10
            t = np.linspace(0, 1, k + 1)
            xa, xb = X[sus], X[sus + 1]
            grid = xa[:, None] + (xb - xa)[:, None] * t[None, :]
            vals = np.clip(_eval(f, grid), -big, big)
            vals[:, 0], vals[:, -1] = Yc[sus], Yc[sus + 1]
            g = np.abs(np.diff(vals, axis=1))
            tv = g.sum(1)
            ok = np.isfinite(tv)
            single = np.where(ok, g.max(1) >= 0.9 * tv, True)
            breaks[sus[single]] = True
    pieces, start = [], 0
    for i in np.flatnonzero(breaks):
        if i + 1 - start >= 2:
            seg = slice(start, i + 1)
            m = finite[seg]
            if m.all():
                pieces.append((X[seg], Y[seg]))
        start = i + 1
    if len(X) - start >= 2 and finite[start:].all():
        pieces.append((X[start:], Y[start:]))
    return pieces


def clip_segments(A, B, box):
    r"""Clip many segments to a box at once by the Liang–Barsky algorithm.

    ``A`` and ``B`` ($n \times 2$) are the ends, ``box`` is (x0, y0, x1, y1). Returns ``(keep, t0, t1)``: which
    segments meet the box and the parameters $t_0, t_1$ of the part inside, on $A + t(B - A)$."""
    A = np.asarray(A, float)
    B = np.asarray(B, float)
    x0, y0, x1, y1 = box
    d = B - A
    p = np.stack([-d[:, 0], d[:, 0], -d[:, 1], d[:, 1]], 1)
    q = np.stack([A[:, 0] - x0, x1 - A[:, 0], A[:, 1] - y0, y1 - A[:, 1]], 1)
    with np.errstate(divide="ignore", invalid="ignore"):
        r = q / p
    t0 = np.max(np.where(p < 0, r, 0.0), axis=1)
    t1 = np.min(np.where(p > 0, r, 1.0), axis=1)
    parallel_out = ((p == 0) & (q < 0)).any(1)
    keep = (t0 <= t1) & ~parallel_out & np.isfinite(t0) & np.isfinite(t1)
    return keep, t0, t1


def clip_polyline(P, box, min_len: int = 2) -> list:
    r"""Cut a polyline to a box, keeping the runs inside with exact crossing points.

    Returns the runs of the polyline ``P`` ($n \times 2$) inside ``box`` (x0, y0, x1, y1), cut where it leaves, with
    the exact crossing points (vectorised)."""
    P = np.asarray(P, float)
    if len(P) < 2:
        return []
    A, B = P[:-1], P[1:]
    keep, t0, t1 = clip_segments(A, B, box)
    if not keep.any():
        return []
    d = B - A
    s = A + t0[:, None] * d
    e = A + t1[:, None] * d
    # a run continues from segment i-1 to i when both are kept and the cut leaves both whole at their joint
    cont = np.zeros(len(A), bool)
    cont[1:] = keep[:-1] & keep[1:] & (t1[:-1] >= 1 - 1e-12) & (t0[1:] <= 1e-12)
    idx = np.flatnonzero(keep)
    nxt = np.zeros(len(A), bool)
    nxt[:-1] = cont[1:]
    starts, ends = idx[~cont[idx]], idx[~nxt[idx]]
    runs = []
    for i0, j in zip(starts.tolist(), ends.tolist()):
        pts = np.vstack([s[i0:i0 + 1], e[i0:j + 1]])
        if len(pts) >= min_len:
            runs.append(pts)
    return runs
