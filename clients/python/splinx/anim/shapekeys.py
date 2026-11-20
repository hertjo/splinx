"""Shape keys: a path's outline keyed at times, morphing from one key to the next; animated masks the same way.

A shape key holds a whole outline. Between two keys the engine puts the outlines in correspondence once (it gives
both the same number of anchors and finds which anchor becomes which) and blends them on every frame, so a blob
can become a star, a clip group's clipping path can open like an iris, and an opacity mask can sweep across what
it reveals:

    from splinx import draw as sx
    from splinx.anim import shapekeys

    with sx.doc("blob-to-star", 300, 200):
        blob = sx.circle(150, 100, 60, fill="#3B5BDB", stroke=None)
        shapekeys.key(blob, 0, ease="smooth")                    # its own outline at 0 s
        shapekeys.key(blob, 2, "M150 30 L168 76 L216 78 L178 108 L191 156 L150 129 "
                               "L109 156 L122 108 L84 78 L132 76 Z")  # a star at 2 s

Outlines are SVG path data in document coordinates (or another object's outline, ``from_=``); the object's x, y,
rotation and scale keys move the morphing outline as they move any object. The engine commands are
``anim.setKey`` with ``prop="path"`` or ``"maskPath"``, ``anim.morphOptions`` and ``anim.morph``.
"""
from __future__ import annotations

__all__ = ["key", "mask_key", "morph_to", "options", "match"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def _id(obj) -> int:
    return obj.id if hasattr(obj, "id") else int(obj)


def _key(prop: str, obj, t: float, d, from_, ease) -> dict:
    p = {"ids": _ids(obj), "prop": prop, "t": t}
    if d is not None:
        p["value"] = d
    if from_ is not None:
        p["from"] = _id(from_)
    if ease is not None:
        p["ease"] = ease
    return _session().ex("anim.setKey", **p)


def key(obj, t: float, d: str | None = None, from_=None, ease: str | None = None) -> dict:
    """Key the outline of ``obj`` (a path, compound path or clip group: its clipping path) at ``t`` seconds.

    ``d`` is SVG path data in document coordinates; ``from_`` (an object or id) takes that object's outline instead;
    with neither, the object's own outline there now. ``ease`` shapes the way to the next key (``"linear"``,
    ``"smooth"``, ``"in"``, ``"out"``, ``"hold"``, ``"cubic-bezier(…)"``). Returns ``{keys, ids}`` (``ids``: the
    paths keyed, a clip group's clipping path in its place)."""
    return _key("path", obj, t, d, from_, ease)


def mask_key(obj, t: float, d: str | None = None, from_=None, ease: str | None = None) -> dict:
    """Key the outline of the path in ``obj``'s opacity mask at ``t`` seconds; arguments as :func:`key`."""
    return _key("maskPath", obj, t, d, from_, ease)


def morph_to(obj, target, t0: float, t1: float, ease: str = "smooth", remove: bool = True) -> dict:
    """Morph ``obj`` into the outline of ``target`` between ``t0`` and ``t1`` seconds: a key of ``obj``'s own
    outline at ``t0`` and one of ``target``'s at ``t1``. ``remove`` deletes ``target`` afterwards (it was only drawn
    to give the shape). Returns ``{keys}``."""
    key(obj, t0, ease=ease)
    r = key(obj, t1, from_=target)
    if remove:
        _session().ex("edit.clear", ids=_ids(target))
    return {"keys": 2 * len(r.get("ids", []))}


def options(obj, mask: bool = False, **opts) -> dict:
    """How ``obj``'s shape keys (``mask=True``: its mask shape keys) morph (``anim.morphOptions``).

    ``linear=True`` moves every anchor on a straight line; by default (``linear=False``) a shape that turns as it
    changes turns instead of collapsing through its centre, as strongly as ``bend`` (0–100, 50) says.
    ``first_vertex=True`` makes the first anchors match as drawn instead of searching the best match;
    ``quality`` (0–100) adds a shape-context term to the matching; ``spacing`` (pt, 15) is how far apart the anchors
    added to both outlines are; ``polyline=True`` resamples both as polygons; ``reset=True`` restores the defaults.
    Without options, returns the current ones."""
    names = {"first_vertex": "firstVertex"}
    p = {"ids": _ids(obj), "prop": "maskPath" if mask else "path"}
    p.update({names.get(k, k): v for k, v in opts.items()})
    return _session().ex("anim.morphOptions", **p)


def match(a, b, at=None, **opts) -> dict:
    """Put two outlines (objects, ids or SVG path data) in correspondence as shape keys do, without changing the
    document (``anim.morph``).

    Returns ``{from, to, anchors, crossings}``: both outlines with matching anchors (SVG path data), how many
    anchors they have and how many pairs of anchor paths cross (0 is a clean match); with ``at`` (a share of the
    way, or a list of them) also ``shapes``, the in-betweens. Options as :func:`options`."""
    names = {"first_vertex": "firstVertex"}
    side = lambda x: x if isinstance(x, str) else _id(x)  # noqa: E731
    p = {"from": side(a), "to": side(b)}
    if at is not None:
        p["at"] = list(at) if isinstance(at, (list, tuple)) else at
    p.update({names.get(k, k): v for k, v in opts.items()})
    return _session().ex("anim.morph", **p)
