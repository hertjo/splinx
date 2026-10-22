"""Boolean operations on drawings (union, intersection, difference, exclusion), worked out exactly by the
engine's Pathfinder on a headless engine of its own (shared, started on first use; results cached by content).

    a = lambda: sx.circle(60, 60, 40)
    b = lambda: sx.rect(60, 30, 70, 60)
    lens = sx.intersection(a, b, fill="#3B5BDB")     # a drawing function
    sx.add(sx.difference(a, b, fill="#6B67EE"), lens)
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..client import SplinxError
from ..anim.morphs import Drawing, capture, path_d

__all__ = ["union", "intersection", "difference", "exclusion", "boolean"]

_OPS = {"union": "object.pathfinder.unite", "intersection": "object.pathfinder.intersect",
        "difference": "object.pathfinder.minusFront", "exclusion": "object.pathfinder.exclude"}
_ENGINE: list = []
_CACHE: dict = {}


def _engine():
    if not _ENGINE:
        from ..client import Session
        s = Session()
        s.sources = False
        _ENGINE.append(s)
    return _ENGINE[0]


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
    """The path data of ``op`` (``"union"``, ``"intersection"``, ``"difference"``: the first minus the rest,
    ``"exclusion"``) over drawings (each drawing's shapes taken together)."""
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


def _drawing(op, objs, look):
    def draw():
        d = boolean(op, *objs)
        if d:
            ap = _draw._look(**look)
            from ..anim.morphs import parse_path
            subs = parse_path(d)
            if subs:
                _draw._record_paths([np.concatenate([s[:, 0], s[-1:, 3]]) for s, _ in subs], ap)
            _draw.session().queue("path.create", d=d, closed=True, appearance=ap)
    draw.__name__ = op
    return draw


def union(*objs, **look):
    """A drawing function of the union of drawings (look: ``fill=``, ``stroke=``…)."""
    return _drawing("union", objs, look)


def intersection(*objs, **look):
    """A drawing function of what the drawings have in common."""
    return _drawing("intersection", objs, look)


def difference(*objs, **look):
    """A drawing function of the first drawing with the others taken away."""
    return _drawing("difference", objs, look)


def exclusion(*objs, **look):
    """A drawing function of where an odd number of the drawings overlap."""
    return _drawing("exclusion", objs, look)
