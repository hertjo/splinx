"""Fields on a plot: filled iso-bands of a sampled function and a vectorised quiver.

    sx.iso_bands(P, f, levels, colors)          # nested superlevel sets {f ≥ level}, filled, lowest first
    d = sx.iso_band_paths(F, xs, ys, levels, P)  # the same as SVG path data (one string per level)
    P.quiver(X, Y, U, V, compress="tanh", colors=[c0, c1, c2])   # long arrows tamed, three colour classes

Bands are cut from a triangulated grid (every cell two triangles, the field linear on each), each level from the
one below it, so the regions are nested exactly: drawn lowest first, every band lies wholly on the one under it and
no seams show between neighbours. Each band is one compound path whose loops keep the triangles' orientation (holes
included, filled with the non-zero rule). Vector all the way: the bands look the same in PDF, SVG, HTML and video.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["iso_bands", "iso_band_paths", "mesh_band_paths", "quiver"]


# ---------------------------------------------------------------- iso-bands
def _grid_mesh(nx: int, ny: int) -> np.ndarray:
    """The triangles of an ny × nx grid of vertices (vertex i·nx + j), two per cell, one orientation."""
    j, i = np.meshgrid(np.arange(nx - 1), np.arange(ny - 1))
    a = (i * nx + j).ravel()
    b, c, d = a + 1, a + nx + 1, a + nx
    return np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]).astype(np.int64)


_MESHES: dict = {}


def iso_band_paths(F, xs, ys, levels, P=None, tol: float = 0.3, min_area: float = 0.4) -> list:
    """SVG path data of the superlevel sets {F ≥ level} for each of the (increasing) ``levels``: ``F[i, j]`` sampled
    at (xs[j], ys[i]) (as :func:`~splinx.plot.axes.contour_lines`), linear on the triangles of the grid. With ``P``
    (a :class:`~splinx.draw.Plot`) the data are mapped to points; otherwise ``xs``, ``ys`` are already points.
    ``tol``: points closer than this along a loop are merged; loops enclosing less than ``min_area`` are left out.
    Returns one string per level ("" where the set is empty)."""
    from ..three.iso import boundary
    F = np.asarray(F, float)
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    ny, nx = F.shape
    key = (nx, ny)
    if key not in _MESHES:
        if len(_MESHES) > 16:
            _MESHES.clear()
        T = _grid_mesh(nx, ny)
        _MESHES[key] = (T, boundary(T, nx * ny))
    T, B = _MESHES[key]
    X, Y = np.meshgrid(xs, ys)
    if P is not None:
        X, Y = P.X(X), P.Y(Y)
    return _bands(np.c_[X.ravel(), Y.ravel()], F.ravel(), T, B, levels, tol, min_area)


def _bands(xy, values, T, B, levels, tol, min_area) -> list:
    from ..three.iso import clip, outline, outline_d
    v = np.nan_to_num(np.asarray(values, float), nan=-np.inf)
    A = np.column_stack([xy, np.where(np.isfinite(v), v, -1e300)])
    out = []
    for lev in levels:
        if len(T):
            A, T, B = clip(T, A, 2, float(lev), B)
        if not len(T):
            out.append("")
            continue
        order, starts = outline(T, len(A), B)
        out.append(outline_d(A[:, :2], order, starts, min_points=3, tol=tol, min_area=min_area))
    return out


def mesh_band_paths(xy, faces, values, levels, tol: float = 0.3, min_area: float = 0.4) -> list:
    """:func:`iso_band_paths` on any triangle mesh: points ``xy`` (n, 2) in pt, triangles ``faces`` (m, 3) (one
    orientation), a value per point; the superlevel sets {value ≥ level} for the increasing ``levels``, nested,
    one SVG path string each. For fields on a triangle (a simplex), a disc, any domain you can triangulate."""
    from ..three.iso import boundary
    T = np.asarray(faces, np.int64).reshape(-1, 3)
    xy = np.asarray(xy, float)
    return _bands(xy, values, T, boundary(T, len(xy)), levels, tol, min_area)


def iso_bands(P, F, levels, colors, xs=None, ys=None, n: int = 96, opacity=None, stroke=None, width: float = 0.5,
              tol: float = 0.3, min_area: float = 0.4) -> list:
    """Filled iso-bands on the plot ``P``: for each of the increasing ``levels`` the region where the field is at
    least that level, filled with ``colors[k]`` (one colour, or one per level), lowest first, one path each. ``F``
    is a function ``f(X, Y)`` (numpy arrays; sampled on an ``n`` × ``n`` grid over the window) or an array
    ``F[i, j]`` at (xs[j], ys[i]) (default: spread over the window). ``opacity``: one number or one per level;
    ``stroke``: also outline each band (a colour). Returns the path data per level."""
    if callable(F):
        xs = np.linspace(P.xa, P.xb, n) if xs is None else np.asarray(xs, float)
        ys = np.linspace(P.ya, P.yb, n) if ys is None else np.asarray(ys, float)
        X, Y = np.meshgrid(xs, ys)
        with np.errstate(all="ignore"):
            F = np.asarray(F(X, Y), float)
    else:
        F = np.asarray(F, float)
        xs = np.linspace(P.xa, P.xb, F.shape[1]) if xs is None else np.asarray(xs, float)
        ys = np.linspace(P.ya, P.yb, F.shape[0]) if ys is None else np.asarray(ys, float)
    levels = list(levels)
    ds = iso_band_paths(F, xs, ys, levels, P, tol=tol, min_area=min_area)
    cols = [colors] * len(levels) if isinstance(colors, str) else list(colors)
    ops = opacity if isinstance(opacity, (list, tuple, np.ndarray)) else [opacity] * len(levels)
    s = _draw.session()
    for k, d in enumerate(ds):
        if not d:
            continue
        look = {"fill": cols[k % len(cols)], "stroke": stroke, "width": width if stroke else 0}
        if ops[k] is not None:
            look["opacity"] = ops[k]
        s.queue("path.create", d=d, closed=True, appearance=_draw._look(**look))
    if ds and any(ds):
        x0, y0 = float(P.x0), float(P.y0)
        _draw._check.add(_draw._check.Item("shape", (x0, y0, x0 + P.w, y0 + P.h), _draw._origin()))
    return ds


# ---------------------------------------------------------------- quiver
def _fmt_paths(A: np.ndarray, closed: bool) -> str:
    """Path data of polylines A (n, k, 2), the same text as ``" ".join(draw._d(p, closed) for p in A)``."""
    n, k, _ = A.shape
    one = "M" + " L".join(["%.2f,%.2f"] * k) + (" Z" if closed else "")
    return " ".join([one] * n) % tuple(A.ravel().tolist())


def _emit(A: np.ndarray, closed: bool, look: dict):
    if not len(A):
        return None
    ap = _draw._look(**look)
    _draw._record_paths(list(A), ap)
    return _draw.session().queue("path.create", d=_fmt_paths(A, closed), closed=closed, appearance=ap)


def quiver(P, X, Y, U, V, col=_draw.INK, w: float = 0.6, scale=None, head: float = 3.0, min_len: float = 0.6,
           compress=None, cap=None, colors=None, opacity=None) -> float:
    """Arrows (U, V) at (X, Y) on the plot ``P``, all data units, built for whole arrays at once (no Python loop
    over arrows): ``P.quiver`` is this. ``scale`` (pt per data unit) defaults to the longest arrow ≈ 0.9 × the
    arrow spacing; arrows shorter than ``min_len`` pt are left out. ``compress="tanh"``: an arrow of length ℓ pt is
    drawn cap·tanh(ℓ / cap) long (``cap`` default 0.9 × the spacing; ``scale`` then defaults to put the 90th
    percentile near the cap), so huge vectors (a score near a mode) don't swamp the rest. ``colors``: a list of
    colours, arrows split into that many classes by length (short → the first). Two engine calls per colour.
    Returns the scale, so other frames can reuse it."""
    X, Y, U, V = (np.asarray(a, float).ravel() for a in (X, Y, U, V))
    du = U * P.w / (P.xb - P.xa)
    dv = -V * P.h / (P.yb - P.ya)
    L = np.hypot(du, dv)
    ok = np.isfinite(L) & np.isfinite(X) & np.isfinite(Y)
    spacing = np.sqrt(P.w * P.h / max(int(ok.sum()), 1))
    if compress not in (None, "tanh"):
        raise ValueError(f"compress: None or 'tanh', not {compress!r}")
    cap = 0.9 * spacing if cap is None else float(cap)
    if scale is None:
        top = L[ok].max() if ok.any() else 0.0
        if compress:
            q = np.percentile(L[ok][L[ok] > 0], 90) if (ok & (L > 0)).any() else 0.0
            scale = 1.2 * cap / q if q > 0 else 1.0
        else:
            scale = 0.9 * spacing / top if top > 0 else 1.0
    x, y = P.X(X[ok]), P.Y(Y[ok])
    du, dv, L = du[ok], dv[ok], L[ok]
    ln = L * scale
    if compress:
        ln = cap * np.tanh(ln / cap)
    keep = ln >= min_len
    x, y, du, dv, L, ln = x[keep], y[keep], du[keep], dv[keep], L[keep], ln[keep]
    d = np.stack([du / L, dv / L], 1)
    nrm = np.stack([-d[:, 1], d[:, 0]], 1)
    hd = np.minimum(head, 0.45 * ln)[:, None]
    a = np.stack([x, y], 1)
    b = a + d * ln[:, None]
    shafts = np.stack([a, b - d * hd * 0.6], 1)
    heads = np.stack([b, b - d * hd + nrm * hd * 0.42, b - d * hd - nrm * hd * 0.42], 1)
    if colors is None or isinstance(colors, str):
        c = col if colors is None else colors
        groups = [(np.ones(len(ln), bool), c)]
    else:
        m = len(colors)
        if len(ln):
            edges = np.quantile(ln, np.linspace(0, 1, m + 1)[1:-1]) if m > 1 else []
            cls = np.searchsorted(edges, ln, side="right") if m > 1 else np.zeros(len(ln), int)
        else:
            cls = np.zeros(0, int)
        groups = [(cls == k, colors[k]) for k in range(m)]
    extra = {} if opacity is None else {"opacity": opacity}
    for sel, c in groups:
        _emit(shafts[sel], False, {"stroke": c, "width": w, "fill": None, **extra})
        _emit(heads[sel], True, {"fill": c, "stroke": None, **extra})
    return scale
