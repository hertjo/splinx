"""Tangent constructions on drawings, namely circles touching two or three shapes, common tangents, crossings and trims.

The circles touching two or three shapes, the common tangents of two convex shapes, the places where curves cross,
and curves trimmed back to their crossings.

Each function takes drawing functions (or Drawings) and works on the exact curves they draw, through the same
headless engine the boolean operations use (shared, started on first use; results cached by content). The answers
are plain numbers, so a figure draws them however it likes:

    a = lambda: sx.circle(60, 60, 30)
    b = lambda: sx.circle(170, 70, 18)
    c = lambda: sx.ellipse(110, 150, 40, 20)
    for x, y, r in sx.tangent_circles(a, b, c):           # the circles touching all three (Apollonius)
        sx.circle(x, y, r, stroke="#1EAAF3", fill=None)
    for t in sx.common_tangents(a, b):                     # outer and inner bitangents
        sx.line(*t.start, *t.end)
    for x, y in sx.crossings(curve):                       # where a curve crosses itself
        sx.circle(x, y, 2, fill="#E8743B")

``sx.trim_at_crossings(*drawings, at=(x, y))`` returns what is left of the curves once the stretch at ``at``
(between the neighbouring crossings) is removed, as SVG path data per remaining path; ``sx.path_data(d, **look)``
draws one.
"""
from __future__ import annotations

from typing import NamedTuple

import numpy as np

from .. import draw as _draw
from ..anim.morphs import Drawing, capture, path_d
from .booleans import _engine, _node_d


_KAPPA = 0.5522847498307936


def _exact_circle(sub):
    """A captured circle (four quarter arcs, rounded to 0.01 pt when it was drawn) as the exact Bézier circle it
    stands for; anything else as it is. The engine solves circles in closed form only when they are true ones."""
    segs, closed = sub
    segs = np.asarray(segs, float)
    if not closed or segs.shape != (4, 4, 2):
        return sub
    lo, hi = segs.reshape(-1, 2).min(0), segs.reshape(-1, 2).max(0)
    c, r = (lo + hi) / 2, (hi - lo).mean() / 2
    if r <= 0 or abs((hi - lo)[0] - (hi - lo)[1]) > 0.03:
        return sub
    out = segs.copy()
    for k, seg in enumerate(segs):
        # The ends sit on the axes (as the Ellipse tool puts them): snap their directions to them.
        a, b = np.round((seg[0] - c) / r), np.round((seg[3] - c) / r)
        if abs(np.hypot(*a) - 1) > 1e-9 or abs(np.hypot(*b) - 1) > 1e-9 or abs(a @ b) > 1e-9:
            return sub
        exact = [c + r * a, c + r * (a + _KAPPA * b), c + r * (b + _KAPPA * a), c + r * b]
        if max(np.hypot(*(np.array(e) - q)) for e, q in zip(exact, seg)) > 0.03:
            return sub
        out[k] = exact
    return out, closed


def _object_d(obj) -> str:
    """Path data of what a drawing draws, its circles exact (to a millionth of a point)."""
    d = obj if isinstance(obj, Drawing) else capture(obj)
    out = []
    for it in d.items:
        for sc in it.subs:
            exact = _exact_circle(sc)
            out.append(path_d([exact], digits=6) if exact is not sc else path_d([sc]))
    return " ".join(out)

__all__ = ["tangent_circles", "common_tangents", "crossings", "trim_at_crossings", "path_data", "BiTangent"]

_CACHE: dict = {}


class BiTangent(NamedTuple):
    """A common tangent of two shapes: ``kind`` is ``"external"`` (both shapes on one side) or ``"internal"``
    (the line runs between them); ``start`` touches the first shape and ``end`` the second."""
    kind: str
    start: tuple
    end: tuple


def _run(key, objs, command: str, **params):
    """Create each drawing's paths in a scratch document of the shared engine and run ``command`` on them (their
    ids in order). Returns the result and the scratch session's node lookup."""
    ds = [_object_d(o) for o in objs]
    if any(not d for d in ds):
        raise ValueError(f"{command}: every drawing must draw a path")
    k = (key, command, tuple(ds), tuple(sorted((n, repr(v)) for n, v in params.items())))
    if k in _CACHE:
        return _CACHE[k]
    s = _engine()
    r = s.ex("file.new", width=100, height=100)
    try:
        ids = [s.ex("path.create", d=d)["id"] for d in ds]
        if key == "nodes":
            # Every path left, bottom to top: the untouched ones and the pieces of the trimmed ones.
            res = s.ex(command, **params)
            left = []
            for i in ids + [i for i in res.get("ids", []) if i not in ids]:
                try:
                    left.append(_node_d(s.ex("document.node", id=i)))
                except Exception:  # noqa: BLE001 - a path trimmed away whole is gone
                    pass
            out = (res, [d for d in left if d])
        else:
            out = s.call("engine.execute", {"command": command, "params": {"ids": ids, **params}})
    finally:
        s.ex("file.close", index=r["index"])
    if len(_CACHE) > 512:
        _CACHE.clear()
    _CACHE[k] = out
    return out


def tangent_circles(a, b, c=None, *, radius: float | None = None) -> list:
    """The circles touching every shape: two shapes and ``radius``, or three shapes (radius ``None``: the problem
    of Apollonius, eight circles for three separate circles). A circle touches a shape when it meets its outline
    without crossing it, tangent at a smooth point and through a corner. Returns ``[(cx, cy, r), …]`` by radius,
    then top to bottom; an empty list when none touches them all."""
    objs = (a, b) if c is None else (a, b, c)
    if (c is None) == (radius is None):
        raise ValueError("tangent_circles: give two shapes and a radius, or three shapes and no radius")
    params = {"radius": float(radius)} if radius is not None else {}
    try:
        res = _run("data", objs, "path.tangentCircle", **params)
    except Exception as e:  # noqa: BLE001 - the engine says why there is none
        if "no circle touches" in str(e):
            return []
        raise
    return [tuple(float(v) for v in c) for c in res.get("circles", [])]


def common_tangents(a, b, kind: str = "all") -> list:
    """The common tangents of two convex closed shapes (an ellipse, a circle, any convex Bézier path):
    ``kind`` ``"external"`` (both on one side), ``"internal"`` (crossing between them) or ``"all"``. Returns
    :class:`BiTangent` s, each from where it touches ``a`` to where it touches ``b``; separate shapes have four,
    overlapping ones two, nested ones none."""
    if kind not in ("all", "external", "internal"):
        raise ValueError(f"common_tangents: kind is 'all', 'external' or 'internal', not {kind!r}")
    res = _run("data", (a, b), "path.commonTangents", tangents=kind)
    lines, ext = res.get("lines", []), int(res.get("external", 0))
    return [BiTangent("external" if i < ext else "internal", (l[0], l[1]), (l[2], l[3])) for i, l in enumerate(lines)]


def crossings(*drawings, self_crossings: bool = True) -> list:
    """The points where the drawings' curves cross one another (and, with ``self_crossings``, themselves), found
    on the exact curves: ``[(x, y), …]``, each crossing once."""
    if not drawings:
        raise ValueError("crossings needs at least one drawing")
    res = _run("data", drawings, "path.crossings", self=bool(self_crossings))
    return [(float(x), float(y)) for x, y in res.get("points", [])]


def trim_at_crossings(*drawings, at=None, rect=None, points=None, tolerance: float = 3.0) -> list:
    """What is left of the drawings' curves once stretches between crossings are removed: the stretch nearest
    ``at = (x, y)``, every stretch a rectangle ``rect = (x, y, w, h)`` touches, or every stretch the polyline
    ``points`` crosses. Returns SVG path data, one string per path left (``sx.path(d)`` draws one)."""
    given = [v is not None for v in (at, rect, points)]
    if sum(given) != 1:
        raise ValueError("trim_at_crossings: give exactly one of at=, rect= and points=")
    if at is not None:
        params = {"at": [float(at[0]), float(at[1])], "tolerance": float(tolerance)}
    elif rect is not None:
        params = {"rect": [float(v) for v in rect]}
    else:
        params = {"points": [[float(x), float(y)] for x, y in points]}
    return _run("nodes", drawings, "path.trimAtCrossings", **params)[1]


def path_data(d: str, **look):
    """Draw SVG path data ``d`` (as :func:`trim_at_crossings` returns it); the look as for ``sx.poly``
    (``fill=``, ``stroke=``, ``width=``, ``dash=``…)."""
    if not d:
        return None
    return _draw.session().queue("path.create", d=d, appearance=_draw._look(**look))
