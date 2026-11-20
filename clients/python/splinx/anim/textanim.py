"""Text animators: letters, words or lines of a text moved, turned, scaled and faded one by one.

:func:`animate` gives a text object an animator (the live effect Effect › Type › Animate Text…): a selector chooses
how much of each letter, word or line, and the chosen units get the animator's change (a move, a turn, a scale, a
fade) in proportion. Keying the selector's ``offset`` sends a wave through the text; keying ``end`` types it on:

    from splinx import draw as sx
    from splinx.anim import textanim

    with sx.doc("type-on", 360, 120):
        title = sx.session().ex("text.create", x=20, y=70, text="Gradient descent", size=36)["id"]
        textanim.animate(title, end=0, shape="rampDown", opacity=0, y=12)   # letters wait below, transparent
        textanim.key(title, "end", 0, 0, ease="linear")
        textanim.key(title, "end", 2, 100)                                # …and rise into place one by one

Several animators stack on one text; keys and expressions reach the last one. The engine command is
``effect.apply {effect: "type.animate"}``; its numbers animate as ``effect:type.animate:/<name>``.
"""
from __future__ import annotations

__all__ = ["animate", "key", "expression", "SHAPES", "UNITS"]

#: The range selector's profiles.
SHAPES = ("square", "rampUp", "rampDown", "triangle", "round", "smooth")
#: What a selector counts.
UNITS = ("characters", "charactersExcludingSpaces", "words", "lines")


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


def animate(text, based: str = "characters", wiggly: bool = False, **params) -> dict:
    """Give ``text`` (a text object, id or list) one more animator. ``based`` is what is counted (:data:`UNITS`);
    the range is ``start``, ``end``, ``offset`` (percent), ``shape`` (:data:`SHAPES`), ``smoothness``,
    ``ease_high``, ``ease_low``, ``amount``, ``order="random"`` with ``seed``; ``wiggly=True`` chooses by smooth
    noise instead (``min_amount``, ``max_amount``, ``per_second``, ``correlation``), its time following the
    timeline. The change at full selection: ``x``, ``y`` (pt), ``rotation`` (degrees), ``scale`` and ``opacity``
    (percent)."""
    p = {"based": based, "selector": "wiggly" if wiggly else "range", **{_camel(k): v for k, v in params.items()}}
    s = _session()
    ids = _ids(text)
    r = s.ex("effect.apply", effect="type.animate", ids=ids, params=p)
    if wiggly:
        s.ex("anim.setExpression", ids=ids, prop="effect:type.animate:/time", expr="t")
    return r


def key(text, name: str, t: float, value: float | None = None, ease: str | None = None) -> dict:
    """A key on the last animator's number ``name`` (``end``, ``offset``, ``y``…) at ``t`` seconds."""
    p = {"ids": _ids(text), "prop": "effect:type.animate:/" + _camel(name), "t": t}
    if value is not None:
        p["value"] = value
    if ease is not None:
        p["ease"] = ease
    return _session().ex("anim.setKey", **p)


def expression(text, name: str, expr: str | None) -> dict:
    """An expression for the last animator's number ``name``: ``"linear(t, 0, 2, -100, 100)"`` on offset sweeps a
    wave through the text in two seconds; ``None`` removes it."""
    return _session().ex("anim.setExpression", ids=_ids(text), prop="effect:type.animate:/" + _camel(name), expr=expr)
