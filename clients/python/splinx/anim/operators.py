"""Shape operators on a document's paths, animated with keys and expressions: Trim Paths draws a path on.

Trim Paths keeps the part of a path between two fractions of its length. Keyed from nothing to everything it draws
the path on, the way a hand would; with a fixed window and a turning ``offset`` it sends a stretch of line round a
loop:

    import math
    from splinx import draw as sx
    from splinx.anim import operators

    with sx.doc("draw-on", 300, 160):
        wave = sx.poly([(20 + 2.6 * k, 80 - 40 * math.sin(k / 16)) for k in range(101)], stroke="#3B5BDB", width=3)
        operators.draw_on(wave, 0, 2)                  # drawn on over the first two seconds

The other live effects (Pucker & Bloat, Twist, Zig Zag, Roughen, Offset Path, Round Corners) animate the same way:
key their numbers with ``keys.key(obj, "effect:<id>:<param>", t, value)`` or give them an expression.
"""
from __future__ import annotations

__all__ = ["trim", "draw_on"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def trim(obj, start: float = 0.0, end: float = 100.0, offset: float = 0.0, mode: str = "each") -> dict:
    """Give ``obj`` (an object, id or list) a Trim Path live effect (``effect.apply`` of ``path.trim``): it shows the
    part of its path from ``start`` to ``end`` percent of its length, the window turned by ``offset`` degrees
    (360 is once round). ``mode="sequence"`` treats a compound path's subpaths as one route, one after another;
    ``"each"`` trims them all alike. Its numbers animate as ``effect:path.trim:start``, ``…:end`` and
    ``…:offset``."""
    return _session().ex("effect.apply", effect="path.trim", ids=_ids(obj),
                         params={"start": start, "end": end, "offset": offset, "mode": mode})


def draw_on(obj, t0: float, t1: float, ease: str = "smooth", mode: str = "each") -> dict:
    """Draw ``obj`` on between ``t0`` and ``t1`` seconds: a Trim Path whose ``end`` is keyed from 0 to 100 %, with
    ``ease`` on the way (``"linear"`` for an even pen). Returns the keys set, ``{keys}``."""
    s = _session()
    ids = _ids(obj)
    s.ex("effect.apply", effect="path.trim", ids=ids, params={"end": 0, "mode": mode})
    s.ex("anim.setKey", ids=ids, prop="effect:path.trim:end", t=t0, value=0, ease=ease)
    return s.ex("anim.setKey", ids=ids, prop="effect:path.trim:end", t=t1, value=100)
