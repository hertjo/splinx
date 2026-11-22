"""Parenting, null objects and live paths: objects that follow other objects' animation, or a path.

A child moves, turns and scales with its parent's animation (and its parent's parent's), after its own. A null
object is an invisible point that exists to be a parent: turn it and its children swing round it. :func:`follow`
sends an object along a path and keeps it bound there: editing or animating the path moves it, and its distance
along (the property ``along``, in percent) can be eased or driven by an expression.

    from splinx import draw as sx
    from splinx.anim import keys, rig

    with sx.doc("orbit", 300, 200):
        sun = sx.circle(150, 100, 14, fill="#E8590C")
        planet = sx.circle(230, 100, 8, fill="#3B5BDB")
        pivot = rig.null(150, 100)                     # at the sun's centre
        rig.parent(planet, pivot)
        keys.expression(pivot, "rotation", "90 * t")   # once round every 4 s

The engine commands are ``anim.parent``, ``anim.null``, ``anim.followPath`` and ``anim.boundsAt``.
"""
from __future__ import annotations

__all__ = ["parent", "null", "follow", "unfollow", "bounds_at", "anchor", "camera_key", "camera_fit", "camera_depth", "camera_at",
           "camera_remove"]


def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def parent(child, to) -> dict:
    """Make ``child`` (an object, id or list) follow ``to`` (``anim.parent``); ``to=None`` makes it follow nothing.
    A parent that would close a circle, or that already contains the child, is refused. Returns ``{set}`` or
    ``{cleared}``."""
    target = None if to is None else _ids(to)[0]
    return _session().ex("anim.parent", ids=_ids(child), parent=target)


def null(x: float | None = None, y: float | None = None, name: str | None = None, children=None) -> int:
    """A null object at ``(x, y)`` (``anim.null``): an invisible point, never rendered or exported, to be a parent.
    ``children`` (objects or ids) follow it at once. Returns its id."""
    s = _session()
    p = {k: v for k, v in (("x", x), ("y", y), ("name", name)) if v is not None}
    nid = s.ex("anim.null", **p)["id"]
    if children is not None:
        s.ex("anim.parent", ids=_ids(children), parent=nid)
    return nid


def follow(obj, path, start: float = 0, end: float | None = None, orient: bool = False, bake: bool = False) -> dict:
    """Send ``obj`` (an object, id or list) along ``path`` from ``start`` to ``end`` seconds (the timeline's end by
    default) at an even speed (``anim.followPath``). Live: the objects stay on the path as it changes, and their
    ``along`` (0 to 100 % of the path's length) takes keys and expressions; ``orient`` turns them to face the way the path goes (their right side, as drawn, forward).
    ``bake=True`` writes position (and rotation) keys instead. Returns ``{live, keys}``."""
    p = {"ids": _ids(obj), "path": _ids(path)[0], "from": start, "orient": orient, "bake": bake}
    if end is not None:
        p["to"] = end
    return _session().ex("anim.followPath", **p)


def unfollow(obj) -> dict:
    """``obj`` stops following its path (``anim.followPath {stop: true}``); it goes back to where it is drawn.
    Returns ``{stopped}``."""
    return _session().ex("anim.followPath", ids=_ids(obj), stop=True)


def bounds_at(obj, t: float) -> dict:
    """``obj``'s bounds as the frame at ``t`` draws it, with its keys, expressions and parents applied
    (``anim.boundsAt``): ``{x, y, width, height, center: [x, y]}``. A member of a 3D scene is measured where the
    scene's camera draws it at ``t`` (and ``scene`` names the scene)."""
    return _session().ex("anim.boundsAt", id=_ids(obj)[0], t=t)


def anchor(obj, at: str | None = None, x: float | None = None, y: float | None = None, dx: float | None = None,
           dy: float | None = None, remove: bool = False, t: float | None = None, keep: bool = True) -> dict:
    """Set the point ``obj`` (an object, id or list) turns and scales about when animated (``object.anchor``): ``at``
    a point of its bounds (``"bottom"`` for a bar that grows from its baseline, ``"left"``, ``"topRight"``…), or the
    page point ``x``, ``y``, or ``dx``, ``dy`` points from its centre; ``remove=True`` goes back to the centre. The
    anchor animates as ``"anchorX"`` and ``"anchorY"`` (points from the centre). Moved while the object is turned or
    scaled at ``t`` (0), it stays where it is drawn then: its position takes up the difference (``keep=False`` moves
    it instead). Returns ``{anchored, anchor}``."""
    p = {k: v for k, v in (("at", at), ("x", x), ("y", y), ("dx", dx), ("dy", dy), ("t", t)) if v is not None}
    if remove:
        p["remove"] = True
    if not keep:
        p["keep"] = False
    return _session().ex("object.anchor", ids=_ids(obj), **p)


def camera_key(t: float, x: float | None = None, y: float | None = None, zoom: float | None = None,
               rotation: float | None = None, ease: str | None = None) -> dict:
    """Key the document camera at ``t`` (``anim.camera.key``; made first when there is none): the page point at the
    frame's centre ``(x, y)``, ``zoom`` (1: the artboard as drawn, 2: twice as close) and ``rotation`` (degrees);
    left out, each keeps what it is at ``t``. Rendered frames and exports look through it. Returns
    ``{t, center, zoom, rotation}``."""
    p = {"t": t}
    for k, v in (("x", x), ("y", y), ("zoom", zoom), ("rotation", rotation), ("ease", ease)):
        if v is not None:
            p[k] = v
    return _session().ex("anim.camera.key", **p)


def camera_fit(objs, t: float, margin: float = 0.08, ease: str | None = None) -> dict:
    """Key the document camera at ``t`` so ``objs`` fill its frame (``anim.camera.fit``), ``margin`` of it left round
    them. Returns ``{t, center, zoom}``."""
    p = {"ids": _ids(objs), "t": t, "margin": margin}
    if ease is not None:
        p["ease"] = ease
    return _session().ex("anim.camera.fit", **p)


def camera_depth(objs, depth: float | None = None, attached: bool | None = None) -> dict:
    """Place objects (a group with its contents) for the document camera (``anim.camera.depth``): ``depth`` points behind the page
    (they move less as the camera moves: parallax) or in front (negative), or ``attached=True`` to ignore the
    camera (titles, captions). Returns ``{set}``."""
    p = {"ids": _ids(objs)}
    if depth is not None:
        p["depth"] = depth
    if attached is not None:
        p["attached"] = attached
    return _session().ex("anim.camera.depth", **p)


def camera_at(t: float) -> dict | None:
    """The document camera at ``t`` (``anim.camera.at``): ``{center, zoom, rotation, frame}``, or None."""
    return _session().ex("anim.camera.at", t=t)


def camera_remove() -> dict:
    """Remove the document camera (``anim.camera.remove``)."""
    return _session().ex("anim.camera.remove")
