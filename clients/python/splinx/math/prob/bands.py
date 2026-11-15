"""Drawing densities, particles and trails on a plot in the pack's dark palette.

This module is the drawing layer for probability pictures. It renders a density as nested vector iso-bands or as one
smooth image, thousands of particles as a single compact path, and the fading tails of precomputed trajectories. The
measures, diffusion, flow-matching and bridge modules all draw through it; the colour ramp runs from the background
through deep blue and violet to sky and lilac.

    sp.density(P, g)                        # g a GMM, f(X, Y) or an array: vector iso-bands (default)
    sp.density(P, g, mode="raster")         # one smooth image instead (heavy live frames switch to raster alone)
    sp.particles(P, X, r=1.1)               # thousands of dots as one path of tiny round-capped strokes
    sp.particles(P, X, groups=k, colors=[sky, violet])
    sp.trails(P, paths, k, length=14)       # the last steps of precomputed paths (T, N, 2), fading in 3 parts

Bands are nested superlevel sets (:func:`splinx.plot.fields.iso_bands`): seam-free, vector, and the same in PDF,
HTML and video. A particle costs 4 numbers (a dot drawn as a circle costs 26), so 5000 fit in a frame."""
from __future__ import annotations

import time

import numpy as np

from ... import draw as _draw
from ..theme import T, density_colors, density_lut

__all__ = ["density", "density_levels", "density_raster", "particles", "trails"]

_BAND_MS: dict = {}  # the time the last bands of a size took (ms), for mode="auto"
HEAVY_MS = 12.0


def density_levels(vmax: float, levels: int = 8, gamma: float = 1.6) -> np.ndarray:
    r"""The ``levels`` increasing density levels below ``vmax`` at which bands are cut.

    Level $k$ is $v_{\max} \big( k / (L + 1) \big)^{\gamma}$ for $k = 1, \dots, L$, with $L$ = ``levels`` and
    $\gamma$ = ``gamma``; $\gamma > 1$ spends more levels on the tails."""
    k = np.arange(1, levels + 1)
    return float(vmax) * (k / (levels + 1.0)) ** gamma


def _field(P, f, n):
    """(F, xs, ys) for a GMM, a function f(X, Y) or an array over the window."""
    if hasattr(f, "grid") and hasattr(f, "pdf"):
        return f.grid(P, n)
    if callable(f):
        xs, ys = np.linspace(P.xa, P.xb, n), np.linspace(P.ya, P.yb, n)
        X, Y = np.meshgrid(xs, ys)
        with np.errstate(all="ignore"):
            return np.asarray(f(X, Y), float), xs, ys
    F = np.asarray(f, float)
    return F, np.linspace(P.xa, P.xb, F.shape[1]), np.linspace(P.ya, P.yb, F.shape[0])


def density(P, f, levels: int = 8, mode: str = "auto", n: int = 96, vmax=None, gamma: float = 1.6,
            lo: float = 0.14, opacity=None, colors=None) -> str:
    """Draw the density ``f`` on the plot ``P`` as filled iso-bands or as one smooth image.

    ``f`` is a :class:`GMM`, a function ``f(X, Y)`` or an array ``F[i, j]`` over the window. Returns the mode used.

    - ``mode``: ``"bands"`` draws ``levels`` filled iso-bands (vector, crisp in PDF and the web player);
      ``"raster"`` draws one smooth image; ``"auto"`` draws bands, except in the app's live preview when bands of
      this size took more than 12 ms, then raster.
    - ``vmax``: the density at full colour (default the maximum on the grid; pass one number to keep colours steady
      across frames).
    - ``lo``: where on the colour ramp the lowest band sits; ``colors``: your own band colours."""
    F, xs, ys = _field(P, f, n)
    top = float(np.nanmax(F)) if vmax is None else float(vmax)
    if not top > 0:
        return mode
    if mode == "auto":
        mode = "raster" if _draw.live() and _BAND_MS.get((F.shape, levels), 0.0) > HEAVY_MS else "bands"
    if mode == "raster":
        density_raster(P, F, top, gamma=gamma, lo=lo)
        return mode
    if mode != "bands":
        raise ValueError(f"density: mode 'auto', 'bands' or 'raster', not {mode!r}")
    from ...plot.fields import iso_bands
    levs = density_levels(top, levels, gamma)
    cols = colors or density_colors(lo + (1 - lo) * np.arange(levels) / max(levels - 1, 1))
    t0 = time.perf_counter()
    iso_bands(P, F, levs, cols, xs, ys, opacity=opacity)
    _BAND_MS[(F.shape, levels)] = (time.perf_counter() - t0) * 1e3
    return mode


def density_raster(P, F, vmax=None, gamma: float = 1.6, lo: float = 0.14, smooth: bool = True):
    """Draw the density array ``F[i, j]`` as one smooth image filling the window of ``P``.

    Row 0 is at the bottom, as in :meth:`~splinx.draw.Plot.heat`. Values map onto the density ramp with zero as the
    background, so the image blends into the page."""
    F = np.asarray(F, float)
    top = float(np.nanmax(F)) if vmax is None else float(vmax)
    v = np.clip(np.nan_to_num(F / top if top > 0 else F * 0), 0, 1) ** (1 / gamma)
    # zero stays the background; anything above starts at lo on the ramp, like the lowest band
    lut = density_lut(256)
    idx = np.where(v > 1e-3, lo + (1 - lo) * v, 0.0)
    rgb = lut[np.clip(np.round(idx * 255), 0, 255).astype(int)][::-1]
    _draw.image(np.ascontiguousarray(rgb), P.x0, P.y0, P.w, P.h, name="density", smooth=smooth)


def _pts(P, X):
    X = np.asarray(X, float).reshape(-1, 2)
    return X if P is None else np.c_[P.X(X[:, 0]), P.Y(X[:, 1])]


def _clip_box(P, Q, pad):
    if P is None:
        return np.isfinite(Q).all(1)
    return ((Q[:, 0] >= P.x0 - pad) & (Q[:, 0] <= P.x0 + P.w + pad) & (Q[:, 1] >= P.y0 - pad)
            & (Q[:, 1] <= P.y0 + P.h + pad) & np.isfinite(Q).all(1))


_CHUNK = 4000


def particles(P, X, r: float = 1.1, color=None, opacity=None, groups=None, colors=None, clip: bool = True):
    """Draw particles at the data points ``X`` (n, 2) of the plot ``P`` as tiny round-capped strokes.

    Each particle is a stroke of width $2r$ and all particles of one colour form one path (4 numbers each). With
    ``P=None`` the points are already in pt.

    - ``groups`` ((n,) integers) with ``colors`` (a list): one path per colour.
    - ``clip``: leave out particles outside the window."""
    Q = _pts(P, X)
    keep = _clip_box(P, Q, r) if clip else np.isfinite(Q).all(1)
    if groups is None:
        sets = [(keep, color or T().sky)]
    else:
        g = np.asarray(groups, int).ravel()
        cols = list(colors) if colors is not None else [T().sky, T().violet, T().lilac]
        sets = [(keep & (g == k), cols[k % len(cols)]) for k in range(int(g.max()) + 1 if len(g) else 0)]
    s = _draw.session()
    ap0 = {"fill": None, "width": 2 * r, "cap": "round", "join": "round"}
    if opacity is not None:
        ap0["opacity"] = opacity
    for sel, col in sets:
        q = Q[sel]
        if not len(q):
            continue
        for i in range(0, len(q), _CHUNK):
            part = q[i:i + _CHUNK]
            d = ("M%.2f,%.2fh0.01" * len(part)) % tuple(part.ravel().tolist())
            s.queue("path.create", d=d, closed=False, appearance={**ap0, "stroke": col})
        lo, hi = q.min(0) - r, q.max(0) + r
        _draw._check.add(_draw._check.Item("shape", (lo[0], lo[1], hi[0], hi[1]), _draw._origin()))


def trails(P, paths, k: float, length: float = 14, color=None, width: float = 0.8, parts: int = 3,
           opacity: float = 100, every: int = 1):
    """Draw the last ``length`` steps of precomputed paths as strokes that fade towards the tail.

    ``paths`` (T, N, 2) are in data coordinates of ``P``; the trail ends at step ``k``, which may be fractional so
    that the head moves smoothly. The trail is drawn as ``parts`` strokes of rising opacity, one path each;
    ``every`` draws only every n-th path."""
    A = np.asarray(paths, float)[:, ::max(1, int(every))]
    Tn = len(A)
    k = float(np.clip(k, 0, Tn - 1))
    k0 = max(0.0, k - length)
    if k - k0 < 1e-9:
        return

    def at(u):
        i = min(int(np.floor(u)), Tn - 1)
        j = min(i + 1, Tn - 1)
        return A[i] + (A[j] - A[i]) * (u - i)

    from ...plot.fields import _emit
    cuts = np.linspace(k0, k, parts + 1)
    col = color or T().sky
    for p in range(parts):
        a, b = cuts[p], cuts[p + 1]
        S = np.stack([at(a)] + [A[i] for i in range(int(np.ceil(a)), int(np.floor(b)) + 1) if a < i < b]
                     + [at(b)], 1)  # (N, m, 2)
        if P is not None:
            S = np.stack([P.X(S[..., 0]), P.Y(S[..., 1])], -1)
        _emit(S, False, {"stroke": col, "width": width, "fill": None, "cap": "round",
                         "opacity": opacity * (p + 1) / parts})
