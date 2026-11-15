"""Shaded 3D arrows with a round shaft and a cone tip, drawn in true depth inside a 3D scene.

This module draws the arrows of :class:`~splinx.three.Scene3D`, singly or as a whole vector field. You reach it
through ``S.arrow``, ``S.arrows`` and ``S.field`` rather than calling it directly. The arrows take part in the
scene's hidden-surface handling, so they pass behind surfaces and in front of them as they should.

Sizes are in pt on the page (a shaft ``width`` pt thick, a tip ``tip`` pt long), whatever the box's units and
aspect, so arrows of a field look alike. Two ways to draw them:

* ``render="image"`` (default): shafts, caps and cones are triangles in the scene's z-buffer, all arrows at once
  (one vectorized pass): they hide and are hidden by surfaces, solids and each other exactly, per pixel. Call it
  before :meth:`~splinx.three.Scene3D.place`.
* ``render="vector"``: each arrow is its projected silhouette (shaft, cone, the cone's base when it faces the
  viewer), filled in a shade of its colour and drawn far to near; arrows whose middle is behind a surface drawn so
  far are left out. Call it after ``place()``. Crisp at any zoom, 2–3 shapes per arrow.

    S = sx.Scene3D(300, 220, -55, 25, box=((-2, 2),) * 3, aspect=(1, 1, 1))
    S.arrow((0, 0, 0), (1.5, 0.5, 1), color="#1EAAF3")
    S.field(lambda X, Y, Z: (-Y, X, 0.3 * np.ones_like(Z)), n=5)       # a vector field of arrows
    S.place()
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d

__all__: list = []  # Scene3D.arrow / arrows / field

BLUE = "#1EAAF3"


def _rgb(colors, k):
    """(k, 3) floats from one hex colour, a list of them, or RGB rows."""
    if isinstance(colors, str):
        colors = [colors]
    out = []
    for c in colors:
        if isinstance(c, str):
            c = c.lstrip("#")
            out.append([int(c[i:i + 2], 16) for i in (0, 2, 4)])
        else:
            out.append(list(c)[:3])
    a = np.asarray(out, float).reshape(-1, 3)
    return np.broadcast_to(a, (k, 3)) if len(a) == 1 else a


def _hex(rgb) -> str:
    r, g, b = (int(round(v)) for v in np.clip(rgb, 0, 255))
    return f"#{r:02X}{g:02X}{b:02X}"


def _light(S):
    """The key light, fixed to the camera (upper left, in front), and the half vector for highlights."""
    L = -0.45 * S.R + 0.6 * S.U + 0.65 * S.D
    L /= np.linalg.norm(L)
    H = (L + S.D) / np.linalg.norm(L + S.D)
    return L, H


def _lit(S, N, rgb, shade=0.6):
    L, H = _light(S)
    lam = np.clip(N @ L, 0, 1)
    spec = np.clip(N @ H, 0, 1) ** 24
    return np.clip(rgb * ((1 - shade) + shade * lam)[..., None] + 255 * 0.22 * spec[..., None], 0, 255)


def _geometry(S, starts, ends, width, tip, tip_width):
    """Per arrow, in the scene's normalized (drawn) space: start a, unit direction d, length, shaft radius r, tip
    length h, tip radius rt and a frame e1, e2 across d. Zero-length arrows are dropped (``keep``)."""
    a = S.norm(starts[:, 0], starts[:, 1], starts[:, 2])
    b = S.norm(ends[:, 0], ends[:, 1], ends[:, 2])
    v = b - a
    L = np.linalg.norm(v, axis=1)
    keep = np.isfinite(L) & (L > 1e-9)
    a, v, L = a[keep], v[keep], L[keep]
    d = v / L[:, None]
    r = np.full(len(a), width / 2 / S.s)
    h = np.full(len(a), tip / S.s)
    rt = np.full(len(a), tip_width / 2 / S.s)
    # a short arrow keeps its proportions: the tip takes at most 45 % of it, shaft and tip shrink alike
    k = np.minimum(1.0, 0.45 * L / np.maximum(h, 1e-12))
    h, rt, r = h * k, rt * k, r * np.minimum(1.0, k * 1.5)
    ref = np.where(np.abs(d[:, 2:3]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]])
    e1 = np.cross(d, ref)
    e1 /= np.linalg.norm(e1, axis=1, keepdims=True)
    e2 = np.cross(d, e1)
    return a, d, L, r, h, rt, e1, e2, keep


def _proj(S, P):
    """Panel pt and depth of normalized points (..., 3)."""
    return S.c[0] + S.s * (P @ S.R), S.c[1] - S.s * (P @ S.U), P @ S.D


def _template(n, m):
    f = (np.arange(n - 1)[:, None] * m + np.arange(m - 1)[None, :]).ravel()
    a, b, c, e = f, f + m, f + m + 1, f + 1
    return np.stack([np.stack([a, b, c], -1), np.stack([a, c, e], -1)], 1).reshape(-1, 3)


# rings along the shaft: long thin triangles have big bounding boxes, and the rasterizer tests every pixel of them
SHAFT_ROWS = 4
# leave out triangles facing away (a closed solid never shows them): about half the rasterizing
CULL = True


def _image(S, geo, rgb, m):
    a, d, L, r, h, rt, e1, e2, _ = geo
    K = len(a)
    ang = np.linspace(0, 2 * np.pi, m)
    rad = np.cos(ang)[None, :, None] * e1[:, None, :] + np.sin(ang)[None, :, None] * e2[:, None, :]  # (K, m, 3)
    base = a + d * (L - h)[:, None]  # where the cone sits on the shaft
    tipp = a + d * L[:, None]
    one = np.ones((K, m, 1))
    sl = (rt / np.maximum(h, 1e-12))[:, None, None]  # the cone's slope: its normal leans forward by rt / h
    ts = np.linspace(0, 1, SHAFT_ROWS)
    along = (L - h)[:, None, None, None] * ts[None, :, None, None] * d[:, None, None, :]
    grids = [
        # the shaft: rings from the start to the cone
        (a[:, None, None] + along + r[:, None, None, None] * rad[:, None], np.broadcast_to(rad[:, None], (K, SHAFT_ROWS, m, 3))),
        # the shaft's back cap
        (np.stack([a[:, None] * one, a[:, None] + r[:, None, None] * rad], 1), np.broadcast_to(-d[:, None, None], (K, 2, m, 3))),
        # the cone's base (a disc facing back)
        (np.stack([base[:, None] * one, base[:, None] + rt[:, None, None] * rad], 1),
         np.broadcast_to(-d[:, None, None], (K, 2, m, 3))),
        # the cone
        (np.stack([base[:, None] + rt[:, None, None] * rad, tipp[:, None] * one], 1),
         np.broadcast_to(((rad + sl * d[:, None]) / np.sqrt(1 + sl**2))[:, None], (K, 2, m, 3))),
    ]
    X = np.concatenate([g[0] for g in grids], 1)  # (K, rows, m, 3)
    N = np.concatenate([g[1] for g in grids], 1)
    R = X.shape[1]
    parts, off = [], 0
    for g in grids:
        n = g[0].shape[1]
        parts.append(_template(n, m) + off * m)
        off += n
    tris = np.concatenate(parts)
    tris = (tris[None] + (np.arange(K) * R * m)[:, None, None]).reshape(-1, 3)
    Nf = N.reshape(-1, 3)
    if CULL:
        facing = Nf[tris].sum(1) @ S.D
        tris = tris[facing > -0.05]
    col = _lit(S, Nf, np.broadcast_to(rgb[:, None, None, :], X.shape).reshape(-1, 3))
    sx, sy, z = _proj(S, X.reshape(-1, 3))
    res = S.res
    S._opaque(sx[tris] * res, sy[tris] * res, z[tris], col[tris])


def _hull(P):
    """Convex hull of 2D points (monotone chain), anticlockwise."""
    P = np.unique(np.round(P, 4), axis=0)
    if len(P) < 3:
        return P
    P = P[np.lexsort((P[:, 1], P[:, 0]))]

    def half(pts):
        h = []
        for p in pts:
            while len(h) >= 2 and (h[-1][0] - h[-2][0]) * (p[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (p[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(tuple(p))
        return h

    lo, hi = half(P), half(P[::-1])
    return np.array(lo[:-1] + hi[:-1])


def _vector(S, geo, rgb, m, hidden, eps, stroke, shaft=True, shade=0.6):
    """Silhouettes far to near; ``shaft=False``: the cones alone (axis tips), placed and hidden by their base."""
    a, d, L, r, h, rt, e1, e2, _ = geo
    ang = np.linspace(0, 2 * np.pi, m, endpoint=False)
    mid = a + d * (L / 2 if shaft else L - h)[:, None]
    _, _, depth = _proj(S, mid)
    order = np.argsort(depth, kind="stable")  # far first
    if hidden:
        (x0, x1), (y0, y1), (z0, z1) = S.box
        size = np.array([x1 - x0, y1 - y0, z1 - z0])
        lo = np.array([x0, y0, z0])
        md = (mid / S.aspect + 0.5) * size + lo
        vis = S.visible(md[:, 0], md[:, 1], md[:, 2], eps)
        order = order[vis[order]]
    out = []
    for i in order:
        rad = np.cos(ang)[:, None] * e1[i] + np.sin(ang)[:, None] * e2[i]
        base = a[i] + d[i] * (L[i] - h[i])
        toward = d[i] @ S.D  # > 0: the tip comes towards the viewer
        # side normals: the shaft's facing the viewer, the cone's leaning forward
        side = S.D - toward * d[i]
        n = np.linalg.norm(side)
        side = side / n if n > 1e-9 else e1[i]
        sl = rt[i] / max(h[i], 1e-12)
        cone_n = (side + sl * d[i]) / np.sqrt(1 + sl * sl)
        c_shaft = _hex(_lit(S, side[None], rgb[i][None], shade)[0])
        c_cone = _hex(_lit(S, cone_n[None], rgb[i][None], shade)[0])
        c_base = _hex(_lit(S, -d[i][None], rgb[i][None], min(1.0, shade * 1.25))[0])
        P0 = np.c_[_proj(S, a[i] + r[i] * rad)[:2]]
        P1 = np.c_[_proj(S, base + r[i] * rad)[:2]]
        body = _hull(np.r_[P0, P1]) if shaft and r[i] * S.s > 0.05 else None
        ring = np.c_[_proj(S, base + rt[i] * rad)[:2]]
        apex = np.c_[_proj(S, (a[i] + d[i] * L[i])[None])[:2]]
        cone = _hull(np.r_[ring, apex])
        pieces = []
        if body is not None and len(body) >= 3 and L[i] - h[i] > 1e-9:
            pieces.append((body, c_shaft))
        if toward < 0:  # pointing away: the cone is behind the shaft, and its base shows
            pieces = [(cone, c_cone), (ring, c_base)] + pieces
        else:
            pieces.append((cone, c_cone))
        for P, c in pieces:
            if len(P) >= 3:
                ox, oy = S.ox, S.oy
                out.append(_d.poly(P + [ox, oy], closed=True, fill=c, stroke=stroke or c, width=0.25))
    return out


def arrows(S, starts, ends=None, vectors=None, color=BLUE, width=1.6, tip=7.0, tip_width=5.0, render="image", n=16,
           hidden=True, eps=0.012, stroke=None):
    """Draw many 3D arrows in a scene at once, from start points to end points or along vectors.

    The arrows run from ``starts`` (n, 3) to ``ends`` (or along ``vectors``), in data units. ``color``: one hex colour
    or one per arrow. ``width``: shaft thickness, ``tip`` / ``tip_width``: the cone's length and base diameter,
    all in pt (an arrow too short for its tip keeps its proportions). ``render="image"`` (before ``place()``) or
    ``"vector"`` (after it; see the module docs). ``n``: segments around the shaft and cone."""
    if render not in ("image", "vector"):
        raise ValueError(f'render must be "image" or "vector", not {render!r}')
    P = np.atleast_2d(np.asarray(starts, float))
    if ends is None:
        if vectors is None:
            raise ValueError("arrows: give ends or vectors")
        Q = P + np.atleast_2d(np.asarray(vectors, float))
    else:
        Q = np.atleast_2d(np.asarray(ends, float))
    P, Q = np.broadcast_arrays(P, Q)
    rgb = _rgb(color, len(P))
    geo = _geometry(S, P, Q, float(width), float(tip), float(tip_width))
    rgb = np.asarray(rgb)[geo[-1]]
    if not len(geo[0]):
        return []
    m = max(6, int(n))
    if render == "image":
        _image(S, geo, rgb, m + 1)
        return []
    return _vector(S, geo, rgb, m, hidden, eps, stroke)


def field(S, f, n=5, scale=None, stops=None, color=None, **kw):
    r"""Draw a 3D vector field as arrows on a regular grid that fills the scene's box.

    The field is a function ``f(X, Y, Z)`` returning ``(U, V, W)`` (numpy arrays in and out), sampled on an
    $n \times n \times n$ grid (``n`` may be a triple). ``scale``: data length per unit of the field (default: the longest arrow spans 0.9 of a
    grid step). Colours by length along ``stops`` (default ``sx.SEQ``) unless ``color`` is given. Other keywords as
    :func:`arrows`. Returns the scale used."""
    ns = np.broadcast_to(np.asarray(n, int), (3,))
    axes = []
    for (lo, hi), k in zip(S.box, ns):
        step = (hi - lo) / k
        axes.append(lo + step * (np.arange(k) + 0.5))
    X, Y, Z = np.meshgrid(*axes, indexing="ij")
    X, Y, Z = X.ravel(), Y.ravel(), Z.ravel()
    U, V, W = (np.broadcast_to(np.asarray(c, float), X.shape) for c in f(X, Y, Z))
    vec = np.c_[U, V, W]
    mag = np.linalg.norm(vec, axis=1)
    if scale is None:
        step = min((hi - lo) / k for (lo, hi), k in zip(S.box, ns))
        top = mag.max() if len(mag) and np.isfinite(mag).any() else 0.0
        scale = 0.9 * step / top if top > 0 else 1.0
    if color is None:
        top = mag.max() if len(mag) else 1.0
        rgb = _d.cmap(mag, 0.0, top if top > 0 else 1.0, stops or _d.SEQ)
        color = [tuple(c) for c in np.asarray(rgb, float).reshape(-1, 3)]
    starts = np.c_[X, Y, Z] - vec * scale / 2  # centred on their grid points
    arrows(S, starts, vectors=vec * scale, color=color, **kw)
    return scale
