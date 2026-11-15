"""Three-dimensional axes through a point of a 3D scene, with cone tips, ticks, numbers, names and grid planes.

This module adds coordinate axes to a :class:`~splinx.three.Scene3D`: three axis lines with cone tips, tick marks,
numbers, axis names and optional grid planes. Use :func:`ThreeDAxes` to make a scene whose box is given by axis
ranges, then call ``S.axes()`` once the surfaces are placed; the axes then respect what the surfaces hide.

Everything is vector and drawn after :meth:`~splinx.three.Scene3D.place`, so the z-buffer decides what shows:
axis lines and grid lines are cut where a surface hides them; a tick, a number or a name whose anchor point is
hidden is left out. Numbers and names are billboards: upright and facing the viewer at any camera angle, sized in
pt, set beside the axis on the side away from the other axes, drawn far to near (with ``backing``: on a plate of
that colour, so they stay readable over lines and surfaces). An axis seen end-on gets no ticks, numbers or name.

    S = sx.ThreeDAxes(320, 240, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1), camera=sx.orbit(t))
    S.surface(X, Y, Z)
    S.place()
    S.axes(planes="xy")                        # steps from the ranges; labels "$x$", "$y$", "$z$"
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d

__all__ = ["ThreeDAxes"]

_NAMES = "xyz"


def _ticks(lo, hi, step, origin):
    """Tick values from lo to hi every ``step`` through ``origin`` (with float noise trimmed)."""
    if not step or step <= 0:
        return np.array([])
    k0, k1 = np.ceil((lo - origin) / step - 1e-9), np.floor((hi - origin) / step + 1e-9)
    if k1 - k0 > 400:
        return np.array([])
    return np.round(origin + step * np.arange(k0, k1 + 1), 10)


def _crosses(seg, box) -> bool:
    """Does the 2D segment ((x0, y0), (x1, y1)) pass through the box (x0, y0, x1, y1)? (Liang–Barsky)"""
    (ax, ay), (bx, by) = seg
    dx, dy = bx - ax, by - ay
    t0, t1 = 0.0, 1.0
    for p, q in ((-dx, ax - box[0]), (dx, box[2] - ax), (-dy, ay - box[1]), (dy, box[3] - ay)):
        if abs(p) < 1e-12:
            if q < 0:
                return False
            continue
        t = q / p
        if p < 0:
            t0 = max(t0, t)
        else:
            t1 = min(t1, t)
        if t0 > t1:
            return False
    return True


def _overlaps(a, b, pad=0.6) -> bool:
    return a[0] < b[2] + pad and b[0] < a[2] + pad and a[1] < b[3] + pad and b[1] < a[3] + pad


def _fmt(v, fmt):
    if callable(fmt):
        return fmt(v)
    s = fmt.format(v)
    return s if s.startswith("$") else f"${s}$"


def axes(S, step=None, origin=(0.0, 0.0, 0.0), ticks=None, numbers=True, labels=("$x$", "$y$", "$z$"), planes=(),
         tips=True, color=None, width=0.7, size=None, tick=3.0, gap=2.5, fmt="{:g}", exclude_origin=True,
         grid_color=None, grid_width=0.35, backing=None, tip=6.0, tip_width=4.2, hidden=True, eps=0.012,
         label_size=None, text=None) -> int:
    """Draw the axes of a scene, as described in the module notes, and return the number of shapes drawn."""
    from .arrows import _geometry, _rgb, _vector

    col = color or _d.INK
    gcol = grid_color or _d.HAIR
    size = _d.label_size(size, 6.0)
    lsize = label_size or size * 1.25
    o = np.asarray(origin, float)
    box = np.array(S.box, float)
    steps = step if step is not None else getattr(S, "steps", None)
    steps = np.broadcast_to(np.asarray(1.0 if steps is None else steps, float), (3,))
    if isinstance(ticks, dict):
        tv = [np.asarray(ticks[n], float) if n in ticks else None for n in _NAMES]
    elif ticks is not None:
        tv = [np.asarray(t, float) for t in ticks]
    else:
        tv = [None, None, None]
    tv = [t if t is not None else _ticks(box[k, 0], box[k, 1], steps[k], o[k]) for k, t in enumerate(tv)]
    labels = list(labels or ("", "", ""))
    shapes = 0

    # where the axes run on screen (pt per data unit)
    cx, cy, _ = S.proj(*o)
    dirs = []
    for k in range(3):
        e = np.zeros(3)
        e[k] = (box[k, 1] - box[k, 0]) * 0.5
        px, py, _ = S.proj(*(o + e))
        dirs.append(np.array([px - cx, py - cy]) / max(e[k], 1e-12))

    def seg(a, b, n=48):
        t = np.linspace(0, 1, n)[:, None]
        P = a[None] + t * (b - a)[None]
        return P[:, 0], P[:, 1], P[:, 2]

    # -- grid planes, under the rest
    if planes:
        if isinstance(planes, str):
            pl = {planes: None}
        elif isinstance(planes, dict):
            pl = dict(planes)
        else:
            pl = {p: None for p in planes}
        curves = []
        for name, level in pl.items():
            ks = sorted(_NAMES.index(c) for c in name if c in _NAMES)
            if len(ks) != 2 or ks[0] == ks[1]:
                raise ValueError(f'planes: two of x, y, z ("xy", "yz", "xz"), not {name!r}')
            (i, j), k = ks, 3 - ks[0] - ks[1]
            z = o[k] if level is None else float(level)
            for a_, b_ in ((i, j), (j, i)):
                for v in tv[a_]:
                    p0, p1 = o.copy(), o.copy()
                    p0[k] = p1[k] = z
                    p0[a_] = p1[a_] = v
                    p0[b_], p1[b_] = box[b_, 0], box[b_, 1]
                    curves.append(seg(p0, p1))
        if curves and S.lines(curves, gcol, grid_width, hidden=hidden, eps=eps) is not None:
            shapes += 1

    # -- axis lines (to the cone's base when there are tips)
    curves = []
    for k in range(3):
        a, b = o.copy(), o.copy()
        a[k], b[k] = box[k, 0], box[k, 1]
        L = np.hypot(*dirs[k]) * (box[k, 1] - box[k, 0])
        if tips and L > 1e-6:
            b[k] -= (box[k, 1] - box[k, 0]) * min(0.9, tip * 0.6 / L)
        curves.append(seg(a, b, 96))
    if S.lines(curves, col, width, hidden=hidden, eps=eps) is not None:
        shapes += 1
    if tips:
        ends = np.tile(o, (3, 1))
        starts = np.tile(o, (3, 1))
        for k in range(3):
            ends[k, k] = box[k, 1]
            starts[k, k] = box[k, 0]
        geo = _geometry(S, starts, ends, width, tip, tip_width)
        rgb = _rgb(col, 3)[geo[-1]]
        shapes += len(_vector(S, geo, rgb, 20, hidden, eps, None, shaft=False, shade=0.3))

    # -- ticks and their numbers
    marks, texts = [], []
    segs2d = []  # the axes as seen, which numbers must not sit on
    for k in range(3):
        a, b = o.copy(), o.copy()
        a[k], b[k] = box[k, 0], box[k, 1]
        P = np.array([[float(np.ravel(c)[0]) for c in S.proj(*q[:, None])[:2]] for q in (a, b)])
        segs2d.append(P)
    for k in range(3):
        dv = dirs[k]
        per = np.hypot(*dv)
        spacing = per * (np.min(np.diff(tv[k])) if len(tv[k]) > 1 else box[k, 1] - box[k, 0])
        if per * (box[k, 1] - box[k, 0]) < 3 * size or spacing < size:
            continue  # seen end-on (or ticks too close to tell apart)
        u = dv / per
        nrm = np.array([-u[1], u[0]])
        # numbers go on the side away from the other two axes (as seen), else below / left
        away = np.zeros(2)
        for j in ((k + 1) % 3, (k + 2) % 3):
            away -= dirs[j] / max(np.hypot(*dirs[j]), 1e-9)
        if abs(nrm @ away) < 0.2:
            away = np.array([0.0, 1.0]) if abs(u[0]) >= abs(u[1]) else np.array([-1.0, 0.0])
        if nrm @ away < 0:
            nrm = -nrm
        vals = tv[k]
        tipspace = (tip + 2) / per if tips else 0.0
        P = np.tile(o, (len(vals), 1))
        P[:, k] = vals
        keep = np.ones(len(vals), bool)
        if exclude_origin:
            keep &= np.abs(vals - o[k]) > 1e-9
        keep &= vals <= box[k, 1] - tipspace
        if hidden and keep.any():
            keep &= S.visible(P[:, 0], P[:, 1], P[:, 2], eps)
        if not keep.any():
            continue
        sx_, sy_, dep = S.proj(P[keep, 0], P[keep, 1], P[keep, 2])
        for x, y, z, v in zip(sx_, sy_, dep, vals[keep]):
            if tick > 0:
                marks.append(np.array([[x, y] - nrm * tick / 2, [x, y] + nrm * tick / 2]))
            if numbers and spacing >= 1.2 * size:
                texts.append((z, _fmt(v, fmt), x, y, nrm, size, True, k))
    if marks:
        _d.multi(marks, stroke=col, width=width, fill=None)
        shapes += 1

    # -- axis names beyond the tips
    for k in range(3):
        if not labels[k]:
            continue
        dv = dirs[k]
        per = np.hypot(*dv)
        if per * (box[k, 1] - box[k, 0]) < 3 * size:
            continue
        p = o.copy()
        p[k] = box[k, 1]
        if hidden and not S.visible(*p[:, None], eps).all():
            continue
        x, y, z = (float(np.ravel(c)[0]) for c in S.proj(*p[:, None]))
        texts.append((z, labels[k], x, y, dv / per, lsize, False, k))

    # placed beside their points; names first, then numbers nearest first, each kept only where it is clear of
    # those kept and (numbers) of the axes as seen, so crowded views thin out instead of piling up
    placed = []
    for z, s, x, y, nv, sz, is_num, k in texts:
        w, h = _box(s, sz, text)
        off = (tick / 2 if is_num else 0) + gap + abs(nv[0]) * w / 2 + abs(nv[1]) * h / 2
        X, Y = x + nv[0] * off, y + nv[1] * off
        placed.append((z, s, X, Y, w, h, sz, is_num, (X - w / 2, Y - h / 2, X + w / 2, Y + h / 2), k))
    kept = []
    for item in sorted(placed, key=lambda t: (t[7], -t[0])):
        bx = item[8]
        if any(_overlaps(bx, other[8]) for other in kept):
            continue
        if any(_crosses(sg, bx) for j, sg in enumerate(segs2d) if item[7] or j != item[9]):
            continue
        kept.append(item)
    # drawn far to near, so nearer labels lie over farther ones
    for _, s, X, Y, w, h, sz, _num, _bx, _k in sorted(kept, key=lambda t: t[0]):
        if backing:
            _d.rect(X - w / 2 - 1.2, Y - h / 2 - 0.8, w + 2.4, h + 1.6, fill=backing, stroke=None)
            shapes += 1
        _draw_label(s, X, Y, sz, col, text)
        shapes += 1
    return shapes


def _box(s, size, text):
    if text is None:
        b = _d.texbox(s, size)
        return b["w"], b["h"]
    m = getattr(text, "measure", None)
    if m is not None:
        return m(s, size)
    return 0.6 * size * len(s), size


def _draw_label(s, x, y, size, col, text):
    if text is None:
        _d.tex(s, x, y, size, col, "center", valign="middle")
    else:
        text(s, x, y, size, col)


def ThreeDAxes(W, H, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1), unit_aspect=True, fit="sphere",
               **kw):
    """Make a 3D scene whose box is given by three axis ranges, ready for axes with ticks.

    The result is a :class:`~splinx.three.Scene3D` whose box is the ranges ``(lo, hi, step)`` (the steps become
    :meth:`~splinx.three.Scene3D.axes`' default ticks). ``unit_aspect``: one unit is as long on every axis
    (else the box is drawn as ``aspect=``). Other keywords go to Scene3D (``camera``, ``az``, ``el``, ``ox``…);
    ``fit`` defaults to "sphere" (a steady size while the camera moves)."""
    from .scene import Scene3D

    rs = [tuple(map(float, r)) for r in (x_range, y_range, z_range)]
    box = [(r[0], r[1]) for r in rs]
    if unit_aspect and "aspect" not in kw:
        span = np.array([b[1] - b[0] for b in box])
        kw["aspect"] = tuple(span / span.max())
    S = Scene3D(W, H, box=box, fit=fit, **kw)
    S.steps = tuple(r[2] if len(r) > 2 else 1.0 for r in rs)
    return S
