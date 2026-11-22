"""Clips: an animation packed into a symbol, placed many times, each instance on a clock of its own.

A clip is reused motion: a pulse, a ticking icon, a packet that hops along a wire. :func:`make` turns objects and
their keys and expressions into a clip (a symbol with an animation of its own) and leaves one instance where they
were; :func:`place` adds more; :func:`clock` says when each instance plays, how fast, whether it loops, or along
which time curve:

    from splinx import draw as sx
    from splinx.anim import clips, keys

    with sx.doc("ripple", 300, 120):
        dot = sx.circle(60, 60, 8, fill="#3B5BDB")
        keys.key(dot, "scale", 0, 1, ease="out")
        keys.key(dot, "scale", 1, 3)
        keys.key(dot, "opacity", 0, 100)
        keys.key(dot, "opacity", 1, 0)
        first = clips.make(dot, "Pulse")
        for k in (1, 2):
            clips.clock(clips.place("Pulse", 60, 60), offset=k / 3, loop=True)
        clips.clock(first, loop=True)

A clip can expose **controls**: :func:`control` names a property of an object inside it (a title's text, a bar's
colour, whether an icon shows), :func:`set_values` gives each instance its own values, and ``keys.key(instance,
"control:Title", t, value)`` keys them:

    third = clips.make([bar, label], "Lower Third")
    clips.control("Lower Third", "Title", "Label", "text")
    clips.control("Lower Third", "Colour", "Bar", "fill")
    clips.set_values(clips.place("Lower Third", 200, 140), {"Title": "Ada Lovelace", "Colour": "#E8590C"})

The engine commands are ``anim.clip.make``, ``anim.clip.clock``, ``anim.clip.timeAt``, ``anim.clip.control``,
``anim.clip.controls``, ``anim.clip.set`` and ``symbol.place``.
"""
from __future__ import annotations

__all__ = ["make", "place", "clock", "time_at", "control", "remove_control", "controls", "set_values"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def make(objs, name: str | None = None) -> int:
    """Turn ``objs`` and their animation into a clip called ``name`` (``anim.clip.make``): their keys and expressions
    move into the clip, and one instance takes their place. Returns the instance's id."""
    p = {"ids": _ids(objs)}
    if name:
        p["name"] = name
    return _session().ex("anim.clip.make", **p)["id"]


def place(name: str, x: float | None = None, y: float | None = None) -> int:
    """Another instance of clip ``name``, centred at ``(x, y)`` (``symbol.place``). Returns its id."""
    p = {"name": name, **{k: v for k, v in (("x", x), ("y", y)) if v is not None}}
    return _session().ex("symbol.place", **p)["id"]


def clock(instance, offset: float | None = None, rate: float | None = None, loop: bool | None = None,
          remap: list | None = None) -> dict:
    """When ``instance`` plays its clip (``anim.clip.clock``): it starts at ``offset`` seconds, runs ``rate`` times as
    fast (negative: backwards), loops or holds at its ends; ``remap``, a list of ``(time, clip time)`` points, gives
    the clip time directly (interpolated linearly, held outside). Returns ``{set}``."""
    p = {k: v for k, v in (("offset", offset), ("rate", rate), ("loop", loop)) if v is not None}
    if remap is not None:
        p["remap"] = [list(q) for q in remap]
    return _session().ex("anim.clip.clock", ids=_ids(instance), **p)


def time_at(instance, t: float) -> float:
    """Where ``instance``'s clip is at document time ``t`` (``anim.clip.timeAt``)."""
    return _session().ex("anim.clip.timeAt", id=_ids(instance)[0], t=t)["time"]


def _clip(clip) -> dict:
    """``symbol`` for a clip's name, ``ids`` for an instance."""
    return {"symbol": clip} if isinstance(clip, str) else {"ids": _ids(clip)}


def control(clip, name: str, target, prop: str) -> list:
    """Expose ``prop`` of the object ``target`` inside ``clip`` (its name, or an instance) as the control ``name``
    (``anim.clip.control``). ``target`` is the object's name or id inside the clip; ``prop`` is ``text``, ``fill``,
    ``stroke``, ``opacity``, ``x``, ``y``, ``rotation``, ``scale``, ``strokeWidth``, ``effect:<id>:<param>``, … or
    ``shown`` (a checkbox). Its default is the object's own value. Returns the clip's controls."""
    if not isinstance(target, str):
        target = _ids(target)[0]
    return _session().ex("anim.clip.control", name=name, target=target, prop=prop, **_clip(clip))["controls"]


def remove_control(clip, name: str) -> list:
    """Take control ``name`` off ``clip`` (``anim.clip.control`` with ``remove``). Returns the clip's controls."""
    return _session().ex("anim.clip.control", name=name, remove=True, **_clip(clip))["controls"]


def controls(clip) -> dict:
    """``clip``'s controls (``anim.clip.controls``): ``{symbol, controls: [{name, kind, prop, target, default,
    value}], parts: [{id, name, kind}]}``; ``value`` is the instance's own when ``clip`` is an instance."""
    p = {"symbol": clip} if isinstance(clip, str) else {"id": _ids(clip)[0]}
    return _session().ex("anim.clip.controls", **p)


def set_values(instances, values: dict) -> dict:
    """Give ``instances`` their own control values (``anim.clip.set``): ``{"Title": "Ada", "Colour": "#E8590C",
    "Show bar": False}``; ``None`` goes back to the clip's default. Returns ``{set}``."""
    return _session().ex("anim.clip.set", ids=_ids(instances), values=values)
