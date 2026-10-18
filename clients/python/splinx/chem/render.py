"""Molecules in 3D: ball and stick, space filling, sticks or wireframe, seen from a :class:`~splinx.three.Camera`.

The default draws vector shapes back to front (each atom a shaded disc, each half bond a shaded band in its atom's
colour; double and triple bonds as two or three thinner sticks), so the drawing works in transitions
(``sx.FadeIn``) and every export. ``render="image"`` rasterizes true spheres and cylinders into a
:class:`~splinx.three.Scene3D` z-buffer instead (one placed image).
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d
from .structures import Molecule, _element

__all__ = ["draw"]

STYLES = ("ball-and-stick", "spacefill", "sticks", "wireframe")
HIGHLIGHT = "#F2B33D"


def _rgb(colors) -> np.ndarray:
    return np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in colors], float).reshape(-1, 3)


def _hex(rgb) -> list:
    v = np.clip(np.rint(rgb), 0, 255).astype(int).reshape(-1, 3)
    return ["#%02X%02X%02X" % tuple(c) for c in v]


def _radii(mol: Molecule, style: str, scale: float):
    """Atom radii and the bond radius (Å) of a style."""
    tab = [_element(e) for e in mol.elements]
    if style == "spacefill":
        return np.array([t[1] for t in tab]) * scale, 0.0
    if style == "sticks":
        return np.full(len(tab), 0.16 * scale), 0.16 * scale
    if style == "wireframe":
        return np.zeros(len(tab)), 0.0
    return (0.16 + 0.25 * np.array([t[0] for t in tab])) * scale, 0.11 * scale


def _colors(mol: Molecule, color) -> np.ndarray:
    if isinstance(color, str) and color != "element":
        return _rgb([color] * len(mol))
    over = color if isinstance(color, dict) else {}
    return _rgb([over.get(e) or _element(e)[2] for e in mol.elements])


def _label_set(mol: Molecule, labels) -> dict:
    """{atom index: text} from labels = None | "heavy" | "all" | indices | {index: text}."""
    if labels is None or labels is False:
        return {}
    if isinstance(labels, dict):
        return {int(k): str(v) for k, v in labels.items()}
    idx = mol.select("heavy") if labels == "heavy" else mol.select() if labels in ("all", True) else \
        np.asarray(labels, int).reshape(-1)
    return {int(i): mol.elements[i] for i in idx}


def _sticks(bonds, orders, rb):
    """Half bonds as sticks: from atom a towards b, radius, and offset across the bond (× the bond radius)."""
    i, j = bonds[:, 0], bonds[:, 1]
    o = np.where(orders == 4, 2, np.clip(orders, 1, 3))
    a, b, oo = np.r_[i, j], np.r_[j, i], np.r_[o, o]
    rep = np.repeat(np.arange(len(a)), oo)
    k = np.arange(len(rep)) - np.repeat(np.cumsum(oo) - oo, oo)  # which stick of its bond
    on = oo[rep]
    sub = np.select([on == 1, on == 2], [1.0, 0.62], 0.5)
    off = (k - (on - 1) / 2) * 2.4 * sub
    return a[rep], b[rep], rb * sub, off


def draw(mol: Molecule, x: float, y: float, size: float, style: str = "ball-and-stick", camera=None,
         highlight=None, labels=None, color="element", scale: float = 1.0, extent: float | None = None,
         render: str = "vector", highlight_color: str = HIGHLIGHT, label_size: float | None = None,
         res: float = 3.0):
    """Draw ``mol`` in the square (x, y, size, size), centred and fitted at every angle.

    ``style``: "ball-and-stick", "spacefill", "sticks" or "wireframe"; ``camera``: an ``sx.Camera`` (e.g.
    ``sx.orbit(t)``; default az -60°, el 20°); ``highlight``: atom indices (``m.select("N")``) haloed;
    ``labels``: "heavy", "all", indices or ``{index: text}`` (``label_size`` pt; on a badge where the atom is
    small); ``color``: "element" (the table's colours), a dict
    ``{element: "#rrggbb"}`` overriding some, or one colour for every atom; ``scale``: the radii × this;
    ``extent``: the radius in Å the square shows (fix it for the frames of a trajectory). ``render="image"``: true
    shaded spheres and cylinders in a z-buffer (``res`` pixels per pt), placed as one image (not for transitions
    that capture shapes). Returns the :class:`~splinx.three.Scene3D` (``S.proj`` maps Å to the page)."""
    from ..three.scene import Camera, Scene3D

    if style not in STYLES:
        raise ValueError(f"style must be one of {STYLES}, not {style!r}")
    if render not in ("vector", "image"):
        raise ValueError(f'render must be "vector" or "image", not {render!r}')
    P = mol.coords
    ra, rb = _radii(mol, style, scale)
    if len(P):
        c = (P.min(0) + P.max(0)) / 2
        R = extent or float(np.linalg.norm(P - c, axis=1).max() + max(ra.max(), 0.3))
    else:
        c, R = np.zeros(3), extent or 1.0
    h = R / np.sqrt(3)  # fit="sphere" frames the box's bounding sphere: radius √3 h = R
    S = Scene3D(size, size, camera=camera if camera is not None else Camera(-60, 20),
                box=tuple((c[i] - h, c[i] + h) for i in range(3)), aspect=(1, 1, 1), fit="sphere", ox=x, oy=y,
                margin=max(2.0, size * 0.03), res=res)
    base = _colors(mol, color)
    hl = np.zeros(len(P), bool)
    if highlight is not None:
        hl[np.asarray(highlight, int).reshape(-1)] = True
    labs = _label_set(mol, labels)
    lsize = label_size or float(np.clip(size / 30, 5.5, 11))
    if style == "spacefill" or not len(mol.bonds):
        sticks = (np.zeros(0, int),) * 2 + (np.zeros(0),) * 2
    else:
        sticks = _sticks(mol.bonds, mol.orders, max(rb, 0.1 * scale))
    if render == "image" and style != "wireframe":
        hb = _rgb([highlight_color])[0]
        _image(S, P, ra, sticks if rb > 0 else None, np.where(hl[:, None], (base + hb) / 2, base))
        S.place("molecule")
        _vector(S, P, ra, None, base, S.s / (2 * h), False, np.zeros(len(P), bool), labs, lsize, highlight_color,
                balls=False)
    else:
        _vector(S, P, ra, sticks, base, S.s / (2 * h), style == "wireframe", hl, labs, lsize, highlight_color)
    return S


# ---------------------------------------------------------------- vector: shaded discs and bands, back to front
_LIGHT2D = np.array([-0.6, -0.8])  # towards the light on the page (y down: upper left)
# atom layers: (radius, shift towards the light, both × the atom's radius; shade: 0 dark, 1 the colour, 2 white)
_LAYERS = np.array([(1.0, 0.0, 0.15), (0.9, 0.05, 0.85), (0.76, 0.12, 1.05), (0.58, 0.2, 1.25), (0.38, 0.29, 1.5),
                    (0.18, 0.4, 1.85)])
# bond bands: (centre offset towards the light, half width, both × the stick's radius; shade as above)
_BANDS = np.array([(0.0, 1.0, 0.25), (0.12, 0.72, 1.0), (0.34, 0.3, 1.45)])


def _shade(rgb, k: float):
    """k in [0, 2]: 0 dark, 1 the colour, 2 white."""
    return rgb * (0.5 + 0.5 * k) if k <= 1 else rgb + (255.0 - rgb) * (k - 1) * 0.75


def _vector(S, P, ra, sticks, base, k, wire, hl, labs, lsize, hcol, balls=True):
    n = len(P)
    if n == 0:
        return
    ax, ay, ad = S.proj(P[:, 0], P[:, 1], P[:, 2])
    A = np.stack([ax, ay], 1)
    rpt = ra * k
    cen = A[:, None, :] + (rpt[:, None, None] * _LAYERS[None, :, 1, None]) * _LIGHT2D
    rad = rpt[:, None] * _LAYERS[None, :, 0]
    acol = [_hex(_shade(base, lv)) for lv in _LAYERS[:, 2]]
    flat = _hex(base)
    bonded = np.zeros(n, bool)
    items = []
    if sticks is not None and len(sticks[0]):
        a, b, r, off = sticks
        bonded[a] = True
        v = P[b] - P[a]
        u = v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-9)
        start = P[a] + u * np.sqrt(np.maximum(ra[a] ** 2 - r**2, 0))[:, None]
        sx0, sy0, d0 = S.proj(*start.T)
        sx1, sy1, d1 = S.proj(*((P[a] + P[b]) / 2).T)
        p0, p1 = np.stack([sx0, sy0], 1), np.stack([sx1, sy1], 1)
        t = p1 - np.stack([ax[a], ay[a]], 1)
        tl = np.linalg.norm(t, axis=1, keepdims=True)
        nrm = np.stack([-t[:, 1], t[:, 0]], 1) / np.maximum(tl, 1e-9)
        nrm *= np.where(nrm @ _LIGHT2D < 0, -1.0, 1.0)[:, None]  # +nrm faces the light
        w = (r * k)[:, None]
        if wire:
            w = np.full_like(w, 1.6)
        shift = nrm * (off[:, None] * w)
        p0, p1 = p0 + shift, p1 + shift
        if wire:
            segs = np.stack([p0, p1], 1)
        else:
            o = _BANDS[None, :, 0, None] * w[:, :, None] * nrm[:, None, :]   # (S, bands, 2)
            hw = _BANDS[None, :, 1, None] * w[:, :, None] * nrm[:, None, :]
            q0, q1 = p0[:, None, :] + o, p1[:, None, :] + o
            quads = np.stack([q0 - hw, q1 - hw, q1 + hw, q0 + hw], 2)      # (S, bands, 4, 2)
            bcol = [_hex(_shade(base[a], lv)) for lv in _BANDS[:, 2]]
        dep = (d0 + d1) / 2
        items += [(dep[q], 1, q) for q in np.flatnonzero(tl[:, 0] > 0.05)]
    items += [(ad[i], 0, i) for i in range(n)]
    items.sort(key=lambda it: (it[0], it[1]))
    circle, poly = _d.circle, _d.poly
    for _, kind, q in items:
        if kind == 1:
            if wire:
                poly(segs[q], stroke=flat[a[q]], width=1.1, cap="butt")
            else:
                for m in range(len(_BANDS)):
                    poly(quads[q, m], closed=True, fill=bcol[m][q], stroke=None)
            continue
        if hl[q]:
            rh = max(rpt[q] * 1.4, rpt[q] + 3, 4.5)
            circle(ax[q], ay[q], rh, fill=hcol, stroke=None, opacity=35)
            circle(ax[q], ay[q], rh, fill=None, stroke=hcol, width=1.3)
        if balls and rpt[q] > 0:
            for m in range(len(_LAYERS)):
                circle(cen[q, m, 0], cen[q, m, 1], rad[q, m], fill=acol[m][q], stroke=None)
        elif wire and not bonded[q]:
            circle(ax[q], ay[q], 1.6, fill=flat[q], stroke=None)
    for q in sorted(labs, key=lambda i: ad[i]):  # labels over everything, back to front
        if rpt[q] < 0.75 * lsize:  # a badge in the atom's colour under the label
            circle(ax[q], ay[q], 0.75 * lsize, fill=flat[q], stroke=None)
        light = base[q] @ [0.299, 0.587, 0.114] > 150
        _d.tex(rf"\textsf{{\textbf{{{labs[q]}}}}}", ax[q], ay[q] + 0.04 * lsize, lsize,
               "#1F1F1F" if light else "#FFFFFF", anchor="center", valign="middle")


# ---------------------------------------------------------------- image: true spheres and cylinders, one z-buffer
def _template_tris(n, m):
    f = (np.arange(n - 1)[:, None] * m + np.arange(m - 1)[None, :]).ravel()
    a, b, c, e = f, f + m, f + m + 1, f + 1
    return np.stack([np.stack([a, b, c], -1), np.stack([a, c, e], -1)], 1).reshape(-1, 3)


def _lit(S, N, rgb, shade=0.6):
    L = -0.45 * S.R + 0.6 * S.U + 0.65 * S.D
    L /= np.linalg.norm(L)
    H = (L + S.D) / np.linalg.norm(L + S.D)
    lam = np.clip(N @ L, 0, 1)
    spec = np.clip(N @ H, 0, 1) ** 24
    return np.clip(rgb * ((1 - shade) + shade * lam)[..., None] + 255 * 0.22 * spec[..., None], 0, 255)


def _grids(S, X, N, rgb):
    """Triangles of K grids X (K, n, m, 3) with normals N and colours rgb (K, 3), as Scene3D._opaque takes them."""
    K, n, m, _ = X.shape
    tris = (_template_tris(n, m)[None] + (np.arange(K) * n * m)[:, None, None]).reshape(-1, 3)
    col = _lit(S, N, np.broadcast_to(rgb[:, None, None, :], X.shape)).reshape(-1, 3)
    X = X.reshape(-1, 3)
    sx, sy, d = S.proj_local(X[:, 0], X[:, 1], X[:, 2])
    r = S.res
    return sx[tris] * r, sy[tris] * r, d[tris], col[tris]


def _image(S, P, ra, sticks, base):
    n = 18
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 2 * n), np.linspace(0, np.pi, n))
    T = np.stack([np.cos(u) * np.sin(v), np.sin(u) * np.sin(v), np.cos(v)], -1)  # (n, 2n, 3): the unit sphere
    parts = [_grids(S, P[:, None, None, :] + ra[:, None, None, None] * T[None], np.broadcast_to(T, (len(P),) + T.shape),
                    base)]
    if sticks is not None and len(sticks[0]):
        a, b, r, off = sticks
        w = (P[b] - P[a]) / 2
        d = w / np.maximum(np.linalg.norm(w, axis=1, keepdims=True), 1e-9)
        side = np.cross(d, S.D)  # across the bond as seen: where double bonds' sticks go
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        ref = np.where(np.abs(d[:, 2:3]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]])
        e1 = np.cross(d, ref)
        e1 /= np.linalg.norm(e1, axis=1, keepdims=True)
        e2 = np.cross(d, e1)
        ang = np.linspace(0, 2 * np.pi, 20)
        Nr = np.cos(ang)[None, :, None] * e1[:, None, :] + np.sin(ang)[None, :, None] * e2[:, None, :]  # (S, m, 3)
        t = np.array([0.0, 1.0])
        p0 = P[a] + side * (off * r)[:, None]
        X = p0[:, None, None, :] + t[None, :, None, None] * w[:, None, None, :] + r[:, None, None, None] * Nr[:, None]
        parts.append(_grids(S, X, np.broadcast_to(Nr[:, None], X.shape), base[a]))
    S._opaque(*(np.concatenate(c) for c in zip(*parts)))
