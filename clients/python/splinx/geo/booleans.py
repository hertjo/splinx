"""Exact boolean operations on drawings, namely union, intersection, difference and exclusion.

Each operation combines the shapes that drawing functions draw and returns a new drawing function, so the result
follows its operands from frame to frame and can be morphed, traced or magnified like any shape. The path
operations are worked out exactly by a headless engine of their own (shared, started on first use; results cached
by content).

    a = lambda: sx.circle(60, 60, 40)
    b = lambda: sx.rect(60, 30, 70, 60)
    lens = sx.intersection(a, b, fill="#1EAAF3")     # a drawing function (a Boolean)
    sx.add(sx.difference(a, b, fill="#6B67EE"), lens)

Operands are drawing functions, Drawings or other Booleans; a result is worked out again whenever what its operands
draw changes (operands reading values follow them, frame by frame), and is drawn in the first operand's look unless
``fill=`` / ``stroke=`` … say otherwise. Results are shapes like any other: ``sx.Transform(union, lens)`` morphs one
into the other, ``sx.Write`` / ``sx.Create`` trace them, an inset magnifies them.
"""
from __future__ import annotations

import os

import numpy as np

from .. import draw as _draw
from ..client import SplinxError
from ..anim.morphs import Drawing, capture, path_d

__all__ = ["union", "intersection", "difference", "exclusion", "boolean", "Boolean", "Union", "Intersection",
           "Difference", "Exclusion"]

_OPS = {"union": "object.pathfinder.unite", "intersection": "object.pathfinder.intersect",
        "difference": "object.pathfinder.minusFront", "exclusion": "object.pathfinder.exclude"}
_ENGINE: list = []
_CACHE: dict = {}


def _engine():
    """The headless engine doing the operations (one per process: a forked export worker starts its own, so
    workers never share one pipe)."""
    pid = os.getpid()
    if not _ENGINE or _ENGINE[0][0] != pid:
        from ..client import Session
        s = Session()
        s.sources = False
        _ENGINE[:] = [(pid, s)]
    return _ENGINE[0][1]


def _node_d(node) -> str:
    """SVG path data of an engine object (path, compound path or group) from its JSON."""
    kind = node.get("kind", {})
    if "path" in kind:
        out = []
        for sp in kind["path"].get("subpaths", []):
            A = sp.get("anchors", [])
            if not A:
                continue
            parts = [f"M{A[0]['p'][0]:.3f},{A[0]['p'][1]:.3f}"]
            pairs = list(zip(A, A[1:])) + ([(A[-1], A[0])] if sp.get("closed") else [])
            for a, b in pairs:
                c1, c2 = a.get("out", a["p"]), b.get("in", b["p"])
                parts.append(f"C{c1[0]:.3f},{c1[1]:.3f} {c2[0]:.3f},{c2[1]:.3f} {b['p'][0]:.3f},{b['p'][1]:.3f}")
            if sp.get("closed"):
                parts.append("Z")
            out.append(" ".join(parts))
        return " ".join(out)
    # compound paths and groups: their children
    return " ".join(_node_d(c) for c in kind.get("children", []))


def _object_d(obj) -> str:
    d = obj if isinstance(obj, Drawing) else capture(obj)
    return path_d([sc for it in d.items for sc in it.subs])


def boolean(op: str, *objs) -> str:
    """The path data of a boolean operation over drawings, each drawing's shapes taken together.

    ``op`` is ``"union"``, ``"intersection"``, ``"difference"`` (the first minus the rest) or ``"exclusion"``."""
    if op not in _OPS:
        raise ValueError(f"boolean: one of {', '.join(_OPS)}, not {op!r}")
    if len(objs) < 2:
        raise ValueError(f"{op} needs at least two drawings")
    ds = [_object_d(o) for o in objs]
    key = (op, tuple(ds))
    if key in _CACHE:
        return _CACHE[key]
    s = _engine()
    r = s.ex("file.new", width=100, height=100)
    try:
        ids = []
        for d in ds:
            if d:
                ids.append(s.ex("path.create", d=d, closed=True)["id"])
        # (Minus Front takes the front ones away from the back one: created first, the first drawing is at the back.)
        s.ex("select.set", ids=ids)
        try:
            res = s.ex(_OPS[op]) if len(ids) >= 2 else {"ids": ids}
        except SplinxError as e:
            if "empty result" not in str(e):
                raise
            res = {"ids": []}  # nothing in common (or nothing left): an empty drawing
        out = " ".join(_node_d(s.ex("document.node", id=i)) for i in (res or {}).get("ids", []))
    finally:
        s.ex("file.close", index=r["index"])
    if len(_CACHE) > 512:
        _CACHE.clear()
    _CACHE[key] = out
    return out


def _first_look(obj) -> dict:
    """The look (as ``sx`` keywords) of the first shape an operand draws."""
    items = (obj if isinstance(obj, Drawing) else capture(obj)).items
    if not items:
        return {}
    lk = items[0].look
    out = {"fill": lk.get("fill"), "stroke": lk.get("stroke")}
    if lk.get("stroke"):
        out.update(width=lk.get("width", 1.0), dash=lk.get("dash"), cap=lk.get("cap") or "butt")
    if lk.get("opacity", 100) not in (None, 100):
        out["opacity"] = lk["opacity"]
    return out


class Boolean:
    """The result of a boolean operation as a drawing function, worked out again whenever its operands change.

    Calling it draws the result, worked out by the engine for what the operands draw at that moment and cached by
    content. ``look``: ``fill=``, ``stroke=``, ``width=``…;
    none given: the first operand's look. :meth:`d` its path data, :meth:`drawing` a Drawing, :meth:`bbox`."""

    def __init__(self, op: str, objs, look: dict):
        if op not in _OPS:
            raise ValueError(f"boolean: one of {', '.join(_OPS)}, not {op!r}")
        self.op, self.objs, self.look = op, tuple(objs), dict(look)
        self.__name__ = op

    def d(self) -> str:
        return boolean(self.op, *self.objs)

    def drawing(self) -> Drawing:
        return capture(self)

    def bbox(self) -> tuple:
        return self.drawing().bbox()

    def __call__(self):
        d = self.d()
        if not d:
            return None
        ap = _draw._look(**(self.look or _first_look(self.objs[0])))
        from ..anim.morphs import parse_path
        subs = parse_path(d)
        if subs:
            _draw._record_paths([np.concatenate([s[:, 0], s[-1:, 3]]) for s, _ in subs], ap)
        return _draw.session().queue("path.create", d=d, closed=True, appearance=ap)

    def __repr__(self):
        return f"{type(self).__name__}({self.op}, {len(self.objs)} operands)"


def _drawing(op, objs, look):
    return Boolean(op, objs, look)


def union(*objs, **look) -> Boolean:
    """The union of drawings, as a drawing function.

    The look (``fill=``, ``stroke=``…) defaults to that of the first drawing."""
    return _drawing("union", objs, look)


def intersection(*objs, **look) -> Boolean:
    """What the drawings have in common, as a drawing function."""
    return _drawing("intersection", objs, look)


def difference(*objs, **look) -> Boolean:
    """The first drawing with the others taken away, as a drawing function."""
    return _drawing("difference", objs, look)


def exclusion(*objs, **look) -> Boolean:
    """Where an odd number of the drawings overlap, as a drawing function."""
    return _drawing("exclusion", objs, look)


# the familiar capitalised names
Union, Intersection, Difference, Exclusion = union, intersection, difference, exclusion
