"""Transitions that cross dimensions, such as a flat drawing tilting up into 3D or one picture dissolving into another.

These two effects connect scenes that differ in kind rather than in position: a plane diagram that becomes a
surface, or a photograph that becomes another image. Both are drawn for a progress value $t$ from 0 to 1, so they
are animated like any other value of the timeline.

    sx.lift(diagram, t, tilt=58, turn=-28, heights=lambda x, y: 0.3 * f(x, y))   # t = 0: exactly the flat drawing
    sx.dissolve(photo_a, photo_b, t, x, y, w, h, style="noise")                 # t = 0: a, t = 1: b

``lift`` re-projects every point of what ``diagram`` draws (a drawing function or a captured Drawing). At $t = 0$ the
page is a plane seen from straight above; as $t$ grows it tips back by ``tilt`` degrees, turns by ``turn`` and gains
a little perspective, while ``heights(x, y)`` (in pt, page coordinates) raises points out of it, so the graph of
$f(x, y)$ grows into its surface. Shapes are drawn far to near. ``dissolve`` blends two images (uint8 arrays) by a
mask that sweeps from 0 to 1, shaped as noise, a wipe, a radial opening or blocky pixels, with a soft edge.
"""
from __future__ import annotations

import numpy as np

__all__ = ["lift", "dissolve"]


def lift(drawing, t: float, tilt: float = 58.0, turn: float = -28.0, heights=None, center=None, zoom: float = 1.0,
         perspective: float = 0.25):
    """Draw ``drawing`` lifted into 3D by the progress ``t`` from 0 to 1, as described in the module docs.

    ``center`` is the point the plane turns about (default the drawing's centre), ``zoom`` the scale at $t = 1$
    and ``perspective`` its strength (0: none)."""
    from .morphs import Item, capture, emit
    d = capture(drawing)
    items = [it for it in d.items if it.subs]
    if not items:
        return d
    t = float(np.clip(t, 0.0, 1.0))
    pts = np.concatenate([it.points() for it in items])
    c = np.asarray(center if center is not None else (pts.min(0) + pts.max(0)) / 2, float)
    size = float(np.ptp(pts, 0).max()) or 1.0
    a, b = np.radians(tilt * t), np.radians(turn * t)
    ca, sa, cb, sb = np.cos(a), np.sin(a), np.cos(b), np.sin(b)
    s = 1.0 + (zoom - 1.0) * t
    focal = size / max(perspective * t, 1e-9) * 2.0 if perspective > 0 else np.inf

    def project(P):
        x, y = P[..., 0] - c[0], -(P[..., 1] - c[1])         # the plane: x right, y up
        z = np.zeros_like(x) if heights is None else t * np.asarray(heights(P[..., 0], P[..., 1]), float)
        x, y = cb * x - sb * y, sb * x + cb * y               # turn about the plane's normal
        y, z = ca * y + sa * z, ca * z - sa * y               # tip back: the far edge recedes, heights rise
        k = s / (1.0 - z / focal) if np.isfinite(focal) else s
        # nearer points (z towards the viewer after tipping) appear larger with perspective
        return np.stack([c[0] + x * k, c[1] - y * k], -1), z

    out, depth = [], []
    for it in items:
        subs, zs = [], []
        for seg, closed in it.subs:
            q, z = project(seg)
            subs.append((q, closed))
            zs.append(z.mean())
        out.append(Item(subs, it.look, it.key, it.meta, it.src))
        depth.append(np.mean(zs))
    if heights is not None or turn:
        out = [out[i] for i in np.argsort(depth, kind="stable")]   # far to near
    emit(out)
    return out


def _value_noise(h: int, w: int, cell: float, seed: int) -> np.ndarray:
    r"""Smooth noise with values in $[0, 1]$ on an $h \times w$ grid, with features about ``cell`` pixels big."""
    rng = np.random.default_rng(seed)
    gh, gw = int(np.ceil(h / cell)) + 2, int(np.ceil(w / cell)) + 2
    g = rng.random((gh, gw))
    y, x = np.mgrid[0:h, 0:w] / cell
    yi, xi = y.astype(int), x.astype(int)
    ty, tx = y - yi, x - xi
    ty, tx = ty * ty * (3 - 2 * ty), tx * tx * (3 - 2 * tx)
    top = g[yi, xi] * (1 - tx) + g[yi, xi + 1] * tx
    bot = g[yi + 1, xi] * (1 - tx) + g[yi + 1, xi + 1] * tx
    n = top * (1 - ty) + bot * ty
    return (n - n.min()) / (np.ptp(n) or 1.0)


_MASKS: dict = {}


def dissolve(a, b, t: float, x: float, y: float, w: float, h: float, style: str = "noise", softness: float = 0.08,
             angle: float = 0.0, cell: float | None = None, seed: int = 0):
    """Draw image ``a`` turning into image ``b`` at progress ``t`` from 0 to 1, in the box ``x``, ``y``, ``w``, ``h``.

    Both images are uint8 arrays, RGB or RGBA; ``a`` is resized to ``b``'s size when they differ. ``style`` is
    "noise" (blotches), "wipe" (a straight edge at ``angle`` degrees), "radial" (opening from the middle) or
    "pixels" (blocks); ``softness``: the edge's width as a share of the sweep; ``cell``: the size of noise blotches or blocks in pixels."""
    from .. import draw as _draw
    B = np.asarray(b)
    A = np.asarray(a)
    if A.shape[:2] != B.shape[:2]:
        from PIL import Image
        A = np.asarray(Image.fromarray(A).resize((B.shape[1], B.shape[0])))
    rgba = lambda m: m if m.shape[-1] == 4 else np.concatenate([m, np.full(m.shape[:2] + (1,), 255, m.dtype)], -1)  # noqa: E731
    A, B = rgba(A).astype(float), rgba(B).astype(float)
    H, W = B.shape[:2]
    key = (style, H, W, round(angle, 3), cell, seed)
    m = _MASKS.get(key)
    if m is None:
        if style == "noise":
            m = _value_noise(H, W, cell or max(H, W) / 8, seed)
        elif style == "pixels":
            k = int(cell or max(4, max(H, W) // 24))
            blocks = np.random.default_rng(seed).random((H // k + 1, W // k + 1))
            m = np.kron(blocks, np.ones((k, k)))[:H, :W]
        elif style == "wipe":
            yy, xx = np.mgrid[0:H, 0:W]
            r = np.radians(angle)
            m = xx * np.cos(r) + yy * np.sin(r)
            m = (m - m.min()) / (np.ptp(m) or 1.0)
        elif style == "radial":
            yy, xx = np.mgrid[0:H, 0:W]
            m = np.hypot((xx - W / 2) / W, (yy - H / 2) / H)
            m = m / (m.max() or 1.0)
        else:
            raise ValueError(f'dissolve: style must be "noise", "wipe", "radial" or "pixels", not {style!r}')
        if len(_MASKS) > 32:
            _MASKS.clear()
        _MASKS[key] = m
    soft = max(float(softness), 1e-4)
    edge = float(np.clip(t, 0, 1)) * (1 + soft) - soft          # the threshold sweeps past both ends
    k = np.clip((edge - m) / soft + 1, 0, 1)[..., None]          # 1: shows b
    out = np.clip(A * (1 - k) + B * k, 0, 255).astype(np.uint8)
    return _draw.image(out, x, y, w, h)
