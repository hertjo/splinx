"""Repeaters: one drawing repeated in a ring, a grid or a trail of steps, with every number of the arrangement
animatable.

A repeat is a live object (Object › Repeat): the source art plus an arrangement, redrawn whenever either changes.
:func:`radial`, :func:`grid` and :func:`step` make one from objects; :func:`options` changes it; :func:`key` and
:func:`expression` animate its numbers on the Timeline. A step repeat makes each copy the one before it moved,
turned and scaled, so a turn and a shrink draw a spiral; its ``offset`` slides the copies along by fractions of a
step, and the copies fade from ``start_opacity`` to ``end_opacity``:

    from splinx import draw as sx
    from splinx.anim import repeaters

    with sx.doc("loader", 200, 200):
        dot = sx.circle(100, 50, 9, fill="#3B5BDB")
        ring = repeaters.radial(dot, 8, radius=50)
        repeaters.options(ring, end_opacity=15)
        repeaters.expression(ring, "offset", "floor(t * 8)")   # hop one place every eighth of a second

The engine commands are ``object.repeat.radial``, ``object.repeat.grid``, ``object.repeat.step``,
``object.repeat.options`` and ``anim.setKey`` / ``anim.setExpression`` with the property ``repeat:<name>``.
"""
from __future__ import annotations

__all__ = ["radial", "grid", "step", "options", "key", "expression", "NAMES"]

#: The numbers each arrangement has, as :func:`key`, :func:`expression` and :func:`options` name them (every
#: arrangement but mirror also has ``startOpacity`` and ``endOpacity``, in percent).
NAMES = {
    "radial": ("instances", "radius", "startAngle", "endAngle", "offset"),
    "grid": ("hSpacing", "vSpacing", "rows", "cols"),
    "mirror": ("angle",),
    "step": ("copies", "offset", "dx", "dy", "rotate", "scale"),
}


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def _camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def _make(cmd: str, objs, **p) -> int:
    return _session().ex(cmd, ids=_ids(objs), **{k: v for k, v in p.items() if v is not None})["id"]


def radial(objs, instances: int = 8, radius: float | None = None) -> int:
    """``objs`` repeated ``instances`` times round a centre ``radius`` from their own (``object.repeat.radial``).
    Returns the repeat's id."""
    return _make("object.repeat.radial", objs, instances=instances, radius=radius)


def grid(objs, rows: int = 3, cols: int = 3, h_spacing: float | None = None, v_spacing: float | None = None) -> int:
    """``objs`` repeated on a grid of ``rows`` × ``cols``, ``h_spacing`` and ``v_spacing`` apart
    (``object.repeat.grid``). Returns the repeat's id."""
    return _make("object.repeat.grid", objs, rows=rows, cols=cols, hSpacing=h_spacing, vSpacing=v_spacing)


def step(objs, copies: float = 5, dx: float | None = None, dy: float | None = None, rotate: float = 0,
         scale: float = 1) -> int:
    """``copies`` copies of ``objs``, each the one before moved by ``(dx, dy)``, turned by ``rotate`` degrees
    (counter-clockwise) and scaled by ``scale`` about its centre (``object.repeat.step``). A fractional ``copies``
    fades the last one in. Returns the repeat's id."""
    return _make("object.repeat.step", objs, copies=copies, dx=dx, dy=dy, rotate=rotate, scale=scale)


def options(rep, **opts) -> None:
    """Set the selected arrangement's options (``object.repeat.options``); names in snake_case or camelCase:
    ``offset``, ``copies``, ``start_opacity``, ``end_opacity``, ``radius``, ``rows``, ``reverse_overlap``…"""
    s = _session()
    s.ex("select.set", ids=_ids(rep))
    s.ex("object.repeat.options", **{_camel(k): v for k, v in opts.items()})


def key(rep, name: str, t: float, value: float | None = None, ease: str | None = None) -> dict:
    """A key on the repeat's number ``name`` (``offset``, ``copies``, ``end_opacity``…) at ``t`` seconds
    (``anim.setKey`` with ``repeat:<name>``); without ``value``, the number it has now."""
    p = {"ids": _ids(rep), "prop": "repeat:" + _camel(name), "t": t}
    if value is not None:
        p["value"] = value
    if ease is not None:
        p["ease"] = ease
    return _session().ex("anim.setKey", **p)


def expression(rep, name: str, expr: str | None) -> dict:
    """An expression for the repeat's number ``name`` (``anim.setExpression``): ``"floor(t * 8)"`` hops the offset
    eight times a second, ``"2 * t"`` slides it smoothly; ``None`` removes it."""
    return _session().ex("anim.setExpression", ids=_ids(rep), prop="repeat:" + _camel(name), expr=expr)
