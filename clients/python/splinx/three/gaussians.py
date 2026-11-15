r"""Anisotropic 2D Gaussian splats, drawn as stacks of vector contours or as a soft raster.

Splats are soft elliptical blobs, the building blocks of point-based renderings and of uncertainty pictures such as
covariance ellipses. This module draws them on the page in two styles, computes the contour table behind the vector
style, and writes a single splat as SVG for web pages. :class:`~splinx.three.Scene3D` projects 3D splats and hands
them to the functions here.

A splat is a mean $m$ (pt, document coordinates), a $2 \times 2$ covariance $\Sigma$ (in $\mathrm{pt}^2$), a colour
and a peak opacity $a$. Its alpha at a point $p$ is

$$ \alpha(p) = a \exp\bigl(-\tfrac{1}{2}\, d^{\top} \Sigma^{-1} d\bigr), \qquad d = p - m, $$

cut at ``extent`` standard deviations, that is at the Mahalanobis radius $r = \sqrt{d^{\top} \Sigma^{-1} d}$.

Two renderings:

* ``style="contours"`` (vector: PDF, SVG, screen). Each splat is a stack of ``levels`` filled iso-density
  ellipses with radii $r_1 = \mathrm{extent} > r_2 > \dots > r_L \approx 0.35$, drawn outside-in in the splat's
  colour. Inside the ring between $r_k$ and $r_{k+1}$ exactly the layers $1, \dots, k$ cover a point, so its
  composited alpha is $A_k = 1 - \prod_{j \le k} (1 - o_j)$. Asking for $A_k = a \exp(-\bar r_k^2 / 2)$ at the
  ring's mid radius $\bar r_k$ gives the layer opacities $o_k = 1 - (1 - A_k) / (1 - A_{k-1})$, with $A_0 = 0$;
  the innermost disc uses $\bar r_L = r_L / 2$. :func:`levels` returns that table so other writers can reproduce
  the look.
* ``style="soft"`` (raster). All splats composited back to front (the over operator) into one RGBA image over
  their bounding box, ``res`` px per pt, placed with :func:`splinx.draw.image`.

The engine's radial gradients are circular (no aspect or rotation survives rendering or SVG export), so the
vector style uses stacked ellipses instead. For web pages and hand-written SVG, :func:`svg_splat` writes an exact
elliptical ``<radialGradient>`` (browsers apply its ``gradientTransform``).
"""
from __future__ import annotations

import numpy as np

from .. import check as _check
from .. import draw as _d
from ..client import _origin

__all__ = ["splats", "levels", "rasterize", "svg_splat", "covariances", "ellipse_path"]

_K = 0.5522847498  # cubic Bézier handle length of a quarter circle


# ---------------------------------------------------------------- inputs
def covariances(covs, n: int) -> np.ndarray:
    r"""Turn any of the accepted covariance forms into an ``(n, 2, 2)`` array of covariance matrices.

    Accepted are a scalar sigma, ``(n,)`` sigmas, ``(n, 3)`` rows ``(sx, sy, rho)`` or ``(n, 2, 2)`` matrices. One
    $2 \times 2$ matrix or one ``(sx, sy, rho)`` row is used for every splat; a vector of length $n$ is read as
    sigmas."""
    c = np.asarray(covs, float)
    if c.ndim == 0 or (c.ndim == 1 and len(c) == n):
        s = np.broadcast_to(c, (n,))
        return s[:, None, None] ** 2 * np.eye(2)
    if c.shape == (2, 2):
        return np.broadcast_to(c, (n, 2, 2)).copy()
    if c.ndim == 1 and len(c) == 3:  # one (sx, sy, rho) for every splat
        c = np.broadcast_to(c, (n, 3))
    if c.ndim == 2 and c.shape[1] == 3:
        sx, sy, rho = c[:, 0], c[:, 1], c[:, 2]
        out = np.empty((len(c), 2, 2))
        out[:, 0, 0], out[:, 1, 1] = sx**2, sy**2
        out[:, 0, 1] = out[:, 1, 0] = rho * sx * sy
        return out
    if c.ndim == 3 and c.shape[1:] == (2, 2):
        return 0.5 * (c + np.swapaxes(c, 1, 2))
    raise ValueError(f"covs: expected a sigma, (n,), (n, 3) or (n, 2, 2), got shape {c.shape}")


def _rgb(colors, n: int) -> np.ndarray:
    """(n, 3) floats in 0..255 from one hex string, n hex strings, or (n, 3) RGB (0..1 or 0..255)."""
    if isinstance(colors, str):
        colors = [colors]
    if len(colors) and isinstance(colors[0], str):
        c = np.array([[int(h.lstrip("#")[i:i + 2], 16) for i in (0, 2, 4)] for h in colors], float)
    else:
        c = np.atleast_2d(np.asarray(colors, float))
        if c.size and c.max() <= 1.0:
            c = c * 255.0
    return np.broadcast_to(c, (n, 3)).copy()


def _hex(c) -> str:
    r, g, b = (int(round(float(v))) for v in np.clip(c, 0, 255))
    return f"#{r:02X}{g:02X}{b:02X}"


def _axes(cov):
    r"""Ellipse frames of covariances: (n, 2, 2) matrices $M = V \operatorname{diag}(\sqrt{\lambda})$, so $M$ maps the unit circle to the $1\sigma$
    contour (columns: the principal axes, major first)."""
    lam, V = np.linalg.eigh(cov)
    lam, V = lam[:, ::-1], V[:, :, ::-1]
    return V * np.sqrt(np.clip(lam, 0, None))[:, None, :]


def ellipse_path(cx, cy, M, r=1.0) -> str:
    r"""Return the SVG path data of an ellipse given by its centre and a linear map of the unit circle.

    The ellipse is $\{\, c + r M u : \lVert u \rVert = 1 \,\}$ with $c = (c_x, c_y)$, drawn as four cubic Bézier
    curves (exact under the affine map)."""
    u = np.array([[1, 0], [1, _K], [_K, 1], [0, 1], [-_K, 1], [-1, _K], [-1, 0], [-1, -_K], [-_K, -1], [0, -1],
                  [_K, -1], [1, -_K], [1, 0]], float)
    P = (u * r) @ np.asarray(M, float).T + [cx, cy]
    s = [f"M{P[0, 0]:.2f},{P[0, 1]:.2f}"]
    for i in range(1, 13, 3):
        s.append("C" + " ".join(f"{x:.2f},{y:.2f}" for x, y in P[i:i + 3]))
    return " ".join(s) + " Z"


# ---------------------------------------------------------------- the contour table
def levels(opacity: float = 0.8, levels: int = 7, extent: float = 3.0, inner: float = 0.35) -> list[tuple]:
    r"""Return the contour style's table of ring radii and layer opacities, from the outside in.

    The table is ``[(radius, layer_opacity), …]``, radii in units of $\sigma$ and opacities between 0 and 1.

    Radii sit at evenly spaced densities between $e^{-\mathrm{extent}^2/2}$ and $e^{-\mathrm{inner}^2/2}$
    (iso-density contours), so the rings are narrow where the density changes fast. Filling ellipse $k$ with
    opacity $o_k$, in order, over each other in one colour, gives the alpha $\mathrm{opacity} \cdot e^{-\bar r^2/2}$
    in every ring, where $\bar r$ is its mid radius:

    $$ o_k = 1 - \frac{1 - A_k}{1 - A_{k-1}}, \qquad A_k = \mathrm{opacity} \cdot e^{-\bar r_k^2/2}, \qquad A_0 = 0. $$
    """
    return _table(opacity, levels, extent, inner)


def _table(opacity, count, extent, inner):
    n = max(int(count), 1)
    if n == 1:
        r = np.array([float(extent)])
    else:
        dens = np.linspace(np.exp(-extent**2 / 2), np.exp(-inner**2 / 2), n)
        r = np.sqrt(-2 * np.log(dens))
    mid = np.r_[(r[:-1] + r[1:]) / 2, r[-1] / 2]
    A = np.clip(opacity, 0.0, 0.999999) * np.exp(-mid**2 / 2)
    prev = np.r_[0.0, A[:-1]]
    o = 1 - (1 - A) / (1 - prev)
    return [(float(a), float(b)) for a, b in zip(r, o)]


def composite(table) -> list[float]:
    """Return the alpha inside each ring of a :func:`levels` table (outside-in), composited with the over operator."""
    out, A = [], 0.0
    for _, o in table:
        A = o + A * (1 - o)
        out.append(A)
    return out


# ---------------------------------------------------------------- 2D splats
def _prepare(means, covs, colors, opacity):
    m = np.atleast_2d(np.asarray(means, float))
    n = len(m)
    cov = covariances(covs, n)
    col = _rgb(colors, n)
    op = np.broadcast_to(np.asarray(opacity, float), (n,)).copy()
    return m, cov, col, op


def _order(order, cov, n):
    if order is None or (isinstance(order, str) and order == "size"):
        return np.argsort(-np.linalg.det(cov), kind="stable")  # largest first: small splats stay on top
    return np.asarray(order, int)


def splats(means, covs, colors, opacity=0.8, style="contours", levels=7, extent=3.0, outline=None, order=None,
           res=3.0, outline_width=0.5, inner=0.35, name="splats"):
    r"""Draw 2D Gaussian splats in pt (document coordinates), as vector contours or as one soft raster.

    ``means`` (n, 2); ``covs`` a sigma, (n,) sigmas, (n, 3) rows ``(sx, sy, rho)`` or (n, 2, 2); ``colors`` one or
    n hex strings, or (n, 3) RGB; ``opacity`` the peak alpha, 0 to 1, scalar or (n,).

    ``style="contours"``: vector; each splat is ``levels`` filled ellipses at radii from ``extent`` standard
    deviations in to ``inner``, with layer opacities $o_k = 1 - (1 - A_k)/(1 - A_{k-1})$ and
    $A_k = \mathrm{opacity} \cdot e^{-\bar r_k^2/2}$ (see :func:`levels`), so each ring shows the Gaussian's alpha
    at its mid radius. ``outline``: True strokes the $1\sigma$ contour, a number strokes that contour (in units of
    $\sigma$), in the splat colour, ``outline_width`` pt wide.

    ``style="soft"``: one RGBA raster of all splats, ``res`` px per pt, with alpha
    $\mathrm{opacity} \cdot \exp(-\tfrac{1}{2} d^{\top} \Sigma^{-1} d)$ cut at ``extent`` standard deviations,
    composited back to front and placed as an image. Returns the image box (x, y, w, h) or None.

    ``order``: drawing order as indices, back first (default: largest first).
    """
    m, cov, col, op = _prepare(means, covs, colors, opacity)
    n = len(m)
    if n == 0:
        return None
    idx = _order(order, cov, n)
    if style == "soft":
        return _soft(m, cov, col, op, idx, extent, res, name)
    if style != "contours":
        raise ValueError(f'style must be "contours" or "soft", not {style!r}')
    M = _axes(cov)
    s = _d.session()
    where = _origin()
    ring = 1.0 if outline is True else (float(outline) if outline else None)
    for i in idx:
        x, y = float(m[i, 0]), float(m[i, 1])
        hexc = _hex(col[i])
        half = extent * np.sqrt(np.diag(cov[i]))
        _check.add(_check.Item("shape", (x - half[0], y - half[1], x + half[0], y + half[1]), where))
        for r, o in _table(op[i], levels, extent, inner):
            if o <= 1e-6:
                continue
            s.queue("path.create", d=ellipse_path(x, y, M[i], r), closed=True,
                    appearance={"fill": hexc, "stroke": None, "opacity": round(100 * o, 4)})
        if ring:
            s.queue("path.create", d=ellipse_path(x, y, M[i], ring), closed=True,
                    appearance={"fill": None, "stroke": hexc, "width": outline_width, "cap": "round",
                                "join": "round", "dash": None})
    return None


# ---------------------------------------------------------------- the soft raster
def rasterize(means, covs, colors, opacity=0.8, extent=3.0, res=3.0, order=None, box=None, depth=None, zbuf=None,
              eps=0.012):
    r"""Composite splats back to front into a straight-alpha RGBA float image, colour 0 to 255 and alpha 0 to 1.

    ``box = (x0, y0, x1, y1)`` (pt) is the image's extent, default the splats' bounding box (pixel-aligned);
    pixel $(i, j)$ covers $[x_0 + j/\mathrm{res},\, x_0 + (j+1)/\mathrm{res}] \times [y_0 + i/\mathrm{res},\,
    y_0 + (i+1)/\mathrm{res}]$. With ``zbuf`` (an array on the same pixel grid, larger = nearer) and per-splat
    ``depth``, a splat's pixels behind the buffer's depth less ``eps`` are skipped. Returns
    ``(rgba, (x0, y0, x1, y1))``.
    """
    m, cov, col, op = _prepare(means, covs, colors, opacity)
    n = len(m)
    idx = _order(order, cov, n)
    half = extent * np.sqrt(np.clip(np.stack([cov[:, 0, 0], cov[:, 1, 1]], -1), 0, None))
    if box is None:
        lo, hi = (m - half).min(0), (m + half).max(0)
        x0, y0 = np.floor(lo * res) / res
        x1, y1 = np.ceil(hi * res) / res
    else:
        x0, y0, x1, y1 = map(float, box)
    H, W = max(int(round((y1 - y0) * res)), 1), max(int(round((x1 - x0) * res)), 1)
    if H * W > 40_000_000:
        raise ValueError(f"splat image of {W}×{H} px is too large; lower res")
    C = np.zeros((H, W, 3))  # premultiplied colour
    A = np.zeros((H, W))
    inv = np.linalg.inv(cov + 1e-12 * np.eye(2))
    for i in idx:
        jx0 = max(int(np.floor((m[i, 0] - half[i, 0] - x0) * res)), 0)
        jx1 = min(int(np.ceil((m[i, 0] + half[i, 0] - x0) * res)), W)
        iy0 = max(int(np.floor((m[i, 1] - half[i, 1] - y0) * res)), 0)
        iy1 = min(int(np.ceil((m[i, 1] + half[i, 1] - y0) * res)), H)
        if jx0 >= jx1 or iy0 >= iy1:
            continue
        dx = x0 + (np.arange(jx0, jx1) + 0.5) / res - m[i, 0]
        dy = y0 + (np.arange(iy0, iy1) + 0.5) / res - m[i, 1]
        q = inv[i, 0, 0] * dx[None, :] ** 2 + 2 * inv[i, 0, 1] * dy[:, None] * dx[None, :] + inv[i, 1, 1] * dy[:, None] ** 2
        a = np.where(q <= extent**2, op[i] * np.exp(-0.5 * q), 0.0)
        if zbuf is not None and depth is not None:
            a = np.where(zbuf[iy0:iy1, jx0:jx1] > depth[i] + eps, 0.0, a)
        sl = (slice(iy0, iy1), slice(jx0, jx1))
        C[sl] = col[i] * a[..., None] + C[sl] * (1 - a[..., None])
        A[sl] = a + A[sl] * (1 - a)
    rgb = C / np.maximum(A, 1e-9)[..., None]
    return np.concatenate([rgb, A[..., None]], -1), (x0, y0, x1, y1)


def _to_uint8(rgba):
    out = np.empty(rgba.shape, np.uint8)
    out[..., :3] = np.clip(np.round(rgba[..., :3]), 0, 255)
    out[..., 3] = np.clip(np.round(rgba[..., 3] * 255), 0, 255)
    return out


def _place(rgba, box, name):
    """Crop to the painted pixels and place the image; returns its box (x, y, w, h) or None."""
    alive = rgba[..., 3] > 0.5 / 255
    if not alive.any():
        return None
    rows, cols = np.where(alive.any(1))[0], np.where(alive.any(0))[0]
    i0, i1, j0, j1 = rows[0], rows[-1] + 1, cols[0], cols[-1] + 1
    x0, y0, x1, y1 = box
    sx, sy = (x1 - x0) / rgba.shape[1], (y1 - y0) / rgba.shape[0]
    x, y, w, h = x0 + j0 * sx, y0 + i0 * sy, (j1 - j0) * sx, (i1 - i0) * sy
    _d.image(_to_uint8(rgba[i0:i1, j0:j1]), x, y, w, h, name)
    return (x, y, w, h)


def _soft(m, cov, col, op, idx, extent, res, name):
    rgba, box = rasterize(m, cov, col, op, extent, res, idx)
    return _place(rgba, box, name)


# ---------------------------------------------------------------- SVG for web pages
def svg_splat(cx, cy, cov, color, opacity=0.8, id="splat", extent=3.0, stops=9) -> str:
    r"""Write one splat as raw SVG, an exact elliptical radial gradient with a rectangle filled by it.

    The ``<radialGradient>``'s ``gradientTransform`` maps the unit circle to the $1\sigma$ ellipse of ``cov`` (a
    sigma, ``(sx, sy, rho)`` or a $2 \times 2$ matrix), with ``stops`` stops sampled from
    $\mathrm{opacity} \cdot e^{-r^2/2}$ out to ``extent`` standard deviations (the last at 0), and a ``<rect>``
    over the splat is filled with it. Browsers render elliptical gradients exactly; paste it into a page or a hand-written SVG / SMIL layer."""
    c = np.asarray(cov, float)
    c = covariances(c[None] if c.shape == (2, 2) else c, 1)
    M = _axes(c)[0]
    half = extent * np.sqrt(np.diag(c[0]))
    col = _hex(_rgb(color, 1)[0])
    rows = []
    for k, t in enumerate(np.linspace(0, 1, max(int(stops), 2))):
        a = 0.0 if k == max(int(stops), 2) - 1 else opacity * np.exp(-(t * extent) ** 2 / 2)
        rows.append(f'<stop offset="{t:.4f}" stop-color="{col}" stop-opacity="{a:.4f}"/>')
    tr = f"matrix({M[0, 0]:.4f} {M[1, 0]:.4f} {M[0, 1]:.4f} {M[1, 1]:.4f} {cx:.3f} {cy:.3f})"
    return (f'<defs><radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{extent:g}" '
            f'gradientTransform="{tr}">{"".join(rows)}</radialGradient></defs>'
            f'<rect x="{cx - half[0]:.3f}" y="{cy - half[1]:.3f}" width="{2 * half[0]:.3f}" '
            f'height="{2 * half[1]:.3f}" fill="url(#{id})"/>')
