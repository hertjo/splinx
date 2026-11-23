"""Regular polygons, stars, ellipses, arcs, sectors and rings, arrows with two heads or a bend, and the marks of
geometry for angles, equal lengths and parallel lines.

These shapes complement the basic ones of the drawing module and are what geometric constructions are usually
built from. Each is one path (``path.create``) with the usual look keywords (``fill=``, ``stroke=``, ``width=``,
``dash=``, ``opacity=``); angles are in degrees, anticlockwise from 3 o'clock as in mathematics (the page's y axis
points down, so they are measured on the page as you see them).
"""
from __future__ import annotations

import math

import numpy as np

from .. import draw as _draw
from ..anim.morphs import path_d

__all__ = ["polygon", "star", "ellipse", "arc", "sector", "annulus", "angle", "equal_ticks", "parallel_marks"]


def _arc_segs(cx, cy, rx, ry, a0, a1) -> np.ndarray:
    """Cubic Bézier segments (n, 4, 2) of the elliptic arc from ``a0`` to ``a1`` degrees (anticlockwise on the
    page), at most a quarter turn each."""
    span = a1 - a0
    n = max(1, int(math.ceil(abs(span) / 90 - 1e-9)))
    out = []
    for i in range(n):
        t0, t1 = math.radians(a0 + span * i / n), math.radians(a0 + span * (i + 1) / n)
        k = 4 / 3 * math.tan((t1 - t0) / 4)
        p = lambda t: np.array([cx + rx * math.cos(t), cy - ry * math.sin(t)])  # noqa: E731
        dp = lambda t: np.array([-rx * math.sin(t), -ry * math.cos(t)])  # noqa: E731
        out.append([p(t0), p(t0) + k * dp(t0), p(t1) - k * dp(t1), p(t1)])
    return np.array(out, float)


def _lines(P, closed=False) -> np.ndarray:
    """Straight segments through the points P as cubic Béziers (n, 4, 2)."""
    P = np.asarray(P, float)
    if closed:
        P = np.r_[P, P[:1]]
    a, b = P[:-1], P[1:]
    return np.stack([a, a + (b - a) / 3, a + 2 * (b - a) / 3, b], 1)


def _emit(subs, look, kind=None):
    """One path of subpaths ``[(segments, closed)]`` with ``look``."""
    subs = [(s, c) for s, c in subs if len(s)]
    if not subs:
        return None
    ap = _draw._look(**look)
    pts = [np.concatenate([s[:, 0], s[-1:, 3]]) for s, _ in subs]
    _draw._record_paths(pts, ap)
    return _draw.session().queue("path.create", d=path_d(subs), closed=all(c for _, c in subs), appearance=ap)


def polygon(x, y, r, n: int = 6, rotation: float = 0.0, **look):
    """A regular polygon with ``n`` corners, centred at ``(x, y)``.

    Its corners lie ``r`` pt out, one of them straight up (turned by ``rotation`` degrees anticlockwise)."""
    a = np.radians(90 + rotation + 360 * np.arange(n) / n)
    return _emit([(_lines(np.c_[x + r * np.cos(a), y - r * np.sin(a)], True), True)], look)


def star(x, y, r, n: int = 5, inner: float = 0.42, rotation: float = 0.0, **look):
    """A star with ``n`` points, centred at ``(x, y)``.

    The points lie ``r`` pt out and the corners between them at ``inner`` times ``r``; one point is straight up
    (turned by ``rotation`` degrees anticlockwise)."""
    k = np.arange(2 * n)
    a = np.radians(90 + rotation + 180 * k / n)
    rr = np.where(k % 2 == 0, r, r * inner)
    return _emit([(_lines(np.c_[x + rr * np.cos(a), y - rr * np.sin(a)], True), True)], look)


def ellipse(x, y, rx, ry, **look):
    """An ellipse centred at ``(x, y)`` with half-axes ``rx`` and ``ry``."""
    return _emit([(_arc_segs(x, y, rx, ry, 0, 360), True)], look)


def arc(x, y, r, start: float, end: float, **look):
    """An open circular arc centred at ``(x, y)`` from ``start`` to ``end`` degrees.

    The arc runs anticlockwise; an ``end`` below ``start`` goes clockwise. Unfilled unless ``fill=`` says
    otherwise."""
    look.setdefault("fill", None)
    return _emit([(_arc_segs(x, y, r, r, start, end), False)], look)


def sector(x, y, r, start: float, end: float, inner: float = 0.0, **look):
    """A slice of a disc, or of a ring, from ``start`` to ``end`` degrees.

    A positive ``inner`` makes it a slice of a ring with that inner radius in pt."""
    outer = _arc_segs(x, y, r, r, start, end)
    if inner > 0:
        back = _arc_segs(x, y, inner, inner, end, start)
        segs = np.concatenate([outer, _lines([outer[-1, 3], back[0, 0]]), back, _lines([back[-1, 3], outer[0, 0]])])
    else:
        c = np.array([x, y], float)
        segs = np.concatenate([outer, _lines([outer[-1, 3], c, outer[0, 0]])])
    return _emit([(segs, True)], look)


def annulus(x, y, r, inner: float, **look):
    """A ring centred at ``(x, y)`` between radii ``inner`` and ``r``, its hole left empty."""
    return _emit([(_arc_segs(x, y, r, r, 0, 360), True), (_arc_segs(x, y, inner, inner, 360, 0), True)], look)


def _head(tip, d, size, style):
    """Arrowhead subpaths at ``tip`` pointing along unit vector ``d``."""
    n = np.array([-d[1], d[0]])
    if style == "dot":
        return [(_arc_segs(tip[0] - d[0] * size * 0.4, tip[1] - d[1] * size * 0.4, size * 0.4, size * 0.4, 0, 360), True)]
    if style == "bar":
        return [(_lines([tip + n * size * 0.5 - d * 0.6, tip - n * size * 0.5 - d * 0.6,
                         tip - n * size * 0.5, tip + n * size * 0.5], True), True)]
    back = tip - d * size
    if style in ("line", "doubleLine"):   # open chevrons, drawn as thin outlines
        t = max(size * 0.12, 0.6)
        out = []
        for k in range(2 if style == "doubleLine" else 1):
            q = tip - d * size * 0.55 * k
            for side in (1, -1):
                e = q - d * size + n * side * size * 0.45
                u = (q - e) / max(float(np.hypot(*(q - e))), 1e-9)
                m = np.array([-u[1], u[0]]) * t * 0.5
                out.append((_lines([q + m, q - m, e - m, e + m], True), True))
        return out
    if style in ("loop", "loopup", "loopdown"):   # a small open ring at the tip
        r = size * 0.42
        c = tip - d * r + (n * r * 0.6 if style == "loopup" else -n * r * 0.6 if style == "loopdown" else 0)
        ring = _arc_segs(c[0], c[1], r, r, 0, 360)
        inner = _arc_segs(c[0], c[1], r * 0.7, r * 0.7, 360, 0)
        return [(ring, True), (inner, True)]
    if style == "stealth":
        return [(_lines([tip, back + n * size * 0.45, tip - d * size * 0.65, back - n * size * 0.45], True), True)]
    if style != "triangle":
        raise ValueError(f"arrow tip is 'triangle', 'stealth', 'dot', 'bar', 'line', 'doubleLine' or 'loop', not "
                         f"{style!r}")
    return [(_lines([tip, back + n * size * 0.42, back - n * size * 0.42], True), True)]


def fancy_arrow(a, b, col=_draw.INK, w=0.9, head=4.5, both: bool = False, bend: float = 0.0, tip: str = "triangle",
                dash=None, opacity=None):
    """An arrow with more options, such as a head at each end, a bent shaft or another tip.

    It is :func:`~splinx.draw.arrow` with its options: ``both`` puts a head on each end, ``bend`` curves the shaft into
    a circular arc turning that many degrees (positive: it bulges to the left of the direction of travel), ``tip``
    is ``"triangle"``, ``"stealth"``, ``"dot"`` or ``"bar"``."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    L = float(np.hypot(*(b - a)))
    if L < 1e-6:
        return
    if abs(bend) > 1e-6:
        th = math.radians(bend)
        mid, u = (a + b) / 2, (b - a) / L
        left = np.array([u[1], -u[0]])  # to the left of travel on the page (y down)
        R = L / 2 / math.sin(th / 2)
        c = mid - left * R * math.cos(th / 2)
        ang = lambda p: math.degrees(math.atan2(-(p[1] - c[1]), p[0] - c[0]))  # noqa: E731
        a0, a1 = ang(a), ang(b)
        sweep = (a1 - a0 + 540) % 360 - 180
        # bulging left of travel goes clockwise round the centre (negative degrees), right of it anticlockwise
        if (sweep < 0) != (th > 0):
            sweep += -360 if sweep > 0 else 360
        shaft = _arc_segs(c[0], c[1], abs(R), abs(R), a0, a0 + sweep)
    else:
        shaft = _lines([a, b])

    def end_dir(segs, at_end):
        s = segs[-1] if at_end else segs[0]
        v = (s[3] - s[2]) if at_end else (s[0] - s[1])
        n = float(np.hypot(*v))
        return v / n if n > 1e-9 else (b - a) / L
    d1 = end_dir(shaft, True)
    # stop the shaft inside the head, so a thick line doesn't poke through the tip
    cut = head * 0.6 if tip in ("triangle", "stealth") else 0.0
    from ..anim.morphs import partial, _reverse, _lengths
    total = float(_lengths(shaft).sum())
    s = partial(shaft, max(0.0, 1 - cut / total)) if cut else shaft
    if both:
        s = _reverse(partial(_reverse(s), max(0.0, 1 - cut / max(float(_lengths(s).sum()), 1e-9)))) if cut else s
    fade = {} if opacity is None else {"opacity": opacity}
    _emit([(s, False)], {"stroke": col, "width": w, "dash": dash, "fill": None, **fade})
    heads = _head(b, d1, head, tip)
    if both:
        heads += _head(a, end_dir(shaft, False), head, tip)
    _emit(heads, {"fill": col, "stroke": None, **fade})


def angle(vertex, a, b, r: float = 14.0, label: str | None = None, size: float = 9.0, col=_draw.INK, w: float = 0.9,
          right: bool | None = None, gap: float = 4.0, arcs: int = 1, spacing: float = 3.0):
    """Marks the smaller angle at ``vertex`` between the rays to ``a`` and to ``b``.

    The mark is an arc of radius ``r``, or a small square for a right angle (with ``right=None``: when within half a
    degree of $90^\\circ$), with an
    optional LaTeX ``label`` placed ``gap`` pt beyond it on the bisector. ``arcs`` draws that many concentric arcs,
    ``spacing`` pt apart outwards from ``r``: the usual way to say that angles with the same number of arcs are
    equal."""
    v, pa, pb = (np.asarray(p, float) for p in (vertex, a, b))
    t = lambda p: math.degrees(math.atan2(-(p[1] - v[1]), p[0] - v[0]))  # noqa: E731
    a0, a1 = t(pa), t(pb)
    sweep = (a1 - a0 + 540) % 360 - 180
    if right is None:
        right = abs(abs(sweep) - 90) < 0.5
    mid = math.radians(a0 + sweep / 2)
    bis = np.array([math.cos(mid), -math.sin(mid)])
    if right:
        ua = np.array([math.cos(math.radians(a0)), -math.sin(math.radians(a0))])
        ub = np.array([math.cos(math.radians(a1)), -math.sin(math.radians(a1))])
        k = r / math.sqrt(2)
        _emit([(_lines([v + ua * k, v + (ua + ub) * k, v + ub * k]), False)], {"stroke": col, "width": w, "fill": None})
        reach = r
    else:
        n = max(1, int(arcs))
        _emit([(_arc_segs(v[0], v[1], r + i * spacing, r + i * spacing, a0, a0 + sweep), False) for i in range(n)],
              {"stroke": col, "width": w, "fill": None})
        reach = r + (n - 1) * spacing
    if label:
        bx = _draw.texbox(label, size)
        p = v + bis * (reach + gap + max(bx["w"], bx["h"]) / 2)
        _draw.tex(label, p[0], p[1], size, col, anchor="center", valign="middle")


def _mark_frame(a, b, at):
    """The point ``at`` of the way from ``a`` to ``b``, the unit direction and the unit normal (page, y down)."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    L = float(np.hypot(*d))
    if L < 1e-9:
        return None
    u = d / L
    return a + d * float(at), u, np.array([-u[1], u[0]]), L


def equal_ticks(a, b, n: int = 1, size: float = 8.0, spacing: float = 3.4, at: float = 0.5, col=_draw.INK,
                w: float = 1.0, slant: float = 0.0):
    """Marks the segment from ``a`` to ``b`` with ``n`` short ticks across it, the sign of equal lengths.

    Segments marked with the same number of ticks are equal. The ticks are ``size`` pt long and ``spacing`` pt
    apart, centred ``at`` of the way along the segment (0.5: its midpoint); ``slant`` tilts them by that many
    degrees, for the slashed style some textbooks use."""
    f = _mark_frame(a, b, at)
    if f is None:
        return None
    m, u, nrm, _ = f
    if slant:
        c, s = math.cos(math.radians(slant)), math.sin(math.radians(slant))
        nrm = nrm * c + u * s
    k = max(1, int(n))
    subs = []
    for i in range(k):
        c = m + u * spacing * (i - (k - 1) / 2)
        subs.append((_lines([c - nrm * size / 2, c + nrm * size / 2]), False))
    return _emit(subs, {"stroke": col, "width": w, "fill": None, "cap": "round"})


def parallel_marks(a, b, n: int = 1, size: float = 7.0, spacing: float = 4.6, at: float = 0.5, col=_draw.INK,
                   w: float = 1.0):
    """Marks the segment from ``a`` to ``b`` with ``n`` open arrowheads pointing from ``a`` to ``b``, the sign of
    parallel lines.

    Lines marked with the same number of arrowheads are parallel. Each head is ``size`` pt wide and a little over
    half as deep, the heads ``spacing`` pt apart, the group centred ``at`` of the way along the segment."""
    f = _mark_frame(a, b, at)
    if f is None:
        return None
    m, u, nrm, _ = f
    k = max(1, int(n))
    subs = []
    for i in range(k):
        depth = size * 0.55
        tip = m + u * (depth / 2 + spacing * (i - (k - 1) / 2))
        back = tip - u * depth
        subs.append((_lines([back + nrm * size * 0.5, tip, back - nrm * size * 0.5]), False))
    return _emit(subs, {"stroke": col, "width": w, "fill": None, "cap": "round"})
